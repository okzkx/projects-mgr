//! GPUI 主题渲染原语（纯色板与枚举已迁至 `crate::model::theme`，本文件仅保留 GPUI 绘制适配）。

use std::ops::Range;

use gpui::{AnyElement, HighlightStyle, Hsla, SharedString, div, prelude::*, px, rgb, rgba};

use crate::files::{SyntaxLang, TokenKind, build_semantic_spans};
pub use crate::model::theme::{
    ThemeId, ThemePalette, contrast_ratio, metrics, relative_luminance,
};

/// 将 24-bit RGB 十六进制色值与 8-bit 透明度转为 GPUI `Hsla`
pub fn color_alpha(hex: u32, alpha_byte: u8) -> Hsla {
    let packed = (hex << 8) | u32::from(alpha_byte);
    rgba(packed).into()
}

/// 将纯 Rust 词法语义区间映射为 GPUI `HighlightStyle` 区间
pub fn build_line_highlights(
    line: &str,
    lang: SyntaxLang,
    theme: ThemePalette,
    search_matches: &[Range<usize>],
) -> Vec<(Range<usize>, HighlightStyle)> {
    build_semantic_spans(line, lang, search_matches)
        .into_iter()
        .map(|span| {
            let mut style = span
                .kind
                .map(|k| style_for_token(k, theme))
                .unwrap_or_default();
            if span.is_search_hit {
                style.background_color = Some(color_alpha(theme.accent_amber, 0x48));
            }
            (span.start..span.end, style)
        })
        .collect()
}

fn style_for_token(kind: TokenKind, t: ThemePalette) -> HighlightStyle {
    let color = match kind {
        TokenKind::Keyword => t.accent_primary,
        TokenKind::TypeName => t.accent_violet,
        TokenKind::String => t.accent_emerald,
        TokenKind::Number => t.accent_amber,
        TokenKind::Comment => t.text_muted,
        TokenKind::Attribute => t.accent_rose,
        TokenKind::Key => t.accent_primary,
    };
    HighlightStyle {
        color: Some(rgb(color).into()),
        font_weight: if matches!(kind, TokenKind::Keyword | TokenKind::Key) {
            Some(gpui::FontWeight::SEMIBOLD)
        } else {
            None
        },
        ..Default::default()
    }
}

/// 语义状态圆点指示器
pub fn color_dot(hex: u32, size_px: f32) -> AnyElement {
    div()
        .w(px(size_px))
        .h(px(size_px))
        .rounded_full()
        .flex_none()
        .bg(rgb(hex))
        .into_any_element()
}

/// 紧凑语义标签胶囊（轻底色 + 1px 细边 + 高对比深色文字）
pub fn badge_pill(label: impl Into<SharedString>, hex: u32) -> AnyElement {
    div()
        .flex_none()
        .px(px(6.0))
        .py(px(1.5))
        .rounded(px(metrics::RADIUS_SM))
        .bg(color_alpha(hex, 0x18))
        .border_1()
        .border_color(color_alpha(hex, 0x45))
        .text_size(px(metrics::FONT_XS))
        .text_color(rgb(hex))
        .child(label.into())
        .into_any_element()
}

/// 紧凑微进度条（用于左侧项目卡片与工作区概要展示步骤完成比例）
pub fn micro_bar(ratio: f32, fill_hex: u32, track_hex: u32, width_px: f32) -> AnyElement {
    let clamped = ratio.clamp(0.0, 1.0);
    let fill_px = if clamped > 0.0 {
        (width_px * clamped).max(3.0)
    } else {
        0.0
    };
    div()
        .flex_none()
        .w(px(width_px))
        .h(px(5.0))
        .rounded(px(3.0))
        .bg(rgb(track_hex))
        .overflow_hidden()
        .child(
            div()
                .h_full()
                .w(px(fill_px))
                .rounded(px(3.0))
                .bg(rgb(fill_hex)),
        )
        .into_any_element()
}
