//! 知乎网页版接口：带用户的  经系统 `curl` 请求，解析成 [`Page`]。
//!
//! 下列接口带 Cookie、不带 `x-zse-96` 签名即可访问（含赞同、评论）；问题详情接口必须签名，
//! 改从问题页 HTML 的 `js-initialData` 读取。Cookie 只发给知乎自己的域名，经标准输入传给 `curl`，不出现在命令行参数中。

use std::io::Write;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;

use plinth_i18n::t;
use serde_json::Value;

const WWW: &str = "https://www.zhihu.com";
const ZHUANLAN: &str = "https://zhuanlan.zhihu.com";
pub(super) const USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36";

/// 回答、文章或问题。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum Kind {
    Answer,
    Article,
    Question,
}

impl Kind {
    fn of(name: &str) -> Option<Self> {
        match name {
            "answer" => Some(Self::Answer),
            "article" => Some(Self::Article),
            "question" => Some(Self::Question),
            _ => None,
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Answer => "answer",
            Self::Article => "article",
            Self::Question => "question",
        }
    }
}

/// 一个知乎标签显示的内容。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum Target {
    Recommend,
    Search(String),
    Question(String),
    Answer(String),
    Article(String),
    /// 专栏，id 如 `c_1897462341605511519`。
    Column(String),
}

impl Target {
    /// 输入条中的输入：空白为首页推荐，知乎链接打开对应内容，其余按关键词搜索。
    pub(crate) fn from_input(input: &str) -> Self {
        let input = input.trim();
        if input.is_empty() {
            return Self::Recommend;
        }
        Self::from_url(input).unwrap_or_else(|| Self::Search(input.to_owned()))
    }

