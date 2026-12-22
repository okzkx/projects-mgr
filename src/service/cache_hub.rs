//! 三大专题纯 Rust 双层缓存枢纽（L1 进程内热缓存 + L2 本机跨宿主共享磁盘缓存）：
//! - 客户端（Tauri）、AGY MCP 插件与 CLI 共同复用同一套 L2 磁盘分片与确定性 SHA-256 指纹；
//! - 将「开发步骤文档解析（按 `steps_fp`）」「步骤↔Git 追踪图（按 `steps_fp + git_history_fp`）」
//!   「Git 初始包（按 `worktree_fp + steps_fp`）」与「文件目录树 Git 角标（按 `worktree_fp` + 短时 TTL）」
//!   解耦分层缓存，并提供按仓库或全量精准失效接口。

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use chrono::Utc;

use crate::files::{GitFileBadgeMap, GitFileStatus};
use crate::git::{StepGitTrackerData, build_step_git_tracker};
use crate::model::{normalize_project_path, path_compare_key};
use crate::service::files::FilesGitBadgesDto;
use crate::service::git::GitLoadBundleDto;
use crate::service::steps::StepsWorkspaceDto;
use crate::steps::{StepsWorkspaceData, parse_steps_workspace};
use crate::storage::{
    SharedCache, compute_git_fast_fingerprint, compute_steps_fingerprint, default_shared_cache,
};

/// L1 进程内热缓存每类最多保留的仓库条目数
const MAX_L1_ENTRIES: usize = 32;

/// 文件树 Git 角标 L1/L2 在同一 `worktree_fp` 下的短时有效期（兼顾未暂存编辑感知与展开秒开）
pub const FILES_GIT_BADGES_TTL: Duration = Duration::from_secs(4);

pub const KIND_STEPS_DOC: &str = "steps_doc";
pub const KIND_STEPS_TRACKER: &str = "steps_tracker";
pub const KIND_STEPS_WORKSPACE: &str = "steps_workspace";
pub const KIND_GIT_BUNDLE: &str = "git_bundle";
pub const KIND_FILES_GIT_BADGES: &str = "files_git_badges";

#[derive(Clone)]
struct L1Item<T> {
    fingerprint: String,
    secondary_fingerprint: Option<String>,
    cached_at_ms: i64,
    touched: Instant,
    value: T,
}

#[derive(Default)]
struct MemoryCacheHub {
    steps_doc: HashMap<String, L1Item<StepsWorkspaceData>>,
    steps_tracker: HashMap<String, L1Item<StepGitTrackerData>>,
    steps_workspace: HashMap<String, L1Item<StepsWorkspaceDto>>,
    git_bundle: HashMap<String, L1Item<GitLoadBundleDto>>,
    files_badges: HashMap<String, L1Item<GitFileBadgeMap>>,
}

static MEMORY_HUB: OnceLock<Mutex<MemoryCacheHub>> = OnceLock::new();

fn memory_hub() -> &'static Mutex<MemoryCacheHub> {
    MEMORY_HUB.get_or_init(|| Mutex::new(MemoryCacheHub::default()))
}

fn evict_if_needed<T>(map: &mut HashMap<String, L1Item<T>>) {
    if map.len() < MAX_L1_ENTRIES {
        return;
    }
    if let Some(oldest_key) = map
        .iter()
        .min_by_key(|(_, item)| item.touched)
        .map(|(k, _)| k.clone())
    {
        map.remove(&oldest_key);
    }
}

/// 缓存命中来源标记
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CacheHitSource {
    Memory,
    Disk,
    Fresh,
}

impl CacheHitSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Memory => "memory",
            Self::Disk => "disk",
            Self::Fresh => "fresh",
        }
    }
}

/// 解析本次操作应使用的共享磁盘缓存（显式传入用于隔离测试，否则自动落本机公共共享目录）
fn resolve_disk_cache(explicit: Option<&SharedCache>) -> Option<SharedCache> {
    if let Some(c) = explicit {
        return Some(c.clone());
    }
    default_shared_cache().ok()
}

