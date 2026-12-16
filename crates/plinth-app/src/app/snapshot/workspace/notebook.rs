use super::*;
use crate::app::OutlineTarget;
use crate::layout::SidebarView;

mod attachments;
mod folder_drag;
mod settings_button;
mod showcase;
mod tabs_and_home;

#[test]
fn notebook_places_icloud_badges_to_the_right_and_marks_an_opening_file() {
    use crate::app::workspace::cloud::CloudStatus;

    let (mut app, root) = note_app("minc-icloud-badges");
    let online = root.join("config.txt");
    let uploading = root.join("薄荷.md");
    app.panels
        .tree
        .cloud
        .set_status(online.clone(), CloudStatus::OnlineOnly);
    app.panels
        .tree
        .cloud
        .set_status(uploading, CloudStatus::Uploading);
    paint(&mut app);
    let badges = &app.hits.cloud_badges;
    assert_eq!(badges.len(), 2);
    assert_eq!(
        [badges[0].1, badges[1].1],
        [CloudStatus::OnlineOnly, CloudStatus::Uploading]
    );
    assert_eq!(badges[0].0.x, badges[1].0.x);
    assert!(badges[0].0.right() < app.layout.tree.right());
    assert!(app.animating());
    app.config.ui_animations = Some(false);
    assert!(!app.animating());
    let badge = badges[0].0;
    app.on_mouse_move(badge.x + badge.w / 2.0, badge.y + badge.h / 2.0);
    assert!(matches!(app.pointer.hover, Hover::CloudBadge(_)));
    assert!(app.pointer.hover.has_tooltip());
    if std::env::var_os("PLINTH_SNAPSHOT_DIR").is_some() {
        shoot(&mut app, "notebook-icloud-badges");
    }
    app.editor.open_tab(&online);
    assert!(app.editor.active().unwrap().is_pending());
    paint(&mut app);
    assert_eq!(app.hits.cloud_badges[0].1, CloudStatus::Downloading);
    app.config.ui_animations = Some(true);
    app.set_sidebar(false);
    paint(&mut app);
    assert!(app.hits.cloud_badges.is_empty());
    assert!(!app.animating());
    std::fs::remove_dir_all(root.parent().unwrap()).unwrap();
}

#[test]
fn notebook_folder_arrow_toggles_without_opening_the_folder() {
    let (mut app, root) = note_app("minc-folder-arrow");
    app.config.auto_save = Some(plinth_config::AutoSave::Off);
    let folder = root.join("Recipes");
    let note = root.join("薄荷.md");
    let original = std::fs::read_to_string(&note).unwrap();
    app.open_path(&note);
    app.run(Command::Insert("unsaved edit\n".into()));
    paint(&mut app);

    for expanded in [true, false] {
        let row = row_of(&app, "Recipes");
        let (_, y) = tree_row_center(&app, row);
        let x = crate::layout::tree_indent_x(app.layout.tree.x, app.tree_depth_offset(), 0.0) + 4.0;
        click(&mut app, (x, y));
        paint(&mut app);
        let ws = app.editor.workspace.as_ref().unwrap();
        assert_eq!(ws.rows()[row].expanded, expanded);
        assert_ne!(ws.selected, Some(row));
        assert!(!app.library_shown());
        assert_eq!(app.editor.active().unwrap().path.as_ref(), Some(&note));
        assert!(app.editor.active().unwrap().is_dirty());
    }
    assert_eq!(std::fs::read_to_string(&note).unwrap(), original);

    // 点中目录名：在保留未保存标签的同时打开笔记库。
    let at = tree_row_center(&app, row_of(&app, "Recipes"));
    click(&mut app, at);
    paint(&mut app);
    assert!(app.closing.prompt.is_none());
    assert!(app.library_shown());
    assert_eq!(app.library.folder.as_ref(), Some(&folder));
    assert_eq!(app.editor.documents.len(), 2);
    assert!(app.editor.documents[0].is_dirty());
    std::fs::remove_dir_all(root.parent().unwrap()).unwrap();
}

#[test]
fn notebook_toolbar_steps_through_visited_files_and_folders() {
    use crate::app::workspace::library::LibraryTarget;

    let (mut app, root) = note_app("minc-path-history");
    app.relayout();
    let folder = root.join("Recipes");
    let tea = folder.join("茶.md");
    let mint = root.join("薄荷.md");
    paint(&mut app);
    assert!(!app.can_step_workspace_path(false) && !app.can_step_workspace_path(true));
    let folder_card = app
        .hits
        .library
        .iter()
        .find_map(|&(r, target)| match target {
            LibraryTarget::Card(i) if app.library.cards[i].path == folder => Some(r),
            _ => None,
        })
        .unwrap();
    press(&mut app, folder_card);
    app.open_path(&tea);
    app.open_path(&mint);
    paint(&mut app);
    assert_eq!(app.hits.tabs.len(), 1);
    let tab = app.hits.tabs[0].tab;
    right_click(&mut app, (tab.x + tab.w / 2.0, tab.y + tab.h / 2.0));
    assert!(matches!(
        app.overlays.context_menu.as_ref().map(|menu| &menu.target),
        Some(MenuTarget::Tab(id)) if *id == app.editor.active().unwrap().id
    ));
    app.dismiss_popup();

    app.step_workspace_path(false);
    assert_eq!(app.editor.active().unwrap().path.as_ref(), Some(&tea));
    app.step_workspace_path(false);
    assert!(app.library_shown());
    assert_eq!(app.library.folder.as_ref(), Some(&folder));
    app.step_workspace_path(false);
    assert_eq!(app.library.folder.as_ref(), Some(&root));
    assert!(!app.can_step_workspace_path(false));
    app.step_workspace_path(false);
    assert_eq!(app.library.folder.as_ref(), Some(&root));
    app.step_workspace_path(true);
    assert_eq!(app.library.folder.as_ref(), Some(&folder));

    std::fs::remove_file(&tea).unwrap();
    app.step_workspace_path(true);
    assert_eq!(app.editor.active().unwrap().path.as_ref(), Some(&mint));
    assert!(!app.can_step_workspace_path(true));
    app.step_workspace_path(false);
    assert_eq!(app.library.folder.as_ref(), Some(&folder));
    app.open_path(&root.join("config.txt"));
    assert!(!app.can_step_workspace_path(true));
    std::fs::remove_dir_all(root.parent().unwrap()).unwrap();
}

