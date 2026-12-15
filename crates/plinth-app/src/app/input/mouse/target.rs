//! 鼠标位置的目标判断：点击与悬停共用的目标判断、悬停高亮和指针样式。

use super::*;

impl App {
    /// 返回窗口坐标 (`x`, `y`)（逻辑像素）处最上层的可交互目标。
    ///
    /// 悬停（[`App::hover_at`]）与左键按下（[`App::on_mouse_down`]）都以此为准。判断顺序与绘制
    /// 层次相反，上层的部件先判断；顺序只在此处定义，新增部件只需在此处放到正确的位置。
    ///
    /// 只依据位置，不区分按键；设置浮层、右键和中键由调用方先行处理。
    pub(in crate::app) fn library_card_at_pointer(&self) -> Option<usize> {
        match self.target_at(self.pointer.mouse.0, self.pointer.mouse.1) {
            Target::Library(crate::app::workspace::library::LibraryTarget::Card(index)) => {
                Some(index)
            }
            _ => None,
        }
    }

    pub(super) fn target_at(&self, x: f32, y: f32) -> Target {
        let l = &self.layout;
        // 窗口最外圈的细边用于改变窗口大小，位于所有部件之上；窗口按钮位于顶栏右端。
        if let Some(direction) = self.resize_edge_at(x, y) {
            return Target::ResizeEdge(direction);
        }
        if let Some(control) = self.window_control_at(x, y) {
            return Target::WindowControl(control);
        }
        // 链接地址的补全列表浮在文字上。
        if let Some(card) = self.hits.suggest_card
            && card.contains(x, y)
        {
            return hit(&self.hits.suggest, x, y).map_or(Target::Blocked, Target::Suggest);
        }
        if let Some(card) = self.hits.selection_card
            && card.contains(x, y)
        {
            let tool = hit(&self.hits.selection_tools, x, y);
            return tool.map_or(Target::Blocked, Target::SelectionTool);
        }
        // 浮于编辑区之上的提示条：只响应其中的按钮，卡片的其余区域遮挡下方的部件。
        if self.hits.notice_button.is_some_and(|b| b.contains(x, y)) {
            return Target::NoticeButton;
        }
        if self
            .hits
            .notice_card
            .is_some_and(|card| card.contains(x, y))
        {
            return Target::Blocked;
        }
        if let Some((card, buttons)) = &self.hits.conflict_card
            && card.contains(x, y)
        {
            return buttons
                .iter()
                .find(|(rect, _)| rect.contains(x, y))
                .map_or(Target::Blocked, |&(_, action)| Target::Conflict(action));
        }
        // 快速打开面板位于编辑区和侧栏之上。
        if self.overlays.picker.open && (l.picker.contains(x, y) || self.property_input_at(x, y)) {
            if let Some((list, content)) = self.picker_scrollbar()
                && list.contains(x, y)
                && x >= list.right() - SCROLLBAR_HIT
                && let Some(thumb) = scrollbar_thumb(list, self.overlays.picker.scroll, content)
            {
                let grab = thumb_grab(y, thumb.y, thumb.h);
                return Target::Scrollbar(Scrollbar::Picker, grab);
            }
            return Target::Picker;
        }
        if self.hits.tree_more.is_some_and(|more| more.contains(x, y)) {
            return Target::TreeMore;
        }
        // 搜索结果列表的滚动条位于行的右端，先于行判断。显示全名的那一行覆盖在滚动条
        // 之上：鼠标移到这一行的右端时全名保持显示，按下作用于这一行。
        let over_result_row = self.over_result_overflow_row(y);
        let side = |bar| matches!(bar, Scrollbar::Panel | Scrollbar::Outline);
        if let Some((bar, grab)) = self.scrollbar_at(x, y).filter(|(bar, _)| side(*bar))
            && !(over_result_row && bar == Scrollbar::Panel)
        {
            return Target::Scrollbar(bar, grab);
        }
        // 大纲标题行的上沿跨在文件树和大纲之间，先于两者判定。
        if self.outline_divider().contains(x, y) {
            return Target::OutlineDivider;
        }
        if let Some(hover) = self.panel_hover_at(x, y) {
            return Target::Panel(hover);
        }
        // 跳转条绘制在查找条之上（窄窗口中两者会重叠）；正在输入名称的行位于文件树中。
        if (self.bars.goto_input.is_some() && self.prompt_bar().contains(x, y))
            || self.name_input_rect().is_some_and(|r| r.contains(x, y))
        {
            return Target::Prompt;
        }
        if l.search.contains(x, y) {
            return Target::Search;
        }
        // 名称显示不全而展开的行（文件树）覆盖在分隔条上，该行优先；
        // 其余各行仍可拖动分隔条。
        let over_row = self.over_tree_overflow_row(y);
        let over_any = over_row || over_result_row;
        if self.panels.sidebar.visible && !over_any && l.splitter.contains(x, y) {
            return Target::Splitter;
        }
        if let Some(tool) = hit(&self.hits.tree_tools, x, y) {
            return Target::TreeTool(tool);
        }
        if self.hits.project.contains(x, y) {
            return Target::ProjectName;
        }
        if l.app_menu_button.contains(x, y) {
            return Target::AppMenuButton;
        }
        if self.sidebar_button_shown() && l.sidebar_button.contains(x, y) {
            return Target::SidebarButton;
        }
        if let Some(index) = self
            .hits
            .workspace_history
            .iter()
            .position(|r| r.contains(x, y))
        {
            return Target::WorkspaceHistory(index == 1);
        }
        if self.hits.document_title.contains(x, y) {
            return Target::Blocked;
        }
        if self.hits.focus_mode.contains(x, y) {
            return Target::FocusMode;
        }
        if self.tabs.new_tab.contains(x, y) {
            return Target::NewTab;
        }
        if self.tabs.list.is_some_and(|r| r.contains(x, y)) {
            return Target::TabList;
        }
        // 切换到不可预览的文件后，三段切换收起的动画过程中不响应点击。
        if l.preview.contains(x, y) && self.preview_switch_available() {
            use plinth_editor::PreviewMode::*;
            let segments = crate::layout::preview_segments(l.preview);
            // 按钮之间的空隙归属于距离较近的一段，否则点击空隙时没有响应。
            let gap = |s: &plinth_render::Rect| (s.x - x).max(x - s.right()).max(0.0);
            let at = (0..3)
                .min_by(|&a, &b| gap(&segments[a]).total_cmp(&gap(&segments[b])))
                .unwrap_or(0);
            return Target::Preview([Source, Split, Preview][at]);
        }
        // 切换到非网页文件后，按钮收起的动画过程中不响应点击。
        if l.browser.contains(x, y) && self.browser_page().is_some() {
            return Target::Browser;
        }
        // 关闭终端模块后，按钮收起的动画过程中不响应点击。
        if l.terminal_button.contains(x, y) && self.terminal_enabled() {
            return Target::TerminalButton;
        }
        if l.settings_button.contains(x, y) {
            return Target::SettingsButton;
        }
        if let Some((index, on_close)) = self.tab_at(x, y) {
            return Target::Tab(index, on_close);
        }
        // 展开的行覆盖文件树的滚动条，鼠标进入滚动条时该行不收起。
        if let Some((bar, grab)) = self
            .scrollbar_at(x, y)
            .filter(|(bar, _)| !(over_row && *bar == Scrollbar::Tree))
        {
            return Target::Scrollbar(bar, grab);
        }
        if l.minimap.contains(x, y) {
            return Target::Minimap;
        }
        if let Some(index) = hit(&self.hits.crumbs, x, y) {
            return Target::Crumb(index);
        }
        if let Some(item) = hit(&self.hits.status, x, y) {
            return Target::Status(item);
        }
        // 终端面板位于右侧时，其标签栏和分隔间距位于顶栏所在的行，需要先于「按下拖动窗口」判断。
        if l.terminal_divider.contains(x, y) {
            return Target::TerminalDivider;
        }
        if l.split_divider.contains(x, y) {
            return Target::SplitDivider;
        }
        if let Some(index) = self.pane_divider_at(x, y) {
            return Target::PaneDivider(index);
        }
        if let Some(hit) = hit(&self.hits.terminal, x, y) {
            return Target::TerminalHeader(hit);
        }
        if y < TOP_BAR_END {
            return Target::TitleBar;
        }
        if l.terminal.contains(x, y) {
            if self
                .terminal_tab_list()
                .is_some_and(|list| list.contains(x, y))
            {
                return Target::Blocked;
            }
            return match self.terminal_block_hit(x, y) {
                Some(hit) => Target::TerminalBlock(hit),
                None => Target::Terminal,
            };
        }
        if self.library_home_button().contains(x, y) {
            return Target::Library(crate::app::workspace::library::LibraryTarget::Root);
        }
        if l.tree.contains(x, y) && x < l.tree.x + crate::layout::TREE_ROW_INSET {
            return Target::Blocked;
        }
        if l.tree.contains(x, y) || self.in_tree_overflow(x, y) {
            let row = self.tree_row_at(y);
            if self.notebook_sidebar()
                && l.tree.contains(x, y)
                && let Some(row) = row
                && let Some(entry) = self
                    .editor
                    .workspace
                    .as_ref()
                    .and_then(|ws| ws.rows().get(row))
                && entry.kind == plinth_editor::EntryKind::Dir
            {
                let left = crate::layout::tree_indent_x(
                    l.tree.x,
                    entry.depth + self.tree_depth_offset(),
                    self.panels.tree.scroll_x,
                );
                if (left - 2.0..left + 18.0).contains(&x) {
                    return Target::TreeDisclosure(row);
                }
            }
            return Target::Tree(row);
        }
        if self.library_shown() && l.editor.contains(x, y) {
            return hit(&self.hits.library, x, y).map_or(Target::Blocked, Target::Library);
        }
        if let Some(target) = self.json_at(x, y) {
            return Target::Json(target);
        }
        if let Some(action) = hit(&self.hits.placeholder, x, y) {
            return Target::Placeholder(action);
        }
        if let Some(target) = hit(&self.hits.diff, x, y) {
            return Target::Diff(target);
        }
        if let Some(action) = hit(&self.hits.start, x, y) {
            return Target::Start(action);
        }
        if let Some(row) = self.sticky_at(x, y) {
            return Target::Sticky(row);
        }
        if let Some(line) = self.folded_at(x, y) {
            return Target::Folded(line);
        }
        if let Some(line) = hit(&self.hits.long_lines, x, y) {
            return Target::LongLine(line);
        }
        if self.editor.active.is_some()
            && self.active_shows_text()
            && l.gutter.contains(x, y)
            && y >= l.text.y
        {
            return Target::Gutter;
        }
        // 图片悬停操作浮条优先于调整把手和正文。
        if let Some((image, action)) = self.image_action_at(x, y) {
            return Target::ImageAction(image, action);
        }
        // 图片的把手优先于图片上的链接。
        if self.image_handle_at(x, y).is_some() {
            return Target::ImageHandle;
        }
        // 表格边缘按钮与 `+` 插入热区优先于表格列分隔线拖拽。
        if let Some(link) = self.markdown_link_at(x, y)
            && self.markdown_link_is_control(link)
        {
            return Target::MarkdownLink(link);
        }
        if let Some((block, col)) = self.table_col_resize_at(x, y) {
            return Target::TableColResize(block, col);
        }
        // 可编辑的预览中单击正文链接（含 `#锚点` 与 `[[#标题]]`）用于放置光标编辑文字，按住
        // `⌘`（其他平台为 `Ctrl`）点击才打开或跳转。预览控件与 `[TOC]` 目录项保持直接单击生效。
        if let Some(link) = self.markdown_link_at(x, y)
            && (!self.markdown_live()
                || self.markdown_link_is_control(link)
                || self.markdown_link_is_anchor(link)
                || if cfg!(target_os = "macos") {
                    self.pointer.modifiers.super_key()
                } else {
                    self.pointer.modifiers.control_key()
                })
        {
            return Target::MarkdownLink(link);
        }
        if let Some(image) = self.image_at(x, y) {
            return Target::MarkdownImage(image);
        }
        if let Some(tool) = hit(&self.hits.pdf_tools, x, y) {
            return Target::PdfTool(tool);
        }
        if self.preview.pdf.strip.contains(x, y) {
            let thumb = self
                .hits
                .pdf_thumbs
                .iter()
                .find(|(rect, _)| rect.contains(x, y));
            return thumb.map_or(Target::Blocked, |&(_, to)| Target::PdfThumb(to));
        }
        // 表格或行内链接之外的块级左侧手柄。
        if let Some(handle) = self.block_handle_at(x, y) {
            return Target::BlockHandle(handle);
        }
        // 在预览上按下时选择文字并获得焦点，以便用键盘滚动和复制。可编辑的预览中停在链接上时
        // 记下是哪个链接，用来提示地址。
        if self.preview.markdown.area.contains(x, y) {
            return Target::MarkdownText(self.markdown_link_at(x, y));
        }
        if self.picture_at(x, y) {
            return Target::Picture;
        }
        if l.editor.contains(x, y) && self.editor.active.is_some() {
            return Target::Editor;
        }
        Target::None
    }

