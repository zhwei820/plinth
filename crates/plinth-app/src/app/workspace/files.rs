//! 文件的打开与保存、标签的切换与多选，以及无法打开的文件在编辑区给出的操作。
//!
//! 系统文件面板由 [`Pick`] 描述用途，[`App::pick`] 弹出，选择结果经事件循环回到
//! [`App::on_picked`]。保存有界面线程与后台两条路径，后台保存见 `background_save.rs`。

use std::collections::VecDeque;
use std::io;

use web_time::{Duration, Instant};

use plinth_config::AutoSave;
use plinth_i18n::t;

use super::*;
use crate::system;

mod picker;

/// 写作窗口从第一次修改计时；其他窗口在「停止输入后」从最后一次修改计时。
const AUTO_SAVE_DELAY: Duration = Duration::from_secs(1);

/// 自动保存的时机（见 [`App::auto_save_tick`]）。
#[derive(Debug, Default)]
pub(crate) struct AutoSaveWatch {
    /// 上次检查时的焦点。
    focus: Option<Focus>,
    /// 等待保存的文档（标识和版本号）和到期时刻。
    due: Option<(Vec<(DocumentId, u64)>, Instant)>,
    /// 上次保存时的文档和版本号。
    tried: Vec<(DocumentId, u64)>,
}

/// A batch keeps the workspace's saves in sequence until background writes release the lock.
#[derive(Default)]
pub(in crate::app) struct SaveBatch {
    files: VecDeque<DocumentId>,
    conflicts: usize,
}

/// 系统文件对话框的用途。
#[derive(Debug, Clone)]
pub enum Pick {
    /// 可选择文件和目录（`⌘O`）。
    Open,
    /// 只能选择目录。
    OpenFolder,
    /// 安装主题清单所在的本机主题包。
    #[cfg(not(target_arch = "wasm32"))]
    InstallTheme,
    /// 把文档另存为，参数为要保存的文档。
    SaveAs(DocumentId),
    /// Export a document to the given target format and save path.
    #[cfg(not(target_arch = "wasm32"))]
    Export(crate::app::export::ExportFormat, DocumentId),
    /// Import notes from a file, archive, or folder using the specified importer mode.
    #[cfg(not(target_arch = "wasm32"))]
    Import(crate::app::import::ImportFormat),
    /// 选择要加为附加目录的目录。
    AddFolder,
    /// 选择要加入「常用文件夹与同步」列表的目录。
    #[cfg(not(target_arch = "wasm32"))]
    AddSyncFolder,
    /// 在 Markdown 文档中插入图片或媒体文件。
    InsertImage(DocumentId),
    /// 替换 Markdown 文档中指定范围内的图片（文档、版本号、所在块字节起止）。
    ReplaceImage(DocumentId, u64, usize, usize),
    /// 在 Markdown 文档中附加任意文件。
    AttachFile(DocumentId),
}

/// 无法打开的文件在编辑区中给出的操作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaceholderAction {
    /// 以文本方式打开二进制文件，只读。
    OpenAsText,
    /// 读取失败时重试。
    Retry,
    /// 用系统默认应用打开。
    OpenWithDefaultApp,
    /// 在系统文件管理器中显示。
    Reveal,
    /// SVG 预览无法绘制时切回源代码。
    ShowSource,
    /// 阅读标签的内容未能取回时，在浏览器中查看。
    OpenInBrowser,
    /// 空标签页上新建笔记。
    NewNote,
    /// 空标签页上打开文件或目录。
    OpenFile,
    /// 空标签页上快速打开文件。
    QuickOpen,
    /// 空标签页上浏览笔记库主页。
    BrowseLibrary,
    /// 空标签页上打开知乎（推荐、链接或搜索）。
    Zhihu,
    /// 加密文件输入密码。
    Unlock,
}

/// 一个标签在标签栏上的位置，绘制时记录，点击时使用。
#[derive(Debug, Clone, Copy)]
pub struct TabHit {
    /// 标签在 `documents` 中的下标。
    pub index: usize,
    /// 标签的矩形（窗口坐标，逻辑像素）。
    pub tab: Rect,
    /// 关闭按钮的矩形（窗口坐标，逻辑像素）。
    pub close: Rect,
    /// 标签上的名称是否被截短；没有对应文件的标签据此决定是否显示提示。
    pub elided: bool,
}

/// 标签栏的滚动位置，以及绘制时记录的几何信息，供点击和滚轮使用。
#[derive(Debug, Default)]
pub struct TabBar {
    /// 标签的可见范围；放不下全部标签时，右侧为新建按钮和「⌄」留出位置。
    pub view: Rect,
    /// 新建按钮的矩形。
    pub new_tab: Rect,
    /// 放不下全部标签时最右端的「⌄」按钮，点击后列出全部标签；放得下时为 `None`。
    pub list: Option<Rect>,
    /// 全部标签排开的总宽度（逻辑像素）。
    pub content: f32,
    /// 每个标签的宽度（逻辑像素），顺序与标签一致。
    pub widths: Vec<f32>,
    /// 用鼠标关闭标签时锁定的宽度：关掉的标签的下标和宽度。
    ///
    /// 标签宽度贴合文件名，关掉一个以后右边的标签移过来，它的关闭按钮一般不在鼠标下面。锁定期间
    /// 移到该下标上的标签暂用被关闭标签的宽度，关闭按钮正好在鼠标下面，可以继续关闭；
    /// 鼠标离开顶栏后解除。
    pub width_lock: Option<(usize, f32)>,
    /// 横向滚动位置（逻辑像素）。
    pub scroll: f32,
    /// 上次滚入可见范围的标签。
    ///
    /// 当前标签变化时才自动滚动，避免打断手动滚动；刚打开的标签展开完成后才记入。
    pub revealed: Option<DocumentId>,
    /// 按住的标签的拖动状态。
    pub drag: Option<TabDrag>,
    /// 正在滑动的标签。
    pub slides: Vec<TabSlide>,
    /// 刚关掉、正在原地淡出的标签（右边的标签同时滑过来补上它的位置）。
    pub closing: Vec<TabGhost>,
    /// 上一帧有哪些标签（`None`：还没画过）：多出来的一个是刚打开的，从零宽过渡到原宽并淡入。
    pub known: Option<Vec<DocumentId>>,
    /// 刚打开、正在展开的标签。
    pub opening: Vec<(DocumentId, crate::app::animation::Clock)>,
    /// `⌘` 单击、`⇧` 单击选中的各个标签。
    ///
    /// 当前标签在其中、且不止一个时才算多选（见
    /// `App::tab_selection`）：通过其他方式切换到别的标签后不再计入。
    pub marked: Vec<DocumentId>,
    /// 按 `⇧` 扩展选区时的起点。
    pub anchor: Option<DocumentId>,
}