/// 清空进程内 L1 某个仓库的全部热缓存（不影响磁盘或其他仓库）
pub fn invalidate_repo_memory_cache(repo_path: &str) {
    let key = path_compare_key(repo_path);
    if let Ok(mut hub) = memory_hub().lock() {
        hub.steps_doc.remove(&key);
        hub.steps_tracker.remove(&key);
        hub.steps_workspace.remove(&key);
        hub.git_bundle.retain(|k, _| !k.starts_with(&key));
        hub.files_badges.remove(&key);
    }
}

/// 清空全进程 L1 热缓存（常用于全量清缓存或测试模拟冷进程）
pub fn invalidate_all_memory_cache() {
    if let Ok(mut hub) = memory_hub().lock() {
        hub.steps_doc.clear();
        hub.steps_tracker.clear();
        hub.steps_workspace.clear();
        hub.git_bundle.clear();
        hub.files_badges.clear();
    }
}

/// Git 写操作成功或检测到仓库变更后精准失效：清理 Git 初始包、步骤追踪、步骤快照与目录角标，保留纯文档解析缓存
pub fn invalidate_repo_git_caches(repo_path: &str, disk_override: Option<&SharedCache>) {
    let key = path_compare_key(repo_path);
    if let Ok(mut hub) = memory_hub().lock() {
        hub.steps_tracker.remove(&key);
        hub.steps_workspace.remove(&key);
        hub.git_bundle.retain(|k, _| !k.starts_with(&key));
        hub.files_badges.remove(&key);
    }
    if let Some(disk) = resolve_disk_cache(disk_override) {
        disk.remove_repo_entry(repo_path, KIND_GIT_BUNDLE);
        disk.remove_repo_entry(repo_path, KIND_FILES_GIT_BADGES);
        // `steps_tracker` / `steps_workspace` 的指纹包含 `git_history_fp`，若发生提交/切分支也会自动失效；
        // 这里主动删除可保证同一毫秒内连续操作亦绝无旧数据残留
        disk.remove_repo_entry(repo_path, KIND_STEPS_TRACKER);
        disk.remove_repo_entry(repo_path, KIND_STEPS_WORKSPACE);
    }
}

/// 文件写入/新建/重命名后精准失效目录角标、Git 初始包，若位于 `.agents/steps` 则一并失效步骤缓存
pub fn invalidate_repo_files_caches(
    repo_path: &str,
    touched_rel_path: Option<&str>,
    disk_override: Option<&SharedCache>,
) {
    let key = path_compare_key(repo_path);
    let touches_steps = touched_rel_path.is_some_and(|p| {
        let norm = p.replace('\\', "/");
        norm.starts_with(".agents/steps") || norm.starts_with(".agents/docs")
    });
    if let Ok(mut hub) = memory_hub().lock() {
        hub.files_badges.remove(&key);
        hub.git_bundle.retain(|k, _| !k.starts_with(&key));
        if touches_steps {
            hub.steps_doc.remove(&key);
            hub.steps_tracker.remove(&key);
            hub.steps_workspace.remove(&key);
        }
    }
    if let Some(disk) = resolve_disk_cache(disk_override) {
        disk.remove_repo_entry(repo_path, KIND_FILES_GIT_BADGES);
        disk.remove_repo_entry(repo_path, KIND_GIT_BUNDLE);
        if touches_steps {
            disk.remove_repo_entry(repo_path, KIND_STEPS_DOC);
            disk.remove_repo_entry(repo_path, KIND_STEPS_TRACKER);
            disk.remove_repo_entry(repo_path, KIND_STEPS_WORKSPACE);
        }
    }
}

