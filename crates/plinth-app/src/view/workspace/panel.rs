//! 侧栏顶部的「文件」「搜索」视图切换按钮，以及全局搜索面板的绘制。

use std::f32::consts::FRAC_PI_2;

use plinth_i18n::t;
use plinth_render::{Faux, Frame, Rect};

use super::*;
use crate::app::{
    CARD_PAD_BOTTOM, CARD_PAD_TOP, FILE_HEADER_H, FILE_PATH_H, Focus, OutlineTarget, ResultRow,
};
use crate::layout::{
    PANEL_CHEVRON, PANEL_LEFT, PANEL_TEXT, PanelButton, PanelParts, PanelTool, RowAction,
    SearchButton, SidebarView, row_actions,
};

mod overflow;

use overflow::{actions_lag, draw_text, file_text, moved_back, sync_name, text_width};
pub(in crate::view) use overflow::{
    draw_result_overflow, draw_result_overflow_closing, result_overflow,
};

/// 视图切换里的图标比原大小略小（约占 13 逻辑像素，放在 22 逻辑像素的一段里四周留出 4.5）。
const VIEW_ICON: f32 = 0.93;

/// 结果行上悬停按钮左侧渐隐区域的宽度（逻辑像素，经验值）。
///
/// 其下的文本在该区域内逐渐淡出，而不是被直接截断。
const COVER_FADE: f32 = 20.0;

/// 绘制顶栏里侧栏开关右边的视图切换（文件、搜索、提交）。
///
/// 各段放在一条浅灰的底槽里，当前视图那一段凸起来：浅色配色里是白底、一圈细边，深色配色里比
/// 底槽亮一档；图标都是线条风格、同一个颜色，选中靠凸起的底分辨。悬停的那一段铺浅色，提示写
/// 名字和快捷键。有未提交的改动时「提交」那一段右上角是一个强调色的小圆点。
/// 侧栏收起、动画途中超出侧栏的部分不绘制。
pub(super) fn draw_view_tabs(app: &App, frame: &mut Frame<'_>) {
    let p = &app.palette;
    let clip = app.layout.sidebar;
    let tabs = app.sidebar_tabs();
    let (Some(first), Some(last)) = (tabs.first(), tabs.last()) else {
        return;
    };
    let track = Rect::new(
        first.0.x - 2.0,
        first.0.y - 2.0,
        last.0.right() - first.0.x + 4.0,
        first.0.h + 4.0,
    );
    frame.rect_clipped(track, p.hover, RADIUS_TAB, clip);
    let track_bg = over(p.sidebar_bg, p.hover);
    let (raised, edge) = segment_colors(p, track_bg);

    // 凸起的那一段：切换视图时从上一个视图的位置滑过来（`Sidebar::view_slide`），先绘制，图标压在上面。
    let at = |view: SidebarView| tabs.iter().find(|t| t.1 == view).map(|t| t.0);
    if let Some(to) = at(app.panels.sidebar.view) {
        let slot = match app
            .panels
            .sidebar
            .view_slide
            .and_then(|(from, clock)| Some((at(from)?, clock)))
        {
            Some((from, clock)) => Rect::new(clock.between(from.x, to.x), to.y, to.w, to.h),
            None => to,
        };
        frame.rect_clipped(slot, edge, RADIUS_ROW, clip);
        frame.rect_clipped(slot.inset(0.5, 0.5), raised, RADIUS_ROW - 0.5, clip);
    }

    for &(rect, view) in &tabs {
        let on = app.panels.sidebar.view == view;
        let hovered = app.pointer.hover == Hover::ViewTab(view);
        if !on && hovered {
            frame.rect_clipped(rect, p.hover, RADIUS_ROW, clip);
        }
        // 选中的一段靠凸起的底分辨，图标与其他段一样用淡一档的字色；悬停时才加深。若选中段
        // 用正文色，选中的图标会明显重于相邻的几段。
        let color = if hovered { p.text } else { p.text_muted };
        // 模块的视图出现、消失途中（`App::view_tab_share`）这一段按比例变窄，图标跟着淡入淡出、
        // 从小到大，只绘制在这一段里，不压到旁边。
        let share = app.view_tab_share(view);
        let (color, scale, clip) = if share < 1.0 {
            let opacity = app.view_tab_opacity(view);
            let color = color.alpha(color.a * opacity);
            (color, VIEW_ICON * (0.6 + 0.4 * share), rect.intersect(clip))
        } else {
            (color, VIEW_ICON, clip)
        };
        match view {
            SidebarView::Files => icons::files(frame, center(rect), scale, color, clip),
            SidebarView::Outline => icons::list_view(frame, center(rect), color, clip),
            SidebarView::Search => icons::search(frame, center(rect), scale, color, clip),
        }
    }
}

/// 绘制全局搜索面板，返回有焦点的输入框的光标矩形（供输入法候选框定位）。
pub(super) fn draw_panel(app: &mut App, frame: &mut Frame<'_>) -> Option<Rect> {
    let cards = app.notebook_sidebar();
    if app.panels.global.notebook_cards != cards {
        app.panels.global.notebook_cards = cards;
        app.panels.global.rebuild_rows();
    }
    app.panels.global.sync_rows();
    // 查找、替换输入框随内容长高：先按框的宽度折好行（宽度和高度无关），框的高度按行数定，
    // 绘制时继续使用折好的行。
    let wraps = {
        let parts = app.panel_parts();
        let width = PanelParts::text_area(parts.query, parts.case_toggle.x).w;
        let (query_focused, replace_focused) = (
            app.focus == Focus::GlobalQuery,
            app.focus == Focus::GlobalReplace,
        );
        let mut query = std::mem::take(&mut app.panels.global.query);
        let mut replace = std::mem::take(&mut app.panels.global.replace);
        let wraps = (
            wrap_area_field(app, frame, width, &mut query, query_focused),
            wrap_area_field(app, frame, width, &mut replace, replace_focused),
        );
        app.panels.global.query = query;
        app.panels.global.replace = replace;
        wraps
    };
    app.set_search_field_lines((wraps.0.lines(), wraps.1.lines()));
    let parts = app.panel_parts();
    draw_panel_header(app, frame, &parts);

    // 绘制输入框时需要更新其中记录的几何信息：先将输入框从 `app` 中取出，绘制后放回。
    let mut fields = [
        std::mem::take(&mut app.panels.global.query),
        std::mem::take(&mut app.panels.global.replace),
        std::mem::take(&mut app.panels.global.include),
        std::mem::take(&mut app.panels.global.exclude),
    ];
    let caret = draw_panel_inputs(app, frame, &parts, &mut fields, wraps);
    let [query, replace, include, exclude] = fields;
    app.panels.global.query = query;
    app.panels.global.replace = replace;
    app.panels.global.include = include;
    app.panels.global.exclude = exclude;

    if parts.scope_label.h > 0.0 {
        let r = parts.scope_label;
        ui_text_small(
            frame,
            app,
            r.x,
            r,
            t!("workspace-search-scope"),
            app.palette.text_dim,
            r,
        );
    }
    for (file_names, r) in [true, false].into_iter().zip(parts.scope) {
        if r.w <= 0.0 {
            continue;
        }
        let selected = app.panels.global.file_names == file_names;
        let hot = app.pointer.hover == Hover::Panel(PanelButton::Scope { file_names });
        let label = if file_names {
            t!("workspace-search-scope-name")
        } else {
            t!("workspace-search-scope-content")
        };
        let x = center(r).0 - frame.measure(FontKind::Ui, app.fonts.ui_small, label) / 2.0;
        draw_button(frame, &app.palette, r, app.layout.sidebar, hot, selected);
        let color = if selected || hot {
            app.palette.text
        } else {
            app.palette.text_muted
        };
        ui_text_small(frame, app, x, r, label, color, r);
    }
    if parts.scope[0].w > 0.0 && parts.scope[1].w > 0.0 {
        let gap = Rect::new(
            parts.scope[0].right(),
            parts.scope[0].y,
            (parts.scope[1].x - parts.scope[0].right()).max(0.0),
            parts.scope[0].h,
        );
        let slash_w = frame.measure(FontKind::Ui, app.fonts.ui_small, "/");
        ui_text_small(
            frame,
            app,
            center(gap).0 - slash_w / 2.0,
            gap,
            "/",
            app.palette.text_dim,
            app.layout.sidebar,
        );
    }
    draw_summary(app, frame, &parts);
    draw_results(app, frame, &parts);

    caret
}

