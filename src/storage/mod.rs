//! 本地配置与清册持久化模块：统一落盘在应用独立数据目录（%LOCALAPPDATA%\projects-mgr），不写入被监控工程。

pub mod atomic;
pub mod cache;
pub mod fingerprint;
pub mod importer;
pub mod registry;
pub mod scanner;
pub mod ui_state;

pub use cache::{
    CACHE_FORMAT_VERSION, CacheEnvelope, CachedSummariesEnvelope, DEFAULT_MAX_CACHE_BYTES,
    DEFAULT_MAX_CACHED_REPOS, SHARED_CACHE_ENV_VAR, SharedCache, SharedCacheStatsDto,
    configure_process_shared_cache_dir, default_shared_cache, resolve_shared_cache_dir,
};
pub use fingerprint::{
    GitFastFingerprint, compute_git_fast_fingerprint, compute_steps_dir_sha256_u64,
    compute_steps_fingerprint, resolve_git_dirs,
};

pub use importer::{
    LegacyImportPreview, LegacyImportReport, default_legacy_state_paths,
    import_from_legacy_files, import_from_legacy_plugins, preview_legacy_files,
    preview_legacy_plugins,
};
pub use registry::ProjectStore;
pub use scanner::{has_strict_steps_directory, is_git_directory, scan_parent_directory};
pub use ui_state::{
    DEFAULT_UI_ZOOM, DEFAULT_WINDOW_HEIGHT, DEFAULT_WINDOW_WIDTH, DisplayRect, MAX_UI_ZOOM,
    MIN_UI_ZOOM, UiLayoutState, UiStateStore, WindowRect, clamp_ui_zoom, sanitize_window_bounds,
};

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

/// 应用独立数据目录名
pub const APP_DATA_DIR_NAME: &str = "projects-mgr";

/// 解析应用独立数据目录（支持测试或命令行显式覆盖）
pub fn resolve_app_data_dir(override_dir: Option<&Path>) -> Result<PathBuf> {
    let dir = match override_dir {
        Some(custom) => custom.to_path_buf(),
        None => dirs::data_local_dir()
            .or_else(dirs::config_dir)
            .context("无法定位系统本地应用数据目录")?
            .join(APP_DATA_DIR_NAME),
    };
    std::fs::create_dir_all(&dir)
        .with_context(|| format!("创建应用数据目录失败: {}", dir.display()))?;
    Ok(dir)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn resolves_and_creates_override_data_dir() {
        let tmp = TempDir::new().expect("创建临时目录失败");
        let target = tmp.path().join("custom_state");
        let resolved = resolve_app_data_dir(Some(&target)).expect("解析目录失败");
        assert_eq!(resolved, target);
        assert!(resolved.is_dir());
    }
}
