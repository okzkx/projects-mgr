//! 可拖拽垂直分割线手柄：提供 4px 命中区、1px 细边与平滑宽度钳制。

use gpui::{AnyElement, Context, CursorStyle, MouseButton, div, prelude::*, px, rgb};

use crate::ui::theme::{ThemePalette, color_alpha, metrics};

/// 将侧栏宽度钳制在合法安全区间（220px ~ 480px）
pub fn clamp_sidebar_width(raw_px: f32) -> f32 {
    raw_px.clamp(metrics::MIN_SIDEBAR_WIDTH, metrics::MAX_SIDEBAR_WIDTH)
}

/// 渲染侧栏右缘拖拽手柄
pub fn render_vertical_splitter<V: 'static>(
    id: &'static str,
    theme: ThemePalette,
    is_dragging: bool,
    cx: &mut Context<V>,
    on_start_drag: impl Fn(&mut V, &mut Context<V>) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .w(px(4.0))
        .h_full()
        .flex_none()
        .cursor(CursorStyle::ResizeLeftRight)
        .bg(if is_dragging {
            color_alpha(theme.accent_primary, 0x45)
        } else {
            rgb(theme.bg_sidebar).into()
        })
        .hover(|s| s.bg(color_alpha(theme.accent_primary, 0x35)))
        .flex()
        .justify_center()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, _, cx| {
                on_start_drag(this, cx);
            }),
        )
        .child(
            div()
                .w(px(1.0))
                .h_full()
                .bg(if is_dragging {
                    rgb(theme.accent_primary)
                } else {
                    rgb(theme.border_subtle)
                }),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_sidebar_width_within_safe_range() {
        assert_eq!(clamp_sidebar_width(100.0), metrics::MIN_SIDEBAR_WIDTH);
        assert_eq!(clamp_sidebar_width(300.0), 300.0);
        assert_eq!(clamp_sidebar_width(900.0), metrics::MAX_SIDEBAR_WIDTH);
    }
}
