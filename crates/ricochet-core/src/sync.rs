//! Team sharing through Git.
//!
//! A workspace is a normal Git repo, usually on GitHub. Ricochet runs the
//! `git` command you already have, so it uses your existing sign-in (SSH key
//! or credential helper) and never stores a token itself.
//!
//! The app checks the remote every few seconds. When a teammate pushes, their
//! change shows up in the activity feed and, if you have nothing that would
//! clash, is pulled in straight away. Your own saves are committed and pushed
//! with one click, or on every save if auto-push is on.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{bail, Context, Result};

/// One commit, as shown in the activity feed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Commit {
    pub hash: String,
    pub author: String,
    pub when: String,
    pub subject: String,
    pub files: Vec<String>,
}

/// A local change not yet shared.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    /// Short state: "M" modified, "A" added, "D" deleted, "?" new, "U" conflict.
    pub state: String,
    pub path: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    pub is_repo: bool,
    pub branch: Option<String>,
    pub upstream: Option<String>,
    pub has_remote: bool,
    pub ahead: u32,
    pub behind: u32,
    pub changes: Vec<Change>,
}

impl Status {
    pub fn has_conflicts(&self) -> bool {
        self.changes.iter().any(|c| c.state == "U")
    }

    /// One short line for the status bar.
    pub fn summary(&self) -> String {
        if !self.is_repo {
            return "Not shared yet".into();
        }
        if self.has_conflicts() {
            return "Conflict: needs fixing".into();
        }
        if !self.has_remote {
            return "Local only: no remote".into();
        }
        match (self.changes.len(), self.ahead, self.behind) {
            (0, 0, 0) => "Up to date".into(),
            (c, a, b) => {
                let mut parts = Vec::new();
                if c > 0 {
                    parts.push(format!("{c} not shared yet"));
                }
                if a > 0 {
                    parts.push(format!("{a} to push"));
                }
                if b > 0 {
                    parts.push(format!("{b} new from team"));
                }
                parts.join(" · ")
            }
        }
    }
}

/// What a sync did, for the activity feed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SyncOutcome {
    pub committed: bool,
    pub pulled: Vec<Commit>,
    pub pushed: bool,
}

fn git(dir: &Path, args: &[&str]) -> Result<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_ALL", "C")
        .output()
        .context("Couldn't run git. Is Git installed?")?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let err = if err.is_empty() {
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        } else {
            err
        };
        bail!("{}", friendly(&err));
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

fn friendly(err: &str) -> String {
    let lower = err.to_lowercase();
    if lower.contains("please tell me who you are") || lower.contains("empty ident") {
        "Tell Git your name first: run git config --global user.name \"Your Name\" and git config --global user.email you@example.com".into()
    } else if lower.contains("could not read username")
        || lower.contains("authentication failed")
        || lower.contains("permission denied (publickey)")
    {
        "Git couldn't sign in to the remote. Sign in once with `git push` in a terminal (or set up an SSH key), then try again.".into()
    } else if lower.contains("could not resolve host") {
        "No internet connection to the remote".into()
    } else if lower.contains("repository not found") {
        "The remote repository wasn't found, or you don't have access to it".into()
    } else {
        err.lines().last().unwrap_or(err).to_string()
    }
}

pub fn is_repo(dir: &Path) -> bool {
    git(dir, &["rev-parse", "--is-inside-work-tree"])
        .map(|s| s.trim() == "true")
        .unwrap_or(false)
}

