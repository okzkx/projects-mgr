//! Git「本地变更」子视图：左侧四态分组树（冲突/已暂存/未暂存/未跟踪）+ 底部中文提交区 + 右侧 Diff 预览位。

use gpui::{AnyElement, Context, FontWeight, SharedString, div, prelude::*, px, rgb};

use crate::git::{GitChangeEntry, GitChangeGroup};
use crate::navigation::NavigationTarget;
use crate::ui::app_view::ProjectsMgrApp;
use crate::ui::files_pane::parent_rel_of;
use crate::ui::git_pane::diff_view::render_diff_viewer;
use crate::ui::steps_pane::render_ai_task_log_drawer;
use crate::ui::theme::{ThemePalette, badge_pill, color_alpha, metrics};

pub fn render_changes_view(
    app: &ProjectsMgrApp,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let gs = &app.git_state;
    let st = &gs.status;

    let mut groups_scroll = div()
        .id("git-changes-groups-scroll")
        .flex_1()
        .min_h_0()
        .w_full()
        .overflow_y_scroll()
        .p(px(8.0))
        .flex()
        .flex_col()
        .gap(px(8.0));

    if st.total_changes() == 0 {
        groups_scroll = groups_scroll.child(
            div()
                .p(px(14.0))
                .rounded(px(metrics::RADIUS_MD))
                .bg(rgb(t.bg_card))
                .border_1()
                .border_color(rgb(t.border_subtle))
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .text_size(px(metrics::FONT_BASE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(t.accent_emerald))
                        .child("工作区干净"),
                )
                .child(
                    div()
                        .text_size(px(metrics::FONT_XS))
                        .text_color(rgb(t.text_muted))
                        .child("当前分支没有任何未提交修改；外部编辑文件或运行 Git 命令后将自动刷新。"),
                ),
        );
    } else {
        if !st.conflicted.is_empty() {
            groups_scroll = groups_scroll.child(render_change_group(
                app,
                GitChangeGroup::Conflicted,
                &st.conflicted,
                t.accent_rose,
                cx,
            ));
        }
        if !st.staged.is_empty() {
            groups_scroll = groups_scroll.child(render_change_group(
                app,
                GitChangeGroup::Staged,
                &st.staged,
                t.accent_emerald,
                cx,
            ));
        }
        if !st.unstaged.is_empty() {
            groups_scroll = groups_scroll.child(render_change_group(
                app,
                GitChangeGroup::Unstaged,
                &st.unstaged,
                t.accent_amber,
                cx,
            ));
        }
        if !st.untracked.is_empty() {
            groups_scroll = groups_scroll.child(render_change_group(
                app,
                GitChangeGroup::Untracked,
                &st.untracked,
                t.accent_primary,
                cx,
            ));
        }
    }

    // 底部中文提交区（当前施工分段上下文 + 标题 + 详细正文 + Amend 勾选 + 全部暂存/提交按钮）
    let can_commit = !gs.busy_op
        && !gs.commit_subject.trim().is_empty()
        && (gs.amend_mode || !st.staged.is_empty());

    let active_seg_ctx = if app.steps_state.data.has_steps_dir {
        app.steps_state
            .git_tracker
            .current_segment_id
            .as_deref()
            .and_then(|seg_id| {
                app.steps_state
                    .data
                    .steps
                    .iter()
                    .flat_map(|s| s.segments.iter().map(move |seg| (s.id, seg)))
                    .find(|(_, seg)| seg.id == seg_id)
            })
            .map(|(step_id, seg)| {
                let pending_tasks: Vec<String> = seg
                    .tasks
                    .iter()
                    .filter(|task| !app.steps_state.git_tracker.task_commits.contains_key(&task.id))
                    .map(|task| task.id.clone())
                    .collect();
                (step_id, seg.id.clone(), seg.title.clone(), pending_tasks)
            })
    } else {
        None
    };
    let proj_path_for_ctx = gs.project_root.clone().unwrap_or_default();

    let commit_box = div()
        .w_full()
        .flex_none()
        .p(px(10.0))
        .bg(rgb(t.bg_sidebar))
        .border_t_1()
        .border_color(rgb(t.border_subtle))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .when_some(active_seg_ctx, |el, (step_id, seg_id, seg_title, pending_tasks)| {
            let nav_proj = proj_path_for_ctx.clone();
            let nav_seg = seg_id.clone();
            let mut banner = div()
                .w_full()
                .p(px(7.0))
                .rounded(px(metrics::RADIUS_SM))
                .bg(color_alpha(t.accent_amber, 0x16))
                .border_1()
                .border_color(color_alpha(t.accent_amber, 0x55))
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(6.0))
                        .child(
                            div()
                                .text_size(px(11.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(t.text_primary))
                                .child(SharedString::from(format!(
                                    "当前施工分段 {seg_id}：{seg_title}"
                                ))),
                        )
                        .child(
                            div()
                                .id("changes-jump-active-segment")
                                .cursor_pointer()
                                .text_size(px(10.5))
                                .text_color(rgb(t.accent_amber))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.navigate_to(
                                        NavigationTarget::StepSegment {
                                            project_path: nav_proj.clone(),
                                            step_id,
                                            segment_id: Some(nav_seg.clone()),
                                            highlight_task: None,
                                        },
                                        cx,
                                    );
                                }))
                                .child("回步骤 →"),
                        ),
                );
            if !pending_tasks.is_empty() {
                let mut pills = div().flex().flex_wrap().items_center().gap(px(4.0));
                for (t_idx, tid) in pending_tasks.into_iter().take(4).enumerate() {
                    let prefix = format!("feat({tid}): ");
                    pills = pills.child(
                        div()
                            .id(("changes-prefill-task", t_idx))
                            .cursor_pointer()
                            .px(px(6.0))
                            .py(px(1.5))
                            .rounded(px(metrics::RADIUS_SM))
                            .bg(rgb(t.bg_panel))
                            .hover(|s| s.bg(rgb(t.bg_card_hover)))
                            .border_1()
                            .border_color(rgb(t.border_subtle))
                            .font_family(t.font_mono)
                            .text_size(px(10.5))
                            .text_color(rgb(t.accent_primary))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.git_prefill_commit_subject(prefix.clone(), cx);
                            }))
                            .child(SharedString::from(format!("填 feat({tid}): "))),
                    );
                }
                banner = banner.child(pills);
            }
            el.child(banner)
        })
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
                        .child(SharedString::from(format!(
                            "提交到 {}（已暂存 {}）",
                            st.display_branch(),
                            st.staged.len()
                        ))),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .child(
                            div()
                                .id("git-ai-gen-commit-msg")
                                .cursor_pointer()
                                .px(px(7.0))
                                .py(px(2.0))
                                .rounded(px(metrics::RADIUS_SM))
                                .bg(rgb(t.bg_card))
                                .hover(|s| s.bg(rgb(t.bg_card_hover)))
                                .border_1()
                                .border_color(rgb(t.accent_primary))
                                .text_size(px(10.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(t.accent_primary))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.git_ai_generate_commit_message(cx);
                                }))
                                .child(if app.git_ai_generating_msg {
                                    "生成中..."
                                } else {
                                    "AI 生成提交语"
                                }),
                        )
                        .child(
                            div()
                                .id("git-toggle-amend")
                                .cursor_pointer()
                                .px(px(6.0))
                                .py(px(2.0))
                                .rounded(px(metrics::RADIUS_SM))
                                .bg(if gs.amend_mode {
                                    rgb(t.bg_card_active)
                                } else {
                                    rgb(t.bg_card)
                                })
                                .border_1()
                                .border_color(if gs.amend_mode {
                                    rgb(t.accent_primary)
                                } else {
                                    rgb(t.border_subtle)
                                })
                                .text_size(px(10.0))
                                .text_color(if gs.amend_mode {
                                    rgb(t.accent_primary)
                                } else {
                                    rgb(t.text_secondary)
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.git_toggle_amend(cx);
                                }))
                                .child(if gs.amend_mode {
                                    "☑ Amend 修正上次"
                                } else {
                                    "☐ Amend"
                                }),
                        ),
                ),
        )
        .child(app.git_commit_subject_input.clone())
        .child(app.git_commit_body_input.clone())
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(6.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .child(action_btn(
                            "git-stage-all-btn",
                            "全部暂存",
                            t,
                            cx.listener(|this, _, _, cx| this.git_stage_all(cx)),
                        ))
                        .when(!st.staged.is_empty(), |el| {
                            el.child(action_btn(
                                "git-unstage-all-btn",
                                "全部撤暂存",
                                t,
                                cx.listener(|this, _, _, cx| this.git_unstage_all(cx)),
                            ))
                        }),
                )
                .child(
                    div()
                        .id("git-commit-submit-btn")
                        .cursor_pointer()
                        .px(px(12.0))
                        .py(px(4.0))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(if can_commit {
                            rgb(t.accent_primary)
                        } else {
                            rgb(t.bg_track)
                        })
                        .text_size(px(metrics::FONT_SM))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if can_commit {
                            rgb(t.text_on_accent)
                        } else {
                            rgb(t.text_muted)
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.git_submit_commit(cx);
                        }))
                        .child(if gs.amend_mode { "修正提交" } else { "提交" }),
                ),
        );

    let git_ai_bar = div()
        .w_full()
        .flex_none()
        .px(px(8.0))
        .py(px(6.0))
        .bg(rgb(t.bg_sidebar))
        .border_b_1()
        .border_color(rgb(t.border_subtle))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(5.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(4.0))
                .child(
                    div()
                        .id("git-ai-auto-commit-btn")
                        .cursor_pointer()
                        .px(px(8.0))
                        .py(px(3.0))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(rgb(t.accent_primary))
                        .hover(|s| s.bg(color_alpha(t.accent_primary, 0xE6)))
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(t.text_on_accent))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.git_trigger_ai_auto_commit(cx);
                        }))
                        .child("AI 自动分步提交"),
                )
                .child(
                    div()
                        .id("git-ai-auto-commit-push-toggle")
                        .cursor_pointer()
                        .px(px(6.0))
                        .py(px(3.0))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(if app.git_auto_commit_push {
                            rgb(t.bg_card_active)
                        } else {
                            rgb(t.bg_panel)
                        })
                        .border_1()
                        .border_color(if app.git_auto_commit_push {
                            rgb(t.accent_amber)
                        } else {
                            rgb(t.border_subtle)
                        })
                        .text_size(px(10.5))
                        .text_color(if app.git_auto_commit_push {
                            rgb(t.accent_amber)
                        } else {
                            rgb(t.text_secondary)
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.git_toggle_auto_commit_push(cx);
                        }))
                        .child(if app.git_auto_commit_push {
                            "提交并推送"
                        } else {
                            "仅本地提交"
                        }),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(4.0))
                .child(
                    div()
                        .id("git-ai-attach-diff-btn")
                        .cursor_pointer()
                        .px(px(6.0))
                        .py(px(3.0))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(rgb(t.bg_panel))
                        .hover(|s| s.bg(rgb(t.bg_card_hover)))
                        .border_1()
                        .border_color(rgb(t.accent_violet))
                        .text_size(px(10.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(t.accent_violet))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.chat_attach_current_git_diff(cx);
                        }))
                        .child("+ AI"),
                )
                .child(
                    div()
                        .id("git-ai-explain-diff-btn")
                        .cursor_pointer()
                        .px(px(7.0))
                        .py(px(3.0))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(rgb(t.bg_panel))
                        .hover(|s| s.bg(rgb(t.bg_card_hover)))
                        .border_1()
                        .border_color(rgb(t.border_subtle))
                        .text_size(px(10.5))
                        .text_color(rgb(t.text_primary))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.git_ai_explain_current_diff(cx);
                        }))
                        .child(if !st.conflicted.is_empty() {
                            "AI 排查冲突"
                        } else {
                            "AI 解读变更"
                        }),
                ),
        );

    let left_col = div()
        .w(px(340.0))
        .flex_none()
        .h_full()
        .min_h_0()
        .flex()
        .flex_col()
        .bg(rgb(t.bg_panel))
        .border_r_1()
        .border_color(rgb(t.border_subtle))
        .child(git_ai_bar)
        .child(groups_scroll)
        .child(commit_box);

    // 右侧可复用 Unified / Split 词级 Diff 阅读器 + 可选 AI 变更解读横幅
    let diff_viewer = render_diff_viewer(
        gs.working_diff.as_ref(),
        gs.loading_diff,
        gs.diff_mode,
        gs.diff_ignore_whitespace,
        t,
        "git-working-diff",
        cx,
        |this, mode, cx| this.git_set_diff_mode(mode, cx),
        |this, cx| this.git_toggle_diff_ignore_whitespace(cx),
        |this, path, line, cx| this.git_open_diff_source_file(path, line, cx),
    );

    let explain_banner = app.git_ai_explain_text.as_ref().map(|text| {
        div()
            .w_full()
            .flex_none()
            .px(px(12.0))
            .py(px(8.0))
            .bg(color_alpha(t.accent_amber, 0x16))
            .border_b_1()
            .border_color(color_alpha(t.accent_amber, 0x55))
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(badge_pill(
                        if app.git_ai_explain_running {
                            "AI 正在解读变更..."
                        } else {
                            "AI 变更解读"
                        },
                        t.accent_amber,
                    ))
                    .child(
                        div()
                            .id("git-ai-explain-dismiss")
                            .cursor_pointer()
                            .text_size(px(11.0))
                            .text_color(rgb(t.text_muted))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.git_dismiss_ai_explain(cx);
                            }))
                            .child("关闭 ×"),
                    ),
            )
            .child(
                div()
                    .text_size(px(metrics::FONT_XS))
                    .text_color(rgb(t.text_primary))
                    .child(SharedString::from(text.clone())),
            )
    });

    let right_col = div()
        .flex_1()
        .min_w_0()
        .h_full()
        .min_h_0()
        .flex()
        .flex_col()
        .when_some(explain_banner, |el, b| el.child(b))
        .child(diff_viewer);

    div()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .size_full()
        .flex()
        .flex_col()
        .child(
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .flex()
                .child(left_col)
                .child(right_col),
        )
        .when(app.ai_log_drawer_open, |el| {
            el.child(render_ai_task_log_drawer(app, cx))
        })
        .into_any_element()
}

