//! 本地配置与清册持久化模块：统一落盘在应用独立数据目录（%LOCALAPPDATA%\projects-mgr），不写入被监控工程。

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
