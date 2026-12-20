//! Git 管理专题主工作台视图：顶栏子视图切换、非 Git 目录优雅降级与各子面板路由。

pub mod branches_stash_view;
pub mod changes_view;
pub mod diff_view;
pub mod graph_row;
pub mod history_view;
pub mod merge_chain_modal;
pub mod state;

pub use branches_stash_view::render_branches_stash_view;
pub use changes_view::render_changes_view;
pub use diff_view::render_diff_viewer;
pub use graph_row::render_commit_graph_row;
pub use history_view::render_history_view;
pub use merge_chain_modal::render_merge_chain_modal;
pub use state::{GitSubTab, GitWorkspaceState, MergeChainDialogState, SelectedGitChange};

use gpui::{AnyElement, Context, FontWeight, SharedString, div, prelude::*, px, rgb};

use crate::model::{ActiveTopic, ProjectEntry};
use crate::ui::app_view::ProjectsMgrApp;
use crate::ui::theme::{ThemePalette, badge_pill, metrics};

pub fn render_git_pane(
    app: &ProjectsMgrApp,
    active_project: &ProjectEntry,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let gs = &app.git_state;

    if !gs.loading_status && !gs.status.is_repo {
        return render_non_git_empty_state(active_project, t, cx);
    }

    let toolbar = render_git_toolbar(app, cx);
    let body: AnyElement = match gs.sub_tab {
        GitSubTab::Changes => render_changes_view(app, cx),
        GitSubTab::History => render_history_view(app, cx),
        GitSubTab::BranchesStash => render_branches_stash_view(app, cx),
    };

    div()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .size_full()
        .flex()
        .flex_col()
        .bg(rgb(t.bg_canvas))
        .child(toolbar)
        .when_some(gs.last_error.as_deref(), |el, err| {
            el.child(
                div()
                    .w_full()
                    .flex_none()
                    .px(px(12.0))
                    .py(px(6.0))
                    .bg(crate::ui::theme::color_alpha(t.accent_rose, 0x1F))
                    .border_b_1()
                    .border_color(crate::ui::theme::color_alpha(t.accent_rose, 0x55))
                    .text_size(px(metrics::FONT_XS))
                    .text_color(rgb(t.accent_rose))
                    .child(SharedString::from(format!("Git 操作提示：{err}"))),
            )
        })
        .child(body)
        .into_any_element()
}

