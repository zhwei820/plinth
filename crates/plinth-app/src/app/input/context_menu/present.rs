//! 弹出菜单：右键点中的是什么、各项的文字和勾选、交给系统菜单显示。

use plinth_i18n::t;

use super::*;

/// 菜单中一项需要的数据，由 `Prepared` 持有，弹出菜单时借给系统菜单。
#[cfg(target_os = "macos")]
struct Prepared {
    label: MenuLabel,
    /// 快捷键的按键字符和修饰键位。
    key: (String, usize),
    icon: Option<Image>,
    /// 图标的逻辑尺寸（宽，高）。
    icon_size: (f32, f32),
    enabled: bool,
    checked: bool,
    /// 按住 `⌥` 时代替前一项（[`MenuEntry::Alternate`]）。
    alternate: bool,
    tag: isize,
    children: Vec<Option<Prepared>>,
}

#[cfg(target_os = "macos")]
impl Prepared {
    fn item(&self) -> crate::macos::MenuItem<'_> {
        crate::macos::MenuItem {
            title: &self.label.title,
            detail: self.label.detail.as_deref(),
            subtitle: self.label.subtitle.as_deref(),
            tooltip: self.label.tooltip.as_deref(),
            icon: self.icon.as_ref().map(|image| crate::macos::MenuIcon {
                image,
                size: self.icon_size,
            }),
            key: &self.key.0,
            modifiers: self.key.1,
            enabled: self.enabled,
            checked: self.checked,
            alternate: self.alternate,
            tag: self.tag,
            submenu: self
                .children
                .iter()
                .map(|c| c.as_ref().map(Prepared::item))
                .collect(),
        }
    }
}

/// 命令 `command` 的菜单项图标的逻辑尺寸（宽，高）。
#[cfg(target_os = "macos")]
fn menu_icon_size(command: MenuCommand) -> (f32, f32) {
    match command {
        MenuCommand::ShowTab(_) => (super::popup::TAB_LIST_ICON, super::popup::TAB_LIST_ICON),
        _ => MENU_ICON,
    }
}

impl App {
    fn add_link_copy_entries(&self, menu: &mut Vec<MenuEntry>) {
        if let Some((_, text)) = &self.preview.markdown.menu_link {
            menu.extend([
                MenuEntry::Separator,
                MenuEntry::Item(MenuCommand::CopyLinkText, !text.is_empty()),
                MenuEntry::Item(MenuCommand::CopyLinkAddress, true),
            ]);
        }
    }

    /// 处理右键点击（macOS 上也包括 `⌃` 单击）：点在标签上弹出标签菜单，点在文件树里弹出
    /// 文件树菜单，点在编辑区里弹出编辑区菜单。
    ///
    /// 文件树中点中的那一行先被选中，点在空白处表示根目录。其他位置没有菜单。设置浮层或
    /// 快速打开面板打开时不处理。
    pub(in crate::app) fn context_click(&mut self, x: f32, y: f32) {
        if self.settings.open
            && let Some(part) = self.settings_part_at(x, y)
        {
            match part {
                SettingsPart::KeyRow(action) => {
                    self.cancel_key_edit();
                    self.open_context_menu(MenuTarget::Shortcut(action), (x, y));
                    return;
                }
                #[cfg(not(target_arch = "wasm32"))]
                SettingsPart::Action(setting @ (Setting::LightTheme | Setting::DarkTheme)) => {
                    let dark = setting == Setting::DarkTheme;
                    if let Some(custom_index) = self.active_custom_theme_index(dark) {
                        self.open_context_menu(MenuTarget::CustomTheme(custom_index), (x, y));
                    }
                    return;
                }
                _ => {}
            }
        }
        if self.settings.open || self.overlays.form_dialog.is_some() || self.overlays.picker.open {
            return;
        }

        // 正在输入名字时点击了右键：先提交名字，与点击其他位置时相同。
        if self.panels.name_input.is_some()
            && !self.name_input_rect().is_some_and(|r| r.contains(x, y))
        {
            self.submit_name_input();
        }

        let tab = self
            .tab_at(x, y)
            .and_then(|(index, _)| self.editor.documents.get(index));
        let title = self.hits.document_title.contains(x, y);
        let document = tab.or_else(|| self.editor.active().filter(|_| title));
        let target = if let Some(doc) = document {
            MenuTarget::Tab(doc.id)
        } else if self.sidebar_flat_list()
            && self.panels.sidebar.visible
            && self.layout.tree.contains(x, y)
            && self.editor.workspace.is_some()
        {
            self.focus = Focus::Tree;
            let path = self
                .flat_row_at(y)
                .and_then(|i| self.panels.sidebar.flat_notes.items.get(i))
                .map(|item| item.path.clone());
            MenuTarget::Tree(path)
        } else if self.panels.sidebar.visible
            && self.layout.sidebar.contains(x, y)
            && self
                .notebook_folder_heading()
                .is_some_and(|r| r.contains(x, y))
        {
            if let Some(ws) = &mut self.editor.workspace {
                ws.select(None);
            }
            self.focus = Focus::Tree;
            MenuTarget::Tree(None)
        } else if self.sidebar_flat_list()
            && self.panels.sidebar.visible
            && self.layout.tree.contains(x, y)
            && self.editor.workspace.is_some()
        {
            self.focus = Focus::Tree;
            let path = self
                .flat_row_at(y)
                .and_then(|i| self.panels.sidebar.flat_notes.items.get(i))
                .map(|item| item.path.clone());
            MenuTarget::Tree(path)
        } else if self.panels.sidebar.visible
            && self.panels.sidebar.view == SidebarView::Files
            && (self.layout.tree.contains(x, y) || self.in_tree_overflow(x, y))
            && self.editor.workspace.is_some()
        {
            let row = self.tree_row_at(y);
            let segment = row.and_then(|i| self.tree_segment_at(i, x));
            let notebook = self.notebook_sidebar();
            let Some(ws) = &mut self.editor.workspace else {
                return;
            };
            // 点在选区里的一行上时菜单作用于选中的各项，否则只选这一行。
            if !row.is_some_and(|i| ws.is_selected(i))
                || (notebook && row.is_some_and(|i| ws.is_folder_row(&ws.rows()[i].path)))
            {
                ws.select(row);
            }
            // 点在合并显示的一行上时，菜单作用于点中的那一级目录。
            if let Some(i) = row.filter(|_| !ws.multi_selected()) {
                ws.select_segment(i, segment.as_deref());
            }
            self.focus = Focus::Tree;
            MenuTarget::Tree(row.map(|i| segment.unwrap_or_else(|| ws.rows()[i].path.clone())))
        } else if let Some((path, m)) = self.search_context_target(x, y) {
            MenuTarget::SearchResult(path, m)
        } else if let Some((id, right)) = self.diff_context_target(x, y) {
            MenuTarget::Diff(id, right)
        } else if let Some(id) = self.terminal_tab_context_target(x, y) {
            MenuTarget::TerminalTab(id)
        } else if let Some(block) = self.terminal_context_target(x, y) {
            MenuTarget::Terminal(block)
        } else if self.property_context_menu_at(x, y) {
            return;
        } else if self.markdown_context_target(x, y) {
            MenuTarget::Markdown
        } else if !cfg!(target_arch = "wasm32")
            && self
                .shown_picture()
                .is_some_and(|(_, area)| area.contains(x, y))
            && !self.over_corner_card(x, y)
            && let Some(path) = self.editor.active().and_then(|doc| doc.path.clone())
        {
            MenuTarget::Picture(path)
        } else if let Some(id) = self.editor_context_target(x, y) {
            MenuTarget::Editor(id)
        } else {
            return;
        };

        self.open_context_menu(target, (x, y));
    }

