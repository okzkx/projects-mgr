//! 既有插件清单只读导入器：读取本机 `agy-projects` 与 `agy-steps` 的 `state.json` 并去重合并到清册，绝不修改源文件。

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Result;
use chrono::Utc;
use serde::{Deserialize, Serialize};

use crate::model::{ProjectEntry, normalize_project_path, path_compare_key, project_name_from_path};
use crate::storage::ProjectStore;

/// 旧插件导入统计报告
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LegacyImportReport {
    pub imported_count: usize,
    pub skipped_duplicate: usize,
    pub skipped_missing: usize,
    pub sources_found: Vec<String>,
}

/// 预览结果（供添加弹窗展示“可从旧插件导入 N 个项目”）
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LegacyImportPreview {
    pub candidates: Vec<ProjectEntry>,
    pub skipped_missing: usize,
    pub sources_found: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
struct LegacyRepoItem {
    path: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default, rename = "lastOpened")]
    last_opened: Option<i64>,
}

#[derive(Debug, Default, Deserialize)]
struct AgyProjectsState {
    #[serde(default, rename = "lastRepo")]
    last_repo: Option<String>,
    #[serde(default, rename = "pinnedRepos")]
    pinned_repos: Vec<String>,
    #[serde(default, rename = "recentRepos")]
    recent_repos: Vec<LegacyRepoItem>,
}

#[derive(Debug, Default, Deserialize)]
struct AgyStepsState {
    #[serde(default, rename = "lastWorkspace")]
    last_workspace: Option<String>,
    #[serde(default, rename = "pinnedWorkspaces")]
    pinned_workspaces: Vec<String>,
    #[serde(default, rename = "recentWorkspaces")]
    recent_workspaces: Vec<LegacyRepoItem>,
}

/// 返回本机默认的 `agy-projects` 与 `agy-steps` 状态文件路径
pub fn default_legacy_state_paths() -> (Option<PathBuf>, Option<PathBuf>) {
    let Some(home) = dirs::home_dir() else {
        return (None, None);
    };
    let gemini_cfg = home.join(".gemini").join("config");
    let projects = gemini_cfg.join("agy-projects-data").join("state.json");
    let steps = gemini_cfg.join("agy-steps-data").join("state.json");
    (
        projects.is_file().then_some(projects),
        steps.is_file().then_some(steps),
    )
}

/// 仅预览本机旧插件中可导入的项目，不改动任何文件
pub fn preview_legacy_plugins() -> LegacyImportPreview {
    let (p_path, s_path) = default_legacy_state_paths();
    preview_legacy_files(p_path.as_deref(), s_path.as_deref(), true)
}

/// 一键从本机 `agy-projects` / `agy-steps` 清单只读导入到当前 `ProjectStore`
pub fn import_from_legacy_plugins(store: &mut ProjectStore) -> Result<LegacyImportReport> {
    let (p_path, s_path) = default_legacy_state_paths();
    import_from_legacy_files(store, p_path.as_deref(), s_path.as_deref(), true)
}

/// 从指定路径只读解析旧插件 JSON（便于单元测试隔离）
pub fn preview_legacy_files(
    agy_projects_path: Option<&Path>,
    agy_steps_path: Option<&Path>,
    only_existing_dirs: bool,
) -> LegacyImportPreview {
    let mut merged: HashMap<String, ProjectEntry> = HashMap::new();
    let mut order: Vec<String> = Vec::new();
    let mut sources_found = Vec::new();
    let mut skipped_missing = 0usize;
    let now = Utc::now().timestamp_millis();

    if let Some(path) = agy_projects_path
        && path.is_file()
        && let Ok(raw) = fs::read_to_string(path)
        && let Ok(parsed) = serde_json::from_str::<AgyProjectsState>(&raw)
    {
        sources_found.push("agy-projects".to_string());
        let pinned_set: HashSet<String> = parsed
            .pinned_repos
            .iter()
            .map(|p| path_compare_key(p))
            .collect();

        for item in parsed.recent_repos {
            collect_legacy_item(
                &item.path,
                item.name.as_deref(),
                item.last_opened.unwrap_or(now),
                pinned_set.contains(&path_compare_key(&item.path)),
                only_existing_dirs,
                &mut merged,
                &mut order,
                &mut skipped_missing,
            );
        }
        for pinned_path in &parsed.pinned_repos {
            collect_legacy_item(
                pinned_path,
                None,
                0,
                true,
                only_existing_dirs,
                &mut merged,
                &mut order,
                &mut skipped_missing,
            );
        }
        if let Some(last) = parsed.last_repo {
            collect_legacy_item(
                &last,
                None,
                0,
                pinned_set.contains(&path_compare_key(&last)),
                only_existing_dirs,
                &mut merged,
                &mut order,
                &mut skipped_missing,
            );
        }
    }

    if let Some(path) = agy_steps_path
        && path.is_file()
        && let Ok(raw) = fs::read_to_string(path)
        && let Ok(parsed) = serde_json::from_str::<AgyStepsState>(&raw)
    {
        sources_found.push("agy-steps".to_string());
        let pinned_set: HashSet<String> = parsed
            .pinned_workspaces
            .iter()
            .map(|p| path_compare_key(p))
            .collect();

        for item in parsed.recent_workspaces {
            collect_legacy_item(
                &item.path,
                item.name.as_deref(),
                item.last_opened.unwrap_or(now),
                pinned_set.contains(&path_compare_key(&item.path)),
                only_existing_dirs,
                &mut merged,
                &mut order,
                &mut skipped_missing,
            );
        }
        for pinned_path in &parsed.pinned_workspaces {
            collect_legacy_item(
                pinned_path,
                None,
                0,
                true,
                only_existing_dirs,
                &mut merged,
                &mut order,
                &mut skipped_missing,
            );
        }
        if let Some(last) = parsed.last_workspace {
            collect_legacy_item(
                &last,
                None,
                0,
                pinned_set.contains(&path_compare_key(&last)),
                only_existing_dirs,
                &mut merged,
                &mut order,
                &mut skipped_missing,
            );
        }
    }

    let candidates = order
        .into_iter()
        .filter_map(|k| merged.remove(&k))
        .collect();

    LegacyImportPreview {
        candidates,
        skipped_missing,
        sources_found,
    }
}

