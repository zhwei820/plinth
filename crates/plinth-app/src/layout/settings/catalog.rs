//! 设置项枚举、控件类型、预设选项表与显示标签格式化函数。

use std::collections::HashMap;
use std::sync::LazyLock;

use super::*;
use plinth_i18n::t;

pub(crate) fn language_label(choice: plinth_i18n::LocaleChoice) -> &'static str {
    use plinth_i18n::{Locale, LocaleChoice};
    match choice {
        LocaleChoice::Auto => t!("settings-language-auto"),
        LocaleChoice::Fixed(Locale::ZhCn) => "简体中文",
        LocaleChoice::Fixed(Locale::EnUs) => "English",
    }
}

pub(crate) const OPEN_FOLDER_OPTIONS: [Option<bool>; 3] = [None, Some(false), Some(true)];

pub(crate) fn open_folder_label(choice: Option<bool>) -> &'static str {
    match choice {
        None => t!("settings-open-folder-ask"),
        Some(false) => t!("settings-open-folder-current"),
        Some(true) => t!("settings-open-folder-new"),
    }
}

/// 外观页「字体大小」的可选预设值（Tailwind v3 档位，逻辑像素）。
pub const FONT_SIZE_OPTIONS: [f32; 6] = [12.0, 14.0, 16.0, 18.0, 20.0, 24.0];
/// 外观页「行高」的可选预设值（Tailwind v3 `leading-*` 档位倍数）。
pub const LINE_HEIGHT_OPTIONS: [f32; 6] = [1.0, 1.25, 1.375, 1.5, 1.625, 2.0];
/// Markdown 正文的附加字间距（Tailwind v3 `tracking-*` 档位，em）。
pub const LETTER_SPACING_OPTIONS: [f32; 6] = [-0.05, -0.025, 0.0, 0.025, 0.05, 0.1];
/// 外观页「内容宽度」的可选预设值（Tailwind v3 `container` 档位，逻辑像素）。
pub const CONTENT_WIDTH_OPTIONS: [u16; 5] = [640, 768, 1024, 1280, 1536];
/// 外观页「段落间距」的可选预设值（Tailwind v3 间距比例，em）。
pub const PARAGRAPH_SPACING_OPTIONS: [f32; 6] = [0.0, 0.5, 0.75, 1.0, 1.25, 1.5];

const FONT_SIZE_TIER_LABELS: [Label; 6] = [
    || t!("settings-font-size-xs"),
    || t!("settings-font-size-sm"),
    || t!("settings-font-size-base"),
    || t!("settings-font-size-lg"),
    || t!("settings-font-size-xl"),
    || t!("settings-font-size-2xl"),
];
const LINE_HEIGHT_TIER_LABELS: [Label; 6] = [
    || t!("settings-line-height-none"),
    || t!("settings-line-height-tight"),
    || t!("settings-line-height-snug"),
    || t!("settings-line-height-normal"),
    || t!("settings-line-height-relaxed"),
    || t!("settings-line-height-loose"),
];
const LETTER_SPACING_TIER_LABELS: [Label; 6] = [
    || t!("settings-letter-spacing-tighter"),
    || t!("settings-letter-spacing-tight"),
    || t!("settings-letter-spacing-normal"),
    || t!("settings-letter-spacing-wide"),
    || t!("settings-letter-spacing-wider"),
    || t!("settings-letter-spacing-widest"),
];
const CONTENT_WIDTH_TIER_LABELS: [Label; 5] = [
    || t!("settings-content-width-sm"),
    || t!("settings-content-width-md"),
    || t!("settings-content-width-lg"),
    || t!("settings-content-width-xl"),
    || t!("settings-content-width-2xl"),
];
const PARAGRAPH_SPACING_TIER_LABELS: [Label; 6] = [
    || t!("settings-paragraph-spacing-none"),
    || t!("settings-paragraph-spacing-tight"),
    || t!("settings-paragraph-spacing-snug"),
    || t!("settings-paragraph-spacing-normal"),
    || t!("settings-paragraph-spacing-relaxed"),
    || t!("settings-paragraph-spacing-loose"),
];

fn match_f32_preset(options: &[f32], value: f32, eps: f32) -> Option<usize> {
    options.iter().position(|&opt| (opt - value).abs() < eps)
}

fn format_font_size_value(px: f32) -> String {
    format!("{} px", format_number(px))
}

