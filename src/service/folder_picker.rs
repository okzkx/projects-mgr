//! 纯 Rust 跨平台系统文件夹选择器与非阻塞后台任务调度（零 `tauri::` 耦合）。
//!
//! 职责：
//! - 为 AGY MCP App 等嵌入式宿主提供真实的系统原生文件夹选择窗口（Windows `IFileOpenDialog`
//!   Vista+ 现代对话框、macOS `osascript`、Linux `zenity`/`kdialog`）；
//! - 采用「启动立即返回 `jobId` + 轮询状态」的非阻塞模型，避免模态弹窗阻塞 stdio MCP 主循环，
//!   也彻底规避宿主单次 `tools/call` 超时；
//! - 同一时刻至多打开一个系统弹窗，重复点击时自动将已打开弹窗置前并复用原会话。

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicIsize, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};

use crate::model::normalize_project_path;

const DEFAULT_DIALOG_TITLE: &str = "选择本地项目文件夹";
const MAX_RETAINED_JOBS: usize = 16;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DirectoryPickerStartReq {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub default_path: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DirectoryPickerPollReq {
    pub job_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DirectoryPickerJobDto {
    pub job_id: String,
    /// `"running"` | `"selected"` | `"cancelled"` | `"error"`
    pub status: String,
    pub path: Option<String>,
    pub error: Option<String>,
    pub reused: bool,
}

type PickerBackendFn =
    dyn Fn(Option<String>, Option<String>, Arc<AtomicIsize>) -> Result<Option<String>> + Send + Sync;
type FocusBackendFn = dyn Fn(isize) + Send + Sync;

#[derive(Debug, Clone)]
struct JobRecord {
    seq: u64,
    dto: DirectoryPickerJobDto,
}

struct RunnerInner {
    next_id: AtomicU64,
    active_owner_hwnd: Arc<AtomicIsize>,
    jobs: Mutex<HashMap<String, JobRecord>>,
    active_job_id: Mutex<Option<String>>,
    backend: Arc<PickerBackendFn>,
    focus_backend: Arc<FocusBackendFn>,
}

/// 纯 Rust 非阻塞系统文件夹选择任务调度器（线程安全，供 `WorkspaceService` 与 MCP 复用）
#[derive(Clone)]
pub struct DirectoryPickerRunner {
    inner: Arc<RunnerInner>,
}

impl Default for DirectoryPickerRunner {
    fn default() -> Self {
        Self::new()
    }
}

impl DirectoryPickerRunner {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(RunnerInner {
                next_id: AtomicU64::new(1),
                active_owner_hwnd: Arc::new(AtomicIsize::new(0)),
                jobs: Mutex::new(HashMap::new()),
                active_job_id: Mutex::new(None),
                backend: Arc::new(pick_directory_native),
                focus_backend: Arc::new(bring_active_picker_to_front),
            }),
        }
    }

    #[cfg(test)]
    pub(crate) fn with_backends(
        backend: Arc<PickerBackendFn>,
        focus_backend: Arc<FocusBackendFn>,
    ) -> Self {
        Self {
            inner: Arc::new(RunnerInner {
                next_id: AtomicU64::new(1),
                active_owner_hwnd: Arc::new(AtomicIsize::new(0)),
                jobs: Mutex::new(HashMap::new()),
                active_job_id: Mutex::new(None),
                backend,
                focus_backend,
            }),
        }
    }

    /// 异步拉起系统文件夹选择窗口并立即返回 `jobId`；若已有窗口打开则将其置前并复用会话。
    pub fn start(&self, req: &DirectoryPickerStartReq) -> Result<DirectoryPickerJobDto> {
        let mut active_guard = self
            .inner
            .active_job_id
            .lock()
            .map_err(|_| anyhow::anyhow!("文件夹选择器状态锁已损坏"))?;

        if let Some(existing_id) = active_guard.as_ref()
            && let Ok(jobs) = self.inner.jobs.lock()
            && let Some(rec) = jobs.get(existing_id)
            && rec.dto.status == "running"
        {
            let hwnd_raw = self.inner.active_owner_hwnd.load(Ordering::Acquire);
            (self.inner.focus_backend)(hwnd_raw);
            let mut reused_dto = rec.dto.clone();
            reused_dto.reused = true;
            return Ok(reused_dto);
        }

        let seq = self.inner.next_id.fetch_add(1, Ordering::Relaxed);
        let job_id = format!("pick-{seq}");
        let initial_dto = DirectoryPickerJobDto {
            job_id: job_id.clone(),
            status: "running".to_string(),
            path: None,
            error: None,
            reused: false,
        };

        {
            let mut jobs = self
                .inner
                .jobs
                .lock()
                .map_err(|_| anyhow::anyhow!("文件夹选择器任务表锁已损坏"))?;
            prune_finished_jobs(&mut jobs, active_guard.as_deref());
            jobs.insert(
                job_id.clone(),
                JobRecord {
                    seq,
                    dto: initial_dto.clone(),
                },
            );
        }
        *active_guard = Some(job_id.clone());
        drop(active_guard);

        let title = clean_optional_title(req.title.as_deref());
        let default_path = resolve_initial_directory(req.default_path.as_deref());
        let inner = Arc::clone(&self.inner);
        let job_id_for_thread = job_id.clone();

        let spawn_res = thread::Builder::new()
            .name(format!("pm-folder-picker-{seq}"))
            .spawn(move || {
                let mut finish_guard = PanicFinishGuard {
                    inner: Arc::clone(&inner),
                    job_id: job_id_for_thread.clone(),
                    completed: false,
                };
                let outcome = (inner.backend)(
                    title,
                    default_path,
                    Arc::clone(&inner.active_owner_hwnd),
                );
                finish_guard.complete(outcome);
            });

        if let Err(err) = spawn_res {
            let err_msg = format!("启动系统文件夹选择线程失败：{err}");
            finish_job_record(&self.inner, &job_id, Err(anyhow::anyhow!(err_msg.clone())));
            bail!(err_msg);
        }

        Ok(initial_dto)
    }

    /// 非阻塞轮询指定选择会话状态。
    pub fn poll(&self, job_id: &str) -> DirectoryPickerJobDto {
        let clean_id = job_id.trim();
        if let Ok(jobs) = self.inner.jobs.lock()
            && let Some(rec) = jobs.get(clean_id)
        {
            return rec.dto.clone();
        }
        DirectoryPickerJobDto {
            job_id: clean_id.to_string(),
            status: "error".to_string(),
            path: None,
            error: Some("文件夹选择会话已失效，请重新点击选择".to_string()),
            reused: false,
        }
    }
}

