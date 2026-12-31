//! 知乎阅读：首页推荐、搜索、问题、回答和专栏文章在只读阅读标签中显示，可以收藏到工作区，
//! 也可以给回答投票、看评论、发评论。
//!
//! 内容在后台取回（见 [`api`]），排成 Markdown 显示（见 [`page`]）。知乎标签中点到的知乎链接在
//! 新的知乎标签中打开；页面中的操作（下一页、收藏、展开、投票、评论）是 [`page::SCHEME`] 开头的
//! 链接。操作改变页面时按同一个文档 id 重排，预览按 id 记住的滚动位置保留，不会跳动。

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};

use plinth_editor::Reading;
use plinth_i18n::t;

use super::*;

mod api;
mod page;
#[cfg(test)]
mod tests;

use api::{Kind, Page, Target};

/// 收藏到工作区中的这个目录：回答放在以问题命名的子目录，专栏文章放在以专栏命名的子目录，
/// 图片放在笔记旁的 `assets/<编号>/`。
const FOLDER: &str = "知乎";

type Fetched = (DocumentId, Target, Result<Page, String>);
type Saved = Result<PathBuf, String>;
/// 提前取回的下一页：标签、这一页的地址、结果。
type Prefetched = (DocumentId, String, Result<Page, String>);

/// 后台完成的投票、评论请求；`key` 见 [`page::key`]。
enum Done {
    Voted {
        doc: DocumentId,
        key: String,
        result: Result<(i64, i64), String>,
    },
    Comments {
        doc: DocumentId,
        key: String,
        /// 是下一页，接在已有评论后面。
        more: bool,
        result: Result<api::Comments, String>,
    },
    Replies {
        doc: DocumentId,
        key: String,
        comment: String,
        /// 是下一页，接在已取回的楼中楼后面。
        more: bool,
        result: Result<api::Comments, String>,
    },
    Posted {
        doc: DocumentId,
        key: String,
        result: Result<(), String>,
    },
    /// 给评论 `comment` 点赞（`liked`）或取消；页面上已先改好，失败时改回去。
    Liked {
        doc: DocumentId,
        key: String,
        comment: String,
        liked: bool,
        result: Result<(), String>,
    },
    /// 收藏整个专栏 `column` 的进度。
    SavingAll {
        column: String,
        done: usize,
        total: usize,
    },
    /// 收藏整个专栏结束（存完、停止或中途失败）。
    SavedAll {
        column: String,
        root: PathBuf,
        folder: PathBuf,
        outcome: ColumnSaved,
    },
    /// 取视频文件地址：成功时在浏览器中打开文件，失败时打开原链接 `link`。
    Video {
        link: String,
        result: Result<String, String>,
    },
}

/// 一个知乎标签显示的内容。
struct Tab {
    target: Target,
    /// 已取回的一页；正在取回或失败时为 `None`。
    page: Option<Page>,
    /// 当前这一页的地址：第一页为 `None`，翻页后为上一页给出的下一页地址；重试时沿用。
    at: Option<String>,
    /// 展开的全文、打开的评论；取回新的一页时清空。
    view: page::View,
    /// 首页推荐提前取回的下一页。
    prefetch: Option<Prefetch>,
}

struct Prefetch {
    /// 下一页的地址。
    at: String,
    /// 取回的结果；还在取时为 `None`。
    page: Option<Result<Page, String>>,
    /// 点了「下一页」时还没取回：取回后直接显示。
    wanted: bool,
}

/// 正在后台收藏的专栏。
#[derive(Default)]
struct ColumnSaving {
    done: usize,
    total: usize,
    stop: Arc<AtomicBool>,
}

impl ColumnSaving {
    fn view(&self) -> page::Saving {
        if self.stop.load(Ordering::Relaxed) {
            page::Saving::Stopping
        } else {
            page::Saving::Running {
                done: self.done,
                total: self.total,
            }
        }
    }
}

/// 收藏整个专栏的结果。
#[derive(Debug, Default, PartialEq, Eq)]
struct ColumnSaved {
    saved: usize,
    /// 以前收藏过、这次没动的。
    kept: usize,
    /// 专栏标称的篇数中知乎没有给出正文的；没有走完全部时为 0。
    missing: usize,
    stopped: bool,
    /// 中途失败的原因；之前存下的仍在。
    error: Option<String>,
}

/// 知乎阅读在一个窗口中的状态。
pub(crate) struct Zhihu {
    tabs: HashMap<DocumentId, Tab>,
    fetched: (mpsc::Sender<Fetched>, mpsc::Receiver<Fetched>),
    prefetched: (mpsc::Sender<Prefetched>, mpsc::Receiver<Prefetched>),
    saved: (mpsc::Sender<Saved>, mpsc::Receiver<Saved>),
    done: (mpsc::Sender<Done>, mpsc::Receiver<Done>),
    /// 正在收藏的专栏，键为专栏 id；关掉标签后继续收藏。
    saving: HashMap<String, ColumnSaving>,
    /// 最近关掉的、取回过内容的推荐页；留空回车再打开知乎时原样恢复。
    closed: Option<Closed>,
    /// 首页推荐中出现过的条目，之后的推荐不再显示。
    seen: Seen,
    /// 本窗口打开过知乎：退出时才写缓存，免得没开过知乎的窗口把别的窗口留下的缓存清掉。
    touched: bool,
}

/// 退出时写下、启动时读回的知乎标签缓存（`~/.config/zhihu/session.json`）。
#[derive(serde::Serialize, serde::Deserialize, Default)]
struct Cached {
    /// 打开着的知乎标签，按标签栏中的顺序。
    tabs: Vec<CachedTab>,
    /// 最近关掉的推荐页。
    closed: Option<CachedTab>,
}

/// 首页推荐中最多记住多少条出现过的；更早的忘掉，可能再被推荐。
const SEEN_LIMIT: usize = 5000;

/// 首页推荐中出现过的条目（[`page::key`]），记在 `file` 中（每行一条，先出现的在前），
/// 第一次用到时读入；多个窗口共用这个文件，写之前先并入文件中别的窗口记下的。
#[derive(Default)]
struct Seen {
    file: Option<PathBuf>,
    loaded: bool,
    order: VecDeque<String>,
    keys: HashSet<String>,
}

impl Seen {
    fn new(file: Option<PathBuf>) -> Self {
        Self {
            file,
            ..Self::default()
        }
    }

    fn contains(&self, item: &api::Item) -> bool {
        self.keys.contains(&page::key(item.kind, &item.id))
    }

