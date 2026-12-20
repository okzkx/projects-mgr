//! 开发步骤「路线图」顶部概览：总体进度条、状态筛选胶囊与柔和暖琥珀「下一步推进」聚焦卡片。

use gpui::{AnyElement, Context, FontWeight, SharedString, div, prelude::*, px, rgb};

use crate::steps::StepStatus;
use crate::ui::app_view::ProjectsMgrApp;
use crate::ui::steps_pane::state::StepsFilterMode;
use crate::ui::theme::{ThemePalette, badge_pill, color_alpha, metrics, micro_bar};

pub fn render_roadmap_header(
    app: &ProjectsMgrApp,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let data = &app.steps_state.data;

    let total_steps = data.steps.len();
    let completed_steps = data
        .steps
        .iter()
        .filter(|s| s.status == StepStatus::Completed)
        .count();
    let in_progress_steps = data
        .steps
        .iter()
        .filter(|s| s.status == StepStatus::InProgress)
        .count();
    let total_segs = data.total_segments();
    let done_segs = data.completed_segments();
    let ratio = data.progress_ratio();
    let pct = (ratio * 100.0).round() as u32;

    let next_target = data.resolve_next_target();

    let filters = [
        StepsFilterMode::All,
        StepsFilterMode::InProgress,
        StepsFilterMode::Planned,
        StepsFilterMode::Completed,
    ];
    let mut filter_row = div().flex().items_center().gap(px(5.0));
    for (idx, mode) in filters.into_iter().enumerate() {
        let active = app.steps_state.filter_mode == mode;
        filter_row = filter_row.child(
            div()
                .id(("steps-filter", idx))
                .cursor_pointer()
                .px(px(8.0))
                .py(px(2.5))
                .rounded(px(metrics::RADIUS_SM))
                .bg(if active {
                    rgb(t.bg_card_active)
                } else {
                    rgb(t.bg_panel)
                })
                .hover(|s| s.bg(rgb(t.bg_card_hover)))
                .border_1()
                .border_color(if active {
                    rgb(t.accent_primary)
                } else {
                    rgb(t.border_subtle)
                })
                .text_size(px(11.0))
                .font_weight(if active {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
                .text_color(if active {
                    rgb(t.accent_primary)
                } else {
                    rgb(t.text_secondary)
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.steps_set_filter_mode(mode, cx);
                }))
                .child(mode.label_cn()),
        );
    }

    div()
        .w_full()
        .flex_none()
        .p(px(12.0))
        .bg(rgb(t.bg_panel))
        .border_b_1()
        .border_color(rgb(t.border_subtle))
        .flex()
        .flex_col()
        .gap(px(10.0))
        // 第一行：路线图标题 + 总体进度条 + 状态胶囊
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .text_size(px(metrics::FONT_MD))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(t.text_primary))
                                        .child(SharedString::from(data.title.clone())),
                                )
                                .child(badge_pill(
                                    format!("{pct}% · {done_segs}/{total_segs} 段"),
                                    t.accent_emerald,
                                ))
                                .child(badge_pill(
                                    format!("已收官 {completed_steps}/{total_steps} 步"),
                                    t.accent_primary,
                                ))
                                .when(in_progress_steps > 0, |el| {
                                    el.child(badge_pill(
                                        format!("施工中 {in_progress_steps}"),
                                        t.accent_amber,
                                    ))
                                }),
                        )
                        .when(!data.subtitle.is_empty(), |el| {
                            el.child(
                                div()
                                    .text_size(px(metrics::FONT_XS))
                                    .text_color(rgb(t.text_muted))
                                    .child(SharedString::from(data.subtitle.clone())),
                            )
                        }),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(micro_bar(ratio, t.accent_emerald, t.bg_track, 170.0))
                        .child(filter_row),
                ),
        )
        // 第二行：「下一步推进」暖琥珀高亮卡
        .when_some(next_target, |el, (step_id, seg_id, seg_title, seg_summary)| {
            let seg_jump = seg_id.clone();
            el.child(
                div()
                    .id("steps-next-hero-card")
                    .cursor_pointer()
                    .w_full()
                    .px(px(12.0))
                    .py(px(8.0))
                    .rounded(px(metrics::RADIUS_MD))
                    .bg(color_alpha(t.accent_amber, 0x1A))
                    .hover(|s| s.bg(color_alpha(t.accent_amber, 0x26)))
                    .border_1()
                    .border_color(color_alpha(t.accent_amber, 0x66))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.steps_jump_to_segment(step_id, seg_jump.clone(), cx);
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(badge_pill("下一步推进", t.accent_amber))
                            .child(
                                div()
                                    .text_size(px(metrics::FONT_SM))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(t.text_primary))
                                    .child(SharedString::from(format!(
                                        "步骤 {step_id} · 分段 {seg_id} {seg_title}"
                                    ))),
                            )
                            .when(!seg_summary.is_empty(), |inner| {
                                inner.child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_size(px(metrics::FONT_XS))
                                        .text_color(rgb(t.text_secondary))
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .child(SharedString::from(seg_summary)),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(metrics::FONT_XS))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(t.accent_amber))
                            .child("定位展开 →"),
                    ),
            )
        })
        .into_any_element()
}

pub fn render_roadmap_body_placeholder(app: &ProjectsMgrApp, t: ThemePalette) -> AnyElement {
    let steps = &app.steps_state.data.steps;
    div()
        .flex_1()
        .min_h_0()
        .p(px(16.0))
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
                .child(SharedString::from(format!(
                    "已解析 {} 个大步骤、{} 个分段（完整折叠步骤列表与「计划 vs 结果」详情视图将在 4.2.2 接入）。",
                    steps.len(),
                    app.steps_state.data.total_segments()
                ))),
        )
        .into_any_element()
}
