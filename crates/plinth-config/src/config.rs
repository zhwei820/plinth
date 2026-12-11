//! 用户配置和项目配置：读入、校验、写回，以及配置文件的位置。
//!
//! 每一项设置的键名和读写规则由 [`Config::SECTIONS`] 和 [`Config::TOP_LEVEL`] 表给出。

mod codec;
mod parse;
mod types;

pub use types::*;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::files::{config_dir, write_atomic};
use crate::json::{self, Json};
use parse::*;
use plinth_i18n::{LocaleChoice, t};

/// 用户配置。
///
/// 每一项都是可选的，`None`（集合类型为空）表示用户没写过，使用默认值。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Config {
    /// 编辑区等宽字体，可以是字体名（如 `Menlo`），也可以是字体文件路径。
    pub editor_font: Option<String>,
    /// 编辑区字号（点）。
    ///
    /// 可用范围见 [`Config::EDITOR_SIZE_RANGE`]。
    pub editor_size: Option<f32>,
    /// 界面字体（文件树、标签、状态栏）。
    pub ui_font: Option<String>,
    /// 界面字号（点）。
    ///
    /// 可用范围见 [`Config::UI_SIZE_RANGE`]。
    pub ui_size: Option<f32>,
    /// 界面缩放（百分比）：整个窗口（界面、编辑区和终端）按此比例放大或缩小，叠加在系统的
    /// 显示缩放之上。
    ///
    /// 可用范围见 [`Config::ZOOM_RANGE`]。
    pub ui_zoom: Option<u16>,
    /// 全部文字的字重，默认为 400（各字体自身的字重）；范围见 [`Config::FONT_WEIGHT_RANGE`]。
    pub ui_font_weight: Option<u16>,
    /// 是否用系统的标题栏（配置中的 `"titleBarStyle": "native"`）。
    ///
    /// 写成 `"custom"` 或没写时，窗口按钮在 plinth 的顶栏中绘制。只影响 macOS 以外的平台。
    pub ui_native_title_bar: Option<bool>,
    /// 是否在顶栏左上角显示主菜单按钮（`☰`，默认显示；仅影响 macOS 以外的桌面平台）。
    ///
    /// 隐藏后仍可单按 `Alt` 键临时呼出主菜单。
    pub ui_menu_button: Option<bool>,
    /// 是否播放界面的过渡动画（面板、弹出层、列表的变化）。
    ///
    /// 没写时跟随系统的「减弱动态效果」设置；系统没有该设置或未读取时为是。
    pub ui_animations: Option<bool>,
    /// 是否始终显示标签栏（开启后即使只打开一篇文档也显示标签栏，并在新标签页打开侧栏文档）。
    pub ui_persistent_tabs: Option<bool>,
    /// 制表符的显示宽度（空格数）；文件用制表符缩进时，也是每级缩进的宽度。
    ///
    /// 空格缩进的宽度不取此值，按文件内容判断，判断不出时用语言的默认缩进。
    ///
    /// 可用范围见 [`Config::TAB_WIDTH_RANGE`]。
    pub tab_width: Option<usize>,
    /// 什么时候自动保存修改，默认不保存。
    pub auto_save: Option<AutoSave>,
    /// 热退出：退出时不逐个询问是否保存，未保存的内容在下次启动时恢复，默认为开。
    pub hot_exit: Option<bool>,
    /// 关闭窗口或退出前是否先确认，默认为否。
    pub confirm_close: Option<bool>,
    /// 启动时打开上次退出时打开的目录和标签，默认为开。
    ///
    /// 关闭后每次启动都显示开始页；命令行指定了目录或文件时仍然打开。
    pub restore_folder: Option<bool>,
    /// 把目录拖进已打开目录的窗口时怎样处理，默认每次询问。
    pub drop_folder: Option<FolderDrop>,
    /// 已经打开了目录的窗口里再打开另一个目录时，`true` 在新窗口打开，`false` 在此窗口打开
    /// （替换当前目录）；没写时每次询问。
    ///
    /// 提示框上勾选「不再询问」后写入当时的选择。
    pub open_folder_in_new_window: Option<bool>,
    /// 滚动时，把已滚出可视区域的函数、类、标题的开头行固定在编辑区顶部，默认为开。
    pub sticky_scroll: Option<bool>,
    /// 自动换行：按编辑区宽度把长行断开显示（不修改文件），默认为否。
    pub word_wrap: Option<bool>,
    /// 超长行显示全部内容，而不是只显示开头的一部分，默认为否。
    pub whole_lines: Option<bool>,
    /// 在编辑区右侧显示缩略图，默认为否。
    pub minimap: Option<bool>,
    /// 鼠标滚轮每滚一格平滑地滑到位，而不是立即跳到，默认为是。
    pub smooth_scrolling: Option<bool>,
    /// 在侧栏文件视图的底部显示大纲（当前文件的函数、类型、标题），默认为是。
    pub outline: Option<bool>,
    /// 何时显示空格和制表符，默认为选中时。
    pub render_whitespace: Option<RenderWhitespace>,
    /// 差异单栏显示：新旧内容上下排列，默认为否（左右并排）。
    pub diff_inline: Option<bool>,
    /// 在行号栏显示行号，默认为是；关闭后折叠箭头、书签和改动标记仍然显示。
    pub line_numbers: Option<bool>,
    /// 显示窗口底部的状态栏，默认为是。
    pub status_bar: Option<bool>,
    /// 新窗口沿用上次关闭时的大小和位置，默认为是。
    pub restore_window: Option<bool>,
    /// 配色：`auto` 跟随系统，`dark` 或 `light` 强制指定。
    pub theme: Option<ThemeChoice>,
    /// 浅色外观时用的主题（主题的名字，如 `paper`）；没写时用默认的。
    pub light_theme: Option<String>,
    /// 深色外观时用的主题（主题的名字，如 `ember`）；没写时用默认的。
    pub dark_theme: Option<String>,
    /// 界面语言：`auto` 跟随系统的首选语言，或语言标签（如 `en-US`）指定一种语言。
    pub language: Option<LocaleChoice>,
    /// Markdown 预览是否联网加载网址的图片（README 里的徽章、截图），默认为是。
    pub markdown_remote_images: Option<bool>,
    /// Markdown 预览正文的最大宽度，默认为 [`TextWidth::Standard`]。
    pub markdown_text_width: Option<TextWidth>,
    /// Markdown 正文字体；未设置时跟随主题默认字体。
    pub markdown_body_font: Option<String>,
    /// Markdown 编辑区是否启用自定义字体大小，默认为否（跟随主题默认字号）。
    pub markdown_custom_font_size: Option<bool>,
    /// Markdown 编辑区自定义字体大小（逻辑像素），默认为 16。
    pub markdown_font_size: Option<f32>,
    /// Markdown 正文行高倍数；未设置时跟随主题默认。
    pub markdown_line_height: Option<f32>,
    /// Markdown 编辑窗口正文最大宽度（逻辑像素）；未设置时跟随主题默认。
    pub markdown_content_width: Option<u16>,
    /// Markdown 段落间距（em）；未设置时跟随主题默认。
    pub markdown_paragraph_spacing: Option<f32>,
    /// Markdown 正文的附加字间距（em）。
    pub markdown_letter_spacing: Option<f32>,
    /// Markdown 预览是否显示行号，默认为是：可编辑的预览在左侧写原文行号，其余预览在代码块中
    /// 写从 1 起的行号。
    pub markdown_line_numbers: Option<bool>,
    /// Markdown 文件的源代码是否也使用写作快捷键（标题、列表、链接等），默认为是；可编辑的
    /// 预览总是使用。
    pub markdown_shortcuts: Option<bool>,
    /// 编辑 Markdown 时是否淡化光标所在段落以外的文字（专注模式），默认为否。
    pub markdown_focus: Option<bool>,
    /// 编辑 Markdown 时是否让光标所在的行停在编辑区中间（打字机模式），默认为否。
    pub markdown_typewriter: Option<bool>,
    /// Render ordinary single newlines as visible breaks in Markdown (defaults to `true`).
    pub markdown_preserve_line_breaks: Option<bool>,
    /// 可编辑的预览中用鼠标选中文字后是否显示格式工具栏，默认为是。
    pub markdown_selection_toolbar: Option<bool>,
    /// 粘贴、拖入 Markdown 的图片的目录，相对文档所在的目录，`${filename}` 表示文档主名；未设置
    /// 时为文档所在的目录。
    pub markdown_image_folder: Option<String>,
    /// 粘贴图片的文件名（不含扩展名），`${filename}` 表示文档主名，`${date}` 表示粘贴时刻，
    /// 未设置时为 `image`。
    pub markdown_image_name: Option<String>,
    /// 是否定时检查更新（启动后 5 秒、之后每天一次），默认为是。
    ///
    /// 关闭后仍可从菜单「检查更新…」手动检查。
    pub update_auto_check: Option<bool>,
    /// 在文件树里拖动文件或目录时是否先确认，默认为是。
    ///
    /// 提示框上勾选「不再询问」后写成 `false`。
    pub confirm_drag_and_drop: Option<bool>,
    /// 文件树、Git 改动列表和历史提交的文件列表是否把连续的单子目录合并显示为一行；未设置时
    /// 合并。
    pub compact_folders: Option<bool>,
    /// 在文件树中单击文件时是否在预览标签中打开；未设置时为否。
    pub preview_on_click: Option<bool>,
    /// 写作界面里在文件树中单击文件时是否替换当前标签（当前标签有未保存的修改时除外）；
    /// 未设置时替换。为否时每个文件新开一个标签。
    pub replace_tab_on_click: Option<bool>,
    /// 「在外部终端中打开」使用的终端程序；未设置时使用系统默认的终端程序。
    pub external_terminal: Option<String>,
    /// 是否启用终端模块（编辑区下方的终端面板），默认为否。
    pub terminal_enabled: Option<bool>,
    /// 终端的等宽字体，写法同 [`Config::editor_font`]；未设置时与编辑区相同。
    pub terminal_font: Option<String>,
    /// 终端的字号（点）；未设置时用编辑区的默认字号，不随编辑区字号变化。
    ///
    /// 可用范围同 [`Config::EDITOR_SIZE_RANGE`]。
    pub terminal_size: Option<f32>,
    /// 终端回滚缓冲的行数。
    ///
    /// 可用范围见 [`Config::SCROLLBACK_RANGE`]，默认 10000 行。
    pub terminal_scrollback: Option<u32>,
    /// 终端中视为 Meta（按键前加 `ESC`）的 ⌥ 键，默认为左侧；只在 macOS 上生效。
    pub option_as_meta: Option<OptionAsMeta>,
    /// 终端的对比度保护：字与底色的对比度低于设定值时把字调亮或调暗，0 表示关闭。
    ///
    /// 可用范围见 [`Config::CONTRAST_RANGE`]，默认 3。
    pub terminal_minimum_contrast: Option<f32>,
    /// 终端运行的程序和参数，以空白分隔（如 `wsl.exe -d Ubuntu`）。未设置时运行系统默认的 shell；
    /// 打开的目录位于 WSL 发行版中时进入对应的发行版。
    pub terminal_shell: Option<String>,
    /// 终端是否自动注入 shell 集成（命令块与项目内 Python 环境），默认为是。
    pub terminal_shell_integration: Option<bool>,
    /// 关闭还有程序在运行的终端标签前是否先确认，默认为是。
    pub terminal_confirm_close: Option<bool>,
    /// 用户自己没设提示符时，终端里换成 plinth 的提示符（目录、Git 分支、上一条命令的成败），ls 带
    /// 颜色，zsh 的补全用菜单；默认为是。
    pub terminal_prompt: Option<bool>,
    /// 终端里选中文字（拖选、双击、三击）松开时自动复制，默认为否。
    pub terminal_copy_on_select: Option<bool>,
    /// 终端里把粗体的前 8 种颜色画成对应的亮色，供依赖粗体表示亮色的程序使用，默认为否。
    pub terminal_bold_is_bright: Option<bool>,
    /// 终端面板是否放在编辑区右边（配置里的 `"position": "right"`）；否则（`"bottom"` 或
    /// 没写）放在下面。
    pub terminal_right: Option<bool>,
    /// 是否在面板右侧使用竖向列表管理终端，默认为否。
    pub terminal_vertical_tabs: Option<bool>,
    /// 暂停终端内容增强的快捷键，保留终端管理和复制、粘贴；默认关闭。
    pub terminal_application_priority: Option<bool>,
    /// 键位方案：`idea` 或 `vscode`；没写时用 `idea`。
    pub keymap: Option<String>,
    /// 改过的快捷键：命令名 → 按键写法的数组，空数组表示不设快捷键。
    pub shortcuts: BTreeMap<String, Vec<String>>,
    /// 联网的命令（检查更新、网络图片）是否跟随系统的代理设置，默认为是；环境里已有代理变量
    /// 时以它们为准。
    pub system_proxy: Option<bool>,
    /// 保存时先格式化，默认为否。
    pub format_on_save: Option<bool>,
    /// 保存时不格式化的语言（语言的 id）；手动格式化（`⇧⌥F`）仍然生效。
    pub format_on_save_exclude: Vec<String>,
    /// Glob patterns excluded from workspace browsing and search.
    pub files_exclude: Vec<String>,
    /// 各语言的格式化命令，键是语言的 id。
    ///
    /// 没写的语言自动选择工具。
    pub format_commands: BTreeMap<String, String>,
    /// 保存时先修复（在格式化之前），默认为否。
    pub fix_on_save: Option<bool>,
    /// 各语言的修复命令，键是语言的 id。
    ///
    /// 没写的语言自动选择工具。
    pub fix_commands: BTreeMap<String, String>,
    /// 是否启用 AI 内容归属记录与展示，默认为否。
    pub attribution_enabled: Option<bool>,
    /// 启用 AI 内容归属时，是否在编辑区展示归属视觉标记；未设置时跟随 `attribution_enabled`。
    pub attribution_show_highlights: Option<bool>,
    /// 是否启用实验性功能（连接 Agent 与 AI 内容归属），默认为否。
    pub experimental_agent: Option<bool>,
    /// 是否启用实验性扩展与插件体系（Beta），默认为否。
    pub experimental_extensions: Option<bool>,
    /// 导入时是否自动将外链图片下载至工作区附件目录，默认为是。
    pub import_localize_images: Option<bool>,
    /// 导入完成后是否自动打开新目录，默认为是。
    pub import_open_after: Option<bool>,
    /// 导出 PDF 的默认纸张尺寸，默认为 A4。
    pub export_pdf_page_size: Option<PdfPageSize>,
    /// 导出 HTML 时是否默认内联样式与图片资源，默认为是。
    pub export_html_inline_assets: Option<bool>,
    /// 导出标准 Markdown 时如何处理 YAML Front Matter，默认保留。
    pub export_markdown_front_matter: Option<FrontMatterExport>,
    /// 外部 Pandoc 可执行文件路径（为空时由系统按 PATH 探测）。
    pub export_pandoc_path: Option<String>,
    /// 外部或云端同步发生并发修改时的默认冲突处理策略，默认自动合并非冲突段落。
    pub sync_conflict_policy: Option<SyncConflictPolicy>,
}

