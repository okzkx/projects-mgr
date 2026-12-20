//! 交互式 Merge Chain（灯笼合并）引擎：自动识别分叉基分支、非破坏性冲突预览、全分支灯笼合并与截止提交部分合并。
//!
//! 安全红线：
//! - 严禁 `--force` 强推与 `git branch -D` 强删；
//! - 删除源分支前必须通过 `git merge-base --is-ancestor` 验证并使用 `git branch -d`；
//! - 遇到变基或合并冲突时立即中止并恢复现场，向用户返回清晰冲突说明。

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::{Context, Result, bail};

use crate::git::branches::{list_branches, push_branch_safe};
use crate::git::history::{CommitSummary, parse_commit_log_records};
use crate::git::runner::{GitRunOptions, is_git_repo, run_git_raw, run_git_text};

static MC_TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

/// 合并模式：默认 `--no-ff` 灯笼合并，也可选择允许快进
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MergeMode {
    #[default]
    NoFfLantern,
    FastForward,
}

/// Merge Chain 预览结果
#[derive(Debug, Clone)]
pub struct MergeChainPreview {
    pub source_branch: String,
    pub detected_base: String,
    pub candidate_bases: Vec<String>,
    pub cutoff_commit: Option<String>,
    pub commits_to_merge: Vec<CommitSummary>,
    pub remaining_commits: Vec<CommitSummary>,
    pub needs_rebase: bool,
    pub has_dirty_worktree: bool,
    pub potential_conflict_files: Vec<String>,
    pub default_merge_title: String,
    pub warnings: Vec<String>,
}

/// Merge Chain 执行参数
#[derive(Debug, Clone)]
pub struct MergeChainExecuteRequest {
    pub source_branch: String,
    pub target_base: String,
    pub cutoff_commit: Option<String>,
    pub merge_mode: MergeMode,
    pub merge_message: String,
    pub delete_source_branch: bool,
    pub push_target: bool,
    pub auto_stash_dirty: bool,
}

/// Merge Chain 执行结果
#[derive(Debug, Clone)]
pub struct MergeChainOutcome {
    pub merged_head: String,
    pub deleted_source: bool,
    pub pushed_target: bool,
    pub remaining_rebased: usize,
    pub summary: String,
}

struct TempMergeMsg(PathBuf);

impl TempMergeMsg {
    fn create(content: &str) -> Result<Self> {
        let seq = MC_TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "projects-mgr-mc-{}-{seq}.txt",
            std::process::id()
        ));
        fs::write(&path, content.as_bytes())
            .with_context(|| format!("写入 Merge Chain 临时提交说明失败：{}", path.display()))?;
        Ok(Self(path))
    }

    fn as_str(&self) -> String {
        self.0.to_string_lossy().to_string()
    }
}