    fn insert(&mut self, key: String) {
        if self.keys.insert(key.clone()) {
            self.order.push_back(key);
        }
        while self.order.len() > SEEN_LIMIT {
            if let Some(old) = self.order.pop_front() {
                self.keys.remove(&old);
            }
        }
    }

    /// 并入文件中记下的。
    fn load(&mut self) {
        self.loaded = true;
        let Some(file) = &self.file else {
            return;
        };
        match plinth_backend::fs::read_to_string(file) {
            Ok(text) => {
                for key in text.lines().filter(|l| !l.is_empty()) {
                    self.insert(key.to_owned());
                }
            }
            Err(e) if plinth_backend::fs::is_absent(&e) => {}
            Err(e) => eprintln!("plinth: zhihu: failed to read {}: {e}", file.display()),
        }
    }

    fn ensure_loaded(&mut self) {
        if !self.loaded {
            self.load();
        }
    }

    /// 记下 `keys` 并写回文件；写之前应先 [`Seen::load`]，免得盖掉别的窗口记下的。
    fn record(&mut self, keys: impl IntoIterator<Item = String>) {
        for key in keys {
            self.insert(key);
        }
        let Some(file) = &self.file else {
            return;
        };
        let mut text = String::new();
        for key in &self.order {
            text.push_str(key);
            text.push('\n');
        }
        let written = file
            .parent()
            .map_or(Ok(()), plinth_backend::fs::create_dir_all)
            .and_then(|()| plinth_backend::fs::write(file, text));
        if let Err(e) = written {
            eprintln!("plinth: zhihu: failed to save {}: {e}", file.display());
        }
    }

    /// 给后台取回用的副本：判断条目是否出现过。
    fn snapshot(&self) -> impl Fn(&api::Item) -> bool + Send + 'static {
        let keys = self.keys.clone();
        move |item| keys.contains(&page::key(item.kind, &item.id))
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
struct CachedTab {
    target: Target,
    page: Page,
    at: Option<String>,
    title: String,
    scroll: f32,
    expanded: Vec<String>,
}

/// 关掉的知乎标签：内容、标签标题和滚动位置。
struct Closed {
    tab: Tab,
    title: String,
    scroll: f32,
}

impl Default for Zhihu {
    fn default() -> Self {
        Self {
            tabs: HashMap::new(),
            fetched: mpsc::channel(),
            prefetched: mpsc::channel(),
            saved: mpsc::channel(),
            done: mpsc::channel(),
            saving: HashMap::new(),
            closed: None,
            seen: Seen::new(zhihu_file("seen.txt")),
            touched: false,
        }
    }
}

/// 评论输入条在写什么：标签 `doc` 中 `key`（[`page::key`]）的评论，`reply` 为回复的（评论 id，
/// 作者）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommentDraft {
    pub doc: DocumentId,
    pub key: String,
    pub reply: Option<(String, String)>,
}

impl App {
    /// 打开知乎输入条：留空打开首页推荐，粘贴链接打开对应内容，其余按关键词搜索。
    pub(in crate::app) fn open_zhihu_prompt(&mut self) {
        self.open_prompt(PromptKind::Zhihu, TextField::default());
    }

    /// 处理知乎输入条中的回车。
    ///
    /// 留空回车时，有关掉的推荐页就原样恢复它，否则打开新的首页推荐。
    pub(in crate::app) fn submit_zhihu(&mut self, input: &str) {
        let target = Target::from_input(input);
        if target == Target::Recommend
            && let Some(closed) = self.zhihu.closed.take()
        {
            self.restore_zhihu(closed);
            return;
        }
        self.open_zhihu(target);
    }

    /// 关掉标签 `id` 时调用：是取回过内容的推荐页就留下来，供再打开时恢复。
    pub(in crate::app) fn stash_zhihu(&mut self, id: DocumentId) {
        let Some(tab) = self.zhihu.tabs.remove(&id) else {
            return;
        };
        // 只留推荐页：留空回车打开的是推荐，关掉的回答、问题、搜索不该顶替它。
        if tab.page.is_none() || tab.target != Target::Recommend {
            return;
        }
        let title = (self.editor.documents.iter())
            .find(|d| d.id == id)
            .and_then(|d| d.title.clone())
            .unwrap_or_else(|| t!("zhihu-title").to_owned());
        let scroll = self.preview.markdown.scroll_of(id).unwrap_or(0.0);
        self.zhihu.closed = Some(Closed { tab, title, scroll });
    }

    /// 在新的阅读标签中恢复关掉的知乎标签：内容、展开和评论、滚动位置都照旧，不重新取回。
    fn restore_zhihu(&mut self, closed: Closed) {
        self.zhihu.touched = true;
        let Closed {
            mut tab,
            title,
            scroll,
        } = closed;
        let Some(page) = &tab.page else {
            return;
        };
        // 关掉时还在取回的评论，结果按旧标签送回会被丢掉：当作没在取。
        for open in tab.view.comments.values_mut() {
            open.loading = false;
            for replies in open.replies.values_mut() {
                replies.loading = false;
            }
        }
        let text = page::render(page, &tab.view);
        // 还在取的下一页按旧标签送回，会被丢掉；从缓存恢复的没有取过：都重新取。
        let refetch = tab.prefetch.as_ref().is_none_or(|p| p.page.is_none());
        if refetch {
            tab.prefetch = None;
        }
        let index = self.open_zhihu_tab(&title, Reading::Ready(text.into()));
        let id = self.editor.documents[index].id;
        self.preview.markdown.preset_scroll(id, scroll);
        self.zhihu.tabs.insert(id, tab);
        if refetch {
            self.prefetch_zhihu(id);
        }
        self.activate_tab(index);
    }

    /// 在新的阅读标签中打开 `target`，在后台取回内容。
    fn open_zhihu(&mut self, target: Target) {
        self.zhihu.touched = true;
        let documents = &self.editor.documents;
        self.zhihu
            .tabs
            .retain(|id, _| documents.iter().any(|d| d.id == *id));
        let index = self.open_zhihu_tab(t!("zhihu-title"), Reading::Loading);
        let id = self.editor.documents[index].id;
        self.zhihu.tabs.insert(
            id,
            Tab {
                target: target.clone(),
                page: None,
                at: None,
                view: page::View::default(),
                prefetch: None,
            },
        );
        self.activate_tab(index);
        self.fetch_zhihu(id, target, None);
    }

    /// 新开阅读标签显示 `reading`，返回其序号；当前是空标签页时原地替换它，不另开。
    fn open_zhihu_tab(&mut self, title: &str, reading: Reading) -> usize {
        let blank = (self.editor.active())
            .is_some_and(|d| d.reading == Some(Reading::NewTab))
            .then(|| self.replaceable_active_tab())
            .flatten();
        let index = self.editor.open_reading(title, reading);
        let Some((old, _)) = blank else {
            return index;
        };
        let id = self.editor.documents[index].id;
        self.replace_preview_tab(old, index);
        self.editor.index_of(id).unwrap_or(index)
    }