impl Config {
    /// 编辑区字号的合法范围（点）。
    ///
    /// 超出范围的值在读入时忽略并报告；上下限为经验值。
    pub const EDITOR_SIZE_RANGE: std::ops::RangeInclusive<f32> = 8.0..=32.0;
    /// 界面字号的合法范围（点）。
    ///
    /// 超出范围的值在读入时忽略并报告；上下限为经验值。
    pub const UI_SIZE_RANGE: std::ops::RangeInclusive<f32> = 8.0..=24.0;
    /// 界面缩放的合法范围（百分比）。
    ///
    /// 下限时 13 点的界面文字约为 9 点，仍可辨认；上限时 4K 屏幕在系统缩放为 100% 的情况下，
    /// 界面与 1080p 屏幕上的原始大小相同。超出范围的值在读入时忽略并报告，小数取整。
    pub const ZOOM_RANGE: std::ops::RangeInclusive<f32> = 70.0..=200.0;
    /// 字重的合法范围；超出的值在读入时忽略并报告，小数取整。
    pub const FONT_WEIGHT_RANGE: std::ops::RangeInclusive<f32> = 100.0..=900.0;
    /// 默认的字重。
    pub const FONT_WEIGHT: u16 = 400;
    /// 制表符长度的合法范围（空格数）。
    ///
    /// 超出范围的值在读入时忽略并报告；上下限为经验值。
    pub const TAB_WIDTH_RANGE: std::ops::RangeInclusive<f32> = 1.0..=16.0;
    /// 终端回滚缓冲行数的合法范围。
    ///
    /// 超出范围的值在读入时忽略并报告；上限 1000000 行为经验值，避免回滚缓冲占用过多内存。
    pub const SCROLLBACK_RANGE: std::ops::RangeInclusive<f32> = 0.0..=1_000_000.0;
    /// 终端最低对比度的合法范围（WCAG 对比度，1 和 0 都表示不保护）。
    ///
    /// 上限 21 是 WCAG 对比度的最大值，即黑底白字之比。
    pub const CONTRAST_RANGE: std::ops::RangeInclusive<f32> = 0.0..=21.0;
    /// Markdown 编辑器字体大小的合法范围（逻辑像素）。
    pub const MARKDOWN_FONT_SIZE_RANGE: std::ops::RangeInclusive<f32> = 10.0..=36.0;
    /// Markdown 编辑器默认字号（逻辑像素）。
    pub const MARKDOWN_FONT_SIZE: f32 = 16.0;
    /// Markdown 正文行高倍数的合法范围。
    pub const LINE_HEIGHT_RANGE: std::ops::RangeInclusive<f32> = 1.0..=3.0;
    /// Markdown 内容宽度的合法范围（逻辑像素）。
    pub const CONTENT_WIDTH_RANGE: std::ops::RangeInclusive<f32> = 400.0..=2400.0;
    /// Markdown 段落间距的合法范围（em）。
    pub const PARAGRAPH_SPACING_RANGE: std::ops::RangeInclusive<f32> = 0.0..=4.0;
    /// Markdown 正文字间距的合法范围（em）。
    pub const LETTER_SPACING_RANGE: std::ops::RangeInclusive<f32> = -0.05..=0.25;

