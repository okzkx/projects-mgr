//! 多项目工作台 Tauri 薄转发命令：每条命令仅做参数转发与线程切换，绝不掺杂业务逻辑。

use tauri::State;

use projects_mgr::model::{ProjectSummary, ScannedProjectCandidate};
use projects_mgr::service::{
    AddProjectResultDto, BatchAddResultDto, BootstrapDto, GitCloneJobDto, GitCloneStartReq,
    ImportLegacyResultDto, RemoveProjectResultDto, StateSignatureDto, WorkspaceSnapshotDto,
};
use projects_mgr::storage::{LegacyImportPreview, SharedCacheStatsDto, UiLayoutState};

use crate::AppState;

fn map_err(err: impl std::fmt::Display) -> String {
    err.to_string()
}

#[tauri::command]
pub async fn workspace_bootstrap(state: State<'_, AppState>) -> Result<BootstrapDto, String> {
    let svc = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || svc.get_bootstrap())
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn workspace_list_projects(
    state: State<'_, AppState>,
) -> Result<WorkspaceSnapshotDto, String> {
    let svc = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || svc.list_projects())
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub fn workspace_state_signature(state: State<'_, AppState>) -> StateSignatureDto {
    state.workspace.get_state_signature()
}

#[tauri::command]
pub async fn workspace_probe_all(
    state: State<'_, AppState>,
    force: bool,
) -> Result<WorkspaceSnapshotDto, String> {
    let svc = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || svc.probe_all_projects(force))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn workspace_probe_one(
    state: State<'_, AppState>,
    path: String,
    force: bool,
) -> Result<ProjectSummary, String> {
    let svc = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || svc.probe_one_project(&path, force))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn workspace_add_project(
    state: State<'_, AppState>,
    path: String,
) -> Result<AddProjectResultDto, String> {
    let svc = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || svc.add_project(&path))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn workspace_add_projects_batch(
    state: State<'_, AppState>,
    paths: Vec<String>,
) -> Result<BatchAddResultDto, String> {
    let svc = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || svc.add_projects_batch(&paths))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn workspace_remove_project(
    state: State<'_, AppState>,
    path: String,
) -> Result<RemoveProjectResultDto, String> {
    let svc = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || svc.remove_project(&path))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn workspace_undo_remove_project(
    state: State<'_, AppState>,
) -> Result<WorkspaceSnapshotDto, String> {
    let svc = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || svc.undo_remove_project())
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn workspace_toggle_pin(
    state: State<'_, AppState>,
    path: String,
) -> Result<WorkspaceSnapshotDto, String> {
    let svc = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || svc.toggle_pin_project(&path))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn workspace_select_project(
    state: State<'_, AppState>,
    path: Option<String>,
) -> Result<WorkspaceSnapshotDto, String> {
    let svc = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || svc.select_project(path.as_deref()))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn workspace_update_note(
    state: State<'_, AppState>,
    path: String,
    note: Option<String>,
) -> Result<WorkspaceSnapshotDto, String> {
    let svc = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || svc.update_project_note(&path, note))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn workspace_scan_parent_dir(
    state: State<'_, AppState>,
    parent_dir: String,
) -> Result<Vec<ScannedProjectCandidate>, String> {
    let svc = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || svc.scan_parent_directory(&parent_dir))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn workspace_preview_legacy_import(
    state: State<'_, AppState>,
) -> Result<LegacyImportPreview, String> {
    let svc = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || svc.preview_legacy_import())
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn workspace_import_legacy_plugins(
    state: State<'_, AppState>,
) -> Result<ImportLegacyResultDto, String> {
    let svc = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || svc.import_legacy_plugins())
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub fn workspace_get_ui_state(state: State<'_, AppState>) -> UiLayoutState {
    state.workspace.get_ui_state()
}

#[tauri::command]
pub async fn workspace_save_ui_state(
    state: State<'_, AppState>,
    ui_state: UiLayoutState,
) -> Result<UiLayoutState, String> {
    let svc = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || svc.save_ui_state(ui_state))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn pm_cache_stats(state: State<'_, AppState>) -> Result<SharedCacheStatsDto, String> {
    let svc = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || svc.cache_stats())
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn pm_cache_clear(
    state: State<'_, AppState>,
    repo_path: Option<String>,
) -> Result<SharedCacheStatsDto, String> {
    let svc = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || svc.clear_cache(repo_path.as_deref()))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn workspace_clone_start(
    state: State<'_, AppState>,
    req: GitCloneStartReq,
) -> Result<GitCloneJobDto, String> {
    let svc = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || svc.clone_repo_start(&req))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn workspace_clone_status(
    state: State<'_, AppState>,
    job_id: String,
) -> Result<GitCloneJobDto, String> {
    let svc = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || svc.clone_repo_status(&job_id))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn workspace_clone_cancel(
    state: State<'_, AppState>,
    job_id: String,
) -> Result<GitCloneJobDto, String> {
    let svc = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || svc.clone_repo_cancel(&job_id))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}