/// 刚关闭的一个标签：内容在原位淡出，之后宽度收起，右侧的标签滑入（`App::animate_tab_close`）。
#[derive(Debug, Clone)]
pub struct TabGhost {
    /// 原来的左边在全部标签里的横坐标（从第一个标签的左边起算，逻辑像素）。
    pub left: f32,
    /// 原来的宽度。
    pub width: f32,
    /// 标签上的名字。
    pub name: String,
    /// 画图标用的文件名。
    pub icon: String,
    /// 关掉时是当前标签（凸起的底色跟着淡出）。
    pub active: bool,
    /// 内容淡出的时钟。
    pub fade: crate::app::animation::Clock,
    /// 宽度收起的时钟，在 `fade` 结束时开始。
    pub clock: crate::app::animation::Clock,
}

impl TabBar {
    /// 返回最大横向滚动位置（逻辑像素）：全部标签的总宽度超出可见范围的部分。
    pub fn max_scroll(&self) -> f32 {
        (self.content - self.view.w).max(0.0)
    }
}

impl App {
    /// 返回坐标 (`x`, `y`) 处的标签下标，以及该点是否在该标签的关闭按钮上。
    ///
    /// 不在任何标签上时返回 `None`。关闭按钮的判定范围向四周各扩大 2 逻辑像素。
    pub(in crate::app) fn tab_at(&self, x: f32, y: f32) -> Option<(usize, bool)> {
        if !self.tabs.view.contains(x, y) {
            return None;
        }

        // 被拖动的标签最后绘制、压在其他标签之上，因此从后向前查找，先判断被拖动的标签。
        let hit = self.hits.tabs.iter().rev().find(|h| h.tab.contains(x, y))?;
        Some((hit.index, hit.close.inset(-2.0, -2.0).contains(x, y)))
    }

    /// 打开文件或目录 `path`（拖入窗口的，或在「打开」面板中选择的）。
    ///
    /// 文件总会打开一个标签，无法打开的在编辑区中说明原因；只打开该文件，还没有打开目录时
    /// 不把它所在的目录当作项目打开（那可能是「下载」或主目录）。目录见 [`Self::open_folder`]。
    /// 文件在预览标签中时，该标签成为普通标签。
    pub(crate) fn open_path(&mut self, path: &Path) {
        self.open_file(path, false);
    }

    /// 从窗口外打开了文件 `path`（命令行、文件管理器、程序坞、拖入、「打开」面板）：记入最近
    /// 打开的文件；目录不记。
    pub(in crate::app) fn note_opened_file(&mut self, path: &Path) {
        let path = plinth_config::files::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        if self.is_folder(&path) || !self.may_be_file(&path) {
            return;
        }
        self.update_state(|state| state.remember_file(&path));
    }

    /// 在预览标签中打开文件 `path`。
    ///
    /// 文件已打开时切换到其标签；否则替换现有的预览标签，没有预览标签时新建一个。
    pub(in crate::app) fn preview_path(&mut self, path: &Path) {
        self.open_file(path, true);
    }

    /// 设置中是否启用了预览标签（`tree.previewOnClick`）。
    pub(in crate::app) fn preview_on_click(&self) -> bool {
        self.config.preview_on_click == Some(true)
    }

    /// 写作界面里单击文件树中的文件是否替换当前标签（`tree.replaceTabOnClick`，未设置时为是）。
    pub(in crate::app) fn replace_tab_on_click(&self) -> bool {
        self.config.replace_tab_on_click != Some(false)
    }

    /// 返回预览标签的序号；未启用预览标签、预览标签已关闭或已修改时为 `None`。
    ///
    /// 修改过（有可撤销或重做的修改）的预览标签成为普通标签，撤销修改后仍是普通标签。
    pub(crate) fn preview_index(&self) -> Option<usize> {
        let id = self.preview_tab.filter(|_| self.preview_on_click())?;
        let index = self.editor.index_of(id)?;
        let doc = &self.editor.documents[index];
        (!doc.history.has_changes()).then_some(index)
    }

    /// 第 `index` 个标签是预览标签时，使其成为普通标签。
    pub(in crate::app) fn keep_tab(&mut self, index: usize) {
        if self.preview_index() == Some(index) {
            self.preview_tab = None;
            self.request_redraw();
        }
    }

    /// 返回 `path` 作为操作目标时的目录：目录取它自己，文件取所在的目录。
    pub(in crate::app) fn folder_of(&self, path: &Path) -> PathBuf {
        if self.is_folder(path) {
            path.to_path_buf()
        } else {
            path.parent().unwrap_or(path).to_path_buf()
        }
    }

    /// `path` 是否目录。
    pub(in crate::app) fn is_folder(&self, path: &Path) -> bool {
        plinth_backend::fs::is_dir(path)
    }

    /// `path` 是否可以当作文件打开。
    pub(in crate::app) fn may_be_file(&self, path: &Path) -> bool {
        plinth_backend::fs::is_file(path)
    }

    /// `path` 是否存在。
    pub(in crate::app) fn may_exist(&self, path: &Path) -> bool {
        plinth_backend::fs::exists(path)
    }

    /// 终端输出中的路径 `path` 是否可以作为跳转的目标。
    pub(in crate::app) fn terminal_target(&self, path: &Path, _numbered: bool) -> bool {
        plinth_backend::fs::exists(path)
    }

    /// 打开文件或目录 `path`；`preview` 为真时在预览标签中打开文件（见 [`Self::preview_path`]）。
    pub(in crate::app) fn open_file(&mut self, path: &Path, preview: bool) -> bool {
        self.open_file_with(path, preview, false)
    }

