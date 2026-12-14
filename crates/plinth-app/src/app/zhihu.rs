//! 知乎阅读：首页推荐、搜索、问题、回答和专栏文章在只读阅读标签中显示，可以收藏到工作区。
//!
//! 内容在后台取回（见 [`api`]），排成 Markdown 显示（见 [`page`]）。知乎标签中点到的知乎链接在
//! 新的知乎标签中打开；页面中的「下一页」「收藏到本地」是 [`page::SCHEME`] 开头的链接。

use std::collections::HashMap;
use std::sync::mpsc;

use plinth_editor::Reading;
use plinth_i18n::t;

use super::*;

mod api;
mod page;
#[cfg(test)]
mod tests;

use api::{Kind, Page, Target};

/// 收藏到工作区中的这个目录，图片放在其下的 `assets/<编号>/`。
const FOLDER: &str = "知乎";

type Fetched = (DocumentId, Target, Result<Page, String>);
type Saved = Result<PathBuf, String>;

/// 一个知乎标签显示的内容。
struct Tab {
    target: Target,
    /// 已取回的一页；正在取回或失败时为 `None`。
    page: Option<Page>,
    /// 当前这一页的地址：第一页为 `None`，翻页后为上一页给出的下一页地址；重试时沿用。
    at: Option<String>,
}

/// 知乎阅读在一个窗口中的状态。
pub(crate) struct Zhihu {
    tabs: HashMap<DocumentId, Tab>,
    fetched: (mpsc::Sender<Fetched>, mpsc::Receiver<Fetched>),
    saved: (mpsc::Sender<Saved>, mpsc::Receiver<Saved>),
}

impl Default for Zhihu {
    fn default() -> Self {
        Self {
            tabs: HashMap::new(),
            fetched: mpsc::channel(),
            saved: mpsc::channel(),
        }
    }
}

impl App {
    /// 打开知乎输入条：留空打开首页推荐，粘贴链接打开对应内容，其余按关键词搜索。
    pub(in crate::app) fn open_zhihu_prompt(&mut self) {
        self.open_prompt(PromptKind::Zhihu, TextField::default());
    }

    /// 处理知乎输入条中的回车。
    pub(in crate::app) fn submit_zhihu(&mut self, input: &str) {
        self.open_zhihu(Target::from_input(input));
    }

    /// 在新的阅读标签中打开 `target`，在后台取回内容。
    fn open_zhihu(&mut self, target: Target) {
        let documents = &self.editor.documents;
        self.zhihu
            .tabs
            .retain(|id, _| documents.iter().any(|d| d.id == *id));
        let index = self
            .editor
            .open_reading(t!("zhihu-title"), Reading::Loading);
        let id = self.editor.documents[index].id;
        self.zhihu.tabs.insert(
            id,
            Tab {
                target: target.clone(),
                page: None,
                at: None,
            },
        );
        self.activate_tab(index);
        self.fetch_zhihu(id, target, None);
    }

    fn fetch_zhihu(&mut self, id: DocumentId, target: Target, at: Option<String>) {
        let sender = self.zhihu.fetched.0.clone();
        self.spawn_blocking_then(UserEvent::Zhihu, move || {
            let result =
                api::read_cookie().and_then(|cookie| api::fetch(&target, at.as_deref(), &cookie));
            let _ = sender.send((id, target, result));
        });
    }

    /// 收取后台取回的知乎内容和收藏结果。
    pub(in crate::app) fn poll_zhihu(&mut self) {
        while let Ok((id, target, result)) = self.zhihu.fetched.1.try_recv() {
            let Some(tab) = self.zhihu.tabs.get_mut(&id).filter(|t| t.target == target) else {
                continue;
            };
            let text = match &result {
                Ok(page) => page::render(page),
                Err(error) => page::failure(&target, error),
            };
            let title = result.as_ref().ok().map(page::title);
            tab.page = result.ok();
            if !self.editor.update_reading(id, Reading::Ready(text.into())) {
                self.zhihu.tabs.remove(&id);
                continue;
            }
            if let Some(title) = title.filter(|t| !t.is_empty())
                && let Some(doc) = self.editor.documents.iter_mut().find(|d| d.id == id)
            {
                doc.title = Some(title);
            }
            self.relayout();
        }
        while let Ok(saved) = self.zhihu.saved.1.try_recv() {
            match saved {
                Ok(path) => {
                    let shown = plinth_editor::display_path(&path, self.editor.root());
                    self.flash(t!("zhihu-saved", path = shown));
                    if let Some(ws) = self.editor.workspace.as_mut() {
                        ws.refresh();
                    }
                }
                Err(error) => self.notify(NoticeKind::Error, error),
            }
        }
        self.request_redraw();
    }

