//! 统一导航栈与命令面板/跨专题聚合检索 Tauri 薄转发命令。

use tauri::State;

use projects_mgr::navigation::NavigationTarget;
use projects_mgr::service::{
    NavMoveResultDto, NavStateDto, PaletteEntryDto, PaletteQueryReq, ShortcutEntryDto,
    navigation as nav_svc,
};

use crate::AppState;

fn map_err(err: impl std::fmt::Display) -> String {
    err.to_string()
}

#[tauri::command]
pub fn nav_push(state: State<'_, AppState>, target: NavigationTarget) -> NavStateDto {
    state.workspace.nav_push(target)
}

#[tauri::command]
pub fn nav_back(state: State<'_, AppState>) -> NavMoveResultDto {
    state.workspace.nav_back()
}

#[tauri::command]
pub fn nav_forward(state: State<'_, AppState>) -> NavMoveResultDto {
    state.workspace.nav_forward()
}

#[tauri::command]
pub fn nav_state(state: State<'_, AppState>) -> NavStateDto {
    state.workspace.nav_state()
}

#[tauri::command]
pub async fn palette_commands(
    state: State<'_, AppState>,
    req: PaletteQueryReq,
) -> Result<Vec<PaletteEntryDto>, String> {
    let svc = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || nav_svc::palette_commands(&svc, &req))
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn palette_cross_search(
    state: State<'_, AppState>,
    req: PaletteQueryReq,
) -> Result<Vec<PaletteEntryDto>, String> {
    let svc = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || nav_svc::palette_cross_search(&svc, &req))
        .await
        .map_err(map_err)
}

#[tauri::command]
pub fn shortcuts_list() -> Vec<ShortcutEntryDto> {
    nav_svc::list_shortcuts()
}
