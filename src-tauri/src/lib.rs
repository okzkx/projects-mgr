//! Tauri v2 桌面壳库入口：组装纯 Rust 业务服务、注册薄转发命令、恢复多屏安全窗口边界并桥接文件监听事件。

mod commands;

use std::sync::Arc;

use tauri::{Emitter, LogicalPosition, LogicalSize, Manager, WindowEvent};

use projects_mgr::cli::CliOptions;
use projects_mgr::logging;
use projects_mgr::service::{ServiceEvent, WorkspaceService};
use projects_mgr::storage::{
    DisplayRect, clamp_ui_zoom, configure_process_shared_cache_dir, sanitize_window_bounds,
};

#[tauri::command]
fn set_ui_zoom(app: tauri::AppHandle, zoom: f64) -> Result<f64, String> {
    let clamped = clamp_ui_zoom(zoom);
    if let Some(win) = app.get_webview_window("main") {
        win.set_zoom(clamped)
            .map_err(|e| format!("设置原生界面缩放失败：{e}"))?;
    }
    Ok(clamped)
}

#[tauri::command]
fn force_close_window(app: tauri::AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("main") {
        win.destroy()
            .map_err(|e| format!("关闭窗口失败：{e}"))?;
    }
    Ok(())
}

pub struct AppState {
    pub workspace: WorkspaceService,
}

pub fn run(opts: CliOptions) {
    if opts.cache_dir.is_some() {
        configure_process_shared_cache_dir(opts.cache_dir.clone());
    }
    let workspace = WorkspaceService::new(opts).expect("初始化 projects-mgr 业务服务失败");
    let workspace_for_setup = workspace.clone();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState { workspace })
        .setup(move |app| {
            let handle = app.handle().clone();
            workspace_for_setup.set_event_listener(Arc::new(move |ev: ServiceEvent| {
                match &ev {
                    ServiceEvent::ProjectUpdated { .. } => {
                        if let Err(err) = handle.emit("pm://project-updated", &ev) {
                            logging::warn("tauri", format!("推送项目更新事件失败: {err}"));
                        }
                    }
                    ServiceEvent::AiStream { .. } => {
                        if let Err(err) = handle.emit("pm://ai-stream", &ev) {
                            logging::warn("tauri", format!("推送 AI 流式事件失败: {err}"));
                        }
                    }
                }
            }));

            if let Some(window) = app.get_webview_window("main") {
                restore_window_bounds(&window, &workspace_for_setup);
                let _ = window.show();

                let svc_for_events = workspace_for_setup.clone();
                let win_for_events = window.clone();
                window.on_window_event(move |event| {
                    if matches!(
                        event,
                        WindowEvent::CloseRequested { .. }
                            | WindowEvent::Destroyed
                            | WindowEvent::Moved(_)
                            | WindowEvent::Resized(_)
                    ) {
                        persist_window_bounds(&win_for_events, &svc_for_events);
                    }
                });
            }

            logging::info("tauri", "projects-mgr Tauri 桌面工作台就绪");
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            set_ui_zoom,
            force_close_window,
            commands::workspace::workspace_bootstrap,
            commands::workspace::workspace_list_projects,
            commands::workspace::workspace_state_signature,
            commands::workspace::workspace_probe_all,
            commands::workspace::workspace_probe_one,
            commands::workspace::workspace_add_project,
            commands::workspace::workspace_add_projects_batch,
            commands::workspace::workspace_remove_project,
            commands::workspace::workspace_undo_remove_project,
            commands::workspace::workspace_toggle_pin,
            commands::workspace::workspace_select_project,
            commands::workspace::workspace_update_note,
            commands::workspace::workspace_scan_parent_dir,
            commands::workspace::workspace_preview_legacy_import,
            commands::workspace::workspace_import_legacy_plugins,
            commands::workspace::workspace_get_ui_state,
            commands::workspace::workspace_save_ui_state,
            commands::workspace::pm_cache_stats,
            commands::workspace::pm_cache_clear,
            commands::workspace::workspace_clone_start,
            commands::workspace::workspace_clone_status,
            commands::workspace::workspace_clone_cancel,
            commands::git::git_load_bundle,
            commands::git::git_get_repo_state,
            commands::git::git_get_working_status,
            commands::git::git_get_working_diff,
            commands::git::git_stage,
            commands::git::git_unstage,
            commands::git::git_discard,
            commands::git::git_commit,
            commands::git::git_get_history,
            commands::git::git_get_commit_detail,
            commands::git::git_get_commit_file_diff,
            commands::git::git_checkout_branch,
            commands::git::git_create_branch,
            commands::git::git_delete_branch,
            commands::git::git_stash_action,
            commands::git::git_fetch_repo,
            commands::git::git_fetch_all_repos,
            commands::git::git_pull_branch,
            commands::git::git_pull_all_repos,
            commands::git::git_push_branch,
            commands::git::git_push_all_repos,
            commands::git::git_preview_merge_chain,
            commands::git::git_execute_merge_chain,
            commands::git::git_auto_commit_status,
            commands::git::git_auto_commit_start,
            commands::git::git_auto_commit_cancel,
            commands::git::git_auto_commit_dismiss,
            commands::steps::steps_load_workspace,
            commands::steps::steps_get_signature,
            commands::steps::steps_read_doc,
            commands::steps::steps_read_local_asset,
            commands::files::files_list_dir,
            commands::files::files_get_git_badges,
            commands::files::files_read_file,
            commands::files::files_save_file,
            commands::files::files_create_entry,
            commands::files::files_rename_entry,
            commands::files::files_open_in_explorer,
            commands::files::files_reveal_in_explorer,
            commands::files::files_open_in_terminal,
            commands::files::files_fuzzy_search,
            commands::files::files_content_search,
            commands::files::files_resolve_code_location,
            commands::navigation::nav_push,
            commands::navigation::nav_back,
            commands::navigation::nav_forward,
            commands::navigation::nav_state,
            commands::navigation::palette_commands,
            commands::navigation::palette_cross_search,
            commands::navigation::shortcuts_list,
            commands::skills::skills_scan,
            commands::skills::skills_preflight,
            commands::skills::skills_install_one,
            commands::skills::skills_install_all_missing,
            commands::skills::skills_preview_update,
            commands::skills::skills_apply_update,
            commands::skills::skills_rollback,
            commands::skills::skills_create_custom,
            commands::ai::ai_get_overview,
            commands::ai::ai_save_profile,
            commands::ai::ai_delete_profile,
            commands::ai::ai_set_default_profile,
            commands::ai::ai_set_profile_secret,
            commands::ai::ai_probe_profile,
            commands::ai::ai_start_workflow,
            commands::ai::ai_cancel_run,
            commands::ai::ai_parse_commit_message,
            commands::ai::ai_chat_load,
            commands::ai::ai_chat_new_session,
            commands::ai::ai_chat_select_session,
            commands::ai::ai_chat_clear_session,
            commands::ai::ai_chat_send,
            commands::ai::ai_extract_reply_links,
        ])
        .run(tauri::generate_context!())
        .expect("运行 projects-mgr Tauri 应用失败");
}

