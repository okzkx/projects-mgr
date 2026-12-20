//! M6（6.3.3）无外网离线全链路集成测试：
//! 1. 缺失 step-init 技能检测 -> 一键补齐 -> 采集只读线索 -> 模拟 CLI 生成 `.agents/steps` -> 看板自动重载（保留旧文档）
//! 2. 慢速模拟 CLI 收到取消令牌后及时杀掉进程树并上报 Cancelled
//! 3. 本地 Mock OpenAI HTTP SSE 增量流式生成中文提交语 + 服务端异常断流报错兜底

use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::Command;
use std::sync::atomic::Ordering;
use std::thread;
use std::time::{Duration, Instant};

use projects_mgr::ai::{
    AiProfile, AiRunRequest, AiStreamEvent, SecretRef, build_commit_message_prompt,
    build_step_init_prompt, collect_step_init_clues, load_recent_run_logs, new_cancel_token,
    parse_generated_commit_message, run_ai_request_streaming,
};
use projects_mgr::skills::{
    CoreSkillStatus, SkillScope, install_bundled_skill, scan_skills_in_root,
};
use projects_mgr::steps::parse_steps_workspace;
use tempfile::TempDir;

fn init_git_repo_with_commit(dir: &std::path::Path) {
    let run = |args: &[&str]| {
        let status = Command::new("git")
            .current_dir(dir)
            .args(args)
            .status()
            .expect("git command should run");
        assert!(status.success(), "git {args:?} failed");
    };
    run(&["init", "-b", "main"]);
    run(&["config", "user.name", "TestBot"]);
    run(&["config", "user.email", "test@example.com"]);
    fs::write(dir.join("README.md"), "# Demo Repo\n").unwrap();
    fs::create_dir_all(dir.join("docs/steps")).unwrap();
    fs::write(dir.join("docs/steps/old_plan.md"), "# legacy plan\n").unwrap();
    run(&["add", "."]);
    run(&["commit", "-m", "chore: initial repo snapshot"]);
}

