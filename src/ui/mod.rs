//! GPUI 桌面工作台界面模块：默认米黄色主题色板、公共视觉原语与工作台主视图。

pub mod theme;

pub use theme::{ThemeId, ThemePalette, badge_pill, color_alpha, color_dot, micro_bar};

use gpui::{Context, Window, div, prelude::*, px, rgb};

/// 最小验证视图（1.2.2 替换为完整四区工作台主壳）
pub struct SkeletonView {
    theme: ThemePalette,
}

impl SkeletonView {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            theme: ThemePalette::default(),
        }
    }
}

impl Render for SkeletonView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .bg(rgb(t.bg_canvas))
            .text_color(rgb(t.text_primary))
            .font_family(t.font_ui)
            .child(
                div()
                    .text_size(px(18.0))
                    .child("projects-mgr · 默认米黄色主题已就绪"),
            )
            .child(
                div()
                    .mt(px(8.0))
                    .text_size(px(13.0))
                    .text_color(rgb(t.text_secondary))
                    .child("Zed 风格米黄羊皮纸色板（等待 1.2.2 接入四区工作台主壳）"),
            )
    }
}
