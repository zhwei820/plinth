//! 设置项的显示名称、说明文案、控件种类与离散选项文案映射。

use plinth_i18n::t;

use super::{Setting, SettingControl};

impl Setting {
    /// 返回设置项左侧显示的名称。
    pub fn label(self) -> &'static str {
        match self {
            Setting::Language => t!("settings-language"),
            Setting::RestoreWindow => t!("settings-restore-window"),
            Setting::RemoteImages => t!("settings-remote-images"),
            Setting::UiZoom => t!("settings-ui-zoom"),
            Setting::StatusBar => t!("settings-status-bar"),
            Setting::AppMenuButton => t!("settings-app-menu-button"),
            Setting::SelectionToolbar => t!("settings-selection-toolbar"),
            Setting::MarkdownShortcuts => t!("settings-markdown-shortcuts"),
            Setting::OpenFolder => t!("settings-open-folder"),
            Setting::WorkspaceImageFolder => t!("settings-workspace-image-folder"),
            Setting::ImageFolder => t!("settings-image-folder"),
            Setting::ImageName => t!("settings-image-name"),
            #[cfg(not(target_arch = "wasm32"))]
            Setting::SyncAddICloudFolder => t!("settings-sync-add-icloud"),
            #[cfg(not(target_arch = "wasm32"))]
            Setting::SyncAddFolder => t!("settings-sync-add-folder"),
            #[cfg(not(target_arch = "wasm32"))]
            Setting::SyncNow => t!("settings-sync-now"),
            #[cfg(not(target_arch = "wasm32"))]
            Setting::SyncProfilesFile => t!("settings-sync-profiles-file"),
            Setting::SyncConflictPolicy => t!("settings-sync-conflict-policy"),
            Setting::WorkspaceConfig => t!("settings-workspace-config"),
            Setting::ImportLocalizeImages => t!("settings-import-localize-images"),
            Setting::ImportOpenAfter => t!("settings-import-open-after"),
            Setting::ExportPreset => t!("settings-export-preset"),
            #[cfg(not(target_arch = "wasm32"))]
            Setting::ExportPresetsFile => t!("settings-export-presets-file"),
            Setting::ExportPdfPageSize => t!("settings-export-pdf-page-size"),
            Setting::ExportHtmlInlineAssets => t!("settings-export-html-inline-assets"),
            Setting::ExportMarkdownFrontMatter => t!("settings-export-markdown-front-matter"),
            #[cfg(not(target_arch = "wasm32"))]
            Setting::ExportPandocPath => t!("settings-export-pandoc-path"),
            Setting::Theme => t!("settings-theme"),
            Setting::LightTheme => t!("settings-light-theme"),
            Setting::DarkTheme => t!("settings-dark-theme"),
            #[cfg(not(target_arch = "wasm32"))]
            Setting::ThemesDirectory => t!("settings-themes-directory"),
            #[cfg(not(target_arch = "wasm32"))]
            Setting::InstallTheme => t!("settings-install-theme"),
            Setting::BodyFont => t!("settings-body-font"),
            Setting::CodeFont => t!("settings-code-font"),
            Setting::MarkdownFontSize => t!("settings-markdown-font-size"),
            Setting::LineHeight => t!("settings-line-height"),
            Setting::LetterSpacing => t!("settings-letter-spacing"),
            Setting::ContentWidth => t!("settings-content-width"),
            Setting::ParagraphSpacing => t!("settings-paragraph-spacing"),
            Setting::EditorFont => t!("settings-editor-font"),
            Setting::EditorSize => t!("settings-editor-size"),
            Setting::TabWidth => t!("settings-tab-width"),
            Setting::AutoSave => t!("settings-auto-save"),
            Setting::HotExit => t!("settings-hot-exit"),
            Setting::ConfirmClose => t!("settings-confirm-close"),
            Setting::RestoreFolder => t!("settings-restore-folder"),
            Setting::DropFolder => t!("settings-drop-folder"),
            Setting::StickyScroll => t!("settings-sticky-scroll"),
            Setting::WordWrap => t!("settings-word-wrap"),
            Setting::WholeLines => t!("settings-whole-lines"),
            Setting::Minimap => t!("settings-minimap"),
            Setting::LineNumbers => t!("settings-line-numbers"),
            Setting::DiffInline => t!("settings-diff-inline"),
            Setting::ExperimentalAgent => t!("settings-experimental-agent"),
            Setting::ExperimentalExtensions => t!("settings-experimental-extensions"),
            Setting::ExtensionsDirectory => t!("settings-extensions-directory"),
            Setting::ExtensionsReload => t!("settings-extensions-reload"),
            Setting::AttributionEnabled => t!("settings-attribution-enabled"),
            Setting::AttributionShowHighlights => t!("settings-attribution-highlights"),
            Setting::AgentInstallSkill => t!("settings-agent-install-skill"),
            Setting::AgentSetupPrompt => t!("settings-agent-setup-prompt"),
            Setting::AgentInstallGuide => t!("settings-agent-install-guide"),
            Setting::AgentInstallCli => t!("settings-agent-install-cli"),
            Setting::AgentCliExamples => t!("settings-agent-cli-examples"),
            Setting::AgentHookCommand => t!("settings-agent-hook-cmd"),
            Setting::RenderWhitespace => t!("settings-render-whitespace"),
            Setting::Outline => t!("settings-outline"),
            Setting::CompactFolders => t!("settings-compact-folders"),
            Setting::PreviewOnClick => t!("settings-preview-on-click"),
            Setting::ReplaceTabOnClick => t!("settings-replace-tab-on-click"),
            Setting::DefaultMarkdownApp => t!("settings-default-markdown-app"),
            Setting::MarkdownLineNumbers => t!("settings-markdown-line-numbers"),
            Setting::MarkdownPreserveLineBreaks => t!("settings-markdown-preserve-line-breaks"),
            Setting::MarkdownFocus => t!("settings-markdown-focus"),
            Setting::MarkdownTypewriter => t!("settings-markdown-typewriter"),
            Setting::CheckUpdates => t!("settings-check-updates"),
            Setting::Version => t!("settings-version"),
            Setting::Website => t!("settings-website"),
            Setting::Repository => "GitHub",
            Setting::License => t!("settings-license"),
            Setting::Updates => t!("settings-updates"),
            Setting::ReleaseNotes => t!("settings-release-notes"),
            Setting::TerminalShell => t!("settings-terminal-shell"),
            Setting::TerminalPosition => t!("settings-terminal-position"),
            Setting::TerminalTabPosition => t!("settings-terminal-tab-position"),
            Setting::TerminalFont => t!("settings-terminal-font"),
            Setting::TerminalSize => t!("settings-terminal-size"),
            Setting::TerminalCopyOnSelect => t!("settings-terminal-copy-on-select"),
            Setting::TerminalConfirmClose => t!("settings-terminal-confirm-close"),
            Setting::TerminalPrompt => t!("settings-terminal-prompt"),
            Setting::TerminalShellIntegration => t!("settings-terminal-shell-integration"),
            Setting::TerminalApplicationPriority => t!("settings-terminal-application-priority"),
            Setting::TerminalOptionAsMeta => t!("settings-terminal-option-as-meta"),
            Setting::SystemProxy => t!("settings-system-proxy"),
            Setting::TerminalModule => t!("settings-enable-terminal-module"),
            Setting::KeySearch => t!("settings-key-search"),
        }
    }

    /// 返回名称下方的说明文字；没有说明时返回 `None`。
    pub fn description(self) -> Option<&'static str> {
        match self {
            Setting::Language if cfg!(target_os = "macos") => {
                Some(t!("settings-language-menu-desc"))
            }
            Setting::RestoreWindow => Some(t!("settings-restore-window-desc")),
            Setting::RemoteImages => Some(t!("settings-remote-images-desc")),
            Setting::AppMenuButton => Some(t!("settings-app-menu-button-desc")),
            Setting::SelectionToolbar => Some(t!("settings-selection-toolbar-desc")),
            Setting::MarkdownShortcuts => Some(t!("settings-markdown-shortcuts-desc")),
            Setting::MarkdownPreserveLineBreaks => {
                Some(t!("settings-markdown-preserve-line-breaks-desc"))
            }
            Setting::OpenFolder => Some(t!("settings-open-folder-desc")),
            Setting::ImageFolder => Some(t!("settings-image-folder-desc")),
            Setting::WorkspaceImageFolder => Some(t!("settings-workspace-image-folder-desc")),
            Setting::ImageName => Some(t!("settings-image-name-desc")),
            #[cfg(not(target_arch = "wasm32"))]
            Setting::SyncAddICloudFolder => Some(t!("settings-sync-add-icloud-desc")),
            #[cfg(not(target_arch = "wasm32"))]
            Setting::SyncAddFolder => Some(t!("settings-sync-add-folder-desc")),
            #[cfg(not(target_arch = "wasm32"))]
            Setting::SyncNow => Some(t!("settings-sync-now-desc")),
            #[cfg(not(target_arch = "wasm32"))]
            Setting::SyncProfilesFile => Some(t!("settings-sync-profiles-file-desc")),
            Setting::SyncConflictPolicy => Some(t!("settings-sync-conflict-policy-desc")),
            Setting::WorkspaceConfig => Some(t!("settings-workspace-config-path")),
            Setting::ImportLocalizeImages => Some(t!("settings-import-localize-images-desc")),
            Setting::ImportOpenAfter => Some(t!("settings-import-open-after-desc")),
            Setting::ExportPreset => Some(t!("settings-export-preset-desc")),
            #[cfg(not(target_arch = "wasm32"))]
            Setting::ExportPresetsFile => Some(t!("settings-export-presets-file-desc")),
            Setting::ExportPdfPageSize => Some(t!("settings-export-pdf-page-size-desc")),
            Setting::ExportHtmlInlineAssets => Some(t!("settings-export-html-inline-assets-desc")),
            Setting::ExportMarkdownFrontMatter => {
                Some(t!("settings-export-markdown-front-matter-desc"))
            }
            #[cfg(not(target_arch = "wasm32"))]
            Setting::ExportPandocPath => Some(t!("settings-export-pandoc-path-desc")),
            Setting::TerminalModule => Some(t!("settings-terminal-module-desc")),
            Setting::ContentWidth => Some(t!("settings-content-width-desc")),
            Setting::LetterSpacing => Some(t!("settings-letter-spacing-desc")),
            Setting::AutoSave => Some(t!("settings-auto-save-desc")),
            Setting::HotExit => Some(t!("settings-hot-exit-desc")),
            Setting::ConfirmClose => Some(t!("settings-confirm-close-desc")),
            Setting::RestoreFolder => Some(t!("settings-restore-folder-desc")),
            Setting::DropFolder => Some(t!("settings-drop-folder-desc")),
            Setting::StickyScroll => Some(t!("settings-sticky-scroll-desc")),
            Setting::WordWrap => Some(t!("settings-word-wrap-desc")),
            Setting::WholeLines => Some(t!("settings-whole-lines-desc")),
            Setting::Outline => Some(t!("settings-outline-desc")),
            Setting::CompactFolders => Some(t!("settings-compact-folders-desc")),
            Setting::PreviewOnClick => Some(t!("settings-preview-on-click-desc")),
            Setting::ReplaceTabOnClick => Some(t!("settings-replace-tab-on-click-desc")),
            Setting::DefaultMarkdownApp => Some(t!("settings-default-markdown-app-desc")),
            Setting::Minimap => Some(t!("settings-minimap-desc")),
            Setting::LineNumbers => Some(t!("settings-line-numbers-desc")),
            Setting::DiffInline => Some(t!("settings-diff-inline-desc")),
            Setting::ExperimentalAgent => Some(t!("settings-experimental-agent-desc")),
            Setting::ExperimentalExtensions => Some(t!("settings-experimental-extensions-desc")),
            Setting::ExtensionsDirectory => Some(t!("settings-extensions-directory-desc")),
            Setting::ExtensionsReload => Some(t!("settings-extensions-reload-desc")),
            Setting::AttributionEnabled => Some(t!("settings-attribution-enabled-desc")),
            Setting::AttributionShowHighlights => Some(t!("settings-attribution-highlights-desc")),
            Setting::AgentInstallSkill => Some(t!("settings-agent-install-skill-desc")),
            Setting::AgentSetupPrompt => Some(t!("settings-agent-setup-prompt-desc")),
            Setting::AgentInstallCli => Some(t!("settings-agent-install-cli-desc")),
            Setting::AgentCliExamples => Some(t!("settings-agent-cli-examples-desc")),
            Setting::AgentHookCommand => Some(t!("settings-agent-hook-cmd-desc")),
            Setting::RenderWhitespace => Some(t!("settings-render-whitespace-desc")),
            Setting::CheckUpdates => Some(t!("settings-check-updates-desc")),
            // 绘制时换成当前的更新状态（`UpdateState`）。
            Setting::Updates => Some(t!("settings-updates-off")),
            Setting::SystemProxy => Some(t!("settings-system-proxy-desc")),
            Setting::TerminalShell => Some(t!("settings-terminal-shell-desc")),
            Setting::TerminalCopyOnSelect => Some(t!("settings-terminal-copy-on-select-desc")),
            Setting::TerminalConfirmClose => Some(t!("settings-terminal-confirm-close-desc")),
            Setting::TerminalPrompt => Some(t!("settings-terminal-prompt-desc")),
            Setting::TerminalShellIntegration => {
                Some(t!("settings-terminal-shell-integration-desc"))
            }
            Setting::TerminalOptionAsMeta => Some(t!("settings-terminal-option-as-meta-desc")),
            Setting::TerminalApplicationPriority => {
                Some(t!("settings-terminal-application-priority-desc"))
            }
            _ => None,
        }
    }

    /// 是否属于主题管理操作条。
    pub(crate) fn is_theme_action(self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        return matches!(self, Setting::InstallTheme | Setting::ThemesDirectory);
        #[cfg(target_arch = "wasm32")]
        false
    }

    /// 返回设置项右侧的控件种类。
    pub fn control(self) -> SettingControl {
        match self {
            Setting::EditorFont | Setting::TerminalFont => SettingControl::Font,
            Setting::EditorSize | Setting::TerminalSize | Setting::TabWidth | Setting::UiZoom => {
                SettingControl::Stepper
            }
            Setting::WorkspaceImageFolder | Setting::ImageFolder | Setting::ImageName => {
                SettingControl::Text
            }
            #[cfg(not(target_arch = "wasm32"))]
            Setting::ExportPandocPath => SettingControl::Text,
            Setting::Theme => SettingControl::Themes,
            Setting::LightTheme | Setting::DarkTheme => SettingControl::Choice,
            Setting::RestoreWindow
            | Setting::RemoteImages
            | Setting::StatusBar
            | Setting::AppMenuButton
            | Setting::SelectionToolbar
            | Setting::MarkdownShortcuts
            | Setting::AutoSave
            | Setting::HotExit
            | Setting::ConfirmClose
            | Setting::RestoreFolder
            | Setting::CompactFolders
            | Setting::PreviewOnClick
            | Setting::ReplaceTabOnClick
            | Setting::StickyScroll
            | Setting::WordWrap
            | Setting::WholeLines
            | Setting::Minimap
            | Setting::Outline
            | Setting::LineNumbers
            | Setting::DiffInline
            | Setting::ExperimentalAgent
            | Setting::ExperimentalExtensions
            | Setting::AttributionEnabled
            | Setting::AttributionShowHighlights
            | Setting::MarkdownLineNumbers
            | Setting::MarkdownPreserveLineBreaks
            | Setting::MarkdownFocus
            | Setting::MarkdownTypewriter
            | Setting::CheckUpdates
            | Setting::SystemProxy
            | Setting::TerminalModule
            | Setting::TerminalCopyOnSelect
            | Setting::TerminalConfirmClose
            | Setting::TerminalPrompt
            | Setting::TerminalShellIntegration
            | Setting::TerminalApplicationPriority
            | Setting::ImportLocalizeImages
            | Setting::ImportOpenAfter
            | Setting::ExportHtmlInlineAssets => SettingControl::Switch,
            Setting::TerminalShell
            | Setting::MarkdownFontSize
            | Setting::LineHeight
            | Setting::LetterSpacing
            | Setting::ContentWidth
            | Setting::ParagraphSpacing => SettingControl::Command,
            Setting::BodyFont
            | Setting::CodeFont
            | Setting::RenderWhitespace
            | Setting::TerminalPosition
            | Setting::TerminalTabPosition
            | Setting::TerminalOptionAsMeta
            | Setting::DropFolder
            | Setting::Language
            | Setting::OpenFolder
            | Setting::SyncConflictPolicy
            | Setting::ExportPreset
            | Setting::ExportPdfPageSize
            | Setting::ExportMarkdownFrontMatter => SettingControl::Choice,
            Setting::KeySearch => SettingControl::Search,
            Setting::Version => SettingControl::CopyValue,
            Setting::ReleaseNotes
            | Setting::Website
            | Setting::Repository
            | Setting::License
            | Setting::AgentInstallGuide => SettingControl::Link,
            #[cfg(not(target_arch = "wasm32"))]
            Setting::ThemesDirectory
            | Setting::InstallTheme
            | Setting::SyncAddICloudFolder
            | Setting::SyncAddFolder
            | Setting::SyncNow
            | Setting::SyncProfilesFile
            | Setting::ExportPresetsFile => SettingControl::Button,
            Setting::Updates
            | Setting::DefaultMarkdownApp
            | Setting::WorkspaceConfig
            | Setting::AgentInstallSkill
            | Setting::AgentSetupPrompt
            | Setting::AgentInstallCli
            | Setting::AgentCliExamples
            | Setting::AgentHookCommand
            | Setting::ExtensionsDirectory
            | Setting::ExtensionsReload => SettingControl::Button,
        }
    }
}