pub fn status(dir: &Path) -> Status {
    let Ok(out) = git(
        dir,
        &[
            "status",
            "--porcelain=v2",
            "--branch",
            "--untracked-files=all",
        ],
    ) else {
        return Status::default();
    };
    let mut st = Status {
        is_repo: true,
        ..Default::default()
    };
    for line in out.lines() {
        if let Some(b) = line.strip_prefix("# branch.head ") {
            st.branch = (b != "(detached)").then(|| b.to_string());
        } else if let Some(u) = line.strip_prefix("# branch.upstream ") {
            st.upstream = Some(u.to_string());
        } else if let Some(ab) = line.strip_prefix("# branch.ab ") {
            for part in ab.split_whitespace() {
                if let Some(a) = part.strip_prefix('+') {
                    st.ahead = a.parse().unwrap_or(0);
                } else if let Some(b) = part.strip_prefix('-') {
                    st.behind = b.parse().unwrap_or(0);
                }
            }
        } else if let Some(rest) = line.strip_prefix("1 ") {
            let xy = &rest[..2];
            let path = rest.splitn(8, ' ').nth(7).unwrap_or("").to_string();
            st.changes.push(Change {
                state: state_of(xy),
                path,
            });
        } else if let Some(rest) = line.strip_prefix("2 ") {
            let path = rest
                .splitn(9, ' ')
                .nth(8)
                .unwrap_or("")
                .split('\t')
                .next()
                .unwrap_or("")
                .to_string();
            st.changes.push(Change {
                state: "R".into(),
                path,
            });
        } else if let Some(rest) = line.strip_prefix("u ") {
            let path = rest.splitn(10, ' ').nth(9).unwrap_or("").to_string();
            st.changes.push(Change {
                state: "U".into(),
                path,
            });
        } else if let Some(path) = line.strip_prefix("? ") {
            st.changes.push(Change {
                state: "?".into(),
                path: path.to_string(),
            });
        }
    }
    st.has_remote = git(dir, &["remote"])
        .map(|r| !r.trim().is_empty())
        .unwrap_or(false);
    st
}

fn state_of(xy: &str) -> String {
    let c = xy.chars().find(|c| *c != '.').unwrap_or('M');
    c.to_string()
}

/// Ask the remote for news. Quiet and cheap; safe to call on a timer.
pub fn fetch(dir: &Path) -> Result<()> {
    git(dir, &["fetch", "--quiet", "--prune"]).map(|_| ())
}

fn parse_log(out: &str) -> Vec<Commit> {
    let mut commits = Vec::new();
    for block in out.split('\u{1e}').map(str::trim).filter(|b| !b.is_empty()) {
        let mut lines = block.lines();
        let Some(head) = lines.next() else { continue };
        let f: Vec<&str> = head.split('\u{1f}').collect();
        if f.len() < 4 {
            continue;
        }
        commits.push(Commit {
            hash: f[0].into(),
            author: f[1].into(),
            when: f[2].into(),
            subject: f[3].into(),
            files: lines
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(str::to_string)
                .collect(),
        });
    }
    commits
}

const LOG_FORMAT: &str = "--pretty=format:%x1e%h%x1f%an%x1f%ar%x1f%s";

/// Commits on the remote that you don't have yet.
pub fn incoming(dir: &Path) -> Vec<Commit> {
    git(
        dir,
        &["log", "HEAD..@{upstream}", LOG_FORMAT, "--name-only"],
    )
    .map(|o| parse_log(&o))
    .unwrap_or_default()
}

/// The latest commits, newest first.
pub fn recent(dir: &Path, n: usize) -> Vec<Commit> {
    let n = format!("-{n}");
    git(dir, &["log", &n, LOG_FORMAT, "--name-only"])
        .map(|o| parse_log(&o))
        .unwrap_or_default()
}

/// Who last changed a file, and when ("Asha", "5 minutes ago").
pub fn last_edit(dir: &Path, file: &Path) -> Option<(String, String)> {
    let rel = file.strip_prefix(dir).unwrap_or(file);
    let out = git(
        dir,
        &[
            "log",
            "-1",
            "--pretty=format:%an%x1f%ar",
            "--",
            &rel.to_string_lossy(),
        ],
    )
    .ok()?;
    let (a, w) = out.trim().split_once('\u{1f}')?;
    Some((a.to_string(), w.to_string()))
}

/// Commit everything with a message. Returns false when there was nothing to commit.
pub fn commit_all(dir: &Path, message: &str) -> Result<bool> {
    git(dir, &["add", "-A"])?;
    if git(dir, &["diff", "--cached", "--quiet"]).is_ok() {
        return Ok(false);
    }
    let msg = if message.trim().is_empty() {
        "Update requests"
    } else {
        message.trim()
    };
    git(dir, &["commit", "--quiet", "-m", msg])?;
    Ok(true)
}

