//! Markdown 预览（分栏的右半边，或只看预览时的整个编辑区）：后台解析、滚动、链接和图片。
//!
//! 同一时刻只在后台解析一个版本，输入快于解析时跳过中间的版本；可编辑的预览在解析足够快时
//! 改为绘制之前直接解析（见 `INLINE_PARSE`）。排版在绘制时进行（需要测量字宽），
//! 按块缓存，见 `view::preview::markdown`。图片读取本地文件（相对文档所在目录）；网址的图片
//! （README 中的徽章、截图）在后台用系统的 `curl` 下载到临时目录缓存，关闭联网后显示替代文字。

use crate::app::ScrollTarget;
use crate::app::scroll::set_scroll_line;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};

use plinth_core::Lines;
use plinth_editor::{DocumentId, PreviewKind, PreviewMode};
use plinth_i18n::t;
use plinth_preview::epub::TocEntry;
use plinth_preview::image::{self, Picture, Pixels};
use plinth_preview::markdown::{self, Markdown};

use super::system_glyphs;
use winit::keyboard::{Key, NamedKey};

use crate::app::{App, Focus, UserEvent};
use crate::system;

pub(crate) mod block_drag_fx;
pub(crate) mod block_ops;
mod book;
mod decorations;
mod images;
#[cfg(any(test, not(target_arch = "wasm32")))]
pub(in crate::app) use images::download;
pub(crate) use images::image_path;
#[cfg(test)]
use images::load_downloaded;
#[cfg(test)]
pub(in crate::app) use images::{CACHE_AGE, clean_cache};
mod interaction;
pub(crate) mod laid;
pub(crate) mod links;
pub(crate) use links::{local_target, percent_decode};
mod live;
mod live_caret;
mod live_fenced;
mod live_prose;
mod live_selection;
mod live_structure;
mod live_table;
mod paste;
mod pipeline;
use pipeline::Done;
#[cfg(test)]
pub(crate) use pipeline::INLINE_FIRST_PARSE_BYTES;
pub(crate) mod properties;
pub(crate) mod resize;
mod scroll;
pub(crate) mod slash;
pub(crate) mod suggest;
pub(crate) mod table;
pub(crate) use table::{TableBar, TableHover, TableSelection};
pub(crate) mod toolbar;
mod viewer;
mod writing;
pub(crate) use laid::{Fading, LiveLeaf, Moves};
use plinth_richtext::DocumentSession;
pub(crate) use plinth_richtext::paragraph_lines;
pub(crate) use viewer::{
    DiagramLaid, DiagramTool, DiagramView, IMAGE_MAX_ZOOM, IMAGE_MIN_ZOOM, ImageLightbox, MAX_ZOOM,
    MIN_ZOOM, ViewerContent,
};

/// 一张图片最多保留的已绘制尺寸数（种）；超出时移除最早绘制的尺寸。
const SIZES: usize = 4;
/// 按路径保留的滚动位置记录上限（写作模式关闭旧文档后再次打开同一篇笔记时恢复）。
const RECENT_DOC_STATES: usize = 64;
/// 切换文档后保留最近几篇笔记的排版缓存（Mermaid、公式、代码块等），切回时首帧复用。
const RECENT_MEMOS: usize = 3;

#[cfg(test)]
pub(crate) use images::ImageSlot;

