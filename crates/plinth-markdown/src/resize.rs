//! 改写图片原文中写明的大小：`![alt](src)` 改为带宽度的 `<img>`，`<img>` 改写宽度属性。

use std::ops::Range;

use pulldown_cmark::{Event, LinkType, Parser, Tag, TagEnd};

use crate::convert::html_attr;

/// 写入 `<img>` 的宽度。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Width {
    /// 逻辑像素（等于 CSS 像素）。
    Px(u32),
    /// 占行宽的百分比。
    Percent(u32),
}

/// 把 `text` 开头的图片改为宽度 `width`；`width` 为 `None` 时去掉写明的大小。
///
/// `text` 从 `![` 或 `<img` 起，到所在顶层块的末尾；`standalone` 表示图片位于顶层块开头、
/// 不在 HTML 块中，此时去掉大小后的 `<img>` 改为 `![alt](src)`。返回要替换的字节范围（相对
/// `text`）和新文字；无法识别或无需修改时返回 `None`。
pub fn resize(
    text: &str,
    width: Option<Width>,
    standalone: bool,
) -> Option<(Range<usize>, String)> {
    if text.starts_with("![") {
        return markdown(text, width);
    }
    let at = img_tags(text).next().filter(|at| at.start == 0)?;
    html(text, at, width, standalone)
}

/// 返回从 `text` 开头起算的第一张图片源码的字节范围（`![alt](src)` 或 `<img ...>`）。
pub fn image_span(text: &str) -> Option<Range<usize>> {
    if text.starts_with("![") {
        let mut range = None;
        for (event, at) in Parser::new_ext(text, super::options()).into_offset_iter() {
            match event {
                Event::Start(Tag::Image { .. }) if at.start == 0 => range = Some(at),
                Event::End(TagEnd::Image) if range.is_some() => return range,
                _ if range.is_none() && at.start > 0 => return None,
                _ => {}
            }
        }
        return None;
    }
    img_tags(text).next().filter(|at| at.start == 0)
}

/// [`images`] 中地址为 `http(s)` 的图片。
pub fn remote_images(text: &str) -> Vec<(Range<usize>, String)> {
    let mut found = images(text);
    found.retain(|(_, url)| {
        let scheme = url.get(..8).unwrap_or(url).to_ascii_lowercase();
        scheme.starts_with("https://") || scheme.starts_with("http://")
    });
    found
}

/// 依次返回全文 `text` 中的图片：源码的字节范围和地址。
///
/// 只含能用 [`replace_src`] 改写的写法（`![alt](src)` 和 `<img>`），代码和引用式图片不在其中。
pub fn images(text: &str) -> Vec<(Range<usize>, String)> {
    let mut found = Vec::new();
    if !text.contains("![") && !text.contains('<') {
        return found;
    }
    for (event, at) in Parser::new_ext(text, super::options()).into_offset_iter() {
        match event {
            Event::Start(Tag::Image {
                link_type: LinkType::Inline,
                dest_url,
                ..
            }) => found.push((at, dest_url.into_string())),
            Event::Start(Tag::HtmlBlock) | Event::InlineHtml(_) => {
                for tag in img_tags(&text[at.clone()]) {
                    let tag = at.start + tag.start..at.start + tag.end;
                    let src = attributes(&text[tag.start + 4..tag.end - 1])
                        .into_iter()
                        .find(|attr| attr.name.eq_ignore_ascii_case("src"))
                        .and_then(|attr| attr.value);
                    if let Some(src) = src {
                        found.push((tag, crate::html::decode_entities(&src)));
                    }
                }
            }
            _ => {}
        }
    }
    found
}