    /// 读取用户级配置，返回配置和读取过程中发现的问题（可能有多条）。
    ///
    /// 配置文件不存在或无法确定配置路径时返回默认值；内容无法理解的部分同样退回默认值，
    /// 原因写入问题列表，由调用方提示用户。
    pub fn load() -> (Config, Vec<String>) {
        match config_path() {
            Some(path) => Config::load_from(&path),
            None => (Config::default(), Vec::new()),
        }
    }

    /// 读取指定文件中的配置，返回值含义同 [`Config::load`]。
    ///
    /// 文件不存在时返回默认值，不报告问题。
    pub fn load_from(path: &Path) -> (Config, Vec<String>) {
        match plinth_backend::fs::read_to_string(path) {
            Ok(text) => Config::parse(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (Config::default(), Vec::new()),
            Err(e) => (
                Config::default(),
                vec![t!("config-read-failed", error = e.to_string())],
            ),
        }
    }

    /// 读取项目配置（`root` 下的 `.plinth/config.json`），支持 `format` 与 `attribution` 两节，
    /// 其他内容报告后忽略。
    ///
    /// 文件不存在时返回 `None`；无法读取或无法理解的部分与用户配置相同，退回默认值并报告。
    pub fn load_project(root: &Path) -> Option<(Config, Vec<String>)> {
        let text = match plinth_backend::fs::read_to_string(project_config_path(root)) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
            Err(e) => {
                let problem = t!("config-project-read-failed", error = e.to_string());
                return Some((Config::default(), vec![problem]));
            }
        };
        Some(Config::parse_project(&text))
    }

