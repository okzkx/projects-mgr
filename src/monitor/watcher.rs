//! 目录变更防抖监听底座：监听受控数量的项目目录，在防抖窗口内合并高频写入事件。

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use anyhow::Result;
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};

use crate::logging;
use crate::model::{normalize_project_path, path_compare_key};

/// 同时监听的最大活跃项目数上限（防几十个项目耗尽 Windows 文件监听句柄）
pub const MAX_WATCHED_PROJECTS: usize = 16;

/// 按 LRU 优先级选出最多 `max_watchers` 个去重监听路径：始终将当前激活项目置顶保留，超限淘汰最久未用项。
pub fn select_lru_watched_paths(
    candidates: &[String],
    active: Option<&str>,
    max_watchers: usize,
) -> Vec<String> {
    if max_watchers == 0 {
        return Vec::new();
    }
    let mut selected = Vec::with_capacity(max_watchers.min(candidates.len() + 1));
    let mut seen = HashSet::new();

    if let Some(act) = active {
        let norm = normalize_project_path(act);
        if !norm.is_empty() {
            let key = path_compare_key(&norm);
            if seen.insert(key) {
                selected.push(norm);
            }
        }
    }

    for raw in candidates {
        if selected.len() >= max_watchers {
            break;
        }
        let norm = normalize_project_path(raw);
        if norm.is_empty() {
            continue;
        }
        let key = path_compare_key(&norm);
        if seen.insert(key) {
            selected.push(norm);
        }
    }

    selected
}

/// 默认防抖合并窗口
pub const DEFAULT_DEBOUNCE_WINDOW: Duration = Duration::from_millis(300);

/// 监听对外发出的轻量变更事件
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WatchEvent {
    ProjectDirty(String),
}

struct WatchedRoot {
    norm_path: String,
    key: String,
    watch_paths: Vec<PathBuf>,
}

/// 过滤高频构建噪声目录与 `.git` 内部易变文件，防止监听抖动
pub fn should_ignore_watch_path(path: &Path) -> bool {
    let mut prev_was_git = false;
    for comp in path.components() {
        let name = comp.as_os_str().to_string_lossy();
        let lower = name.to_ascii_lowercase();
        if prev_was_git {
            if matches!(
                lower.as_str(),
                "objects" | "logs" | "hooks" | "info" | "commit_editmsg" | "index.lock" | "fetch_head"
            ) {
                return true;
            }
            prev_was_git = false;
            continue;
        }
        if lower == ".git" {
            prev_was_git = true;
            continue;
        }
        if matches!(
            lower.as_str(),
            "target"
                | "node_modules"
                | "dist"
                | "build"
                | ".next"
                | ".nuxt"
                | ".cache"
                | "__pycache__"
                | ".venv"
                | "library"
                | "temp"
        ) {
            return true;
        }
    }
    if let Some(fname) = path.file_name().map(|f| f.to_string_lossy().to_ascii_lowercase())
        && (fname.ends_with(".lock") || fname.ends_with(".tmp"))
    {
        return true;
    }
    false
}

/// 跨项目防抖文件监听器
pub struct ProjectWatcher {
    watcher: RecommendedWatcher,
    roots: Arc<Mutex<Vec<WatchedRoot>>>,
    active_watch: Option<PathBuf>,
    stop_flag: Arc<AtomicBool>,
    debouncer_thread: Option<JoinHandle<()>>,
    raw_tx: Sender<String>,
}

impl ProjectWatcher {
    /// 启动监听器并返回 `(监听器实例, 合并后的变更事件接收端)`
    pub fn start(debounce_window: Duration) -> Result<(Self, Receiver<WatchEvent>)> {
        let roots: Arc<Mutex<Vec<WatchedRoot>>> = Arc::new(Mutex::new(Vec::new()));
        let (raw_tx, raw_rx) = mpsc::channel::<String>();
        let (out_tx, out_rx) = mpsc::channel::<WatchEvent>();
        let stop_flag = Arc::new(AtomicBool::new(false));

        let cb_roots = Arc::clone(&roots);
        let cb_tx = raw_tx.clone();
        let watcher = notify::recommended_watcher(move |res: notify::Result<Event>| {
            let Ok(event) = res else {
                return;
            };
            if event.paths.is_empty() {
                return;
            }
            let Ok(guard) = cb_roots.lock() else {
                return;
            };
            for changed_path in &event.paths {
                let changed_key = path_compare_key(&changed_path.to_string_lossy());
                if let Some(matched) = guard.iter().find(|r| {
                    changed_key == r.key
                        || changed_key
                            .strip_prefix(&r.key)
                            .is_some_and(|rest| rest.starts_with('\\') || rest.starts_with('/'))
                }) {
                    let rel = changed_key
                        .strip_prefix(&matched.key)
                        .unwrap_or("")
                        .trim_start_matches(['\\', '/']);
                    if !rel.is_empty() && should_ignore_watch_path(Path::new(rel)) {
                        continue;
                    }
                    let _ = cb_tx.send(matched.norm_path.clone());
                }
            }
        })?;

        let thread_stop = Arc::clone(&stop_flag);
        let debouncer_thread = thread::Builder::new()
            .name("projects-mgr-watch-debouncer".to_string())
            .spawn(move || {
                run_debounce_loop(raw_rx, out_tx, debounce_window, thread_stop);
            })?;

        Ok((
            Self {
                watcher,
                roots,
                active_watch: None,
                stop_flag,
                debouncer_thread: Some(debouncer_thread),
                raw_tx,
            },
            out_rx,
        ))
    }

