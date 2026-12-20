//! 主工作台根视图 ProjectsMgrApp：协调默认米黄色主题、多项目清册、后台并发刷新、防抖监听与侧栏/弹窗交互。

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui::{
    App, Context, FocusHandle, Focusable, KeyBinding, Window, actions, div, prelude::*, rgb,
};

use crate::logging;
use crate::model::{
    ActiveTopic, ProjectEntry, ProjectSummary, RemovedProjectSnapshot, ScannedProjectCandidate,
    SidebarFilter, SidebarSort, compute_parent_hints, path_compare_key,
};
use crate::monitor::{
    DEFAULT_DEBOUNCE_WINDOW, MonitorEngine, ProjectWatcher, WatchEvent,
};
use crate::storage::{
    LegacyImportPreview, ProjectStore, import_from_legacy_plugins, preview_legacy_plugins,
    scan_parent_directory,
};
use crate::ui::add_project_modal::{AddModalTab, render_add_project_modal};
use crate::ui::sidebar::render_sidebar;
use crate::ui::statusbar::render_statusbar;
use crate::ui::theme::{ThemePalette, metrics};
use crate::ui::topbar::render_topbar;
use crate::ui::workspace_placeholder::render_workspace_area;

actions!(
    projects_mgr_nav,
    [
        TopicSteps,
        TopicGit,
        TopicFiles,
        ToggleSidebar,
        RefreshAll,
        QuitApp,
    ]
);

/// 绑定应用级全局快捷键
pub fn bind_app_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-1", TopicSteps, None),
        KeyBinding::new("ctrl-2", TopicGit, None),
        KeyBinding::new("ctrl-3", TopicFiles, None),
        KeyBinding::new("ctrl-b", ToggleSidebar, None),
        KeyBinding::new("ctrl-r", RefreshAll, None),
        KeyBinding::new("ctrl-q", QuitApp, None),
    ]);
}

/// 桌面工作台主根视图
pub struct ProjectsMgrApp {
    pub focus_handle: FocusHandle,
    pub theme: ThemePalette,
    pub store: ProjectStore,
    pub monitor: Arc<MonitorEngine>,
    pub watcher: Option<ProjectWatcher>,
    pub summaries: HashMap<String, ProjectSummary>,
    pub parent_hints: HashMap<String, String>,
    pub selected_project: Option<String>,
    pub active_topic: ActiveTopic,
    pub sidebar_collapsed: bool,
    pub sidebar_width: f32,
    pub sidebar_query: String,
    pub sidebar_filter: SidebarFilter,
    pub sidebar_sort: SidebarSort,
    pub last_removed: Option<RemovedProjectSnapshot>,
    pub is_refreshing: bool,
    pub status_notice: String,

    // 添加项目三模式弹窗状态
    pub add_modal_open: bool,
    pub add_modal_tab: AddModalTab,
    pub single_path_draft: String,
    pub scan_parent_draft: String,
    pub scan_candidates: Vec<ScannedProjectCandidate>,
    pub scan_selected_keys: HashSet<String>,
    pub is_scanning_dir: bool,
    pub legacy_preview: LegacyImportPreview,
    pub modal_feedback: Option<String>,
}