    pub(in crate::app) fn open_file_with(
        &mut self,
        path: &Path,
        preview: bool,
        force_new_tab: bool,
    ) -> bool {
        if self.is_folder(path) {
            self.open_folder(path);
            return true;
        }

        let was_start_home = self.is_start_home();
        let writing = self.writing_workspace();
        if writing {
            self.auto_save_active();
            let canonical = plinth_editor::canonical_path(path);
            let already_in_pane = self
                .editor
                .tabs()
                .iter()
                .any(|doc| doc.path.as_deref() == Some(canonical.as_path()));
            let replaceable = (!force_new_tab && self.replace_tab_on_click())
                .then(|| self.replaceable_active_tab())
                .flatten();
            let placeholder_to_drop = (!force_new_tab && already_in_pane)
                .then(|| {
                    self.editor
                        .active
                        .filter(|&i| i < self.editor.tab_count())
                        .and_then(|i| {
                            let doc = &self.editor.documents[i];
                            matches!(
                                doc.reading,
                                Some(
                                    plinth_editor::Reading::NewTab
                                        | plinth_editor::Reading::Library
                                )
                            )
                            .then_some(doc.id)
                        })
                })
                .flatten();
            self.preview_tab = None;
            let count = self.editor.tab_count();
            let index = self.editor.open_tab(path);
            let id = self.editor.documents[index].id;
            if already_in_pane {
                if let Some(drop_id) = placeholder_to_drop
                    && drop_id != id
                {
                    self.discard_tab(drop_id);
                }
            } else if let Some((old_idx, _)) = replaceable
                && self.editor.tab_count() > count
            {
                self.replace_preview_tab(old_idx, index);
            }
            self.load_active_in_background();
            self.load_document_attribution(id);
            self.make_room_for_editor();
            self.focus = Focus::Editor;
            self.note_recent_file();
            if was_start_home && self.state.sidebar_outline && self.outline_view_available() {
                self.restore_sidebar_view();
                if self.editor.workspace.is_none() && self.active_is_markdown() {
                    self.panels.sidebar.visible = true;
                    self.panels.sidebar.motion = None;
                }
            }
            self.relayout();
            self.reveal_active();
            self.announce_readonly();
            self.ensure_caret_visible();
            self.reset_blink();
            self.remember_workspace_visit();
            self.prepare_previews_after_switch(None);
            self.request_redraw();
            return true;
        }

        let multi_tab = force_new_tab;
        let pristine_untitled = (!force_new_tab)
            .then(|| {
                let canonical = plinth_editor::canonical_path(path);
                let already_open = self
                    .editor
                    .documents
                    .iter()
                    .any(|doc| doc.path.as_ref() == Some(&canonical));
                (!already_open)
                    .then(|| {
                        self.editor.active.filter(|&i| {
                            let doc = &self.editor.documents[i];
                            doc.path.is_none()
                                && !doc.is_dirty()
                                && doc.text().rope().is_some_and(|r| r.len_chars() == 0)
                                && doc.reading.is_none()
                        })
                    })
                    .flatten()
            })
            .flatten();
        let replace = if pristine_untitled.is_some() {
            pristine_untitled
        } else {
            self.preview_index()
        };
        if !preview && pristine_untitled.is_none() && replace.is_none() {
            self.preview_tab = None;
        }
        let _ = multi_tab;
        self.auto_save_active();
        let count = self.editor.tab_count();
        let index = self.editor.open_tab(path);
        let id = self.editor.documents[index].id;
        if let Some(old) = pristine_untitled
            && self.editor.tab_count() > count
        {
            self.replace_preview_tab(old, index);
        } else if !preview {
            // 以其他方式打开预览标签中的文件时，该标签成为普通标签。
            if self.preview_tab == Some(id) {
                self.preview_tab = None;
            }
        } else if self.editor.tab_count() > count {
            if let Some(old) = replace {
                self.replace_preview_tab(old, index);
            }
            self.preview_tab = Some(id);
        }
        self.load_active_in_background();
        self.load_document_attribution(id);

        self.make_room_for_editor();
        self.focus = Focus::Editor;
        self.note_recent_file();
        if was_start_home && self.state.sidebar_outline && self.outline_view_available() {
            self.restore_sidebar_view();
            if self.editor.workspace.is_none() && self.active_is_markdown() {
                self.panels.sidebar.visible = true;
                self.panels.sidebar.motion = None;
            }
        }
        self.relayout();
        self.reveal_active();
        self.announce_readonly();
        self.ensure_caret_visible();
        self.reset_blink();
        self.remember_workspace_visit();
        self.prepare_previews_after_switch(None);
        self.request_redraw();
        true
    }

    /// 返回当前窗格中可在原地导航替换的活动标签（下标、文档编号）：空标签页、笔记库主页
    /// 或无未保存修改的文档。
    pub(in crate::app) fn replaceable_active_tab(&self) -> Option<(usize, DocumentId)> {
        let index = self
            .editor
            .active
            .filter(|&i| i < self.editor.tab_count())?;
        let doc = &self.editor.documents[index];
        let replaceable = matches!(
            doc.reading,
            Some(plinth_editor::Reading::NewTab | plinth_editor::Reading::Library)
        ) || !doc.is_dirty();
        replaceable.then_some((index, doc.id))
    }

    pub(in crate::app) fn flush_writing_document(&mut self, id: DocumentId) -> bool {
        self.wait_for_save(id);
        let Some(doc) = self.editor.document(id) else {
            return true;
        };
        if doc.is_dirty() && (doc.path.is_none() || doc.deleted_on_disk()) {
            let name = doc.name().into_owned();
            self.notify(
                NoticeKind::Warning,
                t!("workspace-notebook-switch-unsaved", name = name),
            );
            return false;
        }
        // The regular save path checks for outside changes and reports I/O errors.
        !doc.is_dirty() || self.write_document(id, None, true)
    }

    /// 用新打开的第 `new` 个标签替换预览标签（第 `old` 个）：新标签移到原位置，原标签关闭，
    /// 不播放动画，不记入最近关闭的标签。
    pub(in crate::app) fn replace_preview_tab(&mut self, old: usize, new: usize) {
        let id = self.editor.documents[new].id;
        let replaced = self.editor.documents[old].id;
        self.editor.move_document(new, old);
        // 标签栏将新标签视为原标签，不播放打开动画。
        if let Some(known) = &mut self.tabs.known
            && let Some(slot) = known.iter_mut().find(|k| **k == replaced)
        {
            *slot = id;
        }
        self.discard_tab(replaced);
    }

    /// 在 `from`（文件或目录）移到 `to` 之后，同步更新各处的记录。
    ///
    /// 已打开的文档、`⌘P` 面板的最近文件、已关闭标签（`⇧⌘T`）的记录和后退前进历史都换成新路径；
    /// `⌘P` 的文件表只更新 `from` 和 `to` 这两项；全局搜索结果重新搜索。
    pub(in crate::app) fn paths_moved(&mut self, from: &Path, to: &Path) {
        self.editor.moved(from, to);
        self.invalidate_flat_notes();
        let relocate = |path: &mut PathBuf| {
            if let Ok(rest) = path.strip_prefix(from) {
                *path = if rest.as_os_str().is_empty() {
                    to.to_path_buf()
                } else {
                    to.join(rest)
                };
            }
        };
        self.history.files.iter_mut().for_each(relocate);
        if self
            .state
            .recent_files
            .iter()
            .any(|path| path.starts_with(from))
        {
            self.update_state(|state| state.recent_files.iter_mut().for_each(relocate));
        }
        self.history
            .closed
            .iter_mut()
            .for_each(|(path, _)| relocate(path));
        self.jumps.navigation.relocate(from, to);
        self.jumps.paths.relocate(from, to);
        let moved = vec![from.to_path_buf(), to.to_path_buf()];
        self.notebook_search_changed(false, &moved);
        self.picker_touched(moved);
        self.files_changed_under_results();
    }

