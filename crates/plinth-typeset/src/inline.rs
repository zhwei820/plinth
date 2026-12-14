//! 行内文字的排版：拆成一个个字、量宽度、按规则换行，再按样式合成一段段文字。
//!
//! [`Cx::flow_at`] 排一段行内文字（段落、标题、表格单元格都走这里），图片、行内公式、
//! 行内代码的留白各是一个不可再分的单位；换行规则见 [`break_lines`]。坐标和尺寸都是逻辑像素。

use std::path::PathBuf;
use std::sync::Arc;

use plinth_markdown::{Align, IMAGE_MARK, Inline, Length, Style};
use plinth_render::{Color, Faux, FontKind, Rect, Stroke};
use unicode_bidi::{BidiInfo, Level};
use unicode_segmentation::UnicodeSegmentation;

use super::math::MathBox;
use super::{Cx, Flow, Item, Para, Span};
use crate::ImageStatus;

/// 行内文字拆出的一个单位（一个字、图片、行内代码两边的留白）。
/// 查找 emoji 序列的起点时向前看的字符数上限（个）：Unicode 推荐的 emoji 序列最长 10 个
/// 字符（带肤色的多人组合），取 16 留有余量。
const SEQUENCE_LOOKBACK: usize = 16;

/// 字符 `c` 接在 `atoms` 末尾的若干字符之后组成 emoji 序列时，返回序列第一个字符在 `atoms`
/// 中的下标；只看样式 `run` 相同的连续字符，取最长的一个序列。
fn sequence_start(atoms: &[Atom], c: char, run: usize) -> Option<usize> {
    let tail: Vec<char> = atoms
        .iter()
        .rev()
        .take(SEQUENCE_LOOKBACK)
        .map_while(|a| match a.kind {
            AtomKind::Char(p) if a.run == run => Some(p),
            _ => None,
        })
        .collect();
    (1..=tail.len()).rev().find_map(|count| {
        let unit = tail[..count].iter().rev().copied().chain([c]);
        (plinth_emoji::sequence_len(unit) == count + 1).then(|| atoms.len() - count)
    })
}

struct Atom {
    kind: AtomKind,
    /// 宽度（逻辑像素，含排版阶段施加的字距、混排留白或标点挤压）。
    width: f32,
    /// 仅因与后一原子相邻而附加在末尾的视觉留白（如中西文混排间距）；若在该原子后折行则去掉。
    trailing_gap: f32,
    /// 行首开括号挤压时字形相对 `x` 的左移量（逻辑像素）。
    lead_shift: f32,
    /// 在样式表（`atoms` 返回的第二项）中的序号。
    run: usize,
    /// 这一个前面能不能换行。
    brk: bool,
    /// 字素与不可断空格相连的字符，紧急折行也不拆开。
    attached: bool,
    /// 是否空格：折行时行首的空格去掉，行尾的空格不算进底色和链接范围。
    space: bool,
    /// 在原文中的位置（字节偏移，相对顶层块）；由原文生成的文字为 `None`。
    source: Option<u32>,
}

enum AtomKind {
    /// 一个字符（制表符已换成空格）。
    Char(char),
    /// 行内代码两边的留白。
    Pad,
    /// 网页链接末尾的图标；不属于正文，不参与复制和选区。
    ExternalLink,
    /// 行内图片。
    Image {
        /// 图片文件的路径。
        path: PathBuf,
        /// 显示高度（逻辑像素），宽度记在同名的 `width` 字段。
        h: f32,
    },
    /// 行内公式：排好的结果和原文（复制、查找用）。
    Math { b: Arc<MathBox>, tex: Arc<str> },
    /// 原文里的硬换行（`<br>`、行尾两个空格）。
    Newline,
}

/// 一段样式解析好以后的字体、字号和颜色。
#[derive(Clone, Copy)]
struct RunStyle {
    /// 字体（正文用界面字体，行内代码用等宽字体）。
    font: FontKind,
    /// 模拟粗体、斜体。
    faux: Faux,
    /// 字号（逻辑像素）。
    size: f32,
    /// 文字颜色。
    color: Color,
    /// 样式位（`Style` 的位或）：决定底色、下划线、删除线、链接。
    flags: u16,
    /// 链接在 `Inline::links` 中的序号，从 1 起；不是链接时为 0。
    link: u16,
    /// 基线上移多少（脚注编号是上标）。
    rise: f32,
    /// 图片加载失败时的替代文字胶囊样式。
    broken: bool,
}

impl Cx<'_, '_> {
    fn style_of(&self, style: Style, para: Para) -> RunStyle {
        let code = style.has(Style::CODE);
        let note = style.has(Style::NOTE);
        let (sup, sub) = (style.has(Style::SUP), style.has(Style::SUB));
        let size = if code {
            para.size * self.style.inline_code_scale
        } else if note || sup || sub {
            para.size * 0.75
        } else if style.has(Style::SMALL) {
            para.size * 0.85
        } else {
            para.size
        };
        let emphatic = style.has(Style::EMPHASIS);
        let strong = style.has(Style::STRONG);
        let mark = style.has(Style::MARK);
        let elements = &self.colors.elements;
        let font = if code {
            FontKind::Mono
        } else if emphatic && self.style.em_font {
            FontKind::BodyEmphasis
        } else {
            para.font
        };
        let weight = if code {
            None
        } else if strong {
            self.style.strong_weight.or(para.weight)
        } else {
            para.weight
        };
        RunStyle {
            font,
            faux: Faux {
                bold: !code && (para.bold || strong),
                italic: emphatic && !self.style.em_font,
                weight,
            },
            size,
            color: if style.has(Style::SYNTAX) {
                self.colors.muted
            } else if style.link != 0 || note {
                self.colors.link
            } else {
                let mut color = para.color;
                for override_color in [
                    strong.then_some(elements.strong).flatten(),
                    emphatic.then_some(elements.em).flatten(),
                    mark.then_some(elements.mark_text).flatten(),
                    code.then_some(elements.inline_code_text).flatten(),
                ]
                .into_iter()
                .flatten()
                {
                    color = override_color;
                }
                color
            },
            flags: if para.strike && !style.has(Style::SYNTAX) {
                style.flags | Style::STRIKE
            } else {
                style.flags
            },
            link: style.link,
            rise: if note || sup {
                para.size * 0.35
            } else if sub {
                -para.size * 0.15
            } else {
                0.0
            },
            broken: false,
        }
    }

