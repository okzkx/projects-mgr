//! 原生 Git 管理专题后端引擎：统一 UTF-8 防锁命令执行、porcelain=v2 状态解析与后续操作模块。

pub mod runner;
pub mod status;

pub use runner::{
    DEFAULT_GIT_CMD_TIMEOUT, GitOutput, GitRunOptions, is_git_repo, run_git_raw, run_git_text,
};
pub use status::{
    GitChangeEntry, GitChangeGroup, GitWorkingStatus, get_working_status, parse_porcelain_v2_z,
};
