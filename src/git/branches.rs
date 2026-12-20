//! 分支与 Worktree 管理、Stash 暂存栈、单仓/全项目并发 Fetch 与安全 Push。
//!
//! 安全红线：
//! - 删除分支一律使用 `git branch -d`（绝不静默使用 `-D` 强删未合入分支）；
//! - 推送一律禁止 `--force`，自动识别是否缺少上游并安全使用 `-u origin <branch>`；
//! - 网络命令强制 `GIT_TERMINAL_PROMPT=0` 并带超时，无远端仓库安静跳过不报错。

use std::path::Path;

use anyhow::{Result, bail};
use rayon::prelude::*;

use crate::git::runner::{GitRunOptions, is_git_repo, run_git_raw, run_git_text};

/// 本地或远端分支信息
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchInfo {
    pub name: String,
    pub is_remote: bool,
    pub is_current: bool,
    pub upstream: Option<String>,
    pub commit_short: String,
    pub subject: String,
}

/// Git Worktree 信息
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorktreeInfo {
    pub path: String,
    pub head: String,
    pub branch: Option<String>,
    pub is_bare: bool,
}

/// Stash 暂存栈条目
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StashEntry {
    pub index: usize,
    pub ref_name: String,
    pub message: String,
    pub rel_date: String,
}

/// 单个仓库 Fetch 结果
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FetchRepoResult {
    Fetched,
    SkippedNoRemote,
    Failed(String),
}

/// 列出当前仓库全部本地与远端分支
pub fn list_branches(repo_dir: &Path) -> Result<Vec<BranchInfo>> {
    if !is_git_repo(repo_dir) {
        return Ok(Vec::new());
    }
    let out = run_git_raw(
        repo_dir,
        &[
            "for-each-ref",
            "--sort=-committerdate",
            "--format=%(HEAD)%x1f%(refname)%x1f%(refname:short)%x1f%(upstream:short)%x1f%(objectname:short)%x1f%(contents:subject)",
            "refs/heads",
            "refs/remotes",
        ],
        GitRunOptions::read_only(),
    )?;
    if !out.success() {
        return Ok(Vec::new());
    }

    let mut branches = Vec::new();
    for raw_line in out.stdout_string().lines() {
        let line = raw_line.trim_end_matches('\r');
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split('\x1f').collect();
        if parts.len() < 6 {
            continue;
        }
        let is_current = parts[0].trim() == "*";
        let full_ref = parts[1].trim();
        let short_name = parts[2].trim();
        if short_name.ends_with("/HEAD") || short_name.is_empty() {
            continue;
        }
        let is_remote = full_ref.starts_with("refs/remotes/");
        let upstream = {
            let u = parts[3].trim();
            (!u.is_empty()).then(|| u.to_string())
        };
        branches.push(BranchInfo {
            name: short_name.to_string(),
            is_remote,
            is_current,
            upstream,
            commit_short: parts[4].trim().to_string(),
            subject: parts[5..].join(" ").trim().to_string(),
        });
    }

    // 当前分支置顶，其次本地分支，再次远端分支
    branches.sort_by(|a, b| {
        b.is_current
            .cmp(&a.is_current)
            .then_with(|| a.is_remote.cmp(&b.is_remote))
            .then_with(|| a.name.cmp(&b.name))
    });
    Ok(branches)
}