    /// 返回图片 `url` 的本地路径（网址的图片是下载到的缓存文件）和显示大小（逻辑像素）。
    ///
    /// 无法显示（读不了、下载不了、不让联网）时返回 `None`；还在读时大小为 0。
    fn image(&mut self, image: &plinth_markdown::Image, room: f32) -> Option<(PathBuf, f32, f32)> {
        // `<picture>` 给深色外观配了图时，深色主题用它。
        let url = match &image.dark {
            Some(dark) if self.dark => dark,
            _ => &image.url,
        };
        let path = (self.image_path)(url)?;
        let (width, height) = match self.images.image_status(&path) {
            Some(ImageStatus::Ready {
                width,
                height,
                density,
            }) => (width / density.max(1), height / density.max(1)),
            Some(ImageStatus::Failed) => return None,
            Some(ImageStatus::Loading) => return Some((path, 0.0, 0.0)),
            None => {
                self.wanted.push((path.clone(), url.clone()));
                return Some((path, 0.0, 0.0));
            }
        };
        let (w, h) = (width.max(1) as f32, height.max(1) as f32);
        // 百分比按一行的宽度算（README 里 `width="49.45%"` 的几张图并排）。
        // 只量宽度、不限行宽时（`room` 无穷大）按原图大小。
        let width = image.width.and_then(|width| match width {
            Length::Px(px) => Some(px),
            Length::Percent(p) if room.is_finite() => {
                Some((room * p as f32 / 10000.0).floor().max(1.0) as u32)
            }
            Length::Percent(_) => None,
        });
        // HTML 写了宽或高时按它，只写其中一项时另一项按比例计算。
        let zoom = image.zoom.map_or(1.0, |z| z as f32 / 100.0);
        let (w, h) = match (width, image.height) {
            (Some(ww), Some(hh)) => (ww as f32, hh as f32),
            (Some(ww), None) => (ww as f32, h * ww as f32 / w),
            (None, Some(hh)) => (w * hh as f32 / h, hh as f32),
            (None, None) => (w * zoom, h * zoom),
        };
        // 不超过一行的宽度，按比例缩小。
        let fit = (room / w).min(1.0);
        Some((path, (w * fit).floor().max(1.0), (h * fit).floor().max(1.0)))
    }

    /// 把行内文字拆成一个个字，量好宽度、标好哪里能换行。
    fn atoms(
        &mut self,
        inline: &Inline,
        para: Para,
        room: f32,
    ) -> (Vec<Atom>, Vec<RunStyle>, Option<Directions>) {
        let mut atoms: Vec<Atom> = Vec::with_capacity(inline.text.len());
        let mut runs = Vec::new();
        let mut images = inline.images.iter();
        for (range, style) in inline.runs() {
            let mut st = self.style_of(style, para);
            if st.link != 0
                && inline
                    .links
                    .get(st.link as usize - 1)
                    .is_some_and(|url| url.starts_with(plinth_markdown::note_links::PLAIN_LINK))
            {
                st.color = self.style_of(Style { link: 0, ..style }, para).color;
            }
            end_web_link(&mut atoms, &mut runs, inline, st.link);
            let run = runs.len();
            runs.push(st);
            if style.has(Style::MATH) {
                let tex = &inline.text[range.clone()];
                let b = crate::math::layout(self.frame, self.dark, tex, st.size, false, st.color);
                let width = b.w;
                atoms.push(Atom {
                    kind: AtomKind::Math {
                        b: Arc::new(b),
                        tex: tex.into(),
                    },
                    width,
                    trailing_gap: 0.0,
                    lead_shift: 0.0,
                    run,
                    brk: true,
                    attached: false,
                    space: false,
                    source: source_of(inline, range.start),
                });
                continue;
            }
            let code = style.has(Style::CODE);
            let pad = st.size * 0.4;
            if code {
                atoms.push(Atom {
                    kind: AtomKind::Pad,
                    width: pad,
                    trailing_gap: 0.0,
                    lead_shift: 0.0,
                    run,
                    brk: true,
                    attached: false,
                    space: false,
                    source: None,
                });
            }
            let start = range.start;
            for (i, c) in inline.text[range].char_indices() {
                let source = inline
                    .char_source_of(start + i)
                    .and_then(|s| u32::try_from(s).ok());
                if c == IMAGE_MARK {
                    let source = source.or_else(|| source_of(inline, start + i));
                    let Some(image) = images.next() else { continue };
                    match self.image(image, room) {
                        Some((path, w, h)) => atoms.push(Atom {
                            kind: AtomKind::Image { path, h },
                            width: w,
                            trailing_gap: 0.0,
                            lead_shift: 0.0,
                            run,
                            brk: true,
                            attached: false,
                            space: false,
                            source,
                        }),
                        // 无法显示时以淡色胶囊占位展示替代文字，并与原文位置保持对齐。
                        None => {
                            let broken_st = RunStyle {
                                font: para.font,
                                faux: Faux::default(),
                                size: st.size,
                                color: self.colors.muted,
                                flags: st.flags & !Style::CODE,
                                link: st.link,
                                rise: st.rise,
                                broken: true,
                            };
                            let broken_run = runs.len();
                            runs.push(broken_st);
                            let pad = (broken_st.size * 0.3).round();
                            atoms.push(Atom {
                                kind: AtomKind::Pad,
                                width: pad,
                                trailing_gap: 0.0,
                                lead_shift: 0.0,
                                run: broken_run,
                                brk: true,
                                attached: false,
                                space: false,
                                source: None,
                            });
                            if let Some(label) = self.missing_image {
                                for c in label.chars().chain((!image.alt.is_empty()).then_some(' '))
                                {
                                    self.push_char(&mut atoms, c, broken_run, broken_st, source);
                                }
                            }
                            let alt = if self.missing_image.is_none() && image.alt.is_empty() {
                                plinth_i18n::t!("preview-markdown-image-alt")
                            } else {
                                &image.alt
                            };
                            for c in alt.chars() {
                                self.push_char(&mut atoms, c, broken_run, broken_st, source);
                            }
                            atoms.push(Atom {
                                kind: AtomKind::Pad,
                                width: pad,
                                trailing_gap: 0.0,
                                lead_shift: 0.0,
                                run: broken_run,
                                brk: false,
                                attached: false,
                                space: false,
                                source: None,
                            });
                        }
                    }
                    continue;
                }
                if c == '\n' {
                    atoms.push(Atom {
                        kind: AtomKind::Newline,
                        width: 0.0,
                        trailing_gap: 0.0,
                        lead_shift: 0.0,
                        run,
                        brk: true,
                        attached: false,
                        space: false,
                        source,
                    });
                    continue;
                }
                self.push_char(&mut atoms, c, run, st, source);
            }
            if code {
                atoms.push(Atom {
                    kind: AtomKind::Pad,
                    width: pad,
                    trailing_gap: 0.0,
                    lead_shift: 0.0,
                    run,
                    brk: false,
                    attached: false,
                    space: false,
                    source: None,
                });
            }
        }
        end_web_link(&mut atoms, &mut runs, inline, 0);
        // 图片后面可以换行，但外链图标应跟随链接。
        for i in 1..atoms.len() {
            if !matches!(atoms[i].kind, AtomKind::ExternalLink)
                && matches!(
                    atoms[i - 1].kind,
                    AtomKind::Image { .. } | AtomKind::Math { .. }
                )
            {
                atoms[i].brk = true;
            }
        }
        let directions = self.apply_unicode_layout(&mut atoms, &runs);
        self.apply_typography(&mut atoms, &runs);
        if self.letter_spacing != 0.0 {
            apply_letter_spacing(&mut atoms, &runs, self.letter_spacing);
        }
        (atoms, runs, directions)
    }