impl ProjectsMgrApp {
    pub fn new(
        state_dir: Option<PathBuf>,
        initial_target_dir: Option<PathBuf>,
        initial_topic: Option<ActiveTopic>,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut store = match state_dir {
            Some(dir) => ProjectStore::open_in_dir(dir),
            None => ProjectStore::open_default(),
        }
        .unwrap_or_else(|err| {
            logging::warn("app", format!("打开默认清册失败，回退当前临时目录: {err}"));
            ProjectStore::open_in_dir(std::env::temp_dir().join("projects-mgr-fallback"))
                .expect("无法初始化回退清册目录")
        });

        let mut selected_project = store.last_project().map(ToOwned::to_owned);
        if let Some(target) = initial_target_dir
            && target.is_dir()
            && let Ok((entry, _)) = store.add_project(&target.to_string_lossy())
        {
            let _ = store.touch_last_opened(&entry.path);
            selected_project = Some(entry.path);
        }
        if selected_project.is_none() {
            selected_project = store.projects().first().map(|p| p.path.clone());
        }

        let parent_hints = compute_parent_hints(store.projects());
        let (watcher, watch_rx) = match ProjectWatcher::start(DEFAULT_DEBOUNCE_WINDOW) {
            Ok((mut w, rx)) => {
                let paths: Vec<String> = store.projects().iter().map(|p| p.path.clone()).collect();
                w.set_watched_projects(&paths);
                (Some(w), Some(rx))
            }
            Err(err) => {
                logging::warn("watcher", format!("初始化文件防抖监听失败（不影响手动刷新）: {err}"));
                (None, None)
            }
        };

        let mut app = Self {
            focus_handle: cx.focus_handle(),
            theme: ThemePalette::default(),
            store,
            monitor: Arc::new(MonitorEngine::new()),
            watcher,
            summaries: HashMap::new(),
            parent_hints,
            selected_project,
            active_topic: initial_topic.unwrap_or_default(),
            sidebar_collapsed: false,
            sidebar_width: metrics::DEFAULT_SIDEBAR_WIDTH,
            sidebar_query: String::new(),
            sidebar_filter: SidebarFilter::All,
            sidebar_sort: SidebarSort::Default,
            last_removed: None,
            is_refreshing: false,
            status_notice: "就绪".to_string(),
            add_modal_open: false,
            add_modal_tab: AddModalTab::SinglePath,
            single_path_draft: String::new(),
            scan_parent_draft: String::new(),
            scan_candidates: Vec::new(),
            scan_selected_keys: HashSet::new(),
            is_scanning_dir: false,
            legacy_preview: LegacyImportPreview::default(),
            modal_feedback: None,
        };

        if let Some(rx) = watch_rx {
            app.spawn_watch_listener(rx, cx);
        }

        if !app.store.projects().is_empty() {
            app.refresh_all_projects(true, cx);
        }
        app
    }

    fn spawn_watch_listener(
        &self,
        rx: std::sync::mpsc::Receiver<WatchEvent>,
        cx: &mut Context<Self>,
    ) {
        let rx_shared = Arc::new(Mutex::new(rx));
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(250))
                    .await;
                let mut dirty_paths = Vec::new();
                if let Ok(guard) = rx_shared.lock() {
                    while let Ok(WatchEvent::ProjectDirty(path)) = guard.try_recv() {
                        dirty_paths.push(path);
                    }
                }
                if dirty_paths.is_empty() {
                    continue;
                }
                let updated = this.update(cx, |this, cx| {
                    for path in dirty_paths {
                        this.monitor.invalidate(&path);
                        this.refresh_single_project(&path, cx);
                    }
                });
                if updated.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    fn sync_watcher_roots(&mut self) {
        if let Some(watcher) = self.watcher.as_mut() {
            let paths: Vec<String> = self.store.projects().iter().map(|p| p.path.clone()).collect();
            watcher.set_watched_projects(&paths);
        }
    }

    pub fn active_project_entry(&self) -> Option<&ProjectEntry> {
        let selected = self.selected_project.as_deref()?;
        self.store.find_by_path(selected)
    }

    pub fn active_project_summary(&self) -> Option<&ProjectSummary> {
        let selected = self.selected_project.as_deref()?;
        self.summaries.get(&path_compare_key(selected))
    }

    pub fn select_project(&mut self, path: &str, cx: &mut Context<Self>) {
        if let Some(entry) = self.store.find_by_path(path).cloned() {
            let _ = self.store.touch_last_opened(&entry.path);
            self.selected_project = Some(entry.path);
            cx.notify();
        }
    }

    pub fn select_topic(&mut self, topic: ActiveTopic, cx: &mut Context<Self>) {
        if self.active_topic != topic {
            self.active_topic = topic;
            cx.notify();
        }
    }

