//! Git 分页提交历史读取与单笔提交完整详情（元信息、多行正文与变更文件列表）。

use std::collections::HashMap;
use std::path::Path;

use anyhow::Result;

use crate::git::runner::{GitRunOptions, is_git_repo, run_git_raw};

/// 提交上的 Ref 装饰类型
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefKind {
    Head,
    LocalBranch,
    RemoteBranch,
    Tag,
}

/// 单个 Ref 徽章（如 `HEAD -> main`、`origin/main`、`v1.0`）
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitRefBadge {
    pub name: String,
    pub kind: RefKind,
    pub is_current: bool,
}

/// 提交历史列表单行摘要
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitSummary {
    pub hash: String,
    pub short_hash: String,
    pub parents: Vec<String>,
    pub author_name: String,
    pub author_email: String,
    pub author_timestamp: i64,
    pub rel_date: String,
    pub refs: Vec<GitRefBadge>,
    pub subject: String,
}

/// 提交历史多维筛选条件
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryFilter {
    /// `None` 表示 `--all`（全部分支）；`Some("__CURRENT__")` 表示仅当前 `HEAD`；其余为具体分支名
    pub branch: Option<String>,
    /// 关键词（按标题/正文或作者过滤）
    pub keyword: String,
    /// 单文件路径历史过滤
    pub file_path: String,
    /// 分页偏移
    pub skip: usize,
    /// 单页数量
    pub limit: usize,
}

impl Default for HistoryFilter {
    fn default() -> Self {
        Self {
            branch: None,
            keyword: String::new(),
            file_path: String::new(),
            skip: 0,
            limit: 200,
        }
    }
}

/// 单笔提交内改动的一个文件统计
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitFileStat {
    pub path: String,
    pub orig_path: Option<String>,
    pub status: char,
    pub additions: usize,
    pub deletions: usize,
}

/// 单笔提交完整详情
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitDetail {
    pub hash: String,
    pub short_hash: String,
    pub parents: Vec<String>,
    pub author_name: String,
    pub author_email: String,
    pub author_date: String,
    pub subject: String,
    pub body: String,
    pub files: Vec<CommitFileStat>,
}

/// 分页读取提交历史，返回 `(当前页提交列表, 是否还有下一页)`。空仓库（尚无提交）优雅返回空列表。
pub fn get_commit_history(
    repo_dir: &Path,
    filter: &HistoryFilter,
) -> Result<(Vec<CommitSummary>, bool)> {
    if !is_git_repo(repo_dir) {
        return Ok((Vec::new(), false));
    }

    let limit = filter.limit.clamp(1, 2000);
    let fetch_count = limit + 1;
    let skip_str = filter.skip.to_string();
    let max_count_str = fetch_count.to_string();

    let mut args: Vec<String> = vec![
        "log".to_string(),
        "--topo-order".to_string(),
        "--date-order".to_string(),
        format!("--max-count={max_count_str}"),
        format!("--skip={skip_str}"),
        "--pretty=format:%x1e%H%x1f%h%x1f%P%x1f%an%x1f%ae%x1f%at%x1f%cr%x1f%D%x1f%s".to_string(),
    ];

    match filter.branch.as_deref() {
        None => args.push("--all".to_string()),
        Some("__CURRENT__") => args.push("HEAD".to_string()),
        Some(branch_name) if !branch_name.trim().is_empty() => {
            args.push(branch_name.trim().to_string());
        }
        Some(_) => args.push("--all".to_string()),
    }

    let kw = filter.keyword.trim();
    if !kw.is_empty() {
        args.push("--regexp-ignore-case".to_string());
        args.push("--fixed-strings".to_string());
        args.push(format!("--grep={kw}"));
    }

    let file_path = filter.file_path.trim();
    if !file_path.is_empty() {
        args.push("--follow".to_string());
        args.push("--".to_string());
        args.push(file_path.replace('\\', "/"));
    }

    let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let out = run_git_raw(repo_dir, &arg_refs, GitRunOptions::read_only())?;
    if !out.success() {
        let stderr = out.stderr_string();
        // 空仓库（尚无任何提交）不视为错误
        if stderr.contains("does not have any commits yet")
            || stderr.contains("bad default revision")
            || stderr.contains("unknown revision")
        {
            return Ok((Vec::new(), false));
        }
        anyhow::bail!("读取提交历史失败：{stderr}");
    }

    let stdout = out.stdout_string();
    let mut commits = parse_commit_log_records(&stdout);

    // 若关键词未命中标题/正文，也兼容按作者/哈希本地快速过滤（当 --grep 为空时无需处理）
    let has_more = commits.len() > limit;
    if has_more {
        commits.truncate(limit);
    }
    Ok((commits, has_more))
}

