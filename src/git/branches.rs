//! 分支与 Worktree 管理、Stash 暂存栈、单仓/全项目并发 Fetch、安全 Pull 与安全 Push。
//!
//! 安全红线：
//! - 删除分支一律使用 `git branch -d`（绝不静默使用 `-D` 强删未合入分支）；
//! - 拉取与推送一律禁止 `--force`，推送无上游时自动 `-u <remote> <branch>`；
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

/// 单个仓库批量 Pull / Push 结果
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BatchSyncRepoResult {
    /// 已实际同步（拉取了新提交或推送了新提交）
    Synced(String),
    /// 无需操作而跳过（非 Git 仓库、无远端、游离 HEAD、已是最新等）
    Skipped(String),
    /// 执行失败（冲突、鉴权失败、网络超时等）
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
            "--format=%(HEAD)%09%(refname)%09%(refname:short)%09%(upstream:short)%09%(objectname:short)%09%(contents:subject)",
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
        let parts: Vec<&str> = line.split('\t').collect();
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

/// 安全拉取当前分支远端更新（非交互式带超时；优先沿用已配置上游，无上游时回退拉取远端同名分支）
pub fn pull_branch_safe(repo_dir: &Path) -> Result<String> {
    if !is_git_repo(repo_dir) {
        bail!("当前目录不是 Git 仓库");
    }
    let remotes = list_remotes(repo_dir)?;
    if remotes.is_empty() {
        bail!("当前仓库尚未配置任何远端（remote），无法拉取");
    }
    let branch = run_git_text(repo_dir, &["symbolic-ref", "--short", "HEAD"], true)
        .map(|s| s.trim().to_string())
        .map_err(|_| anyhow::anyhow!("当前处于游离 HEAD 状态，请先切回本地分支再拉取"))?;

    let before_head = run_git_text(repo_dir, &["rev-parse", "HEAD"], true)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let upstream_out = run_git_raw(
        repo_dir,
        &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"],
        GitRunOptions::read_only(),
    )?;
    let upstream_name = if upstream_out.success() {
        let u = upstream_out.stdout_string().trim().to_string();
        (!u.is_empty()).then_some(u)
    } else {
        None
    };

    let (source_label, out) = if let Some(ref upstream) = upstream_name {
        (
            upstream.clone(),
            run_git_raw(repo_dir, &["pull"], GitRunOptions::network())?,
        )
    } else {
        let target_remote = if remotes.iter().any(|r| r == "origin") {
            "origin"
        } else {
            remotes[0].as_str()
        };
        (
            format!("{target_remote}/{branch}"),
            run_git_raw(
                repo_dir,
                &["pull", target_remote, &branch],
                GitRunOptions::network(),
            )?,
        )
    };

    let stdout_raw = out.stdout_string();
    let stdout_trimmed = stdout_raw.trim();
    if !out.success() {
        let stderr = out.stderr_string();
        let detail = if !stderr.is_empty()
            && !stdout_trimmed.is_empty()
            && stdout_trimmed.contains("CONFLICT")
        {
            format!("{stdout_trimmed}\n{stderr}")
        } else if !stderr.is_empty() {
            stderr
        } else if !stdout_trimmed.is_empty() {
            stdout_trimmed.to_string()
        } else {
            format!("git pull 退出码 {}", out.exit_code)
        };
        bail!("拉取失败：{detail}");
    }

    let after_head = run_git_text(repo_dir, &["rev-parse", "HEAD"], true)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    if before_head.is_some() && before_head == after_head {
        return Ok(format!("分支 {branch} 已与 {source_label} 保持最新"));
    }

    Ok(format!("已从 {source_label} 拉取更新到分支 {branch}"))
}

/// 面向批量全仓 Pull 的单仓库安全执行器（非 Git 仓、无远端、游离 HEAD 或已是最新均归类为跳过）
pub fn pull_repo_for_batch(repo_dir: &Path) -> BatchSyncRepoResult {
    if !is_git_repo(repo_dir) {
        return BatchSyncRepoResult::Skipped("非 Git 仓库，已跳过".to_string());
    }
    let remotes = match list_remotes(repo_dir) {
        Ok(r) => r,
        Err(err) => return BatchSyncRepoResult::Failed(err.to_string()),
    };
    if remotes.is_empty() {
        return BatchSyncRepoResult::Skipped("未配置远端，已跳过".to_string());
    }
    if run_git_text(repo_dir, &["symbolic-ref", "--short", "HEAD"], true).is_err() {
        return BatchSyncRepoResult::Skipped("处于游离 HEAD 状态，已跳过".to_string());
    }

    match pull_branch_safe(repo_dir) {
        Ok(msg) if msg.contains("保持最新") => BatchSyncRepoResult::Skipped(msg),
        Ok(msg) => BatchSyncRepoResult::Synced(msg),
        Err(err) => BatchSyncRepoResult::Failed(err.to_string()),
    }
}

/// 并发对多个本地监控仓库执行安全 Pull，单仓失败绝不中断其余仓库
pub fn pull_all_repos_concurrent(repo_paths: &[String]) -> Vec<(String, BatchSyncRepoResult)> {
    repo_paths
        .par_iter()
        .map(|p| (p.clone(), pull_repo_for_batch(Path::new(p))))
        .collect()
}

/// 面向批量全仓 Push 的单仓库安全执行器（绝不 `--force`；无待推提交、无远端或游离 HEAD 安静跳过）
pub fn push_repo_for_batch(repo_dir: &Path) -> BatchSyncRepoResult {
    if !is_git_repo(repo_dir) {
        return BatchSyncRepoResult::Skipped("非 Git 仓库，已跳过".to_string());
    }
    let remotes = match list_remotes(repo_dir) {
        Ok(r) => r,
        Err(err) => return BatchSyncRepoResult::Failed(err.to_string()),
    };
    if remotes.is_empty() {
        return BatchSyncRepoResult::Skipped("未配置远端，已跳过".to_string());
    }
    let branch = match run_git_text(repo_dir, &["symbolic-ref", "--short", "HEAD"], true) {
        Ok(s) => s.trim().to_string(),
        Err(_) => return BatchSyncRepoResult::Skipped("处于游离 HEAD 状态，已跳过".to_string()),
    };

    // 空仓库尚无任何提交时跳过
    let has_head = run_git_raw(
        repo_dir,
        &["rev-parse", "--verify", "HEAD"],
        GitRunOptions::read_only(),
    )
    .map(|o| o.success())
    .unwrap_or(false);
    if !has_head {
        return BatchSyncRepoResult::Skipped("尚无本地提交，已跳过".to_string());
    }

    // 若已配置上游且 ahead == 0，则本地直接跳过，避免无意义网络请求
    let has_upstream = run_git_raw(
        repo_dir,
        &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"],
        GitRunOptions::read_only(),
    )
    .map(|o| o.success())
    .unwrap_or(false);
    if has_upstream
        && let Ok(cnt_str) = run_git_text(repo_dir, &["rev-list", "--count", "@{u}..HEAD"], true)
        && cnt_str.trim().parse::<usize>().ok() == Some(0)
    {
        return BatchSyncRepoResult::Skipped(format!("分支 {branch} 无待推送提交，已跳过"));
    }

    match push_branch_safe(repo_dir) {
        Ok(msg) => BatchSyncRepoResult::Synced(msg),
        Err(err) => BatchSyncRepoResult::Failed(err.to_string()),
    }
}

/// 并发对多个本地监控仓库执行安全 Push，单仓失败绝不中断其余仓库
pub fn push_all_repos_concurrent(repo_paths: &[String]) -> Vec<(String, BatchSyncRepoResult)> {
    repo_paths
        .par_iter()
        .map(|p| (p.clone(), push_repo_for_batch(Path::new(p))))
        .collect()
}

#[cfg(test)]
mod tests {
    use std::fs;
    use tempfile::tempdir;

    use super::*;

    fn init_repo(dir: &Path) {
        run_git_text(dir, &["init", "-b", "main"], false).unwrap();
        run_git_text(dir, &["config", "user.email", "dev@example.com"], false).unwrap();
        run_git_text(dir, &["config", "user.name", "Dev"], false).unwrap();
    }

    #[test]
    fn pull_branch_safe_fast_forwards_and_detects_up_to_date() {
        let tmp = tempdir().unwrap();
        let bare = tmp.path().join("remote.git");
        let work_a = tmp.path().join("work_a");
        let work_b = tmp.path().join("work_b");
        fs::create_dir_all(&bare).unwrap();
        fs::create_dir_all(&work_a).unwrap();

        run_git_text(&bare, &["init", "--bare", "-b", "main"], false).unwrap();
        init_repo(&work_a);
        fs::write(work_a.join("README.md"), "v1\n").unwrap();
        run_git_text(&work_a, &["add", "-A"], false).unwrap();
        run_git_text(&work_a, &["commit", "-m", "init"], false).unwrap();
        run_git_text(
            &work_a,
            &["remote", "add", "origin", bare.to_str().unwrap()],
            false,
        )
        .unwrap();
        push_branch_safe(&work_a).unwrap();

        // 克隆第二份工作区作为同步方
        run_git_text(
            tmp.path(),
            &["clone", bare.to_str().unwrap(), work_b.to_str().unwrap()],
            false,
        )
        .unwrap();
        run_git_text(&work_b, &["config", "user.email", "dev@example.com"], false).unwrap();
        run_git_text(&work_b, &["config", "user.name", "Dev"], false).unwrap();

        // 在 work_a 产生新提交并推送到远端
        fs::write(work_a.join("README.md"), "v2\n").unwrap();
        run_git_text(&work_a, &["add", "-A"], false).unwrap();
        run_git_text(&work_a, &["commit", "-m", "update v2"], false).unwrap();
        push_branch_safe(&work_a).unwrap();

        // work_b 执行安全 pull 应快进更新
        let msg = pull_branch_safe(&work_b).unwrap();
        assert!(msg.contains("已从 origin/main 拉取更新到分支 main"), "{msg}");
        assert_eq!(fs::read_to_string(work_b.join("README.md")).unwrap().trim(), "v2");

        // 再次 pull 应提示已是最新
        let up_to_date = pull_branch_safe(&work_b).unwrap();
        assert!(
            up_to_date.contains("已与 origin/main 保持最新"),
            "{up_to_date}"
        );
    }

    #[test]
    fn pull_branch_safe_works_without_upstream_and_guards_errors() {
        let tmp = tempdir().unwrap();
        let bare = tmp.path().join("remote.git");
        let work_a = tmp.path().join("work_a");
        let work_b = tmp.path().join("work_b");
        let local_only = tmp.path().join("local_only");
        fs::create_dir_all(&bare).unwrap();
        fs::create_dir_all(&work_a).unwrap();
        fs::create_dir_all(&work_b).unwrap();
        fs::create_dir_all(&local_only).unwrap();

        // 无远端仓库直接提示错误
        init_repo(&local_only);
        let no_remote_err = pull_branch_safe(&local_only).unwrap_err().to_string();
        assert!(no_remote_err.contains("尚未配置任何远端"), "{no_remote_err}");

        // 构造无上游但有远端同名分支的场景
        run_git_text(&bare, &["init", "--bare", "-b", "main"], false).unwrap();
        init_repo(&work_a);
        fs::write(work_a.join("a.txt"), "hello\n").unwrap();
        run_git_text(&work_a, &["add", "-A"], false).unwrap();
        run_git_text(&work_a, &["commit", "-m", "init"], false).unwrap();
        run_git_text(
            &work_a,
            &["remote", "add", "origin", bare.to_str().unwrap()],
            false,
        )
        .unwrap();
        push_branch_safe(&work_a).unwrap();

        init_repo(&work_b);
        run_git_text(
            &work_b,
            &["remote", "add", "origin", bare.to_str().unwrap()],
            false,
        )
        .unwrap();
        let msg = pull_branch_safe(&work_b).unwrap();
        assert!(msg.contains("已从 origin/main 拉取更新到分支 main"), "{msg}");
        assert_eq!(fs::read_to_string(work_b.join("a.txt")).unwrap().trim(), "hello");

        // 游离 HEAD 必须被拒绝
        let head = run_git_text(&work_b, &["rev-parse", "HEAD"], true)
            .unwrap()
            .trim()
            .to_string();
        run_git_text(&work_b, &["checkout", "--detach", &head], false).unwrap();
        let detached_err = pull_branch_safe(&work_b).unwrap_err().to_string();
        assert!(detached_err.contains("游离 HEAD"), "{detached_err}");
    }

    #[test]
    fn batch_pull_and_push_all_repos_handle_synced_and_skipped() {
        let tmp = tempdir().unwrap();
        let bare = tmp.path().join("remote.git");
        let repo_a = tmp.path().join("repo_a");
        let repo_b = tmp.path().join("repo_b");
        let local_only = tmp.path().join("local_only");
        fs::create_dir_all(&bare).unwrap();
        fs::create_dir_all(&repo_a).unwrap();
        fs::create_dir_all(&local_only).unwrap();

        run_git_text(&bare, &["init", "--bare", "-b", "main"], false).unwrap();
        init_repo(&repo_a);
        fs::write(repo_a.join("f.txt"), "v1\n").unwrap();
        run_git_text(&repo_a, &["add", "-A"], false).unwrap();
        run_git_text(&repo_a, &["commit", "-m", "init"], false).unwrap();
        run_git_text(
            &repo_a,
            &["remote", "add", "origin", bare.to_str().unwrap()],
            false,
        )
        .unwrap();
        push_branch_safe(&repo_a).unwrap();

        run_git_text(
            tmp.path(),
            &["clone", bare.to_str().unwrap(), repo_b.to_str().unwrap()],
            false,
        )
        .unwrap();
        run_git_text(&repo_b, &["config", "user.email", "dev@example.com"], false).unwrap();
        run_git_text(&repo_b, &["config", "user.name", "Dev"], false).unwrap();

        init_repo(&local_only);

        // 在 repo_a 产生新提交，用全仓 Push 一键推送（repo_a 推送成功，repo_b 无待推跳过，local_only 无远端跳过）
        fs::write(repo_a.join("f.txt"), "v2\n").unwrap();
        run_git_text(&repo_a, &["add", "-A"], false).unwrap();
        run_git_text(&repo_a, &["commit", "-m", "v2"], false).unwrap();

        let paths = vec![
            repo_a.to_string_lossy().to_string(),
            repo_b.to_string_lossy().to_string(),
            local_only.to_string_lossy().to_string(),
        ];
        let push_res = push_all_repos_concurrent(&paths);
        assert!(matches!(push_res[0].1, BatchSyncRepoResult::Synced(_)));
        assert!(matches!(push_res[1].1, BatchSyncRepoResult::Skipped(_)));
        assert!(matches!(push_res[2].1, BatchSyncRepoResult::Skipped(_)));

        // 用全仓 Pull 一键拉取（repo_a 已是最新跳过，repo_b 拉到 v2，local_only 无远端跳过）
        let pull_res = pull_all_repos_concurrent(&paths);
        assert!(matches!(pull_res[0].1, BatchSyncRepoResult::Skipped(_)));
        assert!(matches!(pull_res[1].1, BatchSyncRepoResult::Synced(_)));
        assert!(matches!(pull_res[2].1, BatchSyncRepoResult::Skipped(_)));
        assert_eq!(fs::read_to_string(repo_b.join("f.txt")).unwrap().trim(), "v2");
    }
}
