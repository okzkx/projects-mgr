//! 偏向 Zed 编辑器审美的默认米黄色主题色板、尺寸规范与基础视觉原语。

use gpui::{AnyElement, Hsla, SharedString, div, prelude::*, px, rgb, rgba};
use serde::{Deserialize, Serialize};

/// 主题标识（首次启动与重置默认永远保持米黄羊皮纸，支持按需即时切换可选副主题）
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeId {
    #[default]
    WarmBeige,
    ZedWarmGray,
    ZedDark,
}

impl ThemeId {
    pub const fn all_presets() -> &'static [Self] {
        &[Self::WarmBeige, Self::ZedWarmGray, Self::ZedDark]
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            Self::WarmBeige => "米黄（默认）",
            Self::ZedWarmGray => "Zed 暖灰浅色",
            Self::ZedDark => "Zed 深色",
        }
    }

    pub const fn is_dark(self) -> bool {
        matches!(self, Self::ZedDark)
    }
}

/// 统一桌面主题色板（所有界面颜色一律从本结构体读取，禁止在业务视图散落硬编码色值）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemePalette {
    pub id: ThemeId,
    pub name: &'static str,

    // 层级背景（温润羊皮纸 + 分层暖米黄）
    pub bg_canvas: u32,
    pub bg_topbar: u32,
    pub bg_sidebar: u32,
    pub bg_statusbar: u32,
    pub bg_panel: u32,
    pub bg_card: u32,
    pub bg_card_hover: u32,
    pub bg_card_active: u32,
    pub bg_input: u32,
    pub bg_track: u32,
    pub bg_modal_backdrop: u32,

    // 克制暖沙细边框
    pub border_subtle: u32,
    pub border_strong: u32,

    // 高对比深炭棕墨色文字
    pub text_primary: u32,
    pub text_secondary: u32,
    pub text_muted: u32,
    pub text_on_accent: u32,

    // 语义状态色（适配米黄底高对比）
    pub accent_primary: u32,
    pub accent_emerald: u32,
    pub accent_amber: u32,
    pub accent_rose: u32,
    pub accent_violet: u32,

    // 字体族
    pub font_ui: &'static str,
    pub font_mono: &'static str,
}

/// Zed 风格紧凑尺寸与间距规范
pub mod metrics {
    pub const TOPBAR_HEIGHT: f32 = 38.0;
    pub const TOPIC_BAR_HEIGHT: f32 = 34.0;
    pub const STATUSBAR_HEIGHT: f32 = 26.0;
    pub const DEFAULT_SIDEBAR_WIDTH: f32 = 296.0;
    pub const MIN_SIDEBAR_WIDTH: f32 = 220.0;
    pub const MAX_SIDEBAR_WIDTH: f32 = 480.0;

    pub const FONT_XS: f32 = 11.0;
    pub const FONT_SM: f32 = 12.0;
    pub const FONT_BASE: f32 = 13.0;
    pub const FONT_MD: f32 = 14.0;
    pub const FONT_LG: f32 = 16.0;

    pub const RADIUS_SM: f32 = 4.0;
    pub const RADIUS_MD: f32 = 6.0;
    pub const RADIUS_LG: f32 = 8.0;
}

impl ThemePalette {
    /// 默认米黄色主题预设：温润羊皮纸画布、柔和米黄侧栏与顶栏、深炭棕正文、克制细边框
    pub const fn warm_beige() -> Self {
        Self {
            id: ThemeId::WarmBeige,
            name: "米黄羊皮纸（默认）",

            bg_canvas: 0xFBF8EE,
            bg_topbar: 0xF2EAD6,
            bg_sidebar: 0xF5EFE0,
            bg_statusbar: 0xEFE6CE,
            bg_panel: 0xFFFDF7,
            bg_card: 0xFDF9ED,
            bg_card_hover: 0xF2E8CE,
            bg_card_active: 0xEBDDBB,
            bg_input: 0xFFFDF8,
            bg_track: 0xE7DCC0,
            bg_modal_backdrop: 0x262118,

            border_subtle: 0xE1D6B8,
            border_strong: 0xC4B288,

            text_primary: 0x252017,
            text_secondary: 0x5A503E,
            text_muted: 0x827660,
            text_on_accent: 0xFFFDF8,

            accent_primary: 0x1E6A9E,
            accent_emerald: 0x157A55,
            accent_amber: 0xA8600B,
            accent_rose: 0xBE2A46,
            accent_violet: 0x6A4CA8,

            font_ui: "Microsoft YaHei UI",
            font_mono: "Cascadia Mono",
        }
    }

