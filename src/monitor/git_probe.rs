//! 轻量只读 Git 摘要探测：强制 UTF-8 与防锁参数，在 Windows 下隐藏黑框并带超时保护。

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
            parse_porcelain_v2(&text)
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

    if summary.detached_head && summary.branch.is_none() {
        summary.branch = head_oid;
    }

    summary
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
        assert_eq!(s.ahead, 3);
        assert_eq!(s.behind, 2);
        assert_eq!(s.staged, 3);
        assert_eq!(s.unstaged, 2);
        assert_eq!(s.conflicts, 1);
        assert_eq!(s.untracked, 1);
        assert_eq!(s.total_dirty(), 7);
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
    }
}