#[test]
fn notebook_sidebar_toggle_stays_beside_the_window_buttons() {
    use crate::app::animation::{Clock, SIDEBAR_ANIMATION};
    use crate::app::workspace::tree::SidebarMotion;
    use crate::theme::{BUTTON_GAP, TAB_GAP};

    let (mut app, root) = note_app("minc-sidebar-toggle");
    app.restore_panel_width();
    app.open_path(&root.join("薄荷.md"));
    paint(&mut app);
    let toggle = app.layout.sidebar_button;
    let nav = &app.panels.sidebar.navigation;
    let lights = crate::layout::traffic_lights_end();
    if lights > 0.0 {
        assert_eq!(toggle.x, lights + 8.0);
        let icon_left = toggle.x + (toggle.w - crate::icons::SIDEBAR_WIDTH) / 2.0;
        assert_eq!(
            icon_left,
            lights + 8.0 + (toggle.w - crate::icons::SIDEBAR_WIDTH) / 2.0
        );
    }
    assert_eq!(nav.tree_menu.right(), app.layout.sidebar.right() - 12.0);
    assert_eq!(nav.outline.right() + BUTTON_GAP, nav.tree_menu.x);
    assert_eq!(nav.search.right() + BUTTON_GAP, nav.outline.x);
    assert!(nav.search.x >= toggle.right() + BUTTON_GAP);
    assert_eq!(nav.tree_menu.y, toggle.y);
    let controls = app.caption_controls();
    assert!(
        controls.contains(&nav.tree_menu)
            && controls.contains(&nav.outline)
            && controls.contains(&nav.search)
    );

    for open in [false, true] {
        press(&mut app, toggle);
        assert_eq!(app.sidebar_open(), open);
        app.panels.sidebar.motion = Some(SidebarMotion {
            from: if open { 0.0 } else { 1.0 },
            clock: Clock::stopped(SIDEBAR_ANIMATION, SIDEBAR_ANIMATION / 4),
        });
        paint(&mut app);
        assert!((0.0..1.0).contains(&app.sidebar_shown()));
        assert_eq!(app.layout.sidebar_button, toggle);
        assert_eq!(app.pointer.hover, Hover::SidebarButton);

        app.panels.sidebar.motion = None;
        paint(&mut app);
        assert_eq!(app.layout.sidebar_button, toggle);
        assert_eq!(app.pointer.hover, Hover::SidebarButton);
        assert!(app.layout.tabs.x >= toggle.right() + TAB_GAP);
    }

    app.panels.sidebar.width = crate::theme::DEFAULT_PANEL_WIDTH;
    paint(&mut app);
    let at = (app.layout.splitter.x + 1.0, 200.0);
    click(&mut app, at);
    click(&mut app, at);
    assert_eq!(app.panels.sidebar.width, crate::theme::MIN_PANEL_WIDTH);
    assert_eq!(app.layout.sidebar_button, toggle);

    std::fs::remove_dir_all(root.parent().unwrap()).unwrap();
}

