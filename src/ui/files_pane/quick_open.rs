//! Zed 风格居中悬浮的 `Ctrl+P` 全工程文件快速定位浮层。

use gpui::{
    AnyElement, Context, FontWeight, HighlightStyle, KeyDownEvent, SharedString, StyledText, div,
    prelude::*, px, rgb,
};

use crate::ui::app_view::ProjectsMgrApp;
use crate::ui::files_pane::state::parent_rel_of;
use crate::ui::theme::{color_alpha, metrics};

/// 渲染 `Ctrl+P` 快速定位浮层（带半透明遮罩、模糊高亮列表与键盘上下回车交互）。
pub fn render_quick_open_overlay(
    app: &ProjectsMgrApp,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let fs_state = &app.files_state;
    let total_indexed = fs_state.file_index.as_ref().map(|i| i.len()).unwrap_or(0);
    let results = &fs_state.quick_open_results;
    let selected_idx = fs_state
        .quick_open_selected_idx
        .min(results.len().saturating_sub(1));

    let status_text = if fs_state.is_indexing_files && fs_state.file_index.is_none() {
        "正在建立项目文件索引...".to_string()
    } else if fs_state.quick_open_query.trim().is_empty() {
        format!("共索引 {total_indexed} 个文件 · 输入文件名或路径片段快速直达")
    } else {
        format!("匹配 {} / {total_indexed} 个文件", results.len())
    };

    let mut list_box = div()
        .id("quick-open-results-scroll")
        .w_full()
        .max_h(px(360.0))
        .overflow_y_scroll()
        .p(px(6.0))
        .flex()
        .flex_col()
        .gap(px(2.0));

    if results.is_empty() {
        list_box = list_box.child(
            div()
                .px(px(12.0))
                .py(px(20.0))
                .text_size(px(metrics::FONT_SM))
                .text_color(rgb(t.text_muted))
                .child(if fs_state.is_indexing_files {
                    "正在扫描项目文件（自动跳过 .git / target / node_modules 等目录）..."
                } else {
                    "未找到匹配的文件，请换个关键字试试。"
                }),
        );
    } else {
        for (idx, item) in results.iter().enumerate() {
            let is_selected = idx == selected_idx;
            let rel_for_click = item.rel_path.clone();
            let parent_dir = parent_rel_of(&item.rel_path);

            // 构造整段相对路径的命中字符高亮（严格校验 UTF-8 边界）
            let mut highlights = Vec::new();
            for range in &item.matched_byte_ranges {
                if range.start < range.end
                    && range.end <= item.rel_path.len()
                    && item.rel_path.is_char_boundary(range.start)
                    && item.rel_path.is_char_boundary(range.end)
                {
                    highlights.push((
                        range.clone(),
                        HighlightStyle {
                            color: Some(rgb(t.accent_primary).into()),
                            font_weight: Some(FontWeight::BOLD),
                            ..Default::default()
                        },
                    ));
                }
            }

            let path_styled = if highlights.is_empty() {
                StyledText::new(SharedString::from(item.rel_path.clone()))
            } else {
                StyledText::new(SharedString::from(item.rel_path.clone()))
                    .with_highlights(highlights)
            };

            list_box = list_box.child(
                div()
                    .id(("quick-open-item", idx))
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
                    .border_l_2()
                    .border_color(if is_selected {
                        rgb(t.accent_primary)
                    } else {
                        rgb(t.bg_panel)
                    })
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open_file_from_quick_open(&rel_for_click, cx);
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(1.0))
                            .child(
                                div()
                                    .text_size(px(metrics::FONT_BASE))
                                    .font_weight(if is_selected {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::MEDIUM
                                    })
                                    .text_color(rgb(t.text_primary))
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .child(SharedString::from(item.file_name.clone())),
                            )
                            .child(
                                div()
                                    .text_size(px(metrics::FONT_XS))
                                    .font_family(t.font_mono)
                                    .text_color(rgb(t.text_secondary))
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .child(path_styled),
                            ),
                    )
                    .when(!parent_dir.is_empty(), |el| {
                        el.child(
                            div()
                                .flex_none()
                                .px(px(6.0))
                                .py(px(1.0))
                                .rounded(px(metrics::RADIUS_SM))
                                .bg(rgb(t.bg_sidebar))
                                .text_size(px(10.0))
                                .font_family(t.font_mono)
                                .text_color(rgb(t.text_muted))
                                .child(SharedString::from(parent_dir)),
                        )
                    }),
            );
        }
    }

    div()
        .id("quick-open-backdrop")
        .absolute()
        .inset_0()
        .bg(color_alpha(t.bg_modal_backdrop, 0x38))
        .flex()
        .justify_center()
        .items_start()
        .pt(px(56.0))
        .on_click(cx.listener(|this, _, _, cx| {
            this.close_quick_open(cx);
        }))
        .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
            match event.keystroke.key.as_str() {
                "up" => {
                    this.move_quick_open_selection(-1, cx);
                    cx.stop_propagation();
                }
                "down" => {
                    this.move_quick_open_selection(1, cx);
                    cx.stop_propagation();
                }
                "escape" => {
                    this.close_quick_open(cx);
                    cx.stop_propagation();
                }
                _ => {}
            }
        }))
        .child(
            div()
                .id("quick-open-card")
                .w(px(620.0))
                .max_w(px(720.0))
                .rounded(px(metrics::RADIUS_LG))
                .bg(rgb(t.bg_panel))
                .border_1()
                .border_color(rgb(t.border_strong))
                .shadow_lg()
                .flex()
                .flex_col()
                .on_click(|_, _, cx| {
                    cx.stop_propagation();
                })
                .child(
                    div()
                        .w_full()
                        .p(px(10.0))
                        .border_b_1()
                        .border_color(rgb(t.border_subtle))
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_size(px(metrics::FONT_XS))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(t.text_secondary))
                                        .child("快速定位文件（Ctrl+P）"),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .text_color(rgb(t.text_muted))
                                        .child("↑↓ 选择 · Enter 打开 · Esc 关闭"),
                                ),
                        )
                        .child(app.quick_open_input.clone())
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(rgb(t.text_muted))
                                .child(SharedString::from(status_text)),
                        ),
                )
                .child(list_box),
        )
        .into_any_element()
}