    /// 别的窗口把 `from` 移到了 `to`（在那里粘贴了本窗口中剪切的文件）：更新打开的文件、
    /// 最近的文件和文件树。
    pub(crate) fn moved_elsewhere(&mut self, from: &Path, to: &Path) {
        self.paths_moved(from, to);
        if let Some(ws) = self.editor.workspace.as_mut()
            && ws.refresh_paths(&[from.to_path_buf(), to.to_path_buf()])
        {
            self.relayout();
        }
        self.request_redraw();
    }

    /// 把当前标签设为只读或恢复为可以编辑；因自身的状态而只读的标签给出原因。
    pub(in crate::app) fn toggle_read_only(&mut self) {
        let Some(doc) = self.editor.active() else {
            return;
        };
        match doc.unwritable_reason() {
            Some(reason) => self.flash(reason),
            None => self.set_read_only(doc.id, !doc.is_locked()),
        }
    }

    /// 把文档 `id` 设为只读（`on`）或恢复为可以编辑，并记入会话。
    pub(in crate::app) fn set_read_only(&mut self, id: DocumentId, on: bool) {
        let Some(doc) = self.editor.document_mut(id) else {
            return;
        };
        doc.set_locked(on);
        self.remember_session();
        self.request_redraw();
    }

    /// 把窗口里的全部标签设为只读（`on`）或恢复，并记入会话。
    pub(in crate::app) fn set_read_only_all(&mut self, on: bool) {
        self.editor.set_all_locked(on);
        self.remember_session();
        self.request_redraw();
    }

    /// 当前文档只读时，在状态栏说明原因；无法打开的文件已在编辑区说明，不重复提示。
    pub(in crate::app) fn announce_readonly(&mut self) {
        if let Some(reason) = self
            .editor
            .active()
            // 尚未读取完成的文档不提示：读取完成后再判断（`loading.rs`）。
            .filter(|d| d.shows_text() && !d.is_pending())
            .and_then(|d| d.unwritable_reason())
        {
            self.flash(reason);
        }
    }

    /// 当前标签的编辑区是否显示文本（不是图片、无法打开的文件或 SVG、Markdown 的预览）。
    pub(in crate::app) fn active_shows_text(&self) -> bool {
        self.editor.active().is_some_and(|d| d.shows_text())
    }

    /// 执行无法打开的文件或空标签页在编辑区中的按钮操作 `action`。
    pub(in crate::app) fn run_placeholder_action(&mut self, action: PlaceholderAction) {
        match action {
            PlaceholderAction::NewNote => {
                self.new_file();
                return;
            }
            PlaceholderAction::OpenFile => {
                self.pick(Pick::Open);
                return;
            }
            PlaceholderAction::QuickOpen => {
                self.run_action(crate::keymap::Action::QuickOpen);
                return;
            }
            PlaceholderAction::BrowseLibrary => {
                self.browse_library();
                return;
            }
            PlaceholderAction::Zhihu => {
                self.run_action(crate::keymap::Action::Zhihu);
                return;
            }
            _ => {}
        }
        let Some(index) = self.editor.active else {
            return;
        };
        // 「更新日志」标签没有对应的文件：重新取回或在浏览器中查看。
        if self.is_release_notes_tab(index) {
            match action {
                PlaceholderAction::Retry => self.reload_release_notes(),
                PlaceholderAction::OpenInBrowser => self.open_release_notes_page(),
                _ => {}
            }
            return;
        }
        let Some(path) = self.editor.documents[index].path.clone() else {
            return;
        };

        match action {
            PlaceholderAction::ShowSource => self.toggle_preview(),
            PlaceholderAction::OpenAsText | PlaceholderAction::Retry => {
                let as_text = action == PlaceholderAction::OpenAsText;
                // 读好后由 `poll_loads` 换入标签并提示只读的原因。
                if self.editor.reopen(index, as_text) {
                    self.load_active_in_background();
                }
            }
            PlaceholderAction::OpenWithDefaultApp => {
                if let Err(e) = system::open_with_default_app(&path) {
                    self.notify(
                        NoticeKind::Error,
                        t!("workspace-open-default-app-failed", error = e.to_string()),
                    );
                }
            }
            PlaceholderAction::Reveal => self.reveal_in_file_manager(&path),
            PlaceholderAction::Unlock => self.show_unlock_dialog(index),
            PlaceholderAction::OpenInBrowser
            | PlaceholderAction::NewNote
            | PlaceholderAction::OpenFile
            | PlaceholderAction::QuickOpen
            | PlaceholderAction::BrowseLibrary
            | PlaceholderAction::Zhihu => {}
        }

        self.relayout();
        self.request_redraw();
    }

    /// 在系统文件管理器中显示 `path`；失败时提示原因。
    pub(in crate::app) fn reveal_in_file_manager(&mut self, path: &Path) {
        if let Err(e) = system::reveal_in_file_manager(path) {
            self.notify(
                NoticeKind::Error,
                t!(
                    "workspace-reveal-failed",
                    action = system::reveal_label(),
                    error = e.to_string()
                ),
            );
        }
    }

    /// 在外部终端中打开 `path`。
    ///
    /// 目录打开它自己，文件打开它所在的目录；`path` 为 `None`（没有选中项，也没有打开的文件）
    /// 时打开工作区的目录，没有工作区时打开环境变量 `HOME` 指定的主目录（未设置时为 `/`）。
    /// 终端程序由配置项 `terminal.external` 指定。基准测量和测试中不启动终端，只记录目录。
    pub(in crate::app) fn open_in_terminal(&mut self, path: Option<&Path>) {
        let dir = match path {
            Some(path) => self.folder_of(path),
            None => match self.editor.root() {
                Some(root) => root.to_path_buf(),
                None => system::home_dir().unwrap_or_else(|| PathBuf::from("/")),
            },
        };
        if self.open_in_builtin_terminal(&dir) {
            return;
        }
        if self.frame.bench.silent() || cfg!(test) {
            self.opened_terminal = Some(dir.clone());
            return;
        }
        if let Err(e) = system::open_terminal(&dir, self.config.external_terminal.as_deref()) {
            let app = self.config.external_terminal.as_deref();
            let app = app.unwrap_or(t!("workspace-terminal-app-fallback"));
            self.notify(
                NoticeKind::Error,
                t!(
                    "workspace-open-app-failed",
                    app = app,
                    error = e.to_string()
                ),
            );
        }
    }

    /// 在标签栏最右端的「⌄」下方弹出标签列表，菜单右端与按钮对齐；选择一项即切换到该标签。
    pub(in crate::app) fn open_tab_list_menu(&mut self) {
        use crate::app::input::context_menu::{MenuButton, MenuTarget, menu_below};
        let Some(list) = self.tabs.list else {
            return;
        };
        let (_, y) = menu_below(list);
        self.open_button_menu(MenuButton::TabList, MenuTarget::TabList, (list.right(), y));
    }