    /// 右键点在搜索面板的一个结果行上：选中这一行，焦点给结果列表，返回它（文件路径，第几处
    /// 匹配）。
    fn search_context_target(&mut self, x: f32, y: f32) -> Option<(PathBuf, Option<usize>)> {
        if !self.panel_shown() {
            return None;
        }
        if !self.panel_parts().results.contains(x, y) || !self.panel_rect().contains(x, y) {
            return None;
        }
        let index = self.result_row_at(y)?;
        self.panels.global.select_row(index);
        self.focus = Focus::Results;
        self.panels.global.selected.clone()
    }

    /// 返回右键点击处所在的编辑区文档；该位置不应弹出编辑区菜单时返回 `None`。
    ///
    /// 点在选区外时光标先移到点击处；点在选区内时保留选区，菜单作用于该选区。查找条、
    /// 跳转条、右上角的冲突卡片和提示条覆盖的区域，以及不显示文本的文档没有菜单。
    fn editor_context_target(&mut self, x: f32, y: f32) -> Option<DocumentId> {
        let l = self.layout;
        let covered = l.search.contains(x, y)
            || (self.bars.goto_input.is_some() && self.prompt_bar().contains(x, y))
            || self.over_corner_card(x, y);
        if covered || !l.editor.contains(x, y) {
            return None;
        }

        let pos = self.pos_at(x.max(l.text.x), y)?;
        let doc = self.editor.active_mut()?;
        if !doc.shows_text() {
            return None;
        }
        if !(doc.selection.from()..=doc.selection.to()).contains(&pos) {
            doc.selection = Selection::point(pos);
            doc.goal_cell = None;
        }
        let id = doc.id;

        self.focus = Focus::Editor;
        self.ime.preedit.clear();
        Some(id)
    }

    /// 右键点在终端的标签上：它成为正在看的标签，返回它的编号。
    fn terminal_tab_context_target(&mut self, x: f32, y: f32) -> Option<u16> {
        let index = match crate::layout::hit(&self.hits.terminal, x, y)? {
            crate::app::terminal::HeaderHit::Tab(i) | crate::app::terminal::HeaderHit::Close(i) => {
                i
            }
            _ => return None,
        };
        self.activate_terminal_tab(index);
        self.focus = Focus::Terminal;
        self.terminal.tabs.get(index).map(|t| t.id)
    }

    /// 右键点在终端面板的网格上（标签栏以下）：焦点给终端，弹终端的菜单；返回点着的命令块。
    ///
    /// 程序要了鼠标时右键已经上报给程序了，到不了这里（按着 `⇧` 时才到）。
    fn terminal_context_target(&mut self, x: f32, y: f32) -> Option<Option<u32>> {
        let card = self.layout.terminal;
        let hit = card.contains(x, y)
            && y >= card.y + crate::app::terminal::header_height(card)
            && self.terminal.tab().is_some();
        if !hit {
            return None;
        }
        self.focus = Focus::Terminal;
        Some(self.terminal_block_under(x, y))
    }

    /// 右键点在 YAML 属性行或嵌套节点上时直接打开属性类型/操作菜单。
    fn property_context_menu_at(&mut self, x: f32, y: f32) -> bool {
        use plinth_richtext::overlay::PropertyControl;
        if !self.note_properties_available() || !self.preview.markdown.area.contains(x, y) {
            return false;
        }
        let target =
            self.hits
                .markdown_links
                .iter()
                .enumerate()
                .rev()
                .find_map(|(index, (rect, _))| {
                    if rect.contains(x, y) {
                        self.hits.property_control(index).cloned()
                    } else {
                        None
                    }
                });
        match target {
            Some(PropertyControl::Row(index, _)) => self.open_property_menu(Some(index), (x, y)),
            Some(PropertyControl::Nested(path, _)) => self.open_nested_property_menu(&path, (x, y)),
            _ => return false,
        }
        true
    }

