//! 文档导出（PDF、HTML、PNG 长图、洁净标准 Markdown、DOCX）与便携富文本复制。

#[cfg(not(target_arch = "wasm32"))]
mod pandoc;
#[cfg(not(target_arch = "wasm32"))]
mod raster;

use std::borrow::Cow;
#[cfg(not(target_arch = "wasm32"))]
use std::path::{Path, PathBuf};

use plinth_config::ExportPreset;
#[cfg(not(target_arch = "wasm32"))]
use plinth_config::{FrontMatterExport, PdfPageSize};
#[cfg(not(target_arch = "wasm32"))]
use plinth_editor::DocumentId;
use plinth_i18n::t;
use plinth_preview::export::html::inline_data_uri;
#[cfg(not(target_arch = "wasm32"))]
use plinth_preview::export::html::{HtmlExportOptions, HtmlTheme, write_html_export};
#[cfg(not(target_arch = "wasm32"))]
use plinth_preview::export::markdown::{MarkdownExportOptions, write_markdown_bundle};
use plinth_preview::export::rich_html::{RichStyle, render_rich_html_with_line_breaks};
use plinth_theme::Rgba;

use crate::app::preview::markdown::local_target;
#[cfg(not(target_arch = "wasm32"))]
use crate::app::workspace::files::Pick;
use crate::app::{App, NoticeKind};

const DEFAULT_BODY_FONT_STACK: &str = "-apple-system, BlinkMacSystemFont, \"Segoe UI\", \"PingFang SC\", \"Hiragino Sans GB\", \"Microsoft YaHei\", sans-serif";
const DEFAULT_CODE_FONT_STACK: &str =
    "ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, \"Liberation Mono\", monospace";

/// 支持的文档导出格式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    /// 分页 PDF 文档（含 `/Outlines` 书签大纲与可选页码）。
    Pdf,
    /// 自包含或带 `<stem>_files/` 目录的 HTML5 文档。
    Html,
    /// 高清 PNG 长图。
    Png,
    /// 标准通用 Markdown 打包（含资源复制与 `[[WikiLink]]` 改写）。
    Markdown,
    /// 经由外部 Pandoc 转换的 Word `.docx` 文档。
    Docx,
}

impl ExportFormat {
    /// 文件扩展名（不含前导点号）。
    pub(crate) const fn extension(self) -> &'static str {
        match self {
            Self::Pdf => "pdf",
            Self::Html => "html",
            Self::Png => "png",
            Self::Markdown => "md",
            Self::Docx => "docx",
        }
    }

    /// 系统保存面板的默认建议文件名。
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn default_filename(self, doc_path: Option<&Path>) -> String {
        let stem = doc_path
            .and_then(|p| p.file_stem())
            .and_then(|s| s.to_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Untitled");
        format!("{stem}.{}", self.extension())
    }
}

/// 结合当前启用预设与 `config` 中单项覆盖后的有效导出参数。
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone)]
pub(crate) struct EffectiveExportOptions {
    pub(crate) pdf_page_size: PdfPageSize,
    pub(crate) pdf_include_outline: bool,
    pub(crate) pdf_header_footer: bool,
    pub(crate) html_inline_assets: bool,
    pub(crate) image_scale: f32,
    pub(crate) markdown_front_matter: FrontMatterExport,
    pub(crate) markdown_wikilinks_to_relative: bool,
}

/// 复制为富文本时嵌入的本地图片的总大小上限（字节）：剪贴板内容整个留在内存中。
const RICH_IMAGES_MAX: u64 = 50 * 1024 * 1024;

impl App {
    /// 返回当前启用的导出预设。
    pub(crate) fn active_export_preset(&self) -> &ExportPreset {
        self.export_presets.active()
    }

