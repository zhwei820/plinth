//! 表单模态对话框：目录组改名、文件与文件夹改名以及笔记属性编辑的状态、布局计算与交互分发。

use std::path::PathBuf;

use plinth_editor::EntryKind;
use plinth_i18n::t;

use crate::app::{App, Focus, Hover, TextField};
use crate::layout::{DialogLayout, DialogPart};

/// 表单对话框中的一行只读信息。
pub(crate) struct QuestionValue {
    /// 名称。
    pub label: &'static str,
    /// 内容。
    pub text: String,
}

/// 表单对话框中的一个输入框。
pub(crate) struct QuestionInput {
    /// 名称。
    pub label: &'static str,
    /// 占位文字。
    pub placeholder: &'static str,
}

/// 表单对话框显示的内容。
pub(crate) struct QuestionView {
    /// 标题。
    pub title: String,
    /// 只读信息。
    pub values: Vec<QuestionValue>,
    /// 输入框。
    pub inputs: Vec<QuestionInput>,
}

impl QuestionView {
    /// 返回给一组目录起名的对话框内容：一个输入框。
    pub(super) fn rename_group() -> Self {
        Self {
            title: t!("workspace-group-rename-title").to_owned(),
            values: Vec::new(),
            inputs: vec![QuestionInput {
                label: t!("workspace-group-rename-label"),
                placeholder: t!("workspace-group-rename-placeholder"),
            }],
        }
    }

    /// 返回给文件或文件夹改名的对话框内容：一个输入框。
    pub(super) fn rename_entry(kind: EntryKind) -> Self {
        Self {
            title: match kind {
                EntryKind::Dir => t!("workspace-tree-rename-folder-title"),
                EntryKind::File => t!("workspace-tree-rename-file-title"),
            }
            .to_owned(),
            values: Vec::new(),
            inputs: vec![QuestionInput {
                label: t!("workspace-tree-rename-label"),
                placeholder: t!("workspace-tree-rename-placeholder"),
            }],
        }
    }
}

/// 表单对话框是哪一种。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FormKind {
    /// 给窗口中的这组目录起名。
    RenameGroup,
    /// 给工作区中的文件或文件夹改名。
    RenameEntry {
        /// 原路径。
        path: PathBuf,
        /// 文件或文件夹。
        kind: EntryKind,
    },
    /// 添加或编辑本地笔记的属性。
    Property(crate::app::preview::markdown::properties::PropertyEdit),
    /// 输入加密文件的密码；新建的加密文件要输两遍。
    Unlock {
        /// 加密文件的标签。
        id: plinth_editor::DocumentId,
        /// 文件名。
        name: String,
        /// 为什么还打不开。
        lock: plinth_editor::Lock,
    },
}

impl FormKind {
    /// 返回对话框的标题、只读项与输入框描述。
    pub(crate) fn view(&self) -> QuestionView {
        match self {
            FormKind::RenameGroup => QuestionView::rename_group(),
            FormKind::RenameEntry { kind, .. } => QuestionView::rename_entry(*kind),
            FormKind::Property(edit) => edit.view(),
            FormKind::Unlock { name, lock, .. } => QuestionView::unlock(name, *lock),
        }
    }
}

/// 表单对话框的状态。
pub(crate) struct FormDialog {
    /// 哪一种。
    pub kind: FormKind,
    /// 第一个输入框；打开对话框时就在这里输入。
    pub name: TextField,
    /// 第二个输入框。
    pub second: TextField,
    /// 第三个输入框。
    pub third: TextField,
    /// 鼠标悬停的部件。
    pub hover: Option<DialogPart>,
    /// 键盘焦点所在的部件。
    pub focus: DialogPart,
    /// 上一次提交失败的原因，显示在按钮左侧。
    pub error: Option<String>,
    /// 打开对话框前的焦点，关闭以后还回去。
    back: Focus,
}

/// 表单当前主按钮的文字与可用状态。
pub(crate) struct FormPlan {
    /// 主按钮的字。
    pub confirm: &'static str,
    /// 主按钮能不能按。
    pub enabled: bool,
}