    /// 为 `target` 生成菜单项，并在窗口坐标 `at`（逻辑像素）处弹出系统菜单。
    ///
    /// 目标文档已不存在时不弹出。
    pub(in crate::app) fn open_context_menu(&mut self, target: MenuTarget, at: (f32, f32)) {
        let markdown_control = matches!(
            target,
            MenuTarget::NoteProperty(_) | MenuTarget::TableHandle { .. }
        );
        let entries = match &target {
            #[cfg(not(target_arch = "wasm32"))]
            MenuTarget::CustomTheme(index) => vec![
                MenuEntry::Item(MenuCommand::RevealTheme, true),
                MenuEntry::Item(
                    MenuCommand::RemoveTheme,
                    self.themes.is_user_theme_index(*index),
                ),
            ],
            MenuTarget::LightTheme | MenuTarget::DarkTheme => {
                let dark = matches!(target, MenuTarget::DarkTheme);
                let mut entries: Vec<MenuEntry> = (0
                    ..crate::theme::registry::ThemeRegistry::builtins(dark).len())
                    .map(|i| MenuEntry::Item(MenuCommand::ThemeBuiltin(i), true))
                    .collect();
                let custom: Vec<_> = self
                    .themes
                    .custom_entries(dark)
                    .map(|(index, _)| MenuEntry::Item(MenuCommand::ThemeCustom(index), true))
                    .collect();
                if !custom.is_empty() {
                    entries.push(MenuEntry::Separator);
                    entries.extend(custom);
                }
                entries
            }
            MenuTarget::BodyFont => body_font_menu(),
            MenuTarget::CodeFont => code_font_menu(self.config.editor_font.as_deref()),
            MenuTarget::MarkdownFontSize => markdown_font_size_menu(),
            MenuTarget::LineHeight => line_height_menu(),
            MenuTarget::LetterSpacing => letter_spacing_menu(),
            MenuTarget::ContentWidth => content_width_menu(),
            MenuTarget::ParagraphSpacing => paragraph_spacing_menu(),
            MenuTarget::Whitespace => whitespace_menu(),
            MenuTarget::DropFolder => (0..plinth_config::FolderDrop::ALL.len())
                .map(|i| MenuEntry::Item(MenuCommand::DropFolder(i), true))
                .collect(),
            MenuTarget::SettingsLanguage => {
                let mut entries: Vec<MenuEntry> = plinth_i18n::LocaleChoice::ALL
                    .into_iter()
                    .map(|choice| MenuEntry::Item(MenuCommand::SettingsLanguage(choice), true))
                    .collect();
                if self.extensions_enabled() && !self.extensions.localizations.is_empty() {
                    entries.push(MenuEntry::Separator);
                    entries
                        .extend((0..self.extensions.localizations.len()).map(|i| {
                            MenuEntry::Item(MenuCommand::SettingsExternalLocale(i), true)
                        }));
                }
                entries
            }
            MenuTarget::OpenFolderMode => crate::layout::OPEN_FOLDER_OPTIONS
                .into_iter()
                .map(|choice| MenuEntry::Item(MenuCommand::OpenFolderMode(choice), true))
                .collect(),
            MenuTarget::SyncConflictPolicy => (0..plinth_config::SyncConflictPolicy::ALL.len())
                .map(|i| MenuEntry::Item(MenuCommand::SyncConflictPolicy(i), true))
                .collect(),
            MenuTarget::ExportPreset => (0..self.export_presets.presets.len())
                .map(|i| MenuEntry::Item(MenuCommand::ExportPreset(i), true))
                .collect(),
            MenuTarget::ExportPdfPageSize => (0..plinth_config::PdfPageSize::ALL.len())
                .map(|i| MenuEntry::Item(MenuCommand::ExportPdfPageSize(i), true))
                .collect(),
            MenuTarget::ExportMarkdownFrontMatter => (0..plinth_config::FrontMatterExport::ALL
                .len())
                .map(|i| MenuEntry::Item(MenuCommand::ExportMarkdownFrontMatter(i), true))
                .collect(),
            MenuTarget::DefaultShell => default_shell_menu(self.terminal.shells.len()),
            MenuTarget::TerminalPosition => terminal_position_menu(),
            MenuTarget::TerminalTabPosition => terminal_tab_position_menu(),
            MenuTarget::OptionAsMeta => option_as_meta_menu(),
            &MenuTarget::Font(setting) => font_menu(setting, self.font_value(setting).as_deref()),
            MenuTarget::Project => {
                let root = self.editor.root();
                let current = root.and_then(|r| self.state.recent.iter().position(|p| p == r));
                let mut menu: Vec<MenuEntry> = Vec::new();
                menu.extend(project_menu(
                    self.state.recent.len().min(plinth_config::RECENT_IN_MENU),
                    current,
                    root.is_some(),
                ));
                self.add_folder_entries(&mut menu);
                menu
            }
            MenuTarget::NotebookWorkspaces { roots, typora } => {
                let mut menu = vec![MenuEntry::Item(
                    MenuCommand::SwitchNotebookWorkspace(0),
                    true,
                )];
                if roots
                    .first()
                    .is_some_and(|path| crate::system::is_icloud_folder(path))
                {
                    menu.push(MenuEntry::Item(MenuCommand::NotebookCloud, true));
                }
                menu.extend([
                    MenuEntry::Item(MenuCommand::CopyPath, true),
                    MenuEntry::Item(MenuCommand::Reveal, true),
                ]);
                if typora.is_some() {
                    menu.push(MenuEntry::Submenu(
                        t!("workspace-open-with").to_owned(),
                        vec![MenuEntry::Item(MenuCommand::NotebookTypora, true)],
                    ));
                }
                menu.extend([
                    MenuEntry::Separator,
                    MenuEntry::Item(MenuCommand::AddNotebookWorkspace, true),
                ]);
                menu.extend(
                    (1..roots.len())
                        .map(|i| MenuEntry::Item(MenuCommand::SwitchNotebookWorkspace(i), true)),
                );
                menu.extend([
                    MenuEntry::Separator,
                    MenuEntry::Item(MenuCommand::NotebookSearch, true),
                    MenuEntry::Item(MenuCommand::NewFolder, true),
                    MenuEntry::Item(MenuCommand::NewFile, true),
                    MenuEntry::Separator,
                    MenuEntry::Item(MenuCommand::NotebookSettings, true),
                    MenuEntry::Item(MenuCommand::NotebookCloseWindow, true),
                ]);
                menu
            }
            MenuTarget::AppMenu => self.app_menu_entries(),
            MenuTarget::Tree(path) => self.tree_menu_entries(path.as_deref()),
            MenuTarget::Picture(_) => vec![MenuEntry::Item(MenuCommand::CopyImagePixels, true)],
            MenuTarget::Editor(id) => {
                let Some(doc) = self.editor.document(*id) else {
                    return;
                };
                let editable = doc.readonly_reason().is_none();
                let selected = !doc.selection.is_empty();
                let is_markdown = doc.preview_kind() == Some(PreviewKind::Markdown);
                let bookmarked = doc
                    .bookmarks()
                    .lines()
                    .contains(&doc.text().line_of(doc.selection.head));
                let can_mark = selected
                    || self
                        .attribution
                        .last_paste
                        .as_ref()
                        .is_some_and(|(pid, prev, _)| *pid == doc.id && *prev == doc.revision);
                let mut menu = editor_menu(editable, selected, bookmarked);
                if is_markdown {
                    menu.push(MenuEntry::Item(MenuCommand::CopyRich, true));
                }
                if is_markdown && self.agent_enabled() {
                    menu.push(MenuEntry::Separator);
                    menu.push(MenuEntry::Submenu(
                        t!("menu-attribution").into(),
                        attribution_submenu(editable, can_mark),
                    ));
                }
                menu
            }
            MenuTarget::NoteProperty(menu) => {
                if !menu.nested_path.is_empty() {
                    self.nested_property_menu(menu)
                } else {
                    let mut entries = self.property_menu(menu.index);
                    if !menu.options.is_empty() {
                        entries.push(MenuEntry::Separator);
                        entries.extend(
                            (0..menu.options.len())
                                .map(|i| MenuEntry::Item(MenuCommand::PropertyOption(i), true)),
                        );
                    }
                    entries
                }
            }
            // 可编辑的预览：选区即文档的选区，剪切、复制、粘贴按编辑区的方式处理。
            MenuTarget::Markdown if self.markdown_live() => {
                let (selected, editable, can_mark) = match self.editor.active() {
                    Some(doc) => {
                        let selected = !doc.selection.is_empty();
                        let editable = doc.readonly_reason().is_none();
                        let can_mark = selected
                            || self.attribution.last_paste.as_ref().is_some_and(
                                |(pid, prev, _)| *pid == doc.id && *prev == doc.revision,
                            );
                        (selected, editable, can_mark)
                    }
                    None => (false, false, false),
                };
                let mut menu = vec![
                    MenuEntry::Item(MenuCommand::Cut, selected),
                    MenuEntry::Item(MenuCommand::Copy, selected),
                    MenuEntry::Item(MenuCommand::CopyMarkdown, selected),
                    // 没有选区时复制整篇。
                    MenuEntry::Item(MenuCommand::CopyRich, true),
                    MenuEntry::Item(MenuCommand::Paste, true),
                    MenuEntry::Item(MenuCommand::PastePlain, true),
                    MenuEntry::Separator,
                    MenuEntry::Item(MenuCommand::SelectAll, true),
                ];
                if self.agent_enabled() {
                    menu.push(MenuEntry::Separator);
                    menu.push(MenuEntry::Submenu(
                        t!("menu-attribution").into(),
                        attribution_submenu(editable, can_mark),
                    ));
                }
                if self.note_properties_available() {
                    menu.push(MenuEntry::Separator);
                    menu.push(MenuEntry::Submenu(
                        t!("properties-add").into(),
                        self.property_menu(None),
                    ));
                    menu.push(MenuEntry::Item(MenuCommand::PropertyImportYaml, editable));
                }
                // 右键点击图片时提供「在新标签中打开图片」和「图片大小」，两项同在一组。
                self.add_link_copy_entries(&mut menu);
                let (picture, image) = (
                    self.preview.markdown.menu_picture.is_some(),
                    self.preview.markdown.menu_image.is_some(),
                );
                if picture || image {
                    menu.push(MenuEntry::Separator);
                }
                if picture {
                    menu.push(MenuEntry::Item(MenuCommand::OpenImage, true));
                    if !cfg!(target_arch = "wasm32") {
                        menu.push(MenuEntry::Item(MenuCommand::CopyImagePixels, true));
                    }
                }
                if image {
                    use crate::app::preview::markdown::resize::PRESETS;
                    let sizes = PRESETS.map(|p| MenuEntry::Item(MenuCommand::ImageWidth(p), true));
                    menu.push(MenuEntry::Submenu(
                        t!("menu-image-size").into(),
                        sizes.into(),
                    ));
                }
                // 光标位于表格中时提供「表格」子菜单，集中列出行、列的编辑操作。
                if let Some(table) = self.live_table_menu() {
                    menu.extend([
                        MenuEntry::Separator,
                        MenuEntry::Submenu(t!("menu-table").into(), table),
                    ]);
                }
                menu.extend([
                    MenuEntry::Separator,
                    MenuEntry::Submenu(t!("menu-text-width").into(), content_width_preset_menu()),
                    MenuEntry::Item(MenuCommand::MarkdownLineNumbers, true),
                ]);
                menu
            }
            MenuTarget::Markdown => {
                let mut menu = vec![
                    MenuEntry::Item(MenuCommand::Copy, self.markdown_selected_text().is_some()),
                    MenuEntry::Item(MenuCommand::SelectAll, true),
                ];
                self.add_link_copy_entries(&mut menu);
                if self.preview.markdown.menu_picture.is_some() {
                    menu.extend([
                        MenuEntry::Separator,
                        MenuEntry::Item(MenuCommand::OpenImage, true),
                    ]);
                    if !cfg!(target_arch = "wasm32") {
                        menu.push(MenuEntry::Item(MenuCommand::CopyImagePixels, true));
                    }
                }
                menu.extend([
                    MenuEntry::Separator,
                    MenuEntry::Submenu(t!("menu-text-width").into(), content_width_preset_menu()),
                    MenuEntry::Item(MenuCommand::MarkdownLineNumbers, true),
                ]);
                menu
            }
            MenuTarget::TableHandle {
                doc,
                revision,
                block,
                kind,
                ..
            } => {
                let readonly = self.editor.active().is_none_or(|d| {
                    d.id != *doc || d.revision != *revision || d.readonly_reason().is_some()
                });
                table_handle_menu(*kind, self.table_has_custom_widths(*block), readonly)
            }
            MenuTarget::TerminalTab(id) => vec![
                MenuEntry::Item(MenuCommand::RenameTerminal, true),
                MenuEntry::Item(MenuCommand::SplitTerminal, self.terminal_splittable(*id)),
                MenuEntry::Separator,
                MenuEntry::Item(MenuCommand::CloseTerminal, true),
                MenuEntry::Item(
                    MenuCommand::CloseOtherTerminals,
                    self.terminal.tabs.len() > 1,
                ),
            ],
            &MenuTarget::Terminal(block) => {
                let Some(tab) = self.terminal.tab() else {
                    return;
                };
                let running = tab.ended.is_none() && !self.terminal.crashed;
                let block = block.and_then(|id| {
                    let b = tab.blocks.iter().find(|b| b.id == id)?;
                    Some((!b.text.is_empty(), self.terminal_can_rerun(id)))
                });
                terminal_menu(tab.selection_range().is_some(), running, block)
            }
            &MenuTarget::Diff(id, right) => {
                if self.editor.active().map(|d| d.id) != Some(id) {
                    return;
                }
                diff_menu(right)
            }
            MenuTarget::Tab(id) => {
                let Some(index) = self
                    .editor
                    .index_of(*id)
                    .filter(|&i| i < self.editor.tab_count())
                else {
                    return;
                };
                let docs = self.editor.tabs();
                let path = docs[index].path.as_deref();
                let span = self.tab_span(*id, index);
                let selection = self.tab_selection();
                let selected = if selection.contains(id) {
                    selection.len()
                } else {
                    1
                };
                let relative = path.is_some_and(|p| self.relative_path(p).is_some());
                let mut menu = tab_menu(
                    span,
                    selected,
                    docs.len(),
                    path.is_some(),
                    relative,
                    docs.iter().any(|d| !d.is_dirty()),
                );
                let doc = &docs[index];
                if doc.can_lock() && doc.shows_text() {
                    let command = MenuCommand::ReadOnly(!doc.is_locked());
                    menu.extend([MenuEntry::Separator, MenuEntry::Item(command, true)]);
                }
                menu
            }
            MenuTarget::Indent(id) => {
                let Some(doc) = self.editor.document(*id) else {
                    return;
                };
                let editable = doc.readonly_reason().is_none() && !doc.is_large();
                indent_menu(indent_size_title(doc.indent()), editable)
            }
            MenuTarget::LineEnding(id) => {
                let Some(doc) = self.editor.document(*id) else {
                    return;
                };
                let editable = doc.readonly_reason().is_none() && !doc.is_large();
                line_ending_menu(doc.line_ending, editable)
            }
            MenuTarget::Encoding(id) => {
                let Some(doc) = self.editor.document(*id) else {
                    return;
                };
                let large = doc.is_large();
                let reopen = |encoding| {
                    doc.path.is_some() && (!large || encoding == plinth_editor::Encoding::Utf8)
                };
                encoding_menu(reopen, |encoding| {
                    doc.encoding.writable() && doc.can_save_with(encoding)
                })
            }
            MenuTarget::Language(id) => {
                let Some(doc) = self.editor.document(*id) else {
                    return;
                };
                document_language_menu(doc.path.is_some())
            }
            MenuTarget::ReadOnly(id) => {
                let own = self.editor.document(*id).is_some_and(|doc| doc.is_locked());
                read_only_menu(own, self.editor.all_locked())
            }
            MenuTarget::Keymap => {
                let customized = !self.config.shortcuts.is_empty();
                let mut entries = keymap_menu(customized);
                if self.extensions_enabled() && !self.extensions.keymaps.is_empty() {
                    // 插入在「恢复全部默认」之前的分隔线位置。
                    let insert_at = entries.len().saturating_sub(2);
                    let extra: Vec<MenuEntry> = std::iter::once(MenuEntry::Separator)
                        .chain(
                            (0..self.extensions.keymaps.len())
                                .map(|i| MenuEntry::Item(MenuCommand::ExtensionKeymap(i), true)),
                        )
                        .collect();
                    entries.splice(insert_at..insert_at, extra);
                }
                entries
            }
            &MenuTarget::Shortcut(action) => {
                let has_keys = !self.current_keys(action).is_empty();
                shortcut_menu(has_keys, self.shortcut_customized(action))
            }
            MenuTarget::SearchResult(_, m) => {
                search_result_menu(m.is_none(), self.panels.global.replace_open)
            }
            MenuTarget::TreeTools => self.tree_tools_menu(),
            MenuTarget::TabList => (0..self.editor.tab_count())
                .map(|i| MenuEntry::Item(MenuCommand::ShowTab(i), true))
                .collect(),
            MenuTarget::TerminalShells => (0..self.terminal_shell_list().len())
                .map(|i| MenuEntry::Item(MenuCommand::NewTerminalShell(i), true))
                .collect(),
            // 目录菜单不经过这里（`App::open_crumb_menu`）。
            MenuTarget::Folder => return,
        };

        // 菜单上显示的快捷键按菜单弹出的位置取：文件树中取文件树的键位，编辑区中取编辑区的键位。
        let app_menu = matches!(target, MenuTarget::AppMenu);
        let context = match &target {
            MenuTarget::AppMenu => self.key_context(),
            MenuTarget::Tree(_) => Context::Tree,
            MenuTarget::Editor(_)
            | MenuTarget::Diff(..)
            | MenuTarget::Markdown
            | MenuTarget::TableHandle { .. } => Context::Editor,
            MenuTarget::Terminal(_) | MenuTarget::TerminalTab(_) => Context::Terminal,
            MenuTarget::SearchResult(..) => Context::Panel,
            _ => Context::Other,
        };
        // 状态栏的菜单行为类似弹出式按钮：当前选中的项显示在被点击的位置上。
        let at_checked = matches!(target, MenuTarget::Indent(_) | MenuTarget::LineEnding(_));
        // 拆分按钮的菜单：`at` 是菜单的右上角，菜单往左展开。
        let right_aligned = matches!(
            target,
            MenuTarget::TabList
                | MenuTarget::LightTheme
                | MenuTarget::DarkTheme
                | MenuTarget::BodyFont
                | MenuTarget::CodeFont
                | MenuTarget::MarkdownFontSize
                | MenuTarget::LineHeight
                | MenuTarget::LetterSpacing
                | MenuTarget::ContentWidth
                | MenuTarget::ParagraphSpacing
                | MenuTarget::Whitespace
                | MenuTarget::DropFolder
                | MenuTarget::SettingsLanguage
                | MenuTarget::OpenFolderMode
                | MenuTarget::TerminalPosition
                | MenuTarget::TerminalTabPosition
                | MenuTarget::OptionAsMeta
                | MenuTarget::Font(_)
        );
        // 设置中下拉选项的菜单不窄于弹出它的控件。
        let control = match target {
            MenuTarget::LightTheme => Some(Setting::LightTheme),
            MenuTarget::DarkTheme => Some(Setting::DarkTheme),
            MenuTarget::BodyFont => Some(Setting::BodyFont),
            MenuTarget::CodeFont => Some(Setting::CodeFont),
            MenuTarget::MarkdownFontSize => Some(Setting::MarkdownFontSize),
            MenuTarget::LineHeight => Some(Setting::LineHeight),
            MenuTarget::LetterSpacing => Some(Setting::LetterSpacing),
            MenuTarget::ContentWidth => Some(Setting::ContentWidth),
            MenuTarget::ParagraphSpacing => Some(Setting::ParagraphSpacing),
            MenuTarget::Whitespace => Some(Setting::RenderWhitespace),
            MenuTarget::DropFolder => Some(Setting::DropFolder),
            MenuTarget::SettingsLanguage => Some(Setting::Language),
            MenuTarget::OpenFolderMode => Some(Setting::OpenFolder),
            MenuTarget::TerminalPosition => Some(Setting::TerminalPosition),
            MenuTarget::TerminalTabPosition => Some(Setting::TerminalTabPosition),
            MenuTarget::OptionAsMeta => Some(Setting::TerminalOptionAsMeta),
            MenuTarget::Font(setting) => Some(setting),
            _ => None,
        };
        let workspace_menu = matches!(target, MenuTarget::NotebookWorkspaces { .. });
        let min_width = if workspace_menu {
            NOTEBOOK_MENU_WIDTH
        } else {
            control
                .and_then(|setting| self.settings_layout().row(setting).map(|row| row.control.w))
                .unwrap_or(0.0)
        };

        if entries.is_empty() {
            return;
        }
        if markdown_control {
            self.activate_markdown_control(
                plinth_richtext::overlay::ControlOverlay::Menu,
                matches!(target, MenuTarget::TableHandle { .. }),
            );
        }

        // 菜单项是否打勾、显示什么取决于目标，因此先记录目标，再准备菜单项。
        self.overlays.context_menu = Some(ContextMenu {
            target,
            entries: entries.clone(),
            popup: None,
        });
        self.sync_sidebar_footer();
        self.set_hover(Hover::None);

        // 没有系统菜单（macOS 以外的平台，以及没有窗口的测试中）：在窗口里画出来，由应用自己
        // 处理悬停、点击和按键，打开期间菜单按钮保持按下的样子。
        if app_menu || workspace_menu || !cfg!(target_os = "macos") || self.window.handle.is_none()
        {
            let mut rows = self.popup_rows(&entries, context, &mut 0);
            if app_menu {
                rows.insert(0, PopupRow::Query(String::new()));
            } else if workspace_menu {
                rows.insert(
                    0,
                    PopupRow::Heading(t!("workspace-work-directory").to_owned()),
                );
            }
            if let Some(menu) = &mut self.overlays.context_menu {
                let mut popup = PopupMenu::new(rows, at, (at_checked, right_aligned));
                popup.min_width = if app_menu { 236.0 } else { min_width };
                if app_menu {
                    popup.search_placeholder = Some(t!("menu-search-commands").to_owned());
                }
                menu.popup = Some(popup);
            }
            self.request_redraw();
            return;
        }

        #[cfg(target_os = "macos")]
        let prepared = self.prepare_menu(&entries, context, &mut 0);

        // 菜单打开期间系统在跟踪菜单事件，窗口不会重绘，因此先把选中的行同步绘制一次，
        // 再弹出菜单。
        self.paint_now();

        #[cfg(target_os = "macos")]
        if let Some(window) = self.window.handle.clone() {
            let items: Vec<_> = prepared
                .iter()
                .map(|p| p.as_ref().map(Prepared::item))
                .collect();
            // 界面的逻辑像素乘以界面缩放倍数得到 `AppKit` 的点。
            let zoom = f64::from(self.zoom());
            let at = (f64::from(at.0) * zoom, f64::from(at.1) * zoom);
            let place = crate::macos::MenuPlace {
                at,
                at_checked,
                right_aligned,
                min_width: f64::from(min_width) * zoom,
            };
            let picked = crate::macos::popup_menu(&window, &items, place);
            if !picked {
                // 系统菜单被取消（Esc 或点击菜单外）时不会派发 `MenuCommand`，立即清理状态并刷新悬停。
                self.overlays.context_menu = None;
                self.overlays.menu_button = None;
                self.refresh_pointer_hover();
                self.request_redraw();
            }
        }
    }