    /// 知乎问题、回答、专栏文章、专栏的链接；其他链接返回 `None`。
    pub(crate) fn from_url(url: &str) -> Option<Self> {
        let rest = url
            .strip_prefix("https://")
            .or_else(|| url.strip_prefix("http://"))?;
        let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
        let path = path.split(['?', '#']).next().unwrap_or("");
        let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
        let id = |s: &str| {
            (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.to_owned())
        };
        // 专栏 id 会拼进接口地址，只收字母、数字、`_`、`-`。
        let column = |s: &str| {
            (!s.is_empty())
                .then_some(s)
                .filter(|s| {
                    (s.bytes()).all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
                })
                .map(str::to_owned)
        };
        match (host, parts.as_slice()) {
            ("www.zhihu.com" | "zhihu.com", ["question", _, "answer", a, ..]) => {
                id(a).map(Self::Answer)
            }
            ("www.zhihu.com" | "zhihu.com", ["answer", a, ..]) => id(a).map(Self::Answer),
            ("www.zhihu.com" | "zhihu.com", ["question", q, ..]) => id(q).map(Self::Question),
            ("zhuanlan.zhihu.com", ["p", p, ..]) => id(p).map(Self::Article),
            ("www.zhihu.com" | "zhihu.com", ["column", c, ..]) => column(c).map(Self::Column),
            ("zhuanlan.zhihu.com", [c]) if c.starts_with("c_") => column(c).map(Self::Column),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Author {
    pub name: String,
    pub headline: String,
}

/// 回答、文章或问题；列表项与详情共用。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Item {
    pub kind: Kind,
    pub id: String,
    pub title: String,
    pub excerpt: String,
    /// 正文 HTML；列表项可能没有。
    pub content: Option<String>,
    pub author: Option<Author>,
    pub question_id: Option<String>,
    pub voteup: i64,
    pub comments: i64,
    /// 创建时间（Unix 秒），没有时为 0。
    pub created: i64,
    /// 我的投票：1 赞同，-1 反对，0 没投。
    pub voting: i64,
}

impl Item {
    /// 知乎网页上的地址。
    pub(crate) fn url(&self) -> String {
        match (self.kind, &self.question_id) {
            (Kind::Answer, Some(q)) => format!("{WWW}/question/{q}/answer/{}", self.id),
            (Kind::Answer, None) => format!("{WWW}/answer/{}", self.id),
            (Kind::Article, _) => format!("{ZHUANLAN}/p/{}", self.id),
            (Kind::Question, _) => format!("{WWW}/question/{}", self.id),
        }
    }

    pub(crate) fn from_json(json: &Value) -> Option<Self> {
        let kind = Kind::of(json["type"].as_str()?)?;
        let question = &json["question"];
        let title = [&json["title"], &question["title"], &question["name"]]
            .into_iter()
            .find_map(Value::as_str)
            .unwrap_or_default();
        let excerpt = [&json["excerpt"], &json["excerpt_new"]]
            .into_iter()
            .find_map(Value::as_str)
            .unwrap_or_default();
        let author = json["author"].is_object().then(|| Author {
            name: text(&json["author"]["name"]),
            headline: strip_tags(&text(&json["author"]["headline"])),
        });
        Some(Self {
            kind,
            id: text(&json["id"]),
            title: strip_tags(title),
            excerpt: strip_tags(excerpt),
            content: json["content"].as_str().map(str::to_owned),
            author,
            question_id: question.is_object().then(|| text(&question["id"])),
            voteup: number(&json["voteup_count"]),
            comments: number(&json["comment_count"]),
            created: [&json["created_time"], &json["created"]]
                .into_iter()
                .map(number)
                .find(|n| *n > 0)
                .unwrap_or(0),
            voting: number(&json["relationship"]["voting"]),
        })
    }
}

/// 一条评论；楼中楼回复放在 `replies` 里。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Comment {
    pub id: String,
    pub author: String,
    /// 回复的是谁（楼中楼）。
    pub reply_to: Option<String>,
    pub content: String,
    pub likes: i64,
    pub created: i64,
    /// 楼中楼回复的总数；`replies` 只是其中前几条。
    pub reply_count: i64,
    pub replies: Vec<Comment>,
    /// 评论里的图片、动图地址；正文里原本是「查看图片」「查看动图」链接，已去掉。
    pub images: Vec<String>,
    /// 我赞过。
    pub liked: bool,
}

impl Comment {
    fn from_json(json: &Value) -> Self {
        let (content, images) = comment_images(&text(&json["content"]));
        Self {
            id: text(&json["id"]),
            author: text(&json["author"]["name"]),
            reply_to: json["reply_to_author"]["name"]
                .as_str()
                .filter(|n| !n.is_empty())
                .map(str::to_owned),
            content: strip_tags(&content),
            images,
            likes: number(&json["like_count"]),
            liked: json["liked"] == true,
            created: number(&json["created_time"]),
            reply_count: number(&json["child_comment_count"]),
            replies: json["child_comments"]
                .as_array()
                .into_iter()
                .flatten()
                .map(Self::from_json)
                .collect(),
        }
    }
}

/// 从评论 HTML 中取出图片：`<a class="comment_img" href="…">查看图片</a>`、
/// `<a class="comment_gif" href="…">查看动图</a>` 整段去掉，返回去掉后的 HTML 和各图片地址。
/// 表情（`comment_sticker`）留着，剥掉标签后是 `[表情名]`。
fn comment_images(html: &str) -> (String, Vec<String>) {
    let mut out = String::with_capacity(html.len());
    let mut images = Vec::new();
    let mut rest = html;
    while let Some(at) = rest.find("<a ") {
        let Some(open_end) = rest[at..].find('>').map(|e| at + e + 1) else {
            break;
        };
        let tag = &rest[at..open_end];
        let close = rest[open_end..].find("</a>").map(|e| open_end + e + 4);
        match close {
            Some(close) if tag.contains("comment_img") || tag.contains("comment_gif") => {
                out.push_str(&rest[..at]);
                if let Some(href) = tag
                    .split_once("href=\"")
                    .and_then(|(_, v)| v.split_once('"'))
                    .map(|(v, _)| decode_entities(v))
                {
                    images.push(href);
                }
                rest = &rest[close..];
            }
            _ => {
                out.push_str(&rest[..open_end]);
                rest = &rest[open_end..];
            }
        }
    }
    out.push_str(rest);
    (out, images)
}

/// 一页评论。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Comments {
    pub items: Vec<Comment>,
    pub total: i64,
    pub next: Option<String>,
}