/// 列出当前仓库全部 Worktree
pub fn list_worktrees(repo_dir: &Path) -> Result<Vec<WorktreeInfo>> {
    if !is_git_repo(repo_dir) {
        return Ok(Vec::new());
    }
    let out = run_git_raw(
        repo_dir,
        &["worktree", "list", "--porcelain"],
        GitRunOptions::read_only(),
    )?;
    if !out.success() {
        return Ok(Vec::new());
    }

    let mut list = Vec::new();
    let mut cur_path: Option<String> = None;
    let mut cur_head = String::new();
    let mut cur_branch: Option<String> = None;
    let mut cur_bare = false;

    for raw_line in out.stdout_string().lines() {
        let line = raw_line.trim_end_matches('\r');
        if line.is_empty() {
            if let Some(path) = cur_path.take() {
                list.push(WorktreeInfo {
                    path,
                    head: std::mem::take(&mut cur_head),
                    branch: cur_branch.take(),
                    is_bare: cur_bare,
                });
                cur_bare = false;
            }
            continue;
        }
        if let Some(p) = line.strip_prefix("worktree ") {
            cur_path = Some(p.trim().to_string());
        } else if let Some(h) = line.strip_prefix("HEAD ") {
            cur_head = h.trim().chars().take(7).collect();
        } else if let Some(b) = line.strip_prefix("branch ") {
            let short = b
                .trim()
                .strip_prefix("refs/heads/")
                .unwrap_or(b.trim())
                .to_string();
            cur_branch = Some(short);
        } else if line == "bare" {
            cur_bare = true;
        }
    }
    if let Some(path) = cur_path.take() {
        list.push(WorktreeInfo {
            path,
            head: cur_head,
            branch: cur_branch,
            is_bare: cur_bare,
        });
    }
    Ok(list)
}

/// 切换分支（若为远端分支 `origin/foo` 则尝试基于其创建或切换本地跟踪分支）
pub fn checkout_branch(repo_dir: &Path, name: &str, is_remote: bool) -> Result<()> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        bail!("分支名不能为空");
    }
    if is_remote {
        let local_name = trimmed
            .split_once('/')
            .map(|(_, rest)| rest)
            .unwrap_or(trimmed);
        // 若本地已存在则直接切换，否则创建跟踪分支
        let existing = run_git_raw(
            repo_dir,
            &["rev-parse", "--verify", &format!("refs/heads/{local_name}")],
            GitRunOptions::read_only(),
        )?;
        if existing.success() {
            run_git_text(repo_dir, &["switch", local_name], false)?;
        } else {
            run_git_text(repo_dir, &["switch", "-c", local_name, "--track", trimmed], false)?;
        }
    } else {
        run_git_text(repo_dir, &["switch", trimmed], false)?;
    }
    Ok(())
}

/// 从当前节点创建新分支（可选立即切换）
pub fn create_branch(repo_dir: &Path, new_name: &str, checkout: bool) -> Result<()> {
    let trimmed = new_name.trim();
    if trimmed.is_empty() {
        bail!("新分支名不能为空");
    }
    if checkout {
        run_git_text(repo_dir, &["switch", "-c", trimmed], false)?;
    } else {
        run_git_text(repo_dir, &["branch", trimmed], false)?;
    }
    Ok(())
}

/// 安全删除已合入的本地分支（严格使用 `git branch -d`，绝不静默 `-D` 强删）
pub fn delete_branch_safe(repo_dir: &Path, branch_name: &str) -> Result<()> {
    let trimmed = branch_name.trim();
    if trimmed.is_empty() {
        bail!("待删除分支名不能为空");
    }
    run_git_text(repo_dir, &["branch", "-d", trimmed], false)?;
    Ok(())
}

/// 列出全部 Stash 暂存栈条目
pub fn list_stashes(repo_dir: &Path) -> Result<Vec<StashEntry>> {
    if !is_git_repo(repo_dir) {
        return Ok(Vec::new());
    }
    let out = run_git_raw(
        repo_dir,
        &["stash", "list", "--pretty=format:%gd%x1f%gs%x1f%cr"],
        GitRunOptions::read_only(),
    )?;
    if !out.success() {
        return Ok(Vec::new());
    }
    let mut list = Vec::new();
    for (idx, raw_line) in out.stdout_string().lines().enumerate() {
        let line = raw_line.trim_end_matches('\r');
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split('\x1f').collect();
        if parts.len() < 3 {
            continue;
        }
        list.push(StashEntry {
            index: idx,
            ref_name: parts[0].trim().to_string(),
            message: parts[1].trim().to_string(),
            rel_date: parts[2].trim().to_string(),
        });
    }
    Ok(list)
}