    /// 先算好各菜单项需要的数据（标题、快捷键、图标、是否打勾），再借给系统菜单。
    ///
    /// 菜单项按显示顺序从 1 起编号，和 [`MenuEntry::command_at`] 数的一样。
    /// `numbered` 是已经编到的号。
    #[cfg(target_os = "macos")]
    fn prepare_menu(
        &mut self,
        entries: &[MenuEntry],
        context: Context,
        numbered: &mut isize,
    ) -> Vec<Option<Prepared>> {
        use crate::macos::key_equivalent;

        entries
            .iter()
            .map(|entry| match entry {
                MenuEntry::Item(command, enabled) | MenuEntry::Alternate(command, enabled) => {
                    Some(Prepared {
                        tag: {
                            *numbered += 1;
                            *numbered
                        },
                        label: self.menu_label(*command),
                        key: command
                            .shortcut(context)
                            .and_then(key_equivalent)
                            .unwrap_or_default(),
                        icon: self.menu_icon(*command),
                        icon_size: menu_icon_size(*command),
                        enabled: *enabled,
                        checked: self.menu_checked(*command),
                        alternate: matches!(entry, MenuEntry::Alternate(..)),
                        children: Vec::new(),
                    })
                }
                MenuEntry::Submenu(title, items) => Some(Prepared {
                    label: MenuLabel::plain(title),
                    key: Default::default(),
                    icon: super::popup::submenu_lead(items).and_then(|c| self.menu_icon(c)),
                    icon_size: super::popup::submenu_lead(items).map_or(MENU_ICON, menu_icon_size),
                    enabled: true,
                    checked: false,
                    alternate: false,
                    tag: 0,
                    children: self.prepare_menu(items, context, numbered),
                }),
                MenuEntry::Heading(title) => Some(Prepared {
                    label: MenuLabel::plain(title),
                    key: Default::default(),
                    icon: None,
                    icon_size: MENU_ICON,
                    enabled: false,
                    checked: false,
                    alternate: false,
                    tag: 0,
                    children: Vec::new(),
                }),
                MenuEntry::Separator => None,
            })
            .collect()
    }