    /// 切换到第 `index` 个文档；它只在其他窗格里打开时先成为前台窗格的标签。下标超出范围时不
    /// 处理。
    pub(in crate::app) fn activate_tab(&mut self, index: usize) {
        if index >= self.editor.documents.len() {
            return;
        }
        let index = self.editor.bring(index);

        if self.editor.active != Some(index) {
            self.auto_save_active();
        }
        self.editor.active = Some(index);
        self.load_active_in_background();
        self.make_room_for_editor();
        self.focus = Focus::Editor;
        self.note_recent_file();
        self.relayout();
        self.reveal_active();
        self.prepare_previews_after_switch(None);
        self.request_redraw();
    }

    /// 返回选中的标签，按标签顺序排列：多选时是 `TabBar::marked` 中仍然打开的标签，否则只含当前
    /// 标签；没有标签时为空。
    pub(crate) fn tab_selection(&self) -> Vec<DocumentId> {
        let active = self.editor.active().map(|d| d.id);
        let marked = &self.tabs.marked;
        if marked.len() > 1 && active.is_some_and(|a| marked.contains(&a)) {
            return self
                .editor
                .documents
                .iter()
                .map(|d| d.id)
                .filter(|id| marked.contains(id))
                .collect();
        }
        active.into_iter().collect()
    }

    /// 是否选中了不止一个标签。
    pub(crate) fn tabs_multi_selected(&self) -> bool {
        self.tab_selection().len() > 1
    }

    /// 把第 `index` 个标签加入或移出选区（`⌘` 单击）；加入时切到它，移出的是当前标签时切到选区里
    /// 剩下的最后一个。
    ///
    /// 只剩一个时不移出。
    pub(in crate::app) fn toggle_tab_selected(&mut self, index: usize) {
        let Some(id) = self.editor.documents.get(index).map(|d| d.id) else {
            return;
        };
        let mut marked = self.tab_selection();
        self.tabs.anchor = Some(id);
        if let Some(at) = marked.iter().position(|m| *m == id) {
            if marked.len() == 1 {
                return;
            }
            marked.remove(at);
            let active = self.editor.active().map(|d| d.id);
            let next = marked.last().copied();
            self.tabs.marked = marked;
            if active == Some(id)
                && let Some(next) = next.and_then(|n| self.editor.index_of(n))
            {
                self.activate_tab(next);
            }
        } else {
            marked.push(id);
            self.tabs.marked = marked;
            self.activate_tab(index);
        }
        self.request_redraw();
    }

    /// 选中从扩展选区的起点（没有时是当前标签）到第 `index` 个之间的标签（`⇧` 单击），切到第
    /// `index` 个。
    pub(in crate::app) fn select_tab_range(&mut self, index: usize) {
        let docs = &self.editor.documents;
        if index >= docs.len() {
            return;
        }
        let from = self
            .tabs
            .anchor
            .and_then(|a| self.editor.index_of(a))
            .or(self.editor.active)
            .unwrap_or(index);
        self.tabs.anchor = Some(docs[from].id);
        self.tabs.marked = docs[from.min(index)..=from.max(index)]
            .iter()
            .map(|d| d.id)
            .collect();
        self.activate_tab(index);
    }

    /// 新建未命名笔记，直接在排版视图里放好光标；写作工作区下优先在当前目录建文件并替换可复用标签。
    pub(in crate::app) fn new_file(&mut self) {
        if self.writing_workspace()
            && let Some(dir) = self.current_note_dir()
            && self.create_note_in_dir(dir, false)
        {
            return;
        }
        self.auto_save_active();
        let replace_here = self.writing_workspace()
            || self
                .editor
                .active()
                .is_some_and(|d| d.reading == Some(plinth_editor::Reading::NewTab));
        let replaceable = replace_here
            .then(|| self.replaceable_active_tab())
            .flatten();
        let count = self.editor.tab_count();
        let index = self.editor.new_untitled_note();
        if let Some((old_idx, _)) = replaceable
            && self.editor.tab_count() > count
        {
            self.replace_preview_tab(old_idx, index);
        }
        self.focus = Focus::Editor;
        self.relayout();
        if self.markdown_live() {
            self.start_live_editing();
            self.reset_blink();
        }
        self.request_redraw();
    }

    /// 按纯 `.md` 模板内容新建未命名笔记。
    pub(in crate::app) fn new_file_from_template(&mut self, content: &str) {
        self.auto_save_active();
        let replaceable = self
            .writing_workspace()
            .then(|| self.replaceable_active_tab())
            .flatten();
        let count = self.editor.tab_count();
        let index = self.editor.new_untitled_note();
        if let Some((old_idx, _)) = replaceable
            && self.editor.tab_count() > count
        {
            self.replace_preview_tab(old_idx, index);
        }
        if !content.is_empty() {
            self.run_source_edit(plinth_editor::Command::Insert(content.to_owned()));
            if let Some(doc) = self.editor.active_mut() {
                doc.selection = plinth_core::Selection::point(0);
                doc.history.seal();
            }
        }
        self.focus = Focus::Editor;
        self.relayout();
        if self.markdown_live() {
            self.start_live_editing();
            self.reset_blink();
        }
        self.request_redraw();
    }

    /// 返回新建笔记应落入的目录：正在浏览书库子目录时取该子目录，否则取当前文档所在的
    /// 工作区子目录，最后回退到工作区根目录；无工作区时返回 `None`。
    pub(in crate::app) fn current_note_dir(&self) -> Option<PathBuf> {
        let root = self.editor.root()?;
        let root_canon =
            plinth_config::files::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
        if self.library_shown()
            && let Some(folder) = self.library.folder.as_deref()
        {
            let folder_canon =
                plinth_config::files::canonicalize(folder).unwrap_or_else(|_| folder.to_path_buf());
            if folder_canon.starts_with(&root_canon) {
                return Some(folder_canon);
            }
        }
        if let Some(dir) = self
            .editor
            .active()
            .and_then(|doc| doc.path.as_deref())
            .and_then(Path::parent)
        {
            let dir_canon =
                plinth_config::files::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
            if dir_canon.starts_with(&root_canon) {
                return Some(dir_canon);
            }
        }
        if let Some(ws) = self.editor.workspace.as_ref() {
            let dir = ws.target_dir();
            let dir_canon =
                plinth_config::files::canonicalize(&dir).unwrap_or_else(|_| dir.clone());
            if dir_canon.starts_with(&root_canon) {
                return Some(dir_canon);
            }
        }
        Some(root_canon)
    }