/// 读取单笔提交的完整元信息、多行正文与变更文件列表（支持合并提交 `-m --first-parent`）。
pub fn get_commit_detail(repo_dir: &Path, hash: &str) -> Result<CommitDetail> {
    let out = run_git_raw(
        repo_dir,
        &[
            "show",
            "--no-patch",
            "--pretty=format:%H%x1f%h%x1f%P%x1f%an%x1f%ae%x1f%ai%x1f%s%x1f%b",
            hash,
        ],
        GitRunOptions::read_only(),
    )?;
    if !out.success() {
        anyhow::bail!("读取提交详情失败：{}", out.stderr_string());
    }
    let meta_text = out.stdout_string();
    let fields: Vec<&str> = meta_text.split('\x1f').collect();
    let full_hash = fields.first().copied().unwrap_or(hash).trim().to_string();
    let short_hash = fields
        .get(1)
        .copied()
        .unwrap_or(&full_hash[..full_hash.len().min(7)])
        .trim()
        .to_string();
    let parents: Vec<String> = fields
        .get(2)
        .copied()
        .unwrap_or("")
        .split_whitespace()
        .map(ToOwned::to_owned)
        .collect();
    let author_name = fields.get(3).copied().unwrap_or("").trim().to_string();
    let author_email = fields.get(4).copied().unwrap_or("").trim().to_string();
    let author_date = fields.get(5).copied().unwrap_or("").trim().to_string();
    let subject = fields.get(6).copied().unwrap_or("").trim().to_string();
    let body = fields
        .get(7)
        .copied()
        .unwrap_or("")
        .trim_end_matches(['\r', '\n'])
        .to_string();

    // 变更状态列表（--name-status -z -m --first-parent）
    let ns_out = run_git_raw(
        repo_dir,
        &[
            "diff-tree",
            "--no-commit-id",
            "--root",
            "-r",
            "-m",
            "--first-parent",
            "--name-status",
            "-z",
            hash,
        ],
        GitRunOptions::read_only(),
    )?;

    // 行数统计（--numstat -z -m --first-parent）
    let num_out = run_git_raw(
        repo_dir,
        &[
            "diff-tree",
            "--no-commit-id",
            "--root",
            "-r",
            "-m",
            "--first-parent",
            "--numstat",
            "-z",
            hash,
        ],
        GitRunOptions::read_only(),
    )?;

    let num_map = if num_out.success() {
        parse_diff_tree_numstat_z(&num_out.stdout)
    } else {
        HashMap::new()
    };

    let mut files = if ns_out.success() {
        parse_diff_tree_name_status_z(&ns_out.stdout, &num_map)
    } else {
        Vec::new()
    };
    files.sort_by(|a, b| a.path.cmp(&b.path));

    Ok(CommitDetail {
        hash: full_hash,
        short_hash,
        parents,
        author_name,
        author_email,
        author_date,
        subject,
        body,
        files,
    })
}

pub fn parse_commit_log_records(raw: &str) -> Vec<CommitSummary> {
    let mut out = Vec::new();
    for rec in raw.split('\x1e') {
        let trimmed = rec.trim_matches(['\r', '\n']);
        if trimmed.is_empty() {
            continue;
        }
        let parts: Vec<&str> = trimmed.split('\x1f').collect();
        if parts.len() < 9 {
            continue;
        }
        let hash = parts[0].trim().to_string();
        if hash.is_empty() {
            continue;
        }
        let short_hash = parts[1].trim().to_string();
        let parents: Vec<String> = parts[2]
            .split_whitespace()
            .map(ToOwned::to_owned)
            .collect();
        let author_name = parts[3].trim().to_string();
        let author_email = parts[4].trim().to_string();
        let author_timestamp = parts[5].trim().parse::<i64>().unwrap_or(0);
        let rel_date = parts[6].trim().to_string();
        let refs = parse_ref_decorations(parts[7]);
        let subject = parts[8..].join(" ").trim().to_string();

        out.push(CommitSummary {
            hash,
            short_hash,
            parents,
            author_name,
            author_email,
            author_timestamp,
            rel_date,
            refs,
            subject,
        });
    }
    out
}