    fn fetch_zhihu(&mut self, id: DocumentId, target: Target, at: Option<String>) {
        let sender = self.zhihu.fetched.0.clone();
        self.zhihu.seen.ensure_loaded();
        let seen = self.zhihu.seen.snapshot();
        self.spawn_blocking_then(UserEvent::Zhihu, move || {
            let result = api::read_cookie()
                .and_then(|cookie| api::fetch(&target, at.as_deref(), seen, &cookie));
            let _ = sender.send((id, target, result));
        });
    }

    /// 在后台带着 Cookie 执行 `work`，结果交给 [`App::poll_zhihu`]。
    fn zhihu_request(
        &mut self,
        work: impl FnOnce(Result<String, String>) -> Done + Send + 'static,
    ) {
        let sender = self.zhihu.done.0.clone();
        self.spawn_blocking_then(UserEvent::Zhihu, move || {
            let _ = sender.send(work(api::read_cookie()));
        });
    }

    /// 收取后台取回的知乎内容、收藏、投票和评论结果。
    pub(in crate::app) fn poll_zhihu(&mut self) {
        while let Ok((id, target, result)) = self.zhihu.fetched.1.try_recv() {
            if self.zhihu.tabs.get(&id).is_some_and(|t| t.target == target) {
                self.show_zhihu_page(id, result);
            }
        }
        while let Ok((id, at, result)) = self.zhihu.prefetched.1.try_recv() {
            let Some(prefetch) = (self.zhihu.tabs.get_mut(&id))
                .and_then(|tab| tab.prefetch.as_mut())
                .filter(|p| p.at == at)
            else {
                continue;
            };
            if prefetch.wanted {
                self.show_zhihu_page(id, result);
            } else {
                prefetch.page = Some(result);
            }
        }
        while let Ok(saved) = self.zhihu.saved.1.try_recv() {
            match saved {
                Ok(path) => {
                    let shown = plinth_editor::display_path(&path, self.editor.root());
                    if let Some(ws) = self.editor.workspace.as_mut() {
                        ws.refresh();
                    }
                    if let Some(root) = self.editor.root().filter(|r| path.starts_with(r)) {
                        self.auto_sync_git(root.to_path_buf());
                        // 下载图片期间可能已去别处输入，此时切换标签会把按键送进新打开的笔记。
                        if self.active_zhihu().is_some() && self.focus != Focus::Prompt {
                            self.open_file_with(&path, false, true);
                        }
                    }
                    self.flash(t!("zhihu-saved", path = shown));
                }
                Err(error) => self.notify(NoticeKind::Error, error),
            }
        }
        while let Ok(done) = self.zhihu.done.1.try_recv() {
            self.zhihu_done(done);
        }
        self.request_redraw();
    }

    fn zhihu_done(&mut self, done: Done) {
        match done {
            Done::Voted { doc, key, result } => match result {
                Ok((voting, voteup)) => {
                    let item = self.zhihu.tabs.get_mut(&doc).and_then(|tab| {
                        let (kind, id) = page::parse_key(&key)?;
                        tab.page.as_mut()?.find_mut(kind, id)
                    });
                    if let Some(item) = item {
                        item.voting = voting;
                        item.voteup = voteup;
                    }
                    self.rerender_zhihu(doc);
                }
                Err(error) => {
                    self.notify(NoticeKind::Error, t!("zhihu-vote-failed", error = error));
                }
            },
            Done::Comments {
                doc,
                key,
                more,
                result,
            } => {
                let Some(open) = self
                    .zhihu
                    .tabs
                    .get_mut(&doc)
                    .and_then(|tab| tab.view.comments.get_mut(&key))
                else {
                    // 取回前已收起。
                    return;
                };
                open.loading = false;
                match result {
                    Ok(page) if more => {
                        open.comments.items.extend(page.items);
                        open.comments.next = page.next;
                        open.error = None;
                    }
                    Ok(page) => {
                        open.comments = page;
                        open.error = None;
                        open.replies.clear();
                    }
                    Err(error) => open.error = Some(error),
                }
                self.rerender_zhihu(doc);
            }
            Done::Replies {
                doc,
                key,
                comment,
                more,
                result,
            } => {
                let Some(open) = self
                    .zhihu
                    .tabs
                    .get_mut(&doc)
                    .and_then(|tab| tab.view.comments.get_mut(&key))
                else {
                    return;
                };
                let Some(state) = open.replies.get_mut(&comment) else {
                    // 取回前评论已重新加载。
                    return;
                };
                state.loading = false;
                match result {
                    Ok(page) => {
                        if let Some(target) =
                            open.comments.items.iter_mut().find(|c| c.id == comment)
                        {
                            if more {
                                target.replies.extend(page.items);
                            } else {
                                target.replies = page.items;
                            }
                        }
                        state.fetched = true;
                        state.next = page.next;
                        state.error = None;
                    }
                    Err(error) => state.error = Some(error),
                }
                self.rerender_zhihu(doc);
            }
            Done::Liked {
                doc,
                key,
                comment,
                liked,
                result: Err(error),
            } => {
                self.notify(NoticeKind::Error, t!("zhihu-like-failed", error = error));
                if self.toggle_comment_like(doc, &key, &comment, !liked) {
                    self.rerender_zhihu(doc);
                }
            }
            Done::Liked { .. } => {}
            Done::SavingAll {
                column,
                done,
                total,
            } => {
                if let Some(saving) = self.zhihu.saving.get_mut(&column) {
                    saving.done = done;
                    saving.total = total;
                }
                self.rerender_column(&column);
            }
            Done::SavedAll {
                column,
                root,
                folder,
                outcome,
            } => {
                self.zhihu.saving.remove(&column);
                self.rerender_column(&column);
                self.column_saved(&root, &folder, outcome);
            }
            Done::Video { link, result } => {
                let url = match result {
                    Ok(url) => url,
                    Err(error) => {
                        self.notify(NoticeKind::Error, t!("zhihu-video-failed", error = error));
                        link
                    }
                };
                if let Err(e) = crate::system::open_url(&url) {
                    self.flash(t!(
                        "preview-markdown-link-open-failed",
                        error = e.to_string()
                    ));
                }
            }
            Done::Posted { doc, key, result } => match result {
                Ok(()) => {
                    self.flash(t!("zhihu-comment-posted"));
                    let count = self.zhihu.tabs.get_mut(&doc).and_then(|tab| {
                        let (kind, id) = page::parse_key(&key)?;
                        tab.page.as_mut()?.find_mut(kind, id)
                    });
                    if let Some(item) = count {
                        item.comments += 1;
                    }
                    // 重新取回第一页，新评论出现在里面。
                    self.load_comments(doc, &key, false);
                }
                Err(error) => {
                    self.notify(NoticeKind::Error, t!("zhihu-comment-failed", error = error));
                }
            },
        }
    }