    /// 纵坐标 `y` 是否位于正在显示完整名称的行上；该行位于最上层，覆盖分隔条和文件树的滚动条。
    ///
    /// 只有已展开的行优先。沿边缘上下移动到其他行时，该行尚未展开，滚动条正常响应。
    pub(in crate::app) fn over_tree_overflow_row(&self, y: f32) -> bool {
        self.panels
            .tree
            .overflow
            .is_some_and(|(rect, _)| (rect.y..rect.bottom()).contains(&y))
    }

    /// 返回侧栏顶部切换按钮和搜索面板中的悬停目标；不在这些位置时返回 `None`。
    pub(super) fn panel_hover_at(&self, x: f32, y: f32) -> Option<Hover> {
        let sidebar = self.layout.sidebar;

        let spilled = self.in_result_overflow(x, y);
        if sidebar.right() <= 0.0 || !(sidebar.contains(x, y) || spilled) {
            return None;
        }

        if let Some(view) = hit(&self.sidebar_tabs(), x, y) {
            return Some(Hover::ViewTab(view));
        }
        if let Some(target) = self.notebook_sidebar_at(x, y) {
            return Some(Hover::NotebookNav(target));
        }
        // 第二行的项目和分支，三个视图都一样。
        if self.hits.project.contains(x, y) {
            return Some(Hover::ProjectName);
        }

        // 文件视图底部的大纲：按绘制时记下的位置找；分隔条由 `Target::Splitter` 处理。
        if self.layout.outline.contains(x, y) {
            if self.panels.sidebar.visible && self.layout.splitter.contains(x, y) {
                return None;
            }
            return Some(hit(&self.hits.outline, x, y).map_or(Hover::None, Hover::Outline));
        }

        // 面板只负责顶栏以下、分隔条以左的区域；侧栏开关和分隔条由后面的判断处理。写全名的结果行
        // 覆盖在分隔条和滚动条之上，伸出侧栏的那一段同样属于这一行。
        let panel = self.panel_rect();
        let over_overflow = self.over_result_overflow_row(y);
        let on_splitter =
            self.panels.sidebar.visible && self.layout.splitter.contains(x, y) && !over_overflow;
        let in_panel = panel.contains(x, y) || self.in_result_overflow(x, y);

        if !self.panel_shown() || !in_panel || on_splitter {
            return None;
        }

        let parts = self.panel_parts();
        let g = &self.panels.global;

        if let Some(button) = parts.button_at(x, y, g.replace_open) {
            return Some(Hover::Panel(button));
        }

        if parts.results.contains(x, y) || (over_overflow && self.in_result_overflow(x, y)) {
            let index = self.result_row_at(y)?;
            if self.notebook_sidebar() && !g.replace_open {
                return Some(Hover::Result(index));
            }
            let (replace, dismiss) = self.result_actions(index);

            return Some(if dismiss.contains(x, y) {
                Hover::RowAction(index, RowAction::Dismiss)
            } else if replace.is_some_and(|r| r.contains(x, y)) {
                Hover::RowAction(index, RowAction::Replace)
            } else {
                Hover::Result(index)
            });
        }

        Some(Hover::None)
    }

