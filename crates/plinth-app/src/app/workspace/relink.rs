//! 笔记移动或复制到别的目录后，改写其中图片的相对路径，仍指向原来的图片。
//!
//! 图片随笔记一起移动或复制时，指向它的新位置；改写后也找不到的图片保留原来的写法。

use std::collections::HashSet;
use std::ops::Range;

use plinth_core::{Change, EditKind, Transaction};
use plinth_editor::{Document, paste};
use plinth_i18n::t;
use plinth_preview::markdown::{is_markdown, resize};

use super::*;
use crate::app::preview::markdown::{local_target, percent_decode};

/// 一项移动或复制：原路径和新路径。
pub(in crate::app) type Moved = (PathBuf, PathBuf);

impl App {
    /// 移动了 `moved` 中的各项后改写图片路径：打开的笔记改在文档里（可以撤销），原本没有未保存
    /// 修改的随即保存；没有打开的在后台写回磁盘。
    pub(in crate::app) fn relink_moved_images(&mut self, moved: Vec<Moved>) {
        let mut open = HashSet::new();
        let mut failures = Vec::new();
        let notes: Vec<(DocumentId, PathBuf, bool)> = (self.editor.documents.iter())
            .filter(|doc| !doc.is_pending())
            .filter_map(|doc| Some((doc.id, doc.path.clone()?, doc.is_dirty())))
            .collect();
        for (id, path, dirty) in notes {
            let Some((old, new)) = moved.iter().find_map(|(from, to)| {
                let rest = path.strip_prefix(plinth_editor::canonical_path(to)).ok()?;
                Some((join(from, rest), join(to, rest)))
            }) else {
                continue;
            };
            open.insert(path);
            if !is_markdown(&new) {
                continue;
            }
            let Some(doc) = self.editor.document(id) else {
                continue;
            };
            let changes = image_changes(doc, &old, &new, &moved);
            if changes.is_empty() {
                continue;
            }
            if let Some(reason) = doc.edit_blocked(&Command::Paste(String::new())) {
                failures.push(failure(&new, reason));
                continue;
            }
            self.apply_image_changes(id, changes);
            if !dirty {
                self.write_document_with(id, None, true, false);
            }
        }
        self.images_relinked(failures);

        let job = move || relink_files(&moved, &open);
        match self.link.proxy.clone() {
            Some(proxy) => plinth_editor::background::spawn(move || {
                let failures = job();
                if !failures.is_empty() {
                    let _ = proxy.send_event(UserEvent::ImagesRelinked(failures));
                }
            }),
            None => self.images_relinked(job()),
        }
    }

    /// 提示没能改写图片路径的笔记。
    pub(in crate::app) fn images_relinked(&mut self, failures: Vec<String>) {
        for message in failures {
            self.notify(NoticeKind::Error, message);
        }
    }
}

/// 改写 `moved` 的新路径中各篇笔记的图片路径并写回磁盘，跳过 `open` 中的文件；返回失败的说明。
pub(in crate::app) fn relink_files(moved: &[Moved], open: &HashSet<PathBuf>) -> Vec<String> {
    let mut failures = Vec::new();
    for (from, to) in moved {
        let mut notes = Vec::new();
        collect_notes(to, &mut notes);
        for new in notes {
            if open.contains(&plinth_editor::canonical_path(&new)) {
                continue;
            }
            let old = join(from, new.strip_prefix(to).unwrap_or(Path::new("")));
            // 打不开的文件（无法解码、过大）保持原样。
            let Ok(mut doc) = Document::open(DocumentId(u64::MAX), new.clone()) else {
                continue;
            };
            let changes = image_changes(&doc, &old, &new, moved);
            if changes.is_empty() {
                continue;
            }
            if let Some(reason) = doc.readonly_reason() {
                failures.push(failure(&new, reason));
                continue;
            }
            let at = doc.selection;
            doc.apply(Transaction::new(changes, at, at, EditKind::Other));
            if let Err(e) = doc.save() {
                failures.push(failure(&new, &e.to_string()));
            }
        }
    }
    failures
}

fn failure(note: &Path, error: &str) -> String {
    t!(
        "workspace-tree-relink-failed",
        name = plinth_editor::display_name(note),
        error = error
    )
}

/// `rest` 为空时不加末尾的 `/`。
fn join(base: &Path, rest: &Path) -> PathBuf {
    if rest.as_os_str().is_empty() {
        base.to_path_buf()
    } else {
        base.join(rest)
    }
}

/// 收集 `path`（文件或目录）中的 Markdown 文件，不进入符号链接、隐藏目录和 `node_modules`。
fn collect_notes(path: &Path, out: &mut Vec<PathBuf>) {
    let Ok(meta) = plinth_backend::fs::symlink_metadata(path) else {
        return;
    };
    if meta.is_file() {
        if is_markdown(path) {
            out.push(path.to_path_buf());
        }
    } else if meta.is_dir()
        && let Ok(entries) = plinth_backend::fs::read_dir(path)
    {
        for entry in entries.flatten() {
            let child = entry.path();
            let name = child.file_name().unwrap_or_default().to_string_lossy();
            if !name.starts_with('.') && name != "node_modules" {
                collect_notes(&child, out);
            }
        }
    }
}

/// 笔记 `doc` 从 `old` 到 `new` 后图片路径的修改，按位置从后往前。
fn image_changes(doc: &Document, old: &Path, new: &Path, moved: &[Moved]) -> Vec<Change> {
    let Some(rope) = doc.text().rope() else {
        return Vec::new();
    };
    let text = rope.to_string();
    let mut images = resize::images(&text);
    images.reverse();
    images
        .into_iter()
        .filter_map(|(Range { start, end }, url)| {
            let url = relocated(&url, old, new, moved)?;
            let source = &text[start..end];
            let (at, inserted) = resize::replace_src(source, &url)?;
            Some(Change {
                start: rope.byte_to_char(start + at.start),
                removed: source[at].to_owned(),
                inserted,
            })
        })
        .collect()
}

/// 图片地址 `url` 在笔记从 `old` 到 `new` 后的写法；不是相对路径、不需要改或找不到图片时为 `None`。
fn relocated(url: &str, old: &Path, new: &Path, moved: &[Moved]) -> Option<String> {
    let path_len = url.find(['#', '?']).unwrap_or(url.len());
    let (path, suffix) = url.split_at(path_len);
    if url.contains("://") || Path::new(&percent_decode(path)).is_absolute() {
        return None;
    }
    let before = normalize(&local_target(Some(old), url)?);
    let target = moved
        .iter()
        .find_map(|(from, to)| Some(join(to, before.strip_prefix(from).ok()?)))
        .unwrap_or(before);
    if normalize(&local_target(Some(new), url)?) == target || !plinth_backend::fs::is_file(&target)
    {
        return None;
    }
    // 以文件系统的根为界：不在同一个工作区内也写成相对路径。
    let relative = paste::raw_link_path(new.parent(), target.ancestors().last(), &target);
    Some(encode(&relative) + suffix)
}

/// 转义文件名中会被当作地址语法的字符。
fn encode(path: &str) -> String {
    path.replace('%', "%25")
        .replace('#', "%23")
        .replace('?', "%3F")
}

/// 去掉 `.` 和 `..`：原来的目录可能已经不在，不能交给文件系统解析。
fn normalize(path: &Path) -> PathBuf {
    use std::path::Component;
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            part => out.push(part),
        }
    }
    out
}