/// 绘制面板第一行右端的三个按钮（左边是共用的项目和分支）。
fn draw_panel_header(app: &App, frame: &mut Frame<'_>, parts: &PanelParts) {
    let p = &app.palette;
    let header = parts.header;

    let has_results = !app.panels.global.engine.results.is_empty();

    for (rect, tool) in parts.tools {
        if rect.w <= 0.0 {
            continue;
        }
        // 没有结果时「清除」「全部折叠」置灰。
        let enabled = tool == PanelTool::Refresh || has_results;
        let hovered = enabled && app.pointer.hover == Hover::Panel(PanelButton::Tool(tool));
        draw_button(frame, p, rect, header, hovered, false);

        let color = match (enabled, hovered) {
            (false, _) => p.text_dim,
            (true, true) => p.text,
            (true, false) => p.text_muted,
        };
        let c = center(rect);

        match tool {
            PanelTool::Refresh => icons::refresh(frame, c, color, header),
            PanelTool::Clear => icons::clear_results(frame, c, color, header),
            PanelTool::CollapseAll if app.panels.global.all_collapsed() => {
                icons::expand_all(frame, c, color, header);
            }
            PanelTool::CollapseAll => icons::collapse_all(frame, c, color, header),
        }
    }
}

/// 侧栏里的输入框，见 [`field_box`]。
fn draw_field_box(app: &App, frame: &mut Frame<'_>, rect: Rect, focused: bool, error: bool) {
    field_box(app, frame, rect, app.palette.editor_bg, focused, error);
}

/// 绘制查找、替换、包含、排除四个输入框及其旁边的按钮，返回有焦点的输入框的光标矩形。
fn draw_panel_inputs(
    app: &App,
    frame: &mut Frame<'_>,
    parts: &PanelParts,
    [query, replace, include, exclude]: &mut [TextField; 4],
    (query_wrap, replace_wrap): (AreaWrap, AreaWrap),
) -> Option<Rect> {
    let p = &app.palette;
    let g = &app.panels.global;
    let panel = app.panel_rect();
    let hovered = |button| app.pointer.hover == Hover::Panel(button);
    let error = g.engine.error().is_some() && g.due.is_none();

    let focused = app.focus == Focus::GlobalQuery;
    draw_field_box(app, frame, parts.query, focused, error);

    // 输入框左端是展开替换的箭头。
    draw_button(
        frame,
        p,
        parts.expand,
        panel,
        hovered(PanelButton::Expand),
        false,
    );
    // Search occupies the first row. The leading icon exposes replace on hover.
    if app.notebook_sidebar() && !g.replace_open && !hovered(PanelButton::Expand) {
        icons::magnifier(
            frame,
            (
                parts.query.x + 13.0,
                parts.query.y + crate::layout::PANEL_FIELD / 2.0,
            ),
            p.text_muted,
            parts.query,
        );
    } else {
        let turned = g.replace_share() * FRAC_PI_2;
        icons::chevron_turned(
            frame,
            center(parts.expand),
            6.5,
            turned,
            p.text_muted,
            parts.expand,
        );
    }

    // 过渡途中文字按过渡结束后的高度排版，只绘制在当前的框内。
    let (query_h, replace_h) = g.settled_field_heights();
    let lines = |field: Rect, right: f32, height: f32| {
        let area = PanelParts::text_area(field, right);
        // 文字行在第一行的高度上居中。
        let pad = (crate::layout::PANEL_FIELD - AREA_LINE) / 2.0;
        Rect::new(area.x, field.y + pad, area.w, height - 2.0 * pad)
    };
    let area = lines(parts.query, parts.case_toggle.x, query_h);
    let mut caret = frame.within(parts.query, |frame| {
        draw_area_field(
            app,
            frame,
            area,
            query,
            query_wrap,
            t!("workspace-search-placeholder"),
            focused,
        )
    });

    let toggles = [
        (
            parts.case_toggle,
            g.case_sensitive,
            hovered(PanelButton::Case),
        ),
        (parts.word_toggle, g.whole_word, hovered(PanelButton::Word)),
        (parts.regex_toggle, g.regex, hovered(PanelButton::Regex)),
    ];
    fields::draw_search_options(app, frame, toggles, panel);

    // 输入框最右端是「过滤」：展开了包含、排除，或者包含、排除不为空时用强调色。
    let button = parts.details;
    if button.w > 0.0 {
        let active = g.details_open
            || g.include_ignored
            || !g.include.text().is_empty()
            || !g.exclude.text().is_empty();
        draw_button(
            frame,
            p,
            button,
            panel,
            hovered(PanelButton::Details),
            g.details_open,
        );
        let color = if active { p.accent } else { p.text_muted };
        icons::filter(frame, center(button), color, panel);
    }

    // 展开、收起途中只绘制露出的部分（`replace_band`），并按展开比例淡入淡出。
    if parts.replace.h > 0.0 {
        let c = frame.within(reveal(parts.replace_band), |frame| {
            frame.with_opacity(g.replace_share(), |frame| {
                let focused = app.focus == Focus::GlobalReplace;
                draw_field_box(app, frame, parts.replace, focused, false);
                let area = lines(parts.replace, parts.replace_all.x, replace_h);
                let c = frame.within(parts.replace, |frame| {
                    draw_area_field(
                        app,
                        frame,
                        area,
                        replace,
                        replace_wrap,
                        t!("workspace-search-replace-placeholder"),
                        focused,
                    )
                });

                // 全部替换：图标按钮，与上一行的正则开关在水平方向上对齐；没有结果时置灰。
                let button = parts.replace_all;
                let enabled = g.engine.total() > 0;

                draw_button(
                    frame,
                    p,
                    button,
                    panel,
                    enabled && hovered(PanelButton::ReplaceAll),
                    false,
                );

                let color = if enabled { p.text_muted } else { p.text_dim };
                icons::replace_all(frame, center(button), color, panel);
                c
            })
        });
        caret = caret.or(c);
    }

    // 包含、排除：输入框内左侧是淡色的标签，其后才是输入区，标签不另占一行。
    if parts.include.h > 0.0 {
        let fields = [
            (
                parts.include,
                include,
                Focus::GlobalInclude,
                t!("workspace-search-include"),
                t!("workspace-search-include-example"),
            ),
            (
                parts.exclude,
                exclude,
                Focus::GlobalExclude,
                t!("workspace-search-exclude"),
                t!("workspace-search-exclude-example"),
            ),
        ];
        let glob_error = error && g.engine.is_filter_error();

        let c = frame.within(reveal(parts.details_band), |frame| {
            frame.with_opacity(g.details_share(), |frame| {
                let mut caret = None;
                for (rect, field, focus, title, placeholder) in fields {
                    let focused = app.focus == focus;
                    let error = glob_error && !field.text().is_empty();
                    draw_field_box(app, frame, rect, focused, error);
                    let title_x = rect.x - 8.0 + PANEL_LEFT;
                    let end = ui_text_small(frame, app, title_x, rect, title, p.text_muted, rect);
                    // 「排除」的右端让给「也搜索被忽略的文件」开关。
                    let right = if focus == Focus::GlobalExclude {
                        parts.ignored_toggle.x - 2.0
                    } else {
                        rect.right() - 6.0
                    };
                    let area = Rect::new(end + 8.0, rect.y, (right - end - 8.0).max(0.0), rect.h);
                    let c = draw_bar_field(app, frame, area, field, placeholder, focused);
                    caret = caret.or(c);
                }
                let button = parts.ignored_toggle;
                let on = g.include_ignored;
                draw_button(frame, p, button, panel, hovered(PanelButton::Ignored), on);
                let color = if on { p.accent } else { p.text_muted };
                icons::ignored_files(frame, center(button), color, panel);
                caret
            })
        });
        caret = caret.or(c);
    }

    caret
}