    /// 返回设置菜单中展示的预设名称。
    pub(crate) fn export_preset_label(&self, index: usize) -> Cow<'_, str> {
        let Some(preset) = self.export_presets.presets.get(index) else {
            return Cow::Borrowed("");
        };
        match preset.id.as_str() {
            "default" if preset.name == "Default" => Cow::Borrowed(t!("export-preset-default")),
            "share" if preset.name == "Clean Share" => Cow::Borrowed(t!("export-preset-share")),
            "compact" if preset.name == "Compact Reading" => {
                Cow::Borrowed(t!("export-preset-compact"))
            }
            _ => Cow::Borrowed(&preset.name),
        }
    }

    /// 切换当前启用的导出预设，并同步写入 `config` 中的单项导出设置。
    pub(crate) fn select_export_preset(&mut self, index: usize) {
        let Some(preset) = self.export_presets.presets.get(index).cloned() else {
            return;
        };
        if !self.export_presets.set_active(&preset.id) {
            return;
        }
        self.config.export_pdf_page_size = Some(preset.pdf_page_size);
        self.config.export_html_inline_assets = Some(preset.html_inline_assets);
        self.config.export_markdown_front_matter = Some(preset.markdown_front_matter);
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(path) = plinth_config::export_presets_path()
            && let Err(error) = self.export_presets.save_to(&path)
        {
            self.notify(
                NoticeKind::Error,
                t!("export-failed", error = error.to_string()),
            );
        }
        self.save_config();
        self.request_redraw();
    }

    /// 打开或初始化 `<config_dir>/export-presets.json`。
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn open_export_presets_file(&mut self) {
        let Some(path) = plinth_config::export_presets_path() else {
            self.notify(NoticeKind::Warning, t!("export-presets-unavailable"));
            return;
        };
        if !self.may_be_file(&path)
            && let Err(error) = self.export_presets.save_to(&path)
        {
            self.notify(
                NoticeKind::Error,
                t!("export-failed", error = error.to_string()),
            );
            return;
        }
        if self.settings.standalone {
            self.link
                .shared
                .request(crate::plinth::Request::SettingsOpenFile(path));
        } else {
            self.close_settings();
            self.open_path(&path);
        }
    }

    /// 返回当前生效的导出参数（以单项配置覆盖预设中的同名项）。
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn effective_export_options(&self) -> EffectiveExportOptions {
        let preset = self.active_export_preset();
        EffectiveExportOptions {
            pdf_page_size: self
                .config
                .export_pdf_page_size
                .unwrap_or(preset.pdf_page_size),
            pdf_include_outline: preset.pdf_include_outline,
            pdf_header_footer: preset.pdf_header_footer,
            html_inline_assets: self
                .config
                .export_html_inline_assets
                .unwrap_or(preset.html_inline_assets),
            image_scale: preset.image_scale.clamp(1.0, 3.0),
            markdown_front_matter: self
                .config
                .export_markdown_front_matter
                .unwrap_or(preset.markdown_front_matter),
            markdown_wikilinks_to_relative: preset.markdown_wikilinks_to_relative,
        }
    }

    /// 触发指定格式的导出：弹出系统保存面板（桌面端）。
    pub(crate) fn start_export(&mut self, format: ExportFormat) {
        let Some(doc) = self.editor.active() else {
            self.notify(NoticeKind::Warning, t!("export-no-document"));
            return;
        };
        let doc_id = doc.id;
        #[cfg(not(target_arch = "wasm32"))]
        self.pick(Pick::Export(format, doc_id));
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (format, doc_id);
            self.notify(NoticeKind::Warning, t!("export-web-unsupported"));
        }
    }

    /// 在保存对话框选定目标路径后完成导出写入。
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn finish_export(
        &mut self,
        format: ExportFormat,
        doc_id: DocumentId,
        target: PathBuf,
    ) {
        let Some(doc) = self.editor.document(doc_id) else {
            self.notify(NoticeKind::Warning, t!("export-no-document"));
            return;
        };
        let source = doc
            .text()
            .rope()
            .map(ToString::to_string)
            .unwrap_or_default();
        let doc_path = doc.path.clone();
        let default_title = doc_path
            .as_deref()
            .and_then(|p| p.file_stem())
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("Untitled")
            .to_owned();
        let options = self.effective_export_options();

        let result: Result<(), String> = match format {
            ExportFormat::Html => self.export_html(
                &source,
                doc_path.as_deref(),
                &default_title,
                &target,
                &options,
            ),
            ExportFormat::Markdown => {
                export_markdown_file(&source, doc_path.as_deref(), &target, &options)
            }
            ExportFormat::Png => {
                raster::export_png(self, &source, doc_path.as_deref(), &target, &options)
            }
            ExportFormat::Pdf => raster::export_pdf(
                self,
                &source,
                doc_path.as_deref(),
                &default_title,
                &target,
                &options,
            ),
            ExportFormat::Docx => pandoc::export_docx(
                &source,
                doc_path.as_deref(),
                &target,
                self.config.export_pandoc_path.as_deref(),
            ),
        };

        match result {
            Ok(()) => {
                let name = target
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(ToString::to_string)
                    .unwrap_or_else(|| target.display().to_string());
                self.flash_done(t!("export-done", name = name));
            }
            Err(error) => {
                self.notify(NoticeKind::Error, t!("export-failed", error = error));
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn export_html(
        &self,
        source: &str,
        doc_path: Option<&Path>,
        title: &str,
        target: &Path,
        options: &EffectiveExportOptions,
    ) -> Result<(), String> {
        let p = self.palette;
        let bg = rgba_hex(p.editor_bg);
        let fg = rgba_hex(p.text);
        let muted = rgba_hex(p.text_muted);
        let accent = rgba_hex(p.accent);
        let border = rgba_hex(p.border);
        let code_bg = rgba_hex(p.group_bg);
        let quote_bg = rgba_hex(p.group_bg);
        let body_font = self.export_body_font_stack();
        let code_font = self.export_code_font_stack();
        let page_size_css = match options.pdf_page_size {
            PdfPageSize::A4 => "A4",
            PdfPageSize::Letter => "Letter",
            PdfPageSize::A5 => "A5",
        };
        let html_options = HtmlExportOptions {
            title,
            source_dir: doc_path.and_then(Path::parent),
            inline_assets: options.html_inline_assets,
            preserve_line_breaks: self.markdown_preserve_line_breaks(),
            theme: HtmlTheme {
                bg: &bg,
                fg: &fg,
                muted: &muted,
                accent: &accent,
                border: &border,
                code_bg: &code_bg,
                quote_bg: &quote_bg,
                body_font: &body_font,
                code_font: &code_font,
                base_size: self.markdown_base_size(),
                line_height: self.markdown_line_height(),
                letter_spacing: self.markdown_letter_spacing(),
                content_width: self.markdown_content_width(),
                page_size_css,
            },
        };
        write_html_export(source, target, &html_options)
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    /// 将当前选区（未选中时取整篇文档）渲染为便携内联样式 HTML 写入系统剪贴板。
    pub(crate) fn copy_as_rich_text(&mut self) {
        let Some(doc) = self.editor.active() else {
            self.notify(NoticeKind::Warning, t!("export-no-document"));
            return;
        };
        let Some(rope) = doc.text().rope() else {
            self.notify(NoticeKind::Warning, t!("export-no-document"));
            return;
        };
        let sel = doc.selection;
        let source = if sel.is_empty() {
            rope.to_string()
        } else {
            let from = sel.from().min(rope.len_chars());
            let to = sel.to().min(rope.len_chars());
            rope.slice(from..to).to_string()
        };
        if source.trim().is_empty() {
            self.notify(NoticeKind::Warning, t!("export-no-document"));
            return;
        }
        let p = self.palette;
        let fg = rgba_hex(p.text);
        let muted = rgba_hex(p.text_muted);
        let accent = rgba_hex(p.accent);
        let border = rgba_hex(p.border);
        let code_bg = rgba_hex(p.group_bg);
        let quote_bg = rgba_hex(p.group_bg);
        let body_font = self.export_body_font_stack();
        let code_font = self.export_code_font_stack();
        let style = RichStyle {
            fg: &fg,
            muted: &muted,
            accent: &accent,
            code_bg: &code_bg,
            quote_bg: &quote_bg,
            border: &border,
            body_font: &body_font,
            code_font: &code_font,
        };
        let doc_path = self.editor.active().and_then(|doc| doc.path.clone());
        let (mut budget, mut skipped) = (RICH_IMAGES_MAX, 0);
        let mut embed = |url: &str| {
            let path = local_target(doc_path.as_deref(), url)?;
            let data = plinth_backend::fs::metadata(&path)
                .ok()
                .filter(|meta| meta.is_file() && meta.len <= budget)
                .and_then(|meta| Some((meta.len, inline_data_uri(&path)?)));
            let Some((len, data)) = data else {
                skipped += 1;
                return None;
            };
            budget -= len;
            Some(data)
        };
        let (plain, html) = render_rich_html_with_line_breaks(
            &source,
            &style,
            self.markdown_preserve_line_breaks(),
            &mut embed,
        );
        let copied = self.clipboard.set_formatted(html, plain.clone())
            || self.clipboard.set_text(plain, false);
        if copied && skipped > 0 {
            self.notify(
                NoticeKind::Warning,
                t!("export-copied-rich-skipped", count = skipped),
            );
        } else if copied {
            self.flash_done(t!("export-copied-rich"));
        } else {
            self.flash(t!("editor-paste-clipboard-unavailable"));
        }
    }

    fn export_body_font_stack(&self) -> String {
        match self
            .config
            .markdown_body_font
            .as_deref()
            .and_then(sanitize_custom_font_name)
        {
            Some(custom) => format!("\"{custom}\", {DEFAULT_BODY_FONT_STACK}"),
            None => DEFAULT_BODY_FONT_STACK.to_owned(),
        }
    }

    fn export_code_font_stack(&self) -> String {
        match self
            .config
            .editor_font
            .as_deref()
            .and_then(sanitize_custom_font_name)
        {
            Some(custom) => format!("\"{custom}\", {DEFAULT_CODE_FONT_STACK}"),
            None => DEFAULT_CODE_FONT_STACK.to_owned(),
        }
    }
}

fn sanitize_custom_font_name(raw: &str) -> Option<String> {
    let clean: String = raw
        .chars()
        .filter(|&c| {
            !c.is_control()
                && !matches!(
                    c,
                    '<' | '>' | '"' | '\'' | '\\' | ';' | '{' | '}' | '`' | '/' | '*'
                )
        })
        .collect();
    let trimmed = clean.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

#[cfg(not(target_arch = "wasm32"))]
fn export_markdown_file(
    source: &str,
    doc_path: Option<&Path>,
    target: &Path,
    options: &EffectiveExportOptions,
) -> Result<(), String> {
    let stem = target
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("export");
    let assets_dir = format!("{stem}.assets");
    let md_options = MarkdownExportOptions {
        source_dir: doc_path.and_then(Path::parent),
        strip_front_matter: options.markdown_front_matter == FrontMatterExport::Strip,
        rewrite_wikilinks: options.markdown_wikilinks_to_relative,
        assets_dir_name: &assets_dir,
    };
    write_markdown_bundle(source, target, &md_options)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

fn rgba_hex(color: Rgba) -> String {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    format!(
        "#{:02x}{:02x}{:02x}",
        byte(color.r),
        byte(color.g),
        byte(color.b)
    )
}