    /// 解析项目配置的内容，规则见 [`Config::load_project`]。
    pub(crate) fn parse_project(text: &str) -> (Config, Vec<String>) {
        let mut config = Config::default();
        let mut problems = Vec::new();
        let root = Json::parse_jsonc(text);
        let Some(object) = root.as_ref().and_then(|(root, _)| root.as_object()) else {
            problems.push(t!("config-project-invalid-json").to_owned());
            return (config, problems);
        };
        for (key, value) in object {
            match key.as_str() {
                "format" => {
                    Self::read_section(&mut config, "format", Self::FORMAT, value, &mut problems);
                }
                "attribution" => {
                    Self::read_section(
                        &mut config,
                        "attribution",
                        Self::ATTRIBUTION,
                        value,
                        &mut problems,
                    );
                }
                "markdown" => {
                    Self::read_section(
                        &mut config,
                        "markdown",
                        Self::PROJECT_MARKDOWN,
                        value,
                        &mut problems,
                    );
                }
                _ => {
                    problems.push(t!("config-project-unsupported-key", key = key.as_str()));
                }
            }
        }
        (config, problems)
    }

    /// 把相对 `base`（上次读入或写出该文件时的配置）修改过的项写入指定文件，目录不存在时先创建。
    ///
    /// 其余内容按文件当前的内容保留，其他位置在程序运行期间手动修改的设置不会被覆盖。原文件无法
    /// 解析或含有注释时，先原样另存为同目录下的 `config.json.bak`，再写出 `self` 的全部设置。
    ///
    /// # Errors
    ///
    /// 原文件无法读取、备份失败、目录创建失败、没有写权限或磁盘错误时返回 `std::io::Error`。
    pub fn save_to(&self, path: &Path, base: &Config) -> std::io::Result<Saved> {
        let old = match plinth_backend::fs::read(path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(e),
        };
        let root = if old.trim_ascii().is_empty() {
            Some((Json::Object(BTreeMap::new()), false))
        } else {
            std::str::from_utf8(&old).ok().and_then(Json::parse_jsonc)
        };
        let original = root.as_ref().and_then(|(root, _)| root.as_object());
        let comments = root.as_ref().is_some_and(|&(_, comments)| comments);

        let mut backup = None;
        if original.is_none() || comments {
            let path = path.with_extension("json.bak");
            if let Some(parent) = path.parent() {
                plinth_backend::fs::create_dir_all(parent)?;
            }
            plinth_backend::fs::write(&path, &old)?;
            backup = Some(Backup { path, comments });
        }
        let text = self.render(original.map(|root| (root, base)));
        write_atomic(path, &text)?;
        Ok(Saved {
            config: Config::parse(&text).0,
            backup,
        })
    }

    /// 把工作区 `.plinth/config.json` 中的 `markdown.imageFolder` 设为 `folder`（`None` 或空串时移除），
    /// 同时保留 `format`、`attribution` 等其他配置节与键值。
    ///
    /// # Errors
    ///
    /// 初始化 `.plinth/` 目录或读取、原子写回 `.plinth/config.json` 失败时返回 `std::io::Error`。
    pub fn save_project_image_folder(root: &Path, folder: Option<&str>) -> std::io::Result<()> {
        let layout = crate::WorkspaceLayout::new(root);
        layout.ensure_initialized()?;
        let path = layout.config_path();
        let old = match plinth_backend::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(e),
        };
        let parsed = if old.trim_ascii().is_empty() {
            Some((Json::Object(BTreeMap::new()), false))
        } else {
            std::str::from_utf8(&old).ok().and_then(Json::parse_jsonc)
        };
        let mut root_map = parsed
            .as_ref()
            .and_then(|(root, _)| root.as_object())
            .cloned()
            .unwrap_or_default();
        if parsed.is_none() || parsed.as_ref().is_some_and(|&(_, comments)| comments) {
            let backup = path.with_extension("json.bak");
            write_atomic(&backup, &String::from_utf8_lossy(&old))?;
        }

        let clean = folder.map(str::trim).filter(|s| !s.is_empty());
        let mut markdown_map = root_map
            .get("markdown")
            .and_then(Json::as_object)
            .cloned()
            .unwrap_or_default();
        match clean {
            Some(value) => {
                markdown_map.insert("imageFolder".to_owned(), Json::String(value.to_owned()));
            }
            None => {
                markdown_map.remove("imageFolder");
            }
        }
        if markdown_map.is_empty() {
            root_map.remove("markdown");
        } else {
            root_map.insert("markdown".to_owned(), Json::Object(markdown_map));
        }

        let mut text = Json::Object(root_map).write(0);
        text.push('\n');
        write_atomic(&path, &text)
    }
}

/// [`Config::save_to`] 的结果。
#[derive(Debug, PartialEq)]
pub struct Saved {
    /// 写入后文件中的配置：修改过的项是新值，其余项取自文件，可能刚在其他位置被手动修改过。
    ///
    /// 调用方改用写入后的配置，并以它作为下次写回时的 `base`。
    pub config: Config,
    /// 写入前另存的原文件：位置和原因；没有另存时为 `None`。
    pub backup: Option<Backup>,
}

