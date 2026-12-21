//! 主题色板定义、布局尺寸常量与 WCAG 2.1 对比度计算（纯 Rust 领域模型，零界面框架依赖）。

use serde::{Deserialize, Serialize};

/// 主题标识（默认清爽浅色对齐 agy-* 视觉，内置深色与米黄羊皮纸，向下兼容旧版 ui_state.json 键名）
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeId {
    #[default]
    #[serde(alias = "zed_warm_gray")]
    Light,
    #[serde(alias = "zed_dark")]
    Dark,
    WarmBeige,
}

impl ThemeId {
    pub const fn all_presets() -> &'static [Self] {
        &[Self::Light, Self::Dark, Self::WarmBeige]
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            Self::Light => "暖纸浅色（默认）",
            Self::Dark => "深色",
            Self::WarmBeige => "米黄羊皮纸",
        }
    }

    pub const fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }
}

/// 统一桌面主题色板（纯 RGB 数值，供主题可读性校验与多宿主复用）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemePalette {
    pub id: ThemeId,
    pub name: &'static str,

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

    pub border_subtle: u32,
    pub border_strong: u32,

    pub text_primary: u32,
    pub text_secondary: u32,
    pub text_muted: u32,
    pub text_on_accent: u32,

    pub accent_primary: u32,
    pub accent_emerald: u32,
    pub accent_amber: u32,
    pub accent_rose: u32,
    pub accent_violet: u32,

    pub font_ui: &'static str,
    pub font_mono: &'static str,
}

/// 紧凑布局尺寸与间距规范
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
    /// 默认暖纸浮卡浅色（暖米画布 + 象牙白浮卡 + 深墨蓝主色，对齐用户级 Tauri UI 基线）
    pub const fn light() -> Self {
        Self {
            id: ThemeId::Light,
            name: "暖纸浅色（默认）",

            bg_canvas: 0xF8F4D8,
            bg_topbar: 0xEFE9CA,
            bg_sidebar: 0xF4EFD2,
            bg_statusbar: 0xEFE9CA,
            bg_panel: 0xFCFCF3,
            bg_card: 0xFCFCF3,
            bg_card_hover: 0xF4F0D8,
            bg_card_active: 0xE6E9E0,
            bg_input: 0xFCFCF3,
            bg_track: 0xDDD6B8,
            bg_modal_backdrop: 0x2A2412,

            border_subtle: 0xEAE4CA,
            border_strong: 0xDDD6B8,

            text_primary: 0x2C2A24,
            text_secondary: 0x5A574D,
            text_muted: 0x7F7B6E,
            text_on_accent: 0xFCFCF3,

            accent_primary: 0x1B568E,
            accent_emerald: 0x16794F,
            accent_amber: 0xA6520A,
            accent_rose: 0xC23030,
            accent_violet: 0x6D47A8,

            font_ui: "Inter Variable",
            font_mono: "JetBrains Mono Variable",
        }
    }

    /// 深色预设（对齐 agy-* 暗灰蓝底色与高可读语义色）
    pub const fn dark() -> Self {
        Self {
            id: ThemeId::Dark,
            name: "深色",

            bg_canvas: 0x131519,
            bg_topbar: 0x181B21,
            bg_sidebar: 0x1A1D23,
            bg_statusbar: 0x16191F,
            bg_panel: 0x1A1D23,
            bg_card: 0x20242C,
            bg_card_hover: 0x282D37,
            bg_card_active: 0x2E3645,
            bg_input: 0x15181E,
            bg_track: 0x2B303B,
            bg_modal_backdrop: 0x050608,

            border_subtle: 0x232731,
            border_strong: 0x3A4150,

            text_primary: 0xE8EBF0,
            text_secondary: 0xA5AEBD,
            text_muted: 0x7C8697,
            text_on_accent: 0x0F1218,

            accent_primary: 0x60A5FA,
            accent_emerald: 0x34D399,
            accent_amber: 0xFBBF24,
            accent_rose: 0xFB7185,
            accent_violet: 0xB898FA,

            font_ui: "Segoe UI Variable",
            font_mono: "Cascadia Code",
        }
    }

    /// 米黄羊皮纸预设（延续 Zed 暖米黄高对比护眼体系）
    pub const fn warm_beige() -> Self {
        Self {
            id: ThemeId::WarmBeige,
            name: "米黄羊皮纸",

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

            font_ui: "Segoe UI Variable",
            font_mono: "Cascadia Code",
        }
    }

    pub const fn for_id(id: ThemeId) -> Self {
        match id {
            ThemeId::Light => Self::light(),
            ThemeId::Dark => Self::dark(),
            ThemeId::WarmBeige => Self::warm_beige(),
        }
    }

    pub const fn is_dark(&self) -> bool {
        self.id.is_dark()
    }
}

impl Default for ThemePalette {
    fn default() -> Self {
        Self::light()
    }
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
    fn all_three_themes_meet_wcag_contrast_and_legacy_serde_aliases() {
        assert_eq!(ThemeId::default(), ThemeId::Light);
        assert_eq!(ThemePalette::default().id, ThemeId::Light);

        // 向下兼容 GPUI 版 ui_state.json 主题名
        let legacy_gray: ThemeId = serde_json::from_str("\"zed_warm_gray\"").unwrap();
        let legacy_dark: ThemeId = serde_json::from_str("\"zed_dark\"").unwrap();
        let legacy_beige: ThemeId = serde_json::from_str("\"warm_beige\"").unwrap();
        assert_eq!(legacy_gray, ThemeId::Light);
        assert_eq!(legacy_dark, ThemeId::Dark);
        assert_eq!(legacy_beige, ThemeId::WarmBeige);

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