/// 返回展开、收起途中输入框可绘制的范围：露出的部分 `band`，下沿多留 1 像素。
///
/// 焦点和出错的外圈由 `field_box` 绘制在输入框外 1 像素处；不留出这 1 像素时，
/// 完全展开后最下面一个输入框外圈的底边会被裁掉。
fn reveal(band: Rect) -> Rect {
    Rect::new(band.x, band.y, band.w, band.h + 1.0)
}

/// 绘制结果统计行：显示「3 个文件中有 12 个结果」等统计，或搜索中、没有结果、出错的状态。
///
/// 没有内容时这一行不占空间（`parts.summary` 高度为 0），不绘制。
fn draw_summary(app: &App, frame: &mut Frame<'_>, parts: &PanelParts) {
    if parts.summary.h <= 0.0 {
        return;
    }
    let p = &app.palette;
    let g = &app.panels.global;
    let engine = &g.engine;
    let row = parts.summary;
    let files = engine.results.len();
    let total = engine.total();
    let searching = engine.is_running() || g.due.is_some();

    let (text, color) = if let Some(error) = engine.error().filter(|_| g.due.is_none()) {
        (error.to_owned(), p.error)
    } else if g.query.text().is_empty() {
        (String::new(), p.text_dim)
    } else if searching && files == 0 {
        (t!("workspace-search-searching").to_owned(), p.text_dim)
    } else {
        // 截断了，或有行因正则回溯过多而放弃查找：计数是下限。
        let more = if engine.is_truncated() || engine.gave_up() {
            "+"
        } else {
            ""
        };
        let text = if g.file_names || (files > 0 && total == 0) {
            t!("workspace-search-name-results", files = files, more = more)
        } else if searching {
            t!(
                "workspace-search-summary-searching",
                files = files,
                total = total,
                more = more
            )
        } else {
            t!(
                "workspace-search-summary",
                files = files,
                total = total,
                more = more
            )
        };
        (text, p.text_muted)
    };

    // 文本与输入框里的文字对齐（笔记侧栏下隐藏工具按钮，占满整行以免截断）。
    let (x, right) = if app.notebook_sidebar() {
        (row.x + 12.0, parts.query.right())
    } else {
        (row.x + PANEL_LEFT, parts.query.right())
    };
    let max = (right - x).max(0.0);
    let text = ellipsize(frame, &text, app.fonts.ui_small, max);
    ui_text_small(frame, app, x, row, &text, color, row);
}

