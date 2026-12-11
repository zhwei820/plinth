//! 设置页分类、各页分组与设置搜索匹配逻辑。

use super::*;
use plinth_i18n::t;

/// 设置的一个分类，对应左侧分类栏中的一项和右侧的一页。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsPage {
    #[default]
    General,
    Appearance,
    Editor,
    Workspace,
    /// 导入与导出：导入默认策略、导出默认规则与外部工具。
    ImportExport,
    /// 连接 Agent：Skill 安装、CLI 工具与 AI 内容归属配置。
    Agent,
    /// 扩展与插件（Beta）：管理本地 L0/L1 扩展包与目录。
    Extensions,
    /// 终端：默认 shell、面板位置、字体、字号和终端行为。
    Terminal,
    /// 快捷键：只列出键位，不含设置项，整页由 [`KeysLayout`] 单独布局。
    Keys,
}

/// 各可选模块是否开启：决定分类栏列出哪些页。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Modules {
    pub terminal: bool,
    pub agent: bool,
    pub extensions: bool,
}

/// 一页中的一组设置项，共用一块底色，可以带标题。
#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    /// 组标题；为 `None` 时不显示标题。
    pub title: Option<&'static str>,
    /// 组内的设置项，从上到下排列。
    pub items: Vec<Setting>,
}

impl SettingsPage {
    /// 全部分类，顺序与分类栏从上到下的顺序一致。
    pub const ALL: [SettingsPage; 9] = [
        SettingsPage::General,
        SettingsPage::Appearance,
        SettingsPage::Editor,
        SettingsPage::Workspace,
        SettingsPage::ImportExport,
        SettingsPage::Keys,
        SettingsPage::Terminal,
        SettingsPage::Agent,
        SettingsPage::Extensions,
    ];

    /// 返回分类栏列出的分类，顺序同 [`Self::ALL`]；模块关闭时不列出它的那一页。
    pub fn listed(modules: Modules) -> impl Iterator<Item = SettingsPage> {
        Self::ALL.into_iter().filter(move |&page| match page {
            SettingsPage::Terminal => modules.terminal,
            SettingsPage::Agent => modules.agent,
            SettingsPage::Extensions => modules.extensions,
            _ => true,
        })
    }

