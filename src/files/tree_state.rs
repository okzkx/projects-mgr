//! 纯 Rust 懒加载工程目录树缓存与展开记忆管理（零界面框架依赖）。

use std::collections::{HashMap, HashSet};
use std::path::Path;

use serde::Serialize;

use crate::files::{DirEntryNode, list_directory};
use crate::model::{normalize_project_path, path_compare_key};

/// 展平后的单个可见目录树行
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FlatTreeRow {
    pub node: DirEntryNode,
    pub depth: usize,
    pub is_expanded: bool,
}

/// 单项目的纯 Rust 懒加载目录树状态
#[derive(Debug, Clone, Default)]
pub struct FileTreeState {
    pub project_root: Option<String>,
    pub expanded_dirs: HashSet<String>,
    pub dir_cache: HashMap<String, Vec<DirEntryNode>>,
    pub flat_rows: Vec<FlatTreeRow>,
    pub show_hidden: bool,
}

impl FileTreeState {
    /// 切换当前项目时初始化根目录单层缓存；若是同一项目则不重置已展开节点
    pub fn sync_project(&mut self, project_path: Option<&str>) -> bool {
        let next_norm = project_path
            .map(normalize_project_path)
            .filter(|p| !p.is_empty());
        let same = match (self.project_root.as_deref(), next_norm.as_deref()) {
            (Some(a), Some(b)) => path_compare_key(a) == path_compare_key(b),
            (None, None) => true,
            _ => false,
        };
        if same {
            return false;
        }

        self.project_root = next_norm;
        self.expanded_dirs.clear();
        self.dir_cache.clear();
        self.flat_rows.clear();

        if self.project_root.is_some() {
            self.load_dir_into_cache("");
            self.rebuild_flat_rows();
        }
        true
    }

    /// 懒加载展开或收起指定目录
    pub fn toggle_expand(&mut self, rel_dir: &str) {
        if self.expanded_dirs.contains(rel_dir) {
            self.expanded_dirs.remove(rel_dir);
        } else {
            if !self.dir_cache.contains_key(rel_dir) {
                self.load_dir_into_cache(rel_dir);
            }
            self.expanded_dirs.insert(rel_dir.to_string());
        }
        self.rebuild_flat_rows();
    }

    /// 确保目标目录处于展开态
    pub fn ensure_expanded(&mut self, rel_dir: &str) {
        if rel_dir.is_empty() {
            self.load_dir_into_cache("");
        } else {
            self.load_dir_into_cache(rel_dir);
            self.expanded_dirs.insert(rel_dir.to_string());
        }
        self.rebuild_flat_rows();
    }

    /// 折叠全部已展开目录
    pub fn collapse_all(&mut self) {
        self.expanded_dirs.clear();
        self.rebuild_flat_rows();
    }

    /// 切换是否显示点开头隐藏文件与目录，并刷新所有已展开层级
    pub fn toggle_show_hidden(&mut self) {
        self.show_hidden = !self.show_hidden;
        self.refresh_preserving_expanded();
    }

    /// 刷新根目录与所有已展开目录缓存，严格保持用户展开分支不丢失
    pub fn refresh_preserving_expanded(&mut self) {
        let Some(root_str) = self.project_root.clone() else {
            return;
        };
        let root = Path::new(&root_str);
        if !root.is_dir() {
            self.dir_cache.clear();
            self.flat_rows.clear();
            return;
        }

        let mut dirs_to_reload: Vec<String> = vec![String::new()];
        dirs_to_reload.extend(self.expanded_dirs.iter().cloned());

        let mut next_cache = HashMap::new();
        let mut surviving_expanded = HashSet::new();

        for rel in dirs_to_reload {
            if let Ok(children) = list_directory(root, &rel, self.show_hidden) {
                next_cache.insert(rel.clone(), children);
                if !rel.is_empty() {
                    surviving_expanded.insert(rel);
                }
            }
        }

        self.dir_cache = next_cache;
        self.expanded_dirs = surviving_expanded;
        self.rebuild_flat_rows();
    }

    fn load_dir_into_cache(&mut self, rel_dir: &str) {
        let Some(root_str) = self.project_root.as_deref() else {
            return;
        };
        let root = Path::new(root_str);
        if let Ok(entries) = list_directory(root, rel_dir, self.show_hidden) {
            self.dir_cache.insert(rel_dir.to_string(), entries);
        }
    }

    pub fn rebuild_flat_rows(&mut self) {
        let mut out = Vec::new();
        self.append_visible_children("", 0, &mut out);
        self.flat_rows = out;
    }

    fn append_visible_children(&self, parent_rel: &str, depth: usize, out: &mut Vec<FlatTreeRow>) {
        let Some(children) = self.dir_cache.get(parent_rel) else {
            return;
        };
        for child in children {
            let is_expanded = child.is_dir && self.expanded_dirs.contains(&child.rel_path);
            out.push(FlatTreeRow {
                node: child.clone(),
                depth,
                is_expanded,
            });
            if is_expanded {
                self.append_visible_children(&child.rel_path, depth + 1, out);
            }
        }
    }
}

pub fn parent_rel_of(rel_path: &str) -> String {
    match rel_path.rsplit_once('/') {
        Some((parent, _)) => parent.to_string(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn lazy_expands_and_preserves_expanded_dirs_on_external_refresh() {
        let tmp = TempDir::new().unwrap();
        fs::create_dir_all(tmp.path().join("src").join("ui")).unwrap();
        fs::write(tmp.path().join("src").join("lib.rs"), "").unwrap();
        fs::write(tmp.path().join("src").join("ui").join("mod.rs"), "").unwrap();
        fs::write(tmp.path().join("Cargo.toml"), "").unwrap();

        let mut state = FileTreeState::default();
        assert!(state.sync_project(Some(&tmp.path().to_string_lossy())));
        assert_eq!(state.flat_rows.len(), 2);
        assert!(!state.dir_cache.contains_key("src"));

        state.toggle_expand("src");
        state.toggle_expand("src/ui");
        assert_eq!(state.flat_rows.len(), 5);
        assert!(state.expanded_dirs.contains("src"));
        assert!(state.expanded_dirs.contains("src/ui"));

        fs::write(tmp.path().join("src").join("ui").join("theme.rs"), "").unwrap();
        state.refresh_preserving_expanded();
        assert!(state.expanded_dirs.contains("src"));
        assert!(state.expanded_dirs.contains("src/ui"));
        assert_eq!(state.flat_rows.len(), 6);
        assert!(
            state
                .flat_rows
                .iter()
                .any(|r| r.node.rel_path == "src/ui/theme.rs" && r.depth == 2)
        );

        state.collapse_all();
        assert_eq!(state.flat_rows.len(), 2);
    }
}
