//! Compact file navigation for local writing windows.

use super::*;
use crate::app::workspace::notebook::SidebarTarget;
use plinth_i18n::t;

pub(super) fn draw_top_tools(app: &App, frame: &mut Frame<'_>) {
    let p = &app.palette;
    let nav = &app.panels.sidebar.navigation;
    let clip = app.layout.sidebar;
    let hot = |target| app.pointer.hover == Hover::NotebookNav(target);
    let tools_open = app.notebook_menu_open(SidebarTarget::TreeMenu);
    let outline_active = app.panels.sidebar.view == crate::layout::SidebarView::Outline;
    let search_active = app.panels.sidebar.view == crate::layout::SidebarView::Search;

    let search = nav.search;
    if search.w > 0.0 {
        draw_button(
            frame,
            p,
            search,
            clip,
            hot(SidebarTarget::Search),
            search_active,
        );
        let color = if search_active { p.text } else { p.text_muted };
        icons::magnifier(frame, center(search), color, search);
    }

    let outline = nav.outline;
    if outline.w > 0.0 {
        draw_button(
            frame,
            p,
            outline,
            clip,
            hot(SidebarTarget::OutlineToggle),
            outline_active,
        );
        let color = if outline_active { p.text } else { p.text_muted };
        icons::outline_view(frame, center(outline), color, outline);
    }

    let menu = nav.tree_menu;
    if menu.w > 0.0 {
        draw_button(
            frame,
            p,
            menu,
            clip,
            hot(SidebarTarget::TreeMenu),
            tools_open,
        );
        icons::filter(frame, center(menu), p.text_muted, menu);
    }
}

pub(super) fn draw_root_row(app: &App, frame: &mut Frame<'_>) {
    let Some(root) = app.library_root() else {
        return;
    };
    let row = app.panels.sidebar.navigation.root_row;
    if row.w <= 0.0 || row.h <= 0.0 {
        return;
    }
    let p = &app.palette;
    let clip = app.layout.sidebar;
    let active = app.library_shown() && app.library.folder.as_deref() == Some(root);
    let hovered = app.pointer.hover == Hover::NotebookNav(SidebarTarget::RootRow);
    let pill = Rect::new(
        row.x + 8.0,
        row.y + 1.0,
        (row.w - 16.0).max(0.0),
        (row.h - 2.0).max(0.0),
    );
    if active {
        frame.rect_clipped(pill, p.sidebar_selected(), RADIUS_ROW, clip);
    } else if hovered {
        frame.rect_clipped(pill, p.hover, RADIUS_ROW, clip);
    }
    let cy = icon_center_y(app, row, app.fonts.ui);
    let x = row.x + 14.0;
    let top = (cy - 6.0).round();
    icons::folder(frame, (x, top), true, p.folder, clip);
    let label_x = x + 21.0;
    let max_w = (row.right() - 12.0 - label_x).max(0.0);
    let name = plinth_editor::display_name(root);
    let label = ellipsize(frame, &name, app.fonts.ui, max_w);
    ui_text(frame, app, label_x, row, &label, p.text, clip);
}

pub(super) fn draw_footer(app: &App, frame: &mut Frame<'_>) {
    let opacity = app.sidebar_footer_opacity();
    if opacity <= 0.0 {
        return;
    }
    let Some(root) = app.library_root() else {
        return;
    };
    let p = &app.palette;
    let nav = &app.panels.sidebar.navigation;
    let clip = app.layout.sidebar;
    let footer = nav.footer;
    if footer.w <= 0.0 || footer.h <= 0.0 {
        return;
    }
    let hot = |target| app.pointer.hover == Hover::NotebookNav(target);
    let folders_open = app.notebook_menu_open(SidebarTarget::FolderMenu);
    let switching = matches!(app.file_hover(), Some(crate::app::DropZone::NotebookSwitch));
    let flat = app.panels.sidebar.file_mode == crate::app::workspace::SidebarFileMode::FlatList;

    frame.rect_clipped(footer, p.sidebar_bg, 0.0, clip);
    frame.with_opacity(opacity, |frame| {
        frame.rect_clipped(
            Rect::new(footer.x, footer.y, footer.w, 1.0),
            p.separator,
            0.0,
            clip,
        );

        let title = nav.folder_menu;
        if title.w > 0.0 {
            if hot(SidebarTarget::FolderMenu) || folders_open {
                frame.rect_clipped(title, p.hover, 0.0, clip);
            }
            if switching {
                frame.rect_clipped(title, p.accent.alpha(0.13), 0.0, clip);
            }
            let name = plinth_editor::display_name(root);
            let size = app.fonts.ui;
            let max_w = (title.w - 28.0).max(0.0);
            let name = crate::layout::fit_text(&name, max_w, false, |text| {
                frame.measure(FontKind::Ui, size, text)
            });
            let text_w = frame.measure(FontKind::Ui, size, &name);
            let group_w = text_w + 12.0;
            let name_x = (title.x + (title.w - group_w) / 2.0).max(title.x + 12.0);
            let (x, y) = (name_x + text_w + 8.0, center(title).1);
            ui_text(frame, app, name_x, title, &name, p.text, title);
            for (dy, direction) in [(-2.5, icons::Direction::Up), (2.5, icons::Direction::Down)] {
                icons::chevron(frame, (x, y + dy), 5.0, direction, p.text_muted, title);
            }
        }

        let mode = nav.view_mode;
        if title.w > 0.0 && mode.w > 0.0 {
            frame.rect_clipped(
                Rect::new(mode.x - 1.0, mode.y, 1.0, mode.h),
                p.separator,
                0.0,
                clip,
            );
        }
        if mode.w > 0.0 {
            let hovered = hot(SidebarTarget::ViewModeToggle);
            if hovered {
                frame.rect_clipped(mode, p.hover, 0.0, clip);
            }
            let color = if hovered { p.text } else { p.text_muted };
            if flat {
                icons::file_tree(frame, center(mode), color, mode);
            } else {
                icons::flat_list(frame, center(mode), color, mode);
            }
        }
    });
}

