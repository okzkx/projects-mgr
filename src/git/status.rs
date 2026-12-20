//! `git status --porcelain=v2 --branch -z -uall` 完整解析与工作区变更分组模型。

use std::collections::HashMap;
use std::path::Path;

use anyhow::Result;

use crate::git::runner::{GitRunOptions, is_git_repo, run_git_raw, run_git_text};

/// 本地变更分组类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GitChangeGroup {
    Conflicted,
    Staged,
    Unstaged,
    Untracked,
}

impl GitChangeGroup {
    pub fn label(self) -> &'static str {
        match self {
            Self::Conflicted => "合并冲突",
            Self::Staged => "已暂存",
            Self::Unstaged => "未暂存",
            Self::Untracked => "未跟踪",
        }
    }
}

/// 单条本地文件变更记录
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitChangeEntry {
    pub path: String,
    pub orig_path: Option<String>,
    pub xy: [char; 2],
    pub group: GitChangeGroup,
    pub kind_label: &'static str,
    pub additions: Option<usize>,
    pub deletions: Option<usize>,
}

/// 仓库完整工作区状态快照
#[derive(Debug, Clone, Default)]
pub struct GitWorkingStatus {
    pub is_repo: bool,
    pub branch: Option<String>,
    pub detached_head: bool,
    pub head_oid: Option<String>,
    pub upstream: Option<String>,
    pub ahead: usize,
    pub behind: usize,
    pub conflicted: Vec<GitChangeEntry>,
    pub staged: Vec<GitChangeEntry>,
    pub unstaged: Vec<GitChangeEntry>,
    pub untracked: Vec<GitChangeEntry>,
    pub last_commit_message: Option<String>,
}

impl GitWorkingStatus {
    pub fn display_branch(&self) -> String {
        if let Some(b) = self.branch.as_deref() {
            if self.detached_head {
                format!("游离@{b}")
            } else {
                b.to_string()
            }
        } else if let Some(oid) = self.head_oid.as_deref() {
            format!("游离@{oid}")
        } else {
            "未提交分支".to_string()
        }
    }

    pub fn total_changes(&self) -> usize {
        self.conflicted.len() + self.staged.len() + self.unstaged.len() + self.untracked.len()
    }
}

/// 查询仓库完整工作区状态（包含分组文件、行数增删统计与最近一条提交正文供 Amend 预填）。
pub fn get_working_status(repo_dir: &Path) -> Result<GitWorkingStatus> {
    if !is_git_repo(repo_dir) {
        return Ok(GitWorkingStatus {
            is_repo: false,
            ..Default::default()
        });
    }

    let raw = run_git_raw(
        repo_dir,
        &["status", "--porcelain=v2", "--branch", "-z", "-uall"],
        GitRunOptions::read_only(),
    )?;
    if !raw.success() {
        anyhow::bail!("读取 Git 状态失败：{}", raw.stderr_string());
    }

    let mut status = parse_porcelain_v2_z(&raw.stdout);

    // 补充已暂存与未暂存文件的 +N/-M 行数统计
    if !status.staged.is_empty()
        && let Ok(out) = run_git_raw(
            repo_dir,
            &["diff", "--cached", "--numstat", "-z"],
            GitRunOptions::read_only(),
        )
        && out.success()
    {
        let stats = parse_numstat_z(&out.stdout);
        for entry in &mut status.staged {
            if let Some(&(add, del)) = stats.get(&entry.path) {
                entry.additions = Some(add);
                entry.deletions = Some(del);
            }
        }
    }

    if !status.unstaged.is_empty()
        && let Ok(out) = run_git_raw(
            repo_dir,
            &["diff", "--numstat", "-z"],
            GitRunOptions::read_only(),
        )
        && out.success()
    {
        let stats = parse_numstat_z(&out.stdout);
        for entry in &mut status.unstaged {
            if let Some(&(add, del)) = stats.get(&entry.path) {
                entry.additions = Some(add);
                entry.deletions = Some(del);
            }
        }
    }

    // 读取最近一次提交完整消息（未有首次提交时静默忽略）
    if let Ok(msg) = run_git_text(repo_dir, &["log", "-1", "--pretty=%B"], true) {
        let trimmed = msg.trim_end_matches(['\r', '\n']).to_string();
        if !trimmed.is_empty() {
            status.last_commit_message = Some(trimmed);
        }
    }

    Ok(status)
}

