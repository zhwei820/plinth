use super::html::{HtmlExportOptions, HtmlTheme, render_html, write_html_export};
use super::markdown::{MarkdownExportOptions, bundle_markdown, write_markdown_bundle};
use super::pdf::{PdfOutlineEntry, PdfPage, write_pdf};
use super::rich_html::{RichStyle, render_rich_html, render_rich_html_with_line_breaks};

fn sample_theme<'a>() -> HtmlTheme<'a> {
    HtmlTheme {
        bg: "#ffffff",
        fg: "#1f2328",
        muted: "#656d76",
        accent: "#0969da",
        border: "#d0d7de",
        code_bg: "#f6f8fa",
        quote_bg: "#f6f8fa",
        body_font: "system-ui, sans-serif",
        code_font: "ui-monospace, monospace",
        base_size: 16.0,
        line_height: 1.65,
        letter_spacing: 0.0,
        content_width: 760.0,
        page_size_css: "A4",
    }
}

#[test]
fn html_export_supports_inline_base64_and_external_asset_dir() {
    let dir = std::env::temp_dir().join(format!("plinth-export-html-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let img = dir.join("diagram.png");
    let png_stub = [137u8, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 0];
    std::fs::write(&img, png_stub).unwrap();

    let source = "---\ntitle: Spec Doc\n---\n\n# Heading\n\n![Pic](./diagram.png)\n\n[Bad](javascript:alert(1))\n";

    let inline = render_html(
        source,
        "out",
        &HtmlExportOptions {
            title: "Fallback",
            source_dir: Some(&dir),
            inline_assets: true,
            preserve_line_breaks: false,
            theme: sample_theme(),
        },
    );
    assert!(inline.html.contains("<title>Spec Doc</title>"));
    assert!(!inline.html.contains("title: Spec Doc"));
    assert!(inline.html.contains("data:image/png;base64,"));
    assert!(!inline.html.contains("javascript:"));
    assert_eq!(inline.inlined_images, 1);
    assert!(inline.assets.is_empty());

    let out_file = dir.join("dist/spec.html");
    let count = write_html_export(
        source,
        &out_file,
        &HtmlExportOptions {
            title: "Fallback",
            source_dir: Some(&dir),
            inline_assets: false,
            preserve_line_breaks: false,
            theme: sample_theme(),
        },
    )
    .unwrap();
    assert_eq!(count, 1);
    let written = std::fs::read_to_string(&out_file).unwrap();
    assert!(written.contains("./spec_files/diagram.png"));
    assert!(dir.join("dist/spec_files/diagram.png").is_file());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn markdown_bundle_rewrites_wikilinks_strips_yaml_and_copies_assets() {
    let dir = std::env::temp_dir().join(format!("plinth-export-md-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("imgs")).unwrap();
    std::fs::write(dir.join("imgs/shot.png"), [1u8, 2, 3, 4]).unwrap();

    let source = "---\ntags: [a, b]\n---\n\nSee [[Target Note|Alias]] and [[Plain]].\n\n```md\n[[KeepInsideCode]]\n```\n\n![Shot](imgs/shot.png)\n";
    let bundled = bundle_markdown(
        source,
        &MarkdownExportOptions {
            source_dir: Some(&dir),
            strip_front_matter: true,
            rewrite_wikilinks: true,
            assets_dir_name: "note.assets",
        },
    );
    assert!(!bundled.markdown.contains("tags:"));
    assert!(bundled.markdown.contains("[Alias](./Target%20Note.md)"));
    assert!(bundled.markdown.contains("[Plain](./Plain.md)"));
    assert!(bundled.markdown.contains("[[KeepInsideCode]]"));
    assert!(bundled.markdown.contains("![Shot](./note.assets/shot.png)"));

    let out_md = dir.join("out/note.md");
    let written = write_markdown_bundle(
        source,
        &out_md,
        &MarkdownExportOptions {
            source_dir: Some(&dir),
            strip_front_matter: false,
            rewrite_wikilinks: true,
            assets_dir_name: "note.assets",
        },
    )
    .unwrap();
    assert!(written.markdown.starts_with("---\ntags: [a, b]"));
    assert!(dir.join("out/note.assets/shot.png").is_file());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rich_html_emits_inline_styles_and_sanitizes_raw_html() {
    let md = "---\ntitle: Ignored\n---\n\n# Hello\n\nParagraph with **bold** and `code`.\n\n<script>alert(1)</script>\n";
    let (plain, html) = render_rich_html(
        md,
        &RichStyle {
            fg: "#111111",
            muted: "#666666",
            accent: "#0066cc",
            code_bg: "#f5f5f5",
            quote_bg: "#fafafa",
            border: "#dddddd",
            body_font: "sans-serif",
            code_font: "monospace",
        },
    );
    assert!(plain.contains("Hello"));
    assert!(plain.contains("Paragraph with bold and code."));
    assert!(html.contains("<h1 style="));
    assert!(html.contains("<code style="));
    assert!(!html.contains("<script>"));
    assert!(!html.contains("Ignored"));
}

#[test]
fn pdf_writer_builds_valid_pdf_with_pages_and_outlines() {
    let bytes = write_pdf(
        "测试标题",
        &[
            PdfPage {
                width_pt: 595.28,
                height_pt: 841.89,
                pixel_width: 2,
                pixel_height: 2,
                rgb: vec![255; 2 * 2 * 3],
            },
            PdfPage {
                width_pt: 595.28,
                height_pt: 841.89,
                pixel_width: 2,
                pixel_height: 2,
                rgb: vec![240; 2 * 2 * 3],
            },
        ],
        &[
            PdfOutlineEntry {
                title: "Chapter 1".to_owned(),
                page_index: 0,
                top_pt: 780.0,
            },
            PdfOutlineEntry {
                title: "Chapter 2".to_owned(),
                page_index: 1,
                top_pt: 780.0,
            },
        ],
    );
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.starts_with("%PDF-1.4\n"));
    assert!(text.contains("/Type /Catalog"));
    assert!(text.contains("/Count 2"));
    assert!(text.contains("/Type /Outlines"));
    assert!(text.contains("/PageMode /UseOutlines"));
    assert!(text.contains("/FlateDecode"));
    assert!(text.contains("xref\n"));
    assert!(text.ends_with("%%EOF\n"));
}

#[test]
fn html_and_rich_html_respect_preserve_line_breaks() {
    let source = "第一行说明\n第二行 ~~旧文~~\n";
    let preserved = render_html(
        source,
        "out",
        &HtmlExportOptions {
            title: "Doc",
            source_dir: None,
            inline_assets: true,
            preserve_line_breaks: true,
            theme: sample_theme(),
        },
    );
    assert!(
        preserved.html.contains("第一行说明<br"),
        "{}",
        preserved.html
    );

    let folded = render_html(
        source,
        "out",
        &HtmlExportOptions {
            title: "Doc",
            source_dir: None,
            inline_assets: true,
            preserve_line_breaks: false,
            theme: sample_theme(),
        },
    );
    assert!(!folded.html.contains("<br"), "{}", folded.html);

    let style = RichStyle {
        fg: "#111111",
        muted: "#666666",
        accent: "#0066cc",
        code_bg: "#f5f5f5",
        quote_bg: "#fafafa",
        border: "#dddddd",
        body_font: "sans-serif",
        code_font: "monospace",
    };
    let (plain_keep, html_keep) =
        render_rich_html_with_line_breaks(source, &style, true, &mut |_| None);
    assert!(plain_keep.contains("第一行说明\n第二行"), "{plain_keep:?}");
    assert!(html_keep.contains("第一行说明<br/>"), "{html_keep}");

    let (plain_fold, html_fold) =
        render_rich_html_with_line_breaks(source, &style, false, &mut |_| None);
    assert!(plain_fold.contains("第一行说明 第二行"), "{plain_fold:?}");
    assert!(!html_fold.contains("<br"), "{html_fold}");
}

#[test]
fn html_and_rich_html_sanitize_css_injection_and_style_breakout() {
    let malicious_font = "Inter\"; }</style><script>alert(1)</script><style>, sans-serif";
    let malicious_color = "#ffffff; background: url(https://evil.example/a.png)";
    let rendered = render_html(
        "# Clean",
        "out",
        &HtmlExportOptions {
            title: "Safe",
            source_dir: None,
            inline_assets: true,
            preserve_line_breaks: false,
            theme: HtmlTheme {
                bg: malicious_color,
                fg: "</style><script>alert(2)</script>",
                muted: "red; expression(alert(3))",
                accent: "#0969da",
                border: "#d0d7de",
                code_bg: "#f6f8fa",
                quote_bg: "#f6f8fa",
                body_font: malicious_font,
                code_font: "Mono</style><img src=x onerror=alert(4)>",
                base_size: f32::NAN,
                line_height: 1.5,
                letter_spacing: 0.0,
                content_width: 720.0,
                page_size_css: "A4; } </style><script>alert(5)</script>",
            },
        },
    );
    assert!(
        !rendered.html.contains("</style><script>"),
        "{}",
        rendered.html
    );
    assert!(!rendered.html.contains("<script>"), "{}", rendered.html);
    assert!(!rendered.html.contains("url("), "{}", rendered.html);
    assert!(!rendered.html.contains("expression("), "{}", rendered.html);
    assert!(rendered.html.contains("<style>"), "{}", rendered.html);
    assert!(
        rendered.html.contains("--bg: #ffffff;"),
        "{}",
        rendered.html
    );

    let (_, rich) = render_rich_html(
        "# Clean",
        &RichStyle {
            fg: malicious_color,
            muted: "#666666",
            accent: "#0066cc",
            code_bg: "#f5f5f5",
            quote_bg: "#fafafa",
            border: "#dddddd",
            body_font: malicious_font,
            code_font: "Mono\"; background: url(https://evil.example); \"",
        },
    );
    assert!(!rich.contains("<script>"), "{rich}");
    assert!(!rich.contains("url("), "{rich}");
    assert!(rich.contains("color:#111111;"), "{rich}");
}
