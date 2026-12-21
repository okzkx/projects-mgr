//! 纯 Rust 无头 SEP-1865 stdio MCP Server（零 `tauri::` 与 GPUI 耦合，100% 复用 `crate::service`）。

pub mod protocol;
pub mod server;
pub mod tools;

pub use protocol::{
    APP_RESOURCE_MIME, APP_RESOURCE_URI, JsonRpcError, JsonRpcRequest, JsonRpcResponse,
    MAX_APP_HTML_BYTES, McpServerConfig, resolve_and_read_app_html,
};
pub use server::{run_stdio_server, serve_stdio_loop};
