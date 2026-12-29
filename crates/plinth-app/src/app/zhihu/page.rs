//! 把取回的知乎内容排成阅读标签显示的 Markdown，以及收藏到本地的笔记。

use std::collections::{HashMap, HashSet};

use plinth_i18n::t;
use plinth_preview::markdown::convert::destination;
use plinth_preview::markdown::note_links::PLAIN_LINK;

use super::api::{Comment, Comments, Item, Kind, Page, Target};

/// 页面内操作链接的前缀，后接操作：`next`、`reload`；对一篇内容（`<key>` 见 [`key`]）的
/// `save/<key>`、`expand/<key>`、`fold/<key>`、`vote/<key>/<投票>`、`comments/<key>`（展开、收起
/// 评论）、`more-comments/<key>`、`comment/<key>`、`comment/<key>/<评论 id>`（写评论、回复）、
/// `replies/<key>/<评论 id>`（取回楼中楼，第一页或下一页）；对专栏的 `save-all`、`stop-saving`。
pub(crate) const SCHEME: &str = "plinth-zhihu:";

/// 页面上随操作变化的部分：展开了全文、打开了评论的条目（键见 [`key`]）。
#[derive(Debug, Default)]
pub(crate) struct View {
    pub expanded: HashSet<String>,
    pub comments: HashMap<String, CommentsView>,
    /// 正在收藏整个专栏。
    pub saving: Option<Saving>,
}

/// 收藏整个专栏的进度。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Saving {
    /// 第一批还没取回时 `total` 为 0。
    Running { done: usize, total: usize },
    /// 点了停止，等手头这一篇存完。
    Stopping,
}

/// 一篇内容下打开的评论。
#[derive(Debug, Default)]
pub(crate) struct CommentsView {
    pub comments: Comments,
    /// 正在取回（第一页或下一页）。
    pub loading: bool,
    pub error: Option<String>,
    /// 取回过楼中楼的评论，键为评论 id。
    pub replies: HashMap<String, RepliesView>,
}

/// 一条评论单独取回的楼中楼。
#[derive(Debug, Default)]
pub(crate) struct RepliesView {
    /// 取回过至少一页：之后 `Comment::replies` 是取回的内容，不再是评论接口附带的前几条。
    pub fetched: bool,
    pub next: Option<String>,
    pub loading: bool,
    pub error: Option<String>,
}

/// 标签标题。
pub(crate) fn title(page: &Page) -> String {
    match page {
        Page::Recommend { .. } => t!("zhihu-recommend-title").to_owned(),
        Page::Search { query, .. } => t!("zhihu-search-title", query = query.as_str()),
        Page::Question { question, .. } => question.title.clone(),
        Page::Single(item) => item.title.clone(),
        Page::Column { title, .. } => t!("zhihu-column-title", title = title.as_str()),
    }
}

/// 阅读标签中的 Markdown。
pub(crate) fn render(page: &Page, view: &View) -> String {
    let mut out = String::new();
    match page {
        Page::Recommend { items, .. } => {
            out.push_str(&format!("# {}\n\n", t!("zhihu-recommend-title")));
            push_list(&mut out, items, view);
        }
        Page::Search { query, items, .. } => {
            out.push_str(&format!(
                "# {}\n\n",
                inline(&t!("zhihu-search-title", query = query.as_str()))
            ));
            push_list(&mut out, items, view);
        }
        Page::Column { title, items, .. } => {
            out.push_str(&format!(
                "# {}\n\n",
                inline(&t!("zhihu-column-title", title = title.as_str()))
            ));
            if !items.is_empty() {
                out.push_str(&save_all_line(view.saving));
            }
            push_list(&mut out, items, view);
        }
        Page::Question {
            question, answers, ..
        } => {
            out.push_str(&format!("# {}\n\n", inline(&question.title)));
            if question.answers > 0 || question.followers > 0 {
                out.push_str(&format!(
                    "<small>{}</small>\n\n",
                    t!(
                        "zhihu-question-stats",
                        answers = question.answers.to_string(),
                        followers = question.followers.to_string()
                    )
                ));
            }
            let detail = html_to_markdown(&question.detail);
            if !detail.trim().is_empty() {
                out.push_str(detail.trim());
                out.push_str("\n\n");
            }
            if answers.is_empty() {
                out.push_str(&format!("{}\n\n", t!("zhihu-empty")));
            }
            for answer in answers {
                out.push_str("---\n\n");
                out.push_str(&byline(answer, false));
                out.push_str(&html_to_markdown(answer.content.as_deref().unwrap_or("")));
                out.push_str("\n\n");
                out.push_str(&actions(answer, view, None));
            }
        }
        Page::Single(item) => {
            out.push_str(&format!("# {}\n\n", inline(&item.title)));
            // 作者、日期和全部回答放在一行引用里，和正文隔开。
            let mut meta = Vec::new();
            if item.created > 0 {
                meta.push(date(item.created));
            }
            if let (Kind::Answer, Some(q)) = (item.kind, &item.question_id) {
                meta.push(format!(
                    "[{}]({})",
                    t!("zhihu-all-answers"),
                    destination(&format!("https://www.zhihu.com/question/{q}"))
                ));
            }
            let mut line = byline(item, true).trim_end().to_owned();
            if !meta.is_empty() {
                let at = line.len() - "</small>".len();
                line.insert_str(at, &format!(" · {}", meta.join(" · ")));
            }
            out.push_str(&format!("> {line}\n\n"));
            out.push_str(&html_to_markdown(item.content.as_deref().unwrap_or("")));
            out.push_str("\n\n");
            out.push_str(&actions(item, view, None));
        }
    }
    if page.next().is_some() {
        out.push_str(&format!(
            "---\n\n[{}]({SCHEME}next)\n",
            t!("zhihu-next-page")
        ));
    }
    out
}