fn format_letter_spacing_value(value: f32) -> String {
    if value.abs() < 0.0005 {
        "0 em".to_owned()
    } else {
        let sign = if value > 0.0 { "+" } else { "" };
        format!("{sign}{} em", format_number(value))
    }
}

fn format_content_width_value(px: u16) -> String {
    format!("{px} px")
}

fn format_paragraph_spacing_value(em: f32) -> String {
    format!("{} em", format_number(em))
}

/// 返回「字体大小」第 `index` 档预设的（档位名, 数值）文本对，用于菜单对齐分列显示。
pub fn font_size_option_parts(index: usize) -> Option<(&'static str, String)> {
    let &px = FONT_SIZE_OPTIONS.get(index)?;
    Some((FONT_SIZE_TIER_LABELS[index](), format_font_size_value(px)))
}

/// 返回「行高」第 `index` 档预设的（档位名, 数值）文本对，用于菜单对齐分列显示。
pub fn line_height_option_parts(index: usize) -> Option<(&'static str, String)> {
    let &v = LINE_HEIGHT_OPTIONS.get(index)?;
    Some((LINE_HEIGHT_TIER_LABELS[index](), format_number(v)))
}

/// 返回「字间距」第 `index` 档预设的（档位名, 数值）文本对，用于菜单对齐分列显示。
pub fn letter_spacing_option_parts(index: usize) -> Option<(&'static str, String)> {
    let &value = LETTER_SPACING_OPTIONS.get(index)?;
    Some((
        LETTER_SPACING_TIER_LABELS[index](),
        format_letter_spacing_value(value),
    ))
}

/// 返回「内容宽度」第 `index` 档预设的（档位名, 数值）文本对，用于菜单对齐分列显示。
pub fn content_width_option_parts(index: usize) -> Option<(&'static str, String)> {
    let &px = CONTENT_WIDTH_OPTIONS.get(index)?;
    Some((
        CONTENT_WIDTH_TIER_LABELS[index](),
        format_content_width_value(px),
    ))
}

/// 返回「内容宽度」全宽档位的（档位名, 数值）文本对，用于菜单对齐分列显示。
pub fn content_width_full_parts() -> (&'static str, String) {
    (t!("settings-content-width-full"), "100%".to_owned())
}

/// 返回「段落间距」第 `index` 档预设的（档位名, 数值）文本对，用于菜单对齐分列显示。
pub fn paragraph_spacing_option_parts(index: usize) -> Option<(&'static str, String)> {
    let &em = PARAGRAPH_SPACING_OPTIONS.get(index)?;
    Some((
        PARAGRAPH_SPACING_TIER_LABELS[index](),
        format_paragraph_spacing_value(em),
    ))
}

/// 格式化字体大小选项的显示文本。
pub fn font_size_label(value: Option<f32>) -> String {
    match value {
        None => t!("settings-follow-theme").to_owned(),
        Some(px) => {
            let formatted = format_font_size_value(px);
            match match_f32_preset(&FONT_SIZE_OPTIONS, px, 0.05) {
                Some(i) => format!("{} ({formatted})", FONT_SIZE_TIER_LABELS[i]()),
                None => formatted,
            }
        }
    }
}

/// 格式化字间距选项的显示文本。
pub fn letter_spacing_label(value: Option<f32>) -> String {
    match value {
        None => t!("settings-follow-theme").to_owned(),
        Some(value) => {
            let formatted = format_letter_spacing_value(value);
            match match_f32_preset(&LETTER_SPACING_OPTIONS, value, 0.0005) {
                Some(i) => format!("{} ({formatted})", LETTER_SPACING_TIER_LABELS[i]()),
                None => formatted,
            }
        }
    }
}

/// 格式化行高选项的显示文本。
pub fn line_height_label(value: Option<f32>) -> String {
    match value {
        None => t!("settings-follow-theme").to_owned(),
        Some(v) => {
            let formatted = format_number(v);
            match match_f32_preset(&LINE_HEIGHT_OPTIONS, v, 0.0005) {
                Some(i) => format!("{} ({formatted})", LINE_HEIGHT_TIER_LABELS[i]()),
                None => formatted,
            }
        }
    }
}

/// 返回「内容宽度」全宽档位的显示文本。
pub fn content_width_full_label() -> String {
    let (tier, value) = content_width_full_parts();
    format!("{tier} ({value})")
}

