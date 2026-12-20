//! 中部工作区专题切换条与占位概览面板：展示三大专题切换和当前项目的真实探测概要。

use gpui::{AnyElement, Context, SharedString, div, prelude::*, px, rgb};

use crate::model::{ActiveTopic, ProjectEntry, ProjectSummary};
use crate::ui::app_view::ProjectsMgrApp;
use crate::ui::components::render_vertical_splitter;
use crate::ui::files_pane::{render_files_pane, render_split_files_preview_pane};
use crate::ui::git_pane::render_git_pane;
use crate::ui::overview_pane::render_overview_pane;
use crate::ui::steps_pane::render_steps_pane;
use crate::ui::theme::{color_alpha, metrics};

pub fn render_workspace_area(
    app: &ProjectsMgrApp,
    active_project: Option<&ProjectEntry>,
    _active_summary: Option<&ProjectSummary>,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    if app.overview_mode {
        return div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(rgb(t.bg_canvas))
            .child(render_overview_pane(app, cx))
            .into_any_element();
    }
    let topic_bar = render_topic_tab_bar(app, active_project.is_some(), cx);

    let content_area: AnyElement = match (active_project, app.active_topic) {
        (Some(proj), ActiveTopic::Steps) => {
            let primary = render_steps_pane(app, proj, cx);
            if app.split_files_open {
                let splitter = render_vertical_splitter(
                    "workspace-split-resizer",
                    t,
                    app.is_resizing_split,
                    cx,
                    |this, cx| this.start_split_resize(cx),
                );
                let secondary = render_split_files_preview_pane(app, proj, cx);
                div()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .size_full()
                    .flex()
                    .child(primary)
                    .child(splitter)
                    .child(secondary)
                    .into_any_element()
            } else {
                primary
            }
        }
        (Some(proj), ActiveTopic::Files) => render_files_pane(app, proj, cx),
        (Some(proj), ActiveTopic::Git) => {
            let primary = render_git_pane(app, proj, cx);
            if app.split_files_open {
                let splitter = render_vertical_splitter(
                    "workspace-split-resizer",
                    t,
                    app.is_resizing_split,
                    cx,
                    |this, cx| this.start_split_resize(cx),
                );
                let secondary = render_split_files_preview_pane(app, proj, cx);
                div()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .size_full()
                    .flex()
                    .child(primary)
                    .child(splitter)
                    .child(secondary)
                    .into_any_element()
            } else {
                primary
            }
        }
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
    has_project: bool,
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

    let can_split = has_project && app.active_topic != ActiveTopic::Files;
    row = row.child(tabs).child(
        div()
            .flex()
            .items_center()
            .gap(px(10.0))
            .when(can_split, |el| {
                el.child(
                    div()
                        .id("topic-toggle-split-files")
                        .cursor_pointer()
                        .px(px(8.0))
                        .py(px(2.5))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(if app.split_files_open {
                            rgb(t.bg_card_active)
                        } else {
                            rgb(t.bg_card)
                        })
                        .hover(|s| s.bg(rgb(t.bg_card_hover)))
                        .border_1()
                        .border_color(if app.split_files_open {
                            rgb(t.accent_primary)
                        } else {
                            rgb(t.border_subtle)
                        })
                        .text_size(px(11.0))
                        .text_color(if app.split_files_open {
                            rgb(t.accent_primary)
                        } else {
                            rgb(t.text_secondary)
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toggle_split_files(cx);
                        }))
                        .child(if app.split_files_open {
                            "关闭分屏对照"
                        } else {
                            "左右分屏对照"
                        }),
                )
            })
            .child(
                div()
                    .text_size(px(metrics::FONT_XS))
                    .text_color(rgb(t.text_muted))
                    .child(SharedString::from(format!("主题：{}", t.name))),
            ),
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
