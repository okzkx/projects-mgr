//! projects-mgr 纯 Rust 无头入口（零 Tauri / 零 WebView2 依赖）：
//! - 无子命令或传入 `--mcp` 时作为标准 stdio JSON-RPC 2.0 MCP Server 启动（供 Antigravity 面板直连）
//! - 传入 `list` / `summary` / `steps` / `git` / `probe` / `help` / `--self-check` 时作为纯 CLI 直接输出并退出

use std::process::ExitCode;

use projects_mgr::cli::{CliOptions, execute_cli_command, format_self_check_report};
use projects_mgr::mcp::run_stdio_server;
use projects_mgr::storage::{configure_process_shared_cache_dir, resolve_app_data_dir};

fn main() -> ExitCode {
    let mut opts = CliOptions::parse_from(std::env::args());
    if opts.cache_dir.is_some() {
        configure_process_shared_cache_dir(opts.cache_dir.clone());
    }

    if opts.show_version {
        println!("projects-mgr-mcp {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }

    if opts.self_check {
        let data_dir = resolve_app_data_dir(opts.state_dir.as_deref()).ok();
        println!("{}", format_self_check_report(&opts, data_dir.as_deref()));
        return ExitCode::SUCCESS;
    }

    if let Some(ref cmd) = opts.command {
        match execute_cli_command(cmd, &opts, "projects-mgr-mcp") {
            Ok(out) => {
                println!("{out}");
                return ExitCode::SUCCESS;
            }
            Err(err) => {
                eprintln!("projects-mgr-mcp CLI 执行失败：{err:#}");
                return ExitCode::FAILURE;
            }
        }
    }

    opts.mcp_mode = true;
    if let Err(err) = run_stdio_server(&opts) {
        eprintln!("projects-mgr-mcp 启动或运行失败：{err:#}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