    /// 当前标签是不是知乎标签。
    fn active_zhihu(&self) -> Option<DocumentId> {
        let id = self.editor.active()?.id;
        self.zhihu.tabs.contains_key(&id).then_some(id)
    }

    /// 处理预览中点到的链接：知乎标签中的操作链接和知乎内容链接由这里处理，返回是否已处理。
    pub(in crate::app) fn zhihu_link(&mut self, url: &str) -> bool {
        let Some(id) = self.active_zhihu() else {
            return false;
        };
        if let Some(op) = url.strip_prefix(page::SCHEME) {
            self.zhihu_op(id, op);
            return true;
        }
        match Target::from_url(url) {
            Some(target) => {
                self.open_zhihu(target);
                true
            }
            None => false,
        }
    }

    fn zhihu_op(&mut self, id: DocumentId, op: &str) {
        let Some(tab) = self.zhihu.tabs.get_mut(&id) else {
            return;
        };
        let target = tab.target.clone();
        match op {
            "next" => {
                let Some(next) = tab.page.as_ref().and_then(Page::next).map(str::to_owned) else {
                    return;
                };
                tab.at = Some(next.clone());
                self.editor.update_reading(id, Reading::Loading);
                self.fetch_zhihu(id, target, Some(next));
            }
            "reload" => {
                let at = tab.at.clone();
                self.editor.update_reading(id, Reading::Loading);
                self.fetch_zhihu(id, target, at);
            }
            _ => {
                let Some((kind, item)) = op.strip_prefix("save/").and_then(|s| s.split_once('/'))
                else {
                    return;
                };
                let kind = match kind {
                    "answer" => Kind::Answer,
                    "article" => Kind::Article,
                    _ => return,
                };
                let item = tab.page.as_ref().and_then(|p| p.find(kind, item)).cloned();
                if let Some(item) = item {
                    self.save_zhihu(item);
                }
            }
        }
        self.relayout();
        self.request_redraw();
    }

    /// 在后台把 `item` 存为工作区 `知乎/` 目录中的 Markdown，图片下载到旁边的 `assets/`。
    fn save_zhihu(&mut self, item: api::Item) {
        let Some(root) = self.editor.root().map(Path::to_path_buf) else {
            self.notify(NoticeKind::Warning, t!("zhihu-save-no-workspace"));
            return;
        };
        let (year, month, day, ..) = crate::system::local_time();
        let saved = format!("{year:04}-{month:02}-{day:02}");
        let sender = self.zhihu.saved.0.clone();
        self.flash(t!("zhihu-saving"));
        self.spawn_blocking_then(UserEvent::Zhihu, move || {
            let _ = sender.send(write_note(
                &root.join(FOLDER),
                &item,
                &saved,
                &api::download,
            ));
        });
    }
}

/// 把 `item` 写到 `folder/<标题 - 作者>.md`，能下载的图片存到 `folder/assets/<编号>/`
/// 并改为相对路径；下载不到的图片保留网址。已收藏过时覆盖。
pub(crate) fn write_note(
    folder: &Path,
    item: &api::Item,
    saved: &str,
    download: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Saved {
    let failed = |e: std::io::Error| t!("zhihu-save-failed", error = e.to_string());
    let mut text = page::note(item, saved);
    let assets = format!("assets/{}-{}", item.kind.name(), item.id);
    let mut replaced = Vec::new();
    for (n, range) in page::image_urls(&text).into_iter().enumerate() {
        let Ok(bytes) = download(&text[range.clone()]) else {
            continue;
        };
        let name = format!("{}.{}", n + 1, image_extension(&bytes));
        let dir = folder.join(&assets);
        plinth_backend::fs::create_dir_all(&dir).map_err(failed)?;
        plinth_backend::fs::write(dir.join(&name), &bytes).map_err(failed)?;
        replaced.push((range, format!("{assets}/{name}")));
    }
    for (range, local) in replaced.into_iter().rev() {
        text.replace_range(range, &local);
    }
    plinth_backend::fs::create_dir_all(folder).map_err(failed)?;
    let path = folder.join(format!("{}.md", page::file_stem(item)));
    plinth_backend::fs::write(&path, text).map_err(failed)?;
    Ok(path)
}

/// 按文件头判断图片格式，认不出时按 JPEG。
fn image_extension(bytes: &[u8]) -> &'static str {
    let head = &bytes[..bytes.len().min(256)];
    if head.starts_with(b"\x89PNG") {
        "png"
    } else if head.starts_with(b"GIF8") {
        "gif"
    } else if head.starts_with(b"RIFF") && head.get(8..12) == Some(b"WEBP") {
        "webp"
    } else if String::from_utf8_lossy(head).contains("<svg") {
        "svg"
    } else {
        "jpg"
    }
}