    fn apply_unicode_layout(
        &mut self,
        atoms: &mut [Atom],
        runs: &[RunStyle],
    ) -> Option<Directions> {
        let special = atoms.iter().any(|atom| match atom.kind {
            AtomKind::Char(c) => {
                plinth_render::needs_shaping(c)
                    || plinth_render::needs_bidi(c)
                    || plinth_render::has_complex_line_breaks(c)
                    || matches!(c, '\u{00a0}' | '\u{202f}' | '\u{2060}')
            }
            _ => false,
        });
        if !special {
            return None;
        }

        let text: String = atoms
            .iter()
            .map(|atom| match atom.kind {
                AtomKind::Char(c) => c,
                AtomKind::Newline => '\n',
                _ => '\u{fffc}',
            })
            .collect();
        let directions = Directions::new(&text);
        let mut offset = 0;
        for grapheme in text.graphemes(true) {
            let end = offset + grapheme.chars().count();
            for atom in &mut atoms[offset + 1..end] {
                atom.attached = true;
                atom.brk = false;
            }
            offset = end;
        }
        let characters: Vec<char> = text.chars().collect();
        for (i, allowed) in plinth_render::line_breaks(&text).enumerate().skip(1) {
            let (before, after) = (characters[i - 1], characters[i]);
            if matches!(before, '\u{00a0}' | '\u{202f}' | '\u{2060}')
                || matches!(after, '\u{00a0}' | '\u{202f}' | '\u{2060}')
            {
                atoms[i].brk = false;
                atoms[i].attached = true;
            } else if allowed
                && !atoms[i].attached
                && (plinth_render::has_complex_line_breaks(before)
                    || plinth_render::has_complex_line_breaks(after))
            {
                atoms[i].brk = !no_break_before(after) && !no_break_after(before);
            }
        }
        let mut i = 0;
        while i < atoms.len() {
            if !matches!(atoms[i].kind, AtomKind::Char(_)) {
                i += 1;
                continue;
            }
            let run = atoms[i].run;
            let level = directions.as_ref().map(|d| d.levels[i]);
            let end = i + atoms[i..]
                .iter()
                .enumerate()
                .take_while(|(n, atom)| {
                    matches!(atom.kind, AtomKind::Char(_))
                        && atom.run == run
                        && directions.as_ref().map(|d| d.levels[i + n]) == level
                })
                .count();
            let rtl = level.is_some_and(|level| level.is_rtl());
            if rtl
                || characters[i..end]
                    .iter()
                    .copied()
                    .any(plinth_render::needs_shaping)
            {
                let st = runs[run];
                let text: String = characters[i..end].iter().collect();
                let widths = self
                    .frame
                    .shaped_advances(st.font, st.faux, st.size, &text, rtl);
                for (atom, width) in atoms[i..end].iter_mut().zip(widths) {
                    atom.width = width;
                }
            }
            i = end;
        }
        directions
    }

