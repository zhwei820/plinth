//! 输入：键盘和输入法、鼠标、执行键位表里的命令、右键菜单、命令面板。
//!
//! 快捷键与命令面板的内容都来自键位表；鼠标事件按绘制时记下的可点击区域找到目标。

use super::*;

pub(super) mod context_menu;
pub(crate) mod desktop_menu;
pub(super) mod keyboard;
pub(super) mod mouse;
pub(super) mod palette;
pub(super) mod tap;
pub(super) mod touch;

/// 鼠标与修饰键的状态：位置、悬停与拖动的目标、按下时所在的控件。
pub(crate) struct Pointer {
    /// 鼠标悬停的目标。
    pub hover: Hover,
    /// 当前按下的修饰键。
    pub(crate) modifiers: ModifiersState,
    /// 左、右 ⌥ 键是否按下，用于按 `terminal.optionAsMeta` 判断视为 Meta 的一侧；
    /// winit 只在 macOS 上报告左右 ⌥ 的状态。
    pub(in crate::app) option_side: (bool, bool),
    /// 鼠标位置（逻辑像素）。
    pub(in crate::app) mouse: (f32, f32),
    /// 正在进行的鼠标拖动。
    pub(in crate::app) drag: Drag,
    /// 上一次鼠标按下，用于识别连击。
    pub(in crate::app) last_click: Option<Click>,
    /// 上一次在顶栏空白处的按下，用于识别双击。
    pub(in crate::app) title_click: Option<Click>,
    /// 鼠标按下时所在的标签关闭按钮（或中键按下的标签）；松开时仍在同一个标签上才关闭。
    pub(in crate::app) close_pressed: Option<DocumentId>,
    /// 鼠标按下时所在的窗口按钮；松开时仍在同一个按钮上才执行。
    ///
    /// 在按下时就关闭或最小化窗口，松开事件会落到下层窗口：下层窗口的标题栏按钮如果正好在
    /// 这个位置（这类按钮通常在松开时触发），就会被误触发。
    pub(in crate::app) control_pressed: Option<WindowControl>,
    /// 当前的鼠标指针形状。
    pub(in crate::app) cursor_icon: CursorIcon,
    /// 拖选时最近一次因鼠标超出编辑区上下边缘而滚动的时刻，用于按经过的时间计算滚动量
    /// （见 `scroll_while_dragging`）；鼠标不在边缘之外时为 `None`。
    pub(in crate::app) drag_scrolled_at: Option<Instant>,
    /// 鼠标是否在窗口内：移进来时置位，离开窗口时清除。
    pub(in crate::app) cursor_inside: bool,
}

/// 覆盖在界面之上的浮层：右键菜单、快速打开、对话框、提示框和悬停提示。
pub(crate) struct Overlays {
    /// 表单对话框；未打开时为 `None`。
    ///
    /// 打开时覆盖整个窗口，键盘和鼠标事件优先交给对话框处理。
    pub(crate) form_dialog: Option<dialog::FormDialog>,
    /// 窗口内绘制的提示框（平台没有系统提示框时使用，见 `lifecycle/alert.rs`）。
    pub(crate) alert: Option<lifecycle::alert::InAppAlert>,
    /// 快速打开面板与位置浮窗的状态。
    pub picker: workspace::picker::Picker,
    /// 右键菜单的目标和内容，选中一项时据此执行。
    pub context_menu: Option<ContextMenu>,
    /// 系统菜单打开期间，点开该菜单的按钮绘制为按下状态。
    pub menu_button: Option<MenuButton>,
    /// 悬停提示的计时状态。
    pub tooltip: animation::Tooltip,
}

use winit::window::ResizeDirection;

/// 输入法正在组字时的状态（编辑区和输入框分开记录，避免互相覆盖）。
#[derive(Debug, Default)]
pub struct ImeState {
    /// 编辑区中输入法正在组字的文字。
    pub preedit: String,
    /// 输入框中输入法正在组字的文字。
    pub field_preedit: String,
    /// 组字串中光标的 UTF-8 字节位置。
    pub(in crate::app) preedit_cursor: Option<usize>,
    /// 输入法候选框应出现的位置。
    pub(crate) cursor: Option<plinth_render::Rect>,
    pub(in crate::app) last_area: Option<plinth_render::Rect>,
    /// 上一次告知窗口的输入法是否启用；尚未告知时为 `None`。
    pub(in crate::app) allowed: Option<bool>,
}

