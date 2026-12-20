//! 目录树异步 Git 状态角标映射：解析文件级修改态并向上冒泡到所有祖先文件夹节点。

use std::collections::HashMap;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

/// 单个文件或聚合目录的 Git 状态分级
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitFileStatus {
    Conflicted,
    Modified,
    Deleted,
    Renamed,
    Added,
    Untracked,
}

impl GitFileStatus {
    pub fn badge_char(self) -> &'static str {
        match self {
            Self::Conflicted => "!",
            Self::Modified => "M",
            Self::Deleted => "D",
            Self::Renamed => "R",
            Self::Added => "A",
            Self::Untracked => "U",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Conflicted => "冲突",
            Self::Modified => "已修改",
            Self::Deleted => "已删除",
            Self::Renamed => "已重命名",
            Self::Added => "新增暂存",
            Self::Untracked => "未跟踪",
        }
    }

    /// 冒泡优先级：冲突 > 修改 > 删除 > 重命名 > 新增 > 未跟踪
    pub fn priority(self) -> u8 {
        match self {
            Self::Conflicted => 6,
            Self::Modified => 5,
            Self::Deleted => 4,
            Self::Renamed => 3,
            Self::Added => 2,
            Self::Untracked => 1,
        }
    }
}

/// 项目目录树 Git 状态表（key 统一为 `/` 分隔相对路径）
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GitFileBadgeMap {
    pub is_repo: bool,
    pub file_statuses: HashMap<String, GitFileStatus>,
    pub dir_statuses: HashMap<String, GitFileStatus>,
}

impl GitFileBadgeMap {
    pub fn status_for(&self, rel_path: &str, is_dir: bool) -> Option<GitFileStatus> {
        if is_dir {
            self.dir_statuses.get(rel_path).copied()
        } else {
            self.file_statuses.get(rel_path).copied()
        }
    }
}

/// 轻量只读采集目录树 Git 状态角标（非 Git 目录直接返回空表零开销）
pub fn collect_git_badge_map(root: &Path) -> GitFileBadgeMap {
    if !root.is_dir() || !root.join(".git").exists() {
        return GitFileBadgeMap::default();
    }

    let mut cmd = Command::new("git");
    cmd.args([
        "--no-optional-locks",
        "-c",
        "core.quotePath=false",
        "status",
        "--porcelain=v1",
        "-uall",
    ])
    .current_dir(root)
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::null());

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }

    let Ok(mut child) = cmd.spawn() else {
        return GitFileBadgeMap {
            is_repo: true,
            ..Default::default()
        };
    };

    let stdout_handle = child.stdout.take().map(|mut pipe| {
        thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = pipe.read_to_end(&mut buf);
            buf
        })
    });

    let start = Instant::now();
    let timeout = Duration::from_secs(5);
    let ok = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None) => {
                if start.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    break false;
                }
                thread::sleep(Duration::from_millis(15));
            }
            Err(_) => break false,
        }
    };

    let bytes = stdout_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();
    if !ok {
        return GitFileBadgeMap {
            is_repo: true,
            ..Default::default()
        };
    }

    let output = String::from_utf8_lossy(&bytes);
    parse_porcelain_v1_badges(&output)
}

/// 解析 `git status --porcelain=v1 -uall` 并自动把文件状态冒泡到所有祖先文件夹
pub fn parse_porcelain_v1_badges(output: &str) -> GitFileBadgeMap {
    let mut map = GitFileBadgeMap {
        is_repo: true,
        file_statuses: HashMap::new(),
        dir_statuses: HashMap::new(),
    };

    for raw_line in output.lines() {
        let line = raw_line.trim_end_matches('\r');
        if line.len() < 4 {
            continue;
        }
        let xy = &line[0..2];
        let mut path_part = line[3..].trim();
        // 重命名格式：`old/path -> new/path`
        if let Some((_, new_part)) = path_part.split_once(" -> ") {
            path_part = new_part.trim();
        }
        let rel = path_part
            .trim_matches('"')
            .replace('\\', "/")
            .trim_end_matches('/')
            .to_string();
        if rel.is_empty() {
            continue;
        }

        let status = classify_porcelain_xy(xy);
        map.file_statuses.insert(rel.clone(), status);

        // 向上冒泡到每一层祖先目录，保留最高优先级状态
        let mut cursor = rel.as_str();
        while let Some((parent, _)) = cursor.rsplit_once('/') {
            if parent.is_empty() {
                break;
            }
            map.dir_statuses
                .entry(parent.to_string())
                .and_modify(|existing| {
                    if status.priority() > existing.priority() {
                        *existing = status;
                    }
                })
                .or_insert(status);
            cursor = parent;
        }
    }

    map
}

fn classify_porcelain_xy(xy: &str) -> GitFileStatus {
    let bytes = xy.as_bytes();
    let x = bytes.first().copied().unwrap_or(b' ');
    let y = bytes.get(1).copied().unwrap_or(b' ');

    if x == b'U' || y == b'U' || (x == b'A' && y == b'A') || (x == b'D' && y == b'D') {
        GitFileStatus::Conflicted
    } else if x == b'?' && y == b'?' {
        GitFileStatus::Untracked
    } else if x == b'R' || y == b'R' {
        GitFileStatus::Renamed
    } else if x == b'D' || y == b'D' {
        GitFileStatus::Deleted
    } else if x == b'A' && y == b' ' {
        GitFileStatus::Added
    } else {
        GitFileStatus::Modified
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_file_badges_and_bubbles_highest_priority_to_ancestors() {
        let sample = concat!(
            " M src/ui/sidebar.rs\n",
            "?? src/files/new_mod.rs\n",
            "UU src/ui/conflict.rs\n",
            "A  docs/中文说明.md\n",
            "R  old.rs -> src/renamed.rs\n",
        );
        let badges = parse_porcelain_v1_badges(sample);
        assert_eq!(
            badges.status_for("src/ui/sidebar.rs", false),
            Some(GitFileStatus::Modified)
        );
        assert_eq!(
            badges.status_for("src/files/new_mod.rs", false),
            Some(GitFileStatus::Untracked)
        );
        assert_eq!(
            badges.status_for("docs/中文说明.md", false),
            Some(GitFileStatus::Added)
        );
        assert_eq!(
            badges.status_for("src/renamed.rs", false),
            Some(GitFileStatus::Renamed)
        );
        // 冒泡结果：src/ui 同时有 Modified 和 Conflicted，冲突优先级更高
        assert_eq!(
            badges.status_for("src/ui", true),
            Some(GitFileStatus::Conflicted)
        );
        assert_eq!(
            badges.status_for("src", true),
            Some(GitFileStatus::Conflicted)
        );
        assert_eq!(
            badges.status_for("src/files", true),
            Some(GitFileStatus::Untracked)
        );
        assert_eq!(badges.status_for("docs", true), Some(GitFileStatus::Added));
    }
}