impl Drop for TempMergeMsg {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// 预览 Merge Chain：自动推测分叉基分支、列举待合入与剩余提交、并通过 `git merge-tree` 非破坏性检测潜在冲突。
pub fn preview_merge_chain(
    repo_dir: &Path,
    source_override: Option<&str>,
    target_base_override: Option<&str>,
    cutoff_commit: Option<&str>,
) -> Result<MergeChainPreview> {
    if !is_git_repo(repo_dir) {
        bail!("当前目录不是 Git 仓库");
    }

    let source_branch = match source_override {
        Some(s) if !s.trim().is_empty() => s.trim().to_string(),
        _ => run_git_text(repo_dir, &["symbolic-ref", "--short", "HEAD"], true)
            .map(|s| s.trim().to_string())
            .map_err(|_| anyhow::anyhow!("当前处于游离 HEAD 状态，无法自动识别源分支"))?,
    };

    let local_branches: Vec<String> = list_branches(repo_dir)?
        .into_iter()
        .filter(|b| !b.is_remote && b.name != source_branch)
        .map(|b| b.name)
        .collect();

    if local_branches.is_empty() {
        bail!("除当前分支「{source_branch}」外没有其他本地基分支可供合并");
    }

    // 计算每个候选基分支与源分支之间的提交距离（距离越近越可能是直接分叉基分支）
    let mut scored: Vec<(usize, u8, String)> = Vec::new();
    for cand in &local_branches {
        let dist = count_commits(repo_dir, &format!("{cand}..{source_branch}")).unwrap_or(usize::MAX);
        let priority = base_branch_priority(&source_branch, cand);
        scored.push((dist, priority, cand.clone()));
    }
    scored.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)).then_with(|| a.2.cmp(&b.2)));

    let candidate_bases: Vec<String> = scored.iter().map(|(_, _, n)| n.clone()).collect();
    let detected_base = match target_base_override {
        Some(t) if local_branches.iter().any(|b| b == t) => t.to_string(),
        _ => candidate_bases[0].clone(),
    };

    let clean_cutoff = cutoff_commit
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);

    let merge_end_ref = clean_cutoff.as_deref().unwrap_or(&source_branch);
    let commits_to_merge = list_range_commits(repo_dir, &format!("{detected_base}..{merge_end_ref}"))?;
    let remaining_commits = if let Some(ref cut) = clean_cutoff {
        list_range_commits(repo_dir, &format!("{cut}..{source_branch}"))?
    } else {
        Vec::new()
    };

    let merge_base = run_git_text(repo_dir, &["merge-base", &detected_base, merge_end_ref], true)
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    let base_ahead = if merge_base.is_empty() {
        0
    } else {
        count_commits(repo_dir, &format!("{merge_base}..{detected_base}")).unwrap_or(0)
    };
    let needs_rebase = base_ahead > 0;

    let status_out = run_git_text(repo_dir, &["status", "--porcelain"], true).unwrap_or_default();
    let has_dirty_worktree = !status_out.trim().is_empty();

    let potential_conflict_files = if !commits_to_merge.is_empty() {
        detect_merge_tree_conflicts(repo_dir, &detected_base, merge_end_ref)
    } else {
        Vec::new()
    };

    let mut warnings = Vec::new();
    if commits_to_merge.is_empty() {
        warnings.push(format!(
            "「{merge_end_ref}」相对基分支「{detected_base}」没有可合入的新提交。"
        ));
    }
    if has_dirty_worktree {
        warnings.push("工作区存在未提交改动；建议先提交或勾选「自动暂存并在合并后恢复」。".to_string());
    }
    if needs_rebase {
        warnings.push(format!(
            "基分支「{detected_base}」已领先分叉点 {base_ahead} 笔提交，执行时将先变基对齐。"
        ));
    }
    if !potential_conflict_files.is_empty() {
        warnings.push(format!(
            "模拟合并发现 {} 个潜在冲突文件：{}",
            potential_conflict_files.len(),
            potential_conflict_files.join("、")
        ));
    }

    let default_merge_title = if let Some(ref cut) = clean_cutoff {
        let short: String = cut.chars().take(7).collect();
        format!("merge({source_branch}): 部分合入至 {short} 到 {detected_base}")
    } else {
        format!("merge({source_branch}): 合并分支 {source_branch} 到 {detected_base}")
    };

    Ok(MergeChainPreview {
        source_branch,
        detected_base,
        candidate_bases,
        cutoff_commit: clean_cutoff,
        commits_to_merge,
        remaining_commits,
        needs_rebase,
        has_dirty_worktree,
        potential_conflict_files,
        default_merge_title,
        warnings,
    })
}

/// 执行 Merge Chain（支持全分支灯笼合并与截止提交部分合并，冲突自动中止并恢复现场）。
pub fn execute_merge_chain(
    repo_dir: &Path,
    req: &MergeChainExecuteRequest,
) -> Result<MergeChainOutcome> {
    if !is_git_repo(repo_dir) {
        bail!("当前目录不是 Git 仓库");
    }
    if req.source_branch.trim().is_empty() || req.target_base.trim().is_empty() {
        bail!("源分支与目标基分支均不能为空");
    }
    if req.source_branch == req.target_base {
        bail!("源分支与目标基分支不能相同");
    }

    let preview = preview_merge_chain(
        repo_dir,
        Some(&req.source_branch),
        Some(&req.target_base),
        req.cutoff_commit.as_deref(),
    )?;
    if preview.commits_to_merge.is_empty() {
        bail!("没有需要合并的新提交，操作已取消");
    }
    if preview.has_dirty_worktree && !req.auto_stash_dirty {
        bail!("工作区存在未提交改动，请先提交/暂存或勾选「自动暂存未提交改动」");
    }

    let mut did_auto_stash = false;
    if preview.has_dirty_worktree && req.auto_stash_dirty {
        let out = run_git_text(
            repo_dir,
            &[
                "stash",
                "push",
                "-u",
                "-m",
                "projects-mgr-merge-chain-autostash",
            ],
            false,
        )?;
        if !out.contains("No local changes to save") {
            did_auto_stash = true;
        }
    }

    let exec_result = if let Some(ref cutoff) = preview.cutoff_commit {
        execute_partial_cutoff_merge(repo_dir, req, &preview, cutoff)
    } else {
        execute_full_branch_merge(repo_dir, req, &preview)
    };

    if did_auto_stash {
        let _ = run_git_raw(repo_dir, &["stash", "pop"], GitRunOptions::write());
    }

    exec_result
}

