//! projects-mgr 桌面程序入口：初始化日志与数据目录，支持命令行自检与 GPUI 桌面窗口启动。

use gpui::{App, Bounds, TitlebarOptions, WindowBounds, WindowOptions, prelude::*, px, size};
use gpui_platform::application;

use projects_mgr::cli::CliOptions;
use projects_mgr::logging::{self, LogLevel};
use projects_mgr::monitor::MonitorEngine;
use projects_mgr::storage::resolve_app_data_dir;
use projects_mgr::ui::{ProjectsMgrApp, bind_app_keys, bind_input_keys};

fn main() {
    let opts = CliOptions::parse_from(std::env::args());

    if opts.show_version {
        println!("projects-mgr {}", env!("CARGO_PKG_VERSION"));
        return;
    }

    let data_dir = resolve_app_data_dir(opts.state_dir.as_deref()).ok();
    logging::init_logging(data_dir.as_deref(), LogLevel::Info, true);
    logging::info("main", "projects-mgr 启动");

    if opts.self_check {
        let engine = MonitorEngine::new();
        let cwd = std::env::current_dir().unwrap_or_default();
        let probe = engine.probe_one(&cwd.to_string_lossy(), true);
        println!("projects-mgr self-check OK");
        println!("version: {}", env!("CARGO_PKG_VERSION"));
        println!(
            "data_dir: {}",
            data_dir
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "<unavailable>".to_string())
        );
        println!(
            "cwd: {} (exists={}, git={}, branch={}, dirty={}, has_steps_dir={}, steps={}/{}, segments={}/{})",
            probe.path,
            probe.exists,
            probe.git.is_repo,
            probe.git.display_branch(),
            probe.git.total_dirty(),
            probe.steps.has_steps_dir,
            probe.steps.completed_steps,
            probe.steps.total_steps,
            probe.steps.completed_segments,
            probe.steps.total_segments,
        );
        return;
    }

    let state_dir_for_ui = opts.state_dir.clone();
    let target_dir_for_ui = opts.target_dir.clone();
    let topic_for_ui = opts.initial_topic;

    application().run(move |cx: &mut App| {
        bind_input_keys(cx);
        bind_app_keys(cx);

        cx.on_window_closed(|cx, _window_id| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        let bounds = Bounds::centered(None, size(px(1320.0), px(820.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("projects-mgr · 项目管理器".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            move |_, cx| {
                cx.new(|cx| {
                    ProjectsMgrApp::new(
                        state_dir_for_ui.clone(),
                        target_dir_for_ui.clone(),
                        topic_for_ui,
                        cx,
                    )
                })
            },
        )
        .detach_and_log_err(cx);

        cx.activate(true);
    });
}
