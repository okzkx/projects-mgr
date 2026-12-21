//! projects-mgr 纯 Rust 无头 stdio MCP Server 独立轻量入口（零 Tauri / 零 WebView2 依赖）。

use std::process::ExitCode;

use projects_mgr::cli::CliOptions;
use projects_mgr::mcp::run_stdio_server;

fn main() -> ExitCode {
    let mut opts = CliOptions::parse_from(std::env::args());
    opts.mcp_mode = true;

    if opts.show_version {
        println!("projects-mgr-mcp {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }

    if let Err(err) = run_stdio_server(&opts) {
        eprintln!("projects-mgr-mcp 启动或运行失败：{err:#}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