/// 读取或解析 `.agents/steps` 文档基座（按 `steps_fp` 双层缓存，仅文档变动时重解析）
pub fn load_steps_doc_cached(
    root: &Path,
    steps_fp: &str,
    force_refresh: bool,
    disk_override: Option<&SharedCache>,
) -> (StepsWorkspaceData, CacheHitSource) {
    let norm = normalize_project_path(&root.to_string_lossy());
    let key = path_compare_key(&norm);
    let use_l1 = disk_override.is_none();

    if !force_refresh {
        if use_l1
            && let Ok(mut hub) = memory_hub().lock()
            && let Some(item) = hub.steps_doc.get_mut(&key)
            && item.fingerprint == steps_fp
        {
            item.touched = Instant::now();
            return (item.value.clone(), CacheHitSource::Memory);
        }
        if let Some(disk) = resolve_disk_cache(disk_override)
            && let Some(env) =
                disk.read_repo_matching::<StepsWorkspaceData>(&norm, KIND_STEPS_DOC, steps_fp)
        {
            if use_l1 && let Ok(mut hub) = memory_hub().lock() {
                evict_if_needed(&mut hub.steps_doc);
                hub.steps_doc.insert(
                    key,
                    L1Item {
                        fingerprint: steps_fp.to_string(),
                        secondary_fingerprint: None,
                        cached_at_ms: env.updated_at_ms,
                        touched: Instant::now(),
                        value: env.payload.clone(),
                    },
                );
            }
            return (env.payload, CacheHitSource::Disk);
        }
    }

    let parsed = parse_steps_workspace(root);
    let now_ms = Utc::now().timestamp_millis();
    if use_l1 && let Ok(mut hub) = memory_hub().lock() {
        evict_if_needed(&mut hub.steps_doc);
        hub.steps_doc.insert(
            key,
            L1Item {
                fingerprint: steps_fp.to_string(),
                secondary_fingerprint: None,
                cached_at_ms: now_ms,
                touched: Instant::now(),
                value: parsed.clone(),
            },
        );
    }
    if let Some(disk) = resolve_disk_cache(disk_override) {
        let _ = disk.write_repo_entry(&norm, KIND_STEPS_DOC, steps_fp, None, &parsed);
    }
    (parsed, CacheHitSource::Fresh)
}

/// 读取或计算 `StepGitTrackerData`（按 `steps_fp + git_history_fp` 双层缓存，彻底消除 Git 专题重复 3～4 次全量扫描）
pub fn load_step_git_tracker_cached(
    root: &Path,
    ws: &StepsWorkspaceData,
    steps_fp: &str,
    git_history_fp: &str,
    force_refresh: bool,
    disk_override: Option<&SharedCache>,
) -> (StepGitTrackerData, CacheHitSource) {
    let norm = normalize_project_path(&root.to_string_lossy());
    let key = path_compare_key(&norm);
    let combined_fp = format!("{steps_fp}:{git_history_fp}");
    let use_l1 = disk_override.is_none();

    if !force_refresh {
        if use_l1
            && let Ok(mut hub) = memory_hub().lock()
            && let Some(item) = hub.steps_tracker.get_mut(&key)
            && item.fingerprint == combined_fp
        {
            item.touched = Instant::now();
            return (item.value.clone(), CacheHitSource::Memory);
        }
        if let Some(disk) = resolve_disk_cache(disk_override)
            && let Some(env) = disk.read_repo_matching::<StepGitTrackerData>(
                &norm,
                KIND_STEPS_TRACKER,
                &combined_fp,
            )
        {
            if use_l1 && let Ok(mut hub) = memory_hub().lock() {
                evict_if_needed(&mut hub.steps_tracker);
                hub.steps_tracker.insert(
                    key,
                    L1Item {
                        fingerprint: combined_fp.clone(),
                        secondary_fingerprint: Some(git_history_fp.to_string()),
                        cached_at_ms: env.updated_at_ms,
                        touched: Instant::now(),
                        value: env.payload.clone(),
                    },
                );
            }
            return (env.payload, CacheHitSource::Disk);
        }
    }

    let tracker = build_step_git_tracker(root, ws);
    let now_ms = Utc::now().timestamp_millis();
    if use_l1 && let Ok(mut hub) = memory_hub().lock() {
        evict_if_needed(&mut hub.steps_tracker);
        hub.steps_tracker.insert(
            key,
            L1Item {
                fingerprint: combined_fp.clone(),
                secondary_fingerprint: Some(git_history_fp.to_string()),
                cached_at_ms: now_ms,
                touched: Instant::now(),
                value: tracker.clone(),
            },
        );
    }
    if let Some(disk) = resolve_disk_cache(disk_override) {
        let _ = disk.write_repo_entry(
            &norm,
            KIND_STEPS_TRACKER,
            &combined_fp,
            Some(git_history_fp),
            &tracker,
        );
    }
    (tracker, CacheHitSource::Fresh)
}