pub fn import_from_legacy_files(
    store: &mut ProjectStore,
    agy_projects_path: Option<&Path>,
    agy_steps_path: Option<&Path>,
    only_existing_dirs: bool,
) -> Result<LegacyImportReport> {
    let preview = preview_legacy_files(agy_projects_path, agy_steps_path, only_existing_dirs);
    let total_candidates = preview.candidates.len();
    let imported_count = store.upsert_entries(preview.candidates)?;
    let skipped_duplicate = total_candidates.saturating_sub(imported_count);

    Ok(LegacyImportReport {
        imported_count,
        skipped_duplicate,
        skipped_missing: preview.skipped_missing,
        sources_found: preview.sources_found,
    })
}

#[allow(clippy::too_many_arguments)]
fn collect_legacy_item(
    raw_path: &str,
    raw_name: Option<&str>,
    last_opened: i64,
    pinned: bool,
    only_existing_dirs: bool,
    merged: &mut HashMap<String, ProjectEntry>,
    order: &mut Vec<String>,
    skipped_missing: &mut usize,
) {
    let norm = normalize_project_path(raw_path);
    if norm.is_empty() {
        return;
    }
    if only_existing_dirs && !Path::new(&norm).is_dir() {
        *skipped_missing += 1;
        return;
    }

    let key = path_compare_key(&norm);
    let name = raw_name
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| project_name_from_path(&norm));

    if let Some(existing) = merged.get_mut(&key) {
        existing.pinned |= pinned;
        existing.last_opened = existing.last_opened.max(last_opened);
    } else {
        order.push(key.clone());
        merged.insert(
            key,
            ProjectEntry {
                path: norm,
                name,
                pinned,
                added_at: last_opened,
                last_opened,
                note: None,
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn imports_from_both_legacy_files_without_modifying_sources() {
        let tmp = TempDir::new().unwrap();
        let state_dir = tmp.path().join("app_state");
        let dir_a = tmp.path().join("RepoA");
        let dir_b = tmp.path().join("RepoB");
        let dir_c = tmp.path().join("RepoC");
        fs::create_dir_all(&dir_a).unwrap();
        fs::create_dir_all(&dir_b).unwrap();
        fs::create_dir_all(&dir_c).unwrap();
        let missing_dir = tmp.path().join("DeletedRepo");

        let proj_json_path = tmp.path().join("agy-projects-state.json");
        let steps_json_path = tmp.path().join("agy-steps-state.json");

        let proj_json = serde_json::json!({
            "lastRepo": dir_a.to_string_lossy(),
            "pinnedRepos": [dir_a.to_string_lossy()],
            "recentRepos": [
                { "path": dir_a.to_string_lossy(), "name": "RepoA", "lastOpened": 1000 },
                { "path": dir_b.to_string_lossy(), "name": "RepoB", "lastOpened": 2000 },
                { "path": missing_dir.to_string_lossy(), "name": "DeletedRepo", "lastOpened": 3000 }
            ]
        });
        let steps_json = serde_json::json!({
            "lastWorkspace": dir_c.to_string_lossy(),
            "pinnedWorkspaces": [dir_b.to_string_lossy()],
            "recentWorkspaces": [
                { "path": dir_a.to_string_lossy().to_lowercase(), "name": "RepoA", "lastOpened": 5000 },
                { "path": dir_c.to_string_lossy(), "name": "RepoC", "lastOpened": 4000 }
            ]
        });

        let proj_bytes = serde_json::to_vec_pretty(&proj_json).unwrap();
        let steps_bytes = serde_json::to_vec_pretty(&steps_json).unwrap();
        fs::write(&proj_json_path, &proj_bytes).unwrap();
        fs::write(&steps_json_path, &steps_bytes).unwrap();

        let mut store = ProjectStore::open_in_dir(state_dir).unwrap();
        let report = import_from_legacy_files(
            &mut store,
            Some(&proj_json_path),
            Some(&steps_json_path),
            true,
        )
        .unwrap();

        assert_eq!(report.imported_count, 3);
        assert_eq!(report.skipped_missing, 1);
        assert_eq!(report.sources_found, vec!["agy-projects", "agy-steps"]);
        assert_eq!(store.projects().len(), 3);

        let a = store.find_by_path(&dir_a.to_string_lossy()).unwrap();
        assert!(a.pinned);
        assert_eq!(a.last_opened, 5000);

        let b = store.find_by_path(&dir_b.to_string_lossy()).unwrap();
        assert!(b.pinned);

        // 确认旧插件源文件一字节未改
        assert_eq!(fs::read(&proj_json_path).unwrap(), proj_bytes);
        assert_eq!(fs::read(&steps_json_path).unwrap(), steps_bytes);

        // 再次导入应当全部去重跳过
        let second = import_from_legacy_files(
            &mut store,
            Some(&proj_json_path),
            Some(&steps_json_path),
            true,
        )
        .unwrap();
        assert_eq!(second.imported_count, 0);
        assert_eq!(second.skipped_duplicate, 3);
    }
}