fn render_git_toolbar(
    app: &ProjectsMgrApp,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let gs = &app.git_state;
    let st = &gs.status;

    let tabs = [
        (GitSubTab::Changes, format!("本地变更 ({})", st.total_changes())),
        (GitSubTab::History, "提交历史".to_string()),
        (GitSubTab::BranchesStash, "分支与 Stash".to_string()),
    ];

    let mut tab_row = div().flex().items_center().gap(px(4.0));
    for (idx, (tab, label)) in tabs.into_iter().enumerate() {
        let active = gs.sub_tab == tab;
        tab_row = tab_row.child(
            div()
                .id(("git-subtab", idx))
                .cursor_pointer()
                .px(px(10.0))
                .py(px(3.0))
                .rounded(px(metrics::RADIUS_SM))
                .bg(if active {
                    rgb(t.bg_card_active)
                } else {
                    rgb(t.bg_sidebar)
                })
                .hover(|s| s.bg(rgb(t.bg_card_hover)))
                .border_1()
                .border_color(if active {
                    rgb(t.border_strong)
                } else {
                    rgb(t.bg_sidebar)
                })
                .text_size(px(metrics::FONT_XS))
                .font_weight(if active {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
                .text_color(if active {
                    rgb(t.text_primary)
                } else {
                    rgb(t.text_secondary)
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.select_git_sub_tab(tab, cx);
                }))
                .child(SharedString::from(label)),
        );
    }

    div()
        .w_full()
        .h(px(34.0))
        .flex_none()
        .px(px(12.0))
        .bg(rgb(t.bg_sidebar))
        .border_b_1()
        .border_color(rgb(t.border_subtle))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .child(tab_row)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(badge_pill(
                    format!("分支 {}", st.display_branch()),
                    t.accent_amber,
                ))
                .when(st.ahead > 0 || st.behind > 0, |el| {
                    el.child(badge_pill(
                        format!("↑{} ↓{}", st.ahead, st.behind),
                        t.accent_primary,
                    ))
                })
                .child(
                    div()
                        .id("git-toolbar-merge-chain")
                        .cursor_pointer()
                        .px(px(8.0))
                        .py(px(3.0))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(rgb(t.bg_card_active))
                        .hover(|s| s.bg(rgb(t.bg_card_hover)))
                        .border_1()
                        .border_color(rgb(t.border_strong))
                        .text_size(px(metrics::FONT_XS))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(t.accent_violet))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.git_open_merge_chain_modal(None, cx);
                        }))
                        .child("Merge Chain"),
                )
                .child(
                    div()
                        .id("git-toolbar-fetch")
                        .cursor_pointer()
                        .px(px(8.0))
                        .py(px(3.0))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(rgb(t.bg_panel))
                        .hover(|s| s.bg(rgb(t.bg_card_hover)))
                        .border_1()
                        .border_color(rgb(t.border_subtle))
                        .text_size(px(metrics::FONT_XS))
                        .text_color(rgb(t.text_primary))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.git_fetch_current_repo(cx);
                        }))
                        .child(if gs.fetching_repo { "Fetch中..." } else { "Fetch" }),
                )
                .child(
                    div()
                        .id("git-toolbar-push")
                        .cursor_pointer()
                        .px(px(8.0))
                        .py(px(3.0))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(rgb(t.bg_panel))
                        .hover(|s| s.bg(rgb(t.bg_card_hover)))
                        .border_1()
                        .border_color(rgb(t.border_subtle))
                        .text_size(px(metrics::FONT_XS))
                        .text_color(rgb(t.accent_primary))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.git_push_current_repo(cx);
                        }))
                        .child(if gs.pushing_repo { "Push中..." } else { "Push" }),
                )
                .child(
                    div()
                        .id("git-toolbar-refresh")
                        .cursor_pointer()
                        .px(px(8.0))
                        .py(px(3.0))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(rgb(t.bg_panel))
                        .hover(|s| s.bg(rgb(t.bg_card_hover)))
                        .border_1()
                        .border_color(rgb(t.border_subtle))
                        .text_size(px(metrics::FONT_XS))
                        .text_color(rgb(t.text_secondary))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.refresh_git_workspace(cx);
                        }))
                        .child(if gs.loading_status { "刷新中..." } else { "刷新" }),
                ),
        )
        .into_any_element()
}

fn render_non_git_empty_state(
    project: &ProjectEntry,
    t: ThemePalette,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    div()
        .flex_1()
        .size_full()
        .p(px(24.0))
        .bg(rgb(t.bg_canvas))
        .child(
            div()
                .max_w(px(560.0))
                .p(px(20.0))
                .rounded(px(metrics::RADIUS_LG))
                .bg(rgb(t.bg_panel))
                .border_1()
                .border_color(rgb(t.border_subtle))
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
                        .text_size(px(metrics::FONT_MD))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(t.text_primary))
                        .child(SharedString::from(format!(
                            "「{}」不是 Git 仓库",
                            project.name
                        ))),
                )
                .child(
                    div()
                        .text_size(px(metrics::FONT_SM))
                        .text_color(rgb(t.text_secondary))
                        .child("该目录下未发现 .git 仓库元数据，因此 Git 工作台处于只读降级状态。你可以继续在「文件与预览」或「开发步骤」专题中正常浏览与编辑。"),
                )
                .child(
                    div()
                        .pt(px(4.0))
                        .child(
                            div()
                                .id("non-git-goto-files")
                                .cursor_pointer()
                                .px(px(12.0))
                                .py(px(5.0))
                                .rounded(px(metrics::RADIUS_SM))
                                .bg(rgb(t.accent_primary))
                                .text_size(px(metrics::FONT_SM))
                                .text_color(rgb(t.text_on_accent))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.select_topic(ActiveTopic::Files, cx);
                                }))
                                .child("前往文件与预览专题"),
                        ),
                ),
        )
        .into_any_element()
}