/// 专栏标题下的一行：「收藏全部」，或收藏的进度和「停止」。
fn save_all_line(saving: Option<Saving>) -> String {
    let line = match saving {
        None => format!("[{}]({SCHEME}save-all)", t!("zhihu-save-all")),
        Some(Saving::Running { total: 0, .. }) => t!("zhihu-saving").to_owned(),
        Some(Saving::Running { done, total }) => format!(
            "{} · [{}]({SCHEME}stop-saving)",
            t!(
                "zhihu-saving-all",
                done = done.to_string(),
                total = total.to_string()
            ),
            t!("zhihu-save-stop")
        ),
        Some(Saving::Stopping) => t!("zhihu-save-stopping").to_owned(),
    };
    format!("<small>{line}</small>\n\n")
}

/// 一篇内容的键：`<kind>/<id>`，用在操作链接和 [`View`] 中。
pub(crate) fn key(kind: Kind, id: &str) -> String {
    format!("{}/{id}", kind.name())
}

/// 从 [`key`] 读回类型和 id。
pub(crate) fn parse_key(key: &str) -> Option<(Kind, &str)> {
    let (kind, id) = key.split_once('/')?;
    let kind = match kind {
        "answer" => Kind::Answer,
        "article" => Kind::Article,
        "question" => Kind::Question,
        _ => return None,
    };
    (!id.is_empty() && !id.contains('/')).then_some((kind, id))
}

/// 回答、文章的列表（推荐、搜索结果、专栏）；空时说明没有内容。
///
/// 带正文的条目在摘要后有「展开全文」，展开后在原处显示全文（列表项内缩进两格）。每项下面是
/// 赞同、评论等操作，打开的评论接在后面。
fn push_list(out: &mut String, items: &[Item], view: &View) {
    if items.is_empty() {
        out.push_str(&format!("{}\n\n", t!("zhihu-empty")));
    }
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push_str("---\n\n");
        }
        out.push_str(&format!(
            "### [{}]({})\n\n",
            inline(&item.title),
            destination(&title_url(item))
        ));
        out.push_str(&byline(item, true));
        let key = key(item.kind, &item.id);
        let expanded = item.content.is_some() && view.expanded.contains(&key);
        let mut body = String::new();
        match &item.content {
            Some(content) if expanded => {
                body.push_str(html_to_markdown(content).trim());
                body.push_str("\n\n");
            }
            // 有正文时点摘要在原处展开全文：素链接，显示成正文的样子。
            Some(_) if !item.excerpt.is_empty() => {
                body.push_str(&format!(
                    "[{}]({PLAIN_LINK}{SCHEME}expand/{key})\n\n",
                    inline(&excerpt(&item.excerpt))
                ));
            }
            _ if !item.excerpt.is_empty() => {
                body.push_str(&format!("{}\n\n", inline(&excerpt(&item.excerpt))));
            }
            _ => {}
        }
        let toggle = item.content.is_some().then_some(expanded);
        body.push_str(&actions(item, view, toggle));
        out.push_str(&body);
    }
}

