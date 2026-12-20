//! 开发步骤「路线图」主体分栏：左侧大步骤列表（含已收官折叠收纳）+ 右侧「计划 vs 结果」与分段小步任务表。

use gpui::{AnyElement, Context, FontWeight, SharedString, div, prelude::*, px, rgb};

use crate::git::StepBranchLink;
use crate::navigation::NavigationTarget;
use crate::steps::{SegmentNode, StepDocKind, StepNode, StepStatus};
use crate::ui::app_view::ProjectsMgrApp;
use crate::ui::skills_center::PendingAiWorkflowAction;
use crate::ui::steps_pane::state::StepsFilterMode;
use crate::ui::theme::{ThemePalette, badge_pill, color_alpha, metrics, micro_bar};

fn status_accent(status: StepStatus, t: ThemePalette) -> u32 {
    match status {
        StepStatus::Completed => t.accent_emerald,
        StepStatus::InProgress => t.accent_amber,
        StepStatus::Planned => t.accent_primary,
        StepStatus::Skipped => t.text_muted,
    }
}

pub fn render_roadmap_split_body(
    app: &ProjectsMgrApp,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let ss = &app.steps_state;
    let steps = &ss.data.steps;

    let matching: Vec<&StepNode> = steps
        .iter()
        .filter(|s| ss.filter_mode.matches(s.status))
        .collect();

    let selected_step = ss
        .selected_step_id
        .and_then(|id| steps.iter().find(|s| s.id == id))
        .or_else(|| matching.first().copied())
        .or_else(|| steps.first());

    let left_col = render_step_list_column(app, &matching, selected_step.map(|s| s.id), cx);
    let right_col = match selected_step {
        Some(step) => render_step_detail_column(app, step, cx),
        None => div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .p(px(20.0))
            .bg(rgb(t.bg_canvas))
            .child(
                div()
                    .p(px(16.0))
                    .rounded(px(metrics::RADIUS_MD))
                    .bg(rgb(t.bg_panel))
                    .border_1()
                    .border_color(rgb(t.border_subtle))
                    .text_size(px(metrics::FONT_SM))
                    .text_color(rgb(t.text_secondary))
                    .child("当前筛选条件下暂无开发步骤，请切换上方状态筛选胶囊。"),
            )
            .into_any_element(),
    };

    div()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .size_full()
        .flex()
        .flex_row()
        .child(left_col)
        .child(right_col)
        .into_any_element()
}

fn render_step_list_column(
    app: &ProjectsMgrApp,
    matching: &[&StepNode],
    selected_id: Option<u32>,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let ss = &app.steps_state;

    let mut list = div()
        .id("steps-left-list-scroll")
        .w(px(276.0))
        .flex_none()
        .h_full()
        .min_h_0()
        .overflow_y_scroll()
        .p(px(10.0))
        .bg(rgb(t.bg_sidebar))
        .border_r_1()
        .border_color(rgb(t.border_subtle))
        .flex()
        .flex_col()
        .gap(px(6.0));

    if matching.is_empty() {
        list = list.child(
            div()
                .p(px(12.0))
                .rounded(px(metrics::RADIUS_MD))
                .bg(rgb(t.bg_panel))
                .border_1()
                .border_color(rgb(t.border_subtle))
                .text_size(px(metrics::FONT_XS))
                .text_color(rgb(t.text_muted))
                .child("无匹配步骤"),
        );
        return list.into_any_element();
    }

    if ss.filter_mode == StepsFilterMode::All {
        let mut active_steps: Vec<&StepNode> = Vec::new();
        let mut completed_steps: Vec<&StepNode> = Vec::new();
        for step in matching {
            if step.status == StepStatus::Completed {
                completed_steps.push(*step);
            } else {
                active_steps.push(*step);
            }
        }

        if !completed_steps.is_empty() {
            let expanded = ss.show_completed_steps;
            let count = completed_steps.len();
            list = list.child(
                div()
                    .id("steps-completed-group-toggle")
                    .cursor_pointer()
                    .w_full()
                    .px(px(10.0))
                    .py(px(6.0))
                    .rounded(px(metrics::RADIUS_SM))
                    .bg(rgb(t.bg_panel))
                    .hover(|s| s.bg(rgb(t.bg_card_hover)))
                    .border_1()
                    .border_color(rgb(t.border_subtle))
                    .flex()
                    .items_center()
                    .justify_between()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.steps_toggle_completed_group(cx);
                    }))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .text_size(px(metrics::FONT_XS))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(t.text_secondary))
                            .child(if expanded { "▾" } else { "▸" })
                            .child(SharedString::from(format!("已收官步骤 ({count})"))),
                    )
                    .child(badge_pill("全部完成", t.accent_emerald)),
            );
            if expanded {
                for step in completed_steps {
                    list = list.child(render_step_list_card(
                        step,
                        selected_id == Some(step.id),
                        t,
                        cx,
                    ));
                }
            }
        }

        for step in active_steps {
            list = list.child(render_step_list_card(
                step,
                selected_id == Some(step.id),
                t,
                cx,
            ));
        }
    } else {
        for step in matching {
            list = list.child(render_step_list_card(
                step,
                selected_id == Some(step.id),
                t,
                cx,
            ));
        }
    }

    list.into_any_element()
}

