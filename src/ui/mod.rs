//! GPUI 桌面工作台界面模块（1.1.1 提供最小可运行窗口验证依赖连通，1.2 落地米黄色主壳与侧栏）。

use gpui::{Context, Window, div, prelude::*, px, rgb};

/// 最小验证视图：验证 Rust 2024 + GPUI 0.3 在本机 Windows 正常编译与弹出窗口
pub struct SkeletonView;

impl SkeletonView {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self
    }
}

impl Render for SkeletonView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .bg(rgb(0xFBF8EE))
            .text_color(rgb(0x252017))
            .font_family("Microsoft YaHei UI")
            .child(
                div()
                    .text_size(px(18.0))
                    .child("projects-mgr · 工程底座骨架已就绪"),
            )
            .child(
                div()
                    .mt(px(8.0))
                    .text_size(px(13.0))
                    .text_color(rgb(0x5A503E))
                    .child("Rust 2024 + GPUI 0.3 最小验证窗口"),
            )
    }
}