/// Bring in teammates' commits. Local edits are set aside and put back.
/// On a clash nothing is left half-done: the pull is undone and an error names the files.
pub fn pull(dir: &Path) -> Result<Vec<Commit>> {
    let st = status(dir);
    if st.upstream.is_none() {
        return Ok(Vec::new());
    }
    let incoming = incoming(dir);
    if incoming.is_empty() {
        return Ok(Vec::new());
    }
    if let Err(e) = git(dir, &["pull", "--rebase", "--autostash", "--quiet"]) {
        let conflicted: Vec<String> = status(dir)
            .changes
            .into_iter()
            .filter(|c| c.state == "U")
            .map(|c| c.path)
            .collect();
        let _ = git(dir, &["rebase", "--abort"]);
        let _ = git(dir, &["stash", "pop"]);
        if !conflicted.is_empty() {
            bail!("You and a teammate both changed {}. Your version is kept; open the file to merge by hand.", conflicted.join(", "));
        }
        return Err(e);
    }
    Ok(incoming)
}

/// Push your commits. Sets the upstream on the first push of a branch.
pub fn push(dir: &Path) -> Result<()> {
    let st = status(dir);
    if !st.has_remote {
        bail!("This workspace has no remote yet. Add your GitHub repo's URL first.");
    }
    if st.upstream.is_some() {
        git(dir, &["push", "--quiet"])?;
    } else {
        git(dir, &["push", "--quiet", "-u", "origin", "HEAD"])?;
    }
    Ok(())
}

/// The whole round trip: commit local work, pull teammates' work, push.
pub fn sync(dir: &Path, message: &str) -> Result<SyncOutcome> {
    let mut out = SyncOutcome {
        committed: commit_all(dir, message)?,
        ..Default::default()
    };
    let st = status(dir);
    if !st.has_remote {
        return Ok(out);
    }
    if st.upstream.is_some() {
        fetch(dir)?;
        out.pulled = pull(dir)?;
    }
    let st = status(dir);
    if st.ahead > 0 || st.upstream.is_none() {
        push(dir)?;
        out.pushed = true;
    }
    Ok(out)
}

/// Make the workspace a Git repo (first commit included).
pub fn init(dir: &Path) -> Result<()> {
    if !is_repo(dir) {
        git(dir, &["init", "--quiet", "-b", "main"])?;
    }
    commit_all(dir, "Start Ricochet workspace")?;
    Ok(())
}

/// Point the workspace at a remote such as `git@github.com:team/api.git`.
pub fn set_remote(dir: &Path, url: &str) -> Result<()> {
    let url = url.trim();
    if url.is_empty() {
        bail!("Paste the repo's URL first");
    }
    if git(dir, &["remote", "get-url", "origin"]).is_ok() {
        git(dir, &["remote", "set-url", "origin", url])?;
    } else {
        git(dir, &["remote", "add", "origin", url])?;
    }
    Ok(())
}

pub fn remote_url(dir: &Path) -> Option<String> {
    git(dir, &["remote", "get-url", "origin"])
        .ok()
        .map(|s| s.trim().to_string())
}

/// Join a teammate's workspace by cloning it into `parent/<repo name>`.
pub fn clone(url: &str, parent: &Path) -> Result<PathBuf> {
    let name = url
        .trim()
        .trim_end_matches('/')
        .trim_end_matches(".git")
        .rsplit(['/', ':'])
        .next()
        .unwrap_or("workspace")
        .to_string();
    let target = parent.join(&name);
    if target.exists() {
        bail!("{} already exists", target.display());
    }
    std::fs::create_dir_all(parent)?;
    git(parent, &["clone", "--quiet", url.trim(), &name])?;
    Ok(target)
}

