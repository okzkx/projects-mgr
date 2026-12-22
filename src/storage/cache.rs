//! 跨宿主共享磁盘缓存底座：
//! Tauri 桌面客户端、Antigravity（AGY）MCP 插件、CLI 及未来宿主共用同一套本机公共磁盘缓存目录
//! （默认 `%LOCALAPPDATA%\projects-mgr\shared-cache\v1`，与 `--data-dir` 宿主隔离目录解耦），
//! 按仓库路径 SHA-256 分片原子替换写盘，仅存可随时推导的只读快照，严禁落盘至被监控工程目录或缓存任何密钥凭据。

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use anyhow::{Context, Result};
use chrono::Utc;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::model::{ProjectSummary, normalize_project_path, path_compare_key};
use crate::storage::APP_DATA_DIR_NAME;
use crate::storage::atomic::atomic_write_json_no_backup;

/// 当前共享缓存结构版本号；不匹配时自动视作未命中并就地重建
pub const CACHE_FORMAT_VERSION: u32 = 1;

/// 共享缓存根目录环境变量覆盖名
pub const SHARED_CACHE_ENV_VAR: &str = "PROJECTS_MGR_CACHE_DIR";

/// 默认最多保留的缓存项目分片数
pub const DEFAULT_MAX_CACHED_REPOS: usize = 64;

/// 默认共享缓存总容量上限（64 MiB）
pub const DEFAULT_MAX_CACHE_BYTES: u64 = 64 * 1024 * 1024;

/// 单个仓库缓存分片的统一信封
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheEnvelope<T> {
    pub version: u32,
    pub repo_path: String,
    pub kind: String,
    pub fingerprint: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secondary_fingerprint: Option<String>,
    pub updated_at_ms: i64,
    pub payload: T,
}

/// 跨宿主共享项目摘要快照信封（`<cache_root>/summaries.json`）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedSummariesEnvelope {
    pub version: u32,
    pub updated_at_ms: i64,
    #[serde(default)]
    pub entries: HashMap<String, ProjectSummary>,
}

impl Default for CachedSummariesEnvelope {
    fn default() -> Self {
        Self {
            version: CACHE_FORMAT_VERSION,
            updated_at_ms: 0,
            entries: HashMap::new(),
        }
    }
}

/// 仓库分片访问元数据（用于 LRU 淘汰与统计）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepoCacheMeta {
    pub version: u32,
    pub repo_path: String,
    pub last_accessed_ms: i64,
}

/// 共享缓存运行统计信息（供前端设置面板与调试核验展示）
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SharedCacheStatsDto {
    pub cache_dir: String,
    pub repo_count: usize,
    pub entry_count: usize,
    pub total_bytes: u64,
    pub has_summaries_cache: bool,
}

/// 解析本机公共跨宿主共享缓存目录：
/// 1. 若调用方显式指定（如 `--cache-dir` 或单测临时目录），直接使用该目录；
/// 2. 否则若设置环境变量 `PROJECTS_MGR_CACHE_DIR`，使用环境变量路径；
/// 3. 否则统一落盘到 `%LOCALAPPDATA%\projects-mgr\shared-cache\v1`（不受 `--data-dir` 影响）。
pub fn resolve_shared_cache_dir(explicit_override: Option<&Path>) -> Result<PathBuf> {
    let dir = if let Some(custom) = explicit_override {
        custom.to_path_buf()
    } else if let Some(env_dir) = std::env::var_os(SHARED_CACHE_ENV_VAR)
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
    {
        env_dir
    } else {
        dirs::data_local_dir()
            .or_else(dirs::config_dir)
            .context("无法定位系统本地应用数据目录")?
            .join(APP_DATA_DIR_NAME)
            .join("shared-cache")
            .join(format!("v{CACHE_FORMAT_VERSION}"))
    };

    fs::create_dir_all(&dir)
        .with_context(|| format!("创建跨宿主共享缓存目录失败: {}", dir.display()))?;
    Ok(dir)
}

/// 进程级全局默认共享缓存单例配置（供不持有 `WorkspaceService` 的无状态纯服务/CLI 直接复用）
static GLOBAL_CACHE_OVERRIDE: OnceLock<Mutex<Option<PathBuf>>> = OnceLock::new();

/// 设置当前进程的共享缓存目录覆写（例如启动时传入 `--cache-dir`）
pub fn configure_process_shared_cache_dir(dir: Option<PathBuf>) {
    let lock = GLOBAL_CACHE_OVERRIDE.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = lock.lock() {
        *guard = dir;
    }
}