/// 便捷入口：为 Git 专题（概览、提交列表、提交详情）按双层缓存加载可选步骤追踪图，彻底避免重复解析 `.agents/steps` 与 `git log --all -n 400`
pub fn load_optional_step_tracker_cached(
    root: &Path,
    disk_override: Option<&SharedCache>,
) -> Option<StepGitTrackerData> {
    if !root.join(".agents").join("steps").is_dir() {
        return None;
    }
    let steps_fp = compute_steps_fingerprint(root);
    let git_fp = compute_git_fast_fingerprint(root);
    let norm = normalize_project_path(&root.to_string_lossy());
    let key = path_compare_key(&norm);
    let combined_fp = format!("{steps_fp}:{}", git_fp.history_fp);
    let use_l1 = disk_override.is_none();

    // 快路径：tracker 已在 L1 或 L2 命中时，连 `steps_doc` 都无需反序列化
    if use_l1
        && let Ok(mut hub) = memory_hub().lock()
        && let Some(item) = hub.steps_tracker.get_mut(&key)
        && item.fingerprint == combined_fp
    {
        item.touched = Instant::now();
        return Some(item.value.clone());
    }
    if let Some(disk) = resolve_disk_cache(disk_override)
        && let Some(env) =
            disk.read_repo_matching::<StepGitTrackerData>(&norm, KIND_STEPS_TRACKER, &combined_fp)
    {
        if use_l1 && let Ok(mut hub) = memory_hub().lock() {
            evict_if_needed(&mut hub.steps_tracker);
            hub.steps_tracker.insert(
                key,
                L1Item {
                    fingerprint: combined_fp,
                    secondary_fingerprint: Some(git_fp.history_fp),
                    cached_at_ms: env.updated_at_ms,
                    touched: Instant::now(),
                    value: env.payload.clone(),
                },
            );
        }
        return Some(env.payload);
    }

    let (ws, _) = load_steps_doc_cached(root, &steps_fp, false, disk_override);
    if !ws.has_steps_dir {
        return None;
    }
    let (tracker, _) =
        load_step_git_tracker_cached(root, &ws, &steps_fp, &git_fp.history_fp, false, disk_override);
    Some(tracker)
}

/// 读取双层缓存中的 `StepsWorkspaceDto`（支持精确匹配指纹或 `prefer_cache` 先秒出旧快照）
pub fn read_steps_workspace_cached(
    repo_path: &str,
    combined_fp: &str,
    allow_stale: bool,
    disk_override: Option<&SharedCache>,
) -> Option<(StepsWorkspaceDto, CacheHitSource, i64, bool)> {
    let norm = normalize_project_path(repo_path);
    let key = path_compare_key(&norm);
    let use_l1 = disk_override.is_none();

    if use_l1
        && let Ok(mut hub) = memory_hub().lock()
        && let Some(item) = hub.steps_workspace.get_mut(&key)
    {
        let exact = item.fingerprint == combined_fp;
        if exact || allow_stale {
            item.touched = Instant::now();
            return Some((item.value.clone(), CacheHitSource::Memory, item.cached_at_ms, !exact));
        }
    }

    if let Some(disk) = resolve_disk_cache(disk_override)
        && let Some(env) = disk.read_repo_entry::<StepsWorkspaceDto>(&norm, KIND_STEPS_WORKSPACE)
    {
        let exact = env.fingerprint == combined_fp;
        if exact || allow_stale {
            if exact && use_l1 && let Ok(mut hub) = memory_hub().lock() {
                evict_if_needed(&mut hub.steps_workspace);
                hub.steps_workspace.insert(
                    key,
                    L1Item {
                        fingerprint: env.fingerprint.clone(),
                        secondary_fingerprint: env.secondary_fingerprint.clone(),
                        cached_at_ms: env.updated_at_ms,
                        touched: Instant::now(),
                        value: env.payload.clone(),
                    },
                );
            }
            return Some((env.payload, CacheHitSource::Disk, env.updated_at_ms, !exact));
        }
    }

    None
}

