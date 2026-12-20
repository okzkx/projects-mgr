//! 顶栏组件（38px 纤细 Zed 风格）：左侧侧栏切换与当前项目面包屑，中部快览胶囊，右侧高频操作按钮。

use gpui::{AnyElement, Context, SharedString, div, prelude::*, px, rgb};

use crate::model::{ProjectEntry, ProjectSummary};
use crate::ui::app_view::ProjectsMgrApp;
use crate::ui::theme::{badge_pill, color_alpha, color_dot, metrics};

pub fn render_topbar(
    app: &ProjectsMgrApp,
    active_project: Option<&ProjectEntry>,
    active_summary: Option<&ProjectSummary>,
    parent_hint: Option<&str>,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;

    let toggle_label = if app.sidebar_collapsed {
        "展开侧栏"
    } else {
        "收起侧栏"
    };

    let can_back = app.nav_history.can_go_back();
    let can_forward = app.nav_history.can_go_forward();

    let mut left = div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .min_w_0()
        .child(
            div()
                .id("topbar-toggle-sidebar")
                .cursor_pointer()
                .px(px(8.0))
                .py(px(4.0))
                .rounded(px(metrics::RADIUS_SM))
                .bg(rgb(t.bg_card))
                .hover(|s| s.bg(rgb(t.bg_card_hover)))
                .border_1()
                .border_color(rgb(t.border_subtle))
                .text_size(px(metrics::FONT_SM))
                .text_color(rgb(t.text_secondary))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.toggle_sidebar(cx);
                }))
                .child(toggle_label),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(3.0))
                .child(
                    div()
                        .id("topbar-nav-back")
                        .cursor_pointer()
                        .px(px(6.0))
                        .py(px(3.0))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(rgb(t.bg_card))
                        .hover(|s| {
                            if can_back {
                                s.bg(rgb(t.bg_card_hover))
                            } else {
                                s
                            }
                        })
                        .border_1()
                        .border_color(rgb(t.border_subtle))
                        .text_size(px(metrics::FONT_SM))
                        .text_color(if can_back {
                            rgb(t.text_primary)
                        } else {
                            rgb(t.text_muted)
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.navigate_back(cx);
                        }))
                        .child("←"),
                )
                .child(
                    div()
                        .id("topbar-nav-forward")
                        .cursor_pointer()
                        .px(px(6.0))
                        .py(px(3.0))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(rgb(t.bg_card))
                        .hover(|s| {
                            if can_forward {
                                s.bg(rgb(t.bg_card_hover))
                            } else {
                                s
                            }
                        })
                        .border_1()
                        .border_color(rgb(t.border_subtle))
                        .text_size(px(metrics::FONT_SM))
                        .text_color(if can_forward {
                            rgb(t.text_primary)
                        } else {
                            rgb(t.text_muted)
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.navigate_forward(cx);
                        }))
                        .child("→"),
                ),
        )
        .child(
            div()
                .flex_none()
                .text_size(px(metrics::FONT_MD))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(rgb(t.text_primary))
                .child("projects-mgr"),
        )
        .child(
            div()
                .flex_none()
                .text_size(px(metrics::FONT_SM))
                .text_color(rgb(t.border_strong))
                .child("/"),
        );

    if let Some(proj) = active_project {
        left = left.child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .min_w_0()
                .child(
                    div()
                        .text_size(px(metrics::FONT_BASE))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(rgb(t.text_primary))
                        .child(SharedString::from(proj.name.clone())),
                )
                .when_some(parent_hint, |el, hint| {
                    el.child(
                        div()
                            .px(px(5.0))
                            .py(px(1.0))
                            .rounded(px(metrics::RADIUS_SM))
                            .bg(rgb(t.bg_track))
                            .text_size(px(metrics::FONT_XS))
                            .text_color(rgb(t.text_secondary))
                            .child(SharedString::from(hint.to_string())),
                    )
                }),
        );

        if let Some(summary) = active_summary {
            if !summary.exists {
                left = left.child(badge_pill("路径失效", t.accent_rose));
            } else {
                if summary.git.is_repo {
                    let branch_label = summary.git.display_branch();
                    let branch_color = if summary.git.conflicts > 0 {
                        t.accent_rose
                    } else if summary.git.is_dirty() {
                        t.accent_amber
                    } else {
                        t.accent_emerald
                    };
                    left = left.child(badge_pill(format!("分支 {branch_label}"), branch_color));
                } else {
                    left = left.child(badge_pill("普通目录", t.text_muted));
                }

                if summary.steps.has_steps_dir {
                    let step_badge = match (
                        summary.steps.current_step,
                        summary.steps.next_segment.as_deref(),
                    ) {
                        (Some(step), Some(next)) => format!("步骤 {step} · 下一段 {next}"),
                        (Some(step), None) => format!("步骤 {step}"),
                        _ => format!(
                            "步骤 {}/{}",
                            summary.steps.completed_segments, summary.steps.total_segments
                        ),
                    };
                    left = left.child(badge_pill(step_badge, t.accent_violet));
                }
            }
        }
    } else {
        left = left.child(
            div()
                .text_size(px(metrics::FONT_SM))
                .text_color(rgb(t.text_muted))
                .child("未选中项目"),
        );
    }

    let refresh_label = if app.is_refreshing {
        "刷新中..."
    } else {
        "刷新全部"
    };

    let right = div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .flex_none()
        .child(
            div()
                .id("topbar-refresh-all")
                .cursor_pointer()
                .flex()
                .items_center()
                .gap(px(5.0))
                .px(px(9.0))
                .py(px(4.0))
                .rounded(px(metrics::RADIUS_SM))
                .bg(rgb(t.bg_card))
                .hover(|s| s.bg(rgb(t.bg_card_hover)))
                .border_1()
                .border_color(rgb(t.border_subtle))
                .text_size(px(metrics::FONT_SM))
                .text_color(rgb(t.text_primary))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.refresh_all_projects(true, cx);
                }))
                .child(color_dot(
                    if app.is_refreshing {
                        t.accent_amber
                    } else {
                        t.accent_emerald
                    },
                    6.0,
                ))
                .child(refresh_label),
        )
        .child(
            div()
                .id("topbar-fetch-all")
                .cursor_pointer()
                .px(px(9.0))
                .py(px(4.0))
                .rounded(px(metrics::RADIUS_SM))
                .bg(rgb(t.bg_card))
                .hover(|s| s.bg(rgb(t.bg_card_hover)))
                .border_1()
                .border_color(rgb(t.border_subtle))
                .text_size(px(metrics::FONT_SM))
                .text_color(rgb(t.text_secondary))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.fetch_all_projects(cx);
                }))
                .child(if app.is_fetching_all {
                    "拉取中..."
                } else {
                    "全部 Fetch"
                }),
        )
        .child(
            div()
                .id("topbar-import-legacy")
                .cursor_pointer()
                .px(px(9.0))
                .py(px(4.0))
                .rounded(px(metrics::RADIUS_SM))
                .bg(rgb(t.bg_card))
                .hover(|s| s.bg(rgb(t.bg_card_hover)))
                .border_1()
                .border_color(rgb(t.border_subtle))
                .text_size(px(metrics::FONT_SM))
                .text_color(rgb(t.text_secondary))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.import_legacy_projects(cx);
                }))
                .child("导入旧插件"),
        )
        .child(
            div()
                .id("topbar-toggle-ai-chat")
                .cursor_pointer()
                .px(px(9.0))
                .py(px(4.0))
                .rounded(px(metrics::RADIUS_SM))
                .bg(if app.chat_drawer_open {
                    rgb(t.bg_card_active)
                } else {
                    rgb(t.bg_card)
                })
                .hover(|s| s.bg(rgb(t.bg_card_hover)))
                .border_1()
                .border_color(if app.chat_drawer_open {
                    rgb(t.accent_primary)
                } else {
                    rgb(t.border_subtle)
                })
                .text_size(px(metrics::FONT_SM))
                .font_weight(if app.chat_drawer_open {
                    gpui::FontWeight::SEMIBOLD
                } else {
                    gpui::FontWeight::NORMAL
                })
                .text_color(if app.chat_drawer_open {
                    rgb(t.accent_primary)
                } else {
                    rgb(t.text_primary)
                })
                .on_click(cx.listener(|this, _, _, cx| {
                    this.toggle_chat_drawer(cx);
                }))
                .child("AI 助手"),
        )
        .child(
            div()
                .id("topbar-open-settings")
                .cursor_pointer()
                .px(px(9.0))
                .py(px(4.0))
                .rounded(px(metrics::RADIUS_SM))
                .bg(rgb(t.bg_card))
                .hover(|s| s.bg(rgb(t.bg_card_hover)))
                .border_1()
                .border_color(rgb(t.border_subtle))
                .text_size(px(metrics::FONT_SM))
                .text_color(rgb(t.text_primary))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.open_settings_modal(crate::ui::settings_modal::SettingsTab::AiProviders, cx);
                }))
                .child("设置"),
        )
        .child(
            div()
                .id("topbar-add-project")
                .cursor_pointer()
                .px(px(10.0))
                .py(px(4.0))
                .rounded(px(metrics::RADIUS_SM))
                .bg(rgb(t.accent_primary))
                .hover(|s| s.bg(color_alpha(t.accent_primary, 0xE0)))
                .text_size(px(metrics::FONT_SM))
                .text_color(rgb(t.text_on_accent))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.open_add_project_action(cx);
                }))
                .child("+ 添加项目"),
        );

    div()
        .w_full()
        .h(px(metrics::TOPBAR_HEIGHT))
        .flex_none()
        .px(px(10.0))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .bg(rgb(t.bg_topbar))
        .border_b_1()
        .border_color(rgb(t.border_subtle))
        .child(left)
        .child(right)
        .into_any_element()
}
