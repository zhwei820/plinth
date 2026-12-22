//! 改写图片大小的测试。

use super::*;

fn apply(text: &str, width: Option<Width>) -> String {
    let (range, new) = resize(text, width, true).expect("应当改写");
    format!("{}{new}{}", &text[..range.start], &text[range.end..])
}

#[test]
fn markdown_images_become_html_with_a_width() {
    let text = "![截图](shot.png) 后文";
    assert_eq!(
        apply(text, Some(Width::Px(320))),
        "<img src=\"shot.png\" alt=\"截图\" width=\"320\"> 后文"
    );
    // 标题、需要转义的字符和替代文字末尾的 `|300` 都正确处理。
    let text = "![a \"b\" |300](<my shot.png> \"标题\")";
    assert_eq!(
        apply(text, Some(Width::Percent(50))),
        "<img src=\"my shot.png\" alt=\"a &quot;b&quot;\" title=\"标题\" width=\"50%\">"
    );
    // 去掉大小：没有写明大小时不修改，`|300` 被去掉。
    assert_eq!(resize("![a](b.png)", None, true), None);
    assert_eq!(apply("![a |300x200](b.png)", None), "![a](b.png)");
    // 高为 0 的不算写明的大小。
    assert_eq!(resize("![a |300x0](b.png)", None, true), None);
    // 无法识别的写法不修改。
    assert_eq!(resize("![a][ref]", Some(Width::Px(10)), true), None);
}

#[test]
fn html_images_keep_their_other_attributes() {
    let text = "<img src=\"a.png\" alt=\"A\" width=\"100\" height=50 class=x>";
    assert_eq!(
        apply(text, Some(Width::Px(240))),
        "<img src=\"a.png\" alt=\"A\" class=x width=\"240\">"
    );
    let text = "<img src='a.png' style=\"zoom: 50%; border: 0\"/>";
    assert_eq!(
        apply(text, Some(Width::Px(80))),
        "<img src='a.png' style=\"border: 0\" width=\"80\"/>"
    );
    // HTML 块中的图片从自身的 `<img` 起改写，去掉大小后仍为 HTML。
    let text = "<img src=\"b.png\" width=\"9\">\n</p>";
    assert_eq!(
        apply(text, Some(Width::Percent(25))),
        "<img src=\"b.png\" width=\"25%\">\n</p>"
    );
    let (range, new) = resize(text, None, false).unwrap();
    assert_eq!((range, new.as_str()), (0..27, "<img src=\"b.png\">"));
    // 图片不在开头时不改写。
    assert_eq!(resize("<p><img src=\"a.png\"></p>", None, true), None);
}

#[test]
fn removing_the_size_turns_plain_html_back_into_markdown() {
    let text = "<img src=\"my shot.png\" alt=\"a [b]\" width=\"320\">";
    assert_eq!(apply(text, None), "![a \\[b\\]](<my%20shot.png>)");
    let text = "<img src=\"a.png\" alt=\"&amp;\" title=\"t\" width=\"1\">";
    assert_eq!(apply(text, None), "![&](a.png \"t\")");
    let text = "<img src=\"a.png\" title='a\\ \"b\"' width=\"1\">";
    assert_eq!(apply(text, None), "![](a.png \"a\\\\ \\\"b\\\"\")");
    // 带其他属性时保留 HTML，只去掉大小。
    let text = "<img src=\"a.png\" class=x width=\"1\">";
    assert_eq!(apply(text, None), "<img src=\"a.png\" class=x>");
    // 写入宽度后再去掉，恢复原文。
    let text = "![图](a.png)";
    let sized = apply(text, Some(Width::Px(200)));
    assert_eq!(apply(&sized, None), text);
}

#[test]
fn image_span_and_replace_src_preserve_metadata() {
    assert_eq!(image_span("![图](a.png) 后文"), Some(0..13));
    assert_eq!(
        image_span("<img src=\"a.png\" width=\"120\" />\n"),
        Some(0..31)
    );
    assert_eq!(image_span("普通文字 ![图](a.png)"), None);

    // Markdown 图片保留替代文字（含 |300 尺寸）与标题，含空格路径自动尖括号包裹。
    let md = "![架构图 |300](old/diagram.png \"v1\") 后文";
    let (range, replaced) = replace_src(md, "assets/new diagram.png").unwrap();
    let out = format!("{}{replaced}{}", &md[..range.start], &md[range.end..]);
    assert_eq!(
        out,
        "![架构图 |300](<assets/new%20diagram.png> \"v1\") 后文"
    );

    // HTML 图片仅改写 src，完整保留 alt / width / style 与闭合风格。
    let html = "<img class=\"shot\" src='a.png' alt=\"副图\" width=\"200\" />";
    let (range, replaced) = replace_src(html, "img/third.png").unwrap();
    assert_eq!(
        (&html[range], replaced.as_str()),
        (
            html,
            "<img class=\"shot\" src=\"img/third.png\" alt=\"副图\" width=\"200\"/>"
        )
    );
}

#[test]
fn delete_range_handles_inline_standalone_and_html_blocks() {
    let apply_del = |full: &str, needle: &str| {
        let start = full.find(needle).unwrap();
        let range = delete_range(full, start, full.len()).unwrap();
        format!("{}{}", &full[..range.start], &full[range.end..])
    };

    // 行内图片只删除自身并折叠多余空格。
    assert_eq!(apply_del("前文 ![图](a.png) 后文\n", "!["), "前文 后文\n");

    // 独立段落图片连同空行移除，不留三连空行。
    assert_eq!(
        apply_del("前文\n\n![主图](first.png)\n\n后文\n", "!["),
        "前文\n\n后文\n"
    );

    // 文首与文末独立图片。
    assert_eq!(apply_del("![主图](first.png)\n\n正文\n", "!["), "正文\n");
    assert_eq!(apply_del("前文\n\n![主图](first.png)", "!["), "前文\n");

    // 单个 <p> 包裹的独立 HTML 图片整块移除；多图容器仅移除目标 <img>。
    assert_eq!(
        apply_del(
            "前文\n\n<p align=\"center\">\n  <img src=\"a.png\" width=\"120\">\n</p>\n\n后文\n",
            "<img"
        ),
        "前文\n\n后文\n"
    );
    assert_eq!(
        apply_del(
            "<p align=\"center\">\n  <img src=\"a.png\">\n  <img src=\"b.png\">\n</p>\n",
            "<img src=\"a.png\""
        ),
        "<p align=\"center\">\n  <img src=\"b.png\">\n</p>\n"
    );
}

#[test]
fn remote_images_skip_code_local_and_reference_images() {
    let text = "![a](https://e.com/a.png \"t\") [![b](<http://e.com/b.png>)](https://e.com)\n\n\
        `![c](https://e.com/c.png)` ![d](d.png) ![e][ref]\n\n\
        ```\n![f](https://e.com/f.png)\n```\n\n\
        <p>\n<img width=\"9\" src=\"https://e.com/g.png?x=1&amp;y=2\">\n</p>\n\n\
        行内 <img src='https://e.com/h.png'/> 图\n\n[ref]: https://e.com/e.png\n";
    let found = remote_images(text);
    let urls: Vec<_> = found.iter().map(|(_, url)| url.as_str()).collect();
    assert_eq!(
        urls,
        [
            "https://e.com/a.png",
            "http://e.com/b.png",
            "https://e.com/g.png?x=1&y=2",
            "https://e.com/h.png",
        ]
    );
    for (range, _) in found {
        assert!(replace_src(&text[range], "x.png").is_some());
    }
}
