//! 开发步骤专题主视图：四子页签切换、严格单路径 `.agents/steps` 空态引导与各子页路由。

pub mod doc_reader;
pub mod extensions_view;
pub mod fixes_view;
pub mod notes_view;
pub mod roadmap_view;
pub mod state;
pub mod step_detail_view;

pub use doc_reader::render_steps_doc_reader;
pub use extensions_view::render_extensions_view;
pub use fixes_view::render_fixes_view;
pub use notes_view::render_notes_view;
pub use roadmap_view::render_roadmap_header;
pub use crate::steps::{StepsFilterMode, StepsSubTab, StepsWorkspaceState};
pub use step_detail_view::render_roadmap_split_body;

use gpui::{AnyElement, Context, FontWeight, SharedString, div, prelude::*, px, rgb};

use crate::ai::{AiTaskRecord, AiTaskStatus};
use crate::model::{ActiveTopic, ProjectEntry};
use crate::ui::app_view::ProjectsMgrApp;
use crate::ui::skills_center::PendingAiWorkflowAction;
use crate::ui::theme::{ThemePalette, badge_pill, color_alpha, metrics};

pub fn render_steps_pane(
    app: &ProjectsMgrApp,
    active_project: &ProjectEntry,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let ss = &app.steps_state;

    if !ss.loading && !ss.data.has_steps_dir {
        return div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(t.bg_canvas))
            .child(render_no_steps_empty_state(app, active_project, t, cx))
            .when(app.ai_log_drawer_open, |el| {
                el.child(render_ai_task_log_drawer(app, cx))
            })
            .into_any_element();
    }

    let sub_nav = render_steps_sub_nav(app, cx);
    let body: AnyElement = if ss.active_doc_rel.is_some() {
        render_steps_doc_reader(app, cx)
    } else {
        match ss.sub_tab {
            StepsSubTab::Roadmap => div()
                .flex_1()
                .min_h_0()
                .size_full()
                .flex()
                .flex_col()
                .child(render_roadmap_header(app, cx))
                .child(render_roadmap_split_body(app, cx))
                .into_any_element(),
            StepsSubTab::Fixes => render_fixes_view(app, cx),
            StepsSubTab::Extensions => render_extensions_view(app, cx),
            StepsSubTab::Notes => render_notes_view(app, cx),
        }
    };

    div()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .size_full()
        .flex()
        .flex_col()
        .bg(rgb(t.bg_canvas))
        .child(sub_nav)
        .child(body)
        .when(app.ai_log_drawer_open, |el| {
            el.child(render_ai_task_log_drawer(app, cx))
        })
        .into_any_element()
}