/// 解析 `git status --porcelain=v2 --branch -z -uall` 的 NUL 分隔字节流。
pub fn parse_porcelain_v2_z(bytes: &[u8]) -> GitWorkingStatus {
    let mut status = GitWorkingStatus {
        is_repo: true,
        ..Default::default()
    };

    let tokens: Vec<&[u8]> = bytes.split(|&b| b == 0).collect();
    let mut i = 0;

    while i < tokens.len() {
        let raw = tokens[i];
        i += 1;
        if raw.is_empty() {
            continue;
        }
        let line = String::from_utf8_lossy(raw);
        let line = line.as_ref();

        if let Some(rest) = line.strip_prefix("# branch.oid ") {
            let oid = rest.trim();
            if oid != "(initial)" && !oid.is_empty() {
                status.head_oid = Some(oid.chars().take(7).collect());
            }
        } else if let Some(rest) = line.strip_prefix("# branch.head ") {
            let head = rest.trim();
            if head == "(detached)" {
                status.detached_head = true;
            } else if !head.is_empty() {
                status.branch = Some(head.to_string());
            }
        } else if let Some(rest) = line.strip_prefix("# branch.upstream ") {
            let up = rest.trim();
            if !up.is_empty() {
                status.upstream = Some(up.to_string());
            }
        } else if let Some(rest) = line.strip_prefix("# branch.ab ") {
            for part in rest.split_whitespace() {
                if let Some(a) = part.strip_prefix('+') {
                    status.ahead = a.parse().unwrap_or(0);
                } else if let Some(b) = part.strip_prefix('-') {
                    status.behind = b.parse().unwrap_or(0);
                }
            }
        } else if let Some(rest) = line.strip_prefix("1 ") {
            // `1 XY sub mH mI mW hH hI <path>` -> 8 个空格分隔字段，第 8 个起为完整路径（可含空格）
            if let Some((xy, path)) = parse_v2_entry_fields(rest, 7) {
                push_xy_entries(&mut status, xy, path, None);
            }
        } else if let Some(rest) = line.strip_prefix("2 ") {
            // `2 XY sub mH mI mW hH hI Xscore <path>\0<origPath>\0`
            let orig_path = if i < tokens.len() {
                let p = String::from_utf8_lossy(tokens[i]).to_string();
                i += 1;
                if p.is_empty() { None } else { Some(p) }
            } else {
                None
            };
            if let Some((xy, path)) = parse_v2_entry_fields(rest, 8) {
                push_xy_entries(&mut status, xy, path, orig_path);
            }
        } else if let Some(rest) = line.strip_prefix("u ") {
            // `u XY sub m1 m2 m3 mW h1 h2 h3 <path>` -> 10 个固定字段后是路径
            if let Some((xy, path)) = parse_v2_entry_fields(rest, 9) {
                status.conflicted.push(GitChangeEntry {
                    path,
                    orig_path: None,
                    xy,
                    group: GitChangeGroup::Conflicted,
                    kind_label: "U",
                    additions: None,
                    deletions: None,
                });
            }
        } else if let Some(path) = line.strip_prefix("? ")
            && !path.is_empty()
        {
            status.untracked.push(GitChangeEntry {
                path: path.to_string(),
                orig_path: None,
                xy: ['?', '?'],
                group: GitChangeGroup::Untracked,
                kind_label: "?",
                additions: None,
                deletions: None,
            });
        }
    }

    if status.detached_head && status.branch.is_none() {
        status.branch = status.head_oid.clone();
    }

    status.conflicted.sort_by(|a, b| a.path.cmp(&b.path));
    status.staged.sort_by(|a, b| a.path.cmp(&b.path));
    status.unstaged.sort_by(|a, b| a.path.cmp(&b.path));
    status.untracked.sort_by(|a, b| a.path.cmp(&b.path));
    status
}

fn parse_v2_entry_fields(rest: &str, spaces_before_path: usize) -> Option<([char; 2], String)> {
    let mut chars = rest.chars();
    let x = chars.next()?;
    let y = chars.next()?;
    let mut seen_spaces = 0usize;
    let mut path_start: Option<usize> = None;
    for (byte_idx, ch) in rest.char_indices() {
        if ch == ' ' {
            seen_spaces += 1;
            if seen_spaces == spaces_before_path {
                path_start = Some(byte_idx + 1);
                break;
            }
        }
    }
    let start = path_start?;
    let path = rest[start..].to_string();
    if path.is_empty() {
        return None;
    }
    Some(([x, y], path))
}

fn push_xy_entries(
    status: &mut GitWorkingStatus,
    xy: [char; 2],
    path: String,
    orig_path: Option<String>,
) {
    let [x, y] = xy;
    if x != '.' {
        status.staged.push(GitChangeEntry {
            path: path.clone(),
            orig_path: orig_path.clone(),
            xy,
            group: GitChangeGroup::Staged,
            kind_label: status_char_label(x),
            additions: None,
            deletions: None,
        });
    }
    if y != '.' {
        status.unstaged.push(GitChangeEntry {
            path,
            orig_path,
            xy,
            group: GitChangeGroup::Unstaged,
            kind_label: status_char_label(y),
            additions: None,
            deletions: None,
        });
    }
}

