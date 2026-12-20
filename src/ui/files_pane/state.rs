//! 文件专题工作区状态管理：按需懒加载目录缓存、展开记忆保持、右键菜单与新建/重命名对话框状态。

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use gpui::{ScrollStrategy, UniformListScrollHandle};

use crate::files::{
    ContentSearchResult, DirEntryNode, FuzzyFileMatch, GitFileBadgeMap, InFileMatch, LoadedFile,
    ProjectFileIndex, find_all_in_lines, list_directory,
};
use crate::model::{normalize_project_path, path_compare_key};
use crate::ui::files_pane::tabs::OpenFileTab;

/// 文件专题左侧栏模式（工程目录树 vs 全文搜索面板）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FilesLeftPanelMode {
    #[default]
    Tree,
    Search,
}

/// 展平后的单个可见目录树行（供虚拟滚动列表等高渲染）
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlatTreeRow {
    pub node: DirEntryNode,
    pub depth: usize,
    pub is_expanded: bool,
}

/// 右键菜单浮层状态
#[derive(Debug, Clone, PartialEq)]
pub struct ContextMenuState {
    pub target_rel: String,
    pub is_dir: bool,
    pub x: f32,
    pub y: f32,
}

/// 新建/重命名小弹窗模式
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileDialogMode {
    CreateFile { parent_rel: String },
    CreateFolder { parent_rel: String },
    Rename { old_rel: String, current_name: String },
}

impl FileDialogMode {
    pub fn title(&self) -> &'static str {
        match self {
            Self::CreateFile { .. } => "新建文件",
            Self::CreateFolder { .. } => "新建文件夹",
            Self::Rename { .. } => "重命名",
        }
    }

    pub fn placeholder(&self) -> &'static str {
        match self {
            Self::CreateFile { .. } => "输入文件名，例如 notes.md",
            Self::CreateFolder { .. } => "输入文件夹名，例如 utils",
            Self::Rename { .. } => "输入新的文件或文件夹名称",
        }
    }
}

/// 单个项目的文件专题 UI 状态
#[derive(Debug, Clone)]
pub struct FilesWorkspaceState {
    pub project_root: Option<String>,
    pub expanded_dirs: HashSet<String>,
    pub dir_cache: HashMap<String, Vec<DirEntryNode>>,
    pub flat_rows: Vec<FlatTreeRow>,
    pub show_hidden: bool,
    pub git_badges: GitFileBadgeMap,
    pub selected_rel_path: Option<String>,
    pub context_menu: Option<ContextMenuState>,
    pub entry_dialog: Option<FileDialogMode>,
    pub entry_dialog_error: Option<String>,
    pub tree_width: f32,
    pub open_tabs: Vec<OpenFileTab>,
    pub active_tab_rel: Option<String>,
    pub code_scroll_handle: UniformListScrollHandle,
    pub find_bar_open: bool,
    pub find_query: String,
    pub find_matches: Vec<InFileMatch>,
    pub find_current_idx: usize,
    pub editing_line_idx: usize,
    pub show_md_toc: bool,

    // 2.3 快速定位（Ctrl+P）与全工程内容检索（Ctrl+Shift+F）
    pub left_panel_mode: FilesLeftPanelMode,
    pub file_index: Option<Arc<ProjectFileIndex>>,
    pub is_indexing_files: bool,
    pub quick_open_visible: bool,
    pub quick_open_query: String,
    pub quick_open_results: Vec<FuzzyFileMatch>,
    pub quick_open_selected_idx: usize,
    pub content_search_query: String,
    pub content_search_case_sensitive: bool,
    pub content_search_use_regex: bool,
    pub content_search_running: bool,
    pub content_search_error: Option<String>,
    pub content_search_result: ContentSearchResult,
    pub content_search_collapsed_files: HashSet<String>,
    pub content_search_cancel: Option<Arc<AtomicBool>>,
    pub content_search_generation: u64,
}

