//! 单文件与独立资源目录 HTML 导出器：忠实承接当前主题配色与印刷排版规则。

use std::collections::HashSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use pulldown_cmark::{Event, Parser, Tag, html};

use super::{
    resolve_local_asset, sanitize_css_color, sanitize_css_font_stack, sanitize_css_page_size,
    sanitize_link_url, split_front_matter,
};

/// HTML 导出沿用的主题配色与排版指标。
#[derive(Debug, Clone)]
pub struct HtmlTheme<'a> {
    /// 页面背景色（CSS 十六进制，如 `#ffffff`）。
    pub bg: &'a str,
    /// 正文文字色。
    pub fg: &'a str,
    /// 次要说明文字色。
    pub muted: &'a str,
    /// 强调色（链接与提示块边条）。
    pub accent: &'a str,
    /// 分隔线与表格边框色。
    pub border: &'a str,
    /// 代码块与行内代码底色。
    pub code_bg: &'a str,
    /// 引用块底色。
    pub quote_bg: &'a str,
    /// 正文字体族栈。
    pub body_font: &'a str,
    /// 等宽代码字体族栈。
    pub code_font: &'a str,
    /// 正文字号（逻辑像素）。
    pub base_size: f32,
    /// 行高倍数。
    pub line_height: f32,
    /// 字间距（em）。
    pub letter_spacing: f32,
    /// 正文栏宽（像素）。
    pub content_width: f32,
    /// 打印 `@page` 纸张规格（如 `"A4"`、`"Letter"`、`"A5"`）。
    pub page_size_css: &'a str,
}

/// HTML 导出选项。
#[derive(Debug, Clone)]
pub struct HtmlExportOptions<'a> {
    /// 文档默认标题（YAML 中含 `title` 字段时优先使用后者）。
    pub title: &'a str,
    /// 源 Markdown 所在目录，用于解析相对图片路径。
    pub source_dir: Option<&'a Path>,
    /// 为 `true` 时将本地图片转为 Base64 `data:` URI 内联进单个 HTML 文件；为 `false` 时
    /// 收集到 `assets` 并改写为相对路径。
    pub inline_assets: bool,
    /// Render ordinary single newlines as visible `<br>` line breaks.
    pub preserve_line_breaks: bool,
    /// 主题外观配置。
    pub theme: HtmlTheme<'a>,
}

/// HTML 导出生成结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HtmlExportOutput {
    /// 完整的 HTML5 文档内容。
    pub html: String,
    /// 当 `inline_assets == false` 时需要随页面一同复制的资源 `(相对目标路径, 源路径)`。
    pub assets: Vec<(String, PathBuf)>,
    /// 内联进 HTML 的本地图片数量。
    pub inlined_images: usize,
}