/// 回写 `StepsWorkspaceDto` 至 L1 与 L2 共享缓存
pub fn write_steps_workspace_cached(
    repo_path: &str,
    combined_fp: &str,
    steps_fp: &str,
    dto: &StepsWorkspaceDto,
    disk_override: Option<&SharedCache>,
) -> i64 {
    let norm = normalize_project_path(repo_path);
    let key = path_compare_key(&norm);
    let now_ms = Utc::now().timestamp_millis();
    let use_l1 = disk_override.is_none();

    if use_l1 && let Ok(mut hub) = memory_hub().lock() {
        evict_if_needed(&mut hub.steps_workspace);
        hub.steps_workspace.insert(
            key,
            L1Item {
                fingerprint: combined_fp.to_string(),
                secondary_fingerprint: Some(steps_fp.to_string()),
                cached_at_ms: now_ms,
                touched: Instant::now(),
                value: dto.clone(),
            },
        );
    }
    if let Some(disk) = resolve_disk_cache(disk_override) {
        let _ = disk.write_repo_entry(
            &norm,
            KIND_STEPS_WORKSPACE,
            combined_fp,
            Some(steps_fp),
            dto,
        );
    }
    now_ms
}

/// 读取 L1/L2 缓存的 Git 初始包（仅限默认过滤视图写盘共享；支持 `allow_stale` 实现 SWR 先秒开）
pub fn read_git_bundle_cached(
    repo_path: &str,
    l1_subkey: &str,
    worktree_fp: &str,
    steps_fp: &str,
    is_default_view: bool,
    allow_stale: bool,
    disk_override: Option<&SharedCache>,
) -> Option<(GitLoadBundleDto, CacheHitSource, i64, bool)> {
    let norm = normalize_project_path(repo_path);
    let repo_key = path_compare_key(&norm);
    let full_key = format!("{repo_key}::{l1_subkey}");
    let use_l1 = disk_override.is_none();

    if use_l1
        && let Ok(mut hub) = memory_hub().lock()
        && let Some(item) = hub.git_bundle.get_mut(&full_key)
    {
        let exact = item.fingerprint == worktree_fp
            && item.secondary_fingerprint.as_deref() == Some(steps_fp);
        if exact || allow_stale {
            item.touched = Instant::now();
            return Some((item.value.clone(), CacheHitSource::Memory, item.cached_at_ms, !exact));
        }
    }

    if is_default_view
        && let Some(disk) = resolve_disk_cache(disk_override)
        && let Some(env) = disk.read_repo_entry::<GitLoadBundleDto>(&norm, KIND_GIT_BUNDLE)
    {
        let exact = env.fingerprint == worktree_fp
            && env.secondary_fingerprint.as_deref() == Some(steps_fp);
        if exact || allow_stale {
            if exact && use_l1 && let Ok(mut hub) = memory_hub().lock() {
                evict_if_needed(&mut hub.git_bundle);
                hub.git_bundle.insert(
                    full_key,
                    L1Item {
                        fingerprint: env.fingerprint.clone(),
                        secondary_fingerprint: env.secondary_fingerprint.clone(),
                        cached_at_ms: env.updated_at_ms,
                        touched: Instant::now(),
                        value: env.payload.clone(),
                    },
                );
            }
            return Some((env.payload, CacheHitSource::Disk, env.updated_at_ms, !exact));
        }
    }

    None
}

/// 回写 Git 初始包至 L1（默认视图同步写入 L2 跨宿主共享磁盘）
pub fn write_git_bundle_cached(
    repo_path: &str,
    l1_subkey: &str,
    worktree_fp: &str,
    steps_fp: &str,
    is_default_view: bool,
    dto: &GitLoadBundleDto,
    disk_override: Option<&SharedCache>,
) -> i64 {
    let norm = normalize_project_path(repo_path);
    let repo_key = path_compare_key(&norm);
    let full_key = format!("{repo_key}::{l1_subkey}");
    let now_ms = Utc::now().timestamp_millis();
    let use_l1 = disk_override.is_none();

    if use_l1 && let Ok(mut hub) = memory_hub().lock() {
        evict_if_needed(&mut hub.git_bundle);
        hub.git_bundle.insert(
            full_key,
            L1Item {
                fingerprint: worktree_fp.to_string(),
                secondary_fingerprint: Some(steps_fp.to_string()),
                cached_at_ms: now_ms,
                touched: Instant::now(),
                value: dto.clone(),
            },
        );
    }
    if is_default_view && let Some(disk) = resolve_disk_cache(disk_override) {
        let _ = disk.write_repo_entry(
            &norm,
            KIND_GIT_BUNDLE,
            worktree_fp,
            Some(steps_fp),
            dto,
        );
    }
    now_ms
}