fn render_steps_sub_nav(
    app: &ProjectsMgrApp,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let ss = &app.steps_state;
    let d = &ss.data;

    let tabs = [
        (
            StepsSubTab::Roadmap,
            format!("路线图 ({}/{})", d.completed_segments(), d.total_segments()),
        ),
        (StepsSubTab::Fixes, format!("待修复 ({})", d.open_fixes_count())),
        (StepsSubTab::Extensions, format!("外置拓展 ({})", d.extensions.len())),
        (StepsSubTab::Notes, format!("笔记库 ({})", d.notes.len())),
    ];

    let mut left = div().flex().items_center().gap(px(4.0));
    for (idx, (tab, label)) in tabs.into_iter().enumerate() {
        let active = ss.sub_tab == tab;
        left = left.child(
            div()
                .id(("steps-subtab", idx))
                .cursor_pointer()
                .px(px(10.0))
                .py(px(3.0))
                .rounded(px(metrics::RADIUS_SM))
                .bg(if active {
                    rgb(t.bg_card_active)
                } else {
                    rgb(t.bg_sidebar)
                })
                .hover(|s| s.bg(rgb(t.bg_card_hover)))
                .border_1()
                .border_color(if active {
                    rgb(t.border_strong)
                } else {
                    rgb(t.bg_sidebar)
                })
                .text_size(px(metrics::FONT_XS))
                .font_weight(if active {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
                .text_color(if active {
                    rgb(t.text_primary)
                } else {
                    rgb(t.text_secondary)
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.select_steps_sub_tab(tab, cx);
                }))
                .child(SharedString::from(label)),
        );
    }

    div()
        .w_full()
        .h(px(34.0))
        .flex_none()
        .px(px(12.0))
        .bg(rgb(t.bg_sidebar))
        .border_b_1()
        .border_color(rgb(t.border_subtle))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .child(left)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(badge_pill(".agents/steps", t.accent_violet))
                .child(
                    div()
                        .id("steps-toolbar-init-normalize")
                        .cursor_pointer()
                        .px(px(8.0))
                        .py(px(3.0))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(rgb(t.bg_panel))
                        .hover(|s| s.bg(rgb(t.bg_card_hover)))
                        .border_1()
                        .border_color(rgb(t.border_subtle))
                        .text_size(px(metrics::FONT_XS))
                        .text_color(rgb(t.accent_primary))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.ensure_skill_or_prompt(
                                "step-init",
                                PendingAiWorkflowAction::StepInit {
                                    normalize_existing: true,
                                },
                                cx,
                            );
                        }))
                        .child("/step-init 对齐规范"),
                )
                .child({
                    let active_running = app
                        .selected_project
                        .as_deref()
                        .and_then(|p| app.running_task_for_project(p))
                        .is_some();
                    let tasks_count = app.active_project_tasks().len();
                    div()
                        .id("steps-toolbar-ai-logs")
                        .cursor_pointer()
                        .px(px(8.0))
                        .py(px(3.0))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(if app.ai_log_drawer_open {
                            rgb(t.bg_card_active)
                        } else {
                            rgb(t.bg_panel)
                        })
                        .hover(|s| s.bg(rgb(t.bg_card_hover)))
                        .border_1()
                        .border_color(if active_running {
                            rgb(t.accent_amber)
                        } else {
                            rgb(t.border_subtle)
                        })
                        .text_size(px(metrics::FONT_XS))
                        .text_color(if active_running {
                            rgb(t.accent_amber)
                        } else {
                            rgb(t.text_secondary)
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.ai_toggle_log_drawer(cx);
                        }))
                        .child(SharedString::from(if active_running {
                            "AI 运行中...".to_string()
                        } else if tasks_count > 0 {
                            format!("AI 任务日志 ({tasks_count})")
                        } else {
                            "AI 任务日志".to_string()
                        }))
                })
                .child(
                    div()
                        .id("steps-toolbar-refresh")
                        .cursor_pointer()
                        .px(px(8.0))
                        .py(px(3.0))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(rgb(t.bg_panel))
                        .hover(|s| s.bg(rgb(t.bg_card_hover)))
                        .border_1()
                        .border_color(rgb(t.border_subtle))
                        .text_size(px(metrics::FONT_XS))
                        .text_color(rgb(t.text_secondary))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.refresh_steps_workspace(true, cx);
                        }))
                        .child(if ss.loading { "解析中..." } else { "刷新" }),
                ),
        )
        .into_any_element()
}