impl ImeState {
    /// 组字光标前的文字，偏移钳制到 UTF-8 边界。
    pub(crate) fn prefix<'a>(&self, preedit: &'a str) -> &'a str {
        let mut cursor = self
            .preedit_cursor
            .unwrap_or(preedit.len())
            .min(preedit.len());
        while !preedit.is_char_boundary(cursor) {
            cursor -= 1;
        }
        &preedit[..cursor]
    }
}

/// 在顶栏或窗口边缘落指时交由系统执行的窗口操作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum WindowTouch {
    /// 拖动顶栏移动窗口。
    Move,
    /// 拖动边缘或角落改变窗口大小。
    Resize(ResizeDirection),
}

/// 点按与滚动的分界距离（逻辑像素）。
///
/// 接触点偏离落指位置超过该距离后开始滚动；距离以内的移动视为点按和长按时的手指抖动。
pub(super) const SLOP: f32 = 8.0;
/// 两次点按判定为双击时允许的落指位置偏差（逻辑像素）。
///
/// 两次落指的位置偏差通常大于鼠标连击的偏差，因此取点按与滚动分界距离 [`SLOP`] 的两倍。
pub(in crate::app) const TAP_SLOP: f32 = 2.0 * SLOP;

impl App {
    /// 返回连击判断允许的位置偏差（逻辑像素）。
    ///
    /// 当前点击由触摸点按产生时取 [`TAP_SLOP`]，容纳两次落指之间的位置偏差；
    /// 鼠标点击取 4 逻辑像素，容纳按下与松开之间指针的轻微移动。
    pub(crate) fn repeat_slop(&self) -> f32 {
        if self.touch.tapping { TAP_SLOP } else { 4.0 }
    }

    /// macOS 上没有标签时，⌘W 关闭窗口；其余情况原样返回 `action`。
    pub(super) fn keyboard_action(&self, action: Action) -> Action {
        if cfg!(target_os = "macos")
            && action == Action::CloseTab
            && self.editor.documents.is_empty()
        {
            Action::CloseWindow
        } else {
            action
        }
    }

    /// 坐标 `(x, y)` 是否落在文件树溢出全名的矩形内。
    pub(in crate::app) fn in_tree_overflow(&self, x: f32, y: f32) -> bool {
        self.panels
            .tree
            .overflow
            .is_some_and(|(rect, _)| rect.contains(x, y))
    }

    /// 坐标 `(x, y)` 是否落在右上角的提示、合并或冲突卡片上。
    pub(in crate::app) fn over_corner_card(&self, x: f32, y: f32) -> bool {
        self.hits
            .notice_card
            .is_some_and(|card| card.contains(x, y))
            || self
                .hits
                .conflict_card
                .as_ref()
                .is_some_and(|(card, _)| card.contains(x, y))
    }
}

use plinth_core::transform::Case;
use plinth_editor::panes::Axis;
use plinth_editor::{Command, EntryKind, FoldCommand, PreviewKind, PreviewMode};
use plinth_preview::markdown::paragraph::Kind;

use crate::field::TextField;
use crate::keymap::{Action, Context};
use crate::layout::{PanelButton, SearchButton, SettingsPage, SidebarView};

