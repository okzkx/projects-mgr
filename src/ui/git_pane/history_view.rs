//! Git「提交历史」子视图：顶部多维筛选栏 + 左侧虚拟滚动 8 色分支图 + 右侧完整提交详情与单文件 Diff。

use gpui::{AnyElement, Context, FontWeight, SharedString, div, prelude::*, px, rgb};

use crate::git::CommitStepBadge;
use crate::navigation::NavigationTarget;
use crate::ui::app_view::ProjectsMgrApp;
use crate::ui::components::virtual_list;
use crate::ui::git_pane::diff_view::render_diff_viewer;
use crate::ui::git_pane::graph_row::render_commit_graph_row;
use crate::ui::theme::{ThemePalette, badge_pill, color_alpha, metrics};

pub fn render_history_view(
    app: &ProjectsMgrApp,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let gs = &app.git_state;

    // 1. 顶部多维筛选栏（分支范围、仅任务提交、关键词、单文件路径、筛选与清除）
    let is_all_branches = gs.history_filter.branch.is_none();
    let is_current_only = gs.history_filter.branch.as_deref() == Some("__CURRENT__");
    let has_steps_dir = app.steps_state.data.has_steps_dir;
    let only_step_commits = gs.history_only_step_commits;
    let has_active_filter = !is_all_branches
        || only_step_commits
        || !gs.history_filter.keyword.trim().is_empty()
        || !gs.history_filter.file_path.trim().is_empty();

    let filter_bar = div()
        .w_full()
        .flex_none()
        .px(px(10.0))
        .py(px(6.0))
        .bg(rgb(t.bg_panel))
        .border_b_1()
        .border_color(rgb(t.border_subtle))
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(4.0))
                .child(scope_pill(
                    "hist-scope-all",
                    "全部分支",
                    is_all_branches,
                    t,
                    cx.listener(|this, _, _, cx| {
                        this.git_set_history_branch_scope(None, cx);
                    }),
                ))
                .child(scope_pill(
                    "hist-scope-current",
                    "当前分支",
                    is_current_only,
                    t,
                    cx.listener(|this, _, _, cx| {
                        this.git_set_history_branch_scope(Some("__CURRENT__".to_string()), cx);
                    }),
                ))
                .when(has_steps_dir, |el| {
                    el.child(scope_pill(
                        "hist-only-steps",
                        "仅任务提交",
                        only_step_commits,
                        t,
                        cx.listener(|this, _, _, cx| {
                            this.git_toggle_only_step_commits(cx);
                        }),
                    ))
                }),
        )
        .child(
            div()
                .w(px(220.0))
                .flex_none()
                .child(app.git_history_keyword_input.clone()),
        )
        .child(
            div()
                .w(px(210.0))
                .flex_none()
                .child(app.git_history_file_input.clone()),
        )
        .child(
            div()
                .id("hist-apply-filter")
                .cursor_pointer()
                .flex_none()
                .px(px(9.0))
                .py(px(4.0))
                .rounded(px(metrics::RADIUS_SM))
                .bg(rgb(t.accent_primary))
                .text_size(px(metrics::FONT_XS))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(t.text_on_accent))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.git_apply_history_filter(cx);
                }))
                .child("筛选"),
        )
        .when(has_active_filter, |el| {
            el.child(
                div()
                    .id("hist-clear-filter")
                    .cursor_pointer()
                    .flex_none()
                    .px(px(8.0))
                    .py(px(4.0))
                    .rounded(px(metrics::RADIUS_SM))
                    .bg(rgb(t.bg_card))
                    .hover(|s| s.bg(rgb(t.bg_card_hover)))
                    .border_1()
                    .border_color(rgb(t.border_subtle))
                    .text_size(px(metrics::FONT_XS))
                    .text_color(rgb(t.text_secondary))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.git_clear_history_filter(cx);
                    }))
                    .child("清除"),
            )
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .justify_end()
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(rgb(t.text_muted))
                        .child(SharedString::from(if gs.history_loading {
                            "正在读取提交历史...".to_string()
                        } else {
                            format!("已加载 {} 条提交", gs.history_rows.len())
                        })),
                ),
        );

    // 2. 左侧 8 色虚拟滚动分支图列表
    let visible_indices: Vec<usize> = if only_step_commits && has_steps_dir {
        gs.history_rows
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                app.steps_state
                    .git_tracker
                    .commit_badges
                    .contains_key(&r.commit.hash)
            })
            .map(|(i, _)| i)
            .collect()
    } else {
        (0..gs.history_rows.len()).collect()
    };
    let row_count = visible_indices.len();
    let graph_list_body: AnyElement = if row_count == 0 {
        div()
            .flex_1()
            .min_h_0()
            .p(px(20.0))
            .bg(rgb(t.bg_panel))
            .child(
                div()
                    .p(px(14.0))
                    .rounded(px(metrics::RADIUS_MD))
                    .bg(rgb(t.bg_card))
                    .border_1()
                    .border_color(rgb(t.border_subtle))
                    .text_size(px(metrics::FONT_SM))
                    .text_color(rgb(t.text_muted))
                    .child(if gs.history_loading {
                        "正在加载提交历史与多分支拓扑..."
                    } else if has_active_filter {
                        "没有符合当前筛选条件的提交记录，可点「清除」或取消「仅任务提交」查看全部历史。"
                    } else {
                        "当前仓库尚无提交记录（空仓库）。"
                    }),
            )
            .into_any_element()
    } else {
        let vis_for_list = visible_indices.clone();
        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .bg(rgb(t.bg_panel))
            .child(virtual_list(
                "git-history-graph-vlist",
                row_count,
                cx,
                move |this, range, _window, cx| {
                    let t = this.theme;
                    let selected_hash = this.git_state.selected_commit_hash.clone();
                    let max_lanes = this.git_state.history_max_lanes;
                    let proj_path = this.git_state.project_root.clone().unwrap_or_default();
                    let mut items = Vec::with_capacity(range.len());
                    for vis_pos in range {
                        let Some(&idx) = vis_for_list.get(vis_pos) else {
                            continue;
                        };
                        let Some(row) = this.git_state.history_rows.get(idx).cloned() else {
                            continue;
                        };
                        let is_selected =
                            selected_hash.as_deref() == Some(row.commit.hash.as_str());
                        let badges = this
                            .steps_state
                            .git_tracker
                            .commit_badges
                            .get(&row.commit.hash)
                            .cloned()
                            .unwrap_or_default();
                        items.push(render_commit_graph_row(
                            idx,
                            &row,
                            max_lanes,
                            is_selected,
                            &badges,
                            &proj_path,
                            t,
                            cx,
                        ));
                    }
                    items
                },
            ))
            .into_any_element()
    };

    let left_pane = div()
        .flex_1()
        .min_w(px(420.0))
        .h_full()
        .min_h_0()
        .flex()
        .flex_col()
        .border_r_1()
        .border_color(rgb(t.border_subtle))
        .child(graph_list_body)
        .when(gs.history_has_more, |el| {
            el.child(
                div()
                    .w_full()
                    .flex_none()
                    .p(px(6.0))
                    .bg(rgb(t.bg_sidebar))
                    .border_t_1()
                    .border_color(rgb(t.border_subtle))
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .id("git-history-load-more")
                            .cursor_pointer()
                            .px(px(14.0))
                            .py(px(4.0))
                            .rounded(px(metrics::RADIUS_SM))
                            .bg(rgb(t.bg_panel))
                            .hover(|s| s.bg(rgb(t.bg_card_hover)))
                            .border_1()
                            .border_color(rgb(t.border_subtle))
                            .text_size(px(metrics::FONT_XS))
                            .text_color(rgb(t.text_primary))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.load_git_history(true, cx);
                            }))
                            .child(if gs.history_loading {
                                "加载中..."
                            } else {
                                "加载更多历史提交"
                            }),
                    ),
            )
        });

    // 3. 右侧提交完整详情 + 变更文件列表 + 复用 Diff 视图
    let right_pane = render_commit_detail_pane(app, cx);

    div()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .size_full()
        .flex()
        .flex_col()
        .child(filter_bar)
        .child(
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .flex()
                .child(left_pane)
                .child(right_pane),
        )
        .into_any_element()
}

