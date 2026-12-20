//! 统一异步流式 AI 调度器（支持本地 CLI 进程树隔离与 OpenAI / Anthropic SSE 增量解析）与任务运行日志落盘。

use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::ai::config::{AiProfile, AiProviderKind, CliStreamFormat};
use crate::ai::probe::build_http_agent;
use crate::ai::secrets::scrub_secret_from_text;

/// 取消令牌（置为 `true` 后 100ms 内中止 SSE 或杀掉 CLI 进程树）
pub type AiCancelToken = Arc<AtomicBool>;

pub fn new_cancel_token() -> AiCancelToken {
    Arc::new(AtomicBool::new(false))
}

/// 统一 AI 执行请求
#[derive(Debug, Clone)]
pub struct AiRunRequest {
    pub profile: AiProfile,
    pub api_key: Option<String>,
    pub working_dir: PathBuf,
    pub system_prompt: Option<String>,
    pub user_prompt: String,
    pub timeout_secs: u64,
}

/// 实时流式事件
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AiStreamEvent {
    Started,
    Stage(String),
    Chunk(String),
    Finished { full_text: String, elapsed_ms: u64 },
    Failed(String),
    Cancelled,
}

/// 写入 `%LOCALAPPDATA%\projects-mgr\ai_logs\runs.jsonl` 的单次任务脱敏日志
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiRunLogEntry {
    pub timestamp: String,
    pub project_dir: String,
    pub profile_id: String,
    pub profile_name: String,
    pub kind: AiProviderKind,
    pub status: String,
    pub elapsed_ms: u64,
    pub output_preview: String,
}

/// 统一执行入口：阻塞当前后台 OS 线程，按序通过回调发射流式事件并在结束时写入脱敏运行日志
pub fn run_ai_request_streaming(
    req: AiRunRequest,
    cancel: AiCancelToken,
    log_dir: Option<&Path>,
    mut on_event: impl FnMut(AiStreamEvent),
) -> Result<String> {
    let start = Instant::now();
    on_event(AiStreamEvent::Started);

    let outcome = match req.profile.kind {
        AiProviderKind::LocalCli => run_cli_streaming(&req, &cancel, &mut on_event),
        AiProviderKind::OpenAiCompat => run_openai_sse(&req, &cancel, &mut on_event),
        AiProviderKind::Anthropic => run_anthropic_sse(&req, &cancel, &mut on_event),
    };

    let elapsed_ms = start.elapsed().as_millis() as u64;
    let secret = req.api_key.as_deref();

    match outcome {
        Ok(full_text) => {
            let clean = scrub_secret_from_text(&full_text, secret);
            on_event(AiStreamEvent::Finished {
                full_text: clean.clone(),
                elapsed_ms,
            });
            write_run_log(log_dir, &req, "ok", elapsed_ms, &clean);
            Ok(clean)
        }
        Err(_err) if cancel.load(Ordering::Relaxed) => {
            on_event(AiStreamEvent::Cancelled);
            write_run_log(log_dir, &req, "cancelled", elapsed_ms, "用户主动中止");
            Err(anyhow!("任务已被用户中止"))
        }
        Err(err) => {
            let msg = scrub_secret_from_text(&err.to_string(), secret);
            on_event(AiStreamEvent::Failed(msg.clone()));
            write_run_log(log_dir, &req, "failed", elapsed_ms, &msg);
            Err(anyhow!(msg))
        }
    }
}

/// 读取最近 N 条运行日志（用于设置/任务日志回看）
pub fn load_recent_run_logs(log_dir: &Path, limit: usize) -> Vec<AiRunLogEntry> {
    let file = log_dir.join("runs.jsonl");
    let Ok(content) = fs::read_to_string(&file) else {
        return Vec::new();
    };
    let mut entries: Vec<AiRunLogEntry> = content
        .lines()
        .filter_map(|l| serde_json::from_str::<AiRunLogEntry>(l).ok())
        .collect();
    entries.reverse();
    entries.truncate(limit);
    entries
}

