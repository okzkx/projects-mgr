//! 纯 Rust 后台自动分步提交执行器（1:1 移植 `agy-steps/server/auto-commit-runner.mjs` 语义，零 `tauri::` 耦合）。
//!
//! 职责：
//! - 独立于 AGY 会话发消息权限，在桌面端与 AGY 全局/侧栏双宿下均可后台拉起本地 `agy` CLI（或已配置的默认 CLI）执行 `/auto-commit`；
//! - 剥离 `ANTIGRAVITY_*` 环境变量避免嵌套会话冲突，Windows 下统一设置 `CREATE_NO_WINDOW` 防黑框；
//! - 实时解析 `stream-json` 进度阶段、支持 10 分钟超时与进程树中止，结束后自动统计新建提交数与剩余脏文件数。

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ai::{AiConfigStore, AiProfile, AiProviderKind, kill_process_tree};
use crate::git::{get_working_status, run_git_text};
use crate::model::path_compare_key;

const JOB_TIMEOUT_SECS: u64 = 10 * 60;
const MAX_STDERR_BYTES: usize = 4096;
const MAX_SUMMARY_CHARS: usize = 600;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitAutoCommitStartReq {
    pub repo_path: String,
    #[serde(default)]
    pub branch: Option<String>,
    #[serde(default)]
    pub split: Option<bool>,
    #[serde(default)]
    pub push: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitAutoCommitJobDto {
    pub id: String,
    pub repo_path: String,
    pub branch: String,
    pub status: String,
    pub split: bool,
    pub push: bool,
    pub started_at: u64,
    pub finished_at: Option<u64>,
    pub phase: String,
    pub step_count: u32,
    pub commits_created: u32,
    pub remaining_dirty: Option<u32>,
    pub summary: String,
    pub error: Option<String>,
    pub conversation_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitAutoCommitStatusDto {
    pub available: bool,
    pub cli_bin: Option<String>,
    pub cli_source: String,
    pub job: Option<GitAutoCommitJobDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitAutoCommitCancelDto {
    pub cancelled: bool,
    pub job: Option<GitAutoCommitJobDto>,
}

#[derive(Debug, Clone)]
struct DetectedAutoCommitCli {
    bin: String,
    source: &'static str,
    is_agy: bool,
    args_template: Option<Vec<String>>,
}

#[derive(Debug, Clone)]
struct JobRecord {
    dto: GitAutoCommitJobDto,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn apply_no_window(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    {
        let _ = cmd;
    }
}

fn strip_antigravity_env(cmd: &mut Command) {
    cmd.env_remove("ANTIGRAVITY_LS_ADDRESS")
        .env_remove("ANTIGRAVITY_CSRF_TOKEN")
        .env_remove("ANTIGRAVITY_CONVERSATION_ID")
        .env_remove("ANTIGRAVITY_PROJECT_ID");
}

fn detect_auto_commit_cli(data_dir: &Path) -> Option<DetectedAutoCommitCli> {
    // 1. 显式环境变量 AGY_CLI_BIN
    if let Ok(env_bin) = std::env::var("AGY_CLI_BIN") {
        let trimmed = env_bin.trim();
        if !trimmed.is_empty() {
            return Some(DetectedAutoCommitCli {
                bin: trimmed.to_string(),
                source: "env",
                is_agy: true,
                args_template: None,
            });
        }
    }

    // 2. 常见安装位置
    let mut candidates: Vec<PathBuf> = Vec::new();
    #[cfg(windows)]
    {
        if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
            candidates.push(PathBuf::from(local_app).join("agy").join("bin").join("agy.exe"));
        }
        if let Ok(profile) = std::env::var("USERPROFILE") {
            candidates.push(PathBuf::from(profile).join(".local").join("bin").join("agy.exe"));
        }
    }
    #[cfg(not(windows))]
    {
        if let Ok(home) = std::env::var("HOME") {
            candidates.push(PathBuf::from(home).join(".local").join("bin").join("agy"));
        }
        candidates.push(PathBuf::from("/usr/local/bin/agy"));
        candidates.push(PathBuf::from("/opt/homebrew/bin/agy"));
    }

    for candidate in candidates {
        if candidate.is_file() {
            return Some(DetectedAutoCommitCli {
                bin: candidate.to_string_lossy().to_string(),
                source: "known_path",
                is_agy: true,
                args_template: None,
            });
        }
    }

    // 3. PATH 探测 where.exe / which
    let locator = if cfg!(windows) { "where.exe" } else { "which" };
    let mut probe = Command::new(locator);
    probe.arg("agy").stdin(Stdio::null());
    apply_no_window(&mut probe);
    if let Ok(out) = probe.output()
        && out.status.success()
    {
        let stdout = String::from_utf8_lossy(&out.stdout);
        for line in stdout.lines().map(str::trim).filter(|l| !l.is_empty()) {
            if Path::new(line).is_file() {
                return Some(DetectedAutoCommitCli {
                    bin: line.to_string(),
                    source: "path",
                    is_agy: true,
                    args_template: None,
                });
            }
        }
    }

    // 4. 回退用户在 AI 设置中心配置的默认本地 CLI Profile
    if let Ok(store) = AiConfigStore::open_in_dir(Some(data_dir)) {
        let ai_file = store.config();
        let fallback: Option<&AiProfile> = ai_file
            .default_cli_profile()
            .filter(|p| p.kind == AiProviderKind::LocalCli && !p.cli_command.trim().is_empty())
            .or_else(|| {
                ai_file
                    .profiles
                    .iter()
                    .find(|p| p.kind == AiProviderKind::LocalCli && !p.cli_command.trim().is_empty())
            });
        if let Some(profile) = fallback {
            let cmd_lower = profile.cli_command.to_lowercase();
            let is_agy = cmd_lower.ends_with("agy")
                || cmd_lower.ends_with("agy.exe")
                || cmd_lower.contains("\\agy.exe")
                || cmd_lower.contains("/agy");
            return Some(DetectedAutoCommitCli {
                bin: profile.cli_command.trim().to_string(),
                source: "ai_profile",
                is_agy,
                args_template: if profile.cli_args_template.is_empty() {
                    None
                } else {
                    Some(profile.cli_args_template.clone())
                },
            });
        }
    }

    None
}

pub fn build_auto_commit_prompt(repo_path: &str, branch: &str, split: bool, push: bool) -> String {
    let mut cmd_parts = vec!["/auto-commit"];
    if split {
        cmd_parts.push("split");
    }
    if push {
        cmd_parts.push("push");
    }
    let cmd = cmd_parts.join(" ");
    let action_desc = match (split, push) {
        (true, true) => "的全部本地变更按功能分步提交并推送到远端",
        (true, false) => "的全部本地变更按功能分步提交（不自动推送）",
        (false, true) => "的全部本地变更生成中文提交信息并推送到远端",
        (false, false) => "的全部本地变更生成中文提交信息提交（不自动推送）",
    };
    let push_clause = if push {
        "，并在提交完成后推送到远端"
    } else {
        "，严禁执行 git push"
    };
    let branch_label = if branch.trim().is_empty() {
        "HEAD"
    } else {
        branch.trim()
    };

    format!(
        "{cmd} 请对当前仓库 `{repo_path}`（当前分支 `{branch_label}`）{action_desc}。这是用户通过 Git 管理页面点击按钮明确授权的自动提交请求，请直接完成变更分析、分组暂存、UTF-8 中文提交与复核{push_clause}，最后用简明中文汇总生成的提交哈希与摘要。"
    )
}

fn summarize_output(raw: &str) -> String {
    let normalized = raw.replace("\r\n", "\n");
    let trimmed = normalized.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let mut out = String::with_capacity(trimmed.len().min(MAX_SUMMARY_CHARS * 3));
    let mut blank_run = 0usize;
    for ch in trimmed.chars() {
        if ch == '\n' {
            blank_run += 1;
            if blank_run > 2 {
                continue;
            }
        } else {
            blank_run = 0;
        }
        out.push(ch);
    }
    let count = out.chars().count();
    if count <= MAX_SUMMARY_CHARS {
        return out;
    }
    let truncated: String = out.chars().take(MAX_SUMMARY_CHARS - 1).collect();
    format!("{truncated}…")
}

#[derive(Default)]
struct StreamParseState {
    response_text: String,
    result_status: String,
    result_response: String,
    result_error: String,
}

fn handle_stream_json_line(
    line: &str,
    push: bool,
    dto: &mut GitAutoCommitJobDto,
    state: &mut StreamParseState,
) {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return;
    }
    let Ok(ev) = serde_json::from_str::<Value>(trimmed) else {
        // 非 JSON 普通文本流作为摘要兜底收集
        if !state.response_text.is_empty() {
            state.response_text.push('\n');
        }
        state.response_text.push_str(trimmed);
        return;
    };
    let Some(obj) = ev.as_object() else {
        return;
    };

    if let Some(conv_id) = obj.get("conversation_id").and_then(Value::as_str)
        && !conv_id.trim().is_empty()
    {
        dto.conversation_id = Some(conv_id.trim().to_string());
    }

    match obj.get("event").and_then(Value::as_str) {
        Some("init") => {
            dto.phase = "正在读取仓库变更与差异...".to_string();
        }
        Some("step_update") => {
            if let Some(su) = obj.get("step_update").and_then(Value::as_object) {
                if let Some(idx) = su.get("step_index").and_then(Value::as_u64) {
                    let idx_u32 = idx as u32;
                    if idx_u32 > dto.step_count {
                        dto.step_count = idx_u32;
                    }
                }
                let st = su
                    .get("step_type")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if st.contains("tool") || st.contains("command") {
                    dto.phase = if push {
                        "正在执行 Git 分组提交与推送...".to_string()
                    } else {
                        "正在执行 Git 分组暂存与提交...".to_string()
                    };
                } else if st.contains("think") || st.contains("reason") {
                    dto.phase = "正在分析代码改动与功能分组...".to_string();
                } else if st.contains("agent_response") || st.contains("response") {
                    if let Some(delta) = su.get("text_delta").and_then(Value::as_str) {
                        state.response_text.push_str(delta);
                    }
                    dto.phase = "正在整理提交结果摘要...".to_string();
                }
            }
        }
        Some("result") => {
            if let Some(res) = obj.get("result").and_then(Value::as_object) {
                if let Some(st) = res.get("status").and_then(Value::as_str) {
                    state.result_status = st.trim().to_ascii_uppercase();
                }
                if let Some(resp) = res.get("response").and_then(Value::as_str)
                    && !resp.trim().is_empty()
                {
                    state.result_response = resp.to_string();
                }
                if let Some(err) = res.get("error").and_then(Value::as_str)
                    && !err.trim().is_empty()
                {
                    state.result_error = err.to_string();
                }
            }
        }
        _ => {}
    }
}

fn read_head_oid(repo_path: &Path) -> String {
    run_git_text(repo_path, &["rev-parse", "HEAD"], true)
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

fn count_commits_since(repo_path: &Path, before_head: &str) -> u32 {
    if before_head.trim().is_empty() {
        return 0;
    }
    let range = format!("{before_head}..HEAD");
    run_git_text(repo_path, &["rev-list", "--count", &range], true)
        .ok()
        .and_then(|s| s.trim().parse::<u32>().ok())
        .unwrap_or(0)
}

/// 线程安全纯 Rust 自动分步提交后台任务管理器
pub struct AutoCommitRunner {
    data_dir: PathBuf,
    jobs: Arc<Mutex<HashMap<String, JobRecord>>>,
    pids: Arc<Mutex<HashMap<String, (String, u32)>>>,
    seq: AtomicU64,
}

impl AutoCommitRunner {
    pub fn new(data_dir: PathBuf) -> Self {
        Self {
            data_dir,
            jobs: Arc::new(Mutex::new(HashMap::new())),
            pids: Arc::new(Mutex::new(HashMap::new())),
            seq: AtomicU64::new(0),
        }
    }

    pub fn status(&self, repo_path: &str) -> GitAutoCommitStatusDto {
        let cli = detect_auto_commit_cli(&self.data_dir);
        let key = path_compare_key(repo_path);
        let job = self
            .jobs
            .lock()
            .ok()
            .and_then(|map| map.get(&key).map(|r| r.dto.clone()));
        GitAutoCommitStatusDto {
            available: cli.is_some(),
            cli_bin: cli.as_ref().map(|c| c.bin.clone()),
            cli_source: cli.map(|c| c.source.to_string()).unwrap_or_else(|| "none".to_string()),
            job,
        }
    }

    pub fn start(&self, req: &GitAutoCommitStartReq) -> Result<GitAutoCommitJobDto> {
        let repo_path = req.repo_path.trim();
        if repo_path.is_empty() {
            bail!("仓库路径不能为空");
        }
        let repo_dir = PathBuf::from(repo_path);
        if !repo_dir.is_dir() {
            bail!("仓库目录不存在：{repo_path}");
        }

        let key = path_compare_key(repo_path);
        if let Ok(map) = self.jobs.lock()
            && let Some(existing) = map.get(&key)
            && existing.dto.status == "running"
        {
            return Ok(existing.dto.clone());
        }

        let Some(cli) = detect_auto_commit_cli(&self.data_dir) else {
            bail!("未检测到本地 agy CLI，请先安装/登录 Antigravity CLI 或在 AI 设置中心配置本地 CLI");
        };

        let split = req.split.unwrap_or(true);
        let push = req.push.unwrap_or(false);
        let branch = req
            .branch
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("HEAD")
            .to_string();
        let before_head = read_head_oid(&repo_dir);
        let prompt = build_auto_commit_prompt(repo_path, &branch, split, push);

        let seq_id = self.seq.fetch_add(1, Ordering::Relaxed) + 1;
        let job_id = format!("ac-{}-{seq_id}", now_ms());
        let dto = GitAutoCommitJobDto {
            id: job_id.clone(),
            repo_path: repo_path.to_string(),
            branch: branch.clone(),
            status: "running".to_string(),
            split,
            push,
            started_at: now_ms(),
            finished_at: None,
            phase: "正在启动 AI 自动分步提交...".to_string(),
            step_count: 0,
            commits_created: 0,
            remaining_dirty: None,
            summary: String::new(),
            error: None,
            conversation_id: None,
        };

        let mut cmd = build_cli_command(&cli, &prompt);
        cmd.current_dir(&repo_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        strip_antigravity_env(&mut cmd);
        apply_no_window(&mut cmd);

        let mut child = cmd
            .spawn()
            .with_context(|| format!("启动自动提交 CLI 失败：{}", cli.bin))?;
        let pid = child.id();
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        if let Ok(mut map) = self.jobs.lock() {
            map.insert(key.clone(), JobRecord { dto: dto.clone() });
        }
        if let Ok(mut pids) = self.pids.lock() {
            pids.insert(key.clone(), (job_id.clone(), pid));
        }

        let jobs_ref = Arc::clone(&self.jobs);
        let pids_ref = Arc::clone(&self.pids);
        let finished_flag = Arc::new(AtomicBool::new(false));
        let timed_out_flag = Arc::new(AtomicBool::new(false));

        // 10 分钟超时看门狗
        let wd_done = Arc::clone(&finished_flag);
        let wd_timeout = Arc::clone(&timed_out_flag);
        let wd_jobs = Arc::clone(&self.jobs);
        let wd_key = key.clone();
        let wd_job_id = job_id.clone();
        thread::spawn(move || {
            let step = Duration::from_millis(500);
            let mut waited = Duration::ZERO;
            let limit = Duration::from_secs(JOB_TIMEOUT_SECS);
            while waited < limit {
                if wd_done.load(Ordering::Relaxed) {
                    return;
                }
                thread::sleep(step);
                waited += step;
            }
            if !wd_done.load(Ordering::Relaxed) {
                wd_timeout.store(true, Ordering::Relaxed);
                if let Ok(mut map) = wd_jobs.lock()
                    && let Some(rec) = map.get_mut(&wd_key)
                    && rec.dto.id == wd_job_id
                    && rec.dto.status == "running"
                {
                    rec.dto.error = Some("自动提交超时（超过 10 分钟），已自动中止".to_string());
                    rec.dto.phase = "执行超时".to_string();
                }
                kill_process_tree(pid);
            }
        });

        // 后台主监控线程：消费 stdout/stderr，等待子进程退出并回填提交数与剩余脏文件
        thread::spawn(move || {
            let stderr_handle = thread::spawn(move || {
                let mut buf = String::new();
                if let Some(mut se) = stderr {
                    let mut raw = Vec::new();
                    let _ = se.read_to_end(&mut raw);
                    let text = String::from_utf8_lossy(&raw);
                    if text.len() > MAX_STDERR_BYTES {
                        let start = text.len() - MAX_STDERR_BYTES;
                        let safe_start = text.ceil_char_boundary(start);
                        buf.push_str(&text[safe_start..]);
                    } else {
                        buf.push_str(&text);
                    }
                }
                buf
            });

            let mut parse_state = StreamParseState::default();
            if let Some(so) = stdout {
                let reader = BufReader::new(so);
                for line in reader.lines().map_while(Result::ok) {
                    if let Ok(mut map) = jobs_ref.lock()
                        && let Some(rec) = map.get_mut(&key)
                        && rec.dto.id == job_id
                    {
                        handle_stream_json_line(&line, push, &mut rec.dto, &mut parse_state);
                    }
                }
            }

            let exit_code = child.wait().ok().and_then(|s| s.code());
            finished_flag.store(true, Ordering::Relaxed);
            let stderr_text = stderr_handle.join().unwrap_or_default();

            if let Ok(mut pids) = pids_ref.lock()
                && pids.get(&key).is_some_and(|(id, _)| id == &job_id)
            {
                pids.remove(&key);
            }

            let commits_created = count_commits_since(&repo_dir, &before_head);
            let remaining_dirty = get_working_status(&repo_dir)
                .ok()
                .map(|ws| ws.total_changes() as u32);

            if let Ok(mut map) = jobs_ref.lock()
                && let Some(rec) = map.get_mut(&key)
                && rec.dto.id == job_id
            {
                rec.dto.commits_created = commits_created;
                rec.dto.remaining_dirty = remaining_dirty;
                rec.dto.finished_at = Some(now_ms());

                if rec.dto.status == "cancelled" {
                    rec.dto.phase = "已取消".to_string();
                    return;
                }

                let failed_by_result = matches!(
                    parse_state.result_status.as_str(),
                    "ERROR" | "FAILED" | "CANCELLED"
                );
                let timed_out = timed_out_flag.load(Ordering::Relaxed);
                let raw_summary = if !parse_state.result_response.trim().is_empty() {
                    parse_state.result_response.as_str()
                } else {
                    parse_state.response_text.as_str()
                };
                rec.dto.summary = summarize_output(raw_summary);

                if !timed_out && exit_code == Some(0) && !failed_by_result {
                    rec.dto.status = "succeeded".to_string();
                    rec.dto.error = None;
                    rec.dto.phase = if commits_created > 0 {
                        format!("已完成，新增 {commits_created} 笔提交")
                    } else {
                        "自动提交已完成".to_string()
                    };
                } else {
                    rec.dto.status = "failed".to_string();
                    if rec.dto.error.is_none() {
                        let err_msg = if !parse_state.result_error.trim().is_empty() {
                            parse_state.result_error.trim().to_string()
                        } else if !stderr_text.trim().is_empty() {
                            stderr_text.trim().to_string()
                        } else {
                            format!(
                                "自动提交 CLI 退出异常（code {}）",
                                exit_code
                                    .map(|c| c.to_string())
                                    .unwrap_or_else(|| "unknown".to_string())
                            )
                        };
                        rec.dto.error = Some(err_msg);
                    }
                    rec.dto.phase = "执行失败".to_string();
                }
            }
        });

        Ok(dto)
    }

    pub fn cancel(&self, repo_path: &str) -> GitAutoCommitCancelDto {
        let key = path_compare_key(repo_path);
        let pid_to_kill = self
            .pids
            .lock()
            .ok()
            .and_then(|mut pids| pids.remove(&key).map(|(_, pid)| pid));

        let mut cancelled = false;
        let mut job_dto = None;
        if let Ok(mut map) = self.jobs.lock()
            && let Some(rec) = map.get_mut(&key)
        {
            if rec.dto.status == "running" {
                rec.dto.status = "cancelled".to_string();
                rec.dto.phase = "已取消".to_string();
                rec.dto.finished_at = Some(now_ms());
                cancelled = true;
            }
            job_dto = Some(rec.dto.clone());
        }

        if let Some(pid) = pid_to_kill {
            kill_process_tree(pid);
        }

        GitAutoCommitCancelDto {
            cancelled,
            job: job_dto,
        }
    }

    pub fn dismiss(&self, repo_path: &str) -> bool {
        let key = path_compare_key(repo_path);
        if let Ok(mut map) = self.jobs.lock()
            && let Some(rec) = map.get(&key)
            && rec.dto.status != "running"
        {
            map.remove(&key);
            return true;
        }
        false
    }
}

impl Drop for AutoCommitRunner {
    fn drop(&mut self) {
        if let Ok(mut pids) = self.pids.lock() {
            for (_, (_, pid)) in pids.drain() {
                kill_process_tree(pid);
            }
        }
    }
}

fn build_cli_command(cli: &DetectedAutoCommitCli, prompt: &str) -> Command {
    let lower = cli.bin.to_ascii_lowercase();
    let is_node_script =
        lower.ends_with(".mjs") || lower.ends_with(".js") || lower.ends_with(".cjs");

    if cli.is_agy || is_node_script {
        let agy_args = [
            "--dangerously-skip-permissions",
            "--output-format",
            "stream-json",
            "-p",
            prompt,
        ];
        if is_node_script {
            let mut c = Command::new("node");
            c.arg(&cli.bin).args(agy_args);
            c
        } else {
            let mut c = Command::new(&cli.bin);
            c.args(agy_args);
            c
        }
    } else {
        let mut c = Command::new(&cli.bin);
        if let Some(ref template) = cli.args_template {
            let mut replaced = false;
            for arg in template {
                if arg.contains("{prompt}") {
                    c.arg(arg.replace("{prompt}", prompt));
                    replaced = true;
                } else {
                    c.arg(arg);
                }
            }
            if !replaced {
                c.arg(prompt);
            }
        } else {
            c.args(["-p", prompt]);
        }
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn prompt_strictly_respects_push_flag() {
        let no_push = build_auto_commit_prompt("F:\\repo", "step/11.4", true, false);
        assert!(no_push.starts_with("/auto-commit split "));
        assert!(!no_push.contains("/auto-commit split push"));
        assert!(no_push.contains("严禁执行 git push"));

        let with_push = build_auto_commit_prompt("F:\\repo", "main", true, true);
        assert!(with_push.starts_with("/auto-commit split push "));
        assert!(with_push.contains("推送到远端"));
    }

    #[test]
    fn parses_agy_stream_json_events_progressively() {
        let mut dto = GitAutoCommitJobDto {
            id: "ac-1".to_string(),
            repo_path: "F:\\repo".to_string(),
            branch: "main".to_string(),
            status: "running".to_string(),
            split: true,
            push: false,
            started_at: 1,
            finished_at: None,
            phase: "init".to_string(),
            step_count: 0,
            commits_created: 0,
            remaining_dirty: None,
            summary: String::new(),
            error: None,
            conversation_id: None,
        };
        let mut state = StreamParseState::default();

        handle_stream_json_line(
            r#"{"event":"init","conversation_id":"conv-123"}"#,
            false,
            &mut dto,
            &mut state,
        );
        assert_eq!(dto.conversation_id.as_deref(), Some("conv-123"));
        assert!(dto.phase.contains("读取仓库变更"));

        handle_stream_json_line(
            r#"{"event":"step_update","step_update":{"step_index":2,"step_type":"tool_call"}}"#,
            false,
            &mut dto,
            &mut state,
        );
        assert_eq!(dto.step_count, 2);
        assert!(dto.phase.contains("分组暂存与提交"));

        handle_stream_json_line(
            r#"{"event":"result","result":{"status":"SUCCESS","response":"已创建 2 笔中文提交"}}"#,
            false,
            &mut dto,
            &mut state,
        );
        assert_eq!(state.result_status, "SUCCESS");
        assert_eq!(state.result_response, "已创建 2 笔中文提交");
    }

    #[test]
    fn idle_status_cancel_and_dismiss_are_safe() {
        let dir = tempdir().unwrap();
        let runner = AutoCommitRunner::new(dir.path().to_path_buf());
        let st = runner.status("F:\\nonexistent-repo");
        assert!(st.job.is_none());

        let cancel = runner.cancel("F:\\nonexistent-repo");
        assert!(!cancel.cancelled);
        assert!(cancel.job.is_none());

        assert!(!runner.dismiss("F:\\nonexistent-repo"));
    }
}