/// 当前标签的 Markdown 预览。
pub(crate) struct MarkdownPreview {
    /// 上一帧的绘制区域（分栏的右半边或整个编辑区）；不显示时为空矩形。
    pub area: plinth_render::Rect,
    /// 预览的文档；当前标签改变时重新开始。
    pub doc: Option<DocumentId>,
    /// 当前预览文档对应的路径（用于写作模式切回同一笔记时恢复滚动、属性折叠与排版缓存）。
    doc_path: Option<PathBuf>,
    /// 无窗口的解析、排版及交互状态。
    pub(crate) session: DocumentSession<DocumentId>,
    /// 解析结果的单调递增版本号（支持就地增量更新后仍唯一标识不同解析版本）。
    pub(crate) parse_serial: usize,
    /// 最新解析过的文档版本号（`revision`）。
    checked: Option<u64>,
    parse_line_breaks: bool,
    /// 正在后台解析的版本号（`revision`）。
    pending: Option<u64>,
    /// 首次为当前文档发起后台解析的时刻：在该文档拿到第一份解析结果前，用于配合
    /// [`App::holding_frame`] 保留上一帧，避免大文档切换时闪出一帧空白。
    pub(crate) first_parse_since: Option<(DocumentId, web_time::Instant)>,
    /// 已判断过是否自动聚焦的文档及当时是否为可编辑预览：每次切入文档（或切换为可编辑预览）
    /// 只判断一次，之后焦点移到侧栏、搜索框等处时不再被抢回编辑区。
    pub(crate) auto_focus_seen: Option<(DocumentId, bool)>,
    /// 最近一次解析当前文档所用的时间（含拼接整段文字）；尚未解析过时为 `None`。
    ///
    /// 决定可编辑的预览是否在界面线程上解析，见 [`INLINE_PARSE`]。
    pub(crate) cost: Option<std::time::Duration>,
    /// 各文档预览的滚动位置（逻辑像素），切换到其他标签再切回时保持不变。
    scrolls: HashMap<DocumentId, f32>,
    /// 按路径保留的滚动位置，供写作模式关闭并重新打开同一笔记时恢复。
    path_scrolls: HashMap<PathBuf, f32>,
    pub(crate) property_layout_dirty: bool,
    /// 展开了属性面板的文档；属性面板默认收起。
    pub(crate) property_expanded: HashSet<DocumentId>,
    pub(crate) path_property_expanded: HashSet<PathBuf>,
    pub(crate) property_source: HashSet<DocumentId>,
    pub(crate) imported_property_types: properties::ImportedTypes,
    /// 排版缓存，见 `plinth_typeset::Memo`。
    pub memo: crate::app::preview::markdown::laid::Memo,
    /// 最近离开的文档的排版缓存，来回切换带图表/公式的笔记时直接复用。
    recent_memos: VecDeque<(PathBuf, crate::app::preview::markdown::laid::Memo)>,
    /// 图片缓存池（槽位、原始地址、内嵌媒体、待刷新队列和版本号）。
    pub(crate) images: images::ImagePool,
    /// docx、EPUB 读取或转换失败的原因；没有失败时为 `None`。
    pub failed: Option<String>,
    /// EPUB 的目录，在侧栏的大纲中列出；不是 EPUB 或尚未转换完时为 `None`。
    pub contents: Option<Arc<[TocEntry]>>,
    /// 各本书的阅读位置。
    book: book::BookPlaces,
    /// 被点击后开合状态与原文相反的折叠块（`<details>`），见 `view::markdown` 的 `DETAILS`。
    pub toggled: HashSet<u64>,
    /// 刚点击的折叠块标题的地址：只重排其所在的块。
    pub toggled_now: Option<String>,
    /// 点击 `其他.md#标题` 打开的文档与目标标题：该文档排版完成后滚动到该标题。
    pub pending_anchor: Option<(DocumentId, String)>,
    /// 大纲或符号面板跳转到全文预览文档时的待定位目标（文档 ID、原文字符节偏移、原文行号）：
    /// 退出实时语法编辑展开或首次排版完成后执行平滑滚动。
    pub(crate) pending_source_jump: Option<(DocumentId, Option<usize>, usize)>,
    pub(crate) link_sources: HashMap<DocumentId, DocumentId>,
    pub(crate) standalone_diagram: Option<(DocumentId, u64, viewer::DiagramView)>,
    /// 最近一次横向滚动的表格：（顶层块序号，块中表格的序号），见 `view::markdown` 的
    /// `Laid::hscroll`。
    pub last_table: Option<(usize, usize)>,
    /// 分帧排版的状态。
    catch_up: scroll::CatchUp,
    /// 跳转到的脚注或脚注引用在正文中的底色：范围（上边缘和高度，相对内容顶部，逻辑像素）与
    /// 淡出的时钟。
    pub anchor_flash: Option<((f32, f32), crate::app::animation::Clock)>,
    /// 全屏查看中的图；未打开全屏查看时为 `None`。
    pub diagram: Option<DiagramView>,
    /// 鼠标所在代码块在 `codes` 中的序号。
    pub code_hover: Option<usize>,
    /// 鼠标所在图片的范围（窗口坐标）。
    pub(crate) image_hover: Option<plinth_render::Rect>,
    /// 鼠标在可编辑表格边缘或角落控件上的悬停状态。
    pub(crate) table_hover: Option<TableHover>,
    /// 正在拖动重排表格行/列的状态。
    pub(crate) table_drag: Option<table::TableHandleDrag>,
    /// 可编辑表格中的矩形单元格选区。
    pub(crate) table_selection: Option<TableSelection>,
    /// 左侧块级手柄、块级选区、块拖拽重排及边缘框选状态。
    pub(crate) blocks: block_ops::BlockUiState,
    /// 上一帧排版的总高度（逻辑像素），滚动时据此限制范围。
    pub height: f32,
    /// 选中的文字：起点和终点（整份文字里的字符偏移，见 `laid::Laid::text`）。
    pub selection: Option<(usize, usize)>,
    /// 最近一次点击是否在预览上：为真时分栏中的 ⌘C、⌘A、⌘F 作用于预览；点击左侧文字后
    /// 恢复为作用于文字。
    pub focused: bool,