/// 格式化内容宽度选项的显示文本。
pub fn content_width_label(
    px: Option<u16>,
    text_width: Option<plinth_config::TextWidth>,
) -> String {
    match px {
        Some(px) => {
            let formatted = format_content_width_value(px);
            match CONTENT_WIDTH_OPTIONS.iter().position(|&opt| opt == px) {
                Some(i) => format!("{} ({formatted})", CONTENT_WIDTH_TIER_LABELS[i]()),
                None => formatted,
            }
        }
        None => match text_width {
            Some(plinth_config::TextWidth::Full) => content_width_full_label(),
            Some(choice) => text_width_label(choice).to_owned(),
            None => t!("settings-follow-theme").to_owned(),
        },
    }
}

/// 格式化段落间距选项的显示文本。
pub fn paragraph_spacing_label(value: Option<f32>) -> String {
    match value {
        None => t!("settings-follow-theme").to_owned(),
        Some(em) => {
            let formatted = format_paragraph_spacing_value(em);
            match match_f32_preset(&PARAGRAPH_SPACING_OPTIONS, em, 0.0005) {
                Some(i) => format!("{} ({formatted})", PARAGRAPH_SPACING_TIER_LABELS[i]()),
                None => formatted,
            }
        }
    }
}

fn format_number(value: f32) -> String {
    let text = format!("{value:.3}");
    let trimmed = text.trim_end_matches('0').trim_end_matches('.');
    if trimmed == "-0" {
        "0".to_owned()
    } else {
        trimmed.to_owned()
    }
}