fn write_run_log(
    log_dir: Option<&Path>,
    req: &AiRunRequest,
    status: &str,
    elapsed_ms: u64,
    output: &str,
) {
    let Some(dir) = log_dir else {
        return;
    };
    if fs::create_dir_all(dir).is_err() {
        return;
    }
    let preview: String = output.chars().take(240).collect();
    let entry = AiRunLogEntry {
        timestamp: Utc::now().to_rfc3339(),
        project_dir: req.working_dir.to_string_lossy().to_string(),
        profile_id: req.profile.id.clone(),
        profile_name: req.profile.name.clone(),
        kind: req.profile.kind,
        status: status.to_string(),
        elapsed_ms,
        output_preview: preview,
    };
    if let Ok(line) = serde_json::to_string(&entry)
        && let Ok(mut f) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join("runs.jsonl"))
    {
        let _ = writeln!(f, "{line}");
    }
}

fn run_cli_streaming(
    req: &AiRunRequest,
    cancel: &AiCancelToken,
    on_event: &mut impl FnMut(AiStreamEvent),
) -> Result<String> {
    let cmd_str = req.profile.cli_command.trim();
    if cmd_str.is_empty() {
        bail!("CLI 命令路径为空");
    }

    let prompt_payload = match req.system_prompt.as_deref() {
        Some(sys) if !sys.trim().is_empty() => format!("{sys}\n\n{}", req.user_prompt),
        _ => req.user_prompt.clone(),
    };

    let mut used_placeholder = false;
    let mut args: Vec<String> = Vec::new();
    for tpl in &req.profile.cli_args_template {
        if tpl.contains("{prompt}") {
            used_placeholder = true;
            args.push(tpl.replace("{prompt}", &prompt_payload));
        } else {
            args.push(tpl.clone());
        }
    }

    let mut cmd = build_isolated_cli_command(cmd_str, &args, &req.working_dir);
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    if used_placeholder {
        cmd.stdin(Stdio::null());
    } else {
        cmd.stdin(Stdio::piped());
    }

    on_event(AiStreamEvent::Stage(format!("启动本地 CLI：{cmd_str}")));
    let mut child = cmd
        .spawn()
        .with_context(|| format!("无法启动本地 CLI 进程：{cmd_str}"))?;
    let pid = child.id();

    if !used_placeholder
        && let Some(mut stdin) = child.stdin.take()
    {
        let _ = stdin.write_all(prompt_payload.as_bytes());
    }

    let (tx, rx) = mpsc::channel::<(bool, String)>();
    if let Some(stdout) = child.stdout.take() {
        let tx_out = tx.clone();
        thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines().map_while(Result::ok) {
                let _ = tx_out.send((false, line));
            }
        });
    }
    if let Some(stderr) = child.stderr.take() {
        let tx_err = tx.clone();
        thread::spawn(move || {
            let reader = BufReader::new(stderr);
            for line in reader.lines().map_while(Result::ok) {
                let _ = tx_err.send((true, line));
            }
        });
    }
    drop(tx);

    let timeout = Duration::from_secs(req.timeout_secs.max(1));
    let started = Instant::now();
    let mut full_text = String::new();
    let mut stderr_buf = String::new();

    loop {
        if cancel.load(Ordering::Relaxed) {
            kill_process_tree(pid);
            let _ = child.wait();
            bail!("已中止本地 CLI 进程树");
        }
        if started.elapsed() >= timeout {
            kill_process_tree(pid);
            let _ = child.wait();
            bail!("本地 CLI 执行超时（超过 {} 秒）并已清理子进程树", timeout.as_secs());
        }

        match rx.recv_timeout(Duration::from_millis(40)) {
            Ok((is_err, line)) => {
                if is_err {
                    if !stderr_buf.is_empty() {
                        stderr_buf.push('\n');
                    }
                    stderr_buf.push_str(&line);
                } else {
                    let parsed = parse_cli_line(&line, req.profile.cli_stream_format);
                    if let Some(stage) = parsed.stage {
                        on_event(AiStreamEvent::Stage(stage));
                    }
                    if let Some(chunk) = parsed.chunk {
                        full_text.push_str(&chunk);
                        on_event(AiStreamEvent::Chunk(chunk));
                    }
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if let Ok(Some(_)) = child.try_wait() {
                    // 把剩余缓冲全部读完
                    while let Ok((is_err, line)) = rx.try_recv() {
                        if is_err {
                            if !stderr_buf.is_empty() {
                                stderr_buf.push('\n');
                            }
                            stderr_buf.push_str(&line);
                        } else {
                            let parsed = parse_cli_line(&line, req.profile.cli_stream_format);
                            if let Some(chunk) = parsed.chunk {
                                full_text.push_str(&chunk);
                                on_event(AiStreamEvent::Chunk(chunk));
                            }
                        }
                    }
                    break;
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                break;
            }
        }
    }

    let status = child.wait().context("等待本地 CLI 进程退出失败")?;
    if !status.success() {
        let detail = if stderr_buf.trim().is_empty() {
            format!("本地 CLI 异常退出（状态码 {:?}）", status.code())
        } else {
            format!("本地 CLI 失败：{stderr_buf}")
        };
        bail!(detail);
    }

    Ok(full_text)
}

struct ParsedCliLine {
    stage: Option<String>,
    chunk: Option<String>,
}

fn parse_cli_line(line: &str, format: CliStreamFormat) -> ParsedCliLine {
    match format {
        CliStreamFormat::PlainText => ParsedCliLine {
            stage: None,
            chunk: Some(format!("{line}\n")),
        },
        CliStreamFormat::StreamJson => {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(line) {
                let stage = val
                    .get("stage")
                    .or_else(|| val.get("type"))
                    .and_then(|v| v.as_str())
                    .map(str::to_string);
                let chunk = val
                    .get("delta")
                    .or_else(|| val.get("text"))
                    .or_else(|| val.get("content"))
                    .and_then(|v| v.as_str())
                    .map(str::to_string);
                return ParsedCliLine { stage, chunk };
            }
            ParsedCliLine {
                stage: None,
                chunk: Some(format!("{line}\n")),
            }
        }
    }
}

fn build_isolated_cli_command(bin: &str, args: &[String], cwd: &Path) -> Command {
    #[cfg(target_os = "windows")]
    let mut cmd = {
        use std::os::windows::process::CommandExt;
        let low = bin.to_ascii_lowercase();
        let mut c = if low.ends_with(".cmd") || low.ends_with(".bat") {
            let mut wrap = Command::new("cmd.exe");
            wrap.arg("/C").arg(bin);
            wrap
        } else {
            Command::new(bin)
        };
        c.args(args);
        c.creation_flags(0x0800_0000);
        c
    };
    #[cfg(not(target_os = "windows"))]
    let mut cmd = {
        let mut c = Command::new(bin);
        c.args(args);
        c
    };

    if cwd.is_dir() {
        cmd.current_dir(cwd);
    }

    // 清理可能与外部 CLI 冲突的宿主环境变量
    for (k, _) in std::env::vars() {
        let upper = k.to_ascii_uppercase();
        if upper.starts_with("ANTIGRAVITY_") || upper.starts_with("AGY_") {
            cmd.env_remove(&k);
        }
    }
    cmd
}

/// Windows 下通过 `taskkill /PID <pid> /T /F` 彻底终止整个子进程树，绝不遗留僵尸进程
pub fn kill_process_tree(pid: u32) {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let _ = Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .creation_flags(0x0800_0000)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = Command::new("kill")
            .args(["-9", &pid.to_string()])
            .status();
    }
}

