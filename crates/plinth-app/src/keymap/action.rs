//! 命令：显示名、英文名、分组、所属模块、能否在差异和终端里执行，以及是否在命令面板中列出。

use plinth_i18n::t;

use super::*;

mod english;

/// 可以用快捷键或命令面板执行的命令。
///
/// 变体按所属分组（[`Group`]）依次排列；各命令的显示名见 [`Action::title`] 和 [`Action::english`]。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Action {
    ShowCommands,
    QuickOpen,
    RecentFiles,
    GoToSymbol,
    GoToLine,
    GoBack,
    GoForward,
    Settings,
    ReleaseNotes,
    /// 打开知乎：推荐、链接或搜索。
    Zhihu,
    /// 把 `知乎/` 下收藏的回答按问题分到子目录。
    GroupZhihuNotes,
    KeyboardShortcuts,
    RecordKeys,

    NewFile,
    NewWindow,
    OpenFile,
    OpenFolder,
    /// 把一个目录加为窗口的附加目录。
    AddFolder,
    OpenRecent,
    Save,
    SaveAs,
    SaveAll,
    MoveTabToWindow,
    ReloadAll,
    AlwaysOnTop,
    /// Import notes from a file, archive, or folder with automatic source detection.
    ImportAuto,
    /// Import a Notion Markdown & CSV export folder or archive.
    ImportNotion,
    /// Import a Feishu / Lark Markdown or DOCX export package.
    ImportFeishu,
    /// Import a Word / Feishu / WPS `.docx` document with images.
    ImportDocx,
    /// Import a Markdown or Obsidian folder non-destructively.
    ImportMarkdownFolder,
    /// Export the active document as PDF.
    ExportPdf,
    /// Export the active document as HTML.
    ExportHtml,
    /// Export the active document as a PNG image.
    ExportImage,
    /// Export the active document as standard Markdown bundle.
    ExportMarkdown,
    /// Export the active document as DOCX via Pandoc.
    ExportDocx,
    /// Synchronize the active workspace with its configured Git/BYOS remote.
    SyncWorkspace,
    CloseTab,
    CloseOtherTabs,
    CloseAllTabs,
    ReopenClosed,
    NextTab,
    PreviousTab,
    SplitRight,
    SplitDown,
    MoveToSplitRight,
    MoveToSplitDown,
    Unsplit,
    NextPane,
    PreviousPane,
    CloseFolder,
    CloseWindow,
    CopyPath,
    CopyRelativePath,
    CopyReference,
    CopyAbsoluteReference,
    RevealInFinder,
    CopyActivePath,
    CopyKeyPath,
    RevealActiveFile,
    OpenInTerminal,
    Quit,

    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
    ToggleComment,
    /// Markdown 中切换粗体（`**`）。
    MarkdownBold,
    /// Markdown 中切换斜体（`*`）。
    MarkdownItalic,
    /// Markdown 中切换行内代码（`` ` ``）。
    MarkdownCode,
    /// Markdown 中切换删除线（`~~`）。
    MarkdownStrikethrough,
    /// Markdown 中切换高亮（`==`）。
    MarkdownHighlight,
    /// Markdown 中设为一级标题；已经是时改回正文。
    MarkdownHeading1,
    /// Markdown 中设为二级标题。
    MarkdownHeading2,
    /// Markdown 中设为三级标题。
    MarkdownHeading3,
    /// Markdown 中设为四级标题。
    MarkdownHeading4,
    /// Markdown 中设为五级标题。
    MarkdownHeading5,
    /// Markdown 中设为六级标题。
    MarkdownHeading6,
    /// Markdown 中标题改回正文。
    MarkdownParagraph,
    /// Markdown 中选中的各行加上或去掉一层引用。
    MarkdownQuote,
    /// Markdown 中选中的各行改为有序列表，或去掉列表记号。
    MarkdownOrderedList,
    /// Markdown 中选中的各行改为无序列表，或去掉列表记号。
    MarkdownBulletList,
    MarkdownToggleTask,
    MarkdownPreserveLineBreaks,
    /// Markdown 中把选中的各行放进代码块，或插入一个空的代码块。
    MarkdownCodeBlock,
    /// Markdown 中把选中的各行放进公式块，或插入一个空的公式块。
    MarkdownMathBlock,
    /// Markdown 中插入两列的表格。
    MarkdownTable,
    /// Markdown 中把选中的文字做成链接；剪贴板里是网址时作为地址。
    MarkdownLink,
    /// Markdown 中插入图片；选中的文字作为替代文字。
    MarkdownImage,
    /// Markdown 中切换专注模式。
    MarkdownFocusMode,
    /// Markdown 中切换打字机模式。
    MarkdownTypewriterMode,
    /// Markdown 中粘贴为纯文本。
    MarkdownPastePlain,
    /// 把选区复制为 Markdown。
    MarkdownCopy,
    /// Copy selection or note as formatted rich text (HTML).
    MarkdownCopyRich,
    /// 切换或开启 AI 内容归属高亮显示。
    ToggleAttribution,
    /// 将剪贴板内容粘贴并标为 AI 生成。
    PasteAsAi,
    /// 粘贴自 AI 的修改（按词 diff 仅标出修改部分）。
    PasteEditsFromAi,
    /// 将当前选区（或刚粘贴的片段）标为 AI 生成。
    MarkSelectionAsAi,
    /// 清除当前选区（或刚粘贴片段）的 AI 归属，恢复为人类撰写。
    ClearSelectionAttribution,
    DeleteLine,
    DeleteAllLeft,
    IndentLines,
    OutdentLines,
    MoveLinesUp,
    MoveLinesDown,
    CopyLinesUp,
    CopyLinesDown,
    JoinLines,
    ExpandSelection,
    ShrinkSelection,
    AddCursorAbove,
    AddCursorBelow,
    AddNextOccurrence,
    SkipToNextOccurrence,
    SelectAllOccurrences,
    RemoveSecondaryCursors,
    AddCursorsToLineEnds,
    CursorUndo,
    CursorRedo,
    ColumnSelectUp,
    ColumnSelectDown,
    ColumnSelectLeft,
    ColumnSelectRight,
    JumpToBracket,
    TransformToUppercase,
    TransformToLowercase,
    TransformToTitlecase,
    SortLinesAscending,
    SortLinesDescending,
    TrimTrailingWhitespace,
    IndentUsingSpaces,
    IndentUsingTabs,
    ConvertIndentationToSpaces,
    ConvertIndentationToTabs,
    DetectIndentation,
    ChangeEndOfLine,
    ChangeLanguageMode,
    Fold,
    Unfold,
    ToggleFold,
    FoldRecursively,
    UnfoldRecursively,
    FoldAll,
    UnfoldAll,
    FoldLevel1,
    FoldLevel2,
    FoldLevel3,
    FoldLevel4,
    FoldLevel5,
    FoldLevel6,
    FoldLevel7,
    ToggleBookmark,
    NextBookmark,
    PreviousBookmark,
    ListBookmarks,
    ClearBookmarks,

    Find,
    Replace,
    FindNext,
    FindPrevious,
    HighlightWord,
    ClearWordHighlights,
    ReplaceOne,
    ReplaceAll,
    SelectAllMatches,
    ToggleCase,
    ToggleWord,
    ToggleRegex,
    FilterLines,
    FindInFiles,
    ReplaceInFiles,
    ReplaceAllInFiles,
    NextResult,
    PreviousResult,

    RenameFile,
    DeleteFile,
    DeleteFilePermanently,
    OpenSelected,
    PreviewSelected,
    FindInFolder,
    CollapseFolders,

    ToggleSidebar,
    FocusSidebar,
    ShowFiles,
    ShowOutline,
    IncreaseFontSize,
    DecreaseFontSize,
    ResetFontSize,
    ZoomIn,
    ZoomOut,
    ResetZoom,
    ThemeAuto,
    ThemeLight,
    ThemeDark,
    ToggleStickyScroll,
    ToggleWordWrap,
    /// 显示或隐藏编辑区右侧的缩略图。
    ToggleMinimap,
    /// 显示或隐藏行号。
    ToggleLineNumbers,
    /// 显示或隐藏状态栏。
    ToggleStatusBar,
    /// 全部显示或不显示空白符。
    ToggleWhitespace,
    TogglePreview,
    /// 在 Markdown 的排版视图与源码模式之间切换。
    MarkdownSourceMode,
    /// 把当前标签设为只读或恢复为可以编辑。
    ToggleReadOnly,
    /// 把窗口里的全部标签设为只读或恢复。
    ToggleReadOnlyAll,
    NextDifference,
    PreviousDifference,
    /// 切换差异的单栏显示和并排显示。
    ToggleDiffLayout,
    ToggleTerminal,
    /// 显示或隐藏终端面板，与焦点位置无关。
    ToggleTerminalPanel,
    /// 启用终端模块；模块关闭时列出，使内置终端可以从命令面板找到。
    EnableTerminal,
    ClearTerminal,
    /// 复制终端的选区。
    TerminalCopy,
    /// 把剪贴板粘贴到终端（见 `App::terminal_paste`）。
    TerminalPaste,
    NewTerminal,
    CloseTerminal,
    NextTerminal,
    PreviousTerminal,
    SplitTerminal,
    NextTerminalPane,
    PreviousTerminalPane,
    FocusTerminal1,
    FocusTerminal2,
    FocusTerminal3,
    FocusTerminal4,
    FocusTerminal5,
    FocusTerminal6,
    FocusTerminal7,
    FocusTerminal8,
    FocusTerminal9,
    FindInTerminal,
    MaximizeTerminal,
    /// 把终端翻到回滚缓冲的最上面。
    ScrollTerminalTop,
    /// 把终端翻回最新的输出。
    ScrollTerminalBottom,
    ToggleTerminalPosition,
    InstallShellCommand,
    UninstallShellCommand,
    RenameTerminal,
    PreviousCommand,
    NextCommand,
    FoldOutput,
    UnfoldOutput,
    NextError,
    PreviousError,
    SendToTerminal,
}

