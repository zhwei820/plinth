//! 各区域的点击：全局搜索面板、设置浮层、快速打开、输入框、文件树、编辑区。

use super::*;

impl App {
    /// 处理设置浮层打开时的点击。
    ///
    /// 点在卡片外面（遮罩上）时关闭设置，不会同时点到下方的内容。正在编辑时，点到输入框
    /// 以外的地方先离开输入框（见 [`App::settings_leave_field`]），再处理这次点击。
    pub(super) fn click_settings(&mut self, x: f32, y: f32) {
        let layout = self.settings_layout();
        let part = self.settings_part_at(x, y);

        if !layout.card.contains(x, y) {
            self.close_settings();
            return;
        }
        // The blank band beside the native buttons moves the window, not the settings content.
        if self.settings.standalone && y < layout.header.y {
            self.click_title_bar(x, y);
            return;
        }
        // 顶部一条的空白处：拖动卡片，正在编辑的输入框保持不变。
        if !self.settings.standalone && part.is_none() && layout.title_strip().contains(x, y) {
            let grab = (x - layout.card.x, y - layout.card.y);
            self.pointer.drag = Drag::SettingsCard { grab };
            return;
        }

        if !self.keeps_key_edit(part) {
            self.cancel_key_edit();
        }
        let editing = self.settings.editing.as_ref().map(|(s, _)| *s);
        if editing.is_some() && part != editing.map(SettingsPart::Field) {
            self.settings_leave_field();
        }

        // 鼠标点击之后不再显示键盘选中的底色。
        self.settings.keyboard = false;

        // 右边缘的滚动条：没有点到控件时按下即抓住滑块。
        if part.is_none()
            && let Some(grab) = self.settings_scrollbar_at(x, y)
        {
            self.grab_scrollbar(Scrollbar::Settings, grab);
            return;
        }

        match part {
            Some(SettingsPart::Close) => self.close_settings(),
            Some(SettingsPart::Page(page)) => self.settings_show_page(page),
            Some(SettingsPart::Result(setting)) => self.settings_open_result(setting),
            Some(SettingsPart::Field(setting)) => {
                self.settings.selected = setting;
                if editing == Some(setting) {
                    // 已经在编辑这一项时：点击定位光标，拖动选择文字。
                    self.focus = Focus::Setting;
                    self.click_field(x, y);
                } else if setting.control() == SettingControl::Command {
                    self.settings_open_menu(setting);
                } else {
                    self.settings_start_editing(setting);
                }
            }
            Some(SettingsPart::FontMenu(setting)) => self.settings_open_menu(setting),
            Some(SettingsPart::Decrease(setting)) => {
                self.settings.selected = setting;
                self.settings_adjust(setting, false);
            }
            Some(SettingsPart::Increase(setting)) => {
                self.settings.selected = setting;
                self.settings_adjust(setting, true);
            }
            Some(SettingsPart::Theme(choice)) => {
                self.settings.selected = crate::layout::Setting::Theme;
                self.set_theme_choice(choice);
            }
            Some(SettingsPart::ThemeMixShuffle) => {
                self.settings.selected = crate::layout::Setting::Theme;
                self.shuffle_theme_mix();
            }
            Some(SettingsPart::ThemeMixSave) => {
                self.settings.selected = crate::layout::Setting::Theme;
                self.save_theme_mix();
            }
            Some(SettingsPart::ThemeMixReset) => {
                self.settings.selected = crate::layout::Setting::Theme;
                self.reset_theme_mix();
            }
            Some(SettingsPart::SyncFolderOpen(i)) => self.open_sync_folder(i),
            Some(SettingsPart::SyncFolderPin(i)) => self.toggle_pin_sync_folder(i),
            Some(SettingsPart::SyncFolderRemove(i)) => self.remove_sync_folder(i),
            Some(SettingsPart::ExtensionToggle(i)) => self.toggle_extension(i),
            Some(SettingsPart::Switch(setting)) => {
                self.settings.selected = setting;
                self.settings_toggle(setting);
            }
            Some(SettingsPart::Action(setting)) => self.settings_open_menu(setting),
            Some(SettingsPart::Record) => self.toggle_recording(),
            Some(SettingsPart::Keymap) => self.open_keymap_menu(),
            Some(
                part @ (SettingsPart::KeyRow(_)
                | SettingsPart::KeyEdit(_)
                | SettingsPart::KeyReset(_)
                | SettingsPart::KeyRemove(_)
                | SettingsPart::KeySave
                | SettingsPart::KeyCancel),
            ) => self.click_keys_part(part),
            Some(SettingsPart::KeySearch) => {
                self.set_recording(false);
                self.focus = Focus::KeySearch;
                self.click_field(x, y);
            }
            Some(SettingsPart::SearchField) => {
                self.settings_leave_field();
                self.set_recording(false);
                self.focus = Focus::SettingsSearch;
                self.click_field(x, y);
            }
            Some(SettingsPart::Copy(setting)) => self.settings_copy_value(setting),
            Some(SettingsPart::Link(setting)) => self.settings_open_link(setting),
            None => {
                // 点在卡片内的空白处：落在某一行上时选中该行，焦点回到浮层。
                if let Some(row) = layout.rows.iter().find(|r| r.row.contains(x, y)) {
                    self.settings.selected = row.setting;
                }
                if self.focus == Focus::Setting {
                    self.focus = Focus::Settings;
                }
            }
        }

        self.request_redraw();
    }

