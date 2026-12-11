//! 设置页弹出菜单的分发与项目上下文同步。

use std::borrow::Cow;

use super::*;

impl App {
    pub(in crate::app) fn set_settings_language(&mut self, choice: plinth_i18n::LocaleChoice) {
        let had_external = self.extensions.state.active_locale.is_some()
            || plinth_i18n::external_locale().is_some();
        if had_external {
            self.extensions.state.active_locale = None;
            self.extensions.save_state();
            plinth_i18n::clear_external_locale();
        }
        if !had_external && self.config.language.unwrap_or_default() == choice {
            return;
        }
        self.config.language = Some(choice);
        crate::set_locale(choice.resolve());
        let _ = self.apply_fonts();
        self.settings_search_changed();
        self.save_config();
    }

    pub(crate) fn set_settings_project(&mut self, project: (Option<PathBuf>, Option<PathBuf>)) {
        self.settings.project = project;
        self.refresh_project_attribution();
        self.request_redraw();
    }

    pub(crate) fn settings_workspace_config(&self) -> Option<PathBuf> {
        let root = self
            .settings
            .project
            .0
            .as_deref()
            .or_else(|| self.editor.root())?;
        Some(plinth_config::WorkspaceLayout::new(root).config_path())
    }

    fn open_settings_workspace_config(&mut self) {
        let Some(path) = self.settings_workspace_config() else {
            return;
        };
        if !self.may_be_file(&path) {
            self.notify(
                NoticeKind::Warning,
                t!(
                    "settings-workspace-config-missing",
                    path = path.display().to_string()
                ),
            );
        } else if self.settings.standalone {
            self.link
                .shared
                .request(crate::plinth::Request::SettingsOpenFile(path));
        } else {
            self.close_settings();
            self.open_path(&path);
        }
    }

    /// 设置菜单触发器当前显示的值，布局和绘制使用同一段文字。
    pub(crate) fn settings_popup_label(&self, setting: Setting) -> Cow<'_, str> {
        use crate::layout::{
            content_width_label, drop_folder_label, font_size_label, front_matter_export_label,
            language_label, letter_spacing_label, line_height_label, open_folder_label,
            option_as_meta_label, paragraph_spacing_label, pdf_page_size_label,
            sync_conflict_policy_label, whitespace_label,
        };