impl App {
    /// 执行 `action`，返回是否已处理。
    ///
    /// 当前上下文无法执行时（例如查找条未打开时的「替换这一处」）返回 `false`，
    /// 按键事件交还给焦点所在的控件继续处理。
    pub(in crate::app) fn run_action(&mut self, action: Action) -> bool {
        use Action::*;

        if !self.action_available(action) {
            return false;
        }
        if let Some(done) = self.diff_edit_action(action) {
            return done;
        }

        let editing = |app: &mut App, command: Command| {
            if app.editor.active.is_some() {
                app.focus = Focus::Editor;
                app.run(command);
            }
        };
        let panel = self.key_context() == Context::Panel;
        // 焦点在终端的输入框里：编辑用的快捷键作用于输入框。
        let property_editor = self.overlays.picker.property.is_some();
        if (property_editor || matches!(self.focus, Focus::TerminalFind | Focus::TerminalRename))
            && matches!(
                action,
                Copy | Cut | Paste | MarkdownPastePlain | SelectAll | Undo | Redo
            )
        {
            match action {
                Copy => self.copy_field(false),
                Cut => self.copy_field(true),
                Paste | MarkdownPastePlain => self.paste(),
                SelectAll => self.edit_field(|field| {
                    field.select_all();
                    false
                }),
                Undo => self.edit_field(TextField::undo),
                _ => self.edit_field(TextField::redo),
            }
            return true;
        }
        if property_editor && !self.finish_property_picker() {
            return true;
        }
        // 焦点在终端里：复制、全选作用于终端的选区（粘贴见 `paste`）。
        if self.focus == Focus::Terminal {
            match action {
                Copy => {
                    self.terminal_copy(false);
                    return true;
                }
                SelectAll => {
                    self.terminal_select_all();
                    return true;
                }
                _ => {}
            }
        }

        match action {
            ShowCommands => self.toggle_palette(),
            RecentFiles => self.open_recent_files(),
            QuickOpen => {
                if self.overlays.picker.open
                    && !self.picker_lists_commands()
                    && !self.picker_lists_symbols()
                    && !self.overlays.picker.folders
                    && !self.overlays.picker.languages
                {
                    self.close_picker();
                } else if self.notebook_sidebar() {
                    self.open_notebook_search();
                } else {
                    self.open_picker();
                }
            }
            // 和 `⌘P` 一样，已经在列符号时再按一次关掉。
            GoToSymbol if self.overlays.picker.open && self.picker_lists_symbols() => {
                self.close_picker()
            }
            GoToSymbol => self.open_symbols(),
            GoToLine => self.open_goto(),
            GoBack => self.navigate(false),
            GoForward => self.navigate(true),
            Settings => self.open_settings(),
            ReleaseNotes => self.open_release_notes(crate::release_notes::Scope::All),
            #[cfg(not(target_arch = "wasm32"))]
            Zhihu => self.open_zhihu_prompt(),
            #[cfg(not(target_arch = "wasm32"))]
            GroupZhihuNotes => self.group_zhihu_notes(),
            #[cfg(target_arch = "wasm32")]
            Zhihu | GroupZhihuNotes => return false,
            KeyboardShortcuts => self.open_settings_page(Some(SettingsPage::Keys)),
            RecordKeys if self.settings.open => self.toggle_recording(),
            RecordKeys => return false,

            NewFile => self.new_file(),
            NewWindow => self.new_window(None),
            MoveTabToWindow => self.move_active_to_new_window(),
            OpenFile => self.pick(Pick::Open),
            OpenFolder => self.pick(Pick::OpenFolder),
            AddFolder => self.ask_add_folder(),
            OpenRecent => self.open_recent_folders(),
            Save => self.save_active(),
            SaveAll => self.save_all(),
            ReloadAll => self.reload_all(),
            AlwaysOnTop => {
                let Some(window) = self.window.handle.as_ref() else {
                    return false;
                };
                self.window.always_on_top = !self.window.always_on_top;
                window.set_window_level(if self.window.always_on_top {
                    winit::window::WindowLevel::AlwaysOnTop
                } else {
                    winit::window::WindowLevel::Normal
                });
            }
            SaveAs => {
                if let Some(id) = self.editor.active().map(|d| d.id) {
                    self.pick(Pick::SaveAs(id));
                }
            }
            ImportAuto => self.start_import(crate::app::import::ImportFormat::Auto),
            ImportNotion => self.start_import(crate::app::import::ImportFormat::Notion),
            ImportFeishu => self.start_import(crate::app::import::ImportFormat::Feishu),
            ImportDocx => self.start_import(crate::app::import::ImportFormat::Docx),
            ImportMarkdownFolder => {
                self.start_import(crate::app::import::ImportFormat::MarkdownFolder);
            }
            ExportPdf => self.start_export(crate::app::export::ExportFormat::Pdf),
            ExportHtml => self.start_export(crate::app::export::ExportFormat::Html),
            ExportImage => self.start_export(crate::app::export::ExportFormat::Png),
            ExportMarkdown => self.start_export(crate::app::export::ExportFormat::Markdown),
            ExportDocx => self.start_export(crate::app::export::ExportFormat::Docx),
            SyncWorkspace => self.sync_active_workspace(),
            CloseTab => {
                if let Some(index) = self.editor.active {
                    self.close_tab(index);
                }
            }
            CloseOtherTabs => {
                if let Some(id) = self.editor.active().map(|d| d.id) {
                    let others = self.editor.documents.iter().map(|d| d.id);
                    self.close_tabs(others.filter(|&other| other != id).collect());
                }
            }
            CloseAllTabs => {
                let all = self.editor.documents.iter().map(|d| d.id).collect();
                self.close_tabs(all);
            }
            ReopenClosed => self.reopen_closed(),
            SplitRight => self.split_editor(Axis::Row),
            SplitDown => self.split_editor(Axis::Column),
            MoveToSplitRight => self.move_to_split(Axis::Row),
            MoveToSplitDown => self.move_to_split(Axis::Column),
            Unsplit => self.unsplit_editor(),
            NextPane => self.cycle_pane(true),
            PreviousPane => self.cycle_pane(false),
            SplitTerminal => self.split_terminal(),
            NextTerminalPane => self.cycle_terminal_pane(true),
            PreviousTerminalPane => self.cycle_terminal_pane(false),
            NextTab => self.cycle_tab(true),
            PreviousTab => self.cycle_tab(false),
            CloseFolder => self.close_folder(),
            // 只有一个窗口，关闭窗口就是退出，未保存的内容按退出的流程备份或询问。
            CloseWindow => self.request_close_window(),
            CopyPath | CopyRelativePath | RevealInFinder => match self.shortcut_target() {
                Some(path) if action == RevealInFinder => self.reveal_in_file_manager(&path),
                Some(path) => self.copy_path(&path, action == CopyRelativePath),
                None => self.flash(plinth_i18n::t!("cmd-no-selected-file")),
            },
            CopyKeyPath => self.copy_key_path(),
            CopyReference => self.copy_reference(false),
            CopyAbsoluteReference => self.copy_reference(true),
            OpenInTerminal => {
                let target = self.shortcut_target();
                self.open_in_terminal(target.as_deref());
            }
            CopyActivePath | RevealActiveFile => {
                match self.editor.active().and_then(|d| d.path.clone()) {
                    Some(path) if action == RevealActiveFile => self.reveal_in_file_manager(&path),
                    Some(path) => self.copy_path(&path, false),
                    None => self.flash(plinth_i18n::t!("cmd-no-file-for-tab")),
                }
            }
            Quit => self.ask_quit(),

            Undo => editing(self, Command::Undo),
            Redo => editing(self, Command::Redo),
            // 文件树中剪切选中的文件或目录：粘贴到文件树时移过去。
            Cut if self.focus == Focus::Tree => {
                let paths = self.tree_targets();
                if paths.is_empty() {
                    return false;
                }
                self.cut_entries(&paths);
            }
            Cut => self.copy(true),
            // 文件树中复制选中的文件或目录本身，可以粘贴到系统文件管理器、文件树或
            // Markdown 文档中。
            Copy if self.focus == Focus::Tree => {
                let paths = self.tree_targets();
                if paths.is_empty() {
                    return false;
                }
                self.copy_entries(&paths);
            }
            Copy => self.copy(false),
            Paste => self.paste(),
            SelectAll if self.markdown_focused() => self.markdown_select_all(),
            SelectAll if self.table_focused() => self.table_select_all(),
            SelectAll if self.markdown_live() && self.live_select_all() => {}
            SelectAll if self.focus == Focus::Tree => {
                if let Some(ws) = &mut self.editor.workspace {
                    ws.select_all();
                }
            }
            SelectAll => editing(self, Command::SelectAll),
            // 语言没有任何注释写法（纯文本、日志、CSV）：说明一声，不是没反应。
            ToggleComment
                if (self.editor.active()).is_some_and(|doc| {
                    let language = doc.highlighter.language();
                    language.line_comments.is_empty() && language.block_comments.is_empty()
                }) =>
            {
                let name = self.editor.active().map(|d| d.highlighter.language().name);
                self.flash(plinth_i18n::t!(
                    "editor-no-comment",
                    language = name.unwrap_or_default()
                ));
            }
            ToggleComment => editing(self, Command::ToggleComment),
            MarkdownBold => self.live_format("**"),
            MarkdownItalic => self.live_format("*"),
            MarkdownCode => self.live_format("`"),
            MarkdownStrikethrough => self.live_format("~~"),
            MarkdownHighlight => self.live_format("=="),
            MarkdownHeading1 => self.markdown_paragraph(Kind::Heading(1)),
            MarkdownHeading2 => self.markdown_paragraph(Kind::Heading(2)),
            MarkdownHeading3 => self.markdown_paragraph(Kind::Heading(3)),
            MarkdownHeading4 => self.markdown_paragraph(Kind::Heading(4)),
            MarkdownHeading5 => self.markdown_paragraph(Kind::Heading(5)),
            MarkdownHeading6 => self.markdown_paragraph(Kind::Heading(6)),
            MarkdownParagraph => self.markdown_paragraph(Kind::Heading(0)),
            MarkdownQuote => self.markdown_paragraph(Kind::Quote),
            MarkdownOrderedList => self.markdown_paragraph(Kind::Ordered),
            MarkdownBulletList => self.markdown_paragraph(Kind::Bullet),
            MarkdownToggleTask => self.toggle_selected_markdown_tasks(),
            MarkdownPreserveLineBreaks => {
                self.settings_toggle(crate::layout::Setting::MarkdownPreserveLineBreaks)
            }
            MarkdownCodeBlock => self.markdown_fenced("```"),
            MarkdownMathBlock => self.markdown_fenced("$$"),
            MarkdownTable => self.markdown_table(),
            MarkdownLink => self.markdown_link(false),
            MarkdownImage => self.markdown_link(true),
            MarkdownFocusMode => self.settings_toggle(crate::layout::Setting::MarkdownFocus),
            MarkdownPastePlain => self.paste_plain(),
            MarkdownCopy => {
                self.copy_note_selection(true);
            }
            MarkdownCopyRich => self.copy_as_rich_text(),
            ToggleAttribution => self.toggle_attribution_display(),
            PasteAsAi => self.paste_as_ai(),
            PasteEditsFromAi => self.paste_edits_from_ai(),
            MarkSelectionAsAi => {
                self.mark_selection_attribution(Some(
                    plinth_core::attribution::ContributorKind::Ai,
                ));
            }
            ClearSelectionAttribution => self.mark_selection_attribution(None),
            MarkdownTypewriterMode => {
                self.settings_toggle(crate::layout::Setting::MarkdownTypewriter);
            }
            DeleteLine => editing(self, Command::DeleteLine),
            DeleteAllLeft => editing(self, Command::DeleteToLineStart),
            IndentLines => editing(self, Command::IndentLines),
            OutdentLines => editing(self, Command::Outdent),
            MoveLinesUp => editing(self, Command::MoveLines { down: false }),
            MoveLinesDown => editing(self, Command::MoveLines { down: true }),
            CopyLinesUp => editing(self, Command::CopyLines { down: false }),
            CopyLinesDown => editing(self, Command::CopyLines { down: true }),
            JoinLines => editing(self, Command::JoinLines),
            ExpandSelection => editing(self, Command::ExpandSelection),
            ShrinkSelection => editing(self, Command::ShrinkSelection),
            AddCursorAbove => self.add_cursor_vertically(false),
            AddCursorBelow => self.add_cursor_vertically(true),
            AddNextOccurrence => self.add_next_occurrence(false),
            SkipToNextOccurrence => self.add_next_occurrence(true),
            SelectAllOccurrences => self.select_all_occurrences(),
            // 只有一个光标时不处理，`Esc` 交给编辑区（关闭查找条、收起选区）。
            // 表格上的 `Esc`：只留当前格。
            RemoveSecondaryCursors if self.table_focused() => {
                return self.table_key(
                    &winit::keyboard::Key::Named(winit::keyboard::NamedKey::Escape),
                    false,
                );
            }
            RemoveSecondaryCursors => return self.remove_secondary_cursors(),
            AddCursorsToLineEnds => self.add_cursors_to_line_ends(),
            CursorUndo => self.step_cursors(false),
            CursorRedo => self.step_cursors(true),
            ColumnSelectUp => self.extend_columns(0, -1),
            ColumnSelectDown => self.extend_columns(0, 1),
            ColumnSelectLeft => self.extend_columns(-1, 0),
            ColumnSelectRight => self.extend_columns(1, 0),
            // 查找条没开着时不处理，`⌥↩` 交给编辑区（换行）。
            SelectAllMatches => return self.select_all_matches(),
            JumpToBracket => editing(self, Command::JumpToBracket),
            TransformToUppercase => editing(self, Command::ChangeCase(Case::Upper)),
            TransformToLowercase => editing(self, Command::ChangeCase(Case::Lower)),
            TransformToTitlecase => editing(self, Command::ChangeCase(Case::Title)),
            SortLinesAscending => editing(self, Command::SortLines { descending: false }),
            SortLinesDescending => editing(self, Command::SortLines { descending: true }),
            TrimTrailingWhitespace => editing(self, Command::TrimTrailingWhitespace),
            IndentUsingSpaces => self.use_indent(false),
            IndentUsingTabs => self.use_indent(true),
            ConvertIndentationToSpaces => self.convert_indentation(false),
            ConvertIndentationToTabs => self.convert_indentation(true),
            DetectIndentation => self.detect_indentation(),
            ChangeEndOfLine => self.open_line_ending_menu(),
            ChangeLanguageMode => self.open_language_menu(),
            Fold => self.run_fold(FoldCommand::Fold),
            Unfold => self.run_fold(FoldCommand::Unfold),
            ToggleFold => self.run_fold(FoldCommand::Toggle),
            FoldRecursively => self.run_fold(FoldCommand::FoldRecursively),
            UnfoldRecursively => self.run_fold(FoldCommand::UnfoldRecursively),
            FoldAll => self.run_fold(FoldCommand::FoldAll),
            UnfoldAll => self.run_fold(FoldCommand::UnfoldAll),
            FoldLevel1 => self.run_fold(FoldCommand::FoldLevel(1)),
            FoldLevel2 => self.run_fold(FoldCommand::FoldLevel(2)),
            FoldLevel3 => self.run_fold(FoldCommand::FoldLevel(3)),
            FoldLevel4 => self.run_fold(FoldCommand::FoldLevel(4)),
            FoldLevel5 => self.run_fold(FoldCommand::FoldLevel(5)),
            FoldLevel6 => self.run_fold(FoldCommand::FoldLevel(6)),
            FoldLevel7 => self.run_fold(FoldCommand::FoldLevel(7)),
            ToggleBookmark => self.toggle_bookmark(),
            NextBookmark => self.cycle_bookmark(true),
            PreviousBookmark => self.cycle_bookmark(false),
            ListBookmarks => self.list_bookmarks(),
            ClearBookmarks => self.clear_bookmarks(),

            Find => self.open_search(false),
            Replace => self.open_search(true),
            FindNext => self.find_again(false),
            FindPrevious => self.find_again(true),
            HighlightWord => return self.toggle_word_highlight(),
            // 没有高亮时不处理，`⇧Esc` 按 `Esc` 关闭查找条、收起选区。
            ClearWordHighlights if self.word_highlights.is_empty() => return false,
            ClearWordHighlights => {
                self.word_highlights.clear();
                self.request_redraw();
            }
            ReplaceOne if self.bars.find.open => self.replace_current(),
            ReplaceAll if self.bars.find.open => self.replace_all(),
            ReplaceOne | ReplaceAll => return false,
            ToggleCase | ToggleWord | ToggleRegex if panel => {
                self.press_panel_button(match action {
                    ToggleCase => PanelButton::Case,
                    ToggleWord => PanelButton::Word,
                    _ => PanelButton::Regex,
                })
            }
            ToggleCase | ToggleWord | ToggleRegex if self.bars.find.open => self
                .press_search_button(match action {
                    ToggleCase => SearchButton::Case,
                    ToggleWord => SearchButton::Word,
                    _ => SearchButton::Regex,
                }),
            ToggleCase | ToggleWord | ToggleRegex => return false,
            FilterLines => {
                if !self.bars.find.open {
                    self.open_search(false);
                }
                self.press_search_button(SearchButton::Filter);
            }
            FindInFiles if self.notebook_sidebar() => self.open_notebook_search(),
            FindInFiles => self.open_global_search(false),
            ReplaceInFiles => self.open_global_search(true),
            ReplaceAllInFiles => self.ask_replace_all(),
            NextResult => self.next_result(false),
            PreviousResult => self.next_result(true),

            RenameFile | DeleteFile | DeleteFilePermanently | FindInFolder => {
                let Some(path) = self.shortcut_target() else {
                    return false;
                };
                match action {
                    RenameFile => self.start_rename(&path),
                    FindInFolder => self.find_in_folder(&path),
                    // 文件树里删除选中的各项。
                    _ if self.focus == Focus::Tree => {
                        let paths = self.tree_targets();
                        self.ask_delete_all(paths, action == DeleteFilePermanently);
                    }
                    _ => self.ask_delete_all(vec![path], action == DeleteFilePermanently),
                }
            }
            OpenSelected => self.open_selected(false),
            PreviewSelected => self.open_selected(true),
            CollapseFolders => self.run_tree_tool(crate::layout::TreeTool::CollapseAll),

            ToggleSidebar => self.toggle_sidebar(),
            FocusSidebar => self.focus_sidebar(),
            ShowFiles => self.show_files(),
            IncreaseFontSize => self.step_font_size(Some(true)),
            DecreaseFontSize => self.step_font_size(Some(false)),
            ResetFontSize => self.step_font_size(None),
            ZoomIn => self.step_zoom(Some(true)),
            ZoomOut => self.step_zoom(Some(false)),
            ResetZoom => self.step_zoom(None),
            ThemeAuto => self.set_theme_choice(ThemeChoice::Auto),
            ThemeLight => self.set_theme_choice(ThemeChoice::Light),
            ThemeDark => self.set_theme_choice(ThemeChoice::Dark),
            ToggleStickyScroll => self.settings_toggle(crate::layout::Setting::StickyScroll),
            TogglePreview => self.toggle_preview(),
            MarkdownSourceMode => {
                let mode = if self
                    .editor
                    .active()
                    .is_some_and(|doc| doc.preview_mode() == PreviewMode::Source)
                {
                    PreviewMode::Preview
                } else {
                    PreviewMode::Source
                };
                self.focus = Focus::Editor;
                self.set_preview_mode(mode);
            }
            ToggleReadOnly => self.toggle_read_only(),
            ToggleReadOnlyAll => self.set_read_only_all(!self.editor.all_locked()),
            ToggleWordWrap => self.settings_toggle(crate::layout::Setting::WordWrap),
            ToggleLineNumbers => self.settings_toggle(crate::layout::Setting::LineNumbers),
            ToggleStatusBar => self.toggle_status_bar(),
            // 其他选项都按「全部显示」切换；再次切换时不显示。
            ToggleWhitespace => {
                use plinth_config::RenderWhitespace::{All, None};
                let all = self.config.render_whitespace == Some(All);
                self.set_render_whitespace(if all { None } else { All });
            }
            ToggleMinimap => self.settings_toggle(crate::layout::Setting::Minimap),
            // 差异标签里在两侧的改动之间跳。
            NextDifference | PreviousDifference => {
                let forward = action == NextDifference;
                if self.editor.active().is_some_and(|d| d.diff.is_some()) {
                    self.jump_difference(forward);
                } else {
                    return false;
                }
            }
            ToggleDiffLayout => {
                if !self.diff_active() {
                    return false;
                }
                self.settings_toggle(crate::layout::Setting::DiffInline);
            }
            ShowOutline => self.show_outline(),
            ToggleTerminal => self.toggle_terminal(),
            ToggleTerminalPanel => self.click_terminal_button(),
            EnableTerminal => self.settings_toggle(crate::layout::Setting::TerminalModule),
            ClearTerminal => self.clear_terminal(),
            TerminalCopy => self.terminal_copy(false),
            TerminalPaste => self.terminal_paste(),
            NewTerminal => self.new_terminal_tab(),
            CloseTerminal => self.close_terminal_pane(),
            NextTerminal => self.cycle_terminal_tab(true),
            PreviousTerminal => self.cycle_terminal_tab(false),
            FocusTerminal1 | FocusTerminal2 | FocusTerminal3 | FocusTerminal4 | FocusTerminal5
            | FocusTerminal6 | FocusTerminal7 | FocusTerminal8 | FocusTerminal9 => {
                if let Some(index) = action.terminal_index() {
                    self.focus_terminal_number(index);
                }
            }
            // 焦点在查找框里时关闭；否则打开，或者回到开着的查找框。
            FindInTerminal if self.focus == Focus::TerminalFind => self.close_terminal_find(),
            FindInTerminal if self.terminal.tab().is_some() => self.open_terminal_find(),
            FindInTerminal => return false,
            MaximizeTerminal => self.toggle_terminal_maximized(),
            ScrollTerminalTop => self.scroll_terminal(isize::MAX),
            ScrollTerminalBottom => self.scroll_terminal(isize::MIN),
            ToggleTerminalPosition => self.toggle_terminal_position(),
            InstallShellCommand => self.install_shell_command(),
            UninstallShellCommand => self.uninstall_shell_command(),
            RenameTerminal => self.open_terminal_rename(self.terminal.active),
            PreviousCommand => self.jump_terminal_command(false),
            NextCommand => self.jump_terminal_command(true),
            FoldOutput => self.fold_terminal_output(true),
            UnfoldOutput => self.fold_terminal_output(false),
            NextError => self.step_terminal_error(true),
            PreviousError => self.step_terminal_error(false),
            SendToTerminal => self.send_to_terminal(),
        }
        self.request_redraw();
        true
    }