    /// 在标签 `id` 中显示取回的一页（或失败说明），清掉展开和评论；是首页推荐且有下一页时
    /// 提前取回下一页。
    fn show_zhihu_page(&mut self, id: DocumentId, mut result: Result<Page, String>) {
        let Some(tab) = self.zhihu.tabs.get_mut(&id) else {
            return;
        };
        // 后台取回时用的是当时的副本，期间别的推荐标签显示过的这里再滤一次。
        if let Ok(Page::Recommend { items, .. }) = &mut result {
            let seen = &mut self.zhihu.seen;
            seen.load();
            items.retain(|item| !seen.contains(item));
            seen.record(items.iter().map(|item| page::key(item.kind, &item.id)));
        }
        tab.view = page::View {
            saving: column_saving(&self.zhihu.saving, &tab.target),
            ..Default::default()
        };
        tab.prefetch = None;
        let text = match &result {
            Ok(page) => page::render(page, &tab.view),
            Err(error) => page::failure(&tab.target, error),
        };
        let title = result.as_ref().ok().map(page::title);
        tab.page = result.ok();
        if !self.editor.update_reading(id, Reading::Ready(text.into())) {
            self.zhihu.tabs.remove(&id);
            return;
        }
        // 新的一页（翻页、刷新）从页首看起。
        self.preview.markdown.preset_scroll(id, 0.0);
        if let Some(title) = title.filter(|t| !t.is_empty())
            && let Some(doc) = self.editor.documents.iter_mut().find(|d| d.id == id)
        {
            doc.title = Some(title);
        }
        self.prefetch_zhihu(id);
        self.relayout();
    }

    /// 标签 `id` 是首页推荐且有下一页时，在后台提前取回下一页。
    fn prefetch_zhihu(&mut self, id: DocumentId) {
        let Some(tab) = self.zhihu.tabs.get_mut(&id) else {
            return;
        };
        if tab.target != Target::Recommend {
            return;
        }
        let Some(at) = tab.page.as_ref().and_then(Page::next).map(str::to_owned) else {
            return;
        };
        tab.prefetch = Some(Prefetch {
            at: at.clone(),
            page: None,
            wanted: false,
        });
        let sender = self.zhihu.prefetched.0.clone();
        self.zhihu.seen.ensure_loaded();
        let seen = self.zhihu.seen.snapshot();
        self.spawn_blocking_then(UserEvent::Zhihu, move || {
            let result = api::read_cookie()
                .and_then(|cookie| api::fetch(&Target::Recommend, Some(&at), seen, &cookie));
            let _ = sender.send((id, at, result));
        });
    }

    /// 按当前状态重排标签 `doc`。
    fn rerender_zhihu(&mut self, doc: DocumentId) {
        let Some(tab) = self.zhihu.tabs.get_mut(&doc) else {
            return;
        };
        tab.view.saving = column_saving(&self.zhihu.saving, &tab.target);
        let Some(page) = &tab.page else {
            return;
        };
        let text = page::render(page, &tab.view);
        if !self.editor.update_reading(doc, Reading::Ready(text.into())) {
            self.zhihu.tabs.remove(&doc);
            return;
        }
        self.relayout();
        self.request_redraw();
    }

    /// 在后台取回 `key` 的评论：`more` 时取下一页接在后面，否则从第一页重新取。
    fn load_comments(&mut self, doc: DocumentId, key: &str, more: bool) {
        let Some((kind, id)) = page::parse_key(key) else {
            return;
        };
        let Some(tab) = self.zhihu.tabs.get_mut(&doc) else {
            return;
        };
        let open = tab.view.comments.entry(key.to_owned()).or_default();
        if open.loading {
            return;
        }
        let next = if more {
            match open.comments.next.clone() {
                Some(next) => Some(next),
                // 第一页就失败了，重试仍取第一页。
                None if open.error.is_some() => None,
                None => return,
            }
        } else {
            None
        };
        let more = next.is_some();
        open.loading = true;
        open.error = None;
        let (key, id) = (key.to_owned(), id.to_owned());
        self.zhihu_request(move |cookie| {
            let result =
                cookie.and_then(|cookie| api::comments(kind, &id, next.as_deref(), &cookie));
            Done::Comments {
                doc,
                key,
                more,
                result,
            }
        });
        self.rerender_zhihu(doc);
    }

    /// 把 `key` 下评论 `comment` 的点赞状态改成 `liked`，赞数随之加减；状态已是 `liked` 或
    /// 找不到评论时不动，返回是否改了。
    fn toggle_comment_like(
        &mut self,
        doc: DocumentId,
        key: &str,
        comment: &str,
        liked: bool,
    ) -> bool {
        let Some(c) = self
            .zhihu
            .tabs
            .get_mut(&doc)
            .and_then(|tab| tab.view.comments.get_mut(key))
            .and_then(|open| open.comments.find_mut(comment))
            .filter(|c| c.liked != liked)
        else {
            return false;
        };
        c.liked = liked;
        c.likes = (c.likes + if liked { 1 } else { -1 }).max(0);
        true
    }

    /// 在后台取回 `key` 下评论 `comment` 的楼中楼：取回过且有下一页时取下一页接在后面，否则取第一页。
    fn load_replies(&mut self, doc: DocumentId, key: &str, comment: &str) {
        let Some(open) = self
            .zhihu
            .tabs
            .get_mut(&doc)
            .and_then(|tab| tab.view.comments.get_mut(key))
        else {
            return;
        };
        let state = open.replies.entry(comment.to_owned()).or_default();
        if state.loading {
            return;
        }
        let next = if state.fetched {
            state.next.clone()
        } else {
            None
        };
        if state.fetched && next.is_none() && state.error.is_none() {
            return;
        }
        let more = next.is_some();
        state.loading = true;
        state.error = None;
        let (key, comment) = (key.to_owned(), comment.to_owned());
        self.zhihu_request(move |cookie| {
            let result = cookie.and_then(|cookie| api::replies(&comment, next.as_deref(), &cookie));
            Done::Replies {
                doc,
                key,
                comment,
                more,
                result,
            }
        });
        self.rerender_zhihu(doc);
    }