fn execute_full_branch_merge(
    repo_dir: &Path,
    req: &MergeChainExecuteRequest,
    preview: &MergeChainPreview,
) -> Result<MergeChainOutcome> {
    // 1. 若基分支已推进，先在源分支上变基对齐基分支
    if preview.needs_rebase {
        run_git_text(repo_dir, &["switch", &req.source_branch], false)?;
        let rb = run_git_raw(repo_dir, &["rebase", &req.target_base], GitRunOptions::write())?;
        if !rb.success() {
            let _ = run_git_raw(repo_dir, &["rebase", "--abort"], GitRunOptions::write());
            bail!("变基阶段发生冲突，已自动中止并恢复原状：{}", rb.stderr_string());
        }
    }

    // 2. 切到基分支并按选择模式合并
    run_git_text(repo_dir, &["switch", &req.target_base], false)?;
    let msg_text = if req.merge_message.trim().is_empty() {
        preview.default_merge_title.clone()
    } else {
        req.merge_message.trim().to_string()
    };
    let msg_file = TempMergeMsg::create(&msg_text)?;
    let msg_path = msg_file.as_str();

    let merge_args: Vec<&str> = match req.merge_mode {
        MergeMode::NoFfLantern => vec!["merge", "--no-ff", &req.source_branch, "-F", &msg_path],
        MergeMode::FastForward => vec!["merge", &req.source_branch, "-F", &msg_path],
    };
    let mg = run_git_raw(repo_dir, &merge_args, GitRunOptions::write())?;
    if !mg.success() {
        let _ = run_git_raw(repo_dir, &["merge", "--abort"], GitRunOptions::write());
        bail!("合并阶段发生冲突，已自动中止并恢复原状：{}", mg.stderr_string());
    }

    let merged_head = run_git_text(repo_dir, &["rev-parse", "--short", "HEAD"], true)
        .map(|s| s.trim().to_string())
        .unwrap_or_default();

    // 3. 安全删除源分支（必须先通过 is-ancestor 校验且仅用 -d）
    let mut deleted_source = false;
    if req.delete_source_branch {
        let is_anc = run_git_raw(
            repo_dir,
            &["merge-base", "--is-ancestor", &req.source_branch, "HEAD"],
            GitRunOptions::read_only(),
        )?
        .success();
        if is_anc {
            run_git_text(repo_dir, &["branch", "-d", &req.source_branch], false)?;
            deleted_source = true;
        }
    }

    // 4. 可选安全推送目标基分支
    let mut pushed_target = false;
    if req.push_target {
        push_branch_safe(repo_dir)?;
        pushed_target = true;
    }

    Ok(MergeChainOutcome {
        merged_head: merged_head.clone(),
        deleted_source,
        pushed_target,
        remaining_rebased: 0,
        summary: format!(
            "已将 {} 合入 {}（{}）",
            req.source_branch, req.target_base, merged_head
        ),
    })
}

