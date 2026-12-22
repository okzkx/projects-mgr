//! Git 专题纯 Rust 业务服务：统一封装本地变更、词级 Diff、分页提交历史、分支/Worktree/Stash、同步与 Merge Chain 为纯 JSON DTO（零框架耦合）。

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::ops::Range;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};

use crate::git::{
    BatchSyncRepoResult, BranchInfo, CommitDetail, CommitFileStat, CommitStepBadge, CommitSummary,
    DiffHunk, DiffLine, DiffLineKind, FetchRepoResult, GitChangeEntry, GitChangeGroup, GitRefBadge,
    GitRunOptions, GitWorkingStatus, HistoryFilter, MergeChainExecuteRequest, MergeChainOutcome,
    MergeChainPreview, MergeMode, ParsedFileDiff, RefKind, StashEntry, StepGitTrackerData,
    WorktreeInfo, checkout_branch, create_branch, create_commit, delete_branch_safe,
    discard_tracked_files, discard_untracked_files, execute_merge_chain,
    fetch_all_repos_concurrent, fetch_repo, get_commit_detail, get_commit_file_diff,
    get_commit_history, get_working_file_diff, get_working_status, is_git_repo, list_branches,
    list_remotes, list_stashes, list_worktrees, parse_commit_log_records, parse_ref_decorations,
    preview_merge_chain, pull_all_repos_concurrent, pull_branch_safe, push_all_repos_concurrent,
    push_branch_safe, run_git_raw, run_git_text, stage_all, stage_files, stash_apply, stash_drop,
    stash_pop, stash_save, unstage_all, unstage_files,
};
use crate::model::{normalize_project_path, path_compare_key};
use crate::service::cache_hub::{
    CacheHitSource, invalidate_repo_git_caches, load_optional_step_tracker_cached,
    read_git_bundle_cached, write_git_bundle_cached,
};
use crate::storage::{SharedCache, compute_git_fast_fingerprint, compute_steps_fingerprint};