impl App {
    /// 关闭其他浮层，显示表单对话框：`name` 是它的第一个输入框，`focus` 是一开始的键盘焦点。
    pub(in crate::app) fn show_form_dialog(
        &mut self,
        kind: FormKind,
        name: TextField,
        focus: DialogPart,
    ) {
        if self.overlays.picker.open {
            self.close_picker();
        }
        if self.bars.goto_input.is_some() {
            self.close_prompt();
        }
        self.finish_name_input();
        self.close_settings();
        self.ime.field_preedit.clear();

        let back = match self.focus {
            focus @ (Focus::Editor | Focus::Tree | Focus::Terminal) => focus,
            _ => Focus::Editor,
        };
        self.overlays.form_dialog = Some(FormDialog {
            kind,
            name,
            second: TextField::default(),
            third: TextField::default(),
            hover: None,
            focus,
            error: None,
            back,
        });
        self.focus = Focus::Dialog;
        self.set_hover(Hover::None);
        self.request_redraw();
    }

    /// 关闭表单对话框，焦点还给打开之前的地方。
    pub(in crate::app) fn close_form_dialog(&mut self) {
        let Some(dialog) = self.overlays.form_dialog.take() else {
            return;
        };
        self.ime.field_preedit.clear();
        if self.focus == Focus::Dialog {
            self.focus = dialog.back;
        }
        self.update_cursor_icon();
        self.request_redraw();
    }

    /// 对话框的几何；窗口太小时卡片缩到窗口以内。
    pub(crate) fn dialog_layout(&self) -> DialogLayout {
        let window = self.layout.window;
        match self.overlays.form_dialog.as_ref() {
            Some(dialog) => {
                let view = dialog.kind.view();
                DialogLayout::question(window, view.values.len(), view.inputs.len())
            }
            None => DialogLayout::default(),
        }
    }

    /// 按对话框当前填写的内容，计算主按钮的文字与可用状态。
    pub(crate) fn form_plan(&self, dialog: &FormDialog) -> FormPlan {
        match &dialog.kind {
            FormKind::Property(edit) => self.property_plan(edit, dialog),
            FormKind::RenameGroup => FormPlan {
                confirm: t!("workspace-group-rename-button"),
                enabled: true,
            },
            FormKind::RenameEntry { .. } => FormPlan {
                confirm: t!("workspace-tree-rename-button"),
                enabled: !dialog.name.text().trim().is_empty(),
            },
            FormKind::Unlock { lock, .. } => FormPlan {
                confirm: t!("workspace-unlock-confirm"),
                enabled: !dialog.name.text().is_empty()
                    && (*lock != plinth_editor::Lock::New || !dialog.second.text().is_empty()),
            },
        }
    }

    /// 按主按钮或回车提交表单；不可提交时什么都不做。
    pub(in crate::app) fn submit_form_dialog(&mut self) {
        let Some(dialog) = &self.overlays.form_dialog else {
            return;
        };
        if !self.form_plan(dialog).enabled {
            return;
        }
        match dialog.kind.clone() {
            FormKind::RenameGroup => {
                let name = dialog.name.text().to_owned();
                self.close_form_dialog();
                self.rename_group(&name);
            }
            FormKind::RenameEntry { path, .. } => {
                let input = dialog.name.text().to_owned();
                if let Some(dialog) = &mut self.overlays.form_dialog {
                    dialog.error = None;
                }
                self.submit_rename(&path, &input);
            }
            FormKind::Property(edit) => {
                if let Some(dialog) = &mut self.overlays.form_dialog {
                    dialog.error = None;
                }
                self.submit_property(edit);
            }
            FormKind::Unlock { id, lock, .. } => self.submit_unlock(id, lock),
        }
        self.request_redraw();
    }

