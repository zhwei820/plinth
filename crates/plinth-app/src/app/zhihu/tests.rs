use serde_json::json;

use super::api::{self, Item, Kind, Page, Target};
use super::page;

fn answer() -> Item {
    Item::from_json(&json!({
        "type": "answer",
        "id": 456,
        "question": {"id": "123", "title": "Rust 好学吗？"},
        "author": {"name": "张三", "headline": "<b>写代码</b>"},
        "content": "<p>第一段 <a href=\"https://link.zhihu.com/?target=https%3A//example.com/a%3Fb%3D1\">链接</a></p>\
            <figure><noscript><img src=\"https://pic1.zhimg.com/v2-a_b.jpg\"/></noscript>\
            <img src=\"data:image/svg+xml;utf8,&lt;svg&gt;\" data-caption=\"图注\" data-original=\"https://pic1.zhimg.com/v2-a_r.jpg\"/></figure>",
        "voteup_count": 1200,
        "comment_count": "34",
        "created_time": 1_700_000_000
    }))
    .unwrap()
}

#[test]
fn targets_come_from_links_or_search_words() {
    assert_eq!(Target::from_input("  "), Target::Recommend);
    assert_eq!(
        Target::from_input("https://www.zhihu.com/question/123/answer/456?utm=x"),
        Target::Answer("456".into())
    );
    assert_eq!(
        Target::from_input("https://www.zhihu.com/question/123"),
        Target::Question("123".into())
    );
    assert_eq!(
        Target::from_input("https://zhuanlan.zhihu.com/p/789"),
        Target::Article("789".into())
    );
    assert_eq!(
        Target::from_input("rust 学习"),
        Target::Search("rust 学习".into())
    );
    assert_eq!(
        Target::from_input("https://www.zhihu.com/column/c_1897462341605511519"),
        Target::Column("c_1897462341605511519".into())
    );
    assert_eq!(
        Target::from_url("https://zhuanlan.zhihu.com/c_42?from=x"),
        Some(Target::Column("c_42".into()))
    );
    assert_eq!(Target::from_url("https://zhuanlan.zhihu.com/write"), None);
    assert_eq!(
        Target::from_url("https://www.zhihu.com/column/a%2F..%2Fb"),
        None
    );
    assert_eq!(Target::from_url("https://www.zhihu.com/people/abc"), None);
    assert_eq!(Target::from_url("https://evil.com/question/123"), None);
}

#[test]
fn items_parse_answers_with_string_or_number_fields() {
    let item = answer();
    assert_eq!(item.kind, Kind::Answer);
    assert_eq!(item.id, "456");
    assert_eq!(item.title, "Rust 好学吗？");
    assert_eq!(item.comments, 34);
    assert_eq!(item.author.as_ref().unwrap().headline, "写代码");
    assert_eq!(item.url(), "https://www.zhihu.com/question/123/answer/456");
}

#[test]
fn question_header_is_read_from_initial_data() {
    let html = r#"<html><script id="js-initialData" type="text/json">{"initialState":{"entities":{"questions":{"123":{"title":"标题","detail":"<p>描述</p>","answerCount":5,"followerCount":9}}}}}</script></html>"#;
    let question = api::question_from_html(html, "123").unwrap();
    assert_eq!(question.title, "标题");
    assert_eq!((question.answers, question.followers), (5, 9));
    assert!(api::question_from_html(html, "999").is_none());
}

#[test]
fn login_errors_point_at_the_cookie_file() {
    let error = api::check(401, &json!({"error": {"code": 101}})).unwrap_err();
    assert!(error.contains(".config/zhihu/cookie"), "{error}");
    let error = api::check(
        403,
        &json!({"error": {"code": 40362, "message": "限制访问"}}),
    );
    assert_eq!(error.unwrap_err(), "限制访问");
    assert!(api::check(200, &json!({"data": []})).is_ok());
}

#[test]
fn answer_content_uses_original_images_and_real_links() {
    let text = page::html_to_markdown(answer().content.as_deref().unwrap());
    assert!(text.contains("https://pic1.zhimg.com/v2-a_r.jpg"), "{text}");
    assert!(!text.contains("v2-a_b.jpg"), "{text}");
    assert!(!text.contains("data:image"), "{text}");
    assert!(!text.contains("link.zhihu.com"), "{text}");
    assert!(text.contains("https://example.com/a?b=1"), "{text}");
}

#[test]
fn pages_offer_save_and_next_links() {
    let item = answer();
    let single = page::render(&Page::Single(item.clone()), &Default::default());
    assert!(single.contains("plinth-zhihu:save/answer/456"), "{single}");
    assert!(
        single.contains("https://www.zhihu.com/question/123)"),
        "{single}"
    );

    let question = Page::Question {
        question: api::question_from_html(
            r#"<script id="js-initialData" type="text/json">{"initialState":{"entities":{"questions":{"123":{"title":"Q [1]"}}}}}</script>"#,
            "123",
        )
        .unwrap(),
        answers: vec![item.clone()],
        next: Some("https://www.zhihu.com/api/v4/questions/123/feeds?cursor=x".into()),
    };
    let text = page::render(&question, &Default::default());
    assert!(text.starts_with("# Q &#91;1&#93;\n"), "{text}");
    assert!(text.contains("plinth-zhihu:next"), "{text}");
    assert_eq!(question.find(Kind::Answer, "456"), Some(&item));
    assert_eq!(question.find(Kind::Article, "456"), None);
}

