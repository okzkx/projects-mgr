//! 多项目工作台纯 Rust 业务服务：统一封装清册管理、父目录扫描、旧插件导入、并发探测、防抖文件监听与布局状态持久化。

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};

use crate::cli::CliOptions;
use crate::logging::{self, LogLevel};
use crate::model::{
    ProjectEntry, ProjectSummary, RemovedProjectSnapshot, ScannedProjectCandidate,
    compute_parent_hints, normalize_project_path, path_compare_key,
};
use crate::navigation::{NavigationHistory, NavigationTarget};
use crate::monitor::{DEFAULT_DEBOUNCE_WINDOW, MonitorEngine, ProjectWatcher, WatchEvent};
use crate::storage::{
    LegacyImportPreview, LegacyImportReport, ProjectStore, SharedCache, SharedCacheStatsDto,
    UiLayoutState, UiStateStore, import_from_legacy_plugins, preview_legacy_plugins,
    resolve_app_data_dir, scan_parent_directory,
};

/// 轻量状态指纹（供 AGY MCP App / HTTP 轮询与前端增量校验）
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateSignatureDto {
    pub revision: u64,
    pub signature: String,
    pub dirty_projects: Vec<String>,
}

/// 多项目清册与监控摘要完整快照
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceSnapshotDto {
    pub projects: Vec<ProjectEntry>,
    pub summaries: HashMap<String, ProjectSummary>,
    pub parent_hints: HashMap<String, String>,
    pub last_project: Option<String>,
    pub can_undo_remove: bool,
    pub state_signature: StateSignatureDto,
}

