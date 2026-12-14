//! 编辑区的说明页：正在读取或打不开的文件、没有打开文件时的欢迎页。

use plinth_i18n::t;

use super::*;

/// 绘制编辑区不显示文本时的说明页：正中是描边的文档图标、一句原因和可用的操作按钮。
///
/// 第一个按钮是主要操作，可以没有按钮；编辑区高度不足 200 逻辑像素时不绘制图标。
pub(super) fn draw_placeholder(
    app: &mut App,
    frame: &mut Frame<'_>,
    message: String,
    actions: &[(PlaceholderAction, &str)],
) {
    draw_page(app, frame, &message, &message, actions, None);
}

/// 绘制正在读取的说明页：文件名 `name`、读了百分之几，下面是读了 `fraction`（0 到 1）的进度条。
pub(super) fn draw_reading(app: &mut App, frame: &mut Frame<'_>, name: &str, fraction: f32) {
    let percent = (fraction * 100.0) as u32;
    let message = t!("editor-reading-progress", name = name, percent = percent);
    // 按 100% 时的宽度居中，百分数变化时文字不左右移动。
    let widest = t!("editor-reading-progress", name = name, percent = 100);
    draw_page(app, frame, &message, &widest, &[], Some(fraction));
}

/// 说明页的布局：`anchor` 是决定原因居中位置的文字，`bar` 是进度条读了多少。
fn draw_page(
    app: &mut App,
    frame: &mut Frame<'_>,
    message: &str,
    anchor: &str,
    actions: &[(PlaceholderAction, &str)],
    bar: Option<f32>,
) {
    // 图标、原因与按钮的尺寸及间距（逻辑像素）。
    const ICON: (f32, f32) = (30.0, 38.0);
    const MESSAGE_H: f32 = 20.0;
    const BUTTON_H: f32 = 28.0;
    const GAP: f32 = 8.0;
    const BAR: (f32, f32) = (200.0, 4.0);

    let p = &app.palette;
    let editor = app.layout.editor;
    let icon_h = if editor.h >= 200.0 {
        ICON.1 + 18.0
    } else {
        0.0
    };
    let buttons_h = match (actions.is_empty(), bar) {
        (false, _) => 18.0 + BUTTON_H,
        (true, Some(_)) => 18.0 + BAR.1,
        (true, None) => 0.0,
    };
    let total = icon_h + MESSAGE_H + buttons_h;
    let cx = editor.x + editor.w / 2.0;
    let mut y = (editor.y + (editor.h - total) / 2.0).round();

    if icon_h > 0.0 {
        let x = (cx - ICON.0 / 2.0).round();
        icons::document(frame, (x, y), ICON, p.text_dim, editor);
        y += icon_h;
    }

    let max = editor.w - 48.0;
    let message = ellipsize(frame, message, app.fonts.ui, max);
    let anchor = ellipsize(frame, anchor, app.fonts.ui, max);
    let w = frame.measure(FontKind::Ui, app.fonts.ui, &anchor);
    let row = Rect::new(editor.x, y, editor.w, MESSAGE_H);
    ui_text(
        frame,
        app,
        (cx - w / 2.0).round(),
        row,
        &message,
        p.text_muted,
        editor,
    );
    y = row.bottom() + 18.0;

    if let Some(fraction) = bar {
        let w = BAR.0.min(max);
        let track = Rect::new((cx - w / 2.0).round(), y, w.round(), BAR.1);
        let radius = BAR.1 / 2.0;
        frame.rect_clipped(track, p.accent.alpha(p.accent.a * 0.3), radius, editor);
        let filled = Rect::new(
            track.x,
            y,
            (track.w * fraction.clamp(0.0, 1.0)).round(),
            BAR.1,
        );
        if filled.w > 0.0 {
            frame.rect_clipped(filled, p.accent, radius, editor);
        }
    }

    let widths: Vec<f32> = actions
        .iter()
        .map(|(_, label)| frame.measure(FontKind::Ui, app.fonts.ui_small, label) + 24.0)
        .collect();
    let row_w = widths.iter().sum::<f32>() + GAP * widths.len().saturating_sub(1) as f32;
    let mut x = (cx - row_w / 2.0).round();
    let mut hits = Vec::with_capacity(actions.len());

    for (i, (&(action, label), w)) in actions.iter().zip(widths).enumerate() {
        let rect = Rect::new(x, y, w.round(), BUTTON_H);
        let (background, color) = if i == 0 {
            (p.accent_fill, p.text_on_accent)
        } else {
            (p.selected_inactive, p.text)
        };
        frame.rect_clipped(rect, background, RADIUS_ROW, editor);

        if app.pointer.hover == Hover::Placeholder(action) {
            frame.rect_clipped(rect, p.hover, RADIUS_ROW, editor);
        }

        ui_text_small(frame, app, rect.x + 12.0, rect, label, color, editor);
        hits.push((rect, action));
        x = rect.right() + GAP;
    }

    app.hits.placeholder = hits;
}