/// 绘制结果列表：每个文件一行（箭头、图标、文件名、所在目录、匹配数），其下每处匹配一行。
fn draw_results(app: &mut App, frame: &mut Frame<'_>, parts: &PanelParts) {
    let area = parts.results;
    if app.notebook_sidebar() && app.panels.global.query.text().is_empty() {
        let row = Rect::new(area.x + 12.0, area.y + 24.0, (area.w - 24.0).max(0.0), 24.0);
        let hint = if app.panels.global.file_names {
            t!("workspace-search-start-name")
        } else {
            t!("workspace-search-start-content")
        };
        let hint = ellipsize(frame, hint, app.fonts.ui_small, row.w);
        let x = center(row).0 - frame.measure(FontKind::Ui, app.fonts.ui_small, &hint) / 2.0;
        ui_text_small(
            frame,
            app,
            x,
            row,
            &hint,
            app.palette.text_dim,
            row.intersect(area),
        );
        return;
    }
    if app.no_search_results() {
        draw_empty_state(
            app,
            frame,
            (area, sidebar_span(app)),
            t!("workspace-search-no-results"),
            Some(if app.panels.global.include_ignored {
                t!("workspace-search-no-results-hint")
            } else {
                t!("workspace-search-no-results-hint-ignored")
            }),
        );
        return;
    }
    let animate = app.animate_tree_labels();
    app.panels.global.names.begin_frame(animate);
    let scroll = drawn_scroll(app.panels.global.scroll);
    let rows = app.panels.global.rows().len();
    let replace_open = app.panels.global.replace_open;
    // 行号一栏按结果里最大的行号定宽（各文件的匹配按行号排序，最后一处就是最大的），滚动、
    // 悬停时都不变。
    let last_line = app
        .panels
        .global
        .engine
        .results
        .iter()
        .filter_map(|f| f.matches.last())
        .map(|m| m.line + 1)
        .max()
        .unwrap_or(1);
    let digit = frame.measure(FontKind::Ui, app.fonts.ui_small, "0");
    let cx = ResultContext {
        area,
        selected: app
            .panels
            .global
            .selected_row()
            .map(|i| app.panels.global.rows()[i]),
        focused: app.focus == Focus::Results,
        replace_open,
        replacement: replace_open && app.panels.global.preview().is_some(),
        digit,
        numbers: digit * last_line.to_string().len() as f32,
    };

    // 文件正在折叠或展开时按动画中的结果行绘制：匹配行位置不变，只显示已露出的部分，
    // 其下方的行随之上下移动。动画时长很短，期间不显示悬停。
    let shared = &*app;
    if let Some(motion) = &shared.panels.global.motion {
        let (block, hidden) = (motion.block(), motion.hidden());
        for (v, &kind) in motion.rows.iter().enumerate() {
            let (row, clip) = crate::layout::tree_row_slot(area, scroll, v, Some(block), hidden);
            let clip = clip.intersect(area);
            if clip.h <= 0.0 || row.bottom() < area.y || row.y > area.bottom() {
                continue;
            }
            frame.within(clip, |frame| {
                draw_result_row(shared, frame, &cx, None, kind, row)
            });
        }
    } else if shared.notebook_sidebar() {
        let p = &shared.palette;
        let selected_file = cx.selected.map(ResultRow::file);
        let hovered_file = match shared.pointer.hover {
            Hover::Result(i) | Hover::RowAction(i, _) => shared
                .panels
                .global
                .rows()
                .get(i)
                .copied()
                .map(ResultRow::file),
            _ => None,
        };
        let active_path = shared
            .editor
            .active()
            .filter(|_| !shared.library_shown())
            .and_then(|d| d.path.as_deref());

        // Pass 1：按文件分组绘制整张圆角卡片底色（选中/当前文档亮底，悬停淡底）。
        let mut i = 0;
        while i < rows {
            let f = shared.panels.global.rows()[i].file();
            let start = i;
            while i < rows && shared.panels.global.rows()[i].file() == f {
                i += 1;
            }
            let end = i - 1;
            let top_rect = shared.result_row_rect(start);
            let bot_rect = shared.result_row_rect(end);
            if bot_rect.bottom() + CARD_PAD_BOTTOM < area.y
                || top_rect.y - CARD_PAD_TOP > area.bottom()
            {
                continue;
            }
            let card = Rect::new(
                area.x + 8.0,
                top_rect.y - CARD_PAD_TOP,
                (area.w - 16.0).max(0.0),
                (bot_rect.bottom() + CARD_PAD_BOTTOM) - (top_rect.y - CARD_PAD_TOP),
            );
            let active_doc = active_path
                .is_some_and(|path| path == shared.panels.global.engine.results[f].path.as_path());
            if selected_file == Some(f) || active_doc {
                frame.rect_clipped(card, p.hover, RADIUS_CARD, area);
            } else if hovered_file == Some(f) {
                frame.rect_clipped(card, p.hover.alpha(p.hover.a * 0.55), RADIUS_CARD, area);
            }
        }

        // Pass 2：绘制各文件头、匹配行与底部「显示其余 N 个匹配项」。
        for index in 0..rows {
            let row = shared.result_row_rect(index);
            if row.bottom() < area.y {
                continue;
            }
            if row.y > area.bottom() {
                break;
            }
            let kind = shared.panels.global.rows()[index];
            draw_result_row(shared, frame, &cx, Some(index), kind, row);
        }
    } else {
        let first = (scroll / TREE_ROW).floor().max(0.0) as usize;
        let visible = (area.h / TREE_ROW).ceil() as usize + 1;
        for index in first..(first + visible).min(rows) {
            let row = shared.result_row_rect(index);
            let kind = shared.panels.global.rows()[index];
            draw_result_row(shared, frame, &cx, Some(index), kind, row);
        }
    }

    app.panels.global.names.end_frame();

    let content = app.panels.global.content_height;
    draw_scrollbar(app, frame, ScrollArea::Panel, 0, area, scroll, content);
}

/// 结果列表中各行共用的绘制参数。
struct ResultContext {
    /// 结果列表区域，各行均裁剪在该区域内。
    area: Rect,
    /// 选中的结果行。
    selected: Option<ResultRow>,
    /// 焦点是否在结果列表上。
    focused: bool,
    /// 替换行是否展开；展开时悬停的行多显示一个「替换」按钮。
    replace_open: bool,
    /// 匹配行是否显示替换后的文本。
    replacement: bool,
    /// 单个数字的宽度（逻辑像素）。
    digit: f32,
    /// 行号列的宽度（逻辑像素），见 [`RowEnd::numbers`]。
    numbers: f32,
}