/// 列表中标题打开的地方：回答打开所在的问题，文章打开文章。
fn title_url(item: &Item) -> String {
    match (item.kind, &item.question_id) {
        (Kind::Answer, Some(q)) => format!("https://www.zhihu.com/question/{q}"),
        _ => item.url(),
    }
}

/// 作者一行：小字的作者名（加粗）、签名，`kind` 时前面带类型标签。
fn byline(item: &Item, kind: bool) -> String {
    let mut parts = Vec::new();
    if kind {
        parts.push(format!(
            "<mark>&nbsp;{}&nbsp;</mark>",
            kind_label(item.kind)
        ));
    }
    parts.push(format!("**{}**", inline(&author_name(item))));
    if let Some(headline) = item.author.as_ref().map(|a| one_line(&a.headline))
        && !headline.is_empty()
    {
        parts.push(inline(&excerpt_to(&headline, HEADLINE)));
    }
    format!("<small>{}</small>\n\n", parts.join(" · "))
}

/// 一篇内容下的操作：`toggle` 为列表项能否展开（`Some(是否已展开)`）时最左边是「展开全文」
/// 或「收起」，接着是赞同、反对（只有回答能投）、评论、日期、收藏；打开了评论时接着是评论。
fn actions(item: &Item, view: &View, toggle: Option<bool>) -> String {
    let key = key(item.kind, &item.id);
    let mut parts = Vec::new();
    match toggle {
        Some(true) => parts.push(format!("[{}]({SCHEME}fold/{key})", t!("zhihu-collapse"))),
        Some(false) => parts.push(format!("[{}]({SCHEME}expand/{key})", t!("zhihu-expand"))),
        None => {}
    }
    let voteup = item.voteup.to_string();
    if item.kind == Kind::Answer {
        // 再点一次已投的那一项是取消（0）。
        let (up, up_to) = if item.voting == 1 {
            (t!("zhihu-voted-up", count = voteup.as_str()), 0)
        } else {
            (t!("zhihu-vote-up", count = voteup.as_str()), 1)
        };
        let (down, down_to) = if item.voting == -1 {
            (t!("zhihu-voted-down"), 0)
        } else {
            (t!("zhihu-vote-down"), -1)
        };
        parts.push(format!("[{up}]({SCHEME}vote/{key}/{up_to})"));
        parts.push(format!("[{down}]({SCHEME}vote/{key}/{down_to})"));
    } else {
        parts.push(t!("zhihu-voteup", count = voteup.as_str()));
    }
    let open = view.comments.get(&key);
    let label = match (open, item.comments) {
        (Some(_), _) => t!("zhihu-comments-fold").to_owned(),
        (None, 0) => t!("zhihu-comment-add").to_owned(),
        (None, n) => t!("zhihu-comments", count = n.to_string()),
    };
    parts.push(format!("[{label}]({SCHEME}comments/{key})"));
    if item.created > 0 {
        parts.push(date(item.created));
    }
    if item.content.is_some() {
        parts.push(format!("[{}]({SCHEME}save/{key})", t!("zhihu-save")));
    }
    let mut out = format!("<small>{}</small>\n\n", parts.join(" · "));
    if let Some(open) = open {
        out.push_str(&comments_block(&key, open));
    }
    out
}

/// 打开的评论：标题行带「写评论」，每条带「回复」，楼中楼缩进一层，后面是「更多评论」。
fn comments_block(key: &str, view: &CommentsView) -> String {
    let c = &view.comments;
    let mut out = format!(
        "**{}** · [{}]({SCHEME}comment/{key})\n\n",
        t!("zhihu-comments", count = c.total.to_string()),
        t!("zhihu-comment-write")
    );
    for comment in &c.items {
        push_comment(&mut out, key, comment, "");
        for reply in &comment.replies {
            push_comment(&mut out, key, reply, "  ");
        }
        if let Some(line) = replies_line(key, comment, view.replies.get(&comment.id)) {
            out.push_str(&format!("  - {line}\n"));
        }
    }
    if !c.items.is_empty() {
        out.push('\n');
    }
    if view.loading {
        out.push_str(&format!("{}\n\n", t!("zhihu-comments-loading")));
    } else if let Some(error) = &view.error {
        out.push_str(&format!(
            "{} · [{}]({SCHEME}more-comments/{key})\n\n",
            inline(error),
            t!("zhihu-retry")
        ));
    } else if c.next.is_some() {
        out.push_str(&format!(
            "[{}]({SCHEME}more-comments/{key})\n\n",
            t!("zhihu-comments-more")
        ));
    } else if c.items.is_empty() {
        out.push_str(&format!("{}\n\n", t!("zhihu-comments-empty")));
    }
    out
}