/// 绘制打开了目录但没有标签时的欢迎页：几条常用操作，前面是图标，快捷键放在圆角键帽里。
pub(super) fn draw_welcome(app: &App, frame: &mut Frame<'_>) {
    #[derive(Clone, Copy)]
    enum Icon {
        Open,
        OpenFile,
        New,
        Find,
        Quick,
        Sidebar,
        Settings,
    }

    // 只有 macOS 的选择器能同时选文件和目录，其他平台上打开文件和打开目录是两项。
    let mut items = if cfg!(target_os = "macos") {
        vec![(Icon::Open, t!("editor-welcome-open"), Action::OpenFile)]
    } else {
        vec![
            (
                Icon::OpenFile,
                t!("editor-welcome-open-file"),
                Action::OpenFile,
            ),
            (
                Icon::Open,
                t!("editor-welcome-open-folder"),
                Action::OpenFolder,
            ),
        ]
    };
    items.extend([
        (Icon::New, t!("editor-welcome-new-file"), Action::NewFile),
        (
            Icon::Quick,
            t!("editor-welcome-go-to-file"),
            Action::QuickOpen,
        ),
        (
            Icon::Find,
            t!("editor-welcome-find-in-files"),
            Action::FindInFiles,
        ),
        (
            Icon::Sidebar,
            t!("editor-welcome-toggle-sidebar"),
            Action::ToggleSidebar,
        ),
        (
            Icon::Settings,
            t!("editor-welcome-settings"),
            Action::Settings,
        ),
    ]);
    // 一行的高度与整列的宽度（逻辑像素）。
    const ROW: f32 = 36.0;
    const WIDTH: f32 = 280.0;

    let p = &app.palette;
    let editor = app.layout.editor;
    let left = (editor.x + (editor.w - WIDTH) / 2.0).round();
    let top = (editor.y + (editor.h - items.len() as f32 * ROW) / 2.0).round();

    for (i, (icon, action, key)) in items.into_iter().enumerate() {
        let row = Rect::new(left, top + i as f32 * ROW, WIDTH, ROW);
        let (cx, cy) = (row.x + 10.0, icon_center_y(app, row, app.fonts.ui));
        let color = p.text_muted;

        match icon {
            Icon::Open => icons::folder(frame, (cx - 7.5, cy - 6.0), true, color, editor),
            Icon::OpenFile => icons::files(frame, (cx, cy), 1.0, color, editor),
            Icon::New => icons::new_file(frame, (cx - 6.0, cy - 7.5), color, editor),
            Icon::Find => icons::search(frame, (cx, cy), 1.0, color, editor),
            Icon::Quick => icons::files(frame, (cx, cy), 1.0, color, editor),
            Icon::Sidebar => icons::sidebar(frame, (cx, cy), true, color, editor),
            Icon::Settings => icons::gear(frame, (cx, cy), color, editor),
        }

        ui_text(frame, app, row.x + 32.0, row, action, p.text_muted, editor);
        if let Some(key) = keymap::shortcut(key) {
            draw_keycap(app, frame, row, &key, editor);
        }
    }
}