/// 绘制一个结果行：底色、内容，以及悬停或选中时右端浮出的按钮。
///
/// `index` 为该行在当前结果行中的序号，用于判断悬停；
/// 绘制折叠动画中的行时传 `None`，不显示悬停。
fn draw_result_row(
    app: &App,
    frame: &mut Frame<'_>,
    cx: &ResultContext,
    index: Option<usize>,
    kind: ResultRow,
    row: Rect,
) {
    let p = &app.palette;
    let area = cx.area;
    let notebook = app.notebook_sidebar();
    let is_selected = cx.selected == Some(kind);
    let hovered = index.is_some_and(
        |index| matches!(app.pointer.hover, Hover::Result(i) | Hover::RowAction(i, _) if i == index),
    );
    let pill = if notebook {
        Rect::new(
            row.x + 12.0,
            row.y + 1.0,
            (row.w - 24.0).max(0.0),
            row.h - 2.0,
        )
    } else {
        Rect::new(row.x + 8.0, row.y + 1.0, row.w - 16.0, row.h - 2.0)
    };

    let background = if notebook && matches!(kind, ResultRow::File(_)) {
        None
    } else if notebook {
        if is_selected {
            row_color(p, true, cx.focused, hovered)
        } else if hovered {
            Some(p.hover.alpha(p.hover.a * 0.65))
        } else {
            None
        }
    } else {
        row_color(p, is_selected, cx.focused, hovered)
    };
    if let Some(color) = background {
        frame.rect_clipped(pill, color, RADIUS_ROW, area);
    }

    // 写全名的那一行：按钮跟在全名之后，随名字展开滑出；名字在按钮之前截断，不用遮盖。
    let overflow = index.and_then(|i| app.panels.global.overflow.filter(|o| o.index == i));
    let (replace_rect, dismiss_rect) = row_actions(row, cx.replace_open);
    let show_actions = !notebook || cx.replace_open;
    let end = RowEnd {
        slot: dismiss_rect,
        pad: (dismiss_rect.w - cx.digit) / 2.0,
        numbers: cx.numbers,
        covered: show_actions && background.is_some(),
    };

    let moved = match (overflow, kind) {
        (Some(o), ResultRow::File(f)) => Some(moved_back(o.actions, actions_lag(app, frame, f))),
        _ => None,
    };
    match kind {
        ResultRow::File(f) => draw_file_row(app, frame, row, area, cx, f, (&end, moved)),
        ResultRow::Match(f, m) => {
            draw_match_row(app, frame, row, area, (f, m), &end, cx.replacement);
        }
        ResultRow::More(_, remaining) => draw_more_row(app, frame, row, area, remaining, hovered),
    }

    // 悬停或选中时，按钮浮现在右端匹配数、行号所在的位置：先用该行底色遮盖下方文本，
    // 遮盖区左侧带一段渐隐，再绘制按钮。笔记模式非替换态不绘制右侧「×」，保留整行文字宽度。
    let (replace_rect, dismiss_rect) = moved.unwrap_or((replace_rect, dismiss_rect));
    if show_actions
        && !matches!(kind, ResultRow::More(..))
        && let Some(background) = background
    {
        let left = replace_rect.map_or(dismiss_rect.x, |r| r.x) - 4.0;
        if moved.is_none() {
            let solid = over(p.sidebar_bg, background);
            let cover = Rect::new(left, pill.y, pill.right() - left, pill.h);
            let r = RADIUS_ROW;
            frame.rect_corners(cover, solid, [0.0, r, r, 0.0], area);
            fade(
                frame,
                Rect::new(left - COVER_FADE, pill.y, COVER_FADE, pill.h),
                solid,
                false,
            );
        }

        let hover_on =
            |action| index.is_some_and(|i| app.pointer.hover == Hover::RowAction(i, action));

        if let Some(rect) = replace_rect {
            draw_button(frame, p, rect, area, hover_on(RowAction::Replace), false);

            icons::replace_one(frame, center(rect), p.text_muted, area);
        }

        draw_button(
            frame,
            p,
            dismiss_rect,
            area,
            hover_on(RowAction::Dismiss),
            false,
        );

        icons::close(frame, center(dismiss_rect), 6.5, p.text_muted, area);
    }
}

fn draw_more_row(
    app: &App,
    frame: &mut Frame<'_>,
    row: Rect,
    clip: Rect,
    remaining: usize,
    hovered: bool,
) {
    let label = t!("workspace-search-show-more", count = remaining);
    let color = if hovered {
        app.palette.text
    } else {
        app.palette.text_muted
    };
    ui_text_small(frame, app, row.x + 16.0, row, &label, color, clip);
}

/// 结果行右端那一格：匹配数、行号和悬停时浮出的按钮共用一条右边和一条上下中线，按钮出来时
/// 原地顶替匹配数、行号，左边的文字不动。
struct RowEnd {
    /// 最右一个按钮（「从结果中移除」）的位置（`row_actions`）。
    slot: Rect,
    /// 数字在这一格里左右留的空：一位数正好居中，多一位往左长一位。
    pad: f32,
    /// 行号一栏的宽度：结果里最大的行号有几位就留几位，各匹配行一样宽，右对齐。
    numbers: f32,
    /// 按钮浮出来了（悬停或选中），匹配数、行号不绘制。
    covered: bool,
}

/// 绘制第 `f` 个文件的结果行：箭头、文件图标、文件名、淡色的所在目录，右端是匹配数
/// （悬停时换成按钮）。
fn draw_file_row(
    app: &App,
    frame: &mut Frame<'_>,
    row: Rect,
    clip: Rect,
    cx: &ResultContext,
    f: usize,
    (end, moved): (&RowEnd, Option<(Option<Rect>, Rect)>),
) {
    let p = &app.palette;
    let file = &app.panels.global.engine.results[f];
    let Some(text) = file_text(app, f) else {
        return;
    };

    if app.notebook_sidebar() {
        let top_row = Rect::new(row.x, row.y, row.w, FILE_HEADER_H);
        let cy = icon_center_y(app, top_row, app.fonts.ui);
        draw_file_icon(frame, p, (row.x + 16.0, cy), text.name, clip);
        let x = row.x + 34.0;

        let mut badge_right = row.right() - 14.0;
        if !end.covered && !file.matches.is_empty() {
            let count = file.matches.len().to_string();
            let size = app.fonts.ui_small;
            let count_w = frame.measure(FontKind::Ui, size, &count);
            let badge_h = 18.0;
            let badge_w = (count_w + 10.0).max(20.0);
            let badge = Rect::new(
                badge_right - badge_w,
                top_row.y + (top_row.h - badge_h) / 2.0,
                badge_w,
                badge_h,
            );
            frame.rect_clipped(badge, p.hover, badge_h / 2.0, clip);
            let cx_num = badge.x + (badge.w - count_w) / 2.0;
            caps_label(
                frame,
                app,
                size,
                (cx_num, badge),
                &count,
                p.text_muted,
                clip,
            );
            badge_right = badge.x - 6.0;
        } else if end.covered {
            badge_right = end.slot.x - 6.0;
        }

        let active_doc = app
            .editor
            .active()
            .filter(|_| !app.library_shown())
            .and_then(|d| d.path.as_deref())
            .is_some_and(|path| path == file.path.as_path());
        let card_active = cx.selected.map(ResultRow::file) == Some(f) || active_doc;
        let title_color = if card_active { p.accent } else { p.text };

        let bold = Faux {
            bold: true,
            italic: false,
            weight: None,
        };
        let ui_size = app.fonts.ui;
        let name_max = (badge_right - x).max(0.0);
        let name = truncate_end(frame, text.name, ui_size, name_max);
        let baseline = ui_baseline(app, top_row, ui_size);
        if app.panels.global.file_names && !app.panels.global.regex {
            let query = app.panels.global.query.text();
            if let Some((start, end_idx)) =
                find_name_match(&name, query, app.panels.global.case_sensitive)
            {
                let before_w = frame.measure_faux(FontKind::Ui, bold, ui_size, &name[..start]);
                let match_w =
                    frame.measure_faux(FontKind::Ui, bold, ui_size, &name[start..end_idx]);
                let mark = Rect::new(
                    x + before_w - 1.0,
                    top_row.y + 3.0,
                    match_w + 2.0,
                    top_row.h - 6.0,
                );
                frame.rect_clipped(mark, p.search_match, 3.0, clip);
            }
        }
        frame.text_faux(
            FontKind::Ui,
            bold,
            ui_size,
            x,
            baseline,
            &name,
            title_color,
            clip,
        );

        if !text.note.is_empty() {
            let path_w = (row.right() - 14.0 - x).max(0.0);
            let path_row = Rect::new(x, row.y + FILE_HEADER_H, path_w, FILE_PATH_H);
            let note = truncate_end(frame, text.note, app.fonts.ui_small, path_w);
            ui_text_small(frame, app, x, path_row, &note, text.color, clip);
        }
        return;
    }

    let collapsed = app.panels.global.collapsed.contains(&file.path);
    let cy = icon_center_y(app, row, app.fonts.ui);
    // 折叠、展开途中，箭头按匹配行露出的比例旋转。
    let turned = match &app.panels.global.motion {
        Some(m) if m.rows.get(m.parent) == Some(&ResultRow::File(f)) => m.turned(),
        _ => f32::from(u8::from(!collapsed)),
    };
    let angle = turned * FRAC_PI_2;
    let chevron = (row.x + PANEL_CHEVRON, cy);
    if !file.matches.is_empty() {
        icons::chevron_turned(frame, chevron, 6.0, angle, p.text_dim, clip);
    }

    draw_file_icon(frame, p, (row.x + PANEL_LEFT, cy), text.name, clip);
    let x = row.x + PANEL_TEXT;

    // 右端的匹配数绘制为与按钮同高的胶囊，右边缘与按钮对齐；
    // 文字的右边界按胶囊计算，悬停时保持不变。
    let count = file.matches.len().to_string();
    let size = app.fonts.ui_small;
    let count_w = frame.measure(FontKind::Ui, size, &count);
    let slot = end.slot;
    let badge_w = (count_w + 2.0 * end.pad).max(slot.w);
    let badge = Rect::new(slot.right() - badge_w, slot.y, badge_w, slot.h);
    if !end.covered && !file.matches.is_empty() {
        frame.rect_clipped(badge, p.hover, slot.h / 2.0, clip);
        let x = badge.right() - end.pad - count_w;
        caps_label(frame, app, size, (x, badge), &count, p.text_muted, clip);
    }

    // 写全名：完整绘制，按展开到的宽度露出，在跟过来的按钮之前截断。
    if let Some((replace, dismiss)) = moved {
        let full = text_width(app, frame, &text);
        let shown = sync_name(app, f, &text, true, full).map_or(full, |v| v.width);
        let first = replace.unwrap_or(dismiss);
        let right = (x + shown).min(first.x - 4.0);
        let reveal = Rect::new(clip.x, clip.y, (right - clip.x).max(0.0), clip.h).intersect(clip);
        draw_text(app, frame, (x, row), &text, reveal);
        return;
    }

    let right = badge.x - end.pad;
    let name_max = (right - x).max(0.0);
    let name = ellipsize(frame, text.name, app.fonts.ui, name_max);
    let mut end_x = ui_text(frame, app, x, row, &name, p.text, clip);

    // 所在目录跟在文件名之后，放不下时从中间截短，仍放不下则不绘制。非 UTF-8 的文件不能替换，
    // 此处改为显示说明。
    let note_max = right - end_x - 8.0;
    if !text.note.is_empty() && note_max > 24.0 {
        let note = ellipsize(frame, text.note, app.fonts.ui_small, note_max);
        end_x = ui_text_small(frame, app, end_x + 8.0, row, &note, text.color, clip);
    }
    sync_name(app, f, &text, false, end_x - x);
}

