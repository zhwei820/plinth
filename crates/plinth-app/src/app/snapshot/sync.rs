//! S4 同步引擎、防双重同步与编辑器三方自动合并端到端测试。

use std::path::{Path, PathBuf};

use plinth_config::SyncConflictPolicy;
use plinth_editor::{Changes, Command};
use web_time::{Duration, SystemTime};

use super::*;
use crate::app::NoticeKind;
use crate::app::input::context_menu::{MenuCommand, MenuTarget};
use crate::app::sync::{SyncStatus, validate_sync_binding};
use crate::layout::{Setting, SettingsPage};

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("plinth-s4-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    plinth_config::files::canonicalize(&dir).unwrap_or(dir)
}

fn touch_later(path: &Path) {
    let file = std::fs::File::options().write(true).open(path).unwrap();
    file.set_modified(SystemTime::now() + Duration::from_secs(2))
        .unwrap();
}

#[test]
fn double_sync_guard_blocks_system_cloud_folders() {
    let dir = temp_dir("guard");
    let onedrive = dir.join("OneDrive/Notes");
    std::fs::create_dir_all(&onedrive).unwrap();
    let err = validate_sync_binding(&onedrive).expect_err("OneDrive must be rejected");
    assert!(
        err.contains("OneDrive"),
        "error should name system provider: {err}"
    );

    #[cfg(target_os = "macos")]
    {
        let icloud =
            PathBuf::from("/Users/test/Library/Mobile Documents/com~apple~CloudDocs/Notes");
        let err = validate_sync_binding(&icloud).expect_err("iCloud Drive must be rejected");
        assert!(err.contains("iCloud"), "unexpected iCloud message: {err}");
    }

    let local = dir.join("LocalNotes");
    std::fs::create_dir_all(&local).unwrap();
    validate_sync_binding(&local).expect("plain local folder must be allowed");

    let mut app = app_with(&onedrive, false);
    app.sync_active_workspace();
    assert_eq!(app.notice.kind, NoticeKind::Warning);
    let notice = app.notice.text.as_deref().unwrap_or("");
    assert!(notice.contains("OneDrive"), "unexpected notice: {notice}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn editor_three_way_auto_merge_disjoint_edits_and_supports_undo() {
    let dir = temp_dir("automerge");
    let note = dir.join("note.md");
    std::fs::write(&note, "line 1\nline 2\nline 3\nline 4\n").unwrap();

    let mut app = app_with(&dir, false);
    app.open_path(&note);
    let doc_idx = app.editor.active.unwrap();
    // 默认策略就是 AutoMerge。
    assert_eq!(
        app.config.sync_conflict_policy.unwrap_or_default(),
        SyncConflictPolicy::AutoMerge
    );

    // 本地修改第 1 行；外部修改第 4 行（互不重叠）。
    app.run(Command::Insert("local ".into()));
    assert_eq!(
        app.editor.documents[doc_idx]
            .text()
            .rope()
            .unwrap()
            .to_string(),
        "local line 1\nline 2\nline 3\nline 4\n"
    );

    std::fs::write(&note, "line 1\nline 2\nline 3\ndisk line 4\n").unwrap();
    touch_later(&note);
    app.apply_changes(Changes {
        paths: vec![note.clone()],
        rescan: false,
    });

    assert!(
        app.active_conflict().is_none(),
        "disjoint edits should auto-merge without prompting conflict"
    );
    assert_eq!(
        app.editor.documents[doc_idx]
            .text()
            .rope()
            .unwrap()
            .to_string(),
        "local line 1\nline 2\nline 3\ndisk line 4\n"
    );

    // 单步 Undo 可完整回到三方合并前的本地状态。
    app.run(Command::Undo);
    assert_eq!(
        app.editor.documents[doc_idx]
            .text()
            .rope()
            .unwrap()
            .to_string(),
        "local line 1\nline 2\nline 3\nline 4\n"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn editor_overlapping_edits_and_always_ask_keep_conflict_card() {
    let dir = temp_dir("conflict");
    let overlap = dir.join("overlap.md");
    std::fs::write(&overlap, "alpha\nbeta\n").unwrap();

    let mut app = app_with(&dir, false);
    app.open_path(&overlap);
    let idx = app.editor.active.unwrap();
    app.run(Command::Insert("mine ".into()));
    std::fs::write(&overlap, "theirs\nbeta\n").unwrap();
    touch_later(&overlap);
    app.apply_changes(Changes {
        paths: vec![overlap.clone()],
        rescan: false,
    });

    assert_eq!(app.active_conflict().as_deref(), Some("overlap.md"));
    assert_eq!(
        app.editor.documents[idx].text().rope().unwrap().to_string(),
        "mine alpha\nbeta\n"
    );

    // 切到 AlwaysAsk 后，即使是不重叠改行也保留冲突卡片。
    let disjoint = dir.join("disjoint.md");
    std::fs::write(&disjoint, "top\nmid\nbot\n").unwrap();
    app.config.sync_conflict_policy = Some(SyncConflictPolicy::AlwaysAsk);
    app.open_path(&disjoint);
    let didx = app.editor.active.unwrap();
    app.run(Command::Insert("local ".into()));
    std::fs::write(&disjoint, "top\nmid\ndisk bot\n").unwrap();
    touch_later(&disjoint);
    app.apply_changes(Changes {
        paths: vec![disjoint.clone()],
        rescan: false,
    });

    assert_eq!(app.active_conflict().as_deref(), Some("disjoint.md"));
    assert_eq!(
        app.editor.documents[didx]
            .text()
            .rope()
            .unwrap()
            .to_string(),
        "local top\nmid\nbot\n"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn settings_sync_controls_and_conflict_policy_persist() {
    #[cfg(all(target_os = "macos", feature = "experimental-modules"))]
    use crate::keymap::Action;

    #[cfg(all(target_os = "macos", feature = "experimental-modules"))]
    {
        let empty = blank_app(false);
        assert!(
            !empty.desktop_menu_state(Action::SyncWorkspace).enabled,
            "SyncWorkspace must be disabled without a workspace"
        );
    }

    let dir = temp_dir("settings");
    let mut app = app_with(&dir, false);
    #[cfg(all(target_os = "macos", feature = "experimental-modules"))]
    assert!(app.desktop_menu_state(Action::SyncWorkspace).enabled);

    app.open_settings();
    app.settings_show_page(SettingsPage::Workspace);
    paint(&mut app);

    let layout = app.settings_layout();
    #[cfg(feature = "experimental-modules")]
    {
        assert!(layout.row(Setting::SyncNow).is_some());
        assert!(layout.row(Setting::SyncProfilesFile).is_some());
    }
    assert!(layout.row(Setting::SyncConflictPolicy).is_some());

    app.open_context_menu(MenuTarget::SyncConflictPolicy, (100.0, 100.0));
    app.run_menu_command(MenuCommand::SyncConflictPolicy(1));
    assert_eq!(
        app.config.sync_conflict_policy,
        Some(SyncConflictPolicy::AlwaysAsk)
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sync_now_commits_local_git_repository_and_reports_result() {
    let dir = temp_dir("git-local");
    let git = |args: &[&str]| {
        let status = std::process::Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(args)
            .output()
            .unwrap()
            .status;
        assert!(status.success(), "git {args:?}");
    };
    git(&["init", "--quiet", "-b", "main"]);
    git(&["config", "user.name", "Plinth Test"]);
    git(&["config", "user.email", "test@example.invalid"]);
    git(&["config", "commit.gpgsign", "false"]);
    git(&["config", "core.hooksPath", ".git/no-hooks"]);
    std::fs::write(dir.join("note.md"), "hello\n").unwrap();

    let mut app = app_with(&dir, false);
    assert_eq!(app.sync_status(), Some(SyncStatus::Idle));
    app.sync_active_workspace();
    assert!(!app.git_sync_running());
    assert!(matches!(app.sync_status(), Some(SyncStatus::Done(..))));
    let shown = app
        .status
        .message
        .clone()
        .or_else(|| app.notice.text.clone())
        .unwrap_or_default();
    assert_eq!(shown, plinth_i18n::t!("sync-git-committed-local"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sync_button_is_hidden_without_a_sync_target_and_shows_failures() {
    let plain = temp_dir("no-target");
    assert_eq!(app_with(&plain, false).sync_status(), None);

    // 停在分离的 HEAD 上：同步失败，按钮显示失败，原因在悬停提示里。
    let dir = temp_dir("git-detached");
    let git = |args: &[&str]| {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}");
    };
    git(&["init", "--quiet", "-b", "main"]);
    git(&["config", "user.name", "Plinth Test"]);
    git(&["config", "user.email", "test@example.invalid"]);
    git(&["config", "commit.gpgsign", "false"]);
    git(&["config", "core.hooksPath", ".git/no-hooks"]);
    std::fs::write(dir.join("note.md"), "hello\n").unwrap();
    git(&["add", "-A"]);
    git(&["commit", "--quiet", "-m", "init"]);
    git(&["checkout", "--quiet", "--detach"]);

    let mut app = app_with(&dir, false);
    app.open_status_menu(StatusItem::Sync);
    assert_eq!(
        app.sync_status(),
        Some(SyncStatus::Failed(
            plinth_i18n::t!("sync-git-detached").to_owned()
        ))
    );

    let _ = std::fs::remove_dir_all(&plain);
    let _ = std::fs::remove_dir_all(&dir);
}
