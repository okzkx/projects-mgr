//! 中部工作区专题切换条与占位概览面板：展示三大专题切换和当前项目的真实探测概要。

use gpui::{AnyElement, Context, SharedString, div, prelude::*, px, rgb};

use crate::model::{ActiveTopic, ProjectEntry, ProjectSummary};
use crate::ui::app_view::ProjectsMgrApp;
use crate::ui::files_pane::render_files_pane;
use crate::ui::git_pane::render_git_pane;
use crate::ui::theme::{badge_pill, color_alpha, metrics, micro_bar};

pub fn render_workspace_area(
    app: &ProjectsMgrApp,
    active_project: Option<&ProjectEntry>,
    active_summary: Option<&ProjectSummary>,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let topic_bar = render_topic_tab_bar(app, cx);

    let content_area: AnyElement = match (active_project, app.active_topic) {
        (Some(proj), ActiveTopic::Files) => render_files_pane(app, proj, cx),
        (Some(proj), ActiveTopic::Git) => render_git_pane(app, proj, cx),
        (Some(proj), _) => div()
            .id("workspace-placeholder-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p(px(20.0))
            .child(render_project_topic_placeholder(app, proj, active_summary, cx))
            .into_any_element(),
        (None, _) => div()
            .id("workspace-placeholder-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p(px(20.0))
            .child(render_empty_welcome(app, cx))
            .into_any_element(),
    };

    div()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .h_full()
        .flex()
        .flex_col()
        .bg(rgb(t.bg_canvas))
        .child(topic_bar)
        .child(content_area)
        .into_any_element()
}

fn render_topic_tab_bar(
    app: &ProjectsMgrApp,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let topics = [
        (ActiveTopic::Steps, "开发步骤", "Ctrl+1"),
        (ActiveTopic::Git, "Git 管理", "Ctrl+2"),
        (ActiveTopic::Files, "文件与预览", "Ctrl+3"),
    ];

    let mut row = div()
        .w_full()
        .h(px(metrics::TOPIC_BAR_HEIGHT))
        .flex_none()
        .px(px(14.0))
        .flex()
        .items_center()
        .justify_between()
        .bg(rgb(t.bg_panel))
        .border_b_1()
        .border_color(rgb(t.border_subtle));

    let mut tabs = div().flex().items_center().gap(px(4.0)).h_full();
    for (idx, (topic, label, shortcut)) in topics.into_iter().enumerate() {
        let is_active = app.active_topic == topic;
        tabs = tabs.child(
            div()
                .id(("topic-tab", idx))
                .cursor_pointer()
                .h_full()
                .px(px(12.0))
                .flex()
                .items_center()
                .gap(px(6.0))
                .border_b_2()
                .border_color(if is_active {
                    rgb(t.accent_primary)
                } else {
                    rgb(t.bg_panel)
                })
                .bg(if is_active {
                    rgb(t.bg_canvas)
                } else {
                    rgb(t.bg_panel)
                })
                .hover(|s| {
                    if is_active {
                        s
                    } else {
                        s.bg(rgb(t.bg_card_hover))
                    }
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.select_topic(topic, cx);
                }))
                .child(
                    div()
                        .text_size(px(metrics::FONT_BASE))
                        .font_weight(if is_active {
                            gpui::FontWeight::SEMIBOLD
                        } else {
                            gpui::FontWeight::NORMAL
                        })
                        .text_color(if is_active {
                            rgb(t.text_primary)
                        } else {
                            rgb(t.text_secondary)
                        })
                        .child(label),
                )
                .child(
                    div()
                        .text_size(px(metrics::FONT_XS))
                        .font_family(t.font_mono)
                        .text_color(rgb(t.text_muted))
                        .child(shortcut),
                ),
        );
    }

    row = row.child(tabs).child(
        div()
            .text_size(px(metrics::FONT_XS))
            .text_color(rgb(t.text_muted))
            .child(SharedString::from(format!("主题：{}", t.name))),
    );

    row.into_any_element()
}

fn render_empty_welcome(
    app: &ProjectsMgrApp,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;

    div()
        .max_w(px(660.0))
        .p(px(22.0))
        .rounded(px(metrics::RADIUS_LG))
        .bg(rgb(t.bg_panel))
        .border_1()
        .border_color(rgb(t.border_subtle))
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(
            div()
                .text_size(px(metrics::FONT_LG))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(rgb(t.text_primary))
                .child("欢迎使用 projects-mgr 多项目桌面工作台"),
        )
        .child(
            div()
                .text_size(px(metrics::FONT_BASE))
                .text_color(rgb(t.text_secondary))
                .child("在左侧把你常用的本地工程加进来，即可同屏掌握每个项目的 Git 分支变更与 .agents/steps 开发进度，并在「开发步骤」「Git 管理」「文件与预览」三大专题间自由切换。"),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .pt(px(4.0))
                .child(
                    div()
                        .id("welcome-import-legacy")
                        .cursor_pointer()
                        .px(px(12.0))
                        .py(px(6.0))
                        .rounded(px(metrics::RADIUS_MD))
                        .bg(rgb(t.accent_primary))
                        .hover(|s| s.bg(color_alpha(t.accent_primary, 0xE0)))
                        .text_size(px(metrics::FONT_SM))
                        .text_color(rgb(t.text_on_accent))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.import_legacy_projects(cx);
                        }))
                        .child("一键导入 agy-projects / agy-steps 旧清单"),
                )
                .child(
                    div()
                        .id("welcome-add-cwd")
                        .cursor_pointer()
                        .px(px(12.0))
                        .py(px(6.0))
                        .rounded(px(metrics::RADIUS_MD))
                        .bg(rgb(t.bg_card))
                        .hover(|s| s.bg(rgb(t.bg_card_hover)))
                        .border_1()
                        .border_color(rgb(t.border_strong))
                        .text_size(px(metrics::FONT_SM))
                        .text_color(rgb(t.text_primary))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.add_current_working_directory(cx);
                        }))
                        .child("加入当前工作目录"),
                ),
        )
        .into_any_element()
}