fn find_name_match(haystack: &str, needle: &str, case_sensitive: bool) -> Option<(usize, usize)> {
    if needle.is_empty() {
        return None;
    }
    if let Some(pos) = haystack.find(needle) {
        return Some((pos, pos + needle.len()));
    }
    if case_sensitive {
        return None;
    }
    let needle_chars: Vec<char> = needle.chars().collect();
    for (start, _) in haystack.char_indices() {
        let mut iter = haystack[start..].char_indices();
        let mut matched = true;
        let mut end_rel = 0;
        for &nc in &needle_chars {
            let Some((rel, hc)) = iter.next() else {
                matched = false;
                break;
            };
            if !hc.to_lowercase().eq(nc.to_lowercase()) {
                matched = false;
                break;
            }
            end_rel = rel + hc.len_utf8();
        }
        if matched {
            return Some((start, start + end_rel));
        }
    }
    None
}

/// 绘制第 `f` 个文件的第 `m` 处匹配的结果行：一小段原文，其中匹配的文本带底色；
/// 展开替换（`replacing`）时，匹配的文本被划掉，其后紧跟替换后的文本。
///
/// 右端是行号（悬停时换成按钮）。展开替换时调用方先用 `GlobalSearch::preview` 更新替换预览，
/// 这里只读缓存好的那份。
fn draw_match_row(
    app: &App,
    frame: &mut Frame<'_>,
    row: Rect,
    clip: Rect,
    (f, m): (usize, usize),
    end: &RowEnd,
    replacing: bool,
) {
    let p = &app.palette;
    let found = &app.panels.global.engine.results[f].matches[m];
    let notebook = app.notebook_sidebar();
    let (x0, right, snippet_size) = if notebook {
        let num_x = row.x + 14.0;
        let num_w = end.numbers.max(18.0);
        let number = (found.line + 1).to_string();
        let size = app.fonts.ui_small;
        let x = num_x + num_w - frame.measure(FontKind::Ui, size, &number);
        let num_rect = Rect::new(num_x, row.y, num_w, row.h);
        caps_label(frame, app, size, (x, num_rect), &number, p.text_dim, clip);
        let right = if end.covered {
            end.slot.x - 6.0
        } else {
            row.right() - 14.0
        };
        (num_x + num_w + 6.0, right, size)
    } else {
        // 右端的行号（不用打开就知道在哪一行）在定宽的一栏里右对齐，末位和文件行匹配数的末位
        // 对齐；文本让出整栏，行号几位都不影响文本。
        let numbers_right = end.slot.right() - end.pad;
        if !end.covered {
            let number = (found.line + 1).to_string();
            let size = app.fonts.ui_small;
            let x = numbers_right - frame.measure(FontKind::Ui, size, &number);
            caps_label(frame, app, size, (x, end.slot), &number, p.text_muted, clip);
        }
        (
            row.x + PANEL_TEXT,
            numbers_right - end.numbers - end.pad,
            app.fonts.ui,
        )
    };
    let (preview, highlight) = (found.preview.as_str(), found.highlight.clone());
    let replaced = if replacing {
        app.panels
            .global
            .cached_preview()
            .map(|r| r.apply(preview, highlight.clone()))
    } else {
        None
    };

    let (before, matched, after) = (
        &preview[..highlight.start],
        &preview[highlight.clone()],
        &preview[highlight.end..],
    );

    // 匹配位置离行首太远、整段放不下时，匹配之前的文本从左侧截去并换成「…」，使匹配的文本完整露出。
    let room = right - x0;
    let before_w = frame.measure(FontKind::Ui, snippet_size, before);
    let matched_w = frame.measure(FontKind::Ui, snippet_size, matched);
    // 展开替换时，替换后的文本也要露出来，因此计入宽度。
    let replaced_w = replaced
        .as_deref()
        .map_or(0.0, |r| frame.measure(FontKind::Ui, snippet_size, r) + 3.0);
    let overflow = before_w + matched_w + replaced_w + 8.0 - room;
    let mut x = x0;
    let mut before = before;

    let draw_snip = |frame: &mut Frame<'_>, x: f32, text: &str, color: Color, clip: Rect| {
        if notebook {
            ui_text_small(frame, app, x, row, text, color, clip)
        } else {
            ui_text(frame, app, x, row, text, color, clip)
        }
    };

    // 从前面按字符逐个去掉，直到放得下，使「…」之后不会出现半个字符。
    if overflow > 0.0 && !before.is_empty() {
        x = draw_snip(frame, x0, "…", p.text_dim, clip) + 1.0;
        let need = overflow + (x - x0);
        let mut dropped = 0.0;

        for (i, c) in before.char_indices() {
            if dropped >= need {
                before = &before[i..];
                break;
            }

            dropped += frame.measure(FontKind::Ui, snippet_size, c.encode_utf8(&mut [0; 4]));

            if i + c.len_utf8() == before.len() {
                before = "";
            }
        }
    }

    let clip = Rect::new(clip.x, clip.y, (right - clip.x).max(0.0), clip.h);
    x = draw_snip(frame, x, before, p.text_muted, clip);

    let mark_pad = if notebook { 3.0 } else { 5.0 };
    let mark = Rect::new(
        x - 1.0,
        row.y + mark_pad,
        matched_w + 2.0,
        row.h - mark_pad * 2.0,
    );
    let mark_color = if replaced.is_some() {
        p.error.alpha(0.18)
    } else {
        p.search_match
    };
    frame.rect_clipped(mark, mark_color, 3.0, clip);
    let end = draw_snip(frame, x, matched, p.text, clip);

    if let Some(new) = &replaced {
        // 被替换的文本划一道删除线，其后是替换后的文本，底色为绿色调。
        let strike = Rect::new(x, row.y + row.h / 2.0, end - x, 1.0);
        frame.rect_clipped(strike, p.text_muted, 0.0, clip);
        let new_w = frame.measure(FontKind::Ui, snippet_size, new);
        let added = Rect::new(end + 1.0, row.y + 5.0, new_w + 2.0, row.h - 10.0);
        frame.rect_clipped(added, p.syntax_string.alpha(0.20), 3.0, clip);
        x = draw_snip(frame, end + 2.0, new, p.text, clip) + 1.0;
    } else {
        x = end;
    }

    draw_snip(frame, x, after, p.text_muted, clip);
}