/// 可选模块。
///
/// 属于模块的命令只在模块开着时出现在命令面板里、响应快捷键。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Module {
    /// 终端模块。
    Terminal,
    /// 实验性「连接 Agent 与 AI 内容归属」模块。
    Agent,
}

impl Action {
    /// 按显示顺序聚焦第 1 至第 9 个终端的命令，供数字键绑定和编号查询共用。
    pub const TERMINAL_FOCUS: [Self; 9] = [
        Self::FocusTerminal1,
        Self::FocusTerminal2,
        Self::FocusTerminal3,
        Self::FocusTerminal4,
        Self::FocusTerminal5,
        Self::FocusTerminal6,
        Self::FocusTerminal7,
        Self::FocusTerminal8,
        Self::FocusTerminal9,
    ];

    /// 返回终端聚焦命令的标签下标（从 0 起），其他命令返回 `None`。
    pub fn terminal_index(self) -> Option<usize> {
        Self::TERMINAL_FOCUS
            .iter()
            .position(|action| *action == self)
    }

    /// 返回命令在当前界面语言中的名称，命令面板、「快捷键」页和菜单都使用它。
    pub fn title(self) -> &'static str {
        use Action::*;
        match self {
            ShowCommands => t!("cmd-show-commands"),
            QuickOpen => t!("cmd-quick-open"),
            RecentFiles => t!("cmd-recent-files"),
            GoToSymbol => t!("cmd-go-to-symbol"),
            GoToLine => t!("cmd-go-to-line"),
            GoBack => t!("cmd-go-back"),
            GoForward => t!("cmd-go-forward"),
            Settings => t!("cmd-settings"),
            ReleaseNotes => t!("cmd-release-notes"),
            Zhihu => t!("cmd-zhihu"),
            GroupZhihuNotes => t!("cmd-group-zhihu-notes"),
            KeyboardShortcuts => t!("cmd-keyboard-shortcuts"),
            RecordKeys => t!("cmd-record-keys"),
            NewFile => t!("cmd-new-file"),
            NewWindow => t!("cmd-new-window"),
            OpenFile => t!("cmd-open-file"),
            OpenFolder => t!("cmd-open-folder"),
            AddFolder => t!("cmd-add-folder"),
            OpenRecent => t!("cmd-open-recent"),
            Save => t!("cmd-save"),
            SaveAs => t!("cmd-save-as"),
            SaveAll => t!("cmd-save-all"),
            MoveTabToWindow => t!("cmd-move-tab-to-window"),
            ReloadAll => t!("cmd-reload-all"),
            AlwaysOnTop => t!("cmd-always-on-top"),
            ImportAuto => t!("cmd-import-auto"),
            ImportNotion => t!("cmd-import-notion"),
            ImportFeishu => t!("cmd-import-feishu"),
            ImportDocx => t!("cmd-import-docx"),
            ImportMarkdownFolder => t!("cmd-import-markdown-folder"),
            ExportPdf => t!("cmd-export-pdf"),
            ExportHtml => t!("cmd-export-html"),
            ExportImage => t!("cmd-export-image"),
            ExportMarkdown => t!("cmd-export-markdown"),
            ExportDocx => t!("cmd-export-docx"),
            SyncWorkspace => t!("cmd-sync-workspace"),
            CloseTab => t!("cmd-close-tab"),
            CloseOtherTabs => t!("cmd-close-other-tabs"),
            CloseAllTabs => t!("cmd-close-all-tabs"),
            ReopenClosed => t!("cmd-reopen-closed"),
            NextTab => t!("cmd-next-tab"),
            PreviousTab => t!("cmd-previous-tab"),
            SplitRight => t!("cmd-split-right"),
            SplitDown => t!("cmd-split-down"),
            MoveToSplitRight => t!("cmd-move-to-split-right"),
            MoveToSplitDown => t!("cmd-move-to-split-down"),
            Unsplit => t!("cmd-unsplit"),
            NextPane => t!("cmd-next-pane"),
            PreviousPane => t!("cmd-previous-pane"),
            CloseFolder => t!("cmd-close-folder"),
            CloseWindow => t!("cmd-close-window"),
            CopyPath => t!("cmd-copy-path"),
            CopyRelativePath => t!("cmd-copy-relative-path"),
            CopyReference => t!("cmd-copy-reference"),
            CopyAbsoluteReference => t!("cmd-copy-absolute-reference"),
            RevealInFinder => crate::system::reveal_label(),
            CopyActivePath => t!("cmd-copy-active-path"),
            CopyKeyPath => t!("cmd-copy-key-path"),
            OpenInTerminal => t!("cmd-open-in-terminal"),
            RevealActiveFile => {
                if cfg!(target_os = "macos") {
                    t!("cmd-reveal-active-file-in-finder")
                } else {
                    t!("cmd-reveal-active-file-in-folder")
                }
            }
            Quit => t!("cmd-quit"),
            Undo => t!("cmd-undo"),
            Redo => t!("cmd-redo"),
            Cut => t!("cmd-cut"),
            Copy => t!("cmd-copy"),
            Paste => t!("cmd-paste"),
            SelectAll => t!("cmd-select-all"),
            ToggleComment => t!("cmd-toggle-comment"),
            MarkdownBold => t!("cmd-markdown-bold"),
            MarkdownItalic => t!("cmd-markdown-italic"),
            MarkdownCode => t!("cmd-markdown-code"),
            MarkdownStrikethrough => t!("cmd-markdown-strikethrough"),
            MarkdownHighlight => t!("cmd-markdown-highlight"),
            MarkdownHeading1 => t!("cmd-markdown-heading-1"),
            MarkdownHeading2 => t!("cmd-markdown-heading-2"),
            MarkdownHeading3 => t!("cmd-markdown-heading-3"),
            MarkdownHeading4 => t!("cmd-markdown-heading-4"),
            MarkdownHeading5 => t!("cmd-markdown-heading-5"),
            MarkdownHeading6 => t!("cmd-markdown-heading-6"),
            MarkdownParagraph => t!("cmd-markdown-paragraph"),
            MarkdownQuote => t!("cmd-markdown-quote"),
            MarkdownOrderedList => t!("cmd-markdown-ordered-list"),
            MarkdownBulletList => t!("cmd-markdown-bullet-list"),
            MarkdownToggleTask => t!("cmd-markdown-toggle-task"),
            MarkdownPreserveLineBreaks => t!("cmd-markdown-preserve-line-breaks"),
            MarkdownCodeBlock => t!("cmd-markdown-code-block"),
            MarkdownMathBlock => t!("cmd-markdown-math-block"),
            MarkdownTable => t!("cmd-markdown-table"),
            MarkdownLink => t!("cmd-markdown-link"),
            MarkdownImage => t!("cmd-markdown-image"),
            MarkdownFocusMode => t!("cmd-markdown-focus-mode"),
            MarkdownTypewriterMode => t!("cmd-markdown-typewriter-mode"),
            MarkdownPastePlain => t!("cmd-markdown-paste-plain"),
            MarkdownCopy => t!("cmd-markdown-copy"),
            MarkdownCopyRich => t!("cmd-markdown-copy-rich"),
            ToggleAttribution => t!("cmd-toggle-attribution"),
            PasteAsAi => t!("cmd-paste-as-ai"),
            PasteEditsFromAi => t!("cmd-paste-edits-from-ai"),
            MarkSelectionAsAi => t!("cmd-mark-selection-as-ai"),
            ClearSelectionAttribution => t!("cmd-clear-selection-attribution"),
            DeleteLine => t!("cmd-delete-line"),
            DeleteAllLeft => t!("cmd-delete-all-left"),
            IndentLines => t!("cmd-indent-lines"),
            OutdentLines => t!("cmd-outdent-lines"),
            MoveLinesUp => t!("cmd-move-lines-up"),
            MoveLinesDown => t!("cmd-move-lines-down"),
            CopyLinesUp => t!("cmd-copy-lines-up"),
            CopyLinesDown => t!("cmd-copy-lines-down"),
            JoinLines => t!("cmd-join-lines"),
            ExpandSelection => t!("cmd-expand-selection"),
            ShrinkSelection => t!("cmd-shrink-selection"),
            AddCursorAbove => t!("cmd-add-cursor-above"),
            AddCursorBelow => t!("cmd-add-cursor-below"),
            AddNextOccurrence => t!("cmd-add-next-occurrence"),
            SkipToNextOccurrence => t!("cmd-skip-to-next-occurrence"),
            SelectAllOccurrences => t!("cmd-select-all-occurrences"),
            RemoveSecondaryCursors => t!("cmd-remove-secondary-cursors"),
            AddCursorsToLineEnds => t!("cmd-add-cursors-to-line-ends"),
            CursorUndo => t!("cmd-cursor-undo"),
            CursorRedo => t!("cmd-cursor-redo"),
            ColumnSelectUp => t!("cmd-column-select-up"),
            ColumnSelectDown => t!("cmd-column-select-down"),
            ColumnSelectLeft => t!("cmd-column-select-left"),
            ColumnSelectRight => t!("cmd-column-select-right"),
            JumpToBracket => t!("cmd-jump-to-bracket"),
            TransformToUppercase => t!("cmd-transform-to-uppercase"),
            TransformToLowercase => t!("cmd-transform-to-lowercase"),
            TransformToTitlecase => t!("cmd-transform-to-titlecase"),
            SortLinesAscending => t!("cmd-sort-lines-ascending"),
            SortLinesDescending => t!("cmd-sort-lines-descending"),
            TrimTrailingWhitespace => t!("cmd-trim-trailing-whitespace"),
            IndentUsingSpaces => t!("cmd-indent-using-spaces"),
            IndentUsingTabs => t!("cmd-indent-using-tabs"),
            ConvertIndentationToSpaces => t!("cmd-convert-indentation-to-spaces"),
            ConvertIndentationToTabs => t!("cmd-convert-indentation-to-tabs"),
            DetectIndentation => t!("cmd-detect-indentation"),
            ChangeEndOfLine => t!("cmd-change-end-of-line"),
            ChangeLanguageMode => t!("cmd-change-language-mode"),
            Fold => t!("cmd-fold"),
            Unfold => t!("cmd-unfold"),
            ToggleFold => t!("cmd-toggle-fold"),
            FoldRecursively => t!("cmd-fold-recursively"),
            UnfoldRecursively => t!("cmd-unfold-recursively"),
            FoldAll => t!("cmd-fold-all"),
            UnfoldAll => t!("cmd-unfold-all"),
            FoldLevel1 => t!("cmd-fold-level-1"),
            FoldLevel2 => t!("cmd-fold-level-2"),
            FoldLevel3 => t!("cmd-fold-level-3"),
            FoldLevel4 => t!("cmd-fold-level-4"),
            FoldLevel5 => t!("cmd-fold-level-5"),
            FoldLevel6 => t!("cmd-fold-level-6"),
            FoldLevel7 => t!("cmd-fold-level-7"),
            ToggleBookmark => t!("cmd-toggle-bookmark"),
            NextBookmark => t!("cmd-next-bookmark"),
            PreviousBookmark => t!("cmd-previous-bookmark"),
            ListBookmarks => t!("cmd-list-bookmarks"),
            ClearBookmarks => t!("cmd-clear-bookmarks"),
            Find => t!("cmd-find"),
            Replace => t!("cmd-replace"),
            FindNext => t!("cmd-find-next"),
            FindPrevious => t!("cmd-find-previous"),
            HighlightWord => t!("cmd-highlight-word"),
            ClearWordHighlights => t!("cmd-clear-word-highlights"),
            ReplaceOne => t!("cmd-replace-one"),
            ReplaceAll => t!("cmd-replace-all"),
            SelectAllMatches => t!("cmd-select-all-matches"),
            ToggleCase => t!("cmd-toggle-case"),
            ToggleWord => t!("cmd-toggle-word"),
            ToggleRegex => t!("cmd-toggle-regex"),
            FilterLines => t!("cmd-filter-lines"),
            FindInFiles => t!("cmd-find-in-files"),
            ReplaceInFiles => t!("cmd-replace-in-files"),
            ReplaceAllInFiles => t!("cmd-replace-all-in-files"),
            NextResult => t!("cmd-next-result"),
            PreviousResult => t!("cmd-previous-result"),
            RenameFile => t!("cmd-rename-file"),
            DeleteFile => t!("cmd-delete-file"),
            DeleteFilePermanently => t!("cmd-delete-file-permanently"),
            OpenSelected => t!("cmd-open-selected"),
            PreviewSelected => t!("cmd-preview-selected"),
            FindInFolder => t!("cmd-find-in-folder"),
            CollapseFolders => t!("cmd-collapse-folders"),
            ToggleSidebar => t!("cmd-toggle-sidebar"),
            FocusSidebar => t!("cmd-focus-sidebar"),
            ShowFiles => t!("cmd-show-files"),
            ShowOutline => t!("cmd-show-outline"),
            IncreaseFontSize => t!("cmd-increase-font-size"),
            DecreaseFontSize => t!("cmd-decrease-font-size"),
            ResetFontSize => t!("cmd-reset-font-size"),
            ZoomIn => t!("cmd-zoom-in"),
            ZoomOut => t!("cmd-zoom-out"),
            ResetZoom => t!("cmd-reset-zoom"),
            ThemeAuto => t!("cmd-theme-auto"),
            ThemeLight => t!("cmd-theme-light"),
            ThemeDark => t!("cmd-theme-dark"),
            ToggleStickyScroll => t!("cmd-toggle-sticky-scroll"),
            ToggleWordWrap => t!("cmd-toggle-word-wrap"),
            ToggleMinimap => t!("cmd-toggle-minimap"),
            ToggleLineNumbers => t!("cmd-toggle-line-numbers"),
            ToggleStatusBar => t!("cmd-toggle-status-bar"),
            ToggleWhitespace => t!("cmd-toggle-whitespace"),
            NextDifference => t!("cmd-next-difference"),
            PreviousDifference => t!("cmd-previous-difference"),
            ToggleDiffLayout => t!("cmd-toggle-diff-layout"),
            ToggleTerminal => t!("cmd-toggle-terminal"),
            ToggleTerminalPanel => t!("cmd-toggle-terminal-panel"),
            EnableTerminal => t!("cmd-enable-terminal"),
            ClearTerminal => t!("cmd-clear-terminal"),
            TerminalCopy => t!("cmd-terminal-copy"),
            TerminalPaste => t!("cmd-terminal-paste"),
            NewTerminal => t!("cmd-new-terminal"),
            CloseTerminal => t!("cmd-close-terminal"),
            NextTerminal => t!("cmd-next-terminal"),
            PreviousTerminal => t!("cmd-previous-terminal"),
            SplitTerminal => t!("cmd-split-terminal"),
            NextTerminalPane => t!("cmd-next-terminal-pane"),
            PreviousTerminalPane => t!("cmd-previous-terminal-pane"),
            FocusTerminal1 => t!("cmd-terminal-1"),
            FocusTerminal2 => t!("cmd-terminal-2"),
            FocusTerminal3 => t!("cmd-terminal-3"),
            FocusTerminal4 => t!("cmd-terminal-4"),
            FocusTerminal5 => t!("cmd-terminal-5"),
            FocusTerminal6 => t!("cmd-terminal-6"),
            FocusTerminal7 => t!("cmd-terminal-7"),
            FocusTerminal8 => t!("cmd-terminal-8"),
            FocusTerminal9 => t!("cmd-terminal-9"),
            FindInTerminal => t!("cmd-find-in-terminal"),
            MaximizeTerminal => t!("cmd-maximize-terminal"),
            ScrollTerminalTop => t!("cmd-scroll-terminal-top"),
            ScrollTerminalBottom => t!("cmd-scroll-terminal-bottom"),
            ToggleTerminalPosition => t!("cmd-toggle-terminal-position"),
            InstallShellCommand => t!("cmd-install-shell-command"),
            UninstallShellCommand => t!("cmd-uninstall-shell-command"),
            RenameTerminal => t!("cmd-rename-terminal"),
            PreviousCommand => t!("cmd-previous-command"),
            NextCommand => t!("cmd-next-command"),
            FoldOutput => t!("cmd-fold-output"),
            UnfoldOutput => t!("cmd-unfold-output"),
            NextError => t!("cmd-next-error"),
            PreviousError => t!("cmd-previous-error"),
            SendToTerminal => t!("cmd-send-to-terminal"),
            TogglePreview => t!("cmd-toggle-preview"),
            MarkdownSourceMode => t!("cmd-markdown-source-mode"),
            ToggleReadOnly => t!("cmd-toggle-read-only"),
            ToggleReadOnlyAll => t!("cmd-toggle-read-only-all"),
        }
    }

    /// 返回命令在配置文件中的名字：变体名，首字母小写（如 `quickOpen`）。
    pub fn id(self) -> String {
        let name = format!("{self:?}");
        let mut chars = name.chars();
        chars.next().map_or_else(String::new, |first| {
            first.to_ascii_lowercase().to_string() + chars.as_str()
        })
    }

    /// 按配置文件中的名字 `id` 返回命令；不认识时返回 `None`。
    pub fn from_id(id: &str) -> Option<Action> {
        ACTIONS.iter().copied().find(|action| action.id() == id)
    }

    /// 返回命令所属的分组。
    pub fn group(self) -> Group {
        use Action::*;
        match self {
            ShowCommands
            | QuickOpen
            | RecentFiles
            | GoToSymbol
            | GoToLine
            | GoBack
            | GoForward
            | Settings
            | ReleaseNotes
            | Zhihu
            | GroupZhihuNotes
            | KeyboardShortcuts
            | RecordKeys
            | InstallShellCommand
            | UninstallShellCommand => Group::General,
            NewFile | OpenFile | OpenFolder | AddFolder | Save | SaveAs | SaveAll
            | MoveTabToWindow | ReloadAll | AlwaysOnTop | ImportAuto | ImportNotion
            | ImportFeishu | ImportDocx | ImportMarkdownFolder | ExportPdf | ExportHtml
            | ExportImage | ExportMarkdown | ExportDocx | SyncWorkspace | CloseTab
            | CloseOtherTabs | CloseAllTabs | ReopenClosed | NextTab | PreviousTab
            | CloseFolder | CloseWindow | CopyPath | CopyRelativePath | RevealInFinder
            | CopyActivePath | CopyKeyPath | RevealActiveFile | OpenInTerminal | Quit => {
                Group::File
            }
            NewWindow | OpenRecent | CopyReference | CopyAbsoluteReference => Group::File,
            Undo
            | Redo
            | Cut
            | Copy
            | Paste
            | SelectAll
            | ToggleComment
            | MarkdownBold
            | MarkdownItalic
            | MarkdownCode
            | MarkdownStrikethrough
            | MarkdownHighlight
            | MarkdownHeading1
            | MarkdownHeading2
            | MarkdownHeading3
            | MarkdownHeading4
            | MarkdownHeading5
            | MarkdownHeading6
            | MarkdownParagraph
            | MarkdownQuote
            | MarkdownOrderedList
            | MarkdownBulletList
            | MarkdownToggleTask
            | MarkdownPreserveLineBreaks
            | MarkdownCodeBlock
            | MarkdownMathBlock
            | MarkdownTable
            | MarkdownLink
            | MarkdownImage
            | MarkdownFocusMode
            | MarkdownTypewriterMode
            | MarkdownPastePlain
            | MarkdownCopy
            | MarkdownCopyRich
            | ToggleAttribution
            | PasteAsAi
            | PasteEditsFromAi
            | MarkSelectionAsAi
            | ClearSelectionAttribution
            | DeleteLine
            | DeleteAllLeft
            | IndentLines
            | OutdentLines
            | MoveLinesUp
            | MoveLinesDown
            | CopyLinesUp
            | CopyLinesDown
            | JoinLines
            | ExpandSelection
            | ShrinkSelection
            | AddCursorAbove
            | AddCursorBelow
            | AddNextOccurrence
            | SkipToNextOccurrence
            | SelectAllOccurrences
            | RemoveSecondaryCursors
            | AddCursorsToLineEnds
            | CursorUndo
            | CursorRedo
            | ColumnSelectUp
            | ColumnSelectDown
            | ColumnSelectLeft
            | ColumnSelectRight
            | JumpToBracket
            | TransformToUppercase
            | TransformToLowercase
            | TransformToTitlecase
            | SortLinesAscending
            | SortLinesDescending
            | TrimTrailingWhitespace
            | IndentUsingSpaces
            | IndentUsingTabs
            | ConvertIndentationToSpaces
            | ConvertIndentationToTabs
            | DetectIndentation
            | ChangeEndOfLine
            | ChangeLanguageMode
            | Fold
            | Unfold
            | ToggleFold
            | FoldRecursively
            | UnfoldRecursively
            | FoldAll
            | UnfoldAll
            | FoldLevel1
            | FoldLevel2
            | FoldLevel3
            | FoldLevel4
            | FoldLevel5
            | FoldLevel6
            | FoldLevel7
            | ToggleBookmark
            | NextBookmark
            | PreviousBookmark
            | ListBookmarks
            | ClearBookmarks => Group::Edit,
            Find | Replace | FindNext | FindPrevious | HighlightWord | ClearWordHighlights
            | ReplaceOne | ReplaceAll | SelectAllMatches | ToggleCase | ToggleWord
            | ToggleRegex | FilterLines | FindInFiles | ReplaceInFiles | ReplaceAllInFiles
            | NextResult | PreviousResult => Group::Find,
            RenameFile
            | DeleteFile
            | DeleteFilePermanently
            | OpenSelected
            | PreviewSelected
            | FindInFolder
            | CollapseFolders => Group::Tree,
            ToggleSidebar
            | FocusSidebar
            | ShowFiles
            | ShowOutline
            | IncreaseFontSize
            | DecreaseFontSize
            | ResetFontSize
            | ZoomIn
            | ZoomOut
            | ResetZoom
            | ThemeAuto
            | ThemeLight
            | ThemeDark
            | ToggleStickyScroll
            | ToggleWordWrap
            | ToggleMinimap
            | ToggleLineNumbers
            | ToggleStatusBar
            | ToggleWhitespace
            | TogglePreview
            | MarkdownSourceMode
            | ToggleReadOnly
            | ToggleReadOnlyAll
            | NextDifference
            | PreviousDifference
            | ToggleDiffLayout
            | ToggleTerminal
            | ToggleTerminalPanel
            | EnableTerminal
            | ClearTerminal
            | TerminalCopy
            | TerminalPaste
            | NewTerminal
            | CloseTerminal
            | NextTerminal
            | PreviousTerminal
            | SplitTerminal
            | NextTerminalPane
            | PreviousTerminalPane
            | FocusTerminal1
            | FocusTerminal2
            | FocusTerminal3
            | FocusTerminal4
            | FocusTerminal5
            | FocusTerminal6
            | FocusTerminal7
            | FocusTerminal8
            | FocusTerminal9
            | FindInTerminal
            | MaximizeTerminal
            | ScrollTerminalTop
            | ScrollTerminalBottom
            | ToggleTerminalPosition
            | RenameTerminal
            | PreviousCommand
            | NextCommand
            | FoldOutput
            | UnfoldOutput
            | NextError
            | PreviousError
            | SendToTerminal
            | SplitRight
            | SplitDown
            | MoveToSplitRight
            | MoveToSplitDown
            | Unsplit
            | NextPane
            | PreviousPane => Group::View,
        }
    }

    /// 是否为只在编辑 Markdown 时可用的命令：行内格式、段落类型、插入块和链接，以及专注、
    /// 打字机模式。
    pub fn markdown_only(self) -> bool {
        use Action::*;
        matches!(
            self,
            MarkdownBold
                | MarkdownItalic
                | MarkdownCode
                | MarkdownStrikethrough
                | MarkdownHighlight
                | MarkdownHeading1
                | MarkdownHeading2
                | MarkdownHeading3
                | MarkdownHeading4
                | MarkdownHeading5
                | MarkdownHeading6
                | MarkdownParagraph
                | MarkdownQuote
                | MarkdownOrderedList
                | MarkdownBulletList
                | MarkdownToggleTask
                | MarkdownPreserveLineBreaks
                | MarkdownCodeBlock
                | MarkdownMathBlock
                | MarkdownTable
                | MarkdownLink
                | MarkdownImage
                | MarkdownFocusMode
                | MarkdownTypewriterMode
                | MarkdownPastePlain
                | MarkdownCopy
                | ToggleAttribution
                | PasteAsAi
                | PasteEditsFromAi
                | MarkSelectionAsAi
                | ClearSelectionAttribution
        )
    }

    /// 光标在差异标签右侧时，是否把命令交给右侧对应的源文档执行。
    ///
    /// 「编辑」分组的命令默认都交给右侧，新加的编辑命令在差异里也能直接用；另外加上保存和
    /// 「选中全部匹配」。排除的是不改动文字、只作用于编辑器视图或文件设置的命令：折叠与书签
    /// 只对普通编辑器的视图有意义；缩进方式、缩进转换、检测缩进、换行符和语言模式改的是整份
    /// 文件的设置，不在差异里执行。
    pub fn edits_in_diff(self) -> bool {
        use Action::*;
        match self {
            Save | SelectAllMatches => true,
            Fold
            | Unfold
            | ToggleFold
            | FoldRecursively
            | UnfoldRecursively
            | FoldAll
            | UnfoldAll
            | FoldLevel1
            | FoldLevel2
            | FoldLevel3
            | FoldLevel4
            | FoldLevel5
            | FoldLevel6
            | FoldLevel7
            | ToggleBookmark
            | NextBookmark
            | PreviousBookmark
            | ListBookmarks
            | ClearBookmarks
            | IndentUsingSpaces
            | IndentUsingTabs
            | ConvertIndentationToSpaces
            | ConvertIndentationToTabs
            | DetectIndentation
            | ChangeEndOfLine
            | ChangeLanguageMode
            | MarkdownBold
            | MarkdownItalic
            | MarkdownCode
            | MarkdownStrikethrough
            | MarkdownHighlight
            | MarkdownHeading1
            | MarkdownHeading2
            | MarkdownHeading3
            | MarkdownHeading4
            | MarkdownHeading5
            | MarkdownHeading6
            | MarkdownParagraph
            | MarkdownQuote
            | MarkdownOrderedList
            | MarkdownBulletList
            | MarkdownToggleTask
            | MarkdownPreserveLineBreaks
            | MarkdownCodeBlock
            | MarkdownMathBlock
            | MarkdownTable
            | MarkdownLink
            | MarkdownImage
            | MarkdownFocusMode
            | MarkdownTypewriterMode
            | MarkdownPastePlain
            | MarkdownCopy
            | MarkdownCopyRich
            | ToggleAttribution
            | PasteAsAi
            | PasteEditsFromAi
            | MarkSelectionAsAi
            | ClearSelectionAttribution => false,
            _ => self.group() == Group::Edit,
        }
    }

    /// 焦点在终端里时，带 ⌘ 的全局快捷键是否还作用于这个命令。
    ///
    /// 编辑和查找的命令针对编辑区里的文档，在终端里按下不能改到看不见的文档，交给终端
    /// （粘贴由终端自己处理；复制、全选在终端里另有绑定）。
    pub fn reaches_terminal(self) -> bool {
        self == Action::Paste || !matches!(self.group(), Group::Edit | Group::Find)
    }

    /// 命令属于哪个可选模块；不属于任何模块的命令总是可用。
    pub fn module(self) -> Option<Module> {
        match self {
            Action::ToggleTerminal
            | Action::ToggleTerminalPanel
            | Action::ClearTerminal
            | Action::TerminalCopy
            | Action::TerminalPaste
            | Action::NewTerminal
            | Action::CloseTerminal
            | Action::NextTerminal
            | Action::PreviousTerminal
            | Action::SplitTerminal
            | Action::NextTerminalPane
            | Action::PreviousTerminalPane
            | Action::FocusTerminal1
            | Action::FocusTerminal2
            | Action::FocusTerminal3
            | Action::FocusTerminal4
            | Action::FocusTerminal5
            | Action::FocusTerminal6
            | Action::FocusTerminal7
            | Action::FocusTerminal8
            | Action::FocusTerminal9
            | Action::FindInTerminal
            | Action::MaximizeTerminal
            | Action::ScrollTerminalTop
            | Action::ScrollTerminalBottom
            | Action::ToggleTerminalPosition
            | Action::RenameTerminal
            | Action::PreviousCommand
            | Action::NextCommand
            | Action::FoldOutput
            | Action::UnfoldOutput
            | Action::NextError
            | Action::PreviousError
            | Action::SendToTerminal => Some(Module::Terminal),
            Action::ToggleAttribution
            | Action::PasteAsAi
            | Action::PasteEditsFromAi
            | Action::MarkSelectionAsAi
            | Action::ClearSelectionAttribution => Some(Module::Agent),
            _ => None,
        }
    }

    /// 该命令在当前构建配置下是否对外展示（未开启 `experimental-modules` 时屏蔽延期模块入口）。
    pub fn available_in_build(self) -> bool {
        if cfg!(feature = "experimental-modules") {
            return true;
        }
        if self.module().is_some() {
            return false;
        }
        !matches!(
            self,
            Action::EnableTerminal
                | Action::ImportAuto
                | Action::ImportNotion
                | Action::ImportFeishu
                | Action::ImportDocx
                | Action::ImportMarkdownFolder
                | Action::ExportDocx
                | Action::SyncWorkspace
                | Action::Zhihu
                | Action::GroupZhihuNotes
        )
    }

    /// 是否在命令面板中列出。
    ///
    /// 不列出的命令：命令面板自身（`ShowCommands`）、`RecordKeys`、剪贴板命令、`Quit`，以及
    /// 只在特定位置有意义、离开该位置就无法执行的命令（文件树中选中的项、查找条和搜索面板的
    /// 开关与翻页）。
    pub fn in_palette(self) -> bool {
        use Action::*;
        !matches!(
            self,
            ShowCommands
                | RecordKeys
                | Cut
                | Copy
                | Paste
                | TerminalCopy
                | TerminalPaste
                | FindNext
                | FindPrevious
                | ReplaceOne
                | ReplaceAll
                | SelectAllMatches
                | ColumnSelectUp
                | ColumnSelectDown
                | ColumnSelectLeft
                | ColumnSelectRight
                | ToggleCase
                | ToggleWord
                | ToggleRegex
                | ReplaceAllInFiles
                | NextResult
                | PreviousResult
                | RenameFile
                | DeleteFile
                | DeleteFilePermanently
                | OpenSelected
                | PreviewSelected
                | FindInFolder
                | Quit
        )
    }
}