/// A web link for the remote, when it's on GitHub (for "Open on GitHub").
pub fn web_url(dir: &Path) -> Option<String> {
    let url = remote_url(dir)?;
    let path = url
        .strip_prefix("git@github.com:")
        .or_else(|| url.strip_prefix("https://github.com/"))?;
    Some(format!(
        "https://github.com/{}",
        path.trim_end_matches(".git")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sh(dir: &Path, args: &[&str]) {
        git(dir, args).unwrap();
    }

    fn user(dir: &Path, name: &str) {
        sh(dir, &["config", "user.name", name]);
        sh(
            dir,
            &[
                "config",
                "user.email",
                &format!("{}@example.com", name.to_lowercase()),
            ],
        );
    }

    /// Two teammates share a bare "GitHub" repo and see each other's changes.
    #[test]
    fn two_teammates_share_changes() {
        let tmp = tempfile::tempdir().unwrap();
        let hub = tmp.path().join("hub.git");
        std::fs::create_dir_all(&hub).unwrap();
        sh(&hub, &["init", "--quiet", "--bare", "-b", "main"]);

        // Dipendra makes the workspace and pushes it.
        let me = tmp.path().join("me");
        crate::workspace::Workspace::create(&me, "Team API", true).unwrap();
        sh(&me, &["init", "--quiet", "-b", "main"]);
        user(&me, "Dipendra");
        init(&me).unwrap();
        set_remote(&me, hub.to_str().unwrap()).unwrap();
        let out = sync(&me, "").unwrap();
        assert!(out.pushed);
        assert!(status(&me).upstream.is_some());

        // Asha joins by cloning.
        let asha_parent = tmp.path().join("asha");
        let asha = clone(hub.to_str().unwrap(), &asha_parent).unwrap();
        user(&asha, "Asha");
        assert!(asha.join("users/create-user.http").exists());
        // Secrets did not travel.
        assert!(!asha.join("environments/dev.local.env").exists());

        // Asha edits a request and syncs.
        std::fs::write(
            asha.join("users/create-user.http"),
            "# @name Create user\nPOST {{baseUrl}}/post\n\n{\"name\":\"Ravi\"}\n",
        )
        .unwrap();
        let st = status(&asha);
        assert_eq!(st.changes.len(), 1);
        assert_eq!(st.summary(), "1 not shared yet");
        sync(&asha, "Change sample user").unwrap();

        // Dipendra sees it coming, with his own unrelated edit in progress.
        std::fs::write(
            me.join("basics/get-my-ip.http"),
            "# @name Get my IP\nGET {{baseUrl}}/ip?x=1\n",
        )
        .unwrap();
        fetch(&me).unwrap();
        let inc = incoming(&me);
        assert_eq!(inc.len(), 1);
        assert_eq!(inc[0].author, "Asha");
        assert_eq!(inc[0].files, vec!["users/create-user.http".to_string()]);
        assert_eq!(status(&me).behind, 1);
        let pulled = pull(&me).unwrap();
        assert_eq!(pulled.len(), 1);
        assert!(std::fs::read_to_string(me.join("users/create-user.http"))
            .unwrap()
            .contains("Ravi"));
        // His own edit survived the pull.
        assert!(std::fs::read_to_string(me.join("basics/get-my-ip.http"))
            .unwrap()
            .contains("x=1"));
        assert_eq!(
            last_edit(&me, &me.join("users/create-user.http"))
                .unwrap()
                .0,
            "Asha"
        );
    }

    #[test]
    fn conflict_keeps_local_version() {
        let tmp = tempfile::tempdir().unwrap();
        let hub = tmp.path().join("hub.git");
        std::fs::create_dir_all(&hub).unwrap();
        sh(&hub, &["init", "--quiet", "--bare", "-b", "main"]);
        let a = tmp.path().join("a");
        std::fs::create_dir_all(&a).unwrap();
        std::fs::write(a.join("x.http"), "GET /one\n").unwrap();
        sh(&a, &["init", "--quiet", "-b", "main"]);
        user(&a, "A");
        init(&a).unwrap();
        set_remote(&a, hub.to_str().unwrap()).unwrap();
        sync(&a, "").unwrap();
        let b = clone(hub.to_str().unwrap(), &tmp.path().join("bb")).unwrap();
        user(&b, "B");
        std::fs::write(b.join("x.http"), "GET /two\n").unwrap();
        sync(&b, "b").unwrap();
        std::fs::write(a.join("x.http"), "GET /three\n").unwrap();
        commit_all(&a, "a").unwrap();
        fetch(&a).unwrap();
        let err = pull(&a).unwrap_err().to_string();
        assert!(err.contains("x.http"), "{err}");
        // Windows Git may check the file out with CRLF line endings.
        assert_eq!(
            std::fs::read_to_string(a.join("x.http"))
                .unwrap()
                .replace("\r\n", "\n"),
            "GET /three\n"
        );
        assert!(!status(&a).has_conflicts());
    }

    #[test]
    fn github_web_url() {
        let tmp = tempfile::tempdir().unwrap();
        sh(tmp.path(), &["init", "--quiet"]);
        set_remote(tmp.path(), "git@github.com:team/api.git").unwrap();
        assert_eq!(web_url(tmp.path()).unwrap(), "https://github.com/team/api");
    }
}
