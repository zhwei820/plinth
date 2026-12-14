//! 把取回的知乎内容排成阅读标签显示的 Markdown，以及收藏到本地的笔记。

use plinth_i18n::t;
use plinth_preview::markdown::convert::destination;

use super::api::{Item, Kind, Page, Target};

/// 页面内操作链接的前缀：`plinth-zhihu:next`、`plinth-zhihu:reload`、
/// `plinth-zhihu:save/<kind>/<id>`。
pub(crate) const SCHEME: &str = "plinth-zhihu:";

/// 标签标题。
pub(crate) fn title(page: &Page) -> String {
    match page {
        Page::Hot(_) => t!("zhihu-hot-title").to_owned(),
        Page::Search { query, .. } => t!("zhihu-search-title", query = query.as_str()),
        Page::Question { question, .. } => question.title.clone(),
        Page::Single(item) => item.title.clone(),
    }
}

/// 阅读标签中的 Markdown。
pub(crate) fn render(page: &Page) -> String {
    let mut out = String::new();
    match page {
        Page::Hot(items) => {
            out.push_str(&format!("# {}\n\n", t!("zhihu-hot-title")));
            for (n, item) in items.iter().enumerate() {
                out.push_str(&format!(
                    "{}. **[{}]({})**",
                    n + 1,
                    inline(&item.title),
                    destination(&item.url())
                ));
                if !item.hot.is_empty() {
                    out.push_str(&format!(" · {}", inline(&item.hot)));
                }
                out.push('\n');
                if !item.excerpt.is_empty() {
                    out.push_str(&format!("   {}\n", inline(&excerpt(&item.excerpt))));
                }
                out.push('\n');
            }
        }
        Page::Search { query, items, .. } => {
            out.push_str(&format!(
                "# {}\n\n",
                inline(&t!("zhihu-search-title", query = query.as_str()))
            ));
            if items.is_empty() {
                out.push_str(&format!("{}\n\n", t!("zhihu-empty")));
            }
            for item in items {
                out.push_str(&format!(
                    "- **[{}]({})** · {}",
                    inline(&item.title),
                    destination(&item.url()),
                    kind_label(item.kind)
                ));
                if let Some(author) = &item.author {
                    out.push_str(&format!(" · {}", inline(&author.name)));
                }
                if item.voteup > 0 {
                    out.push_str(&format!(
                        " · {}",
                        t!("zhihu-voteup", count = item.voteup.to_string())
                    ));
                }
                out.push('\n');
                if !item.excerpt.is_empty() {
                    out.push_str(&format!("  {}\n", inline(&excerpt(&item.excerpt))));
                }
                out.push('\n');
            }
        }
        Page::Question {
            question, answers, ..
        } => {
            out.push_str(&format!("# {}\n\n", inline(&question.title)));
            if question.answers > 0 || question.followers > 0 {
                out.push_str(&format!(
                    "> {}\n\n",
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
                out.push_str(&format!("## {}\n\n", inline(&author_name(answer))));
                out.push_str(&meta_line(answer, true));
                out.push_str(&html_to_markdown(answer.content.as_deref().unwrap_or("")));
                out.push_str("\n\n");
            }
        }
        Page::Single(item) => {
            out.push_str(&format!("# {}\n\n", inline(&item.title)));
            out.push_str(&format!("**{}**", inline(&author_name(item))));
            if let Some(headline) = item.author.as_ref().map(|a| &a.headline)
                && !headline.is_empty()
            {
                out.push_str(&format!(" · {}", inline(&one_line(headline))));
            }
            out.push_str("\n\n");
            out.push_str(&meta_line(item, true));
            if let (Kind::Answer, Some(q)) = (item.kind, &item.question_id) {
                out.push_str(&format!(
                    "[{}]({})\n\n",
                    t!("zhihu-all-answers"),
                    destination(&format!("https://www.zhihu.com/question/{q}"))
                ));
            }
            out.push_str("---\n\n");
            out.push_str(&html_to_markdown(item.content.as_deref().unwrap_or("")));
            out.push_str("\n\n");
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
    let raw = format!("{} - {}", item.title, author_name(item));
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
    let stem: String = cleaned.chars().take(80).collect();
    if stem.is_empty() {
        format!("{}-{}", item.kind.name(), item.id)
    } else {
        stem
    }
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

/// 回答、文章正文的 HTML 转成 Markdown：图片取原图地址，去掉知乎的外链跳转。
pub(crate) fn html_to_markdown(html: &str) -> String {
    let html = strip_element(html, "noscript");
    let html = rewrite_images(&html);
    let text = plinth_preview::markdown::from_html::from_html(&html).text;
    unwrap_links(&text)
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

/// 赞同数、日期与「收藏到本地」「原文」链接。
fn meta_line(item: &Item, save: bool) -> String {
    let mut parts = vec![t!("zhihu-voteup", count = item.voteup.to_string())];
    if item.comments > 0 {
        parts.push(t!("zhihu-comments", count = item.comments.to_string()));
    }
    if item.created > 0 {
        parts.push(date(item.created));
    }
    if save && item.content.is_some() {
        parts.push(format!(
            "[{}]({SCHEME}save/{}/{})",
            t!("zhihu-save"),
            item.kind.name(),
            item.id
        ));
    }
    format!("{}\n\n", parts.join(" · "))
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
fn inline(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if r"\`*_[]<>#|~$".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// 列表中的摘要：一行，最多 [`EXCERPT`] 个字。
fn excerpt(text: &str) -> String {
    let line = one_line(text);
    if line.chars().count() <= EXCERPT {
        return line;
    }
    let cut: String = line.chars().take(EXCERPT).collect();
    format!("{cut}…")
}

const EXCERPT: usize = 120;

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
fn rewrite_images(html: &str) -> String {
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
        if let Some(src) = src {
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
    // 解码后的地址放回 Markdown 链接，不能含括号和空白。
    String::from_utf8_lossy(&out)
        .replace(' ', "%20")
        .replace('(', "%28")
        .replace(')', "%29")
}