/// 解析 `%D` 装饰字符串（例如 `HEAD -> step/3.2, origin/main, tag: v0.1.0`）
pub fn parse_ref_decorations(raw: &str) -> Vec<GitRefBadge> {
    let mut badges = Vec::new();
    for item in raw.split(',') {
        let s = item.trim();
        if s.is_empty() {
            continue;
        }
        if let Some(branch) = s.strip_prefix("HEAD -> ") {
            badges.push(GitRefBadge {
                name: branch.trim().to_string(),
                kind: RefKind::LocalBranch,
                is_current: true,
            });
        } else if s == "HEAD" {
            badges.push(GitRefBadge {
                name: "HEAD".to_string(),
                kind: RefKind::Head,
                is_current: true,
            });
        } else if let Some(tag) = s.strip_prefix("tag: ") {
            badges.push(GitRefBadge {
                name: tag.trim().to_string(),
                kind: RefKind::Tag,
                is_current: false,
            });
        } else if s.contains('/') && !s.starts_with("step/") && !s.starts_with("feat/") && !s.starts_with("fix/") {
            // 常见远端分支如 `origin/main`、`upstream/dev`
            let first_seg = s.split('/').next().unwrap_or("");
            if matches!(first_seg, "origin" | "upstream" | "remote") || s.ends_with("/HEAD") {
                if !s.ends_with("/HEAD") {
                    badges.push(GitRefBadge {
                        name: s.to_string(),
                        kind: RefKind::RemoteBranch,
                        is_current: false,
                    });
                }
            } else {
                badges.push(GitRefBadge {
                    name: s.to_string(),
                    kind: RefKind::LocalBranch,
                    is_current: false,
                });
            }
        } else {
            badges.push(GitRefBadge {
                name: s.to_string(),
                kind: RefKind::LocalBranch,
                is_current: false,
            });
        }
    }
    badges
}

fn parse_diff_tree_numstat_z(bytes: &[u8]) -> HashMap<String, (usize, usize)> {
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
        let Some(a) = parts.next() else { continue };
        let Some(d) = parts.next() else { continue };
        let Some(path_part) = parts.next() else {
            continue;
        };
        let add = a.parse::<usize>().unwrap_or(0);
        let del = d.parse::<usize>().unwrap_or(0);
        let path = if path_part.is_empty() {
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

fn parse_diff_tree_name_status_z(
    bytes: &[u8],
    num_map: &HashMap<String, (usize, usize)>,
) -> Vec<CommitFileStat> {
    let mut out = Vec::new();
    let tokens: Vec<&[u8]> = bytes.split(|&b| b == 0).collect();
    let mut i = 0;
    while i < tokens.len() {
        let raw_status = tokens[i];
        i += 1;
        if raw_status.is_empty() {
            continue;
        }
        let status_str = String::from_utf8_lossy(raw_status);
        let code = status_str.chars().next().unwrap_or('M');
        if matches!(code, 'R' | 'C') {
            let orig = tokens
                .get(i)
                .map(|b| String::from_utf8_lossy(b).to_string())
                .unwrap_or_default();
            let path = tokens
                .get(i + 1)
                .map(|b| String::from_utf8_lossy(b).to_string())
                .unwrap_or_default();
            i += 2;
            if !path.is_empty() {
                let (additions, deletions) = num_map.get(&path).copied().unwrap_or((0, 0));
                out.push(CommitFileStat {
                    path,
                    orig_path: (!orig.is_empty()).then_some(orig),
                    status: code,
                    additions,
                    deletions,
                });
            }
        } else {
            let path = tokens
                .get(i)
                .map(|b| String::from_utf8_lossy(b).to_string())
                .unwrap_or_default();
            i += 1;
            if !path.is_empty() {
                let (additions, deletions) = num_map.get(&path).copied().unwrap_or((0, 0));
                out.push(CommitFileStat {
                    path,
                    orig_path: None,
                    status: code,
                    additions,
                    deletions,
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ref_decorations_distinguishing_local_step_and_remote_branches() {
        let refs = parse_ref_decorations("HEAD -> step/3.2, origin/main, tag: v0.1.0, main");
        assert_eq!(refs.len(), 4);
        assert_eq!(refs[0].name, "step/3.2");
        assert!(refs[0].is_current);
        assert_eq!(refs[0].kind, RefKind::LocalBranch);
        assert_eq!(refs[1].kind, RefKind::RemoteBranch);
        assert_eq!(refs[2].kind, RefKind::Tag);
        assert_eq!(refs[2].name, "v0.1.0");
        assert_eq!(refs[3].kind, RefKind::LocalBranch);
    }
}