fn render_change_group(
    app: &ProjectsMgrApp,
    group: GitChangeGroup,
    entries: &[GitChangeEntry],
    accent: u32,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let collapsed = app.git_state.collapsed_groups.contains(&group);
    let group_id_num = match group {
        GitChangeGroup::Conflicted => 0usize,
        GitChangeGroup::Staged => 1,
        GitChangeGroup::Unstaged => 2,
        GitChangeGroup::Untracked => 3,
    };

    let group_batch_btn: Option<AnyElement> = match group {
        GitChangeGroup::Staged => Some(action_btn(
            "grp-unstage-all",
            "全撤",
            t,
            cx.listener(|this, _, _, cx| this.git_unstage_all(cx)),
        )),
        GitChangeGroup::Unstaged | GitChangeGroup::Untracked => {
            let paths: Vec<String> = entries.iter().map(|e| e.path.clone()).collect();
            Some(action_btn(
                if group == GitChangeGroup::Unstaged {
                    "grp-stage-unstaged"
                } else {
                    "grp-stage-untracked"
                },
                "全暂存",
                t,
                cx.listener(move |this, _, _, cx| this.git_stage_paths(paths.clone(), cx)),
            ))
        }
        GitChangeGroup::Conflicted => None,
    };

    let mut container = div()
        .w_full()
        .rounded(px(metrics::RADIUS_MD))
        .bg(rgb(t.bg_card))
        .border_1()
        .border_color(rgb(t.border_subtle))
        .flex()
        .flex_col()
        .child(
            div()
                .id(("git-group-hdr", group_id_num))
                .cursor_pointer()
                .w_full()
                .px(px(8.0))
                .py(px(5.0))
                .bg(rgb(t.bg_sidebar))
                .hover(|s| s.bg(rgb(t.bg_card_hover)))
                .flex()
                .items_center()
                .justify_between()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.git_toggle_group(group, cx);
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .child(
                            div()
                                .text_size(px(10.0))
                                .text_color(rgb(t.text_muted))
                                .child(if collapsed { "▸" } else { "▾" }),
                        )
                        .child(
                            div()
                                .text_size(px(metrics::FONT_XS))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(t.text_primary))
                                .child(group.label()),
                        )
                        .child(badge_pill(entries.len().to_string(), accent)),
                )
                .when_some(group_batch_btn, |el, btn| el.child(btn)),
        );

    if !collapsed {
        let mut rows = div().w_full().flex().flex_col().py(px(2.0));
        for (idx, entry) in entries.iter().enumerate() {
            let is_selected = app
                .git_state
                .selected_change
                .as_ref()
                .is_some_and(|s| s.group == group && s.path == entry.path);
            let file_name = entry
                .path
                .rsplit('/')
                .next()
                .unwrap_or(&entry.path)
                .to_string();
            let dir_hint = parent_rel_of(&entry.path);
            let path_for_select = entry.path.clone();
            let path_for_op = entry.path.clone();
            let path_for_discard = entry.path.clone();

            rows = rows.child(
                div()
                    .id(("git-chg-row", group_id_num * 10_000 + idx))
                    .cursor_pointer()
                    .w_full()
                    .px(px(8.0))
                    .py(px(4.0))
                    .bg(if is_selected {
                        rgb(t.bg_card_active)
                    } else {
                        rgb(t.bg_card)
                    })
                    .hover(|s| s.bg(rgb(t.bg_card_hover)))
                    .border_l_2()
                    .border_color(if is_selected {
                        rgb(accent)
                    } else {
                        rgb(t.bg_card)
                    })
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(6.0))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.git_select_change(path_for_select.clone(), group, cx);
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
                                    .w(px(16.0))
                                    .flex_none()
                                    .text_size(px(10.0))
                                    .font_family(t.font_mono)
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(accent))
                                    .child(entry.kind_label),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_size(px(metrics::FONT_SM))
                                            .text_color(rgb(t.text_primary))
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .child(SharedString::from(file_name)),
                                    )
                                    .when(!dir_hint.is_empty(), |el| {
                                        el.child(
                                            div()
                                                .text_size(px(10.0))
                                                .font_family(t.font_mono)
                                                .text_color(rgb(t.text_muted))
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .child(SharedString::from(dir_hint)),
                                        )
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .when(
                                entry.additions.unwrap_or(0) > 0
                                    || entry.deletions.unwrap_or(0) > 0,
                                |el| {
                                    el.child(
                                        div()
                                            .text_size(px(10.0))
                                            .font_family(t.font_mono)
                                            .text_color(rgb(t.accent_emerald))
                                            .child(SharedString::from(format!(
                                                "+{}",
                                                entry.additions.unwrap_or(0)
                                            ))),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(10.0))
                                            .font_family(t.font_mono)
                                            .text_color(rgb(t.accent_rose))
                                            .child(SharedString::from(format!(
                                                "-{}",
                                                entry.deletions.unwrap_or(0)
                                            ))),
                                    )
                                },
                            )
                            .when(group == GitChangeGroup::Staged, |el| {
                                let p = path_for_op.clone();
                                el.child(mini_op_btn(
                                    ("git-unstage-item", group_id_num * 10_000 + idx),
                                    "-",
                                    t.text_secondary,
                                    t,
                                    cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.git_unstage_paths(vec![p.clone()], cx);
                                    }),
                                ))
                            })
                            .when(
                                matches!(group, GitChangeGroup::Unstaged | GitChangeGroup::Untracked),
                                |el| {
                                    let p_stage = path_for_op.clone();
                                    let p_disc = path_for_discard.clone();
                                    let is_untracked = group == GitChangeGroup::Untracked;
                                    el.child(mini_op_btn(
                                        ("git-stage-item", group_id_num * 10_000 + idx),
                                        "+",
                                        t.accent_emerald,
                                        t,
                                        cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.git_stage_paths(vec![p_stage.clone()], cx);
                                        }),
                                    ))
                                    .child(mini_op_btn(
                                        ("git-discard-item", group_id_num * 10_000 + idx),
                                        "↩",
                                        t.accent_rose,
                                        t,
                                        cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.git_prompt_discard_file(
                                                p_disc.clone(),
                                                is_untracked,
                                                cx,
                                            );
                                        }),
                                    ))
                                },
                            ),
                    ),
            );
        }
        container = container.child(rows);
    }

    container.into_any_element()
}

fn action_btn(
    id: &'static str,
    label: &'static str,
    t: ThemePalette,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .cursor_pointer()
        .px(px(6.0))
        .py(px(2.0))
        .rounded(px(metrics::RADIUS_SM))
        .bg(rgb(t.bg_panel))
        .hover(|s| s.bg(rgb(t.bg_card_hover)))
        .border_1()
        .border_color(rgb(t.border_subtle))
        .text_size(px(10.0))
        .text_color(rgb(t.text_secondary))
        .on_click(on_click)
        .child(label)
        .into_any_element()
}

fn mini_op_btn(
    id: (&'static str, usize),
    label: &'static str,
    color: u32,
    t: ThemePalette,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .cursor_pointer()
        .w(px(18.0))
        .h(px(18.0))
        .rounded(px(metrics::RADIUS_SM))
        .bg(rgb(t.bg_panel))
        .hover(|s| s.bg(color_alpha(color, 0x22)))
        .border_1()
        .border_color(rgb(t.border_subtle))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(11.0))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(color))
        .on_click(on_click)
        .child(label)
        .into_any_element()
}
