//! 可复用图片与 SVG 缩放预览器：使用 GPUI 0.3 原生 `img(PathBuf)` 在柔和米黄舞台展示。

use std::path::Path;

use gpui::{AnyElement, Context, SharedString, div, img, prelude::*, px, rgb};

use crate::files::format_file_size;
use crate::ui::theme::{ThemePalette, badge_pill, metrics};

/// 渲染图片/SVG 预览舞台（`zoom == 0.0` 表示适应窗口，其余为实际缩放倍率）
pub fn render_image_preview<V: 'static>(
    abs_path: &Path,
    ext: Option<&str>,
    size_bytes: u64,
    zoom: f32,
    theme: ThemePalette,
    cx: &mut Context<V>,
    on_set_zoom: impl Fn(&mut V, f32, &mut Context<V>) + Clone + 'static,
) -> AnyElement {
    let format_label = ext.unwrap_or("IMG").to_ascii_uppercase();
    let zoom_label = if zoom <= 0.01 {
        "适应窗口".to_string()
    } else {
        format!("{}%", (zoom * 100.0).round() as u32)
    };

    let cb_fit = on_set_zoom.clone();
    let cb_100 = on_set_zoom.clone();
    let cb_minus = on_set_zoom.clone();
    let cb_plus = on_set_zoom;

    let current_scale = if zoom <= 0.01 { 1.0 } else { zoom };
    let img_el = if zoom <= 0.01 {
        img(abs_path.to_path_buf())
            .max_w(px(860.0))
            .max_h(px(560.0))
    } else {
        let base_w = (540.0 * current_scale).clamp(120.0, 2400.0);
        img(abs_path.to_path_buf()).w(px(base_w))
    };

    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .bg(rgb(theme.bg_canvas))
        .child(
            div()
                .w_full()
                .h(px(32.0))
                .flex_none()
                .px(px(12.0))
                .bg(rgb(theme.bg_sidebar))
                .border_b_1()
                .border_color(rgb(theme.border_subtle))
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(badge_pill(format_label, theme.accent_rose))
                        .child(
                            div()
                                .font_family(theme.font_mono)
                                .text_size(px(metrics::FONT_XS))
                                .text_color(rgb(theme.text_muted))
                                .child(SharedString::from(format!(
                                    "{} · 缩放：{zoom_label}",
                                    format_file_size(size_bytes)
                                ))),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .child(zoom_btn("img-zoom-fit", "适应窗口", zoom <= 0.01, theme, cx.listener(move |this, _, _, cx| {
                            cb_fit(this, 0.0, cx);
                        })))
                        .child(zoom_btn("img-zoom-100", "100%", (zoom - 1.0).abs() < 0.01, theme, cx.listener(move |this, _, _, cx| {
                            cb_100(this, 1.0, cx);
                        })))
                        .child(zoom_btn("img-zoom-out", "缩小 -", false, theme, cx.listener(move |this, _, _, cx| {
                            let next = (current_scale - 0.25).clamp(0.25, 4.0);
                            cb_minus(this, next, cx);
                        })))
                        .child(zoom_btn("img-zoom-in", "放大 +", false, theme, cx.listener(move |this, _, _, cx| {
                            let next = (current_scale + 0.25).clamp(0.25, 4.0);
                            cb_plus(this, next, cx);
                        }))),
                ),
        )
        .child(
            div()
                .id("img-stage-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p(px(24.0))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .p(px(16.0))
                        .rounded(px(metrics::RADIUS_LG))
                        .bg(rgb(theme.bg_card))
                        .border_1()
                        .border_color(rgb(theme.border_strong))
                        .child(img_el),
                ),
        )
        .into_any_element()
}

fn zoom_btn(
    id: &'static str,
    label: &'static str,
    active: bool,
    t: ThemePalette,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .cursor_pointer()
        .px(px(7.0))
        .py(px(2.0))
        .rounded(px(metrics::RADIUS_SM))
        .bg(if active {
            rgb(t.bg_card_active)
        } else {
            rgb(t.bg_card)
        })
        .hover(|s| s.bg(rgb(t.bg_card_hover)))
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