struct PanicFinishGuard {
    inner: Arc<RunnerInner>,
    job_id: String,
    completed: bool,
}

impl PanicFinishGuard {
    fn complete(&mut self, outcome: Result<Option<String>>) {
        self.completed = true;
        finish_job_record(&self.inner, &self.job_id, outcome);
    }
}

impl Drop for PanicFinishGuard {
    fn drop(&mut self) {
        if !self.completed {
            finish_job_record(
                &self.inner,
                &self.job_id,
                Err(anyhow::anyhow!("系统文件夹选择窗口意外中止，请重试")),
            );
        }
    }
}

fn finish_job_record(inner: &RunnerInner, job_id: &str, outcome: Result<Option<String>>) {
    if let Ok(mut jobs) = inner.jobs.lock()
        && let Some(rec) = jobs.get_mut(job_id)
    {
        match outcome {
            Ok(Some(raw_path)) => {
                let clean = normalize_project_path(&raw_path);
                if clean.is_empty() {
                    rec.dto.status = "cancelled".to_string();
                    rec.dto.path = None;
                    rec.dto.error = None;
                } else {
                    rec.dto.status = "selected".to_string();
                    rec.dto.path = Some(clean);
                    rec.dto.error = None;
                }
            }
            Ok(None) => {
                rec.dto.status = "cancelled".to_string();
                rec.dto.path = None;
                rec.dto.error = None;
            }
            Err(err) => {
                rec.dto.status = "error".to_string();
                rec.dto.path = None;
                rec.dto.error = Some(err.to_string());
            }
        }
    }
    if let Ok(mut active) = inner.active_job_id.lock()
        && active.as_deref() == Some(job_id)
    {
        *active = None;
    }
}