    /// 是否已处理对快速打开面板的点击。
    ///
    /// 点在面板内交给面板处理；点在面板外则关闭面板，不会同时点到下方的内容。
    /// 面板没有打开时返回 `false`。
    pub(super) fn click_picker(&mut self, x: f32, y: f32) -> bool {
        if !self.overlays.picker.open {
            return false;
        }

        let rect = self.layout.picker;

        if self.property_input_at(x, y) {
            self.click_field(x, y);
            return true;
        }

        if !rect.contains(x, y) {
            self.close_picker();
            return true;
        }

        if let Some(&(_, part)) = self
            .hits
            .picker_parts
            .iter()
            .find(|(r, _)| r.contains(x, y))
        {
            self.focus = Focus::Picker;
            self.press_picker_part(part);
            return true;
        }

        let parts = crate::app::workspace::picker::picker_parts(self, rect);

        if parts.bar.contains(x, y)
            && self
                .overlays
                .picker
                .property
                .as_ref()
                .is_none_or(|p| !p.calendar())
            || self
                .overlays
                .picker
                .property
                .as_ref()
                .is_some_and(|p| !p.calendar() && !p.choices())
        {
            self.focus = Focus::Picker;
            // 位置浮窗的标题行没有输入框：筛选文字直接打字输入。
            if self.overlays.picker.places.is_none() {
                self.click_field(x, y);
            }
            return true;
        }

        self.focus = Focus::Picker;

        let scroll = if self.overlays.picker.notebook.is_some() {
            crate::layout::drawn_scroll(self.overlays.picker.scroll)
        } else {
            self.overlays.picker.scroll
        };
        if parts.list.contains(x, y)
            && let Some(index) = parts.row_at(y, scroll)
            && index < self.overlays.picker.hits.len()
        {
            self.overlays.picker.selected = index;
            self.picker_accept();
        }

        true
    }