fn render_step_list_card(
    step: &StepNode,
    selected: bool,
    t: ThemePalette,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let step_id = step.id;
    let accent = status_accent(step.status, t);
    let total_segs = step.segments.len();
    let done_segs = step.completed_segments();
    let ratio = if total_segs == 0 {
        if step.status == StepStatus::Completed {
            1.0
        } else {
            0.0
        }
    } else {
        done_segs as f32 / total_segs as f32
    };

    div()
        .id(("step-list-card", step_id as usize))
        .cursor_pointer()
        .w_full()
        .p(px(10.0))
        .rounded(px(metrics::RADIUS_MD))
        .bg(if selected {
            rgb(t.bg_card_active)
        } else {
            rgb(t.bg_card)
        })
        .hover(|s| s.bg(rgb(t.bg_card_hover)))
        .border_1()
        .border_color(if selected {
            rgb(t.accent_primary)
        } else {
            rgb(t.border_subtle)
        })
        .flex()
        .flex_col()
        .gap(px(5.0))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.steps_select_step(step_id, cx);
        }))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(6.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .child(
                            div()
                                .text_size(px(11.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(t.text_muted))
                                .child(SharedString::from(format!("步骤 {}", step.id))),
                        )
                        .when_some(step.milestone.as_ref(), |el, ms| {
                            el.child(badge_pill(ms.clone(), t.accent_violet))
                        }),
                )
                .child(badge_pill(step.status.label_cn(), accent)),
        )
        .child(
            div()
                .text_size(px(metrics::FONT_SM))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(t.text_primary))
                .child(SharedString::from(step.title.clone())),
        )
        .when(!step.summary.is_empty(), |el| {
            el.child(
                div()
                    .text_size(px(11.0))
                    .text_color(rgb(t.text_secondary))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .child(SharedString::from(step.summary.clone())),
            )
        })
        .child(
            div()
                .pt(px(2.0))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(micro_bar(ratio, accent, t.bg_track, 160.0))
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(rgb(t.text_muted))
                        .child(SharedString::from(format!("{done_segs}/{total_segs} 段"))),
                ),
        )
        .into_any_element()
}