/// 一个设置项。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(not(feature = "experimental-modules"), allow(dead_code))]
pub enum Setting {
    #[default]
    Language,
    RestoreWindow,
    RemoteImages,
    UiZoom,
    StatusBar,
    /// 非 macOS 桌面端在顶栏左上角显示主菜单按钮（`ui.menuButton`）。
    AppMenuButton,
    SelectionToolbar,
    MarkdownShortcuts,
    OpenFolder,
    WorkspaceImageFolder,
    ImageFolder,
    ImageName,
    /// 一键创建或打开 iCloud 云盘中的 Plinth 常用目录。
    #[cfg(not(target_arch = "wasm32"))]
    SyncAddICloudFolder,
    /// 通过系统面板将本机或云盘文件夹加入常用列表。
    #[cfg(not(target_arch = "wasm32"))]
    SyncAddFolder,
    /// 立即同步当前工作区（执行 Git 提交/推送或 E2EE 对象存储同步）。
    #[cfg(not(target_arch = "wasm32"))]
    SyncNow,
    /// 打开用于配置 Git/S3/WebDAV/GitHub E2EE 同步通道的配置文件。
    #[cfg(not(target_arch = "wasm32"))]
    SyncProfilesFile,
    /// 磁盘与云端产生差异时的默认冲突处理策略。
    SyncConflictPolicy,
    WorkspaceConfig,
    /// 导入时自动将外链图片本地化。
    ImportLocalizeImages,
    /// 导入完成后自动打开目标目录。
    ImportOpenAfter,
    /// 当前启用的导出预设方案。
    ExportPreset,
    /// 打开或编辑导出预设配置文件（`export-presets.json`）。
    #[cfg(not(target_arch = "wasm32"))]
    ExportPresetsFile,
    /// 默认导出 PDF 纸张尺寸。
    ExportPdfPageSize,
    /// 导出 HTML 时内联样式与图片。
    ExportHtmlInlineAssets,
    /// 导出标准 Markdown 时对 YAML Front Matter 的处理。
    ExportMarkdownFrontMatter,
    /// 外部 Pandoc 可执行文件路径。
    #[cfg(not(target_arch = "wasm32"))]
    ExportPandocPath,
    /// 外观（自动、浅色、深色）。
    Theme,
    /// 浅色外观使用的主题。
    LightTheme,
    /// 深色外观使用的主题。
    DarkTheme,
    /// 打开用户主题目录。
    #[cfg(not(target_arch = "wasm32"))]
    ThemesDirectory,
    /// 从本机安装主题包。
    #[cfg(not(target_arch = "wasm32"))]
    InstallTheme,
    /// 正文字体（Markdown 正文）。
    BodyFont,
    /// 代码字体（Markdown 代码块、行内代码与源码）。
    CodeFont,
    /// 字体大小。
    MarkdownFontSize,
    /// 正文行高。
    LineHeight,
    /// Markdown 正文的附加字间距。
    LetterSpacing,
    /// 编辑窗口内容宽度。
    ContentWidth,
    /// 段落间距。
    ParagraphSpacing,
    /// 编辑区字体。
    EditorFont,
    /// 编辑区字号。
    EditorSize,
    /// Tab 宽度。
    TabWidth,
    /// 自动保存。
    AutoSave,
    /// 热退出：退出时不逐个询问是否保存，下次打开时恢复未保存的修改。
    HotExit,
    /// 关闭窗口或退出前先确认。
    ConfirmClose,
    /// 启动时打开上次退出时打开的目录和标签。
    RestoreFolder,
    /// 粘滞滚动：滚动时在编辑区顶部钉住当前所在的函数、类和标题。
    StickyScroll,
    /// 自动换行。
    WordWrap,
    /// 超长行显示全部内容（`wholeLines`）。
    WholeLines,
    /// 编辑区右侧的缩略图。
    Minimap,
    /// 文件视图底部的大纲。
    Outline,
    /// 显示行号。
    LineNumbers,
    /// 差异单栏显示。
    DiffInline,
    /// 何时显示空格和制表符。
    RenderWhitespace,
    /// 文件树把连续的单子目录合并显示为一行。
    CompactFolders,
    /// 预览标签：在文件树中单击文件时在预览标签中打开。
    PreviewOnClick,
    /// 写作界面里在文件树中单击文件时替换当前标签。
    ReplaceTabOnClick,
    /// macOS 上将 Plinth 设为 `.md` / `.markdown` 的系统默认打开方式。
    DefaultMarkdownApp,
    /// Markdown 预览显示行号（`markdown.lineNumbers`）。
    MarkdownLineNumbers,
    /// Render ordinary single newlines as visible breaks in Markdown (`markdown.preserveLineBreaks`).
    MarkdownPreserveLineBreaks,
    /// 编辑 Markdown 时淡化光标所在段落以外的文字（`markdown.focusMode`）。
    MarkdownFocus,
    /// 编辑 Markdown 时光标所在的行停在中间（`markdown.typewriterMode`）。
    MarkdownTypewriter,
    /// 定时检查更新。
    CheckUpdates,
    /// 联网的命令跟随系统的代理设置（`network.systemProxy`）。
    SystemProxy,
    /// 「通用」页的版本号，只读。
    Version,
    /// 「通用」页的更新状态和「检查更新」按钮。
    Updates,
    /// 「通用」页的「更新日志」：在阅读标签中打开，列出各版的更改。
    ReleaseNotes,
    /// 「通用」页的官网链接。
    Website,
    /// 「通用」页的源代码仓库（GitHub）链接。
    Repository,
    /// 「通用」页的开源许可：许可证名称，链接到许可证全文。
    License,
    /// 新建终端时运行的 shell（`terminal.shell`）。
    TerminalShell,
    /// 终端面板的位置：编辑区下方或右侧。
    TerminalPosition,
    /// 终端标签的位置：顶部或右侧。
    TerminalTabPosition,
    /// 终端字体。
    TerminalFont,
    /// 终端字号。
    TerminalSize,
    /// 终端中选中文字时自动复制。
    TerminalCopyOnSelect,
    /// 关闭仍有程序运行的终端标签前确认。
    TerminalConfirmClose,
    /// 用户未设置提示符时使用 plinth 的提示符。
    TerminalPrompt,
    /// 注入 shell 集成，按命令分块。
    TerminalShellIntegration,
    /// 暂停内容增强的快捷键，保留终端管理和复制、粘贴。
    TerminalApplicationPriority,
    /// 终端中用作 Meta 键的 ⌥（只在 macOS 上列出）。
    TerminalOptionAsMeta,
    /// 把目录拖进已打开目录的窗口时怎样处理（`dropFolder`）。
    DropFolder,
    /// 终端模块的开关。
    TerminalModule,
    /// 实验性功能开关：连接 Agent 与 AI 内容归属（`experimental.agent`）。
    ExperimentalAgent,
    /// 实验性功能开关：扩展与插件体系 Beta（`experimental.extensions`）。
    ExperimentalExtensions,
    /// 「扩展」页：打开本地扩展目录。
    ExtensionsDirectory,
    /// 「扩展」页：重新扫描扩展目录并刷新能力。
    ExtensionsReload,
    /// AI 内容归属与侧车记录的开关（`attribution.enabled`）。
    AttributionEnabled,
    /// 在编辑器和预览中展示 AI 归属视觉标记（`attribution.showHighlights`）。
    AttributionShowHighlights,
    /// 「连接 Agent」页：复制 `npx skills add` 安装命令。
    AgentInstallSkill,
    /// 「连接 Agent」页：复制完整的 Agent 安装提示词。
    AgentSetupPrompt,
    /// 「连接 Agent」页：打开 `docs/AGENT_INSTALL.md` 说明链接。
    AgentInstallGuide,
    /// 「连接 Agent」页：一键安装 `plinth-cli` 到 `~/.local/bin`。
    AgentInstallCli,
    /// 「连接 Agent」页：复制常用 `plinth-cli` 示例命令。
    AgentCliExamples,
    /// 「连接 Agent」页：复制 Agent Hook 接入命令。
    AgentHookCommand,
    /// 「快捷键」页顶部的搜索框。
    ///
    /// 该页没有设置项，选中这一项即表示停留在该页。
    KeySearch,
}