/// 首次启动全量引导数据（含 CLI 启动参数、界面布局、多项目快照与旧插件可导入预览）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BootstrapDto {
    pub version: String,
    pub data_dir: String,
    pub startup: CliOptions,
    pub ui_state: UiLayoutState,
    pub workspace: WorkspaceSnapshotDto,
    pub legacy_preview: LegacyImportPreview,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddProjectResultDto {
    pub entry: ProjectEntry,
    pub is_new: bool,
    pub workspace: WorkspaceSnapshotDto,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchAddResultDto {
    pub added_count: usize,
    pub workspace: WorkspaceSnapshotDto,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoveProjectResultDto {
    pub removed: bool,
    pub removed_name: Option<String>,
    pub workspace: WorkspaceSnapshotDto,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportLegacyResultDto {
    pub report: LegacyImportReport,
    pub workspace: WorkspaceSnapshotDto,
}

/// 纯 Rust 服务事件（供 Tauri 壳转发为前端事件，或供未来本地推送服务复用）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ServiceEvent {
    ProjectUpdated {
        path: String,
        summary: Box<ProjectSummary>,
        state_signature: StateSignatureDto,
    },
    AiStream {
        run_id: String,
        stream_kind: String,
        text: Option<String>,
        elapsed_ms: Option<u64>,
    },
}

pub type ServiceEventListener = Arc<dyn Fn(ServiceEvent) + Send + Sync>;

struct ServiceInner {
    data_dir: PathBuf,
    shared_cache: SharedCache,
    startup: CliOptions,
    store: Mutex<ProjectStore>,
    ui_store: UiStateStore,
    engine: MonitorEngine,
    summaries: Mutex<HashMap<String, ProjectSummary>>,
    last_removed: Mutex<Option<RemovedProjectSnapshot>>,
    watcher: Mutex<Option<ProjectWatcher>>,
    revision: AtomicU64,
    dirty_queue: Mutex<HashSet<String>>,
    listener: Mutex<Option<ServiceEventListener>>,
    nav_history: Mutex<NavigationHistory>,
    ai_cancels: Mutex<HashMap<String, crate::ai::AiCancelToken>>,
    auto_commit: Arc<crate::service::AutoCommitRunner>,
    directory_picker: Arc<crate::service::DirectoryPickerRunner>,
    git_clone: Arc<crate::service::GitCloneRunner>,
}

/// 纯 Rust 工作台服务（线程安全、可跨任意宿主共享，零 Tauri 耦合）
#[derive(Clone)]
pub struct WorkspaceService {
    inner: Arc<ServiceInner>,
}

impl WorkspaceService {
    /// 按命令行选项初始化数据目录、日志、项目清册、首次并发探测与文件监听器
    pub fn new(opts: CliOptions) -> Result<Self> {
        let data_dir = resolve_app_data_dir(opts.state_dir.as_deref())?;
        logging::init_logging(Some(&data_dir), LogLevel::Info, true);

        let mut store = ProjectStore::open_in_dir(data_dir.clone())?;
        let ui_store = UiStateStore::in_data_dir(&data_dir);
        let mut ui_state = ui_store.load();

        // 若命令行直接传入存在的项目目录，自动加入清册并设为当前激活项目
        if let Some(ref target) = opts.target_dir
            && target.is_dir()
        {
            let target_str = target.to_string_lossy().to_string();
            if let Ok((entry, _)) = store.add_project(&target_str) {
                let _ = store.touch_last_opened(&entry.path);
                ui_state.last_selected_project = Some(entry.path);
            }
        }
        if let Some(topic) = opts.initial_topic {
            ui_state.active_topic = topic;
        }
        if opts.open_chat {
            ui_state.chat_drawer_open = true;
        }
        let _ = ui_store.save(&ui_state);

        let initial_paths: Vec<String> = store.projects().iter().map(|p| p.path.clone()).collect();
        let active_path = ui_state
            .last_selected_project
            .clone()
            .or_else(|| store.last_project().map(ToOwned::to_owned))
            .or_else(|| initial_paths.first().cloned());

        let shared_cache = SharedCache::open(opts.cache_dir.as_deref()).or_else(|err| {
            logging::warn(
                "storage",
                format!("打开跨宿主公共缓存目录失败，回退至数据目录子路径: {err}"),
            );
            SharedCache::in_dir(data_dir.join("shared-cache").join("v1"))
        })?;

        let engine = MonitorEngine::new();
        let disk_summaries = shared_cache.read_summaries();
        let mut summary_map = HashMap::new();
        for p in &initial_paths {
            let key = path_compare_key(p);
            if let Some(hit) = disk_summaries.get(&key) {
                summary_map.insert(key, hit.clone());
            }
        }

        let need_bg_startup_refresh = !initial_paths.is_empty() && !summary_map.is_empty();
        if !initial_paths.is_empty() && summary_map.is_empty() {
            // 首次全新冷启动无任何共享缓存时同步探测并落盘，确保初次打开与单测立即可得完整摘要
            let initial_summaries = engine.probe_batch(&initial_paths, false);
            let _ = shared_cache.merge_write_summaries(&initial_summaries);
            let _ = shared_cache.enforce_lru_limits();
            for s in initial_summaries {
                summary_map.insert(path_compare_key(&s.path), s);
            }
        }

        let auto_commit = Arc::new(crate::service::AutoCommitRunner::new(data_dir.clone()));
        let directory_picker = Arc::new(crate::service::DirectoryPickerRunner::new());
        let git_clone = Arc::new(crate::service::GitCloneRunner::new());

        let inner = Arc::new(ServiceInner {
            data_dir,
            shared_cache,
            startup: opts,
            store: Mutex::new(store),
            ui_store,
            engine,
            summaries: Mutex::new(summary_map),
            last_removed: Mutex::new(None),
            watcher: Mutex::new(None),
            revision: AtomicU64::new(1),
            dirty_queue: Mutex::new(HashSet::new()),
            listener: Mutex::new(None),
            nav_history: Mutex::new(NavigationHistory::default()),
            ai_cancels: Mutex::new(HashMap::new()),
            auto_commit,
            directory_picker,
            git_clone,
        });

        let service = Self {
            inner: Arc::clone(&inner),
        };
        service.start_watcher(&initial_paths, active_path.as_deref());
        if need_bg_startup_refresh {
            service.spawn_startup_background_refresh(initial_paths);
        }
        Ok(service)
    }

    /// 供单元测试快速构建隔离数据目录（同时自动隔离共享缓存目录）的纯服务实例
    pub fn new_in_dir(data_dir: PathBuf) -> Result<Self> {
        let cache_dir = data_dir.join("shared-cache").join("v1");
        let opts = CliOptions {
            state_dir: Some(data_dir),
            cache_dir: Some(cache_dir),
            ..Default::default()
        };
        Self::new(opts)
    }

    /// 注册主动事件推送监听（例如 Tauri 壳转发为 `pm://project-updated` 与 `pm://ai-stream`）
    pub fn set_event_listener(&self, listener: ServiceEventListener) {
        if let Ok(mut guard) = self.inner.listener.lock() {
            *guard = Some(listener);
        }
    }

    /// 向已注册的宿主事件监听推送服务事件
    pub fn emit_service_event(&self, event: ServiceEvent) {
        let listener = self.inner.listener.lock().ok().and_then(|g| g.clone());
        if let Some(cb) = listener {
            cb(event);
        }
    }

    /// 登记运行中的 AI 任务取消令牌
    pub fn register_ai_cancel(&self, run_id: String, token: crate::ai::AiCancelToken) {
        if let Ok(mut guard) = self.inner.ai_cancels.lock() {
            guard.insert(run_id, token);
        }
    }

    /// 中止指定运行中的 AI 任务（置位取消标志，由执行器在 100ms 内清理子进程树或断流）
    pub fn cancel_ai_run(&self, run_id: &str) -> bool {
        if let Ok(guard) = self.inner.ai_cancels.lock()
            && let Some(token) = guard.get(run_id)
        {
            token.store(true, Ordering::Relaxed);
            return true;
        }
        false
    }

    /// 移除已结束的 AI 任务取消令牌
    pub fn unregister_ai_cancel(&self, run_id: &str) {
        if let Ok(mut guard) = self.inner.ai_cancels.lock() {
            guard.remove(run_id);
        }
    }

    /// 获取共享的后台自动分步提交执行器（纯 Rust，双宿复用）
    pub fn auto_commit_runner(&self) -> Arc<crate::service::AutoCommitRunner> {
        Arc::clone(&self.inner.auto_commit)
    }

    /// 获取共享的系统原生文件夹选择非阻塞调度器（纯 Rust，供嵌入式宿主调用）
    pub fn directory_picker_runner(&self) -> Arc<crate::service::DirectoryPickerRunner> {
        Arc::clone(&self.inner.directory_picker)
    }

    /// 异步启动 Git 仓库克隆任务，并在成功且启用 `auto_add` 时自动加入监控清单
    pub fn clone_repo_start(
        &self,
        req: &crate::service::GitCloneStartReq,
    ) -> Result<crate::service::GitCloneJobDto> {
        let svc_for_add = self.clone();
        self.inner.git_clone.start(req, move |cloned_path| {
            let added = svc_for_add.add_project(cloned_path)?;
            Ok(added.entry)
        })
    }

    /// 非阻塞查询仓库克隆任务状态与实时日志
    pub fn clone_repo_status(&self, job_id: &str) -> Result<crate::service::GitCloneJobDto> {
        self.inner.git_clone.status(job_id)
    }

    /// 中止运行中的仓库克隆任务并清理本次新建的半成品目录
    pub fn clone_repo_cancel(&self, job_id: &str) -> Result<crate::service::GitCloneJobDto> {
        self.inner.git_clone.cancel(job_id)
    }

    pub fn data_dir(&self) -> &Path {
        &self.inner.data_dir
    }

    /// 获取当前工作台使用的本机跨宿主共享磁盘缓存实例
    pub fn shared_cache(&self) -> &SharedCache {
        &self.inner.shared_cache
    }

    /// 统计跨宿主共享缓存当前目录、项目数、条目数与总占用体积
    pub fn cache_stats(&self) -> SharedCacheStatsDto {
        self.inner.shared_cache.stats()
    }

    /// 清空单个项目或全部跨宿主共享缓存，并同步失效进程内摘要与专题热缓存
    pub fn clear_cache(&self, repo_path: Option<&str>) -> Result<SharedCacheStatsDto> {
        if let Some(raw) = repo_path.map(str::trim).filter(|s| !s.is_empty()) {
            let norm = normalize_project_path(raw);
            let _ = self.inner.shared_cache.clear_repo(&norm)?;
            self.inner.shared_cache.remove_summary(&norm);
            self.inner.engine.invalidate(&norm);
            crate::service::cache_hub::invalidate_repo_memory_cache(&norm);
        } else {
            self.inner.shared_cache.clear_all()?;
            self.inner.engine.clear_cache();
            crate::service::cache_hub::invalidate_all_memory_cache();
        }
        self.bump_revision();
        Ok(self.inner.shared_cache.stats())
    }

    pub fn startup_options(&self) -> &CliOptions {
        &self.inner.startup
    }

    pub fn all_project_paths(&self) -> Vec<String> {
        self.inner
            .store
            .lock()
            .map(|g| g.projects().iter().map(|p| p.path.clone()).collect())
            .unwrap_or_default()
    }

    pub fn get_bootstrap(&self) -> Result<BootstrapDto> {
        let ui_state = self.inner.ui_store.load();
        let workspace = self.list_projects()?;
        Ok(BootstrapDto {
            version: env!("CARGO_PKG_VERSION").to_string(),
            data_dir: self.inner.data_dir.display().to_string(),
            startup: self.inner.startup.clone(),
            ui_state,
            workspace,
            legacy_preview: LegacyImportPreview::default(),
        })
    }

    pub fn list_projects(&self) -> Result<WorkspaceSnapshotDto> {
        let (projects, last_project) = {
            let guard = self
                .inner
                .store
                .lock()
                .map_err(|_| anyhow::anyhow!("项目清册锁已损坏"))?;
            (
                guard.projects().to_vec(),
                guard.last_project().map(ToOwned::to_owned),
            )
        };
        let summaries = self
            .inner
            .summaries
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default();
        let can_undo_remove = self
            .inner
            .last_removed
            .lock()
            .map(|g| g.is_some())
            .unwrap_or(false);
        let parent_hints = compute_parent_hints(&projects);
        let state_signature = self.build_state_signature();

        Ok(WorkspaceSnapshotDto {
            projects,
            summaries,
            parent_hints,
            last_project,
            can_undo_remove,
            state_signature,
        })
    }

    /// 轻量状态指纹探针（无锁磁盘扫描，供轮询模式快速判断是否有变更）
    pub fn get_state_signature(&self) -> StateSignatureDto {
        self.build_state_signature()
    }

    pub fn probe_all_projects(&self, force: bool) -> Result<WorkspaceSnapshotDto> {
        let paths: Vec<String> = {
            let guard = self
                .inner
                .store
                .lock()
                .map_err(|_| anyhow::anyhow!("项目清册锁已损坏"))?;
            guard.projects().iter().map(|p| p.path.clone()).collect()
        };
        let batch = self.inner.engine.probe_batch(&paths, force);
        let _ = self.inner.shared_cache.merge_write_summaries(&batch);
        let _ = self.inner.shared_cache.enforce_lru_limits();
        if let Ok(mut map) = self.inner.summaries.lock() {
            map.clear();
            for s in batch {
                map.insert(path_compare_key(&s.path), s);
            }
        }
        if let Ok(mut dirty) = self.inner.dirty_queue.lock() {
            dirty.clear();
        }
        self.bump_revision();
        self.list_projects()
    }

    pub fn probe_one_project(&self, raw_path: &str, force: bool) -> Result<ProjectSummary> {
        let norm = normalize_project_path(raw_path);
        if norm.is_empty() {
            bail!("项目路径不能为空");
        }
        let summary = self.inner.engine.probe_one(&norm, force);
        let _ = self
            .inner
            .shared_cache
            .merge_write_summaries(std::slice::from_ref(&summary));
        let key = path_compare_key(&summary.path);
        if let Ok(mut map) = self.inner.summaries.lock() {
            map.insert(key.clone(), summary.clone());
        }
        if let Ok(mut dirty) = self.inner.dirty_queue.lock() {
            dirty.remove(&key);
        }
        self.bump_revision();
        Ok(summary)
    }

    pub fn add_project(&self, raw_path: &str) -> Result<AddProjectResultDto> {
        let (entry, is_new, all_paths) = {
            let mut guard = self
                .inner
                .store
                .lock()
                .map_err(|_| anyhow::anyhow!("项目清册锁已损坏"))?;
            let (entry, is_new) = guard.add_project(raw_path)?;
            let _ = guard.touch_last_opened(&entry.path);
            let paths: Vec<String> = guard.projects().iter().map(|p| p.path.clone()).collect();
            (entry, is_new, paths)
        };

        let summary = self.inner.engine.probe_one(&entry.path, true);
        let _ = self
            .inner
            .shared_cache
            .merge_write_summaries(std::slice::from_ref(&summary));
        if let Ok(mut map) = self.inner.summaries.lock() {
            map.insert(path_compare_key(&entry.path), summary);
        }
        self.sync_watcher_projects(&all_paths, Some(&entry.path));
        self.bump_revision();

        Ok(AddProjectResultDto {
            entry,
            is_new,
            workspace: self.list_projects()?,
        })
    }

    pub fn add_projects_batch(&self, paths: &[String]) -> Result<BatchAddResultDto> {
        let mut entries = Vec::new();
        for raw in paths {
            let norm = normalize_project_path(raw);
            if norm.is_empty() || !Path::new(&norm).is_dir() {
                continue;
            }
            entries.push(ProjectEntry {
                path: norm,
                name: String::new(),
                pinned: false,
                added_at: 0,
                last_opened: 0,
                note: None,
            });
        }

        let (added_count, all_paths) = {
            let mut guard = self
                .inner
                .store
                .lock()
                .map_err(|_| anyhow::anyhow!("项目清册锁已损坏"))?;
            let added = guard.upsert_entries(entries)?;
            let all: Vec<String> = guard.projects().iter().map(|p| p.path.clone()).collect();
            (added, all)
        };

        let probed = self.inner.engine.probe_batch(&all_paths, false);
        let _ = self.inner.shared_cache.merge_write_summaries(&probed);
        if let Ok(mut map) = self.inner.summaries.lock() {
            for s in probed {
                map.insert(path_compare_key(&s.path), s);
            }
        }
        self.sync_watcher_projects(&all_paths, None);
        self.bump_revision();

        Ok(BatchAddResultDto {
            added_count,
            workspace: self.list_projects()?,
        })
    }

    pub fn remove_project(&self, raw_path: &str) -> Result<RemoveProjectResultDto> {
        let (snapshot, all_paths, active_after) = {
            let mut guard = self
                .inner
                .store
                .lock()
                .map_err(|_| anyhow::anyhow!("项目清册锁已损坏"))?;
            let snap = guard.remove_project(raw_path)?;
            let all: Vec<String> = guard.projects().iter().map(|p| p.path.clone()).collect();
            let active = guard.last_project().map(ToOwned::to_owned);
            (snap, all, active)
        };

        let removed_name = snapshot.as_ref().map(|s| s.entry.name.clone());
        let removed = snapshot.is_some();
        if let Some(snap) = snapshot {
            let key = path_compare_key(&snap.entry.path);
            let _ = self.inner.shared_cache.clear_repo(&snap.entry.path);
            self.inner.shared_cache.remove_summary(&snap.entry.path);
            self.inner.engine.invalidate(&snap.entry.path);
            crate::service::cache_hub::invalidate_repo_memory_cache(&snap.entry.path);
            if let Ok(mut map) = self.inner.summaries.lock() {
                map.remove(&key);
            }
            if let Ok(mut slot) = self.inner.last_removed.lock() {
                *slot = Some(snap);
            }
            self.sync_watcher_projects(&all_paths, active_after.as_deref());
            self.bump_revision();
        }

        Ok(RemoveProjectResultDto {
            removed,
            removed_name,
            workspace: self.list_projects()?,
        })
    }

    pub fn undo_remove_project(&self) -> Result<WorkspaceSnapshotDto> {
        let maybe_snap = self
            .inner
            .last_removed
            .lock()
            .ok()
            .and_then(|mut g| g.take());
        let Some(snap) = maybe_snap else {
            return self.list_projects();
        };

        let restored_path = snap.entry.path.clone();
        let all_paths = {
            let mut guard = self
                .inner
                .store
                .lock()
                .map_err(|_| anyhow::anyhow!("项目清册锁已损坏"))?;
            let _ = guard.undo_remove(snap)?;
            guard
                .projects()
                .iter()
                .map(|p| p.path.clone())
                .collect::<Vec<_>>()
        };

        let summary = self.inner.engine.probe_one(&restored_path, true);
        let _ = self
            .inner
            .shared_cache
            .merge_write_summaries(std::slice::from_ref(&summary));
        if let Ok(mut map) = self.inner.summaries.lock() {
            map.insert(path_compare_key(&restored_path), summary);
        }
        self.sync_watcher_projects(&all_paths, Some(&restored_path));
        self.bump_revision();
        self.list_projects()
    }

    pub fn toggle_pin_project(&self, raw_path: &str) -> Result<WorkspaceSnapshotDto> {
        {
            let mut guard = self
                .inner
                .store
                .lock()
                .map_err(|_| anyhow::anyhow!("项目清册锁已损坏"))?;
            let _ = guard.toggle_pin(raw_path)?;
        }
        self.bump_revision();
        self.list_projects()
    }

    pub fn select_project(&self, raw_path: Option<&str>) -> Result<WorkspaceSnapshotDto> {
        let normalized = raw_path
            .map(normalize_project_path)
            .filter(|s| !s.is_empty());

        {
            let mut guard = self
                .inner
                .store
                .lock()
                .map_err(|_| anyhow::anyhow!("项目清册锁已损坏"))?;
            if let Some(ref p) = normalized {
                if !guard.touch_last_opened(p)? {
                    guard.set_last_project(Some(p))?;
                }
            } else {
                guard.set_last_project(None)?;
            }
        }

        if let Ok(mut w) = self.inner.watcher.lock()
            && let Some(watcher) = w.as_mut()
        {
            watcher.set_active_project(normalized.as_deref());
        }

        let mut ui = self.inner.ui_store.load();
        ui.last_selected_project = normalized;
        let _ = self.inner.ui_store.save(&ui);

        self.bump_revision();
        self.list_projects()
    }

    pub fn update_project_note(
        &self,
        raw_path: &str,
        note: Option<String>,
    ) -> Result<WorkspaceSnapshotDto> {
        {
            let mut guard = self
                .inner
                .store
                .lock()
                .map_err(|_| anyhow::anyhow!("项目清册锁已损坏"))?;
            let _ = guard.update_note(raw_path, note)?;
        }
        self.bump_revision();
        self.list_projects()
    }

    pub fn scan_parent_directory(&self, parent_dir: &str) -> Result<Vec<ScannedProjectCandidate>> {
        let norm = normalize_project_path(parent_dir);
        if norm.is_empty() {
            bail!("待扫描父目录路径不能为空");
        }
        let existing = {
            let guard = self
                .inner
                .store
                .lock()
                .map_err(|_| anyhow::anyhow!("项目清册锁已损坏"))?;
            guard.existing_keys()
        };
        scan_parent_directory(Path::new(&norm), &existing)
    }

    pub fn preview_legacy_import(&self) -> LegacyImportPreview {
        preview_legacy_plugins()
    }

    pub fn import_legacy_plugins(&self) -> Result<ImportLegacyResultDto> {
        let (report, all_paths) = {
            let mut guard = self
                .inner
                .store
                .lock()
                .map_err(|_| anyhow::anyhow!("项目清册锁已损坏"))?;
            let report = import_from_legacy_plugins(&mut guard)?;
            let all: Vec<String> = guard.projects().iter().map(|p| p.path.clone()).collect();
            (report, all)
        };

        let probed = self.inner.engine.probe_batch(&all_paths, false);
        let _ = self.inner.shared_cache.merge_write_summaries(&probed);
        if let Ok(mut map) = self.inner.summaries.lock() {
            for s in probed {
                map.insert(path_compare_key(&s.path), s);
            }
        }
        self.sync_watcher_projects(&all_paths, None);
        self.bump_revision();

        Ok(ImportLegacyResultDto {
            report,
            workspace: self.list_projects()?,
        })
    }

    pub fn get_ui_state(&self) -> UiLayoutState {
        self.inner.ui_store.load()
    }

    pub fn all_projects_cloned(&self) -> Vec<ProjectEntry> {
        self.inner
            .store
            .lock()
            .map(|s| s.projects().to_vec())
            .unwrap_or_default()
    }

    pub fn nav_push(&self, target: NavigationTarget) -> crate::service::NavStateDto {
        if let Ok(mut hist) = self.inner.nav_history.lock() {
            hist.push(target);
            return crate::service::NavStateDto::from_history(&hist);
        }
        crate::service::NavStateDto::default()
    }

    pub fn nav_back(&self) -> crate::service::NavMoveResultDto {
        if let Ok(mut hist) = self.inner.nav_history.lock() {
            let target = hist.back();
            return crate::service::NavMoveResultDto {
                target,
                state: crate::service::NavStateDto::from_history(&hist),
            };
        }
        crate::service::NavMoveResultDto::default()
    }

    pub fn nav_forward(&self) -> crate::service::NavMoveResultDto {
        if let Ok(mut hist) = self.inner.nav_history.lock() {
            let target = hist.forward();
            return crate::service::NavMoveResultDto {
                target,
                state: crate::service::NavStateDto::from_history(&hist),
            };
        }
        crate::service::NavMoveResultDto::default()
    }

    pub fn nav_state(&self) -> crate::service::NavStateDto {
        if let Ok(hist) = self.inner.nav_history.lock() {
            return crate::service::NavStateDto::from_history(&hist);
        }
        crate::service::NavStateDto::default()
    }

    pub fn save_ui_state(&self, mut state: UiLayoutState) -> Result<UiLayoutState> {
        state.sidebar_width = state.sidebar_width.clamp(
            crate::model::metrics::MIN_SIDEBAR_WIDTH,
            crate::model::metrics::MAX_SIDEBAR_WIDTH,
        );
        state.ui_zoom = crate::storage::clamp_ui_zoom(state.ui_zoom);
        self.inner.ui_store.save(&state)?;
        self.bump_revision();
        Ok(state)
    }

    fn bump_revision(&self) -> u64 {
        self.inner.revision.fetch_add(1, Ordering::SeqCst) + 1
    }

    fn build_state_signature(&self) -> StateSignatureDto {
        let rev = self.inner.revision.load(Ordering::SeqCst);
        let mut dirty_projects: Vec<String> = self
            .inner
            .dirty_queue
            .lock()
            .map(|g| g.iter().cloned().collect())
            .unwrap_or_default();
        dirty_projects.sort();
        let proj_count = self
            .inner
            .store
            .lock()
            .map(|g| g.projects().len())
            .unwrap_or(0);
        StateSignatureDto {
            revision: rev,
            signature: format!("r{rev}-n{proj_count}-d{}", dirty_projects.len()),
            dirty_projects,
        }
    }

    fn start_watcher(&self, initial_paths: &[String], active_path: Option<&str>) {
        let Ok((mut watcher, rx)) = ProjectWatcher::start(DEFAULT_DEBOUNCE_WINDOW) else {
            logging::warn("service", "初始化项目文件监听器失败，将回退为手动刷新");
            return;
        };
        watcher.set_active_project(active_path);
        watcher.set_watched_projects(initial_paths);
        if let Ok(mut guard) = self.inner.watcher.lock() {
            *guard = Some(watcher);
        }

        let inner_weak = Arc::downgrade(&self.inner);
        let _ = thread::Builder::new()
            .name("projects-mgr-service-events".to_string())
            .spawn(move || {
                while let Ok(WatchEvent::ProjectDirty(changed_path)) = rx.recv() {
                    let Some(inner) = inner_weak.upgrade() else {
                        break;
                    };
                    inner.engine.invalidate(&changed_path);
                    crate::service::cache_hub::invalidate_repo_git_caches(
                        &changed_path,
                        Some(&inner.shared_cache),
                    );
                    let summary = inner.engine.probe_one(&changed_path, true);
                    let _ = inner
                        .shared_cache
                        .merge_write_summaries(std::slice::from_ref(&summary));
                    let key = path_compare_key(&summary.path);
                    if let Ok(mut map) = inner.summaries.lock() {
                        map.insert(key.clone(), summary.clone());
                    }
                    if let Ok(mut dq) = inner.dirty_queue.lock() {
                        dq.insert(key);
                    }
                    let rev = inner.revision.fetch_add(1, Ordering::SeqCst) + 1;
                    let sig = StateSignatureDto {
                        revision: rev,
                        signature: format!("r{rev}-updated"),
                        dirty_projects: vec![summary.path.clone()],
                    };
                    let listener = inner.listener.lock().ok().and_then(|g| g.clone());
                    if let Some(cb) = listener {
                        cb(ServiceEvent::ProjectUpdated {
                            path: summary.path.clone(),
                            summary: Box::new(summary),
                            state_signature: sig,
                        });
                    }
                }
            });
    }

    fn sync_watcher_projects(&self, all_paths: &[String], active_override: Option<&str>) {
        if let Ok(mut guard) = self.inner.watcher.lock()
            && let Some(watcher) = guard.as_mut()
        {
            if let Some(act) = active_override {
                watcher.set_active_project(Some(act));
            }
            watcher.set_watched_projects(all_paths);
        }
    }

    /// 冷启动命中共享磁盘摘要后，在后台线程异步全量刷新并回写共享磁盘，零阻塞主界面首屏渲染
    fn spawn_startup_background_refresh(&self, initial_paths: Vec<String>) {
        let inner_weak = Arc::downgrade(&self.inner);
        let _ = thread::Builder::new()
            .name("projects-mgr-startup-probe".to_string())
            .spawn(move || {
                let Some(inner) = inner_weak.upgrade() else {
                    return;
                };
                let refreshed = inner.engine.probe_batch(&initial_paths, false);
                let _ = inner.shared_cache.merge_write_summaries(&refreshed);
                let _ = inner.shared_cache.enforce_lru_limits();

                let mut changed_items: Vec<ProjectSummary> = Vec::new();
                if let Ok(mut map) = inner.summaries.lock() {
                    for fresh in refreshed {
                        let key = path_compare_key(&fresh.path);
                        let same_core = map.get(&key).is_some_and(|prev| {
                            prev.exists == fresh.exists
                                && prev.git == fresh.git
                                && prev.steps == fresh.steps
                        });
                        map.insert(key, fresh.clone());
                        if !same_core {
                            changed_items.push(fresh);
                        }
                    }
                }

                if changed_items.is_empty() {
                    return;
                }
                let rev = inner.revision.fetch_add(1, Ordering::SeqCst) + 1;
                let listener = inner.listener.lock().ok().and_then(|g| g.clone());
                if let Some(cb) = listener {
                    for summary in changed_items {
                        let sig = StateSignatureDto {
                            revision: rev,
                            signature: format!("r{rev}-bg-refresh"),
                            dirty_projects: vec![summary.path.clone()],
                        };
                        cb(ServiceEvent::ProjectUpdated {
                            path: summary.path.clone(),
                            summary: Box::new(summary),
                            state_signature: sig,
                        });
                    }
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ThemeId;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn pure_workspace_service_lifecycle_and_signature_tracking() {
        let tmp = TempDir::new().unwrap();
        let state_dir = tmp.path().join("state");
        let parent_dir = tmp.path().join("repos");
        let repo_a = parent_dir.join("alpha");
        let repo_b = parent_dir.join("beta");
        fs::create_dir_all(repo_a.join(".git")).unwrap();
        fs::create_dir_all(repo_b.join(".agents").join("steps")).unwrap();

        let svc = WorkspaceService::new_in_dir(state_dir).unwrap();
        let boot = svc.get_bootstrap().unwrap();
        assert!(boot.workspace.projects.is_empty());
        let rev0 = boot.workspace.state_signature.revision;

        // 扫描父目录发现 2 个项目
        let scanned = svc
            .scan_parent_directory(&parent_dir.to_string_lossy())
            .unwrap();
        assert_eq!(scanned.len(), 2);

        // 单条添加 + 置顶 + 移除 + 撤销恢复
        let added = svc.add_project(&repo_a.to_string_lossy()).unwrap();
        assert!(added.is_new);
        assert_eq!(added.workspace.projects.len(), 1);
        assert!(added.workspace.state_signature.revision > rev0);

        let pinned = svc.toggle_pin_project(&repo_a.to_string_lossy()).unwrap();
        assert!(pinned.projects[0].pinned);

        let removed = svc.remove_project(&repo_a.to_string_lossy()).unwrap();
        assert!(removed.removed);
        assert!(removed.workspace.projects.is_empty());
        assert!(removed.workspace.can_undo_remove);

        let undone = svc.undo_remove_project().unwrap();
        assert_eq!(undone.projects.len(), 1);
        assert!(undone.projects[0].pinned);

        // 批量添加与 UI 状态持久化
        let batch = svc
            .add_projects_batch(&[
                repo_a.to_string_lossy().to_string(),
                repo_b.to_string_lossy().to_string(),
            ])
            .unwrap();
        assert_eq!(batch.added_count, 1);
        assert_eq!(batch.workspace.projects.len(), 2);

        let mut ui = svc.get_ui_state();
        ui.theme_id = ThemeId::CleanWhite;
        ui.sidebar_width = 330.0;
        let saved = svc.save_ui_state(ui).unwrap();
        assert_eq!(saved.theme_id, ThemeId::CleanWhite);
        assert_eq!(svc.get_ui_state().sidebar_width, 330.0);
    }

    #[test]
    fn cold_start_shares_disk_summaries_across_hosts_and_clears_on_remove() {
        let tmp = TempDir::new().unwrap();
        let tauri_data_dir = tmp.path().join("tauri_data");
        let agy_data_dir = tmp.path().join("agy_data");
        let shared_cache_dir = tmp.path().join("shared_cache_v1");

        let repo_a = tmp.path().join("alpha");
        fs::create_dir_all(repo_a.join(".agents").join("steps")).unwrap();
        let repo_str = repo_a.to_string_lossy().to_string();

        // 1. 实例 A（模拟 Tauri 客户端）添加项目并自动将摘要写入跨宿主共享缓存
        let svc_tauri = WorkspaceService::new(CliOptions {
            state_dir: Some(tauri_data_dir),
            cache_dir: Some(shared_cache_dir.clone()),
            ..Default::default()
        })
        .unwrap();
        svc_tauri.add_project(&repo_str).unwrap();
        svc_tauri
            .shared_cache()
            .write_repo_entry(&repo_str, "steps_doc", "fp-1", None, &"sample")
            .unwrap();
        let stats_before = svc_tauri.cache_stats();
        assert!(stats_before.has_summaries_cache);
        assert_eq!(stats_before.repo_count, 1);

        // 2. 实例 B（模拟 AGY 插件，不同 --data-dir 但共享同一缓存目录）预先有同一项目清册
        let mut agy_store = ProjectStore::open_in_dir(agy_data_dir.clone()).unwrap();
        agy_store.add_project(&repo_str).unwrap();
        drop(agy_store);

        let svc_agy = WorkspaceService::new(CliOptions {
            state_dir: Some(agy_data_dir),
            cache_dir: Some(shared_cache_dir),
            ..Default::default()
        })
        .unwrap();
        let snap = svc_agy.list_projects().unwrap();
        let key = path_compare_key(&repo_str);
        let hit = snap
            .summaries
            .get(&key)
            .expect("跨宿主冷启动应立即从共享磁盘摘要命中项目状态");
        assert!(hit.exists);
        assert!(hit.steps.has_steps_dir);

        // 3. 移除项目同步清理该项目缓存分片；手动清空全部缓存生效
        svc_tauri.remove_project(&repo_str).unwrap();
        assert_eq!(svc_tauri.cache_stats().repo_count, 0);

        let cleared = svc_agy.clear_cache(None).unwrap();
        assert_eq!(cleared.repo_count, 0);
        assert!(!cleared.has_summaries_cache);
    }
}