fn status_char_label(c: char) -> &'static str {
    match c {
        'M' => "M",
        'A' => "A",
        'D' => "D",
        'R' => "R",
        'C' => "C",
        'T' => "T",
        'U' => "U",
        '?' => "?",
        _ => "M",
    }
}

fn parse_numstat_z(bytes: &[u8]) -> HashMap<String, (usize, usize)> {
    let mut map = HashMap::new();
    let tokens: Vec<&[u8]> = bytes.split(|&b| b == 0).collect();
    let mut i = 0;
    while i < tokens.len() {
        let raw = tokens[i];
        i += 1;
        if raw.is_empty() {
            continue;
        }
        let s = String::from_utf8_lossy(raw);
        let mut parts = s.splitn(3, '\t');
        let Some(add_s) = parts.next() else { continue };
        let Some(del_s) = parts.next() else { continue };
        let Some(path_part) = parts.next() else {
            continue;
        };
        let add = add_s.parse::<usize>().unwrap_or(0);
        let del = del_s.parse::<usize>().unwrap_or(0);

        // 重命名时 `git diff --numstat -z` 格式为 `<add>\t<del>\t\0<old>\0<new>\0`
        let path = if path_part.is_empty() {
            // 跳过 old path，取 new path
            i += 1;
            let next = tokens
                .get(i)
                .map(|b| String::from_utf8_lossy(b).to_string())
                .unwrap_or_default();
            i += 1;
            next
        } else {
            path_part.to_string()
        };
        if !path.is_empty() {
            map.insert(path, (add, del));
        }
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn parses_porcelain_v2_z_chinese_spaces_renames_and_conflicts() {
        let mut payload = Vec::new();
        let records: &[&str] = &[
            "# branch.oid 1234567890abcdef1234567890abcdef12345678",
            "# branch.head step/3.1",
            "# branch.upstream origin/step/3.1",
            "# branch.ab +2 -1",
            "1 MM N... 100644 100644 100644 aaa bbb src/中文 路径/app.rs",
            "2 R. N... 100644 100644 100644 aaa bbb R100 docs/新名称.md",
            "docs/旧名称.md",
            "u UU N... 100644 100644 100644 100644 a b c conflict file.txt",
            "? untracked 中文.txt",
        ];
        for r in records {
            payload.extend_from_slice(r.as_bytes());
            payload.push(0);
        }

        let st = parse_porcelain_v2_z(&payload);
        assert!(st.is_repo);
        assert_eq!(st.branch.as_deref(), Some("step/3.1"));
        assert_eq!(st.upstream.as_deref(), Some("origin/step/3.1"));
        assert_eq!(st.ahead, 2);
        assert_eq!(st.behind, 1);

        // MM 同时进入 staged 与 unstaged
        assert_eq!(st.staged.len(), 2);
        assert!(st.staged.iter().any(|e| e.path == "src/中文 路径/app.rs"));
        let renamed = st
            .staged
            .iter()
            .find(|e| e.path == "docs/新名称.md")
            .unwrap();
        assert_eq!(renamed.orig_path.as_deref(), Some("docs/旧名称.md"));
        assert_eq!(renamed.kind_label, "R");

        assert_eq!(st.unstaged.len(), 1);
        assert_eq!(st.unstaged[0].path, "src/中文 路径/app.rs");

        assert_eq!(st.conflicted.len(), 1);
        assert_eq!(st.conflicted[0].path, "conflict file.txt");

        assert_eq!(st.untracked.len(), 1);
        assert_eq!(st.untracked[0].path, "untracked 中文.txt");
    }

    #[test]
    fn get_working_status_handles_non_git_and_real_repo() {
        let non_git = tempdir().unwrap();
        let st = get_working_status(non_git.path()).unwrap();
        assert!(!st.is_repo);

        let repo = tempdir().unwrap();
        let root = repo.path();
        run_git_text(root, &["init"], false).unwrap();
        run_git_text(root, &["config", "user.email", "t@example.com"], false).unwrap();
        run_git_text(root, &["config", "user.name", "Tester"], false).unwrap();

        fs::write(root.join("说明.md"), "第一行\n").unwrap();
        run_git_text(root, &["add", "说明.md"], false).unwrap();
        run_git_text(root, &["commit", "-m", "初始提交"], false).unwrap();

        fs::write(root.join("说明.md"), "第一行\n新增第二行\n").unwrap();
        fs::write(root.join("未跟踪 文件.txt"), "hello\n").unwrap();

        let status = get_working_status(root).unwrap();
        assert!(status.is_repo);
        assert_eq!(status.unstaged.len(), 1);
        assert_eq!(status.unstaged[0].path, "说明.md");
        assert_eq!(status.unstaged[0].additions, Some(1));
        assert_eq!(status.untracked.len(), 1);
        assert_eq!(status.untracked[0].path, "未跟踪 文件.txt");
        assert_eq!(status.last_commit_message.as_deref(), Some("初始提交"));
    }
}