impl Comments {
    /// 按 id 找评论，楼中楼也找。
    pub fn find_mut(&mut self, id: &str) -> Option<&mut Comment> {
        for c in &mut self.items {
            if c.id == id {
                return Some(c);
            }
            if let Some(r) = c.replies.iter_mut().find(|r| r.id == id) {
                return Some(r);
            }
        }
        None
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Question {
    pub id: String,
    pub title: String,
    /// 问题描述 HTML。
    pub detail: String,
    pub answers: i64,
    pub followers: i64,
}

/// 取回的一页内容。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum Page {
    /// 首页推荐。
    Recommend {
        items: Vec<Item>,
        next: Option<String>,
    },
    Search {
        query: String,
        items: Vec<Item>,
        next: Option<String>,
    },
    Question {
        question: Question,
        answers: Vec<Item>,
        next: Option<String>,
    },
    /// 单篇回答或文章。
    Single(Item),
    /// 专栏里的文章，新的在前。
    Column {
        title: String,
        items: Vec<Item>,
        next: Option<String>,
    },
}

impl Page {
    pub(crate) fn next(&self) -> Option<&str> {
        match self {
            Self::Recommend { next, .. }
            | Self::Search { next, .. }
            | Self::Question { next, .. }
            | Self::Column { next, .. } => next.as_deref(),
            Self::Single(_) => None,
        }
    }

    /// 页面中 `kind`、`id` 的那一篇（带正文的回答或文章）。
    pub(crate) fn find(&self, kind: Kind, id: &str) -> Option<&Item> {
        match self {
            Self::Single(item) => Some(item),
            Self::Question { answers, .. }
            | Self::Recommend { items: answers, .. }
            | Self::Search { items: answers, .. }
            | Self::Column { items: answers, .. } => answers.iter().find(|a| a.id == id),
        }
        .filter(|item| item.kind == kind && item.id == id && item.content.is_some())
    }

    /// 页面中 `kind`、`id` 的那一篇（列表项也算），可以改。
    pub(crate) fn find_mut(&mut self, kind: Kind, id: &str) -> Option<&mut Item> {
        let items = match self {
            Self::Single(item) => std::slice::from_mut(item),
            Self::Question { answers: items, .. }
            | Self::Recommend { items, .. }
            | Self::Search { items, .. }
            | Self::Column { items, .. } => items.as_mut_slice(),
        };
        items.iter_mut().find(|i| i.kind == kind && i.id == id)
    }
}

/// 评论接口中内容类型的路径段。
fn comment_resource(kind: Kind) -> &'static str {
    match kind {
        Kind::Answer => "answers",
        Kind::Article => "articles",
        Kind::Question => "questions",
    }
}

/// 给回答投票：`voting` 为 1 赞同、-1 反对、0 取消。返回投票后的（我的投票，赞同数）。
pub(crate) fn vote(id: &str, voting: i64, cookie: &str) -> Result<(i64, i64), String> {
    let kind = match voting {
        1 => "up",
        -1 => "down",
        _ => "neutral",
    };
    let data = post_json(
        &format!("{WWW}/api/v4/answers/{id}/voters"),
        &serde_json::json!({ "type": kind }),
        cookie,
    )?;
    Ok((number(&data["voting"]), number(&data["voteup_count"])))
}

/// 给评论点赞（`liked` 为真）或取消点赞。
pub(crate) fn like_comment(id: &str, liked: bool, cookie: &str) -> Result<(), String> {
    let method = if liked { "POST" } else { "DELETE" };
    let (status, body) = request(
        &format!("{WWW}/api/v4/comments/{id}/like"),
        cookie,
        true,
        Some((method, None)),
    )?;
    check(
        status,
        &serde_json::from_slice(&body).unwrap_or(Value::Null),
    )
}

