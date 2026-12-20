//! GPUI 桌面工作台界面模块：默认米黄色主题色板、公共组件、多项目侧栏与四区主视图。

pub mod add_project_modal;
pub mod ai_chat_drawer;
pub mod app_view;
pub mod command_palette;
pub mod components;
pub mod files_pane;
pub mod git_pane;
pub mod overview_pane;
pub mod preview;
pub mod settings_modal;
pub mod shortcuts;
pub mod sidebar;
pub mod skills_center;
pub mod statusbar;
pub mod steps_pane;
pub mod theme;
pub mod topbar;
pub mod workspace_placeholder;

pub use app_view::{ProjectsMgrApp, bind_app_keys};
pub use components::bind_input_keys;
pub use theme::{ThemeId, ThemePalette, badge_pill, color_alpha, color_dot, micro_bar};
