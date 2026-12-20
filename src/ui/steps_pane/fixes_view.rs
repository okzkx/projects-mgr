//! 开发步骤「待修复清单」视图：统计胶囊、状态/优先级/关键词多维筛选、未修复置顶排序、展开详情与空态原台账直达。

use std::path::Path;

use gpui::{AnyElement, Context, FontWeight, SharedString, div, prelude::*, px, rgb};

use crate::files::parse_code_location_ref;
use crate::navigation::NavigationTarget;
use crate::steps::{FixEntry, FixStatus};
use crate::ui::app_view::ProjectsMgrApp;
use crate::ui::components::ToastKind;
use crate::ui::theme::{ThemePalette, badge_pill, color_alpha, metrics};

fn fix_status_accent(status: FixStatus, t: ThemePalette) -> u32 {
    match status {
        FixStatus::Open => t.accent_rose,
        FixStatus::Partial => t.accent_amber,
        FixStatus::Closed => t.accent_emerald,
    }
}

fn priority_accent(priority: &str, t: ThemePalette) -> u32 {
    let p = priority.trim().to_ascii_uppercase();
    if p.contains("P0") || p.contains("P1") || p.contains("高") {
        t.accent_rose
    } else if p.contains("P2") || p.contains("中") {
        t.accent_amber
    } else {
        t.text_muted
    }
}

pub fn render_fixes_view(
    app: &ProjectsMgrApp,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let ss = &app.steps_state;
    let fixes = &ss.data.fixes;
    let fixes_rel = ss.data.fixes_rel_path.clone();

    let open_count = fixes.iter().filter(|f| f.status == FixStatus::Open).count();
    let partial_count = fixes
        .iter()
        .filter(|f| f.status == FixStatus::Partial)
        .count();
    let closed_count = fixes
        .iter()
        .filter(|f| f.status == FixStatus::Closed)
        .count();
    let total_count = fixes.len();

    // 状态筛选按钮
    let status_options: [(Option<FixStatus>, &'static str); 4] = [
        (None, "全部状态"),
        (Some(FixStatus::Open), "未修复"),
        (Some(FixStatus::Partial), "部分闭环"),
        (Some(FixStatus::Closed), "已关闭"),
    ];
    let mut status_row = div().flex().items_center().gap(px(4.0));
    for (idx, (val, label)) in status_options.into_iter().enumerate() {
        let active = ss.fixes_status_filter == val;
        status_row = status_row.child(
            div()
                .id(("fixes-status-filter", idx))
                .cursor_pointer()
                .px(px(8.0))
                .py(px(2.5))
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
                    this.steps_set_fixes_status_filter(val, cx);
                }))
                .child(label),
        );
    }

    // 优先级筛选按钮
    let prio_options: [(Option<&'static str>, &'static str); 4] = [
        (None, "全部优先级"),
        (Some("P1"), "P1"),
        (Some("P2"), "P2"),
        (Some("P3"), "P3"),
    ];
    let mut prio_row = div().flex().items_center().gap(px(4.0));
    for (idx, (val, label)) in prio_options.into_iter().enumerate() {
        let active = ss.fixes_priority_filter.as_deref() == val;
        let val_owned = val.map(str::to_string);
        prio_row = prio_row.child(
            div()
                .id(("fixes-prio-filter", idx))
                .cursor_pointer()
                .px(px(7.0))
                .py(px(2.5))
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
                    this.steps_set_fixes_priority_filter(val_owned.clone(), cx);
                }))
                .child(label),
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
                        .gap(px(6.0))
                        .child(
                            div()
                                .text_size(px(metrics::FONT_MD))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(t.text_primary))
                                .child("待修复清单"),
                        )
                        .child(badge_pill(format!("未修复 {open_count}"), t.accent_rose))
                        .child(badge_pill(format!("部分闭环 {partial_count}"), t.accent_amber))
                        .child(badge_pill(format!("已关闭 {closed_count}"), t.accent_emerald))
                        .child(badge_pill(format!("总计 {total_count}"), t.accent_primary)),
                )
                .when_some(fixes_rel.clone(), |el, rel| {
                    el.child(
                        div()
                            .id("fixes-open-raw-doc")
                            .cursor_pointer()
                            .px(px(10.0))
                            .py(px(4.0))
                            .rounded(px(metrics::RADIUS_SM))
                            .bg(rgb(t.bg_card))
                            .hover(|s| s.bg(rgb(t.bg_card_hover)))
                            .border_1()
                            .border_color(rgb(t.border_subtle))
                            .text_size(px(metrics::FONT_XS))
                            .text_color(rgb(t.text_primary))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.steps_open_doc(rel.clone(), cx);
                            }))
                            .child("阅读待修复清单原文"),
                    )
                }),
        )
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
                        .child(status_row)
                        .child(prio_row),
                )
                .child(
                    div()
                        .w(px(230.0))
                        .flex_none()
                        .child(app.steps_fixes_search_input.clone()),
                ),
        );

    let kw = ss.fixes_keyword.trim().to_ascii_lowercase();
    let mut filtered: Vec<&FixEntry> = fixes
        .iter()
        .filter(|entry| {
            if let Some(st) = ss.fixes_status_filter
                && entry.status != st
            {
                return false;
            }
            if let Some(prio) = ss.fixes_priority_filter.as_deref()
                && !entry.priority.to_ascii_uppercase().contains(prio)
            {
                return false;
            }
            if !kw.is_empty() {
                let hit = entry.id.to_ascii_lowercase().contains(&kw)
                    || entry.category.to_ascii_lowercase().contains(&kw)
                    || entry.title_and_symptom.to_ascii_lowercase().contains(&kw)
                    || entry.conclusion.to_ascii_lowercase().contains(&kw)
                    || entry
                        .locations
                        .iter()
                        .any(|loc| loc.to_ascii_lowercase().contains(&kw));
                if !hit {
                    return false;
                }
            }
            true
        })
        .collect();

    // 未修复永远置顶：Open < Partial < Closed
    filtered.sort_by_key(|e| match e.status {
        FixStatus::Open => 0_u8,
        FixStatus::Partial => 1_u8,
        FixStatus::Closed => 2_u8,
    });

    let body: AnyElement = if fixes.is_empty() {
        render_fixes_empty_state(fixes_rel, t, cx)
    } else if filtered.is_empty() {
        div()
            .flex_1()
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
                    .child("当前筛选条件下没有匹配的待修复条目，可清空关键词或切换筛选状态。"),
            )
            .into_any_element()
    } else {
        let mut list = div()
            .id("steps-fixes-list-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p(px(14.0))
            .bg(rgb(t.bg_canvas))
            .flex()
            .flex_col()
            .gap(px(8.0));

        for (idx, entry) in filtered.into_iter().enumerate() {
            let expanded = ss.expanded_fix_ids.contains(&entry.id);
            let proj_root = ss.project_root.as_deref().unwrap_or("");
            list = list.child(render_fix_card(entry, idx, expanded, proj_root, t, cx));
        }
        list.into_any_element()
    };

    div()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .size_full()
        .flex()
        .flex_col()
        .bg(rgb(t.bg_canvas))
        .child(header)
        .child(body)
        .into_any_element()
}

