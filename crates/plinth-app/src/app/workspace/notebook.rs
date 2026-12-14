//! Navigation for the current local workspace.

use super::*;
use std::path::{Path, PathBuf};

const ROW: f32 = 30.0;
pub(crate) const FOOTER: f32 = 36.0;
pub(crate) const FOOTER_IDLE_OPACITY: f32 = 0.55;
const RECENT_LIMIT: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SidebarTarget {
    Search,
    OutlineToggle,
    TreeMenu,
    RootRow,
    FolderMenu,
    ViewModeToggle,
    FooterBg,
    FlatRow(usize),
    OpenFolder,
    Recent(usize),
    MoreFolders,
    FolderNew(usize),
    FolderNewFolder(usize),
    FolderContext(usize),
}

#[derive(Default)]
pub(crate) struct Navigation {
    pub(crate) search: Rect,
    pub(crate) outline: Rect,
    pub(crate) tree_menu: Rect,
    pub(crate) root_row: Rect,
    pub(crate) folder_menu: Rect,
    pub(crate) view_mode: Rect,
    pub(crate) footer: Rect,
    pub(crate) open_folder: Rect,
    pub(crate) recent: Vec<(Rect, usize)>,
    pub(crate) more: Rect,
}

pub(crate) fn note_in(root: &Path, path: &Path) -> bool {
    path.strip_prefix(root).is_ok_and(|relative| {
        !relative.as_os_str().is_empty()
            && relative
                .components()
                .all(|part| !part.as_os_str().to_string_lossy().starts_with('.'))
            && plinth_preview::markdown::is_markdown(path)
    })
}

impl App {
    /// Local writing windows use one document instead of a tab strip.
    pub(crate) fn writing_workspace(&self) -> bool {
        #[cfg(test)]
        if self.panels.sidebar.legacy_chrome {
            return false;
        }
        true
    }

    pub(crate) fn notebook_sidebar(&self) -> bool {
        self.writing_workspace() && self.library_root().is_some()
    }

    pub(crate) fn note_in_library(&self, path: &Path) -> bool {
        self.library_root().is_some_and(|root| note_in(root, path))
    }

    pub(crate) fn tree_depth_offset(&self) -> usize {
        usize::from(self.notebook_sidebar() && !self.sidebar_flat_list())
    }