    /// 是否已处理对侧栏顶部切换按钮或搜索面板的点击。
    pub(super) fn click_panel(&mut self, x: f32, y: f32) -> bool {
        let sidebar = self.layout.sidebar;

        let spilled = self.in_result_overflow(x, y);
        if sidebar.right() <= 0.0 || !(sidebar.contains(x, y) || spilled) {
            return false;
        }

        // 点击切换按钮：已在该页时也把焦点交给它（文件树或搜索输入框）。
        if let Some(view) = hit(&self.sidebar_tabs(), x, y) {
            match view {
                SidebarView::Files => self.show_files(),
                SidebarView::Outline => self.show_outline(),
                SidebarView::Search => self.open_global_search(false),
            }

            return true;
        }
        if let Some(target) = self.notebook_sidebar_at(x, y) {
            self.press_notebook_sidebar(target);
            return true;
        }
        if self.hits.project.contains(x, y) {
            self.open_project_menu();
            return true;
        }

        if self.layout.outline.contains(x, y) {
            if self.panels.sidebar.visible && self.layout.splitter.contains(x, y) {
                return false;
            }
            if let Some(target) = hit(&self.hits.outline, x, y) {
                self.press_outline(target);
            } else if self.outline_list().contains(x, y) {
                self.focus = Focus::Outline;
            }
            self.request_redraw();
            return true;
        }

        if !self.panel_shown() || (y < self.panel_rect().y) {
            return false;
        }

        // 分隔条在侧栏右边缘，由后面的分支处理；写全名的结果行覆盖在分隔条之上。
        if self.panels.sidebar.visible
            && self.layout.splitter.contains(x, y)
            && !self.over_result_overflow_row(y)
        {
            return false;
        }

        match self.panel_hover_at(x, y) {
            Some(Hover::Panel(button)) => self.press_panel_button(button),
            Some(Hover::RowAction(index, action)) => self.press_row_action(index, action),
            Some(Hover::Result(index)) => {
                let double = self.click_count(x, y) == 2;
                self.click_result(index, double);
            }
            _ => {
                if let Some(focus) = self.field_at(x, y) {
                    self.focus = focus;
                    self.click_field(x, y);
                }
            }
        }

        self.request_redraw();
        true
    }

    /// 处理对当前输入框的点击：单击放置光标（按住 `Shift` 时扩展选区），双击选词，三击全选。
    pub(in crate::app) fn click_field(&mut self, x: f32, y: f32) {
        let count = self.click_count(x, y);
        let shift = self.pointer.modifiers.shift_key();

        let Some(field) = self.focused_field() else {
            return;
        };
        let pos = field.view.position_at_point(x, y);

        match count {
            2 => field.select_word_at(pos),
            3 => field.select_all(),
            _ => {
                field.set_caret(pos, shift);
                self.pointer.drag = Drag::Field;
            }
        }

        self.reset_blink();
    }

    /// 处理在文件树一行上的按下：先选中该行。
    ///
    /// 松开时没有拖动才算单击，拖动则表示移动选中的各项（见 `TreeDrag`）。
    ///
    /// `⌘` 单击把这一行加入或移出选区，`⇧` 单击选中从上次单击的行到这一行；这两种只改选区，
    /// 不打开文件、不拖动。按在已经多选的一行上时先保留选区，好拖动全部；松开时没有拖动才只选
    /// 这一行。
    pub(super) fn click_tree(&mut self, x: f32, y: f32) {
        // 点在最后一行下面的空白处：笔记库侧栏下不产生任何动作；其余工作区不选中
        // 任何一项，双击在根目录新建文件。
        if self.tree_blank_at(y) {
            if self.notebook_sidebar() {
                self.click_count(x, y);
                return;
            }
            self.focus = Focus::Tree;
            let count = self.click_count(x, y);
            let (command, shift) = (self.command_held(), self.pointer.modifiers.shift_key());
            if let Some(ws) = &mut self.editor.workspace {
                if command || shift {
                    return;
                }
                ws.select(None);
                if count == 2 {
                    self.start_new_entry(false);
                }
            }
            return;
        }

        self.focus = Focus::Tree;
        let (command, shift) = (self.command_held(), self.pointer.modifiers.shift_key());
        let Some(index) = self.tree_row_at(y) else {
            return;
        };
        let count = self.click_count(x, y);
        let sticky = self.tree_sticky_at(y).map(|s| s.level);
        let segment = self.tree_segment_at(index, x);
        let row_rect = self.tree_row_geometry(index).0;
        let Some(ws) = &mut self.editor.workspace else {
            return;
        };
        if command {
            ws.toggle_selected(index);
            return;
        }
        if shift {
            ws.select_range(index);
            return;
        }
        if !(ws.multi_selected() && ws.is_selected(index)) {
            ws.select_segment(index, segment.as_deref());
        }
        let mut drag = TreeDrag::new(ws, index, (x, y));
        drag.arm_row(row_rect, y);
        drag.sticky = sticky;
        drag.keep = count == 2;
        self.panels.tree.drag = Some(drag);
    }