fn render_no_steps_empty_state(
    app: &ProjectsMgrApp,
    project: &ProjectEntry,
    t: ThemePalette,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let running = app.running_task_for_project(&project.path).is_some();
    div()
        .flex_1()
        .min_h_0()
        .w_full()
        .p(px(24.0))
        .bg(rgb(t.bg_canvas))
        .child(
            div()
                .max_w(px(640.0))
                .p(px(20.0))
                .rounded(px(metrics::RADIUS_LG))
                .bg(rgb(t.bg_panel))
                .border_1()
                .border_color(rgb(t.border_subtle))
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(metrics::FONT_MD))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(t.text_primary))
                                .child(SharedString::from(format!(
                                    "「{}」未包含 .agents/steps 开发步骤目录",
                                    project.name
                                ))),
                        )
                        .child(badge_pill("严格单路径规则", t.accent_violet)),
                )
                .child(
                    div()
                        .text_size(px(metrics::FONT_SM))
                        .text_color(rgb(t.text_secondary))
                        .child("projects-mgr 严格只识别 <项目根>/.agents/steps（遵循 agy-steps/v1 规范），不会回退扫描旧步骤目录。点击下方按钮可让本机大模型 CLI 先盘点项目已有文档、Git 历史与源码实现，再智能初始化标准 .agents/steps（保留历史旧文档绝不静默删除）。"),
                )
                .child(
                    div()
                        .pt(px(4.0))
                        .flex()
                        .items_center()
                        .flex_wrap()
                        .gap(px(8.0))
                        .child(
                            div()
                                .id("no-steps-ai-step-init")
                                .cursor_pointer()
                                .px(px(12.0))
                                .py(px(5.0))
                                .rounded(px(metrics::RADIUS_SM))
                                .bg(rgb(t.accent_primary))
                                .hover(|s| s.bg(color_alpha(t.accent_primary, 0xE6)))
                                .text_size(px(metrics::FONT_SM))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(t.text_on_accent))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.ensure_skill_or_prompt(
                                        "step-init",
                                        PendingAiWorkflowAction::StepInit {
                                            normalize_existing: false,
                                        },
                                        cx,
                                    );
                                }))
                                .child(if running {
                                    "正在执行 /step-init..."
                                } else {
                                    "一键 /step-init 智能初始化开发步骤"
                                }),
                        )
                        .child(
                            div()
                                .id("no-steps-goto-files")
                                .cursor_pointer()
                                .px(px(12.0))
                                .py(px(5.0))
                                .rounded(px(metrics::RADIUS_SM))
                                .bg(rgb(t.bg_card))
                                .hover(|s| s.bg(rgb(t.bg_card_hover)))
                                .border_1()
                                .border_color(rgb(t.border_subtle))
                                .text_size(px(metrics::FONT_SM))
                                .text_color(rgb(t.text_primary))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.select_topic(ActiveTopic::Files, cx);
                                }))
                                .child("前往文件与预览"),
                        )
                        .child(
                            div()
                                .id("no-steps-goto-git")
                                .cursor_pointer()
                                .px(px(12.0))
                                .py(px(5.0))
                                .rounded(px(metrics::RADIUS_SM))
                                .bg(rgb(t.bg_card))
                                .hover(|s| s.bg(rgb(t.bg_card_hover)))
                                .border_1()
                                .border_color(rgb(t.border_subtle))
                                .text_size(px(metrics::FONT_SM))
                                .text_color(rgb(t.text_primary))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.select_topic(ActiveTopic::Git, cx);
                                }))
                                .child("前往 Git 管理"),
                        ),
                ),
        )
        .into_any_element()
}