    /// 直接在 `dir` 中创建一篇空笔记（`untitled.md` / `untitled-2.md` …）并在编辑区打开；
    /// `new_tab` 为 `true` 时保留已有标签页并新建标签页。
    pub(in crate::app) fn create_note_in_dir(&mut self, dir: PathBuf, new_tab: bool) -> bool {
        let Some(root) = self.editor.root().map(Path::to_path_buf) else {
            return false;
        };
        let created = (|| {
            let root = plinth_config::files::canonicalize(&root)?;
            let dir = plinth_config::files::canonicalize(&dir)?;
            if !dir.starts_with(&root) {
                return Err(io::Error::from(io::ErrorKind::PermissionDenied));
            }
            for n in 1..=1000 {
                let name = if n == 1 {
                    "untitled.md".to_owned()
                } else {
                    format!("untitled-{n}.md")
                };
                match plinth_editor::create_at(&root, &dir, &name, EntryKind::File, &[]) {
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                    result => return result,
                }
            }
            Err(io::Error::from(io::ErrorKind::AlreadyExists))
        })();
        match created {
            Ok(path) => {
                if let Some(ws) = &mut self.editor.workspace {
                    ws.created(&path);
                }
                self.picker_touched(vec![path.clone()]);
                self.library_paths_changed(false, std::slice::from_ref(&path));
                self.open_then_with(&path, false, new_tab, |app| {
                    if app.markdown_live() {
                        app.start_live_editing();
                        app.reset_blink();
                    }
                });
                true
            }
            Err(error) => {
                self.flash(t!(
                    "workspace-library-create-failed",
                    error = error.to_string()
                ));
                false
            }
        }
    }

    /// 打开一个新的空标签页（不新建磁盘文件，由编辑区显示快捷入口）。
    pub(in crate::app) fn new_tab(&mut self) {
        self.auto_save_active();
        self.editor.new_empty_tab(t!("workspace-new-tab"));
        self.focus = Focus::Editor;
        self.relayout();
        self.prepare_previews_after_switch(None);
        self.request_redraw();
    }

    /// 循环切换标签：`forward` 为 `true` 时切到下一个，否则切到上一个；到两端后绕回。
    pub(in crate::app) fn cycle_tab(&mut self, forward: bool) {
        let n = self.editor.tab_count();

        if n > 0 {
            let current = self.editor.active.unwrap_or(0);
            self.activate_tab(if forward {
                (current + 1) % n
            } else {
                (current + n - 1) % n
            });
        }
    }

    /// 保存当前文档（`⌘S`）。
    ///
    /// 未命名的文档弹出「另存为」面板；开启了「保存时格式化」时先格式化再保存。
    pub(in crate::app) fn save_active(&mut self) {
        let Some(doc) = self.editor.active() else {
            return;
        };
        let id = doc.id;

        if doc.title.is_some() {
            // 格式化工具的输出标签只用于查看，不可保存。
            if let Some(reason) = doc.unwritable_reason() {
                self.flash(reason);
            }
        } else if doc.path.is_none() {
            self.pick(Pick::SaveAs(id));
        } else if !self.confirm_overwrite(id) {
            self.save_by_id(id);
        }
    }

    pub(in crate::app) fn save_all(&mut self) {
        if self.disk.save_all.is_some()
            || !self.disk.save_all_drafts.is_empty()
            || self.closing.continuation.is_some()
        {
            return;
        }
        let mut batch = SaveBatch::default();
        for doc in self
            .editor
            .documents
            .iter()
            .filter(|doc| doc.is_dirty() && doc.unwritable_reason().is_none())
        {
            if doc.path.is_some() {
                batch.files.push_back(doc.id);
            } else if self.window.handle.is_some() {
                self.disk.save_all_drafts.push_back(doc.id);
            }
        }
        self.disk.save_all = Some(batch);
        self.advance_save_all();
    }

    pub(in crate::app) fn advance_save_all(&mut self) {
        // Tests and some hosts complete a save inline. Taking the batch keeps its position through
        // callbacks that could otherwise reenter this loop.
        let Some(mut batch) = self.disk.save_all.take() else {
            return;
        };
        loop {
            if !self.disk.saves.running.is_empty() || self.overlays.alert.is_some() {
                self.disk.save_all = Some(batch);
                return;
            }
            let Some(id) = batch.files.pop_front() else {
                break;
            };
            let Some(doc) = self.editor.document_mut(id).filter(|doc| {
                doc.path.is_some() && doc.is_dirty() && doc.unwritable_reason().is_none()
            }) else {
                continue;
            };
            if doc.check_overwrite() {
                batch.conflicts += 1;
            } else {
                self.save_by_id(id);
            }
        }
        if batch.conflicts > 0 {
            self.notify(
                NoticeKind::Warning,
                t!("workspace-save-all-conflicts", count = batch.conflicts),
            );
        }
        self.pick_next_draft();
    }

    fn pick_next_draft(&mut self) {
        while let Some(&id) = self.disk.save_all_drafts.front() {
            if self
                .editor
                .document(id)
                .is_some_and(|doc| doc.path.is_none() && doc.is_dirty())
            {
                self.pick(Pick::SaveAs(id));
                return;
            }
            self.disk.save_all_drafts.pop_front();
        }
    }

    /// 保存有路径的文档 `id`。
    ///
    /// 不检查磁盘冲突，调用方已确认可以覆盖。
    pub(in crate::app) fn save_by_id(&mut self, id: DocumentId) {
        self.write_document_with(id, None, false, true);
    }

    /// 返回当前生效的自动保存模式：未显式配置时默认在停止输入后自动保存。
    pub(crate) fn effective_auto_save(&self) -> AutoSave {
        self.config.auto_save.unwrap_or(AutoSave::AfterDelay)
    }

    /// 事件循环空闲时调用：焦点离开编辑区（例如切到终端）时保存当前文档；「停止输入后」时，有
    /// 修改的文档在最后一次修改 [`AUTO_SAVE_DELAY`] 之后保存。返回下一次需要调用的时刻。
    pub(in crate::app) fn auto_save_tick(&mut self, now: Instant) -> Option<Instant> {
        if self.frame.bench.silent() {
            return None;
        }
        // 查找条和跳转条在编辑区之内，不算离开。
        let left = self.auto_save_watch.focus == Some(Focus::Editor)
            && !matches!(
                self.focus,
                Focus::Editor | Focus::Search | Focus::Replace | Focus::Prompt
            );
        self.auto_save_watch.focus = Some(self.focus);
        if left {
            self.auto_save_active();
        }

        let writing = self.writing_workspace();
        let auto_save = self.effective_auto_save();
        let watch = &mut self.auto_save_watch;
        if auto_save != AutoSave::AfterDelay {
            watch.due = None;
            return None;
        }
        let dirty: Vec<(DocumentId, u64)> = (self.editor.documents.iter())
            .filter(|doc| doc.is_dirty() && !doc.in_conflict())
            .filter(|doc| !writing || doc.path.is_some())
            .map(|doc| (doc.id, doc.revision))
            .collect();
        // 保存过而没有保存成功的（只读、已删除、没有路径）不每隔一段时间重试，再修改后再保存。
        if dirty.is_empty() || dirty == watch.tried {
            watch.due = None;
            return None;
        }
        let due = watch.due.as_ref().and_then(|(seen, at)| {
            let same = *seen == dirty
                || (writing && seen.iter().map(|d| d.0).eq(dirty.iter().map(|d| d.0)));
            same.then_some(*at)
        });
        match due {
            Some(at) if now < at => Some(at),
            Some(_) => {
                let ids: Vec<DocumentId> = dirty.iter().map(|&(id, _)| id).collect();
                watch.due = None;
                watch.tried = dirty;
                self.auto_save(&ids);
                None
            }
            _ => {
                let at = now + AUTO_SAVE_DELAY;
                watch.due = Some((dirty, at));
                Some(at)
            }
        }
    }