fn run_openai_sse(
    req: &AiRunRequest,
    cancel: &AiCancelToken,
    on_event: &mut impl FnMut(AiStreamEvent),
) -> Result<String> {
    let base = req.profile.base_url.trim().trim_end_matches('/');
    if base.is_empty() {
        bail!("OpenAI 兼容接口 Base URL 为空");
    }
    let url = format!("{base}/chat/completions");
    let mut messages = Vec::new();
    if let Some(sys) = req.system_prompt.as_deref().filter(|s| !s.trim().is_empty()) {
        messages.push(json!({ "role": "system", "content": sys }));
    }
    messages.push(json!({ "role": "user", "content": req.user_prompt }));

    let payload = json!({
        "model": req.profile.model,
        "temperature": req.profile.temperature,
        "stream": true,
        "messages": messages,
    });

    on_event(AiStreamEvent::Stage("连接 OpenAI 兼容流式接口...".to_string()));
    let agent = build_http_agent(&req.profile, Duration::from_secs(req.timeout_secs.max(10)));
    let mut http_req = agent.post(&url).set("Content-Type", "application/json");
    if let Some(key) = req.api_key.as_deref().map(str::trim).filter(|k| !k.is_empty()) {
        http_req = http_req.set("Authorization", &format!("Bearer {key}"));
    }

    let resp = http_req
        .send_json(payload)
        .map_err(|e| anyhow!("HTTP 请求失败：{e}"))?;

    let reader = BufReader::new(resp.into_reader());
    let mut full = String::new();
    for line_res in reader.lines() {
        if cancel.load(Ordering::Relaxed) {
            bail!("已中止流式请求");
        }
        let line = line_res.context("读取 SSE 流中断")?;
        let trimmed = line.trim();
        let Some(data) = trimmed.strip_prefix("data:") else {
            continue;
        };
        let data = data.trim();
        if data == "[DONE]" {
            break;
        }
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(data)
            && let Some(delta) = val
                .pointer("/choices/0/delta/content")
                .and_then(|v| v.as_str())
            && !delta.is_empty()
        {
            full.push_str(delta);
            on_event(AiStreamEvent::Chunk(delta.to_string()));
        }
    }
    Ok(full)
}