#[test]
fn m6_step_init_preflight_install_mock_cli_and_roadmap_reload() {
    let repo_tmp = TempDir::new().unwrap();
    let skills_tmp = TempDir::new().unwrap();
    let data_tmp = TempDir::new().unwrap();

    init_git_repo_with_commit(repo_tmp.path());

    // 1. 初始状态：无 .agents/steps，且隔离技能目录缺失 step-init
    let before = parse_steps_workspace(repo_tmp.path());
    assert!(!before.has_steps_dir);

    let scan_before = scan_skills_in_root(SkillScope::ProjectLocal, skills_tmp.path(), data_tmp.path());
    let init_before = scan_before
        .core_skills
        .iter()
        .find(|s| s.name == "step-init")
        .unwrap();
    assert_eq!(init_before.status, CoreSkillStatus::Missing);

    // 2. 通过 6.2 引擎补齐 step-init 后再次扫描应就绪
    install_bundled_skill("step-init", skills_tmp.path(), data_tmp.path()).expect("install step-init");
    let scan_after = scan_skills_in_root(SkillScope::ProjectLocal, skills_tmp.path(), data_tmp.path());
    let init_after = scan_after
        .core_skills
        .iter()
        .find(|s| s.name == "step-init")
        .unwrap();
    assert_eq!(init_after.status, CoreSkillStatus::Ready);

    // 3. 采集只读线索并构造 /step-init 提示词
    let clues = collect_step_init_clues(repo_tmp.path());
    assert!(clues.existing_docs.contains(&"README.md".to_string()));
    assert!(clues.legacy_step_dirs.contains(&"docs/steps".to_string()));
    assert!(clues.recent_commits.iter().any(|c| c.contains("initial repo snapshot")));

    let prompt = build_step_init_prompt(repo_tmp.path(), &clues, false);
    assert!(prompt.contains("严禁只套空壳模板"));

    // 4. 用本地模拟 CLI 脚本模拟流式输出并写入合法 .agents/steps 文档（保留旧文档）
    let script_path = data_tmp.path().join("mock_step_init.ps1");
    let script_body = "\u{feff}[Console]::OutputEncoding = [System.Text.Encoding]::UTF8\r\n\
Write-Output \"[step-init] 正在盘点 README 与 Git 提交...\"\r\n\
New-Item -ItemType Directory -Force -Path \".agents\\steps\\1-基础骨架\" | Out-Null\r\n\
$roadmap = @\"\r\n\
---\r\n\
schema: agy-steps/v1\r\n\
kind: roadmap\r\n\
project: demo-repo\r\n\
title: Demo 开发路线图\r\n\
subtitle: 由 mock /step-init 盘点生成\r\n\
updated_at: \"2026-12-21\"\r\n\
current_step: 1\r\n\
next_segment: \"1.1\"\r\n\
---\r\n\
\r\n\
# Demo 开发路线图\r\n\
\r\n\
| 步骤 | 主题与核心内容 | 里程碑 | 当前状态 | 详情入口 |\r\n\
|---|---|---|---|---|\r\n\
| 步骤 1 | 基础骨架 | M1 | 🚧 施工中 | [步骤 1](1-基础骨架/README.md) |\r\n\
\"@\r\n\
[System.IO.File]::WriteAllText((Join-Path (Get-Location) \".agents\\steps\\学习目标实现步骤.md\"), $roadmap, (New-Object System.Text.UTF8Encoding($false)))\r\n\
$step1 = @\"\r\n\
---\r\n\
schema: agy-steps/v1\r\n\
kind: step\r\n\
id: 1\r\n\
title: 基础骨架\r\n\
milestone: M1\r\n\
status: in_progress\r\n\
status_label: 施工中\r\n\
summary: 初始化仓库并验证单路径看板\r\n\
---\r\n\
\r\n\
# 步骤 1：基础骨架\r\n\
\"@\r\n\
[System.IO.File]::WriteAllText((Join-Path (Get-Location) \".agents\\steps\\1-基础骨架\\README.md\"), $step1, (New-Object System.Text.UTF8Encoding($false)))\r\n\
Write-Output \"[step-init] 已写出 .agents/steps/学习目标实现步骤.md\"\r\n";
    fs::write(&script_path, script_body).unwrap();

    let profile = AiProfile::new_local_cli(
        "mock-init",
        "Mock Step-Init CLI",
        "powershell.exe",
        vec![
            "-NoProfile".to_string(),
            "-ExecutionPolicy".to_string(),
            "Bypass".to_string(),
            "-File".to_string(),
            script_path.to_string_lossy().to_string(),
        ],
    );

    let req = AiRunRequest {
        profile,
        api_key: None,
        working_dir: repo_tmp.path().to_path_buf(),
        system_prompt: None,
        user_prompt: prompt,
        timeout_secs: 30,
    };

    let ai_logs_dir = data_tmp.path().join("ai_logs");
    let mut events = Vec::new();
    let cancel = new_cancel_token();
    let out = run_ai_request_streaming(req, cancel, Some(&ai_logs_dir), |ev| {
        events.push(ev);
    })
    .expect("mock CLI should succeed");

    assert!(out.contains("已写出 .agents/steps/学习目标实现步骤.md"));
    assert!(events.iter().any(|e| matches!(e, AiStreamEvent::Finished { .. })));

    // 5. 自动重载开发步骤看板 -> 识别出新路线图，且旧目录文件完好保留
    let reloaded = parse_steps_workspace(repo_tmp.path());
    assert!(reloaded.has_steps_dir);
    assert_eq!(reloaded.title, "Demo 开发路线图");
    assert_eq!(reloaded.steps.len(), 1);
    assert!(repo_tmp.path().join("docs/steps/old_plan.md").is_file());

    // 6. 验证运行日志写入在独立数据目录（绝不在项目仓库内）
    let logs = load_recent_run_logs(&ai_logs_dir, 10);
    assert_eq!(logs.len(), 1);
    assert_eq!(logs[0].status, "ok");
    assert!(!repo_tmp.path().join("ai_logs").exists());
}

