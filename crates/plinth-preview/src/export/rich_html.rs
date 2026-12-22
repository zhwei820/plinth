//! 便携内联样式富文本（HTML）导出：专为微信公众号、飞书文档、Notion 与邮件客户端粘贴设计。

use std::fmt::Write as _;

use pulldown_cmark::{Alignment, CodeBlockKind, Event, HeadingLevel, Parser, Tag, TagEnd};

use super::{sanitize_css_color, sanitize_css_font_stack, sanitize_link_url, split_front_matter};

/// 内联富文本的样式配色与字体设置。
#[derive(Debug, Clone)]
pub struct RichStyle<'a> {
    /// 正文文字色。
    pub fg: &'a str,
    /// 次要说明文字色。
    pub muted: &'a str,
    /// 强调色（链接与引用左边框）。
    pub accent: &'a str,
    /// 代码块与行内代码底色。
    pub code_bg: &'a str,
    /// 引用块底色。
    pub quote_bg: &'a str,
    /// 分割线与表格边框色。
    pub border: &'a str,
    /// 正文字体栈。
    pub body_font: &'a str,
    /// 代码字体栈。
    pub code_font: &'a str,
}

/// 将 Markdown 渲染为 `(纯文本降级串, 带完整内联 style 属性的便携 HTML)`。
pub fn render_rich_html(markdown: &str, style: &RichStyle<'_>) -> (String, String) {
    render_rich_html_with_line_breaks(markdown, style, false, &mut |_| None)
}