    /// 返回鼠标所在输入框对应的焦点；只考虑正在显示的输入框。
    pub(in crate::app) fn field_at(&self, x: f32, y: f32) -> Option<Focus> {
        let visible = [
            (Focus::Search, self.bars.find.open, &self.bars.find.input),
            (
                Focus::Replace,
                self.bars.find.open && self.bars.find.replace_open,
                &self.bars.find.replace_input,
            ),
        ];
        let prompt = self
            .bars
            .goto_input
            .as_ref()
            .map(|f| (Focus::Prompt, true, f));
        let rename = self.terminal.rename.as_ref().map(|(id, field)| {
            let shown = self.hits.terminal.iter().any(|(rect, hit)| {
                matches!(hit, crate::app::terminal::HeaderHit::Tab(index)
                    if rect.contains(x, y)
                        && self.terminal.tabs.get(*index).is_some_and(|tab| tab.id == *id))
            });
            (Focus::TerminalRename, shown, field)
        });
        let terminal_find =
            (self.terminal.find.as_ref()).map(|f| (Focus::TerminalFind, true, &f.field));
        let shown = self.panel_shown();
        let g = &self.panels.global;
        let panel = [
            (Focus::GlobalQuery, shown, &g.query),
            (Focus::GlobalReplace, shown && g.replace_open, &g.replace),
            (Focus::GlobalInclude, shown && g.details_open, &g.include),
            (Focus::GlobalExclude, shown && g.details_open, &g.exclude),
        ];

        visible
            .into_iter()
            .chain(prompt)
            .chain(rename)
            .chain(terminal_find)
            .chain(panel)
            .find(|(_, shown, f)| *shown && f.view.area.contains(x, y))
            .map(|(focus, ..)| focus)
    }
}

