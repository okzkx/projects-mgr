//! GPUI 桌面工作台界面模块：默认米黄色主题色板、公共视觉原语、多项目侧栏与四区主视图。

pub mod add_project_modal;
pub mod app_view;
pub mod sidebar;
pub mod statusbar;
pub mod theme;
pub mod topbar;
pub mod workspace_placeholder;

pub use app_view::{ProjectsMgrApp, bind_app_keys};
pub use theme::{ThemeId, ThemePalette, badge_pill, color_alpha, color_dot, micro_bar};