pub(super) fn draw_empty_sidebar(app: &App, frame: &mut Frame<'_>) {
    let p = &app.palette;
    let nav = &app.panels.sidebar.navigation;
    let clip = app.layout.sidebar;
    let open = nav.open_folder;
    if open.h <= 0.0 {
        return;
    }
    let hot = |target| app.pointer.hover == Hover::NotebookNav(target);
    let (cx, _) = center(open);
    let tile = Rect::new(cx - 18.0, open.y - 46.0, 36.0, 36.0);
    frame.rect_clipped(tile, p.editor_bg, 8.0, clip);
    let tile_outline = icons::rounded_outline(tile.x, tile.y, tile.w, tile.h, 8.0);
    frame.stroke(&tile_outline, 1.0, p.chrome_border(), clip);
    icons::folder_small(frame, center(tile), p.accent, clip);

    let text = t!("workspace-notebook-open-folder");
    let button = open;
    let open_hovered = hot(SidebarTarget::OpenFolder);
    frame.rect_clipped(
        button,
        if open_hovered { p.hover } else { p.editor_bg },
        RADIUS_ROW,
        clip,
    );
    let btn_outline = icons::rounded_outline(button.x, button.y, button.w, button.h, RADIUS_ROW);
    frame.stroke(
        &btn_outline,
        1.0,
        if open_hovered {
            p.accent.alpha(0.55)
        } else {
            p.chrome_border()
        },
        clip,
    );
    let label = ellipsize(frame, text, app.fonts.ui, (button.w - 12.0).max(0.0));
    let left = cx - frame.measure(FontKind::Ui, app.fonts.ui, &label) / 2.0;
    ui_text(frame, app, left, button, &label, p.text, button);

    if !nav.recent.is_empty() {
        let sep_y = open.bottom() + 7.0;
        frame.rect_clipped(
            Rect::new(clip.x + 18.0, sep_y, (clip.w - 36.0).max(0.0), 1.0),
            p.separator,
            0.0,
            clip,
        );
    }

    for &(row, i) in &nav.recent {
        let Some(path) = app.state.recent.get(i) else {
            continue;
        };
        let hovered = hot(SidebarTarget::Recent(i));
        draw_button(frame, p, row, clip, hovered, false);
        let name = app.recent_title(path);
        let dot_color = p
            .project_badge(&name, app.state.badge_color(path))
            .background;
        let dot = Rect::new(row.x + 10.0, (center(row).1 - 3.5).round(), 7.0, 7.0);
        frame.rect_clipped(dot, dot_color, 3.5, row);
        let name = ellipsize(frame, &name, app.fonts.ui, (row.w - 30.0).max(0.0));
        let color = if hovered { p.text } else { p.text_muted };
        ui_text(frame, app, row.x + 25.0, row, &name, color, row);
    }
    let more = nav.more;
    let more_hovered = hot(SidebarTarget::MoreFolders);
    draw_button(frame, p, more, clip, more_hovered, false);
    icons::more(frame, (more.x + 13.0, center(more).1), p.text_muted, more);
    ui_text(
        frame,
        app,
        more.x + 25.0,
        more,
        t!("workspace-notebook-more-folders"),
        if more_hovered { p.text } else { p.text_muted },
        more,
    );
}

pub(super) fn draw_folder_actions(app: &App, frame: &mut Frame<'_>) {
    let (x, y) = app.mouse();
    let Some((index, add, add_folder, more)) = app.notebook_folder_actions(x, y) else {
        return;
    };
    let p = &app.palette;
    let clip = app.layout.tree;
    for (r, target) in [
        (add, SidebarTarget::FolderNew(index)),
        (add_folder, SidebarTarget::FolderNewFolder(index)),
        (more, SidebarTarget::FolderContext(index)),
    ] {
        draw_button(
            frame,
            p,
            r,
            clip,
            app.pointer.hover == Hover::NotebookNav(target),
            false,
        );
    }
    icons::add_file(frame, center(add), p.text_muted, add);
    icons::add_folder(frame, center(add_folder), p.text_muted, add_folder);
    icons::more(frame, center(more), p.text_muted, more);
}
