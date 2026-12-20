//! Git「分支与 Stash」子视图：本地/远端分支切换、新建与安全删除（-d）、Worktree 列表与 Stash 暂存栈管理。

use gpui::{AnyElement, Context, FontWeight, SharedString, div, prelude::*, px, rgb};

use crate::ui::app_view::ProjectsMgrApp;
use crate::ui::theme::{ThemePalette, badge_pill, metrics};

pub fn render_branches_stash_view(
    app: &ProjectsMgrApp,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let gs = &app.git_state;

    // 左栏：分支管理 + Worktree 列表
    let filter_q = gs.branch_filter_query.trim().to_lowercase();
    let local_branches: Vec<_> = gs
        .branches
        .iter()
        .filter(|b| !b.is_remote && (filter_q.is_empty() || b.name.to_lowercase().contains(&filter_q)))
        .collect();
    let remote_branches: Vec<_> = gs
        .branches
        .iter()
        .filter(|b| b.is_remote && (filter_q.is_empty() || b.name.to_lowercase().contains(&filter_q)))
        .collect();

    let mut branch_scroll = div()
        .id("git-branches-scroll")
        .flex_1()
        .min_h_0()
        .w_full()
        .overflow_y_scroll()
        .p(px(10.0))
        .flex()
        .flex_col()
        .gap(px(10.0));

    // 本地分支卡片
    let mut local_card = div()
        .w_full()
        .rounded(px(metrics::RADIUS_MD))
        .bg(rgb(t.bg_panel))
        .border_1()
        .border_color(rgb(t.border_subtle))
        .flex()
        .flex_col()
        .child(
            div()
                .px(px(10.0))
                .py(px(6.0))
                .bg(rgb(t.bg_sidebar))
                .border_b_1()
                .border_color(rgb(t.border_subtle))
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(metrics::FONT_XS))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(t.text_primary))
                        .child("本地分支"),
                )
                .child(badge_pill(local_branches.len().to_string(), t.accent_primary)),
        );

    for (idx, br) in local_branches.iter().enumerate() {
        let name_switch = br.name.clone();
        let name_del = br.name.clone();
        local_card = local_card.child(
            div()
                .id(("local-branch-row", idx))
                .w_full()
                .px(px(10.0))
                .py(px(6.0))
                .bg(if br.is_current {
                    rgb(t.bg_card_active)
                } else {
                    rgb(t.bg_panel)
                })
                .hover(|s| s.bg(rgb(t.bg_card_hover)))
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
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .text_size(px(metrics::FONT_SM))
                                        .font_family(t.font_mono)
                                        .font_weight(if br.is_current {
                                            FontWeight::SEMIBOLD
                                        } else {
                                            FontWeight::NORMAL
                                        })
                                        .text_color(rgb(t.text_primary))
                                        .child(SharedString::from(br.name.clone())),
                                )
                                .when(br.is_current, |el| el.child(badge_pill("当前", t.accent_emerald)))
                                .when_some(br.upstream.as_ref(), |el, up| {
                                    el.child(badge_pill(format!("→ {up}"), t.accent_violet))
                                }),
                        )
                        .child(
                            div()
                                .text_size(px(10.5))
                                .text_color(rgb(t.text_muted))
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .child(SharedString::from(format!(
                                    "{} · {}",
                                    br.commit_short, br.subject
                                ))),
                        ),
                )
                .when(!br.is_current, |el| {
                    el.child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .child(small_action_btn(
                                ("branch-switch", idx),
                                "切换",
                                t.accent_primary,
                                t,
                                cx.listener(move |this, _, _, cx| {
                                    this.git_checkout_branch(name_switch.clone(), false, cx);
                                }),
                            ))
                            .child(small_action_btn(
                                ("branch-delete", idx),
                                "安全删除",
                                t.accent_rose,
                                t,
                                cx.listener(move |this, _, _, cx| {
                                    this.git_prompt_delete_branch(name_del.clone(), cx);
                                }),
                            )),
                    )
                }),
        );
    }
    branch_scroll = branch_scroll.child(local_card);

    // 远端分支卡片
    if !remote_branches.is_empty() {
        let mut rem_card = div()
            .w_full()
            .rounded(px(metrics::RADIUS_MD))
            .bg(rgb(t.bg_panel))
            .border_1()
            .border_color(rgb(t.border_subtle))
            .flex()
            .flex_col()
            .child(
                div()
                    .px(px(10.0))
                    .py(px(6.0))
                    .bg(rgb(t.bg_sidebar))
                    .border_b_1()
                    .border_color(rgb(t.border_subtle))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(metrics::FONT_XS))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(t.text_primary))
                            .child("远端分支"),
                    )
                    .child(badge_pill(remote_branches.len().to_string(), t.accent_violet)),
            );

        for (idx, br) in remote_branches.iter().enumerate() {
            let name_switch = br.name.clone();
            rem_card = rem_card.child(
                div()
                    .id(("remote-branch-row", idx))
                    .w_full()
                    .px(px(10.0))
                    .py(px(5.0))
                    .border_b_1()
                    .border_color(rgb(t.border_subtle))
                    .hover(|s| s.bg(rgb(t.bg_card_hover)))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(metrics::FONT_XS))
                            .font_family(t.font_mono)
                            .text_color(rgb(t.accent_violet))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .child(SharedString::from(br.name.clone())),
                    )
                    .child(small_action_btn(
                        ("remote-checkout", idx),
                        "检出跟踪",
                        t.accent_primary,
                        t,
                        cx.listener(move |this, _, _, cx| {
                            this.git_checkout_branch(name_switch.clone(), true, cx);
                        }),
                    )),
            );
        }
        branch_scroll = branch_scroll.child(rem_card);
    }

    // Worktree 卡片
    let mut wt_card = div()
        .w_full()
        .rounded(px(metrics::RADIUS_MD))
        .bg(rgb(t.bg_panel))
        .border_1()
        .border_color(rgb(t.border_subtle))
        .flex()
        .flex_col()
        .child(
            div()
                .px(px(10.0))
                .py(px(6.0))
                .bg(rgb(t.bg_sidebar))
                .border_b_1()
                .border_color(rgb(t.border_subtle))
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(metrics::FONT_XS))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(t.text_primary))
                        .child("Worktree 列表"),
                )
                .child(badge_pill(gs.worktrees.len().to_string(), t.accent_amber)),
        );

    for wt in &gs.worktrees {
        wt_card = wt_card.child(
            div()
                .w_full()
                .px(px(10.0))
                .py(px(5.0))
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
                        .text_size(px(11.0))
                        .font_family(t.font_mono)
                        .text_color(rgb(t.text_secondary))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .child(SharedString::from(wt.path.clone())),
                )
                .child(badge_pill(
                    wt.branch
                        .clone()
                        .unwrap_or_else(|| format!("@{}", wt.head)),
                    t.accent_amber,
                )),
        );
    }
    branch_scroll = branch_scroll.child(wt_card);

    let left_col = div()
        .flex_1()
        .min_w(px(360.0))
        .h_full()
        .min_h_0()
        .flex()
        .flex_col()
        .border_r_1()
        .border_color(rgb(t.border_subtle))
        .bg(rgb(t.bg_canvas))
        .child(
            div()
                .w_full()
                .flex_none()
                .p(px(10.0))
                .bg(rgb(t.bg_panel))
                .border_b_1()
                .border_color(rgb(t.border_subtle))
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(app.git_branch_filter_input.clone())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(div().flex_1().child(app.git_new_branch_input.clone()))
                        .child(
                            div()
                                .id("git-create-branch-btn")
                                .cursor_pointer()
                                .flex_none()
                                .px(px(10.0))
                                .py(px(5.0))
                                .rounded(px(metrics::RADIUS_SM))
                                .bg(rgb(t.accent_primary))
                                .text_size(px(metrics::FONT_XS))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(t.text_on_accent))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.git_create_new_branch(cx);
                                }))
                                .child("新建并切换"),
                        ),
                ),
        )
        .child(branch_scroll);

    // 右栏：Stash 暂存栈管理
    let mut stash_scroll = div()
        .id("git-stashes-scroll")
        .flex_1()
        .min_h_0()
        .w_full()
        .overflow_y_scroll()
        .p(px(10.0))
        .flex()
        .flex_col()
        .gap(px(8.0));

    if gs.stashes.is_empty() {
        stash_scroll = stash_scroll.child(
            div()
                .p(px(14.0))
                .rounded(px(metrics::RADIUS_MD))
                .bg(rgb(t.bg_panel))
                .border_1()
                .border_color(rgb(t.border_subtle))
                .text_size(px(metrics::FONT_SM))
                .text_color(rgb(t.text_muted))
                .child("当前 Stash 暂存栈为空。可在上方输入说明将未提交改动临时存栈。"),
        );
    } else {
        for (idx, st) in gs.stashes.iter().enumerate() {
            let st_idx = st.index;
            stash_scroll = stash_scroll.child(
                div()
                    .w_full()
                    .p(px(10.0))
                    .rounded(px(metrics::RADIUS_MD))
                    .bg(rgb(t.bg_panel))
                    .border_1()
                    .border_color(rgb(t.border_subtle))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(badge_pill(st.ref_name.clone(), t.accent_amber))
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(rgb(t.text_muted))
                                    .child(SharedString::from(st.rel_date.clone())),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(metrics::FONT_SM))
                            .text_color(rgb(t.text_primary))
                            .child(SharedString::from(st.message.clone())),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(small_action_btn(
                                ("stash-apply", idx),
                                "Apply 应用",
                                t.accent_primary,
                                t,
                                cx.listener(move |this, _, _, cx| {
                                    this.git_stash_apply(st_idx, cx);
                                }),
                            ))
                            .child(small_action_btn(
                                ("stash-pop", idx),
                                "Pop 弹出",
                                t.accent_emerald,
                                t,
                                cx.listener(move |this, _, _, cx| {
                                    this.git_stash_pop(st_idx, cx);
                                }),
                            ))
                            .child(small_action_btn(
                                ("stash-drop", idx),
                                "Drop 删除",
                                t.accent_rose,
                                t,
                                cx.listener(move |this, _, _, cx| {
                                    this.git_prompt_drop_stash(st_idx, cx);
                                }),
                            )),
                    ),
            );
        }
    }

    let right_col = div()
        .w(px(440.0))
        .flex_none()
        .h_full()
        .min_h_0()
        .flex()
        .flex_col()
        .bg(rgb(t.bg_canvas))
        .child(
            div()
                .w_full()
                .flex_none()
                .p(px(10.0))
                .bg(rgb(t.bg_panel))
                .border_b_1()
                .border_color(rgb(t.border_subtle))
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .text_size(px(metrics::FONT_XS))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(t.text_secondary))
                        .child("Stash 暂存栈（含未跟踪文件）"),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(div().flex_1().child(app.git_stash_message_input.clone()))
                        .child(
                            div()
                                .id("git-stash-save-btn")
                                .cursor_pointer()
                                .flex_none()
                                .px(px(10.0))
                                .py(px(5.0))
                                .rounded(px(metrics::RADIUS_SM))
                                .bg(rgb(t.accent_amber))
                                .text_size(px(metrics::FONT_XS))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(t.text_on_accent))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.git_stash_save(cx);
                                }))
                                .child("存入 Stash"),
                        ),
                ),
        )
        .child(stash_scroll);

    div()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .size_full()
        .flex()
        .child(left_col)
        .child(right_col)
        .into_any_element()
}

fn small_action_btn(
    id: (&'static str, usize),
    label: &'static str,
    color: u32,
    t: ThemePalette,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .cursor_pointer()
        .px(px(7.0))
        .py(px(2.0))
        .rounded(px(metrics::RADIUS_SM))
        .bg(rgb(t.bg_card))
        .hover(|s| s.bg(rgb(t.bg_card_hover)))
        .border_1()
        .border_color(rgb(t.border_subtle))
        .text_size(px(10.5))
        .text_color(rgb(color))
        .on_click(on_click)
        .child(label)
        .into_any_element()
}
