//! 轻量只读 Git 摘要探测：强制 UTF-8 与防锁参数，在 Windows 下隐藏黑框并带超时保护。

use std::fs;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::model::GitSummary;

/// 默认单仓库轻量 Git 探测超时时间
pub const DEFAULT_GIT_PROBE_TIMEOUT: Duration = Duration::from_secs(3);

/// 快速探测项目目录的 Git 轻量摘要（非 Git 目录直接返回，不拉起任何子进程）
pub fn probe_git_summary(project_dir: &Path, timeout: Duration) -> GitSummary {
    if !project_dir.is_dir() || !project_dir.join(".git").exists() {
        return GitSummary {
            is_repo: false,
            ..Default::default()
        };
    }

    let mut cmd = Command::new("git");
    cmd.args([
        "--no-optional-locks",
        "-c",
        "core.quotePath=false",
        "status",
        "--porcelain=v2",
        "--branch",
        "-uall",
    ])
    .current_dir(project_dir)
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW：避免在桌面应用中拉起 git.exe 时闪烁黑色命令行窗口
        cmd.creation_flags(0x0800_0000);
    }

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(err) => {
            return GitSummary {
                is_repo: true,
                error: Some(format!("启动 git 失败: {err}")),
                ..Default::default()
            };
        }
    };

    // 独立线程异步排空 stdout/stderr，避免大仓库输出超过管道缓冲导致子进程死锁
    let stdout_handle = child.stdout.take().map(|mut pipe| {
        thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = pipe.read_to_end(&mut buf);
            buf
        })
    });
    let stderr_handle = child.stderr.take().map(|mut pipe| {
        thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = pipe.read_to_end(&mut buf);
            buf
        })
    });

    let start = Instant::now();
    let exit_status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Ok(status),
            Ok(None) => {
                if start.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    break Err("git status 探测超时".to_string());
                }
                thread::sleep(Duration::from_millis(15));
            }
            Err(err) => break Err(format!("等待 git 退出失败: {err}")),
        }
    };

    let stdout_bytes = stdout_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();
    let stderr_bytes = stderr_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();

    match exit_status {
        Ok(status) if status.success() => {
            let text = String::from_utf8_lossy(&stdout_bytes);
            let (mut summary, has_head_commit) = parse_porcelain_v2_with_head_flag(&text);
            if !summary.has_remote {
                summary.has_remote = detect_has_remote(project_dir, timeout);
            }
            if has_head_commit {
                summary.last_commit_at = detect_last_commit_at(project_dir, timeout);
            }
            summary
        }
        Ok(status) => {
            let err_text = String::from_utf8_lossy(&stderr_bytes).trim().to_string();
            GitSummary {
                is_repo: true,
                error: Some(if err_text.is_empty() {
                    format!("git status 返回非零退出码: {status}")
                } else {
                    err_text
                }),
                ..Default::default()
            }
        }
        Err(msg) => GitSummary {
            is_repo: true,
            error: Some(msg),
            ..Default::default()
        },
    }
}

/// 解析 `git status --porcelain=v2 --branch` 输出
pub fn parse_porcelain_v2(output: &str) -> GitSummary {
    parse_porcelain_v2_with_head_flag(output).0
}

fn parse_porcelain_v2_with_head_flag(output: &str) -> (GitSummary, bool) {
    let mut summary = GitSummary {
        is_repo: true,
        ..Default::default()
    };
    let mut head_oid: Option<String> = None;

    for raw_line in output.lines() {
        let line = raw_line.trim_end_matches('\r');
        if let Some(rest) = line.strip_prefix("# branch.oid ") {
            let oid = rest.trim();
            if oid != "(initial)" && !oid.is_empty() {
                head_oid = Some(oid.chars().take(7).collect());
            }
        } else if let Some(rest) = line.strip_prefix("# branch.head ") {
            let head = rest.trim();
            if head == "(detached)" {
                summary.detached_head = true;
            } else if !head.is_empty() {
                summary.branch = Some(head.to_string());
            }
        } else if let Some(rest) = line.strip_prefix("# branch.upstream ") {
            let upstream = rest.trim();
            if !upstream.is_empty() {
                summary.upstream = Some(upstream.to_string());
                summary.has_remote = true;
            }
        } else if let Some(rest) = line.strip_prefix("# branch.ab ") {
            for part in rest.split_whitespace() {
                if let Some(ahead_str) = part.strip_prefix('+') {
                    summary.ahead = ahead_str.parse().unwrap_or(0);
                } else if let Some(behind_str) = part.strip_prefix('-') {
                    summary.behind = behind_str.parse().unwrap_or(0);
                }
            }
        } else if line.starts_with("1 ") || line.starts_with("2 ") {
            // 格式：`1 XY ...` 或 `2 XY ...`，第 2 个 token 为两字符 XY 状态
            if let Some(xy) = line.split_whitespace().nth(1) {
                let mut chars = xy.chars();
                let x = chars.next().unwrap_or('.');
                let y = chars.next().unwrap_or('.');
                if x != '.' {
                    summary.staged += 1;
                }
                if y != '.' {
                    summary.unstaged += 1;
                }
            }
        } else if line.starts_with("u ") {
            summary.conflicts += 1;
        } else if line.starts_with("? ") {
            summary.untracked += 1;
        }
    }

    let has_head_commit = head_oid.is_some();
    if summary.detached_head && summary.branch.is_none() {
        summary.branch = head_oid;
    }

    (summary, has_head_commit)
}