    /// 是否给菜单项 `command` 打勾。
    ///
    /// 在 `(x, y)`（图标位的左上角）绘制菜单项图标 `icon`，图标位的尺寸见
    /// [`MenuIcon::size`]。
    ///
    /// 窗口的深浅外观跟随主题，菜单跟随窗口，因此图标颜色与菜单的深浅外观一致。
    pub(crate) fn draw_menu_icon(
        &self,
        frame: &mut plinth_render::Frame<'_>,
        icon: MenuIcon,
        (x, y): (f32, f32),
        clip: Rect,
    ) {
        match icon {
            MenuIcon::Folder => icons::folder(frame, (x, y), false, self.palette.folder, clip),
            MenuIcon::NotebookFolder { .. } => {
                icons::solid_folder(frame, (x, y), self.palette.text_muted, clip)
            }
            MenuIcon::ICloud => icons::cloud(frame, (x, y), self.palette.accent, clip),
            MenuIcon::Typora => {
                let (glyph, color) = self.palette.file_icon("note.md");
                icons::file(frame, (x + 2.0, y + 0.5), glyph, color, clip);
            }
            MenuIcon::Folders => icons::folders(frame, (x, y), self.palette.folder, clip),
            MenuIcon::File(glyph, [dark, light]) => {
                let color = plinth_render::Color::hex(if self.palette.dark { dark } else { light });
                // 文件图标 12 × 15。
                icons::file(frame, (x + 2.0, y + 0.5), glyph, color, clip);
            }
            MenuIcon::Tab(i) => {
                let Some(doc) = self.editor.documents.get(i) else {
                    return;
                };
                let (glyph, color) = self
                    .palette
                    .file_icon(&crate::app::workspace::tab_names::tab_icon_name(doc));
                // 文件图标 12 × 15。
                icons::file(frame, (x + 2.0, y + 0.5), glyph, color, clip);
            }
        }
    }