/// 返回用户级配置文件的路径；无法确定用户目录时返回 `None`。
///
/// - macOS：`~/Library/Application Support/plinth/config.json`
/// - Linux：`$XDG_CONFIG_HOME/plinth/config.json`，未设置时为 `~/.config/plinth/config.json`
/// - Windows：`%APPDATA%\plinth\config.json`，未设置时使用 `HOME` 环境变量指向的目录；便携版放在
///   便携数据目录中（见 [`crate::files::portable_dir`]）
///
/// 不读取系统级配置（如 `/etc/plinth/config.json`）：只支持用户级配置。
pub fn config_path() -> Option<PathBuf> {
    let dir = config_dir()?;
    Some(dir.join("config.json"))
}

/// 返回项目配置文件的路径：`root`（打开的目录）下的 `.plinth/config.json`。
pub(crate) fn project_config_path(root: &Path) -> PathBuf {
    crate::workspace::WorkspaceLayout::new(root).config_path()
}

/// 一项设置在配置文件里的写法：键名、读入和写回。
///
/// 解析、序列化以及写回时保留不认识的键，都以 [`Config::SECTIONS`] 和 [`Config::TOP_LEVEL`] 两张表
/// 为准；新增一项设置在对应的表里加一行即可。
struct Field<T> {
    /// 键名：节内的键（如 `size`），或顶层的键（如 `theme`）。
    key: &'static str,
    /// 把 `value` 读入 `target`；类型不符、超出范围等问题记入 `problems`，文案中用 `name`（如
    /// `editor.size`）指代这一项。
    read: fn(target: &mut T, value: &Json, name: &str, problems: &mut Vec<String>),
    /// 返回要写出的值；`None` 表示用户没写过，不写出。
    write: fn(target: &T) -> Option<Json>,
}

/// 布尔设置的 [`Field`]：键名和 [`Config`] 中对应的字段。
macro_rules! bool_field {
    ($key:literal, $field:ident) => {
        Field {
            key: $key,
            read: |config, value, name, problems| config.$field = read_bool(value, name, problems),
            write: |config| config.$field.map(Json::Bool),
        }
    };
}

/// 字符串设置的 [`Field`]：键名和 [`Config`] 中对应的字段，读入规则见 [`read_string`]。
macro_rules! string_field {
    ($key:literal, $field:ident) => {
        Field {
            key: $key,
            read: |config, value, name, problems| {
                config.$field = read_string(value, name, problems)
            },
            write: |config| config.$field.clone().map(Json::String),
        }
    };
}

impl Config {
    /// 配置文件中的各节（顶层值为对象的键）和其中的设置，按写出的顺序排列。
    const SECTIONS: &[(&str, &[Field<Self>])] = &[
        ("editor", Self::EDITOR),
        ("ui", Self::UI),
        ("tree", Self::TREE),
        ("files", Self::FILES),
        ("markdown", Self::MARKDOWN),
        ("update", Self::UPDATE),
        ("terminal", Self::TERMINAL),
        ("network", Self::NETWORK),
        ("keyboard", Self::KEYBOARD),
        ("format", Self::FORMAT),
        ("attribution", Self::ATTRIBUTION),
        ("import", Self::IMPORT),
        ("export", Self::EXPORT),
        ("sync", Self::SYNC),
        ("experimental", Self::EXPERIMENTAL),
    ];

    const FILES: &[Field<Self>] = &[Field {
        key: "exclude",
        read: |config, value, name, problems| {
            let Some(items) = value.as_array() else {
                problems.push(t!("config-not-array", name = name));
                return;
            };
            for item in items {
                if let Some(pattern) = item.as_str() {
                    config.files_exclude.push(pattern.to_owned());
                } else {
                    problems.push(t!("config-item-not-string", name = name));
                }
            }
        },
        write: |config| {
            (!config.files_exclude.is_empty()).then(|| {
                Json::Array(
                    config
                        .files_exclude
                        .iter()
                        .cloned()
                        .map(Json::String)
                        .collect(),
                )
            })
        },
    }];

    /// 顶层的单值设置，写在各节之后。
    const TOP_LEVEL: &[Field<Self>] = &[
        Field {
            key: "theme",
            read: |config, value, name, problems| {
                config.theme = match value.as_str() {
                    Some("auto") => Some(ThemeChoice::Auto),
                    Some("dark") => Some(ThemeChoice::Dark),
                    Some("light") => Some(ThemeChoice::Light),
                    _ => {
                        problems.push(t!("config-theme-invalid", name = name));
                        None
                    }
                }
            },
            write: |config| {
                let theme = match config.theme? {
                    ThemeChoice::Auto => "auto",
                    ThemeChoice::Dark => "dark",
                    ThemeChoice::Light => "light",
                };
                Some(Json::String(theme.to_owned()))
            },
        },
        string_field!("lightTheme", light_theme),
        string_field!("darkTheme", dark_theme),
        Field {
            key: "language",
            read: |config, value, name, problems| {
                config.language = value.as_str().and_then(LocaleChoice::from_key);
                if config.language.is_none() {
                    problems.push(t!("config-language-invalid", name = name));
                }
            },
            write: |config| Some(Json::String(config.language?.key().to_owned())),
        },
    ];