    /// 查找用的文字：预览的整段文字装入一个不显示的文档，查找条按普通文档的方式查找。
    ///
    /// 重新排版时作废，需要查找时重新装入。
    pub find_doc: Option<plinth_editor::Document>,
    /// `find_doc` 的装入次数：每次装入使用新的文档标识，原有的查找结果随之作废。
    find_serial: u64,
    /// 分栏时上一次两侧对齐的状态：文档、左侧文字的滚动行、预览的总高度。
    ///
    /// 左侧滚动（滚轮、光标移出屏幕、输入）或预览重排后，下一帧按左侧重新对齐右侧；
    /// 在右侧滚动时直接对齐左侧，并记录该状态。
    pub synced: Option<(DocumentId, f64, f32)>,
    /// 可编辑预览中拖动选择文字的状态。
    live_drag: Option<live_selection::LiveDrag>,
    /// 可编辑预览的交互与导航状态（空段收回、目标列、折行归属、编辑态和光标跟随）。
    /// 下一次重排时各块滑动到新位置（见 [`BlockMotion`]）：表格工具增删行列后置位。
    ///
    /// 输入文字引起的重排不滑动，内容直接到位。
    pub slide: bool,
    /// 刚切换为只看预览的文档：排版完成后预览滚动到文字原来的滚动位置，见
    /// [`App::align_markdown_once`]。
    align: Option<DocumentId>,
    /// 重排后的过渡动画：各块从原位置滑动到新位置，新显示的标记淡入，见 [`BlockMotion`]。
    pub motion: Option<BlockMotion>,
    /// 测试中固定的 [`BlockMotion`] 已用时间，用于截取动画中间帧。
    #[cfg(test)]
    pub frozen: Option<std::time::Duration>,
    sender: mpsc::Sender<Done>,
    receiver: mpsc::Receiver<Done>,
    /// 补全链接地址的列表。
    pub(crate) suggest: suggest::Suggest,
    /// 鼠标选中文字后的选区，选区不变时显示格式工具栏。
    pub(crate) toolbar: Option<(DocumentId, plinth_core::Selection)>,
    pub(crate) toolbar_left: Option<f32>,
    /// 正文链接的检查结果。
    pub(crate) links: links::LinkChecks,
    /// 右键点击的本地图片文件，供菜单「在新标签中打开图片」使用。
    pub(crate) menu_picture: Option<PathBuf>,
    pub(crate) menu_link: Option<(String, String)>,
    /// 右键点击的图片，供菜单「图片大小」使用。
    pub(crate) menu_image: Option<resize::ImageAt>,
    /// 正在拖动把手的图片。
    pub(crate) resizing: Option<resize::Resizing>,
    /// 当前会话内各文档、各表格块自定义的列宽（按顶层块序号索引，仅保存在内存中）。
    pub(crate) table_col_widths: HashMap<DocumentId, HashMap<usize, Vec<f32>>>,
    /// `table_col_widths` 的单调版本号，用于在重排与缓存复用时识别列宽变化。
    pub(crate) table_widths_rev: u64,
    /// 正在进行的表格列宽拖拽状态。
    pub(crate) table_col_resize: Option<table::TableColResize>,
    /// 非侵入式视图装饰层（搜索高亮、断链诊断、批注、AI 原位预览等），随编辑自动同步锚点。
    /// `decorations` 最近一次同步对应的文档版本号。
    decorations_revision: Option<u64>,
    /// `DecorationLayer::Search` 最近一次同步时的缓存键（文档、版本、匹配摘要、主题）。
    search_deco_key: Option<(DocumentId, u64, u64)>,
    /// `DecorationLayer::Diagnostic` 最近一次同步时的缓存键（文档、解析指针、校验代数、主题颜色）。
    diag_deco_key: Option<(DocumentId, usize, u64, [u32; 4])>,
    /// `DecorationLayer::Attribution` 最近一次同步时的缓存键（文档、版本号、归属摘要）。
    attribution_deco_key: Option<(DocumentId, u64, u64)>,
}