    pub fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.sidebar_collapsed = !self.sidebar_collapsed;
        cx.notify();
    }

    pub fn set_sidebar_filter(&mut self, filter: SidebarFilter, cx: &mut Context<Self>) {
        self.sidebar_filter = filter;
        cx.notify();
    }

    pub fn set_sidebar_sort(&mut self, sort: SidebarSort, cx: &mut Context<Self>) {
        self.sidebar_sort = sort;
        cx.notify();
    }

    pub fn set_sidebar_query(&mut self, query: String, cx: &mut Context<Self>) {
        self.sidebar_query = query;
        cx.notify();
    }

    pub fn paste_sidebar_query_from_clipboard(&mut self, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            self.sidebar_query = text.trim().to_string();
            cx.notify();
        }
    }

    pub fn toggle_pin_project(&mut self, path: &str, cx: &mut Context<Self>) {
        if let Ok(Some(pinned)) = self.store.toggle_pin(path) {
            self.status_notice = if pinned { "已置顶项目" } else { "已取消置顶" }.to_string();
            cx.notify();
        }
    }

    pub fn request_remove_project(&mut self, path: &str, cx: &mut Context<Self>) {
        self.execute_remove_project(path, cx);
    }

    pub fn execute_remove_project(&mut self, path: &str, cx: &mut Context<Self>) {
        if let Ok(Some(snap)) = self.store.remove_project(path) {
            let name = snap.entry.name.clone();
            if self
                .selected_project
                .as_deref()
                .is_some_and(|p| path_compare_key(p) == path_compare_key(path))
            {
                self.selected_project = self.store.projects().first().map(|p| p.path.clone());
            }
            self.parent_hints = compute_parent_hints(self.store.projects());
            self.sync_watcher_roots();
            self.last_removed = Some(snap);
            self.status_notice = format!("已移除「{name}」（可撤销）");
            cx.notify();
        }
    }

    pub fn undo_last_remove(&mut self, cx: &mut Context<Self>) {
        let Some(snap) = self.last_removed.take() else {
            return;
        };
        let path = snap.entry.path.clone();
        let name = snap.entry.name.clone();
        let was_selected = snap.was_selected;
        if let Ok(true) = self.store.undo_remove(snap) {
            if was_selected {
                self.selected_project = Some(path.clone());
            }
            self.parent_hints = compute_parent_hints(self.store.projects());
            self.sync_watcher_roots();
            self.status_notice = format!("已恢复项目「{name}」");
            self.refresh_single_project(&path, cx);
        }
    }

    pub fn open_add_project_action(&mut self, cx: &mut Context<Self>) {
        self.add_modal_open = true;
        self.modal_feedback = None;
        self.legacy_preview = preview_legacy_plugins();
        cx.notify();
    }

    pub fn close_add_modal(&mut self, cx: &mut Context<Self>) {
        self.add_modal_open = false;
        self.modal_feedback = None;
        cx.notify();
    }

    pub fn set_add_modal_tab(&mut self, tab: AddModalTab, cx: &mut Context<Self>) {
        self.add_modal_tab = tab;
        self.modal_feedback = None;
        if tab == AddModalTab::LegacyImport {
            self.legacy_preview = preview_legacy_plugins();
        }
        cx.notify();
    }

    pub fn paste_single_path_from_clipboard(&mut self, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            self.single_path_draft = text.trim().to_string();
            self.modal_feedback = None;
            cx.notify();
        }
    }

    pub fn fill_single_path_with_cwd(&mut self, cx: &mut Context<Self>) {
        if let Ok(cwd) = std::env::current_dir() {
            self.single_path_draft = cwd.to_string_lossy().to_string();
            self.modal_feedback = None;
            cx.notify();
        }
    }

    pub fn submit_single_path_add(&mut self, cx: &mut Context<Self>) {
        let raw = self.single_path_draft.trim().to_string();
        if raw.is_empty() {
            self.modal_feedback = Some("请先输入或粘贴本地目录路径".to_string());
            cx.notify();
            return;
        }
        match self.store.add_project(&raw) {
            Ok((entry, is_new)) => {
                let _ = self.store.touch_last_opened(&entry.path);
                self.selected_project = Some(entry.path.clone());
                self.parent_hints = compute_parent_hints(self.store.projects());
                self.sync_watcher_roots();
                self.status_notice = if is_new {
                    format!("已添加项目「{}」", entry.name)
                } else {
                    format!("项目「{}」已在清册中，已定位选中", entry.name)
                };
                self.single_path_draft.clear();
                self.add_modal_open = false;
                self.refresh_single_project(&entry.path, cx);
            }
            Err(err) => {
                self.modal_feedback = Some(format!("添加失败：{err}"));
                cx.notify();
            }
        }
    }

    pub fn paste_scan_parent_from_clipboard(&mut self, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            self.scan_parent_draft = text.trim().to_string();
            self.modal_feedback = None;
            cx.notify();
        }
    }

    pub fn fill_scan_parent_with_cwd_parent(&mut self, cx: &mut Context<Self>) {
        if let Ok(cwd) = std::env::current_dir() {
            let parent = cwd.parent().unwrap_or(&cwd);
            self.scan_parent_draft = parent.to_string_lossy().to_string();
            self.modal_feedback = None;
            cx.notify();
        }
    }

    pub fn start_batch_directory_scan(&mut self, cx: &mut Context<Self>) {
        let raw = self.scan_parent_draft.trim().to_string();
        if raw.is_empty() {
            self.modal_feedback = Some("请先填入要扫描的父目录路径".to_string());
            cx.notify();
            return;
        }
        if self.is_scanning_dir {
            return;
        }
        self.is_scanning_dir = true;
        self.modal_feedback = Some("正在后台执行父目录两层扫描...".to_string());
        self.scan_candidates.clear();
        self.scan_selected_keys.clear();
        cx.notify();

        let existing_keys = self.store.existing_keys();
        let parent_path = PathBuf::from(raw);
        let result_slot: Arc<Mutex<Option<anyhow::Result<Vec<ScannedProjectCandidate>>>>> =
            Arc::new(Mutex::new(None));
        let worker_slot = Arc::clone(&result_slot);

        let _ = std::thread::Builder::new()
            .name("projects-mgr-dir-scan".to_string())
            .spawn(move || {
                let res = scan_parent_directory(&parent_path, &existing_keys);
                if let Ok(mut guard) = worker_slot.lock() {
                    *guard = Some(res);
                }
            });

        cx.spawn(async move |this, cx| {
            let res = loop {
                if let Ok(mut guard) = result_slot.lock()
                    && let Some(r) = guard.take()
                {
                    break r;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(30))
                    .await;
            };

            let _ = this.update(cx, |this, cx| {
                this.is_scanning_dir = false;
                match res {
                    Ok(candidates) => {
                        let unadded = candidates.iter().filter(|c| !c.already_added).count();
                        // 默认勾选所有尚未加入的 Git 或 .agents/steps 工程
                        for c in &candidates {
                            if !c.already_added && (c.is_git_repo || c.has_steps_dir) {
                                this.scan_selected_keys.insert(path_compare_key(&c.path));
                            }
                        }
                        this.modal_feedback = Some(format!(
                            "扫描完成：共发现 {} 个目录（其中 {} 个未监控）",
                            candidates.len(),
                            unadded
                        ));
                        this.scan_candidates = candidates;
                    }
                    Err(err) => {
                        this.modal_feedback = Some(format!("扫描失败：{err}"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn toggle_scan_candidate(&mut self, key: &str, cx: &mut Context<Self>) {
        if !self.scan_selected_keys.remove(key) {
            self.scan_selected_keys.insert(key.to_string());
        }
        cx.notify();
    }

    pub fn select_all_unadded_scan_candidates(&mut self, cx: &mut Context<Self>) {
        self.scan_selected_keys.clear();
        for c in &self.scan_candidates {
            if !c.already_added {
                self.scan_selected_keys.insert(path_compare_key(&c.path));
            }
        }
        cx.notify();
    }

    pub fn clear_scan_selection(&mut self, cx: &mut Context<Self>) {
        self.scan_selected_keys.clear();
        cx.notify();
    }

    pub fn import_selected_scan_candidates(&mut self, cx: &mut Context<Self>) {
        let chosen: Vec<ProjectEntry> = self
            .scan_candidates
            .iter()
            .filter(|c| !c.already_added && self.scan_selected_keys.contains(&path_compare_key(&c.path)))
            .map(|c| ProjectEntry {
                path: c.path.clone(),
                name: c.name.clone(),
                pinned: false,
                added_at: 0,
                last_opened: 0,
                note: None,
            })
            .collect();

        if chosen.is_empty() {
            self.modal_feedback = Some("请至少勾选一个未监控的目录".to_string());
            cx.notify();
            return;
        }

        match self.store.upsert_entries(chosen) {
            Ok(added) => {
                self.parent_hints = compute_parent_hints(self.store.projects());
                if self.selected_project.is_none() {
                    self.selected_project = self.store.projects().first().map(|p| p.path.clone());
                }
                self.sync_watcher_roots();
                self.status_notice = format!("已批量加入 {added} 个项目");
                self.add_modal_open = false;
                self.refresh_all_projects(true, cx);
            }
            Err(err) => {
                self.modal_feedback = Some(format!("批量加入失败：{err}"));
                cx.notify();
            }
        }
    }

    pub fn refresh_legacy_preview(&mut self, cx: &mut Context<Self>) {
        self.legacy_preview = preview_legacy_plugins();
        cx.notify();
    }

    pub fn add_current_working_directory(&mut self, cx: &mut Context<Self>) {
        let Ok(cwd) = std::env::current_dir() else {
            return;
        };
        match self.store.add_project(&cwd.to_string_lossy()) {
            Ok((entry, is_new)) => {
                let _ = self.store.touch_last_opened(&entry.path);
                self.selected_project = Some(entry.path.clone());
                self.parent_hints = compute_parent_hints(self.store.projects());
                self.sync_watcher_roots();
                self.status_notice = if is_new {
                    format!("已添加项目「{}」", entry.name)
                } else {
                    format!("已定位到项目「{}」", entry.name)
                };
                self.refresh_all_projects(true, cx);
            }
            Err(err) => {
                self.status_notice = format!("添加失败: {err}");
                cx.notify();
            }
        }
    }

    pub fn import_legacy_projects(&mut self, cx: &mut Context<Self>) {
        match import_from_legacy_plugins(&mut self.store) {
            Ok(report) => {
                self.parent_hints = compute_parent_hints(self.store.projects());
                if self.selected_project.is_none() {
                    self.selected_project = self.store.projects().first().map(|p| p.path.clone());
                }
                self.sync_watcher_roots();
                self.status_notice = if report.sources_found.is_empty() {
                    "本机未发现 agy-projects / agy-steps 旧清单".to_string()
                } else {
                    format!(
                        "从 {} 导入 {} 个项目（重复跳过 {}）",
                        report.sources_found.join("/"),
                        report.imported_count,
                        report.skipped_duplicate
                    )
                };
                self.refresh_all_projects(true, cx);
            }
            Err(err) => {
                self.status_notice = format!("导入旧插件失败: {err}");
                cx.notify();
            }
        }
    }

    pub fn refresh_single_project(&mut self, path: &str, cx: &mut Context<Self>) {
        let target = path.to_string();
        let monitor = Arc::clone(&self.monitor);
        let result_slot: Arc<Mutex<Option<ProjectSummary>>> = Arc::new(Mutex::new(None));
        let worker_slot = Arc::clone(&result_slot);

        let _ = std::thread::Builder::new()
            .name("projects-mgr-refresh-one".to_string())
            .spawn(move || {
                let summary = monitor.probe_one(&target, true);
                if let Ok(mut guard) = worker_slot.lock() {
                    *guard = Some(summary);
                }
            });

        cx.spawn(async move |this, cx| {
            let summary = loop {
                if let Ok(mut guard) = result_slot.lock()
                    && let Some(s) = guard.take()
                {
                    break s;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(25))
                    .await;
            };
            let _ = this.update(cx, |this, cx| {
                this.summaries
                    .insert(path_compare_key(&summary.path), summary);
                cx.notify();
            });
        })
        .detach();
    }

    /// 后台标准 OS 线程并发刷新所有项目摘要，避免阻塞 UI 或触发 GPUI Windows EcoQoS 降频
    pub fn refresh_all_projects(&mut self, force: bool, cx: &mut Context<Self>) {
        let paths: Vec<String> = self.store.projects().iter().map(|p| p.path.clone()).collect();
        if paths.is_empty() {
            self.is_refreshing = false;
            cx.notify();
            return;
        }
        if self.is_refreshing {
            return;
        }

        self.is_refreshing = true;
        self.status_notice = format!("正在并发刷新 {} 个项目...", paths.len());
        cx.notify();

        let monitor = Arc::clone(&self.monitor);
        let result_slot: Arc<Mutex<Option<Vec<ProjectSummary>>>> = Arc::new(Mutex::new(None));
        let worker_slot = Arc::clone(&result_slot);

        let _ = std::thread::Builder::new()
            .name("projects-mgr-refresh".to_string())
            .spawn(move || {
                let batch = monitor.probe_batch(&paths, force);
                if let Ok(mut guard) = worker_slot.lock() {
                    *guard = Some(batch);
                }
            });

        cx.spawn(async move |this, cx| {
            let results = loop {
                if let Ok(mut guard) = result_slot.lock()
                    && let Some(batch) = guard.take()
                {
                    break batch;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(35))
                    .await;
            };

            let _ = this.update(cx, |this, cx| {
                for summary in results {
                    let key = path_compare_key(&summary.path);
                    this.summaries.insert(key, summary);
                }
                this.is_refreshing = false;
                this.status_notice = "刚刚已刷新".to_string();
                cx.notify();
            });
        })
        .detach();
    }

    fn on_topic_steps(&mut self, _: &TopicSteps, _: &mut Window, cx: &mut Context<Self>) {
        self.select_topic(ActiveTopic::Steps, cx);
    }

    fn on_topic_git(&mut self, _: &TopicGit, _: &mut Window, cx: &mut Context<Self>) {
        self.select_topic(ActiveTopic::Git, cx);
    }

    fn on_topic_files(&mut self, _: &TopicFiles, _: &mut Window, cx: &mut Context<Self>) {
        self.select_topic(ActiveTopic::Files, cx);
    }

    fn on_toggle_sidebar(&mut self, _: &ToggleSidebar, _: &mut Window, cx: &mut Context<Self>) {
        self.toggle_sidebar(cx);
    }

    fn on_refresh_all(&mut self, _: &RefreshAll, _: &mut Window, cx: &mut Context<Self>) {
        self.refresh_all_projects(true, cx);
    }

    fn on_quit(&mut self, _: &QuitApp, _: &mut Window, cx: &mut Context<Self>) {
        cx.quit();
    }
}

impl Focusable for ProjectsMgrApp {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for ProjectsMgrApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let active_entry = self.active_project_entry().cloned();
        let active_summary = self.active_project_summary().cloned();
        let parent_hint = active_entry
            .as_ref()
            .and_then(|e| self.parent_hints.get(&path_compare_key(&e.path)))
            .cloned();

        let topbar = render_topbar(
            self,
            active_entry.as_ref(),
            active_summary.as_ref(),
            parent_hint.as_deref(),
            cx,
        );
        let sidebar = if !self.sidebar_collapsed {
            Some(render_sidebar(self, cx))
        } else {
            None
        };
        let workspace = render_workspace_area(
            self,
            active_entry.as_ref(),
            active_summary.as_ref(),
            cx,
        );
        let statusbar = render_statusbar(self, active_entry.as_ref(), active_summary.as_ref());
        let modal = if self.add_modal_open {
            Some(render_add_project_modal(self, cx))
        } else {
            None
        };

        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(t.bg_canvas))
            .text_color(rgb(t.text_primary))
            .font_family(t.font_ui)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::on_topic_steps))
            .on_action(cx.listener(Self::on_topic_git))
            .on_action(cx.listener(Self::on_topic_files))
            .on_action(cx.listener(Self::on_toggle_sidebar))
            .on_action(cx.listener(Self::on_refresh_all))
            .on_action(cx.listener(Self::on_quit))
            .child(topbar)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .flex()
                    .when_some(sidebar, |el, s| el.child(s))
                    .child(workspace),
            )
            .child(statusbar)
            .when_some(modal, |el, m| el.child(m))
    }
}