/// 底部可折叠实时 AI 任务流式日志抽屉（按当前项目展示，支持中止与重跑）。
pub fn render_ai_task_log_drawer(
    app: &ProjectsMgrApp,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let tasks = app.active_project_tasks();
    let selected: Option<&AiTaskRecord> = app
        .ai_selected_task_id
        .as_deref()
        .and_then(|id| tasks.iter().copied().find(|r| r.id == id))
        .or_else(|| tasks.first().copied());

    let mut tab_strip = div().flex().items_center().gap(px(6.0)).overflow_hidden();
    for (idx, task) in tasks.iter().take(6).enumerate() {
        let is_sel = selected.is_some_and(|s| s.id == task.id);
        let status_col = match task.status {
            AiTaskStatus::Running => t.accent_amber,
            AiTaskStatus::Succeeded => t.accent_emerald,
            AiTaskStatus::Failed => t.accent_rose,
            AiTaskStatus::Cancelled => t.text_muted,
        };
        let tid = task.id.clone();
        tab_strip = tab_strip.child(
            div()
                .id(("ai-task-tab", idx))
                .cursor_pointer()
                .px(px(8.0))
                .py(px(2.5))
                .rounded(px(metrics::RADIUS_SM))
                .bg(if is_sel {
                    rgb(t.bg_card_active)
                } else {
                    rgb(t.bg_panel)
                })
                .border_1()
                .border_color(if is_sel {
                    rgb(status_col)
                } else {
                    rgb(t.border_subtle)
                })
                .flex()
                .items_center()
                .gap(px(5.0))
                .text_size(px(11.0))
                .text_color(rgb(t.text_primary))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.ai_select_task(tid.clone(), cx);
                }))
                .child(SharedString::from(task.label.clone()))
                .child(badge_pill(task.status.label(), status_col)),
        );
    }

    let is_running = app.ai_active_cancel.is_some();
    let rerun_id = selected.map(|s| s.id.clone());
    let log_text = selected
        .map(|s| {
            if s.output_log.is_empty() {
                "正在等待 CLI 流式输出...".to_string()
            } else {
                s.output_log.clone()
            }
        })
        .unwrap_or_else(|| "当前项目暂无 AI 工作流任务记录。可点击步骤卡片上的 /step-init、/step-work 或 /step-finish 启动。".to_string());

    div()
        .w_full()
        .h(px(190.0))
        .flex_none()
        .bg(rgb(t.bg_panel))
        .border_t_1()
        .border_color(rgb(t.border_strong))
        .flex()
        .flex_col()
        .child(
            div()
                .w_full()
                .h(px(32.0))
                .flex_none()
                .px(px(12.0))
                .bg(rgb(t.bg_sidebar))
                .border_b_1()
                .border_color(rgb(t.border_subtle))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_size(px(metrics::FONT_XS))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(t.text_primary))
                                .child("AI 工作流实时日志"),
                        )
                        .child(tab_strip),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .when(is_running, |el| {
                            el.child(
                                div()
                                    .id("ai-log-cancel-btn")
                                    .cursor_pointer()
                                    .px(px(8.0))
                                    .py(px(2.5))
                                    .rounded(px(metrics::RADIUS_SM))
                                    .bg(rgb(t.accent_rose))
                                    .text_size(px(11.0))
                                    .text_color(rgb(t.text_on_accent))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.ai_cancel_running_task(cx);
                                    }))
                                    .child("中止任务"),
                            )
                        })
                        .when(!is_running, |el| {
                            el.when_some(rerun_id, |inner, tid| {
                                inner.child(
                                    div()
                                        .id("ai-log-rerun-btn")
                                        .cursor_pointer()
                                        .px(px(8.0))
                                        .py(px(2.5))
                                        .rounded(px(metrics::RADIUS_SM))
                                        .bg(rgb(t.bg_panel))
                                        .hover(|s| s.bg(rgb(t.bg_card_hover)))
                                        .border_1()
                                        .border_color(rgb(t.border_subtle))
                                        .text_size(px(11.0))
                                        .text_color(rgb(t.accent_primary))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.ai_rerun_task(&tid, cx);
                                        }))
                                        .child("重跑"),
                                )
                            })
                        })
                        .child(
                            div()
                                .id("ai-log-close-btn")
                                .cursor_pointer()
                                .px(px(8.0))
                                .py(px(2.5))
                                .rounded(px(metrics::RADIUS_SM))
                                .bg(rgb(t.bg_panel))
                                .hover(|s| s.bg(rgb(t.bg_card_hover)))
                                .border_1()
                                .border_color(rgb(t.border_subtle))
                                .text_size(px(11.0))
                                .text_color(rgb(t.text_secondary))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.ai_toggle_log_drawer(cx);
                                }))
                                .child("收起"),
                        ),
                ),
        )
        .child(
            div()
                .id("ai-log-output-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p(px(10.0))
                .bg(rgb(t.bg_canvas))
                .font_family(t.font_mono)
                .text_size(px(11.5))
                .text_color(rgb(t.text_secondary))
                .child(SharedString::from(log_text)),
        )
        .into_any_element()
}