/// 替换 `text` 开头图片的地址为 `new_src`，保留原有的替代文字（含 `|W` 尺寸后缀）、
/// 标题和 HTML `<img>` 上的其他属性；无需修改或无法识别时返回 `None`。
pub fn replace_src(text: &str, new_src: &str) -> Option<(Range<usize>, String)> {
    if text.starts_with("![") {
        let (mut range, mut found) = (0..0, None);
        for (event, at) in Parser::new_ext(text, super::options()).into_offset_iter() {
            match event {
                Event::Start(Tag::Image { title, .. }) if at.start == 0 => {
                    range = at;
                    found = Some(title.into_string());
                }
                Event::End(TagEnd::Image) if found.is_some() => break,
                _ if found.is_none() && at.start > 0 => return None,
                _ => {}
            }
        }
        let title = found?;
        let raw_alt = alt_source(&text[range.clone()])?;
        let mut new = format!(
            "![{}]({}",
            &text[range.start + raw_alt.start..range.start + raw_alt.end],
            crate::convert::destination(new_src),
        );
        if !title.is_empty() {
            let escaped = title.replace('\\', "\\\\").replace('"', "\\\"");
            new.push_str(&format!(" \"{escaped}\""));
        }
        new.push(')');
        return (new != text[range.clone()]).then_some((range, new));
    }
    let tag = img_tags(text).next().filter(|at| at.start == 0)?;
    let raw = &text[tag.clone()];
    let inner_end = raw.len() - 1 - usize::from(raw[..raw.len() - 1].trim_end().ends_with('/'));
    let inner = &raw[4..inner_end];
    let close = &raw[inner_end..];
    let mut kept = String::new();
    let mut replaced = false;
    for attr in attributes(inner) {
        kept.push(' ');
        if attr.name.eq_ignore_ascii_case("src") {
            kept.push_str(&format!("src=\"{}\"", html_attr(new_src)));
            replaced = true;
        } else {
            kept.push_str(attr.raw.trim());
        }
    }
    if !replaced {
        kept.push_str(&format!(" src=\"{}\"", html_attr(new_src)));
    }
    let new = format!("<img{kept}{}", close.trim_start());
    (new != raw).then_some((tag, new))
}

/// 计算从全文 `full` 中删除位于 `img_start`（所属块结尾为 `block_end`）的图片时
/// 应当移除的字节范围：独占整行或独立单图 `<p>` 容器时连带移除空行，行内图片仅移除自身。
pub fn delete_range(full: &str, img_start: usize, block_end: usize) -> Option<Range<usize>> {
    let end = block_end.min(full.len());
    let tail = full.get(img_start..end)?;
    let span = image_span(tail)?;
    let img_end = img_start + span.end;

    let line_start = line_start_at(full, img_start);
    let line_end = line_end_at(full, img_end);
    let solo_line = full[line_start..img_start]
        .chars()
        .all(|c| c == ' ' || c == '\t')
        && full[img_end..line_end]
            .chars()
            .all(|c| c == ' ' || c == '\t');
    if !solo_line {
        let trailing_space = full.get(img_end..img_end + 1) == Some(" ")
            && (img_start == line_start
                || full.get(img_start.saturating_sub(1)..img_start) == Some(" "));
        let del_end = img_end + usize::from(trailing_space);
        return Some(img_start..del_end);
    }

    let (mut del_start, mut del_end) =
        single_image_p_wrapper(full, img_start, img_end, end).unwrap_or((line_start, line_end));

    let after_nl = newline_len_after(full, del_end);
    if del_start == 0 {
        del_end += after_nl;
        del_end += blank_line_len_after(full, del_end);
    } else if after_nl > 0 {
        del_end += after_nl;
        let prev_nl = newline_len_before(full, del_start);
        let prev_is_blank = prev_nl > 0 && is_blank_line_before(full, del_start - prev_nl);
        let after_blank = blank_line_len_after(full, del_end);
        if prev_is_blank && after_blank > 0 {
            del_end += after_blank;
        } else if del_end == full.len() && prev_is_blank {
            del_start -= prev_nl;
        }
    } else {
        del_start -= newline_len_before(full, del_start);
    }
    Some(del_start..del_end)
}

fn line_start_at(text: &str, at: usize) -> usize {
    text[..at].rfind('\n').map_or(0, |i| i + 1)
}

fn line_end_at(text: &str, at: usize) -> usize {
    text[at..].find('\n').map_or(text.len(), |i| {
        let e = at + i;
        if e > at && text.as_bytes()[e - 1] == b'\r' {
            e - 1
        } else {
            e
        }
    })
}

fn newline_len_after(text: &str, at: usize) -> usize {
    match text.as_bytes().get(at) {
        Some(b'\r') if text.as_bytes().get(at + 1) == Some(&b'\n') => 2,
        Some(b'\n') => 1,
        _ => 0,
    }
}