    /// 开启「自动保存」时，在切换离开之前保存当前文档。
    pub(super) fn auto_save_active(&mut self) {
        if let Some(id) = self.editor.active().map(|d| d.id) {
            self.auto_save(&[id]);
        }
    }

    /// 开启「自动保存」时，保存 `ids` 中有修改的文档。
    ///
    /// 只保存有路径且可写的文档，跳过几种情况：不格式化，因为用户不在操作，不应产生额外改动；正在
    /// 格式化的文档，格式化结果返回时会修改内容；磁盘上已被其他程序修改的文档，避免未经提示覆盖；
    /// 窗口上有提示框时也不保存，提示框会使窗口失去焦点，用户随后点「不保存」就不再有效。保存成功
    /// 时不提示，失败时仍然提示。
    pub(in crate::app) fn auto_save(&mut self, ids: &[DocumentId]) {
        if self.effective_auto_save() == AutoSave::Off {
            return;
        }
        #[cfg(target_os = "macos")]
        if self
            .window
            .handle
            .as_deref()
            .is_some_and(crate::macos::has_sheet)
        {
            return;
        }
        for &id in ids {
            let Some(doc) = self.editor.document(id) else {
                continue;
            };
            let candidate =
                doc.is_dirty() && doc.title.is_none() && doc.unwritable_reason().is_none();
            // 文件已从磁盘上删除：不自动写回，改为提示一次重新创建的方法；文件恢复后被再次删除时
            // 重新提示。
            if candidate && doc.deleted_on_disk() {
                if self.deleted_told.insert(id) {
                    let name = doc.name().into_owned();
                    let message = match crate::keymap::shortcut(crate::keymap::Action::Save) {
                        Some(key) => t!("workspace-deleted-on-disk-key", name = name, key = key),
                        None => t!("workspace-deleted-on-disk", name = name),
                    };
                    self.notify(NoticeKind::Warning, message);
                }
                continue;
            }
            self.deleted_told.remove(&id);
            if candidate && doc.can_save_quietly() {
                self.write_document_with(id, None, true, true);
            }
        }
    }

    /// 返回是否保存成功：保存标签 `id`（给出 `to` 时另存为到该路径），并在状态栏提示结果。
    ///
    /// 另存为会产生新文件，文件树和 `⌘P` 的文件表随之更新。
    pub(in crate::app) fn save_document(&mut self, id: DocumentId, to: Option<PathBuf>) -> bool {
        self.write_document(id, to, false)
    }

    /// 返回是否保存成功；行为与 [`App::save_document`] 相同，但 `quiet` 为 `true` 时保存成功
    /// 不提示。
    pub(in crate::app) fn write_document(
        &mut self,
        id: DocumentId,
        to: Option<PathBuf>,
        quiet: bool,
    ) -> bool {
        self.write_document_with(id, to, quiet, false)
    }

    /// 返回是否保存成功；行为与 [`App::write_document`] 相同，但 `background` 为 `true` 时在后台
    /// 写出（见 `background_save.rs`），返回值表示是否已经开始写，保存结果在完成后再提示。
    ///
    /// 只有 `⌘S` 和自动保存使用后台写出：其他保存随后要关闭、提交，必须等写完。
    pub(in crate::app) fn write_document_with(
        &mut self,
        id: DocumentId,
        to: Option<PathBuf>,
        quiet: bool,
        background: bool,
    ) -> bool {
        // 后台还在存上一次：需要在后台再存的，等这次存完再存一次；需要马上存的，先等这次保存完成，
        // 两次写入不会先后颠倒。
        if self.saving(id) {
            if background && to.is_none() {
                self.disk.saves.again.insert(id, quiet);
                return true;
            }
            self.wait_for_save(id);
        }
        // 另存为到已在其他标签中打开的文件时，两个标签对应同一个文件，但内容各自独立，
        // 先保存哪一个都会覆盖另一个的内容。因此对方有未保存的修改时不保存；对方没有修改时
        // 关闭对方的标签，内容以本次保存的为准。
        let to = to.map(|path| plinth_editor::canonical_path(&path));
        let other = to.as_ref().and_then(|path| {
            self.editor
                .documents
                .iter()
                .find(|d| d.id != id && d.path.as_ref() == Some(path))
                .map(|d| (d.id, d.is_dirty()))
        });
        if let Some((_, true)) = other {
            let name = to
                .as_deref()
                .map(plinth_editor::display_name)
                .unwrap_or_default();
            self.notify(
                NoticeKind::Error,
                t!("workspace-save-as-dirty-elsewhere", name = name),
            );
            return false;
        }

        let Some(doc) = self.editor.document(id) else {
            return false;
        };
        let layout = self.editor.root().and_then(|root| {
            let path = to.as_deref().or(doc.path.as_deref())?;
            let layout = plinth_config::WorkspaceLayout::new(root);
            layout.normalize_relative(path)?;
            Some(layout)
        });
        let lock = match layout.as_ref().map(|layout| layout.try_acquire_lock()) {
            Some(Ok(Some(lock))) => Some(lock),
            Some(Ok(None)) => {
                self.notify(NoticeKind::Warning, t!("workspace-save-locked"));
                return false;
            }
            Some(Err(error)) => {
                let name = doc.name().into_owned();
                self.save_failed(id, &name, &error);
                return false;
            }
            None => None,
        };
        let Some(doc) = self.editor.document_mut(id) else {
            return false;
        };
        let saved_as = to.is_some();
        // 所有保存都经过这里：磁盘上的文件已被其他程序修改、用户还没选择保留哪一边时不写，
        // 切到该标签，由冲突卡片决定。关闭时选「保存」、保存时格式化期间才发现冲突，都在这里拦下。
        if !saved_as && doc.check_overwrite() {
            drop(lock);
            let name = doc.name().into_owned();
            if let Some(index) = self.editor.index_of(id) {
                self.activate_tab(index);
            }
            self.notify(
                NoticeKind::Error,
                t!("workspace-save-conflict", name = name),
            );
            return false;
        }
        let Some(doc) = self.editor.document_mut(id) else {
            return false;
        };
        doc.tidy_for_save(to.as_deref(), quiet);
        let Some(doc) = self.editor.document_mut(id) else {
            return false;
        };
        let edited = doc.is_dirty();
        if background && to.is_none() {
            match doc.begin_save() {
                Ok(Some(job)) => {
                    self.save_in_background(id, job, quiet, edited, lock);
                    return true;
                }
                Ok(None) => {}
                Err(e) => {
                    let name = doc.name().into_owned();
                    self.notify(
                        NoticeKind::Error,
                        t!("workspace-save-failed", name = name, error = e.to_string()),
                    );
                    return false;
                }
            }
        }
        let result = match to {
            Some(path) => doc.save_as(path),
            None => doc.save(),
        };
        let name = doc.name().into_owned();

        match result {
            Ok(()) => {
                self.save_document_attribution(id, lock.as_ref());
                drop(lock);
                self.mark_document_saved(id);
                if !quiet && !self.writing_workspace() {
                    self.flash(t!("workspace-saved", name = name));
                }
                self.note_edit_saved(id, edited);
                if saved_as {
                    if let Some((other, _)) = other {
                        self.close_documents(&[other]);
                    }
                    let path = self.editor.document(id).and_then(|d| d.path.clone());
                    if let (Some(ws), Some(path)) = (&mut self.editor.workspace, &path) {
                        ws.refresh_paths(std::slice::from_ref(path));
                    }
                    self.picker_touched(path.into_iter().collect());
                }
                self.request_redraw();
                true
            }
            // 另存为的新位置不以管理员身份重试：那是用户刚选的地方，可以换一个。
            Err(e) if saved_as => {
                self.notify(
                    NoticeKind::Error,
                    t!("workspace-save-failed", name = name, error = e.to_string()),
                );
                false
            }
            Err(e) => {
                self.save_failed(id, &name, &e);
                false
            }
        }
    }

