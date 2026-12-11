//! `markdown` 的测试：等待后台解析、读图和绘制完成的辅助方法，以及下载的 SVG 徽章绘制文字。

use super::*;

impl MarkdownPreview {
    /// The revision whose parsed Markdown has been applied to the preview.
    pub(crate) fn parsed_revision(&self) -> Option<u64> {
        self.checked
    }

    /// 测试用：后台还有没做完的解析、读图或画图。
    pub fn is_busy(&self) -> bool {
        self.pending.is_some() || self.images.is_busy()
    }

    /// 测试用：等一个后台结果，最多等 10 秒。
    fn wait(&self) -> Option<Done> {
        self.receiver
            .recv_timeout(std::time::Duration::from_secs(10))
            .ok()
    }
}

impl App {
    /// 测试用：等后台正在做的解析、读图和绘制全部完成并收下结果（绘制一帧可能又提出新的
    /// 任务，调用方再次调用）。
    pub(crate) fn wait_for_markdown(&mut self) {
        self.advance_markdown();
        while self.preview.markdown.is_busy() {
            let done = self.preview.markdown.wait().expect("Markdown 预览超时");
            // 放回通道，按正常路径收下。
            let _ = self.preview.markdown.sender.send(done);
            self.poll_markdown();
        }
    }
}

#[test]
fn file_links_stay_local() {
    let doc = Some(Path::new("/repo/docs/README.md"));
    assert_eq!(
        local_target(doc, "file:///Applications/Calculator.app"),
        Some(PathBuf::from("/Applications/Calculator.app"))
    );
    assert_eq!(
        local_target(doc, "file://host/a%20b.md#top"),
        Some(PathBuf::from("/a b.md"))
    );
    assert_eq!(
        local_target(doc, "guide.md"),
        Some(PathBuf::from("/repo/docs/guide.md"))
    );
    let (abs_guide, abs_file_url, abs_app, abs_img, abs_img_url) = if cfg!(windows) {
        (
            "C:/abs/path/guide.md",
            "file:///C:/Applications/Calculator.app",
            "C:/Applications/Calculator.app",
            "C:/abs/img.png",
            "file:///C:/abs/img.png",
        )
    } else {
        (
            "/abs/path/guide.md",
            "file:///Applications/Calculator.app",
            "/Applications/Calculator.app",
            "/abs/img.png",
            "file:///abs/img.png",
        )
    };
    assert_eq!(
        local_target(None, abs_guide),
        Some(PathBuf::from(abs_guide))
    );
    assert_eq!(
        local_target(None, abs_file_url),
        Some(PathBuf::from(abs_app))
    );
    assert_eq!(local_target(None, "guide.md"), None);
    for url in [
        "https://a.dev",
        "smb://host/share",
        "mailto:a@b.c",
        "data:image/png;base64,AA==",
        "",
    ] {
        assert_eq!(local_target(doc, url), None, "{url}");
    }
    assert!(image_path(None, abs_img, false).is_some());
    assert!(image_path(None, abs_img_url, false).is_some());
    assert_eq!(image_path(None, "./rel.png", false), None);
    let data = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";
    assert!(image_path(None, data, false).is_some());
    assert!(
        matches!(images::parse_data_image_url(data), Some((false, bytes)) if !bytes.is_empty())
    );
    assert!(matches!(
        images::parse_data_image_url("data:image/svg+xml,%3Csvg/%3E"),
        Some((true, bytes)) if bytes == b"<svg/>"
    ));
}