    /// 把菜单项 `command` 的图标画成图片，交给系统菜单；没有图标或没有渲染器时为 `None`。
    #[cfg(any(target_os = "macos", test))]
    pub(in crate::app) fn menu_icon(&mut self, command: MenuCommand) -> Option<Image> {
        let icon = self.menu_icon_kind(command)?;
        let (w, h) = icon.size();
        let clip = Rect::new(0.0, 0.0, w, h);
        let mut renderer = self.frame.renderer.take()?;
        let image = renderer.draw_transparent(w, h, |frame| {
            self.draw_menu_icon(frame, icon, (0.0, 0.0), clip);
        });
        self.frame.renderer = Some(renderer);
        Some(image)
    }

    /// 文件树工具栏「⋯」的菜单：列出收起的各个工具，按工具栏中的顺序排列。
    pub(super) fn tree_tools_menu(&self) -> Vec<MenuEntry> {
        if self.notebook_sidebar() {
            use MenuCommand::*;
            use MenuEntry::{Item, Separator};
            return vec![
                Item(NotebookNameOrder(false), true),
                Item(NotebookNameOrder(true), true),
                Item(TreeModifiedOrder, true),
                Item(TreeManualOrder, true),
                Separator,
                Item(NotebookShowHidden, true),
                Separator,
                Item(TreeLocate, true),
                Item(TreeCollapseAll, true),
                Item(NotebookOutline, true),
                Separator,
                Item(NewFolder, true),
                Item(TreeRefresh, true),
            ];
        }
        crate::layout::folded_tools(self.hits.tree_tools.len())
            .iter()
            .map(|&tool| {
                let command = match tool {
                    TreeTool::NewFile => MenuCommand::NewFile,
                    TreeTool::NewFolder => MenuCommand::NewFolder,
                    TreeTool::Refresh => MenuCommand::TreeRefresh,
                    TreeTool::CollapseAll => MenuCommand::TreeCollapseAll,
                    TreeTool::Locate => MenuCommand::TreeLocate,
                };
                MenuEntry::Item(command, true)
            })
            .collect()
    }

