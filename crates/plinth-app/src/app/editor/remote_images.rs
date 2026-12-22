//! 粘贴到 Markdown 文档中的网络图片：在后台下载，存到图片目录，再把网址改为本地路径。
//!
//! 下载期间文档可以继续编辑，因此下载完成后按网址重新查找图片，不记录粘贴时的位置。

use std::collections::HashMap;

use plinth_core::{Change, EditKind, Selection, Transaction};
use plinth_editor::paste;
use plinth_i18n::t;
use plinth_preview::markdown::resize;

use super::*;
use crate::app::preview::markdown::{download, image_path};
use crate::app::zhihu::image_extension;

/// 一张图片的网址，以及下载到的内容和扩展名；下载失败或内容不是图片时为 `None`。
pub(crate) type Fetched = (String, Option<(Vec<u8>, &'static str)>);

impl App {
    /// 当前 Markdown 文档中各个网络图片出现的次数；不允许加载网络图片时为空。
    pub(super) fn remote_image_counts(&self) -> HashMap<String, usize> {
        let mut counts = HashMap::new();
        if self.config.markdown_remote_images == Some(false) {
            return counts;
        }
        let rope = self
            .editor
            .active()
            .filter(|doc| doc.preview_kind() == Some(plinth_editor::PreviewKind::Markdown))
            .and_then(|doc| doc.text().rope());
        if let Some(rope) = rope {
            for (_, url) in resize::remote_images(&rope.to_string()) {
                *counts.entry(url).or_default() += 1;
            }
        }
        counts
    }

    /// 在后台下载粘贴后新增的网络图片；`before` 为粘贴之前的 [`Self::remote_image_counts`]。
    pub(super) fn fetch_pasted_images(&mut self, before: &HashMap<String, usize>) {
        let mut urls: Vec<String> = self
            .remote_image_counts()
            .into_iter()
            .filter(|(url, count)| *count > before.get(url).copied().unwrap_or(0))
            .map(|(url, _)| url)
            .collect();
        let Some(doc) = self.editor.active().filter(|_| !urls.is_empty()) else {
            return;
        };
        if doc.path.is_none() {
            self.flash(t!("editor-paste-image-save-first"));
            return;
        }
        urls.sort_unstable();
        let id = doc.id;
        let job = move || -> Vec<Fetched> {
            urls.into_iter()
                .map(|url| {
                    let image = fetch(&url);
                    (url, image)
                })
                .collect()
        };
        match self.link.proxy.clone() {
            Some(proxy) => plinth_editor::background::spawn_blocking(move || {
                let _ = proxy.send_event(UserEvent::PastedImages(id, job()));
            }),
            None => self.localize_images(id, job()),
        }
    }

    /// 把下载好的图片 `fetched` 存到文档 `id` 的图片目录，并把其中的网址改为本地路径，作为一次
    /// 可撤销的修改。文档已关闭或只读、图片已从文档中删除时不存。
    pub(in crate::app) fn localize_images(&mut self, id: DocumentId, fetched: Vec<Fetched>) {
        let Some(doc) = self.editor.document(id) else {
            return;
        };
        let (Some(path), Some(rope)) = (doc.path.clone(), doc.text().rope()) else {
            return;
        };
        if !doc.edits_text() || doc.edit_blocked(&Command::Paste(String::new())).is_some() {
            return;
        }
        let rope = rope.clone();
        let text = rope.to_string();
        let images = resize::remote_images(&text);
        let dir = path.parent();
        let folder = self.image_folder_of(&path);
        let root = self.editor.root().map(Path::to_path_buf);
        let name = paste::image_name(
            &path,
            self.config.markdown_image_name.as_deref(),
            super::paste::local_stamp,
        );
        let stem = name.strip_suffix(".png").unwrap_or(&name);

        let mut created = Vec::new();
        let mut local = HashMap::new();
        let mut failed = 0;
        for (url, image) in fetched {
            if !images.iter().any(|(_, used)| *used == url) {
                continue;
            }
            let Some((bytes, ext)) = image else {
                failed += 1;
                continue;
            };
            match paste::save_image(&folder, &format!("{stem}.{ext}"), &bytes) {
                Ok(file) => {
                    local.insert(url, paste::raw_link_path(dir, root.as_deref(), &file));
                    created.push(file);
                }
                Err(e) => {
                    self.notify(
                        NoticeKind::Error,
                        t!("editor-paste-image-save-failed", error = e.to_string()),
                    );
                    break;
                }
            }
        }

        // 从后往前改，前面的位置不受影响。
        let changes: Vec<Change> = images
            .into_iter()
            .rev()
            .filter_map(|(range, url)| {
                let source = &text[range.clone()];
                let (at, inserted) = resize::replace_src(source, local.get(&url)?)?;
                Some(Change {
                    start: rope.byte_to_char(range.start + at.start),
                    removed: source[at].to_owned(),
                    inserted,
                })
            })
            .collect();
        if !changes.is_empty() {
            self.apply_image_changes(id, changes);
        }
        if failed > 0 {
            self.notify(
                NoticeKind::Warning,
                t!("editor-paste-remote-images-failed", count = failed),
            );
        } else if !created.is_empty() {
            self.flash(t!(
                "editor-paste-remote-images-saved",
                count = created.len()
            ));
        }
        if !created.is_empty() && dir != Some(folder.as_path()) {
            created.push(folder);
        }
        self.files_created(created);
        self.request_redraw();
    }

    /// 在文档 `id` 中应用 `changes`（按位置从后往前），光标和选区留在原来的文字上。
    pub(in crate::app) fn apply_image_changes(&mut self, id: DocumentId, changes: Vec<Change>) {
        let active = self.editor.active().is_some_and(|doc| doc.id == id);
        let editing = self.preview.markdown.session.live.caret_shown_for(Some(id));
        let Some(doc) = self.editor.document_mut(id) else {
            return;
        };
        let (selections, primary) = doc.selections();
        let moved: Vec<Selection> = selections
            .iter()
            .map(|s| Selection::new(shift(&changes, s.anchor), shift(&changes, s.head)))
            .collect();
        let others = |all: &[Selection]| -> Vec<Selection> {
            let rest = all.iter().enumerate().filter(|(i, _)| *i != primary);
            rest.map(|(_, s)| *s).collect()
        };
        let mut edit = Transaction::new(
            changes,
            selections[primary],
            moved[primary],
            EditKind::Other,
        );
        edit.extra_before = others(&selections);
        edit.extra_after = others(&moved);
        doc.apply(edit);
        if active {
            let current = self
                .live_caret_source()
                .zip(self.editor.active())
                .map(|(source, doc)| (doc.id, source, doc.revision));
            self.preview
                .markdown
                .session
                .live
                .sync_after_programmatic_edit(editing, false, current);
        }
    }
}

/// 位置 `pos` 在应用 `changes` 之后的位置；落在被改写的图片中间时移到它的末尾。
fn shift(changes: &[Change], pos: usize) -> usize {
    let mut out = pos;
    for change in changes {
        let removed = change.removed.chars().count();
        let inserted = change.inserted.chars().count();
        if pos >= change.start + removed {
            out = out + inserted - removed;
        } else if pos > change.start {
            out = out - (pos - change.start) + inserted;
        }
    }
    out
}

/// 下载 `url`，与预览共用下载缓存；测试中不联网，只读缓存。
#[allow(clippy::disallowed_methods, reason = "只访问本机：图片缓存在本机")]
fn fetch(url: &str) -> Option<(Vec<u8>, &'static str)> {
    let cached = image_path(None, url, true)?;
    if !cfg!(test) || cached.is_file() {
        download(url, &cached).ok()?;
    }
    let bytes = std::fs::read(&cached).ok()?;
    let ext = image_extension(&bytes)?;
    Some((bytes, ext))
}
