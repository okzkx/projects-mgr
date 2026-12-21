//! Zed 风格统一命令面板（`Ctrl+Shift+P`）与全局跨专题聚合检索（`Ctrl+K`）GPUI 浮层渲染器。

use gpui::{AnyElement, Context, FontWeight, KeyDownEvent, SharedString, div, prelude::*, px, rgb};

pub use crate::palette::{
    PaletteAction, PaletteEntry, PaletteMode, build_command_palette_entries,
    build_cross_topic_entries,
};
use crate::ui::app_view::ProjectsMgrApp;
use crate::ui::theme::{badge_pill, color_alpha, metrics};

pub fn render_command_palette_overlay(
    app: &ProjectsMgrApp,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let mode = app.palette_mode;
    let entries = app.current_palette_entries();
    let selected_idx = app
        .palette_selected
        .min(entries.len().saturating_sub(1));

    let mut list_box = div()
        .id("cmd-palette-results-scroll")
        .w_full()
        .max_h(px(380.0))
        .overflow_y_scroll()
        .p(px(6.0))
        .flex()
        .flex_col()
        .gap(px(2.0));

    if entries.is_empty() {
        list_box = list_box.child(
            div()
                .px(px(12.0))
                .py(px(20.0))
                .text_size(px(metrics::FONT_SM))
                .text_color(rgb(t.text_muted))
                .child("未找到匹配命令或跨专题结果，请尝试更换关键词。"),
        );
    } else {
        for (idx, item) in entries.into_iter().enumerate() {
            let is_selected = idx == selected_idx;
            let action = item.action.clone();
            let cat_accent = match item.category.as_str() {
                "开发步骤" | "外置拓展" => t.accent_violet,
                "待修复" => t.accent_rose,
                "Git 提交" => t.accent_amber,
                "工程文件" => t.accent_emerald,
                _ => t.accent_primary,
            };

            list_box = list_box.child(
                div()
                    .id(("cmd-palette-item", idx))
                    .cursor_pointer()
                    .w_full()
                    .px(px(10.0))
                    .py(px(6.0))
                    .rounded(px(metrics::RADIUS_MD))
                    .bg(if is_selected {
                        rgb(t.bg_card_active)
                    } else {
                        rgb(t.bg_panel)
                    })
                    .hover(|s| s.bg(rgb(t.bg_card_hover)))
                    .border_1()
                    .border_color(if is_selected {
                        rgb(t.accent_primary)
                    } else {
                        rgb(t.bg_panel)
                    })
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.execute_palette_action(action.clone(), window, cx);
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(badge_pill(item.category, cat_accent))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(1.0))
                                    .child(
                                        div()
                                            .text_size(px(metrics::FONT_SM))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(t.text_primary))
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .child(SharedString::from(item.title)),
                                    )
                                    .when(!item.subtitle.is_empty(), |el| {
                                        el.child(
                                            div()
                                                .text_size(px(11.0))
                                                .text_color(rgb(t.text_muted))
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .child(SharedString::from(item.subtitle)),
                                        )
                                    }),
                            ),
                    )
                    .when_some(item.shortcut, |el, sc| {
                        el.child(
                            div()
                                .flex_none()
                                .px(px(6.0))
                                .py(px(2.0))
                                .rounded(px(metrics::RADIUS_SM))
                                .bg(rgb(t.bg_sidebar))
                                .border_1()
                                .border_color(rgb(t.border_subtle))
                                .font_family(t.font_mono)
                                .text_size(px(10.5))
                                .text_color(rgb(t.text_secondary))
                                .child(sc),
                        )
                    }),
            );
        }
    }

    div()
        .id("cmd-palette-backdrop")
        .absolute()
        .inset_0()
        .bg(color_alpha(t.bg_modal_backdrop, 0x55))
        .flex()
        .justify_center()
        .items_start()
        .pt(px(54.0))
        .on_click(cx.listener(|this, _, _, cx| {
            this.close_command_palette(cx);
        }))
        .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
            match event.keystroke.key.as_str() {
                "up" => {
                    this.move_palette_selection(-1, cx);
                    cx.stop_propagation();
                }
                "down" => {
                    this.move_palette_selection(1, cx);
                    cx.stop_propagation();
                }
                "escape" => {
                    this.close_command_palette(cx);
                    cx.stop_propagation();
                }
                _ => {}
            }
        }))
        .child(
            div()
                .id("cmd-palette-card")
                .w(px(640.0))
                .max_w(px(740.0))
                .rounded(px(metrics::RADIUS_LG))
                .bg(rgb(t.bg_panel))
                .border_1()
                .border_color(rgb(t.border_strong))
                .shadow_lg()
                .flex()
                .flex_col()
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .w_full()
                        .p(px(10.0))
                        .border_b_1()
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
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .child(mode_tab(
                                            "palette-mode-cmd",
                                            "命令面板 Ctrl+Shift+P",
                                            mode == PaletteMode::Commands,
                                            t,
                                            cx.listener(|this, _, window, cx| {
                                                this.open_command_palette(
                                                    PaletteMode::Commands,
                                                    window,
                                                    cx,
                                                );
                                            }),
                                        ))
                                        .child(mode_tab(
                                            "palette-mode-search",
                                            "跨专题聚合检索 Ctrl+K",
                                            mode == PaletteMode::CrossTopicSearch,
                                            t,
                                            cx.listener(|this, _, window, cx| {
                                                this.open_command_palette(
                                                    PaletteMode::CrossTopicSearch,
                                                    window,
                                                    cx,
                                                );
                                            }),
                                        )),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.5))
                                        .text_color(rgb(t.text_muted))
                                        .child("↑↓ 选择 · Enter 执行 · Esc 关闭"),
                                ),
                        )
                        .child(app.palette_input.clone()),
                )
                .child(list_box),
        )
        .into_any_element()
}

fn mode_tab(
    id: &'static str,
    label: &'static str,
    active: bool,
    t: crate::ui::theme::ThemePalette,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .cursor_pointer()
        .px(px(8.0))
        .py(px(3.0))
        .rounded(px(metrics::RADIUS_SM))
        .bg(if active {
            rgb(t.bg_card_active)
        } else {
            rgb(t.bg_card)
        })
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
        .on_click(on_click)
        .child(label)
        .into_any_element()
}