impl Default for FilesWorkspaceState {
    fn default() -> Self {
        Self {
            project_root: None,
            expanded_dirs: HashSet::new(),
            dir_cache: HashMap::new(),
            flat_rows: Vec::new(),
            show_hidden: false,
            git_badges: GitFileBadgeMap::default(),
            selected_rel_path: None,
            context_menu: None,
            entry_dialog: None,
            entry_dialog_error: None,
            tree_width: 268.0,
            open_tabs: Vec::new(),
            active_tab_rel: None,
            code_scroll_handle: UniformListScrollHandle::new(),
            find_bar_open: false,
            find_query: String::new(),
            find_matches: Vec::new(),
            find_current_idx: 0,
            editing_line_idx: 0,
            show_md_toc: true,
            left_panel_mode: FilesLeftPanelMode::Tree,
            file_index: None,
            is_indexing_files: false,
            quick_open_visible: false,
            quick_open_query: String::new(),
            quick_open_results: Vec::new(),
            quick_open_selected_idx: 0,
            content_search_query: String::new(),
            content_search_case_sensitive: false,
            content_search_use_regex: false,
            content_search_running: false,
            content_search_error: None,
            content_search_result: ContentSearchResult::default(),
            content_search_collapsed_files: HashSet::new(),
            content_search_cancel: None,
            content_search_generation: 0,
        }
    }
}

impl FilesWorkspaceState {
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
        self.git_badges = GitFileBadgeMap::default();
        self.selected_rel_path = None;
        self.context_menu = None;
        self.entry_dialog = None;
        self.entry_dialog_error = None;
        self.open_tabs.clear();
        self.active_tab_rel = None;
        self.find_bar_open = false;
        self.find_query.clear();
        self.find_matches.clear();
        self.find_current_idx = 0;
        self.editing_line_idx = 0;
        if let Some(cancel) = self.content_search_cancel.take() {
            cancel.store(true, Ordering::Relaxed);
        }
        self.file_index = None;
        self.is_indexing_files = false;
        self.quick_open_visible = false;
        self.quick_open_query.clear();
        self.quick_open_results.clear();
        self.quick_open_selected_idx = 0;
        self.content_search_running = false;
        self.content_search_error = None;
        self.content_search_result = ContentSearchResult::default();
        self.content_search_collapsed_files.clear();
        self.content_search_generation = self.content_search_generation.wrapping_add(1);