fn prune_finished_jobs(jobs: &mut HashMap<String, JobRecord>, active_id: Option<&str>) {
    if jobs.len() < MAX_RETAINED_JOBS {
        return;
    }
    let mut finished: Vec<(u64, String)> = jobs
        .iter()
        .filter(|(id, rec)| active_id != Some(id.as_str()) && rec.dto.status != "running")
        .map(|(id, rec)| (rec.seq, id.clone()))
        .collect();
    finished.sort_by_key(|(seq, _)| *seq);
    let remove_count = jobs.len().saturating_sub(MAX_RETAINED_JOBS - 1);
    for (_, id) in finished.into_iter().take(remove_count) {
        jobs.remove(&id);
    }
}

fn clean_optional_title(raw: Option<&str>) -> Option<String> {
    raw.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
}

/// 将用户输入的候选路径解析为真实存在的初始浏览目录（若是文件或尚不存在的子目录，则向上回退到最近存在的父目录）。
pub fn resolve_initial_directory(raw: Option<&str>) -> Option<String> {
    let trimmed = raw
        .map(str::trim)
        .map(|s| s.trim_matches(|c| c == '"' || c == '\''))
        .map(str::trim)
        .filter(|s| !s.is_empty())?;

    let normalized = normalize_project_path(trimmed);
    if normalized.is_empty() {
        return None;
    }

    let mut current = Path::new(&normalized);
    for _ in 0..16 {
        if current.is_dir() {
            let clean = normalize_project_path(&current.to_string_lossy());
            return (!clean.is_empty()).then_some(clean);
        }
        current = current.parent()?;
    }
    None
}

#[cfg(target_os = "windows")]
fn to_wide_null(text: &str) -> Vec<u16> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    OsStr::new(text)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