fn render_step_detail_column(
    app: &ProjectsMgrApp,
    step: &StepNode,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let accent = status_accent(step.status, t);
    let plan_doc_rel = step.plan_doc().map(|d| d.rel_path.clone());
    let readme_rel = step.readme_rel_path.clone();
    let proj_path = app.steps_state.project_root.clone().unwrap_or_default();
    let step_git_link = app.steps_state.git_tracker.step_branches.get(&step.id).cloned();

    let mut body = div()
        .id("steps-detail-right-scroll")
        .flex_1()
        .min_w_0()
        .min_h_0()
        .h_full()
        .overflow_y_scroll()
        .p(px(16.0))
        .bg(rgb(t.bg_canvas))
        .flex()
        .flex_col()
        .gap(px(14.0));

    // 1. 步骤抬头卡片
    body = body.child(
        div()
            .w_full()
            .p(px(14.0))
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
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .text_size(px(metrics::FONT_LG))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(t.text_primary))
                                    .child(SharedString::from(format!(
                                        "步骤 {}：{}",
                                        step.id, step.title
                                    ))),
                            )
                            .when_some(step.milestone.as_ref(), |el, ms| {
                                el.child(badge_pill(ms.clone(), t.accent_violet))
                            })
                            .child(badge_pill(
                                if step.status_label.is_empty() {
                                    step.status.label_cn().to_string()
                                } else {
                                    step.status_label.clone()
                                },
                                accent,
                            ))
                            .when_some(step_git_link, |el, link| {
                                el.child(render_git_branch_jump_chip(
                                    ("step-git-link", step.id as usize),
                                    &link,
                                    &proj_path,
                                    t,
                                    cx,
                                ))
                            }),
                    )
                    .child({
                        let step_id_str = step.id.to_string();
                        let step_title_work = step.title.clone();
                        let step_id_fin = step.id.to_string();
                        let step_title_fin = step.title.clone();
                        let not_done = step.status != StepStatus::Completed;
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(6.0))
                            .when(not_done, |el| {
                                el.child(
                                    div()
                                        .id(("step-ai-work", step.id as usize))
                                        .cursor_pointer()
                                        .px(px(8.0))
                                        .py(px(3.0))
                                        .rounded(px(metrics::RADIUS_SM))
                                        .bg(rgb(t.accent_primary))
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(t.text_on_accent))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.ensure_skill_or_prompt(
                                                "step-work",
                                                PendingAiWorkflowAction::StepWork {
                                                    target_id: step_id_str.clone(),
                                                    title: step_title_work.clone(),
                                                },
                                                cx,
                                            );
                                        }))
                                        .child("整步 /step-work"),
                                )
                                .child(
                                    div()
                                        .id(("step-ai-finish", step.id as usize))
                                        .cursor_pointer()
                                        .px(px(8.0))
                                        .py(px(3.0))
                                        .rounded(px(metrics::RADIUS_SM))
                                        .bg(rgb(t.bg_card))
                                        .hover(|s| s.bg(rgb(t.bg_card_hover)))
                                        .border_1()
                                        .border_color(rgb(t.border_strong))
                                        .text_size(px(11.0))
                                        .text_color(rgb(t.text_primary))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.ensure_skill_or_prompt(
                                                "step-finish",
                                                PendingAiWorkflowAction::StepFinish {
                                                    target_id: step_id_fin.clone(),
                                                    title: step_title_fin.clone(),
                                                },
                                                cx,
                                            );
                                        }))
                                        .child("步骤收官"),
                                )
                            })
                            .when_some(readme_rel, |el, rel| {
                                el.child(render_doc_action_btn(
                                    "step-open-readme",
                                    "看步骤 README",
                                    rel,
                                    false,
                                    t,
                                    cx,
                                ))
                            })
                            .when_some(plan_doc_rel, |el, rel| {
                                el.child(render_doc_action_btn(
                                    "step-open-plan",
                                    "看步骤施工计划",
                                    rel,
                                    true,
                                    t,
                                    cx,
                                ))
                            })
                    }),
            )
            .when(!step.summary.is_empty(), |el| {
                el.child(
                    div()
                        .text_size(px(metrics::FONT_SM))
                        .text_color(rgb(t.text_secondary))
                        .child(SharedString::from(step.summary.clone())),
                )
            }),
    );

    // 2. 计划 vs 结果对照区
    body = body.child(
        div()
            .w_full()
            .flex()
            .flex_row()
            .gap(px(12.0))
            .child(render_plan_result_card(
                "计划（打算怎么干）",
                &step.plan_md,
                t.accent_primary,
                t,
            ))
            .child(render_plan_result_card(
                "结果（实际交付与验证）",
                &step.result_md,
                t.accent_emerald,
                t,
            )),
    );

    // 3. 分段面板列表
    let seg_count = step.segments.len();
    let done_count = step.completed_segments();
    let mut seg_section = div()
        .w_full()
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
                            "分段执行清单（{done_count}/{seg_count} 段已完成）"
                        ))),
                )
                .child(
                    div()
                        .text_size(px(metrics::FONT_XS))
                        .text_color(rgb(t.text_muted))
                        .child("点击分段标题展开 / 收起小步任务表与施工计划"),
                ),
        );

    for (idx, seg) in step.segments.iter().enumerate() {
        let expanded = app.steps_state.expanded_segments.contains(&seg.id);
        seg_section = seg_section.child(render_segment_card(app, seg, idx, expanded, t, cx));
    }

    body = body.child(seg_section);

    // 4. 步骤级附属非计划文档（如调研/设计笔记）
    let extra_docs: Vec<_> = step
        .docs
        .iter()
        .filter(|d| d.kind != StepDocKind::Plan)
        .collect();
    if !extra_docs.is_empty() {
        let mut docs_row = div().flex().flex_wrap().items_center().gap(px(6.0));
        for (i, doc) in extra_docs.into_iter().enumerate() {
            let rel = doc.rel_path.clone();
            docs_row = docs_row.child(
                div()
                    .id(("step-extra-doc", i))
                    .cursor_pointer()
                    .px(px(8.0))
                    .py(px(4.0))
                    .rounded(px(metrics::RADIUS_SM))
                    .bg(rgb(t.bg_panel))
                    .hover(|s| s.bg(rgb(t.bg_card_hover)))
                    .border_1()
                    .border_color(rgb(t.border_subtle))
                    .text_size(px(metrics::FONT_XS))
                    .text_color(rgb(t.text_primary))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.steps_open_doc(rel.clone(), cx);
                    }))
                    .child(SharedString::from(format!(
                        "[{}] {}",
                        doc.kind.label_cn(),
                        doc.title
                    ))),
            );
        }
        body = body.child(
            div()
                .w_full()
                .p(px(12.0))
                .rounded(px(metrics::RADIUS_MD))
                .bg(rgb(t.bg_panel))
                .border_1()
                .border_color(rgb(t.border_subtle))
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .text_size(px(metrics::FONT_XS))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(t.text_secondary))
                        .child("步骤附属材料"),
                )
                .child(docs_row),
        );
    }

    body.into_any_element()
}