    /// 处理对项目名的点击：在项目名下方弹出最近项目菜单。
    pub(in crate::app) fn open_project_menu(&mut self) {
        let hit = self.hits.project;
        self.open_button_menu(MenuButton::Project, MenuTarget::Project, menu_below(hit));
    }

    /// 从按钮 `button` 上弹出 `target` 的菜单（在 `at` 处，见 [`App::open_context_menu`]）：系统
    /// 菜单开着期间按钮画成按下的样子，菜单关掉以后还原。
    pub(in crate::app) fn open_button_menu(
        &mut self,
        button: MenuButton,
        target: MenuTarget,
        at: (f32, f32),
    ) {
        self.overlays.menu_button = Some(button);
        self.open_context_menu(target, at);
        // 系统菜单关掉以后才返回；窗口内的菜单还开着，关掉时再放开按钮。
        if self.popup().is_none() {
            self.overlays.menu_button = None;
        }
        self.request_redraw();
    }

    /// 立即同步绘制一帧，不等待下一轮事件循环。
    pub(in crate::app) fn paint_now(&mut self) {
        self.relayout();
        if let Some(mut renderer) = self.frame.renderer.take() {
            self.declare_base(&mut renderer);
            renderer.draw(|frame| view::draw(self, frame));
            self.frame.renderer = Some(renderer);
        }
    }
}