/// 轻量读取 HEAD 最新一次提交的 Unix 秒级时间戳（仅读单笔 commit 对象，带超时与隐藏窗口保护）
fn detect_last_commit_at(project_dir: &Path, timeout: Duration) -> Option<i64> {
    let mut cmd = Command::new("git");
    cmd.args(["--no-optional-locks", "log", "-1", "--format=%ct"])
        .current_dir(project_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }

    let mut child = cmd.spawn().ok()?;
    let stdout_handle = child.stdout.take().map(|mut pipe| {
        thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = pipe.read_to_end(&mut buf);
            buf
        })
    });

    let limit = timeout.min(Duration::from_secs(1));
    let start = Instant::now();
    let ok = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st.success(),
            Ok(None) => {
                if start.elapsed() >= limit {
                    let _ = child.kill();
                    let _ = child.wait();
                    break false;
                }
                thread::sleep(Duration::from_millis(10));
            }
            Err(_) => break false,
        }
    };

    let stdout_bytes = stdout_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();
    if !ok {
        return None;
    }
    String::from_utf8_lossy(&stdout_bytes)
        .trim()
        .parse::<i64>()
        .ok()
        .filter(|&ts| ts > 0)
}

/// 轻量检测仓库是否配置了至少一个远端（优先零子进程读取 `.git/config`，worktree 或含 include 时回退 `git remote`）
fn detect_has_remote(project_dir: &Path, timeout: Duration) -> bool {
    let dot_git = project_dir.join(".git");
    if dot_git.is_dir()
        && let Ok(bytes) = fs::read(dot_git.join("config"))
    {
        let text = String::from_utf8_lossy(&bytes);
        let mut has_include = false;
        for raw_line in text.lines() {
            let trimmed = raw_line.trim();
            if trimmed.len() >= 9 && trimmed[..8].eq_ignore_ascii_case("[remote ") {
                return true;
            }
            if trimmed.len() >= 8 && trimmed[..8].eq_ignore_ascii_case("[include") {
                has_include = true;
            }
        }
        if !has_include {
            return false;
        }
    }

    // 兼容 worktree（.git 为指向 gitdir 的文件）、submodule 或含 includeIf 的配置
    let mut cmd = Command::new("git");
    cmd.args(["--no-optional-locks", "remote"])
        .current_dir(project_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(_) => return false,
    };

    let stdout_handle = child.stdout.take().map(|mut pipe| {
        thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = pipe.read_to_end(&mut buf);
            buf
        })
    });

    let limit = timeout.min(Duration::from_secs(1));
    let start = Instant::now();
    let ok = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st.success(),
            Ok(None) => {
                if start.elapsed() >= limit {
                    let _ = child.kill();
                    let _ = child.wait();
                    break false;
                }
                thread::sleep(Duration::from_millis(10));
            }
            Err(_) => break false,
        }
    };

    let stdout_bytes = stdout_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();
    ok && !String::from_utf8_lossy(&stdout_bytes).trim().is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_porcelain_v2_branch_counts_and_conflicts() {
        let sample = "\
# branch.oid 1234567890abcdef
# branch.head step/1.1
# branch.upstream origin/step/1.1
# branch.ab +3 -2
1 M. N... 100644 100644 100644 aaa bbb src/lib.rs
1 .M N... 100644 100644 100644 aaa bbb src/main.rs
1 MM N... 100644 100644 100644 aaa bbb 文档/说明.md
2 R. N... 100644 100644 100644 aaa bbb R100 new.rs\told.rs
u UU N... 100644 100644 100644 100644 a b c conflict.rs
? untracked_中文.txt
";
        let s = parse_porcelain_v2(sample);
        assert!(s.is_repo);
        assert_eq!(s.branch.as_deref(), Some("step/1.1"));
        assert!(!s.detached_head);
        assert_eq!(s.upstream.as_deref(), Some("origin/step/1.1"));
        assert!(s.has_remote);
        assert_eq!(s.ahead, 3);
        assert_eq!(s.behind, 2);
        assert_eq!(s.staged, 3);
        assert_eq!(s.unstaged, 2);
        assert_eq!(s.conflicts, 1);
        assert_eq!(s.untracked, 1);
        assert_eq!(s.total_dirty(), 7);
        assert!(!s.is_synced_with_remote());
        assert!(s.needs_remote_sync());
    }

    #[test]
    fn parses_detached_head_short_oid() {
        let sample = "\
# branch.oid abcdef1234567890
# branch.head (detached)
";
        let s = parse_porcelain_v2(sample);
        assert!(s.detached_head);
        assert_eq!(s.branch.as_deref(), Some("abcdef1"));
        assert_eq!(s.display_branch(), "游离@abcdef1");
        assert!(!s.has_remote);
        assert!(!s.is_unpublished_branch());
    }

    fn run_git_ok(dir: &Path, args: &[&str]) {
        let mut cmd = Command::new("git");
        cmd.args(args).current_dir(dir);
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        let st = cmd.status().expect("执行 git 测试命令失败");
        assert!(st.success(), "git {:?} 失败", args);
    }

    #[test]
    fn probes_uall_untracked_files_remote_sync_unpublished_and_worktree() {
        let tmp = tempfile::TempDir::new().unwrap();
        let bare = tmp.path().join("remote.git");
        let repo = tmp.path().join("local-repo");
        let wt = tmp.path().join("wt-branch");
        fs::create_dir_all(&bare).unwrap();
        fs::create_dir_all(&repo).unwrap();

        run_git_ok(&bare, &["init", "--bare"]);
        run_git_ok(&repo, &["init", "-b", "main"]);
        run_git_ok(&repo, &["config", "user.email", "tester@example.com"]);
        run_git_ok(&repo, &["config", "user.name", "Tester"]);

        // 0. 刚初始化尚无任何提交的空仓库：last_commit_at 应为 None
        let s_empty = probe_git_summary(&repo, DEFAULT_GIT_PROBE_TIMEOUT);
        assert!(s_empty.is_repo);
        assert!(s_empty.last_commit_at.is_none());

        fs::write(repo.join("README.md"), "init\n").unwrap();
        run_git_ok(&repo, &["add", "README.md"]);
        run_git_ok(&repo, &["commit", "-m", "init"]);

        // 1. 纯本地仓库（无远端）+ 嵌套未跟踪目录内 3 个文件（-uall 必须全部展开计数）
        let nested = repo.join("docs").join("sub");
        fs::create_dir_all(&nested).unwrap();
        fs::write(nested.join("a.md"), "a").unwrap();
        fs::write(nested.join("b.md"), "b").unwrap();
        fs::write(repo.join("docs").join("c.md"), "c").unwrap();

        let s_local = probe_git_summary(&repo, DEFAULT_GIT_PROBE_TIMEOUT);
        assert!(s_local.is_repo);
        assert!(
            s_local.last_commit_at.is_some_and(|ts| ts > 1_000_000_000),
            "已有提交的仓库应采集到有效 Unix 提交时间戳"
        );
        assert!(!s_local.has_remote);
        assert!(s_local.upstream.is_none());
        assert!(!s_local.is_unpublished_branch());
        assert!(!s_local.is_synced_with_remote());
        assert_eq!(s_local.untracked, 3, "-uall 应展开全部 3 个未跟踪文件");
        assert_eq!(s_local.total_dirty(), 3);

        // 清理未跟踪目录并配置远端（尚未推送 → 未发布分支）
        fs::remove_dir_all(repo.join("docs")).unwrap();
        let bare_str = bare.to_string_lossy().to_string();
        run_git_ok(&repo, &["remote", "add", "origin", &bare_str]);

        let s_unpub = probe_git_summary(&repo, DEFAULT_GIT_PROBE_TIMEOUT);
        assert!(s_unpub.has_remote);
        assert!(s_unpub.upstream.is_none());
        assert!(s_unpub.is_unpublished_branch());
        assert!(s_unpub.needs_remote_sync());
        assert!(!s_unpub.is_synced_with_remote());

        // 2. 推送并建立上游 → 工作区干净且与远端完全保持最新
        run_git_ok(&repo, &["push", "-u", "origin", "main"]);
        let s_synced = probe_git_summary(&repo, DEFAULT_GIT_PROBE_TIMEOUT);
        assert!(s_synced.has_remote);
        assert_eq!(s_synced.upstream.as_deref(), Some("origin/main"));
        assert_eq!(s_synced.ahead, 0);
        assert_eq!(s_synced.behind, 0);
        assert!(s_synced.is_synced_with_remote());
        assert!(!s_synced.needs_remote_sync());

        // 3. 本地再提交一笔 → ahead=1，不再是已最新
        fs::write(repo.join("README.md"), "v2\n").unwrap();
        run_git_ok(&repo, &["add", "README.md"]);
        run_git_ok(&repo, &["commit", "-m", "second"]);
        let s_ahead = probe_git_summary(&repo, DEFAULT_GIT_PROBE_TIMEOUT);
        assert_eq!(s_ahead.ahead, 1);
        assert!(s_ahead.needs_remote_sync());
        assert!(!s_ahead.is_synced_with_remote());

        // 4. 在 worktree 上创建未发布分支 → .git 为文件，兜底仍能准确识别 has_remote=true
        let wt_str = wt.to_string_lossy().to_string();
        run_git_ok(&repo, &["worktree", "add", "-b", "step/12.1", &wt_str]);
        let s_wt = probe_git_summary(&wt, DEFAULT_GIT_PROBE_TIMEOUT);
        assert!(s_wt.is_repo);
        assert_eq!(s_wt.branch.as_deref(), Some("step/12.1"));
        assert!(s_wt.has_remote);
        assert!(s_wt.upstream.is_none());
        assert!(s_wt.is_unpublished_branch());
    }
}