fn render_project_topic_placeholder(
    app: &ProjectsMgrApp,
    project: &ProjectEntry,
    summary: Option<&ProjectSummary>,
    _cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;

    let (topic_heading, topic_desc, planned_step_hint) = match app.active_topic {
        ActiveTopic::Steps => (
            "开发步骤专题（严格只认 .agents/steps）",
            "本专题用于可视化呈现路线图总进度、各步骤与分段的「计划 vs 结果」、待修复清单与分类笔记库。",
            "完整交互看板与自举阅读器将在步骤 4 接入，当前展示由 1.1 监控引擎实时采集的轻量进度摘要。",
        ),
        ActiveTopic::Git => (
            "Git 管理专题与可视化工作台",
            "本专题用于查看本地变更分组树、逐行/词级 Diff、8 色多车道提交分支图以及分支/Stash/远端同步。",
            "完整 Git Diff 与分支图工作台将在步骤 3 接入，当前展示由 1.1 探测引擎采集的分支与改动计数。",
        ),
        ActiveTopic::Files => (
            "文件管理与多格式预览专题",
            "本专题提供按需懒加载目录树、多标签代码高亮/Markdown/CSV/图片预览、行内编辑与全工程极速搜索。",
            "完整文件树与多标签预览器将在步骤 2 接入，当前展示该项目的基础路径与工程健康度信息。",
        ),
    };

    let git_card = {
        let mut card = div()
            .flex_1()
            .min_w(px(260.0))
            .p(px(14.0))
            .rounded(px(metrics::RADIUS_MD))
            .bg(rgb(t.bg_panel))
            .border_1()
            .border_color(rgb(t.border_subtle))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .text_size(px(metrics::FONT_SM))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(rgb(t.text_secondary))
                    .child("Git 仓库健康摘要"),
            );

        if let Some(s) = summary {
            if !s.exists {
                card = card.child(badge_pill("目录在磁盘上已不存在", t.accent_rose));
            } else if s.git.is_repo {
                card = card
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .font_family(t.font_mono)
                                    .text_size(px(metrics::FONT_MD))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(t.text_primary))
                                    .child(SharedString::from(s.git.display_branch())),
                            )
                            .when_some(s.git.upstream.as_ref(), |el, up| {
                                el.child(badge_pill(format!("远端 {up}"), t.accent_primary))
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(6.0))
                            .child(badge_pill(format!("暂存 {}", s.git.staged), t.accent_emerald))
                            .child(badge_pill(format!("修改 {}", s.git.unstaged), t.accent_amber))
                            .child(badge_pill(format!("未跟踪 {}", s.git.untracked), t.accent_primary))
                            .when(s.git.conflicts > 0, |el| {
                                el.child(badge_pill(format!("冲突 {}", s.git.conflicts), t.accent_rose))
                            }),
                    );
            } else {
                card = card.child(
                    div()
                        .text_size(px(metrics::FONT_SM))
                        .text_color(rgb(t.text_muted))
                        .child("该目录未初始化 Git 仓库（作为普通本地目录监控）。"),
                );
            }
        } else {
            card = card.child(
                div()
                    .text_size(px(metrics::FONT_SM))
                    .text_color(rgb(t.text_muted))
                    .child("正在后台采集 Git 摘要..."),
            );
        }
        card
    };

    let steps_card = {
        let mut card = div()
            .flex_1()
            .min_w(px(260.0))
            .p(px(14.0))
            .rounded(px(metrics::RADIUS_MD))
            .bg(rgb(t.bg_panel))
            .border_1()
            .border_color(rgb(t.border_subtle))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .text_size(px(metrics::FONT_SM))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(rgb(t.text_secondary))
                    .child("开发步骤摘要（仅认 .agents/steps）"),
            );

        if let Some(s) = summary {
            if s.steps.has_steps_dir {
                let ratio = s.steps.progress_ratio();
                let pct = (ratio * 100.0).round() as u32;
                let title = s
                    .steps
                    .roadmap_title
                    .clone()
                    .unwrap_or_else(|| "已检测到 .agents/steps 目录".to_string());
                card = card
                    .child(
                        div()
                            .text_size(px(metrics::FONT_MD))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rgb(t.text_primary))
                            .child(SharedString::from(title)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(micro_bar(ratio, t.accent_emerald, t.bg_track, 160.0))
                            .child(
                                div()
                                    .text_size(px(metrics::FONT_XS))
                                    .text_color(rgb(t.text_secondary))
                                    .child(SharedString::from(format!(
                                        "{pct}% · {}/{} 段 · {}/{} 步",
                                        s.steps.completed_segments,
                                        s.steps.total_segments,
                                        s.steps.completed_steps,
                                        s.steps.total_steps
                                    ))),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(6.0))
                            .when_some(s.steps.next_segment.as_ref(), |el, next| {
                                el.child(badge_pill(format!("下一待开工段 {next}"), t.accent_violet))
                            })
                            .child(badge_pill(
                                format!("开放待修复 {}", s.steps.open_fixes),
                                if s.steps.open_fixes > 0 {
                                    t.accent_rose
                                } else {
                                    t.accent_emerald
                                },
                            )),
                    );
            } else {
                card = card.child(
                    div()
                        .text_size(px(metrics::FONT_SM))
                        .text_color(rgb(t.text_muted))
                        .child("未检测到 <项目根>/.agents/steps 目录（遵循单一路径约定，不回退扫描其他历史目录）。"),
                );
            }
        } else {
            card = card.child(
                div()
                    .text_size(px(metrics::FONT_SM))
                    .text_color(rgb(t.text_muted))
                    .child("正在后台采集开发步骤摘要..."),
            );
        }
        card
    };

    div()
        .max_w(px(900.0))
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(
            div()
                .p(px(18.0))
                .rounded(px(metrics::RADIUS_LG))
                .bg(rgb(t.bg_panel))
                .border_1()
                .border_color(rgb(t.border_subtle))
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(metrics::FONT_LG))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(rgb(t.text_primary))
                                .child(topic_heading),
                        )
                        .child(badge_pill(
                            format!("当前项目：{}", project.name),
                            t.accent_primary,
                        )),
                )
                .child(
                    div()
                        .text_size(px(metrics::FONT_BASE))
                        .text_color(rgb(t.text_secondary))
                        .child(topic_desc),
                )
                .child(
                    div()
                        .px(px(10.0))
                        .py(px(7.0))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(rgb(t.bg_card))
                        .border_1()
                        .border_color(rgb(t.border_subtle))
                        .text_size(px(metrics::FONT_SM))
                        .text_color(rgb(t.text_muted))
                        .child(planned_step_hint),
                ),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(12.0))
                .child(git_card)
                .child(steps_card),
        )
        .into_any_element()
}
