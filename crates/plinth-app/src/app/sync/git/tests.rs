use std::path::{Path, PathBuf};
use std::process::Command;

use super::*;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("plinth-git-sync-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    plinth_config::files::canonicalize(&dir).unwrap_or(dir)
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// 新建仓库并设好本地配置，不受本机全局配置（签名、钩子）影响。
fn init(dir: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    git(dir, &["init", "--quiet", "-b", "main"]);
    for (key, value) in [
        ("user.name", "Plinth Test"),
        ("user.email", "test@example.invalid"),
        ("commit.gpgsign", "false"),
        ("core.hooksPath", ".git/no-hooks"),
        ("core.autocrlf", "false"),
    ] {
        git(dir, &["config", key, value]);
    }
}

/// 返回（裸远端，第一个克隆）；克隆已有一次提交并以 `origin/main` 为上游。
fn remote_and_clone(base: &Path) -> (PathBuf, PathBuf) {
    let remote = base.join("remote.git");
    std::fs::create_dir_all(&remote).unwrap();
    git(&remote, &["init", "--quiet", "--bare", "-b", "main"]);
    let a = base.join("a");
    init(&a);
    git(&a, &["remote", "add", "origin", remote.to_str().unwrap()]);
    std::fs::write(a.join("note.md"), "one\ntwo\nthree\n").unwrap();
    git(&a, &["add", "-A"]);
    git(&a, &["commit", "--quiet", "-m", "init"]);
    git(&a, &["push", "--quiet", "-u", "origin", "main"]);
    (remote, a)
}

fn clone(remote: &Path, dir: &Path) {
    let out = Command::new("git")
        .args([
            "clone",
            "--quiet",
            remote.to_str().unwrap(),
            dir.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(out.status.success());
    for (key, value) in [
        ("user.name", "Plinth Test"),
        ("user.email", "test@example.invalid"),
        ("commit.gpgsign", "false"),
        ("core.hooksPath", ".git/no-hooks"),
    ] {
        git(dir, &["config", key, value]);
    }
}

#[test]
fn commits_pulls_and_pushes_with_upstream() {
    let base = temp_dir("upstream");
    let (remote, a) = remote_and_clone(&base);
    let b = base.join("b");
    clone(&remote, &b);

    std::fs::write(a.join("a.md"), "from a\n").unwrap();
    assert_eq!(sync_git_repo(&a), Ok(Outcome::Pushed));
    std::fs::write(b.join("b.md"), "from b\n").unwrap();
    assert_eq!(sync_git_repo(&b), Ok(Outcome::Pushed));
    assert_eq!(sync_git_repo(&a), Ok(Outcome::Synced));

    assert!(a.join("b.md").exists());
    assert_eq!(
        git(&a, &["rev-parse", "HEAD"]),
        git(&remote, &["rev-parse", "main"])
    );
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn pushes_and_sets_upstream_when_branch_has_none() {
    let base = temp_dir("no-upstream");
    let (remote, a) = remote_and_clone(&base);
    git(&a, &["switch", "--quiet", "-c", "notes"]);

    std::fs::write(a.join("n.md"), "note\n").unwrap();
    assert_eq!(sync_git_repo(&a), Ok(Outcome::Pushed));
    assert_eq!(
        git(&a, &["rev-parse", "--abbrev-ref", "@{u}"]),
        "origin/notes"
    );
    assert_eq!(
        git(&a, &["rev-parse", "HEAD"]),
        git(&remote, &["rev-parse", "notes"])
    );
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn pulls_existing_remote_branch_before_setting_upstream() {
    let base = temp_dir("remote-branch");
    let (remote, a) = remote_and_clone(&base);
    let b = base.join("b");
    clone(&remote, &b);
    std::fs::write(a.join("a.md"), "from a\n").unwrap();
    git(&a, &["add", "-A"]);
    git(&a, &["commit", "--quiet", "-m", "a"]);
    git(&a, &["push", "--quiet"]);
    git(&b, &["branch", "--quiet", "--unset-upstream"]);

    std::fs::write(b.join("b.md"), "from b\n").unwrap();
    assert_eq!(sync_git_repo(&b), Ok(Outcome::Pushed));
    assert!(b.join("a.md").exists());
    assert_eq!(
        git(&b, &["rev-parse", "--abbrev-ref", "@{u}"]),
        "origin/main"
    );
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn conflict_aborts_rebase_and_keeps_local_commit() {
    let base = temp_dir("conflict");
    let (remote, a) = remote_and_clone(&base);
    let b = base.join("b");
    clone(&remote, &b);

    std::fs::write(a.join("note.md"), "one\nfrom a\nthree\n").unwrap();
    assert_eq!(sync_git_repo(&a), Ok(Outcome::Pushed));
    std::fs::write(b.join("note.md"), "one\nfrom b\nthree\n").unwrap();
    assert_eq!(sync_git_repo(&b), Err(Failure::Conflict));

    assert!(!Git::new(&b).in_progress());
    assert_eq!(git(&b, &["status", "--porcelain"]), "");
    assert_eq!(
        std::fs::read_to_string(b.join("note.md")).unwrap(),
        "one\nfrom b\nthree\n"
    );
    // 冲突没解决之前，下一次同步仍然报冲突，不会把仓库留在变基中途。
    assert_eq!(sync_git_repo(&b), Err(Failure::Conflict));
    assert!(!Git::new(&b).in_progress());
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn local_only_repository_commits_without_pushing() {
    let base = temp_dir("local");
    let repo = base.join("repo");
    init(&repo);
    std::fs::write(repo.join("note.md"), "hello\n").unwrap();

    assert_eq!(sync_git_repo(&repo), Ok(Outcome::CommittedLocal));
    assert_eq!(sync_git_repo(&repo), Ok(Outcome::Clean));
    assert_eq!(git(&repo, &["log", "--format=%s"]), COMMIT_MESSAGE);
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn refuses_detached_head_and_unfinished_merge() {
    let base = temp_dir("refuse");
    let (_remote, a) = remote_and_clone(&base);

    let head = git(&a, &["rev-parse", "HEAD"]);
    git(&a, &["switch", "--quiet", "--detach", &head]);
    assert_eq!(sync_git_repo(&a), Err(Failure::Detached));
    git(&a, &["switch", "--quiet", "main"]);

    let merge_head = PathBuf::from(git(&a, &["rev-parse", "--git-path", "MERGE_HEAD"]));
    std::fs::write(a.join(merge_head), format!("{head}\n")).unwrap();
    assert_eq!(sync_git_repo(&a), Err(Failure::InProgress));
    let _ = std::fs::remove_dir_all(&base);
}