    pub(crate) fn place_notebook_sidebar(&mut self) {
        let notebook = self.notebook_sidebar();
        if let Some(ws) = &mut self.editor.workspace {
            ws.set_hide_dot_entries(notebook && !self.panels.sidebar.show_hidden_files);
            ws.set_reverse_name_order(notebook && self.panels.sidebar.reverse_name_order);
            ws.set_sort_by_modified(self.panels.sidebar.sort_by_modified);
            ws.set_manual_sort(notebook && self.panels.sidebar.manual_sort);
            ws.set_excludes(&self.config.files_exclude);
        }
        self.panels.sidebar.navigation = Navigation::default();
        if !self.writing_workspace() {
            if self.panels.sidebar.view == SidebarView::Files && self.library_root().is_some() {
                let row = super::library::HOME_ROW;
                self.layout.tree.y += row;
                self.layout.tree.h = (self.layout.tree.h - row).max(0.0);
            }
            return;
        }

        let side = self.layout.sidebar;
        let bar = self.layout.sidebar_header;
        let header = Rect::new(bar.x + 8.0, bar.y, (bar.w - 20.0).max(0.0), 25.0);
        let flat_list = self.sidebar_flat_list();
        let row_h = self.tree_row_height();
        let nav = &mut self.panels.sidebar.navigation;

        match (notebook, self.panels.sidebar.view) {
            (true, SidebarView::Files | SidebarView::Outline | SidebarView::Search) => {
                use crate::theme::BUTTON_GAP;
                let toggle = self.layout.sidebar_button;
                let step = toggle.w + BUTTON_GAP;
                let right = header.right();
                let tool = |offset| {
                    let x = right - offset;
                    if x >= toggle.right() + BUTTON_GAP {
                        Rect::new(x, toggle.y, toggle.w, toggle.h)
                    } else {
                        Rect::default()
                    }
                };
                nav.tree_menu = tool(toggle.w);
                nav.outline = tool(toggle.w + step);
                nav.search = tool(toggle.w + step * 2.0);
                let footer = Rect::new(
                    side.x,
                    (side.bottom() - FOOTER).max(side.y),
                    side.w,
                    FOOTER.min(side.h),
                )
                .intersect(side);
                nav.footer = footer;
                let body_y = (footer.y + 1.0).min(footer.bottom());
                let body_h = (footer.bottom() - body_y).max(0.0);
                let mode_w = FOOTER.min(footer.w);
                let mode_btn =
                    Rect::new(footer.right() - mode_w, body_y, mode_w, body_h).intersect(side);
                nav.view_mode = mode_btn;
                let folder_w = (mode_btn.x - 1.0 - footer.x).max(0.0);
                nav.folder_menu = Rect::new(footer.x, body_y, folder_w, body_h).intersect(side);
                if self.panels.sidebar.view == SidebarView::Files {
                    let top = TOP_BAR_END + 4.0;
                    let tree_top = if !flat_list {
                        nav.root_row = Rect::new(side.x, top, side.w, row_h).intersect(side);
                        top + row_h
                    } else {
                        top
                    };
                    self.layout.tree =
                        Rect::new(side.x, tree_top, side.w, (footer.y - tree_top).max(0.0));
                }
            }
            (false, SidebarView::Files | SidebarView::Outline) => {
                use crate::theme::BUTTON_GAP;
                let toggle = self.layout.sidebar_button;
                let x = side.right() - 12.0 - toggle.w;
                if self.config.outline != Some(false) && x >= toggle.right() + BUTTON_GAP {
                    nav.outline = Rect::new(x, toggle.y, toggle.w, toggle.h);
                }
                if self.panels.sidebar.view == SidebarView::Files {
                    let width = (side.w - 44.0).clamp(0.0, 212.0);
                    let x = side.x + (side.w - width) / 2.0;
                    let recent = (0..self.state.recent.len())
                        .take(RECENT_LIMIT)
                        .collect::<Vec<_>>();
                    let top = header.bottom();
                    let height = 64.0 + ROW * (recent.len() + 2) as f32;
                    let mut y = top + ((side.bottom() - top - height) * 0.46).max(0.0) + 56.0;
                    let clipped = |y| Rect::new(x, y, width, ROW).intersect(side);
                    let button_width = 133.0_f32.min(width);
                    nav.open_folder =
                        Rect::new(x + (width - button_width) / 2.0, y, button_width, ROW)
                            .intersect(side);
                    y += ROW + 14.0;
                    for i in recent {
                        nav.recent.push((clipped(y), i));
                        y += ROW;
                    }
                    nav.more = clipped(y);
                    self.layout.tree.h = 0.0;
                }
            }
            _ => {}
        }
    }

    pub(crate) fn notebook_menu_open(&self, target: SidebarTarget) -> bool {
        use crate::app::input::context_menu::MenuTarget;
        let menu = self.overlays.context_menu.as_ref().map(|menu| &menu.target);
        matches!(
            (target, menu),
            (
                SidebarTarget::FolderMenu,
                Some(MenuTarget::NotebookWorkspaces { .. })
            ) | (SidebarTarget::TreeMenu, Some(MenuTarget::TreeTools))
        )
    }

    pub(crate) fn notebook_folder_heading(&self) -> Option<Rect> {
        if !self.sidebar_footer_present() {
            return None;
        }
        let rect = self.panels.sidebar.navigation.folder_menu;
        (rect.w > 0.0 && rect.h > 0.0).then_some(rect)
    }

    pub(in crate::app) fn open_notebook_workspaces(&mut self, at: (f32, f32)) {
        use crate::app::input::context_menu::MenuTarget;
        let Some(root) = self.library_root() else {
            return;
        };
        let roots = std::iter::once(root)
            .chain(
                self.state
                    .notebook_workspaces
                    .iter()
                    .map(PathBuf::as_path)
                    .filter(|path| *path != root),
            )
            .map(Path::to_path_buf)
            .collect();
        self.open_context_menu(
            MenuTarget::NotebookWorkspaces {
                roots,
                typora: self
                    .window
                    .handle
                    .as_ref()
                    .and_then(|_| crate::system::typora_app()),
            },
            at,
        );
    }

