//! M9 端到端 stdio MCP Server 集成测试：真实拉起 `projects-mgr-mcp` 子进程，通过 stdin/stdout 管道验通 SEP-1865 握手、资源、工具与优雅退出。

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{Value, json};
use tempfile::TempDir;

fn send_and_recv(stdin: &mut ChildStdin, reader: &mut BufReader<ChildStdout>, req: Value) -> Value {
    let line = serde_json::to_string(&req).unwrap();
    stdin.write_all(line.as_bytes()).unwrap();
    stdin.write_all(b"\n").unwrap();
    stdin.flush().unwrap();

    let mut resp_line = String::new();
    let n = reader.read_line(&mut resp_line).unwrap();
    assert!(n > 0, "MCP 子进程提前关闭 stdout");
    serde_json::from_str(resp_line.trim()).expect("stdout 必须输出合法 JSON-RPC 行")
}

#[test]
fn m9_end_to_end_stdio_mcp_server_handshake_resources_and_three_topics() {
    let tmp = TempDir::new().unwrap();
    let data_dir = tmp.path().join("mcp-state");
    let fake_html = tmp.path().join("agy-app.html");
    fs::write(
        &fake_html,
        "<!doctype html><html><head><title>Projects Mgr MCP App</title></head><body><div id=\"root\"></div></body></html>",
    )
    .unwrap();

    let mut child = Command::new(env!("CARGO_BIN_EXE_projects-mgr-mcp"))
        .arg(format!("--data_dir={}", data_dir.display()))
        .env("PROJECTS_MGR_APP_HTML", &fake_html)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("启动 projects-mgr-mcp 子进程失败");

    let mut stdin = child.stdin.take().expect("stdin piped");
    let stdout = child.stdout.take().expect("stdout piped");
    let mut reader = BufReader::new(stdout);

    // 1. initialize
    let init = send_and_recv(
        &mut stdin,
        &mut reader,
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-03-26",
                "capabilities": {},
                "clientInfo": { "name": "m9-test", "version": "0.1.0" }
            }
        }),
    );
    assert_eq!(init["id"], 1);
    assert_eq!(init["result"]["serverInfo"]["name"], "projects-mgr");
    assert!(init["result"]["capabilities"]["resources"].is_object());
    assert!(init["result"]["capabilities"]["tools"].is_object());

    // 2. notifications/initialized（无回包） + ping
    stdin
        .write_all(b"{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n")
        .unwrap();
    stdin.flush().unwrap();
    let pong = send_and_recv(
        &mut stdin,
        &mut reader,
        json!({ "jsonrpc": "2.0", "id": 2, "method": "ping" }),
    );
    assert_eq!(pong["id"], 2);
    assert!(pong["result"].is_object());

    // 3. resources/list & resources/read
    let res_list = send_and_recv(
        &mut stdin,
        &mut reader,
        json!({ "jsonrpc": "2.0", "id": 3, "method": "resources/list" }),
    );
    let resources = res_list["result"]["resources"].as_array().unwrap();
    assert_eq!(resources.len(), 1);
    assert_eq!(resources[0]["uri"], "ui://projects-mgr/app.html");
    assert_eq!(resources[0]["mimeType"], "text/html;profile=mcp-app");

    let res_read = send_and_recv(
        &mut stdin,
        &mut reader,
        json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "resources/read",
            "params": { "uri": "ui://projects-mgr/app.html" }
        }),
    );
    let html_text = res_read["result"]["contents"][0]["text"].as_str().unwrap();
    assert!(html_text.contains("Projects Mgr MCP App"));
    assert_eq!(
        res_read["result"]["contents"][0]["mimeType"],
        "text/html;profile=mcp-app"
    );

    // 4. tools/list 校验入口元数据、app-only 可见性与零明文密钥工具
    let tools_resp = send_and_recv(
        &mut stdin,
        &mut reader,
        json!({ "jsonrpc": "2.0", "id": 5, "method": "tools/list" }),
    );
    let tools = tools_resp["result"]["tools"].as_array().unwrap();
    let open_tool = tools
        .iter()
        .find(|t| t["name"] == "open_projects_mgr")
        .expect("应包含 open_projects_mgr");
    assert_eq!(open_tool["title"], "项目管理");
    assert_eq!(open_tool["_meta"]["ui"]["resourceUri"], "ui://projects-mgr/app.html");
    let entrypoints = open_tool["_meta"]["com.google.antigravity/ui"]["entrypoints"]
        .as_array()
        .unwrap();
    assert!(
        entrypoints
            .iter()
            .any(|e| e["type"] == "aux_pane" && e["title"] == "项目管理" && e["hideFloatingComposer"] == true)
    );
    assert!(entrypoints.iter().any(|e| e["type"] == "global" && e["title"] == "项目管理"));

    let git_tool = tools
        .iter()
        .find(|t| t["name"] == "pm_git_get_working_status")
        .expect("应包含 app-only Git 工具");
    assert_eq!(git_tool["_meta"]["ui"]["visibility"], json!(["app"]));

    let ac_tool = tools
        .iter()
        .find(|t| t["name"] == "pm_git_auto_commit_status")
        .expect("应包含 app-only 自动提交状态工具");
    assert_eq!(ac_tool["_meta"]["ui"]["visibility"], json!(["app"]));

    let ac_resp = send_and_recv(
        &mut stdin,
        &mut reader,
        json!({
            "jsonrpc": "2.0",
            "id": 501,
            "method": "tools/call",
            "params": {
                "name": "pm_git_auto_commit_status",
                "arguments": { "repoPath": env!("CARGO_MANIFEST_DIR") }
            }
        }),
    );
    assert!(ac_resp["result"]["structuredContent"]["data"]["cliSource"].is_string());

    // 严禁暴露任何 API Key / DPAPI 凭据工具
    assert!(
        !tools
            .iter()
            .any(|t| t["name"].as_str().unwrap_or("").contains("secret")),
        "MCP 工具绝不应暴露凭据读写接口"
    );

    // 5. 空参 open_projects_mgr({}) 返回有效默认视图
    let open_empty = send_and_recv(
        &mut stdin,
        &mut reader,
        json!({
            "jsonrpc": "2.0",
            "id": 6,
            "method": "tools/call",
            "params": { "name": "open_projects_mgr", "arguments": {} }
        }),
    );
    assert!(open_empty["result"]["isError"].is_null());
    assert_eq!(
        open_empty["result"]["structuredContent"]["initialTopic"],
        "steps"
    );

    // 6. 添加本仓库并全链路复用工作区/Git/严格单路径步骤/文件/快捷键/技能中心服务
    let repo_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let repo_str = repo_dir.to_string_lossy().to_string();

    let added = send_and_recv(
        &mut stdin,
        &mut reader,
        json!({
            "jsonrpc": "2.0",
            "id": 7,
            "method": "tools/call",
            "params": {
                "name": "pm_workspace_add_project",
                "arguments": { "path": repo_str }
            }
        }),
    );
    assert!(added["result"]["isError"].is_null());
    assert_eq!(added["result"]["structuredContent"]["data"]["is_new"], true);

    let listed = send_and_recv(
        &mut stdin,
        &mut reader,
        json!({
            "jsonrpc": "2.0",
            "id": 8,
            "method": "tools/call",
            "params": { "name": "list_monitored_projects", "arguments": {} }
        }),
    );
    assert_eq!(listed["result"]["structuredContent"]["count"], 1);

    let summary = send_and_recv(
        &mut stdin,
        &mut reader,
        json!({
            "jsonrpc": "2.0",
            "id": 9,
            "method": "tools/call",
            "params": {
                "name": "get_project_summary",
                "arguments": { "projectPath": repo_str }
            }
        }),
    );
    assert_eq!(
        summary["result"]["structuredContent"]["summary"]["steps"]["has_steps_dir"],
        true
    );

    let git_status = send_and_recv(
        &mut stdin,
        &mut reader,
        json!({
            "jsonrpc": "2.0",
            "id": 10,
            "method": "tools/call",
            "params": {
                "name": "pm_git_get_working_status",
                "arguments": { "repoPath": repo_str }
            }
        }),
    );
    assert!(git_status["result"]["isError"].is_null());
    assert!(git_status["result"]["structuredContent"]["data"]["counts"].is_object());

    let steps_ws = send_and_recv(
        &mut stdin,
        &mut reader,
        json!({
            "jsonrpc": "2.0",
            "id": 11,
            "method": "tools/call",
            "params": {
                "name": "pm_steps_load_workspace",
                "arguments": { "repoPath": repo_str }
            }
        }),
    );
    assert_eq!(steps_ws["result"]["structuredContent"]["data"]["found"], true);
    assert!(
        steps_ws["result"]["structuredContent"]["data"]["stats"]["totalSteps"]
            .as_u64()
            .unwrap()
            >= 9
    );

    let files_dir = send_and_recv(
        &mut stdin,
        &mut reader,
        json!({
            "jsonrpc": "2.0",
            "id": 12,
            "method": "tools/call",
            "params": {
                "name": "pm_files_list_dir",
                "arguments": { "repoPath": repo_str, "relDir": "", "showHidden": true }
            }
        }),
    );
    assert!(
        files_dir["result"]["structuredContent"]["data"]["entries"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["name"] == "Cargo.toml")
    );

    let shortcuts = send_and_recv(
        &mut stdin,
        &mut reader,
        json!({
            "jsonrpc": "2.0",
            "id": 13,
            "method": "tools/call",
            "params": { "name": "pm_shortcuts_list", "arguments": {} }
        }),
    );
    assert!(
        shortcuts["result"]["structuredContent"]["data"]
            .as_array()
            .unwrap()
            .len()
            >= 15
    );

    let skills_scan = send_and_recv(
        &mut stdin,
        &mut reader,
        json!({
            "jsonrpc": "2.0",
            "id": 14,
            "method": "tools/call",
            "params": {
                "name": "pm_skills_scan",
                "arguments": { "repoPath": repo_str, "scope": "project_local" }
            }
        }),
    );
    assert!(skills_scan["result"]["isError"].is_null());
    assert!(
        skills_scan["result"]["structuredContent"]["data"]["coreSkills"]
            .as_array()
            .unwrap()
            .len()
            >= 5
    );

    // 7. 异常工具名与异常资源 URI 返回规范错误且不崩溃
    let bad_tool = send_and_recv(
        &mut stdin,
        &mut reader,
        json!({
            "jsonrpc": "2.0",
            "id": 15,
            "method": "tools/call",
            "params": { "name": "non_existent_tool", "arguments": {} }
        }),
    );
    assert_eq!(bad_tool["result"]["isError"], true);

    let bad_uri = send_and_recv(
        &mut stdin,
        &mut reader,
        json!({
            "jsonrpc": "2.0",
            "id": 16,
            "method": "resources/read",
            "params": { "uri": "file:///etc/passwd" }
        }),
    );
    assert_eq!(bad_uri["error"]["code"], -32602);

    // 8. 关闭 stdin，子进程优雅退出（退出码 0）
    drop(stdin);
    let status = child.wait().expect("等待 MCP 子进程退出失败");
    assert!(status.success(), "MCP 子进程应以退出码 0 优雅退出: {status}");
}