/// 全部命令。
///
/// 命令面板按此顺序列出（最常用的在前），「快捷键」页先分组、再按此顺序排列。
pub const ACTIONS: &[Action] = {
    use Action::*;
    &[
        QuickOpen,
        RecentFiles,
        GoToSymbol,
        GoToLine,
        GoBack,
        GoForward,
        ShowCommands,
        Settings,
        ReleaseNotes,
        KeyboardShortcuts,
        RecordKeys,
        Find,
        Replace,
        FindNext,
        FindPrevious,
        HighlightWord,
        ClearWordHighlights,
        ReplaceOne,
        ReplaceAll,
        SelectAllMatches,
        ToggleCase,
        ToggleWord,
        ToggleRegex,
        FilterLines,
        FindInFiles,
        ReplaceInFiles,
        ReplaceAllInFiles,
        NextResult,
        PreviousResult,
        NewFile,
        NewWindow,
        OpenFile,
        OpenFolder,
        AddFolder,
        OpenRecent,
        Save,
        SaveAs,
        SaveAll,
        MoveTabToWindow,
        ReloadAll,
        AlwaysOnTop,
        ImportAuto,
        ImportNotion,
        ImportFeishu,
        ImportDocx,
        ImportMarkdownFolder,
        ExportPdf,
        ExportHtml,
        ExportImage,
        ExportMarkdown,
        ExportDocx,
        SyncWorkspace,
        Zhihu,
        GroupZhihuNotes,
        CloseTab,
        CloseOtherTabs,
        CloseAllTabs,
        ReopenClosed,
        NextTab,
        PreviousTab,
        SplitRight,
        SplitDown,
        MoveToSplitRight,
        MoveToSplitDown,
        Unsplit,
        NextPane,
        PreviousPane,
        CloseFolder,
        CloseWindow,
        CopyPath,
        CopyRelativePath,
        CopyReference,
        CopyAbsoluteReference,
        RevealInFinder,
        CopyActivePath,
        CopyKeyPath,
        RevealActiveFile,
        OpenInTerminal,
        Quit,
        Undo,
        Redo,
        Cut,
        Copy,
        Paste,
        SelectAll,
        ToggleComment,
        MarkdownBold,
        MarkdownItalic,
        MarkdownCode,
        MarkdownStrikethrough,
        MarkdownHighlight,
        MarkdownHeading1,
        MarkdownHeading2,
        MarkdownHeading3,
        MarkdownHeading4,
        MarkdownHeading5,
        MarkdownHeading6,
        MarkdownParagraph,
        MarkdownQuote,
        MarkdownOrderedList,
        MarkdownBulletList,
        MarkdownToggleTask,
        MarkdownPreserveLineBreaks,
        MarkdownCodeBlock,
        MarkdownMathBlock,
        MarkdownTable,
        MarkdownLink,
        MarkdownImage,
        MarkdownFocusMode,
        MarkdownTypewriterMode,
        MarkdownPastePlain,
        MarkdownCopy,
        MarkdownCopyRich,
        ToggleAttribution,
        PasteAsAi,
        PasteEditsFromAi,
        MarkSelectionAsAi,
        ClearSelectionAttribution,
        DeleteLine,
        DeleteAllLeft,
        IndentLines,
        OutdentLines,
        MoveLinesUp,
        MoveLinesDown,
        CopyLinesUp,
        CopyLinesDown,
        JoinLines,
        ExpandSelection,
        ShrinkSelection,
        AddCursorAbove,
        AddCursorBelow,
        AddNextOccurrence,
        SkipToNextOccurrence,
        SelectAllOccurrences,
        RemoveSecondaryCursors,
        AddCursorsToLineEnds,
        CursorUndo,
        CursorRedo,
        ColumnSelectUp,
        ColumnSelectDown,
        ColumnSelectLeft,
        ColumnSelectRight,
        JumpToBracket,
        TransformToUppercase,
        TransformToLowercase,
        TransformToTitlecase,
        SortLinesAscending,
        SortLinesDescending,
        TrimTrailingWhitespace,
        IndentUsingSpaces,
        IndentUsingTabs,
        ConvertIndentationToSpaces,
        ConvertIndentationToTabs,
        DetectIndentation,
        ChangeEndOfLine,
        ChangeLanguageMode,
        Fold,
        Unfold,
        ToggleFold,
        FoldRecursively,
        UnfoldRecursively,
        FoldAll,
        UnfoldAll,
        FoldLevel1,
        FoldLevel2,
        FoldLevel3,
        FoldLevel4,
        FoldLevel5,
        FoldLevel6,
        FoldLevel7,
        ToggleBookmark,
        NextBookmark,
        PreviousBookmark,
        ListBookmarks,
        ClearBookmarks,
        RenameFile,
        DeleteFile,
        DeleteFilePermanently,
        OpenSelected,
        PreviewSelected,
        FindInFolder,
        CollapseFolders,
        ToggleSidebar,
        FocusSidebar,
        ShowFiles,
        ShowOutline,
        IncreaseFontSize,
        DecreaseFontSize,
        ResetFontSize,
        ZoomIn,
        ZoomOut,
        ResetZoom,
        ThemeAuto,
        ThemeLight,
        ThemeDark,
        ToggleStickyScroll,
        ToggleWordWrap,
        ToggleMinimap,
        ToggleLineNumbers,
        ToggleStatusBar,
        ToggleWhitespace,
        TogglePreview,
        MarkdownSourceMode,
        ToggleReadOnly,
        ToggleReadOnlyAll,
        ToggleTerminal,
        ToggleTerminalPanel,
        EnableTerminal,
        NewTerminal,
        ClearTerminal,
        TerminalCopy,
        TerminalPaste,
        FindInTerminal,
        MaximizeTerminal,
        ScrollTerminalTop,
        ScrollTerminalBottom,
        ToggleTerminalPosition,
        InstallShellCommand,
        UninstallShellCommand,
        RenameTerminal,
        CloseTerminal,
        NextTerminal,
        PreviousTerminal,
        SplitTerminal,
        NextTerminalPane,
        PreviousTerminalPane,
        FocusTerminal1,
        FocusTerminal2,
        FocusTerminal3,
        FocusTerminal4,
        FocusTerminal5,
        FocusTerminal6,
        FocusTerminal7,
        FocusTerminal8,
        FocusTerminal9,
        PreviousCommand,
        NextCommand,
        FoldOutput,
        UnfoldOutput,
        NextError,
        PreviousError,
        SendToTerminal,
        NextDifference,
        PreviousDifference,
        ToggleDiffLayout,
    ]
};
