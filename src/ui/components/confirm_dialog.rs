//! 通用二次确认弹窗组件：用于移除置顶项目、放弃修改等高风险操作前的安全确认。

use gpui::{AnyElement, Context, SharedString, div, prelude::*, px, rgb};

use crate::ui::theme::{ThemePalette, color_alpha, metrics};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfirmAction {
    RemovePinnedProject(String),
    CloseDirtyTab(String),
    DiscardGitFile { path: String, untracked: bool },
    DiscardAllGitChanges,
    DropGitStash { index: usize },
    DeleteGitBranch { name: String },
}

#[derive(Debug, Clone)]
pub struct ConfirmDialogState {
    pub title: String,
    pub message: String,
    pub confirm_label: String,
    pub dangerous: bool,
    pub action: ConfirmAction,
}

pub fn render_confirm_dialog<V: 'static>(
    state: &ConfirmDialogState,
    theme: ThemePalette,
    cx: &mut Context<V>,
    on_confirm: impl Fn(&mut V, ConfirmAction, &mut Context<V>) + 'static,
    on_cancel: impl Fn(&mut V, &mut Context<V>) + Clone + 'static,
) -> AnyElement {
    let confirm_bg = if state.dangerous {
        theme.accent_rose
    } else {
        theme.accent_primary
    };
    let action_clone = state.action.clone();
    let cancel_bg_cb = on_cancel.clone();

    div()
        .id("confirm-dialog-backdrop")
        .absolute()
        .inset_0()
        .bg(color_alpha(theme.bg_modal_backdrop, 0x66))
        .flex()
        .items_center()
        .justify_center()
        .on_click(cx.listener(move |this, _, _, cx| {
            cancel_bg_cb(this, cx);
        }))
        .child(
            div()
                .id("confirm-dialog-card")
                .w(px(420.0))
                .p(px(18.0))
                .rounded(px(metrics::RADIUS_LG))
                .bg(rgb(theme.bg_panel))
                .border_1()
                .border_color(rgb(theme.border_strong))
                .flex()
                .flex_col()
                .gap(px(12.0))
                .on_click(|_, _, cx| {
                    cx.stop_propagation();
                })
                .child(
                    div()
                        .text_size(px(metrics::FONT_LG))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(rgb(theme.text_primary))
                        .child(SharedString::from(state.title.clone())),
                )
                .child(
                    div()
                        .text_size(px(metrics::FONT_BASE))
                        .text_color(rgb(theme.text_secondary))
                        .child(SharedString::from(state.message.clone())),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(8.0))
                        .pt(px(4.0))
                        .child(
                            div()
                                .id("confirm-dialog-cancel")
                                .cursor_pointer()
                                .px(px(12.0))
                                .py(px(5.0))
                                .rounded(px(metrics::RADIUS_SM))
                                .bg(rgb(theme.bg_card))
                                .hover(|s| s.bg(rgb(theme.bg_card_hover)))
                                .border_1()
                                .border_color(rgb(theme.border_subtle))
                                .text_size(px(metrics::FONT_SM))
                                .text_color(rgb(theme.text_secondary))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    on_cancel(this, cx);
                                }))
                                .child("取消"),
                        )
                        .child(
                            div()
                                .id("confirm-dialog-ok")
                                .cursor_pointer()
                                .px(px(14.0))
                                .py(px(5.0))
                                .rounded(px(metrics::RADIUS_SM))
                                .bg(rgb(confirm_bg))
                                .hover(|s| s.bg(color_alpha(confirm_bg, 0xE0)))
                                .text_size(px(metrics::FONT_SM))
                                .text_color(rgb(theme.text_on_accent))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    on_confirm(this, action_clone.clone(), cx);
                                }))
                                .child(SharedString::from(state.confirm_label.clone())),
                        ),
                ),
        )
        .into_any_element()
}