    pub(crate) fn sidebar_flat_list(&self) -> bool {
        self.notebook_sidebar()
            && self.panels.sidebar.view == SidebarView::Files
            && self.panels.sidebar.file_mode == super::SidebarFileMode::FlatList
    }

    pub(crate) fn sidebar_footer_present(&self) -> bool {
        self.notebook_sidebar()
            && matches!(
                self.panels.sidebar.view,
                SidebarView::Files | SidebarView::Outline
            )
            && self.panels.sidebar.visible
    }

    pub(crate) fn sidebar_footer_wanted(&self) -> bool {
        self.sidebar_footer_present()
            && (self.notebook_menu_open(SidebarTarget::FolderMenu) || self.panels.sidebar.hovered)
    }

    pub(crate) fn sidebar_footer_opacity(&self) -> f32 {
        if !self.sidebar_footer_present() {
            return 0.0;
        }
        if let Some((from, to, clock)) = self.panels.sidebar.footer_fade {
            return clock.between(from, to);
        }
        if self.sidebar_footer_wanted() {
            1.0
        } else {
            FOOTER_IDLE_OPACITY
        }
    }

    pub(in crate::app) fn sync_sidebar_footer(&mut self) {
        if !self.sidebar_footer_present() {
            self.panels.sidebar.footer_shown = false;
            self.panels.sidebar.footer_fade = None;
            return;
        }
        let wanted = self.sidebar_footer_wanted();
        if wanted == self.panels.sidebar.footer_shown {
            return;
        }
        let current = match self.panels.sidebar.footer_fade {
            Some((from, to, clock)) => clock.between(from, to),
            None => {
                if self.panels.sidebar.footer_shown {
                    1.0
                } else {
                    FOOTER_IDLE_OPACITY
                }
            }
        };
        let target = if wanted { 1.0 } else { FOOTER_IDLE_OPACITY };
        let duration = if wanted {
            crate::app::animation::FOOTER_FADE_IN
        } else {
            crate::app::animation::FOOTER_FADE_OUT
        };
        self.panels.sidebar.footer_shown = wanted;
        self.panels.sidebar.footer_fade =
            self.clock(duration).map(|clock| (current, target, clock));
        self.request_redraw();
    }

    pub(crate) fn sync_flat_notes(&mut self) {
        let Some(root) = self.library_root().map(Path::to_path_buf) else {
            return;
        };
        let show_hidden = self.panels.sidebar.show_hidden_files;
        let reverse = self.panels.sidebar.reverse_name_order;
        self.panels
            .sidebar
            .flat_notes
            .sync(&root, show_hidden, reverse);
    }

    pub(in crate::app) fn invalidate_flat_notes(&mut self) {
        self.panels.sidebar.flat_notes.invalidate();
    }

    pub(crate) fn flat_notes_max_scroll(&self) -> f32 {
        (self.panels.sidebar.flat_notes.content_height() - self.layout.tree.h).max(0.0)
    }

    pub(crate) fn flat_notes_has_scrollbar(&self) -> bool {
        self.sidebar_flat_list() && self.flat_notes_max_scroll() > 0.0
    }

    pub(crate) fn flat_row_at(&self, y: f32) -> Option<usize> {
        let tree = self.layout.tree;
        if !tree.contains(tree.x, y) {
            return None;
        }
        let y_in = y - tree.y + self.panels.sidebar.flat_notes.scroll;
        if y_in < 0.0 {
            return None;
        }
        let index = (y_in / super::flat_list::FLAT_ROW) as usize;
        (index < self.panels.sidebar.flat_notes.items.len()).then_some(index)
    }

    pub(crate) fn clamp_flat_scroll(&mut self) {
        let max = self.flat_notes_max_scroll();
        self.panels.sidebar.flat_notes.scroll =
            self.panels.sidebar.flat_notes.scroll.clamp(0.0, max);
    }