fn render_plan_result_card(
    heading: &'static str,
    markdown_body: &str,
    accent: u32,
    t: ThemePalette,
) -> AnyElement {
    let trimmed = markdown_body.trim();
    let display = if trimmed.is_empty() {
        "暂未填写".to_string()
    } else {
        compact_markdown_preview(trimmed, 4, 150)
    };

    div()
        .flex_1()
        .min_w_0()
        .p(px(12.0))
        .rounded(px(metrics::RADIUS_MD))
        .bg(rgb(t.bg_panel))
        .border_1()
        .border_color(rgb(t.border_subtle))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(
                    div()
                        .w(px(3.0))
                        .h(px(13.0))
                        .rounded(px(2.0))
                        .bg(rgb(accent)),
                )
                .child(
                    div()
                        .text_size(px(metrics::FONT_SM))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(t.text_primary))
                        .child(heading),
                ),
        )
        .child(
            div()
                .text_size(px(metrics::FONT_XS))
                .text_color(if trimmed.is_empty() {
                    rgb(t.text_muted)
                } else {
                    rgb(t.text_secondary)
                })
                .child(SharedString::from(display)),
        )
        .into_any_element()
}

fn render_segment_card(
    app: &ProjectsMgrApp,
    seg: &SegmentNode,
    idx: usize,
    expanded: bool,
    t: ThemePalette,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let seg_id_click = seg.id.clone();
    let accent = status_accent(seg.status, t);
    let plan_doc_rel = seg.plan_doc().map(|d| d.rel_path.clone());
    let readme_rel = seg.readme_rel_path.clone();
    let proj_path = app.steps_state.project_root.clone().unwrap_or_default();
    let seg_git_link = app
        .steps_state
        .git_tracker
        .segment_branches
        .get(&seg.id)
        .cloned();

    let mut card = div()
        .w_full()
        .rounded(px(metrics::RADIUS_MD))
        .bg(rgb(t.bg_panel))
        .border_1()
        .border_color(if expanded {
            rgb(t.border_strong)
        } else {
            rgb(t.border_subtle)
        })
        .flex()
        .flex_col();

    // 分段折叠抬头
    card = card.child(
        div()
            .w_full()
            .px(px(12.0))
            .py(px(9.0))
            .bg(if expanded {
                color_alpha(accent, 0x10)
            } else {
                color_alpha(t.bg_panel, 0xFF)
            })
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .child(
                div()
                    .id(("seg-header-toggle", idx))
                    .cursor_pointer()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.steps_toggle_segment(seg_id_click.clone(), cx);
                    }))
                    .child(
                        div()
                            .text_size(px(metrics::FONT_SM))
                            .text_color(rgb(t.text_muted))
                            .child(if expanded { "▾" } else { "▸" }),
                    )
                    .child(badge_pill(seg.id.clone(), accent))
                    .child(
                        div()
                            .text_size(px(metrics::FONT_SM))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(t.text_primary))
                            .child(SharedString::from(seg.title.clone())),
                    )
                    .child(badge_pill(seg.status.label_cn(), accent))
                    .when(!seg.tasks.is_empty(), |el| {
                        el.child(
                            div()
                                .text_size(px(11.0))
                                .text_color(rgb(t.text_muted))
                                .child(SharedString::from(format!("{} 小步", seg.tasks.len()))),
                        )
                    })
                    .when_some(seg_git_link, |el, link| {
                        el.child(render_git_branch_jump_chip(
                            ("seg-git-link", idx),
                            &link,
                            &proj_path,
                            t,
                            cx,
                        ))
                    }),
            )
            .child({
                let seg_not_done = seg.status != StepStatus::Completed;
                let seg_id_w = seg.id.clone();
                let seg_title_w = seg.title.clone();
                let seg_id_f = seg.id.clone();
                let seg_title_f = seg.title.clone();
                let seg_id_ai = seg.id.clone();
                let seg_title_ai = seg.title.clone();
                let seg_body_ai = if seg.plan_md.is_empty() {
                    seg.summary.clone()
                } else {
                    seg.plan_md.clone()
                };
                div()
                    .flex_none()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.0))
                    .child(
                        div()
                            .id(("seg-attach-ai", idx))
                            .cursor_pointer()
                            .px(px(6.0))
                            .py(px(2.5))
                            .rounded(px(metrics::RADIUS_SM))
                            .bg(rgb(t.bg_card))
                            .hover(|s| s.bg(rgb(t.bg_card_hover)))
                            .border_1()
                            .border_color(rgb(t.accent_violet))
                            .text_size(px(10.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(t.accent_violet))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.chat_attach_step_segment(
                                    seg_id_ai.clone(),
                                    seg_title_ai.clone(),
                                    seg_body_ai.clone(),
                                    cx,
                                );
                            }))
                            .child("+ AI"),
                    )
                    .when(seg_not_done, |el| {
                        el.child(
                            div()
                                .id(("seg-ai-work", idx))
                                .cursor_pointer()
                                .px(px(7.0))
                                .py(px(2.5))
                                .rounded(px(metrics::RADIUS_SM))
                                .bg(rgb(t.accent_primary))
                                .text_size(px(11.0))
                                .text_color(rgb(t.text_on_accent))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.ensure_skill_or_prompt(
                                        "step-work",
                                        PendingAiWorkflowAction::StepWork {
                                            target_id: seg_id_w.clone(),
                                            title: seg_title_w.clone(),
                                        },
                                        cx,
                                    );
                                }))
                                .child("/step-work"),
                        )
                        .child(
                            div()
                                .id(("seg-ai-finish", idx))
                                .cursor_pointer()
                                .px(px(7.0))
                                .py(px(2.5))
                                .rounded(px(metrics::RADIUS_SM))
                                .bg(rgb(t.bg_card))
                                .hover(|s| s.bg(rgb(t.bg_card_hover)))
                                .border_1()
                                .border_color(rgb(t.border_subtle))
                                .text_size(px(11.0))
                                .text_color(rgb(t.text_primary))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.ensure_skill_or_prompt(
                                        "step-finish",
                                        PendingAiWorkflowAction::StepFinish {
                                            target_id: seg_id_f.clone(),
                                            title: seg_title_f.clone(),
                                        },
                                        cx,
                                    );
                                }))
                                .child("/step-finish"),
                        )
                    })
                    .when_some(readme_rel, |el, rel| {
                        el.child(render_doc_action_btn(
                            ("seg-open-readme", idx),
                            "README",
                            rel,
                            false,
                            t,
                            cx,
                        ))
                    })
                    .when_some(plan_doc_rel, |el, rel| {
                        el.child(render_doc_action_btn(
                            ("seg-open-plan", idx),
                            "看施工计划",
                            rel,
                            true,
                            t,
                            cx,
                        ))
                    })
            }),
    );

    if expanded {
        let mut detail = div()
            .w_full()
            .p(px(12.0))
            .border_t_1()
            .border_color(rgb(t.border_subtle))
            .flex()
            .flex_col()
            .gap(px(10.0));

        // 分段摘要 + 计划/结果小框
        if !seg.summary.is_empty() {
            detail = detail.child(
                div()
                    .text_size(px(metrics::FONT_XS))
                    .text_color(rgb(t.text_secondary))
                    .child(SharedString::from(seg.summary.clone())),
            );
        }

        if !seg.plan_md.trim().is_empty() || !seg.result_md.trim().is_empty() {
            detail = detail.child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .gap(px(10.0))
                    .child(render_compact_box(
                        "分段计划",
                        &seg.plan_md,
                        t.accent_primary,
                        t,
                    ))
                    .child(render_compact_box(
                        "实际结果",
                        &seg.result_md,
                        t.accent_emerald,
                        t,
                    )),
            );
        }

        // N.M.K 小步任务表
        if !seg.tasks.is_empty() {
            let mut table = div()
                .w_full()
                .rounded(px(metrics::RADIUS_SM))
                .border_1()
                .border_color(rgb(t.border_subtle))
                .flex()
                .flex_col()
                // 表头
                .child(
                    div()
                        .w_full()
                        .px(px(10.0))
                        .py(px(6.0))
                        .bg(rgb(t.bg_sidebar))
                        .border_b_1()
                        .border_color(rgb(t.border_subtle))
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(t.text_secondary))
                        .child(div().w(px(64.0)).flex_none().child("小步"))
                        .child(div().flex_1().min_w_0().child("计划做什么"))
                        .child(div().flex_1().min_w_0().child("结果"))
                        .child(div().w(px(120.0)).flex_none().child("记录")),
                );

            for (row_idx, task) in seg.tasks.iter().enumerate() {
                let is_even = row_idx % 2 == 1;
                let is_highlighted = app
                    .steps_state
                    .highlighted_task_id
                    .as_deref()
                    .is_some_and(|hid| hid == task.id);
                let task_commits = app
                    .steps_state
                    .git_tracker
                    .task_commits
                    .get(&task.id)
                    .cloned()
                    .unwrap_or_default();

                let mut record_cell = div()
                    .w(px(140.0))
                    .flex_none()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(4.0));

                if task_commits.is_empty() {
                    record_cell = record_cell.child(
                        div()
                            .font_family(t.font_mono)
                            .text_size(px(11.0))
                            .text_color(rgb(t.text_muted))
                            .child(SharedString::from(if task.record.trim().is_empty() {
                                "—".to_string()
                            } else {
                                task.record.clone()
                            })),
                    );
                } else {
                    for (c_idx, commit) in task_commits.iter().take(2).enumerate() {
                        let nav_proj = proj_path.clone();
                        let nav_oid = commit.oid.clone();
                        record_cell = record_cell.child(
                            div()
                                .id(("task-commit-jump", idx * 1000 + row_idx * 10 + c_idx))
                                .cursor_pointer()
                                .px(px(5.0))
                                .py(px(1.0))
                                .rounded(px(metrics::RADIUS_SM))
                                .bg(color_alpha(t.accent_primary, 0x1A))
                                .hover(|s| s.bg(color_alpha(t.accent_primary, 0x30)))
                                .border_1()
                                .border_color(color_alpha(t.accent_primary, 0x55))
                                .font_family(t.font_mono)
                                .text_size(px(10.5))
                                .text_color(rgb(t.accent_primary))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.navigate_to(
                                        NavigationTarget::GitCommit {
                                            project_path: nav_proj.clone(),
                                            oid: Some(nav_oid.clone()),
                                            branch_filter: None,
                                            file_filter: None,
                                        },
                                        cx,
                                    );
                                }))
                                .child(SharedString::from(commit.short_oid.clone())),
                        );
                        if !commit.body.trim().is_empty() {
                            let body_oid = commit.oid.clone();
                            let body_open = app
                                .steps_state
                                .expanded_task_commit_oids
                                .contains(&commit.oid);
                            record_cell = record_cell.child(
                                div()
                                    .id(("task-commit-body-toggle", idx * 1000 + row_idx * 10 + c_idx))
                                    .cursor_pointer()
                                    .px(px(4.0))
                                    .py(px(1.0))
                                    .rounded(px(metrics::RADIUS_SM))
                                    .bg(rgb(t.bg_card))
                                    .hover(|s| s.bg(rgb(t.bg_card_hover)))
                                    .border_1()
                                    .border_color(rgb(t.border_subtle))
                                    .text_size(px(10.0))
                                    .text_color(rgb(t.text_secondary))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.steps_toggle_task_commit_body(body_oid.clone(), cx);
                                    }))
                                    .child(if body_open { "收起" } else { "正文" }),
                            );
                        }
                    }
                }

                table = table.child(
                    div()
                        .w_full()
                        .px(px(10.0))
                        .py(px(6.0))
                        .bg(if is_highlighted {
                            color_alpha(t.accent_amber, 0x22)
                        } else if is_even {
                            color_alpha(t.bg_canvas, 0xFF)
                        } else {
                            color_alpha(t.bg_panel, 0xFF)
                        })
                        .when(row_idx > 0, |el| {
                            el.border_t_1().border_color(rgb(t.border_subtle))
                        })
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .items_start()
                                .gap(px(8.0))
                                .text_size(px(metrics::FONT_XS))
                                .child(
                                    div()
                                        .w(px(64.0))
                                        .flex_none()
                                        .font_family(t.font_mono)
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(t.accent_primary))
                                        .child(SharedString::from(task.id.clone())),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_color(rgb(t.text_primary))
                                        .child(SharedString::from(task.plan.clone())),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_color(rgb(t.text_secondary))
                                        .child(SharedString::from(if task.result.trim().is_empty() {
                                            "—".to_string()
                                        } else {
                                            task.result.clone()
                                        })),
                                )
                                .child(record_cell),
                        )
                        .children(task_commits.into_iter().filter_map(|c| {
                            if !c.body.trim().is_empty()
                                && app
                                    .steps_state
                                    .expanded_task_commit_oids
                                    .contains(&c.oid)
                            {
                                Some(
                                    div()
                                        .ml(px(72.0))
                                        .p(px(8.0))
                                        .rounded(px(metrics::RADIUS_SM))
                                        .bg(rgb(t.bg_sidebar))
                                        .border_1()
                                        .border_color(rgb(t.border_subtle))
                                        .text_size(px(11.0))
                                        .text_color(rgb(t.text_secondary))
                                        .child(SharedString::from(format!(
                                            "{}（{}）\n{}",
                                            c.subject, c.date_short, c.body
                                        ))),
                                )
                            } else {
                                None
                            }
                        })),
                );
            }
            detail = detail.child(table);
        }

        // 分段额外非计划文档
        let extra_docs: Vec<_> = seg
            .docs
            .iter()
            .filter(|d| d.kind != StepDocKind::Plan)
            .collect();
        if !extra_docs.is_empty() {
            let mut row = div().flex().flex_wrap().items_center().gap(px(6.0));
            for (d_idx, doc) in extra_docs.into_iter().enumerate() {
                let rel = doc.rel_path.clone();
                row = row.child(
                    div()
                        .id(("seg-extra-doc", idx * 100 + d_idx))
                        .cursor_pointer()
                        .px(px(8.0))
                        .py(px(3.0))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(rgb(t.bg_card))
                        .hover(|s| s.bg(rgb(t.bg_card_hover)))
                        .border_1()
                        .border_color(rgb(t.border_subtle))
                        .text_size(px(11.0))
                        .text_color(rgb(t.text_primary))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.steps_open_doc(rel.clone(), cx);
                        }))
                        .child(SharedString::from(format!(
                            "[{}] {}",
                            doc.kind.label_cn(),
                            doc.title
                        ))),
                );
            }
            detail = detail.child(row);
        }

        card = card.child(detail);
    }

    card.into_any_element()
}