    /// 退出前把知乎标签（内容、翻到的页、展开的全文、滚动位置）和最近关掉的那个写进缓存，
    /// 下次启动时由 [`App::restore_zhihu_session`] 原样打开，不重新取回。
    pub(in crate::app) fn save_zhihu_session(&mut self) {
        if !self.zhihu.touched {
            return;
        }
        if let Some(path) = session_file() {
            self.write_zhihu_cache(&path);
        }
    }

    fn write_zhihu_cache(&self, path: &Path) {
        let saved_tab = |tab: &Tab, title: String, scroll: f32| {
            Some(CachedTab {
                target: tab.target.clone(),
                page: tab.page.clone()?,
                at: tab.at.clone(),
                title,
                scroll,
                expanded: tab.view.expanded.iter().cloned().collect(),
            })
        };
        let mut saved = Cached::default();
        for doc in &self.editor.documents {
            let Some(tab) = self.zhihu.tabs.get(&doc.id) else {
                continue;
            };
            let title = doc.title.clone().unwrap_or_default();
            let scroll = self.preview.markdown.scroll_of(doc.id).unwrap_or(0.0);
            saved.tabs.extend(saved_tab(tab, title, scroll));
        }
        saved.closed =
            (self.zhihu.closed.as_ref()).and_then(|c| saved_tab(&c.tab, c.title.clone(), c.scroll));
        let written = serde_json::to_vec(&saved)
            .map_err(std::io::Error::other)
            .and_then(|bytes| {
                if let Some(dir) = path.parent() {
                    plinth_backend::fs::create_dir_all(dir)?;
                }
                plinth_backend::fs::write(path, bytes)
            });
        if let Err(error) = written {
            eprintln!("plinth: zhihu: failed to save {}: {error}", path.display());
        }
    }

    /// 启动时打开上次退出时的知乎标签（见 [`App::save_zhihu_session`]），不切换当前标签。
    pub(crate) fn restore_zhihu_session(&mut self) {
        if let Some(path) = session_file() {
            self.read_zhihu_cache(&path);
        }
    }

    fn read_zhihu_cache(&mut self, path: &Path) {
        let Ok(bytes) = plinth_backend::fs::read(path) else {
            return;
        };
        let saved: Cached = match serde_json::from_slice(&bytes) {
            Ok(saved) => saved,
            Err(error) => {
                eprintln!(
                    "plinth: zhihu: ignoring unreadable {}: {error}",
                    path.display()
                );
                return;
            }
        };
        let active = self.editor.active().map(|d| d.id);
        for saved_tab in saved.tabs {
            self.restore_zhihu(closed_from(saved_tab));
        }
        if let Some(index) = active.and_then(|id| self.editor.index_of(id)) {
            self.activate_tab(index);
        }
        self.zhihu.closed = (saved.closed)
            .filter(|c| c.target == Target::Recommend)
            .map(closed_from);
        self.zhihu.touched = true;
    }

    /// 当前标签是不是知乎标签。
    fn active_zhihu(&self) -> Option<DocumentId> {
        let id = self.editor.active()?.id;
        self.zhihu.tabs.contains_key(&id).then_some(id)
    }