/// 取回 `kind`、`id` 的一页评论（按热度）；`next` 是上一页给出的下一页地址。
pub(crate) fn comments(
    kind: Kind,
    id: &str,
    next: Option<&str>,
    cookie: &str,
) -> Result<Comments, String> {
    let url = next.map_or_else(
        || {
            format!(
                "{WWW}/api/v4/comment_v5/{}/{id}/root_comment?order_by=score&limit=10",
                comment_resource(kind)
            )
        },
        str::to_owned,
    );
    let data = get_json(&url, cookie)?;
    Ok(comments_page(&data))
}

/// 取回评论 `comment` 下的楼中楼：`next` 为下一页地址，`None` 时取第一页。
pub(crate) fn replies(comment: &str, next: Option<&str>, cookie: &str) -> Result<Comments, String> {
    let url = next.map_or_else(
        || format!("{WWW}/api/v4/comment_v5/comment/{comment}/child_comment?order_by=ts&limit=20"),
        str::to_owned,
    );
    let data = get_json(&url, cookie)?;
    Ok(comments_page(&data))
}

/// 评论接口的应答。
pub(crate) fn comments_page(data: &Value) -> Comments {
    Comments {
        items: list(data).map(Comment::from_json).collect(),
        total: number(&data["counts"]["total_counts"]),
        next: next_page(data),
    }
}

/// 给 `kind`、`id` 发评论；`reply` 是回复的那条评论。
pub(crate) fn post_comment(
    kind: Kind,
    id: &str,
    reply: Option<&str>,
    content: &str,
    cookie: &str,
) -> Result<(), String> {
    post_json(
        &format!(
            "{WWW}/api/v4/comment_v5/{}/{id}/comment",
            comment_resource(kind)
        ),
        &serde_json::json!({
            "content": content,
            "reply_comment_id": reply.unwrap_or_default(),
        }),
        cookie,
    )
    .map(|_| ())
}

/// 存放 Cookie 的文件：`~/.config/zhihu/cookie`，内容是浏览器请求头里整段 `Cookie` 的值。
pub(crate) fn cookie_file() -> Option<PathBuf> {
    Some(crate::system::home_dir()?.join(".config/zhihu/cookie"))
}

/// 读取 Cookie；文件缺失、为空或读不出时返回说明怎样补上的错误。
pub(crate) fn read_cookie() -> Result<String, String> {
    let path = cookie_file().ok_or_else(|| t!("zhihu-cookie-no-home").to_owned())?;
    let shown = path.display().to_string();
    let missing = || t!("zhihu-cookie-missing", path = shown.as_str());
    match plinth_backend::fs::read_to_string(&path) {
        Ok(text) => {
            let cookie = text.trim().trim_start_matches("Cookie:").trim().to_owned();
            if cookie.is_empty() {
                Err(missing())
            } else {
                Ok(cookie)
            }
        }
        Err(e) if plinth_backend::fs::is_absent(&e) => Err(missing()),
        Err(e) => Err(t!(
            "zhihu-cookie-unreadable",
            path = shown.as_str(),
            error = e.to_string()
        )),
    }
}