#[test]
fn dates_are_civil_utc_days() {
    assert_eq!(page::date(0), "1970-01-01");
    assert_eq!(page::date(1_700_000_000), "2023-11-14");
    assert_eq!(page::date(951_782_400), "2000-02-29");
}

#[test]
fn saved_notes_keep_source_and_localize_images() {
    let dir = std::env::temp_dir().join(format!("plinth-zhihu-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let folder = dir.join("知乎");
    let png = b"\x89PNG\r\n\x1a\nrest".to_vec();
    let download = |url: &str| {
        assert_eq!(url, "https://pic1.zhimg.com/v2-a_r.jpg");
        Ok(png.clone())
    };
    let path = super::write_note(&folder, &answer(), "2026-12-14", &download).unwrap();
    assert_eq!(path, folder.join("Rust 好学吗？ - 张三.md"));
    let text = plinth_backend::fs::read_to_string(&path).unwrap();
    assert!(
        text.starts_with("---\ntitle: \"Rust 好学吗？\"\n"),
        "{text}"
    );
    assert!(
        text.contains("source: https://www.zhihu.com/question/123/answer/456\n"),
        "{text}"
    );
    assert!(text.contains("saved: 2026-12-14\n"), "{text}");
    assert!(text.contains("(assets/answer-456/1.png)"), "{text}");
    assert!(!text.contains("zhimg.com"), "{text}");
    let image = folder.join("assets/answer-456/1.png");
    assert_eq!(plinth_backend::fs::read(image).unwrap(), png);

    // 下载失败的图片保留网址。
    let offline = |_: &str| Err("offline".to_owned());
    let path = super::write_note(&folder, &answer(), "2026-12-14", &offline).unwrap();
    let text = plinth_backend::fs::read_to_string(&path).unwrap();
    assert!(text.contains("https://pic1.zhimg.com/v2-a_r.jpg"), "{text}");

    // 拿回的不是图片（被拦下时的 HTML 页面）也保留网址。
    let blocked = |_: &str| Ok(b"<!DOCTYPE html><html></html>".to_vec());
    let path = super::write_note(&folder, &answer(), "2026-12-14", &blocked).unwrap();
    let text = plinth_backend::fs::read_to_string(&path).unwrap();
    assert!(text.contains("https://pic1.zhimg.com/v2-a_r.jpg"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn file_names_drop_path_characters() {
    let mut item = answer();
    item.title = "a/b:c?".into();
    assert_eq!(page::file_stem(&item), "a b c - 张三");
}

#[test]
fn failed_searches_link_to_the_browser() {
    let text = page::failure(&Target::Search("a b".into()), "HTTP 400");
    assert!(text.contains("plinth-zhihu:reload"), "{text}");
    assert!(
        text.contains("https://www.zhihu.com/search?type=content&q=a%20b"),
        "{text}"
    );
    let text = page::failure(&Target::Recommend, "x");
    assert!(!text.contains("zhihu.com/search"), "{text}");
}

#[test]
fn recommendations_list_answers_and_articles_and_page_on() {
    let data = json!({
        "data": [
            {"type": "feed", "target": {
                "type": "answer", "id": 1, "excerpt": "摘要",
                "question": {"id": 9, "title": "问题一"},
                "author": {"name": "张三"}, "voteup_count": 12,
                "content": "<p>第一段</p>\n<pre><code>a\n  b</code></pre><p>末段</p>"
            }},
            {"type": "feed_advert", "target": {}},
            {"type": "feed", "target": {"type": "article", "id": 2, "title": "文章二"}}
        ],
        "paging": {"is_end": false, "next": "https://www.zhihu.com/api/v3/feed/topstory/recommend?page_number=2"}
    });
    let page = api::recommend_page(&data);
    let Page::Recommend { items, .. } = &page else {
        panic!("{page:?}");
    };
    assert_eq!(items.len(), 2);
    assert_eq!(
        page.next(),
        Some("https://www.zhihu.com/api/v3/feed/topstory/recommend?page_number=2")
    );
    let text = page::render(&page, &Default::default());
    assert!(
        text.contains("### [问题一](https://www.zhihu.com/question/9)\n"),
        "{text}"
    );
    assert!(
        text.contains("[文章二](https://zhuanlan.zhihu.com/p/2)"),
        "{text}"
    );
    assert!(text.contains("plinth-zhihu:next"), "{text}");
}

#[test]
fn list_items_expand_in_place() {
    let data = json!({"data": [{"type": "feed", "target": {
        "type": "answer", "id": 1, "excerpt": "摘要",
        "question": {"id": 9, "title": "问题一"},
        "content": "<p>第一段</p><p>第二段</p>"
    }}]});
    let page = api::recommend_page(&data);
    let folded = page::render(&page, &Default::default());
    assert!(
        folded.contains("\n[摘要](plinth-plain:plinth-zhihu:expand/answer/1)\n\n<small>[展开全文 ▾](plinth-zhihu:expand/answer/1) · "),
        "{folded}"
    );
    assert!(!folded.contains("第二段"), "{folded}");

    let mut view = page::View::default();
    view.expanded.insert(page::key(Kind::Answer, "1"));
    let text = page::render(&page, &view);
    assert!(text.contains("\n第一段\n\n第二段\n"), "{text}");
    assert!(
        text.contains("\n<small>[收起 ▴](plinth-zhihu:fold/answer/1) · "),
        "{text}"
    );
    assert!(text.contains("plinth-zhihu:save/answer/1"), "{text}");
    assert!(page.find(Kind::Answer, "1").is_some());
}

#[test]
fn answers_offer_votes_and_comments() {
    let data = json!({"data": [{"type": "feed", "target": {
        "type": "answer", "id": 1, "excerpt": "摘要", "voteup_count": 7, "comment_count": 3,
        "question": {"id": 9, "title": "问题一"},
        "relationship": {"voting": 1}
    }}]});
    let mut page = api::recommend_page(&data);
    let text = page::render(&page, &Default::default());
    // 已赞同：再点是取消（0）；反对是 -1。
    assert!(
        text.contains("[▲ 已赞同 7](plinth-zhihu:vote/answer/1/0)"),
        "{text}"
    );
    assert!(
        text.contains("[▼ 反对](plinth-zhihu:vote/answer/1/-1)"),
        "{text}"
    );
    assert!(
        text.contains("[3 条评论](plinth-zhihu:comments/answer/1)"),
        "{text}"
    );

    page.find_mut(Kind::Answer, "1").unwrap().voting = 0;
    let comments = api::comments_page(&json!({
        "data": [{
            "id": "11", "content": "第一条<br>第二行", "like_count": 5, "created_time": 1_700_000_000,
            "author": {"name": "甲"}, "child_comment_count": 4,
            "child_comments": [{"id": "12", "content": "回复[捂脸]<a href=\"https://pica.zhimg.com/v2-a_qhd.jpg?source=x&amp;y=1\" class=\"comment_img\" data-width=\"884\">查看图片</a>", "author": {"name": "乙"},
                "reply_to_author": {"name": "甲"}},
                {"id": "13", "content": "像这样？<a href=\"https://pic1.zhimg.com/v2-b.gif\" class=\"comment_gif\" data-width=\"200\">查看动图</a>", "author": {"name": "丙"},
                "like_count": 58, "liked": true}]
        }],
        "counts": {"total_counts": 3},
        "paging": {"is_end": false, "next": "https://www.zhihu.com/api/v4/comment_v5/answers/1/root_comment?offset=x"}
    }));
    let mut view = page::View::default();
    view.comments.insert(
        page::key(Kind::Answer, "1"),
        page::CommentsView {
            comments,
            ..Default::default()
        },
    );
    let text = page::render(&page, &view);
    assert!(
        text.contains("[▲ 赞同 7](plinth-zhihu:vote/answer/1/1)"),
        "{text}"
    );
    assert!(
        text.contains("[收起评论](plinth-zhihu:comments/answer/1)"),
        "{text}"
    );
    assert!(
        text.contains("[写评论](plinth-zhihu:comment/answer/1)"),
        "{text}"
    );
    assert!(text.contains("\n- **甲** · [5 赞](plinth-zhihu:like/answer/1/11/1) · 2023-11-14 · [回复](plinth-zhihu:comment/answer/1/11)\n  第一条\n  第二行\n"), "{text}");
    assert!(text.contains("\n  - **乙** 回复 **甲** · [赞](plinth-zhihu:like/answer/1/12/1) · [回复](plinth-zhihu:comment/answer/1/12)\n    回复&#91;捂脸&#93;\n    <img src=\"https://pica.zhimg.com/v2-a_qhd.jpg?source=x&y=1\" width=\"240\">\n"), "{text}");
    assert!(!text.contains("查看图片"), "{text}");
    assert!(text.contains("\n  - **丙** · [已赞 58](plinth-zhihu:like/answer/1/13/0) · [回复](plinth-zhihu:comment/answer/1/13)\n    像这样？\n    <img src=\"https://pic1.zhimg.com/v2-b.gif\" width=\"240\">\n"), "{text}");
    assert!(!text.contains("查看动图"), "{text}");
    assert!(
        text.contains("\n  - [共 4 条回复](plinth-zhihu:replies/answer/1/11)\n"),
        "{text}"
    );
    assert!(
        text.contains("[更多评论](plinth-zhihu:more-comments/answer/1)"),
        "{text}"
    );

    // 取回过楼中楼：有下一页时是「更多回复」，取完了就不再显示。
    let open = view.comments.get_mut("answer/1").unwrap();
    open.replies.insert(
        "11".into(),
        page::RepliesView {
            fetched: true,
            next: Some(
                "https://www.zhihu.com/api/v4/comment_v5/comment/11/child_comment?offset=y".into(),
            ),
            ..Default::default()
        },
    );
    let text = page::render(&page, &view);
    assert!(
        text.contains("\n  - [更多回复](plinth-zhihu:replies/answer/1/11)\n"),
        "{text}"
    );
    assert!(!text.contains("共 4 条回复"), "{text}");
    view.comments
        .get_mut("answer/1")
        .unwrap()
        .replies
        .get_mut("11")
        .unwrap()
        .next = None;
    let text = page::render(&page, &view);
    assert!(!text.contains("replies/answer/1/11"), "{text}");
    assert_eq!(page::parse_key("answer/1"), Some((Kind::Answer, "1")));
    assert_eq!(page::parse_key("answer/1/2"), None);
}

#[test]
fn formula_images_become_math() {
    let text = page::html_to_markdown(
        "<p>数 <img src=\"https://www.zhihu.com/equation?tex=2%5En\" alt=\"\\(2^n\\)\" eeimg=\"1\"/> 变大，\
         <img src=\"https://www.zhihu.com/equation?tex=x\" alt=\"a_1 &lt; b\" eeimg=\"1\"/></p>\
         <p><img src=\"https://www.zhihu.com/equation?tex=%5Csum_p+x%5C%5C\" eeimg=\"1\"/></p>",
    );
    assert!(text.contains("数 $2^n$ 变大，$a_1 < b$"), "{text}");
    assert!(text.contains("$$\\sum_p x$$"), "{text}");
    assert!(!text.contains("equation?tex"), "{text}");
}

#[test]
fn closed_recommend_comes_back_on_blank_open() {
    let mut app = crate::app::snapshot::blank_app(false);
    let open = |app: &mut crate::app::App, target: Target, page: Page, view: page::View| {
        let text = page::render(&page, &view);
        let index = app.editor.open_reading(
            &page::title(&page),
            plinth_editor::Reading::Ready(text.into()),
        );
        let id = app.editor.documents[index].id;
        app.zhihu.tabs.insert(
            id,
            super::Tab {
                target,
                page: Some(page),
                at: None,
                view,
                prefetch: None,
            },
        );
        id
    };
    let mut view = page::View::default();
    view.expanded.insert("answer/101".into());
    let recommend = open(&mut app, Target::Recommend, sample_list(), view);
    app.preview.markdown.preset_scroll(recommend, 120.0);
    let answer = open(
        &mut app,
        Target::Answer("456".into()),
        Page::Single(answer()),
        page::View::default(),
    );

    // 先关推荐、再关回答：回答不顶替推荐。
    app.remove_tabs(&[recommend]);
    app.remove_tabs(&[answer]);
    assert!(app.editor.documents.is_empty());

    // 留空回车：恢复关掉的推荐页，不重新取回；从空标签页打开时替换它，不另开。
    app.new_tab();
    app.submit_zhihu("");
    assert_eq!(app.editor.documents.len(), 1);
    let doc = app.editor.active().unwrap();
    assert_eq!(doc.title.as_deref(), Some("知乎推荐"));
    let tab = &app.zhihu.tabs[&doc.id];
    assert_eq!(tab.target, Target::Recommend);
    assert!(tab.view.expanded.contains("answer/101"));
    assert_eq!(app.preview.markdown.scroll_of(doc.id), Some(120.0));
    assert!(app.zhihu.closed.is_none());
}

#[test]
fn prefetched_next_page_shows_without_waiting() {
    let mut app = crate::app::snapshot::blank_app(false);
    let first = Page::Recommend {
        items: vec![answer()],
        next: Some("https://www.zhihu.com/api/v3/feed/topstory/recommend?page=2".into()),
    };
    let mut second_item = answer();
    second_item.id = "789".into();
    let second = Page::Recommend {
        items: vec![second_item],
        next: None,
    };
    let index = app
        .editor
        .open_reading("推荐", plinth_editor::Reading::Loading);
    let id = app.editor.documents[index].id;
    app.zhihu.tabs.insert(
        id,
        super::Tab {
            target: Target::Recommend,
            page: Some(first),
            at: None,
            view: page::View::default(),
            prefetch: Some(super::Prefetch {
                at: "https://www.zhihu.com/api/v3/feed/topstory/recommend?page=2".into(),
                page: Some(Ok(second)),
                wanted: false,
            }),
        },
    );
    app.activate_tab(index);
    app.preview.markdown.preset_scroll(id, 500.0);

    app.zhihu_op(id, "next");
    // 翻页后回到页首。
    assert_eq!(app.preview.markdown.scroll_of(id), Some(0.0));
    let tab = &app.zhihu.tabs[&id];
    assert!(matches!(&tab.page, Some(Page::Recommend { items, .. }) if items[0].id == "789"));
    assert_eq!(
        tab.at.as_deref(),
        Some("https://www.zhihu.com/api/v3/feed/topstory/recommend?page=2")
    );
    // 第二页没有下一页：不再提前取。
    assert!(tab.prefetch.is_none());
}

fn sample_list() -> Page {
    let mut items = Vec::new();
    for (i, (title, name, headline)) in [
        (
            "如何评价 OpenAI 提出「算术张量几何」？",
            "谢凝",
            "数学博士 · 算术几何",
        ),
        (
            "为什么大城市的年轻人越来越喜欢独居？",
            "桔大",
            "社会学研究者",
        ),
        ("Rust 好学吗？", "张三", "写代码的"),
    ]
    .into_iter()
    .enumerate()
    {
        let mut item = answer();
        item.id = format!("{}", 100 + i);
        item.title = title.into();
        item.author = Some(api::Author {
            name: name.into(),
            headline: headline.into(),
        });
        item.excerpt = "在我看来，这次真正值得关注的突破，在于算术张量几何中的阿代尔比较定理。张量渐近谱、欧氏凸几何、阿代尔理论和算术高度，都是已有的数学知识。".into();
        items.push(item);
    }
    Page::Recommend {
        items,
        next: Some("https://x".into()),
    }
}

#[test]
fn zhihu_pages_look() {
    for (name, page) in [
        ("zhihu-recommend", sample_list()),
        ("zhihu-answer", Page::Single(answer())),
    ] {
        let mut app = crate::app::snapshot::blank_app(true);
        let text = page::render(&page, &page::View::default());
        let index = app.editor.open_reading(
            &page::title(&page),
            plinth_editor::Reading::Ready(text.into()),
        );
        app.activate_tab(index);
        crate::app::snapshot::shoot(&mut app, name);
    }
}

#[test]
fn tabs_survive_a_restart() {
    let dir = std::env::temp_dir().join(format!("plinth-zhihu-cache-{}", std::process::id()));
    let path = dir.join("session.json");
    let mut app = crate::app::snapshot::blank_app(false);
    let page = sample_list();
    let mut view = page::View::default();
    view.expanded.insert("answer/101".into());
    let text = page::render(&page, &view);
    let index = app
        .editor
        .open_reading("知乎推荐", plinth_editor::Reading::Ready(text.into()));
    let id = app.editor.documents[index].id;
    app.zhihu.tabs.insert(
        id,
        super::Tab {
            target: Target::Recommend,
            page: Some(page.clone()),
            at: Some("https://x/2".into()),
            view,
            prefetch: None,
        },
    );
    app.preview.markdown.preset_scroll(id, 300.0);
    app.write_zhihu_cache(&path);

    let mut next = crate::app::snapshot::blank_app(false);
    next.read_zhihu_cache(&path);
    let doc = next.editor.documents.last().unwrap();
    assert_eq!(doc.title.as_deref(), Some("知乎推荐"));
    let tab = &next.zhihu.tabs[&doc.id];
    assert_eq!(tab.page.as_ref(), Some(&page));
    assert_eq!(tab.at.as_deref(), Some("https://x/2"));
    assert!(tab.view.expanded.contains("answer/101"));
    assert_eq!(next.preview.markdown.scroll_of(doc.id), Some(300.0));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn recommend_pages_gather_twenty_items() {
    // 每批 6 条，第二批与第一批有一条重复；凑够 20 条就停，下一页是最后一批给的地址。
    let batch = |n: usize| {
        let data: Vec<_> = (0..6)
            .map(|i| {
                let id = if n == 1 && i == 0 { 5 } else { n * 6 + i };
                json!({"target": {"type": "answer", "id": id, "question": {"id": 1, "title": "Q"}}})
            })
            .collect();
        json!({"data": data, "paging": {"is_end": false, "next": format!("https://x/{}", n + 1)}})
    };
    let mut asked = Vec::new();
    let page = api::gather_recommend(
        "https://x/0",
        |_| false,
        |url| {
            asked.push(url.to_owned());
            let n: usize = url.rsplit('/').next().unwrap().parse().unwrap();
            Ok(batch(n))
        },
    )
    .unwrap();
    let Page::Recommend { items, next } = &page else {
        panic!("{page:?}");
    };
    assert_eq!(asked.len(), 4);
    assert_eq!(items.len(), 23);
    assert_eq!(next.as_deref(), Some("https://x/4"));

    // 后面某批失败：用已取到的，下一页从失败的那批重来。
    let page = api::gather_recommend(
        "https://x/0",
        |_| false,
        |url| {
            if url.ends_with("/2") {
                Err("boom".into())
            } else {
                let n: usize = url.rsplit('/').next().unwrap().parse().unwrap();
                Ok(batch(n))
            }
        },
    )
    .unwrap();
    assert_eq!(page.next(), Some("https://x/2"));
    // 第一批就失败：报错。
    assert!(api::gather_recommend("https://x/0", |_| false, |_| Err("boom".into())).is_err());
}

#[test]
fn recommend_pages_skip_items_already_shown() {
    // 每批 6 条，前 12 条都看过：跳过它们继续取，凑够 20 条新的。
    let batch = |n: usize| {
        let data: Vec<_> = (0..6)
            .map(|i| json!({"target": {"type": "answer", "id": n * 6 + i, "question": {"id": 1, "title": "Q"}}}))
            .collect();
        json!({"data": data, "paging": {"is_end": false, "next": format!("https://x/{}", n + 1)}})
    };
    let page = api::gather_recommend(
        "https://x/0",
        |item| item.id.parse::<usize>().unwrap() < 12,
        |url| Ok(batch(url.rsplit('/').next().unwrap().parse().unwrap())),
    )
    .unwrap();
    let Page::Recommend { items, .. } = &page else {
        panic!("{page:?}");
    };
    assert_eq!(items.first().map(|i| i.id.as_str()), Some("12"));
    assert_eq!(items.len(), 24);
}

#[test]
fn shown_recommendations_are_remembered_in_a_file() {
    let dir = std::env::temp_dir().join(format!("plinth-zhihu-seen-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let file = dir.join("seen.txt");
    let item = |id: &str| {
        Item::from_json(&json!({"type": "answer", "id": id, "question": {"id": 1, "title": "Q"}}))
            .unwrap()
    };

    let mut app = crate::app::snapshot::blank_app(false);
    app.zhihu.seen = super::Seen::new(Some(file.clone()));
    let index = app
        .editor
        .open_reading("知乎推荐", plinth_editor::Reading::Loading);
    let id = app.editor.documents[index].id;
    app.zhihu.tabs.insert(
        id,
        super::Tab {
            target: Target::Recommend,
            page: None,
            at: None,
            view: page::View::default(),
            prefetch: None,
        },
    );
    let page = |ids: &[&str]| Page::Recommend {
        items: ids.iter().map(|id| item(id)).collect(),
        next: None,
    };
    app.show_zhihu_page(id, Ok(page(&["1", "2"])));
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        "answer/1\nanswer/2\n"
    );

    // 另一个窗口读文件，取回的页里看过的被滤掉，新的接着记下。
    let mut other = crate::app::snapshot::blank_app(false);
    other.zhihu.seen = super::Seen::new(Some(file.clone()));
    let index = other
        .editor
        .open_reading("知乎推荐", plinth_editor::Reading::Loading);
    let other_id = other.editor.documents[index].id;
    other.zhihu.tabs.insert(
        other_id,
        super::Tab {
            target: Target::Recommend,
            page: None,
            at: None,
            view: page::View::default(),
            prefetch: None,
        },
    );
    other.show_zhihu_page(other_id, Ok(page(&["2", "3"])));
    assert_eq!(other.zhihu.tabs[&other_id].page, Some(page(&["3"])));
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        "answer/1\nanswer/2\nanswer/3\n"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn saving_into_a_git_workspace_commits_the_new_note() {
    let dir = std::env::temp_dir().join(format!("plinth-zhihu-git-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let dir = plinth_config::files::canonicalize(&dir).unwrap_or(dir);
    let git = |args: &[&str]| {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}");
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    git(&["init", "--quiet", "-b", "main"]);
    git(&["config", "user.name", "Plinth Test"]);
    git(&["config", "user.email", "test@example.invalid"]);
    git(&["config", "commit.gpgsign", "false"]);
    git(&["config", "core.hooksPath", ".git/no-hooks"]);
    git(&["config", "core.quotePath", "false"]);

    let mut app = crate::app::snapshot::blank_app(false);
    app.open_path(&dir);
    let offline = |_: &str| Err("offline".to_owned());
    let path = super::write_note(&dir.join(super::FOLDER), &answer(), "2026-12-15", &offline);
    app.zhihu.saved.0.send(path).unwrap();
    app.poll_zhihu();

    assert!(!app.git_sync_running());
    assert_eq!(git(&["status", "--porcelain"]), "");
    let committed = git(&["ls-files"]);
    assert!(committed.starts_with("知乎/"), "{committed}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn saved_notes_open_in_a_new_tab_unless_the_reader_moved_on() {
    let dir = std::env::temp_dir().join(format!("plinth-zhihu-open-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let dir = plinth_config::files::canonicalize(&dir).unwrap_or(dir);
    let mut app = crate::app::snapshot::blank_app(false);
    app.open_path(&dir);
    let index = app
        .editor
        .open_reading("知乎", plinth_editor::Reading::Loading);
    let page = app.editor.documents[index].id;
    app.zhihu.tabs.insert(
        page,
        super::Tab {
            target: Target::Recommend,
            page: None,
            at: None,
            view: page::View::default(),
            prefetch: None,
        },
    );
    let offline = |_: &str| Err("offline".to_owned());
    let save = |app: &mut crate::app::App, id: &str| {
        let mut item = answer();
        item.id = id.into();
        item.title = format!("笔记 {id}");
        let folder = dir.join(super::FOLDER);
        let path = super::write_note(&folder, &item, "2026-12-31", &offline).unwrap();
        app.zhihu.saved.0.send(Ok(path.clone())).unwrap();
        app.poll_zhihu();
        path
    };
    let active = |app: &crate::app::App| app.editor.active().and_then(|d| d.path.clone());

    app.activate_tab(index);
    app.focus = crate::app::Focus::Prompt;
    save(&mut app, "1");
    assert_eq!(app.editor.active().map(|d| d.id), Some(page));

    app.focus = crate::app::Focus::Editor;
    let opened = save(&mut app, "2");
    assert_eq!(active(&app), Some(opened.clone()));
    assert!(app.editor.document(page).is_some());

    save(&mut app, "3");
    assert_eq!(active(&app), Some(opened));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn video_cards_become_a_poster_and_a_play_link() {
    let html = r#"<p>前文</p><a class="video-box" href="https://link.zhihu.com/?target=https%3A//www.zhihu.com/video/2108290502189699262" target="_blank" data-video-id="" data-video-playable="true" data-name="按摩" data-poster="https://pica.zhimg.com/v2-f5.jpg?source=382ee89a" data-lens-id="2108290502189699262"><img class="thumbnail" src="https://pica.zhimg.com/v2-f5.jpg?source=382ee89a"/><span class="content"><span class="title">按摩<span class="z-ico-extern-gray"></span></span><span class="url"><span class="z-ico-video"></span>https://www.zhihu.com/video/2108290502189699262</span></span></a><p>后文</p>"#;
    let md = page::html_to_markdown(html);
    let url = "https://www.zhihu.com/video/2108290502189699262";
    assert!(
        md.contains(&format!(
            "[![按摩](https://pica.zhimg.com/v2-f5.jpg?source=382ee89a)]({url})"
        )),
        "{md}"
    );
    assert!(md.contains(&format!("({url})")), "{md}");
    assert!(md.contains("▶"), "{md}");
    assert!(md.contains("按摩"), "{md}");
    assert_eq!(md.matches(url).count(), 2, "{md}");
    assert!(md.contains("前文") && md.contains("后文"), "{md}");
}

#[test]
fn video_links_name_the_video() {
    assert_eq!(
        api::video_id("https://www.zhihu.com/video/2108290502189699262"),
        Some("2108290502189699262")
    );
    assert_eq!(
        api::video_id("https://video.zhihu.com/video/123?$args"),
        Some("123")
    );
    assert_eq!(api::video_id("https://www.zhihu.com/zvideo/123"), None);
    assert_eq!(api::video_id("https://www.zhihu.com/video/abc"), None);
}

#[test]
fn the_clearest_video_file_is_played() {
    let json = json!({"playlist": {
        "LD": {"play_url": "https://vdn3.vzuu.com/LD/a.mp4"},
        "HD": {"play_url": "https://vdn3.vzuu.com/HD/a.mp4"}
    }});
    assert_eq!(
        api::play_url(&json).as_deref(),
        Some("https://vdn3.vzuu.com/HD/a.mp4")
    );
    assert_eq!(api::play_url(&json!({"playlist": {}})), None);
}

#[test]
fn columns_list_their_articles_and_page_on_over_https() {
    let data = json!({
        "paging": {"is_end": false, "next": "http://www.zhihu.com/api/v4/columns/c_1/items?limit=10&offset=10"},
        "data": [{"type": "article", "id": "2113366532159959257", "title": "一模详解",
                  "excerpt": "摘要", "content": "<p>正文</p>", "voteup_count": 49, "created": 1_797_642_073}]
    });
    let page = api::column_page("浅谈高中数学".into(), &data);
    assert_eq!(
        page.next(),
        Some("https://www.zhihu.com/api/v4/columns/c_1/items?limit=10&offset=10")
    );
    assert_eq!(page::title(&page), "知乎专栏：浅谈高中数学");
    let text = page::render(&page, &page::View::default());
    assert!(
        text.contains("[一模详解](https://zhuanlan.zhihu.com/p/2113366532159959257)"),
        "{text}"
    );
    assert!(page.find(Kind::Article, "2113366532159959257").is_some());
    assert_eq!(page::save_folder(&page).as_deref(), Some("浅谈高中数学"));
    let page = api::column_page("a/b:..".into(), &data);
    assert_eq!(page::save_folder(&page).as_deref(), Some("a b"));
    let page = api::column_page("..".into(), &data);
    assert_eq!(page::save_folder(&page), None);
}

#[test]
fn whole_columns_are_saved_and_resumed() {
    let dir = std::env::temp_dir().join(format!("plinth-zhihu-column-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let article = |id: u32, title: &str| {
        json!({"type": "article", "id": id, "title": title, "content": "<p>正文</p>",
               "author": {"name": "蛙"}})
    };
    // 标称 5 篇，知乎只给出 4 篇，其中两篇同名。
    let fetch = |url: &str| {
        Ok(if url.ends_with("offset=0") {
            json!({"paging": {"is_end": false, "totals": 5,
                              "next": "http://www.zhihu.com/api/v4/columns/w/items?limit=20&offset=20"},
                   "data": [article(1, "甲"), article(2, "乙")]})
        } else {
            assert!(url.starts_with("https://"), "{url}");
            json!({"paging": {"is_end": true, "totals": 5}, "data": [article(3, "甲"), article(4, "丙")]})
        })
    };
    let offline = |_: &str| Err("offline".to_owned());
    let save = |progress: &mut dyn FnMut(usize, usize) -> bool| {
        super::save_column(&dir, "w", "2026-12-22", &fetch, &offline, progress)
    };

    let stopped = save(&mut |done, total| {
        assert_eq!(total, 5);
        done < 1
    });
    assert!(stopped.stopped);
    assert_eq!((stopped.saved, stopped.missing), (1, 0));

    // 接着存：已有的不动，用户改过的也不会被盖掉。
    let first = dir.join("甲 - 蛙.md");
    let edited = std::fs::read_to_string(&first).unwrap() + "我的批注";
    std::fs::write(&first, &edited).unwrap();
    let rest = save(&mut |_, _| true);
    assert_eq!((rest.saved, rest.kept, rest.missing), (3, 1, 1));
    assert_eq!(std::fs::read_to_string(&first).unwrap(), edited);
    let same_title = std::fs::read_to_string(dir.join("甲 - 蛙 - 3.md")).unwrap();
    assert!(same_title.contains("source: https://zhuanlan.zhihu.com/p/3\n"));

    let again = save(&mut |_, _| true);
    assert_eq!((again.saved, again.kept), (0, 4));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn column_requests_are_retried_with_growing_waits() {
    let mut waits = Vec::new();
    let mut left = 2;
    let result = api::retry(
        || {
            left -= 1;
            if left >= 0 { Err("403".into()) } else { Ok(7) }
        },
        |wait| waits.push(wait.as_secs()),
    );
    assert_eq!(result, Ok(7));
    assert_eq!(waits, [2, 4]);
    assert_eq!(
        api::retry(|| Err::<(), _>("403".into()), |_| {}),
        Err("403".to_owned())
    );
}

#[test]
fn columns_offer_save_all_and_show_its_progress() {
    let data =
        json!({"data": [{"type": "article", "id": 1, "title": "甲", "content": "<p>正文</p>"}]});
    let page = api::column_page("地球演义".into(), &data);
    let render = |saving| {
        page::render(
            &page,
            &page::View {
                saving,
                ..Default::default()
            },
        )
    };
    assert!(render(None).contains("(plinth-zhihu:save-all)"));
    let running = render(Some(page::Saving::Running {
        done: 3,
        total: 190,
    }));
    assert!(running.contains("3 / 190"), "{running}");
    assert!(running.contains("(plinth-zhihu:stop-saving)"), "{running}");
    assert!(!render(Some(page::Saving::Stopping)).contains("stop-saving"));
}

#[test]
fn finished_column_saves_clear_the_progress() {
    let mut app = crate::app::snapshot::blank_app(false);
    let index = app
        .editor
        .open_reading("专栏", plinth_editor::Reading::Loading);
    let id = app.editor.documents[index].id;
    let data =
        json!({"data": [{"type": "article", "id": 1, "title": "甲", "content": "<p>正文</p>"}]});
    app.zhihu.tabs.insert(
        id,
        super::Tab {
            target: Target::Column("w".into()),
            page: Some(api::column_page("地球演义".into(), &data)),
            at: None,
            view: page::View::default(),
            prefetch: None,
        },
    );
    app.zhihu
        .saving
        .insert("w".into(), super::ColumnSaving::default());
    let sender = app.zhihu.done.0.clone();
    sender
        .send(super::Done::SavingAll {
            column: "w".into(),
            done: 3,
            total: 190,
        })
        .unwrap();
    app.poll_zhihu();
    assert_eq!(
        app.zhihu.tabs[&id].view.saving,
        Some(page::Saving::Running {
            done: 3,
            total: 190
        })
    );
    app.zhihu_op(id, "stop-saving");
    assert_eq!(
        app.zhihu.tabs[&id].view.saving,
        Some(page::Saving::Stopping)
    );
    sender
        .send(super::Done::SavedAll {
            column: "w".into(),
            root: "/nowhere".into(),
            folder: "/nowhere/知乎".into(),
            outcome: super::ColumnSaved::default(),
        })
        .unwrap();
    app.poll_zhihu();
    assert_eq!(app.zhihu.tabs[&id].view.saving, None);
}

#[test]
fn answers_to_a_question_share_a_folder() {
    let dir = std::env::temp_dir().join(format!("plinth-zhihu-question-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let offline = |_: &str| Err("offline".to_owned());
    let folder = super::question_folder(&dir, "123", "Rust 好学吗？");
    assert_eq!(folder, dir.join("Rust 好学吗？"));
    super::write_note(&folder, &answer(), "2026-12-29", &offline).unwrap();
    assert_eq!(super::question_folder(&dir, "123", "Rust 好学吗？"), folder);
    // 标题相同的另一个问题。
    assert_eq!(
        super::question_folder(&dir, "9", "Rust 好学吗？"),
        dir.join("Rust 好学吗？ - 9")
    );
    assert_eq!(
        super::question_folder(&dir, "9", "??"),
        dir.join("question-9")
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn saved_answers_are_grouped_by_question() {
    let dir = std::env::temp_dir().join(format!("plinth-zhihu-group-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let dir = plinth_config::files::canonicalize(&dir).unwrap_or(dir);
    let base = dir.join(super::FOLDER);
    let png = |_: &str| Ok(b"\x89PNG\r\n\x1a\nrest".to_vec());
    let save = |folder: &std::path::Path, item: &Item| {
        super::write_note(folder, item, "2026-12-14", &png).unwrap()
    };
    let first = save(&base, &answer());
    let mut item = answer();
    item.id = "457".into();
    item.author.as_mut().unwrap().name = "李四".into();
    save(&base, &item);
    // 文章和已在子目录中的回答不动。
    item.kind = Kind::Article;
    item.question_id = None;
    item.title = "一篇文章".into();
    let article = save(&base, &item);
    let sorted = save(&base.join("手工整理"), &answer());
    std::fs::write(base.join("随笔.md"), "随笔").unwrap();

    let mut app = crate::app::snapshot::blank_app(false);
    app.open_path(&dir);
    app.open_path(&first);
    app.group_zhihu_notes();

    let folder = base.join("Rust 好学吗？");
    let moved = folder.join("Rust 好学吗？ - 张三.md");
    let text = std::fs::read_to_string(&moved).unwrap();
    assert!(text.contains("(assets/answer-456/1.png)"), "{text}");
    assert!(folder.join("Rust 好学吗？ - 李四.md").is_file());
    for id in ["456", "457"] {
        assert!(folder.join(format!("assets/answer-{id}/1.png")).is_file());
        assert!(!base.join(format!("assets/answer-{id}")).exists());
    }
    assert!(!first.exists());
    assert!(article.is_file() && sorted.is_file() && base.join("随笔.md").is_file());
    assert_eq!(app.editor.active().unwrap().path.as_deref(), Some(&*moved));

    // 再收藏同一篇后整理：目标已有同名笔记，两份都保留。
    save(&base, &answer());
    let again = super::group_notes(&dir);
    assert_eq!((again.notes, again.failures.len()), (0, 1));
    assert!(first.is_file() && moved.is_file());
    let _ = std::fs::remove_dir_all(&dir);
}
