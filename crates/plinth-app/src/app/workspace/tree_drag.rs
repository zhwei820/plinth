//! 在文件树中拖动文件或目录，移入其他目录（按着 `⌥` 松开时复制）；拖出窗口时交给系统的拖放，
//! 放进其他程序时复制。
//!
//! 从系统文件管理器等来源拖入窗口的文件和目录见 `file_drop.rs`。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use web_time::{Duration, Instant};

use plinth_editor::{EntryKind, Workspace};
use plinth_i18n::t;

use super::*;
use crate::app::animation::spring::{Fade, HOVER_IN, HOVER_OUT, HOVER_SWITCH, Spring};

/// 判定为拖动的鼠标移动距离（逻辑像素，经验值）：按下后移动不足此距离时，松开按单击处理。
const DRAG_THRESHOLD: f32 = 4.0;

/// 拖动时停在收起的目录上多久之后自动展开该目录（对齐 Quiet MD `DWELL = 0.45s`）。
const EXPAND_DELAY: Duration = Duration::from_millis(450);

/// 触发自动滚动的区域高度（逻辑像素）：鼠标距文件树上下边缘不足此距离时开始滚动。
///
/// 鼠标贴着文件树上下边缘时每帧的滚动量（逻辑像素，经验值）。
///
/// 滚动量随鼠标向 边缘区域内侧移动而线性减小，到区域内侧边界时为 0。
const EDGE_SPEED: f32 = 12.0;

/// 文件树同目录排序或跨目录插缝的目标描述。
#[derive(Debug, Clone, PartialEq)]
pub struct TreeReorder {
    /// 目标同级所在的父目录。
    pub parent_dir: PathBuf,
    /// 插入到该同级路径之前；为 `None` 时放在该目录末尾。
    pub before: Option<PathBuf>,
    /// 当前指针命中的树行索引。
    pub row_index: usize,
}

/// 取消或放回原处时浮卡平滑飞回原槽位的状态。
pub(crate) struct TreeDragReturn {
    pub(crate) name: String,
    pub(crate) kind: EntryKind,
    pub(crate) rect: Spring<4>,
    pub(crate) last: Instant,
}

/// 侧栏文件树的物理动效状态：悬停图标切换淡入淡出、兄弟行拖拽让位弹簧、取消飞回。
#[derive(Default)]
pub(crate) struct TreeFx {
    hot: Option<PathBuf>,
    row_hovers: HashMap<PathBuf, (Fade, Instant)>,
    pub(crate) row_springs: HashMap<PathBuf, (Spring<1>, Instant)>,
    pub(crate) returning: Option<TreeDragReturn>,
    moving: bool,
}

impl TreeFx {
    pub(crate) fn row_hover(&self, path: &Path) -> f32 {
        if let Some((fade, _)) = self.row_hovers.get(path) {
            return fade.unit();
        }
        if self.hot.as_deref() == Some(path) {
            1.0
        } else {
            0.0
        }
    }

    pub(crate) fn row_offset(&self, path: &Path) -> f32 {
        self.row_springs.get(path).map_or(0.0, |(s, _)| s.p[0])
    }

    pub(crate) fn moving(&self) -> bool {
        self.moving || self.returning.is_some()
    }
}

/// 文件树中被按住的项。
pub struct TreeDrag {
    /// 被按住的项的路径。
    pub from: PathBuf,
    /// 被按住的项是文件还是目录。
    pub kind: EntryKind,
    /// 被按住的项的显示名。
    pub name: String,
    /// 拖动时一起移动的各项：按在多选的一行上时是选中的各项（去掉上级目录也选中了的），
    /// 否则只有 `from`。
    pub paths: Vec<PathBuf>,
    /// 按下点的窗口坐标（逻辑像素）。
    origin: (f32, f32),
    /// 按下时所在树行初始矩形。
    pub start_row: Option<Rect>,
    pub grab_y: f32,
    pub(crate) card_pos: Spring<2>,
    /// 是否已形成拖动：鼠标移动超过 `DRAG_THRESHOLD` 之后才是拖动，之前松开按单击处理。
    pub active: bool,
    /// 按在固定于顶部的目录上时，该目录的层级（从 0 起）。
    pub(in crate::app) sticky: Option<usize>,
    /// 按下的是双击：松开时在普通标签中打开文件。
    pub(in crate::app) keep: bool,
    /// 此刻松开会放入的目录。
    ///
    /// 放置没有效果时为 `None`：目标在某个被拖项自身或其子目录内、被拖项都已在目标目录中，
    /// 或鼠标在文件树之外。
    pub target: Option<PathBuf>,
    /// 同目录排序或跨目录插缝目标。
    pub reorder: Option<TreeReorder>,
    /// 鼠标停留的收起目录，以及开始停留的时刻。
    resting: Option<(PathBuf, Instant)>,
    last: Option<Instant>,
}