fn attribution_submenu(editable: bool, can_mark: bool) -> Vec<MenuEntry> {
    vec![
        MenuEntry::Item(MenuCommand::PasteAsAi, editable),
        MenuEntry::Item(MenuCommand::PasteEditsFromAi, editable),
        MenuEntry::Separator,
        MenuEntry::Item(MenuCommand::MarkSelectionAsAi, editable && can_mark),
        MenuEntry::Item(MenuCommand::ClearSelectionAttribution, editable && can_mark),
        MenuEntry::Separator,
        MenuEntry::Item(MenuCommand::ToggleAttribution, true),
    ]
}

fn table_handle_menu(
    kind: TableMenuKind,
    has_custom_widths: bool,
    readonly: bool,
) -> Vec<MenuEntry> {
    let item = |op, enabled| MenuEntry::Item(MenuCommand::Table(op), enabled);
    let edit = |op, enabled| MenuEntry::Item(MenuCommand::Table(op), enabled && !readonly);
    match kind {
        TableMenuKind::Table => vec![
            item("copy-table", true),
            item("select-table", true),
            item("reset-widths", has_custom_widths),
            MenuEntry::Separator,
            edit("delete", true),
        ],
        TableMenuKind::Column { col, cols, .. } => vec![
            edit("sort-asc", true),
            edit("sort-desc", true),
            MenuEntry::Separator,
            item("copy-column", true),
            edit("cut-column", cols > 1),
            MenuEntry::Separator,
            edit("column-left", true),
            edit("column", true),
            MenuEntry::Separator,
            edit("move-col-left", col > 0),
            edit("move-col-right", col + 1 < cols),
            MenuEntry::Separator,
            MenuEntry::Submenu(
                t!("menu-table-align").into(),
                vec![
                    edit("left", true),
                    edit("center", true),
                    edit("right", true),
                ],
            ),
            item("reset-widths", has_custom_widths),
            MenuEntry::Separator,
            edit("delete-column", cols > 1),
        ],
        TableMenuKind::Row { row, rows } => vec![
            edit("row-above", row > 0),
            edit("row", true),
            MenuEntry::Separator,
            edit("move-row-up", row > 1),
            edit("move-row-down", row > 0 && row + 1 < rows),
            MenuEntry::Separator,
            item("copy-row", true),
            edit("cut-row", row > 0 && rows > 2),
            MenuEntry::Separator,
            edit("delete-row", row > 0 && rows > 2),
            MenuEntry::Separator,
            item("copy-table", true),
            item("select-table", true),
            edit("delete", true),
        ],
    }
}