    /// `editor` 一节。
    const EDITOR: &[Field<Self>] = &[
        string_field!("font", editor_font),
        Field {
            key: "size",
            read: |config, value, name, problems| {
                let label = t!("config-label-font-size");
                config.editor_size =
                    read_number(value, name, Config::EDITOR_SIZE_RANGE, label, problems)
            },
            write: |config| config.editor_size.map(number),
        },
        Field {
            key: "tabWidth",
            read: |config, value, name, problems| {
                let label = t!("config-label-tab-width");
                config.tab_width =
                    read_number(value, name, Config::TAB_WIDTH_RANGE, label, problems)
                        .filter(|v| {
                            let whole = v.fract() == 0.0;
                            if !whole {
                                let value = v.to_string();
                                problems.push(t!("config-not-integer", name = name, value = value));
                            }
                            whole
                        })
                        .map(|v| v as usize)
            },
            write: |config| config.tab_width.map(|width| Json::Number(width as f64)),
        },
        Field {
            key: "autoSave",
            // 早先的版本是开关：`true` 即切换焦点时保存。
            read: |config, value, name, problems| {
                config.auto_save = match (value, value.as_str()) {
                    (Json::Bool(false), _) | (_, Some("off")) => Some(AutoSave::Off),
                    (Json::Bool(true), _) | (_, Some("onFocusChange")) => {
                        Some(AutoSave::OnFocusChange)
                    }
                    (_, Some("afterDelay")) => Some(AutoSave::AfterDelay),
                    _ => {
                        problems.push(t!("config-auto-save-invalid", name = name));
                        None
                    }
                };
            },
            write: |config| {
                let value = match config.auto_save? {
                    AutoSave::Off => "off",
                    AutoSave::OnFocusChange => "onFocusChange",
                    AutoSave::AfterDelay => "afterDelay",
                };
                Some(Json::String(value.into()))
            },
        },
        bool_field!("hotExit", hot_exit),
        bool_field!("confirmClose", confirm_close),
        bool_field!("restoreFolder", restore_folder),
        bool_field!("openFolderInNewWindow", open_folder_in_new_window),
        Field {
            key: "dropFolder",
            read: |config, value, name, problems| {
                config.drop_folder = match value.as_str() {
                    Some("ask") => Some(FolderDrop::Ask),
                    Some("add") => Some(FolderDrop::Add),
                    Some("open") => Some(FolderDrop::Open),
                    _ => {
                        problems.push(t!("config-drop-folder-invalid", name = name));
                        None
                    }
                };
            },
            write: |config| {
                let value = match config.drop_folder? {
                    FolderDrop::Ask => "ask",
                    FolderDrop::Add => "add",
                    FolderDrop::Open => "open",
                };
                Some(Json::String(value.into()))
            },
        },
        bool_field!("stickyScroll", sticky_scroll),
        bool_field!("wordWrap", word_wrap),
        bool_field!("wholeLines", whole_lines),
        bool_field!("minimap", minimap),
        bool_field!("smoothScrolling", smooth_scrolling),
        bool_field!("outline", outline),
        Field {
            key: "renderWhitespace",
            read: |config, value, name, problems| {
                config.render_whitespace = match value.as_str() {
                    Some("none") => Some(RenderWhitespace::None),
                    Some("selection") => Some(RenderWhitespace::Selection),
                    Some("trailing") => Some(RenderWhitespace::Trailing),
                    Some("all") => Some(RenderWhitespace::All),
                    _ => {
                        problems.push(t!("config-render-whitespace-invalid", name = name));
                        None
                    }
                }
            },
            write: |config| {
                let value = match config.render_whitespace? {
                    RenderWhitespace::None => "none",
                    RenderWhitespace::Selection => "selection",
                    RenderWhitespace::Trailing => "trailing",
                    RenderWhitespace::All => "all",
                };
                Some(Json::String(value.to_owned()))
            },
        },
        bool_field!("diffInline", diff_inline),
        bool_field!("lineNumbers", line_numbers),
        bool_field!("statusBar", status_bar),
        bool_field!("restoreWindow", restore_window),
    ];

    /// `ui` 一节。
    const UI: &[Field<Self>] = &[
        string_field!("font", ui_font),
        bool_field!("animations", ui_animations),
        bool_field!("persistentTabs", ui_persistent_tabs),
        bool_field!("menuButton", ui_menu_button),
        Field {
            // 已移除性能悬浮监控：兼容旧配置文件，静默忽略并在写回时省略。
            key: "perfHud",
            read: |_, _, _, _| {},
            write: |_| None,
        },
        Field {
            key: "size",
            read: |config, value, name, problems| {
                let label = t!("config-label-font-size");
                config.ui_size = read_number(value, name, Config::UI_SIZE_RANGE, label, problems)
            },
            write: |config| config.ui_size.map(number),
        },
        Field {
            key: "zoom",
            read: |config, value, name, problems| {
                let label = t!("config-label-zoom");
                config.ui_zoom = read_number(value, name, Config::ZOOM_RANGE, label, problems)
                    .map(|zoom| zoom.round() as u16);
            },
            write: |config| config.ui_zoom.map(|zoom| number(f32::from(zoom))),
        },
        Field {
            key: "fontWeight",
            read: |config, value, name, problems| {
                let label = t!("config-label-font-weight");
                let range = Config::FONT_WEIGHT_RANGE;
                config.ui_font_weight =
                    read_number(value, name, range, label, problems).map(|w| w.round() as u16);
            },
            write: |config| {
                config
                    .ui_font_weight
                    .map(|weight| number(f32::from(weight)))
            },
        },
        Field {
            // `titleBarStyle` 在配置中是字符串，读入后只保留是否用系统的标题栏。
            key: "titleBarStyle",
            read: |config, value, name, problems| match value.as_str() {
                Some("custom") => config.ui_native_title_bar = Some(false),
                Some("native") => config.ui_native_title_bar = Some(true),
                _ => problems.push(t!("config-title-bar-style-invalid", name = name)),
            },
            write: |config| {
                let native = config.ui_native_title_bar?;
                Some(Json::String(
                    if native { "native" } else { "custom" }.into(),
                ))
            },
        },
    ];

    /// `tree` 一节。
    const TREE: &[Field<Self>] = &[
        bool_field!("confirmDragAndDrop", confirm_drag_and_drop),
        bool_field!("compactFolders", compact_folders),
        bool_field!("previewOnClick", preview_on_click),
        bool_field!("replaceTabOnClick", replace_tab_on_click),
    ];