    /// 返回分类的标题。
    pub fn title(self) -> &'static str {
        match self {
            SettingsPage::Appearance => t!("settings-page-appearance"),
            SettingsPage::Editor => t!("settings-page-editor"),
            SettingsPage::Agent => t!("settings-page-agent"),
            SettingsPage::Extensions => t!("settings-page-extensions"),
            SettingsPage::Terminal => t!("settings-page-terminal"),
            SettingsPage::Keys => t!("settings-page-keys"),
            SettingsPage::General => t!("settings-page-general"),
            SettingsPage::Workspace => t!("settings-page-workspace"),
            #[cfg(feature = "experimental-modules")]
            SettingsPage::ImportExport => t!("settings-page-import-export"),
            #[cfg(not(feature = "experimental-modules"))]
            SettingsPage::ImportExport => t!("settings-page-export"),
        }
    }

    /// 返回这一页的各组设置项，组内的项从上到下排列。
    pub fn sections(self) -> Vec<Section> {
        self.sections_for_platform(cfg!(target_os = "macos"))
    }

    pub(crate) fn sections_for_platform(self, macos: bool) -> Vec<Section> {
        let group = |title, items| Section {
            title: Some(title),
            items,
        };
        match self {
            SettingsPage::General => {
                let mut system = vec![Setting::Language, Setting::RestoreWindow];
                if macos {
                    system.push(Setting::DefaultMarkdownApp);
                }
                vec![
                    group(t!("settings-section-system"), system),
                    #[cfg(feature = "experimental-modules")]
                    group(
                        t!("settings-section-modules"),
                        vec![
                            Setting::TerminalModule,
                            Setting::ExperimentalAgent,
                            Setting::ExperimentalExtensions,
                        ],
                    ),
                    group(
                        t!("settings-section-updates-network"),
                        vec![
                            Setting::CheckUpdates,
                            Setting::Updates,
                            Setting::SystemProxy,
                            Setting::RemoteImages,
                        ],
                    ),
                    group(
                        t!("settings-section-diagnostics"),
                        vec![Setting::Version, Setting::ReleaseNotes],
                    ),
                    group(
                        t!("settings-section-resources"),
                        vec![Setting::Website, Setting::Repository, Setting::License],
                    ),
                ]
            }
            SettingsPage::Appearance => {
                let fonts = vec![
                    Setting::BodyFont,
                    Setting::CodeFont,
                    Setting::MarkdownFontSize,
                ];
                vec![
                    Section {
                        title: Some(t!("settings-section-theme")),
                        items: vec![
                            Setting::Theme,
                            Setting::LightTheme,
                            Setting::DarkTheme,
                            #[cfg(not(target_arch = "wasm32"))]
                            Setting::InstallTheme,
                            #[cfg(not(target_arch = "wasm32"))]
                            Setting::ThemesDirectory,
                        ],
                    },
                    Section {
                        title: Some(t!("settings-section-fonts")),
                        items: fonts,
                    },
                    Section {
                        title: Some(t!("settings-section-typography")),
                        items: vec![
                            Setting::LineHeight,
                            Setting::LetterSpacing,
                            Setting::ContentWidth,
                            Setting::ParagraphSpacing,
                        ],
                    },
                    {
                        let mut interface = vec![Setting::UiZoom, Setting::StatusBar];
                        #[cfg(not(target_arch = "wasm32"))]
                        if !macos {
                            interface.push(Setting::AppMenuButton);
                        }
                        group(t!("settings-section-interface"), interface)
                    },
                ]
            }
            SettingsPage::Editor => vec![
                group(
                    t!("settings-section-markdown-writing"),
                    vec![
                        Setting::SelectionToolbar,
                        Setting::MarkdownShortcuts,
                        Setting::MarkdownLineNumbers,
                        Setting::MarkdownPreserveLineBreaks,
                        Setting::MarkdownFocus,
                        Setting::MarkdownTypewriter,
                    ],
                ),
                group(
                    t!("settings-section-source"),
                    vec![
                        Setting::EditorFont,
                        Setting::EditorSize,
                        Setting::TabWidth,
                        Setting::LineNumbers,
                        Setting::WordWrap,
                        Setting::WholeLines,
                        Setting::StickyScroll,
                        Setting::Minimap,
                        Setting::RenderWhitespace,
                    ],
                ),
                group(t!("settings-section-diff"), vec![Setting::DiffInline]),
            ],
            SettingsPage::Workspace => {
                let mut sections = vec![
                    group(
                        t!("settings-section-save-restore"),
                        vec![
                            Setting::AutoSave,
                            Setting::HotExit,
                            Setting::ConfirmClose,
                            Setting::RestoreFolder,
                        ],
                    ),
                    group(
                        t!("settings-section-folders-tabs"),
                        vec![
                            Setting::OpenFolder,
                            Setting::DropFolder,
                            Setting::PreviewOnClick,
                            Setting::ReplaceTabOnClick,
                        ],
                    ),
                    group(
                        t!("settings-section-tree-outline"),
                        vec![Setting::CompactFolders, Setting::Outline],
                    ),
                    group(
                        t!("settings-section-attachments"),
                        vec![
                            Setting::WorkspaceImageFolder,
                            Setting::ImageFolder,
                            Setting::ImageName,
                        ],
                    ),
                ];
                {
                    let mut sync_items = Vec::new();
                    #[cfg(not(target_arch = "wasm32"))]
                    {
                        if macos || cfg!(windows) {
                            sync_items.push(Setting::SyncAddICloudFolder);
                        }
                        sync_items.push(Setting::SyncAddFolder);
                        #[cfg(feature = "experimental-modules")]
                        {
                            sync_items.push(Setting::SyncNow);
                            sync_items.push(Setting::SyncProfilesFile);
                        }
                    }
                    sync_items.push(Setting::SyncConflictPolicy);
                    sections.push(group(t!("settings-section-sync-folders"), sync_items));
                }
                sections.push(group(
                    t!("settings-section-workspace-config"),
                    vec![Setting::WorkspaceConfig],
                ));
                sections
            }
            SettingsPage::ImportExport => {
                #[cfg_attr(
                    not(all(not(target_arch = "wasm32"), feature = "experimental-modules")),
                    allow(unused_mut)
                )]
                let mut sections = vec![
                    #[cfg(feature = "experimental-modules")]
                    group(
                        t!("settings-section-import-defaults"),
                        vec![Setting::ImportLocalizeImages, Setting::ImportOpenAfter],
                    ),
                    group(t!("settings-section-export-defaults"), {
                        let mut items = vec![Setting::ExportPreset];
                        #[cfg(all(not(target_arch = "wasm32"), feature = "experimental-modules"))]
                        items.push(Setting::ExportPresetsFile);
                        items.extend([
                            Setting::ExportPdfPageSize,
                            Setting::ExportHtmlInlineAssets,
                            Setting::ExportMarkdownFrontMatter,
                        ]);
                        items
                    }),
                ];
                #[cfg(all(not(target_arch = "wasm32"), feature = "experimental-modules"))]
                sections.push(group(
                    t!("settings-section-external-tools"),
                    vec![Setting::ExportPandocPath],
                ));
                sections
            }
            SettingsPage::Agent => vec![
                Section {
                    title: Some(t!("settings-section-agent-skill")),
                    items: vec![Setting::AgentInstallSkill],
                },
                Section {
                    title: Some(t!("settings-section-agent-prompt")),
                    items: vec![Setting::AgentSetupPrompt, Setting::AgentInstallGuide],
                },
                Section {
                    title: Some(t!("settings-section-agent-cli")),
                    items: vec![Setting::AgentInstallCli, Setting::AgentCliExamples],
                },
                Section {
                    title: Some(t!("settings-section-attribution")),
                    items: vec![
                        Setting::AttributionEnabled,
                        Setting::AttributionShowHighlights,
                        Setting::AgentHookCommand,
                    ],
                },
            ],
            SettingsPage::Extensions => vec![Section {
                title: Some(t!("settings-section-extensions-manage")),
                items: vec![Setting::ExtensionsDirectory, Setting::ExtensionsReload],
            }],
            SettingsPage::Terminal => {
                let mut behavior = vec![Setting::TerminalApplicationPriority];
                if macos {
                    behavior.push(Setting::TerminalOptionAsMeta);
                }
                behavior.extend([Setting::TerminalCopyOnSelect, Setting::TerminalConfirmClose]);
                vec![
                    group(
                        t!("settings-section-terminal-shell"),
                        vec![
                            Setting::TerminalShell,
                            Setting::TerminalPrompt,
                            Setting::TerminalShellIntegration,
                        ],
                    ),
                    group(
                        t!("settings-section-terminal-layout"),
                        vec![
                            Setting::TerminalPosition,
                            Setting::TerminalTabPosition,
                            Setting::TerminalFont,
                            Setting::TerminalSize,
                        ],
                    ),
                    group(t!("settings-section-terminal-input"), behavior),
                ]
            }
            SettingsPage::Keys => Vec::new(),
        }
    }

    /// 返回这一页的第一项；切换到这一页时选中第一项。
    pub fn first(self) -> Setting {
        match self {
            SettingsPage::Keys => Setting::KeySearch,
            page => page.sections()[0].items[0],
        }
    }
}

/// Search page names, section names, labels and descriptions in display order.
pub fn search_sections(query: &str, modules: Modules) -> Vec<(SettingsPage, Section)> {
    let query = query.to_lowercase();
    let words: Vec<_> = query.split_whitespace().collect();
    let mut found = Vec::new();
    for page in SettingsPage::listed(modules) {
        let page_name = page.title().to_lowercase();
        let sections = if page == SettingsPage::Keys {
            vec![Section {
                title: None,
                items: vec![Setting::KeySearch],
            }]
        } else {
            page.sections()
        };
        for mut section in sections {
            let group_name = section.title.unwrap_or_default().to_lowercase();
            section.items.retain(|setting| {
                words.iter().all(|word| {
                    page_name.contains(word) || group_name.contains(word) || setting.matches(word)
                })
            });
            if !section.items.is_empty() {
                found.push((page, section));
            }
        }
    }
    found
}
