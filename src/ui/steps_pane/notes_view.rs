//! 开发步骤「分类笔记库」视图：支持按专题 / 按步骤 / 按类型三视角切换、分类占比条与已收官步骤笔记折叠收纳。

use gpui::{AnyElement, Context, FontWeight, SharedString, div, prelude::*, px, rgb};

use crate::steps::{NoteGroupMode, NoteItem, StepDocKind, group_notes};
use crate::ui::app_view::ProjectsMgrApp;
use crate::ui::theme::{ThemePalette, badge_pill, metrics};

fn kind_accent(kind: StepDocKind, t: ThemePalette) -> u32 {
    match kind {
        StepDocKind::Research => t.accent_primary,
        StepDocKind::Report => t.accent_emerald,
        StepDocKind::Design => t.accent_violet,
        StepDocKind::Plan => t.accent_amber,
    }
}

pub fn render_notes_view(
    app: &ProjectsMgrApp,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let ss = &app.steps_state;
    let all_notes = &ss.data.notes;

    let research_cnt = all_notes
        .iter()
        .filter(|n| n.kind == StepDocKind::Research)
        .count();
    let report_cnt = all_notes
        .iter()
        .filter(|n| n.kind == StepDocKind::Report)
        .count();
    let design_cnt = all_notes
        .iter()
        .filter(|n| n.kind == StepDocKind::Design)
        .count();
    let completed_cnt = all_notes.iter().filter(|n| n.step_completed).count();

    let modes = [
        NoteGroupMode::ByTopic,
        NoteGroupMode::ByStep,
        NoteGroupMode::ByKind,
    ];
    let mut mode_row = div().flex().items_center().gap(px(4.0));
    for (idx, mode) in modes.into_iter().enumerate() {
        let active = ss.notes_group_mode == mode;
        mode_row = mode_row.child(
            div()
                .id(("notes-mode", idx))
                .cursor_pointer()
                .px(px(9.0))
                .py(px(3.0))
                .rounded(px(metrics::RADIUS_SM))
                .bg(if active {
                    rgb(t.bg_card_active)
                } else {
                    rgb(t.bg_card)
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
                    this.steps_set_notes_group_mode(mode, cx);
                }))
                .child(mode.label_cn()),
        );
    }

    let header = div()
        .w_full()
        .flex_none()
        .p(px(12.0))
        .bg(rgb(t.bg_panel))
        .border_b_1()
        .border_color(rgb(t.border_subtle))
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
                .gap(px(7.0))
                .child(
                    div()
                        .text_size(px(metrics::FONT_MD))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(t.text_primary))
                        .child("分类笔记库"),
                )
                .child(badge_pill(format!("调研分析 {research_cnt}"), t.accent_primary))
                .child(badge_pill(format!("验收报告 {report_cnt}"), t.accent_emerald))
                .child(badge_pill(format!("设计笔记 {design_cnt}"), t.accent_violet)),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(mode_row)
                .when(completed_cnt > 0, |el| {
                    el.child(
                        div()
                            .id("notes-toggle-completed")
                            .cursor_pointer()
                            .px(px(8.0))
                            .py(px(3.0))
                            .rounded(px(metrics::RADIUS_SM))
                            .bg(if ss.show_completed_step_notes {
                                rgb(t.bg_card_active)
                            } else {
                                rgb(t.bg_card)
                            })
                            .hover(|s| s.bg(rgb(t.bg_card_hover)))
                            .border_1()
                            .border_color(rgb(t.border_subtle))
                            .text_size(px(11.0))
                            .text_color(rgb(t.text_secondary))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.steps_toggle_completed_step_notes(cx);
                            }))
                            .child(SharedString::from(format!(
                                "{}已收官步骤笔记 ({completed_cnt})",
                                if ss.show_completed_step_notes {
                                    "隐藏"
                                } else {
                                    "显示"
                                }
                            ))),
                    )
                }),
        );

    let mut scroll = div()
        .id("steps-notes-scroll")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .p(px(14.0))
        .bg(rgb(t.bg_canvas))
        .flex()
        .flex_col()
        .gap(px(12.0));

    if all_notes.is_empty() {
        scroll = scroll.child(
            div()
                .max_w(px(580.0))
                .p(px(18.0))
                .rounded(px(metrics::RADIUS_LG))
                .bg(rgb(t.bg_panel))
                .border_1()
                .border_color(rgb(t.border_subtle))
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .text_size(px(metrics::FONT_MD))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(t.text_primary))
                        .child("当前暂无独立调研、验收或设计笔记"),
                )
                .child(
                    div()
                        .text_size(px(metrics::FONT_SM))
                        .text_color(rgb(t.text_secondary))
                        .child("为了保持笔记库清爽，各步骤与分段的「施工计划」不会混入此处（可在路线图卡片上直接点「看施工计划」阅读）。后续在步骤目录或路线图 notes_root 中沉淀的调研、诊断、设计笔记会自动归类出现在这里。"),
                ),
        );
    } else {
        let visible_notes: Vec<NoteItem> = all_notes
            .iter()
            .filter(|n| ss.show_completed_step_notes || !n.step_completed)
            .cloned()
            .collect();

        if visible_notes.is_empty() {
            scroll = scroll.child(
                div()
                    .p(px(16.0))
                    .rounded(px(metrics::RADIUS_MD))
                    .bg(rgb(t.bg_panel))
                    .border_1()
                    .border_color(rgb(t.border_subtle))
                    .text_size(px(metrics::FONT_SM))
                    .text_color(rgb(t.text_secondary))
                    .child("当前全部笔记均归属已收官步骤，点击右上角「显示已收官步骤笔记」即可展开查阅。"),
            );
        } else {
            let grouped = group_notes(&visible_notes, ss.notes_group_mode);
            let mut global_idx = 0usize;
            for (group_title, items) in grouped {
                let mut section = div()
                    .w_full()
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
                                    .text_size(px(metrics::FONT_SM))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(t.text_primary))
                                    .child(SharedString::from(group_title)),
                            )
                            .child(badge_pill(format!("{} 篇", items.len()), t.text_muted)),
                    );

                for note in items {
                    let rel = note.rel_path.clone();
                    let kind_color = kind_accent(note.kind, t);
                    let display_rel = note
                        .rel_path
                        .strip_prefix(".agents/steps/")
                        .unwrap_or(&note.rel_path)
                        .to_string();
                    let card_idx = global_idx;
                    global_idx += 1;

                    section = section.child(
                        div()
                            .id(("note-item-card", card_idx))
                            .cursor_pointer()
                            .w_full()
                            .px(px(12.0))
                            .py(px(8.0))
                            .rounded(px(metrics::RADIUS_MD))
                            .bg(rgb(t.bg_panel))
                            .hover(|s| s.bg(rgb(t.bg_card_hover)))
                            .border_1()
                            .border_color(rgb(t.border_subtle))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.0))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.steps_open_doc(rel.clone(), cx);
                            }))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(badge_pill(note.kind.label_cn(), kind_color))
                                    .child(
                                        div()
                                            .text_size(px(metrics::FONT_SM))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(t.text_primary))
                                            .child(SharedString::from(note.title.clone())),
                                    )
                                    .when_some(note.segment_id.as_ref(), |el, seg| {
                                        el.child(badge_pill(seg.clone(), t.accent_primary))
                                    }),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .font_family(t.font_mono)
                                    .text_size(px(11.0))
                                    .text_color(rgb(t.text_muted))
                                    .child(SharedString::from(display_rel)),
                            ),
                    );
                }

                scroll = scroll.child(section);
            }
        }
    }

    div()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .size_full()
        .flex()
        .flex_col()
        .bg(rgb(t.bg_canvas))
        .child(header)
        .child(scroll)
        .into_any_element()
}