    /// 命令当前是否可用：属于某个模块的命令只在模块开着时可用。
    pub(in crate::app) fn action_available(&self, action: Action) -> bool {
        if !action.available_in_build() {
            return false;
        }
        match action {
            Action::MoveTabToWindow
                if cfg!(target_arch = "wasm32")
                    || self.link.key.is_none()
                    || self
                        .editor
                        .active()
                        .is_none_or(|doc| doc.is_pending() || self.saving(doc.id)) =>
            {
                return false;
            }
            Action::AddFolder if self.writing_workspace() => return false,
            Action::TogglePreview if !self.preview_switch_available() => return false,
            Action::MarkdownSourceMode | Action::ToggleAttribution
                if !self
                    .editor
                    .active()
                    .is_some_and(|doc| doc.preview_kind() == Some(PreviewKind::Markdown)) =>
            {
                return false;
            }
            Action::ToggleAttribution => {}
            Action::ChangeLanguageMode if !self.can_change_language() => return false,
            // 写作命令只在编辑 Markdown 时可用；其余位置同一个键执行其他命令。专注、打字机模式
            // 与 AI 归属标注不受 `markdown.shortcuts` 影响。
            Action::MarkdownFocusMode
            | Action::MarkdownTypewriterMode
            | Action::PasteAsAi
            | Action::PasteEditsFromAi
            | Action::MarkSelectionAsAi
            | Action::ClearSelectionAttribution => {
                if !self.markdown_writing() {
                    return false;
                }
            }
            action if action.markdown_only() && !self.markdown_keys() => return false,
            Action::MarkdownBold
            | Action::MarkdownItalic
            | Action::MarkdownStrikethrough
            | Action::MarkdownHighlight
            | Action::MarkdownCode
            | Action::MarkdownLink
            | Action::MarkdownImage
                if !self.inline_format_available() =>
            {
                return false;
            }
            // 窗格的命令只在有东西可拆、可换时可用，否则同一个键执行其他命令或交给终端。
            Action::SplitRight | Action::SplitDown if self.editor.active.is_none() => {
                return false;
            }
            Action::MoveToSplitRight | Action::MoveToSplitDown
                if self.editor.active.is_none() || self.editor.tab_count() < 2 =>
            {
                return false;
            }
            Action::Unsplit | Action::NextPane | Action::PreviousPane
                if !self.editor.panes.is_split() =>
            {
                return false;
            }
            Action::NextTerminalPane | Action::PreviousTerminalPane
                if self.terminal.tab().is_none_or(|t| t.pane_count() < 2) =>
            {
                return false;
            }
            // 模块已经启用时没有要启用的；启用后内置终端的各条命令列出。
            Action::EnableTerminal if self.terminal_enabled() => return false,
            // Windows 安装包、deb 包已经把 `plinth` 放进 `PATH`，没有要安装的。
            Action::InstallShellCommand | Action::UninstallShellCommand
                if crate::shell_command::placement().is_none() =>
            {
                return false;
            }
            _ => {}
        }
        match action.module() {
            Some(crate::keymap::Module::Terminal) => self.terminal_enabled(),
            Some(crate::keymap::Module::Agent) => self.agent_enabled(),
            None => true,
        }
    }