impl TreeDrag {
    /// 创建对 `ws` 第 `index` 行的按住状态，`origin` 为按下点的窗口坐标（逻辑像素）。
    pub(in crate::app) fn new(ws: &Workspace, index: usize, origin: (f32, f32)) -> Self {
        let entry = &ws.rows()[index];
        let from = entry.path.clone();
        // 拖动合并显示的一行时，移动的是选中的那一级目录。
        let segment = ws.segment().filter(|_| ws.selected == Some(index));
        let dragged = segment.unwrap_or(&from);
        let name = plinth_editor::segment_name(dragged).into_owned();
        let paths = if ws.multi_selected() && ws.is_selected(index) {
            ws.selection_roots()
        } else {
            vec![dragged.to_path_buf()]
        };
        TreeDrag {
            from,
            kind: entry.kind,
            name,
            paths,
            origin,
            start_row: None,
            grab_y: 16.0,
            card_pos: Spring::new([origin.0, origin.1 - 16.0]),
            active: false,
            sticky: None,
            keep: false,
            target: None,
            reorder: None,
            resting: None,
            last: None,
        }
    }

    pub(in crate::app) fn arm_row(&mut self, row: Rect, y: f32) {
        self.start_row = Some(row);
        self.grab_y = (y - row.y).clamp(0.0, row.h.max(1.0));
        self.card_pos = Spring::new([row.x + 8.0, row.y + 1.0]);
    }
}

impl App {
    /// 返回正在拖动的文件树项；没有按住，或尚未形成拖动时返回 `None`。
    pub(crate) fn tree_dragging(&self) -> Option<&TreeDrag> {
        self.panels.tree.drag.as_ref().filter(|d| d.active)
    }

    /// 是否按住了文件树中的一个文件、尚未形成拖动：此时松开就会打开该文件。
    pub(crate) fn tree_open_pending(&self) -> bool {
        self.panels
            .tree
            .drag
            .as_ref()
            .is_some_and(|d| !d.active && d.kind == EntryKind::File)
    }

