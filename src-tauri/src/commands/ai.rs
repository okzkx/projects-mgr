//! AI 多通道配置、凭据与工作流调度 Tauri 薄命令转发层。

use tauri::State;

use projects_mgr::service::{
    AiChatSendReq, AiChatSendResultDto, AiChatStoreDto, AiOverviewDto, AiParsedCommitMsgDto,
    AiProbeResultDto, AiReplyLinkDto, AiSaveProfileReq, AiSetSecretReq, AiStartWorkflowReq,
    AiWorkflowStartDto, ai_cancel_run as svc_cancel_run,
    ai_chat_clear_session as svc_chat_clear_session, ai_chat_load as svc_chat_load,
    ai_chat_new_session as svc_chat_new_session,
    ai_chat_select_session as svc_chat_select_session, ai_chat_send as svc_chat_send,
    ai_delete_profile as svc_delete_profile, ai_extract_reply_links as svc_extract_reply_links,
    ai_get_overview as svc_get_overview, ai_parse_commit_message as svc_parse_commit_message,
    ai_probe_profile as svc_probe_profile, ai_save_profile as svc_save_profile,
    ai_set_default_profile as svc_set_default_profile,
    ai_set_profile_secret as svc_set_profile_secret, ai_start_workflow as svc_start_workflow,
};

use crate::AppState;

#[tauri::command]
pub async fn ai_get_overview(state: State<'_, AppState>) -> Result<AiOverviewDto, String> {
    let svc = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || svc_get_overview(&svc))
        .await
        .map_err(|e| format!("加载 AI 配置线程异常: {e}"))?
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn ai_save_profile(
    state: State<'_, AppState>,
    req: AiSaveProfileReq,
) -> Result<AiOverviewDto, String> {
    let svc = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || svc_save_profile(&svc, req))
        .await
        .map_err(|e| format!("保存 AI Profile 线程异常: {e}"))?
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn ai_delete_profile(
    state: State<'_, AppState>,
    profile_id: String,
) -> Result<AiOverviewDto, String> {
    let svc = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || svc_delete_profile(&svc, &profile_id))
        .await
        .map_err(|e| format!("删除 AI Profile 线程异常: {e}"))?
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn ai_set_default_profile(
    state: State<'_, AppState>,
    profile_id: String,
) -> Result<AiOverviewDto, String> {
    let svc = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || svc_set_default_profile(&svc, &profile_id))
        .await
        .map_err(|e| format!("设置默认 Profile 线程异常: {e}"))?
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn ai_set_profile_secret(
    state: State<'_, AppState>,
    req: AiSetSecretReq,
) -> Result<AiOverviewDto, String> {
    let svc = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || svc_set_profile_secret(&svc, req))
        .await
        .map_err(|e| format!("保存安全凭据线程异常: {e}"))?
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn ai_probe_profile(
    state: State<'_, AppState>,
    profile_id: String,
) -> Result<AiProbeResultDto, String> {
    let svc = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || svc_probe_profile(&svc, &profile_id))
        .await
        .map_err(|e| format!("连通性测试线程异常: {e}"))?
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn ai_start_workflow(
    state: State<'_, AppState>,
    req: AiStartWorkflowReq,
) -> Result<AiWorkflowStartDto, String> {
    let svc = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || svc_start_workflow(&svc, req))
        .await
        .map_err(|e| format!("启动 AI 工作流线程异常: {e}"))?
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn ai_cancel_run(state: State<'_, AppState>, run_id: String) -> bool {
    svc_cancel_run(&state.workspace, &run_id)
}

#[tauri::command]
pub fn ai_parse_commit_message(raw: String) -> AiParsedCommitMsgDto {
    svc_parse_commit_message(&raw)
}

#[tauri::command]
pub async fn ai_chat_load(
    state: State<'_, AppState>,
    repo_path: String,
) -> Result<AiChatStoreDto, String> {
    let svc = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || svc_chat_load(&svc, &repo_path))
        .await
        .map_err(|e| format!("加载项目对话线程异常: {e}"))?
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn ai_chat_new_session(
    state: State<'_, AppState>,
    repo_path: String,
) -> Result<AiChatStoreDto, String> {
    let svc = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || svc_chat_new_session(&svc, &repo_path))
        .await
        .map_err(|e| format!("新建对话线程异常: {e}"))?
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn ai_chat_select_session(
    state: State<'_, AppState>,
    repo_path: String,
    session_id: String,
) -> Result<AiChatStoreDto, String> {
    let svc = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || {
        svc_chat_select_session(&svc, &repo_path, &session_id)
    })
    .await
    .map_err(|e| format!("切换对话线程异常: {e}"))?
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn ai_chat_clear_session(
    state: State<'_, AppState>,
    repo_path: String,
) -> Result<AiChatStoreDto, String> {
    let svc = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || svc_chat_clear_session(&svc, &repo_path))
        .await
        .map_err(|e| format!("清空对话线程异常: {e}"))?
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn ai_chat_send(
    state: State<'_, AppState>,
    req: AiChatSendReq,
) -> Result<AiChatSendResultDto, String> {
    let svc = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || svc_chat_send(&svc, req))
        .await
        .map_err(|e| format!("发送对话线程异常: {e}"))?
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn ai_extract_reply_links(
    repo_path: String,
    text: String,
) -> Result<Vec<AiReplyLinkDto>, String> {
    tauri::async_runtime::spawn_blocking(move || svc_extract_reply_links(&repo_path, &text))
        .await
        .map_err(|e| format!("提取反向跳转链接线程异常: {e}"))
}
