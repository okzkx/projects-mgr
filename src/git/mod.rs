//! 原生 Git 管理专题后端引擎：统一 UTF-8 防锁命令执行、porcelain=v2 状态解析与后续操作模块。

pub mod branches;
pub mod clone;
pub mod diff;
pub mod graph;
pub mod history;
pub mod merge_chain;
pub mod ops;
pub mod runner;
pub mod status;
pub mod step_tracker;

pub use branches::{
    BatchSyncRepoResult, BranchInfo, FetchRepoResult, StashEntry, WorktreeInfo, checkout_branch,
    create_branch, delete_branch_safe, fetch_all_repos_concurrent, fetch_repo, list_branches,
    list_remotes, list_stashes, list_worktrees, pull_all_repos_concurrent, pull_branch_safe,
    pull_repo_for_batch, push_all_repos_concurrent, push_branch_safe, push_repo_for_batch,
    stash_apply, stash_drop, stash_pop, stash_save,
};
pub use clone::{
    CLONE_CMD_TIMEOUT, CloneProgressUpdate, CloneRepoOptions, ResolvedClonePlan,
    derive_repo_folder_name, parse_git_clone_progress_line, resolve_clone_plan,
    run_git_clone_blocking, sanitize_clone_text, sanitize_clone_url, validate_clone_url,
    validate_folder_name,
};
pub use diff::{
    DiffHunk, DiffLine, DiffLineKind, DiffViewMode, MAX_DIFF_LINES, ParsedFileDiff, SplitDiffRow,
    get_commit_file_diff, get_working_file_diff, parse_unified_diff,
};
pub use graph::{GraphEdge, GraphRowLayout, LANE_COLORS_WARM, build_commit_graph};
pub use history::{
    CommitDetail, CommitFileStat, CommitSummary, GitRefBadge, HistoryFilter, RefKind,
    get_commit_detail, get_commit_history, parse_commit_log_records, parse_ref_decorations,
};
pub use merge_chain::{
    MergeChainExecuteRequest, MergeChainOutcome, MergeChainPreview, MergeMode, execute_merge_chain,
    preview_merge_chain,
};
pub use ops::{
    create_commit, discard_tracked_files, discard_untracked_files, stage_all, stage_files,
    unstage_all, unstage_files,
};
pub use runner::{
    DEFAULT_GIT_CMD_TIMEOUT, GitOutput, GitRunOptions, is_git_repo, run_git_raw, run_git_text,
};
pub use status::{
    GitChangeEntry, GitChangeGroup, GitWorkingStatus, get_working_status, parse_porcelain_v2_z,
};
pub use step_tracker::{
    CommitStepBadge, MergeTarget, StepBranchLink, StepGitTrackerData, TaskCommitLink,
    build_step_git_tracker, extract_merge_target_from_subject, extract_segment_id_from_branch,
    extract_step_id_from_branch, extract_task_ids_from_commit_subject,
};