    /// 排版微调：中西文/数字混排自动视觉留白、连续全角标点挤压、拉丁字偶字距调整。
    ///
    /// 所有调整仅体现在 `Atom::width` 与 `Span::advances` 中，绝不改写 Markdown 原文，
    /// 并由 `Frame::text_faux_advances` 按同一份宽度绘制，确保光标、命中与选区完全精确。
    fn apply_typography(&mut self, atoms: &mut [Atom], runs: &[RunStyle]) {
        // 中西文视觉留白严格窄于当前字体的真实空格宽（上限 0.16 em、约 CSS text-autospace 的 1/7 em），
        // 既提供柔和的视觉呼吸感，又让用户可分辨是否手打了真实空格，并保证在中西文交界键入空格时光标单调右移。
        const CJK_LATIN_MAX_EM: f32 = 0.16;
        const CJK_LATIN_SPACE_RATIO: f32 = 0.60;
        const CJK_MATH_EM: f32 = 0.16;
        for i in 1..atoms.len() {
            let st0 = runs[atoms[i - 1].run];
            let st1 = runs[atoms[i].run];
            if (st0.flags | st1.flags) & Style::CODE != 0 {
                continue;
            }
            match (&atoms[i - 1].kind, &atoms[i].kind) {
                (AtomKind::Char(a), AtomKind::Char(b)) => {
                    let (a, b) = (*a, *b);
                    // 1. 拉丁比例字体字偶 kerning（同样式相邻西文字母/标点对）。
                    if st0.font == st1.font
                        && matches!(
                            st0.font,
                            FontKind::Body | FontKind::Heading | FontKind::BodyEmphasis
                        )
                        && st0.faux == st1.faux
                        && (st0.size - st1.size).abs() < 0.01
                    {
                        let kern = self.frame.kern_faux(st0.font, st0.faux, st0.size, a, b);
                        if kern != 0.0 && atoms[i - 1].width + kern > 0.5 {
                            atoms[i - 1].width += kern;
                        }
                    }
                    // 2. 中日韩文字与拉丁字母/ASCII 数字之间的自动视觉间距（仅显示层）。
                    if (is_cjk_ideograph(a) && is_latin_or_digit(b))
                        || (is_latin_or_digit(a) && is_cjk_ideograph(b))
                    {
                        let sz = st0.size.min(st1.size);
                        let space = self.frame.advance_faux(
                            para_font(st0.font, st1.font),
                            Faux::default(),
                            sz,
                            ' ',
                        );
                        let gap = (sz * CJK_LATIN_MAX_EM)
                            .min(space * CJK_LATIN_SPACE_RATIO)
                            .max(0.0);
                        atoms[i - 1].width += gap;
                        atoms[i - 1].trailing_gap += gap;
                        continue;
                    }
                    // 3. 连续全角标点挤压（仅针对实际宽度接近 1em 的全角字形，避免压扁比例标点）。
                    if atoms[i - 1].width >= st0.size * 0.85 && atoms[i].width >= st1.size * 0.85 {
                        let scale = if is_cjk_close_or_stop(a) && is_cjk_close_or_stop(b) {
                            Some(0.58)
                        } else if is_cjk_close_or_stop(a) && is_cjk_open(b) {
                            Some(0.55)
                        } else if is_cjk_open(a) && is_cjk_open(b) {
                            Some(0.58)
                        } else {
                            None
                        };
                        if let Some(scale) = scale {
                            atoms[i - 1].width *= scale;
                        }
                    }
                }
                (AtomKind::Char(a), AtomKind::Math { .. }) if is_cjk_ideograph(*a) => {
                    let gap = (st0.size.min(st1.size) * CJK_MATH_EM).max(0.0);
                    atoms[i - 1].width += gap;
                    atoms[i - 1].trailing_gap += gap;
                }
                (AtomKind::Math { .. }, AtomKind::Char(b)) if is_cjk_ideograph(*b) => {
                    let gap = (st0.size.min(st1.size) * CJK_MATH_EM).max(0.0);
                    atoms[i - 1].width += gap;
                    atoms[i - 1].trailing_gap += gap;
                }
                _ => {}
            }
        }
    }

    fn push_char(
        &mut self,
        atoms: &mut Vec<Atom>,
        c: char,
        run: usize,
        st: RunStyle,
        source: Option<u32>,
    ) {
        let c = if c == '\t' { ' ' } else { c };
        let prev = atoms.last().and_then(|a| match a.kind {
            AtomKind::Char(p) => Some(p),
            _ => None,
        });
        // 与前面的字符组成 emoji 序列：整个序列的宽度记在第一个字符上，其余为 0，中间不换行。
        if prev.is_some_and(|p| plinth_emoji::may_join(p, c))
            && let Some(start) = sequence_start(atoms, c, run)
        {
            let chars: Vec<char> = atoms[start..]
                .iter()
                .filter_map(|a| match a.kind {
                    AtomKind::Char(p) => Some(p),
                    _ => None,
                })
                .chain([c])
                .collect();
            let widths = self.frame.advances_faux(st.font, st.faux, st.size, &chars);
            for (atom, &width) in atoms[start..].iter_mut().zip(&widths) {
                atom.width = width;
            }
            for atom in &mut atoms[start + 1..] {
                atom.brk = false;
                atom.attached = true;
            }
            atoms.push(Atom {
                kind: AtomKind::Char(c),
                width: 0.0,
                trailing_gap: 0.0,
                lead_shift: 0.0,
                run,
                brk: false,
                attached: true,
                space: false,
                source,
            });
            return;
        }
        let width = self.frame.advance_faux(st.font, st.faux, st.size, c);
        let brk = match prev {
            Some(p) => can_break(p, c),
            None => !atoms.is_empty(),
        };
        atoms.push(Atom {
            kind: AtomKind::Char(c),
            width,
            trailing_gap: 0.0,
            lead_shift: 0.0,
            run,
            brk,
            attached: false,
            space: is_space(c),
            source,
        });
    }