    /// 每帧推进侧栏行悬停渐变、拖拽排序让位弹簧及浮卡回归动画。
    pub(crate) fn track_tree_motion(&mut self) {
        let hot = if self.tree_dragging().is_some() || self.file_hover().is_some() {
            None
        } else {
            let row = match self.pointer.hover {
                Hover::TreeRow(i) | Hover::CloudBadge(i) => Some(i),
                Hover::NotebookNav(
                    crate::app::workspace::notebook::SidebarTarget::FolderNew(i)
                    | crate::app::workspace::notebook::SidebarTarget::FolderNewFolder(i)
                    | crate::app::workspace::notebook::SidebarTarget::FolderContext(i),
                ) => Some(i),
                _ => None,
            };
            row.and_then(|i| self.editor.workspace.as_ref()?.rows().get(i))
                .map(|e| e.path.clone())
        };
        let animate = (cfg!(target_arch = "wasm32") || self.window.handle.is_some())
            && self.animations_on()
            && self.panels.sidebar.visible;
        let now = Instant::now();
        let prev_hot = self.panels.tree.fx.hot.clone();
        self.panels.tree.fx.hot = hot.clone();
        self.panels.tree.fx.moving = false;

        if !animate {
            self.panels.tree.fx.row_hovers.clear();
            self.panels.tree.fx.returning = None;
        } else {
            if let Some(path) = &hot {
                self.panels
                    .tree
                    .fx
                    .row_hovers
                    .entry(path.clone())
                    .or_insert_with(|| (Fade::new(0.0, HOVER_IN.0, HOVER_IN.1), now));
            }
            let switched = hot.is_some() && hot != prev_hot;
            let mut hover_moving = false;
            self.panels.tree.fx.row_hovers.retain(|path, (fade, last)| {
                let is_hot = hot.as_ref() == Some(path);
                fade.to = if is_hot { 1.0 } else { 0.0 };
                if is_hot {
                    fade.set_tuning(HOVER_IN);
                } else if switched {
                    fade.set_tuning(HOVER_SWITCH);
                } else {
                    fade.set_tuning(HOVER_OUT);
                }
                let dt = now
                    .saturating_duration_since(*last)
                    .as_secs_f32()
                    .min(0.032);
                *last = now;
                let m = fade.step(dt);
                hover_moving |= m;
                is_hot || m
            });
            self.panels.tree.fx.moving |= hover_moving;
        }

        // Compute sibling displacement targets while dragging to reorder.
        let mut targets: HashMap<PathBuf, f32> = HashMap::new();
        if let Some(drag) = self.panels.tree.drag.as_ref().filter(|d| d.active)
            && let Some(reorder) = &drag.reorder
            && let Some(ws) = &self.editor.workspace
        {
            let row_h = self.tree_row_height();
            let rows = ws.rows();
            let siblings: Vec<usize> = rows
                .iter()
                .enumerate()
                .filter(|(_, e)| e.path.parent() == Some(reorder.parent_dir.as_path()))
                .map(|(i, _)| i)
                .collect();
            let from_sib = siblings.iter().position(|&i| rows[i].path == drag.from);
            if let Some(from_pos) = from_sib {
                let from_idx = siblings[from_pos];
                let drag_span = (rows[from_idx].end - from_idx) as f32 * row_h;
                let before_pos = reorder
                    .before
                    .as_ref()
                    .and_then(|b| siblings.iter().position(|&i| rows[i].path == *b))
                    .unwrap_or(siblings.len());
                // Convert `before_pos` (index into full `siblings`) to the insertion slot without `from_pos`.
                let to_pos = if before_pos > from_pos {
                    before_pos - 1
                } else {
                    before_pos
                };
                for (pos, &sib_idx) in siblings.iter().enumerate() {
                    let shift = if from_pos < to_pos && pos > from_pos && pos <= to_pos {
                        -drag_span
                    } else if to_pos < from_pos && pos >= to_pos && pos < from_pos {
                        drag_span
                    } else {
                        0.0
                    };
                    if shift != 0.0 {
                        for row_entry in &rows[sib_idx..rows[sib_idx].end] {
                            targets.insert(row_entry.path.clone(), shift);
                        }
                    }
                }
            } else {
                // Cross-directory insertion preview: push siblings from `before` downward.
                let before_pos = reorder
                    .before
                    .as_ref()
                    .and_then(|b| siblings.iter().position(|&i| rows[i].path == *b))
                    .unwrap_or(siblings.len());
                for &sib_idx in siblings.iter().skip(before_pos) {
                    for row_entry in &rows[sib_idx..rows[sib_idx].end] {
                        targets.insert(row_entry.path.clone(), row_h);
                    }
                }
            }
        }

        let row_h = self.tree_row_height();
        let tree_x = self.layout.tree.x;
        let tree_y = self.layout.tree.y;
        let tree_bottom = self.layout.tree.bottom();
        let mouse_y = self.pointer.mouse.1;
        if let Some(drag) = self.panels.tree.drag.as_mut().filter(|d| d.active) {
            let dt = drag.last.replace(now).map_or(1.0 / 120.0, |last| {
                now.saturating_duration_since(last).as_secs_f32().min(0.032)
            });
            let card_x = drag.start_row.map_or(tree_x + 8.0, |r| r.x + 8.0);
            let max_y = (tree_bottom - row_h).max(tree_y);
            let card_y = (mouse_y - drag.grab_y + 1.0).clamp(tree_y, max_y);
            drag.card_pos.target = [card_x, card_y];
            if !animate {
                drag.card_pos.snap();
            } else if drag.card_pos.step(dt) {
                self.panels.tree.fx.moving = true;
            }
        }

        for (path, shift) in &targets {
            self.panels
                .tree
                .fx
                .row_springs
                .entry(path.clone())
                .or_insert_with(|| (Spring::new([0.0]), now))
                .0
                .target = [*shift];
        }
        let mut spring_moving = false;
        self.panels
            .tree
            .fx
            .row_springs
            .retain(|path, (spring, last)| {
                let target = targets.get(path).copied().unwrap_or(0.0);
                spring.target = [target];
                if !animate {
                    spring.snap();
                    return target != 0.0;
                }
                let dt = now
                    .saturating_duration_since(*last)
                    .as_secs_f32()
                    .min(0.032);
                *last = now;
                let m = spring.step(dt);
                spring_moving |= m;
                m || target != 0.0
            });
        self.panels.tree.fx.moving |= spring_moving;

        if let Some(ret) = &mut self.panels.tree.fx.returning {
            let dt = now
                .saturating_duration_since(ret.last)
                .as_secs_f32()
                .min(0.032);
            ret.last = now;
            if !ret.rect.step(dt) {
                self.panels.tree.fx.returning = None;
            }
        }
    }

    /// 处理按住文件树项时的鼠标移动，(`x`, `y`) 为鼠标的窗口坐标（逻辑像素）。
    ///
    /// 移动距离超过 [`DRAG_THRESHOLD`] 后形成拖动，之后随鼠标位置重新计算放置目标或同目录排序槽位；
    /// 拖出窗口时交给系统的拖放（见 [`Self::drag_out`]）。
    pub(in crate::app) fn drag_tree_item(&mut self, x: f32, y: f32) {
        let Some(drag) = &mut self.panels.tree.drag else {
            return;
        };
        if !drag.active {
            let (ox, oy) = drag.origin;
            if (x - ox).hypot(y - oy) < DRAG_THRESHOLD {
                return;
            }
            drag.active = true;
            self.panels.tree.fx.returning = None;
        }

        let paths = drag.paths.clone();
        if !self.layout.window.contains(x, y) && self.drag_out(&paths) {
            return;
        }

        let (target, reorder) = self.tree_drag_aim(&paths, x, y);
        // 只有鼠标所在行是收起的目录、且该目录正是当前放置目标时才计时；停留的目录改变时重新计时。
        let collapsed = self
            .tree_row_at(y)
            .and_then(|i| self.editor.workspace.as_ref()?.rows().get(i))
            .filter(|e| e.kind == EntryKind::Dir && !e.expanded)
            .map(|e| e.path.clone())
            .filter(|path| target.as_ref() == Some(path));

        let Some(drag) = &mut self.panels.tree.drag else {
            return;
        };
        drag.target = target;
        drag.reorder = reorder;
        if collapsed.as_ref() != drag.resting.as_ref().map(|(path, _)| path) {
            drag.resting = collapsed.map(|path| (path, Instant::now()));
        }
        self.request_redraw();
    }