    /// `markdown` 一节。
    const MARKDOWN: &[Field<Self>] = &[
        string_field!("bodyFont", markdown_body_font),
        bool_field!("customFontSize", markdown_custom_font_size),
        Field {
            key: "fontSize",
            read: |config, value, name, problems| {
                let label = t!("config-label-font-size");
                config.markdown_font_size = read_number(
                    value,
                    name,
                    Config::MARKDOWN_FONT_SIZE_RANGE,
                    label,
                    problems,
                );
            },
            write: |config| config.markdown_font_size.map(number),
        },
        Field {
            key: "lineHeight",
            read: |config, value, name, problems| {
                let label = t!("config-label-line-height");
                config.markdown_line_height =
                    read_number(value, name, Config::LINE_HEIGHT_RANGE, label, problems);
            },
            write: |config| config.markdown_line_height.map(number),
        },
        Field {
            key: "contentWidth",
            read: |config, value, name, problems| {
                let label = t!("config-label-content-width");
                config.markdown_content_width =
                    read_number(value, name, Config::CONTENT_WIDTH_RANGE, label, problems)
                        .map(|w| w.round() as u16);
            },
            write: |config| config.markdown_content_width.map(|w| number(f32::from(w))),
        },
        Field {
            key: "paragraphSpacing",
            read: |config, value, name, problems| {
                let label = t!("config-label-paragraph-spacing");
                config.markdown_paragraph_spacing = read_number(
                    value,
                    name,
                    Config::PARAGRAPH_SPACING_RANGE,
                    label,
                    problems,
                );
            },
            write: |config| config.markdown_paragraph_spacing.map(number),
        },
        Field {
            key: "letterSpacing",
            read: |config, value, name, problems| {
                config.markdown_letter_spacing = read_number(
                    value,
                    name,
                    Config::LETTER_SPACING_RANGE,
                    t!("config-label-letter-spacing"),
                    problems,
                );
            },
            write: |config| config.markdown_letter_spacing.map(number),
        },
        bool_field!("remoteImages", markdown_remote_images),
        bool_field!("lineNumbers", markdown_line_numbers),
        bool_field!("shortcuts", markdown_shortcuts),
        bool_field!("focusMode", markdown_focus),
        bool_field!("typewriterMode", markdown_typewriter),
        bool_field!("preserveLineBreaks", markdown_preserve_line_breaks),
        bool_field!("selectionToolbar", markdown_selection_toolbar),
        string_field!("imageFolder", markdown_image_folder),
        string_field!("imageName", markdown_image_name),
        Field {
            key: "textWidth",
            read: |config, value, name, problems| {
                config.markdown_text_width = match value.as_str() {
                    Some("standard") => Some(TextWidth::Standard),
                    Some("wide") => Some(TextWidth::Wide),
                    Some("full") => Some(TextWidth::Full),
                    _ => {
                        problems.push(t!("config-text-width-invalid", name = name));
                        None
                    }
                };
            },
            write: |config| {
                let value = match config.markdown_text_width? {
                    TextWidth::Standard => "standard",
                    TextWidth::Wide => "wide",
                    TextWidth::Full => "full",
                };
                Some(Json::String(value.into()))
            },
        },
    ];

    /// `update` 一节。
    const UPDATE: &[Field<Self>] = &[bool_field!("autoCheck", update_auto_check)];

    /// `terminal` 一节。
    const TERMINAL: &[Field<Self>] = &[
        Field {
            key: "external",
            // 只有空白视为没写，使用系统默认的终端程序，不报告。
            read: |config, value, name, problems| match value.as_str() {
                Some(app) => {
                    let app = app.trim();
                    config.external_terminal = (!app.is_empty()).then(|| app.to_owned());
                }
                None => problems.push(t!("config-not-string", name = name)),
            },
            write: |config| config.external_terminal.clone().map(Json::String),
        },
        bool_field!("enabled", terminal_enabled),
        string_field!("font", terminal_font),
        Field {
            key: "size",
            read: |config, value, name, problems| {
                let label = t!("config-label-font-size");
                config.terminal_size =
                    read_number(value, name, Config::EDITOR_SIZE_RANGE, label, problems)
            },
            write: |config| config.terminal_size.map(number),
        },
        string_field!("shell", terminal_shell),
        bool_field!("shellIntegration", terminal_shell_integration),
        bool_field!("confirmClose", terminal_confirm_close),
        bool_field!("prompt", terminal_prompt),
        bool_field!("copyOnSelect", terminal_copy_on_select),
        bool_field!("boldIsBright", terminal_bold_is_bright),
        bool_field!("verticalTabs", terminal_vertical_tabs),
        bool_field!("applicationPriority", terminal_application_priority),
        Field {
            // `position` 在配置里是字符串，读入后只保留是否在右边。
            key: "position",
            read: |config, value, name, problems| match value.as_str() {
                Some("bottom") => config.terminal_right = Some(false),
                Some("right") => config.terminal_right = Some(true),
                _ => problems.push(t!("config-terminal-position-invalid", name = name)),
            },
            write: |config| {
                let right = config.terminal_right?;
                Some(Json::String(if right { "right" } else { "bottom" }.into()))
            },
        },
        Field {
            key: "scrollback",
            read: |config, value, name, problems| {
                let label = t!("config-label-lines");
                config.terminal_scrollback =
                    read_number(value, name, Config::SCROLLBACK_RANGE, label, problems)
                        .map(|n| n.round() as u32);
            },
            write: |config| config.terminal_scrollback.map(|n| number(n as f32)),
        },
        Field {
            key: "minimumContrast",
            read: |config, value, name, problems| {
                let label = t!("config-label-contrast");
                config.terminal_minimum_contrast =
                    read_number(value, name, Config::CONTRAST_RANGE, label, problems);
            },
            write: |config| config.terminal_minimum_contrast.map(number),
        },
        Field {
            key: "optionAsMeta",
            read: |config, value, name, problems| {
                config.option_as_meta = match value.as_str() {
                    Some("left") => Some(OptionAsMeta::Left),
                    Some("right") => Some(OptionAsMeta::Right),
                    Some("both") => Some(OptionAsMeta::Both),
                    Some("none") => Some(OptionAsMeta::None),
                    _ => {
                        problems.push(t!("config-option-as-meta-invalid", name = name));
                        None
                    }
                }
            },
            write: |config| {
                config
                    .option_as_meta
                    .map(|o| Json::String(o.name().to_owned()))
            },
        },
    ];

    /// `network` 一节。
    const NETWORK: &[Field<Self>] = &[bool_field!("systemProxy", system_proxy)];

    /// `keyboard` 一节：键位方案和改过的快捷键；命令名和按键写法由应用检查。
    const KEYBOARD: &[Field<Self>] = &[
        Field {
            key: "keymap",
            read: |config, value, name, problems| {
                config.keymap = match value.as_str() {
                    Some(key @ ("idea" | "vscode")) => Some(key.to_owned()),
                    _ => {
                        problems.push(t!("config-keymap-invalid", name = name));
                        None
                    }
                }
            },
            write: |config| config.keymap.clone().map(Json::String),
        },
        Field {
            key: "shortcuts",
            read: |config, value, name, problems| {
                let entries = value.as_object().and_then(|object| {
                    (object.iter())
                        .map(|(command, keys)| {
                            let keys = keys.as_array()?.iter().map(|key| key.as_str());
                            let keys: Option<Vec<&str>> = keys.collect();
                            Some((
                                command.clone(),
                                keys?.into_iter().map(str::to_owned).collect(),
                            ))
                        })
                        .collect::<Option<BTreeMap<String, Vec<String>>>>()
                });
                match entries {
                    Some(entries) => config.shortcuts = entries,
                    None => problems.push(t!("config-shortcuts-invalid", name = name)),
                }
            },
            write: |config| {
                (!config.shortcuts.is_empty()).then(|| {
                    let keys = |keys: &Vec<String>| {
                        Json::Array(keys.iter().cloned().map(Json::String).collect())
                    };
                    let object = config.shortcuts.iter().map(|(k, v)| (k.clone(), keys(v)));
                    Json::Object(object.collect())
                })
            },
        },
    ];