/// 取回 `target` 的一页；`next` 是上一页给出的下一页地址。首页推荐跳过 `seen` 认出的条目。
pub(crate) fn fetch(
    target: &Target,
    next: Option<&str>,
    seen: impl Fn(&Item) -> bool,
    cookie: &str,
) -> Result<Page, String> {
    let get = |url: &str| get_json(url, cookie);
    match target {
        Target::Recommend => {
            let url = next.map_or_else(
                || format!("{WWW}/api/v3/feed/topstory/recommend?desktop=true&limit=10&action=down&page_number=1"),
                str::to_owned,
            );
            gather_recommend(&url, seen, get)
        }
        Target::Search(query) => {
            let url = next.map_or_else(
                || {
                    format!(
                        "{WWW}/api/v4/search_v3?t=general&q={}&correction=1&offset=0&limit=20",
                        encode_query(query)
                    )
                },
                str::to_owned,
            );
            let data = get(&url)?;
            let items = list(&data)
                .filter(|e| e["type"] == "search_result")
                .filter_map(|e| Item::from_json(&e["object"]))
                .collect();
            // 翻页地址给的是 api.zhihu.com，该域名对网页  有风控，换回 www 下的同名接口。
            let next = next_page(&data)
                .map(|n| n.replacen("https://api.zhihu.com/", &format!("{WWW}/api/v4/"), 1));
            Ok(Page::Search {
                query: query.clone(),
                items,
                next,
            })
        }
        Target::Question(id) => {
            let url = next.map_or_else(
                || {
                    format!(
                        "{WWW}/api/v4/questions/{id}/feeds?limit=5&include=data%5B*%5D.content%2Ccomment_count%2Cvoteup_count%2Ccreated_time"
                    )
                },
                str::to_owned,
            );
            let data = get(&url)?;
            let answers: Vec<Item> = list(&data)
                .filter_map(|e| Item::from_json(&e["target"]))
                .filter(|item| item.kind == Kind::Answer)
                .collect();
            // 问题页只为标题和描述；读不出来时用回答里带的问题标题。
            let question = get_text(&format!("{WWW}/question/{id}"), cookie)
                .ok()
                .and_then(|html| question_from_html(&html, id))
                .unwrap_or_else(|| Question {
                    id: id.clone(),
                    title: answers.first().map(|a| a.title.clone()).unwrap_or_default(),
                    detail: String::new(),
                    answers: 0,
                    followers: 0,
                });
            Ok(Page::Question {
                question,
                answers,
                next: next_page(&data),
            })
        }
        Target::Answer(id) => {
            let data = get(&format!(
                "{WWW}/api/v4/answers/{id}?include=content%2Cvoteup_count%2Ccomment_count%2Cquestion%2Cauthor%2Ccreated_time"
            ))?;
            Item::from_json(&data)
                .map(Page::Single)
                .ok_or_else(|| t!("zhihu-unexpected").to_owned())
        }
        Target::Article(id) => {
            let data = get(&format!("{ZHUANLAN}/api/articles/{id}"))?;
            Item::from_json(&data)
                .map(Page::Single)
                .ok_or_else(|| t!("zhihu-unexpected").to_owned())
        }
        Target::Column(id) => {
            let url = next.map_or_else(
                || format!("{WWW}/api/v4/columns/{id}/items?limit=10&offset=0"),
                str::to_owned,
            );
            let data = get(&url)?;
            // 标题只是锦上添花，取不到时用专栏 id。
            let title = get(&format!("{WWW}/api/v4/columns/{id}"))
                .ok()
                .map(|c| text(&c["title"]))
                .filter(|t| !t.is_empty())
                .unwrap_or_else(|| id.clone());
            Ok(column_page(title, &data))
        }
    }
}

/// 专栏文章列表接口的应答。
pub(crate) fn column_page(title: String, data: &Value) -> Page {
    let ColumnBatch { items, next, .. } = column_batch(data);
    Page::Column { title, items, next }
}

/// 专栏文章列表的一批。
pub(crate) struct ColumnBatch {
    pub items: Vec<Item>,
    pub next: Option<String>,
    /// 专栏的总篇数；含知乎不给出的（已删除、被隐藏等），可能多于实际列出的。
    pub total: usize,
}

/// 翻页地址给的是 `http://`，换成 `https://`：Cookie 只发 HTTPS。
pub(crate) fn column_batch(data: &Value) -> ColumnBatch {
    ColumnBatch {
        items: list(data).filter_map(Item::from_json).collect(),
        next: next_page(data).map(|n| match n.strip_prefix("http://") {
            Some(rest) => format!("https://{rest}"),
            None => n,
        }),
        total: usize::try_from(number(&data["paging"]["totals"])).unwrap_or(0),
    }
}