    /// 处理预览中点到的链接：知乎标签中的操作链接和知乎内容链接由这里处理，返回是否已处理。
    pub(in crate::app) fn zhihu_link(&mut self, url: &str) -> bool {
        // 收藏的笔记里也有视频链接，不限于知乎标签。
        if let Some(video) = api::video_id(url) {
            self.play_zhihu_video(url.to_owned(), video.to_owned());
            return true;
        }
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

    fn play_zhihu_video(&mut self, link: String, video: String) {
        self.flash(t!("zhihu-video-opening"));
        let sender = self.zhihu.done.0.clone();
        self.spawn_blocking_then(UserEvent::Zhihu, move || {
            let result = api::video_url(&video);
            let _ = sender.send(Done::Video { link, result });
        });
    }

    fn zhihu_op(&mut self, id: DocumentId, op: &str) {
        let Some(tab) = self.zhihu.tabs.get_mut(&id) else {
            return;
        };
        let target = tab.target.clone();
        let (verb, rest) = op.split_once('/').unwrap_or((op, ""));
        match verb {
            "next" => {
                let Some(next) = tab.page.as_ref().and_then(Page::next).map(str::to_owned) else {
                    return;
                };
                tab.at = Some(next.clone());
                // 提前取回过的直接用；还在取就等它；取失败了重新取。
                let ready = match tab.prefetch.as_mut().filter(|p| p.at == next) {
                    Some(p) if matches!(p.page, Some(Ok(_))) => p.page.take(),
                    Some(p) if p.page.is_none() => {
                        p.wanted = true;
                        self.editor.update_reading(id, Reading::Loading);
                        return;
                    }
                    _ => None,
                };
                if let Some(result) = ready {
                    self.show_zhihu_page(id, result);
                    return;
                }
                self.editor.update_reading(id, Reading::Loading);
                self.fetch_zhihu(id, target, Some(next));
            }
            "reload" => {
                let at = tab.at.clone();
                self.editor.update_reading(id, Reading::Loading);
                self.fetch_zhihu(id, target, at);
            }
            "expand" => {
                tab.view.expanded.insert(rest.to_owned());
                self.rerender_zhihu(id);
            }
            "fold" => {
                tab.view.expanded.remove(rest);
                self.rerender_zhihu(id);
            }
            "comments" => {
                if tab.view.comments.remove(rest).is_some() {
                    self.rerender_zhihu(id);
                } else {
                    self.load_comments(id, rest, false);
                }
            }
            "more-comments" => self.load_comments(id, rest, true),
            "replies" => {
                // `replies/<kind>/<id>/<评论 id>`。
                if let Some((key, comment)) = rest.rsplit_once('/') {
                    let (key, comment) = (key.to_owned(), comment.to_owned());
                    self.load_replies(id, &key, &comment);
                }
            }
            "comment" => {
                // `comment/<kind>/<id>` 或 `comment/<kind>/<id>/<评论 id>`。
                let mut parts = rest.splitn(3, '/');
                let (Some(kind), Some(item)) = (parts.next(), parts.next()) else {
                    return;
                };
                let key = format!("{kind}/{item}");
                let reply = parts.next().map(|cid| {
                    let name = tab
                        .view
                        .comments
                        .get(&key)
                        .and_then(|open| {
                            open.comments
                                .items
                                .iter()
                                .flat_map(|c| std::iter::once(c).chain(&c.replies))
                                .find(|c| c.id == cid)
                        })
                        .map(|c| c.author.clone())
                        .unwrap_or_default();
                    (cid.to_owned(), name)
                });
                let draft = CommentDraft {
                    doc: id,
                    key,
                    reply,
                };
                self.open_prompt(PromptKind::ZhihuComment(draft), TextField::default());
            }
            "like" => {
                // `like/<kind>/<id>/<评论 id>/<1 点赞 | 0 取消>`。
                let mut parts = rest.rsplitn(3, '/');
                let (Some(liked), Some(comment), Some(key)) =
                    (parts.next(), parts.next(), parts.next())
                else {
                    return;
                };
                let liked = liked == "1";
                let (key, comment) = (key.to_owned(), comment.to_owned());
                if !self.toggle_comment_like(id, &key, &comment, liked) {
                    return;
                }
                self.rerender_zhihu(id);
                self.zhihu_request(move |cookie| {
                    let result =
                        cookie.and_then(|cookie| api::like_comment(&comment, liked, &cookie));
                    Done::Liked {
                        doc: id,
                        key,
                        comment,
                        liked,
                        result,
                    }
                });
            }
            "vote" => {
                // `vote/answer/<id>/<投票>`。
                let Some((key, voting)) = rest.rsplit_once('/') else {
                    return;
                };
                let (Some((Kind::Answer, answer)), Ok(voting)) =
                    (page::parse_key(key), voting.parse::<i64>())
                else {
                    return;
                };
                let (key, answer) = (key.to_owned(), answer.to_owned());
                self.zhihu_request(move |cookie| Done::Voted {
                    doc: id,
                    key,
                    result: cookie.and_then(|cookie| api::vote(&answer, voting, &cookie)),
                });
            }
            "save" => {
                let saving = tab.page.as_ref().and_then(|page| {
                    let (kind, item) = page::parse_key(rest)?;
                    Some((page.find(kind, item)?.clone(), page::save_folder(page)))
                });
                if let Some((item, folder)) = saving {
                    self.save_zhihu(item, folder);
                }
            }
            "save-all" => {
                let folder = tab.page.as_ref().map(page::save_folder);
                if let (Target::Column(column), Some(folder)) = (target, folder) {
                    self.save_zhihu_column(column, folder);
                }
            }
            "stop-saving" => {
                if let Target::Column(column) = target
                    && let Some(saving) = self.zhihu.saving.get(&column)
                {
                    saving.stop.store(true, Ordering::Relaxed);
                    self.rerender_column(&column);
                }
            }
            _ => {}
        }
        self.relayout();
        self.request_redraw();
    }

    /// 评论输入条中的回车：在后台发表 `draft` 这条评论。
    pub(in crate::app) fn submit_zhihu_comment(&mut self, draft: CommentDraft, input: &str) {
        let content = input.trim().to_owned();
        if content.is_empty() {
            return;
        }
        let Some((kind, id)) = page::parse_key(&draft.key) else {
            return;
        };
        let id = id.to_owned();
        let CommentDraft { doc, key, reply } = draft;
        self.flash(t!("zhihu-comment-posting"));
        self.zhihu_request(move |cookie| {
            let reply = reply.as_ref().map(|(cid, _)| cid.as_str());
            Done::Posted {
                doc,
                key,
                result: cookie
                    .and_then(|cookie| api::post_comment(kind, &id, reply, &content, &cookie)),
            }
        });
    }

    /// 评论输入条的标题：写评论，或回复某人。
    pub(crate) fn zhihu_comment_title(draft: &CommentDraft) -> String {
        match &draft.reply {
            Some((_, name)) if !name.is_empty() => t!("zhihu-reply-title", name = name.as_str()),
            _ => t!("zhihu-comment-title").to_owned(),
        }
    }

    /// 在后台把 `item` 存为工作区 `知乎/` 中的 Markdown，图片下载到旁边的 `assets/`；有 `sub` 时
    /// 存到 `知乎/<sub>/`，否则回答存到所属问题的目录（见 [`question_folder`]）。
    fn save_zhihu(&mut self, item: api::Item, sub: Option<String>) {
        let Some(root) = self.editor.root().map(Path::to_path_buf) else {
            self.notify(NoticeKind::Warning, t!("zhihu-save-no-workspace"));
            return;
        };
        let saved = today();
        let sender = self.zhihu.saved.0.clone();
        self.flash(t!("zhihu-saving"));
        self.spawn_blocking_then(UserEvent::Zhihu, move || {
            let base = note_folder(&root, sub.as_deref());
            let folder = match (&sub, item.kind, item.question_id.as_deref()) {
                (None, Kind::Answer, Some(question)) if !question.is_empty() => {
                    question_folder(&base, question, &item.title)
                }
                _ => base,
            };
            let _ = sender.send(write_note(&folder, &item, &saved, &api::download));
        });
    }

    /// 把以前直接存在 `知乎/` 下的回答移到所属问题的目录，图片一起移动；子目录中的笔记不动。
    pub(in crate::app) fn group_zhihu_notes(&mut self) {
        let Some(root) = self.editor.root().map(Path::to_path_buf) else {
            self.notify(NoticeKind::Warning, t!("zhihu-save-no-workspace"));
            return;
        };
        // 后台保存完成前移动，保存会在原位置重新写出文件。
        self.wait_for_saves();
        let grouped = group_notes(&root);
        for (from, to) in &grouped.moved {
            self.paths_moved(from, to);
        }
        for error in &grouped.failures {
            self.notify(NoticeKind::Error, error.clone());
        }
        if grouped.notes > 0 {
            let count = grouped.notes.to_string();
            self.notify(NoticeKind::Done, t!("zhihu-grouped", count = count));
        } else if grouped.failures.is_empty() {
            self.notify(NoticeKind::Info, t!("zhihu-group-none"));
        }
        if !grouped.moved.is_empty() {
            self.relink_moved_images(grouped.moved);
            if let Some(ws) = self.editor.workspace.as_mut() {
                ws.refresh();
            }
            self.auto_sync_git(root);
        }
        self.relayout();
        self.request_redraw();
    }

    /// 在后台把专栏 `column` 的全部文章收藏到工作区，位置同 [`App::save_zhihu`]。
    fn save_zhihu_column(&mut self, column: String, sub: Option<String>) {
        if self.zhihu.saving.contains_key(&column) {
            return;
        }
        let Some(root) = self.editor.root().map(Path::to_path_buf) else {
            self.notify(NoticeKind::Warning, t!("zhihu-save-no-workspace"));
            return;
        };
        let saving = ColumnSaving::default();
        let stop = saving.stop.clone();
        self.zhihu.saving.insert(column.clone(), saving);
        self.rerender_column(&column);
        let folder = note_folder(&root, sub.as_deref());
        let saved = today();
        let sender = self.zhihu.done.0.clone();
        let proxy = self.link.proxy.clone();
        self.spawn_blocking_then(UserEvent::Zhihu, move || {
            let outcome = match api::read_cookie() {
                Ok(cookie) => save_column(
                    &folder,
                    &column,
                    &saved,
                    &|url| api::fetch_column_batch(url, &cookie),
                    &api::download,
                    &mut |done, total| {
                        let _ = sender.send(Done::SavingAll {
                            column: column.clone(),
                            done,
                            total,
                        });
                        if let Some(proxy) = &proxy {
                            let _ = proxy.send_event(UserEvent::Zhihu);
                        }
                        !stop.load(Ordering::Relaxed)
                    },
                ),
                Err(error) => ColumnSaved {
                    error: Some(error),
                    ..Default::default()
                },
            };
            let _ = sender.send(Done::SavedAll {
                column,
                root,
                folder,
                outcome,
            });
        });
    }

    /// 重排显示专栏 `column` 的标签，更新收藏进度。
    fn rerender_column(&mut self, column: &str) {
        let docs: Vec<_> = (self.zhihu.tabs.iter())
            .filter(|(_, tab)| matches!(&tab.target, Target::Column(id) if id == column))
            .map(|(doc, _)| *doc)
            .collect();
        for doc in docs {
            self.rerender_zhihu(doc);
        }
    }

    /// 收藏整个专栏结束：说明结果，刷新文件树并同步 Git。
    fn column_saved(&mut self, root: &Path, folder: &Path, outcome: ColumnSaved) {
        let count = outcome.saved.to_string();
        let mut message = if outcome.stopped {
            t!("zhihu-save-all-stopped", count = count)
        } else {
            let path = plinth_editor::display_path(folder, Some(root));
            t!("zhihu-saved-all", count = count, path = path)
        };
        if outcome.kept > 0 {
            message.push_str(&t!(
                "zhihu-saved-all-kept",
                count = outcome.kept.to_string()
            ));
        }
        if outcome.missing > 0 {
            message.push_str(&t!(
                "zhihu-saved-all-missing",
                count = outcome.missing.to_string()
            ));
        }
        match outcome.error {
            Some(error) => self.notify(
                NoticeKind::Error,
                t!(
                    "zhihu-save-all-failed",
                    count = outcome.saved.to_string(),
                    error = error
                ),
            ),
            None => self.notify(NoticeKind::Done, message),
        }
        // 收藏期间可能换了工作区。
        if outcome.saved > 0 && self.editor.root() == Some(root) {
            if let Some(ws) = self.editor.workspace.as_mut() {
                ws.refresh();
            }
            self.auto_sync_git(root.to_path_buf());
        }
    }
}

fn column_saving(saving: &HashMap<String, ColumnSaving>, target: &Target) -> Option<page::Saving> {
    match target {
        Target::Column(id) => saving.get(id).map(ColumnSaving::view),
        _ => None,
    }
}

fn today() -> String {
    let (year, month, day, ..) = crate::system::local_time();
    format!("{year:04}-{month:02}-{day:02}")
}

/// 工作区 `root` 中收藏的目录：`知乎/`，有 `sub` 时为 `知乎/<sub>/`。
fn note_folder(root: &Path, sub: Option<&str>) -> PathBuf {
    let folder = root.join(FOLDER);
    sub.map_or_else(|| folder.clone(), |sub| folder.join(sub))
}

/// `base` 中存放问题 `id` 的回答的目录，以问题标题命名；同名目录里是别的问题的回答时在后面加编号。
fn question_folder(base: &Path, id: &str, title: &str) -> PathBuf {
    let [plain, numbered] = page::question_folder_names(id, title);
    let folder = base.join(plain);
    let mut others = false;
    for note in notes_in(&folder) {
        match plinth_backend::fs::read_to_string(&note)
            .ok()
            .and_then(|text| page::saved_answer(&text))
        {
            Some(answer) if answer.question == id => return folder,
            Some(_) => others = true,
            None => {}
        }
    }
    if others { base.join(numbered) } else { folder }
}

/// 目录 `folder` 中的 Markdown 文件（不含子目录），按名字排序；目录不存在时为空。
fn notes_in(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = plinth_backend::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut notes: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension().is_some_and(|ext| ext == "md") && plinth_backend::fs::is_file(path)
        })
        .collect();
    notes.sort();
    notes
}

