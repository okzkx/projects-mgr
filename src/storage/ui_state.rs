//! 窗口布局与界面状态持久化：原子读写 `ui_state.json` 并校验多屏边界，防止副屏拔掉后窗口落在屏幕外。

use std::path::{Path, PathBuf};

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::model::{ActiveTopic, SidebarSort, ThemeId, metrics};
use crate::storage::atomic::{atomic_write_json, read_json_with_recovery};

pub const UI_STATE_FILE_NAME: &str = "ui_state.json";
pub const DEFAULT_WINDOW_WIDTH: f32 = 1320.0;
pub const DEFAULT_WINDOW_HEIGHT: f32 = 820.0;
pub const MIN_WINDOW_WIDTH: f32 = 880.0;
pub const MIN_WINDOW_HEIGHT: f32 = 560.0;
pub const DEFAULT_UI_ZOOM: f64 = 1.0;
pub const MIN_UI_ZOOM: f64 = 0.8;
pub const MAX_UI_ZOOM: f64 = 1.5;

/// 将桌面原生 WebView 缩放系数安全钳位在 `[0.8, 1.5]` 并保留两位小数（非法浮点回退 `1.0`）
pub fn clamp_ui_zoom(zoom: f64) -> f64 {
    if !zoom.is_finite() {
        return DEFAULT_UI_ZOOM;
    }
    (zoom.clamp(MIN_UI_ZOOM, MAX_UI_ZOOM) * 100.0).round() / 100.0
}

/// 持久化于 `%LOCALAPPDATA%\projects-mgr\ui_state.json` 的界面布局记忆
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiLayoutState {
    #[serde(default)]
    pub window_x: Option<f32>,
    #[serde(default)]
    pub window_y: Option<f32>,
    #[serde(default = "default_window_width")]
    pub window_width: f32,
    #[serde(default = "default_window_height")]
    pub window_height: f32,
    #[serde(default)]
    pub maximized: bool,
    #[serde(default)]
    pub sidebar_collapsed: bool,
    #[serde(default = "default_sidebar_width")]
    pub sidebar_width: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_selected_project: Option<String>,
    #[serde(default)]
    pub active_topic: ActiveTopic,
    #[serde(default)]
    pub chat_drawer_open: bool,
    #[serde(default = "default_chat_drawer_width")]
    pub chat_drawer_width: f32,
    #[serde(default)]
    pub theme_id: ThemeId,
    #[serde(default = "default_ui_zoom")]
    pub ui_zoom: f64,
    #[serde(default)]
    pub sidebar_sort: SidebarSort,
}

fn default_window_width() -> f32 {
    DEFAULT_WINDOW_WIDTH
}

fn default_window_height() -> f32 {
    DEFAULT_WINDOW_HEIGHT
}

fn default_sidebar_width() -> f32 {
    metrics::DEFAULT_SIDEBAR_WIDTH
}

fn default_chat_drawer_width() -> f32 {
    360.0
}

fn default_ui_zoom() -> f64 {
    DEFAULT_UI_ZOOM
}

impl Default for UiLayoutState {
    fn default() -> Self {
        Self {
            window_x: None,
            window_y: None,
            window_width: DEFAULT_WINDOW_WIDTH,
            window_height: DEFAULT_WINDOW_HEIGHT,
            maximized: false,
            sidebar_collapsed: false,
            sidebar_width: metrics::DEFAULT_SIDEBAR_WIDTH,
            last_selected_project: None,
            active_topic: ActiveTopic::default(),
            chat_drawer_open: false,
            chat_drawer_width: default_chat_drawer_width(),
            theme_id: ThemeId::Light,
            ui_zoom: DEFAULT_UI_ZOOM,
            sidebar_sort: SidebarSort::Default,
        }
    }
}

/// 单个显示器的可见矩形区域（逻辑像素）
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DisplayRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl DisplayRect {
    pub fn right(self) -> f32 {
        self.x + self.width
    }

    pub fn bottom(self) -> f32 {
        self.y + self.height
    }

    pub fn contains_point(self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.right() && py >= self.y && py <= self.bottom()
    }
}

/// 经边界兜底校验后的安全窗口位置与尺寸
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub centered_fallback: bool,
}