/// 收藏整个专栏时第一批的地址；接口每批最多给 20 篇。
pub(crate) fn column_start(id: &str) -> String {
    format!("{WWW}/api/v4/columns/{id}/items?limit=20&offset=0")
}

/// 取回专栏文章列表的一批，失败时重试。
pub(crate) fn fetch_column_batch(url: &str, cookie: &str) -> Result<Value, String> {
    retry(|| get_json(url, cookie), std::thread::sleep)
}

/// 执行 `work`，失败时隔 2、4、8 秒重试：连续翻页时知乎会偶发 403（10003），稍后同一请求即成功。
pub(crate) fn retry<T>(
    mut work: impl FnMut() -> Result<T, String>,
    mut wait: impl FnMut(Duration),
) -> Result<T, String> {
    for seconds in [2, 4, 8] {
        if let Ok(value) = work() {
            return Ok(value);
        }
        wait(Duration::from_secs(seconds));
    }
    work()
}

/// 首页推荐接口的应答。广告等不是回答、文章的条目没有可识别的 `target.type`，被滤掉。
/// 推荐一页显示多少条。
pub(crate) const RECOMMEND_PAGE: usize = 20;

/// 一页推荐最多连着请求几批：接口不管 `limit` 填多少每批只给 6 条左右，跳过看过的之后凑够
/// [`RECOMMEND_PAGE`] 条要请求几次；全是看过的也不会一直请求下去。
const RECOMMEND_BATCHES: usize = 10;

/// 从 `url` 起连着取推荐，跳过 `seen` 认出的和重复的，凑够 [`RECOMMEND_PAGE`] 条合成一页，
/// 下一页地址是最后一批给出的。第一批失败时返回错误；之后某批失败就停下，用已取到的，下一页从
/// 失败的那批重新取。
pub(crate) fn gather_recommend(
    url: &str,
    seen: impl Fn(&Item) -> bool,
    mut get: impl FnMut(&str) -> Result<Value, String>,
) -> Result<Page, String> {
    let mut items: Vec<Item> = Vec::new();
    let mut next = Some(url.to_owned());
    for batch in 0..RECOMMEND_BATCHES {
        let Some(url) = next.clone() else {
            break;
        };
        let data = match get(&url) {
            Ok(data) => data,
            Err(error) if batch == 0 => return Err(error),
            Err(_) => break,
        };
        let Page::Recommend {
            items: more,
            next: after,
        } = recommend_page(&data)
        else {
            unreachable!("recommend_page always returns Page::Recommend");
        };
        for item in more {
            if !seen(&item) && !items.iter().any(|i| i.kind == item.kind && i.id == item.id) {
                items.push(item);
            }
        }
        next = after;
        if items.len() >= RECOMMEND_PAGE {
            break;
        }
    }
    Ok(Page::Recommend { items, next })
}

pub(crate) fn recommend_page(data: &Value) -> Page {
    Page::Recommend {
        items: list(data)
            .filter_map(|e| Item::from_json(&e["target"]))
            .collect(),
        next: next_page(data),
    }
}

/// 从问题页 HTML 的 `js-initialData` 读出问题 `id` 的标题、描述和计数。
pub(crate) fn question_from_html(html: &str, id: &str) -> Option<Question> {
    const OPEN: &str = r#"<script id="js-initialData" type="text/json">"#;
    let start = html.find(OPEN)? + OPEN.len();
    let end = start + html[start..].find("</script>")?;
    let data: Value = serde_json::from_str(&html[start..end]).ok()?;
    let q = &data["initialState"]["entities"]["questions"][id];
    q.is_object().then(|| Question {
        id: id.to_owned(),
        title: text(&q["title"]),
        detail: text(&q["detail"]),
        answers: number(&q["answerCount"]),
        followers: number(&q["followerCount"]),
    })
}

fn list(data: &Value) -> impl Iterator<Item = &Value> {
    data["data"].as_array().into_iter().flatten()
}