/// 可编辑的预览重排后的过渡动画。
///
/// 显示原文的块改变外观或表格删除一行后，各顶层块从原绘制位置滑动到新位置，高度变化的块按
/// 过渡中的高度裁剪；仅移动光标（未修改文字）时，新显示的标记和围栏淡入。输入文字时不淡入，
/// 否则每输入一个字符，标记都会闪烁一次。
pub(crate) struct BlockMotion {
    /// 过渡动画的时钟。
    pub clock: crate::app::Clock,
    /// 各顶层块（按新排版的序号）起始时相对新位置向下的偏移（逻辑像素，向上时为负）。
    pub from: Vec<f32>,
    /// 淡入的项。
    pub fading: Fading,
    /// 刚显示原文的块中渲染结果的偏移，见 [`Moves::inner`]。
    pub inner: Vec<(usize, u32, f32)>,
    /// 刚恢复排版的块原来的原文，在原处淡出。
    pub leaving: Vec<laid::Leaving>,
}

impl BlockMotion {
    /// 返回第 `block` 块恢复排版前的原文。
    pub fn leaving(&self, block: usize) -> Option<&laid::Leaving> {
        self.leaving.iter().find(|l| l.block == block)
    }

    /// 返回第 `block` 块中渲染结果的第一项和当前偏移（逻辑像素）。
    pub fn inner(&self, block: usize) -> Option<(usize, f32)> {
        let i = self.inner.binary_search_by_key(&block, |(b, ..)| *b).ok()?;
        let (_, first, d) = self.inner[i];
        Some((first as usize, d * (1.0 - self.clock.progress())))
    }

    /// 返回第 `block` 块当前相对新位置向下的偏移（逻辑像素）。
    pub fn offset(&self, block: usize) -> f32 {
        self.from
            .get(block)
            .map_or(0.0, |d| d * (1.0 - self.clock.progress()))
    }

    /// 是否仍有块未到达新位置。
    pub fn moving(&self) -> bool {
        self.from.iter().any(|d| d.abs() >= 0.5) || !self.inner.is_empty()
    }

    /// 返回第 `block` 块中淡入的项。
    pub fn fading(&self, block: usize) -> &[usize] {
        self.fading
            .binary_search_by_key(&block, |(b, _)| *b)
            .map_or(&[], |i| &self.fading[i].1)
    }
}