fn restore_window_bounds(window: &tauri::WebviewWindow, svc: &WorkspaceService) {
    let saved = svc.get_ui_state();
    let displays: Vec<DisplayRect> = window
        .available_monitors()
        .unwrap_or_default()
        .into_iter()
        .map(|m| {
            let scale = m.scale_factor().max(0.5);
            let pos = m.position();
            let size = m.size();
            DisplayRect {
                x: (pos.x as f64 / scale) as f32,
                y: (pos.y as f64 / scale) as f32,
                width: (size.width as f64 / scale) as f32,
                height: (size.height as f64 / scale) as f32,
            }
        })
        .collect();

    let safe = sanitize_window_bounds(&saved, &displays);
    let _ = window.set_size(LogicalSize::new(f64::from(safe.width), f64::from(safe.height)));
    let _ = window.set_position(LogicalPosition::new(f64::from(safe.x), f64::from(safe.y)));
    if saved.maximized {
        let _ = window.maximize();
    }
    let clamped_zoom = clamp_ui_zoom(saved.ui_zoom);
    if (clamped_zoom - 1.0).abs() > f64::EPSILON {
        let _ = window.set_zoom(clamped_zoom);
    }
}

fn persist_window_bounds(window: &tauri::WebviewWindow, svc: &WorkspaceService) {
    let is_minimized = window.is_minimized().unwrap_or(false);
    if is_minimized {
        return;
    }
    let scale = window.scale_factor().unwrap_or(1.0).max(0.5);
    let maximized = window.is_maximized().unwrap_or(false);
    let mut ui = svc.get_ui_state();
    ui.maximized = maximized;
    if !maximized {
        if let Ok(pos) = window.outer_position() {
            ui.window_x = Some((pos.x as f64 / scale) as f32);
            ui.window_y = Some((pos.y as f64 / scale) as f32);
        }
        if let Ok(size) = window.inner_size() {
            let w = (size.width as f64 / scale) as f32;
            let h = (size.height as f64 / scale) as f32;
            if w >= 400.0 && h >= 300.0 {
                ui.window_width = w;
                ui.window_height = h;
            }
        }
    }
    let _ = svc.save_ui_state(ui);
}
