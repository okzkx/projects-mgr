//! projects-mgr Tauri v2 桌面程序入口：保留命令行 `--version`/`--self-check`/CLI 子命令无窗口模式与零黑框体验。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use projects_mgr::cli::{
    CliOptions, attach_parent_console_if_needed, execute_cli_command, format_self_check_report,
};
use projects_mgr::logging::{self, LogLevel};
use projects_mgr::storage::resolve_app_data_dir;

fn main() {
    let opts = CliOptions::parse_from(std::env::args());

    if opts.mcp_mode {
        if let Err(err) = projects_mgr::mcp::run_stdio_server(&opts) {
            eprintln!("projects-mgr --mcp 运行失败: {err:#}");
            std::process::exit(1);
        }
        return;
    }

    if opts.show_version || opts.self_check || opts.command.is_some() {
        attach_parent_console_if_needed();
    }

    if opts.show_version {
        println!("projects-mgr {}", env!("CARGO_PKG_VERSION"));
        return;
    }

    if let Some(ref cmd) = opts.command {
        match execute_cli_command(cmd, &opts, "projects-mgr") {
            Ok(out) => {
                println!("{out}");
                return;
            }
            Err(err) => {
                eprintln!("projects-mgr CLI 执行失败：{err:#}");
                std::process::exit(1);
            }
        }
    }

    let data_dir = resolve_app_data_dir(opts.state_dir.as_deref()).ok();
    logging::init_logging(data_dir.as_deref(), LogLevel::Info, true);

    if opts.self_check {
        println!("{}", format_self_check_report(&opts, data_dir.as_deref()));
        return;
    }

    projects_mgr_desktop_lib::run(opts);
}