/// 返回面板内按钮的悬停提示（按钮矩形和提示文本）；没有提示时返回 `None`。
pub(in crate::view) fn tooltip(app: &App) -> Option<(Rect, String)> {
    use crate::app::DiffTarget;
    use crate::keymap::Action;
    use crate::layout::with_key;
    match app.pointer.hover {
        Hover::NotebookNav(target) => {
            use crate::app::workspace::notebook::SidebarTarget::*;
            let nav = &app.panels.sidebar.navigation;
            match target {
                Search => {
                    let tip = if app.panels.sidebar.view == SidebarView::Search {
                        with_key(t!("cmd-show-files"), Some(Action::ShowFiles))
                    } else {
                        with_key(t!("cmd-find-in-files"), Some(Action::FindInFiles))
                    };
                    Some((nav.search, tip))
                }
                OutlineToggle => {
                    let key = if app.panels.sidebar.view == SidebarView::Outline {
                        with_key(t!("cmd-show-files"), Some(Action::ShowFiles))
                    } else {
                        with_key(t!("workspace-outline-title"), Some(Action::ShowOutline))
                    };
                    Some((nav.outline, key))
                }
                TreeMenu => Some((nav.tree_menu, t!("workspace-notebook-tree-menu").to_owned())),
                ViewModeToggle => {
                    let label = if app.panels.sidebar.file_mode
                        == crate::app::workspace::SidebarFileMode::FlatList
                    {
                        t!("workspace-notebook-tree-view")
                    } else {
                        t!("workspace-notebook-flat-list")
                    };
                    Some((nav.view_mode, label.to_owned()))
                }
                FolderMenu => app.library_root().map(|root| {
                    (
                        nav.folder_menu,
                        plinth_editor::display_name(root).into_owned(),
                    )
                }),
                _ => None,
            }
        }
        Hover::TerminalHeader(hit @ crate::app::terminal::HeaderHit::New) => {
            let rect = app.hits.terminal.iter().find(|(_, h)| *h == hit)?.0;
            Some((rect, t!("terminal-new").to_owned()))
        }
        Hover::TerminalHeader(hit @ crate::app::terminal::HeaderHit::Tab(i))
            if app.terminal_tab_list().is_some() =>
        {
            let rect = app.hits.terminal.iter().find(|(_, h)| *h == hit)?.0;
            Some((rect, app.terminal.tabs.get(i)?.label().to_owned()))
        }
        Hover::TerminalHeader(hit @ crate::app::terminal::HeaderHit::ShellMenu) => {
            let rect = app.hits.terminal.iter().find(|(_, h)| *h == hit)?.0;
            Some((rect, t!("terminal-shell-select").to_owned()))
        }
        Hover::TerminalHeader(hit @ crate::app::terminal::HeaderHit::Find(part)) => {
            use crate::app::terminal::FindPart;
            let label = match part {
                FindPart::Bar => return None,
                FindPart::Previous => t!("cmd-find-previous"),
                FindPart::Next => t!("cmd-find-next"),
                FindPart::Close => t!("workspace-find-close"),
                FindPart::Case => t!("workspace-find-match-case"),
                FindPart::Word => t!("workspace-find-whole-word"),
                FindPart::Regex => t!("workspace-find-use-regex"),
            };
            let rect = app.hits.terminal.iter().find(|(_, h)| *h == hit)?.0;
            Some((rect, label.to_owned()))
        }
        Hover::TerminalHeader(hit @ crate::app::terminal::HeaderHit::Maximize) => {
            let rect = app.hits.terminal.iter().find(|(_, h)| *h == hit)?.0;
            let label = if app.terminal.maximized {
                t!("terminal-restore-panel")
            } else {
                t!("terminal-maximize-panel")
            };
            Some((rect, with_key(label, Some(Action::MaximizeTerminal))))
        }
        Hover::TerminalHeader(hit @ crate::app::terminal::HeaderHit::Position) => {
            let rect = app.hits.terminal.iter().find(|(_, h)| *h == hit)?.0;
            let label = if app.terminal_right() {
                t!("terminal-dock-bottom")
            } else {
                t!("terminal-dock-right")
            };
            Some((rect, label.to_owned()))
        }
        Hover::TerminalHeader(hit @ crate::app::terminal::HeaderHit::Hide) => {
            let rect = app.hits.terminal.iter().find(|(_, h)| *h == hit)?.0;
            Some((
                rect,
                with_key(t!("terminal-hide-panel"), Some(Action::ToggleTerminalPanel)),
            ))
        }
        Hover::Status(item @ crate::app::StatusItem::ReadOnly) => {
            let rect = app.hits.status.iter().find(|(_, i)| *i == item)?.0;
            let label = with_key(t!("cmd-toggle-read-only"), Some(Action::ToggleReadOnly));
            Some((rect, label))
        }
        Hover::Status(item @ crate::app::StatusItem::Update) => {
            let rect = app.hits.status.iter().find(|(_, i)| *i == item)?.0;
            Some((rect, crate::view::status::update_tooltip(app)?))
        }
        Hover::Status(item @ crate::app::StatusItem::Sync) => {
            let rect = app.hits.status.iter().find(|(_, i)| *i == item)?.0;
            Some((rect, crate::view::status::sync_tooltip(app)))
        }
        Hover::Status(item @ crate::app::StatusItem::Settings) => {
            let rect = app.hits.status.iter().find(|(_, i)| *i == item)?.0;
            Some((rect, with_key(t!("cmd-settings"), Some(Action::Settings))))
        }
        Hover::Outline(target @ OutlineTarget::FoldAll) => {
            let rect = app.hits.outline.iter().find(|(_, t)| *t == target)?.0;
            let label = if app.outline_any_expanded() {
                t!("workspace-outline-tool-collapse-all")
            } else {
                t!("workspace-outline-tool-expand-all")
            };
            Some((rect, label.to_owned()))
        }
        Hover::Diff(target) => {
            let rect = app.hits.diff.iter().find(|(_, t)| *t == target)?.0;
            let label = match target {
                DiffTarget::Previous => with_key(
                    t!("workspace-tip-previous-change"),
                    Some(Action::PreviousDifference),
                ),
                DiffTarget::Next => with_key(
                    t!("workspace-tip-next-change"),
                    Some(Action::NextDifference),
                ),
                DiffTarget::Layout if app.editor.diff_unified => {
                    t!("workspace-tip-diff-side-by-side").to_owned()
                }
                DiffTarget::Layout => t!("workspace-tip-diff-inline").to_owned(),
                _ if app.editor.active()?.diff.as_deref()?.collapses() => {
                    t!("workspace-tip-expand-unchanged").to_owned()
                }
                _ => t!("workspace-tip-collapse-unchanged").to_owned(),
            };
            Some((rect, label))
        }
        // 标签提示显示完整名称和所在目录，便于确认被截短的文件名；
        // 关闭按钮显示快捷键。按住或拖动标签时不显示提示。
        Hover::Tab(index, close) => {
            if app.tabs.drag.is_some() {
                return None;
            }
            let hit = app.hits.tabs.iter().find(|h| h.index == index)?;
            if close {
                return Some((
                    hit.close,
                    with_key(t!("workspace-tip-close-tab"), Some(Action::CloseTab)),
                ));
            }
            let doc = app.editor.documents.get(index)?;
            let title = doc.name();
            let path = (doc.path.as_deref()).or_else(|| {
                doc.diff
                    .as_deref()
                    .and_then(plinth_editor::diff_view::DiffView::file_path)
            });
            let label = match path.and_then(std::path::Path::parent) {
                Some(dir) => format!("{title}\n{}", plinth_editor::display_path(dir, None)),
                // 没有对应文件的标签（未命名文件等）只在名称被截短时提示完整名称。
                None if hit.elided => title.into_owned(),
                None => return None,
            };
            Some((hit.tab, label))
        }
        Hover::TabList => Some((app.tabs.list?, t!("workspace-tip-all-tabs").to_owned())),
        Hover::NewTab => (app.tabs.new_tab.w > 0.0).then(|| {
            (
                app.tabs.new_tab,
                t!("workspace-notebook-new-tab").to_owned(),
            )
        }),
        Hover::SettingsButton => (app.layout.settings_button.w > 0.0).then(|| {
            (
                app.layout.settings_button,
                with_key(t!("cmd-settings"), Some(Action::Settings)),
            )
        }),
        Hover::ViewTab(view) => {
            let rect = app.sidebar_tabs().into_iter().find(|(_, v)| *v == view)?.0;
            Some((rect, view.label()))
        }
        Hover::Panel(PanelButton::Tool(tool)) => {
            let parts = app.panel_parts();
            let rect = parts.tools.iter().find(|(_, t)| *t == tool)?.0;
            let label = match tool {
                PanelTool::Refresh => t!("workspace-search-tool-refresh"),
                PanelTool::Clear => t!("workspace-search-tool-clear"),
                PanelTool::CollapseAll if app.panels.global.all_collapsed() => {
                    t!("workspace-search-tool-expand-all")
                }
                PanelTool::CollapseAll => t!("workspace-search-tool-collapse-all"),
            };
            Some((rect, label.to_owned()))
        }
        Hover::Panel(
            button @ (PanelButton::Expand
            | PanelButton::Case
            | PanelButton::Word
            | PanelButton::Regex
            | PanelButton::ReplaceAll),
        ) => {
            // 提示文本沿用查找条上对应按钮的文本。
            let parts = app.panel_parts();
            let (rect, same) = match button {
                PanelButton::Expand => (parts.expand, SearchButton::Expand),
                PanelButton::Case => (parts.case_toggle, SearchButton::Case),
                PanelButton::Word => (parts.word_toggle, SearchButton::Word),
                PanelButton::Regex => (parts.regex_toggle, SearchButton::Regex),
                _ => (parts.replace_all, SearchButton::ReplaceAll),
            };
            Some((rect, same.label()))
        }
        Hover::Panel(PanelButton::Ignored) => Some((
            app.panel_parts().ignored_toggle,
            t!("workspace-search-include-ignored").to_owned(),
        )),
        Hover::Panel(PanelButton::Details) => {
            let label = if app.panels.global.details_open {
                t!("workspace-search-hide-filters")
            } else {
                t!("workspace-search-filter-files")
            };
            Some((app.panel_parts().details, label.to_owned()))
        }
        Hover::RowAction(index, action) => {
            let (replace, dismiss) = app.result_actions(index);
            let is_file = matches!(
                app.panels.global.rows().get(index),
                Some(ResultRow::File(_) | ResultRow::More(..))
            );
            match action {
                RowAction::Replace => {
                    let label = if is_file {
                        t!("workspace-search-row-replace-all")
                    } else {
                        t!("workspace-search-row-replace")
                    };
                    Some((replace?, label.to_owned()))
                }
                RowAction::Dismiss => {
                    Some((dismiss, t!("workspace-search-row-dismiss").to_owned()))
                }
            }
        }
        _ => None,
    }
}