/// 获取当前进程默认的 `SharedCache` 实例（优先采用进程级覆写，其次环境变量，否则本机公共共享目录）
pub fn default_shared_cache() -> Result<SharedCache> {
    let override_dir = GLOBAL_CACHE_OVERRIDE
        .get_or_init(|| Mutex::new(None))
        .lock()
        .ok()
        .and_then(|g| g.clone());
    SharedCache::open(override_dir.as_deref())
}

/// 跨宿主共享磁盘缓存引擎（线程安全、可克隆，无外部数据库与常驻进程依赖）
#[derive(Clone, Debug)]
pub struct SharedCache {
    root: PathBuf,
    max_repos: usize,
    max_bytes: u64,
    summaries_lock: Arc<Mutex<()>>,
}

impl SharedCache {
    /// 打开共享缓存根目录（显式传 `None` 时自动定位本机跨宿主公共目录）
    pub fn open(explicit_override: Option<&Path>) -> Result<Self> {
        let root = resolve_shared_cache_dir(explicit_override)?;
        Ok(Self::in_resolved_dir(root))
    }

    /// 直接在已确定的目录中构造共享缓存（常用于测试隔离或指定缓存路径）
    pub fn in_dir(root: PathBuf) -> Result<Self> {
        fs::create_dir_all(&root)
            .with_context(|| format!("创建共享缓存目录失败: {}", root.display()))?;
        Ok(Self::in_resolved_dir(root))
    }

    fn in_resolved_dir(root: PathBuf) -> Self {
        Self {
            root,
            max_repos: DEFAULT_MAX_CACHED_REPOS,
            max_bytes: DEFAULT_MAX_CACHE_BYTES,
            summaries_lock: Arc::new(Mutex::new(())),
        }
    }

    /// 自定义 LRU 容量上限（便于测试或高级配置）
    pub fn with_limits(mut self, max_repos: usize, max_bytes: u64) -> Self {
        self.max_repos = max_repos.max(1);
        self.max_bytes = max_bytes.max(1024);
        self
    }

    pub fn root_dir(&self) -> &Path {
        &self.root
    }

    /// 计算项目路径的 16 位稳定 SHA-256 分片标识（跨大小写/斜杠一致）
    pub fn repo_shard_id(repo_path: &str) -> String {
        let key = path_compare_key(repo_path);
        let digest = Sha256::digest(key.as_bytes());
        hex_prefix_16(&digest)
    }

    pub fn repos_dir(&self) -> PathBuf {
        self.root.join("repos")
    }

    pub fn repo_dir(&self, repo_path: &str) -> PathBuf {
        self.repos_dir().join(Self::repo_shard_id(repo_path))
    }

    pub fn entry_path(&self, repo_path: &str, kind: &str) -> PathBuf {
        let safe_kind = sanitize_kind(kind);
        self.repo_dir(repo_path).join(format!("{safe_kind}.json"))
    }

    pub fn summaries_path(&self) -> PathBuf {
        self.root.join("summaries.json")
    }

    /// 读取指定仓库与类型的缓存信封；文件缺失、损坏、版本不符或路径哈希碰撞时静默清理并返回 `None`
    pub fn read_repo_entry<T: DeserializeOwned>(
        &self,
        repo_path: &str,
        kind: &str,
    ) -> Option<CacheEnvelope<T>> {
        let path = self.entry_path(repo_path, kind);
        let raw = fs::read(&path).ok()?;
        match serde_json::from_slice::<CacheEnvelope<T>>(&raw) {
            Ok(env) => {
                if env.version != CACHE_FORMAT_VERSION {
                    let _ = fs::remove_file(&path);
                    return None;
                }
                if path_compare_key(&env.repo_path) != path_compare_key(repo_path) {
                    return None;
                }
                Some(env)
            }
            Err(_) => {
                // 损坏或截断文件静默自愈，避免卡死后续读取
                let _ = fs::remove_file(&path);
                None
            }
        }
    }

    /// 读取并校验主指纹是否完全匹配；不匹配则返回 `None`
    pub fn read_repo_matching<T: DeserializeOwned>(
        &self,
        repo_path: &str,
        kind: &str,
        expected_fingerprint: &str,
    ) -> Option<CacheEnvelope<T>> {
        let env = self.read_repo_entry::<T>(repo_path, kind)?;
        if env.fingerprint == expected_fingerprint {
            Some(env)
        } else {
            None
        }
    }