    /// 返回键盘焦点可停留的部件，按 `Tab` 的顺序排列。
    fn form_focus_order(&self) -> Vec<DialogPart> {
        let Some(dialog) = &self.overlays.form_dialog else {
            return Vec::new();
        };
        let plan = self.form_plan(dialog);
        let layout = self.dialog_layout();
        let mut order = Vec::new();
        if layout.branch.w > 0.0 {
            order.push(DialogPart::Branch);
        }
        if layout.second.w > 0.0 {
            order.push(DialogPart::Second);
        }
        if layout.third.w > 0.0 {
            order.push(DialogPart::Third);
        }
        order.push(DialogPart::Cancel);
        if plan.enabled {
            order.push(DialogPart::Confirm);
        }
        order
    }

    /// 将键盘焦点移到下一个部件（`back` 时为上一个，对应 `⇧Tab`），到达末尾时从头循环。
    pub(in crate::app) fn form_focus_move(&mut self, back: bool) {
        let order = self.form_focus_order();
        let Some(dialog) = &mut self.overlays.form_dialog else {
            return;
        };
        let n = order.len();
        if n == 0 {
            return;
        }
        let next = match order.iter().position(|&p| p == dialog.focus) {
            Some(at) if back => (at + n - 1) % n,
            Some(at) => (at + 1) % n,
            None if back => n - 1,
            None => 0,
        };
        dialog.focus = order[next];
        self.ime.field_preedit.clear();
        self.request_overlay_redraw();
    }

    /// 以空格、回车激活键盘焦点所在的部件（输入框除外）。
    pub(in crate::app) fn form_activate(&mut self) {
        let Some(part) = self.overlays.form_dialog.as_ref().map(|d| d.focus) else {
            return;
        };
        self.press_form_part(part);
    }

    /// 对话框中窗口坐标 (`x`, `y`) 处的部件；主按钮不可用时不算。
    pub(in crate::app) fn dialog_part_at(&self, x: f32, y: f32) -> Option<DialogPart> {
        let dialog = self.overlays.form_dialog.as_ref()?;
        let part = self.dialog_layout().part_at(x, y)?;
        let plan = self.form_plan(dialog);
        match part {
            DialogPart::Confirm if !plan.enabled => None,
            part => Some(part),
        }
    }

    /// 处理对话框打开时的鼠标按下：点击卡片外部时关闭对话框，点击部件时执行其操作。
    pub(in crate::app) fn click_form_dialog(&mut self, x: f32, y: f32) {
        let layout = self.dialog_layout();
        if !layout.card.contains(x, y) {
            self.close_form_dialog();
            return;
        }
        match self.dialog_part_at(x, y) {
            Some(part @ (DialogPart::Branch | DialogPart::Second | DialogPart::Third)) => {
                self.focus = Focus::Dialog;
                if let Some(dialog) = &mut self.overlays.form_dialog {
                    dialog.focus = part;
                }
                self.click_field(x, y);
            }
            Some(part) => self.press_form_part(part),
            None => {}
        }
        self.request_redraw();
    }

    /// 执行点击（或以键盘激活）对话框中 `part` 的操作。
    fn press_form_part(&mut self, part: DialogPart) {
        match part {
            DialogPart::Close | DialogPart::Cancel => self.close_form_dialog(),
            DialogPart::Confirm | DialogPart::Branch | DialogPart::Second | DialogPart::Third => {
                self.submit_form_dialog();
            }
        }
        self.request_redraw();
    }

    /// 对话框打开时移动鼠标：只认对话框里的部件；在输入框里拖动时选择文字。
    pub(in crate::app) fn hover_form_dialog(&mut self, x: f32, y: f32) {
        let part = self.dialog_part_at(x, y);
        if let Some(dialog) = &mut self.overlays.form_dialog
            && dialog.hover != part
        {
            dialog.hover = part;
            self.request_overlay_redraw();
        }
        self.update_cursor_icon();
        if self.pointer.drag == crate::app::Drag::Field
            && let Some(field) = self.focused_field()
        {
            let pos = field.view.position_at_point(x, y);
            field.set_caret(pos, true);
            self.request_overlay_redraw();
        }
    }
}