    /// 鼠标所在目录行右侧的悬停按钮：（行号，新建文件，新建目录，更多）。
    pub(crate) fn notebook_folder_actions(
        &self,
        x: f32,
        y: f32,
    ) -> Option<(usize, Rect, Rect, Rect)> {
        let tree = self.layout.tree;
        if !self.notebook_sidebar()
            || self.sidebar_flat_list()
            || self.panels.sidebar.view != SidebarView::Files
            || !tree.contains(x, y)
            || !matches!(self.pointer.drag, Drag::None)
            || self.panels.name_input.is_some()
        {
            return None;
        }
        if self.sidebar_footer_present() && self.panels.sidebar.navigation.footer.contains(x, y) {
            return None;
        }
        let index = self.tree_row_at(y)?;
        let workspace = self.editor.workspace.as_ref()?;
        let entry = workspace.rows().get(index)?;
        if entry.kind != plinth_editor::EntryKind::Dir {
            return None;
        }
        let top = self
            .tree_sticky_at(y)
            .map_or_else(|| self.tree_row_top(index), |row| row.rect.y);
        let button = |right| {
            Rect::new(
                right - 20.0,
                top + (self.tree_row_height() - 20.0) / 2.0,
                20.0,
                20.0,
            )
            .intersect(tree)
        };
        let more = button(tree.right() - 14.0);
        let add_folder = button(more.x - 1.0);
        let add = button(add_folder.x - 1.0);
        Some((index, add, add_folder, more))
    }

    pub(in crate::app) fn notebook_sidebar_at(&self, x: f32, y: f32) -> Option<SidebarTarget> {
        let nav = &self.panels.sidebar.navigation;
        if self.sidebar_footer_present() {
            if nav.view_mode.contains(x, y) {
                return Some(SidebarTarget::ViewModeToggle);
            }
            if nav.folder_menu.contains(x, y) {
                return Some(SidebarTarget::FolderMenu);
            }
            if nav.footer.contains(x, y) {
                return Some(SidebarTarget::FooterBg);
            }
        }
        [
            (nav.search, SidebarTarget::Search),
            (nav.outline, SidebarTarget::OutlineToggle),
            (nav.tree_menu, SidebarTarget::TreeMenu),
            (nav.root_row, SidebarTarget::RootRow),
            (nav.open_folder, SidebarTarget::OpenFolder),
            (nav.more, SidebarTarget::MoreFolders),
        ]
        .into_iter()
        .chain(
            nav.recent
                .iter()
                .map(|&(r, i)| (r, SidebarTarget::Recent(i))),
        )
        .find_map(|(rect, target)| rect.contains(x, y).then_some(target))
        .or_else(|| {
            if self.sidebar_flat_list() {
                let tree = self.layout.tree;
                if tree.contains(x, y)
                    && !(self.flat_notes_has_scrollbar()
                        && x >= tree.right() - crate::theme::SCROLLBAR_HIT)
                {
                    return self.flat_row_at(y).map(SidebarTarget::FlatRow);
                }
                return None;
            }
            let (index, new, new_folder, more) = self.notebook_folder_actions(x, y)?;
            if new.contains(x, y) {
                Some(SidebarTarget::FolderNew(index))
            } else if new_folder.contains(x, y) {
                Some(SidebarTarget::FolderNewFolder(index))
            } else {
                more.contains(x, y)
                    .then_some(SidebarTarget::FolderContext(index))
            }
        })
    }