fn render_compact_box(
    label: &'static str,
    body: &str,
    accent: u32,
    t: ThemePalette,
) -> AnyElement {
    let trimmed = body.trim();
    div()
        .flex_1()
        .min_w_0()
        .p(px(9.0))
        .rounded(px(metrics::RADIUS_SM))
        .bg(rgb(t.bg_canvas))
        .border_1()
        .border_color(rgb(t.border_subtle))
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            div()
                .text_size(px(11.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(accent))
                .child(label),
        )
        .child(
            div()
                .text_size(px(metrics::FONT_XS))
                .text_color(if trimmed.is_empty() {
                    rgb(t.text_muted)
                } else {
                    rgb(t.text_secondary)
                })
                .child(SharedString::from(if trimmed.is_empty() {
                    "暂未填写".to_string()
                } else {
                    compact_markdown_preview(trimmed, 5, 180)
                })),
        )
        .into_any_element()
}

fn render_git_branch_jump_chip(
    id: impl Into<gpui::ElementId>,
    link: &StepBranchLink,
    project_path: &str,
    t: ThemePalette,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let label = if let Some(br) = link.branch_name.as_deref() {
        if link.ahead > 0 {
            format!("分支 {br} +{}", link.ahead)
        } else if link.is_current {
            format!("当前 {br}")
        } else {
            format!("分支 {br}")
        }
    } else if let Some(short) = link.merged_short_oid.as_deref() {
        format!("合入 {short}")
    } else {
        return div().into_any_element();
    };
    let is_merged_only = link.branch_name.is_none();
    let accent = if is_merged_only {
        t.accent_emerald
    } else {
        t.accent_primary
    };
    let nav_proj = project_path.to_string();
    let nav_oid = link.merged_commit_oid.clone();
    let nav_br = link.branch_name.clone();

    div()
        .id(id)
        .cursor_pointer()
        .flex_none()
        .px(px(6.0))
        .py(px(1.5))
        .rounded(px(metrics::RADIUS_SM))
        .bg(color_alpha(accent, 0x16))
        .hover(|s| s.bg(color_alpha(accent, 0x2A)))
        .border_1()
        .border_color(color_alpha(accent, 0x55))
        .font_family(t.font_mono)
        .text_size(px(10.5))
        .text_color(rgb(accent))
        .on_click(cx.listener(move |this, _, _, cx| {
            cx.stop_propagation();
            this.navigate_to(
                NavigationTarget::GitCommit {
                    project_path: nav_proj.clone(),
                    oid: nav_oid.clone(),
                    branch_filter: nav_br.clone(),
                    file_filter: None,
                },
                cx,
            );
        }))
        .child(SharedString::from(label))
        .into_any_element()
}