fn render_commit_detail_pane(
    app: &ProjectsMgrApp,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let gs = &app.git_state;

    let Some(detail) = gs.selected_commit_detail.as_ref() else {
        return div()
            .w(px(500.0))
            .flex_none()
            .h_full()
            .p(px(20.0))
            .bg(rgb(t.bg_canvas))
            .child(
                div()
                    .p(px(16.0))
                    .rounded(px(metrics::RADIUS_LG))
                    .bg(rgb(t.bg_panel))
                    .border_1()
                    .border_color(rgb(t.border_subtle))
                    .text_size(px(metrics::FONT_SM))
                    .text_color(rgb(t.text_muted))
                    .child(if gs.loading_commit_detail {
                        "正在读取提交详情..."
                    } else {
                        "点击左侧任意提交行查看完整哈希、多行中文说明与单文件 Diff。"
                    }),
            )
            .into_any_element();
    };

    let hash_for_copy = detail.hash.clone();
    let hash_for_cutoff = detail.hash.clone();
    let commit_hash = detail.hash.clone();
    let parents_label = if detail.parents.is_empty() {
        "根提交（无父提交）".to_string()
    } else {
        detail
            .parents
            .iter()
            .map(|p| p.chars().take(7).collect::<String>())
            .collect::<Vec<_>>()
            .join(" + ")
    };

    let detail_badges = app
        .steps_state
        .git_tracker
        .commit_badges
        .get(&detail.hash)
        .cloned()
        .unwrap_or_default();
    let proj_path = gs.project_root.clone().unwrap_or_default();

    let meta_card = div()
        .w_full()
        .flex_none()
        .p(px(12.0))
        .bg(rgb(t.bg_panel))
        .border_b_1()
        .border_color(rgb(t.border_subtle))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .when(!detail_badges.is_empty(), |el| {
            let mut row = div()
                .w_full()
                .px(px(8.0))
                .py(px(5.0))
                .rounded(px(metrics::RADIUS_SM))
                .bg(color_alpha(t.accent_amber, 0x16))
                .border_1()
                .border_color(color_alpha(t.accent_amber, 0x55))
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(6.0))
                .child(
                    div()
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(t.accent_amber))
                        .child("关联开发步骤："),
                );
            for (i, sb) in detail_badges.iter().enumerate() {
                let nav_proj = proj_path.clone();
                let step_id = sb.step_id();
                let seg_id = sb.segment_id();
                let task_id = sb.task_id();
                let btn_label = match sb {
                    CommitStepBadge::StepMerge { step_id } => format!("跳回步骤 {step_id} →"),
                    CommitStepBadge::SegmentMerge { segment_id, .. } => {
                        format!("跳回分段 {segment_id} →")
                    }
                    CommitStepBadge::Task { task_id, .. } => format!("定位小步 {task_id} →"),
                };
                row = row.child(
                    div()
                        .id(("commit-detail-step-jump", i))
                        .cursor_pointer()
                        .px(px(7.0))
                        .py(px(2.0))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(rgb(t.bg_panel))
                        .hover(|s| s.bg(rgb(t.bg_card_hover)))
                        .border_1()
                        .border_color(rgb(t.accent_amber))
                        .font_family(t.font_mono)
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(t.text_primary))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.navigate_to(
                                NavigationTarget::StepSegment {
                                    project_path: nav_proj.clone(),
                                    step_id,
                                    segment_id: seg_id.clone(),
                                    highlight_task: task_id.clone(),
                                },
                                cx,
                            );
                        }))
                        .child(SharedString::from(btn_label)),
                );
            }
            el.child(row)
        })
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(6.0))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(metrics::FONT_MD))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(t.text_primary))
                        .child(SharedString::from(detail.subject.clone())),
                )
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .child(
                            div()
                                .id("commit-attach-to-ai")
                                .cursor_pointer()
                                .px(px(6.0))
                                .py(px(2.0))
                                .rounded(px(metrics::RADIUS_SM))
                                .bg(rgb(t.bg_card))
                                .hover(|s| s.bg(rgb(t.bg_card_hover)))
                                .border_1()
                                .border_color(rgb(t.accent_violet))
                                .text_size(px(10.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(t.accent_violet))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.chat_attach_selected_commit(cx);
                                }))
                                .child("+ AI"),
                        )
                        .child(
                            div()
                                .id("commit-cutoff-merge-chain")
                                .cursor_pointer()
                                .px(px(7.0))
                                .py(px(2.0))
                                .rounded(px(metrics::RADIUS_SM))
                                .bg(rgb(t.bg_card_active))
                                .hover(|s| s.bg(rgb(t.bg_card_hover)))
                                .border_1()
                                .border_color(rgb(t.border_strong))
                                .text_size(px(10.5))
                                .text_color(rgb(t.accent_violet))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.git_open_merge_chain_modal(
                                        Some(hash_for_cutoff.clone()),
                                        cx,
                                    );
                                }))
                                .child("截止此提交合并"),
                        )
                        .child(
                            div()
                                .id("commit-copy-hash")
                                .cursor_pointer()
                                .px(px(7.0))
                                .py(px(2.0))
                                .rounded(px(metrics::RADIUS_SM))
                                .bg(rgb(t.bg_card))
                                .hover(|s| s.bg(rgb(t.bg_card_hover)))
                                .border_1()
                                .border_color(rgb(t.border_subtle))
                                .text_size(px(10.5))
                                .font_family(t.font_mono)
                                .text_color(rgb(t.accent_primary))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.git_copy_commit_hash(hash_for_copy.clone(), cx);
                                }))
                                .child(SharedString::from(format!("复制 {}", detail.short_hash))),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(8.0))
                .text_size(px(11.0))
                .text_color(rgb(t.text_secondary))
                .child(SharedString::from(format!(
                    "{} <{}>",
                    detail.author_name, detail.author_email
                )))
                .child(SharedString::from(detail.author_date.clone()))
                .child(badge_pill(format!("父：{parents_label}"), t.accent_violet)),
        )
        .when(!detail.body.trim().is_empty(), |el| {
            el.child(
                div()
                    .w_full()
                    .max_h(px(108.0))
                    .id("commit-body-scroll")
                    .overflow_y_scroll()
                    .p(px(8.0))
                    .rounded(px(metrics::RADIUS_SM))
                    .bg(rgb(t.bg_card))
                    .border_1()
                    .border_color(rgb(t.border_subtle))
                    .text_size(px(metrics::FONT_XS))
                    .text_color(rgb(t.text_secondary))
                    .child(SharedString::from(detail.body.clone())),
            )
        });

    let mut files_list = div()
        .id("commit-files-scroll")
        .w_full()
        .max_h(px(155.0))
        .flex_none()
        .overflow_y_scroll()
        .bg(rgb(t.bg_sidebar))
        .border_b_1()
        .border_color(rgb(t.border_subtle))
        .p(px(6.0))
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(
            div()
                .px(px(6.0))
                .py(px(2.0))
                .text_size(px(10.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(t.text_secondary))
                .child(SharedString::from(format!(
                    "变更文件（{} 个）",
                    detail.files.len()
                ))),
        );

    for (idx, file) in detail.files.iter().enumerate() {
        let is_active = gs.selected_commit_file.as_deref() == Some(file.path.as_str());
        let h_click = commit_hash.clone();
        let p_click = file.path.clone();
        let status_color = match file.status {
            'A' => t.accent_emerald,
            'D' => t.accent_rose,
            'R' | 'C' => t.accent_violet,
            _ => t.accent_amber,
        };
        files_list = files_list.child(
            div()
                .id(("commit-file-row", idx))
                .cursor_pointer()
                .w_full()
                .px(px(8.0))
                .py(px(3.0))
                .rounded(px(metrics::RADIUS_SM))
                .bg(if is_active {
                    rgb(t.bg_card_active)
                } else {
                    rgb(t.bg_sidebar)
                })
                .hover(|s| s.bg(rgb(t.bg_card_hover)))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(6.0))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.git_select_commit_file(h_click.clone(), p_click.clone(), cx);
                }))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .w(px(14.0))
                                .flex_none()
                                .text_size(px(10.0))
                                .font_family(t.font_mono)
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(status_color))
                                .child(SharedString::from(file.status.to_string())),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(11.5))
                                .font_family(t.font_mono)
                                .text_color(rgb(t.text_primary))
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .child(SharedString::from(file.path.clone())),
                        ),
                )
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .text_size(px(10.0))
                        .font_family(t.font_mono)
                        .child(
                            div()
                                .text_color(rgb(t.accent_emerald))
                                .child(SharedString::from(format!("+{}", file.additions))),
                        )
                        .child(
                            div()
                                .text_color(rgb(t.accent_rose))
                                .child(SharedString::from(format!("-{}", file.deletions))),
                        ),
                ),
        );
    }

    let diff_area = render_diff_viewer(
        gs.commit_file_diff.as_ref(),
        gs.loading_commit_diff,
        gs.diff_mode,
        gs.diff_ignore_whitespace,
        t,
        "git-commit-diff",
        cx,
        |this, mode, cx| this.git_set_diff_mode(mode, cx),
        |this, cx| this.git_toggle_diff_ignore_whitespace(cx),
        |this, path, line, cx| this.git_open_diff_source_file(path, line, cx),
    );

    div()
        .w(px(520.0))
        .flex_none()
        .h_full()
        .min_h_0()
        .flex()
        .flex_col()
        .bg(rgb(t.bg_canvas))
        .child(meta_card)
        .child(files_list)
        .child(diff_area)
        .into_any_element()
}

fn scope_pill(
    id: &'static str,
    label: &'static str,
    active: bool,
    t: ThemePalette,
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
        .text_size(px(metrics::FONT_XS))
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