fn newline_len_before(text: &str, at: usize) -> usize {
    if at >= 2 && text.as_bytes()[at - 2..at] == *b"\r\n" {
        2
    } else if at >= 1 && text.as_bytes()[at - 1] == b'\n' {
        1
    } else {
        0
    }
}

fn blank_line_len_after(text: &str, at: usize) -> usize {
    let line_end = line_end_at(text, at);
    if !text[at..line_end].chars().all(|c| c == ' ' || c == '\t') {
        return 0;
    }
    let nl = newline_len_after(text, line_end);
    if nl > 0 { line_end - at + nl } else { 0 }
}

fn is_blank_line_before(text: &str, line_end: usize) -> bool {
    let start = line_start_at(text, line_end);
    text[start..line_end].chars().all(|c| c == ' ' || c == '\t')
}

/// 若 `img_start..img_end` 被单个 `<p ...>...</p>` 块包裹且没有其他文字或图片，
/// 返回该 `<p>` 块覆盖的整行起止偏移。
fn single_image_p_wrapper(
    full: &str,
    img_start: usize,
    img_end: usize,
    block_end: usize,
) -> Option<(usize, usize)> {
    let before = &full[..img_start];
    let lower_before = before.to_ascii_lowercase();
    let mut scan = before.len();
    let p_start = loop {
        let found = lower_before[..scan].rfind("<p")?;
        let after = lower_before.as_bytes().get(found + 2).copied();
        if matches!(
            after,
            Some(b'>') | Some(b' ') | Some(b'\t') | Some(b'\r') | Some(b'\n')
        ) {
            break found;
        }
        scan = found;
    };
    let between_before = &full[p_start..img_start];
    if between_before.to_ascii_lowercase().contains("</p")
        || between_before.contains("\n\n")
        || between_before.contains("\r\n\r\n")
    {
        return None;
    }
    let p_open_end = tag_end(full, p_start + 2)?;
    if p_open_end > img_start {
        return None;
    }

    let after = &full[img_end..block_end.min(full.len())];
    let lower_after = after.to_ascii_lowercase();
    let mut from = 0;
    let (close_rel, close_end_rel) = loop {
        let rel = lower_after[from..].find("</p")?;
        let abs_rel = from + rel;
        let rest_start = abs_rel + 3;
        if let Some(gt) = lower_after[rest_start..].find('>')
            && lower_after[rest_start..rest_start + gt]
                .chars()
                .all(|c| c.is_ascii_whitespace())
        {
            break (abs_rel, rest_start + gt + 1);
        }
        from = rest_start;
    };
    let p_close_start = img_end + close_rel;
    let p_close_end = img_end + close_end_rel;

    let inner_before = full[p_open_end..img_start].trim();
    let inner_after = full[img_end..p_close_start].trim();
    let solo = (inner_before.is_empty() && inner_after.is_empty())
        || (inner_before.to_ascii_lowercase().starts_with("<a")
            && tag_end(inner_before, 2) == Some(inner_before.len())
            && inner_after.eq_ignore_ascii_case("</a>"));
    if !solo {
        return None;
    }

    let p_line_start = line_start_at(full, p_start);
    let p_line_end = line_end_at(full, p_close_end);
    if !full[p_line_start..p_start]
        .chars()
        .all(|c| c == ' ' || c == '\t')
        || !full[p_close_end..p_line_end]
            .chars()
            .all(|c| c == ' ' || c == '\t')
    {
        return None;
    }
    Some((p_line_start, p_line_end))
}