    fn tree_drag_aim(
        &self,
        paths: &[PathBuf],
        x: f32,
        y: f32,
    ) -> (Option<PathBuf>, Option<TreeReorder>) {
        let copy = self.pointer.modifiers.alt_key();
        let ws = match self.editor.workspace.as_ref() {
            Some(ws) => ws,
            None => return (None, None),
        };
        let can_reorder = self.notebook_sidebar()
            && paths.len() == 1
            && !copy
            && ws.extra_folders().is_empty()
            && self.tree_sticky_at(y).is_none();

        if !can_reorder {
            return (self.drop_target(paths, x, y, copy), None);
        }

        if !self.layout.tree.contains(x, y) && !self.in_tree_overflow(x, y) {
            return (None, None);
        }

        let rows = ws.rows();
        let Some(index) = self.tree_row_at(y) else {
            // Blank space below tree rows: move to root or reorder to end of root.
            let dragged = &paths[0];
            let in_root = dragged.parent() == Some(ws.root.as_path());
            let reorder = Some(TreeReorder {
                parent_dir: ws.root.clone(),
                before: None,
                row_index: rows.len(),
            });
            let target = (!in_root).then(|| ws.root.clone());
            return (target, reorder);
        };

        let entry = &rows[index];
        let dragged = &paths[0];
        if !entry.chain().is_empty() {
            return (self.drop_target(paths, x, y, copy), None);
        }

        let row_rect = self.tree_row_geometry(index).0;
        let frac = ((y - row_rect.y) / row_rect.h.max(1.0)).clamp(0.0, 1.0);

        // Middle 50% of a folder drops directly into that folder.
        if entry.kind == EntryKind::Dir
            && (0.25..=0.75).contains(&frac)
            && !entry.path.starts_with(dragged)
        {
            let target = if dragged.parent() == Some(entry.path.as_path()) {
                None
            } else {
                Some(entry.path.clone())
            };
            return (target, None);
        }

        // Cannot drop a folder into itself or inside its own subtree.
        if entry.path.starts_with(dragged) && entry.path != *dragged {
            return (None, None);
        }

        // Determine parent directory and `before` sibling path for insertion.
        let (parent_dir, before) = if entry.kind == EntryKind::Dir && entry.expanded && frac > 0.75
        {
            // Bottom edge of an expanded folder aims at the very start inside that folder.
            let first_child = rows.get(index + 1).and_then(|next| {
                (next.path.parent() == Some(entry.path.as_path())).then(|| next.path.clone())
            });
            (entry.path.clone(), first_child)
        } else {
            let Some(parent_dir) = entry.path.parent().map(Path::to_path_buf) else {
                return (None, None);
            };
            let siblings: Vec<&PathBuf> = rows
                .iter()
                .filter(|e| e.path.parent() == Some(parent_dir.as_path()))
                .map(|e| &e.path)
                .collect();
            let pos = siblings.iter().position(|p| **p == entry.path);
            let before = match pos {
                Some(p) => {
                    let threshold = if entry.kind == EntryKind::Dir {
                        0.25
                    } else {
                        0.5
                    };
                    if frac < threshold {
                        Some(siblings[p].clone())
                    } else {
                        siblings.get(p + 1).map(|p| (*p).clone())
                    }
                }
                None => None,
            };
            (parent_dir, before)
        };

        if parent_dir.starts_with(dragged) {
            return (None, None);
        }

        let target = if dragged.parent() == Some(parent_dir.as_path()) {
            None
        } else {
            Some(parent_dir.clone())
        };
        (
            target,
            Some(TreeReorder {
                parent_dir,
                before,
                row_index: index,
            }),
        )
    }