impl Default for MarkdownPreview {
    fn default() -> Self {
        let (sender, receiver) = mpsc::channel();
        Self {
            session: DocumentSession::default(),
            doc: None,
            doc_path: None,
            parse_serial: 0,
            checked: None,
            parse_line_breaks: false,
            pending: None,
            first_parse_since: None,
            auto_focus_seen: None,
            cost: None,
            scrolls: HashMap::new(),
            path_scrolls: HashMap::new(),
            property_layout_dirty: false,
            property_expanded: HashSet::new(),
            path_property_expanded: HashSet::new(),
            property_source: HashSet::new(),
            imported_property_types: properties::ImportedTypes::default(),
            last_table: None,
            memo: Default::default(),
            recent_memos: VecDeque::new(),
            images: images::ImagePool::default(),
            failed: None,
            contents: None,
            book: book::BookPlaces::default(),
            toggled: HashSet::new(),
            toggled_now: None,
            pending_anchor: None,
            pending_source_jump: None,
            link_sources: HashMap::new(),
            standalone_diagram: None,
            catch_up: scroll::CatchUp::default(),
            anchor_flash: None,
            diagram: None,
            code_hover: None,
            image_hover: None,
            table_hover: None,
            table_drag: None,
            table_selection: None,
            blocks: block_ops::BlockUiState::default(),
            area: plinth_render::Rect::default(),
            height: 0.0,
            selection: None,
            focused: false,
            find_doc: None,
            find_serial: 0,
            synced: None,
            live_drag: None,
            slide: false,
            align: None,
            motion: None,
            #[cfg(test)]
            frozen: None,
            sender,
            receiver,
            suggest: Default::default(),
            links: Default::default(),
            toolbar: None,
            toolbar_left: None,
            menu_picture: None,
            menu_link: None,
            menu_image: None,
            resizing: None,
            table_col_widths: HashMap::new(),
            table_widths_rev: 0,
            table_col_resize: None,
            decorations_revision: None,
            search_deco_key: None,
            diag_deco_key: None,
            attribution_deco_key: None,
        }
    }
}

impl MarkdownPreview {
    /// 标签 `id` 关闭后释放其按 ID 索引的滚动与属性面板状态（按路径记忆的仍保留）。
    pub(crate) fn forget(&mut self, id: DocumentId) {
        self.session.live.forget_doc(id);
        self.pending_source_jump.take_if(|(doc, _, _)| *doc == id);
        self.link_sources
            .retain(|target, source| *target != id && *source != id);
        self.scrolls.remove(&id);
        self.property_expanded.remove(&id);
        self.property_source.remove(&id);
        if self.table_col_widths.remove(&id).is_some() {
            self.table_widths_rev = self.table_widths_rev.wrapping_add(1);
        }
    }

    /// 和 `other` 交换各本书的阅读位置。
    pub(super) fn trade_places(&mut self, other: &mut MarkdownPreview) {
        std::mem::swap(&mut self.book, &mut other.book);
    }

    /// 返回当前文档预览的滚动位置（逻辑像素）。
    pub fn scroll(&self) -> f32 {
        self.doc
            .and_then(|id| self.scrolls.get(&id))
            .copied()
            .unwrap_or(0.0)
    }

    /// 文档 `id` 预览的滚动位置（逻辑像素）；没滚动过时为 `None`。
    pub(crate) fn scroll_of(&self, id: DocumentId) -> Option<f32> {
        self.scrolls.get(&id).copied()
    }

    /// 预先给还没显示的文档 `id` 定好预览的滚动位置，切到它时从这里开始。
    pub(crate) fn preset_scroll(&mut self, id: DocumentId, y: f32) {
        self.scrolls.insert(id, y);
    }

    /// 返回最大滚动位置（逻辑像素）：内容高于预览区域的部分，不小于 0。
    pub fn max_scroll(&self) -> f32 {
        (self.height - self.area.h).max(0.0)
    }

    /// 滚动到 `y`（逻辑像素），限制在内容范围内。
    pub fn scroll_to(&mut self, y: f32) {
        self.set_scroll(y.clamp(0.0, self.max_scroll()));
    }

