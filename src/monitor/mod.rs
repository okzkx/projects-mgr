//! 多项目并发轻量监控与目录变化监听模块。

pub mod engine;
pub mod git_probe;
pub mod steps_probe;
pub mod watcher;

pub use engine::{DEFAULT_CACHE_TTL, DEFAULT_CONCURRENCY, MonitorEngine};
pub use git_probe::{DEFAULT_GIT_PROBE_TIMEOUT, parse_porcelain_v2, probe_git_summary};
pub use steps_probe::{
    count_open_fixes_light, parse_light_frontmatter, probe_steps_summary,
    probe_steps_summary_with_branch,
};
pub use watcher::{
    DEFAULT_DEBOUNCE_WINDOW, MAX_WATCHED_PROJECTS, ProjectWatcher, WatchEvent,
    select_lru_watched_paths,
};