/// 根据当前真实连接的显示器列表校验保存的窗口坐标与尺寸，副屏断开或越界时回退主屏居中
pub fn sanitize_window_bounds(saved: &UiLayoutState, displays: &[DisplayRect]) -> WindowRect {
    let raw_w = if saved.window_width.is_finite() {
        saved.window_width
    } else {
        DEFAULT_WINDOW_WIDTH
    };
    let raw_h = if saved.window_height.is_finite() {
        saved.window_height
    } else {
        DEFAULT_WINDOW_HEIGHT
    };

    let Some(primary) = displays.first().copied() else {
        let w = raw_w.clamp(MIN_WINDOW_WIDTH, 2560.0);
        let h = raw_h.clamp(MIN_WINDOW_HEIGHT, 1600.0);
        return WindowRect {
            x: 80.0,
            y: 60.0,
            width: w,
            height: h,
            centered_fallback: true,
        };
    };

    if let (Some(sx), Some(sy)) = (saved.window_x, saved.window_y)
        && sx.is_finite()
        && sy.is_finite()
    {
        // 用标题栏中点判定窗口是否落在任一当前在线显示器内
        let anchor_x = sx + raw_w.clamp(MIN_WINDOW_WIDTH, 3840.0) * 0.5;
        let anchor_y = sy + 24.0;
        if let Some(matched) = displays
            .iter()
            .copied()
            .find(|d| d.contains_point(anchor_x, anchor_y))
        {
            let max_w = matched.width.max(MIN_WINDOW_WIDTH);
            let max_h = matched.height.max(MIN_WINDOW_HEIGHT);
            let w = raw_w.clamp(MIN_WINDOW_WIDTH.min(matched.width), max_w);
            let h = raw_h.clamp(MIN_WINDOW_HEIGHT.min(matched.height), max_h);
            let max_x = (matched.right() - w).max(matched.x);
            let max_y = (matched.bottom() - h).max(matched.y);
            let x = sx.clamp(matched.x, max_x);
            let y = sy.clamp(matched.y, max_y);
            return WindowRect {
                x,
                y,
                width: w,
                height: h,
                centered_fallback: false,
            };
        }
    }

    // 首次启动或原副屏已拔掉：安全回退主屏居中
    let w = raw_w
        .clamp(MIN_WINDOW_WIDTH.min(primary.width), primary.width.max(MIN_WINDOW_WIDTH))
        .min(primary.width);
    let h = raw_h
        .clamp(MIN_WINDOW_HEIGHT.min(primary.height), primary.height.max(MIN_WINDOW_HEIGHT))
        .min(primary.height);
    let x = primary.x + ((primary.width - w) * 0.5).max(0.0);
    let y = primary.y + ((primary.height - h) * 0.5).max(0.0);
    WindowRect {
        x,
        y,
        width: w,
        height: h,
        centered_fallback: true,
    }
}

/// 界面布局状态持久化读写器
#[derive(Debug, Clone)]
pub struct UiStateStore {
    file_path: PathBuf,
}

impl UiStateStore {
    pub fn in_data_dir(data_dir: &Path) -> Self {
        Self {
            file_path: data_dir.join(UI_STATE_FILE_NAME),
        }
    }

    pub fn file_path(&self) -> &Path {
        &self.file_path
    }

    pub fn load(&self) -> UiLayoutState {
        let mut state: UiLayoutState = read_json_with_recovery(&self.file_path);
        state.sidebar_width = state
            .sidebar_width
            .clamp(metrics::MIN_SIDEBAR_WIDTH, metrics::MAX_SIDEBAR_WIDTH);
        state.ui_zoom = clamp_ui_zoom(state.ui_zoom);
        state
    }