#[test]
fn m14_projects_mgr_mcp_binary_supports_cli_subcommands_and_json_output() {
    let tmp = TempDir::new().unwrap();
    let state_dir = tmp.path().join("cli-bin-state");
    let repo_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let repo_str = repo_dir.to_string_lossy().to_string();
    let bin = env!("CARGO_BIN_EXE_projects-mgr-mcp");

    // 1. help
    let help = Command::new(bin).arg("help").output().expect("运行 help 失败");
    assert!(help.status.success());
    let help_stdout = String::from_utf8(help.stdout).unwrap();
    assert!(help_stdout.contains("list"));
    assert!(help_stdout.contains("summary"));
    assert!(help_stdout.contains("--mcp"));

    // 2. list --json（空隔离目录返回 0 个项目，合法 JSON）
    let list_empty = Command::new(bin)
        .args(["list", "--json", &format!("--state-dir={}", state_dir.display())])
        .output()
        .expect("运行 list --json 失败");
    assert!(list_empty.status.success());
    let list_val: Value =
        serde_json::from_slice(&list_empty.stdout).expect("list --json 应返回合法 JSON");
    assert_eq!(list_val["count"], 0);

    // 3. summary <repo> --json
    let summary = Command::new(bin)
        .args(["summary", &repo_str, "--json"])
        .output()
        .expect("运行 summary --json 失败");
    assert!(summary.status.success());
    let summary_val: Value =
        serde_json::from_slice(&summary.stdout).expect("summary --json 应返回合法 JSON");
    assert_eq!(summary_val["exists"], true);
    assert_eq!(summary_val["summary"]["git"]["is_repo"], true);
    assert_eq!(summary_val["summary"]["steps"]["has_steps_dir"], true);

    // 4. steps <repo> --json
    let steps = Command::new(bin)
        .args(["steps", &repo_str, "--json"])
        .output()
        .expect("运行 steps --json 失败");
    assert!(steps.status.success());
    let steps_val: Value =
        serde_json::from_slice(&steps.stdout).expect("steps --json 应返回合法 JSON");
    assert_eq!(steps_val["found"], true);
    assert!(steps_val["stats"]["totalSteps"].as_u64().unwrap() >= 14);

    // 5. git <repo> --json
    let git = Command::new(bin)
        .args(["git", &repo_str, "--json"])
        .output()
        .expect("运行 git --json 失败");
    assert!(git.status.success());
    let git_val: Value =
        serde_json::from_slice(&git.stdout).expect("git --json 应返回合法 JSON");
    assert_eq!(git_val["isRepo"], true);
    assert!(git_val["working"]["counts"].is_object());

    // 6. 不存在的目录返回非 0 退出码
    let missing_dir = tmp.path().join("definitely_does_not_exist_14");
    let bad = Command::new(bin)
        .args(["summary", &missing_dir.to_string_lossy()])
        .output()
        .expect("运行不存在目录 summary 失败");
    assert!(!bad.status.success(), "不存在目录应返回非 0 退出码");
}
