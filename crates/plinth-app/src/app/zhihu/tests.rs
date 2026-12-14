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
    assert_eq!(Target::from_input("  "), Target::Hot);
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
    let single = page::render(&Page::Single(item.clone()));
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
    let text = page::render(&question);
    assert!(text.starts_with("# Q \\[1\\]\n"), "{text}");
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
    let text = page::failure(&Target::Hot, "x");
    assert!(!text.contains("zhihu.com/search"), "{text}");
}

#[test]
#[ignore]
fn live_smoke() {
    let cookie = api::read_cookie().unwrap();
    let out = std::path::PathBuf::from(std::env::var("ZH_OUT").unwrap());
    for target in [
        Target::Hot,
        Target::Question("2115526323699453975".into()),
        Target::Answer("2115562209162142815".into()),
        Target::Answer("2115118418047325488".into()),
        Target::Article("678741138".into()),
        Target::Search("rust".into()),
    ] {
        match api::fetch(&target, None, &cookie) {
            Ok(page) => {
                let text = page::render(&page);
                println!("== {target:?}: OK title={:?} len={} next={:?}", page::title(&page), text.len(), page.next().is_some());
                println!("{}", text.chars().take(400).collect::<String>());
                if let Page::Single(item) = &page {
                    let path = super::write_note(&out, item, "2026-12-14", &api::download).unwrap();
                    println!("saved {}", path.display());
                }
                if let (Page::Question { .. }, Some(next)) = (&page, page.next()) {
                    let more = api::fetch(&target, Some(next), &cookie).map(|p| page::render(&p).len());
                    println!("next page: {more:?}");
                }
            }
            Err(e) => println!("== {target:?}: ERR {e}"),
        }
    }
}