    /// 处理鼠标松开。
    ///
    /// 未形成拖动时按单击处理：只选中这一行，文件打开，目录展开或收起。
    /// 已形成拖动时优先处理同目录手动排序，或跨目录移入目标目录。
    pub(in crate::app) fn release_tree_item(&mut self) {
        let Some(drag) = self.panels.tree.drag.take() else {
            return;
        };

        if !drag.active {
            if let Some(ws) = &mut self.editor.workspace
                && ws.multi_selected()
            {
                let index = ws.rows().iter().position(|e| e.path == drag.from);
                ws.select(index);
            }
            if let Some(level) = drag.sticky
                && let Some(ws) = &self.editor.workspace
                && let Some(index) = ws.rows().iter().position(|e| e.path == drag.from)
            {
                self.settle_sticky(index, level);
            }
            self.open_tree_entry(&drag.from, drag.keep);
            return;
        }

        if self
            .layout
            .terminal
            .contains(self.pointer.mouse.0, self.pointer.mouse.1)
        {
            // 拖进终端：插入路径，不移动文件。
            if self.terminal_takes_drop(self.pointer.mouse.0, self.pointer.mouse.1) {
                for path in &drag.paths {
                    self.drop_path_on_terminal(path);
                }
            }
        } else if self.pointer.modifiers.alt_key() {
            // 按着 `⌥` 松开：复制。松开前才按下 `⌥` 时放置目标没有按复制计算过，这里重新计算。
            let (x, y) = self.pointer.mouse;
            if let Some(dir) = self.drop_target(&drag.paths, x, y, true) {
                self.copy_entries_into(drag.paths, dir);
            }
        } else if let Some(reorder) = drag.reorder.as_ref().filter(|_| drag.target.is_none()) {
            // Same-directory manual reorder.
            if self.commit_tree_manual_reorder(&drag, reorder) {
                self.refresh_pointer_hover();
                self.request_redraw();
                return;
            }
            self.start_tree_return(&drag);
        } else if let Some(dir) = drag.target {
            self.ask_move(drag.paths, dir);
        } else {
            self.start_tree_return(&drag);
        }
        self.refresh_pointer_hover();
        self.request_redraw();
    }

    fn commit_tree_manual_reorder(&mut self, drag: &TreeDrag, reorder: &TreeReorder) -> bool {
        let Some(ws) = &self.editor.workspace else {
            return false;
        };
        let drag_name = drag
            .from
            .file_name()
            .and_then(|n| n.to_str())
            .map(str::to_owned);
        let Some(drag_name) = drag_name else {
            return false;
        };
        let rows = ws.rows();
        let siblings: Vec<PathBuf> = rows
            .iter()
            .filter(|e| e.path.parent() == Some(reorder.parent_dir.as_path()))
            .map(|e| e.path.clone())
            .collect();
        let current_names: Vec<String> = siblings
            .iter()
            .filter_map(|p| p.file_name().and_then(|n| n.to_str()).map(str::to_owned))
            .collect();
        if !current_names.contains(&drag_name) {
            return false;
        }
        let mut next_names: Vec<String> = current_names
            .iter()
            .filter(|n| **n != drag_name)
            .cloned()
            .collect();
        let insert_idx = reorder
            .before
            .as_ref()
            .and_then(|b| b.file_name().and_then(|n| n.to_str()))
            .and_then(|name| next_names.iter().position(|n| n == name))
            .unwrap_or(next_names.len());
        next_names.insert(insert_idx, drag_name);
        if next_names == current_names {
            return false;
        }

        // Snapshot drawn Y positions before rebuild so springs glide smoothly from old spots.
        let animate =
            (cfg!(target_arch = "wasm32") || self.window.handle.is_some()) && self.animations_on();
        let mut drawn_y: HashMap<PathBuf, f32> = HashMap::new();
        if animate {
            for (i, entry) in rows.iter().enumerate() {
                if entry.path.parent() == Some(reorder.parent_dir.as_path()) {
                    let base_y = self.tree_row_top(i);
                    let off = self.panels.tree.fx.row_offset(&entry.path);
                    drawn_y.insert(entry.path.clone(), base_y + off);
                }
            }
        }
        let card_y = drag.card_pos.p[1] - 1.0;

        self.apply_manual_reorder(&reorder.parent_dir, next_names);

        if animate && let Some(ws) = &self.editor.workspace {
            let now = Instant::now();
            self.panels.tree.fx.row_springs.clear();
            let rows = ws.rows();
            for (i, entry) in rows.iter().enumerate() {
                let is_dragged_subtree =
                    entry.path == drag.from || entry.path.starts_with(&drag.from);
                if is_dragged_subtree {
                    let new_y = self.tree_row_top(i);
                    let dragged_root_y = ws
                        .row_of(&drag.from)
                        .map_or(new_y, |r| self.tree_row_top(r));
                    let from_off = card_y - dragged_root_y;
                    if from_off.abs() > 0.25 {
                        self.panels.tree.fx.row_springs.insert(
                            entry.path.clone(),
                            (Spring::from_to([from_off], [0.0]), now),
                        );
                        self.panels.tree.fx.moving = true;
                    }
                } else if entry.path.parent() == Some(reorder.parent_dir.as_path())
                    && let Some(&old_y) = drawn_y.get(&entry.path)
                {
                    let new_y = self.tree_row_top(i);
                    let from_off = old_y - new_y;
                    if from_off.abs() > 0.25 {
                        for child in &rows[i..entry.end] {
                            self.panels.tree.fx.row_springs.insert(
                                child.path.clone(),
                                (Spring::from_to([from_off], [0.0]), now),
                            );
                        }
                        self.panels.tree.fx.moving = true;
                    }
                }
            }
        }
        true
    }

