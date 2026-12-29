//! Availability and dispatch for desktop application menus (macOS menu bar and Windows/Linux app menu).

pub(crate) mod spec;
pub(crate) use spec::DesktopMenuState;

use plinth_config::ThemeChoice;
use plinth_editor::PreviewMode;
use plinth_i18n::t;

use crate::app::{App, Focus};
use crate::keymap::{Action, Module};

use super::context_menu::{MenuButton, MenuCommand, MenuEntry, MenuTarget, menu_below};
use spec::DesktopEntry;

impl App {
    pub(crate) fn desktop_menu_state(&self, action: Action) -> DesktopMenuState {
        use Action::*;

        let doc = self.editor.active();
        let field = self.focus.is_field();
        let accepts_copy = field
            || self.focus.in_terminal()
            || self.focus == Focus::Tree && self.editor.workspace.is_some()
            || self.focus == Focus::Editor && doc.is_some();
        let writable_text =
            doc.is_some_and(|doc| doc.edits_text() && doc.text_editable() && !doc.is_locked());
        let modal = self.settings.open || self.overlays.form_dialog.is_some();
        let hidden = !action.available_in_build()
            || match action.module() {
                Some(Module::Agent) => !self.agent_enabled(),
                Some(Module::Terminal) => !self.terminal_enabled(),
                None => action == EnableTerminal && self.terminal_enabled(),
            };
        let enabled = !hidden
            && self.overlays.alert.is_none()
            && self.action_available(action)
            && match action {
                Undo | Redo | Cut | Copy | Paste | SelectAll if modal => field,
                _ if modal => false,
                action if action.markdown_only() && action != ToggleAttribution => {
                    self.focus == Focus::Editor && self.markdown_writing()
                }
                Copy | SelectAll => accepts_copy,
                Paste => {
                    field
                        || self.focus.in_terminal()
                        || self.focus == Focus::Tree && self.editor.workspace.is_some()
                        || self.focus == Focus::Editor
                            && (writable_text || self.editable_diff_active())
                }
                Undo | Redo => {
                    field
                        || self.focus == Focus::Editor
                            && (writable_text || self.editable_diff_active())
                }
                Cut => {
                    field
                        || self.focus == Focus::Tree && self.editor.workspace.is_some()
                        || self.focus == Focus::Editor
                            && (writable_text || self.editable_diff_active())
                }
                ImportAuto | ImportNotion | ImportFeishu | ImportDocx | ImportMarkdownFolder => {
                    !cfg!(target_arch = "wasm32")
                }
                SyncWorkspace | GroupZhihuNotes => {
                    !cfg!(target_arch = "wasm32") && self.editor.root().is_some()
                }
                Zhihu => !cfg!(target_arch = "wasm32"),
                Save | SaveAs | ExportPdf | ExportHtml | ExportImage | ExportMarkdown
                | ExportDocx | MarkdownCopyRich | CloseTab => doc.is_some(),
                ReopenClosed => !self.history.closed.is_empty(),
                CloseFolder => self.editor.root().is_some(),
                RevealActiveFile | CopyActivePath | CopyRelativePath | CopyReference => {
                    doc.is_some_and(|doc| doc.path.is_some())
                }
                OpenInTerminal => {
                    self.editor.root().is_some() || doc.is_some_and(|d| d.path.is_some())
                }
                PreviousTab | NextTab => self.editor.tab_count() > 1,
                ToggleDiffLayout => doc.is_some_and(|doc| doc.diff.is_some()),
                Find if self.focus.in_terminal() => self.terminal.tab().is_some(),
                FindNext | FindPrevious if self.focus.in_terminal() => self.terminal.find.is_some(),
                Find | FindNext | FindPrevious | GoToLine | GoToSymbol => doc.is_some(),
                Replace => !self.focus.in_terminal() && doc.is_some(),
                FindInFiles | ReplaceInFiles => self.editor.root().is_some(),
                ToggleReadOnly => doc.is_some(),
                ToggleComment | IndentLines | OutdentLines | MoveLinesUp | MoveLinesDown => {
                    self.focus == Focus::Editor && writable_text
                }
                _ => true,
            };
        let checked = match action {
            ThemeAuto => self.theme_choice == ThemeChoice::Auto,
            ThemeLight => self.theme_choice == ThemeChoice::Light,
            ThemeDark => self.theme_choice == ThemeChoice::Dark,
            ToggleSidebar => self.panels.sidebar.visible,
            ToggleStatusBar => self.status_bar_shown(),
            ToggleTerminalPanel => self.terminal.open,
            ToggleLineNumbers => self.config.line_numbers.unwrap_or(true),
            ToggleWordWrap => self.config.word_wrap.unwrap_or(false),
            ToggleStickyScroll => self.config.sticky_scroll.unwrap_or(true),
            ToggleMinimap => self.config.minimap.unwrap_or(false),
            ToggleDiffLayout => self.config.diff_inline.unwrap_or(false),
            ToggleReadOnly => doc.is_some_and(|doc| doc.is_locked()),
            MarkdownSourceMode => doc.is_some_and(|doc| doc.preview_mode() == PreviewMode::Source),
            MarkdownFocusMode => self.config.markdown_focus.unwrap_or(false),
            MarkdownTypewriterMode => self.config.markdown_typewriter.unwrap_or(false),
            ToggleAttribution => doc.is_some_and(|doc| self.attribution_highlights_visible(doc.id)),
            _ => false,
        };
        DesktopMenuState {
            enabled,
            checked,
            hidden,
        }
    }