/// 改写 `![alt](src "title")`：写宽度时改为 `<img>`，去掉大小时只去掉替代文字末尾的 `|W`。
fn markdown(text: &str, width: Option<Width>) -> Option<(Range<usize>, String)> {
    let (mut alt, mut range, mut found) = (String::new(), 0..0, None);
    for (event, at) in Parser::new_ext(text, super::options()).into_offset_iter() {
        match event {
            Event::Start(Tag::Image {
                dest_url, title, ..
            }) if at.start == 0 => {
                range = at;
                found = Some((dest_url.into_string(), title.into_string()));
            }
            Event::Text(t) | Event::Code(t) if found.is_some() => alt.push_str(&t),
            Event::End(TagEnd::Image) if found.is_some() => break,
            _ if found.is_none() && at.start > 0 => return None,
            _ => {}
        }
    }
    let (src, title) = found?;
    let raw_alt = alt_source(&text[range.clone()])?;
    let width = match width {
        Some(width) => width,
        None => {
            let (kept, ..) = split_alt_size(&text[raw_alt.clone()])?;
            return Some((raw_alt.start..raw_alt.end, kept.to_owned()));
        }
    };
    let alt = split_alt_size(&alt).map_or(alt.as_str(), |(alt, ..)| alt);
    let mut out = format!(
        "<img src=\"{}\" alt=\"{}\"",
        html_attr(&src),
        html_attr(alt)
    );
    if !title.is_empty() {
        out.push_str(&format!(" title=\"{}\"", html_attr(&title)));
    }
    out.push_str(&format!(" width=\"{}\">", value(width)));
    Some((range, out))
}

/// 返回 `![alt](…)` 中替代文字的字节范围。
fn alt_source(image: &str) -> Option<Range<usize>> {
    let mut depth = 0usize;
    let mut chars = image.char_indices().skip(2);
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '[' => depth += 1,
            ']' if depth == 0 => return Some(2..i),
            ']' => depth -= 1,
            _ => {}
        }
    }
    None
}

/// 依次返回 `text` 中各个 `<img>` 标签的字节范围（含尖括号）。
fn img_tags(text: &str) -> impl Iterator<Item = Range<usize>> + '_ {
    let lower = text.to_ascii_lowercase();
    let mut from = 0;
    std::iter::from_fn(move || {
        loop {
            let at = from + lower[from..].find("<img")?;
            from = at + 4;
            if !lower[from..].starts_with(|c: char| c.is_whitespace() || c == '/' || c == '>') {
                continue;
            }
            let end = tag_end(text, from)?;
            from = end;
            return Some(at..end);
        }
    })
}

/// 返回从 `from` 起引号之外第一个 `>` 之后的位置。
fn tag_end(text: &str, from: usize) -> Option<usize> {
    let mut quote = None;
    for (i, c) in text[from..].char_indices() {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), c) if c == q => quote = None,
            (None, '>') => return Some(from + i + 1),
            _ => {}
        }
    }
    None
}

/// 改写 `<img>` 标签 `text[tag]`：去掉 `width`、`height` 属性和 `style` 中的大小，写宽度时
/// 加上 `width` 属性；只剩 `src`、`alt`、`title` 且 `standalone` 时改为 `![alt](src)`。
fn html(
    text: &str,
    tag: Range<usize>,
    width: Option<Width>,
    standalone: bool,
) -> Option<(Range<usize>, String)> {
    let raw = &text[tag.clone()];
    let inner_end = raw.len() - 1 - usize::from(raw[..raw.len() - 1].trim_end().ends_with('/'));
    let inner = &raw[4..inner_end];
    let close = &raw[inner_end..];
    let mut kept = String::new();
    let (mut src, mut alt, mut title, mut plain) = (None, String::new(), None, true);
    for attr in attributes(inner) {
        let name = attr.name.to_ascii_lowercase();
        match name.as_str() {
            "width" | "height" => continue,
            "style" => {
                let style = without_size(attr.value.as_deref().unwrap_or_default());
                if !style.is_empty() {
                    kept.push_str(&format!(" style=\"{}\"", html_attr(&style)));
                    plain = false;
                }
                continue;
            }
            "src" => src = attr.value.clone(),
            "alt" => alt = attr.value.clone().unwrap_or_default(),
            "title" => title = attr.value.clone(),
            _ => plain = false,
        }
        kept.push(' ');
        kept.push_str(attr.raw.trim());
    }
    let new = match width {
        Some(width) => format!(
            "<img{kept} width=\"{}\"{}",
            value(width),
            close.trim_start()
        ),
        None if plain && standalone => {
            let src = super::html::decode_entities(&src?);
            let alt = super::html::decode_entities(&alt);
            let title = title.map(|t| super::html::decode_entities(&t));
            image_markdown(&alt, &src, title.as_deref())
        }
        None => format!("<img{kept}{}", close.trim_start()),
    };
    (new != raw).then_some((tag, new))
}

