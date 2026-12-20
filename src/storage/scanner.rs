//! 父目录两层批量扫描器：自动识别 Git 仓库、含 `.agents/steps` 工程与普通子目录，跳过构建与依赖噪声目录。

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use anyhow::{Result, bail};

use crate::model::{
    ScannedProjectCandidate, normalize_project_path, path_compare_key, project_name_from_path,
};

const IGNORED_DIR_NAMES: &[&str] = &[
    ".git",
    ".hg",
    ".svn",
    ".agents",
    ".vscode",
    ".idea",
    ".vs",
    "node_modules",
    "target",
    "dist",
    "build",
    "out",
    ".next",
    ".nuxt",
    ".venv",
    "venv",
    "__pycache__",
    "Library",
    "Temp",
    "Obj",
    "Logs",
    "bin",
    "obj",
    "$RECYCLE.BIN",
    "System Volume Information",
];

/// 检查目录是否为 Git 仓库（支持标准 `.git` 目录和 worktree `.git` 文件）
pub fn is_git_directory(dir: &Path) -> bool {
    dir.join(".git").exists()
}

/// 严格按项目红线检查 `<目录>/.agents/steps` 是否存在（绝不回退其他历史路径）
pub fn has_strict_steps_directory(dir: &Path) -> bool {
    dir.join(".agents").join("steps").is_dir()
}

/// 扫描父目录下最多 2 层子目录，返回有序候选列表（Git/步骤工程优先）
pub fn scan_parent_directory(
    parent: &Path,
    existing_keys: &HashSet<String>,
) -> Result<Vec<ScannedProjectCandidate>> {
    if !parent.exists() || !parent.is_dir() {
        bail!("待扫描父目录不存在或不是文件夹：{}", parent.display());
    }

    let mut results = Vec::new();
    let mut seen_keys = HashSet::new();

    let level1_entries = match fs::read_dir(parent) {
        Ok(rd) => rd,
        Err(err) => bail!("无法读取父目录 {}：{err}", parent.display()),
    };

    for entry in level1_entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(dir_name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if should_skip_dir(dir_name) {
            continue;
        }

        let is_git = is_git_directory(&path);
        let has_steps = has_strict_steps_directory(&path);

        if is_git || has_steps {
            push_candidate(&mut results, &mut seen_keys, &path, None, is_git, has_steps, existing_keys);
            // 第 1 层本身已是明确工程，不再继续深入第 2 层，防止把内部子模块误扫为顶层项目
            continue;
        }

        // 第 1 层为普通分组目录：继续向下探查第 2 层
        let mut found_level2_project = false;
        if let Ok(level2_entries) = fs::read_dir(&path) {
            for sub in level2_entries.flatten() {
                let sub_path = sub.path();
                if !sub_path.is_dir() {
                    continue;
                }
                let Some(sub_name) = sub_path.file_name().and_then(|s| s.to_str()) else {
                    continue;
                };
                if should_skip_dir(sub_name) {
                    continue;
                }

                let sub_git = is_git_directory(&sub_path);
                let sub_steps = has_strict_steps_directory(&sub_path);
                if sub_git || sub_steps {
                    found_level2_project = true;
                    push_candidate(
                        &mut results,
                        &mut seen_keys,
                        &sub_path,
                        Some(dir_name.to_string()),
                        sub_git,
                        sub_steps,
                        existing_keys,
                    );
                }
            }
        }

        // 若该第 1 层目录下没有发现任何第 2 层 Git/步骤工程，则把它作为普通目录候选列出
        if !found_level2_project {
            push_candidate(&mut results, &mut seen_keys, &path, None, false, false, existing_keys);
        }
    }

    // 排序：同时含 Git 与步骤 > 含步骤 > 含 Git > 普通目录，同级按名称升序
    results.sort_by(|a, b| {
        let rank_a = candidate_rank(a);
        let rank_b = candidate_rank(b);
        rank_b
            .cmp(&rank_a)
            .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
    });

    Ok(results)
}

fn should_skip_dir(name: &str) -> bool {
    if name.starts_with('.') && name != ".agents" {
        return true;
    }
    IGNORED_DIR_NAMES
        .iter()
        .any(|ignored| ignored.eq_ignore_ascii_case(name))
}

fn candidate_rank(c: &ScannedProjectCandidate) -> u8 {
    match (c.is_git_repo, c.has_steps_dir) {
        (true, true) => 3,
        (false, true) => 2,
        (true, false) => 1,
        (false, false) => 0,
    }
}

fn push_candidate(
    results: &mut Vec<ScannedProjectCandidate>,
    seen_keys: &mut HashSet<String>,
    path: &Path,
    parent_hint: Option<String>,
    is_git_repo: bool,
    has_steps_dir: bool,
    existing_keys: &HashSet<String>,
) {
    let norm = normalize_project_path(&path.to_string_lossy());
    if norm.is_empty() {
        return;
    }
    let key = path_compare_key(&norm);
    if !seen_keys.insert(key.clone()) {
        return;
    }
    results.push(ScannedProjectCandidate {
        name: project_name_from_path(&norm),
        already_added: existing_keys.contains(&key),
        path: norm,
        parent_hint,
        is_git_repo,
        has_steps_dir,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn scans_two_levels_and_classifies_projects_accurately() {
        let root = TempDir::new().unwrap();

        // 1. 第 1 层：同时含 Git 与 .agents/steps
        let full_proj = root.path().join("full-project");
        fs::create_dir_all(full_proj.join(".git")).unwrap();
        fs::create_dir_all(full_proj.join(".agents").join("steps")).unwrap();
        // 内部嵌套子目录不应被重复扫出
        fs::create_dir_all(full_proj.join("nested-sub").join(".git")).unwrap();

        // 2. 第 1 层分组目录，第 2 层包含纯 Git 与纯步骤目录
        let group = root.path().join("group-folder");
        fs::create_dir_all(group.join("git-only").join(".git")).unwrap();
        fs::create_dir_all(group.join("steps-only").join(".agents").join("steps")).unwrap();
        // 仅含历史路径 .agents/docs/开发步骤，严禁误判为 has_steps_dir
        fs::create_dir_all(group.join("legacy-only").join(".agents").join("docs").join("开发步骤"))
            .unwrap();

        // 3. 第 1 层普通目录
        fs::create_dir_all(root.path().join("plain-notes")).unwrap();

        // 4. 噪声目录应跳过
        fs::create_dir_all(root.path().join("node_modules").join("pkg").join(".git")).unwrap();
        fs::create_dir_all(root.path().join("target").join("debug")).unwrap();

        let mut existing = HashSet::new();
        existing.insert(path_compare_key(&full_proj.to_string_lossy()));

        let scanned = scan_parent_directory(root.path(), &existing).unwrap();
        let names: Vec<&str> = scanned.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, vec!["full-project", "steps-only", "git-only", "plain-notes"]);

        assert!(scanned[0].is_git_repo && scanned[0].has_steps_dir && scanned[0].already_added);
        assert!(!scanned[1].is_git_repo && scanned[1].has_steps_dir);
        assert_eq!(scanned[1].parent_hint.as_deref(), Some("group-folder"));
        assert!(scanned[2].is_git_repo && !scanned[2].has_steps_dir);
        assert!(!scanned[3].is_git_repo && !scanned[3].has_steps_dir);
    }
}
