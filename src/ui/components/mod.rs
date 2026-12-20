//! 可复用 GPUI 桌面公共组件：中文 IME 输入框、虚拟滚动列表、分割线拖拽、Toast 轻提示与二次确认弹窗。

pub mod confirm_dialog;
pub mod splitter;
pub mod text_input;
pub mod toast;
pub mod virtual_list;

pub use confirm_dialog::{ConfirmAction, ConfirmDialogState, render_confirm_dialog};
pub use splitter::{clamp_sidebar_width, render_vertical_splitter};
pub use text_input::{TextInput, TextInputEvent, bind_input_keys};
pub use toast::{ToastAction, ToastItem, ToastKind, render_toast_stack};
pub use virtual_list::virtual_list;
