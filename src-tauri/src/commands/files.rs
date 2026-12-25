//! 文件管理与多格式预览专题 Tauri 薄转发命令：仅做参数转发与阻塞线程池切换，零业务逻辑耦合。

use projects_mgr::service::{
    FilesContentSearchDto, FilesContentSearchReq, FilesCreateReq, FilesEntryDto,
    FilesFuzzySearchDto, FilesFuzzySearchReq, FilesGitBadgesDto, FilesListDirDto, FilesListDirReq,
    FilesPathReq, FilesReadDto, FilesReadReq, FilesRenameReq, FilesResolveLocationReq,
    FilesResolvedLocationDto, FilesSaveOutcomeDto, FilesSaveReq, files as files_svc,
};

fn map_err(err: impl std::fmt::Display) -> String {
    err.to_string()
}

#[tauri::command]
pub async fn files_list_dir(req: FilesListDirReq) -> Result<FilesListDirDto, String> {
    tauri::async_runtime::spawn_blocking(move || files_svc::files_list_dir(&req))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn files_get_git_badges(repo_path: String) -> Result<FilesGitBadgesDto, String> {
    tauri::async_runtime::spawn_blocking(move || files_svc::files_get_git_badges(&repo_path))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn files_read_file(req: FilesReadReq) -> Result<FilesReadDto, String> {
    tauri::async_runtime::spawn_blocking(move || files_svc::files_read_file(&req))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn files_save_file(req: FilesSaveReq) -> Result<FilesSaveOutcomeDto, String> {
    tauri::async_runtime::spawn_blocking(move || files_svc::files_save_file(&req))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn files_create_entry(req: FilesCreateReq) -> Result<FilesEntryDto, String> {
    tauri::async_runtime::spawn_blocking(move || files_svc::files_create_entry(&req))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn files_rename_entry(req: FilesRenameReq) -> Result<FilesEntryDto, String> {
    tauri::async_runtime::spawn_blocking(move || files_svc::files_rename_entry(&req))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn files_open_in_explorer(req: FilesPathReq) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || files_svc::files_open_in_explorer(&req))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn files_reveal_in_explorer(req: FilesPathReq) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || files_svc::files_reveal_in_explorer(&req))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn files_open_in_terminal(req: FilesPathReq) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || files_svc::files_open_in_terminal(&req))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn files_fuzzy_search(req: FilesFuzzySearchReq) -> Result<FilesFuzzySearchDto, String> {
    tauri::async_runtime::spawn_blocking(move || files_svc::files_fuzzy_search(&req))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn files_content_search(
    req: FilesContentSearchReq,
) -> Result<FilesContentSearchDto, String> {
    tauri::async_runtime::spawn_blocking(move || files_svc::files_content_search(&req))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn files_resolve_code_location(
    req: FilesResolveLocationReq,
) -> Result<Option<FilesResolvedLocationDto>, String> {
    tauri::async_runtime::spawn_blocking(move || files_svc::files_resolve_code_location(&req))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}
