//! 原生 Git 管理专题后端引擎：统一 UTF-8 防锁命令执行、porcelain=v2 状态解析与后续操作模块。

pub mod diff;
pub mod ops;
pub mod runner;
pub mod status;

pub use diff::{
    DiffHunk, DiffLine, DiffLineKind, DiffViewMode, MAX_DIFF_LINES, ParsedFileDiff, SplitDiffRow,
    get_commit_file_diff, get_working_file_diff, parse_unified_diff,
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