/// 楼中楼下面的一行：没取回过且还有没带回的是「共 N 条回复」，取回过且有下一页是「更多回复」，
/// 以及取回中、失败重试；都不需要时为 `None`。
fn replies_line(key: &str, comment: &Comment, view: Option<&RepliesView>) -> Option<String> {
    let link = format!("{SCHEME}replies/{key}/{}", comment.id);
    match view {
        Some(v) if v.loading => Some(t!("zhihu-replies-loading").to_owned()),
        Some(v) if v.error.is_some() => Some(format!(
            "{} · [{}]({link})",
            inline(v.error.as_deref().unwrap_or_default()),
            t!("zhihu-retry")
        )),
        Some(v) if v.fetched => v
            .next
            .is_some()
            .then(|| format!("[{}]({link})", t!("zhihu-replies-more"))),
        _ => (comment.reply_count > comment.replies.len() as i64).then(|| {
            let label = t!(
                "zhihu-comment-more-replies",
                count = comment.reply_count.to_string()
            );
            format!("[{label}]({link})")
        }),
    }
}

/// 一条评论：作者（楼中楼带回复对象）、点赞、日期、「回复」，下一行是内容。
fn push_comment(out: &mut String, key: &str, comment: &Comment, indent: &str) {
    let mut head = format!("**{}**", inline(&comment.author));
    if let Some(to) = &comment.reply_to {
        head.push_str(&format!(" {} **{}**", t!("zhihu-reply-to"), inline(to)));
    }
    let likes = comment.likes.to_string();
    let like = match (comment.liked, comment.likes) {
        (true, _) => t!("zhihu-comment-liked", count = likes.as_str()),
        (false, 0) => t!("zhihu-comment-like").to_owned(),
        (false, _) => t!("zhihu-comment-likes", count = likes.as_str()),
    };
    head.push_str(&format!(
        " · [{like}]({SCHEME}like/{key}/{}/{})",
        comment.id,
        u8::from(!comment.liked)
    ));
    if comment.created > 0 {
        head.push_str(&format!(" · {}", date(comment.created)));
    }
    head.push_str(&format!(
        " · [{}]({SCHEME}comment/{key}/{})",
        t!("zhihu-reply"),
        comment.id
    ));
    out.push_str(&format!("{indent}- {head}\n"));
    for line in comment.content.lines().filter(|l| !l.trim().is_empty()) {
        out.push_str(&format!("{indent}  {}\n", inline(line.trim())));
    }
    for image in &comment.images {
        out.push_str(&format!(
            "{indent}  <img src=\"{}\" width=\"{COMMENT_IMAGE}\">\n",
            image.replace('"', "&quot;")
        ));
    }
}

/// 加载失败时显示的内容，带重试链接。
///
/// 搜索接口要求网页端的请求签名，常被拒绝，因此搜索失败时另给一个在浏览器中搜索的链接。
pub(crate) fn failure(target: &Target, error: &str) -> String {
    let mut out = format!(
        "# {}\n\n{}\n\n[{}]({SCHEME}reload)",
        t!("zhihu-failed"),
        inline(error),
        t!("zhihu-retry")
    );
    if let Target::Search(query) = target {
        let url = format!(
            "https://www.zhihu.com/search?type=content&q={}",
            super::api::encode_query(query)
        );
        out.push_str(&format!(
            " · [{}]({})",
            t!("zhihu-search-in-browser"),
            destination(&url)
        ));
    }
    out.push('\n');
    out
}

