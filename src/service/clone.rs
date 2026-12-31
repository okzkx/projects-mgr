//! 纯 Rust 非阻塞 Git 仓库克隆任务调度器（零 `tauri::` 耦合，供 Tauri 桌面端与 AGY MCP App 共用）。
//!
//! 采用「启动立即返回 `jobId` + 轮询状态 + 随时取消」模式，避免长耗时网络克隆阻塞 MCP stdio 主循环。

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};

use crate::git::{CloneRepoOptions, resolve_clone_plan, run_git_clone_blocking};
use crate::model::{ProjectEntry, normalize_project_path};

const MAX_RETAINED_CLONE_JOBS: usize = 20;
const MAX_LOG_LINES: usize = 60;

fn default_true() -> bool {
    true
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitCloneStartReq {
    pub url: String,
    pub parent_dir: String,
    #[serde(default)]
    pub folder_name: Option<String>,
    #[serde(default)]
    pub branch: Option<String>,
    #[serde(default)]
    pub depth: Option<u32>,
    #[serde(default)]
    pub recurse_submodules: bool,
    #[serde(default = "default_true")]
    pub auto_add: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitCloneJobDto {
    pub job_id: String,
    /// `"running"` | `"succeeded"` | `"failed"` | `"cancelled"`
    pub status: String,
    pub display_url: String,
    pub target_path: String,
    pub folder_name: String,
    pub phase: String,
    pub progress_pct: Option<u8>,
    pub log_lines: Vec<String>,
    pub error: Option<String>,
    pub auto_add: bool,
    pub added_project: Option<ProjectEntry>,
    pub started_at: u64,
    pub finished_at: Option<u64>,
}

struct CloneJobRecord {
    seq: u64,
    dto: GitCloneJobDto,
    cancel_flag: Arc<AtomicBool>,
}

struct RunnerInner {
    next_id: AtomicU64,
    jobs: Mutex<HashMap<String, CloneJobRecord>>,
}

/// 线程安全的非阻塞仓库克隆调度器
#[derive(Clone)]
pub struct GitCloneRunner {
    inner: Arc<RunnerInner>,
}

impl Default for GitCloneRunner {
    fn default() -> Self {
        Self::new()
    }
}

impl GitCloneRunner {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(RunnerInner {
                next_id: AtomicU64::new(1),
                jobs: Mutex::new(HashMap::new()),
            }),
        }
    }

    /// 校验参数并在后台线程启动 `git clone --progress`，立即返回初始任务快照
    pub fn start<F>(&self, req: &GitCloneStartReq, on_cloned: F) -> Result<GitCloneJobDto>
    where
        F: Fn(&str) -> Result<ProjectEntry> + Send + Sync + 'static,
    {
        let plan = resolve_clone_plan(&CloneRepoOptions {
            url: req.url.clone(),
            parent_dir: req.parent_dir.clone(),
            folder_name: req.folder_name.clone(),
            branch: req.branch.clone(),
            depth: req.depth,
            recurse_submodules: req.recurse_submodules,
        })?;

        let target_path_str = normalize_project_path(&plan.target_path.to_string_lossy());
        let seq = self.inner.next_id.fetch_add(1, Ordering::Relaxed);
        let job_id = format!("clone-{seq}");
        let cancel_flag = Arc::new(AtomicBool::new(false));
        let initial_dto = GitCloneJobDto {
            job_id: job_id.clone(),
            status: "running".to_string(),
            display_url: plan.display_url.clone(),
            target_path: target_path_str.clone(),
            folder_name: plan.folder_name.clone(),
            phase: "准备启动 git clone...".to_string(),
            progress_pct: Some(2),
            log_lines: vec![format!(
                "目标目录：{}（源地址：{}）",
                target_path_str, plan.display_url
            )],
            error: None,
            auto_add: req.auto_add,
            added_project: None,
            started_at: now_ms(),
            finished_at: None,
        };

        {
            let mut guard = self
                .inner
                .jobs
                .lock()
                .map_err(|_| anyhow::anyhow!("克隆任务状态锁已损坏"))?;
            prune_finished_jobs(&mut guard);
            guard.insert(
                job_id.clone(),
                CloneJobRecord {
                    seq,
                    dto: initial_dto.clone(),
                    cancel_flag: Arc::clone(&cancel_flag),
                },
            );
        }

        let inner = Arc::clone(&self.inner);
        let job_id_thread = job_id.clone();
        let auto_add = req.auto_add;
        let on_cloned = Arc::new(on_cloned);

        let spawn_res = thread::Builder::new()
            .name(format!("pm-git-clone-{seq}"))
            .spawn(move || {
                let inner_prog = Arc::clone(&inner);
                let job_id_prog = job_id_thread.clone();
                let res = run_git_clone_blocking(&plan, &cancel_flag, move |upd| {
                    if let Ok(mut guard) = inner_prog.jobs.lock()
                        && let Some(rec) = guard.get_mut(&job_id_prog)
                    {
                        if let Some(phase) = upd.phase {
                            rec.dto.phase = phase;
                        }
                        if let Some(pct) = upd.progress_pct {
                            rec.dto.progress_pct = Some(pct);
                        }
                        if let Some(line) = upd.log_line
                            && rec.dto.log_lines.last().map(String::as_str) != Some(line.as_str())
                        {
                            rec.dto.log_lines.push(line);
                            if rec.dto.log_lines.len() > MAX_LOG_LINES {
                                let drain_n = rec.dto.log_lines.len() - MAX_LOG_LINES;
                                rec.dto.log_lines.drain(0..drain_n);
                            }
                        }
                    }
                });

                match res {
                    Ok(()) => {
                        let mut added_entry = None;
                        let mut add_err = None;
                        if auto_add {
                            if let Ok(mut guard) = inner.jobs.lock()
                                && let Some(rec) = guard.get_mut(&job_id_thread)
                            {
                                rec.dto.phase = "克隆完成，正在加入监控列表...".to_string();
                                rec.dto.progress_pct = Some(99);
                            }
                            match on_cloned(&target_path_str) {
                                Ok(entry) => added_entry = Some(entry),
                                Err(err) => add_err = Some(err.to_string()),
                            }
                        }
                        if let Ok(mut guard) = inner.jobs.lock()
                            && let Some(rec) = guard.get_mut(&job_id_thread)
                        {
                            rec.dto.status = "succeeded".to_string();
                            rec.dto.progress_pct = Some(100);
                            rec.dto.finished_at = Some(now_ms());
                            rec.dto.added_project = added_entry;
                            if let Some(warn) = add_err {
                                rec.dto.phase = format!("仓库克隆完成（加入监控提示：{warn}）");
                            } else if auto_add {
                                rec.dto.phase = "克隆完成并已加入监控列表".to_string();
                            } else {
                                rec.dto.phase = "仓库克隆完成".to_string();
                            }
                        }
                    }
                    Err(err) => {
                        let was_cancelled = cancel_flag.load(Ordering::Relaxed);
                        if let Ok(mut guard) = inner.jobs.lock()
                            && let Some(rec) = guard.get_mut(&job_id_thread)
                        {
                            rec.dto.status = if was_cancelled {
                                "cancelled".to_string()
                            } else {
                                "failed".to_string()
                            };
                            rec.dto.finished_at = Some(now_ms());
                            rec.dto.phase = if was_cancelled {
                                "已取消克隆并清理半成品目录".to_string()
                            } else {
                                "仓库克隆失败".to_string()
                            };
                            rec.dto.error = Some(err.to_string());
                        }
                    }
                }
            });

        if let Err(err) = spawn_res {
            let msg = format!("启动后台克隆线程失败：{err}");
            if let Ok(mut guard) = self.inner.jobs.lock()
                && let Some(rec) = guard.get_mut(&job_id)
            {
                rec.dto.status = "failed".to_string();
                rec.dto.error = Some(msg.clone());
                rec.dto.finished_at = Some(now_ms());
            }
            bail!(msg);
        }

        Ok(initial_dto)
    }

    /// 非阻塞查询克隆任务最新状态与日志
    pub fn status(&self, job_id: &str) -> Result<GitCloneJobDto> {
        let clean = job_id.trim();
        let guard = self
            .inner
            .jobs
            .lock()
            .map_err(|_| anyhow::anyhow!("克隆任务状态锁已损坏"))?;
        guard
            .get(clean)
            .map(|rec| rec.dto.clone())
            .ok_or_else(|| anyhow::anyhow!("未找到对应的仓库克隆任务：{clean}"))
    }

    /// 请求取消指定运行中的克隆任务（立即置位取消标志，后台线程终止进程树并清理残留目录）
    pub fn cancel(&self, job_id: &str) -> Result<GitCloneJobDto> {
        let clean = job_id.trim();
        let mut guard = self
            .inner
            .jobs
            .lock()
            .map_err(|_| anyhow::anyhow!("克隆任务状态锁已损坏"))?;
        let Some(rec) = guard.get_mut(clean) else {
            bail!("未找到对应的仓库克隆任务：{clean}");
        };
        if rec.dto.status == "running" {
            rec.cancel_flag.store(true, Ordering::Relaxed);
            rec.dto.phase = "正在中止 git clone 并清理...".to_string();
        }
        Ok(rec.dto.clone())
    }
}