/// HTML 属性：原文、名字和值（已去掉引号，实体未解码）。
struct Attribute<'a> {
    raw: &'a str,
    name: &'a str,
    value: Option<String>,
}

/// 依次读出 `<img` 与 `>` 之间 `inner` 中的各个属性。
fn attributes(inner: &str) -> Vec<Attribute<'_>> {
    let bytes = inner.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let start = i;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let name_start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() && !b"=/>".contains(&bytes[i]) {
            i += 1;
        }
        let name = &inner[name_start..i];
        let mut j = i;
        while j < bytes.len() && bytes[j].is_ascii_whitespace() {
            j += 1;
        }
        let mut value = None;
        if bytes.get(j) == Some(&b'=') {
            j += 1;
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            let (v, end) = match bytes.get(j) {
                Some(&q @ (b'"' | b'\'')) => {
                    let end = inner[j + 1..]
                        .find(q as char)
                        .map_or(inner.len(), |k| j + 1 + k);
                    (&inner[j + 1..end], (end + 1).min(inner.len()))
                }
                _ => {
                    let end = inner[j..]
                        .find(|c: char| c.is_whitespace())
                        .map_or(inner.len(), |k| j + k);
                    (&inner[j..end], end)
                }
            };
            value = Some(v.to_owned());
            i = end;
        }
        if name.is_empty() {
            // 跳过不构成属性名的字符（如单独的 `/`）。
            i = i.max(start + 1);
            continue;
        }
        out.push(Attribute {
            raw: &inner[start..i],
            name,
            value,
        });
    }
    out
}

/// 去掉 CSS 声明 `style` 中的 `width`、`height`、`zoom`。
fn without_size(style: &str) -> String {
    let kept: Vec<&str> = style
        .split(';')
        .map(str::trim)
        .filter(|d| !d.is_empty())
        .filter(|d| {
            let name = d
                .split(':')
                .next()
                .unwrap_or_default()
                .trim()
                .to_ascii_lowercase();
            !matches!(name.as_str(), "width" | "height" | "zoom")
        })
        .collect();
    kept.join("; ")
}

fn value(width: Width) -> String {
    match width {
        Width::Px(px) => px.to_string(),
        Width::Percent(p) => format!("{p}%"),
    }
}

/// 写成 `![alt](src "title")`，`alt` 中的方括号和反斜杠、`title` 中的引号和反斜杠转义。
fn image_markdown(alt: &str, src: &str, title: Option<&str>) -> String {
    let mut out = String::from("![");
    for c in alt.chars() {
        if matches!(c, '[' | ']' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push_str("](");
    out.push_str(&crate::convert::destination(src));
    if let Some(title) = title {
        let title = title.replace('\\', "\\\\").replace('"', "\\\"");
        out.push_str(&format!(" \"{title}\""));
    }
    out.push(')');
    out
}

/// 取出替代文字末尾的尺寸（`|300`、`|300x200`），并从替代文字中去掉。
pub(super) fn alt_size(image: &mut super::Image) {
    if let Some((alt, w, h)) = split_alt_size(&image.alt) {
        image.width = Some(super::Length::Px(w));
        image.height = h;
        image.alt = alt.to_owned();
    }
}

/// 拆分替代文字末尾的 `|W` 或 `|WxH`，返回其前的文字、宽和高；
/// 没有尺寸或宽、高为 0 时返回 `None`。
pub(super) fn split_alt_size(alt: &str) -> Option<(&str, u32, Option<u32>)> {
    let (alt, size) = alt.rsplit_once('|')?;
    let (w, h) = match size.split_once('x') {
        Some((w, h)) => (w, Some(h)),
        None => (size, None),
    };
    let w = w.trim().parse::<u32>().ok().filter(|&w| w > 0)?;
    let h = match h.map(|h| h.trim().parse::<u32>()) {
        Some(Ok(h)) if h > 0 => Some(h),
        Some(_) => return None,
        None => None,
    };
    Some((alt.trim_end(), w, h))
}

#[cfg(test)]
mod tests;