    /// 可选副主题 1：Zed 暖灰浅色（中性低饱和暖灰，高 DPI 锐利细边框与清晰层级）
    pub const fn zed_warm_gray() -> Self {
        Self {
            id: ThemeId::ZedWarmGray,
            name: "Zed 暖灰浅色",

            bg_canvas: 0xF5F5F3,
            bg_topbar: 0xEAEAE6,
            bg_sidebar: 0xEFEFEC,
            bg_statusbar: 0xE6E6E2,
            bg_panel: 0xFFFFFF,
            bg_card: 0xFAFAF8,
            bg_card_hover: 0xEDEDEA,
            bg_card_active: 0xE2E3DF,
            bg_input: 0xFFFFFF,
            bg_track: 0xDFDFDA,
            bg_modal_backdrop: 0x1E2024,

            border_subtle: 0xDADAD4,
            border_strong: 0xB8B8B0,

            text_primary: 0x1E2228,
            text_secondary: 0x4E5560,
            text_muted: 0x737B87,
            text_on_accent: 0xFFFFFF,

            accent_primary: 0x1A65A3,
            accent_emerald: 0x147852,
            accent_amber: 0xA65D08,
            accent_rose: 0xBA2844,
            accent_violet: 0x6747A6,

            font_ui: "Microsoft YaHei UI",
            font_mono: "Cascadia Mono",
        }
    }

    /// 可选副主题 2：Zed 深色（高对比柔和暗灰蓝底色，夜间护眼且保持 WCAG 可读性）
    pub const fn zed_dark() -> Self {
        Self {
            id: ThemeId::ZedDark,
            name: "Zed 深色",

            bg_canvas: 0x1B1E23,
            bg_topbar: 0x16191E,
            bg_sidebar: 0x1E2228,
            bg_statusbar: 0x14171C,
            bg_panel: 0x22262E,
            bg_card: 0x262B34,
            bg_card_hover: 0x2F3542,
            bg_card_active: 0x353D4C,
            bg_input: 0x191D23,
            bg_track: 0x323947,
            bg_modal_backdrop: 0x0A0C0F,

            border_subtle: 0x313846,
            border_strong: 0x495367,

            text_primary: 0xEEF1F6,
            text_secondary: 0xB7C0CE,
            text_muted: 0x8A94A6,
            text_on_accent: 0x101318,

            accent_primary: 0x72B8F7,
            accent_emerald: 0x5AD99E,
            accent_amber: 0xF2B65A,
            accent_rose: 0xF68095,
            accent_violet: 0xBE9EF7,

            font_ui: "Microsoft YaHei UI",
            font_mono: "Cascadia Mono",
        }
    }

    pub const fn for_id(id: ThemeId) -> Self {
        match id {
            ThemeId::WarmBeige => Self::warm_beige(),
            ThemeId::ZedWarmGray => Self::zed_warm_gray(),
            ThemeId::ZedDark => Self::zed_dark(),
        }
    }

    pub const fn is_dark(&self) -> bool {
        self.id.is_dark()
    }
}

impl Default for ThemePalette {
    fn default() -> Self {
        Self::warm_beige()
    }
}

/// 将 24-bit RGB 十六进制色值与 8-bit 透明度转为 GPUI `Hsla`
pub fn color_alpha(hex: u32, alpha_byte: u8) -> Hsla {
    let packed = (hex << 8) | u32::from(alpha_byte);
    rgba(packed).into()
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

/// 按 WCAG 2.1 规范计算相对亮度（0.0 ~ 1.0）
pub fn relative_luminance(hex: u32) -> f64 {
    let r = ((hex >> 16) & 0xFF) as f64 / 255.0;
    let g = ((hex >> 8) & 0xFF) as f64 / 255.0;
    let b = (hex & 0xFF) as f64 / 255.0;
    let linearize = |c: f64| {
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linearize(r) + 0.7152 * linearize(g) + 0.0722 * linearize(b)
}

/// 计算前景色与背景色的 WCAG 对比度比值（1.0 ~ 21.0）
pub fn contrast_ratio(fg: u32, bg: u32) -> f64 {
    let l1 = relative_luminance(fg);
    let l2 = relative_luminance(bg);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warm_beige_palette_meets_high_readability_contrast() {
        assert_eq!(ThemeId::default(), ThemeId::WarmBeige);
        assert_eq!(ThemePalette::default().id, ThemeId::WarmBeige);

        for &id in ThemeId::all_presets() {
            let p = ThemePalette::for_id(id);
            for bg in [
                p.bg_canvas,
                p.bg_topbar,
                p.bg_sidebar,
                p.bg_statusbar,
                p.bg_panel,
                p.bg_card,
                p.bg_card_active,
            ] {
                let primary_ratio = contrast_ratio(p.text_primary, bg);
                assert!(
                    primary_ratio >= 7.0,
                    "主题 {} 主文字在背景 0x{bg:06X} 上的对比度应 >= 7.0，实际 {primary_ratio:.2}",
                    p.name
                );
                let secondary_ratio = contrast_ratio(p.text_secondary, bg);
                assert!(
                    secondary_ratio >= 4.5,
                    "主题 {} 次级文字在背景 0x{bg:06X} 上的对比度应 >= 4.5，实际 {secondary_ratio:.2}",
                    p.name
                );
            }

            for accent in [
                p.accent_primary,
                p.accent_emerald,
                p.accent_amber,
                p.accent_rose,
                p.accent_violet,
            ] {
                let ratio = contrast_ratio(accent, p.bg_panel);
                assert!(
                    ratio >= 4.5,
                    "主题 {} 语义强调色 0x{accent:06X} 在面板底上的对比度应 >= 4.5，实际 {ratio:.2}",
                    p.name
                );
            }
        }
    }
}
