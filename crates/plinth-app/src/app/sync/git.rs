//! 本机已有 `.git` 仓库的低打扰同步封装（直接调用 `git -C`，不经过 Shell）。
//!
//! 在后台线程上运行，因此任何一步都不能等用户输入：HTTPS 关掉终端凭据提示，SSH 在用户没有
//! 自定义命令时走 `BatchMode`，需要凭据时直接失败而不是卡住。

use std::path::Path;
use std::process::Command;

use plinth_i18n::t;

/// 同步提交使用的提交说明。
const COMMIT_MESSAGE: &str = "chore(notes): sync workspace";

/// 一次 Git 同步的结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// 提交了本地改动并与远端完成拉取、推送。
    Pushed,
    /// 本地没有改动，与远端完成了拉取、推送。
    Synced,
    /// 提交了本地改动，但仓库没有可推送的远端。
    CommittedLocal,
    /// 本地没有改动，也没有可同步的远端。
    Clean,
}

impl Outcome {
    pub(crate) fn message(self) -> &'static str {
        match self {
            Self::Pushed => t!("sync-git-pushed"),
            Self::Synced => t!("sync-git-synced"),
            Self::CommittedLocal => t!("sync-git-committed-local"),
            Self::Clean => t!("sync-git-clean"),
        }
    }
}

/// Git 同步失败的原因。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Failure {
    /// 仓库停在未完成的变基、合并、拣选或还原中，需要用户先处理。
    InProgress,
    /// `HEAD` 未指向分支。
    Detached,
    /// 有改动要提交，但没有配置 `user.name` / `user.email`。
    Identity,
    /// 拉取时与远端改动冲突；变基已撤销，仓库回到拉取之前。
    Conflict,
    /// 其他 Git 错误（git 的输出）。
    Git(String),
}

impl Failure {
    pub(crate) fn message(&self) -> String {
        match self {
            Self::InProgress => t!("sync-git-in-progress").to_owned(),
            Self::Detached => t!("sync-git-detached").to_owned(),
            Self::Identity => t!("sync-git-identity-missing").to_owned(),
            Self::Conflict => t!("sync-git-conflict").to_owned(),
            Self::Git(error) => error.clone(),
        }
    }
}

pub(crate) fn is_git_repo(root: &Path) -> bool {
    plinth_backend::fs::exists(root.join(".git"))
}

/// 提交工作区全部改动，再与远端变基拉取并推送。
///
/// 当前分支没有上游时，取名为 `origin` 的远端（没有则取唯一的远端）：远端已有同名分支就先从它
/// 拉取，推送时设为上游。
pub(crate) fn sync_git_repo(root: &Path) -> Result<Outcome, Failure> {
    let git = Git::new(root);
    if git.in_progress() {
        return Err(Failure::InProgress);
    }
    // `--quiet`: HEAD 未指向分支时不输出任何内容，只以非零状态退出。
    let branch = match git.ok(&["symbolic-ref", "--quiet", "--short", "HEAD"]) {
        Err(Failure::Git(error)) if error.is_empty() => return Err(Failure::Detached),
        other => other?,
    };
    let branch = branch.trim();
    if branch.is_empty() {
        return Err(Failure::Detached);
    }

    let status = git.ok(&["status", "--porcelain"])?;
    let had_changes = !status.trim().is_empty();
    if had_changes {
        if !git.succeeds(&["var", "GIT_COMMITTER_IDENT"]) {
            return Err(Failure::Identity);
        }
        git.ok(&["add", "-A"])?;
        git.ok(&["commit", "--quiet", "-m", COMMIT_MESSAGE])?;
    }

    if git.succeeds(&["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"]) {
        git.pull(&[])?;
        git.ok(&["push"])?;
    } else if let Some(remote) = git.default_remote() {
        if git.succeeds(&["ls-remote", "--exit-code", "--heads", &remote, branch]) {
            git.pull(&[&remote, branch])?;
        }
        git.ok(&["push", "--set-upstream", &remote, branch])?;
    } else {
        return Ok(if had_changes {
            Outcome::CommittedLocal
        } else {
            Outcome::Clean
        });
    }
    Ok(if had_changes {
        Outcome::Pushed
    } else {
        Outcome::Synced
    })
}

struct Git<'a> {
    root: &'a Path,
    /// 需要替换的 SSH 命令；用户自己配置了 SSH 命令时为 `None`。
    ssh: Option<&'static str>,
}

impl<'a> Git<'a> {
    fn new(root: &'a Path) -> Self {
        let mut git = Self { root, ssh: None };
        let custom = ["GIT_SSH_COMMAND", "GIT_SSH"]
            .iter()
            .any(|name| std::env::var_os(name).is_some())
            || git.succeeds(&["config", "core.sshCommand"]);
        if !custom {
            git.ssh = Some("ssh -o BatchMode=yes");
        }
        git
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new("git");
        command
            .arg("-C")
            .arg(self.root)
            .args(args)
            .env("GIT_TERMINAL_PROMPT", "0")
            .stdin(std::process::Stdio::null());
        if let Some(ssh) = self.ssh {
            command.env("GIT_SSH_COMMAND", ssh);
        }
        command
    }

    fn succeeds(&self, args: &[&str]) -> bool {
        self.command(args)
            .output()
            .is_ok_and(|o| o.status.success())
    }

    fn ok(&self, args: &[&str]) -> Result<String, Failure> {
        let out = self
            .command(args)
            .output()
            .map_err(|e| Failure::Git(format!("Failed to invoke git: {e}")))?;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_owned();
            let stdout = String::from_utf8_lossy(&out.stdout).trim().to_owned();
            return Err(Failure::Git(if stderr.is_empty() {
                stdout
            } else {
                stderr
            }));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    /// 变基拉取；失败后停在变基中途时撤销变基，报告冲突。
    fn pull(&self, from: &[&str]) -> Result<(), Failure> {
        let mut args = vec!["pull", "--rebase", "--autostash", "--no-edit"];
        args.extend_from_slice(from);
        match self.ok(&args) {
            Ok(_) => Ok(()),
            Err(error) => {
                if self.in_progress() {
                    let _ = self.ok(&["rebase", "--abort"]);
                    return Err(Failure::Conflict);
                }
                Err(error)
            }
        }
    }

    /// 仓库是否停在未完成的变基、合并、拣选或还原中。
    fn in_progress(&self) -> bool {
        [
            "rebase-merge",
            "rebase-apply",
            "MERGE_HEAD",
            "CHERRY_PICK_HEAD",
            "REVERT_HEAD",
        ]
        .iter()
        .any(|name| {
            self.ok(&["rev-parse", "--git-path", name])
                .is_ok_and(|path| plinth_backend::fs::exists(self.root.join(path.trim())))
        })
    }

    fn default_remote(&self) -> Option<String> {
        let remotes = self.ok(&["remote"]).ok()?;
        let remotes: Vec<&str> = remotes
            .lines()
            .map(str::trim)
            .filter(|r| !r.is_empty())
            .collect();
        if remotes.contains(&"origin") {
            return Some("origin".to_owned());
        }
        match remotes.as_slice() {
            [only] => Some((*only).to_owned()),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;