/// 读取或采集目录树 Git 角标映射（基于 `worktree_fp` + 短时 TTL，消除展开目录重复 `git status`）
pub fn load_files_git_badges_cached(
    root: &Path,
    force_refresh: bool,
    disk_override: Option<&SharedCache>,
) -> GitFileBadgeMap {
    let norm = normalize_project_path(&root.to_string_lossy());
    let key = path_compare_key(&norm);
    let git_fp = compute_git_fast_fingerprint(root);
    if !git_fp.is_repo {
        return GitFileBadgeMap::default();
    }
    let use_l1 = disk_override.is_none();

    if !force_refresh {
        if use_l1
            && let Ok(mut hub) = memory_hub().lock()
            && let Some(item) = hub.files_badges.get_mut(&key)
            && item.fingerprint == git_fp.worktree_fp
            && item.touched.elapsed() < FILES_GIT_BADGES_TTL
        {
            return item.value.clone();
        }
        if let Some(disk) = resolve_disk_cache(disk_override)
            && let Some(env) = disk.read_repo_matching::<FilesGitBadgesDto>(
                &norm,
                KIND_FILES_GIT_BADGES,
                &git_fp.worktree_fp,
            )
        {
            let age_ms = Utc::now()
                .timestamp_millis()
                .saturating_sub(env.updated_at_ms);
            if age_ms >= 0 && (age_ms as u64) < FILES_GIT_BADGES_TTL.as_millis() as u64 {
                let rebuilt = badge_map_from_dto(&env.payload);
                if use_l1 && let Ok(mut hub) = memory_hub().lock() {
                    evict_if_needed(&mut hub.files_badges);
                    hub.files_badges.insert(
                        key,
                        L1Item {
                            fingerprint: git_fp.worktree_fp.clone(),
                            secondary_fingerprint: None,
                            cached_at_ms: env.updated_at_ms,
                            touched: Instant::now(),
                            value: rebuilt.clone(),
                        },
                    );
                }
                return rebuilt;
            }
        }
    }

    let fresh = crate::files::collect_git_badge_map(root);
    let now_ms = Utc::now().timestamp_millis();
    if use_l1 && let Ok(mut hub) = memory_hub().lock() {
        evict_if_needed(&mut hub.files_badges);
        hub.files_badges.insert(
            key,
            L1Item {
                fingerprint: git_fp.worktree_fp.clone(),
                secondary_fingerprint: None,
                cached_at_ms: now_ms,
                touched: Instant::now(),
                value: fresh.clone(),
            },
        );
    }
    if let Some(disk) = resolve_disk_cache(disk_override) {
        let dto = FilesGitBadgesDto {
            is_repo: fresh.is_repo,
            files: fresh
                .file_statuses
                .iter()
                .map(|(k, v)| (k.clone(), v.badge_char().to_string()))
                .collect(),
            dirs: fresh
                .dir_statuses
                .iter()
                .map(|(k, v)| (k.clone(), v.badge_char().to_string()))
                .collect(),
        };
        let _ = disk.write_repo_entry(
            &norm,
            KIND_FILES_GIT_BADGES,
            &git_fp.worktree_fp,
            None,
            &dto,
        );
    }
    fresh
}

fn badge_map_from_dto(dto: &FilesGitBadgesDto) -> GitFileBadgeMap {
    let parse_char = |s: &str| match s {
        "!" => Some(GitFileStatus::Conflicted),
        "M" => Some(GitFileStatus::Modified),
        "A" => Some(GitFileStatus::Added),
        "R" => Some(GitFileStatus::Renamed),
        "D" => Some(GitFileStatus::Deleted),
        "?" => Some(GitFileStatus::Untracked),
        _ => None,
    };
    let mut map = GitFileBadgeMap {
        is_repo: dto.is_repo,
        file_statuses: HashMap::with_capacity(dto.files.len()),
        dir_statuses: HashMap::with_capacity(dto.dirs.len()),
    };
    for (k, v) in &dto.files {
        if let Some(st) = parse_char(v) {
            map.file_statuses.insert(k.clone(), st);
        }
    }
    for (k, v) in &dto.dirs {
        if let Some(st) = parse_char(v) {
            map.dir_statuses.insert(k.clone(), st);
        }
    }
    map
}