    /// 对当前激活的单项目挂载递归监听（自动过滤噪声目录与 `.git/objects`），使外部编辑或 Git 操作即时刷新
    pub fn set_active_project(&mut self, active_path: Option<&str>) {
        if let Some(prev) = self.active_watch.take() {
            let _ = self.watcher.unwatch(&prev);
        }
        let Some(raw) = active_path else {
            return;
        };
        let norm = normalize_project_path(raw);
        if norm.is_empty() {
            return;
        }
        let root_path = PathBuf::from(&norm);
        if root_path.is_dir()
            && self
                .watcher
                .watch(&root_path, RecursiveMode::Recursive)
                .is_ok()
        {
            self.active_watch = Some(root_path);
        }
    }

    /// 同步最新需要监听的项目列表（自动按 `MAX_WATCHED_PROJECTS` 上限截断）
    pub fn set_watched_projects(&mut self, project_paths: &[String]) {
        // 先取消旧监听，再按最新列表重新挂载，逻辑简洁且避免句柄泄漏
        let previous: Vec<WatchedRoot> = {
            let Ok(mut guard) = self.roots.lock() else {
                return;
            };
            std::mem::take(&mut *guard)
        };
        for old in previous {
            for p in old.watch_paths {
                let _ = self.watcher.unwatch(&p);
            }
        }

        let mut next_roots = Vec::new();
        let active_str = self
            .active_watch
            .as_ref()
            .map(|p| p.to_string_lossy().to_string());
        let prioritized =
            select_lru_watched_paths(project_paths, active_str.as_deref(), MAX_WATCHED_PROJECTS);

        for norm in prioritized {
            let key = path_compare_key(&norm);

            let root_path = Path::new(&norm);
            if !root_path.is_dir() {
                continue;
            }

            let mut mounted = Vec::new();
            // 监听项目根目录（非递归，捕捉顶层文件改动，开销极低）
            if self
                .watcher
                .watch(root_path, RecursiveMode::NonRecursive)
                .is_ok()
            {
                mounted.push(root_path.to_path_buf());
            }

            // 若是标准 Git 目录，监听 `.git` 目录（非递归，捕捉 HEAD / index 切换与提交）
            let git_dir = root_path.join(".git");
            if git_dir.is_dir()
                && self
                    .watcher
                    .watch(&git_dir, RecursiveMode::NonRecursive)
                    .is_ok()
            {
                mounted.push(git_dir);
            }

            // 严格只监听 `.agents/steps`（递归，捕捉步骤与登记处文档保存）
            let steps_dir = root_path.join(".agents").join("steps");
            if steps_dir.is_dir()
                && self
                    .watcher
                    .watch(&steps_dir, RecursiveMode::Recursive)
                    .is_ok()
            {
                mounted.push(steps_dir);
            }

            if !mounted.is_empty() {
                next_roots.push(WatchedRoot {
                    norm_path: norm,
                    key,
                    watch_paths: mounted,
                });
            }
        }

        if let Ok(mut guard) = self.roots.lock() {
            *guard = next_roots;
        }
        logging::debug(
            "watcher",
            format!(
                "更新项目监听列表，共请求 {} 个，实际挂载 {} 个",
                project_paths.len(),
                self.watched_count()
            ),
        );
    }

    pub fn watched_count(&self) -> usize {
        self.roots.lock().map(|g| g.len()).unwrap_or(0)
    }

    /// 供测试或内部显式触发一次防抖通知
    pub fn notify_dirty_manual(&self, project_path: &str) {
        let norm = normalize_project_path(project_path);
        if !norm.is_empty() {
            let _ = self.raw_tx.send(norm);
        }
    }
}

impl Drop for ProjectWatcher {
    fn drop(&mut self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        if let Some(handle) = self.debouncer_thread.take() {
            let _ = handle.join();
        }
    }
}

fn run_debounce_loop(
    raw_rx: Receiver<String>,
    out_tx: Sender<WatchEvent>,
    window: Duration,
    stop_flag: Arc<AtomicBool>,
) {
    let mut pending: HashMap<String, Instant> = HashMap::new();
    let poll_tick = Duration::from_millis(30).min(window.max(Duration::from_millis(10)));

    while !stop_flag.load(Ordering::SeqCst) {
        match raw_rx.recv_timeout(poll_tick) {
            Ok(path) => {
                pending.insert(path, Instant::now());
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }

        let now = Instant::now();
        let ready: Vec<String> = pending
            .iter()
            .filter_map(|(path, last_seen)| {
                (now.duration_since(*last_seen) >= window).then_some(path.clone())
            })
            .collect();

        for path in ready {
            pending.remove(&path);
            if out_tx.send(WatchEvent::ProjectDirty(path)).is_err() {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn coalesces_rapid_file_writes_within_debounce_window() {
        let tmp = TempDir::new().unwrap();
        let (mut watcher, rx) = ProjectWatcher::start(Duration::from_millis(120)).unwrap();
        let project_str = tmp.path().to_string_lossy().to_string();
        watcher.set_watched_projects(&[project_str]);
        assert_eq!(watcher.watched_count(), 1);

        // 短时间连续写 10 次文件，触发高频 FS 事件
        let target_file = tmp.path().join("burst.txt");
        for i in 0..10 {
            fs::write(&target_file, format!("write-{i}")).unwrap();
            thread::sleep(Duration::from_millis(8));
        }

        // 等待防抖窗口刷出事件
        thread::sleep(Duration::from_millis(280));
        let mut received = Vec::new();
        while let Ok(ev) = rx.try_recv() {
            received.push(ev);
        }

        assert!(
            !received.is_empty() && received.len() <= 3,
            "期望高频 10 次写入被合并为 1~3 次防抖通知，实际收到 {} 次",
            received.len()
        );
    }
}