    /// 把当前文档预览的滚动位置设为 `y`（逻辑像素），不限制范围。
    ///
    /// 供绘制前后换入、恢复过渡中的位置使用；其他情况用 [`Self::scroll_to`]。
    pub(crate) fn set_scroll(&mut self, y: f32) {
        if let Some(id) = self.doc {
            self.scrolls.insert(id, y);
        }
        if let Some(path) = self.doc_path.as_ref() {
            if y > 0.0 {
                if self.path_scrolls.len() >= RECENT_DOC_STATES
                    && !self.path_scrolls.contains_key(path)
                {
                    self.path_scrolls.clear();
                }
                self.path_scrolls.insert(path.clone(), y);
            } else {
                self.path_scrolls.remove(path);
            }
        }
    }

    /// 丢弃已读取的图片（联网设置改变时调用）：下次绘制时重新排版并重新读取。
    pub fn forget_images(&mut self) {
        self.images.forget();
    }

    /// 失效公式解析与排版缓存（扩展宏表变化时调用）。
    pub(crate) fn invalidate_math_caches(&mut self) {
        self.memo = Default::default();
        self.recent_memos.clear();
        self.session.invalidate_parsed();
        self.checked = self.session.checked_revision;
        self.pending = None;
        self.parse_serial = self.session.parse_serial;
    }

    /// 统一提交解析结果并同步版本、代数与耗时。
    pub(super) fn commit_parsed(
        &mut self,
        revision: u64,
        parsed: Option<markdown::Markdown>,
        cost: Option<std::time::Duration>,
    ) {
        if let Some(cost) = cost {
            self.cost = Some(cost);
        }
        self.pending = None;
        self.first_parse_since = None;
        self.session.commit_parsed(revision, parsed);
        self.checked = self.session.checked_revision;
        self.parse_serial = self.session.parse_serial;
    }

    /// 统一提交原位增量重解析结果并同步版本与代数。
    pub(super) fn commit_reparse(&mut self, revision: u64) {
        self.pending = None;
        self.first_parse_since = None;
        self.session.commit_reparse(revision);
        self.checked = self.session.checked_revision;
        self.parse_serial = self.session.parse_serial;
    }

    /// 解析结果是否与文档版本 `revision` 一致。
    pub(crate) fn is_checked(&self, revision: u64) -> bool {
        self.checked == Some(revision)
    }

    /// 将预览切换为文档 `doc`（不再显示预览时为 `None`）。
    ///
    /// 释放上一个文档的解析结果与排版，但保留按路径记忆的滚动位置、属性折叠态、最近几篇的排版缓存
    /// （Mermaid/公式/代码高亮）以及有界数量的本地渲染图片，切回同一笔记时可首帧直接复用。
    pub(super) fn reset(&mut self, doc: Option<DocumentId>, path: Option<PathBuf>) {
        self.leave_book();
        if let Some(old_path) = self.doc_path.take() {
            if let Some(old_id) = self.doc
                && let Some(&y) = self.scrolls.get(&old_id)
            {
                if y > 0.0 {
                    if self.path_scrolls.len() >= RECENT_DOC_STATES
                        && !self.path_scrolls.contains_key(&old_path)
                    {
                        self.path_scrolls.clear();
                    }
                    self.path_scrolls.insert(old_path.clone(), y);
                } else {
                    self.path_scrolls.remove(&old_path);
                }
            }
            let old_memo = std::mem::take(&mut self.memo);
            self.recent_memos.retain(|(p, _)| p != &old_path);
            self.recent_memos.push_front((old_path, old_memo));
            self.recent_memos.truncate(RECENT_MEMOS);
        } else {
            self.memo = Default::default();
        }
        self.doc = doc;
        if self
            .pending_source_jump
            .is_some_and(|(id, _, _)| Some(id) != doc)
        {
            self.pending_source_jump = None;
        }
        self.doc_path = path.clone();
        if let (Some(id), Some(new_path)) = (doc, path.as_ref()) {
            if !self.scrolls.contains_key(&id)
                && let Some(&saved) = self.path_scrolls.get(new_path)
            {
                self.scrolls.insert(id, saved);
            }
            if self.path_property_expanded.contains(new_path) {
                self.property_expanded.insert(id);
            }
            if let Some(pos) = self.recent_memos.iter().position(|(p, _)| p == new_path)
                && let Some((_, memo)) = self.recent_memos.remove(pos)
            {
                self.memo = memo;
            }
        }
        self.session.reset(doc);
        self.parse_serial = self.session.parse_serial;
        self.checked = self.session.checked_revision;
        self.pending = None;
        self.first_parse_since = None;
        self.cost = None;
        self.code_hover = None;
        self.image_hover = None;
        self.table_hover = None;
        self.table_selection = None;
        self.table_col_resize = None;
        self.blocks.clear();
        self.live_drag = None;
        self.suggest.reset_for_doc_change();
        self.toolbar = None;
        self.toolbar_left = None;
        self.selection = None;
        self.find_doc = None;
        self.motion = None;
        self.images.reset(doc.is_some());
        self.failed = None;
        self.contents = None;
        self.decorations_revision = None;
        self.search_deco_key = None;
        self.diag_deco_key = None;
        self.attribution_deco_key = None;
    }
}

