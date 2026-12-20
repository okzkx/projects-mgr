//! 主工作台根视图 ProjectsMgrApp：协调默认米黄色主题、多项目清册、后台并发刷新与四区布局。

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui::{
    App, Context, FocusHandle, Focusable, KeyBinding, SharedString, Window, actions, div,
    prelude::*, px, rgb,
};

use crate::logging;
use crate::model::{
    ActiveTopic, ProjectEntry, ProjectSummary, compute_parent_hints, path_compare_key,
};
use crate::monitor::MonitorEngine;
use crate::storage::{ProjectStore, import_from_legacy_plugins};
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
    pub summaries: HashMap<String, ProjectSummary>,
    pub parent_hints: HashMap<String, String>,
    pub selected_project: Option<String>,
    pub active_topic: ActiveTopic,
    pub sidebar_collapsed: bool,
    pub sidebar_width: f32,
    pub is_refreshing: bool,
    pub status_notice: String,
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
        let mut app = Self {
            focus_handle: cx.focus_handle(),
            theme: ThemePalette::default(),
            store,
            monitor: Arc::new(MonitorEngine::new()),
            summaries: HashMap::new(),
            parent_hints,
            selected_project,
            active_topic: initial_topic.unwrap_or_default(),
            sidebar_collapsed: false,
            sidebar_width: metrics::DEFAULT_SIDEBAR_WIDTH,
            is_refreshing: false,
            status_notice: "就绪".to_string(),
        };

        if !app.store.projects().is_empty() {
            app.refresh_all_projects(true, cx);
        }
        app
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

    pub fn open_add_project_action(&mut self, cx: &mut Context<Self>) {
        // 1.2.3 接入完整三模式添加弹窗，1.2.2 先提供快捷加入当前工作目录提示
        self.add_current_working_directory(cx);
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
                self.status_notice = if is_new {
                    format!("已添加项目 {}", entry.name)
                } else {
                    format!("已定位到项目 {}", entry.name)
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

    fn render_sidebar_shell(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let selected_key = self.selected_project.as_deref().map(path_compare_key);

        let mut list = div()
            .id("sidebar-shell-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p(px(8.0))
            .flex()
            .flex_col()
            .gap(px(4.0));

        if self.store.projects().is_empty() {
            list = list.child(
                div()
                    .p(px(12.0))
                    .rounded(px(metrics::RADIUS_MD))
                    .bg(rgb(t.bg_card))
                    .border_1()
                    .border_color(rgb(t.border_subtle))
                    .text_size(px(metrics::FONT_SM))
                    .text_color(rgb(t.text_muted))
                    .child("暂无监控项目，点击顶栏“+ 添加项目”或“导入旧插件”。"),
            );
        } else {
            for (idx, proj) in self.store.projects().iter().enumerate() {
                let pkey = path_compare_key(&proj.path);
                let is_selected = selected_key.as_deref() == Some(pkey.as_str());
                let click_path = proj.path.clone();
                list = list.child(
                    div()
                        .id(("sidebar-shell-item", idx))
                        .cursor_pointer()
                        .w_full()
                        .px(px(10.0))
                        .py(px(8.0))
                        .rounded(px(metrics::RADIUS_MD))
                        .bg(if is_selected {
                            rgb(t.bg_card_active)
                        } else {
                            rgb(t.bg_card)
                        })
                        .hover(|s| {
                            if is_selected {
                                s
                            } else {
                                s.bg(rgb(t.bg_card_hover))
                            }
                        })
                        .border_1()
                        .border_color(if is_selected {
                            rgb(t.border_strong)
                        } else {
                            rgb(t.border_subtle)
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.select_project(&click_path, cx);
                        }))
                        .child(
                            div()
                                .text_size(px(metrics::FONT_BASE))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(rgb(t.text_primary))
                                .child(SharedString::from(proj.name.clone())),
                        ),
                );
            }
        }

        div()
            .w(px(self.sidebar_width))
            .flex_none()
            .h_full()
            .min_h_0()
            .flex()
            .flex_col()
            .bg(rgb(t.bg_sidebar))
            .border_r_1()
            .border_color(rgb(t.border_subtle))
            .child(
                div()
                    .px(px(10.0))
                    .py(px(8.0))
                    .border_b_1()
                    .border_color(rgb(t.border_subtle))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(metrics::FONT_SM))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rgb(t.text_secondary))
                            .child("本地项目监控"),
                    )
                    .child(
                        div()
                            .text_size(px(metrics::FONT_XS))
                            .text_color(rgb(t.text_muted))
                            .child(SharedString::from(format!("{} 个", self.store.projects().len()))),
                    ),
            )
            .child(list)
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
        let workspace = render_workspace_area(
            self,
            active_entry.as_ref(),
            active_summary.as_ref(),
            cx,
        );
        let statusbar = render_statusbar(self, active_entry.as_ref(), active_summary.as_ref());

        div()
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
                    .when(!self.sidebar_collapsed, |el| {
                        el.child(self.render_sidebar_shell(cx))
                    })
                    .child(workspace),
            )
            .child(statusbar)
    }
}
