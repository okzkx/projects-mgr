//! 跨项目并发轻量摘要采集引擎：受控并发池 + 短时 TTL 缓存，单项目异常绝不拖垮整批。

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chrono::Utc;
use rayon::prelude::*;

use crate::model::{GitSummary, ProjectSummary, StepsSummary, normalize_project_path, path_compare_key};
use crate::monitor::git_probe::{DEFAULT_GIT_PROBE_TIMEOUT, probe_git_summary};
use crate::monitor::steps_probe::probe_steps_summary_with_branch;

/// 默认摘要缓存有效期（避免短时间内高频重复扫盘与反复调用 git）
pub const DEFAULT_CACHE_TTL: Duration = Duration::from_secs(3);

/// 默认并发探测最大工作线程数
pub const DEFAULT_CONCURRENCY: usize = 6;

struct CachedEntry {
    summary: ProjectSummary,
    fetched_at: Instant,
}

/// 跨项目并发轻量监控引擎
pub struct MonitorEngine {
    pool: rayon::ThreadPool,
    cache: Arc<Mutex<HashMap<String, CachedEntry>>>,
    cache_ttl: Duration,
    git_timeout: Duration,
}

impl Default for MonitorEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl MonitorEngine {
    pub fn new() -> Self {
        Self::with_options(DEFAULT_CONCURRENCY, DEFAULT_CACHE_TTL, DEFAULT_GIT_PROBE_TIMEOUT)
    }

    pub fn with_options(concurrency: usize, cache_ttl: Duration, git_timeout: Duration) -> Self {
        let workers = concurrency.clamp(1, 16);
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(workers)
            .thread_name(|idx| format!("projects-mgr-probe-{idx}"))
            .build()
            .expect("初始化监控探测线程池失败");

        Self {
            pool,
            cache: Arc::new(Mutex::new(HashMap::new())),
            cache_ttl,
            git_timeout,
        }
    }

    /// 探测单个项目（优先命中未过期短时缓存，`force = true` 强制重采）
    pub fn probe_one(&self, raw_path: &str, force: bool) -> ProjectSummary {
        let norm = normalize_project_path(raw_path);
        let key = path_compare_key(&norm);

        if !force
            && let Ok(guard) = self.cache.lock()
            && let Some(hit) = guard.get(&key)
            && hit.fetched_at.elapsed() < self.cache_ttl
        {
            return hit.summary.clone();
        }

        let summary = probe_project_uncached(&norm, self.git_timeout);
        if let Ok(mut guard) = self.cache.lock() {
            guard.insert(
                key,
                CachedEntry {
                    summary: summary.clone(),
                    fetched_at: Instant::now(),
                },
            );
        }
        summary
    }

    /// 批量并发探测多个项目，单个失效目录不影响其他项目，返回结果按输入顺序一一对应
    pub fn probe_batch(&self, paths: &[String], force: bool) -> Vec<ProjectSummary> {
        let cache = Arc::clone(&self.cache);
        let cache_ttl = self.cache_ttl;
        let git_timeout = self.git_timeout;

        self.pool.install(|| {
            paths
                .par_iter()
                .map(|raw| {
                    let norm = normalize_project_path(raw);
                    let key = path_compare_key(&norm);
                    if !force
                        && let Ok(guard) = cache.lock()
                        && let Some(hit) = guard.get(&key)
                        && hit.fetched_at.elapsed() < cache_ttl
                    {
                        return hit.summary.clone();
                    }
                    let summary = probe_project_uncached(&norm, git_timeout);
                    if let Ok(mut guard) = cache.lock() {
                        guard.insert(
                            key,
                            CachedEntry {
                                summary: summary.clone(),
                                fetched_at: Instant::now(),
                            },
                        );
                    }
                    summary
                })
                .collect()
        })
    }

    /// 使单个项目缓存失效（例如收到文件监听变更通知后）
    pub fn invalidate(&self, raw_path: &str) {
        let key = path_compare_key(raw_path);
        if let Ok(mut guard) = self.cache.lock() {
            guard.remove(&key);
        }
    }

    /// 清空全部缓存
    pub fn clear_cache(&self) {
        if let Ok(mut guard) = self.cache.lock() {
            guard.clear();
        }
    }
}