fn execute_partial_cutoff_merge(
    repo_dir: &Path,
    req: &MergeChainExecuteRequest,
    preview: &MergeChainPreview,
    cutoff: &str,
) -> Result<MergeChainOutcome> {
    let seq = MC_TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_branch = format!("projects-mgr-mc-cut-{}-{seq}", std::process::id());

    // 1. 在截止提交处拉出临时分支并按需变基到 target_base
    run_git_text(repo_dir, &["branch", &tmp_branch, cutoff], false)?;
    if preview.needs_rebase {
        run_git_text(repo_dir, &["switch", &tmp_branch], false)?;
        let rb = run_git_raw(repo_dir, &["rebase", &req.target_base], GitRunOptions::write())?;
        if !rb.success() {
            let _ = run_git_raw(repo_dir, &["rebase", "--abort"], GitRunOptions::write());
            let _ = run_git_raw(repo_dir, &["switch", &req.source_branch], GitRunOptions::write());
            let _ = run_git_raw(repo_dir, &["branch", "-d", &tmp_branch], GitRunOptions::write());
            bail!(
                "截止提交变基发生冲突，已自动中止并恢复现场：{}",
                rb.stderr_string()
            );
        }
    }

    // 2. 切回 target_base 合并临时截止分支
    run_git_text(repo_dir, &["switch", &req.target_base], false)?;
    let msg_text = if req.merge_message.trim().is_empty() {
        preview.default_merge_title.clone()
    } else {
        req.merge_message.trim().to_string()
    };
    let msg_file = TempMergeMsg::create(&msg_text)?;
    let msg_path = msg_file.as_str();

    let merge_args: Vec<&str> = match req.merge_mode {
        MergeMode::NoFfLantern => vec!["merge", "--no-ff", &tmp_branch, "-F", &msg_path],
        MergeMode::FastForward => vec!["merge", &tmp_branch, "-F", &msg_path],
    };
    let mg = run_git_raw(repo_dir, &merge_args, GitRunOptions::write())?;
    if !mg.success() {
        let _ = run_git_raw(repo_dir, &["merge", "--abort"], GitRunOptions::write());
        let _ = run_git_raw(repo_dir, &["switch", &req.source_branch], GitRunOptions::write());
        let _ = run_git_raw(repo_dir, &["branch", "-d", &tmp_branch], GitRunOptions::write());
        bail!("部分合并发生冲突，已自动中止并恢复现场：{}", mg.stderr_string());
    }

    let merged_full_head = run_git_text(repo_dir, &["rev-parse", "HEAD"], true)?
        .trim()
        .to_string();
    let merged_short: String = merged_full_head.chars().take(7).collect();

    // 临时截止分支已合入 HEAD，使用安全 -d 清理
    let _ = run_git_raw(repo_dir, &["branch", "-d", &tmp_branch], GitRunOptions::write());

    // 3. 将源分支剩余提交变基到新的合并端点
    let remaining_count = preview.remaining_commits.len();
    if remaining_count > 0 {
        let rb_rem = run_git_raw(
            repo_dir,
            &[
                "rebase",
                "--onto",
                &merged_full_head,
                cutoff,
                &req.source_branch,
            ],
            GitRunOptions::write(),
        )?;
        if !rb_rem.success() {
            let _ = run_git_raw(repo_dir, &["rebase", "--abort"], GitRunOptions::write());
            bail!(
                "已将截止提交合入 {}，但剩余提交变基冲突已中止：{}",
                req.target_base,
                rb_rem.stderr_string()
            );
        }
    }

    let mut pushed_target = false;
    if req.push_target {
        run_git_text(repo_dir, &["switch", &req.target_base], false)?;
        push_branch_safe(repo_dir)?;
        pushed_target = true;
        if remaining_count > 0 {
            let _ = run_git_raw(
                repo_dir,
                &["switch", &req.source_branch],
                GitRunOptions::write(),
            );
        }
    }

    Ok(MergeChainOutcome {
        merged_head: merged_short.clone(),
        deleted_source: false,
        pushed_target,
        remaining_rebased: remaining_count,
        summary: format!(
            "已部分合入至 {}（剩余 {} 笔提交已变基保留在 {}）",
            merged_short, remaining_count, req.source_branch
        ),
    })
}

fn base_branch_priority(source: &str, candidate: &str) -> u8 {
    // 若源分支为 `step/3.2`，优先匹配其上级大步骤分支 `step/3`
    if let Some(rest) = source.strip_prefix("step/")
        && let Some((major, _)) = rest.split_once('.')
        && candidate == format!("step/{major}")
    {
        return 0;
    }
    match candidate {
        "main" => 1,
        "master" => 2,
        "develop" | "dev" => 3,
        _ => 4,
    }
}

fn count_commits(repo_dir: &Path, range: &str) -> Result<usize> {
    let text = run_git_text(repo_dir, &["rev-list", "--count", range], true)?;
    Ok(text.trim().parse::<usize>().unwrap_or(0))
}

fn list_range_commits(repo_dir: &Path, range: &str) -> Result<Vec<CommitSummary>> {
    let out = run_git_raw(
        repo_dir,
        &[
            "log",
            "--topo-order",
            "--pretty=format:%x1e%H%x1f%h%x1f%P%x1f%an%x1f%ae%x1f%at%x1f%cr%x1f%D%x1f%s",
            range,
        ],
        GitRunOptions::read_only(),
    )?;
    if !out.success() {
        return Ok(Vec::new());
    }
    Ok(parse_commit_log_records(&out.stdout_string()))
}

/// 利用 `git merge-tree --write-tree` 在完全不改动工作区的前提下模拟三方合并并提取冲突路径
fn detect_merge_tree_conflicts(repo_dir: &Path, base: &str, head: &str) -> Vec<String> {
    let Ok(out) = run_git_raw(
        repo_dir,
        &["merge-tree", "--write-tree", "--name-only", base, head],
        GitRunOptions::read_only(),
    ) else {
        return Vec::new();
    };
    if out.success() {
        return Vec::new();
    }
    let text = out.stdout_string();
    let mut conflicts = Vec::new();
    for line in text.lines().skip(1) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        if !trimmed.starts_with("CONFLICT") {
            conflicts.push(trimmed.to_string());
        }
    }
    conflicts
}