/// 返回「Markdown 预览正文宽度」中选项 `choice` 的名字。
pub fn text_width_label(choice: plinth_config::TextWidth) -> &'static str {
    use plinth_config::TextWidth::{Full, Standard, Wide};
    match choice {
        Standard => t!("settings-text-width-standard"),
        Wide => t!("settings-text-width-wide"),
        Full => t!("settings-text-width-full"),
    }
}

/// 返回「拖入目录」设置中选项 `choice` 的名字。
pub fn drop_folder_label(choice: plinth_config::FolderDrop) -> &'static str {
    use plinth_config::FolderDrop::{Add, Ask, Open};

    match choice {
        Ask => t!("settings-drop-folder-ask"),
        Add => t!("settings-drop-folder-add"),
        Open => t!("settings-drop-folder-open"),
    }
}

/// 返回「空白符」设置中选项 `choice` 的名字。
pub fn whitespace_label(choice: plinth_config::RenderWhitespace) -> &'static str {
    use plinth_config::RenderWhitespace::{All, None, Selection, Trailing};
    match choice {
        None => t!("settings-render-whitespace-none"),
        Selection => t!("settings-render-whitespace-selection"),
        Trailing => t!("settings-render-whitespace-trailing"),
        All => t!("settings-render-whitespace-all"),
    }
}