    fn start_tree_return(&mut self, drag: &TreeDrag) {
        let animate =
            (cfg!(target_arch = "wasm32") || self.window.handle.is_some()) && self.animations_on();
        let Some(origin) = drag.start_row.filter(|_| animate) else {
            self.panels.tree.fx.row_springs.clear();
            return;
        };
        let w = (origin.w - 16.0).max(40.0);
        let h = (origin.h - 2.0).max(20.0);
        let from = [drag.card_pos.p[0], drag.card_pos.p[1], w, h];
        let to = [origin.x + 8.0, origin.y + 1.0, w, h];
        self.panels.tree.fx.returning = Some(TreeDragReturn {
            name: drag.name.clone(),
            kind: drag.kind,
            rect: Spring::from_to(from, to),
            last: Instant::now(),
        });
        self.panels.tree.fx.moving = true;
    }

    /// 把拖出窗口的 `paths` 交给系统的拖放，交出后结束窗口内的拖动；返回是否已交出。
    ///
    /// 系统只提供复制，拖回 Plinth 的窗口时不放下。Linux 上不交出。
    fn drag_out(&mut self, paths: &[PathBuf]) -> bool {
        if !self.start_drag_out(paths) {
            return false;
        }
        self.cancel_tree_drag();
        true
    }

    /// 测试中代替系统的拖放，记录拖出的各项。
    #[cfg(test)]
    fn start_drag_out(&mut self, paths: &[PathBuf]) -> bool {
        self.panels.tree.dragged_out = paths.to_vec();
        true
    }

    /// 把 `paths` 交给系统的拖放，返回系统是否开始拖放。
    #[cfg(not(test))]
    fn start_drag_out(&mut self, paths: &[PathBuf]) -> bool {
        #[cfg(target_os = "macos")]
        let start = crate::macos::drag_files;
        #[cfg(windows)]
        let start = crate::windows::drag_files;
        #[cfg(not(any(target_os = "macos", windows)))]
        let start = |_: &winit::window::Window, _: &[PathBuf]| false;
        self.window.handle.as_ref().is_some_and(|w| start(w, paths))
    }

    /// 取消拖动（按下 Esc 或窗口失去焦点），不移动任何文件。
    pub(in crate::app) fn cancel_tree_drag(&mut self) {
        if let Some(drag) = self.panels.tree.drag.take().filter(|d| d.active) {
            self.start_tree_return(&drag);
            self.refresh_pointer_hover();
            self.request_redraw();
        }
    }

    /// 处理对 `path` 的单击：文件在编辑区打开，焦点保留在文件树，便于用方向键继续浏览；
    /// 目录展开或收起，并在主区浏览。
    ///
    /// 启用预览标签时文件在预览标签中打开（见 [`App::preview_path`]），`keep`（双击）时在普通
    /// 标签中打开。
    fn open_tree_entry(&mut self, path: &Path, keep: bool) {
        let Some(ws) = &self.editor.workspace else {
            return;
        };
        let Some(index) = ws.rows().iter().position(|e| e.path == path) else {
            return;
        };

        if ws.rows()[index].kind == EntryKind::Dir {
            // 按着 `⌥` 单击：递归展开或收起。
            if self.pointer.modifiers.alt_key() {
                self.toggle_dir_recursively(index);
            } else {
                self.activate_tree_folder(index);
            }
        } else {
            if keep || !self.preview_on_click() {
                self.open_path(path);
            } else {
                self.preview_path(path);
            }
            self.focus = Focus::Tree;
        }
    }

    /// 处理拖动中与时间相关的操作，返回下一次需要唤醒的时刻。
    ///
    /// - 鼠标在收起的目录上停留满 [`EXPAND_DELAY`] 后，展开该目录。
    /// - 鼠标靠近文件树上下边缘时，自动滚动文件树。
    ///
    /// 没有形成拖动，或无需再次唤醒时返回 `None`。
    pub(in crate::app) fn tree_drag_tick(&mut self, now: Instant) -> Option<Instant> {
        let resting = self.tree_dragging()?.resting.clone();
        let mut wake = None;

        if let Some((dir, since)) = resting {
            let due = since + EXPAND_DELAY;
            if now < due {
                wake = Some(due);
            } else {
                let index = self
                    .editor
                    .workspace
                    .as_ref()
                    .and_then(|ws| ws.rows().iter().position(|e| e.path == dir));
                if let Some(index) = index {
                    self.set_dir_expanded(index, Some(true));
                }
                if let Some(drag) = &mut self.panels.tree.drag {
                    drag.resting = None;
                }
            }
        }

        let (x, y) = self.pointer.mouse;
        let tree = self.layout.tree;
        let row_height = self.tree_row_height();
        let push = if !tree.contains(x, y) {
            0.0
        } else if y < tree.y + row_height {
            y - (tree.y + row_height)
        } else if y > tree.bottom() - row_height {
            y - (tree.bottom() - row_height)
        } else {
            0.0
        };
        let rows = self.editor.workspace.as_ref().map_or(0, |w| w.rows().len());
        let scroll = (self.panels.tree.scroll + push / row_height * EDGE_SPEED)
            .clamp(0.0, self.tree_max_scroll(rows));
        if scroll != self.panels.tree.scroll {
            self.panels.tree.scroll = scroll;
            // 文件树滚动后，鼠标下方的行改变，需要重新计算放置目标。
            self.drag_tree_item(x, y);
            let next = now + self.frame.frame_interval;
            wake = Some(wake.map_or(next, |w: Instant| w.min(next)));
        }

        wake
    }