    /// 另存为沿用已有文件名，未命名的笔记默认加上 `.md`。
    pub(in crate::app) fn save_as_name(&self, id: DocumentId) -> String {
        self.editor.document(id).map_or_else(
            || "untitled.txt".into(),
            |doc| {
                if doc.path.is_none()
                    && doc.preview_kind() == Some(plinth_editor::PreviewKind::Markdown)
                {
                    "untitled.md".into()
                } else {
                    doc.name().into_owned()
                }
            },
        )
    }

    /// 选择面板打不开：按取消处理，并说明原因；没有门户（`error` 为 `None`）时说明替代的办法。
    #[cfg(all(unix, not(target_os = "macos")))]
    pub(in crate::app) fn pick_failed(&mut self, kind: Pick, error: Option<&str>) {
        self.on_picked(kind, None);
        self.notify(
            NoticeKind::Error,
            match error {
                Some(error) => t!("workspace-picker-failed", error = error),
                None => t!("workspace-picker-unavailable").to_owned(),
            },
        );
    }

    /// 处理系统面板的选择结果：`path` 为选中的路径，用户取消时为 `None`。
    pub(in crate::app) fn on_picked(&mut self, kind: Pick, path: Option<PathBuf>) {
        // 关闭流程中的「保存」在等待这次另存为：保存成功后继续处理剩下的文档；
        // 取消或保存失败时放弃整个关闭。
        let continuation = match kind {
            Pick::SaveAs(_) => self.closing.continuation.take(),
            #[cfg(not(target_arch = "wasm32"))]
            Pick::InstallTheme | Pick::AddSyncFolder | Pick::Export(..) | Pick::Import(..) => None,
            Pick::Open
            | Pick::OpenFolder
            | Pick::AddFolder
            | Pick::InsertImage(_)
            | Pick::ReplaceImage(..)
            | Pick::AttachFile(_) => None,
        };

        let batch_draft =
            matches!(kind, Pick::SaveAs(id) if self.disk.save_all_drafts.front() == Some(&id));
        let Some(path) = path else {
            if batch_draft {
                self.disk.save_all_drafts.clear();
            }
            return;
        };

        match kind {
            Pick::Open => {
                self.open_path(&path);
                self.note_opened_file(&path);
            }
            Pick::OpenFolder => self.open_path(&path),
            #[cfg(not(target_arch = "wasm32"))]
            Pick::InstallTheme => self.install_theme_file(&path),
            #[cfg(not(target_arch = "wasm32"))]
            Pick::AddSyncFolder => self.add_sync_folder(&path),
            Pick::AddFolder => self.add_folder(&path),
            Pick::InsertImage(id) | Pick::AttachFile(id) => {
                if self.editor.active().is_none_or(|d| d.id != id) {
                    let Some(index) = self.editor.documents.iter().position(|d| d.id == id) else {
                        return;
                    };
                    self.activate_tab(index);
                }
                self.focus = Focus::Editor;
                if self.markdown_live() {
                    self.start_live_editing();
                }
                self.insert_picked_file(&path);
                if self.markdown_live() {
                    self.finish_live_edit();
                }
            }
            Pick::ReplaceImage(id, expected_rev, start, end) => {
                self.replace_picked_image(id, expected_rev, start, end, &path);
            }
            Pick::SaveAs(id) => {
                let saved = self.save_document(id, Some(path));
                if saved && let Some(prompt) = continuation {
                    self.save_then_close(prompt);
                }
                if batch_draft {
                    if saved {
                        self.disk.save_all_drafts.pop_front();
                        self.pick_next_draft();
                    } else {
                        self.disk.save_all_drafts.clear();
                    }
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            Pick::Export(format, id) => {
                self.finish_export(format, id, path);
            }
            #[cfg(not(target_arch = "wasm32"))]
            Pick::Import(format) => {
                self.finish_import(format, path);
            }
        }

        self.request_redraw();
    }

    /// 窗口重新获得焦点时检查外部修改。
    ///
    /// 所有已打开的文档都与磁盘比对，因为不在已打开目录中的文件不受监视。目录处于监视状态时，
    /// 文件树和 `⌘P` 的文件表已经保持最新；没有监视（启动监视失败）时，重读文件树，并让
    /// `⌘P` 的文件表在下次使用时于后台重新遍历。
    pub(in crate::app) fn check_disk(&mut self) {
        self.sync_documents(|_| true);
        self.preview.markdown.images.evict_changed_local();
        let live = self
            .disk
            .watcher
            .as_ref()
            .is_some_and(plinth_editor::Watcher::reliable);

        if !live {
            if self.library_shown() {
                self.refresh_library();
            }
            self.invalidate_flat_notes();
            if let Some(ws) = self.editor.workspace.as_mut() {
                ws.refresh();
            }
            self.overlays.picker.stale = true;
        }

        self.relayout();
        self.clamp_scroll();
        self.request_redraw();
    }
}