fn render_doc_action_btn(
    id: impl Into<gpui::ElementId>,
    label: &'static str,
    rel_path: String,
    primary: bool,
    t: ThemePalette,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    div()
        .id(id)
        .cursor_pointer()
        .px(px(9.0))
        .py(px(3.5))
        .rounded(px(metrics::RADIUS_SM))
        .bg(if primary {
            rgb(t.accent_primary)
        } else {
            rgb(t.bg_card)
        })
        .hover(|s| {
            s.bg(if primary {
                rgb(t.accent_primary)
            } else {
                rgb(t.bg_card_hover)
            })
        })
        .border_1()
        .border_color(if primary {
            rgb(t.accent_primary)
        } else {
            rgb(t.border_subtle)
        })
        .text_size(px(11.0))
        .font_weight(if primary {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::NORMAL
        })
        .text_color(if primary {
            rgb(t.text_on_accent)
        } else {
            rgb(t.text_primary)
        })
        .on_click(cx.listener(move |this, _, _, cx| {
            this.steps_open_doc(rel_path.clone(), cx);
        }))
        .child(label)
        .into_any_element()
}

/// 将步骤/分段小节 Markdown 清理为清晰可读的大白话多行文本，同时按行数与字符预算克制展示，避免挤出首屏
fn compact_markdown_preview(raw: &str, max_lines: usize, max_chars: usize) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut used_chars = 0usize;
    let mut truncated = false;
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let cleaned = trimmed
            .trim_start_matches('#')
            .trim()
            .replace("**", "");
        if cleaned.is_empty() {
            continue;
        }
        if lines.len() >= max_lines || used_chars >= max_chars {
            truncated = true;
            break;
        }
        let remain = max_chars.saturating_sub(used_chars);
        let char_count = cleaned.chars().count();
        if char_count > remain {
            let cut: String = cleaned.chars().take(remain).collect();
            lines.push(format!("{cut}…"));
            truncated = true;
            break;
        }
        used_chars += char_count;
        lines.push(cleaned);
    }
    if truncated {
        lines.push("（点右上角按钮阅读完整文档）".to_string());
    }
    lines.join("\n")
}
