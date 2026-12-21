//! 多项目清册数据模型、路径规范化工具与重名父目录提示计算。

use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

/// 单个被监控项目的基础清册条目
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectEntry {
    pub path: String,
    pub name: String,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub added_at: i64,
    #[serde(default)]
    pub last_opened: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// 持久化于 `%LOCALAPPDATA%\projects-mgr\state.json` 的多项目清册状态
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegistryState {
    #[serde(default = "default_registry_version")]
    pub version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_project: Option<String>,
    #[serde(default)]
    pub projects: Vec<ProjectEntry>,
}

fn default_registry_version() -> u32 {
    1
}

impl Default for RegistryState {
    fn default() -> Self {
        Self {
            version: default_registry_version(),
            last_project: None,
            projects: Vec::new(),
        }
    }
}

/// 移除项目后的短期撤销快照，用于在 Toast 点击撤销时原位恢复
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemovedProjectSnapshot {
    pub entry: ProjectEntry,
    pub original_index: usize,
    pub was_selected: bool,
}

/// 父目录两层批量扫描发现的候选目录
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScannedProjectCandidate {
    pub path: String,
    pub name: String,
    pub parent_hint: Option<String>,
    pub is_git_repo: bool,
    pub has_steps_dir: bool,
    pub already_added: bool,
}

/// 规范化本地目录路径：去首尾空白与引号、剥离 Windows `\\?\` 扩展前缀、统一分隔符并去除非根末尾斜杠
pub fn normalize_project_path(raw: &str) -> String {
    let trimmed = raw
        .trim()
        .trim_matches('"')
        .trim_matches('\'')
        .trim();
    if trimmed.is_empty() {
        return String::new();
    }

    let stripped = trimmed
        .strip_prefix(r"\\?\UNC\")
        .map(|rest| format!(r"\\{rest}"))
        .or_else(|| trimmed.strip_prefix(r"\\?\").map(ToOwned::to_owned))
        .unwrap_or_else(|| trimmed.to_string());

    #[cfg(target_os = "windows")]
    let mut normalized = stripped.replace('/', "\\");
    #[cfg(not(target_os = "windows"))]
    let mut normalized = stripped;

    // 折叠中间重复分隔符（保留开头的 UNC `\\`）
    #[cfg(target_os = "windows")]
    {
        if let Some(rest) = normalized.strip_prefix(r"\\") {
            let mut collapsed = String::from(r"\\");
            let mut prev_sep = false;
            for ch in rest.chars() {
                if ch == '\\' {
                    if !prev_sep {
                        collapsed.push(ch);
                        prev_sep = true;
                    }
                } else {
                    collapsed.push(ch);
                    prev_sep = false;
                }
            }
            normalized = collapsed;
        } else {
            let mut collapsed = String::with_capacity(normalized.len());
            let mut prev_sep = false;
            for ch in normalized.chars() {
                if ch == '\\' {
                    if !prev_sep {
                        collapsed.push(ch);
                        prev_sep = true;
                    }
                } else {
                    collapsed.push(ch);
                    prev_sep = false;
                }
            }
            normalized = collapsed;
        }
    }

    // 去除末尾多余斜杠，但保留盘符根（如 `D:\`）或 POSIX `/`
    while normalized.len() > 1 && (normalized.ends_with('\\') || normalized.ends_with('/')) {
        if cfg!(target_os = "windows")
            && normalized.len() == 3
            && normalized.as_bytes()[1] == b':'
        {
            break;
        }
        normalized.pop();
    }

    // Windows 盘符统一大写，避免 `d:\foo` 与 `D:\foo` 视觉割裂
    #[cfg(target_os = "windows")]
    {
        let bytes = normalized.as_bytes();
        if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
            let upper = (bytes[0] as char).to_ascii_uppercase();
            normalized.replace_range(0..1, &upper.to_string());
        }
    }

    normalized
}

/// 生成用于去重与查表的规范化路径键（Windows 忽略大小写）
pub fn path_compare_key(path: &str) -> String {
    let norm = normalize_project_path(path);
    #[cfg(target_os = "windows")]
    {
        norm.to_ascii_lowercase()
    }
    #[cfg(not(target_os = "windows"))]
    {
        norm
    }
}

/// 从规范化路径提取易读项目名（根目录时返回完整盘符路径）
pub fn project_name_from_path(path: &str) -> String {
    let norm = normalize_project_path(path);
    if norm.is_empty() {
        return String::new();
    }
    Path::new(&norm)
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .unwrap_or(norm)
}

/// 当清册中存在重名项目时，为每个重名项目计算父目录区分提示（key 为 `path_compare_key`）
pub fn compute_parent_hints(projects: &[ProjectEntry]) -> HashMap<String, String> {
    let mut name_counts: HashMap<String, usize> = HashMap::new();
    for item in projects {
        *name_counts
            .entry(item.name.to_ascii_lowercase())
            .or_insert(0) += 1;
    }

    let mut hints = HashMap::new();
    for item in projects {
        if name_counts
            .get(&item.name.to_ascii_lowercase())
            .copied()
            .unwrap_or(0)
            > 1
            && let Some(parent_name) = Path::new(&item.path)
                .parent()
                .and_then(|p| p.file_name().or_else(|| p.as_os_str().into()))
                .and_then(|s| s.to_str())
                .filter(|s| !s.is_empty())
        {
            hints.insert(path_compare_key(&item.path), parent_name.to_string());
        }
    }
    hints
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_windows_paths_and_dedup_keys() {
        let a = normalize_project_path(r#"  "d:/Workspace/GithubSelf/projects-mgr/"  "#);
        let b = normalize_project_path(r"\\?\D:\Workspace\\GithubSelf\projects-mgr");
        assert_eq!(a, r"D:\Workspace\GithubSelf\projects-mgr");
        assert_eq!(b, r"D:\Workspace\GithubSelf\projects-mgr");
        assert_eq!(
            path_compare_key(r"d:\Workspace\Projects-Mgr\"),
            path_compare_key(r"D:\workspace\projects-mgr")
        );
        assert_eq!(normalize_project_path(r"d:\"), r"D:\");
    }

    #[test]
    fn computes_parent_hints_only_for_duplicate_names() {
        let projects = vec![
            ProjectEntry {
                path: r"D:\Work\Alpha\api".to_string(),
                name: "api".to_string(),
                ..Default::default()
            },
            ProjectEntry {
                path: r"D:\Personal\Beta\api".to_string(),
                name: "api".to_string(),
                ..Default::default()
            },
            ProjectEntry {
                path: r"D:\Work\projects-mgr".to_string(),
                name: "projects-mgr".to_string(),
                ..Default::default()
            },
        ];

        let hints = compute_parent_hints(&projects);
        assert_eq!(
            hints.get(&path_compare_key(r"D:\Work\Alpha\api")).map(String::as_str),
            Some("Alpha")
        );
        assert_eq!(
            hints
                .get(&path_compare_key(r"D:\Personal\Beta\api"))
                .map(String::as_str),
            Some("Beta")
        );
        assert!(!hints.contains_key(&path_compare_key(r"D:\Work\projects-mgr")));
    }
}
