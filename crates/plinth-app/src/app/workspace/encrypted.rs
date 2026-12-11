//! 加密文件（`.c.md`，见 `plinth_editor::crypt`）的密码对话框。
//!
//! 密码只换成密钥留在标签的文档上，关闭标签即丢弃，不写入现场、设置或备份。

use plinth_editor::Lock;
use plinth_editor::crypt::Key;
use plinth_i18n::t;

use crate::app::dialog::{FormKind, QuestionInput, QuestionValue, QuestionView};
use crate::app::{App, TextField};
use crate::layout::DialogPart;

impl QuestionView {
    /// 输入加密文件 `name` 的密码：新建的加密文件（[`Lock::New`]）设置密码，要输两遍。
    pub(in crate::app) fn unlock(name: &str, lock: Lock) -> Self {
        let password = QuestionInput {
            label: t!("workspace-unlock-password"),
            placeholder: "",
        };
        let mut inputs = vec![password];
        if lock == Lock::New {
            inputs.push(QuestionInput {
                label: t!("workspace-unlock-repeat"),
                placeholder: "",
            });
        }
        Self {
            title: match lock {
                Lock::New => t!("workspace-unlock-new-title"),
                Lock::Locked | Lock::Wrong => t!("workspace-unlock-title"),
            }
            .to_owned(),
            values: vec![QuestionValue {
                label: t!("workspace-unlock-file"),
                text: name.to_owned(),
            }],
            inputs,
        }
    }
}

impl App {
    /// 第 `index` 个标签是还没解开的加密文件时，弹出密码对话框。
    pub(in crate::app) fn show_unlock_dialog(&mut self, index: usize) {
        let Some(doc) = self.editor.documents.get(index) else {
            return;
        };
        let Some(lock) = doc.lock() else {
            return;
        };
        let kind = FormKind::Unlock {
            id: doc.id,
            name: doc.name().into_owned(),
            lock,
        };
        self.show_form_dialog(kind, TextField::masked(), DialogPart::Branch);
        if let Some(dialog) = &mut self.overlays.form_dialog {
            dialog.second = TextField::masked();
            if lock == Lock::Wrong {
                dialog.error = Some(t!("editor-encrypted-wrong").to_owned());
            }
        }
    }

    /// 提交密码：用它重新读取标签 `id`，读好后由 `poll_loads` 换入；密码不对时再弹出对话框。
    pub(in crate::app) fn submit_unlock(&mut self, id: plinth_editor::DocumentId, lock: Lock) {
        let Some(dialog) = &mut self.overlays.form_dialog else {
            return;
        };
        let password = dialog.name.text().to_owned();
        if lock == Lock::New && dialog.second.text() != password {
            dialog.error = Some(t!("workspace-unlock-mismatch").to_owned());
            return;
        }
        let Some(key) = Key::from_password(&password) else {
            return;
        };
        self.close_form_dialog();
        let Some(index) = self.editor.index_of(id) else {
            return;
        };
        if self.editor.unlock(index, key) {
            self.load_in_background(index);
        }
        self.relayout();
    }
}