fn render_fix_card(
    entry: &FixEntry,
    idx: usize,
    expanded: bool,
    project_root: &str,
    t: ThemePalette,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let fix_id = entry.id.clone();
    let status_color = fix_status_accent(entry.status, t);
    let prio_color = priority_accent(&entry.priority, t);

    let mut card = div()
        .w_full()
        .rounded(px(metrics::RADIUS_MD))
        .bg(rgb(t.bg_panel))
        .border_1()
        .border_color(if entry.status == FixStatus::Open {
            color_alpha(t.accent_rose, 0x55)
        } else {
            color_alpha(t.border_subtle, 0xFF)
        })
        .flex()
        .flex_col();

    card = card.child(
        div()
            .id(("fix-card-toggle", idx))
            .cursor_pointer()
            .w_full()
            .px(px(12.0))
            .py(px(9.0))
            .hover(|s| s.bg(rgb(t.bg_card_hover)))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.0))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.steps_toggle_fix_expanded(fix_id.clone(), cx);
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(7.0))
                    .child(
                        div()
                            .text_size(px(metrics::FONT_XS))
                            .text_color(rgb(t.text_muted))
                            .child(if expanded { "▾" } else { "▸" }),
                    )
                    .child(
                        div()
                            .font_family(t.font_mono)
                            .text_size(px(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(t.accent_primary))
                            .child(SharedString::from(entry.id.clone())),
                    )
                    .when(!entry.priority.is_empty(), |el| {
                        el.child(badge_pill(entry.priority.clone(), prio_color))
                    })
                    .when(!entry.category.is_empty(), |el| {
                        el.child(badge_pill(entry.category.clone(), t.accent_violet))
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(metrics::FONT_SM))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(t.text_primary))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .child(SharedString::from(entry.title_and_symptom.clone())),
                    ),
            )
            .child({
                let fix_id_ai = entry.id.clone();
                let fix_title_ai = entry.title_and_symptom.clone();
                let fix_content_ai = format!(
                    "编号：{}\n优先级：{}\n分类：{}\n现象：{}\n落点：{}\n结论：{}",
                    entry.id,
                    entry.priority,
                    entry.category,
                    entry.title_and_symptom,
                    entry.locations.join("、"),
                    entry.conclusion
                );
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(
                        div()
                            .id(("fix-attach-ai", idx))
                            .cursor_pointer()
                            .px(px(6.0))
                            .py(px(1.5))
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
                                this.chat_attach_fix_item(
                                    fix_id_ai.clone(),
                                    fix_title_ai.clone(),
                                    fix_content_ai.clone(),
                                    cx,
                                );
                            }))
                            .child("+ AI"),
                    )
                    .child(badge_pill(
                        if entry.status_label.is_empty() {
                            entry.status.label_cn().to_string()
                        } else {
                            entry.status_label.clone()
                        },
                        status_color,
                    ))
            }),
    );

    if expanded {
        let mut detail = div()
            .w_full()
            .p(px(12.0))
            .border_t_1()
            .border_color(rgb(t.border_subtle))
            .bg(rgb(t.bg_canvas))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(3.0))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(t.text_muted))
                            .child("问题现象"),
                    )
                    .child(
                        div()
                            .text_size(px(metrics::FONT_XS))
                            .text_color(rgb(t.text_primary))
                            .child(SharedString::from(entry.title_and_symptom.clone())),
                    ),
            );

        if !entry.locations.is_empty() {
            let mut loc_row = div().flex().flex_wrap().items_center().gap(px(6.0));
            let root_path = Path::new(project_root);
            for (l_idx, loc) in entry.locations.iter().enumerate() {
                let parsed = parse_code_location_ref(loc, root_path);
                let exists = parsed.is_some();
                let proj_nav = project_root.to_string();
                let raw_loc = loc.clone();
                loc_row = loc_row.child(
                    div()
                        .id(("fix-loc-chip", idx * 100 + l_idx))
                        .cursor_pointer()
                        .px(px(7.0))
                        .py(px(2.5))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(if exists {
                            color_alpha(t.accent_primary, 0x16)
                        } else {
                            color_alpha(t.bg_panel, 0xFF)
                        })
                        .hover(|s| {
                            if exists {
                                s.bg(color_alpha(t.accent_primary, 0x2A))
                            } else {
                                s.bg(rgb(t.bg_card_hover))
                            }
                        })
                        .border_1()
                        .border_color(if exists {
                            color_alpha(t.accent_primary, 0x55)
                        } else {
                            color_alpha(t.border_subtle, 0xFF)
                        })
                        .font_family(t.font_mono)
                        .text_size(px(11.0))
                        .text_color(if exists {
                            rgb(t.accent_primary)
                        } else {
                            rgb(t.text_muted)
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some((rel, line)) = parsed.clone() {
                                this.navigate_to(
                                    NavigationTarget::FileLocation {
                                        project_path: proj_nav.clone(),
                                        rel_path: rel,
                                        line,
                                        open_in_split: this.split_files_open,
                                    },
                                    cx,
                                );
                            } else {
                                this.push_toast(
                                    ToastKind::Warning,
                                    format!("源码落点不存在或尚未创建：{raw_loc}"),
                                    None,
                                    None,
                                    cx,
                                );
                            }
                        }))
                        .child(SharedString::from(if exists {
                            format!("{loc} →")
                        } else {
                            format!("{loc}（未找到）")
                        })),
                );
            }
            detail = detail.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(t.text_muted))
                            .child("源码落点"),
                    )
                    .child(loc_row),
            );
        }

        if !entry.conclusion.trim().is_empty() {
            detail = detail.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(3.0))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(t.text_muted))
                            .child("方向与结论"),
                    )
                    .child(
                        div()
                            .text_size(px(metrics::FONT_XS))
                            .text_color(rgb(t.text_secondary))
                            .child(SharedString::from(entry.conclusion.clone())),
                    ),
            );
        }

        card = card.child(detail);
    }

    card.into_any_element()
}