        let label = match setting {
            Setting::LightTheme => return Cow::Owned(self.theme_dropdown_label(false)),
            Setting::DarkTheme => return Cow::Owned(self.theme_dropdown_label(true)),
            Setting::Language => {
                if self.extensions_enabled()
                    && let Some((_, loc)) = self.extensions.active_localization()
                {
                    return Cow::Borrowed(&loc.name);
                }
                language_label(self.config.language.unwrap_or_default())
            }
            Setting::OpenFolder => open_folder_label(self.config.open_folder_in_new_window),
            Setting::BodyFont | Setting::CodeFont => {
                let configured = if setting == Setting::BodyFont {
                    &self.config.markdown_body_font
                } else {
                    &self.config.editor_font
                };
                plinth_config::font_list(configured.as_deref())
                    .first()
                    .copied()
                    .unwrap_or_else(|| t!("settings-follow-theme"))
            }
            Setting::MarkdownFontSize => {
                let effective = (self.config.markdown_custom_font_size != Some(false))
                    .then_some(self.config.markdown_font_size)
                    .flatten();
                return Cow::Owned(font_size_label(effective));
            }
            Setting::LineHeight => {
                return Cow::Owned(line_height_label(self.config.markdown_line_height));
            }
            Setting::LetterSpacing => {
                return Cow::Owned(letter_spacing_label(self.config.markdown_letter_spacing));
            }
            Setting::ContentWidth => {
                return Cow::Owned(content_width_label(
                    self.config.markdown_content_width,
                    self.config.markdown_text_width,
                ));
            }
            Setting::ParagraphSpacing => {
                return Cow::Owned(paragraph_spacing_label(
                    self.config.markdown_paragraph_spacing,
                ));
            }
            Setting::RenderWhitespace => {
                whitespace_label(self.config.render_whitespace.unwrap_or_default())
            }
            Setting::DropFolder => drop_folder_label(self.config.drop_folder.unwrap_or_default()),
            Setting::ExportPreset => {
                let idx = self
                    .export_presets
                    .presets
                    .iter()
                    .position(|p| p.id == self.export_presets.active_id)
                    .unwrap_or(0);
                return self.export_preset_label(idx);
            }
            Setting::ExportPdfPageSize => {
                pdf_page_size_label(self.config.export_pdf_page_size.unwrap_or_default())
            }
            Setting::ExportMarkdownFrontMatter => front_matter_export_label(
                self.config.export_markdown_front_matter.unwrap_or_default(),
            ),
            Setting::SyncConflictPolicy => {
                sync_conflict_policy_label(self.config.sync_conflict_policy.unwrap_or_default())
            }
            Setting::TerminalPosition if self.terminal_right() => {
                t!("settings-terminal-position-right")
            }
            Setting::TerminalPosition => t!("settings-terminal-position-bottom"),
            Setting::TerminalTabPosition if self.config.terminal_vertical_tabs == Some(true) => {
                t!("settings-terminal-tab-position-right")
            }
            Setting::TerminalTabPosition => t!("settings-terminal-tab-position-top"),
            Setting::TerminalOptionAsMeta => option_as_meta_label(
                self.config
                    .option_as_meta
                    .unwrap_or(plinth_config::OptionAsMeta::Left),
            ),
            Setting::TerminalShell => match self.configured_shell() {
                Some(shell) => return Cow::Owned(shell.name),
                None => t!("settings-terminal-shell-default"),
            },
            _ => "",
        };
        Cow::Borrowed(label)
    }

    /// 在 `setting` 所在行的下方弹出该设置项的菜单，或执行「连接 Agent」页中的复制/安装动作。
    pub(in crate::app) fn settings_open_menu(&mut self, setting: Setting) {
        let copy_and_mark = |app: &mut App, text: &str| {
            app.settings.selected = setting;
            app.set_clipboard(text.to_owned(), false);
            app.settings.copied = Some((setting, Instant::now() + Duration::from_millis(1600)));
            app.flash_done(t!("settings-copied"));
        };
        match setting {
            #[cfg(not(target_arch = "wasm32"))]
            Setting::ThemesDirectory => {
                self.settings.selected = setting;
                let result = crate::theme::registry::ensure_directory()
                    .and_then(|path| crate::system::open_with_default_app(&path));
                if let Err(error) = result {
                    self.flash(t!("settings-link-open-failed", error = error.to_string()));
                }
                return;
            }
            #[cfg(not(target_arch = "wasm32"))]
            Setting::InstallTheme => {
                self.settings.selected = setting;
                self.pick(Pick::InstallTheme);
                return;
            }
            Setting::AgentInstallSkill => {
                copy_and_mark(self, "npx skills add DEEIX-AI/plinth");
                return;
            }
            Setting::AgentSetupPrompt => {
                copy_and_mark(
                    self,
                    "Install the Plinth skill and CLI by following https://github.com/DEEIX-AI/plinth/blob/main/docs/AGENT_INSTALL.md",
                );
                return;
            }
            Setting::AgentInstallCli => {
                self.settings.selected = setting;
                match crate::shell_command::install_agent_cli() {
                    Ok(_) => self.flash_done(t!("settings-cli-installed-toast")),
                    Err(e) => self.notify(
                        NoticeKind::Error,
                        t!("settings-cli-install-failed", error = e.to_string()),
                    ),
                }
                self.request_redraw();
                return;
            }
            Setting::AgentCliExamples => {
                copy_and_mark(
                    self,
                    "plinth-cli ls\nplinth-cli outline notes/draft.md\nplinth-cli read notes/draft.md --json\nplinth-cli guide",
                );
                return;
            }
            Setting::AgentHookCommand => {
                copy_and_mark(
                    self,
                    "plinth-cli attr hook --workspace . --harness claude --event post --json",
                );
                return;
            }
            Setting::ExtensionsDirectory => {
                self.settings.selected = setting;
                #[cfg(not(target_arch = "wasm32"))]
                self.open_extensions_dir();
                return;
            }
            Setting::ExtensionsReload => {
                self.settings.selected = setting;
                self.reload_extensions();
                return;
            }
            Setting::WorkspaceConfig => return self.open_settings_workspace_config(),
            #[cfg(not(target_arch = "wasm32"))]
            Setting::SyncAddICloudFolder => {
                self.settings.selected = setting;
                self.add_icloud_sync_folder();
                return;
            }
            #[cfg(not(target_arch = "wasm32"))]
            Setting::SyncAddFolder => {
                self.settings.selected = setting;
                self.pick(Pick::AddSyncFolder);
                return;
            }
            #[cfg(not(target_arch = "wasm32"))]
            Setting::SyncNow => {
                self.settings.selected = setting;
                if self.settings.standalone {
                    self.link
                        .shared
                        .request(crate::plinth::Request::SettingsSyncWorkspace);
                } else {
                    self.sync_active_workspace();
                }
                return;
            }
            #[cfg(not(target_arch = "wasm32"))]
            Setting::SyncProfilesFile => {
                self.settings.selected = setting;
                self.open_sync_profiles_file();
                return;
            }
            #[cfg(not(target_arch = "wasm32"))]
            Setting::ExportPresetsFile => {
                self.settings.selected = setting;
                self.open_export_presets_file();
                return;
            }
            Setting::DefaultMarkdownApp => {
                self.settings.selected = setting;
                #[cfg(all(target_os = "macos", not(test)))]
                match crate::macos::set_default_markdown_app() {
                    Ok(()) => {
                        self.settings.default_markdown_status =
                            crate::macos::default_markdown_status();
                        self.flash_done(t!("settings-default-markdown-app-toast"));
                    }
                    Err(e) => self.notify(
                        NoticeKind::Error,
                        t!("settings-default-markdown-app-failed", error = e),
                    ),
                }
                #[cfg(test)]
                if self.settings.default_markdown_status == DefaultMarkdownStatus::Available {
                    self.settings.default_markdown_status = DefaultMarkdownStatus::Default;
                    self.flash_done(t!("settings-default-markdown-app-toast"));
                }
                self.request_redraw();
                return;
            }
            _ => {}
        }

        let Some(row) = self.settings_layout().row(setting).copied() else {
            return;
        };
        let target = match setting {
            Setting::LightTheme => {
                if self.theme_choice == ThemeChoice::Dark {
                    return;
                }
                MenuTarget::LightTheme
            }
            Setting::DarkTheme => {
                if self.theme_choice == ThemeChoice::Light {
                    return;
                }
                MenuTarget::DarkTheme
            }
            Setting::Language => MenuTarget::SettingsLanguage,
            Setting::OpenFolder => MenuTarget::OpenFolderMode,
            Setting::BodyFont => MenuTarget::BodyFont,
            Setting::CodeFont => MenuTarget::CodeFont,
            Setting::MarkdownFontSize => MenuTarget::MarkdownFontSize,
            Setting::LineHeight => MenuTarget::LineHeight,
            Setting::LetterSpacing => MenuTarget::LetterSpacing,
            Setting::ContentWidth => MenuTarget::ContentWidth,
            Setting::ParagraphSpacing => MenuTarget::ParagraphSpacing,
            Setting::RenderWhitespace => MenuTarget::Whitespace,
            Setting::DropFolder => MenuTarget::DropFolder,
            Setting::SyncConflictPolicy => MenuTarget::SyncConflictPolicy,
            Setting::ExportPreset => MenuTarget::ExportPreset,
            Setting::ExportPdfPageSize => MenuTarget::ExportPdfPageSize,
            Setting::ExportMarkdownFrontMatter => MenuTarget::ExportMarkdownFrontMatter,
            Setting::TerminalPosition => MenuTarget::TerminalPosition,
            Setting::TerminalTabPosition => MenuTarget::TerminalTabPosition,
            Setting::TerminalOptionAsMeta => MenuTarget::OptionAsMeta,
            Setting::EditorFont | Setting::TerminalFont => MenuTarget::Font(setting),
            Setting::TerminalShell => {
                self.settings.selected = setting;
                return self.open_context_menu(MenuTarget::DefaultShell, menu_below(row.control));
            }
            Setting::Updates => return self.settings_check_updates(),
            _ => return,
        };
        self.settings.selected = setting;
        let (_, y) = menu_below(row.control);
        self.open_context_menu(target, (row.control.right(), y));
    }
}