    /// 原子写入指定仓库与类型的缓存信封，并更新分片访问时间元数据
    pub fn write_repo_entry<T: Serialize>(
        &self,
        repo_path: &str,
        kind: &str,
        fingerprint: &str,
        secondary_fingerprint: Option<&str>,
        payload: &T,
    ) -> Result<()> {
        let norm_repo = normalize_project_path(repo_path);
        let now_ms = Utc::now().timestamp_millis();
        let envelope = CacheEnvelope {
            version: CACHE_FORMAT_VERSION,
            repo_path: norm_repo.clone(),
            kind: sanitize_kind(kind),
            fingerprint: fingerprint.to_string(),
            secondary_fingerprint: secondary_fingerprint.map(ToOwned::to_owned),
            updated_at_ms: now_ms,
            payload,
        };
        let target = self.entry_path(&norm_repo, kind);
        atomic_write_json_no_backup(&target, &envelope)?;
        self.touch_repo_meta(&norm_repo, now_ms);
        Ok(())
    }

    /// 删除指定仓库下的单个缓存条目
    pub fn remove_repo_entry(&self, repo_path: &str, kind: &str) {
        let path = self.entry_path(repo_path, kind);
        let _ = fs::remove_file(path);
    }

    /// 清除单个仓库的全部缓存分片目录
    pub fn clear_repo(&self, repo_path: &str) -> Result<bool> {
        let dir = self.repo_dir(repo_path);
        if dir.exists() {
            fs::remove_dir_all(&dir)
                .with_context(|| format!("清理项目共享缓存失败: {}", dir.display()))?;
            return Ok(true);
        }
        Ok(false)
    }

    /// 清空全部共享缓存（包括所有项目分片与全局摘要快照）
    pub fn clear_all(&self) -> Result<()> {
        let repos = self.repos_dir();
        if repos.exists() {
            let _ = fs::remove_dir_all(&repos);
        }
        let summaries = self.summaries_path();
        if summaries.exists() {
            let _ = fs::remove_file(&summaries);
        }
        Ok(())
    }

    /// 读取跨宿主共享项目摘要快照；损坏或版本不符时自动清理并回退空映射
    pub fn read_summaries(&self) -> HashMap<String, ProjectSummary> {
        let path = self.summaries_path();
        let Ok(raw) = fs::read(&path) else {
            return HashMap::new();
        };
        match serde_json::from_slice::<CachedSummariesEnvelope>(&raw) {
            Ok(env) if env.version == CACHE_FORMAT_VERSION => env.entries,
            _ => {
                let _ = fs::remove_file(&path);
                HashMap::new()
            }
        }
    }

    /// 将一批项目摘要合并写入共享摘要快照（保留其他宿主已有项目记录，不相互覆盖清空）
    pub fn merge_write_summaries(&self, summaries: &[ProjectSummary]) -> Result<()> {
        let _guard = self.summaries_lock.lock().ok();
        let mut current = self.read_summaries();
        for summary in summaries {
            current.insert(path_compare_key(&summary.path), summary.clone());
        }
        let envelope = CachedSummariesEnvelope {
            version: CACHE_FORMAT_VERSION,
            updated_at_ms: Utc::now().timestamp_millis(),
            entries: current,
        };
        atomic_write_json_no_backup(&self.summaries_path(), &envelope)
    }

    /// 从共享摘要快照中移除指定项目
    pub fn remove_summary(&self, repo_path: &str) {
        let _guard = self.summaries_lock.lock().ok();
        let mut current = self.read_summaries();
        if current.remove(&path_compare_key(repo_path)).is_some() {
            let envelope = CachedSummariesEnvelope {
                version: CACHE_FORMAT_VERSION,
                updated_at_ms: Utc::now().timestamp_millis(),
                entries: current,
            };
            let _ = atomic_write_json_no_backup(&self.summaries_path(), &envelope);
        }
    }

    fn touch_repo_meta(&self, norm_repo: &str, now_ms: i64) {
        let meta = RepoCacheMeta {
            version: CACHE_FORMAT_VERSION,
            repo_path: norm_repo.to_string(),
            last_accessed_ms: now_ms,
        };
        let meta_path = self.repo_dir(norm_repo).join("_meta.json");
        let _ = atomic_write_json_no_backup(&meta_path, &meta);
    }