#[test]
fn m6_mock_cli_cancel_cleans_up_process_tree_without_hanging() {
    let data_tmp = TempDir::new().unwrap();
    let profile = AiProfile::new_local_cli(
        "mock-slow",
        "Mock Slow CLI",
        "powershell.exe",
        vec![
            "-NoProfile".to_string(),
            "-Command".to_string(),
            "Write-Output 'started'; Start-Sleep -Seconds 25".to_string(),
        ],
    );

    let cancel = new_cancel_token();
    let cancel_trigger = cancel.clone();
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(350));
        cancel_trigger.store(true, Ordering::SeqCst);
    });

    let started = Instant::now();
    let mut saw_cancelled = false;
    let req = AiRunRequest {
        profile,
        api_key: None,
        working_dir: data_tmp.path().to_path_buf(),
        system_prompt: None,
        user_prompt: "slow".to_string(),
        timeout_secs: 30,
    };

    let res = run_ai_request_streaming(req, cancel, Some(data_tmp.path()), |ev| {
        if matches!(ev, AiStreamEvent::Cancelled) {
            saw_cancelled = true;
        }
    });

    assert!(res.is_err());
    assert!(saw_cancelled);
    assert!(
        started.elapsed() < Duration::from_secs(6),
        "cancellation should abort slow CLI promptly"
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
fn m6_mock_openai_sse_commit_message_streaming_and_dropped_stream_recovery() {
    let data_tmp = TempDir::new().unwrap();

    // 1. 正常增量 SSE 提交语流式生成
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        drain_http_request(&mut stream);

        let body = concat!(
            "data: {\"choices\":[{\"delta\":{\"content\":\"feat(6.3.2): 补齐中文提交语流式生成\"}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"\\n\\n- 仅读取已暂存 Diff\\n- 回填后由人工确认再提交\"}}]}\n\n",
            "data: [DONE]\n\n"
        );
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        stream.write_all(resp.as_bytes()).unwrap();
        let _ = stream.flush();
        let _ = stream.shutdown(std::net::Shutdown::Write);
    });

    let (sys, usr) = build_commit_message_prompt("diff --git a/a.rs b/a.rs\n+fn hi() {}", Some("分支 step/6.3"));
    let profile = AiProfile::new_openai_compat(
        "mock-sse",
        "Mock OpenAI SSE",
        format!("http://{addr}/v1"),
        "mock-model",
        SecretRef::None,
    );
    let req = AiRunRequest {
        profile,
        api_key: Some("sk-secret-mock-token-9999".to_string()),
        working_dir: data_tmp.path().to_path_buf(),
        system_prompt: Some(sys),
        user_prompt: usr,
        timeout_secs: 15,
    };

    let ai_logs_dir = data_tmp.path().join("ai_logs");
    let mut chunk_count = 0usize;
    let out = run_ai_request_streaming(req, new_cancel_token(), Some(&ai_logs_dir), |ev| {
        if matches!(ev, AiStreamEvent::Chunk(_)) {
            chunk_count += 1;
        }
    })
    .expect("SSE stream should succeed");
    server.join().unwrap();

    assert_eq!(chunk_count, 2);
    let (subject, body) = parse_generated_commit_message(&out);
    assert_eq!(subject, "feat(6.3.2): 补齐中文提交语流式生成");
    assert!(body.contains("仅读取已暂存 Diff"));
    assert!(body.contains("回填后由人工确认再提交"));

    // 确认日志中不含任何明文 API Key
    let raw_log = fs::read_to_string(ai_logs_dir.join("runs.jsonl")).unwrap();
    assert!(!raw_log.contains("sk-secret-mock-token-9999"));

    // 2. 服务端异常 500 响应应返回清晰错误并触发 Failed 事件
    let err_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let err_addr = err_listener.local_addr().unwrap();
    let err_server = thread::spawn(move || {
        let (mut stream, _) = err_listener.accept().unwrap();
        let mut req_buf = [0u8; 2048];
        let _ = stream.read(&mut req_buf);
        let msg = "{\"error\":\"upstream overloaded\"}";
        let resp = format!(
            "HTTP/1.1 500 Internal Server Error\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            msg.len(),
            msg
        );
        stream.write_all(resp.as_bytes()).unwrap();
    });

    let err_profile = AiProfile::new_openai_compat(
        "mock-err",
        "Mock Error SSE",
        format!("http://{err_addr}/v1"),
        "mock-model",
        SecretRef::None,
    );
    let mut saw_failed = false;
    let err_res = run_ai_request_streaming(
        AiRunRequest {
            profile: err_profile,
            api_key: None,
            working_dir: data_tmp.path().to_path_buf(),
            system_prompt: None,
            user_prompt: "hi".to_string(),
            timeout_secs: 10,
        },
        new_cancel_token(),
        Some(data_tmp.path()),
        |ev| {
            if matches!(ev, AiStreamEvent::Failed(_)) {
                saw_failed = true;
            }
        },
    );
    err_server.join().unwrap();

    assert!(err_res.is_err());
    assert!(saw_failed);
}