    /// 打开文件树中选中的条目：在笔记库里浏览目录、在编辑区打开文件，选中了多项时打开其中的
    /// 各个文件。
    ///
    /// `keep_focus` 为真时焦点保留在文件树，便于继续用方向键选择下一项。
    fn open_selected(&mut self, keep_focus: bool) {
        let Some(ws) = &self.editor.workspace else {
            return;
        };
        if ws.multi_selected() {
            self.open_tree_selection();
            return;
        }
        let Some(index) = ws.selected else {
            return;
        };
        let entry = &ws.rows()[index];
        if entry.kind == EntryKind::Dir {
            if self.notebook_sidebar() {
                self.activate_tree_folder(index);
            } else {
                self.set_dir_expanded(index, None);
            }
            return;
        }
        let path = entry.path.clone();
        self.open_path(&path);
        if keep_focus {
            self.focus = Focus::Tree;
        }
    }

    /// 将焦点移到侧栏（`⌘0`）：侧栏已收起时先展开，焦点落在当前显示的视图上。
    fn focus_sidebar(&mut self) {
        if !self.panels.sidebar.visible {
            self.set_sidebar(true);
        }
        self.focus = match self.panels.sidebar.view {
            SidebarView::Files => Focus::Tree,
            SidebarView::Outline => Focus::Outline,
            SidebarView::Search => Focus::GlobalQuery,
        };
    }
}