    /// 排一段行内文字：左上角在 `(x, y)`，最宽 `width`。
    ///
    /// 不经过缓存，见 [`Cx::flow`]。
    pub(crate) fn flow_at(
        &mut self,
        inline: &Inline,
        x: f32,
        y: f32,
        width: f32,
        para: Para,
        out: &mut Vec<Item>,
    ) -> Flow {
        let (mut atoms, runs, directions) = self.atoms(inline, para, width);
        let lines = break_lines(&atoms, width);
        // 没有文字的段落（只有记号的列表项）仍记下原文位置，可编辑的预览中光标落在该行。
        // 光标所在的空段落按原文重新生成，没有对照，取段落的起点。
        let anchor = atoms
            .is_empty()
            .then(|| source_of(inline, 0).or_else(|| u32::try_from(inline.source).ok()))
            .flatten();
        let mut top = y;
        let mut first_baseline = None;
        let mut first_marker_baseline = None;
        self.frame.prepare_font(para.font);
        let main = self.frame.metrics(para.font, para.size);
        let mut prev_end = 0;
        let total_atoms = atoms.len();
        for line in lines {
            // 块文字里：`<br>`、硬换行处换行，自动折行处不插入字符。
            if atoms[prev_end..line.start]
                .iter()
                .any(|a| matches!(a.kind, AtomKind::Newline))
            {
                self.text.push('\n');
                self.chars += 1;
            }
            prev_end = line.end;
            // 行尾折行处去掉只因后一原子而附加的混排间距，避免右对齐或末字留白虚长。
            if line.start < line.end && line.end < total_atoms {
                let last = &mut atoms[line.end - 1];
                if last.trailing_gap != 0.0 {
                    last.width = (last.width - last.trailing_gap).max(0.0);
                    last.trailing_gap = 0.0;
                }
            }
            // 行首全角开括号挤压（左移左侧空边，使墨迹与正文左边缘视觉对齐，同时光标仍在左边界内）。
            if line.start < line.end
                && let AtomKind::Char(c) = atoms[line.start].kind
            {
                let st = runs[atoms[line.start].run];
                if st.flags & (Style::CODE | Style::SYNTAX) == 0
                    && is_cjk_open(c)
                    && atoms[line.start].width >= st.size * 0.85
                {
                    let squeeze = atoms[line.start].width * 0.35;
                    atoms[line.start].width -= squeeze;
                    atoms[line.start].lead_shift = squeeze;
                }
            }
            let atoms = &atoms[line.clone()];
            // 行高取正文的行距，图片较高时增加该行的高度；基线以下保留正文的下行高度。
            let (mut ascent, mut descent) = (main.ascent, main.descent);
            let mut image_h: f32 = 0.0;
            let mut math_below: f32 = 0.0;
            let mut line_h = para.size * para.line;
            for atom in atoms {
                match &atom.kind {
                    AtomKind::Image { h, .. } => image_h = image_h.max(*h),
                    // 公式较高时增加该行的高度，上下各保留少量间距。
                    AtomKind::Math { b, .. } => {
                        image_h = image_h.max(b.asc + para.size * 0.15);
                        math_below = math_below.max(b.desc + para.size * 0.15);
                    }
                    AtomKind::Char(_) => {
                        let st = runs[atom.run];
                        if st.size > para.size {
                            let m = self.frame.metrics(st.font, st.size);
                            ascent = ascent.max(m.ascent);
                            descent = descent.max(m.descent);
                            line_h = line_h.max(st.size * para.line);
                        }
                    }
                    _ => {}
                }
            }
            let first_line = first_baseline.is_none();
            let half = ((line_h - ascent - descent) / 2.0).max(0.0);
            let above = (ascent + half).max(image_h);
            let below = (descent + half).max(math_below);
            let baseline = top + above;
            first_baseline.get_or_insert(baseline);
            if first_line && image_h > ascent + half {
                let has_non_space_text = atoms.iter().any(|a| match &a.kind {
                    AtomKind::Char(_) => !a.space,
                    AtomKind::Math { .. } => true,
                    _ => false,
                });
                if !has_non_space_text {
                    first_marker_baseline = Some(top + ascent + half);
                }
            }
            let height = above + below;

            let used: f32 = atoms
                .iter()
                .rev()
                .skip_while(|a| a.space)
                .map(|a| a.width)
                .sum();
            let align = match para.align {
                Align::None => inline.align,
                align => align,
            };
            let paragraph_rtl = directions.as_ref().is_some_and(|d| d.is_rtl(line.start));
            let mut pen = x + match align {
                Align::Center => ((width - used) / 2.0).max(0.0),
                Align::Right => (width - used).max(0.0),
                Align::None if paragraph_rtl => (width - used).max(0.0),
                Align::None | Align::Left => 0.0,
            };
            if let Some(directions) = &directions {
                for mut piece in directions.line_pieces(line.start, atoms, pen) {
                    self.emit_line(
                        &atoms[piece.range],
                        &runs,
                        &mut piece.pen,
                        baseline,
                        (top, height),
                        inline,
                        para.keep_spaces,
                        piece.rtl,
                        out,
                    );
                }
            } else {
                self.emit_line(
                    atoms,
                    &runs,
                    &mut pen,
                    baseline,
                    (top, height),
                    inline,
                    para.keep_spaces,
                    false,
                    out,
                );
            }
            if let Some(source) = anchor {
                out.push(Item::Text {
                    x: pen,
                    baseline,
                    text: "".into(),
                    font: FontKind::Body,
                    faux: Faux::default(),
                    size: para.size,
                    color: para.color,
                    span: Some(Span {
                        preedit: false,
                        start: self.chars,
                        advances: Arc::from([]),
                        lead_shift: 0.0,
                        rtl: false,
                        source: Some(source),
                        jumps: None,
                    }),
                });
            }
            top += height;
        }
        self.end_paragraph();
        Flow {
            height: top - y,
            first_baseline,
            first_marker_baseline,
        }
    }