/// 将当前工作区改动存入 Stash（支持中文说明与可选包含未跟踪文件）
pub fn stash_save(repo_dir: &Path, message: &str, include_untracked: bool) -> Result<()> {
    let mut args: Vec<&str> = vec!["stash", "push"];
    if include_untracked {
        args.push("-u");
    }
    let trimmed = message.trim();
    if !trimmed.is_empty() {
        args.push("-m");
        args.push(trimmed);
    }
    let out = run_git_text(repo_dir, &args, false)?;
    if out.contains("No local changes to save") {
        bail!("当前工作区没有可暂存的改动");
    }
    Ok(())
}

pub fn stash_apply(repo_dir: &Path, index: usize) -> Result<()> {
    let r = format!("stash@{{{index}}}");
    run_git_text(repo_dir, &["stash", "apply", &r], false)?;
    Ok(())
}

pub fn stash_pop(repo_dir: &Path, index: usize) -> Result<()> {
    let r = format!("stash@{{{index}}}");
    run_git_text(repo_dir, &["stash", "pop", &r], false)?;
    Ok(())
}

pub fn stash_drop(repo_dir: &Path, index: usize) -> Result<()> {
    let r = format!("stash@{{{index}}}");
    run_git_text(repo_dir, &["stash", "drop", &r], false)?;
    Ok(())
}

/// 列出仓库配置的所有远端名
pub fn list_remotes(repo_dir: &Path) -> Result<Vec<String>> {
    if !is_git_repo(repo_dir) {
        return Ok(Vec::new());
    }
    let text = run_git_text(repo_dir, &["remote"], true)?;
    Ok(text
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .collect())
}

/// 单仓库非交互式 `git fetch --all --prune`；无远端时安静跳过
pub fn fetch_repo(repo_dir: &Path) -> FetchRepoResult {
    if !is_git_repo(repo_dir) {
        return FetchRepoResult::SkippedNoRemote;
    }
    let remotes = match list_remotes(repo_dir) {
        Ok(r) => r,
        Err(err) => return FetchRepoResult::Failed(err.to_string()),
    };
    if remotes.is_empty() {
        return FetchRepoResult::SkippedNoRemote;
    }
    match run_git_raw(
        repo_dir,
        &["fetch", "--all", "--prune"],
        GitRunOptions::network(),
    ) {
        Ok(out) if out.success() => FetchRepoResult::Fetched,
        Ok(out) => FetchRepoResult::Failed(out.stderr_string()),
        Err(err) => FetchRepoResult::Failed(err.to_string()),
    }
}

/// 并发对多个本地监控仓库执行安全 Fetch，单仓失败绝不中断其余仓库
pub fn fetch_all_repos_concurrent(repo_paths: &[String]) -> Vec<(String, FetchRepoResult)> {
    repo_paths
        .par_iter()
        .map(|p| (p.clone(), fetch_repo(Path::new(p))))
        .collect()
}

/// 安全推送当前分支（绝不 `--force`；无上游时若存在远端自动 `-u <remote> <branch>`）
pub fn push_branch_safe(repo_dir: &Path) -> Result<String> {
    if !is_git_repo(repo_dir) {
        bail!("当前目录不是 Git 仓库");
    }
    let remotes = list_remotes(repo_dir)?;
    if remotes.is_empty() {
        bail!("当前仓库尚未配置任何远端（remote），无法推送");
    }
    let branch = run_git_text(repo_dir, &["symbolic-ref", "--short", "HEAD"], true)
        .map(|s| s.trim().to_string())
        .map_err(|_| anyhow::anyhow!("当前处于游离 HEAD 状态，请先切回本地分支再推送"))?;

    let has_upstream = run_git_raw(
        repo_dir,
        &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"],
        GitRunOptions::read_only(),
    )?
    .success();

    let out = if has_upstream {
        run_git_raw(repo_dir, &["push"], GitRunOptions::network())?
    } else {
        let target_remote = if remotes.iter().any(|r| r == "origin") {
            "origin"
        } else {
            remotes[0].as_str()
        };
        run_git_raw(
            repo_dir,
            &["push", "-u", target_remote, &branch],
            GitRunOptions::network(),
        )?
    };

    if !out.success() {
        bail!("推送失败：{}", out.stderr_string());
    }
    Ok(format!("已安全推送分支 {branch}"))
}