    pub(in crate::app) fn run_desktop_menu_action(&mut self, action: Action) {
        use Action::*;

        if !self.desktop_menu_state(action).enabled {
            return;
        }
        if self.focus.is_field() && self.run_field_edit_action(action) {
            return;
        }
        if self.focus.in_terminal() {
            match action {
                Find => return self.open_terminal_find(),
                FindNext => return self.terminal_find_step(false),
                FindPrevious => return self.terminal_find_step(true),
                _ => {}
            }
        }
        self.run_action(action);
    }

    /// 打开或收起非 macOS 桌面端左上角主菜单（`☰` / 单按 `Alt`）。
    pub(in crate::app) fn toggle_app_menu(&mut self) {
        if self.overlays.menu_button == Some(MenuButton::AppMenu) {
            self.dismiss_popup();
            return;
        }
        self.dismiss_popup();
        let button = self.layout.app_menu_button;
        let at = if button.w > 0.0 && button.h > 0.0 {
            menu_below(button)
        } else {
            (crate::theme::ISLAND_MARGIN + 8.0, crate::theme::TOP_BAR_END)
        };
        self.open_button_menu(MenuButton::AppMenu, MenuTarget::AppMenu, at);
    }

    /// 构造非 macOS 桌面端左上角主菜单的多级结构（与 macOS 菜单栏共享命令定义）。
    pub(in crate::app) fn app_menu_entries(&self) -> Vec<MenuEntry> {
        let sections = [
            (t!("menu-file"), spec::file_entries(true)),
            (t!("menu-edit"), spec::edit_entries()),
            (t!("menu-paragraph"), spec::paragraph_entries()),
            (t!("menu-format"), spec::format_entries()),
            (t!("menu-view"), spec::view_entries(true)),
            (t!("menu-help"), spec::help_entries()),
        ];
        let mut entries: Vec<MenuEntry> = sections
            .into_iter()
            .filter_map(|(title, items)| {
                let children = self.desktop_popup_section(&items);
                (!children.is_empty()).then(|| MenuEntry::Submenu(title.to_owned(), children))
            })
            .collect();
        entries.push(MenuEntry::Separator);
        for action in [Action::ShowCommands, Action::QuickOpen, Action::Settings] {
            entries.push(MenuEntry::Item(
                MenuCommand::DesktopAction(action),
                self.desktop_menu_state(action).enabled,
            ));
        }
        entries.push(MenuEntry::Separator);
        entries.push(MenuEntry::Item(
            MenuCommand::DesktopAction(Action::Quit),
            self.desktop_menu_state(Action::Quit).enabled,
        ));
        entries
    }

    fn desktop_popup_section(&self, raw: &[DesktopEntry]) -> Vec<MenuEntry> {
        let mut items = Vec::new();
        for entry in raw {
            match *entry {
                DesktopEntry::Command(action) => {
                    let state = self.desktop_menu_state(action);
                    if !state.hidden {
                        items.push(MenuEntry::Item(
                            MenuCommand::DesktopAction(action),
                            state.enabled,
                        ));
                    }
                }
                DesktopEntry::Group(title, actions) => {
                    let children: Vec<MenuEntry> = actions
                        .iter()
                        .filter_map(|&action| {
                            let state = self.desktop_menu_state(action);
                            (!state.hidden).then_some(MenuEntry::Item(
                                MenuCommand::DesktopAction(action),
                                state.enabled,
                            ))
                        })
                        .collect();
                    if !children.is_empty() {
                        items.push(MenuEntry::Submenu(title.to_owned(), children));
                    }
                }
                DesktopEntry::Link(label, url) => {
                    items.push(MenuEntry::Item(MenuCommand::OpenLink(label, url), true));
                }
                DesktopEntry::ToggleFullscreen => {
                    let enabled = self.overlays.alert.is_none()
                        && !self.settings.open
                        && self.overlays.form_dialog.is_none();
                    items.push(MenuEntry::Item(MenuCommand::ToggleFullscreen, enabled));
                }
                DesktopEntry::Divider => {
                    if items.last().is_some_and(|e| *e != MenuEntry::Separator) {
                        items.push(MenuEntry::Separator);
                    }
                }
            }
        }
        if items.last() == Some(&MenuEntry::Separator) {
            items.pop();
        }
        items
    }
}
