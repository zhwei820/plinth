//! 工作区：打开的目录与其中的文件。
//!
//! 这一组模块覆盖工作区的全部功能：目录的现场（`session`）、文件树与拖动（`tree`、`TreeState::drag`）、
//! 工具栏收起（`tool_fold`）、两个文件的比较（`compare`）、监视磁盘变化（`watch`）、打开与保存
//! （`loading`、`files`、`background_save`）、标签切换与拖动（`tab_drag`）、快速打开（`picker`）、
//! 最近打开的目录（`recent`）、全局搜索（`global`）和拖入文件（`file_drop`）。

use std::collections::HashMap;

use super::*;

pub(super) mod background_save;
pub(crate) mod cloud;
pub(super) mod compare;
pub(super) mod copying;
pub(super) mod encrypted;
pub(super) mod file_drop;
pub(super) mod files;
pub(crate) mod flat_list;
pub(super) mod folders;
pub(super) mod global;
pub(super) mod history;
pub(crate) mod library;
pub(super) mod loading;
pub(crate) mod note_links;
pub(crate) mod note_search;
pub(crate) mod notebook;
pub(crate) mod outline;
pub(crate) mod panes;
pub(crate) mod picker;
pub(super) mod recent;
#[cfg(not(target_arch = "wasm32"))]
pub(super) mod relink;
pub(super) mod session;
pub(super) mod tab_drag;
pub(crate) mod tab_names;
pub(super) mod tool_fold;
pub(super) mod tree;
pub(super) mod tree_drag;
pub(super) mod tree_label;
pub(super) mod watch;

/// 侧栏文件区域的展示模式：层级目录树或按时间排序的平铺笔记列表。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum SidebarFileMode {
    #[default]
    Tree,
    FlatList,
}

/// 侧栏的界面状态：宽度、是否显示、当前视图，以及显示隐藏和切换视图的过渡。
pub struct Sidebar {
    pub(in crate::app) width: f32,
    /// 侧栏是否应显示；动画进行中取动画的终点。
    pub(in crate::app) visible: bool,
    /// 侧栏是否因窗口缩窄而自动收起，加宽到阈值以上时自动恢复。
    pub(in crate::app) auto_hidden: bool,
    /// 侧栏是否因进入专注模式而自动收起，退出专注模式时自动恢复。
    pub(in crate::app) focus_hidden: bool,
    pub(in crate::app) motion: Option<SidebarMotion>,
    /// 侧栏当前显示文件树还是全局搜索。
    pub(crate) view: SidebarView,
    /// 写作侧栏文件区域当前显示文件树还是平铺笔记列表。
    pub(crate) file_mode: SidebarFileMode,
    /// 切换侧栏视图时，视图切换器中选中的一段从上一个视图滑入：记录上一个视图和动画时钟。
    pub(crate) view_slide: Option<(SidebarView, crate::app::animation::Clock)>,
    pub(crate) navigation: notebook::Navigation,
    pub(crate) flat_notes: flat_list::FlatNotes,
    /// 指针当前是否悬停在侧栏区域内（用于控制底部工作区切换栏的显隐）。
    pub(crate) hovered: bool,
    /// 侧栏底部工作区切换浮栏当前的目标可见态与淡入淡出过渡 `(起点, 终点, 时钟)`。
    pub(crate) footer_shown: bool,
    pub(crate) footer_fade: Option<(f32, f32, crate::app::animation::Clock)>,
    pub(in crate::app) show_hidden_files: bool,
    pub(in crate::app) reverse_name_order: bool,
    pub(in crate::app) sort_by_modified: bool,
    pub(in crate::app) manual_sort: bool,
    pub(in crate::app) manual_orders: HashMap<PathBuf, Vec<String>>,
    pub(in crate::app) quick_open_outline: bool,
    /// Explicit compatibility mode for the original Plinth UI tests.
    #[cfg(test)]
    pub(in crate::app) legacy_chrome: bool,
}