fn next_page(data: &Value) -> Option<String> {
    let paging = &data["paging"];
    let next = paging["next"].as_str().unwrap_or_default();
    (paging["is_end"] != true && !next.is_empty()).then(|| next.to_owned())
}

fn get_json(url: &str, cookie: &str) -> Result<Value, String> {
    let (status, body) = request(url, cookie, true, None)?;
    let json: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    check(status, &json)?;
    if json.is_object() {
        Ok(json)
    } else {
        Err(t!("zhihu-unexpected").to_owned())
    }
}

fn post_json(url: &str, body: &Value, cookie: &str) -> Result<Value, String> {
    let (status, body) = request(url, cookie, true, Some(("POST", Some(&body.to_string()))))?;
    let json: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    check(status, &json)?;
    Ok(json)
}

fn get_text(url: &str, cookie: &str) -> Result<String, String> {
    let (status, body) = request(url, cookie, false, None)?;
    check(status, &Value::Null)?;
    Ok(String::from_utf8_lossy(&body).into_owned())
}

/// 把知乎的错误应答转成说明；未登录或 Cookie 失效时提示更新 Cookie 文件。
pub(crate) fn check(status: u16, json: &Value) -> Result<(), String> {
    let error = &json["error"];
    if (200..300).contains(&status) && !error.is_object() {
        return Ok(());
    }
    let code = number(&error["code"]);
    if status == 401 || matches!(code, 100 | 101) || error["need_login"] == true {
        let path = cookie_file()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        return Err(t!("zhihu-cookie-invalid", path = path));
    }
    Err(match error["message"].as_str() {
        Some(message) => message.to_owned(),
        None => t!("zhihu-http-failed", status = status.to_string()),
    })
}

/// 只把 Cookie 发给知乎自己的 HTTPS 地址。
fn allowed(url: &str) -> bool {
    [WWW, ZHUANLAN].iter().any(|base| {
        url.strip_prefix(base)
            .is_some_and(|rest| rest.starts_with('/'))
    })
}

/// 用 `curl` 取回 `url`，返回状态码与应答正文；`write` 为（方法，JSON 正文）时发写请求。
fn request(
    url: &str,
    cookie: &str,
    api: bool,
    write: Option<(&str, Option<&str>)>,
) -> Result<(u16, Vec<u8>), String> {
    if !allowed(url) {
        return Err(t!("zhihu-unexpected").to_owned());
    }
    let mut config = format!("url = \"{}\"\n", escape(url));
    let mut header = |name: &str, value: &str| {
        config.push_str(&format!("header = \"{name}: {}\"\n", escape(value)));
    };
    header("Cookie", cookie);
    header("User-Agent", USER_AGENT);
    header("Referer", &format!("{WWW}/"));
    if api {
        header("x-requested-with", "fetch");
    }
    if let Some((method, body)) = write {
        // Cookie 里有 `_xsrf` 时一并带上：知乎的部分写接口要求两者一致。
        if let Some(xsrf) = cookie
            .split(';')
            .find_map(|kv| kv.trim().strip_prefix("_xsrf="))
        {
            header("x-xsrftoken", xsrf);
        }
        if let Some(body) = body {
            header("Content-Type", "application/json");
            config.push_str(&format!("data-binary = \"{}\"\n", escape(body)));
        }
        config.push_str(&format!("request = \"{method}\"\n"));
    }
    let mut command = crate::web::curl();
    command
        .args([
            "--proto",
            "=https",
            "--silent",
            "--show-error",
            "--compressed",
        ])
        .args([
            "--max-time",
            "30",
            "--write-out",
            "\n%{http_code}",
            "--config",
            "-",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(config.as_bytes())
            .map_err(|e| e.to_string())?;
    }
    let output = child.wait_with_output().map_err(|e| e.to_string())?;
    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(t!("zhihu-network-failed", error = error));
    }
    let mut body = output.stdout;
    let split = body.iter().rposition(|b| *b == b'\n').unwrap_or(0);
    let status = String::from_utf8_lossy(&body[split..])
        .trim()
        .parse()
        .unwrap_or(0);
    body.truncate(split);
    Ok((status, body))
}

