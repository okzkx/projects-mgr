//! 开发步骤「外置拓展需求」视图：按 `## 方向分组` 呈现卡片、#编号 依赖跳转高亮与已转正历史折叠区。

use gpui::{AnyElement, Context, FontWeight, SharedString, div, prelude::*, px, rgb};

use crate::steps::ExtensionEntry;
use crate::ui::app_view::ProjectsMgrApp;
use crate::ui::skills_center::PendingAiWorkflowAction;
use crate::ui::theme::{ThemePalette, badge_pill, color_alpha, metrics};

pub fn render_extensions_view(
    app: &ProjectsMgrApp,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let ss = &app.steps_state;
    let extensions = &ss.data.extensions;
    let promoted = &ss.data.promoted_extensions;
    let ext_rel = ss.data.extensions_rel_path.clone();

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
                .gap(px(8.0))
                .child(
                    div()
                        .text_size(px(metrics::FONT_MD))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(t.text_primary))
                        .child("外置拓展需求"),
                )
                .child(badge_pill(
                    format!("暂存 {} 项", extensions.len()),
                    t.accent_violet,
                ))
                .when(!promoted.is_empty(), |el| {
                    el.child(badge_pill(
                        format!("已转正 {} 项", promoted.len()),
                        t.accent_emerald,
                    ))
                })
                .when_some(ss.highlighted_extension_id, |el, hid| {
                    el.child(badge_pill(format!("已定位 #{hid}"), t.accent_amber))
                }),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .when_some(ext_rel.clone(), |el, rel| {
                    el.child(
                        div()
                            .id("ext-open-raw-doc")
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
                            .child("阅读外置拓展原文"),
                    )
                }),
        );

    let mut scroll = div()
        .id("steps-extensions-scroll")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .p(px(14.0))
        .bg(rgb(t.bg_canvas))
        .flex()
        .flex_col()
        .gap(px(14.0));

    if extensions.is_empty() && promoted.is_empty() {
        scroll = scroll.child(
            div()
                .max_w(px(560.0))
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
                        .child("当前暂无暂存的外置拓展需求"),
                )
                .child(
                    div()
                        .text_size(px(metrics::FONT_SM))
                        .text_color(rgb(t.text_secondary))
                        .child("把暂缓实施的想法、长远特性或路线外优化记入 .agents/steps/外置拓展需求/外置拓展需求.md 后，此处会按方向分组展示并支持 #编号 依赖定位。"),
                ),
        );
    } else {
        // 保持原始方向出现顺序进行分组
        let mut group_order: Vec<String> = Vec::new();
        for item in extensions {
            let g = if item.group.trim().is_empty() {
                "未分组拓展".to_string()
            } else {
                item.group.clone()
            };
            if !group_order.contains(&g) {
                group_order.push(g);
            }
        }

        for group_name in group_order {
            let members: Vec<&ExtensionEntry> = extensions
                .iter()
                .filter(|item| {
                    let g = if item.group.trim().is_empty() {
                        "未分组拓展"
                    } else {
                        item.group.as_str()
                    };
                    g == group_name
                })
                .collect();

            let mut section = div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .w(px(3.0))
                                .h(px(14.0))
                                .rounded(px(2.0))
                                .bg(rgb(t.accent_violet)),
                        )
                        .child(
                            div()
                                .text_size(px(metrics::FONT_MD))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(t.text_primary))
                                .child(SharedString::from(group_name.clone())),
                        )
                        .child(badge_pill(format!("{} 项", members.len()), t.text_muted)),
                );

            for entry in members {
                let highlighted = ss.highlighted_extension_id == Some(entry.id);
                section = section.child(render_extension_card(entry, highlighted, t, cx));
            }
            scroll = scroll.child(section);
        }

        // 已转正历史折叠条
        if !promoted.is_empty() {
            let expanded = ss.show_promoted_extensions;
            let mut box_el = div()
                .w_full()
                .rounded(px(metrics::RADIUS_MD))
                .bg(rgb(t.bg_panel))
                .border_1()
                .border_color(rgb(t.border_subtle))
                .flex()
                .flex_col()
                .child(
                    div()
                        .id("ext-promoted-toggle")
                        .cursor_pointer()
                        .w_full()
                        .px(px(12.0))
                        .py(px(8.0))
                        .hover(|s| s.bg(rgb(t.bg_card_hover)))
                        .flex()
                        .items_center()
                        .justify_between()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.steps_toggle_promoted_extensions(cx);
                        }))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .text_size(px(metrics::FONT_SM))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(t.text_secondary))
                                .child(if expanded { "▾" } else { "▸" })
                                .child(SharedString::from(format!(
                                    "已转正进入正式路线的历史记录 ({})",
                                    promoted.len()
                                ))),
                        )
                        .child(badge_pill("已转正", t.accent_emerald)),
                );

            if expanded {
                let mut rows = div()
                    .w_full()
                    .p(px(10.0))
                    .border_t_1()
                    .border_color(rgb(t.border_subtle))
                    .flex()
                    .flex_col()
                    .gap(px(6.0));
                for item in promoted {
                    rows = rows.child(
                        div()
                            .w_full()
                            .px(px(10.0))
                            .py(px(6.0))
                            .rounded(px(metrics::RADIUS_SM))
                            .bg(rgb(t.bg_canvas))
                            .border_1()
                            .border_color(rgb(t.border_subtle))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.0))
                            .text_size(px(metrics::FONT_XS))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(badge_pill(item.id.clone(), t.accent_emerald))
                                    .child(
                                        div()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(t.text_primary))
                                            .child(SharedString::from(item.title.clone())),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .text_color(rgb(t.text_muted))
                                    .child(SharedString::from(format!("→ {}", item.promoted_to)))
                                    .when(!item.date.is_empty(), |el| {
                                        el.child(SharedString::from(item.date.clone()))
                                    }),
                            ),
                    );
                }
                box_el = box_el.child(rows);
            }
            scroll = scroll.child(box_el);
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