#[cfg(target_os = "windows")]
mod win_picker {
    use std::ffi::c_void;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicIsize, Ordering};

    use anyhow::{Context, Result, anyhow};
    use windows::Win32::Foundation::{
        ERROR_CANCELLED, HWND, RECT, RPC_E_CHANGED_MODE, S_FALSE, S_OK,
    };
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance,
        CoInitializeEx, CoTaskMemFree, CoUninitialize,
    };
    use windows::Win32::UI::HiDpi::{
        DPI_AWARENESS_CONTEXT, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        SetThreadDpiAwarenessContext,
    };
    use windows::Win32::UI::Shell::{
        FOS_FORCEFILESYSTEM, FOS_NOCHANGEDIR, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS, FileOpenDialog,
        IFileOpenDialog, IShellItem, SHCreateItemFromParsingName, SIGDN_FILESYSPATH,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, GetForegroundWindow, GetLastActivePopup, GetSystemMetrics,
        GetWindowRect, IsIconic, SM_CXSCREEN, SM_CYSCREEN, SW_RESTORE, SetForegroundWindow,
        ShowWindow, WS_EX_TOPMOST, WS_POPUP,
    };
    use windows::core::{PCWSTR, PWSTR, w};

    use super::{DEFAULT_DIALOG_TITLE, to_wide_null};
    use crate::model::normalize_project_path;

    pub(super) struct DpiAwarenessGuard {
        prev: DPI_AWARENESS_CONTEXT,
    }

    impl DpiAwarenessGuard {
        pub(super) fn enter() -> Self {
            // SAFETY: 仅修改当前独立工作线程的 DPI 感知上下文，保证高分屏下原生选择窗口清晰锐利。
            let prev = unsafe {
                SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)
            };
            Self { prev }
        }
    }

    impl Drop for DpiAwarenessGuard {
        fn drop(&mut self) {
            if !self.prev.0.is_null() {
                // SAFETY: 恢复进入前由系统返回的线程 DPI 上下文。
                unsafe {
                    let _ = SetThreadDpiAwarenessContext(self.prev);
                }
            }
        }
    }

    pub(super) struct ComApartmentGuard {
        should_uninit: bool,
    }

    impl ComApartmentGuard {
        pub(super) fn init() -> Result<Self> {
            // SAFETY: 在独立 STA 工作线程中初始化 COM 单元以承载 IFileOpenDialog。
            let hr = unsafe {
                CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE)
            };
            if hr == S_OK || hr == S_FALSE {
                Ok(Self {
                    should_uninit: true,
                })
            } else if hr == RPC_E_CHANGED_MODE {
                Ok(Self {
                    should_uninit: false,
                })
            } else {
                Err(anyhow!(
                    "初始化 Windows COM 失败（HRESULT=0x{:08X}）",
                    hr.0 as u32
                ))
            }
        }
    }

    impl Drop for ComApartmentGuard {
        fn drop(&mut self) {
            if self.should_uninit {
                // SAFETY: 与成功返回 S_OK / S_FALSE 的 CoInitializeEx 一一配对释放。
                unsafe {
                    CoUninitialize();
                }
            }
        }
    }

    pub(super) struct OwnerWindowGuard {
        hwnd: HWND,
        slot: Arc<AtomicIsize>,
    }

    impl OwnerWindowGuard {
        /// 在当前前台应用所在屏幕中心创建一个不可见的置顶宿主窗口，
        /// 保证无头 MCP 后台进程弹出的原生选择窗口直接浮现在 Antigravity 前方且居中于同一显示器。
        pub(super) fn create_centered_topmost(slot: Arc<AtomicIsize>) -> Result<Self> {
            let (cx, cy) = foreground_center_point();
            // SAFETY: 使用 Windows 内置 STATIC 类在本 STA 线程内创建不可见无尺寸宿主窗口，Drop 时成对销毁。
            let hwnd = unsafe {
                CreateWindowExW(
                    WS_EX_TOPMOST,
                    w!("STATIC"),
                    PCWSTR::null(),
                    WS_POPUP,
                    cx,
                    cy,
                    0,
                    0,
                    None,
                    None,
                    None,
                    None,
                )
            }
            .context("创建系统文件夹选择宿主窗口失败")?;

            slot.store(hwnd.0 as isize, Ordering::Release);
            Ok(Self { hwnd, slot })
        }

        pub(super) fn hwnd(&self) -> HWND {
            self.hwnd
        }
    }

    impl Drop for OwnerWindowGuard {
        fn drop(&mut self) {
            self.slot.store(0, Ordering::Release);
            // SAFETY: 销毁当前线程创建的临时宿主窗口。
            unsafe {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }

    struct CoTaskMemGuard(PWSTR);

    impl Drop for CoTaskMemGuard {
        fn drop(&mut self) {
            if !self.0.0.is_null() {
                // SAFETY: 释放 IShellItem::GetDisplayName 分配的 COM 任务内存。
                unsafe {
                    CoTaskMemFree(Some(self.0.0.cast()));
                }
            }
        }
    }

    fn foreground_center_point() -> (i32, i32) {
        // SAFETY: 只读查询当前前台窗口矩形与主屏尺寸用于定位弹窗所属显示器中心。
        unsafe {
            let fg = GetForegroundWindow();
            if !fg.0.is_null() {
                let mut rect = RECT::default();
                if GetWindowRect(fg, &mut rect).is_ok()
                    && rect.right > rect.left
                    && rect.bottom > rect.top
                {
                    return ((rect.left + rect.right) / 2, (rect.top + rect.bottom) / 2);
                }
            }
            let sw = GetSystemMetrics(SM_CXSCREEN).max(800);
            let sh = GetSystemMetrics(SM_CYSCREEN).max(600);
            (sw / 2, sh / 2)
        }
    }

    pub(super) fn create_configured_dialog(
        title: Option<&str>,
        default_dir: Option<&str>,
    ) -> Result<IFileOpenDialog> {
        // SAFETY: 调用方已初始化 STA COM；所有传入宽字符串缓冲区在同步 COM 调用期间保持存活。
        unsafe {
            let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)
                .context("创建 Windows 系统文件夹选择对话框失败")?;

            let opts = dialog
                .GetOptions()
                .context("读取系统文件夹选择对话框选项失败")?;
            dialog
                .SetOptions(
                    opts | FOS_PICKFOLDERS
                        | FOS_FORCEFILESYSTEM
                        | FOS_PATHMUSTEXIST
                        | FOS_NOCHANGEDIR,
                )
                .context("配置系统文件夹选择对话框选项失败")?;

            let title_text = title
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(DEFAULT_DIALOG_TITLE);
            let title_wide = to_wide_null(title_text);
            let _ = dialog.SetTitle(PCWSTR(title_wide.as_ptr()));

            if let Some(dir) = default_dir.map(str::trim).filter(|s| !s.is_empty()) {
                let dir_wide = to_wide_null(dir);
                if let Ok(item) =
                    SHCreateItemFromParsingName::<_, _, IShellItem>(PCWSTR(dir_wide.as_ptr()), None)
                {
                    let _ = dialog.SetFolder(&item);
                }
            }

            Ok(dialog)
        }
    }

    pub(super) fn pick_directory_windows(
        title: Option<String>,
        default_dir: Option<String>,
        owner_slot: Arc<AtomicIsize>,
    ) -> Result<Option<String>> {
        // 严格按声明逆序释放：dialog/item -> owner -> COM -> DPI
        let _dpi = DpiAwarenessGuard::enter();
        let _com = ComApartmentGuard::init()?;
        let owner = OwnerWindowGuard::create_centered_topmost(owner_slot)?;
        let dialog = create_configured_dialog(title.as_deref(), default_dir.as_deref())?;

        // SAFETY: dialog 与 owner 均在当前 STA 线程创建并存活至 Show 返回之后。
        unsafe {
            let _ = SetForegroundWindow(owner.hwnd());
            match dialog.Show(Some(owner.hwnd())) {
                Ok(()) => {}
                Err(err) if err.code() == ERROR_CANCELLED.to_hresult() => {
                    return Ok(None);
                }
                Err(err) => {
                    return Err(anyhow!("打开系统文件夹选择窗口失败：{err}"));
                }
            }

            let item = dialog.GetResult().context("读取所选文件夹失败")?;
            let raw_pwstr = item
                .GetDisplayName(SIGDN_FILESYSPATH)
                .context("获取所选文件夹路径失败")?;
            let _mem = CoTaskMemGuard(raw_pwstr);
            let path_str = raw_pwstr
                .to_string()
                .context("解码所选文件夹 UTF-16 路径失败")?;
            let clean = normalize_project_path(&path_str);
            if clean.is_empty() {
                Ok(None)
            } else {
                Ok(Some(clean))
            }
        }
    }

    pub(super) fn bring_to_front_windows(owner_raw: isize) {
        if owner_raw == 0 {
            return;
        }
        // SAFETY: 仅在弹窗存活期间槽位非零；GetLastActivePopup/ShowWindow/SetForegroundWindow
        // 对已失效句柄均为安全无害的空操作。
        unsafe {
            let owner = HWND(owner_raw as *mut c_void);
            let popup = GetLastActivePopup(owner);
            let target = if !popup.0.is_null() { popup } else { owner };
            if IsIconic(target).as_bool() {
                let _ = ShowWindow(target, SW_RESTORE);
            }
            let _ = SetForegroundWindow(target);
        }
    }
}