/// 绘制空标签页（`Reading::NewTab`）：居中的圆角胶囊快捷入口（新建笔记、打开文件、快速打开、浏览主页、知乎）。
pub(super) fn draw_new_tab(app: &mut App, frame: &mut Frame<'_>) {
    #[derive(Clone, Copy)]
    enum Icon {
        New,
        Open,
        Quick,
        Library,
        Zhihu,
    }

    let mut items = vec![
        (
            PlaceholderAction::NewNote,
            Icon::New,
            t!("editor-new-tab-new-note"),
            Some(Action::NewFile),
        ),
        (
            PlaceholderAction::OpenFile,
            Icon::Open,
            t!("editor-new-tab-open-file"),
            Some(Action::OpenFile),
        ),
        (
            PlaceholderAction::QuickOpen,
            Icon::Quick,
            t!("editor-new-tab-quick-open"),
            Some(Action::QuickOpen),
        ),
    ];
    if app.library_root().is_some() {
        items.push((
            PlaceholderAction::BrowseLibrary,
            Icon::Library,
            t!("editor-new-tab-library"),
            None,
        ));
    }
    if !cfg!(target_arch = "wasm32") && Action::Zhihu.available_in_build() {
        items.push((
            PlaceholderAction::Zhihu,
            Icon::Zhihu,
            t!("editor-new-tab-zhihu"),
            Some(Action::Zhihu),
        ));
    }

    const PILL_MAX_W: f32 = 228.0;
    const PILL_H: f32 = 38.0;
    const GAP: f32 = 10.0;

    let p = &app.palette;
    let editor = app.layout.editor;
    let width = PILL_MAX_W.min((editor.w - 40.0).max(120.0));
    let radius = PILL_H * 0.5;
    let total_h = items.len() as f32 * PILL_H + items.len().saturating_sub(1) as f32 * GAP;
    let left = (editor.x + (editor.w - width) * 0.5).round();
    let mut y = (editor.y + (editor.h - total_h) * 0.5).round();
    let outline_color = p.chrome_border();
    let mut hits = Vec::with_capacity(items.len());

    for (action, icon, label, shortcut_action) in items {
        let rect = Rect::new(left, y, width, PILL_H);
        let hovered = app.pointer.hover == Hover::Placeholder(action);
        let fill = if hovered { p.hover } else { p.editor_bg };
        frame.rect_clipped(rect, fill, radius, editor);
        let outline = icons::rounded_outline(rect.x, rect.y, rect.w, rect.h, radius);
        frame.stroke(&outline, 1.0, outline_color, editor);

        let (ix, iy) = (rect.x + 22.0, icon_center_y(app, rect, app.fonts.ui));
        let fg = if hovered { p.text } else { p.text_muted };
        match icon {
            Icon::New => icons::new_file(frame, (ix - 6.0, iy - 7.5), fg, editor),
            Icon::Open => icons::folder(frame, (ix - 7.5, iy - 6.0), true, fg, editor),
            Icon::Quick => icons::search(frame, (ix, iy), 1.0, fg, editor),
            Icon::Library => {
                super::super::workspace::library::home_icon(frame, (ix, iy), fg, editor)
            }
            Icon::Zhihu => icons::globe(frame, (ix, iy), 1.0, fg, editor),
        }

        ui_text(frame, app, rect.x + 40.0, rect, label, fg, editor);
        if let Some(key_action) = shortcut_action
            && let Some(key) = keymap::shortcut(key_action)
        {
            draw_keycap(app, frame, rect.inset(8.0, 0.0), &key, editor);
        }
        hits.push((rect.intersect(editor), action));
        y += PILL_H + GAP;
    }

    app.hits.placeholder = hits;
}

/// 在 `row` 的右端垂直居中绘制快捷键的圆角键帽。
pub(in crate::view) fn draw_keycap(
    app: &App,
    frame: &mut Frame<'_>,
    row: Rect,
    key: &str,
    clip: Rect,
) {
    let p = &app.palette;
    let key_w = frame.measure(FontKind::Ui, app.fonts.ui_small, key);
    let h = 20.0;
    let chip = Rect::new(
        row.right() - key_w - 14.0,
        (row.y + (row.h - h) / 2.0).round(),
        key_w + 14.0,
        h,
    );
    frame.rect_clipped(chip, p.selected_inactive, RADIUS_ROW, clip);
    let size = app.fonts.ui_small;
    caps_label(
        frame,
        app,
        size,
        (chip.x + 7.0, chip),
        key,
        p.text_muted,
        clip,
    );
}