fn probe_project_uncached(norm_path: &str, git_timeout: Duration) -> ProjectSummary {
    let path = Path::new(norm_path);
    let now_ms = Utc::now().timestamp_millis();

    if !path.is_dir() {
        return ProjectSummary {
            path: norm_path.to_string(),
            exists: false,
            git: GitSummary::default(),
            steps: StepsSummary::default(),
            collected_at_ms: now_ms,
        };
    }

    let git = probe_git_summary(path, git_timeout);
    let steps = probe_steps_summary_with_branch(path, git.branch.as_deref());

    ProjectSummary {
        path: norm_path.to_string(),
        exists: true,
        git,
        steps,
        collected_at_ms: now_ms,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::process::Command;
    use tempfile::TempDir;

    fn run_git(dir: &Path, args: &[&str]) {
        let mut cmd = Command::new("git");
        cmd.args(args).current_dir(dir);
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        let status = cmd.status().expect("执行 git 测试命令失败");
        assert!(status.success(), "git {:?} 执行失败", args);
    }

    #[test]
    fn probes_mixed_project_batch_concurrently_without_blocking() {
        let tmp = TempDir::new().unwrap();

        // 1. 普通目录
        let plain_dir = tmp.path().join("plain-dir");
        fs::create_dir_all(&plain_dir).unwrap();

        // 2. 真实 Git 临时仓库（含已提交、暂存、未暂存与未跟踪文件）
        let git_dir = tmp.path().join("real-git-repo");
        fs::create_dir_all(&git_dir).unwrap();
        run_git(&git_dir, &["init", "-b", "main"]);
        run_git(&git_dir, &["config", "user.email", "test@example.com"]);
        run_git(&git_dir, &["config", "user.name", "Tester"]);
        fs::write(git_dir.join("a.txt"), "hello").unwrap();
        fs::write(git_dir.join("b.txt"), "world").unwrap();
        run_git(&git_dir, &["add", "a.txt", "b.txt"]);
        run_git(&git_dir, &["commit", "-m", "init"]);
        // 制造 1 staged + 1 unstaged + 1 untracked
        fs::write(git_dir.join("a.txt"), "hello staged").unwrap();
        run_git(&git_dir, &["add", "a.txt"]);
        fs::write(git_dir.join("b.txt"), "world modified").unwrap();
        fs::write(git_dir.join("c.txt"), "new untracked").unwrap();

        // 3. 含历史路径但不含 .agents/steps 的目录
        let legacy_dir = tmp.path().join("legacy-steps-dir");
        fs::create_dir_all(legacy_dir.join(".agents").join("docs").join("开发步骤")).unwrap();

        // 4. 失效不存在路径
        let missing_dir = tmp.path().join("does-not-exist-404");

        // 5. 本工程自身（真实含 Git 与 .agents/steps）
        let self_repo = Path::new(env!("CARGO_MANIFEST_DIR"));

        let engine = MonitorEngine::new();
        let batch = engine.probe_batch(
            &[
                plain_dir.to_string_lossy().to_string(),
                git_dir.to_string_lossy().to_string(),
                legacy_dir.to_string_lossy().to_string(),
                missing_dir.to_string_lossy().to_string(),
                self_repo.to_string_lossy().to_string(),
            ],
            true,
        );

        assert_eq!(batch.len(), 5);

        // 普通目录
        assert!(batch[0].exists);
        assert!(!batch[0].git.is_repo);
        assert!(!batch[0].steps.has_steps_dir);

        // 真实临时 Git 仓库
        assert!(batch[1].exists);
        assert!(batch[1].git.is_repo);
        assert_eq!(batch[1].git.branch.as_deref(), Some("main"));
        assert_eq!(batch[1].git.staged, 1);
        assert_eq!(batch[1].git.unstaged, 1);
        assert_eq!(batch[1].git.untracked, 1);
        assert_eq!(batch[1].git.total_dirty(), 3);

        // 历史路径目录严禁识别为有步骤目录
        assert!(batch[2].exists);
        assert!(!batch[2].steps.has_steps_dir);

        // 失效路径安全降级
        assert!(!batch[3].exists);

        // 本工程自身
        assert!(batch[4].exists);
        assert!(batch[4].git.is_repo);
        assert!(batch[4].steps.has_steps_dir);
        assert!(batch[4].steps.total_steps >= 10);
        assert!(batch[4].steps.total_segments >= 31);
    }
}