fn render_extension_card(
    entry: &ExtensionEntry,
    highlighted: bool,
    t: ThemePalette,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let mut card = div()
        .id(("ext-card", entry.id as usize))
        .w_full()
        .p(px(12.0))
        .rounded(px(metrics::RADIUS_MD))
        .bg(if highlighted {
            color_alpha(t.accent_amber, 0x1A)
        } else {
            color_alpha(t.bg_panel, 0xFF)
        })
        .border_1()
        .border_color(if highlighted {
            rgb(t.accent_amber)
        } else {
            rgb(t.border_subtle)
        })
        .flex()
        .flex_col()
        .gap(px(7.0))
        // 标题行
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child({
                    let ext_id = format!("#{}", entry.id);
                    let ext_title = entry.title.clone();
                    let ext_summary = entry
                        .bullets
                        .iter()
                        .map(|(k, v)| format!("{k}：{v}"))
                        .collect::<Vec<_>>()
                        .join("；");
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(7.0))
                        .child(badge_pill(format!("#{}", entry.id), t.accent_primary))
                        .child(
                            div()
                                .text_size(px(metrics::FONT_SM))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(t.text_primary))
                                .child(SharedString::from(entry.title.clone())),
                        )
                        .child(
                            div()
                                .id(("ext-ai-design", entry.id as usize))
                                .cursor_pointer()
                                .px(px(7.0))
                                .py(px(2.0))
                                .rounded(px(metrics::RADIUS_SM))
                                .bg(rgb(t.bg_card))
                                .hover(|s| s.bg(rgb(t.bg_card_hover)))
                                .border_1()
                                .border_color(rgb(t.border_strong))
                                .text_size(px(11.0))
                                .text_color(rgb(t.accent_primary))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.ensure_skill_or_prompt(
                                        "step-design",
                                        PendingAiWorkflowAction::StepDesign {
                                            ext_id: ext_id.clone(),
                                            title: ext_title.clone(),
                                            summary: ext_summary.clone(),
                                        },
                                        cx,
                                    );
                                }))
                                .child("转正立案 /step-design"),
                        )
                })
                .when(!entry.status.is_empty(), |el| {
                    el.child(badge_pill(entry.status.clone(), t.accent_amber))
                }),
        );

    // 关联说明 + 可点击 #编号 依赖芯片
    if !entry.relations.trim().is_empty() || !entry.ref_ids.is_empty() {
        let mut rel_row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.0));
        if !entry.relations.trim().is_empty() {
            rel_row = rel_row.child(
                div()
                    .text_size(px(11.5))
                    .text_color(rgb(t.text_muted))
                    .child(SharedString::from(entry.relations.clone())),
            );
        }
        for ref_id in &entry.ref_ids {
            let target_id = *ref_id;
            rel_row = rel_row.child(
                div()
                    .id(("ext-ref", entry.id as usize * 1000 + target_id as usize))
                    .cursor_pointer()
                    .px(px(6.0))
                    .py(px(1.5))
                    .rounded(px(metrics::RADIUS_SM))
                    .bg(color_alpha(t.accent_amber, 0x20))
                    .hover(|s| s.bg(color_alpha(t.accent_amber, 0x35)))
                    .border_1()
                    .border_color(color_alpha(t.accent_amber, 0x66))
                    .font_family(t.font_mono)
                    .text_size(px(11.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(t.accent_amber))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.steps_highlight_extension(target_id, cx);
                    }))
                    .child(SharedString::from(format!("定位 #{target_id}"))),
            );
        }
        card = card.child(rel_row);
    }

    // 四条大白话要点
    if !entry.bullets.is_empty() {
        let mut bullets_col = div().flex().flex_col().gap(px(4.0));
        for (k, v) in &entry.bullets {
            bullets_col = bullets_col.child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(6.0))
                    .text_size(px(metrics::FONT_XS))
                    .child(
                        div()
                            .flex_none()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(t.text_primary))
                            .child(SharedString::from(format!("• {k}："))),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_color(rgb(t.text_secondary))
                            .child(SharedString::from(v.clone())),
                    ),
            );
        }
        card = card.child(bullets_col);
    }

    card.into_any_element()
}