    /// 返回在 (`x`, `y`) 处放下时的目标目录；鼠标在文件树之外时返回 `None`。
    ///
    /// - 鼠标在目录行上：该目录。
    /// - 鼠标在文件行上：该文件所在的目录。
    /// - 鼠标在文件树的空白处：根目录。
    pub(super) fn tree_dir_at(&self, x: f32, y: f32) -> Option<PathBuf> {
        let ws = self.editor.workspace.as_ref()?;
        if !self.layout.tree.contains(x, y) && !self.in_tree_overflow(x, y) {
            return None;
        }

        let Some(index) = self.tree_row_at(y) else {
            return Some(ws.root.clone());
        };
        let entry = &ws.rows()[index];
        Some(match entry.kind {
            // 合并显示的一行放进鼠标所在的那一级目录，其余位置放进这一行本身。
            EntryKind::Dir => self
                .tree_segment_at(index, x)
                .unwrap_or_else(|| entry.path.clone()),
            EntryKind::File => entry.path.parent()?.to_path_buf(),
        })
    }

    /// 返回在 (`x`, `y`) 处松开时 `paths` 的目标目录（见 [`Self::tree_dir_at`]）；放置没有效果时
    /// 返回 `None`：鼠标在文件树之外、目标是某一项自身或其子目录，以及移动（`copy` 为 `false`）
    /// 时各项都已在目标目录中（放下后位置不变；复制时在原处复制出副本）。
    fn drop_target(&self, paths: &[PathBuf], x: f32, y: f32, copy: bool) -> Option<PathBuf> {
        let dir = self.tree_dir_at(x, y)?;
        let inside = paths.iter().any(|from| dir.starts_with(from));
        let stays = paths
            .iter()
            .all(|from| from.parent() == Some(dir.as_path()));
        (!inside && (copy || !stays)).then_some(dir)
    }