/// 窗口中某一点上最上层的可交互目标，见 [`App::target_at`]。
#[derive(Debug, Clone, Copy)]
pub(super) enum Target {
    /// 遮挡下方但此处没有按钮的区域：提示条、卡片的空白处。
    ///
    /// 点击时不做任何操作，也不传给下方的部件。
    Blocked,
    NoticeButton,
    Conflict(crate::app::editor::conflict::ConflictAction),
    /// 快速打开面板内。
    Picker,
    TreeMore,
    /// 滚动条，以及按下时抓住滑块的位置。
    Scrollbar(Scrollbar, f32),
    /// 侧栏中由视图切换、项目名、分支、搜索和提交面板处理的区域，参数为悬停目标。
    Panel(Hover),
    /// PDF 预览缩略图栏中的一页，参数为点击后正文滚动到的位置（逻辑像素）。
    PdfThumb(f32),
    /// PDF 预览右下角工具栏上的按钮。
    PdfTool(crate::app::preview::pdf::PdfTool),
    /// 跳转条，或正在输入名称的行。
    Prompt,
    Search,
    Splitter,
    TreeTool(crate::layout::TreeTool),
    ProjectName,
    AppMenuButton,
    SidebarButton,
    WorkspaceHistory(bool),
    FocusMode,
    Library(crate::app::workspace::library::LibraryTarget),
    Json(crate::app::preview::json::Target),
    NewTab,
    /// 标签栏无法容纳全部标签时显示在最右端的「⌄」。
    TabList,
    /// 标签栏右端「源代码 / 分栏 / 预览」三段切换中的一段。
    Preview(plinth_editor::PreviewMode),
    /// 标签栏右端「在浏览器中打开」。
    Browser,
    /// 顶栏右端的终端面板开关按钮。
    TerminalButton,
    /// 顶栏右端的设置入口按钮。
    SettingsButton,
    /// Markdown 预览中的链接，参数为其在本帧 `links` 中的下标。
    MarkdownLink(usize),
    /// 链接地址补全列表的一行，参数为行号。
    Suggest(usize),
    /// 格式工具栏中的按钮。
    SelectionTool(crate::app::preview::markdown::toolbar::Tool),
    /// Markdown 预览中可以选择文字的区域；参数为鼠标下的链接（可编辑的预览中单击链接放置
    /// 光标，不打开它）。
    MarkdownText(Option<usize>),
    /// 可编辑的预览中图片的把手。
    ImageHandle,
    /// Markdown 表格列的右边界分隔线（块序号，列序号）。
    TableColResize(usize, usize),
    /// Markdown 预览中悬停图片的操作按钮。
    ImageAction(
        crate::app::preview::markdown::resize::ImageAt,
        crate::app::preview::markdown::resize::ImageAction,
    ),
    /// Markdown 预览中的图片主体。
    MarkdownImage(crate::app::preview::markdown::resize::ImageAt),
    /// 可编辑的预览中左侧块级手柄，参数为本帧 `blocks.hits` 下标。
    BlockHandle(usize),
    /// 标签，参数为标签下标与是否位于关闭按钮上。
    Tab(usize, bool),
    /// 状态栏路径中的一段，参数为段号（从 0 起）。
    Crumb(usize),
    /// 状态栏右侧的一项。
    Status(crate::app::StatusItem),
    /// 顶栏空白处，按下后拖动窗口。
    TitleBar,
    /// 应用绘制的标题栏上的窗口按钮。
    WindowControl(WindowControl),
    /// 可拖动以改变窗口大小的边缘，参数为方向。
    ResizeEdge(winit::window::ResizeDirection),
    /// 文件树（含向右展开显示全名的区域），参数为鼠标所在的行。
    Tree(Option<usize>),
    TreeDisclosure(usize),
    Placeholder(crate::app::PlaceholderAction),
    Diff(crate::app::DiffTarget),
    Start(crate::app::StartAction),
    Sticky(crate::app::editor::sticky::StickyRow),
    /// 折叠处，参数为行号（从 0 起）。
    Folded(usize),
    /// 超长行截断说明中的「显示整行」，参数为行号（从 0 起）。
    LongLine(usize),
    /// 行号栏（包含折叠箭头）。
    Gutter,
    Editor,
    /// 图片或 SVG 的预览区域。
    Picture,
    /// 终端面板。
    Terminal,
    /// 编辑区与终端面板之间的间距。
    TerminalDivider,
    /// 文件视图中大纲标题行的上沿。
    OutlineDivider,
    /// 分栏预览中间的分隔线。
    SplitDivider,
    /// 编辑区窗格之间的第几道分隔线。
    PaneDivider(usize),
    /// 编辑区右侧的缩略图。
    Minimap,
    /// 终端面板标签栏上的按钮。
    TerminalHeader(crate::app::terminal::HeaderHit),
    /// 终端中命令块的色带与吸顶的命令行。
    TerminalBlock(crate::app::terminal::BlockHit),
    None,
}