    /// 统计当前共享缓存的目录、已缓存项目数、缓存文件条目数与总占用字节数
    pub fn stats(&self) -> SharedCacheStatsDto {
        let mut stats = SharedCacheStatsDto {
            cache_dir: self.root.display().to_string(),
            ..Default::default()
        };

        let summaries_path = self.summaries_path();
        if let Ok(meta) = fs::metadata(&summaries_path)
            && meta.is_file()
        {
            stats.has_summaries_cache = true;
            stats.entry_count += 1;
            stats.total_bytes += meta.len();
        }

        let repos_dir = self.repos_dir();
        if let Ok(rd) = fs::read_dir(&repos_dir) {
            for entry in rd.flatten() {
                let p = entry.path();
                if !p.is_dir() {
                    continue;
                }
                let mut repo_files = 0usize;
                if let Ok(inner_rd) = fs::read_dir(&p) {
                    for f in inner_rd.flatten() {
                        let fp = f.path();
                        if !fp.is_file() {
                            continue;
                        }
                        if let Ok(m) = f.metadata() {
                            stats.total_bytes += m.len();
                        }
                        let name = f.file_name().to_string_lossy().to_string();
                        if name != "_meta.json" && name.ends_with(".json") {
                            repo_files += 1;
                        }
                    }
                }
                if repo_files > 0 {
                    stats.repo_count += 1;
                    stats.entry_count += repo_files;
                }
            }
        }

        stats
    }

    /// 按最近访问时间执行 LRU 淘汰治理：当项目数超过 `max_repos` 或总占用超过 `max_bytes` 时优先清理最久未访问的分片
    pub fn enforce_lru_limits(&self) -> usize {
        let repos_dir = self.repos_dir();
        let Ok(rd) = fs::read_dir(&repos_dir) else {
            return 0;
        };

        struct ShardInfo {
            dir: PathBuf,
            last_accessed_ms: i64,
            bytes: u64,
        }

        let mut shards: Vec<ShardInfo> = Vec::new();
        let mut total_bytes: u64 = fs::metadata(self.summaries_path())
            .map(|m| m.len())
            .unwrap_or(0);

        for entry in rd.flatten() {
            let dir = entry.path();
            if !dir.is_dir() {
                continue;
            }
            let mut bytes = 0u64;
            let mut fallback_mtime_ms = 0i64;
            if let Ok(files) = fs::read_dir(&dir) {
                for f in files.flatten() {
                    if let Ok(m) = f.metadata() {
                        if m.is_file() {
                            bytes += m.len();
                        }
                        if let Ok(mod_t) = m.modified()
                            && let Ok(dur) = mod_t.duration_since(std::time::UNIX_EPOCH)
                        {
                            let ms = dur.as_millis() as i64;
                            if ms > fallback_mtime_ms {
                                fallback_mtime_ms = ms;
                            }
                        }
                    }
                }
            }
            let meta_ms = fs::read(dir.join("_meta.json"))
                .ok()
                .and_then(|raw| serde_json::from_slice::<RepoCacheMeta>(&raw).ok())
                .map(|m| m.last_accessed_ms)
                .unwrap_or(fallback_mtime_ms);
            total_bytes += bytes;
            shards.push(ShardInfo {
                dir,
                last_accessed_ms: meta_ms,
                bytes,
            });
        }

        if shards.len() <= self.max_repos && total_bytes <= self.max_bytes {
            return 0;
        }

        // 最久未访问的排在最前面
        shards.sort_by_key(|s| s.last_accessed_ms);

        let mut evicted = 0usize;
        let mut remaining_repos = shards.len();
        for shard in shards {
            if remaining_repos <= self.max_repos && total_bytes <= self.max_bytes {
                break;
            }
            if fs::remove_dir_all(&shard.dir).is_ok() {
                evicted += 1;
                remaining_repos = remaining_repos.saturating_sub(1);
                total_bytes = total_bytes.saturating_sub(shard.bytes);
            }
        }
        evicted
    }
}

fn sanitize_kind(kind: &str) -> String {
    let cleaned: String = kind
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "entry".to_string()
    } else {
        cleaned
    }
}