    /// 在后台把 `paths` 中的各项复制进目录 `dir`，完成后选中各个副本（[`App::copied_into_tree`]）。
    ///
    /// 同名时副本改名（见 [`plinth_editor::copy_entry`]）。目录可能很大，复制时间与内容大小成正比，
    /// 因此不在界面线程上执行（[`App::spawn_copy`]）。某一项复制失败时提示原因，其余各项仍然复制。
    pub(in crate::app) fn copy_entries_into(&mut self, paths: Vec<PathBuf>, dir: PathBuf) {
        let Some(root) = self.folder_root(&dir) else {
            return;
        };
        let copy = move |copying: &plinth_editor::Copying| {
            let (mut copies, mut failures) = (Vec::new(), Vec::new());
            #[cfg(not(target_arch = "wasm32"))]
            let mut copied = Vec::new();
            for from in &paths {
                match plinth_editor::copy_entry(&root, from, &dir, copying) {
                    Ok(copy) => {
                        #[cfg(not(target_arch = "wasm32"))]
                        copied.push((from.clone(), copy.clone()));
                        copies.push(copy);
                    }
                    // 取消之后其余各项不再复制，也不算失败。
                    Err(_) if copying.is_cancelled() => break,
                    Err(e) => failures.push(t!(
                        "workspace-tree-copy-failed",
                        name = plinth_editor::display_name(from),
                        error = e.to_string()
                    )),
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            failures.extend(relink::relink_files(&copied, &Default::default()));
            (copies, failures)
        };
        let done = |(copies, failures), copying| UserEvent::Copied(copies, failures, copying);
        if let Some((copies, failures)) = self.spawn_copy(copy, done) {
            self.copied_into_tree(copies, failures);
        }
    }

    /// 拖进文件树的各项复制完成：刷新文件树并选中各个副本 `copies`，提示复制失败的各项。
    pub(in crate::app) fn copied_into_tree(&mut self, copies: Vec<PathBuf>, failures: Vec<String>) {
        for failure in failures {
            self.notify(NoticeKind::Error, failure);
        }
        if !copies.is_empty()
            && let Some(ws) = &mut self.editor.workspace
        {
            ws.refresh();
            // 展开到各个副本所在的位置，再一起选中（只能选中显示出来的行）。
            for copy in &copies {
                ws.reveal(copy);
            }
            ws.select_paths(&copies);
            self.panels.tree.motion = None;
            self.focus = Focus::Tree;
            if let Some(index) = ws.selected {
                self.scroll_tree_to(index, false);
            }
        }
        self.picker_touched(copies);
        self.relayout();
        self.request_redraw();
    }

    /// 确认后把 `paths` 里的各项移入 `dir`。
    ///
    /// 先弹出提示框，用户确认后才移动。移动没有撤销，确认可以避免误拖。
    /// 配置项 `tree.confirmDragAndDrop` 为 `false`（提示框上勾选过「不再询问」）时不询问，
    /// 直接移动。
    fn ask_move(&mut self, paths: Vec<PathBuf>, dir: PathBuf) {
        if self.config.confirm_drag_and_drop != Some(false) && self.window.handle.is_some() {
            use crate::app::AlertButton;

            let to = plinth_editor::display_name(&dir);
            let message = match paths.as_slice() {
                [from] => t!(
                    "workspace-tree-move-confirm-one",
                    name = plinth_editor::display_name(from),
                    folder = to
                ),
                many => t!(
                    "workspace-tree-move-confirm-many",
                    count = many.len(),
                    folder = to
                ),
            };
            let buttons = vec![
                AlertButton::new(t!("workspace-tree-move")),
                AlertButton::cancel(t!("common-cancel")),
            ];
            let asked = Some((t!("workspace-tree-dont-ask"), false));
            self.show_alert(&message, "", buttons, asked, move |index, never| {
                (index == 0).then(|| UserEvent::Move(paths.clone(), dir.clone(), never))
            });
            return;
        }

        // 不需要询问、没有窗口（测试中）时直接移动。
        self.move_entries(&paths, &dir);
    }

    /// 处理提示框上的「移动」按钮。
    ///
    /// `never_ask` 为 `true`（勾选了「不再询问」）时写入配置，之后拖动不再询问。
    pub(in crate::app) fn confirm_move(&mut self, paths: &[PathBuf], dir: &Path, never_ask: bool) {
        if never_ask {
            self.config.confirm_drag_and_drop = Some(false);
            self.save_config();
        }
        self.move_entries(paths, dir);
    }

    /// 把 `paths` 里的各项移入目录 `dir`，并同步更新文件树和已打开文档的路径；移动后选中移过去
    /// 的各项。
    ///
    /// 文档的内容和修改状态不变。某一项移动失败时提示原因，其余各项仍然移动。
    pub(in crate::app) fn move_entries(&mut self, paths: &[PathBuf], dir: &Path) {
        // 先等待后台保存完成，否则保存会在原位置重新写出文件。
        self.wait_for_saves();
        let Some(root) = self.folder_root(dir) else {
            return;
        };
        // 打开的目录和附加的目录本身不移动。
        let folders: Vec<PathBuf> = (self.editor.workspace.iter())
            .flat_map(|ws| ws.folders().map(Path::to_path_buf))
            .collect();
        let paths: Vec<PathBuf> = (paths.iter().filter(|p| !folders.contains(p)))
            .cloned()
            .collect();
        let into = dir.to_path_buf();
        let results: Vec<std::io::Result<PathBuf>> = (paths.iter())
            .map(|from| plinth_editor::move_at(&root, from, &into))
            .collect();
        self.entries_moved(&paths, results);
    }

    /// 移动完成：更新文件树和已打开文档的路径，选中移过去的各项；`results` 是 `paths` 中各项
    /// 的结果。
    fn entries_moved(&mut self, paths: &[PathBuf], results: Vec<std::io::Result<PathBuf>>) {
        let mut moved = Vec::new();
        #[cfg(not(target_arch = "wasm32"))]
        let mut relink = Vec::new();
        for (from, result) in paths.iter().zip(results) {
            match result {
                Ok(target) => {
                    if target != *from
                        && let Some(ws) = &mut self.editor.workspace
                    {
                        ws.relocated(from, &target);
                    }
                    self.paths_moved(from, &target);
                    // 从别的窗口剪切来的：原窗口打开的文件、文件树也要跟着改。
                    let elsewhere = self
                        .editor
                        .workspace
                        .as_ref()
                        .is_some_and(|ws| ws.folder_of(from).is_none());
                    if elsewhere {
                        let request = crate::plinth::Request::Moved(from.clone(), target.clone());
                        self.link.shared.request(request);
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    if target != *from {
                        relink.push((from.clone(), target.clone()));
                    }
                    moved.push(target);
                }
                Err(e) => {
                    let name = plinth_editor::display_name(from);
                    self.notify(
                        NoticeKind::Error,
                        t!(
                            "workspace-tree-move-failed",
                            name = name,
                            error = e.to_string()
                        ),
                    );
                }
            }
        }

        #[cfg(not(target_arch = "wasm32"))]
        if !relink.is_empty() {
            self.relink_moved_images(relink);
        }
        if !moved.is_empty()
            && let Some(ws) = &mut self.editor.workspace
        {
            ws.select_paths(&moved);
            self.panels.tree.motion = None;
            self.focus = Focus::Tree;
            if let Some(index) = ws.selected {
                self.scroll_tree_to(index, false);
            }
        }

        self.relayout();
        self.request_redraw();
    }
}