/// 收藏到本地的笔记：YAML 头记下来源，正文中的图片地址由调用方换成本地文件。
pub(crate) fn note(item: &Item, saved: &str) -> String {
    let quote = |s: &str| serde_json::to_string(s).unwrap_or_default();
    let mut out = String::from("---\n");
    out.push_str(&format!("title: {}\n", quote(&item.title)));
    out.push_str(&format!("author: {}\n", quote(&author_name(item))));
    out.push_str(&format!("source: {}\n", item.url()));
    out.push_str(&format!("type: {}\n", item.kind.name()));
    out.push_str(&format!("voteup: {}\n", item.voteup));
    if item.created > 0 {
        out.push_str(&format!("created: {}\n", date(item.created)));
    }
    out.push_str(&format!("saved: {saved}\n---\n\n"));
    out.push_str(&format!("# {}\n\n", inline(&item.title)));
    out.push_str(&format!(
        "> {} · [{}]({})\n\n",
        inline(&author_name(item)),
        t!("zhihu-source"),
        destination(&item.url())
    ));
    out.push_str(&html_to_markdown(item.content.as_deref().unwrap_or("")));
    out.push('\n');
    out
}

/// 收藏的文件名（不含扩展名）：标题与作者，去掉文件名中不能用的字符。
pub(crate) fn file_stem(item: &Item) -> String {
    let stem = safe_name(&format!("{} - {}", item.title, author_name(item)));
    if stem.is_empty() {
        format!("{}-{}", item.kind.name(), item.id)
    } else {
        stem
    }
}

/// 收藏时存放的子目录：专栏里的条目放到以专栏名命名的目录，其他页面为 `None`（回答另按问题分目录）。
pub(crate) fn save_folder(page: &Page) -> Option<String> {
    match page {
        Page::Column { title, .. } => Some(safe_name(title)).filter(|n| !n.is_empty()),
        _ => None,
    }
}

/// 存放问题 `id` 的回答的目录名：问题标题，以及同名目录被别的问题占着时用的带编号的名字。
pub(crate) fn question_folder_names(id: &str, title: &str) -> [String; 2] {
    let name = safe_name(title);
    if name.is_empty() {
        let name = format!("{}-{id}", Kind::Question.name());
        return [name.clone(), name];
    }
    // 目录名最长 255 字节，给编号留出位置。
    let short: String = name.chars().take(70).collect();
    [
        name.trim_end().to_owned(),
        format!("{} - {id}", short.trim_end()),
    ]
}

/// 收藏的回答笔记中记下的来源。
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct SavedAnswer {
    pub id: String,
    pub question: String,
    /// 问题标题；没有时为空。
    pub title: String,
}

/// 从 [`note`] 写的 YAML 头读回来源；不是收藏的回答时为 `None`。
pub(crate) fn saved_answer(text: &str) -> Option<SavedAnswer> {
    let mut lines = text.lines();
    if lines.next() != Some("---") {
        return None;
    }
    let (mut source, mut title) = (None, String::new());
    for line in lines.take_while(|line| *line != "---") {
        if let Some(value) = line.strip_prefix("source:") {
            source = Some(value.trim().trim_matches('"'));
        } else if let Some(value) = line.strip_prefix("title:") {
            let value = value.trim();
            title = serde_json::from_str(value).unwrap_or_else(|_| value.to_owned());
        }
    }
    let (question, id) = source?
        .strip_prefix("https://www.zhihu.com/question/")?
        .split_once("/answer/")?;
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    (digits(question) && digits(id)).then(|| SavedAnswer {
        id: id.to_owned(),
        question: question.to_owned(),
        title,
    })
}

/// 可作文件或目录名的 `raw`：去掉路径与控制字符、首尾的点，最多 80 个字符；可能为空。
fn safe_name(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if c.is_control() || r#"/\:*?"<>|"#.contains(c) {
                ' '
            } else {
                c
            }
        })
        .collect();
    let cleaned = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let cleaned = cleaned.trim_matches('.').trim();
    cleaned.chars().take(80).collect()
}

/// Markdown 中的图片地址（`![alt](url)`）：返回每个地址在 `text` 中的字节范围，按出现顺序。
pub(crate) fn image_urls(text: &str) -> Vec<std::ops::Range<usize>> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(at) = text[from..].find("![") {
        let start = from + at;
        let Some(mid) = text[start..].find("](") else {
            break;
        };
        let url_start = start + mid + 2;
        let (begin, end) = if text[url_start..].starts_with('<') {
            match text[url_start..].find('>') {
                Some(close) => (url_start + 1, url_start + close),
                None => break,
            }
        } else {
            match text[url_start..].find([')', ' ', '\n']) {
                Some(close) => (url_start, url_start + close),
                None => break,
            }
        };
        if text[begin..end].starts_with("http") {
            found.push(begin..end);
        }
        from = end;
    }
    found
}