    /// 绘制一行：同一样式连着的字合成一段文字，行内代码铺底色，删除线、链接范围一起记下。
    #[allow(clippy::too_many_arguments)]
    fn emit_line(
        &mut self,
        atoms: &[Atom],
        runs: &[RunStyle],
        pen: &mut f32,
        baseline: f32,
        (top, height): (f32, f32),
        inline: &Inline,
        keep_spaces: bool,
        rtl: bool,
        out: &mut Vec<Item>,
    ) {
        let mut i = 0;
        while i < atoms.len() {
            let run = atoms[i].run;
            let st = runs[run];
            let group = out.len();
            let start = *pen;
            let at = baseline - st.rise;
            let mut text = Pending::default();
            let mut j = i;
            while j < atoms.len() && atoms[j].run == run {
                let atom = &atoms[j];
                if rtl {
                    *pen -= atom.width;
                }
                match &atom.kind {
                    AtomKind::Char(c) => {
                        if !text.text.is_empty() && text.source.is_some() != atom.source.is_some() {
                            flush_text(out, &mut text, at, st, keep_spaces);
                        }
                        if text.text.is_empty() {
                            text.x = *pen;
                            text.start = self.chars;
                            text.lead_shift = atom.lead_shift;
                            text.source = atom.source;
                            text.rtl = rtl;
                        } else if let (Some(at), Some(source)) = (text.source, atom.source)
                            && source != text.next
                        {
                            let k = text.advances.len() as u32;
                            text.jumps.push((k, source.saturating_sub(at)));
                        }
                        if rtl {
                            text.x = *pen;
                        }
                        text.next = atom.source.map_or(text.next, |s| s + c.len_utf8() as u32);
                        text.text.push(*c);
                        text.advances.push(atom.width);
                        self.text.push(*c);
                        self.chars += 1;
                    }
                    AtomKind::Image { path, h } => {
                        flush_text(out, &mut text, at, st, keep_spaces);
                        out.push(Item::Image {
                            rect: Rect::new(*pen, baseline - h, atom.width, *h),
                            path: path.clone(),
                            at: atom.source.map(|s| (self.chars, s)),
                        });
                    }
                    AtomKind::Math { b, tex } => {
                        flush_text(out, &mut text, at, st, keep_spaces);
                        let x = *pen;
                        out.extend(b.items.iter().map(|item| item.moved(x, baseline, 0)));
                        // 公式中没有可定位的字：点击公式时光标移到公式的原文处。
                        if let Some(source) = atom.source {
                            out.push(Item::Spot {
                                rect: Rect::new(x, baseline - b.asc, atom.width, b.asc + b.desc),
                                at: (self.chars, source),
                            });
                        }
                        self.text.push_str(tex);
                        self.chars += tex.chars().count();
                    }
                    AtomKind::ExternalLink => {
                        let size = st.size * 0.6;
                        let x = *pen + st.size * 0.23;
                        let y = at - size;
                        let right = x + size;
                        let bottom = y + size;
                        let mid = size * 0.47;
                        out.push(Item::path(
                            vec![
                                Stroke::Line(x + mid, y, x, y),
                                Stroke::Line(x, y, x, bottom),
                                Stroke::Line(x, bottom, right, bottom),
                                Stroke::Line(right, bottom, right, y + mid),
                                Stroke::Line(x + mid * 0.8, bottom - mid * 0.8, right, y),
                                Stroke::Line(right - mid, y, right, y),
                                Stroke::Line(right, y, right, y + mid * 0.9),
                            ],
                            (st.size / 16.0).max(1.0),
                            st.color,
                        ));
                    }
                    AtomKind::Pad | AtomKind::Newline => {
                        flush_text(out, &mut text, at, st, keep_spaces);
                    }
                }
                if !rtl {
                    *pen += atom.width;
                }
                j += 1;
            }
            flush_text(out, &mut text, at, st, keep_spaces);
            // 末尾的空格不算进底色、删除线和链接的范围。
            let trailing: f32 = atoms[i..j]
                .iter()
                .rev()
                .take_while(|a| a.space)
                .map(|a| a.width)
                .sum();
            let (start, end) = if rtl {
                (*pen + trailing, start)
            } else {
                (start, *pen - trailing)
            };
            if st.broken && end > start {
                let m = self.frame.metrics(st.font, st.size);
                let pad_y = (st.size * 0.15).round();
                let rect = Rect::new(
                    start,
                    baseline - m.ascent - pad_y,
                    end - start,
                    m.ascent + m.descent + pad_y * 2.0,
                );
                out.insert(
                    group,
                    Item::Fill {
                        rect,
                        color: self.colors.muted.alpha(0.08),
                        radius: 4.0,
                    },
                );
                out.insert(
                    group + 1,
                    Item::path(super::rounded_frame(rect, 4.0), 1.0, self.colors.border),
                );
            }
            if st.flags & Style::CODE != 0 && end > start {
                let m = self.frame.metrics(st.font, st.size);
                let pad = st.size * 0.2;
                let rect = Rect::new(
                    start,
                    baseline - m.ascent - pad,
                    end - start,
                    m.ascent + m.descent + pad * 2.0,
                );
                // 底色画在这一段的文字下面。
                let fill = Item::Fill {
                    rect,
                    color: self.colors.code_inline,
                    radius: self.style.inline_code_radius,
                };
                out.insert(group, fill);
                if let Some(border) = self.colors.elements.inline_code_border {
                    out.insert(
                        group + 1,
                        Item::path(
                            super::rounded_frame(rect, self.style.inline_code_radius),
                            1.0,
                            border,
                        ),
                    );
                }
            }
            if st.flags & Style::MARK != 0 && end > start {
                let m = self.frame.metrics(st.font, st.size);
                let pad = st.size * 0.1;
                let rect = Rect::new(
                    start,
                    baseline - m.ascent - pad,
                    end - start,
                    m.ascent + m.descent + pad * 2.0,
                );
                // 高亮底色（经验值）：深色主题用 30% 不透明的暗黄，浅色主题用浅黄。
                let color = self.colors.elements.mark_bg.unwrap_or_else(|| {
                    if self.dark {
                        Color::hex(0xbb8009).alpha(0.3)
                    } else {
                        Color::hex(0xfff8c5)
                    }
                });
                out.insert(
                    group,
                    Item::Fill {
                        rect,
                        color,
                        radius: 2.0,
                    },
                );
            }
            if st.flags & Style::UNDERLINE != 0 && end > start {
                let thick = (st.size / 16.0).max(1.0);
                out.push(Item::Fill {
                    rect: Rect::new(start, baseline + st.size * 0.12, end - start, thick),
                    color: st.color,
                    radius: 0.0,
                });
            }
            if st.flags & Style::STRIKE != 0 && end > start {
                let thick = (st.size / 16.0).max(1.0);
                out.push(Item::Fill {
                    rect: Rect::new(start, baseline - st.size * 0.3, end - start, thick),
                    color: st.color,
                    radius: 0.0,
                });
            }
            if st.link != 0
                && let Some(url) = inline.links.get(st.link as usize - 1)
            {
                let line = Rect::new(
                    start,
                    baseline + st.size * 0.12,
                    (end - start).max(1.0),
                    (st.size / 16.0).max(1.0),
                );
                if self.style.link_underline == plinth_theme::LinkUnderline::Always {
                    out.push(Item::Fill {
                        rect: line,
                        color: st.color,
                        radius: 0.0,
                    });
                }
                out.push(Item::Link {
                    rect: Rect::new(start, top, (end - start).max(1.0), height),
                    url: url.as_str().into(),
                    underline: (self.style.link_underline == plinth_theme::LinkUnderline::Hover)
                        .then_some((line, st.color)),
                });
            }
            i = j;
        }
    }

    /// 返回一段行内文字的测量结果：最长的不能断开的一段有多宽、整段不换行有多宽（逻辑像素），
    /// 表格按它分列宽。
    pub(crate) fn measure_raw(&mut self, inline: &Inline, para: Para) -> (f32, f32) {
        let (atoms, _, _) = self.atoms(inline, para, f32::INFINITY);
        let (mut longest_word, mut word, mut line, mut longest_line) = (0f32, 0f32, 0f32, 0f32);
        for atom in &atoms {
            if matches!(atom.kind, AtomKind::Newline) {
                longest_line = longest_line.max(line);
                line = 0.0;
                word = 0.0;
                continue;
            }
            if atom.brk {
                word = 0.0;
            }
            if !atom.space {
                let min_width = match atom.kind {
                    // Images scale down to fit available column width during `flow_at`.
                    AtomKind::Image { .. } => atom.width.min(para.size * 4.0),
                    _ => atom.width,
                };
                word += min_width;
            }
            longest_word = longest_word.max(word);
            line += atom.width;
        }
        (longest_word, longest_line.max(line))
    }
}