/// [`group_notes`] 的结果。
#[derive(Default)]
struct Grouped {
    /// 移动了的笔记和图片目录：原路径和新路径。
    moved: Vec<(PathBuf, PathBuf)>,
    /// 移动了几篇笔记。
    notes: usize,
    failures: Vec<String>,
}

/// 把工作区 `root` 的 `知乎/` 下（不含子目录）的回答连同图片目录移到所属问题的目录。
///
/// 目标位置已有同名文件的留在原处，记入失败说明。
fn group_notes(root: &Path) -> Grouped {
    let base = note_folder(root, None);
    let mut grouped = Grouped::default();
    for note in notes_in(&base) {
        let Some(answer) = plinth_backend::fs::read_to_string(&note)
            .ok()
            .and_then(|text| page::saved_answer(&text))
        else {
            continue;
        };
        let folder = question_folder(&base, &answer.question, &answer.title);
        let mut relocate = |from: &Path, dir: &Path| {
            let result = plinth_backend::fs::create_dir_all(dir)
                .and_then(|()| plinth_editor::move_at(root, from, dir));
            match result {
                Ok(to) => {
                    grouped.moved.push((from.to_path_buf(), to));
                    true
                }
                Err(e) => {
                    grouped.failures.push(t!(
                        "workspace-tree-move-failed",
                        name = plinth_editor::display_name(from),
                        error = e.to_string()
                    ));
                    false
                }
            }
        };
        if !relocate(&note, &folder) {
            continue;
        }
        let images = base.join(format!("assets/{}-{}", Kind::Answer.name(), answer.id));
        if plinth_backend::fs::is_dir(&images) {
            relocate(&images, &folder.join("assets"));
        }
        grouped.notes += 1;
    }
    grouped
}

/// 知乎标签缓存的位置，和 Cookie 放在一起；测试中不读写用户目录。
fn session_file() -> Option<PathBuf> {
    zhihu_file("session.json")
}

/// 与 Cookie 同目录（`~/.config/zhihu/`）的 `name`；测试中没有。
fn zhihu_file(name: &str) -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    Some(api::cookie_file()?.with_file_name(name))
}