fn prune_finished_jobs(jobs: &mut HashMap<String, CloneJobRecord>) {
    if jobs.len() < MAX_RETAINED_CLONE_JOBS {
        return;
    }
    let mut finished: Vec<(u64, String)> = jobs
        .iter()
        .filter(|(_, rec)| rec.dto.status != "running")
        .map(|(id, rec)| (rec.seq, id.clone()))
        .collect();
    finished.sort_by_key(|(seq, _)| *seq);
    let remove_count = jobs.len().saturating_sub(MAX_RETAINED_CLONE_JOBS - 1);
    for (_, id) in finished.into_iter().take(remove_count) {
        jobs.remove(&id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::run_git_text;
    use std::fs;
    use std::time::{Duration, Instant};
    use tempfile::tempdir;

    #[test]
    fn runner_clones_bare_repo_asynchronously_and_invokes_auto_add() {
        let tmp = tempdir().unwrap();
        let src_dir = tmp.path().join("src");
        let bare_dir = tmp.path().join("sample-proj.git");
        let parent_dir = tmp.path().join("dest");
        fs::create_dir_all(&src_dir).unwrap();
        fs::create_dir_all(&parent_dir).unwrap();

        run_git_text(&src_dir, &["init", "-b", "main"], false).unwrap();
        run_git_text(&src_dir, &["config", "user.email", "dev@example.com"], false).unwrap();
        run_git_text(&src_dir, &["config", "user.name", "Dev"], false).unwrap();
        fs::write(src_dir.join("hello.txt"), "world\n").unwrap();
        run_git_text(&src_dir, &["add", "."], false).unwrap();
        run_git_text(&src_dir, &["commit", "-m", "init"], false).unwrap();
        run_git_text(
            tmp.path(),
            &[
                "clone",
                "--bare",
                src_dir.to_string_lossy().as_ref(),
                bare_dir.to_string_lossy().as_ref(),
            ],
            false,
        )
        .unwrap();

        let runner = GitCloneRunner::new();
        let started = runner
            .start(
                &GitCloneStartReq {
                    url: bare_dir.to_string_lossy().to_string(),
                    parent_dir: parent_dir.to_string_lossy().to_string(),
                    folder_name: Some("cloned-demo".to_string()),
                    branch: None,
                    depth: None,
                    recurse_submodules: false,
                    auto_add: true,
                },
                |path| {
                    Ok(ProjectEntry {
                        path: path.to_string(),
                        name: "cloned-demo".to_string(),
                        pinned: false,
                        added_at: 1,
                        last_opened: 1,
                        note: None,
                    })
                },
            )
            .unwrap();
        assert_eq!(started.folder_name, "cloned-demo");

        let deadline = Instant::now() + Duration::from_secs(15);
        let final_dto = loop {
            let cur = runner.status(&started.job_id).unwrap();
            if cur.status != "running" || Instant::now() >= deadline {
                break cur;
            }
            thread::sleep(Duration::from_millis(30));
        };

        assert_eq!(final_dto.status, "succeeded", "error={:?}", final_dto.error);
        assert_eq!(final_dto.progress_pct, Some(100));
        assert_eq!(
            final_dto.added_project.as_ref().map(|e| e.name.as_str()),
            Some("cloned-demo")
        );
        assert!(parent_dir.join("cloned-demo").join("hello.txt").is_file());
    }
}