/// 段落的逻辑方向与每个字符的嵌入层级，按行转换成视觉排版。
struct Directions {
    levels: Vec<Level>,
    paragraphs: Vec<(usize, Level)>,
}

struct LinePiece {
    range: std::ops::Range<usize>,
    rtl: bool,
    pen: f32,
}

impl Directions {
    fn new(text: &str) -> Option<Self> {
        if !text.chars().any(plinth_render::needs_bidi) {
            return None;
        }
        let bidi = BidiInfo::new(text, None);
        let mut paragraphs = bidi
            .paragraphs
            .iter()
            .map(|p| (p.range.start, p.level))
            .peekable();
        let mut bases = Vec::new();
        let mut levels = Vec::new();
        for (i, (byte, _)) in text.char_indices().enumerate() {
            if let Some((start, level)) = paragraphs.peek().copied()
                && start == byte
            {
                bases.push((i, level));
                paragraphs.next();
            }
            levels.push(bidi.levels[byte]);
        }
        Some(Self {
            levels,
            paragraphs: bases,
        })
    }

    fn base(&self, offset: usize) -> Level {
        self.paragraphs
            .iter()
            .rev()
            .find(|(from, _)| *from <= offset)
            .map_or(Level::ltr(), |(_, level)| *level)
    }

    fn is_rtl(&self, offset: usize) -> bool {
        self.base(offset).is_rtl()
    }

    fn line_pieces(&self, start: usize, atoms: &[Atom], x: f32) -> Vec<LinePiece> {
        let mut pieces = Vec::new();
        let mut levels = Vec::new();
        let mut widths = Vec::new();
        let trailing = atoms.iter().rposition(|a| !a.space).map_or(0, |p| p + 1);
        let base = self.base(start);
        let level_at = |i: usize| {
            if i < trailing {
                self.levels[start + i]
            } else {
                base
            }
        };
        let mut i = 0;
        while i < atoms.len() {
            let level = level_at(i);
            let run = atoms[i].run;
            let mut j = i + 1;
            while j < atoms.len() && atoms[j].run == run && level_at(j) == level {
                j += 1;
            }
            pieces.push(LinePiece {
                range: i..j,
                rtl: level.is_rtl(),
                pen: 0.0,
            });
            levels.push(level);
            widths.push(atoms[i..j].iter().map(|a| a.width).sum::<f32>());
            i = j;
        }
        let mut pen = x;
        for index in BidiInfo::reorder_visual(&levels) {
            let width = widths[index];
            pieces[index].pen = if pieces[index].rtl { pen + width } else { pen };
            pen += width;
        }
        pieces
    }
}

/// Adjust adjacent visible graphemes, including across inline formatting runs.
fn apply_letter_spacing(atoms: &mut [Atom], runs: &[RunStyle], spacing: f32) {
    let mut text = String::new();
    for segment in atoms.split_mut(|atom| {
        !matches!(atom.kind, AtomKind::Char(_))
            || runs[atom.run].flags & (Style::CODE | Style::SYNTAX) != 0
    }) {
        if segment.len() < 2 {
            continue;
        }
        text.clear();
        text.extend(segment.iter().filter_map(|atom| match atom.kind {
            AtomKind::Char(c) => Some(c),
            _ => None,
        }));

        let mut end = 0;
        for grapheme in text.graphemes(true) {
            end += grapheme.chars().count();
            if end == segment.len() {
                break;
            }
            let size = runs[segment[end - 1].run]
                .size
                .min(runs[segment[end].run].size);
            let atom = &mut segment[end - 1];
            // Preserve the caret order for graphemes that end in a zero-width scalar.
            let gap = (spacing * size).max(-(atom.width - 0.5).max(0.0));
            atom.width += gap;
            atom.trailing_gap += gap;
        }
    }
}

/// 给结束的网页链接留一个可点击的图标，不把图标当成正文字符。
fn end_web_link(atoms: &mut Vec<Atom>, runs: &mut Vec<RunStyle>, inline: &Inline, next: u16) {
    let Some(st) = atoms.last().map(|atom| runs[atom.run]) else {
        return;
    };
    if st.link == next
        || st.link == 0
        // A linked image already has a click target; don't shift a centered image away from its resize handle.
        || matches!(atoms.last().map(|atom| &atom.kind), Some(AtomKind::Image { .. }))
        || !inline
            .links
            .get(st.link as usize - 1)
            .is_some_and(|url| plinth_markdown::note_links::is_web(url))
    {
        return;
    }
    let run = runs.len();
    runs.push(RunStyle { flags: 0, ..st });
    atoms.push(Atom {
        kind: AtomKind::ExternalLink,
        width: st.size * 0.95,
        trailing_gap: 0.0,
        lead_shift: 0.0,
        run,
        brk: false,
        attached: false,
        space: false,
        source: None,
    });
}

/// 一行里攒着的一段同样式的文字：文字、每个字的宽度、在块文字里的起点、横坐标。
#[derive(Default)]
struct Pending {
    text: String,
    advances: Vec<f32>,
    start: usize,
    x: f32,
    /// 首字左移量（行首全角开括号挤压）。
    lead_shift: f32,
    rtl: bool,
    /// 第一个字符在原文中的位置、原文不连续之处（见 [`Span`]）。
    source: Option<u32>,
    jumps: Vec<(u32, u32)>,
    /// 下一个字符在原文中紧跟其后的位置（字节偏移）。
    next: u32,
}

/// 攒着的一段文字（同一样式、中间没有图片）推成一项；实时编辑块（`keep_spaces` 为真）
/// 保留带原文位置的纯空格段，以便行尾空格和样式之后的空格能正确推动光标与命中。
fn flush_text(
    out: &mut Vec<Item>,
    text: &mut Pending,
    baseline: f32,
    st: RunStyle,
    keep_spaces: bool,
) {
    let pending = std::mem::take(text);
    if pending.text.is_empty()
        || ((!keep_spaces || pending.source.is_none()) && pending.text.trim_end().is_empty())
    {
        return;
    }
    out.push(Item::Text {
        x: pending.x,
        baseline,
        text: pending.text.into(),
        font: st.font,
        faux: st.faux,
        size: st.size,
        color: st.color,
        span: Some(Span {
            preedit: st.flags & Style::PREEDIT != 0,
            start: pending.start,
            advances: pending.advances.into(),
            lead_shift: pending.lead_shift,
            rtl: pending.rtl,
            source: pending.source,
            jumps: (!pending.jumps.is_empty()).then(|| pending.jumps.into()),
        }),
    });
}