fn closed_from(saved: CachedTab) -> Closed {
    Closed {
        tab: Tab {
            target: saved.target,
            page: Some(saved.page),
            at: saved.at,
            view: page::View {
                expanded: saved.expanded.into_iter().collect(),
                ..Default::default()
            },
            prefetch: None,
        },
        title: saved.title,
        scroll: saved.scroll,
    }
}

/// 把专栏 `column` 的文章逐篇存到 `folder`；`fetch` 取回一批列表。
///
/// 已经收藏过的不动：中断后再来一次就接着存，也不会盖掉用户改过的笔记。`progress` 在每篇之前以
/// （已处理, 总数）调用，返回 `false` 时停止。
fn save_column(
    folder: &Path,
    column: &str,
    saved: &str,
    fetch: &dyn Fn(&str) -> Result<serde_json::Value, String>,
    download: &Download<'_>,
    progress: &mut dyn FnMut(usize, usize) -> bool,
) -> ColumnSaved {
    let mut outcome = ColumnSaved::default();
    let mut total = 0;
    let mut visited = HashSet::new();
    let mut next = Some(api::column_start(column));
    while let Some(url) = next.filter(|url| visited.insert(url.clone())) {
        let batch = match fetch(&url) {
            Ok(data) => api::column_batch(&data),
            Err(error) => {
                outcome.error = Some(error);
                return outcome;
            }
        };
        total = total.max(batch.total);
        for item in batch.items.iter().filter(|item| item.content.is_some()) {
            let done = outcome.saved + outcome.kept;
            if !progress(done, total.max(done + 1)) {
                outcome.stopped = true;
                return outcome;
            }
            let Some(stem) = unsaved_stem(folder, item) else {
                outcome.kept += 1;
                continue;
            };
            match write_note_as(folder, &stem, item, saved, download) {
                Ok(_) => outcome.saved += 1,
                Err(error) => {
                    outcome.error = Some(error);
                    return outcome;
                }
            }
        }
        next = batch.next;
    }
    outcome.missing = total.saturating_sub(outcome.saved + outcome.kept);
    outcome
}

/// `item` 在 `folder` 中可用的文件名（不含扩展名），已经收藏过时为 `None`。
/// 名字被另一篇同名的占着时在后面加编号。
fn unsaved_stem(folder: &Path, item: &api::Item) -> Option<String> {
    let stem = page::file_stem(item);
    let numbered = format!("{stem} - {}", item.id);
    let source = format!("source: {}", item.url());
    for stem in [stem, numbered] {
        match plinth_backend::fs::read_to_string(folder.join(format!("{stem}.md"))) {
            Ok(text) if text.lines().any(|line| line == source) => return None,
            Err(e) if plinth_backend::fs::is_absent(&e) => return Some(stem),
            _ => {}
        }
    }
    None
}

/// 取回一张图片。
type Download<'a> = dyn Fn(&str) -> Result<Vec<u8>, String> + Sync + 'a;

/// 一篇笔记的图片同时下载几张。
const DOWNLOADS: usize = 8;

/// 同时下载 `urls`，结果与其一一对应；下载不到的为 `None`。
fn download_all(urls: &[&str], download: &Download<'_>) -> Vec<Option<Vec<u8>>> {
    let next = AtomicUsize::new(0);
    let mut fetched = vec![None; urls.len()];
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..DOWNLOADS.min(urls.len()))
            .map(|_| {
                scope.spawn(|| {
                    let mut got = Vec::new();
                    while let Some((n, url)) = {
                        let n = next.fetch_add(1, Ordering::Relaxed);
                        urls.get(n).map(|url| (n, *url))
                    } {
                        got.push((n, download(url).ok()));
                    }
                    got
                })
            })
            .collect();
        for (n, bytes) in workers.into_iter().filter_map(|w| w.join().ok()).flatten() {
            fetched[n] = bytes;
        }
    });
    fetched
}

/// 把 `item` 写到 `folder/<标题 - 作者>.md`，能下载的图片存到 `folder/assets/<编号>/`
/// 并改为相对路径；下载不到的图片保留网址。已收藏过时覆盖。
pub(crate) fn write_note(
    folder: &Path,
    item: &api::Item,
    saved: &str,
    download: &Download<'_>,
) -> Saved {
    write_note_as(folder, &page::file_stem(item), item, saved, download)
}

/// 同 [`write_note`]，文件名（不含扩展名）为 `stem`。
fn write_note_as(
    folder: &Path,
    stem: &str,
    item: &api::Item,
    saved: &str,
    download: &Download<'_>,
) -> Saved {
    let failed = |e: std::io::Error| t!("zhihu-save-failed", error = e.to_string());
    let mut text = page::note(item, saved);
    let assets = format!("assets/{}-{}", item.kind.name(), item.id);
    let mut replaced = Vec::new();
    let images = page::image_urls(&text);
    let urls: Vec<&str> = images.iter().map(|range| &text[range.clone()]).collect();
    let fetched = download_all(&urls, download);
    for (n, (range, bytes)) in images.into_iter().zip(fetched).enumerate() {
        // 下载不到或拿回的不是图片（如被拦下时返回的 HTML 页面）都保留网址。
        let Some((bytes, ext)) =
            bytes.and_then(|bytes| image_extension(&bytes).map(|ext| (bytes, ext)))
        else {
            continue;
        };
        let name = format!("{}.{ext}", n + 1);
        let dir = folder.join(&assets);
        plinth_backend::fs::create_dir_all(&dir).map_err(failed)?;
        plinth_backend::fs::write(dir.join(&name), &bytes).map_err(failed)?;
        replaced.push((range, format!("{assets}/{name}")));
    }
    for (range, local) in replaced.into_iter().rev() {
        text.replace_range(range, &local);
    }
    plinth_backend::fs::create_dir_all(folder).map_err(failed)?;
    let path = folder.join(format!("{stem}.md"));
    plinth_backend::fs::write(&path, text).map_err(failed)?;
    Ok(path)
}

/// 按文件头判断图片格式；不是认得的图片时为 `None`。
pub(in crate::app) fn image_extension(bytes: &[u8]) -> Option<&'static str> {
    let head = &bytes[..bytes.len().min(256)];
    if head.starts_with(b"\x89PNG") {
        Some("png")
    } else if head.starts_with(b"\xFF\xD8\xFF") {
        Some("jpg")
    } else if head.starts_with(b"GIF8") {
        Some("gif")
    } else if head.starts_with(b"RIFF") && head.get(8..12) == Some(b"WEBP") {
        Some("webp")
    } else if String::from_utf8_lossy(head).contains("<svg") {
        Some("svg")
    } else {
        None
    }
}
