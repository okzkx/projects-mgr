//! `.agents/skills` 技能中心 Tauri 薄命令转发层（只做入参解码与服务调用）。

use tauri::State;

use projects_mgr::service::{
    SkillBackupActionResultDto, SkillCreateCustomReq, SkillPreflightDto, SkillTargetReq,
    SkillUpdatePreviewDto, SkillsInstallBatchResultDto, SkillsPreflightReq, SkillsScanReportDto,
    SkillsScanReq, skills_apply_update as svc_apply_update,
    skills_create_custom as svc_create_custom,
    skills_install_all_missing as svc_install_all_missing, skills_install_one as svc_install_one,
    skills_preflight as svc_preflight, skills_preview_update as svc_preview_update,
    skills_rollback as svc_rollback, skills_scan as svc_scan,
};

use crate::AppState;

#[tauri::command]
pub async fn skills_scan(
    state: State<'_, AppState>,
    req: SkillsScanReq,
) -> Result<SkillsScanReportDto, String> {
    let svc = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || {
        svc_scan(&svc, req.repo_path.as_deref(), req.scope)
    })
    .await
    .map_err(|e| format!("扫描技能线程异常: {e}"))?
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn skills_preflight(
    state: State<'_, AppState>,
    req: SkillsPreflightReq,
) -> Result<Vec<SkillPreflightDto>, String> {
    let svc = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || {
        svc_preflight(&svc, req.repo_path.as_deref(), &req.skill_names)
    })
    .await
    .map_err(|e| format!("技能预检线程异常: {e}"))
}

#[tauri::command]
pub async fn skills_install_one(
    state: State<'_, AppState>,
    req: SkillTargetReq,
) -> Result<SkillsScanReportDto, String> {
    let svc = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || {
        svc_install_one(&svc, req.repo_path.as_deref(), req.scope, &req.skill_name)
    })
    .await
    .map_err(|e| format!("安装技能线程异常: {e}"))?
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn skills_install_all_missing(
    state: State<'_, AppState>,
    req: SkillsScanReq,
) -> Result<SkillsInstallBatchResultDto, String> {
    let svc = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || {
        svc_install_all_missing(&svc, req.repo_path.as_deref(), req.scope)
    })
    .await
    .map_err(|e| format!("批量补齐技能线程异常: {e}"))?
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn skills_preview_update(
    state: State<'_, AppState>,
    req: SkillTargetReq,
) -> Result<SkillUpdatePreviewDto, String> {
    let svc = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || {
        svc_preview_update(&svc, req.repo_path.as_deref(), req.scope, &req.skill_name)
    })
    .await
    .map_err(|e| format!("生成更新预览线程异常: {e}"))?
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn skills_apply_update(
    state: State<'_, AppState>,
    req: SkillTargetReq,
) -> Result<SkillBackupActionResultDto, String> {
    let svc = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || {
        svc_apply_update(&svc, req.repo_path.as_deref(), req.scope, &req.skill_name)
    })
    .await
    .map_err(|e| format!("更新技能线程异常: {e}"))?
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn skills_rollback(
    state: State<'_, AppState>,
    req: SkillTargetReq,
) -> Result<SkillBackupActionResultDto, String> {
    let svc = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || {
        svc_rollback(&svc, req.repo_path.as_deref(), req.scope, &req.skill_name)
    })
    .await
    .map_err(|e| format!("回滚技能线程异常: {e}"))?
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn skills_create_custom(
    state: State<'_, AppState>,
    req: SkillCreateCustomReq,
) -> Result<SkillsScanReportDto, String> {
    let svc = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || {
        svc_create_custom(
            &svc,
            req.repo_path.as_deref(),
            req.scope,
            &req.name,
            &req.summary_cn,
            &req.trigger_hint,
        )
    })
    .await
    .map_err(|e| format!("新建技能线程异常: {e}"))?
    .map_err(|e| e.to_string())
}