fn pick_directory_native(
    title: Option<String>,
    default_dir: Option<String>,
    owner_slot: Arc<AtomicIsize>,
) -> Result<Option<String>> {
    #[cfg(target_os = "windows")]
    {
        win_picker::pick_directory_windows(title, default_dir, owner_slot)
    }

    #[cfg(target_os = "macos")]
    {
        let _ = owner_slot;
        pick_directory_macos(title.as_deref(), default_dir.as_deref())
    }

    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        let _ = owner_slot;
        pick_directory_linux(title.as_deref(), default_dir.as_deref())
    }
}

fn bring_active_picker_to_front(owner_raw: isize) {
    #[cfg(target_os = "windows")]
    {
        win_picker::bring_to_front_windows(owner_raw);
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = owner_raw;
    }
}

#[cfg(target_os = "macos")]
fn pick_directory_macos(title: Option<&str>, default_dir: Option<&str>) -> Result<Option<String>> {
    use anyhow::Context;
    use std::process::Command;

    let prompt = title
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_DIALOG_TITLE)
        .replace('\\', "\\\\")
        .replace('"', "\\\"");

    let script = if let Some(dir) = default_dir.map(str::trim).filter(|s| !s.is_empty()) {
        let escaped_dir = dir.replace('\\', "\\\\").replace('"', "\\\"");
        format!(
            "POSIX path of (choose folder with prompt \"{prompt}\" default location (POSIX file \"{escaped_dir}\"))"
        )
    } else {
        format!("POSIX path of (choose folder with prompt \"{prompt}\")")
    };

    let output = Command::new("osascript")
        .args(["-e", &script])
        .output()
        .context("启动 macOS 文件夹选择窗口失败")?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        if stderr.contains("-128") || stderr.to_ascii_lowercase().contains("cancel") {
            return Ok(None);
        }
        bail!("打开 macOS 文件夹选择窗口失败：{}", stderr.trim());
    }

    let picked = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let clean = normalize_project_path(&picked);
    Ok((!clean.is_empty()).then_some(clean))
}