/// 将 Markdown 文本渲染为带完整样式与打印分节保护的 HTML5 文档。
pub fn render_html(
    source: &str,
    out_stem: &str,
    options: &HtmlExportOptions<'_>,
) -> HtmlExportOutput {
    let (yaml_title, body) = split_front_matter(source);
    let title = yaml_title.as_deref().unwrap_or(options.title);
    let files_dir = format!("{}_files", sanitize_stem(out_stem));
    let mut used_names = HashSet::new();
    let mut assets = Vec::new();
    let mut inlined_images = 0usize;

    let parser = Parser::new_ext(body, crate::markdown_options());
    let events = parser.map(|mut event| {
        match &mut event {
            Event::Start(Tag::Link { dest_url, .. }) => {
                if !sanitize_link_url(dest_url) {
                    *dest_url = "#".into();
                }
            }
            Event::Start(Tag::Image { dest_url, .. }) => {
                if let Some(asset_path) = resolve_local_asset(options.source_dir, dest_url) {
                    if options.inline_assets {
                        if let Some(data_uri) = inline_data_uri(&asset_path) {
                            *dest_url = data_uri.into();
                            inlined_images += 1;
                        }
                    } else {
                        let name = unique_asset_name(&asset_path, &mut used_names);
                        let rel = format!("{files_dir}/{name}");
                        assets.push((rel.clone(), asset_path));
                        *dest_url = format!("./{rel}").into();
                    }
                }
            }
            Event::SoftBreak if options.preserve_line_breaks => {
                event = Event::HardBreak;
            }
            _ => {}
        }
        event
    });

    let mut body_html = String::new();
    html::push_html(&mut body_html, events);

    let theme = &options.theme;
    let page_size = sanitize_css_page_size(theme.page_size_css);
    let bg = sanitize_css_color(theme.bg, "#ffffff");
    let fg = sanitize_css_color(theme.fg, "#1f2328");
    let muted = sanitize_css_color(theme.muted, "#656d76");
    let accent = sanitize_css_color(theme.accent, "#0969da");
    let border = sanitize_css_color(theme.border, "#d0d7de");
    let code_bg = sanitize_css_color(theme.code_bg, "#f6f8fa");
    let quote_bg = sanitize_css_color(theme.quote_bg, "#f6f8fa");
    let body_font = sanitize_css_font_stack(theme.body_font, "sans-serif");
    let code_font = sanitize_css_font_stack(theme.code_font, "monospace");
    let base_size = if theme.base_size.is_finite() {
        theme.base_size
    } else {
        16.0
    };
    let line_height = if theme.line_height.is_finite() {
        theme.line_height
    } else {
        1.5
    };
    let letter_spacing = if theme.letter_spacing.is_finite() {
        theme.letter_spacing
    } else {
        0.0
    };
    let content_width = if theme.content_width.is_finite() {
        theme.content_width
    } else {
        720.0
    };
    let letter_spacing_css = if letter_spacing.abs() > f32::EPSILON {
        format!("\n  letter-spacing: {letter_spacing}em;")
    } else {
        String::new()
    };
    let css = format!(
        r#"@page {{ size: {page_size}; margin: 18mm; }}
:root {{
  --bg: {bg};
  --fg: {fg};
  --muted: {muted};
  --accent: {accent};
  --border: {border};
  --code-bg: {code_bg};
  --quote-bg: {quote_bg};
  --body-font: {body_font};
  --code-font: {code_font};
}}
* {{ box-sizing: border-box; }}
body {{
  margin: 0;
  padding: 40px 24px 64px;
  background: var(--bg);
  color: var(--fg);
  font-family: var(--body-font);
  font-size: {base_size:.1}px;
  line-height: {line_height:.2};{letter_spacing_css}
  -webkit-font-smoothing: antialiased;
}}
main {{
  max-width: {content_width:.0}px;
  margin: 0 auto;
}}
h1, h2, h3, h4, h5, h6 {{
  line-height: 1.3;
  margin: 1.5em 0 0.6em;
  break-after: avoid;
}}
h1 {{ font-size: 2em; border-bottom: 1px solid var(--border); padding-bottom: 0.3em; }}
h2 {{ font-size: 1.5em; border-bottom: 1px solid var(--border); padding-bottom: 0.25em; }}
p, ul, ol, blockquote, table, pre {{ margin: 0.9em 0; }}
a {{ color: var(--accent); text-decoration: none; }}
a:hover {{ text-decoration: underline; }}
code {{
  font-family: var(--code-font);
  font-size: 0.9em;
  background: var(--code-bg);
  padding: 0.15em 0.35em;
  border-radius: 4px;
}}
pre {{
  background: var(--code-bg);
  padding: 14px 16px;
  border-radius: 8px;
  overflow-x: auto;
  break-inside: avoid;
}}
pre code {{ background: transparent; padding: 0; font-size: 0.88em; }}
blockquote {{
  margin: 1em 0;
  padding: 0.6em 1em;
  border-left: 3px solid var(--accent);
  background: var(--quote-bg);
  color: var(--muted);
  border-radius: 0 6px 6px 0;
  break-inside: avoid;
}}
table {{
  border-collapse: collapse;
  width: 100%;
  break-inside: avoid;
}}
th, td {{
  border: 1px solid var(--border);
  padding: 8px 12px;
  text-align: left;
}}
th {{ background: var(--code-bg); font-weight: 600; }}
hr {{ border: none; border-top: 1px solid var(--border); margin: 1.8em 0; }}
img {{ max-width: 100%; height: auto; border-radius: 6px; break-inside: avoid; }}
@media print {{
  body {{ padding: 0; background: #ffffff; }}
  main {{ max-width: none; }}
}}"#,
    );

    let mut html = String::with_capacity(css.len() + body_html.len() + 256);
    let _ = write!(
        html,
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{}</title>\n<style>\n{css}\n</style>\n</head>\n<body>\n<main>\n{body_html}\n</main>\n</body>\n</html>\n",
        escape_html_text(title)
    );

    HtmlExportOutput {
        html,
        assets,
        inlined_images,
    }
}

/// 将 Markdown 导出为 HTML 文件；若关闭内联则在同目录下写入 `<stem>_files/` 资源目录。
///
/// # Errors
///
/// 创建目标目录、读取引用图片或写入输出文件失败时返回 `std::io::Error`。
pub fn write_html_export(
    source: &str,
    out_path: &Path,
    options: &HtmlExportOptions<'_>,
) -> std::io::Result<usize> {
    let stem = out_path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("export");
    let rendered = render_html(source, stem, options);
    if let Some(parent) = out_path.parent()
        && !parent.as_os_str().is_empty()
    {
        plinth_backend::fs::create_dir_all(parent)?;
    }
    plinth_backend::fs::write(out_path, rendered.html.as_bytes())?;
    let parent = out_path.parent().unwrap_or_else(|| Path::new(""));
    for (rel, src) in &rendered.assets {
        let dest = parent.join(rel);
        if let Some(dir) = dest.parent() {
            plinth_backend::fs::create_dir_all(dir)?;
        }
        let bytes = plinth_backend::fs::read(src)?;
        plinth_backend::fs::write(&dest, &bytes)?;
    }
    Ok(rendered.inlined_images + rendered.assets.len())
}

fn sanitize_stem(stem: &str) -> String {
    let clean: String = stem
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | ':' | ' ') {
                '-'
            } else {
                c
            }
        })
        .collect();
    if clean.is_empty() {
        "export".to_owned()
    } else {
        clean
    }
}

fn unique_asset_name(path: &Path, used: &mut HashSet<String>) -> String {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("image");
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .filter(|e| !e.is_empty());
    let mut n = 1usize;
    loop {
        let candidate = match (n, ext) {
            (1, Some(ext)) => format!("{stem}.{ext}"),
            (1, None) => stem.to_owned(),
            (k, Some(ext)) => format!("{stem}-{k}.{ext}"),
            (k, None) => format!("{stem}-{k}"),
        };
        if used.insert(candidate.clone()) {
            return candidate;
        }
        n += 1;
    }
}

/// 读取图片 `path`，返回 `data:` 网址；不是支持的图片格式或无法读取时为 `None`。
pub fn inline_data_uri(path: &Path) -> Option<String> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    let mime = match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "bmp" => "image/bmp",
        "ico" => "image/x-icon",
        _ => return None,
    };
    let bytes = plinth_backend::fs::read(path).ok()?;
    Some(format!("data:{mime};base64,{}", encode_base64(&bytes)))
}

fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = u32::from(chunk.get(1).copied().unwrap_or(0));
        let b2 = u32::from(chunk.get(2).copied().unwrap_or(0));
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((triple >> 6) & 0x3f) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(triple & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

fn escape_html_text(text: &str) -> String {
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