fn hex_prefix_16(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(16);
    for b in bytes.iter().take(8) {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;
    use tempfile::TempDir;

    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    struct SamplePayload {
        label: String,
        count: u32,
    }

    #[test]
    fn cross_host_instances_share_same_cache_directory_independently_of_data_dir() {
        let tmp = TempDir::new().unwrap();
        let shared_root = tmp.path().join("shared-cache-v1");
        let repo = tmp.path().join("demo-repo");
        fs::create_dir_all(&repo).unwrap();
        let repo_str = repo.to_string_lossy().to_string();

        // 模拟 Tauri 客户端实例写入
        let client_cache = SharedCache::in_dir(shared_root.clone()).unwrap();
        client_cache
            .write_repo_entry(
                &repo_str,
                "steps_doc",
                "fp-abc-123",
                None,
                &SamplePayload {
                    label: "from-tauri".to_string(),
                    count: 42,
                },
            )
            .unwrap();

        // 模拟 AGY 插件独立实例读取（大小写/斜杠差异同样命中）
        let agy_cache = SharedCache::in_dir(shared_root).unwrap();
        let alt_path = repo_str.replace('\\', "/");
        let hit = agy_cache
            .read_repo_matching::<SamplePayload>(&alt_path, "steps_doc", "fp-abc-123")
            .expect("跨宿主实例应 100% 命中同一份共享缓存");
        assert_eq!(hit.payload.label, "from-tauri");
        assert_eq!(hit.payload.count, 42);

        // 指纹不匹配应返回 None
        assert!(
            agy_cache
                .read_repo_matching::<SamplePayload>(&alt_path, "steps_doc", "fp-changed")
                .is_none()
        );
    }

    #[test]
    fn corrupt_and_mismatched_version_cache_self_heals_silently() {
        let tmp = TempDir::new().unwrap();
        let cache = SharedCache::in_dir(tmp.path().join("cache")).unwrap();
        let repo = r"C:\Work\SampleRepo";

        // 写入截断损坏 JSON
        let target = cache.entry_path(repo, "git_bundle");
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(&target, b"{broken json...").unwrap();
        assert!(cache.read_repo_entry::<SamplePayload>(repo, "git_bundle").is_none());
        assert!(!target.exists(), "损坏缓存文件应被自动删除自愈");

        // 写入旧版本号 JSON
        let stale_ver = serde_json::json!({
            "version": 999,
            "repo_path": repo,
            "kind": "git_bundle",
            "fingerprint": "fp",
            "updated_at_ms": 1,
            "payload": { "label": "old", "count": 1 }
        });
        fs::write(&target, serde_json::to_vec(&stale_ver).unwrap()).unwrap();
        assert!(cache.read_repo_entry::<SamplePayload>(repo, "git_bundle").is_none());
        assert!(!target.exists(), "版本不匹配缓存应自动清理");
    }

    #[test]
    fn concurrent_writes_never_corrupt_shared_cache_file() {
        let tmp = TempDir::new().unwrap();
        let cache = SharedCache::in_dir(tmp.path().join("concurrent")).unwrap();
        let repo = r"F:\Work\ConcurrentRepo";

        let mut handles = Vec::new();
        for worker in 0..6u32 {
            let c = cache.clone();
            let r = repo.to_string();
            handles.push(thread::spawn(move || {
                for step in 0..10u32 {
                    c.write_repo_entry(
                        &r,
                        "concurrent_kind",
                        &format!("fp-{worker}-{step}"),
                        None,
                        &SamplePayload {
                            label: format!("w{worker}-s{step}"),
                            count: worker * 100 + step,
                        },
                    )
                    .expect("并发原子写盘不应失败");
                }
            }));
        }
        for h in handles {
            h.join().unwrap();
        }

        let final_env = cache
            .read_repo_entry::<SamplePayload>(repo, "concurrent_kind")
            .expect("并发写结束后缓存文件应保持完整有效 JSON");
        assert!(final_env.payload.label.starts_with('w'));
    }

    #[test]
    fn lru_eviction_removes_oldest_repos_first() {
        let tmp = TempDir::new().unwrap();
        let cache = SharedCache::in_dir(tmp.path().join("lru"))
            .unwrap()
            .with_limits(2, 1024 * 1024);

        for (idx, name) in ["repo-old", "repo-mid", "repo-new"].iter().enumerate() {
            let r = format!(r"C:\Repos\{name}");
            cache
                .write_repo_entry(
                    &r,
                    "steps_doc",
                    "fp",
                    None,
                    &SamplePayload {
                        label: (*name).to_string(),
                        count: idx as u32,
                    },
                )
                .unwrap();
            // 显式写入不同访问时间确保淘汰顺序确定
            let meta = RepoCacheMeta {
                version: CACHE_FORMAT_VERSION,
                repo_path: r.clone(),
                last_accessed_ms: 1000 + (idx as i64) * 500,
            };
            let meta_path = cache.repo_dir(&r).join("_meta.json");
            atomic_write_json_no_backup(&meta_path, &meta).unwrap();
        }

        let evicted = cache.enforce_lru_limits();
        assert_eq!(evicted, 1);
        assert!(cache.read_repo_entry::<SamplePayload>(r"C:\Repos\repo-old", "steps_doc").is_none());
        assert!(cache.read_repo_entry::<SamplePayload>(r"C:\Repos\repo-mid", "steps_doc").is_some());
        assert!(cache.read_repo_entry::<SamplePayload>(r"C:\Repos\repo-new", "steps_doc").is_some());

        let stats = cache.stats();
        assert_eq!(stats.repo_count, 2);
        assert_eq!(stats.entry_count, 2);
        assert!(stats.total_bytes > 0);
    }
}