/// Variant of `render_rich_html` that optionally preserves single newlines as visible breaks.
///
/// `embed` 收到图片地址，返回代替它的 `data:` 网址；返回 `None` 时保留原地址。
pub fn render_rich_html_with_line_breaks(
    markdown: &str,
    style: &RichStyle<'_>,
    preserve_line_breaks: bool,
    embed: &mut dyn FnMut(&str) -> Option<String>,
) -> (String, String) {
    let fg = sanitize_css_color(style.fg, "#111111");
    let muted = sanitize_css_color(style.muted, "#666666");
    let accent = sanitize_css_color(style.accent, "#0066cc");
    let code_bg = sanitize_css_color(style.code_bg, "#f5f5f5");
    let quote_bg = sanitize_css_color(style.quote_bg, "#fafafa");
    let border = sanitize_css_color(style.border, "#dddddd");
    let body_font = sanitize_css_font_stack(style.body_font, "sans-serif");
    let code_font = sanitize_css_font_stack(style.code_font, "monospace");

    let (_, body) = split_front_matter(markdown);
    let mut plain = String::new();
    let mut html = String::new();
    let _ = write!(
        html,
        "<section style=\"font-family:{};color:{};font-size:15px;line-height:1.7;\">",
        esc_attr(&body_font),
        esc_attr(&fg),
    );

    let mut table_head = false;
    let mut alignments: Vec<Alignment> = Vec::new();
    let mut col = 0usize;

    for event in Parser::new_ext(body, crate::markdown_options()) {
        match event {
            Event::Start(tag) => match tag {
                Tag::Heading { level, .. } => {
                    let (tag_name, size) = match level {
                        HeadingLevel::H1 => ("h1", "24px"),
                        HeadingLevel::H2 => ("h2", "20px"),
                        HeadingLevel::H3 => ("h3", "17px"),
                        HeadingLevel::H4 => ("h4", "15px"),
                        HeadingLevel::H5 => ("h5", "14px"),
                        HeadingLevel::H6 => ("h6", "13px"),
                    };
                    let _ = write!(
                        html,
                        "<{tag_name} style=\"font-size:{size};font-weight:700;margin:1.2em 0 0.5em;line-height:1.35;color:{};\">",
                        esc_attr(&fg)
                    );
                }
                Tag::Paragraph => {
                    html.push_str("<p style=\"margin:0.8em 0;\">");
                }
                Tag::BlockQuote(_) => {
                    let _ = write!(
                        html,
                        "<blockquote style=\"margin:1em 0;padding:10px 14px;border-left:3px solid {};background:{};color:{};\">",
                        esc_attr(&accent),
                        esc_attr(&quote_bg),
                        esc_attr(&muted),
                    );
                }
                Tag::CodeBlock(kind) => {
                    let lang = match kind {
                        CodeBlockKind::Fenced(l) if !l.trim().is_empty() => {
                            format!(" data-lang=\"{}\"", esc_attr(l.trim()))
                        }
                        _ => String::new(),
                    };
                    let _ = write!(
                        html,
                        "<pre{lang} style=\"background:{};padding:12px 14px;border-radius:6px;overflow-x:auto;font-family:{};font-size:13px;line-height:1.55;\"><code>",
                        esc_attr(&code_bg),
                        esc_attr(&code_font),
                    );
                }
                Tag::List(Some(start)) => {
                    let _ = write!(
                        html,
                        "<ol start=\"{start}\" style=\"padding-left:1.5em;margin:0.6em 0;\">"
                    );
                }
                Tag::List(None) => {
                    html.push_str("<ul style=\"padding-left:1.5em;margin:0.6em 0;\">");
                }
                Tag::Item => {
                    plain.push_str("• ");
                    html.push_str("<li style=\"margin:0.25em 0;\">");
                }
                Tag::Strong => html.push_str("<strong>"),
                Tag::Emphasis => html.push_str("<em>"),
                Tag::Strikethrough => html.push_str("<del>"),
                Tag::Link { dest_url, .. } => {
                    let href = if sanitize_link_url(&dest_url) {
                        dest_url.as_ref()
                    } else {
                        "#"
                    };
                    let _ = write!(
                        html,
                        "<a href=\"{}\" style=\"color:{};text-decoration:underline;\">",
                        esc_attr(href),
                        esc_attr(&accent)
                    );
                }
                Tag::Image {
                    dest_url, title, ..
                } => {
                    let embedded = embed(&dest_url);
                    let src = match &embedded {
                        Some(data) => data.as_str(),
                        None if sanitize_link_url(&dest_url) => dest_url.as_ref(),
                        None => "",
                    };
                    let _ = write!(
                        html,
                        "<img src=\"{}\" alt=\"{}\" style=\"max-width:100%;border-radius:6px;\"/>",
                        esc_attr(src),
                        esc_attr(&title)
                    );
                }
                Tag::Table(aligns) => {
                    alignments = aligns;
                    let _ = write!(
                        html,
                        "<table style=\"border-collapse:collapse;width:100%;margin:1em 0;border:1px solid {};\">",
                        esc_attr(&border)
                    );
                }
                Tag::TableHead => {
                    table_head = true;
                    html.push_str("<thead><tr>");
                }
                Tag::TableRow => {
                    col = 0;
                    html.push_str("<tr>");
                }
                Tag::TableCell => {
                    let align = alignments.get(col).copied().unwrap_or(Alignment::None);
                    let align_css = match align {
                        Alignment::Center => "text-align:center;",
                        Alignment::Right => "text-align:right;",
                        _ => "text-align:left;",
                    };
                    col += 1;
                    if table_head {
                        let _ = write!(
                            html,
                            "<th style=\"border:1px solid {};padding:8px 10px;background:{};{align_css}\">",
                            esc_attr(&border),
                            esc_attr(&code_bg),
                        );
                    } else {
                        let _ = write!(
                            html,
                            "<td style=\"border:1px solid {};padding:8px 10px;{align_css}\">",
                            esc_attr(&border)
                        );
                    }
                }
                _ => {}
            },
            Event::End(end) => match end {
                TagEnd::Heading(level) => {
                    let name = match level {
                        HeadingLevel::H1 => "h1",
                        HeadingLevel::H2 => "h2",
                        HeadingLevel::H3 => "h3",
                        HeadingLevel::H4 => "h4",
                        HeadingLevel::H5 => "h5",
                        HeadingLevel::H6 => "h6",
                    };
                    let _ = write!(html, "</{name}>");
                    push_newline(&mut plain);
                }
                TagEnd::Paragraph => {
                    html.push_str("</p>");
                    push_newline(&mut plain);
                }
                TagEnd::BlockQuote(_) => html.push_str("</blockquote>"),
                TagEnd::CodeBlock => {
                    html.push_str("</code></pre>");
                    push_newline(&mut plain);
                }
                TagEnd::List(true) => html.push_str("</ol>"),
                TagEnd::List(false) => html.push_str("</ul>"),
                TagEnd::Item => {
                    html.push_str("</li>");
                    push_newline(&mut plain);
                }
                TagEnd::Strong => html.push_str("</strong>"),
                TagEnd::Emphasis => html.push_str("</em>"),
                TagEnd::Strikethrough => html.push_str("</del>"),
                TagEnd::Link => html.push_str("</a>"),
                TagEnd::Table => {
                    html.push_str("</tbody></table>");
                    push_newline(&mut plain);
                }
                TagEnd::TableHead => {
                    table_head = false;
                    col = 0;
                    html.push_str("</tr></thead><tbody>");
                    push_newline(&mut plain);
                }
                TagEnd::TableRow => {
                    if plain.ends_with('\t') {
                        plain.pop();
                    }
                    html.push_str("</tr>");
                    push_newline(&mut plain);
                }
                TagEnd::TableCell => {
                    plain.push('\t');
                    html.push_str(if table_head { "</th>" } else { "</td>" });
                }
                _ => {}
            },
            Event::Text(text) => {
                plain.push_str(&text);
                html.push_str(&esc_text(&text));
            }
            Event::Code(code) => {
                plain.push_str(&code);
                let _ = write!(
                    html,
                    "<code style=\"font-family:{};background:{};padding:2px 5px;border-radius:4px;font-size:0.9em;\">{}</code>",
                    esc_attr(&code_font),
                    esc_attr(&code_bg),
                    esc_text(&code)
                );
            }
            Event::InlineMath(math) | Event::DisplayMath(math) => {
                plain.push_str(&math);
                html.push_str(&esc_text(&math));
            }
            Event::SoftBreak => {
                if preserve_line_breaks {
                    plain.push('\n');
                    html.push_str("<br/>");
                } else {
                    plain.push(' ');
                    html.push('\n');
                }
            }
            Event::HardBreak => {
                plain.push('\n');
                html.push_str("<br/>");
            }
            Event::Rule => {
                push_newline(&mut plain);
                let _ = write!(
                    html,
                    "<hr style=\"border:none;border-top:1px solid {};margin:1.5em 0;\"/>",
                    esc_attr(&border)
                );
            }
            Event::TaskListMarker(done) => {
                plain.push_str(if done { "[x] " } else { "[ ] " });
                html.push_str(if done { "☑ " } else { "☐ " });
            }
            // 安全原则：原文里的原始 HTML 不直接进入便携富文本剪贴板载荷。
            Event::Html(_) | Event::InlineHtml(_) | Event::FootnoteReference(_) => {}
        }
    }

    html.push_str("</section>");
    plain.truncate(plain.trim_end_matches('\n').len());
    (plain, html)
}

fn push_newline(plain: &mut String) {
    if !plain.ends_with('\n') {
        plain.push('\n');
    }
}

fn esc_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
    out
}

fn esc_attr(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(ch),
        }
    }
    out
}
