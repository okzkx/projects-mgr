//! Git 专题 Tauri 薄转发命令：每条命令仅做参数转发与阻塞线程池切换，零业务逻辑耦合。

use tauri::State;

use projects_mgr::service::{
    GitAutoCommitCancelDto, GitAutoCommitJobDto, GitAutoCommitStartReq, GitAutoCommitStatusDto,
    GitBatchSyncAllResultDto, GitBranchCheckoutReq, GitBranchCreateReq, GitBranchDeleteReq,
    GitCommitDetailDto, GitCommitDetailReq, GitCommitFileDiffReq, GitCommitHistoryPageDto,
    GitCommitReq, GitDiscardReq, GitFetchAllResultDto, GitFetchItemDto, GitHistoryReq,
    GitLoadBundleDto, GitLoadBundleReq, GitMergeChainExecuteReq, GitMergeChainOutcomeDto,
    GitMergeChainPreviewDto, GitMergeChainPreviewReq, GitParsedDiffDto, GitRepoStateDto,
    GitRepoStateReq, GitStageReq, GitStashEntryDto, GitStashReq, GitWorkingDiffReq,
    GitWorkingStatusDto, git as git_svc,
};

use crate::AppState;

fn map_err(err: impl std::fmt::Display) -> String {
    err.to_string()
}

#[tauri::command]
pub async fn git_load_bundle(req: GitLoadBundleReq) -> Result<GitLoadBundleDto, String> {
    tauri::async_runtime::spawn_blocking(move || git_svc::git_load_bundle(&req))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn git_get_repo_state(req: GitRepoStateReq) -> Result<GitRepoStateDto, String> {
    tauri::async_runtime::spawn_blocking(move || git_svc::git_get_repo_state(&req))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn git_get_working_status(repo_path: String) -> Result<GitWorkingStatusDto, String> {
    tauri::async_runtime::spawn_blocking(move || git_svc::git_get_working_status(&repo_path))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn git_get_working_diff(req: GitWorkingDiffReq) -> Result<GitParsedDiffDto, String> {
    tauri::async_runtime::spawn_blocking(move || git_svc::git_get_working_diff(&req))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn git_stage(req: GitStageReq) -> Result<GitWorkingStatusDto, String> {
    tauri::async_runtime::spawn_blocking(move || git_svc::git_stage(&req))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn git_unstage(req: GitStageReq) -> Result<GitWorkingStatusDto, String> {
    tauri::async_runtime::spawn_blocking(move || git_svc::git_unstage(&req))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn git_discard(req: GitDiscardReq) -> Result<GitWorkingStatusDto, String> {
    tauri::async_runtime::spawn_blocking(move || git_svc::git_discard(&req))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn git_commit(req: GitCommitReq) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || git_svc::git_commit(&req))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn git_get_history(req: GitHistoryReq) -> Result<GitCommitHistoryPageDto, String> {
    tauri::async_runtime::spawn_blocking(move || git_svc::git_get_history(&req))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn git_get_commit_detail(req: GitCommitDetailReq) -> Result<GitCommitDetailDto, String> {
    tauri::async_runtime::spawn_blocking(move || git_svc::git_get_commit_detail(&req))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn git_get_commit_file_diff(
    req: GitCommitFileDiffReq,
) -> Result<GitParsedDiffDto, String> {
    tauri::async_runtime::spawn_blocking(move || git_svc::git_get_commit_file_diff(&req))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn git_checkout_branch(req: GitBranchCheckoutReq) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || git_svc::git_checkout_branch(&req))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn git_create_branch(req: GitBranchCreateReq) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || git_svc::git_create_branch(&req))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn git_delete_branch(req: GitBranchDeleteReq) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || git_svc::git_delete_branch(&req))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn git_stash_action(req: GitStashReq) -> Result<Vec<GitStashEntryDto>, String> {
    tauri::async_runtime::spawn_blocking(move || git_svc::git_stash_action(&req))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn git_fetch_repo(repo_path: String) -> Result<GitFetchItemDto, String> {
    tauri::async_runtime::spawn_blocking(move || git_svc::git_fetch_repo(&repo_path))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn git_fetch_all_repos(
    state: State<'_, AppState>,
) -> Result<GitFetchAllResultDto, String> {
    let paths = state.workspace.all_project_paths();
    tauri::async_runtime::spawn_blocking(move || git_svc::git_fetch_all_repos(&paths))
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn git_pull_branch(repo_path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || git_svc::git_pull_branch(&repo_path))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn git_pull_all_repos(
    state: State<'_, AppState>,
) -> Result<GitBatchSyncAllResultDto, String> {
    let paths = state.workspace.all_project_paths();
    tauri::async_runtime::spawn_blocking(move || git_svc::git_pull_all_repos(&paths))
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn git_push_branch(repo_path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || git_svc::git_push_branch(&repo_path))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn git_push_all_repos(
    state: State<'_, AppState>,
) -> Result<GitBatchSyncAllResultDto, String> {
    let paths = state.workspace.all_project_paths();
    tauri::async_runtime::spawn_blocking(move || git_svc::git_push_all_repos(&paths))
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn git_preview_merge_chain(
    req: GitMergeChainPreviewReq,
) -> Result<GitMergeChainPreviewDto, String> {
    tauri::async_runtime::spawn_blocking(move || git_svc::git_preview_merge_chain(&req))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn git_execute_merge_chain(
    req: GitMergeChainExecuteReq,
) -> Result<GitMergeChainOutcomeDto, String> {
    tauri::async_runtime::spawn_blocking(move || git_svc::git_execute_merge_chain(&req))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn git_auto_commit_status(
    state: State<'_, AppState>,
    repo_path: String,
) -> Result<GitAutoCommitStatusDto, String> {
    let runner = state.workspace.auto_commit_runner();
    tauri::async_runtime::spawn_blocking(move || runner.status(&repo_path))
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn git_auto_commit_start(
    state: State<'_, AppState>,
    req: GitAutoCommitStartReq,
) -> Result<GitAutoCommitJobDto, String> {
    let runner = state.workspace.auto_commit_runner();
    tauri::async_runtime::spawn_blocking(move || runner.start(&req))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn git_auto_commit_cancel(
    state: State<'_, AppState>,
    repo_path: String,
) -> Result<GitAutoCommitCancelDto, String> {
    let runner = state.workspace.auto_commit_runner();
    tauri::async_runtime::spawn_blocking(move || runner.cancel(&repo_path))
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn git_auto_commit_dismiss(
    state: State<'_, AppState>,
    repo_path: String,
) -> Result<bool, String> {
    let runner = state.workspace.auto_commit_runner();
    tauri::async_runtime::spawn_blocking(move || runner.dismiss(&repo_path))
        .await
        .map_err(map_err)
}