    /// `format` 一节，用户配置和项目配置共用。
    ///
    /// 语言可以写 id 或状态栏上显示的名字（如 `json`、`JSON`），统一存成 id。
    const FORMAT: &[Field<Self>] = &[
        bool_field!("onSave", format_on_save),
        Field {
            key: "onSaveExclude",
            read: |config, value, name, problems| {
                let Some(items) = value.as_array() else {
                    problems.push(t!("config-not-array", name = name));
                    return;
                };
                for item in items {
                    let Some(language) = item.as_str() else {
                        problems.push(t!("config-item-not-string", name = name));
                        continue;
                    };
                    if let Some(id) = language_id(language, name, problems)
                        && !config.format_on_save_exclude.contains(&id)
                    {
                        config.format_on_save_exclude.push(id);
                    }
                }
            },
            write: |config| {
                let ids = &config.format_on_save_exclude;
                (!ids.is_empty())
                    .then(|| Json::Array(ids.iter().cloned().map(Json::String).collect()))
            },
        },
        Field {
            key: "commands",
            read: |config, value, name, problems| {
                read_commands(value, name, &mut config.format_commands, problems)
            },
            write: |config| commands_json(&config.format_commands),
        },
        bool_field!("fixOnSave", fix_on_save),
        Field {
            key: "fixCommands",
            read: |config, value, name, problems| {
                read_commands(value, name, &mut config.fix_commands, problems)
            },
            write: |config| commands_json(&config.fix_commands),
        },
    ];

    /// `attribution` 一节，用户配置和项目配置共用。
    const ATTRIBUTION: &[Field<Self>] = &[
        bool_field!("enabled", attribution_enabled),
        bool_field!("showHighlights", attribution_show_highlights),
    ];

    /// 项目配置 `.plinth/config.json` 允许覆盖的 `markdown` 字段。
    const PROJECT_MARKDOWN: &[Field<Self>] = &[
        string_field!("imageFolder", markdown_image_folder),
        string_field!("imageName", markdown_image_name),
    ];

    /// `import` 一节：导入默认策略。
    const IMPORT: &[Field<Self>] = &[
        bool_field!("localizeImages", import_localize_images),
        bool_field!("openAfter", import_open_after),
    ];

    /// `export` 一节：导出默认规则与外部工具。
    const EXPORT: &[Field<Self>] = &[
        Field {
            key: "pdfPageSize",
            read: |config, value, name, problems| {
                config.export_pdf_page_size = match value.as_str() {
                    Some("a4") => Some(PdfPageSize::A4),
                    Some("letter") => Some(PdfPageSize::Letter),
                    Some("a5") => Some(PdfPageSize::A5),
                    _ => {
                        problems.push(t!("config-pdf-page-size-invalid", name = name));
                        None
                    }
                }
            },
            write: |config| {
                config
                    .export_pdf_page_size
                    .map(|size| Json::String(size.name().to_owned()))
            },
        },
        bool_field!("htmlInlineAssets", export_html_inline_assets),
        Field {
            key: "markdownFrontMatter",
            read: |config, value, name, problems| {
                config.export_markdown_front_matter = match value.as_str() {
                    Some("keep") => Some(FrontMatterExport::Keep),
                    Some("strip") => Some(FrontMatterExport::Strip),
                    _ => {
                        problems.push(t!("config-front-matter-export-invalid", name = name));
                        None
                    }
                }
            },
            write: |config| {
                config
                    .export_markdown_front_matter
                    .map(|mode| Json::String(mode.name().to_owned()))
            },
        },
        string_field!("pandocPath", export_pandoc_path),
    ];

    /// `sync` 一节：外部冲突处理偏好。
    const SYNC: &[Field<Self>] = &[Field {
        key: "conflictPolicy",
        read: |config, value, name, problems| {
            config.sync_conflict_policy = match value.as_str() {
                Some("auto-merge") => Some(SyncConflictPolicy::AutoMerge),
                Some("always-ask") => Some(SyncConflictPolicy::AlwaysAsk),
                _ => {
                    problems.push(t!("config-sync-conflict-policy-invalid", name = name));
                    None
                }
            }
        },
        write: |config| {
            config
                .sync_conflict_policy
                .map(|policy| Json::String(policy.name().to_owned()))
        },
    }];

    /// `experimental` 一节，存放尚未稳定的实验性功能开关。
    const EXPERIMENTAL: &[Field<Self>] = &[
        bool_field!("agent", experimental_agent),
        bool_field!("extensions", experimental_extensions),
    ];

    /// 在 `fields` 中找键名为 `key` 的一项。
    fn find<'a>(fields: &'a [Field<Self>], key: &str) -> Option<&'a Field<Self>> {
        fields.iter().find(|field| field.key == key)
    }

    /// 顶层的 `key` 是否是认识的设置：[`Config::SECTIONS`] 中某一节的名字，或 [`Config::TOP_LEVEL`] 中的一项。
    fn is_known(key: &str) -> bool {
        Self::SECTIONS.iter().any(|&(name, _)| name == key)
            || Self::find(Self::TOP_LEVEL, key).is_some()
    }

    /// 把名为 `name` 的一节读入 `config`：不是对象，或其中有 `fields` 以外的键时，记入 `problems`。
    fn read_section(
        config: &mut Self,
        name: &str,
        fields: &[Field<Self>],
        section: &Json,
        problems: &mut Vec<String>,
    ) {
        let Some(values) = section.as_object() else {
            problems.push(t!("config-not-object", name = name));
            return;
        };
        for (key, value) in values {
            match Self::find(fields, key) {
                Some(field) => (field.read)(config, value, &format!("{name}.{key}"), problems),
                None => problems.push(t!("config-unknown-key", key = format!("{name}.{key}"))),
            }
        }
    }
}

/// 把 `f32` 转成 JSON 数字，按 `f32` 的最短十进制写法输出：`12.3` 不写成 `12.300000190734863`。
fn number(value: f32) -> Json {
    Json::Number(value.to_string().parse().unwrap_or(f64::from(value)))
}

#[cfg(test)]
mod tests;