#[test]
fn notebook_menu_has_a_full_width_trigger_and_a_single_workspace_path_row() {
    use crate::app::{MenuIcon, PopupRow};

    let dir = sample_folder("minc-compact-workspace-menu");
    let root = dir
        .join("Library/Mobile Documents")
        .join("A long parent directory name that would otherwise make the dropdown much wider")
        .join("仓库");
    std::fs::create_dir_all(&root).unwrap();
    let mut app = blank_app(false);
    app.panels.sidebar.legacy_chrome = false;
    app.open_path(&root);
    let root = app.library_root().unwrap().to_path_buf();
    paint(&mut app);
    app.on_mouse_move(app.layout.sidebar.x + 24.0, app.layout.sidebar.y + 80.0);
    app.config.ui_animations = Some(false);
    paint(&mut app);
    let heading = app.panels.sidebar.navigation.folder_menu;
    let footer = app.panels.sidebar.navigation.footer;
    let view_mode = app.panels.sidebar.navigation.view_mode;
    assert_eq!(heading.x, footer.x);
    assert_eq!(heading.y, footer.y + 1.0);
    assert_eq!(heading.bottom(), footer.bottom());
    assert!(heading.right() < view_mode.x);
    assert_eq!(view_mode.bottom(), footer.bottom());
    let corner_pixel = |app: &App| {
        let image = app.frame.renderer.as_ref().unwrap().image().unwrap();
        let x = ((footer.x + 1.0) * SCALE) as usize;
        let y = ((footer.bottom() - 1.0) * SCALE) as usize;
        image.pixels[y * image.width as usize + x]
    };
    let idle_corner = corner_pixel(&app);
    app.on_mouse_move(heading.x + heading.w / 2.0, heading.y + heading.h / 2.0);
    paint(&mut app);
    let hover_corner = corner_pixel(&app);
    assert_ne!(hover_corner, idle_corner);
    if std::env::var_os("PLINTH_SNAPSHOT_DIR").is_some() {
        shoot(&mut app, "notebook-workspace-hover");
    }
    click(
        &mut app,
        (heading.right() - 3.0, heading.y + heading.h / 2.0),
    );
    assert!(app.notebook_menu_open(crate::app::workspace::notebook::SidebarTarget::FolderMenu));
    app.dismiss_popup();
    let recent = dir.join("最近目录");
    let root_menu = || MenuTarget::NotebookWorkspaces {
        roots: vec![root.clone(), recent.clone()],
        typora: Some(PathBuf::from("/Applications/Typora.app")),
    };
    app.open_context_menu(root_menu(), (heading.x, heading.y - 4.0));
    paint(&mut app);
    let menu_card = app.popup().unwrap().levels[0].rect;
    assert!(menu_card.bottom() <= heading.y);
    let label = app.menu_label(MenuCommand::SwitchNotebookWorkspace(0));
    let path = plinth_editor::display_path(&root, None);
    assert_eq!(label.title, path);
    assert!(label.subtitle.is_none());
    assert_eq!(label.tooltip.as_deref(), Some(path.as_str()));
    let menu = app.overlays.context_menu.as_ref().unwrap();
    let level = &menu.popup.as_ref().unwrap().levels[0];
    assert_eq!(level.rect.w, 268.0);
    assert!(matches!(&level.rows[0], PopupRow::Heading(_)));
    assert!(matches!(
        level.rows[1],
        PopupRow::Item {
            checked: false,
            icon: Some(MenuIcon::NotebookFolder { current: true }),
            ..
        }
    ));
    assert!(level.rows.iter().any(|row| matches!(
        row,
        PopupRow::Item {
            icon: Some(MenuIcon::NotebookFolder { current: false }),
            ..
        }
    )));
    assert_eq!(
        level.rows.iter().any(|row| matches!(
            row,
            PopupRow::Item {
                icon: Some(MenuIcon::ICloud),
                ..
            }
        )),
        cfg!(target_os = "macos")
    );
    let open_with = level
        .rows
        .iter()
        .position(|row| matches!(row, PopupRow::Submenu { .. }))
        .unwrap();
    let at = level.row_rects[open_with];
    let reuses_before = app.frame.backdrop.reuses();
    app.frame.dirty = false;
    app.on_mouse_move(at.x + 17.0, at.y + at.h / 2.0);
    assert!(app.frame.dirty, "移动到新的菜单项时应触发浮层重绘");
    paint(&mut app);
    assert!(
        app.frame.backdrop.reuses() > reuses_before,
        "工作区菜单内切换悬停与展开子菜单应复用底层静态快照"
    );
    app.frame.dirty = false;
    app.on_mouse_move(at.x + 25.0, at.y + at.h / 2.0);
    assert!(!app.frame.dirty, "在同一菜单项内微移鼠标不应触发多余重绘");
    assert!(matches!(
        app.popup().unwrap().levels[1].rows[0],
        PopupRow::Item {
            icon: Some(MenuIcon::Typora),
            ..
        }
    ));
    assert!(super::menu_commands(&app).contains(&(MenuCommand::NotebookSettings, true)));
    assert!(super::menu_commands(&app).contains(&(MenuCommand::NotebookTypora, true)));
    app.run_menu_command(MenuCommand::NotebookTypora);
    assert_eq!(app.library_root(), Some(root.as_path()));
    app.open_context_menu(root_menu(), (heading.x, heading.y - 4.0));
    app.run_menu_command(MenuCommand::NotebookSettings);
    assert!(app.settings.open);
    app.close_settings();
    app.dismiss_popup();
    paint(&mut app);
    assert!(
        !app.frame.backdrop.is_valid(),
        "关闭工作区菜单后应释放底层静态快照"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn notebook_tree_hides_dot_files_and_subdirectories_without_removing_them() {
    let (mut app, root) = note_app("minc-hidden-files");
    let tea = root.join("Recipes/茶.md");
    let hidden = [
        root.join(".gitignore"),
        root.join(".obsidian/types.json"),
        root.join("Recipes/.hidden/notes.md"),
    ];
    for file in &hidden {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, "preserve").unwrap();
    }
    let visible = root.join("Recipes/tea.v2.md");
    std::fs::write(&visible, "# Tea\n").unwrap();
    paint(&mut app);
    let workspace = app.editor.workspace.as_mut().unwrap();
    workspace.refresh();
    workspace.reveal(&tea);
    assert!(workspace.row_of(&tea).is_some() && workspace.row_of(&visible).is_some());
    for file in &hidden {
        workspace.reveal(file);
        assert!(workspace.row_of(file).is_none());
        assert_eq!(std::fs::read_to_string(file).unwrap(), "preserve");
    }
    assert!(!workspace.rows().iter().any(|row| row.name.starts_with('.')));
    assert_eq!(workspace.selected_entry().unwrap().path, tea);
    std::fs::remove_dir_all(root.parent().unwrap()).unwrap();
}

#[test]
fn notebook_sidebar_reaches_search_creation_and_outline() {
    let (mut app, root) = note_app("minc-navigation");
    paint(&mut app);
    assert!(app.hits.tree_tools.is_empty() && app.hits.tree_more.is_none());
    assert!(app.layout.outline.h == 0.0);
    assert!(app.sidebar_tabs().is_empty());
    let nav = &app.panels.sidebar.navigation;
    assert_eq!(nav.root_row.y, TOP_BAR_END + 4.0);
    assert_eq!(app.layout.tree.y, TOP_BAR_END + 4.0 + app.tree_row_height());
    assert!(nav.footer.bottom() <= app.layout.sidebar.bottom());
    assert!(nav.search.right() < nav.outline.x && nav.outline.right() < nav.tree_menu.x);
    let search = nav.search;
    let menu = nav.tree_menu;
    assert_eq!(
        app.tree_row_top(1) - app.tree_row_top(0),
        app.tree_row_height()
    );
    press(&mut app, menu);
    app.run_menu_command(MenuCommand::NotebookNameOrder(true));
    let workspace = app.editor.workspace.as_ref().unwrap();
    assert_eq!(workspace.rows()[0].kind, plinth_editor::EntryKind::Dir);
    assert_eq!(workspace.rows()[1].path, root.join("薄荷.md"));
    press(&mut app, menu);
    app.run_menu_command(MenuCommand::NotebookShowHidden);
    assert!(
        app.editor
            .workspace
            .as_ref()
            .unwrap()
            .row_of(&root.join(".hidden.md"))
            .is_some()
    );
    press(&mut app, menu);
    app.run_menu_command(MenuCommand::NotebookShowHidden);
    std::fs::write(root.join("薄荷纯文件名.md"), "# 无正文关键词\n").unwrap();
    press(&mut app, search);
    assert_eq!(app.panels.sidebar.view, SidebarView::Search);
    assert_eq!(app.focus, Focus::GlobalQuery);
    assert_eq!(app.panels.sidebar.navigation.search, search);
    let parts = app.panel_parts();
    assert_eq!(parts.details.w, 0.0);
    assert!(parts.scope_label.h > 0.0 && parts.scope_label.y > parts.query.bottom());
    assert!(parts.scope.iter().all(|rect| rect.w > 0.0));
    assert!(parts.tools.iter().all(|(rect, _)| rect.w == 0.0));

    app.panels.global.query.set_text("薄荷");
    let [names, contents] = parts.scope;
    press(&mut app, names);
    app.panels.global.engine.wait();
    paint(&mut app);
    let results = &app.panels.global.engine.results;
    assert!(results.iter().any(|file| file.path == root.join("薄荷.md")));
    assert!(
        results
            .iter()
            .any(|file| file.path == root.join("薄荷纯文件名.md"))
    );
    assert!(results.iter().all(|file| file.matches.is_empty()));

    press(&mut app, contents);
    app.panels.global.engine.wait();
    paint(&mut app);
    let results = &app.panels.global.engine.results;
    assert!(
        results
            .iter()
            .any(|file| file.path == root.join("Recipes/茶.md") && !file.matches.is_empty())
    );

    // 再次点击第一行的搜索图标即可关闭搜索返回文件视图。
    press(&mut app, search);
    assert_eq!(app.panels.sidebar.view, SidebarView::Files);

    let folder = root.join("Recipes");
    let row = app
        .editor
        .workspace
        .as_ref()
        .unwrap()
        .row_of(&folder)
        .unwrap();
    let (x, y) = tree_row_center(&app, row);
    app.on_mouse_move(x, y);
    let (_, add, add_folder, more) = app.notebook_folder_actions(x, y).unwrap();
    press(&mut app, more);
    assert_eq!(
        app.overlays.context_menu.as_ref().unwrap().target,
        MenuTarget::Tree(Some(folder.clone()))
    );
    app.dismiss_popup();
    press(&mut app, add);
    assert_eq!(app.panels.name_input.as_ref().unwrap().dir, folder);
    assert_eq!(
        app.panels.name_input.as_ref().unwrap().kind,
        plinth_editor::EntryKind::File
    );
    app.close_name_input();
    app.on_mouse_move(x, y);
    press(&mut app, add_folder);
    assert_eq!(app.panels.name_input.as_ref().unwrap().dir, folder);
    assert_eq!(
        app.panels.name_input.as_ref().unwrap().kind,
        plinth_editor::EntryKind::Dir
    );
    app.close_name_input();

    let tea = root.join("Recipes/茶.md");
    app.open_path(&tea);
    paint(&mut app);

    let outline_btn = app.panels.sidebar.navigation.outline;
    press(&mut app, outline_btn);
    paint(&mut app);
    assert_eq!(app.panels.sidebar.view, SidebarView::Outline);
    assert!(app.layout.tree.h == 0.0 && app.layout.outline.h > 200.0);
    assert_eq!(app.panels.sidebar.navigation.outline, outline_btn);
    let items: Vec<_> = app
        .panels
        .outline
        .items
        .iter()
        .map(|s| (s.depth, s.name.as_str()))
        .collect();
    assert_eq!(items, [(0, "茶"), (1, "冲泡"), (2, "时间")]);
    assert!(
        app.hits
            .outline
            .iter()
            .all(|(_, hit)| matches!(hit, OutlineTarget::Row(_)))
    );
    let row = app
        .hits
        .outline
        .iter()
        .find(|(_, hit)| *hit == OutlineTarget::Row(2))
        .unwrap()
        .0;
    press(&mut app, row);
    let doc = app.editor.active().unwrap();
    assert_eq!(doc.text().line_of(doc.selection.head), 6);
    press(&mut app, outline_btn);
    paint(&mut app);
    assert_eq!(app.panels.sidebar.view, SidebarView::Files);
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

#[test]
fn notebook_links_resolve_targets_without_a_backlinks_footer() {
    use plinth_preview::note_links::WIKI_TARGET;

    let (mut app, root) = note_app("minc-link-navigation");
    let tea = root.join("Recipes/茶.md");
    let mint = root.join("薄荷.md");
    let copy = root.join("Export/Notebook/薄荷.md");
    std::fs::create_dir_all(copy.parent().unwrap()).unwrap();
    std::fs::write(&copy, "# 薄荷副本\n").unwrap();
    std::fs::write(&tea, "# 茶\n\n[[薄荷|香草]] 和 [薄荷](../薄荷.md)。\n").unwrap();
    app.open_path(&tea);
    for _ in 0..3 {
        app.wait_for_markdown();
        paint(&mut app);
    }
    let link = app
        .hits
        .markdown_links
        .iter()
        .position(|(_, url)| url.strip_prefix(WIKI_TARGET) == Some("薄荷"))
        .expect("the Wiki link is a rendered hit");
    app.open_markdown_link(link);
    for _ in 0..3 {
        app.wait_for_markdown();
        paint(&mut app);
    }
    assert_eq!(
        app.editor.active().unwrap().path.as_deref(),
        Some(mint.as_path())
    );
    app.scroll_markdown_to(f32::MAX);
    paint(&mut app);

    // 不再在正文末尾渲染「引用此笔记」区域。
    let preview = &app.preview.markdown;
    let layout = preview.session.layout.as_ref().unwrap();
    assert_eq!(preview.height, layout.height());

    let index = app.note_links.index.as_ref().unwrap();
    assert!(index.backlinks(&mint).is_some());
    assert!(index.backlinks(&copy).is_none());
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

#[test]
fn notebook_links_with_equally_near_targets_open_a_choice_not_a_note() {
    use plinth_preview::note_links::WIKI_TARGET;

    let (mut app, root) = note_app("minc-link-choice");
    let tea = root.join("Recipes/茶.md");
    let other = root.join("Recipes/Herbs/薄荷.md");
    std::fs::create_dir_all(other.parent().unwrap()).unwrap();
    std::fs::write(&tea, "[[薄荷]]").unwrap();
    std::fs::write(&other, "# Another mint").unwrap();
    app.open_path(&tea);
    for _ in 0..3 {
        app.wait_for_markdown();
        paint(&mut app);
    }
    let link = app
        .hits
        .markdown_links
        .iter()
        .position(|(_, url)| url.strip_prefix(WIKI_TARGET) == Some("薄荷"))
        .unwrap();
    app.open_markdown_link(link);
    assert_eq!(
        app.editor.active().unwrap().path.as_deref(),
        Some(tea.as_path())
    );
    assert!(app.overlays.picker.open);
    assert_eq!(app.overlays.picker.hits.len(), 2);
    let index = app.note_links.index.as_ref().unwrap();
    assert!(index.backlinks(&root.join("薄荷.md")).is_none());
    assert!(index.backlinks(&other).is_none());
    let candidate = app
        .overlays
        .picker
        .hits
        .iter()
        .position(|&i| app.overlays.picker.notebook.as_ref().unwrap().index.notes[i].path == other)
        .unwrap();
    app.overlays.picker.selected = candidate;
    app.accept_notebook_search();
    assert_eq!(
        app.editor.active().unwrap().path.as_deref(),
        Some(other.as_path())
    );
    assert_eq!(std::fs::read_to_string(&tea).unwrap(), "[[薄荷]]");
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

#[test]
fn notebook_save_shortcut_clears_the_title_dot_without_a_notice() {
    use crate::keymap::{KeyCode, Mods, Os, Stroke};

    use_vscode_keys();
    let (mut app, root) = note_app("minc-writing-manual-save");
    app.config.auto_save = Some(plinth_config::AutoSave::Off);
    let note = root.join("薄荷.md");
    let original = std::fs::read_to_string(&note).unwrap();
    app.open_path(&note);
    paint(&mut app);
    assert_eq!(app.hits.tabs.len(), 1);
    assert!(!app.editor.active().unwrap().is_dirty());
    app.run(Command::Insert("manual edit\n".into()));
    paint(&mut app);
    if std::env::var_os("PLINTH_SNAPSHOT_DIR").is_some() {
        shoot(&mut app, "notebook-unsaved-title");
    }
    assert_eq!(app.auto_save_tick(Instant::now()), None);
    assert_eq!(std::fs::read_to_string(&note).unwrap(), original);
    assert!(app.editor.active().unwrap().is_dirty());

    assert!(app.on_shortcut(Stroke {
        key: KeyCode::Char('s'),
        mods: if Os::CURRENT == Os::Mac {
            Mods::META
        } else {
            Mods::CTRL
        },
    }));
    app.wait_for_saves();
    paint(&mut app);
    assert!(
        std::fs::read_to_string(&note)
            .unwrap()
            .contains("manual edit")
    );
    assert!(!app.editor.active().unwrap().is_dirty());
    assert!(app.notice.text.is_none() && app.status.message.is_none());
    std::fs::remove_dir_all(root.parent().unwrap()).unwrap();
}

#[test]
fn notebook_saves_within_one_second_and_flushes_the_latest_edit_before_switching() {
    use web_time::{Duration, Instant};

    let (mut app, root) = note_app("minc-writing-autosave");
    let tea = root.join("Recipes/茶.md");
    let mint = root.join("薄荷.md");
    app.config.auto_save = Some(plinth_config::AutoSave::AfterDelay);
    app.open_path(&tea);
    let tea_id = app.editor.active().unwrap().id;
    app.run(Command::Insert("first edit\n".into()));
    let now = Instant::now();
    let deadline = now + Duration::from_secs(1);
    assert_eq!(app.auto_save_tick(now), Some(deadline));
    app.run(Command::Insert("second edit\n".into()));
    assert_eq!(
        app.auto_save_tick(now + Duration::from_millis(700)),
        Some(deadline)
    );
    assert_eq!(app.auto_save_tick(deadline), None);
    app.wait_for_saves();
    assert!(
        std::fs::read_to_string(&tea)
            .unwrap()
            .contains("second edit")
    );
    assert!(!app.editor.active().unwrap().is_dirty());

    app.run(Command::Insert("before switching\n".into()));
    app.open_path(&mint);
    assert!(app.editor.document(tea_id).is_none());
    assert_eq!(app.editor.documents.len(), 1);
    assert_eq!(
        app.editor.active().unwrap().path.as_deref(),
        Some(mint.as_path())
    );
    assert!(
        std::fs::read_to_string(&tea)
            .unwrap()
            .contains("before switching")
    );
    std::fs::remove_dir_all(root.parent().unwrap()).unwrap();
}

#[test]
fn notebook_preserves_the_open_document_if_switching_cannot_save_it() {
    let (mut app, root) = note_app("minc-writing-conflict");
    app.config.auto_save = Some(plinth_config::AutoSave::AfterDelay);
    let tea = root.join("Recipes/茶.md");
    let mint = root.join("薄荷.md");
    app.open_path(&tea);
    let tea_id = app.editor.active().unwrap().id;
    app.run(Command::Insert("local edit\n".into()));
    std::fs::write(&tea, "An external process replaced this note.\n").unwrap();

    // 冲突中的文档不能自动保存时保留在原标签中，新打开的文件切到旁边的标签打开，互不覆盖。
    app.open_path(&mint);
    assert_eq!(app.editor.documents.len(), 2);
    assert_eq!(
        app.editor.active().unwrap().path.as_deref(),
        Some(mint.as_path())
    );
    let tea_doc = app.editor.document(tea_id).unwrap();
    assert!(tea_doc.is_dirty());
    assert_eq!(
        std::fs::read_to_string(&tea).unwrap(),
        "An external process replaced this note.\n"
    );

    // 再次从文件树切换到目录：不丢失冲突中的标签。
    let recipes = root.join("Recipes");
    let row = app
        .editor
        .workspace
        .as_ref()
        .unwrap()
        .row_of(&recipes)
        .unwrap();
    let at = tree_row_center(&app, row);
    paint(&mut app);
    click(&mut app, at);
    assert!(app.library_shown());
    let tea_doc = app.editor.document(tea_id).unwrap();
    assert!(tea_doc.is_dirty());
    assert_eq!(
        std::fs::read_to_string(&tea).unwrap(),
        "An external process replaced this note.\n"
    );
    std::fs::remove_dir_all(root.parent().unwrap()).unwrap();
}

#[test]
fn notebook_switch_prompts_to_save_when_auto_save_is_off() {
    let (mut app, root) = note_app("minc-switch-confirm");
    app.config.auto_save = Some(plinth_config::AutoSave::Off);
    let tea = root.join("Recipes/茶.md");
    let mint = root.join("薄荷.md");
    let original_tea = std::fs::read_to_string(&tea).unwrap();

    app.open_path(&tea);
    let tea_id = app.editor.active().unwrap().id;
    app.run(Command::Insert("unsaved draft\n".into()));

    // 自动保存关闭且当前标签有未保存修改时，切换打开其他文件不会丢失草稿。
    app.open_path(&mint);
    assert_eq!(app.editor.documents.len(), 2);
    assert_eq!(
        app.editor.active().unwrap().path.as_deref(),
        Some(mint.as_path())
    );
    assert!(app.editor.document(tea_id).unwrap().is_dirty());
    assert_eq!(std::fs::read_to_string(&tea).unwrap(), original_tea);

    // 关闭含有未保存修改的标签时提示确认：取消保留、放弃不写盘、保存则写回磁盘。
    let tea_idx = app.editor.index_of(tea_id).unwrap();
    app.close_tab(tea_idx);
    assert!(app.closing.prompt.is_some());
    app.answer_save_prompt(SaveChoice::Cancel);
    assert!(app.closing.prompt.is_none());
    assert!(app.editor.document(tea_id).is_some());
    assert_eq!(std::fs::read_to_string(&tea).unwrap(), original_tea);

    let tea_idx = app.editor.index_of(tea_id).unwrap();
    app.close_tab(tea_idx);
    assert!(app.closing.prompt.is_some());
    app.answer_save_prompt(SaveChoice::Save);
    app.wait_for_saves();
    assert!(app.closing.prompt.is_none());
    assert!(app.editor.document(tea_id).is_none());
    assert!(
        std::fs::read_to_string(&tea)
            .unwrap()
            .contains("unsaved draft")
    );

    std::fs::remove_dir_all(root.parent().unwrap()).unwrap();
}

#[test]
fn notebook_restores_all_session_tabs_even_with_legacy_config_flag() {
    use plinth_config::{Session, Tab};

    let (mut app, root) = note_app("minc-writing-session");
    let tea = root.join("Recipes/茶.md");
    let mint = root.join("薄荷.md");
    let session = Session {
        folder: root.clone(),
        tabs: vec![Tab::File(tea), Tab::File(mint.clone())],
        active: Some(1),
        ..Session::default()
    };
    app.state.set_session(session.clone());
    app.open_folder_now(&root);
    assert_eq!(app.editor.documents.len(), 2);
    assert_eq!(
        app.editor.active().unwrap().path.as_deref(),
        Some(mint.as_path())
    );

    let mut restored = blank_app(false);
    restored.panels.sidebar.legacy_chrome = false;
    restored.config.ui_persistent_tabs = Some(false);
    restored.state.set_session(session);
    restored.open_folder_now(&root);
    assert_eq!(restored.editor.documents.len(), 2);
    assert_eq!(
        restored.editor.active().unwrap().path.as_deref(),
        Some(mint.as_path())
    );
    std::fs::remove_dir_all(root.parent().unwrap()).unwrap();
}

#[test]
#[ignore = "manual notebook UI snapshots"]
fn shoot_notebook_navigation() {
    let mut empty = blank_app(false);
    empty.panels.sidebar.legacy_chrome = false;
    empty.restore_panel_width();
    empty.restore_sidebar_for_window();
    empty.state.recent = vec![
        PathBuf::from("/tmp/写作笔记"),
        PathBuf::from("/tmp/项目资料"),
    ];
    empty.relayout();
    shoot(&mut empty, "notebook-sidebar-empty");
    let (mut app, root) = note_app("minc-notebook-snapshots");
    app.restore_panel_width();
    app.relayout();
    let tea = root.join("Recipes/茶.md");
    let mint = root.join("薄荷.md");
    std::fs::write(&mint, "# 薄荷\n\n参见 [[茶]] 的冲泡步骤。\n").unwrap();
    app.refresh_library();
    shoot(&mut app, "notebook-library-root");
    app.on_mouse_move(app.layout.sidebar.x + 24.0, app.layout.sidebar.y + 80.0);
    paint(&mut app);
    let heading = app.panels.sidebar.navigation.folder_menu;
    press(&mut app, heading);
    shoot(&mut app, "notebook-workspace-menu");
    app.dismiss_popup();
    app.open_path(&tea);
    for _ in 0..4 {
        app.wait_for_markdown();
        paint(&mut app);
    }
    shoot(&mut app, "notebook-sidebar");
    let toggle = app.layout.sidebar_button;
    press(&mut app, toggle);
    shoot(&mut app, "notebook-sidebar-collapsed");
    press(&mut app, toggle);
    let menu = app.panels.sidebar.navigation.tree_menu;
    press(&mut app, menu);
    app.run_menu_command(MenuCommand::NotebookOutline);
    app.on_mouse_move(300.0, 120.0);
    paint(&mut app);
    shoot(&mut app, "notebook-outline");
    app.show_files();
    let search = app.panels.sidebar.navigation.search;
    press(&mut app, search);
    shoot(&mut app, "notebook-search");
    app.show_files();
    std::fs::remove_dir_all(root.parent().unwrap()).unwrap();
}

#[test]
fn clicking_blank_sidebar_area_does_nothing() {
    let (mut app, root) = note_app("minc-sidebar-blank-noop");
    let folder = root.join("Recipes");
    let note = root.join("薄荷.md");

    app.open_path(&note);
    paint(&mut app);
    assert!(!app.library_shown());
    let selected = app.editor.workspace.as_ref().unwrap().selected;
    assert!(selected.is_some());

    let tree = app.layout.tree;
    let blank = (
        tree.x + 40.0,
        tree.bottom() - crate::app::workspace::notebook::FOOTER - 12.0,
    );
    assert!(app.tree_blank_at(blank.1));
    let active = app.editor.active().map(|d| d.id);
    let focus = app.focus;
    let library_folder = app.library.folder.clone();

    // 从笔记点击侧栏空白处：不回到笔记库主页，选区、活动标签和焦点都不变。
    click(&mut app, blank);
    paint(&mut app);
    assert!(!app.library_shown());
    assert_eq!(app.library.folder, library_folder);
    assert_eq!(app.editor.workspace.as_ref().unwrap().selected, selected);
    assert_eq!(app.editor.active().map(|d| d.id), active);
    assert_eq!(app.focus, focus);

    // 从子目录点击侧栏空白处：仍停在子目录，双击也不弹出新建输入框。
    let row = row_of(&app, "Recipes");
    let at = tree_row_center(&app, row);
    click(&mut app, at);
    paint(&mut app);
    assert_eq!(app.library.folder.as_ref(), Some(&folder));
    let shown = app.library_shown();
    let selected = app.editor.workspace.as_ref().unwrap().selected;
    let active = app.editor.active().map(|d| d.id);

    app.pointer.last_click = None;
    click(&mut app, blank);
    click(&mut app, blank);
    paint(&mut app);
    assert_eq!(app.library_shown(), shown);
    assert_eq!(app.library.folder.as_ref(), Some(&folder));
    assert_eq!(app.editor.workspace.as_ref().unwrap().selected, selected);
    assert_eq!(app.editor.active().map(|d| d.id), active);
    assert!(app.panels.name_input.is_none());

    std::fs::remove_dir_all(root.parent().unwrap()).unwrap();
}

#[test]
fn notebook_footer_appears_on_sidebar_hover_and_toggles_flat_list() {
    use crate::app::workspace::SidebarFileMode;

    let (mut app, root) = note_app("minc-footer-flat");
    app.config.ui_animations = Some(false);
    std::fs::write(root.join("cover.png"), b"not-a-note").unwrap();
    std::fs::write(root.join("data.json"), "{\"a\":1}\n").unwrap();
    paint(&mut app);

    // 默认未悬停在侧栏时底部栏以低透明度常驻显示，且不遮挡文件树底部、支持直接点击。
    assert!(!app.sidebar_footer_wanted());
    assert_eq!(
        app.sidebar_footer_opacity(),
        crate::app::workspace::notebook::FOOTER_IDLE_OPACITY
    );
    assert!(app.layout.tree.bottom() <= app.panels.sidebar.navigation.footer.y);
    let view_btn = app.panels.sidebar.navigation.view_mode;
    assert_eq!(
        app.notebook_sidebar_at(view_btn.x + 4.0, view_btn.y + 4.0),
        Some(crate::app::workspace::notebook::SidebarTarget::ViewModeToggle)
    );

    // 悬停到侧栏任意位置时底部栏出现，点击右侧切换按钮切换到平铺列表。
    app.on_mouse_move(app.layout.sidebar.x + 24.0, app.layout.sidebar.y + 80.0);
    paint(&mut app);
    assert!(app.sidebar_footer_wanted());
    assert_eq!(app.sidebar_footer_opacity(), 1.0);
    press(&mut app, view_btn);
    paint(&mut app);
    assert_eq!(app.panels.sidebar.file_mode, SidebarFileMode::FlatList);

    // 平铺列表包含 Markdown 与 .txt，排除隐藏文件及图片/JSON。
    let paths: Vec<_> = app
        .panels
        .sidebar
        .flat_notes
        .items
        .iter()
        .map(|item| item.path.clone())
        .collect();
    assert!(paths.contains(&root.join("薄荷.md")));
    assert!(paths.contains(&root.join("Recipes/茶.md")));
    assert!(paths.contains(&root.join("config.txt")));
    assert!(!paths.contains(&root.join(".hidden.md")));
    assert!(!paths.contains(&root.join("cover.png")));
    assert!(!paths.contains(&root.join("data.json")));

    // 点击平铺列表中的某一行即可打开对应文件。
    let row0 = app.layout.tree;
    click(&mut app, (row0.x + 24.0, row0.y + 20.0));
    paint(&mut app);
    assert_eq!(app.editor.active().unwrap().path.as_ref(), Some(&paths[0]));

    // 鼠标移出侧栏后底部栏回到常驻低透明度。
    app.on_mouse_move(app.layout.editor.x + 40.0, app.layout.editor.y + 40.0);
    paint(&mut app);
    assert!(!app.sidebar_footer_wanted());
    assert_eq!(
        app.sidebar_footer_opacity(),
        crate::app::workspace::notebook::FOOTER_IDLE_OPACITY
    );
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

#[test]
fn notebook_new_tab_button_opens_empty_tab_and_preserves_existing_tabs() {
    use crate::app::PlaceholderAction;

    let (mut app, root) = note_app("minc-new-tab-bar");
    let mint = root.join("薄荷.md");
    let tea = root.join("Recipes/茶.md");
    let cfg = root.join("config.txt");
    app.open_path(&mint);
    paint(&mut app);

    assert_eq!(app.editor.documents.len(), 1);
    let new_tab = app.tabs.new_tab;
    assert!(new_tab.w > 0.0 && new_tab.h > 0.0);
    assert!(app.caption_controls().contains(&new_tab));

    // 点击「+」打开空的「新标签页」，不会直接在磁盘新建文件，并在编辑区绘制快捷入口。
    press(&mut app, new_tab);
    paint(&mut app);
    assert_eq!(app.editor.documents.len(), 2);
    assert_eq!(app.hits.tabs.len(), 2);
    assert_eq!(app.editor.documents[0].path.as_ref(), Some(&mint));
    assert_eq!(app.editor.active, Some(1));
    assert_eq!(
        app.editor.active().unwrap().reading,
        Some(plinth_editor::Reading::NewTab)
    );
    assert!(!root.join("untitled.md").exists());
    for action in [
        PlaceholderAction::NewNote,
        PlaceholderAction::OpenFile,
        PlaceholderAction::QuickOpen,
        PlaceholderAction::BrowseLibrary,
    ] {
        assert!(
            app.hits.placeholder.iter().any(|&(_, a)| a == action),
            "missing placeholder pill {action:?}"
        );
    }
    assert_eq!(
        app.hits
            .placeholder
            .iter()
            .any(|&(_, a)| a == PlaceholderAction::Zhihu),
        crate::keymap::Action::Zhihu.available_in_build()
    );

    // 在新标签页打开茶.md、再切换到 config.txt：均仅在当前第 2 个标签页内切换，保留第 1 个标签。
    app.open_path(&tea);
    paint(&mut app);
    assert_eq!(app.editor.documents.len(), 2);
    assert_eq!(app.editor.documents[0].path.as_ref(), Some(&mint));
    assert_eq!(app.editor.documents[1].path.as_ref(), Some(&tea));
    assert_eq!(app.editor.active, Some(1));

    app.open_path(&cfg);
    paint(&mut app);
    assert_eq!(app.editor.documents.len(), 2);
    assert_eq!(app.editor.documents[0].path.as_ref(), Some(&mint));
    assert_eq!(app.editor.documents[1].path.as_ref(), Some(&cfg));

    // 在新标签页上点击「新建笔记」，在当前位置创建 untitled.md 并替换该空标签页。
    let new_tab = app.tabs.new_tab;
    press(&mut app, new_tab);
    paint(&mut app);
    assert_eq!(app.editor.documents.len(), 3);
    let new_note_pill = app
        .hits
        .placeholder
        .iter()
        .find_map(|&(r, a)| (a == PlaceholderAction::NewNote).then_some(r))
        .unwrap();
    press(&mut app, new_note_pill);
    paint(&mut app);
    assert_eq!(app.editor.documents.len(), 3);
    assert_eq!(
        app.editor.active().unwrap().path.as_deref(),
        Some(plinth_editor::canonical_path(&root.join("untitled.md")).as_path())
    );
    assert!(root.join("untitled.md").exists());
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

#[test]
fn notebook_footer_animates_with_curve_and_new_tab_is_icon_only_with_tooltip() {
    use crate::app::animation::{Clock, FOOTER_FADE_IN};

    let (mut app, root) = note_app("minc-footer-curve-newtab");
    app.config.ui_animations = Some(true);
    paint(&mut app);

    // 验证底部栏淡入使用三次缓出曲线（从 idle 淡入至 1.0：0.55 + 0.45 * 0.875）。
    let idle = crate::app::workspace::notebook::FOOTER_IDLE_OPACITY;
    assert_eq!(app.sidebar_footer_opacity(), idle);
    app.panels.sidebar.footer_shown = true;
    app.panels.sidebar.footer_fade = Some((
        idle,
        1.0,
        Clock::stopped(FOOTER_FADE_IN, FOOTER_FADE_IN / 2),
    ));
    assert!((app.sidebar_footer_opacity() - (idle + (1.0 - idle) * 0.875)).abs() < 1e-6);

    // 新建标签页为纯图标按钮并带有悬停提示。
    let new_tab = app.tabs.new_tab;
    assert_eq!(new_tab.w, crate::theme::BUTTON);
    assert_eq!(new_tab.h, crate::theme::BUTTON);
    app.on_mouse_move(new_tab.x + new_tab.w / 2.0, new_tab.y + new_tab.h / 2.0);
    assert_eq!(app.pointer.hover, Hover::NewTab);
    assert!(app.pointer.hover.has_tooltip());
    let (tip_rect, tip_text) =
        crate::view::tests::tooltip(&app).expect("NewTab should show tooltip");
    assert_eq!(tip_rect, new_tab);
    assert_eq!(tip_text, plinth_i18n::t!("workspace-notebook-new-tab"));
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

#[test]
fn notebook_search_ranks_relevance_caps_at_five_and_expands_more() {
    use crate::app::ResultRow;

    let (mut app, root) = note_app("minc-search-cards");
    std::fs::write(
        root.join("薄荷.md"),
        "# 薄荷\n\n第一行薄荷\n第二行薄荷\n第三行薄荷\n第四行薄荷\n第五行薄荷\n第六行薄荷\n",
    )
    .unwrap();
    std::fs::write(root.join("01_泡茶步骤.md"), "步骤中提到薄荷。\n").unwrap();
    std::fs::write(root.join("meta.json"), "{\"tag\":\"薄荷\"}\n").unwrap();

    paint(&mut app);
    let search = app.panels.sidebar.navigation.search;
    press(&mut app, search);
    app.panels.global.query.set_text("薄荷");
    app.global_changed(true);
    app.panels.global.engine.wait();
    paint(&mut app);

    // 相关性排序：文件名命中 (`薄荷.md`) 最前，其次为 Markdown 笔记，非笔记 (`meta.json`) 垫底。
    let results = &app.panels.global.engine.results;
    assert_eq!(results[0].path, root.join("薄荷.md"));
    assert_eq!(results.last().unwrap().path, root.join("meta.json"));

    // 超过 5 条匹配的笔记默认截断为 5 条并附带「显示其余 2 个匹配项」。
    let rows = app.panels.global.rows().to_vec();
    let file0_matches: Vec<_> = rows
        .iter()
        .filter(|r| matches!(r, ResultRow::Match(0, _)))
        .collect();
    assert_eq!(file0_matches.len(), 5);
    let more_index = rows
        .iter()
        .position(|r| *r == ResultRow::More(0, 2))
        .expect("should show More(0, 2) row");

    let more_rect = app.result_row_rect(more_index);
    press(&mut app, more_rect);
    paint(&mut app);

    let expanded_rows = app.panels.global.rows();
    assert_eq!(
        expanded_rows
            .iter()
            .filter(|r| matches!(r, ResultRow::Match(0, _)))
            .count(),
        7
    );
    assert!(
        !expanded_rows
            .iter()
            .any(|r| matches!(r, ResultRow::More(0, _)))
    );

    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

#[test]
fn notebook_root_row_returns_home_and_collapses_all_subfolders() {
    let (mut app, root) = note_app("minc-root-row-home");
    let folder = root.join("Recipes");
    let nested = folder.join("Drinks");
    let other = root.join("Ideas");
    let note = nested.join("茶.md");
    let idea = other.join("Recipe.md");
    for (dir, path) in [(&nested, &note), (&other, &idea)] {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(path, "# Tea").unwrap();
    }
    let ws = app.editor.workspace.as_mut().unwrap();
    ws.refresh();
    ws.reveal(&idea);
    app.open_path(&note);
    paint(&mut app);
    assert!(!app.library_shown());

    let root_row = app.panels.sidebar.navigation.root_row;
    assert!(root_row.h > 0.0 && root_row.w > 0.0);
    assert!(app.layout.tree.y >= root_row.bottom());

    let ws = app.editor.workspace.as_ref().unwrap();
    for directory in [&folder, &nested, &other] {
        assert!(ws.rows()[ws.row_of(directory).unwrap()].expanded);
    }

    // 点击根级目录行：主区域返回库主页，侧栏只显示顶层目录和文件。
    click(&mut app, (root_row.x + 18.0, root_row.y + root_row.h / 2.0));
    paint(&mut app);

    assert!(app.library_shown());
    assert_eq!(app.library.folder.as_deref(), Some(root.as_path()));
    let ws = app.editor.workspace.as_ref().unwrap();
    assert!(ws.rows().iter().all(|row| row.depth == 0 && !row.expanded));
    assert!(ws.row_of(&folder).is_some());
    assert!(ws.row_of(&other).is_some());
    assert!(ws.row_of(&nested).is_none());
    assert!(ws.row_of(&idea).is_none());

    // 目录已收起时，从子目录再点根级目录行也能回到根目录主页。
    app.browse_library_folder(folder.clone(), crate::app::Focus::Editor);
    paint(&mut app);
    assert_eq!(app.library.folder.as_deref(), Some(folder.as_path()));
    press(&mut app, root_row);
    paint(&mut app);
    assert!(app.library_shown());
    assert_eq!(app.library.folder.as_deref(), Some(root.as_path()));
    assert!(
        !app.editor
            .workspace
            .as_ref()
            .unwrap()
            .has_expanded_subfolders()
    );

    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

#[test]
fn notebook_flat_list_click_does_not_jump_scroll() {
    use crate::app::ScrollTarget;
    use crate::app::workspace::SidebarFileMode;
    use crate::app::workspace::flat_list::FLAT_ROW;

    let (mut app, root) = note_app("minc-flat-scroll-stable");
    for i in 0..16 {
        std::fs::write(
            root.join(format!("note-{i:02}.md")),
            format!("# Note {i}\n\nbody {i}\n"),
        )
        .unwrap();
    }
    paint(&mut app);
    let view_mode = app.panels.sidebar.navigation.view_mode;
    press(&mut app, view_mode);
    assert_eq!(app.panels.sidebar.file_mode, SidebarFileMode::FlatList);
    paint(&mut app);

    app.panels.sidebar.flat_notes.scroll = 180.0;
    paint(&mut app);

    let target_index = (180.0 / FLAT_ROW).floor() as usize + 2;
    let target_path = app.panels.sidebar.flat_notes.items[target_index]
        .path
        .clone();
    let row_y = app.layout.tree.y + target_index as f32 * FLAT_ROW - 180.0 + FLAT_ROW / 2.0;
    let click_x = app.layout.tree.x + 40.0;
    click(&mut app, (click_x, row_y));
    paint(&mut app);

    assert_eq!(
        app.editor.active().unwrap().path.as_ref(),
        Some(&target_path)
    );
    assert_eq!(app.panels.sidebar.flat_notes.scroll, 180.0);
    assert!(
        !app.scroll
            .pane_glides
            .iter()
            .any(|g| g.target == ScrollTarget::Tree),
        "flat list click must not start a tree scroll glide"
    );

    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

#[test]
fn single_file_open_and_drop_keep_empty_sidebar_closed() {
    let dir = sample_folder("single-file-sidebar");
    let plain = dir.join("notes.txt");
    let note = dir.join("solo.md");
    std::fs::write(&plain, "plain text\n").unwrap();
    std::fs::write(&note, "# Solo\n\n## Sub\n\nhello\n").unwrap();

    let mut launched_with_plain = blank_app(false);
    launched_with_plain.panels.sidebar.legacy_chrome = false;
    launched_with_plain.open_path(&plain);
    launched_with_plain.restore_sidebar_for_window();
    assert!(!launched_with_plain.sidebar_open());
    assert!(launched_with_plain.sidebar_button_shown());

    let mut empty = blank_app(false);
    empty.panels.sidebar.legacy_chrome = false;
    empty.restore_sidebar_for_window();
    assert!(!empty.sidebar_open());
    assert!(!empty.sidebar_button_shown());
    empty.toggle_sidebar();
    assert!(!empty.sidebar_open());

    // Dropping a non-Markdown file into an empty window keeps the sidebar closed.
    empty.drop_plain(&plain, None);
    assert!(!empty.sidebar_open());
    assert!(empty.sidebar_button_shown());

    // Dropping a standalone Markdown file automatically opens the sidebar in Outline mode.
    empty.drop_plain(&note, None);
    empty.editor.load_active();
    empty.poll_loads();
    paint(&mut empty);
    assert!(empty.sidebar_open());
    assert_eq!(empty.panels.sidebar.view, SidebarView::Outline);
    assert!(empty.sidebar_button_shown());

    let (mut workspace, root) = note_app("close-folder-start-home");
    assert!(workspace.sidebar_open());
    assert!(workspace.sidebar_button_shown());
    workspace.close_folder_now();
    assert!(!workspace.sidebar_open());
    assert!(!workspace.sidebar_button_shown());

    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

#[test]
fn focus_mode_button_hides_sidebar_dims_chrome_and_restores_on_exit() {
    let (mut app, root) = note_app("minc-focus-mode-button");
    app.open_path(&root.join("Recipes/茶.md"));
    paint(&mut app);
    assert!(app.sidebar_open());

    let button = app.hits.focus_mode;
    assert!(button.w > 0.0);
    press(&mut app, button);
    paint(&mut app);

    assert!(app.markdown_focus());
    assert!(!app.sidebar_open());

    app.on_mouse_move(app.layout.editor.x + 20.0, crate::theme::TOP_BAR_END + 40.0);
    assert!(app.focus_chrome_dimmed());

    let button = app.hits.focus_mode;
    app.on_mouse_move(button.x + button.w / 2.0, button.y + button.h / 2.0);
    assert!(!app.focus_chrome_dimmed());

    press(&mut app, button);
    paint(&mut app);
    assert!(!app.markdown_focus());
    assert!(app.sidebar_open());

    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

#[test]
fn standalone_markdown_file_shows_outline_without_a_folder() {
    let dir = sample_folder("standalone-markdown-outline");
    let note = dir.join("solo.md");
    std::fs::write(&note, "# Solo\n\n## Details\n\ntext\n").unwrap();

    let mut app = blank_app(false);
    app.panels.sidebar.legacy_chrome = false;
    app.open_path(&note);
    app.restore_sidebar_for_window();
    paint(&mut app);
    assert!(app.library_root().is_none());
    assert!(!app.sidebar_open());

    app.run_action(crate::keymap::Action::ShowOutline);
    paint(&mut app);
    assert!(app.sidebar_open());
    assert_eq!(app.panels.sidebar.view, SidebarView::Outline);
    assert!(app.layout.outline.h > 200.0);
    let outline_btn = app.panels.sidebar.navigation.outline;
    assert!(outline_btn.w > 0.0);
    let items: Vec<_> = app
        .panels
        .outline
        .items
        .iter()
        .map(|s| (s.depth, s.name.as_str()))
        .collect();
    assert_eq!(items, [(0, "Solo"), (1, "Details")]);

    let row = app
        .hits
        .outline
        .iter()
        .find(|(_, hit)| *hit == OutlineTarget::Row(1))
        .unwrap()
        .0;
    press(&mut app, row);
    let doc = app.editor.active().unwrap();
    assert_eq!(doc.text().line_of(doc.selection.head), 2);

    press(&mut app, outline_btn);
    paint(&mut app);
    assert_eq!(app.panels.sidebar.view, SidebarView::Files);
    assert!(app.panels.sidebar.navigation.open_folder.h > 0.0);
    assert_eq!(app.panels.sidebar.navigation.outline, outline_btn);

    press(&mut app, outline_btn);
    paint(&mut app);
    assert_eq!(app.panels.sidebar.view, SidebarView::Outline);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn standalone_markdown_outline_respects_the_outline_setting() {
    use crate::keymap::Action::ShowOutline;
    use crate::layout::Setting;

    let dir = sample_folder("standalone-markdown-outline-setting");
    let note = dir.join("solo.md");
    std::fs::write(&note, "# Solo\n").unwrap();

    let mut app = blank_app(false);
    app.panels.sidebar.legacy_chrome = false;
    app.open_path(&note);
    app.run_action(ShowOutline);
    paint(&mut app);
    assert!(app.outline_shown());

    let mut config = app.config.clone();
    config.outline = Some(false);
    app.adopt_config(config);
    paint(&mut app);
    assert_eq!(app.panels.sidebar.view, SidebarView::Files);
    assert!(!app.outline_shown());
    assert_eq!(app.panels.sidebar.navigation.outline.w, 0.0);

    app.run_action(ShowOutline);
    assert_eq!(app.panels.sidebar.view, SidebarView::Files);
    assert_ne!(app.focus, Focus::Outline);

    app.settings_toggle(Setting::Outline);
    paint(&mut app);
    assert!(app.panels.sidebar.navigation.outline.w > 0.0);
    app.run_action(ShowOutline);
    assert!(app.outline_shown());
    app.settings_toggle(Setting::Outline);
    assert!(!app.outline_shown());

    let _ = std::fs::remove_dir_all(dir);
}
