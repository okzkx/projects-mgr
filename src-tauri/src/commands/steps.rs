//! 开发步骤专题 Tauri 薄转发命令：仅做参数转发与阻塞线程池切换，零业务逻辑耦合。

use projects_mgr::service::{
    StepsDocReadDto, StepsDocReadReq, StepsLocalAssetReq, StepsSignatureDto, StepsWorkspaceDto,
    StepsWorkspaceReq, steps as steps_svc,
};

fn map_err(err: impl std::fmt::Display) -> String {
    err.to_string()
}

#[tauri::command]
pub async fn steps_load_workspace(req: StepsWorkspaceReq) -> Result<StepsWorkspaceDto, String> {
    tauri::async_runtime::spawn_blocking(move || steps_svc::steps_load_workspace(&req))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn steps_get_signature(repo_path: String) -> Result<StepsSignatureDto, String> {
    tauri::async_runtime::spawn_blocking(move || steps_svc::steps_get_signature(&repo_path))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn steps_read_doc(req: StepsDocReadReq) -> Result<StepsDocReadDto, String> {
    tauri::async_runtime::spawn_blocking(move || steps_svc::steps_read_doc(&req))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn steps_read_local_asset(req: StepsLocalAssetReq) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || steps_svc::steps_read_local_asset(&req))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}