    pub(in crate::app) fn press_notebook_sidebar(&mut self, target: SidebarTarget) {
        use crate::app::input::context_menu::{MenuTarget, menu_below};
        match target {
            SidebarTarget::Search => {
                if self.panels.sidebar.view == SidebarView::Search {
                    if self.state.sidebar_outline && self.outline_view_available() {
                        self.show_outline();
                    } else {
                        self.show_files();
                    }
                } else {
                    self.focus_global_search(false, None);
                }
            }
            SidebarTarget::OutlineToggle => {
                if self.panels.sidebar.view == SidebarView::Outline {
                    self.show_files();
                } else {
                    self.show_outline();
                }
            }
            SidebarTarget::FolderMenu => {
                let menu = self.panels.sidebar.navigation.folder_menu;
                self.open_notebook_workspaces((menu.x + 8.0, menu.y - 4.0));
            }
            SidebarTarget::ViewModeToggle => {
                use super::SidebarFileMode::{FlatList, Tree};
                self.panels.sidebar.file_mode = match self.panels.sidebar.file_mode {
                    Tree => FlatList,
                    FlatList => Tree,
                };
                if self.panels.sidebar.view != SidebarView::Files {
                    self.set_sidebar_view(SidebarView::Files);
                }
                self.remember_sidebar_outline(false);
                if self.panels.sidebar.file_mode == FlatList {
                    self.sync_flat_notes();
                    self.clamp_flat_scroll();
                }
                self.relayout();
                self.request_redraw();
            }
            SidebarTarget::FooterBg => {}
            SidebarTarget::FlatRow(index) => {
                let Some(path) = self
                    .panels
                    .sidebar
                    .flat_notes
                    .items
                    .get(index)
                    .map(|item| item.path.clone())
                else {
                    return;
                };
                self.open_path(&path);
                self.focus = Focus::Editor;
            }
            SidebarTarget::TreeMenu => {
                let menu = self.panels.sidebar.navigation.tree_menu;
                self.open_context_menu(MenuTarget::TreeTools, menu_below(menu));
            }
            SidebarTarget::RootRow => {
                self.browse_library();
                if self
                    .editor
                    .workspace
                    .as_ref()
                    .is_some_and(plinth_editor::Workspace::has_expanded_subfolders)
                {
                    self.run_tree_tool(crate::layout::TreeTool::CollapseAll);
                }
            }
            SidebarTarget::OpenFolder => self.pick(Pick::OpenFolder),
            SidebarTarget::Recent(i) => self.run_start_action(StartAction::Recent(i)),
            SidebarTarget::MoreFolders => {
                let button = self.panels.sidebar.navigation.more;
                self.open_context_menu(MenuTarget::Project, menu_below(button));
            }
            SidebarTarget::FolderNew(index)
            | SidebarTarget::FolderNewFolder(index)
            | SidebarTarget::FolderContext(index) => {
                let Some(ws) = &mut self.editor.workspace else {
                    return;
                };
                let Some(entry) = ws.rows().get(index) else {
                    return;
                };
                let path = entry.path.clone();
                ws.select(Some(index));
                self.focus = Focus::Tree;
                if target == SidebarTarget::FolderNew(index) {
                    self.start_new_entry(false);
                } else if target == SidebarTarget::FolderNewFolder(index) {
                    self.start_new_entry(true);
                } else {
                    self.open_context_menu(MenuTarget::Tree(Some(path)), self.pointer.mouse);
                }
            }
        }
    }

    pub(crate) fn apply_manual_reorder(&mut self, dir: &Path, names: Vec<String>) {
        self.panels
            .sidebar
            .manual_orders
            .insert(dir.to_path_buf(), names.clone());
        self.panels.sidebar.manual_sort = true;
        self.panels.sidebar.sort_by_modified = false;
        let notebook = self.notebook_sidebar();
        if let Some(ws) = &mut self.editor.workspace {
            ws.set_dir_manual_order(dir.to_path_buf(), names.clone());
            ws.set_manual_sort(notebook);
        }
        self.reorder_library_cards_in_place(dir, &names);
        self.remember_session();
        self.relayout();
        self.request_redraw();
    }

    pub(super) fn note_edit_saved(&mut self, id: DocumentId, edited: bool) {
        if !edited {
            return;
        }
        if let Some(path) = self.editor.document(id).and_then(|doc| doc.path.clone()) {
            self.invalidate_flat_notes();
            if self.note_in_library(&path) {
                self.note_links_changed(false, std::slice::from_ref(&path));
                self.notebook_search_changed(false, std::slice::from_ref(&path));
            }
        }
    }
}
