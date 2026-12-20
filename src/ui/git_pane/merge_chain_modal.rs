//! 交互式 Merge Chain（灯笼合并）预览与执行弹窗：支持基分支选择、截止提交部分合入、冲突预警与安全参数勾选。

use gpui::{AnyElement, Context, FontWeight, SharedString, div, prelude::*, px, rgb};

use crate::git::MergeMode;
use crate::ui::app_view::ProjectsMgrApp;
use crate::ui::theme::{ThemePalette, badge_pill, color_alpha, metrics};

pub fn render_merge_chain_modal(
    app: &ProjectsMgrApp,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let mc = &app.git_state.merge_chain;

    let body: AnyElement = if mc.loading_preview {
        div()
            .p(px(16.0))
            .text_size(px(metrics::FONT_SM))
            .text_color(rgb(t.text_muted))
            .child("正在分析当前分支分叉点、提交链与非破坏性合并冲突预览...")
            .into_any_element()
    } else if let Some(err) = mc.error.as_deref() {
        div()
            .p(px(12.0))
            .rounded(px(metrics::RADIUS_MD))
            .bg(color_alpha(t.accent_rose, 0x1F))
            .border_1()
            .border_color(color_alpha(t.accent_rose, 0x55))
            .text_size(px(metrics::FONT_SM))
            .text_color(rgb(t.accent_rose))
            .child(SharedString::from(err.to_string()))
            .into_any_element()
    } else if let Some(preview) = mc.preview.as_ref() {
        let can_execute = !mc.executing
            && !preview.commits_to_merge.is_empty()
            && (!preview.has_dirty_worktree || mc.auto_stash_dirty);

        // 候选基分支切换胶囊
        let mut base_pills = div().flex().flex_wrap().items_center().gap(px(5.0));
        for (idx, base_name) in preview.candidate_bases.iter().take(6).enumerate() {
            let active = base_name == &preview.detected_base;
            let b_click = base_name.clone();
            base_pills = base_pills.child(
                div()
                    .id(("mc-base-cand", idx))
                    .cursor_pointer()
                    .px(px(8.0))
                    .py(px(2.0))
                    .rounded(px(metrics::RADIUS_SM))
                    .bg(if active {
                        rgb(t.accent_primary)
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
                    .font_family(t.font_mono)
                    .text_color(if active {
                        rgb(t.text_on_accent)
                    } else {
                        rgb(t.text_primary)
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.git_merge_chain_select_base(b_click.clone(), cx);
                    }))
                    .child(SharedString::from(base_name.clone())),
            );
        }

        // 待合入提交链预览
        let mut merge_list = div()
            .id("mc-commits-scroll")
            .w_full()
            .max_h(px(150.0))
            .overflow_y_scroll()
            .p(px(6.0))
            .rounded(px(metrics::RADIUS_SM))
            .bg(rgb(t.bg_card))
            .border_1()
            .border_color(rgb(t.border_subtle))
            .flex()
            .flex_col()
            .gap(px(3.0));

        for c in &preview.commits_to_merge {
            merge_list = merge_list.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .text_size(px(11.0))
                    .child(
                        div()
                            .flex_none()
                            .font_family(t.font_mono)
                            .text_color(rgb(t.accent_primary))
                            .child(SharedString::from(c.short_hash.clone())),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_color(rgb(t.text_primary))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .child(SharedString::from(c.subject.clone())),
                    ),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.0))
                    .child(badge_pill(
                        format!("源分支：{}", preview.source_branch),
                        t.accent_amber,
                    ))
                    .child(div().text_size(px(12.0)).text_color(rgb(t.text_muted)).child("→"))
                    .child(badge_pill(
                        format!("目标基分支：{}", preview.detected_base),
                        t.accent_emerald,
                    ))
                    .when_some(preview.cutoff_commit.as_ref(), |el, cut| {
                        let short: String = cut.chars().take(7).collect();
                        el.child(badge_pill(
                            format!("截止提交部分合入：{short}（保留后续 {} 笔）", preview.remaining_commits.len()),
                            t.accent_violet,
                        ))
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .text_size(px(metrics::FONT_XS))
                            .text_color(rgb(t.text_secondary))
                            .child("切换目标基分支："),
                    )
                    .child(base_pills),
            )
            .when(!preview.warnings.is_empty(), |el| {
                let mut warn_box = div()
                    .p(px(8.0))
                    .rounded(px(metrics::RADIUS_SM))
                    .bg(color_alpha(t.accent_amber, 0x22))
                    .border_1()
                    .border_color(color_alpha(t.accent_amber, 0x66))
                    .flex()
                    .flex_col()
                    .gap(px(3.0));
                for w in &preview.warnings {
                    warn_box = warn_box.child(
                        div()
                            .text_size(px(11.0))
                            .text_color(rgb(t.accent_amber))
                            .child(SharedString::from(format!("• {w}"))),
                    );
                }
                el.child(warn_box)
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .text_size(px(metrics::FONT_XS))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(t.text_secondary))
                            .child(SharedString::from(format!(
                                "待合入提交链（{} 笔）",
                                preview.commits_to_merge.len()
                            ))),
                    )
                    .child(merge_list),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .text_size(px(metrics::FONT_XS))
                            .text_color(rgb(t.text_secondary))
                            .child("灯笼合并提交标题（UTF-8 无 BOM 落库）："),
                    )
                    .child(app.git_merge_title_input.clone()),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.0))
                    .child(mc_toggle_pill(
                        "mc-toggle-noff",
                        if mc.merge_mode == MergeMode::NoFfLantern {
                            "☑ --no-ff 灯笼合并"
                        } else {
                            "☐ 允许 Fast-Forward"
                        },
                        mc.merge_mode == MergeMode::NoFfLantern,
                        t,
                        cx.listener(|this, _, _, cx| this.git_merge_chain_toggle_mode(cx)),
                    ))
                    .when(preview.cutoff_commit.is_none(), |el| {
                        el.child(mc_toggle_pill(
                            "mc-toggle-del",
                            if mc.delete_source_branch {
                                "☑ 合后安全删源分支 (-d)"
                            } else {
                                "☐ 保留源分支"
                            },
                            mc.delete_source_branch,
                            t,
                            cx.listener(|this, _, _, cx| this.git_merge_chain_toggle_delete(cx)),
                        ))
                    })
                    .child(mc_toggle_pill(
                        "mc-toggle-push",
                        if mc.push_target {
                            "☑ 合后安全推送目标分支"
                        } else {
                            "☐ 合后不推送"
                        },
                        mc.push_target,
                        t,
                        cx.listener(|this, _, _, cx| this.git_merge_chain_toggle_push(cx)),
                    ))
                    .when(preview.has_dirty_worktree, |el| {
                        el.child(mc_toggle_pill(
                            "mc-toggle-stash",
                            if mc.auto_stash_dirty {
                                "☑ 自动暂存未提交改动并在合后恢复"
                            } else {
                                "☐ 不自动暂存改动"
                            },
                            mc.auto_stash_dirty,
                            t,
                            cx.listener(|this, _, _, cx| this.git_merge_chain_toggle_stash(cx)),
                        ))
                    }),
            )
            .child(
                div()
                    .pt(px(6.0))
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(8.0))
                    .child(
                        div()
                            .id("mc-cancel-btn")
                            .cursor_pointer()
                            .px(px(12.0))
                            .py(px(5.0))
                            .rounded(px(metrics::RADIUS_SM))
                            .bg(rgb(t.bg_card))
                            .hover(|s| s.bg(rgb(t.bg_card_hover)))
                            .border_1()
                            .border_color(rgb(t.border_subtle))
                            .text_size(px(metrics::FONT_SM))
                            .text_color(rgb(t.text_secondary))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.git_close_merge_chain_modal(cx);
                            }))
                            .child("取消"),
                    )
                    .child(
                        div()
                            .id("mc-exec-btn")
                            .cursor_pointer()
                            .px(px(14.0))
                            .py(px(5.0))
                            .rounded(px(metrics::RADIUS_SM))
                            .bg(if can_execute {
                                rgb(t.accent_primary)
                            } else {
                                rgb(t.bg_track)
                            })
                            .text_size(px(metrics::FONT_SM))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if can_execute {
                                rgb(t.text_on_accent)
                            } else {
                                rgb(t.text_muted)
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.git_execute_merge_chain(cx);
                            }))
                            .child(if mc.executing {
                                "正在执行合并..."
                            } else {
                                "执行 Merge Chain"
                            }),
                    ),
            )
            .into_any_element()
    } else {
        div().into_any_element()
    };

    div()
        .id("merge-chain-backdrop")
        .absolute()
        .inset_0()
        .bg(color_alpha(t.bg_modal_backdrop, 0x60))
        .flex()
        .items_center()
        .justify_center()
        .on_click(cx.listener(|this, _, _, cx| {
            this.git_close_merge_chain_modal(cx);
        }))
        .child(
            div()
                .id("merge-chain-card")
                .w(px(640.0))
                .max_w(px(720.0))
                .p(px(18.0))
                .rounded(px(metrics::RADIUS_LG))
                .bg(rgb(t.bg_panel))
                .border_1()
                .border_color(rgb(t.border_strong))
                .shadow_lg()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(metrics::FONT_LG))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(t.text_primary))
                                .child("Merge Chain 灯笼合并向导"),
                        )
                        .child(
                            div()
                                .id("mc-close-x")
                                .cursor_pointer()
                                .px(px(6.0))
                                .py(px(2.0))
                                .rounded(px(metrics::RADIUS_SM))
                                .hover(|s| s.bg(rgb(t.bg_card_hover)))
                                .text_size(px(metrics::FONT_SM))
                                .text_color(rgb(t.text_muted))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.git_close_merge_chain_modal(cx);
                                }))
                                .child("✕"),
                        ),
                )
                .child(body),
        )
        .into_any_element()
}

fn mc_toggle_pill(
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
        .text_size(px(11.0))
        .text_color(if active {
            rgb(t.accent_primary)
        } else {
            rgb(t.text_secondary)
        })
        .on_click(on_click)
        .child(label)
        .into_any_element()
}