// ============================================================================
// 请求结构体（统一 camelCase，供 Tauri 薄命令与未来 MCP/HTTP 传输复用）
// ============================================================================

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitLoadBundleReq {
    pub repo_path: String,
    pub ref_name: Option<String>,
    pub search: Option<String>,
    pub file_path: Option<String>,
    pub history_limit: Option<usize>,
    pub watch_file_path: Option<String>,
    /// 可选缓存模式：`normal`（默认，按指纹命中）/ `prefer_cache`（优先秒出缓存，过期标 `cacheStale`）/ `force_refresh`
    #[serde(default)]
    pub cache_mode: Option<String>,
    /// 可选：为 `true` 时穿透双层缓存强制重采并回写共享磁盘
    #[serde(default)]
    pub force_refresh: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitWorkingDiffReq {
    pub repo_path: String,
    pub file_path: String,
    pub orig_path: Option<String>,
    pub staged: bool,
    pub untracked: bool,
    pub ignore_whitespace: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitStageReq {
    pub repo_path: String,
    #[serde(default)]
    pub paths: Vec<String>,
    #[serde(default)]
    pub all: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitDiscardReq {
    pub repo_path: String,
    pub paths: Vec<String>,
    pub untracked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitCommitReq {
    pub repo_path: String,
    pub message: String,
    #[serde(default)]
    pub amend: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitHistoryReq {
    pub repo_path: String,
    pub ref_name: Option<String>,
    pub search: Option<String>,
    pub file_path: Option<String>,
    pub skip: Option<usize>,
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitCommitDetailReq {
    pub repo_path: String,
    pub hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitCommitFileDiffReq {
    pub repo_path: String,
    pub hash: String,
    pub file_path: String,
    pub orig_path: Option<String>,
    #[serde(default)]
    pub ignore_whitespace: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitBranchCheckoutReq {
    pub repo_path: String,
    pub name: String,
    #[serde(default)]
    pub is_remote: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitBranchCreateReq {
    pub repo_path: String,
    pub name: String,
    #[serde(default = "default_true")]
    pub checkout: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitBranchDeleteReq {
    pub repo_path: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitStashReq {
    pub repo_path: String,
    pub action: String,
    pub index: Option<usize>,
    pub ref_name: Option<String>,
    pub message: Option<String>,
    pub include_untracked: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitMergeChainPreviewReq {
    pub repo_path: String,
    pub source: Option<String>,
    pub target: Option<String>,
    pub cutoff_commit: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitMergeChainExecuteReq {
    pub repo_path: String,
    pub source_branch: String,
    pub target_base: String,
    pub cutoff_commit: Option<String>,
    #[serde(default = "default_merge_mode")]
    pub merge_mode: String,
    #[serde(default)]
    pub merge_message: String,
    #[serde(default)]
    pub delete_source_branch: bool,
    #[serde(default)]
    pub push_target: bool,
    #[serde(default)]
    pub auto_stash_dirty: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitRepoStateReq {
    pub repo_path: String,
    pub watch_file_path: Option<String>,
}

fn default_true() -> bool {
    true
}

fn default_merge_mode() -> String {
    "no_ff".to_string()
}

// ============================================================================
// 响应 DTO（贴合 agy-git 前端结构）
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitBranchInfoDto {
    pub name: String,
    pub sha: String,
    pub is_current: bool,
    pub is_remote: bool,
    pub upstream: Option<String>,
    pub subject: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitTagInfoDto {
    pub name: String,
    pub sha: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitStashEntryDto {
    pub index: usize,
    #[serde(rename = "ref")]
    pub ref_name: String,
    pub message: String,
    pub rel_date: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitWorktreeEntryDto {
    pub path: String,
    pub name: String,
    pub branch: String,
    pub head: String,
    pub is_bare: bool,
    pub is_current: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitPushTargetDto {
    pub remote: String,
    pub remote_branch: String,
    pub has_upstream: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitRepoOverviewDto {
    pub repo_path: String,
    pub name: String,
    pub branch: String,
    pub is_detached: bool,
    pub has_commits: bool,
    pub head_hash: String,
    pub head_full_hash: String,
    pub upstream: String,
    pub ahead: usize,
    pub behind: usize,
    pub remotes: Vec<String>,
    pub push_target: Option<GitPushTargetDto>,
    pub is_worktree: bool,
    pub active_operation: Option<String>,
    pub local_branches: Vec<GitBranchInfoDto>,
    pub remote_branches: Vec<GitBranchInfoDto>,
    pub tags: Vec<GitTagInfoDto>,
    pub stashes: Vec<GitStashEntryDto>,
    pub worktrees: Vec<GitWorktreeEntryDto>,
    pub step_context: Option<GitStepContextDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitStepContextDto {
    pub step_id: Option<u32>,
    pub segment_id: Option<String>,
    pub branch_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitCommitStepBadgeDto {
    pub kind: String,
    pub label: String,
    pub step_id: u32,
    pub segment_id: Option<String>,
    pub task_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitWorkingFileDto {
    pub path: String,
    pub orig_path: Option<String>,
    pub status: String,
    pub section: String,
    pub additions: usize,
    pub deletions: usize,
    pub is_binary: bool,
    pub abs_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitWorkingCountsDto {
    pub staged: usize,
    pub unstaged: usize,
    pub untracked: usize,
    pub conflicted: usize,
    pub total: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitWorkingStatusDto {
    pub repo_path: String,
    pub staged: Vec<GitWorkingFileDto>,
    pub unstaged: Vec<GitWorkingFileDto>,
    pub untracked: Vec<GitWorkingFileDto>,
    pub conflicted: Vec<GitWorkingFileDto>,
    pub counts: GitWorkingCountsDto,
    pub last_commit_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitRefBadgeDto {
    #[serde(rename = "type")]
    pub kind: String,
    pub label: String,
    pub is_current: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitCommitSummaryDto {
    pub hash: String,
    pub short_hash: String,
    pub parents: Vec<String>,
    pub author_name: String,
    pub author_email: String,
    pub author_timestamp: i64,
    pub rel_date: String,
    pub refs: Vec<GitRefBadgeDto>,
    pub subject: String,
    #[serde(default)]
    pub step_badges: Vec<GitCommitStepBadgeDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitCommitHistoryPageDto {
    pub repo_path: String,
    pub commits: Vec<GitCommitSummaryDto>,
    pub has_more: bool,
    pub skip: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitCommitFullMetaDto {
    pub hash: String,
    pub short_hash: String,
    pub parents: Vec<String>,
    pub author_name: String,
    pub author_email: String,
    pub author_date: String,
    pub rel_date: String,
    pub refs: Vec<GitRefBadgeDto>,
    pub subject: String,
    pub body: String,
    #[serde(default)]
    pub step_badges: Vec<GitCommitStepBadgeDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitCommitFileDto {
    pub path: String,
    pub orig_path: Option<String>,
    pub status: String,
    pub additions: usize,
    pub deletions: usize,
    pub is_binary: bool,
    pub abs_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitCommitStatsDto {
    pub files_changed: usize,
    pub insertions: usize,
    pub deletions: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitCommitDetailDto {
    pub repo_path: String,
    pub commit: GitCommitFullMetaDto,
    pub files: Vec<GitCommitFileDto>,
    pub stats: GitCommitStatsDto,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitInlineSpanDto {
    pub text: String,
    pub changed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitDiffLineDto {
    #[serde(rename = "type")]
    pub kind: String,
    pub old_line: Option<usize>,
    pub new_line: Option<usize>,
    pub content: String,
    pub spans: Vec<GitInlineSpanDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitDiffHunkDto {
    pub header: String,
    pub old_start: usize,
    pub new_start: usize,
    pub lines: Vec<GitDiffLineDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitParsedDiffDto {
    pub repo_path: String,
    pub hash: Option<String>,
    pub file_path: String,
    pub orig_path: Option<String>,
    pub staged: Option<bool>,
    pub untracked: Option<bool>,
    pub abs_path: String,
    pub is_binary: bool,
    pub truncated: bool,
    pub total_bytes: usize,
    pub additions: usize,
    pub deletions: usize,
    pub hunks: Vec<GitDiffHunkDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitRepoStateDto {
    pub repo_path: String,
    pub repo_signature: String,
    pub history_token: String,
    pub working_token: String,
    pub dirty_count: usize,
    pub checked_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitLoadBundleDto {
    pub is_git_repo: bool,
    pub repo_root: Option<String>,
    pub overview: Option<GitRepoOverviewDto>,
    pub status: Option<GitWorkingStatusDto>,
    pub history: GitCommitHistoryPageDto,
    pub repo_state: Option<GitRepoStateDto>,
    /// 是否命中双层缓存（进程内或跨宿主共享磁盘）
    #[serde(default)]
    pub cache_hit: bool,
    /// 数据来源：`memory` / `disk` / `fresh`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_source: Option<String>,
    /// 缓存采样毫秒时间戳
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cached_at_ms: Option<i64>,
    /// 仅在 `prefer_cache` 模式下返回旧快照时为 `true`，提示前端后台静默校准
    #[serde(default)]
    pub cache_stale: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitFetchItemDto {
    pub repo_path: String,
    pub status: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitFetchAllResultDto {
    pub fetched: usize,
    pub skipped: usize,
    pub failed: usize,
    pub items: Vec<GitFetchItemDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitBatchSyncItemDto {
    pub repo_path: String,
    pub repo_name: String,
    pub status: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitBatchSyncAllResultDto {
    pub synced: usize,
    pub skipped: usize,
    pub failed: usize,
    pub items: Vec<GitBatchSyncItemDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitMergeChainPreviewDto {
    pub repo_path: String,
    pub source_branch: String,
    pub detected_base: String,
    pub candidate_bases: Vec<String>,
    pub cutoff_commit: Option<String>,
    pub cutoff_short: String,
    pub cutoff_subject: String,
    pub commits_to_merge: Vec<GitCommitSummaryDto>,
    pub remaining_commits: Vec<GitCommitSummaryDto>,
    pub needs_rebase: bool,
    pub has_dirty_worktree: bool,
    pub potential_conflict_files: Vec<String>,
    pub default_merge_title: String,
    pub warnings: Vec<String>,
    pub push_remote: String,
    pub can_delete_source: bool,
    pub can_execute: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitMergeChainOutcomeDto {
    pub merged_head: String,
    pub deleted_source: bool,
    pub pushed_target: bool,
    pub remaining_rebased: usize,
    pub summary: String,
}

// ============================================================================
// 纯 Rust 公开服务接口
// ============================================================================

/// 一次性加载 Git 专题初始包（接入双层共享缓存、单次共享步骤追踪与 `rayon::join` 并行只读采集）。
pub fn git_load_bundle(req: &GitLoadBundleReq) -> Result<GitLoadBundleDto> {
    git_load_bundle_with_cache(req, None)
}

/// 可指定共享缓存实例的 Git 初始包加载入口（供跨实例隔离测试与自定义缓存目录复用）
pub fn git_load_bundle_with_cache(
    req: &GitLoadBundleReq,
    disk_override: Option<&SharedCache>,
) -> Result<GitLoadBundleDto> {
    let norm = normalize_project_path(&req.repo_path);
    if norm.is_empty() {
        bail!("项目路径不能为空");
    }
    let repo_dir = Path::new(&norm);
    // 先用零子进程快速指纹识别，非 Git 目录直接返回，避免多余拉起 git.exe
    let fast_fp = compute_git_fast_fingerprint(repo_dir);
    if !fast_fp.is_repo && !is_git_repo(repo_dir) {
        return Ok(GitLoadBundleDto {
            is_git_repo: false,
            repo_root: None,
            overview: None,
            status: None,
            history: GitCommitHistoryPageDto {
                repo_path: norm,
                commits: Vec::new(),
                has_more: false,
                skip: 0,
            },
            repo_state: None,
            cache_hit: false,
            cache_source: Some(CacheHitSource::Fresh.as_str().to_string()),
            cached_at_ms: Some(chrono::Utc::now().timestamp_millis()),
            cache_stale: false,
        });
    }

    let limit = req.history_limit.unwrap_or(80).clamp(1, 2000);
    let ref_key = req.ref_name.as_deref().unwrap_or("").trim();
    let search_key = req.search.as_deref().unwrap_or("").trim();
    let file_key = req.file_path.as_deref().unwrap_or("").trim();
    let is_default_view =
        ref_key.is_empty() && search_key.is_empty() && file_key.is_empty() && limit == 80;
    let l1_subkey = format!("r={ref_key}|s={search_key}|f={file_key}|l={limit}");

    let mode = req
        .cache_mode
        .as_deref()
        .unwrap_or("normal")
        .trim()
        .to_ascii_lowercase();
    let force_refresh = req.force_refresh.unwrap_or(false) || mode == "force_refresh";
    let prefer_cache = !force_refresh && mode == "prefer_cache";

    let steps_fp = compute_steps_fingerprint(repo_dir);

    if !force_refresh
        && let Some((mut cached, source, cached_at_ms, is_stale)) = read_git_bundle_cached(
            &norm,
            &l1_subkey,
            &fast_fp.worktree_fp,
            &steps_fp,
            is_default_view,
            prefer_cache,
            disk_override,
        )
    {
        cached.cache_hit = true;
        cached.cache_source = Some(source.as_str().to_string());
        cached.cached_at_ms = Some(cached_at_ms);
        cached.cache_stale = is_stale;
        return Ok(cached);
    }

    let repo_root = resolve_repo_root(repo_dir, &norm);
    let root_path = Path::new(&repo_root);
    let history_req = GitHistoryReq {
        repo_path: repo_root.clone(),
        ref_name: req.ref_name.clone(),
        search: req.search.clone(),
        file_path: req.file_path.clone(),
        skip: Some(0),
        limit: Some(limit),
    };

    // 并行化三大互不依赖的只读大项，且全程仅获取一次共享 StepGitTracker，彻底消灭 3～4 次重复全量解析
    let (working_res, (meta_and_tracker, raw_history_res)) = rayon::join(
        || get_working_status(root_path),
        || {
            rayon::join(
                || collect_overview_meta_and_tracker_parallel(root_path, disk_override),
                || collect_raw_history_page(root_path, &history_req),
            )
        },
    );

    let working_raw = working_res?;
    let (meta, tracker) = meta_and_tracker?;
    let (commits, has_more) = raw_history_res?;

    let overview = assemble_repo_overview(root_path, &repo_root, &working_raw, meta, tracker.as_ref());
    let status = map_working_status(&repo_root, &working_raw);
    let history = GitCommitHistoryPageDto {
        repo_path: repo_root.clone(),
        commits: commits
            .into_iter()
            .map(|c| map_commit_summary(c, tracker.as_ref()))
            .collect(),
        has_more,
        skip: 0,
    };
    let repo_state = compute_repo_state(
        root_path,
        &repo_root,
        &working_raw,
        &overview.head_full_hash,
        overview.local_branches.len() + overview.remote_branches.len() + overview.tags.len(),
        overview.stashes.len(),
        req.watch_file_path.as_deref(),
    );

    let mut dto = GitLoadBundleDto {
        is_git_repo: true,
        repo_root: Some(repo_root.clone()),
        overview: Some(overview),
        status: Some(status),
        history,
        repo_state: Some(repo_state),
        cache_hit: false,
        cache_source: Some(CacheHitSource::Fresh.as_str().to_string()),
        cached_at_ms: None,
        cache_stale: false,
    };

    // 重新采集最新快速指纹（避免冷采过程中仓库刚变更导致回写旧指纹）
    let latest_fp = compute_git_fast_fingerprint(root_path);
    let latest_steps_fp = compute_steps_fingerprint(root_path);
    let saved_at_ms = write_git_bundle_cached(
        &norm,
        &l1_subkey,
        &latest_fp.worktree_fp,
        &latest_steps_fp,
        is_default_view,
        &dto,
        disk_override,
    );
    dto.cached_at_ms = Some(saved_at_ms);
    Ok(dto)
}

/// 轻量仓库状态指纹探针（不扫描提交历史，供轮询模式与防抖校验快速比对）。
pub fn git_get_repo_state(req: &GitRepoStateReq) -> Result<GitRepoStateDto> {
    let norm = normalize_project_path(&req.repo_path);
    if norm.is_empty() {
        bail!("项目路径不能为空");
    }
    let repo_dir = Path::new(&norm);
    if !is_git_repo(repo_dir) {
        return Ok(GitRepoStateDto {
            repo_path: norm,
            repo_signature: "not-git".to_string(),
            history_token: String::new(),
            working_token: String::new(),
            dirty_count: 0,
            checked_at: now_unix_millis(),
        });
    }

    let repo_root = resolve_repo_root(repo_dir, &norm);
    let root_path = Path::new(&repo_root);
    let working_raw = get_working_status(root_path)?;
    let head_full = resolve_head_full_hash(root_path);
    let refs_count = count_refs_fast(root_path);
    let stash_count = list_stashes(root_path).map(|v| v.len()).unwrap_or(0);

    Ok(compute_repo_state(
        root_path,
        &repo_root,
        &working_raw,
        &head_full,
        refs_count,
        stash_count,
        req.watch_file_path.as_deref(),
    ))
}

/// 获取四态工作区变更状态。
pub fn git_get_working_status(repo_path: &str) -> Result<GitWorkingStatusDto> {
    let norm = normalize_project_path(repo_path);
    if norm.is_empty() {
        bail!("项目路径不能为空");
    }
    let repo_dir = Path::new(&norm);
    let repo_root = resolve_repo_root(repo_dir, &norm);
    let raw = get_working_status(Path::new(&repo_root))?;
    Ok(map_working_status(&repo_root, &raw))
}

/// 获取工作区单个文件的结构化词级高亮 Diff（支持已暂存/未暂存/未跟踪与 `-w`）。
pub fn git_get_working_diff(req: &GitWorkingDiffReq) -> Result<GitParsedDiffDto> {
    let norm = normalize_project_path(&req.repo_path);
    if norm.is_empty() {
        bail!("项目路径不能为空");
    }
    let repo_dir = Path::new(&norm);
    let repo_root = resolve_repo_root(repo_dir, &norm);
    let parsed = get_working_file_diff(
        Path::new(&repo_root),
        &req.file_path,
        req.staged,
        req.untracked,
        req.ignore_whitespace,
    )?;
    Ok(map_parsed_diff(
        &repo_root,
        None,
        req.orig_path.clone(),
        Some(req.staged),
        Some(req.untracked),
        parsed,
    ))
}

/// 暂存单文件/批量文件或全部改动。
pub fn git_stage(req: &GitStageReq) -> Result<GitWorkingStatusDto> {
    let norm = normalize_project_path(&req.repo_path);
    let repo_root = resolve_repo_root(Path::new(&norm), &norm);
    let root_path = Path::new(&repo_root);
    if req.all {
        stage_all(root_path)?;
    } else {
        stage_files(root_path, &req.paths)?;
    }
    invalidate_repo_git_caches(&repo_root, None);
    let raw = get_working_status(root_path)?;
    Ok(map_working_status(&repo_root, &raw))
}

/// 取消暂存单文件/批量文件或全部已暂存改动。
pub fn git_unstage(req: &GitStageReq) -> Result<GitWorkingStatusDto> {
    let norm = normalize_project_path(&req.repo_path);
    let repo_root = resolve_repo_root(Path::new(&norm), &norm);
    let root_path = Path::new(&repo_root);
    if req.all {
        unstage_all(root_path)?;
    } else {
        unstage_files(root_path, &req.paths)?;
    }
    invalidate_repo_git_caches(&repo_root, None);
    let raw = get_working_status(root_path)?;
    Ok(map_working_status(&repo_root, &raw))
}

/// 安全放弃工作区修改或删除未跟踪文件（底层受 `assert_inside_root` 保护）。
pub fn git_discard(req: &GitDiscardReq) -> Result<GitWorkingStatusDto> {
    let norm = normalize_project_path(&req.repo_path);
    let repo_root = resolve_repo_root(Path::new(&norm), &norm);
    let root_path = Path::new(&repo_root);
    if req.untracked {
        discard_untracked_files(root_path, &req.paths)?;
    } else {
        discard_tracked_files(root_path, &req.paths)?;
    }
    invalidate_repo_git_caches(&repo_root, None);
    let raw = get_working_status(root_path)?;
    Ok(map_working_status(&repo_root, &raw))
}

/// 使用 UTF-8 无 BOM 临时文件执行普通提交或 Amend。
pub fn git_commit(req: &GitCommitReq) -> Result<String> {
    let norm = normalize_project_path(&req.repo_path);
    let repo_root = resolve_repo_root(Path::new(&norm), &norm);
    let oid = create_commit(Path::new(&repo_root), &req.message, req.amend)?;
    invalidate_repo_git_caches(&repo_root, None);
    Ok(oid)
}

/// 分页读取提交历史，支持按分支/标签、关键词/Hash、单文件路径筛选。
pub fn git_get_history(req: &GitHistoryReq) -> Result<GitCommitHistoryPageDto> {
    let norm = normalize_project_path(&req.repo_path);
    if norm.is_empty() {
        bail!("项目路径不能为空");
    }
    let repo_dir = Path::new(&norm);
    if !is_git_repo(repo_dir) {
        return Ok(GitCommitHistoryPageDto {
            repo_path: norm,
            commits: Vec::new(),
            has_more: false,
            skip: req.skip.unwrap_or(0),
        });
    }
    let repo_root = resolve_repo_root(repo_dir, &norm);
    let root_path = Path::new(&repo_root);

    let (commits, has_more) = collect_raw_history_page(root_path, req)?;
    let skip = req.skip.unwrap_or(0);
    let tracker = load_optional_step_tracker_cached(root_path, None);
    Ok(GitCommitHistoryPageDto {
        repo_path: repo_root,
        commits: commits
            .into_iter()
            .map(|c| map_commit_summary(c, tracker.as_ref()))
            .collect(),
        has_more,
        skip,
    })
}

fn collect_raw_history_page(
    root_path: &Path,
    req: &GitHistoryReq,
) -> Result<(Vec<CommitSummary>, bool)> {
    let mapped_branch = req.ref_name.as_deref().and_then(|raw| {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            None
        } else if trimmed == "HEAD" || trimmed == "__CURRENT__" {
            Some("__CURRENT__".to_string())
        } else {
            Some(trimmed.to_string())
        }
    });

    let skip = req.skip.unwrap_or(0);
    let limit = req.limit.unwrap_or(80).clamp(1, 2000);
    let keyword = req.search.clone().unwrap_or_default();
    let file_path = req.file_path.clone().unwrap_or_default();

    let filter = HistoryFilter {
        branch: mapped_branch,
        keyword: keyword.clone(),
        file_path: file_path.clone(),
        skip,
        limit,
    };

    let (mut commits, mut has_more) = get_commit_history(root_path, &filter)?;

    // 若关键词是 4–40 位十六进制短 Hash 且 --grep 未命中，尝试直接按提交对象查找
    let trimmed_kw = keyword.trim();
    if commits.is_empty()
        && skip == 0
        && file_path.trim().is_empty()
        && looks_like_hex_sha(trimmed_kw)
        && let Some(exact) = try_lookup_commit_by_sha(root_path, trimmed_kw)
    {
        commits.push(exact);
        has_more = false;
    }

    Ok((commits, has_more))
}

/// 读取单笔提交的完整详情、元信息、Refs 与文件改动列表。
pub fn git_get_commit_detail(req: &GitCommitDetailReq) -> Result<GitCommitDetailDto> {
    let norm = normalize_project_path(&req.repo_path);
    let repo_root = resolve_repo_root(Path::new(&norm), &norm);
    let root_path = Path::new(&repo_root);
    let detail = get_commit_detail(root_path, req.hash.trim())?;
    let (rel_date, refs) = lookup_commit_rel_and_refs(root_path, &detail.hash);
    let tracker = load_optional_step_tracker_cached(root_path, None);
    Ok(map_commit_detail(&repo_root, detail, rel_date, refs, tracker.as_ref()))
}

/// 获取指定提交内单个文件的结构化词级 Diff。
pub fn git_get_commit_file_diff(req: &GitCommitFileDiffReq) -> Result<GitParsedDiffDto> {
    let norm = normalize_project_path(&req.repo_path);
    let repo_root = resolve_repo_root(Path::new(&norm), &norm);
    let parsed = get_commit_file_diff(
        Path::new(&repo_root),
        req.hash.trim(),
        &req.file_path,
        req.ignore_whitespace,
    )?;
    Ok(map_parsed_diff(
        &repo_root,
        Some(req.hash.clone()),
        req.orig_path.clone(),
        None,
        None,
        parsed,
    ))
}

/// 切换本地分支或检出远端跟踪分支。
pub fn git_checkout_branch(req: &GitBranchCheckoutReq) -> Result<()> {
    let norm = normalize_project_path(&req.repo_path);
    let repo_root = resolve_repo_root(Path::new(&norm), &norm);
    checkout_branch(Path::new(&repo_root), &req.name, req.is_remote)?;
    invalidate_repo_git_caches(&repo_root, None);
    Ok(())
}

/// 创建新分支（可选立即切换）。
pub fn git_create_branch(req: &GitBranchCreateReq) -> Result<()> {
    let norm = normalize_project_path(&req.repo_path);
    let repo_root = resolve_repo_root(Path::new(&norm), &norm);
    create_branch(Path::new(&repo_root), &req.name, req.checkout)?;
    invalidate_repo_git_caches(&repo_root, None);
    Ok(())
}

/// 安全删除已合入本地分支（严格 `-d`，绝不 `-D`）。
pub fn git_delete_branch(req: &GitBranchDeleteReq) -> Result<()> {
    let norm = normalize_project_path(&req.repo_path);
    let repo_root = resolve_repo_root(Path::new(&norm), &norm);
    delete_branch_safe(Path::new(&repo_root), &req.name)?;
    invalidate_repo_git_caches(&repo_root, None);
    Ok(())
}

/// 执行 Stash 操作（push / apply / pop / drop）。
pub fn git_stash_action(req: &GitStashReq) -> Result<Vec<GitStashEntryDto>> {
    let norm = normalize_project_path(&req.repo_path);
    let repo_root = resolve_repo_root(Path::new(&norm), &norm);
    let root_path = Path::new(&repo_root);
    let action = req.action.trim().to_ascii_lowercase();
    let idx = req
        .index
        .or_else(|| req.ref_name.as_deref().and_then(parse_stash_index))
        .unwrap_or(0);

    match action.as_str() {
        "push" | "save" => {
            stash_save(
                root_path,
                req.message.as_deref().unwrap_or(""),
                req.include_untracked.unwrap_or(true),
            )?;
        }
        "apply" => stash_apply(root_path, idx)?,
        "pop" => stash_pop(root_path, idx)?,
        "drop" => stash_drop(root_path, idx)?,
        other => bail!("不支持的 Stash 操作：{other}"),
    }

    invalidate_repo_git_caches(&repo_root, None);
    let stashes = list_stashes(root_path)?;
    Ok(stashes.into_iter().map(map_stash_entry).collect())
}

/// 单仓库安全 Fetch（无远端时安静跳过）。
pub fn git_fetch_repo(repo_path: &str) -> Result<GitFetchItemDto> {
    let norm = normalize_project_path(repo_path);
    if norm.is_empty() {
        bail!("项目路径不能为空");
    }
    let res = fetch_repo(Path::new(&norm));
    if matches!(res, FetchRepoResult::Fetched) {
        invalidate_repo_git_caches(&norm, None);
    }
    Ok(map_fetch_item(norm, res))
}

/// 并发对全部监控仓库执行安全 Fetch。
pub fn git_fetch_all_repos(repo_paths: &[String]) -> GitFetchAllResultDto {
    let results = fetch_all_repos_concurrent(repo_paths);
    let mut fetched = 0usize;
    let mut skipped = 0usize;
    let mut failed = 0usize;
    let mut items = Vec::with_capacity(results.len());

    for (path, res) in results {
        match &res {
            FetchRepoResult::Fetched => {
                fetched += 1;
                invalidate_repo_git_caches(&path, None);
            }
            FetchRepoResult::SkippedNoRemote => skipped += 1,
            FetchRepoResult::Failed(_) => failed += 1,
        }
        items.push(map_fetch_item(path, res));
    }

    GitFetchAllResultDto {
        fetched,
        skipped,
        failed,
        items,
    }
}

/// 安全拉取当前分支远端更新（非交互式带超时，仅由用户显式点击触发）。
pub fn git_pull_branch(repo_path: &str) -> Result<String> {
    let norm = normalize_project_path(repo_path);
    let repo_root = resolve_repo_root(Path::new(&norm), &norm);
    let msg = pull_branch_safe(Path::new(&repo_root))?;
    invalidate_repo_git_caches(&repo_root, None);
    Ok(msg)
}

/// 并发对全部监控仓库执行安全 Pull。
pub fn git_pull_all_repos(repo_paths: &[String]) -> GitBatchSyncAllResultDto {
    let results = pull_all_repos_concurrent(repo_paths);
    for (path, res) in &results {
        if matches!(res, BatchSyncRepoResult::Synced(_)) {
            invalidate_repo_git_caches(path, None);
        }
    }
    aggregate_batch_sync(results)
}

/// 安全推送当前分支（绝不 `--force`，仅由用户显式点击触发）。
pub fn git_push_branch(repo_path: &str) -> Result<String> {
    let norm = normalize_project_path(repo_path);
    let repo_root = resolve_repo_root(Path::new(&norm), &norm);
    let msg = push_branch_safe(Path::new(&repo_root))?;
    invalidate_repo_git_caches(&repo_root, None);
    Ok(msg)
}

/// 并发对全部监控仓库执行安全 Push（绝不 `--force`，无待推提交与无远端安静跳过）。
pub fn git_push_all_repos(repo_paths: &[String]) -> GitBatchSyncAllResultDto {
    let results = push_all_repos_concurrent(repo_paths);
    for (path, res) in &results {
        if matches!(res, BatchSyncRepoResult::Synced(_)) {
            invalidate_repo_git_caches(path, None);
        }
    }
    aggregate_batch_sync(results)
}

fn aggregate_batch_sync(results: Vec<(String, BatchSyncRepoResult)>) -> GitBatchSyncAllResultDto {
    let mut synced = 0usize;
    let mut skipped = 0usize;
    let mut failed = 0usize;
    let mut items = Vec::with_capacity(results.len());

    for (path, res) in results {
        let repo_name = Path::new(&path)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| path.clone());
        let (status, message) = match res {
            BatchSyncRepoResult::Synced(msg) => {
                synced += 1;
                ("synced".to_string(), msg)
            }
            BatchSyncRepoResult::Skipped(msg) => {
                skipped += 1;
                ("skipped".to_string(), msg)
            }
            BatchSyncRepoResult::Failed(msg) => {
                failed += 1;
                ("failed".to_string(), msg)
            }
        };
        items.push(GitBatchSyncItemDto {
            repo_path: path,
            repo_name,
            status,
            message,
        });
    }

    GitBatchSyncAllResultDto {
        synced,
        skipped,
        failed,
        items,
    }
}

/// 预览 Merge Chain（自动推测分叉基分支、支持截止提交部分合入与非破坏冲突模拟）。
pub fn git_preview_merge_chain(req: &GitMergeChainPreviewReq) -> Result<GitMergeChainPreviewDto> {
    let norm = normalize_project_path(&req.repo_path);
    let repo_root = resolve_repo_root(Path::new(&norm), &norm);
    let root_path = Path::new(&repo_root);
    let preview = preview_merge_chain(
        root_path,
        req.source.as_deref(),
        req.target.as_deref(),
        req.cutoff_commit.as_deref(),
    )?;

    let cutoff_ref = preview
        .cutoff_commit
        .as_deref()
        .unwrap_or(&preview.source_branch);
    let (cutoff_short, cutoff_subject) = lookup_ref_short_and_subject(root_path, cutoff_ref);
    let remotes = list_remotes(root_path).unwrap_or_default();
    let push_remote = if remotes.iter().any(|r| r == "origin") {
        "origin".to_string()
    } else {
        remotes.first().cloned().unwrap_or_default()
    };

    Ok(map_merge_chain_preview(
        repo_root,
        preview,
        cutoff_short,
        cutoff_subject,
        push_remote,
    ))
}

/// 执行 Merge Chain 灯笼/快进合并（全量或截止提交部分合入，冲突自动中止恢复）。
pub fn git_execute_merge_chain(req: &GitMergeChainExecuteReq) -> Result<GitMergeChainOutcomeDto> {
    let norm = normalize_project_path(&req.repo_path);
    let repo_root = resolve_repo_root(Path::new(&norm), &norm);
    let mode = match req.merge_mode.trim().to_ascii_lowercase().as_str() {
        "ff" | "fast_forward" | "fast-forward" => MergeMode::FastForward,
        _ => MergeMode::NoFfLantern,
    };
    let exec_req = MergeChainExecuteRequest {
        source_branch: req.source_branch.clone(),
        target_base: req.target_base.clone(),
        cutoff_commit: req
            .cutoff_commit
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned),
        merge_mode: mode,
        merge_message: req.merge_message.clone(),
        delete_source_branch: req.delete_source_branch,
        push_target: req.push_target,
        auto_stash_dirty: req.auto_stash_dirty,
    };
    let outcome = execute_merge_chain(Path::new(&repo_root), &exec_req)?;
    invalidate_repo_git_caches(&repo_root, None);
    Ok(map_merge_chain_outcome(outcome))
}

// ============================================================================
// 内部转换与辅助函数
// ============================================================================

/// 将 UTF-8 字节高亮区间转换为前端直接渲染的连续片段数组（严格保证 UTF-8 字符边界）。
pub fn build_inline_spans(text: &str, highlights: &[Range<usize>]) -> Vec<GitInlineSpanDto> {
    if highlights.is_empty() || text.is_empty() {
        return Vec::new();
    }
    let len = text.len();
    let mut ranges: Vec<Range<usize>> = highlights
        .iter()
        .filter_map(|r| {
            let start = r.start.min(len);
            let end = r.end.min(len);
            if start < end && text.is_char_boundary(start) && text.is_char_boundary(end) {
                Some(start..end)
            } else {
                None
            }
        })
        .collect();
    if ranges.is_empty() {
        return Vec::new();
    }
    ranges.sort_by_key(|r| (r.start, r.end));

    let mut spans = Vec::with_capacity(ranges.len() * 2 + 1);
    let mut cursor = 0usize;
    for r in ranges {
        if r.start < cursor {
            if r.end <= cursor {
                continue;
            }
            spans.push(GitInlineSpanDto {
                text: text[cursor..r.end].to_string(),
                changed: true,
            });
            cursor = r.end;
            continue;
        }
        if r.start > cursor {
            spans.push(GitInlineSpanDto {
                text: text[cursor..r.start].to_string(),
                changed: false,
            });
        }
        spans.push(GitInlineSpanDto {
            text: text[r.start..r.end].to_string(),
            changed: true,
        });
        cursor = r.end;
    }
    if cursor < len {
        spans.push(GitInlineSpanDto {
            text: text[cursor..].to_string(),
            changed: false,
        });
    }
    spans
}

fn resolve_repo_root(repo_dir: &Path, fallback: &str) -> String {
    if let Ok(top) = run_git_text(repo_dir, &["rev-parse", "--show-toplevel"], true) {
        let norm = normalize_project_path(top.trim());
        if !norm.is_empty() {
            return norm;
        }
    }
    fallback.to_string()
}

fn resolve_head_full_hash(repo_dir: &Path) -> String {
    run_git_text(repo_dir, &["rev-parse", "HEAD"], true)
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

fn detect_active_operation(repo_dir: &Path) -> Option<String> {
    let git_dir_str = run_git_text(repo_dir, &["rev-parse", "--git-dir"], true).ok()?;
    let trimmed = git_dir_str.trim();
    if trimmed.is_empty() {
        return None;
    }
    let git_dir = {
        let p = Path::new(trimmed);
        if p.is_absolute() {
            p.to_path_buf()
        } else {
            repo_dir.join(p)
        }
    };
    if git_dir.join("MERGE_HEAD").exists() {
        return Some("MERGING".to_string());
    }
    if git_dir.join("rebase-merge").exists() || git_dir.join("rebase-apply").exists() {
        return Some("REBASING".to_string());
    }
    if git_dir.join("CHERRY_PICK_HEAD").exists() {
        return Some("CHERRY-PICK".to_string());
    }
    if git_dir.join("REVERT_HEAD").exists() {
        return Some("REVERTING".to_string());
    }
    None
}

fn list_tags(repo_dir: &Path) -> Vec<GitTagInfoDto> {
    let Ok(out) = run_git_raw(
        repo_dir,
        &[
            "for-each-ref",
            "--sort=-creatordate",
            "--count=100",
            "--format=%(refname:short)%09%(objectname:short)",
            "refs/tags",
        ],
        GitRunOptions::read_only(),
    ) else {
        return Vec::new();
    };
    if !out.success() {
        return Vec::new();
    }
    let mut tags = Vec::new();
    for raw_line in out.stdout_string().lines() {
        let line = raw_line.trim_end_matches('\r');
        if line.is_empty() {
            continue;
        }
        let mut parts = line.splitn(2, '\t');
        let name = parts.next().unwrap_or("").trim();
        let sha = parts.next().unwrap_or("").trim();
        if !name.is_empty() {
            tags.push(GitTagInfoDto {
                name: name.to_string(),
                sha: sha.to_string(),
            });
        }
    }
    tags
}

fn count_refs_fast(repo_dir: &Path) -> usize {
    let Ok(out) = run_git_raw(
        repo_dir,
        &["for-each-ref", "--format=%(objectname:short)", "refs/heads", "refs/remotes", "refs/tags"],
        GitRunOptions::read_only(),
    ) else {
        return 0;
    };
    if !out.success() {
        return 0;
    }
    out.stdout_string().lines().filter(|l| !l.trim().is_empty()).count()
}

struct OverviewRawMeta {
    all_branches: Vec<BranchInfo>,
    remotes: Vec<String>,
    tags: Vec<GitTagInfoDto>,
    stashes: Vec<StashEntry>,
    worktrees: Vec<WorktreeInfo>,
    head_full_hash: String,
}

/// 使用 `rayon::join` 并行采集互不依赖的仓库只读元数据与共享步骤追踪图
fn collect_overview_meta_and_tracker_parallel(
    repo_dir: &Path,
    disk_override: Option<&SharedCache>,
) -> Result<(OverviewRawMeta, Option<StepGitTrackerData>)> {
    let ((left, right), tracker) = rayon::join(
        || {
            rayon::join(
                || {
                    let branches = list_branches(repo_dir);
                    let remotes = list_remotes(repo_dir).unwrap_or_default();
                    let tags = list_tags(repo_dir);
                    (branches, remotes, tags)
                },
                || {
                    let stashes = list_stashes(repo_dir).unwrap_or_default();
                    let worktrees = list_worktrees(repo_dir).unwrap_or_default();
                    let head_full_hash = resolve_head_full_hash(repo_dir);
                    (stashes, worktrees, head_full_hash)
                },
            )
        },
        || load_optional_step_tracker_cached(repo_dir, disk_override),
    );
    let (branches_res, remotes, tags) = left;
    let (stashes, worktrees, head_full_hash) = right;
    let all_branches = branches_res?;
    Ok((
        OverviewRawMeta {
            all_branches,
            remotes,
            tags,
            stashes,
            worktrees,
            head_full_hash,
        },
        tracker,
    ))
}

fn assemble_repo_overview(
    repo_dir: &Path,
    repo_root: &str,
    working: &GitWorkingStatus,
    meta: OverviewRawMeta,
    tracker: Option<&StepGitTrackerData>,
) -> GitRepoOverviewDto {
    let mut local_branches = Vec::new();
    let mut remote_branches = Vec::new();
    for b in meta.all_branches {
        let dto = map_branch_info(b);
        if dto.is_remote {
            remote_branches.push(dto);
        } else {
            local_branches.push(dto);
        }
    }

    let remotes = meta.remotes;
    let tags = meta.tags;
    let stashes: Vec<GitStashEntryDto> = meta.stashes.into_iter().map(map_stash_entry).collect();
    let root_key = path_compare_key(repo_root);
    let worktrees: Vec<GitWorktreeEntryDto> = meta
        .worktrees
        .into_iter()
        .map(|w| map_worktree_entry(w, &root_key))
        .collect();

    let head_full_hash = meta.head_full_hash;
    let has_commits = !head_full_hash.is_empty() || working.head_oid.is_some();
    let head_hash = working
        .head_oid
        .clone()
        .unwrap_or_else(|| head_full_hash.chars().take(7).collect());
    let branch = working.display_branch();
    let upstream = working.upstream.clone().unwrap_or_default();

    let push_target = if !remotes.is_empty() && !working.detached_head && has_commits {
        if let Some((remote, remote_branch)) = upstream.split_once('/') {
            Some(GitPushTargetDto {
                remote: remote.to_string(),
                remote_branch: remote_branch.to_string(),
                has_upstream: true,
            })
        } else {
            let target_remote = if remotes.iter().any(|r| r == "origin") {
                "origin".to_string()
            } else {
                remotes[0].clone()
            };
            Some(GitPushTargetDto {
                remote: target_remote,
                remote_branch: working.branch.clone().unwrap_or_else(|| branch.clone()),
                has_upstream: false,
            })
        }
    } else {
        None
    };

    let name = Path::new(repo_root)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| repo_root.to_string());
    let is_worktree = repo_dir.join(".git").is_file();
    let active_operation = detect_active_operation(repo_dir);

    let step_context = tracker.and_then(|t| {
        if t.current_step_id.is_some() || t.current_segment_id.is_some() {
            Some(GitStepContextDto {
                step_id: t.current_step_id,
                segment_id: t.current_segment_id.clone(),
                branch_name: t.current_branch.clone(),
            })
        } else {
            None
        }
    });

    GitRepoOverviewDto {
        repo_path: repo_root.to_string(),
        name,
        branch,
        is_detached: working.detached_head,
        has_commits,
        head_hash,
        head_full_hash,
        upstream,
        ahead: working.ahead,
        behind: working.behind,
        remotes,
        push_target,
        is_worktree,
        active_operation,
        local_branches,
        remote_branches,
        tags,
        stashes,
        worktrees,
        step_context,
    }
}

fn compute_repo_state(
    repo_dir: &Path,
    repo_root: &str,
    working: &GitWorkingStatus,
    head_full_hash: &str,
    refs_count: usize,
    stash_count: usize,
    watch_file_path: Option<&str>,
) -> GitRepoStateDto {
    let mut h_hasher = DefaultHasher::new();
    head_full_hash.hash(&mut h_hasher);
    working.branch.hash(&mut h_hasher);
    working.detached_head.hash(&mut h_hasher);
    working.upstream.hash(&mut h_hasher);
    working.ahead.hash(&mut h_hasher);
    working.behind.hash(&mut h_hasher);
    refs_count.hash(&mut h_hasher);
    let history_token = format!("h:{:016x}", h_hasher.finish());

    let mut w_hasher = DefaultHasher::new();
    stash_count.hash(&mut w_hasher);
    for (tag, list) in [
        (0u8, &working.conflicted),
        (1u8, &working.staged),
        (2u8, &working.unstaged),
        (3u8, &working.untracked),
    ] {
        tag.hash(&mut w_hasher);
        list.len().hash(&mut w_hasher);
        for item in list {
            item.path.hash(&mut w_hasher);
            item.xy.hash(&mut w_hasher);
            item.additions.hash(&mut w_hasher);
            item.deletions.hash(&mut w_hasher);
        }
    }
    if let Some(rel) = watch_file_path.map(str::trim).filter(|s| !s.is_empty()) {
        let abs = repo_dir.join(rel);
        if let Ok(meta) = std::fs::metadata(&abs) {
            meta.len().hash(&mut w_hasher);
            if let Ok(mtime) = meta.modified()
                && let Ok(dur) = mtime.duration_since(UNIX_EPOCH)
            {
                dur.as_nanos().hash(&mut w_hasher);
            }
        }
    }
    let working_token = format!("w:{:016x}", w_hasher.finish());
    let repo_signature = format!("{history_token}|{working_token}");

    GitRepoStateDto {
        repo_path: repo_root.to_string(),
        repo_signature,
        history_token,
        working_token,
        dirty_count: working.total_changes(),
        checked_at: now_unix_millis(),
    }
}

fn now_unix_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn map_branch_info(b: BranchInfo) -> GitBranchInfoDto {
    GitBranchInfoDto {
        name: b.name,
        sha: b.commit_short,
        is_current: b.is_current,
        is_remote: b.is_remote,
        upstream: b.upstream,
        subject: b.subject,
    }
}

fn map_stash_entry(s: StashEntry) -> GitStashEntryDto {
    GitStashEntryDto {
        index: s.index,
        ref_name: s.ref_name,
        message: s.message,
        rel_date: s.rel_date,
    }
}

fn map_worktree_entry(w: WorktreeInfo, current_root_key: &str) -> GitWorktreeEntryDto {
    let norm = normalize_project_path(&w.path);
    let name = Path::new(&norm)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| norm.clone());
    let is_current = path_compare_key(&norm) == current_root_key;
    GitWorktreeEntryDto {
        path: norm,
        name,
        branch: w.branch.unwrap_or_else(|| "(detached)".to_string()),
        head: w.head,
        is_bare: w.is_bare,
        is_current,
    }
}

fn join_abs_path(repo_root: &str, rel_path: &str) -> String {
    let clean_root = repo_root.trim_end_matches(['/', '\\']);
    let clean_rel = rel_path.trim_start_matches(['/', '\\']);
    format!("{clean_root}/{clean_rel}")
}

fn map_working_entry(repo_root: &str, e: &GitChangeEntry) -> GitWorkingFileDto {
    let section = match e.group {
        GitChangeGroup::Conflicted => "conflicted",
        GitChangeGroup::Staged => "staged",
        GitChangeGroup::Unstaged => "unstaged",
        GitChangeGroup::Untracked => "untracked",
    };
    GitWorkingFileDto {
        path: e.path.clone(),
        orig_path: e.orig_path.clone(),
        status: e.kind_label.to_string(),
        section: section.to_string(),
        additions: e.additions.unwrap_or(0),
        deletions: e.deletions.unwrap_or(0),
        is_binary: false,
        abs_path: join_abs_path(repo_root, &e.path),
    }
}

fn map_working_status(repo_root: &str, s: &GitWorkingStatus) -> GitWorkingStatusDto {
    let conflicted: Vec<GitWorkingFileDto> = s
        .conflicted
        .iter()
        .map(|e| map_working_entry(repo_root, e))
        .collect();
    let staged: Vec<GitWorkingFileDto> = s
        .staged
        .iter()
        .map(|e| map_working_entry(repo_root, e))
        .collect();
    let unstaged: Vec<GitWorkingFileDto> = s
        .unstaged
        .iter()
        .map(|e| map_working_entry(repo_root, e))
        .collect();
    let untracked: Vec<GitWorkingFileDto> = s
        .untracked
        .iter()
        .map(|e| map_working_entry(repo_root, e))
        .collect();
    let counts = GitWorkingCountsDto {
        staged: staged.len(),
        unstaged: unstaged.len(),
        untracked: untracked.len(),
        conflicted: conflicted.len(),
        total: s.total_changes(),
    };
    GitWorkingStatusDto {
        repo_path: repo_root.to_string(),
        staged,
        unstaged,
        untracked,
        conflicted,
        counts,
        last_commit_message: s.last_commit_message.clone(),
    }
}

fn map_ref_badge(r: GitRefBadge) -> GitRefBadgeDto {
    let kind = match r.kind {
        RefKind::Head => "head",
        RefKind::LocalBranch => "branch",
        RefKind::RemoteBranch => "remote",
        RefKind::Tag => "tag",
    };
    GitRefBadgeDto {
        kind: kind.to_string(),
        label: r.name,
        is_current: r.is_current,
    }
}

fn map_step_badges(oid: &str, tracker: Option<&StepGitTrackerData>) -> Vec<GitCommitStepBadgeDto> {
    let Some(t) = tracker else {
        return Vec::new();
    };
    let Some(list) = t.commit_badges.get(oid) else {
        return Vec::new();
    };
    list.iter()
        .map(|b| {
            let kind = match b {
                CommitStepBadge::StepMerge { .. } => "step_merge",
                CommitStepBadge::SegmentMerge { .. } => "segment_merge",
                CommitStepBadge::Task { .. } => "task",
            };
            GitCommitStepBadgeDto {
                kind: kind.to_string(),
                label: b.label(),
                step_id: b.step_id(),
                segment_id: b.segment_id(),
                task_id: b.task_id(),
            }
        })
        .collect()
}

fn map_commit_summary(
    c: CommitSummary,
    tracker: Option<&StepGitTrackerData>,
) -> GitCommitSummaryDto {
    let step_badges = map_step_badges(&c.hash, tracker);
    GitCommitSummaryDto {
        hash: c.hash,
        short_hash: c.short_hash,
        parents: c.parents,
        author_name: c.author_name,
        author_email: c.author_email,
        author_timestamp: c.author_timestamp,
        rel_date: c.rel_date,
        refs: c.refs.into_iter().map(map_ref_badge).collect(),
        subject: c.subject,
        step_badges,
    }
}

fn map_commit_file(repo_root: &str, f: CommitFileStat) -> GitCommitFileDto {
    let abs_path = join_abs_path(repo_root, &f.path);
    GitCommitFileDto {
        path: f.path,
        orig_path: f.orig_path,
        status: f.status.to_string(),
        additions: f.additions,
        deletions: f.deletions,
        is_binary: false,
        abs_path,
    }
}

fn map_commit_detail(
    repo_root: &str,
    d: CommitDetail,
    rel_date: String,
    refs: Vec<GitRefBadge>,
    tracker: Option<&StepGitTrackerData>,
) -> GitCommitDetailDto {
    let mut insertions = 0usize;
    let mut deletions = 0usize;
    let files: Vec<GitCommitFileDto> = d
        .files
        .into_iter()
        .map(|f| {
            insertions += f.additions;
            deletions += f.deletions;
            map_commit_file(repo_root, f)
        })
        .collect();
    let stats = GitCommitStatsDto {
        files_changed: files.len(),
        insertions,
        deletions,
    };
    let step_badges = map_step_badges(&d.hash, tracker);
    GitCommitDetailDto {
        repo_path: repo_root.to_string(),
        commit: GitCommitFullMetaDto {
            hash: d.hash,
            short_hash: d.short_hash,
            parents: d.parents,
            author_name: d.author_name,
            author_email: d.author_email,
            author_date: d.author_date,
            rel_date,
            refs: refs.into_iter().map(map_ref_badge).collect(),
            subject: d.subject,
            body: d.body,
            step_badges,
        },
        files,
        stats,
    }
}

fn map_diff_line(line: DiffLine) -> GitDiffLineDto {
    let kind = match line.kind {
        DiffLineKind::Added => "add",
        DiffLineKind::Removed => "del",
        DiffLineKind::Context => "ctx",
        DiffLineKind::Meta => "meta",
    };
    let spans = build_inline_spans(&line.text, &line.word_highlights);
    GitDiffLineDto {
        kind: kind.to_string(),
        old_line: line.old_lineno,
        new_line: line.new_lineno,
        content: line.text,
        spans,
    }
}

fn map_diff_hunk(hunk: DiffHunk) -> (GitDiffHunkDto, usize) {
    let mut bytes = hunk.header.len();
    let lines: Vec<GitDiffLineDto> = hunk
        .lines
        .into_iter()
        .map(|l| {
            bytes += l.text.len() + 2;
            map_diff_line(l)
        })
        .collect();
    (
        GitDiffHunkDto {
            header: hunk.header,
            old_start: hunk.old_start,
            new_start: hunk.new_start,
            lines,
        },
        bytes,
    )
}

fn map_parsed_diff(
    repo_root: &str,
    hash: Option<String>,
    orig_path: Option<String>,
    staged: Option<bool>,
    untracked: Option<bool>,
    parsed: ParsedFileDiff,
) -> GitParsedDiffDto {
    let abs_path = join_abs_path(repo_root, &parsed.file_path);
    let mut total_bytes = 0usize;
    let mut hunks = Vec::with_capacity(parsed.hunks.len());
    for h in parsed.hunks {
        let (dto, bytes) = map_diff_hunk(h);
        total_bytes += bytes;
        hunks.push(dto);
    }
    GitParsedDiffDto {
        repo_path: repo_root.to_string(),
        hash,
        file_path: parsed.file_path,
        orig_path,
        staged,
        untracked,
        abs_path,
        is_binary: parsed.is_binary,
        truncated: parsed.truncated,
        total_bytes,
        additions: parsed.additions,
        deletions: parsed.deletions,
        hunks,
    }
}

fn map_fetch_item(repo_path: String, res: FetchRepoResult) -> GitFetchItemDto {
    match res {
        FetchRepoResult::Fetched => GitFetchItemDto {
            repo_path,
            status: "fetched".to_string(),
            message: "已同步远端更新".to_string(),
        },
        FetchRepoResult::SkippedNoRemote => GitFetchItemDto {
            repo_path,
            status: "skipped_no_remote".to_string(),
            message: "未配置远端，已跳过".to_string(),
        },
        FetchRepoResult::Failed(err) => GitFetchItemDto {
            repo_path,
            status: "failed".to_string(),
            message: err,
        },
    }
}

fn map_merge_chain_preview(
    repo_path: String,
    p: MergeChainPreview,
    cutoff_short: String,
    cutoff_subject: String,
    push_remote: String,
) -> GitMergeChainPreviewDto {
    let can_delete_source = p.cutoff_commit.is_none();
    let can_execute = !p.commits_to_merge.is_empty();
    GitMergeChainPreviewDto {
        repo_path,
        source_branch: p.source_branch,
        detected_base: p.detected_base,
        candidate_bases: p.candidate_bases,
        cutoff_commit: p.cutoff_commit,
        cutoff_short,
        cutoff_subject,
        commits_to_merge: p
            .commits_to_merge
            .into_iter()
            .map(|c| map_commit_summary(c, None))
            .collect(),
        remaining_commits: p
            .remaining_commits
            .into_iter()
            .map(|c| map_commit_summary(c, None))
            .collect(),
        needs_rebase: p.needs_rebase,
        has_dirty_worktree: p.has_dirty_worktree,
        potential_conflict_files: p.potential_conflict_files,
        default_merge_title: p.default_merge_title,
        warnings: p.warnings,
        push_remote,
        can_delete_source,
        can_execute,
    }
}

fn map_merge_chain_outcome(o: MergeChainOutcome) -> GitMergeChainOutcomeDto {
    GitMergeChainOutcomeDto {
        merged_head: o.merged_head,
        deleted_source: o.deleted_source,
        pushed_target: o.pushed_target,
        remaining_rebased: o.remaining_rebased,
        summary: o.summary,
    }
}

fn looks_like_hex_sha(s: &str) -> bool {
    let len = s.len();
    (4..=40).contains(&len) && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn try_lookup_commit_by_sha(repo_dir: &Path, sha: &str) -> Option<CommitSummary> {
    let out = run_git_raw(
        repo_dir,
        &[
            "log",
            "-1",
            "--pretty=format:%x1e%H%x1f%h%x1f%P%x1f%an%x1f%ae%x1f%at%x1f%cr%x1f%D%x1f%s",
            sha,
        ],
        GitRunOptions::read_only(),
    )
    .ok()?;
    if !out.success() {
        return None;
    }
    parse_commit_log_records(&out.stdout_string()).into_iter().next()
}

fn lookup_commit_rel_and_refs(repo_dir: &Path, hash: &str) -> (String, Vec<GitRefBadge>) {
    let Ok(out) = run_git_raw(
        repo_dir,
        &["show", "--no-patch", "--pretty=format:%cr%x1f%D", hash],
        GitRunOptions::read_only(),
    ) else {
        return (String::new(), Vec::new());
    };
    if !out.success() {
        return (String::new(), Vec::new());
    }
    let text = out.stdout_string();
    let mut parts = text.splitn(2, '\x1f');
    let rel = parts.next().unwrap_or("").trim().to_string();
    let refs_raw = parts.next().unwrap_or("");
    (rel, parse_ref_decorations(refs_raw))
}

fn lookup_ref_short_and_subject(repo_dir: &Path, git_ref: &str) -> (String, String) {
    let Ok(out) = run_git_raw(
        repo_dir,
        &["show", "-s", "--pretty=format:%h%x1f%s", git_ref],
        GitRunOptions::read_only(),
    ) else {
        return (git_ref.chars().take(7).collect(), String::new());
    };
    if !out.success() {
        return (git_ref.chars().take(7).collect(), String::new());
    }
    let text = out.stdout_string();
    let mut parts = text.splitn(2, '\x1f');
    let short = parts.next().unwrap_or("").trim().to_string();
    let subject = parts.next().unwrap_or("").trim().to_string();
    (short, subject)
}

fn parse_stash_index(ref_name: &str) -> Option<usize> {
    let trimmed = ref_name.trim();
    let inner = trimmed.strip_prefix("stash@{")?.strip_suffix('}')?;
    inner.parse::<usize>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    fn init_repo(dir: &Path) {
        run_git_text(dir, &["init", "-b", "main"], false).unwrap();
        run_git_text(dir, &["config", "user.email", "git-svc@example.com"], false).unwrap();
        run_git_text(dir, &["config", "user.name", "GitSvcTester"], false).unwrap();
    }

    #[test]
    fn build_inline_spans_handles_chinese_and_english_safely() {
        let text = "let title = \"新温润米黄主题\";";
        let start = text.find("新温润").unwrap();
        let end = start + "新温润".len();
        let range = start..end;
        let spans = build_inline_spans(text, std::slice::from_ref(&range));
        assert_eq!(spans.len(), 3);
        assert_eq!(spans[0], GitInlineSpanDto { text: "let title = \"".to_string(), changed: false });
        assert_eq!(spans[1], GitInlineSpanDto { text: "新温润".to_string(), changed: true });
        assert_eq!(spans[2], GitInlineSpanDto { text: "米黄主题\";".to_string(), changed: false });

        // 非法字节边界不 panic，安静忽略
        let bad_range = 1..4;
        let bad = build_inline_spans("中文测试", std::slice::from_ref(&bad_range));
        assert!(bad.is_empty());
    }

    #[test]
    fn pure_git_service_contract_covers_status_diff_history_branch_stash_and_merge_chain() {
        let tmp = TempDir::new().unwrap();
        let non_git = tmp.path().join("plain");
        fs::create_dir_all(&non_git).unwrap();
        let plain_bundle = git_load_bundle(&GitLoadBundleReq {
            repo_path: non_git.to_string_lossy().to_string(),
            ..Default::default()
        })
        .unwrap();
        assert!(!plain_bundle.is_git_repo);
        assert!(plain_bundle.overview.is_none());

        // 初始化真实仓库
        let repo_dir = tmp.path().join("demo-repo");
        fs::create_dir_all(&repo_dir).unwrap();
        init_repo(&repo_dir);
        let repo_str = repo_dir.to_string_lossy().to_string();

        fs::write(repo_dir.join("说明.md"), "第一行：旧主题配置\n第二行：保持不变\n").unwrap();
        git_stage(&GitStageReq {
            repo_path: repo_str.clone(),
            paths: vec!["说明.md".to_string()],
            all: false,
        })
        .unwrap();
        git_commit(&GitCommitReq {
            repo_path: repo_str.clone(),
            message: "feat(init): 初始中文提交".to_string(),
            amend: false,
        })
        .unwrap();

        // 构造已暂存 + 未暂存 + 未跟踪状态
        fs::write(repo_dir.join("说明.md"), "第一行：新温润主题配置\n第二行：保持不变\n").unwrap();
        fs::write(repo_dir.join("新建.txt"), "待暂存新文件\n").unwrap();
        fs::write(repo_dir.join("未跟踪.txt"), "hello\n").unwrap();
        git_stage(&GitStageReq {
            repo_path: repo_str.clone(),
            paths: vec!["新建.txt".to_string()],
            all: false,
        })
        .unwrap();

        let bundle = git_load_bundle(&GitLoadBundleReq {
            repo_path: repo_str.clone(),
            history_limit: Some(50),
            watch_file_path: Some("说明.md".to_string()),
            ..Default::default()
        })
        .unwrap();
        assert!(bundle.is_git_repo);
        let status = bundle.status.unwrap();
        assert_eq!(status.counts.staged, 1);
        assert_eq!(status.counts.unstaged, 1);
        assert_eq!(status.counts.untracked, 1);
        assert_eq!(status.last_commit_message.as_deref(), Some("feat(init): 初始中文提交"));

        // 词级高亮 Diff 验证
        let diff = git_get_working_diff(&GitWorkingDiffReq {
            repo_path: repo_str.clone(),
            file_path: "说明.md".to_string(),
            orig_path: None,
            staged: false,
            untracked: false,
            ignore_whitespace: false,
        })
        .unwrap();
        assert_eq!(diff.additions, 1);
        assert_eq!(diff.deletions, 1);
        let added_line = diff.hunks[0]
            .lines
            .iter()
            .find(|l| l.kind == "add")
            .unwrap();
        assert!(added_line.spans.iter().any(|s| s.changed && s.text.contains("新温润")));

        // 状态指纹随内容变动而变化
        let sig1 = git_get_repo_state(&GitRepoStateReq {
            repo_path: repo_str.clone(),
            watch_file_path: Some("说明.md".to_string()),
        })
        .unwrap();
        fs::write(repo_dir.join("未跟踪.txt"), "hello world updated\n").unwrap();
        git_stage(&GitStageReq {
            repo_path: repo_str.clone(),
            paths: vec!["未跟踪.txt".to_string()],
            all: false,
        })
        .unwrap();
        let sig2 = git_get_repo_state(&GitRepoStateReq {
            repo_path: repo_str.clone(),
            watch_file_path: Some("说明.md".to_string()),
        })
        .unwrap();
        assert_ne!(sig1.repo_signature, sig2.repo_signature);

        // Stash push + apply + drop
        let stashes = git_stash_action(&GitStashReq {
            repo_path: repo_str.clone(),
            action: "push".to_string(),
            index: None,
            ref_name: None,
            message: Some("临时保存中文备注".to_string()),
            include_untracked: Some(true),
        })
        .unwrap();
        assert_eq!(stashes.len(), 1);
        let stashes_after = git_stash_action(&GitStashReq {
            repo_path: repo_str.clone(),
            action: "drop".to_string(),
            index: None,
            ref_name: Some("stash@{0}".to_string()),
            message: None,
            include_untracked: None,
        })
        .unwrap();
        assert!(stashes_after.is_empty());

        // 创建特性分支、提交并执行 Merge Chain 预览与灯笼合入
        git_create_branch(&GitBranchCreateReq {
            repo_path: repo_str.clone(),
            name: "feat/demo".to_string(),
            checkout: true,
        })
        .unwrap();
        fs::write(repo_dir.join("feature.rs"), "pub fn demo() -> i32 { 42 }\n").unwrap();
        git_stage(&GitStageReq {
            repo_path: repo_str.clone(),
            paths: Vec::new(),
            all: true,
        })
        .unwrap();
        git_commit(&GitCommitReq {
            repo_path: repo_str.clone(),
            message: "feat(demo): 新增功能模块".to_string(),
            amend: false,
        })
        .unwrap();

        let preview = git_preview_merge_chain(&GitMergeChainPreviewReq {
            repo_path: repo_str.clone(),
            source: Some("feat/demo".to_string()),
            target: Some("main".to_string()),
            cutoff_commit: None,
        })
        .unwrap();
        assert!(preview.can_execute);
        assert_eq!(preview.detected_base, "main");
        assert_eq!(preview.commits_to_merge.len(), 1);

        let outcome = git_execute_merge_chain(&GitMergeChainExecuteReq {
            repo_path: repo_str.clone(),
            source_branch: "feat/demo".to_string(),
            target_base: "main".to_string(),
            cutoff_commit: None,
            merge_mode: "no_ff".to_string(),
            merge_message: "merge(feat/demo): 合入功能模块到 main".to_string(),
            delete_source_branch: true,
            push_target: false,
            auto_stash_dirty: false,
        })
        .unwrap();
        assert!(outcome.deleted_source);
        assert!(!outcome.merged_head.is_empty());

        // 历史查询与提交详情 + 提交单文件 Diff
        let hist = git_get_history(&GitHistoryReq {
            repo_path: repo_str.clone(),
            ref_name: None,
            search: None,
            file_path: None,
            skip: Some(0),
            limit: Some(20),
        })
        .unwrap();
        assert!(hist.commits.len() >= 3);
        let merge_commit = &hist.commits[0];
        assert_eq!(merge_commit.parents.len(), 2);

        let detail = git_get_commit_detail(&GitCommitDetailReq {
            repo_path: repo_str.clone(),
            hash: merge_commit.hash.clone(),
        })
        .unwrap();
        assert_eq!(detail.stats.files_changed, 1);

        let cdiff = git_get_commit_file_diff(&GitCommitFileDiffReq {
            repo_path: repo_str,
            hash: merge_commit.hash.clone(),
            file_path: "feature.rs".to_string(),
            orig_path: None,
            ignore_whitespace: false,
        })
        .unwrap();
        assert_eq!(cdiff.additions, 1);
    }

    #[test]
    fn git_bundle_shared_cache_hits_across_instances_and_invalidates_on_stage_or_commit() {
        let tmp = TempDir::new().unwrap();
        let repo_dir = tmp.path().join("cached-repo");
        let shared_dir = tmp.path().join("shared-cache-v1");
        fs::create_dir_all(repo_dir.join(".agents").join("steps")).unwrap();
        fs::write(
            repo_dir.join(".agents/steps/学习目标实现步骤.md"),
            "---\nschema: agy-steps/v1\nkind: roadmap\ntitle: 缓存测试项目\n---\n# 缓存测试项目\n",
        )
        .unwrap();
        init_repo(&repo_dir);
        let repo_str = repo_dir.to_string_lossy().to_string();

        fs::write(repo_dir.join("main.rs"), "fn main() {}\n").unwrap();
        git_stage(&GitStageReq {
            repo_path: repo_str.clone(),
            paths: Vec::new(),
            all: true,
        })
        .unwrap();
        git_commit(&GitCommitReq {
            repo_path: repo_str.clone(),
            message: "feat(1.1.1): init".to_string(),
            amend: false,
        })
        .unwrap();

        // 1. 实例 A（模拟 Tauri 客户端）冷采并落盘
        let cache_a = SharedCache::in_dir(shared_dir.clone()).unwrap();
        let fresh = git_load_bundle_with_cache(
            &GitLoadBundleReq {
                repo_path: repo_str.clone(),
                ..Default::default()
            },
            Some(&cache_a),
        )
        .unwrap();
        assert!(fresh.is_git_repo);
        assert!(!fresh.cache_hit);
        assert_eq!(fresh.cache_source.as_deref(), Some("fresh"));
        assert_eq!(fresh.history.commits.len(), 1);

        // 2. 实例 B（模拟 AGY 插件全新进程，仅读共享磁盘）直接命中且数据 100% 一致
        let cache_b = SharedCache::in_dir(shared_dir).unwrap();
        let hit = git_load_bundle_with_cache(
            &GitLoadBundleReq {
                repo_path: repo_str.clone(),
                ..Default::default()
            },
            Some(&cache_b),
        )
        .unwrap();
        assert!(hit.cache_hit);
        assert_eq!(hit.cache_source.as_deref(), Some("disk"));
        assert!(!hit.cache_stale);
        assert_eq!(hit.history.commits.len(), fresh.history.commits.len());
        assert_eq!(
            hit.overview.as_ref().unwrap().head_full_hash,
            fresh.overview.as_ref().unwrap().head_full_hash
        );

        // 3. 暂存新文件 -> prefer_cache 先秒出旧快照标 stale，normal 模式立即失效并反映新暂存计数
        fs::write(repo_dir.join("extra.rs"), "pub fn extra() {}\n").unwrap();
        git_stage(&GitStageReq {
            repo_path: repo_str.clone(),
            paths: vec!["extra.rs".to_string()],
            all: false,
        })
        .unwrap();
        let stale = git_load_bundle_with_cache(
            &GitLoadBundleReq {
                repo_path: repo_str.clone(),
                cache_mode: Some("prefer_cache".to_string()),
                ..Default::default()
            },
            Some(&cache_b),
        )
        .unwrap();
        assert!(stale.cache_hit);
        assert!(stale.cache_stale);

        let after_stage = git_load_bundle_with_cache(
            &GitLoadBundleReq {
                repo_path: repo_str.clone(),
                ..Default::default()
            },
            Some(&cache_b),
        )
        .unwrap();
        assert!(!after_stage.cache_hit);
        assert_eq!(after_stage.status.as_ref().unwrap().counts.staged, 1);

        // 4. 提交后再次精准失效并返回最新 2 条提交历史
        git_commit(&GitCommitReq {
            repo_path: repo_str.clone(),
            message: "feat(1.1.2): add extra".to_string(),
            amend: false,
        })
        .unwrap();
        let after_commit = git_load_bundle_with_cache(
            &GitLoadBundleReq {
                repo_path: repo_str,
                ..Default::default()
            },
            Some(&cache_b),
        )
        .unwrap();
        assert!(!after_commit.cache_hit);
        assert_eq!(after_commit.history.commits.len(), 2);
    }
}