    /// 处理对编辑区窗口坐标 (`x`, `y`)（逻辑像素）处的点击：放置光标，双击选词，三击或点击行号栏
    /// 选中整行。
    ///
    /// `⌘` 单击转到定义，其他平台上为 `Ctrl` 单击。
    pub(super) fn click_editor(&mut self, x: f32, y: f32) {
        let l = self.layout;

        if self.click_diff(x, y) {
            return;
        }
        self.focus = Focus::Editor;
        self.ime.preedit.clear();

        // 差异、图片、表格这类不显示文本的标签：点击只拿焦点，表格底部的工作表标签例外，
        // 点它会换工作表。
        // 文档中的文本看不见，在它上面放光标、转到定义都没有意义，放了光标还会把视图滚到看不见
        // 的光标那里。
        if !self.active_shows_text() {
            self.click_table(x, y);
            return;
        }

        let Some(pos) = self.pos_at(x.max(l.text.x), y) else {
            return;
        };

        let count = self.click_count(x, y);

        // `⇧⌥` 按下拖动框出一列；`⌥` 单击添加或移除一个光标，按住拖动则添加一个选区。
        let (shift, alt) = (
            self.pointer.modifiers.shift_key(),
            self.pointer.modifiers.alt_key(),
        );
        if alt && !l.gutter.contains(x, y) {
            if shift {
                self.start_column_drag(x, y);
            } else if count == 1 {
                let before = self.editor.active().map(|d| d.selections().0.len());
                self.toggle_cursor(pos);
                // 点在已有的光标上是移除，不继续拖动。
                let added = self.editor.active().map(|d| d.selections().0.len()) > before;
                if added {
                    self.pointer.drag = Drag::AddSelect { origin: pos };
                }
            }
            return;
        }

        // 点在行号栏上选中整行。
        let count = if l.gutter.contains(x, y) { 3 } else { count };
        let Some(doc) = self.editor.active_mut() else {
            return;
        };
        doc.goal_cell = None;
        // 普通的点击回到单光标（`⇧` 单击扩展的也只是主选区）；点之前的选区可以用 `⌘U` 退回。
        doc.record_cursors();
        doc.collapse_selections();

        match count {
            2 => {
                let (a, b) = movement::word_at(doc.text(), pos);
                doc.selection = Selection::new(a, b);
                self.pointer.drag = Drag::Select {
                    by_word: true,
                    origin: (a, b),
                };
            }
            3 => {
                let (line, _) = doc.text().pos_to_line_col(pos);
                let span = doc.text().line_span(line);
                doc.selection = Selection::new(span.start, span.end);
                self.pointer.drag = Drag::SelectLine { line };
            }
            _ => {
                let anchor = if shift { doc.selection.anchor } else { pos };
                doc.selection = Selection::new(anchor, pos);
                self.pointer.drag = Drag::Select {
                    by_word: false,
                    origin: (anchor, anchor),
                };
            }
        }
    }

    /// 在窗口坐标 (`x`, `y`)（逻辑像素）处开始列选择：先在这里放一个光标，拖动时框出一列。
    pub(super) fn start_column_drag(&mut self, x: f32, y: f32) {
        self.focus = Focus::Editor;
        self.ime.preedit.clear();
        let x = x.max(self.layout.text.x);
        if let Some(anchor) = self.line_cell_at(x, y) {
            if let Some(doc) = self.editor.active_mut() {
                doc.record_cursors();
            }
            self.pointer.drag = Drag::Columns { anchor };
            self.drag_columns(x, y, anchor);
        }
    }
}