/// `inline` 中第 `at` 个字节在原文中的位置（相对顶层块）。
fn source_of(inline: &Inline, at: usize) -> Option<u32> {
    inline.source_of(at).and_then(|s| u32::try_from(s).ok())
}

/// 返回各行的范围：按 `width`（逻辑像素）把 `atoms` 分成行。
fn break_lines(atoms: &[Atom], width: f32) -> Vec<std::ops::Range<usize>> {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut i = 0;
    let mut x = 0.0;
    let mut last_break: Option<usize> = None;
    while i < atoms.len() {
        let atom = &atoms[i];
        if matches!(atom.kind, AtomKind::Newline) {
            lines.push(start..i);
            start = i + 1;
            i = start;
            x = 0.0;
            last_break = None;
            continue;
        }
        if atom.brk && i > start {
            last_break = Some(i);
        }
        // 保留 0.01 逻辑像素的余量：测得的宽度加上边距再减去（表格的列宽）会产生浮点误差，
        // 恰好放得下的最后一个字符不应折到下一行；行末折行处不计入因后一原子附加的 `trailing_gap`。
        if x + (atom.width - atom.trailing_gap) > width + 0.01
            && i > start
            && !atom.space
            && !atom.attached
        {
            // 没有可断处、只能在字与字之间强制断行时，若下一行将以不能出现在行首的标点开头，
            // 断点向前移一个字，使该标点与前一个字一起换行。
            let forced = |mut at: usize| {
                while at > start + 1
                    && (atoms[at].attached
                        || matches!(atoms[at].kind, AtomKind::Char(c) if no_break_before(c)))
                {
                    at -= 1;
                }
                if atoms[at].attached { i } else { at }
            };
            let at = last_break
                .filter(|&b| b > start)
                .unwrap_or_else(|| forced(i));
            lines.push(start..at);
            start = at;
            while start < atoms.len() && atoms[start].space {
                start += 1;
            }
            i = start;
            x = 0.0;
            last_break = None;
            continue;
        }
        x += atom.width;
        i += 1;
    }
    if start < atoms.len() || lines.is_empty() {
        lines.push(start..atoms.len());
    }
    lines
}

fn is_space(c: char) -> bool {
    c == ' ' || c == '\t'
}

/// 中日韩文字和全角标点：每个字前后都可以换行。
fn is_cjk(c: char) -> bool {
    matches!(c as u32,
        0x2E80..=0x9FFF | 0xAC00..=0xD7AF | 0xF900..=0xFAFF | 0xFE30..=0xFE4F | 0xFF00..=0xFFEF
        | 0x20000..=0x2FA1F)
}

/// 中日韩表意文字与假名/谚文（不含全角标点）：与西文/数字相邻时自动加视觉间距。
fn is_cjk_ideograph(c: char) -> bool {
    matches!(
        c as u32,
        0x3041..=0x309F
            | 0x30A0..=0x30FF
            | 0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xAC00..=0xD7A3
            | 0xF900..=0xFAFF
            | 0x20000..=0x2FA1F
    )
}

/// 拉丁字母或 ASCII 数字：与中日韩文字相邻时自动加视觉间距。
fn is_latin_or_digit(c: char) -> bool {
    c.is_ascii_alphanumeric() || (('\u{00C0}'..='\u{024F}').contains(&c) && !matches!(c, '×' | '÷'))
}

/// 全角右括号、顿号与句读标点（墨迹偏左、右半为空白，连续出现时可挤压右侧空白）。
fn is_cjk_close_or_stop(c: char) -> bool {
    matches!(
        c,
        '，' | '。'
            | '、'
            | '；'
            | '：'
            | '？'
            | '！'
            | '）'
            | '】'
            | '》'
            | '」'
            | '』'
            | '〕'
            | '〉'
            | '｝'
            | '］'
            | '”'
            | '’'
    )
}

/// 全角左括号与开引号（墨迹偏右、左半为空白，行首或连续出现时可挤压左侧空白）。
fn is_cjk_open(c: char) -> bool {
    matches!(
        c,
        '（' | '【' | '《' | '「' | '『' | '〔' | '〈' | '｛' | '［' | '“' | '‘'
    )
}

/// 是否可以在字 `p` 与紧随其后的 `c` 之间换行。
///
/// 空格之后、中日韩文字前后可以换行；`c` 不能出现在行首时不换行；`p` 不能出现在行尾时，除非
/// `p` 是空格，否则不换行。
fn can_break(p: char, c: char) -> bool {
    let is_hangul = |c: char| matches!(c as u32, 0x1100..=0x11FF | 0x3130..=0x318F | 0xA960..=0xA97F | 0xAC00..=0xD7FF);
    (is_space(p) || is_cjk(p) || is_cjk(c))
        && !(is_hangul(p) && is_hangul(c))
        && !no_break_before(c)
        && !matches!(p, '\u{00a0}' | '\u{202f}' | '\u{2060}')
        && !matches!(c, '\u{00a0}' | '\u{202f}' | '\u{2060}')
        && (is_space(p) || !no_break_after(p))
}

/// 标点 `c` 是否不能出现在行首。
///
/// 包括中点 `·`、`・`：用空格隔开的中点作为分隔符时，留在前一个词所在行的末尾。
fn no_break_before(c: char) -> bool {
    "，。．、；：？！）〕］｝」』】》〉〗〙〟…‥—”’»›,.;:?!)]}%·・ぁぃぅぇぉっゃゅょゎァィゥェォッャュョヮヵヶー".contains(c)
}

/// 标点 `c` 是否不能出现在行尾。
fn no_break_after(c: char) -> bool {
    "（〔［｛「『【《〈〖〘〝“‘«‹([{".contains(c)
}

fn para_font(left: FontKind, right: FontKind) -> FontKind {
    if left == right { left } else { FontKind::Body }
}

#[cfg(test)]
mod tests;