fn render_fixes_empty_state(
    fixes_rel: Option<String>,
    t: ThemePalette,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    div()
        .flex_1()
        .min_h_0()
        .p(px(24.0))
        .bg(rgb(t.bg_canvas))
        .child(
            div()
                .max_w(px(560.0))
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
                        .gap(px(8.0))
                        .child(badge_pill("零未修复", t.accent_emerald))
                        .child(
                            div()
                                .text_size(px(metrics::FONT_MD))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(t.text_primary))
                                .child("当前待修复清单暂无开放缺陷"),
                        ),
                )
                .child(
                    div()
                        .text_size(px(metrics::FONT_SM))
                        .text_color(rgb(t.text_secondary))
                        .child("当开发或验收过程中发现跨步骤缺陷并记入 .agents/steps/待修复清单/待修复清单.md 后，此处会自动置顶展示未修复条目并支持按优先级和关键词筛选。"),
                )
                .when_some(fixes_rel, |el, rel| {
                    el.child(
                        div()
                            .pt(px(4.0))
                            .flex()
                            .child(
                                div()
                                    .id("fixes-empty-open-doc")
                                    .cursor_pointer()
                                    .px(px(12.0))
                                    .py(px(5.0))
                                    .rounded(px(metrics::RADIUS_SM))
                                    .bg(rgb(t.accent_primary))
                                    .text_size(px(metrics::FONT_SM))
                                    .text_color(rgb(t.text_on_accent))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.steps_open_doc(rel.clone(), cx);
                                    }))
                                    .child("阅读待修复清单原文"),
                            ),
                    )
                }),
        )
        .into_any_element()
}
