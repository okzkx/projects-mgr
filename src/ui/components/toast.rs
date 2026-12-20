//! 非阻塞轻提示（Toast）悬浮队列：支持自动消失、关闭与「移除项目后一键撤销」等交互动作。

use gpui::{AnyElement, Context, SharedString, div, prelude::*, px, rgb};

use crate::ui::theme::{ThemePalette, color_dot, metrics};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToastAction {
    UndoRemoveProject,
}

#[derive(Debug, Clone)]
pub struct ToastItem {
    pub id: u64,
    pub kind: ToastKind,
    pub message: String,
    pub action_label: Option<String>,
    pub action: Option<ToastAction>,
}

/// 渲染右下角轻提示队列悬浮层
pub fn render_toast_stack<V: 'static>(
    toasts: &[ToastItem],
    theme: ThemePalette,
    cx: &mut Context<V>,
    on_action: impl Fn(&mut V, u64, ToastAction, &mut Context<V>) + Clone + 'static,
    on_dismiss: impl Fn(&mut V, u64, &mut Context<V>) + Clone + 'static,
) -> Option<AnyElement> {
    if toasts.is_empty() {
        return None;
    }

    let mut stack = div()
        .absolute()
        .right(px(14.0))
        .bottom(px(metrics::STATUSBAR_HEIGHT + 10.0))
        .w(px(340.0))
        .flex()
        .flex_col()
        .gap(px(6.0));

    for item in toasts {
        let accent = match item.kind {
            ToastKind::Info => theme.accent_primary,
            ToastKind::Success => theme.accent_emerald,
            ToastKind::Warning => theme.accent_amber,
        };
        let dismiss_id = item.id;
        let dismiss_cb = on_dismiss.clone();

        let action_el = match (item.action_label.as_ref(), item.action.as_ref()) {
            (Some(label), Some(action)) => {
                let act_id = item.id;
                let act_val = action.clone();
                let act_cb = on_action.clone();
                Some(
                    div()
                        .id(("toast-action", act_id as usize))
                        .cursor_pointer()
                        .flex_none()
                        .px(px(8.0))
                        .py(px(2.0))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(rgb(theme.accent_primary))
                        .text_size(px(metrics::FONT_XS))
                        .text_color(rgb(theme.text_on_accent))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            act_cb(this, act_id, act_val.clone(), cx);
                        }))
                        .child(SharedString::from(label.clone())),
                )
            }
            _ => None,
        };

        stack = stack.child(
            div()
                .w_full()
                .px(px(12.0))
                .py(px(8.0))
                .rounded(px(metrics::RADIUS_MD))
                .bg(rgb(theme.bg_panel))
                .border_1()
                .border_color(rgb(accent))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .min_w_0()
                        .child(color_dot(accent, 7.0))
                        .child(
                            div()
                                .text_size(px(metrics::FONT_SM))
                                .text_color(rgb(theme.text_primary))
                                .child(SharedString::from(item.message.clone())),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .flex_none()
                        .when_some(action_el, |el, btn| el.child(btn))
                        .child(
                            div()
                                .id(("toast-dismiss", dismiss_id as usize))
                                .cursor_pointer()
                                .px(px(5.0))
                                .py(px(1.0))
                                .rounded(px(3.0))
                                .hover(|s| s.bg(rgb(theme.bg_card_hover)))
                                .text_size(px(metrics::FONT_XS))
                                .text_color(rgb(theme.text_muted))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    dismiss_cb(this, dismiss_id, cx);
                                }))
                                .child("×"),
                        ),
                ),
        );
    }

    Some(stack.into_any_element())
}