fn run_anthropic_sse(
    req: &AiRunRequest,
    cancel: &AiCancelToken,
    on_event: &mut impl FnMut(AiStreamEvent),
) -> Result<String> {
    let base = req.profile.base_url.trim().trim_end_matches('/');
    if base.is_empty() {
        bail!("Anthropic 接口 Base URL 为空");
    }
    let url = if base.ends_with("/v1") {
        format!("{base}/messages")
    } else {
        format!("{base}/v1/messages")
    };

    let mut body = json!({
        "model": req.profile.model,
        "max_tokens": 4096,
        "temperature": req.profile.temperature,
        "stream": true,
        "messages": [
            { "role": "user", "content": req.user_prompt }
        ],
    });
    if let Some(sys) = req.system_prompt.as_deref().filter(|s| !s.trim().is_empty()) {
        body["system"] = json!(sys);
    }

    on_event(AiStreamEvent::Stage("连接 Anthropic 流式接口...".to_string()));
    let agent = build_http_agent(&req.profile, Duration::from_secs(req.timeout_secs.max(10)));
    let mut http_req = agent
        .post(&url)
        .set("Content-Type", "application/json")
        .set("anthropic-version", "2023-06-01");
    if let Some(key) = req.api_key.as_deref().map(str::trim).filter(|k| !k.is_empty()) {
        http_req = http_req.set("x-api-key", key);
    }

    let resp = http_req
        .send_json(body)
        .map_err(|e| anyhow!("Anthropic 请求失败：{e}"))?;

    let reader = BufReader::new(resp.into_reader());
    let mut full = String::new();
    for line_res in reader.lines() {
        if cancel.load(Ordering::Relaxed) {
            bail!("已中止流式请求");
        }
        let line = line_res.context("读取 Anthropic SSE 流中断")?;
        let trimmed = line.trim();
        let Some(data) = trimmed.strip_prefix("data:") else {
            continue;
        };
        let data = data.trim();
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(data) {
            let ev_type = val.get("type").and_then(|v| v.as_str()).unwrap_or("");
            if ev_type == "content_block_delta"
                && let Some(text) = val.pointer("/delta/text").and_then(|v| v.as_str())
                && !text.is_empty()
            {
                full.push_str(text);
                on_event(AiStreamEvent::Chunk(text.to_string()));
            } else if ev_type == "message_stop" {
                break;
            }
        }
    }
    Ok(full)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::config::SecretRef;
    use std::io::Read;
    use std::net::TcpListener;
    use tempfile::tempdir;

    #[test]
    fn streams_local_cli_and_kills_slow_process_on_cancel() {
        let dir = tempdir().unwrap();
        let log_dir = dir.path().join("ai_logs");

        // 1. 正常逐行流式输出
        let script_ok = dir.path().join("mock_ok.cmd");
        fs::write(&script_ok, "@echo off\r\necho hello-line-1\r\necho hello-line-2\r\n").unwrap();
        let prof_ok = AiProfile::new_local_cli(
            "mock-cli-ok",
            "Mock CLI",
            script_ok.to_string_lossy(),
            vec!["{prompt}".to_string()],
        );
        let mut chunks = Vec::new();
        let out = run_ai_request_streaming(
            AiRunRequest {
                profile: prof_ok,
                api_key: None,
                working_dir: dir.path().to_path_buf(),
                system_prompt: None,
                user_prompt: "ping".to_string(),
                timeout_secs: 10,
            },
            new_cancel_token(),
            Some(&log_dir),
            |ev| {
                if let AiStreamEvent::Chunk(c) = ev {
                    chunks.push(c);
                }
            },
        )
        .unwrap();
        assert!(out.contains("hello-line-1"));
        assert!(out.contains("hello-line-2"));
        assert!(chunks.len() >= 2);
        assert_eq!(load_recent_run_logs(&log_dir, 5).len(), 1);

        // 2. 长耗时脚本手动取消应在 1 秒内干净退出
        let script_slow = dir.path().join("mock_slow.cmd");
        fs::write(&script_slow, "@echo off\r\nping -n 15 127.0.0.1 >nul\r\n").unwrap();
        let prof_slow = AiProfile::new_local_cli(
            "mock-cli-slow",
            "Mock Slow",
            script_slow.to_string_lossy(),
            vec!["{prompt}".to_string()],
        );
        let cancel = new_cancel_token();
        let cancel_trigger = Arc::clone(&cancel);
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(120));
            cancel_trigger.store(true, Ordering::Relaxed);
        });
        let started = Instant::now();
        let res = run_ai_request_streaming(
            AiRunRequest {
                profile: prof_slow,
                api_key: None,
                working_dir: dir.path().to_path_buf(),
                system_prompt: None,
                user_prompt: "wait".to_string(),
                timeout_secs: 30,
            },
            cancel,
            Some(&log_dir),
            |_| {},
        );
        assert!(res.is_err());
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "取消长耗时 CLI 应快速终止进程树"
        );
    }

    fn drain_http_request(stream: &mut std::net::TcpStream) {
        let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
        let mut received = Vec::new();
        let mut buf = [0u8; 2048];
        let mut header_end = None;
        let mut content_length = 0usize;
        loop {
            match stream.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    received.extend_from_slice(&buf[..n]);
                    if header_end.is_none()
                        && let Some(pos) = received.windows(4).position(|w| w == b"\r\n\r\n")
                    {
                        header_end = Some(pos + 4);
                        let headers = String::from_utf8_lossy(&received[..pos]);
                        for line in headers.lines() {
                            if let Some((k, v)) = line.split_once(':')
                                && k.trim().eq_ignore_ascii_case("content-length")
                                && let Ok(len) = v.trim().parse::<usize>()
                            {
                                content_length = len;
                            }
                        }
                    }
                    if let Some(end) = header_end
                        && received.len() >= end + content_length
                    {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    }

    #[test]
    fn streams_mock_openai_and_anthropic_sse_incrementally() {
        let dir = tempdir().unwrap();
        let log_dir = dir.path().join("ai_logs");

        // 1. OpenAI SSE Mock
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                drain_http_request(&mut stream);
                let sse = concat!(
                    "HTTP/1.1 200 OK\r\n",
                    "Content-Type: text/event-stream\r\n",
                    "Connection: close\r\n\r\n",
                    "data: {\"choices\":[{\"delta\":{\"content\":\"你好\"}}]}\n\n",
                    "data: {\"choices\":[{\"delta\":{\"content\":\"世界\"}}]}\n\n",
                    "data: [DONE]\n\n"
                );
                let _ = stream.write_all(sse.as_bytes());
                let _ = stream.flush();
                let _ = stream.shutdown(std::net::Shutdown::Write);
            }
        });

        let prof_oa = AiProfile::new_openai_compat(
            "mock-oa",
            "Mock OpenAI",
            format!("http://{addr}"),
            "gpt-4o-mini",
            SecretRef::None,
        );
        let mut oa_chunks = Vec::new();
        let full_oa = run_ai_request_streaming(
            AiRunRequest {
                profile: prof_oa,
                api_key: Some("sk-secret-mock-1234".to_string()),
                working_dir: dir.path().to_path_buf(),
                system_prompt: Some("sys".to_string()),
                user_prompt: "hi".to_string(),
                timeout_secs: 10,
            },
            new_cancel_token(),
            Some(&log_dir),
            |ev| {
                if let AiStreamEvent::Chunk(c) = ev {
                    oa_chunks.push(c);
                }
            },
        )
        .unwrap();
        assert_eq!(oa_chunks, vec!["你好", "世界"]);
        assert_eq!(full_oa, "你好世界");

        // 2. Anthropic SSE Mock
        let listener2 = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr2 = listener2.local_addr().unwrap();
        thread::spawn(move || {
            if let Ok((mut stream, _)) = listener2.accept() {
                drain_http_request(&mut stream);
                let sse = concat!(
                    "HTTP/1.1 200 OK\r\n",
                    "Content-Type: text/event-stream\r\n",
                    "Connection: close\r\n\r\n",
                    "data: {\"type\":\"content_block_delta\",\"delta\":{\"text\":\"中文\"}}\n\n",
                    "data: {\"type\":\"content_block_delta\",\"delta\":{\"text\":\"流式\"}}\n\n",
                    "data: {\"type\":\"message_stop\"}\n\n"
                );
                let _ = stream.write_all(sse.as_bytes());
                let _ = stream.flush();
                let _ = stream.shutdown(std::net::Shutdown::Write);
            }
        });

        let prof_an = AiProfile::new_anthropic(
            "mock-an",
            "Mock Anthropic",
            format!("http://{addr2}"),
            "claude-sonnet-4",
            SecretRef::None,
        );
        let mut an_chunks = Vec::new();
        let full_an = run_ai_request_streaming(
            AiRunRequest {
                profile: prof_an,
                api_key: Some("sk-ant-mock-5678".to_string()),
                working_dir: dir.path().to_path_buf(),
                system_prompt: None,
                user_prompt: "hi".to_string(),
                timeout_secs: 10,
            },
            new_cancel_token(),
            Some(&log_dir),
            |ev| {
                if let AiStreamEvent::Chunk(c) = ev {
                    an_chunks.push(c);
                }
            },
        )
        .unwrap();
        assert_eq!(an_chunks, vec!["中文", "流式"]);
        assert_eq!(full_an, "中文流式");

        let logs = load_recent_run_logs(&log_dir, 10);
        assert_eq!(logs.len(), 2);
    }
}