/// 取回图片；不带 。
pub(crate) fn download(url: &str) -> Result<Vec<u8>, String> {
    let output = crate::web::curl()
        .args(["--proto", "=https,http", "--proto-redir", "=https,http"])
        .args([
            "--user-agent",
            USER_AGENT,
            "--referer",
            "https://www.zhihu.com/",
        ])
        .args([
            "-fsSL",
            "--globoff",
            "--max-time",
            "30",
            "--max-filesize",
            "26214400",
        ])
        .args(["--", url])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    if output.status.success() && !output.stdout.is_empty() {
        Ok(output.stdout)
    } else {
        Err(t!("zhihu-network-failed", error = url))
    }
}

/// 知乎视频链接（`www.zhihu.com/video/<id>` 或 `video.zhihu.com/video/<id>`）中的视频 id。
///
/// 这类网页播放不了：`www` 的跳转把没替换的 `?$args` 带进地址，跳到的播放页取不到视频。
pub(crate) fn video_id(url: &str) -> Option<&str> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let rest = [
        "www.zhihu.com/video/",
        "zhihu.com/video/",
        "video.zhihu.com/video/",
    ]
    .into_iter()
    .find_map(|prefix| rest.strip_prefix(prefix))?;
    let id = rest.split(['?', '#', '/']).next()?;
    (!id.is_empty() && id.bytes().all(|b| b.is_ascii_digit())).then_some(id)
}

/// 视频文件的地址。地址带的签名约一小时过期，要在播放时取。
pub(crate) fn video_url(id: &str) -> Result<String, String> {
    let body = download(&format!("https://lens.zhihu.com/api/v4/videos/{id}"))?;
    let json: Value = serde_json::from_slice(&body).map_err(|e| e.to_string())?;
    play_url(&json).ok_or_else(|| t!("zhihu-video-unavailable").to_owned())
}

/// 视频接口应答中最清晰的一档地址。
pub(crate) fn play_url(json: &Value) -> Option<String> {
    ["FHD", "HD", "SD", "LD"]
        .into_iter()
        .filter_map(|q| json["playlist"][q]["play_url"].as_str())
        .find(|url| url.starts_with("https://"))
        .map(str::to_owned)
}

fn escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace(['\r', '\n'], "")
}

pub(crate) fn encode_query(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// 字符串或数字形式的值（知乎的编号两种都有）。
fn text(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

fn number(value: &Value) -> i64 {
    match value {
        Value::Number(n) => n.as_i64().unwrap_or(0),
        Value::String(s) => s.parse().unwrap_or(0),
        _ => 0,
    }
}

/// 去掉标签（搜索结果标题中的 `<em>` 等），解码常见实体。
pub(crate) fn strip_tags(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        match rest[at..].find('>') {
            Some(end) => {
                let tag = &rest[at..at + end + 1];
                if tag.starts_with("<br") || tag.starts_with("</p") {
                    out.push('\n');
                }
                rest = &rest[at + end + 1..];
            }
            None => {
                out.push_str(&rest[at..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    decode_entities(&out).trim().to_owned()
}

pub(crate) fn decode_entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let end = rest.as_bytes()[..rest.len().min(12)]
            .iter()
            .position(|b| *b == b';');
        let decoded = end.and_then(|end| {
            let name = &rest[1..end];
            let c = match name {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                "nbsp" => ' ',
                _ => {
                    let code = match name.strip_prefix("#x").or_else(|| name.strip_prefix("#X")) {
                        Some(hex) => u32::from_str_radix(hex, 16).ok(),
                        None => name.strip_prefix('#').and_then(|d| d.parse().ok()),
                    };
                    char::from_u32(code?)?
                }
            };
            Some((c, end + 1))
        });
        match decoded {
            Some((c, len)) => {
                out.push(c);
                rest = &rest[len..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}