        if self.project_root.is_some() {
            self.load_dir_into_cache("");
            self.rebuild_flat_rows();
        }
        true
    }

    /// 打开或激活已有文件标签（按相对路径去重）
    pub fn open_or_activate_tab(&mut self, loaded: LoadedFile) {
        let rel = loaded.rel_path.clone();
        if self.open_tabs.iter().any(|t| t.rel_path == rel) {
            self.active_tab_rel = Some(rel);
            return;
        }
        self.open_tabs.push(OpenFileTab::from_loaded(loaded));
        self.active_tab_rel = Some(rel);
    }

    pub fn active_tab(&self) -> Option<&OpenFileTab> {
        let rel = self.active_tab_rel.as_deref()?;
        self.open_tabs.iter().find(|t| t.rel_path == rel)
    }

    pub fn active_tab_mut(&mut self) -> Option<&mut OpenFileTab> {
        let rel = self.active_tab_rel.clone()?;
        self.open_tabs.iter_mut().find(|t| t.rel_path == rel)
    }

    pub fn find_tab(&self, rel_path: &str) -> Option<&OpenFileTab> {
        self.open_tabs.iter().find(|t| t.rel_path == rel_path)
    }

    pub fn close_tab(&mut self, rel_path: &str) {
        let Some(idx) = self.open_tabs.iter().position(|t| t.rel_path == rel_path) else {
            return;
        };
        self.open_tabs.remove(idx);
        if self.active_tab_rel.as_deref() == Some(rel_path) {
            self.active_tab_rel = self
                .open_tabs
                .get(idx.min(self.open_tabs.len().saturating_sub(1)))
                .map(|t| t.rel_path.clone());
        }
    }

    pub fn close_other_tabs(&mut self, keep_rel: &str) {
        self.open_tabs.retain(|t| t.rel_path == keep_rel || t.dirty);
        if self
            .open_tabs
            .iter()
            .any(|t| t.rel_path == keep_rel)
        {
            self.active_tab_rel = Some(keep_rel.to_string());
        }
    }

    /// 重新计算当前激活标签的页内搜索命中列表
    pub fn recompute_in_file_find(&mut self) {
        self.find_matches.clear();
        self.find_current_idx = 0;
        if self.find_query.is_empty() {
            return;
        }
        if let Some(tab) = self.active_tab() {
            self.find_matches = find_all_in_lines(tab.lines_for_display(), &self.find_query, false);
        }
    }

    /// 滚动并高亮到当前标签指定 1-based 行号（供页内查找、2.3 全文搜索与步骤 5 跨专题跳转复用）
    pub fn scroll_to_line(&mut self, line_1based: usize) {
        let zero_idx = line_1based.saturating_sub(1);
        if let Some(tab) = self.active_tab_mut() {
            let max_idx = tab.lines_for_display().len().saturating_sub(1);
            let clamped = zero_idx.min(max_idx);
            tab.highlight_line = Some(clamped + 1);
            self.code_scroll_handle
                .scroll_to_item(clamped, ScrollStrategy::Center);
        }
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

    /// 确保目标目录处于展开态（如右键在该目录下新建子项后自动展开）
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
        self.file_index = None;
        self.rebuild_flat_rows();
    }

    /// 按当前输入刷新 `Ctrl+P` 快速定位候选列表
    pub fn recompute_quick_open(&mut self) {
        self.quick_open_selected_idx = 0;
        if let Some(index) = self.file_index.as_ref() {
            self.quick_open_results = index.fuzzy_search(&self.quick_open_query, 40);
        } else {
            self.quick_open_results.clear();
        }
    }

    /// 折叠或展开全文搜索结果中的某个文件分组
    pub fn toggle_search_file_collapsed(&mut self, rel_path: &str) {
        if self.content_search_collapsed_files.contains(rel_path) {
            self.content_search_collapsed_files.remove(rel_path);
        } else {
            self.content_search_collapsed_files
                .insert(rel_path.to_string());
        }
    }

    /// 获取当前新建操作应落入的目标父目录（选中目录则落入该目录，选中文件则落入其所在父目录）
    pub fn active_create_parent_rel(&self) -> String {
        let Some(selected) = self.selected_rel_path.as_deref() else {
            return String::new();
        };
        if let Some(row) = self
            .flat_rows
            .iter()
            .find(|r| r.node.rel_path == selected)
        {
            if row.node.is_dir {
                return row.node.rel_path.clone();
            }
            return parent_rel_of(&row.node.rel_path);
        }
        String::new()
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

        let mut state = FilesWorkspaceState::default();
        assert!(state.sync_project(Some(&tmp.path().to_string_lossy())));
        // 初始只加载顶层 2 项（src 与 Cargo.toml），不会预先扫描 src/ui
        assert_eq!(state.flat_rows.len(), 2);
        assert!(!state.dir_cache.contains_key("src"));

        // 展开 src，再展开 src/ui
        state.toggle_expand("src");
        state.toggle_expand("src/ui");
        assert_eq!(state.flat_rows.len(), 5);
        assert!(state.expanded_dirs.contains("src"));
        assert!(state.expanded_dirs.contains("src/ui"));

        // 模拟外部新增文件并触发静默刷新，展开状态必须保持不合拢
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

        // 全部折叠
        state.collapse_all();
        assert_eq!(state.flat_rows.len(), 2);
    }

    #[test]
    fn deduplicates_and_closes_open_file_tabs_cleanly() {
        let tmp = TempDir::new().unwrap();
        fs::write(tmp.path().join("a.rs"), "fn a() {}\n").unwrap();
        fs::write(tmp.path().join("b.rs"), "fn b() {}\n").unwrap();
        fs::write(tmp.path().join("c.rs"), "fn c() {}\n").unwrap();

        let mut state = FilesWorkspaceState::default();
        let a = crate::files::load_file_for_preview(tmp.path(), "a.rs").unwrap();
        let b = crate::files::load_file_for_preview(tmp.path(), "b.rs").unwrap();
        let c = crate::files::load_file_for_preview(tmp.path(), "c.rs").unwrap();

        state.open_or_activate_tab(a.clone());
        state.open_or_activate_tab(b);
        state.open_or_activate_tab(c);
        assert_eq!(state.open_tabs.len(), 3);
        assert_eq!(state.active_tab_rel.as_deref(), Some("c.rs"));

        // 重复打开 a.rs 应仅激活而不重复新增标签
        state.open_or_activate_tab(a);
        assert_eq!(state.open_tabs.len(), 3);
        assert_eq!(state.active_tab_rel.as_deref(), Some("a.rs"));

        // 关闭当前激活标签后应平滑切到相邻标签
        state.close_tab("a.rs");
        assert_eq!(state.open_tabs.len(), 2);
        assert_eq!(state.active_tab_rel.as_deref(), Some("b.rs"));

        // 关闭其他未修改标签
        state.close_other_tabs("b.rs");
        assert_eq!(state.open_tabs.len(), 1);
        assert_eq!(state.active_tab_rel.as_deref(), Some("b.rs"));
    }
}