impl App {
    /// 返回当前标签显示 Markdown 预览的区域（分栏的右半边或整个编辑区）；不显示时返回 `None`。
    pub(crate) fn markdown_shown_area(&self) -> Option<plinth_render::Rect> {
        let doc = self.editor.active()?;
        // docx、EPUB 和内容已取回的阅读标签没有源代码可切换，总是以整个编辑区显示阅读视图。
        let reading = matches!(doc.reading, Some(plinth_editor::Reading::Ready(_)));
        let converted =
            (doc.unsupported.as_ref()).is_some_and(plinth_editor::Unsupported::reads_as_markdown);
        if converted || reading {
            return Some(self.layout.editor);
        }
        if doc.preview_kind() != Some(PreviewKind::Markdown) {
            return None;
        }
        match doc.preview_mode() {
            PreviewMode::Split if self.layout.split.w > 0.0 => Some(self.layout.split),
            PreviewMode::Preview => Some(self.layout.editor),
            _ => None,
        }
    }

    /// Markdown 排版视图默认不显示行号；不影响源码编辑区的设置。
    pub(crate) fn markdown_line_numbers_on(&self) -> bool {
        self.config.markdown_line_numbers == Some(true)
    }

    /// 当前标签是否为可直接编辑的 Markdown 预览（只看预览）。
    pub(crate) fn markdown_live(&self) -> bool {
        self.markdown_shown_area()
            .is_some_and(|a| a == self.layout.editor)
            && self
                .editor
                .active()
                .is_some_and(|d| d.edits_text() && d.readonly_reason().is_none())
    }

    /// 重排后开始过渡动画（见 [`BlockMotion`]）。
    ///
    /// 各块从偏移 `from` 处滑动到新位置，`fading` 中的项淡入。
    ///
    /// 没有需要移动或淡入的内容、或动态效果关闭时不开始动画，直接绘制新的排版。
    pub(crate) fn start_markdown_motion(&mut self, moves: Moves) {
        let Moves {
            from,
            fading,
            inner,
            leaving,
        } = moves;
        let still = from.iter().all(|d| d.abs() < 0.5);
        if still && fading.is_empty() && inner.is_empty() && leaving.is_empty() {
            self.preview.markdown.motion = None;
            return;
        }
        let motion = |clock| BlockMotion {
            clock,
            from,
            fading,
            inner,
            leaving,
        };
        #[cfg(test)]
        if let Some(at) = self.preview.markdown.frozen {
            let clock = crate::app::Clock::frozen(at, crate::app::animation::MARKDOWN_MOTION);
            self.preview.markdown.motion = Some(motion(clock));
            return;
        }
        self.preview.markdown.motion = self
            .clock(crate::app::animation::MARKDOWN_MOTION)
            .map(motion);
    }
}

#[cfg(test)]
mod tests;