impl Default for Sidebar {
    fn default() -> Self {
        Self {
            width: DEFAULT_PANEL_WIDTH,
            visible: false,
            auto_hidden: false,
            focus_hidden: false,
            motion: None,
            view: SidebarView::Files,
            file_mode: SidebarFileMode::Tree,
            view_slide: None,
            navigation: notebook::Navigation::default(),
            flat_notes: flat_list::FlatNotes::default(),
            hovered: false,
            footer_shown: false,
            footer_fade: None,
            show_hidden_files: false,
            reverse_name_order: false,
            sort_by_modified: false,
            manual_sort: false,
            manual_orders: HashMap::new(),
            quick_open_outline: false,
            #[cfg(test)]
            legacy_chrome: false,
        }
    }
}

/// 与磁盘的同步：目录的监视，以及文件在后台的读取、保存和改动。
pub(crate) struct DiskState {
    /// 已打开目录的文件监视器；目录内的文件被外部修改时发出通知。
    pub(in crate::app) watcher: Option<plinth_editor::Watcher>,
    /// 各个附加目录的文件监视器。
    pub(in crate::app) extra_watchers: Vec<plinth_editor::Watcher>,
    /// 打开的目录属于一组目录，但这个窗口单独打开了它，没有恢复附加的目录。
    pub(in crate::app) solo: bool,
    /// 下一次打开这个目录时单独打开，不恢复它那一组附加的目录。
    pub(in crate::app) open_alone: Option<PathBuf>,
    /// 已收到目录变化通知后，统一处理变化的时刻。
    pub(in crate::app) changes_due: Option<Instant>,
    /// 正在后台重读的、被其他程序修改的文件。
    pub(in crate::app) rereads: workspace::watch::Rereads,
    /// 正在后台保存的大文件。
    pub(in crate::app) saves: workspace::background_save::BackgroundSaves,
    /// 正在后台读取的、刚打开的文件。
    pub(in crate::app) loads: workspace::loading::Loads,
    pub(in crate::app) save_all: Option<workspace::files::SaveBatch>,
    pub(in crate::app) save_all_drafts: std::collections::VecDeque<DocumentId>,
}

/// 本窗口最近关闭的标签、最近切换到的文件和最近使用的命令。
pub(crate) struct History {
    /// 最近切换到的文件，最近的在前。
    ///
    /// 快速打开（`⌘P`）未输入查询时先列出这些文件（当前文件除外），回车即可切回上一个文件。
    pub(in crate::app) files: Vec<PathBuf>,
    /// 命令面板中最近使用的命令，最近的在前；未输入查询时先列出这些命令。
    pub(in crate::app) commands: Vec<crate::keymap::Action>,
    /// 最近关闭的标签（路径和光标位置），⇧⌘T 按关闭的相反顺序重新打开。
    pub(in crate::app) closed: Vec<(PathBuf, usize)>,
}

/// 侧栏及其中的面板：文件树、搜索、大纲，以及文件树中的重命名和拖入。
pub(crate) struct Panels {
    /// 文件树的界面状态。
    pub tree: workspace::tree::TreeState,
    /// 侧栏的界面状态。
    pub sidebar: workspace::Sidebar,
    /// 文件树中正在重命名的项及其输入框；没有时为 `None`。
    pub name_input: Option<NameInput>,
    /// 从文件管理器等来源拖动文件经过窗口时的放置位置；未在拖动时为 `None`。
    pub(in crate::app) file_hover: Option<DropZone>,
    pub(in crate::app) file_hover_directory: bool,
    pub(in crate::app) file_hover_image: bool,
    /// 当前工作区 `.plinth/config.json` 中缓存的 `markdown.imageFolder`。
    pub(crate) project_image_folder: Option<String>,
    /// 侧栏搜索面板的状态。
    pub global: GlobalSearch,
    /// 文件视图底部大纲的状态。
    pub outline: OutlineState,
}