/// 返回「Meta 键」设置中选项 `choice` 的名字。
pub fn option_as_meta_label(choice: plinth_config::OptionAsMeta) -> &'static str {
    use plinth_config::OptionAsMeta::{Both, Left, None, Right};
    match choice {
        Left => t!("settings-terminal-option-as-meta-left"),
        Right => t!("settings-terminal-option-as-meta-right"),
        Both => t!("settings-terminal-option-as-meta-both"),
        None => t!("settings-terminal-option-as-meta-none"),
    }
}

/// 返回「PDF 默认纸张尺寸」选项 `choice` 的显示文字。
pub fn pdf_page_size_label(choice: plinth_config::PdfPageSize) -> &'static str {
    use plinth_config::PdfPageSize::{A4, A5, Letter};
    match choice {
        A4 => t!("settings-export-pdf-a4"),
        Letter => t!("settings-export-pdf-letter"),
        A5 => t!("settings-export-pdf-a5"),
    }
}

/// 返回「导出 Markdown YAML Front Matter」选项 `choice` 的显示文字。
pub fn front_matter_export_label(choice: plinth_config::FrontMatterExport) -> &'static str {
    use plinth_config::FrontMatterExport::{Keep, Strip};
    match choice {
        Keep => t!("settings-export-front-matter-keep"),
        Strip => t!("settings-export-front-matter-strip"),
    }
}

/// 返回「同步冲突处理策略」选项 `choice` 的显示文字。
pub fn sync_conflict_policy_label(choice: plinth_config::SyncConflictPolicy) -> &'static str {
    use plinth_config::SyncConflictPolicy::{AlwaysAsk, AutoMerge};
    match choice {
        AutoMerge => t!("settings-sync-conflict-auto"),
        AlwaysAsk => t!("settings-sync-conflict-ask"),
    }
}