#[test]
fn downloaded_svg_badges_draw_their_text() {
    // 与 shields.io 徽章相同的结构：深色底上写白字。
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="90" height="20"><rect width="90" height="20" fill="#555"/><text x="45" y="14" fill="#fff" font-family="Verdana,DejaVu Sans,sans-serif" font-size="11" text-anchor="middle">Website</text></svg>"##;
    let dir = std::env::temp_dir().join(format!("plinth-badge-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("badge");
    std::fs::write(&path, svg).unwrap();
    let picture = load_downloaded(&path).unwrap();
    let pixels = picture.render(90, 20);
    // 底色是 #555，有字的地方是接近白色的像素。
    let light = pixels
        .rgba
        .chunks(4)
        .filter(|p| p[0] > 200 && p[3] > 0)
        .count();
    assert!(light > 20, "{light}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn image_pool_coalesces_loading_batch_and_defers_during_typing() {
    use images::{ImagePool, LoadedImage};
    use plinth_preview::image::Dimensions;

    let mut pool = ImagePool::default();
    let p1 = PathBuf::from("/tmp/a.png");
    let p2 = PathBuf::from("/tmp/b.png");
    pool.insert_for_test(p1.clone(), ImageSlot::Loading);
    pool.insert_for_test(p2.clone(), ImageSlot::Loading);
    assert!(pool.has_loading());

    let t0 = web_time::Instant::now();
    let dims = Dimensions {
        width: 100,
        height: 80,
        density: 1,
    };
    assert!(pool.finish_load(p1.clone(), Ok(LoadedImage::Probed(dims, None)), t0));
    assert!(pool.has_loading());
    assert!(!pool.ready_to_relayout(t0));
    assert!(pool.relayout_due().is_some());
    assert!(pool.begin_layout(t0, false).1.is_empty());

    // 超过合并窗口后即使仍有加载中图片也会触发重排。
    let later = t0 + std::time::Duration::from_millis(60);
    assert!(pool.ready_to_relayout(later));

    // 最后一张加载完成后立即可重排，但在打字帧（defer_loaded=true）期间延后到下一 tick。
    let t1 = t0 + std::time::Duration::from_millis(5);
    assert!(pool.finish_load(p2.clone(), Ok(LoadedImage::Probed(dims, None)), t1));
    assert!(!pool.has_loading());
    assert!(pool.ready_to_relayout(t1));
    assert!(pool.begin_layout(t1, true).1.is_empty());
    assert!(pool.relayout_due().is_some());

    let (_, flushed) = pool.begin_layout(t1, false);
    assert_eq!(flushed, vec![p1, p2]);
    assert!(pool.relayout_due().is_none());
}

#[test]
fn probed_image_with_corrupt_body_transitions_to_failed_on_draw() {
    use images::{ImagePool, LoadedImage};
    use plinth_preview::image::Dimensions;

    let mut pool = ImagePool::default();
    let p = PathBuf::from("/tmp/corrupt-body.png");
    pool.insert_for_test(p.clone(), ImageSlot::Loading);
    let t0 = web_time::Instant::now();
    assert!(pool.finish_load(
        p.clone(),
        Ok(LoadedImage::Probed(
            Dimensions {
                width: 32,
                height: 32,
                density: 1,
            },
            None,
        )),
        t0,
    ));
    assert!(matches!(
        pool.get(&p),
        Some(ImageSlot::Ready { picture: None, .. })
    ));
    assert_eq!(pool.begin_layout(t0, false).1, vec![p.clone()]);

    pool.cancel_draw(&p, (32, 32), true);
    assert!(matches!(pool.get(&p), Some(ImageSlot::Failed)));
    let (_, loaded) = pool.begin_layout(t0, false);
    assert_eq!(loaded, vec![p]);
}

#[test]
fn image_download_does_not_send_curl_user_agent() {
    use std::io::{Read, Write};

    // 与知乎图床相同：User-Agent 以 `curl/` 开头时拒绝，否则返回图片。
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/a.png", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = Vec::new();
        let mut buf = [0; 1024];
        while !request.ends_with(b"\r\n\r\n") {
            let n = stream.read(&mut buf).unwrap();
            if n == 0 {
                break;
            }
            request.extend_from_slice(&buf[..n]);
        }
        let request = String::from_utf8_lossy(&request).to_ascii_lowercase();
        let response: &[u8] = if request.contains("\r\nuser-agent: curl/") {
            b"HTTP/1.1 567 Blocked\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        } else {
            b"HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: 3\r\nConnection: close\r\n\r\nPNG"
        };
        stream.write_all(response).unwrap();
    });

    let dir = std::env::temp_dir().join(format!("plinth-image-ua-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("a.png");
    let result = download(&url, &path);
    server.join().unwrap();
    assert_eq!(result, Ok(()));
    assert_eq!(std::fs::read(&path).unwrap(), b"PNG");
    let _ = std::fs::remove_dir_all(&dir);
}