#[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
fn pick_directory_linux(title: Option<&str>, default_dir: Option<&str>) -> Result<Option<String>> {
    use anyhow::Context;
    use std::io::ErrorKind;
    use std::process::Command;

    let prompt = title
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_DIALOG_TITLE);

    let mut zenity = Command::new("zenity");
    zenity.args([
        "--file-selection",
        "--directory",
        &format!("--title={prompt}"),
    ]);
    if let Some(dir) = default_dir.map(str::trim).filter(|s| !s.is_empty()) {
        let with_slash = if dir.ends_with('/') {
            dir.to_string()
        } else {
            format!("{dir}/")
        };
        zenity.arg(format!("--filename={with_slash}"));
    }

    match zenity.output() {
        Ok(out) => {
            if out.status.success() {
                let picked = String::from_utf8_lossy(&out.stdout).trim().to_string();
                let clean = normalize_project_path(&picked);
                return Ok((!clean.is_empty()).then_some(clean));
            }
            if out.status.code() == Some(1) {
                return Ok(None);
            }
        }
        Err(err) if err.kind() == ErrorKind::NotFound => {}
        Err(err) => return Err(err).context("启动 zenity 文件夹选择窗口失败"),
    }

    let mut kdialog = Command::new("kdialog");
    kdialog.arg("--getexistingdirectory");
    kdialog.arg(default_dir.unwrap_or("."));
    kdialog.args(["--title", prompt]);

    match kdialog.output() {
        Ok(out) => {
            if out.status.success() {
                let picked = String::from_utf8_lossy(&out.stdout).trim().to_string();
                let clean = normalize_project_path(&picked);
                return Ok((!clean.is_empty()).then_some(clean));
            }
            if out.status.code() == Some(1) {
                return Ok(None);
            }
            bail!(
                "打开 kdialog 文件夹选择窗口失败：{}",
                String::from_utf8_lossy(&out.stderr).trim()
            )
        }
        Err(err) if err.kind() == ErrorKind::NotFound => {
            bail!("未找到系统文件夹选择工具（需安装 zenity 或 kdialog）")
        }
        Err(err) => Err(err).context("启动 kdialog 文件夹选择窗口失败"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::Barrier;
    use std::sync::atomic::AtomicUsize;
    use std::time::{Duration, Instant};
    use tempfile::TempDir;

    fn wait_until_done(runner: &DirectoryPickerRunner, job_id: &str) -> DirectoryPickerJobDto {
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            let dto = runner.poll(job_id);
            if dto.status != "running" || Instant::now() >= deadline {
                return dto;
            }
            thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn resolves_initial_directory_for_dir_file_missing_child_and_quotes() {
        let tmp = TempDir::new().unwrap();
        let nested = tmp.path().join("alpha").join("beta");
        fs::create_dir_all(&nested).unwrap();
        let file = nested.join("README.md");
        fs::write(&file, "# hi").unwrap();

        let expected_nested = normalize_project_path(&nested.to_string_lossy());

        assert_eq!(
            resolve_initial_directory(Some(&format!("  \"{}\"  ", nested.display()))),
            Some(expected_nested.clone())
        );
        assert_eq!(
            resolve_initial_directory(Some(&file.to_string_lossy())),
            Some(expected_nested.clone())
        );
        assert_eq!(
            resolve_initial_directory(Some(&nested.join("not-created-yet").to_string_lossy())),
            Some(expected_nested)
        );
        assert_eq!(resolve_initial_directory(Some("   ")), None);
        assert_eq!(resolve_initial_directory(None), None);
    }

    #[test]
    fn runner_handles_selected_cancelled_error_and_reuses_active_dialog() {
        let entered = Arc::new(Barrier::new(2));
        let release = Arc::new(Barrier::new(2));
        let calls = Arc::new(AtomicUsize::new(0));
        let focus_calls = Arc::new(AtomicUsize::new(0));

        let e_clone = Arc::clone(&entered);
        let r_clone = Arc::clone(&release);
        let c_clone = Arc::clone(&calls);
        let f_clone = Arc::clone(&focus_calls);

        let runner = DirectoryPickerRunner::with_backends(
            Arc::new(move |_title, _default_dir, owner_slot| {
                let n = c_clone.fetch_add(1, Ordering::SeqCst);
                owner_slot.store(42, Ordering::Release);
                if n == 0 {
                    e_clone.wait();
                    r_clone.wait();
                    owner_slot.store(0, Ordering::Release);
                    return Ok(Some(r"F:\okzkx\demo-proj\".to_string()));
                }
                owner_slot.store(0, Ordering::Release);
                if n == 1 {
                    return Ok(None);
                }
                Err(anyhow::anyhow!("模拟系统弹窗失败"))
            }),
            Arc::new(move |hwnd| {
                if hwnd == 42 {
                    f_clone.fetch_add(1, Ordering::SeqCst);
                }
            }),
        );

        // 1. 首次启动立即返回 running，重复点击复用同一会话并触发置前
        let first = runner.start(&DirectoryPickerStartReq::default()).unwrap();
        assert_eq!(first.status, "running");
        assert!(!first.reused);

        entered.wait();
        let dup = runner.start(&DirectoryPickerStartReq::default()).unwrap();
        assert_eq!(dup.job_id, first.job_id);
        assert_eq!(dup.status, "running");
        assert!(dup.reused);
        assert_eq!(focus_calls.load(Ordering::SeqCst), 1);

        release.wait();
        let done = wait_until_done(&runner, &first.job_id);
        assert_eq!(done.status, "selected");
        assert_eq!(done.path.as_deref(), Some(r"F:\okzkx\demo-proj"));
        assert_eq!(calls.load(Ordering::SeqCst), 1);

        // 2. 用户取消
        let second = runner.start(&DirectoryPickerStartReq::default()).unwrap();
        assert_ne!(second.job_id, first.job_id);
        let cancelled = wait_until_done(&runner, &second.job_id);
        assert_eq!(cancelled.status, "cancelled");
        assert_eq!(cancelled.path, None);
        assert_eq!(cancelled.error, None);

        // 3. 异常透传
        let third = runner.start(&DirectoryPickerStartReq::default()).unwrap();
        let failed = wait_until_done(&runner, &third.job_id);
        assert_eq!(failed.status, "error");
        assert!(
            failed
                .error
                .as_deref()
                .is_some_and(|m| m.contains("模拟系统弹窗失败"))
        );

        // 4. 未知 jobId 安全返回错误状态
        let unknown = runner.poll("pick-9999");
        assert_eq!(unknown.status, "error");
        assert!(unknown.error.is_some());
    }

    #[test]
    fn runner_recovers_if_picker_thread_panics() {
        let runner = DirectoryPickerRunner::with_backends(
            Arc::new(|_, _, _| panic!("模拟异常崩溃")),
            Arc::new(|_| {}),
        );
        let started = runner.start(&DirectoryPickerStartReq::default()).unwrap();
        let res = wait_until_done(&runner, &started.job_id);
        assert_eq!(res.status, "error");
        assert!(res.error.is_some());

        // 崩溃后不应卡死，允许发起下一次选择
        let second = runner.start(&DirectoryPickerStartReq::default()).unwrap();
        assert_ne!(second.job_id, started.job_id);
        let _ = wait_until_done(&runner, &second.job_id);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn windows_com_dialog_initializes_and_configures_cleanly_without_showing() {
        let tmp = TempDir::new().unwrap();
        let dir_str = normalize_project_path(&tmp.path().to_string_lossy());
        let owner_slot = Arc::new(AtomicIsize::new(0));
        let owner_slot_clone = Arc::clone(&owner_slot);

        let handle = thread::spawn(move || -> Result<()> {
            let _dpi = win_picker::DpiAwarenessGuard::enter();
            let _com = win_picker::ComApartmentGuard::init()?;
            let owner = win_picker::OwnerWindowGuard::create_centered_topmost(owner_slot_clone)?;
            assert!(!owner.hwnd().0.is_null());
            assert_ne!(owner_slot.load(Ordering::Acquire), 0);

            let dialog =
                win_picker::create_configured_dialog(Some("选择测试目录"), Some(&dir_str))?;
            drop(dialog);
            drop(owner);
            assert_eq!(owner_slot.load(Ordering::Acquire), 0);
            Ok(())
        });

        handle.join().unwrap().unwrap();
    }
}