    pub fn save(&self, state: &UiLayoutState) -> Result<()> {
        atomic_write_json(&self.file_path, state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn preserves_valid_position_across_multi_monitor_setup() {
        let displays = [
            DisplayRect {
                x: 0.0,
                y: 0.0,
                width: 1920.0,
                height: 1080.0,
            },
            DisplayRect {
                x: 1920.0,
                y: 0.0,
                width: 2560.0,
                height: 1440.0,
            },
        ];
        let saved = UiLayoutState {
            window_x: Some(2100.0),
            window_y: Some(120.0),
            window_width: 1400.0,
            window_height: 900.0,
            ..Default::default()
        };

        let rect = sanitize_window_bounds(&saved, &displays);
        assert!(!rect.centered_fallback);
        assert_eq!(rect.x, 2100.0);
        assert_eq!(rect.y, 120.0);
        assert_eq!(rect.width, 1400.0);
        assert_eq!(rect.height, 900.0);
    }

    #[test]
    fn falls_back_to_primary_center_when_secondary_monitor_disconnected() {
        let displays = [DisplayRect {
            x: 0.0,
            y: 0.0,
            width: 1920.0,
            height: 1080.0,
        }];
        let saved = UiLayoutState {
            window_x: Some(2600.0),
            window_y: Some(180.0),
            window_width: 1320.0,
            window_height: 820.0,
            ..Default::default()
        };

        let rect = sanitize_window_bounds(&saved, &displays);
        assert!(rect.centered_fallback);
        assert_eq!(rect.x, 300.0);
        assert_eq!(rect.y, 130.0);
        assert_eq!(rect.width, 1320.0);
        assert_eq!(rect.height, 820.0);
    }

    #[test]
    fn clamps_tiny_and_oversized_dimensions_and_handles_empty_displays() {
        let displays = [DisplayRect {
            x: 0.0,
            y: 0.0,
            width: 1280.0,
            height: 720.0,
        }];
        let huge = UiLayoutState {
            window_x: Some(10.0),
            window_y: Some(10.0),
            window_width: 4000.0,
            window_height: 3000.0,
            ..Default::default()
        };
        let rect = sanitize_window_bounds(&huge, &displays);
        assert_eq!(rect.width, 1280.0);
        assert_eq!(rect.height, 720.0);

        let tiny = UiLayoutState {
            window_x: None,
            window_y: None,
            window_width: 120.0,
            window_height: 100.0,
            ..Default::default()
        };
        let fallback = sanitize_window_bounds(&tiny, &[]);
        assert!(fallback.centered_fallback);
        assert_eq!(fallback.width, MIN_WINDOW_WIDTH);
        assert_eq!(fallback.height, MIN_WINDOW_HEIGHT);
    }

    #[test]
    fn atomic_saves_and_reloads_ui_layout_state() {
        let tmp = TempDir::new().unwrap();
        let store = UiStateStore::in_data_dir(tmp.path());
        let state = UiLayoutState {
            window_x: Some(140.0),
            window_y: Some(90.0),
            window_width: 1440.0,
            window_height: 860.0,
            maximized: false,
            sidebar_collapsed: true,
            sidebar_width: 340.0,
            last_selected_project: Some(r"D:\Workspace\GithubSelf\projects-mgr".to_string()),
            active_topic: ActiveTopic::Git,
            chat_drawer_open: true,
            chat_drawer_width: 400.0,
            theme_id: ThemeId::CleanWhite,
            ui_zoom: 1.2,
            sidebar_sort: SidebarSort::LatestGitCommit,
        };
        store.save(&state).unwrap();

        let reloaded = store.load();
        assert_eq!(reloaded, state);
        assert_eq!(reloaded.sidebar_sort, SidebarSort::LatestGitCommit);
    }

    #[test]
    fn defaults_and_clamps_ui_zoom_for_legacy_and_extreme_values() {
        assert_eq!(clamp_ui_zoom(f64::NAN), DEFAULT_UI_ZOOM);
        assert_eq!(clamp_ui_zoom(f64::INFINITY), DEFAULT_UI_ZOOM);
        assert_eq!(clamp_ui_zoom(0.2), MIN_UI_ZOOM);
        assert_eq!(clamp_ui_zoom(2.8), MAX_UI_ZOOM);
        assert_eq!(clamp_ui_zoom(1.246), 1.25);

        let tmp = TempDir::new().unwrap();
        let store = UiStateStore::in_data_dir(tmp.path());
        std::fs::write(
            store.file_path(),
            r#"{"window_width":1320.0,"window_height":820.0,"theme_id":"light"}"#,
        )
        .unwrap();
        let legacy = store.load();
        assert_eq!(legacy.ui_zoom, DEFAULT_UI_ZOOM);
        assert_eq!(legacy.sidebar_sort, SidebarSort::Default);

        std::fs::write(store.file_path(), r#"{"ui_zoom":3.5}"#).unwrap();
        assert_eq!(store.load().ui_zoom, MAX_UI_ZOOM);

        std::fs::write(store.file_path(), r#"{"ui_zoom":0.3}"#).unwrap();
        assert_eq!(store.load().ui_zoom, MIN_UI_ZOOM);
    }
}