impl Setting {
    /// 名称或说明中是否含有 `query`；`query` 须已去掉首尾空白并转为小写，比较时不区分大小写。
    pub fn matches(self, query: &str) -> bool {
        let has = |text: &str| text.to_lowercase().contains(query);
        has(self.label()) || self.description().is_some_and(has)
    }

    /// 返回搜索 `query` 时列出的设置项，顺序与搜索结果中从上到下的顺序相同（见
    /// [`search_sections`]）；键盘上下移动按此顺序进行。
    pub fn found(query: &str, modules: Modules) -> Vec<Setting> {
        (search_sections(query, modules).into_iter())
            .flat_map(|(_, section)| section.items)
            .collect()
    }

    /// 返回列出的各页（见 [`SettingsPage::listed`]）的全部设置项，顺序为从第一页到最后一页、
    /// 每页从上到下。
    ///
    /// 键盘上下移动按此顺序进行，越过一页的首尾时切换到相邻页。
    pub fn all(modules: Modules) -> Vec<Setting> {
        SettingsPage::listed(modules)
            .flat_map(|page| match page {
                // 「快捷键」页没有设置项，移动到该页即选中该页的搜索框。
                SettingsPage::Keys => vec![Setting::KeySearch],
                page => page
                    .sections()
                    .into_iter()
                    .flat_map(|section| section.items)
                    .collect(),
            })
            .collect()
    }

    /// 返回设置项所在的页。
    pub fn page(self) -> Option<SettingsPage> {
        static PAGES: LazyLock<HashMap<Setting, SettingsPage>> = LazyLock::new(|| {
            let mut pages = HashMap::from([(Setting::KeySearch, SettingsPage::Keys)]);
            for macos in [true, false] {
                let mut seen = std::collections::HashSet::from([Setting::KeySearch]);
                for page in SettingsPage::ALL {
                    // 收录平台专属项和条件项的固定归属，显示时再按当前配置过滤。
                    for section in page.sections_for_platform(macos) {
                        for setting in section.items {
                            debug_assert!(seen.insert(setting), "设置项被重复分组：{setting:?}");
                            if let Some(previous) = pages.insert(setting, page) {
                                debug_assert_eq!(previous, page, "设置项跨页重复：{setting:?}");
                            }
                        }
                    }
                }
            }
            pages
        });
        PAGES.get(&self).copied()
    }
}

/// 设置项右边的控件种类。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingControl {
    /// 字体名输入框。
    Font,
    /// 普通文本输入框。
    Text,
    /// 加减数值。
    Stepper,
    /// 外观（自动、浅色、深色）分段控件。
    Themes,
    /// 开关。
    Switch,
    /// 默认 shell、Git 程序：点击后弹出菜单或直接输入的值。
    Command,
    /// 组下方的文字按钮。
    Action,
    /// 点击后弹出菜单的值，显示当前选择。
    Choice,
    /// 「快捷键」页的搜索框；不按设置行排列，整页单独布局（[`KeysLayout`]）。
    Search,
    /// Clicking the displayed value copies it to the clipboard.
    CopyValue,
    /// 右侧一段链接文字，后跟外链箭头；点击后在浏览器中打开。
    Link,
    /// 右侧的按钮（「检查更新」）。
    Button,
}

/// 返回一段界面文字的函数；文字随当前界面语言变化，常量表中以此代替字符串。
pub type Label = fn() -> &'static str;

/// 主题缩略图及返回其名称的函数，顺序为从左到右。
pub const THEME_CHOICES: [(ThemeChoice, Label); 3] = [
    (ThemeChoice::Auto, || t!("settings-theme-auto")),
    (ThemeChoice::Light, || t!("settings-theme-light")),
    (ThemeChoice::Dark, || t!("settings-theme-dark")),
];