/// 回答、文章正文的 HTML 转成 Markdown：图片取原图地址，公式图片换回公式，去掉知乎的外链跳转。
pub(crate) fn html_to_markdown(html: &str) -> String {
    let html = strip_element(html, "noscript");
    let html = rewrite_videos(&html);
    let mut formulas = Vec::new();
    let html = rewrite_images(&html, &mut formulas);
    let mut text = plinth_preview::markdown::from_html::from_html(&html).text;
    // 公式先换成不会被转义的占位文字，转完再换回，免得 `\`、`$` 被当成普通文字转义。
    for (i, formula) in formulas.iter().enumerate().rev() {
        text = text.replace(&formula_token(i), formula);
    }
    unwrap_links(&text)
}

fn formula_token(i: usize) -> String {
    format!("PLINTHZHIHUFORMULA{i}X")
}

/// 知乎的公式图片（`eeimg` 或 `…/equation?tex=`）对应的 Markdown 公式：`alt` 是 LaTeX，可能带
/// `\(…\)`、`\[…\]` 定界符；以 `\\` 结尾或用 `\[…\]` 的是独立公式。
fn formula(tag: &str, src: Option<&str>) -> Option<String> {
    let is_formula = attribute(tag, "eeimg").is_some()
        || src.is_some_and(|s| s.contains("zhihu.com/equation?tex="));
    if !is_formula {
        return None;
    }
    let tex = attribute(tag, "alt")
        .map(super::api::decode_entities)
        .or_else(|| {
            let src = src?;
            let tex = &src[src.find("tex=")? + 4..];
            Some(raw_percent_decode(tex.split('&').next()?).replace('+', " "))
        })?;
    let mut tex = tex.trim();
    let mut display = false;
    if let Some(inner) = tex.strip_prefix("\\(").and_then(|t| t.strip_suffix("\\)")) {
        tex = inner;
    } else if let Some(inner) = tex.strip_prefix("\\[").and_then(|t| t.strip_suffix("\\]")) {
        tex = inner;
        display = true;
    }
    if let Some(inner) = tex.trim_end().strip_suffix("\\\\") {
        tex = inner;
        display = true;
    }
    let tex = one_line(tex);
    if tex.is_empty() {
        return None;
    }
    Some(if display {
        format!("$${tex}$$")
    } else {
        format!("${tex}$")
    })
}

fn author_name(item: &Item) -> String {
    item.author
        .as_ref()
        .map(|a| a.name.clone())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| t!("zhihu-anonymous").to_owned())
}

fn kind_label(kind: Kind) -> &'static str {
    match kind {
        Kind::Answer => t!("zhihu-kind-answer"),
        Kind::Article => t!("zhihu-kind-article"),
        Kind::Question => t!("zhihu-kind-question"),
    }
}

/// Unix 秒对应的 UTC 日期 `YYYY-MM-DD`。
pub(crate) fn date(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    // Howard Hinnant 的 civil_from_days。
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// 一行文字放进 Markdown 行内：转义会被当作格式的字符。
///
/// 方括号写成字符引用：`\\[…\\]` 会被当成独立公式的定界符，知乎表情 `[滑稽]` 就会居中显示成公式。
fn inline(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '[' => out.push_str("&#91;"),
            ']' => out.push_str("&#93;"),
            _ => {
                if r"\`*_<>#|~$&".contains(c) {
                    out.push('\\');
                }
                out.push(c);
            }
        }
    }
    out
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// 列表中的摘要：一行，最多 [`EXCERPT`] 个字。
fn excerpt(text: &str) -> String {
    excerpt_to(text, EXCERPT)
}

/// `text` 并成一行，超过 `max` 个字时截断加省略号。
fn excerpt_to(text: &str, max: usize) -> String {
    let line = one_line(text);
    if line.chars().count() <= max {
        return line;
    }
    let cut: String = line.chars().take(max).collect();
    format!("{cut}…")
}

const EXCERPT: usize = 120;
/// 评论里的图片显示多宽（逻辑像素）：原图常是整张手机截图。
const COMMENT_IMAGE: u32 = 240;
/// 作者行里的签名最多几个字：长签名会把作者行撑成好几行。
const HEADLINE: usize = 30;

