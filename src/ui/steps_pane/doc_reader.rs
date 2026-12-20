//! 开发步骤内置只读 Markdown 文档阅读器：复用公共 `render_markdown_document`，提供返回看板、上一篇历史、大纲开关与富格式/源码切换。

use std::path::Path;

use gpui::{AnyElement, Context, FontWeight, SharedString, div, prelude::*, px, rgb};

use crate::navigation::NavigationTarget;
use crate::ui::app_view::ProjectsMgrApp;
use crate::ui::preview::render_markdown_document;
use crate::ui::theme::{ThemePalette, badge_pill, metrics};

pub fn render_steps_doc_reader(
    app: &ProjectsMgrApp,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let ss = &app.steps_state;
    let Some(doc_rel) = ss.active_doc_rel.as_deref() else {
        return div().into_any_element();
    };
    let content = ss.active_doc_content.as_deref().unwrap_or("");
    let project_root_str = ss.project_root.as_deref().unwrap_or("");
    let breadcrumb = doc_rel
        .strip_prefix(".agents/steps/")
        .unwrap_or(doc_rel)
        .to_string();
    let has_back = !ss.doc_history.is_empty();
    let show_toc = ss.doc_show_toc;
    let show_source = ss.doc_show_source;

    let proj_for_edit = project_root_str.to_string();
    let rel_for_edit = doc_rel.to_string();

    let top_bar = div()
        .w_full()
        .h(px(36.0))
        .flex_none()
        .px(px(12.0))
        .bg(rgb(t.bg_panel))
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
                .gap(px(6.0))
                .child(
                    div()
                        .id("steps-doc-close")
                        .cursor_pointer()
                        .flex_none()
                        .px(px(8.0))
                        .py(px(3.0))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(rgb(t.bg_card))
                        .hover(|s| s.bg(rgb(t.bg_card_hover)))
                        .border_1()
                        .border_color(rgb(t.border_subtle))
                        .text_size(px(metrics::FONT_XS))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(t.text_primary))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.steps_close_doc(cx);
                        }))
                        .child("← 返回看板"),
                )
                .when(has_back, |el| {
                    el.child(
                        div()
                            .id("steps-doc-back")
                            .cursor_pointer()
                            .flex_none()
                            .px(px(8.0))
                            .py(px(3.0))
                            .rounded(px(metrics::RADIUS_SM))
                            .bg(rgb(t.bg_card))
                            .hover(|s| s.bg(rgb(t.bg_card_hover)))
                            .border_1()
                            .border_color(rgb(t.border_subtle))
                            .text_size(px(metrics::FONT_XS))
                            .text_color(rgb(t.text_secondary))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.steps_doc_back(cx);
                            }))
                            .child("上一篇"),
                    )
                })
                .child(badge_pill("只读阅读", t.accent_violet))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(metrics::FONT_XS))
                        .font_family(t.font_mono)
                        .text_color(rgb(t.text_secondary))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .child(SharedString::from(breadcrumb)),
                ),
        )
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(6.0))
                .when(!show_source, |el| {
                    el.child(
                        div()
                            .id("steps-doc-toggle-toc")
                            .cursor_pointer()
                            .px(px(8.0))
                            .py(px(3.0))
                            .rounded(px(metrics::RADIUS_SM))
                            .bg(if show_toc {
                                rgb(t.bg_card_active)
                            } else {
                                rgb(t.bg_card)
                            })
                            .hover(|s| s.bg(rgb(t.bg_card_hover)))
                            .border_1()
                            .border_color(rgb(t.border_subtle))
                            .text_size(px(metrics::FONT_XS))
                            .text_color(rgb(t.text_secondary))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.steps_toggle_doc_toc(cx);
                            }))
                            .child(if show_toc { "隐藏大纲" } else { "显示大纲" }),
                    )
                })
                .child(
                    div()
                        .id("steps-doc-open-in-files")
                        .cursor_pointer()
                        .px(px(8.0))
                        .py(px(3.0))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(rgb(t.accent_primary))
                        .text_size(px(metrics::FONT_XS))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(t.text_on_accent))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.navigate_to(
                                NavigationTarget::FileLocation {
                                    project_path: proj_for_edit.clone(),
                                    rel_path: rel_for_edit.clone(),
                                    line: None,
                                    open_in_split: false,
                                },
                                cx,
                            );
                        }))
                        .child("在文件专题编辑"),
                )
                .child(
                    div()
                        .id("steps-doc-toggle-source")
                        .cursor_pointer()
                        .px(px(8.0))
                        .py(px(3.0))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(if show_source {
                            rgb(t.bg_card_active)
                        } else {
                            rgb(t.bg_card)
                        })
                        .hover(|s| s.bg(rgb(t.bg_card_hover)))
                        .border_1()
                        .border_color(rgb(t.border_subtle))
                        .text_size(px(metrics::FONT_XS))
                        .text_color(rgb(t.text_primary))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.steps_toggle_doc_source(cx);
                        }))
                        .child(if show_source { "切换富格式" } else { "查看源码" }),
                ),
        );

    let body = if show_source {
        render_readonly_source_view(content, t)
    } else {
        render_markdown_document(
            content,
            Path::new(project_root_str),
            doc_rel,
            t,
            show_toc,
            cx,
            |this, code, cx| this.copy_code_snippet(code, cx),
            |this, rel, cx| this.steps_handle_doc_link(rel, cx),
        )
    };

    div()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .size_full()
        .flex()
        .flex_col()
        .bg(rgb(t.bg_canvas))
        .child(top_bar)
        .child(body)
        .into_any_element()
}

fn render_readonly_source_view(content: &str, t: ThemePalette) -> AnyElement {
    let mut rows = div()
        .id("steps-doc-source-scroll")
        .flex_1()
        .min_w_0()
        .min_h_0()
        .overflow_y_scroll()
        .p(px(14.0))
        .bg(rgb(t.bg_canvas))
        .flex()
        .flex_col()
        .gap(px(2.0));

    for (idx, line) in content.lines().take(2500).enumerate() {
        rows = rows.child(
            div()
                .w_full()
                .flex()
                .items_start()
                .gap(px(12.0))
                .font_family(t.font_mono)
                .text_size(px(12.0))
                .child(
                    div()
                        .w(px(40.0))
                        .flex_none()
                        .text_color(rgb(t.text_muted))
                        .child(SharedString::from(format!("{:>4}", idx + 1))),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_color(rgb(t.text_primary))
                        .child(SharedString::from(line.to_string())),
                ),
        );
    }

    rows.into_any_element()
}