/// 去掉 `<name>…</name>` 整段。
fn strip_element(html: &str, name: &str) -> String {
    let open = format!("<{name}");
    let close = format!("</{name}>");
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(at) = rest.find(&open) {
        out.push_str(&rest[..at]);
        match rest[at..].find(&close) {
            Some(end) => rest = &rest[at + end + close.len()..],
            None => {
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// 把 `<img>` 换成只带原图地址和说明的标签：知乎的 `src` 常是缩略图或占位的 data URI，原图在
/// `data-original` / `data-actualsrc` 中。
///
/// 公式图片换成 [`formula_token`] 占位，公式依次放进 `formulas`。
fn rewrite_images(html: &str, formulas: &mut Vec<String>) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(at) = rest.find("<img") {
        out.push_str(&rest[..at]);
        let Some(end) = rest[at..].find('>') else {
            out.push_str(&rest[at..]);
            return out;
        };
        let tag = &rest[at..at + end + 1];
        let src = ["data-original", "data-actualsrc", "src"]
            .into_iter()
            .filter_map(|name| attribute(tag, name))
            .find(|v| v.starts_with("http"));
        if let Some(formula) = formula(tag, src) {
            out.push_str(&formula_token(formulas.len()));
            formulas.push(formula);
        } else if let Some(src) = src {
            let alt = attribute(tag, "data-caption")
                .or_else(|| attribute(tag, "alt"))
                .unwrap_or_default();
            out.push_str(&format!(
                "<img src=\"{}\" alt=\"{}\">",
                src.replace('"', "&quot;"),
                alt.replace('"', "&quot;")
            ));
        }
        rest = &rest[at + end + 1..];
    }
    out.push_str(rest);
    out
}

/// 把视频卡片（`<a class="video-box" …>`）换成封面图和一行播放链接，都指向
/// `https://www.zhihu.com/video/<id>`：原卡片转出来是封面加一长串地址，看不出是视频。
fn rewrite_videos(html: &str) -> String {
    const OPEN: &str = "<a class=\"video-box\"";
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(at) = rest.find(OPEN) {
        out.push_str(&rest[..at]);
        let card = &rest[at..];
        let (Some(tag_end), Some(end)) = (card.find('>'), card.find("</a>")) else {
            out.push_str(card);
            return out;
        };
        let tag = &card[..=tag_end];
        rest = &card[end + "</a>".len()..];
        let Some(id) = attribute(tag, "data-lens-id") else {
            out.push_str(&card[..end + "</a>".len()]);
            continue;
        };
        let url = format!("https://www.zhihu.com/video/{id}");
        let name = attribute(tag, "data-name").unwrap_or_default();
        let label = if name.is_empty() {
            t!("zhihu-play-video").to_owned()
        } else {
            t!("zhihu-play-video-named", name = name)
        };
        out.push_str("<p>");
        if let Some(poster) = attribute(tag, "data-poster").filter(|p| p.starts_with("http")) {
            out.push_str(&format!(
                "<a href=\"{url}\"><img src=\"{poster}\" alt=\"{name}\"></a><br>"
            ));
        }
        out.push_str(&format!("<a href=\"{url}\">▶ {label}</a></p>"));
    }
    out.push_str(rest);
    out
}

/// 标签 `tag` 中属性 `name` 的值（双引号）。
fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(" {name}=\"");
    let start = tag.find(&key)? + key.len();
    let end = start + tag[start..].find('"')?;
    Some(&tag[start..end]).filter(|v| !v.is_empty())
}

/// 把 `https://link.zhihu.com/?target=<编码后的地址>` 换回原地址。
fn unwrap_links(text: &str) -> String {
    const JUMP: &str = "https://link.zhihu.com/?target=";
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(JUMP) {
        out.push_str(&rest[..at]);
        let after = &rest[at + JUMP.len()..];
        let end = after.find([')', '>', ' ', '\n']).unwrap_or(after.len());
        let target = after[..end].split('&').next().unwrap_or("");
        out.push_str(&percent_decode(target));
        rest = &after[end..];
    }
    out.push_str(rest);
    out
}

fn percent_decode(s: &str) -> String {
    // 解码后的地址放回 Markdown 链接，不能含括号和空白。
    raw_percent_decode(s)
        .replace(' ', "%20")
        .replace('(', "%28")
        .replace(')', "%29")
}

fn raw_percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let Some(hex) = s.get(i + 1..i + 3)
            && let Ok(b) = u8::from_str_radix(hex, 16)
        {
            out.push(b);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}
