//! 纯 Rust stdio JSON-RPC 2.0 MCP Server 主循环（严格只写合法 JSON-RPC 到 `stdout`，零日志污染）。

use std::io::{self, BufRead, BufReader, Write};

use anyhow::Result;
use serde_json::{Value, json};

use crate::cli::CliOptions;
use crate::logging::{self, LogLevel};
use crate::mcp::protocol::{
    APP_RESOURCE_MIME, APP_RESOURCE_URI, ERR_INTERNAL, ERR_INVALID_PARAMS, ERR_METHOD_NOT_FOUND,
    ERR_PARSE, JsonRpcRequest, JsonRpcResponse, McpServerConfig, resolve_and_read_app_html,
};
use crate::mcp::tools;
use crate::service::WorkspaceService;
use crate::storage::resolve_app_data_dir;

/// 以纯 Rust stdio 模式运行 MCP Server，直到 `stdin` EOF 优雅退出。
pub fn run_stdio_server(opts: &CliOptions) -> Result<()> {
    let data_dir = resolve_app_data_dir(opts.state_dir.as_deref())?;
    // 严禁把日志写到 stdout/stderr 干扰 MCP 宿主协议流，仅落盘到数据目录日志文件
    logging::init_logging(Some(&data_dir), LogLevel::Info, false);
    logging::info("mcp", "projects-mgr 纯 Rust stdio MCP Server 启动");

    let mut svc_opts = opts.clone();
    svc_opts.state_dir = Some(data_dir);
    let svc = WorkspaceService::new(svc_opts)?;
    let cfg = McpServerConfig::from_cli_options(opts);

    let stdin = io::stdin();
    let stdout = io::stdout();
    let reader = BufReader::new(stdin.lock());
    let writer = stdout.lock();
    serve_stdio_loop(reader, writer, &svc, &cfg)
}

/// 可测试的纯内存/管道 JSON-RPC 2.0 消息循环
pub fn serve_stdio_loop<R: BufRead, W: Write>(
    mut reader: R,
    mut writer: W,
    svc: &WorkspaceService,
    cfg: &McpServerConfig,
) -> Result<()> {
    let mut line = String::new();
    loop {
        line.clear();
        let n = reader.read_line(&mut line)?;
        if n == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let req: JsonRpcRequest = match serde_json::from_str(trimmed) {
            Ok(parsed) => parsed,
            Err(err) => {
                let resp = JsonRpcResponse::err(Value::Null, ERR_PARSE, format!("JSON 解析失败: {err}"));
                write_response(&mut writer, &resp)?;
                continue;
            }
        };

        // JSON-RPC 通知（无 id）绝不回包
        let Some(id) = req.id.clone() else {
            continue;
        };

        let resp = handle_request(id, &req.method, req.params.as_ref(), svc, cfg);
        write_response(&mut writer, &resp)?;
    }
    Ok(())
}

fn write_response<W: Write>(writer: &mut W, resp: &JsonRpcResponse) -> Result<()> {
    let serialized = serde_json::to_string(resp)?;
    writer.write_all(serialized.as_bytes())?;
    writer.write_all(b"\n")?;
    writer.flush()?;
    Ok(())
}

fn handle_request(
    id: Value,
    method: &str,
    params: Option<&Value>,
    svc: &WorkspaceService,
    cfg: &McpServerConfig,
) -> JsonRpcResponse {
    match method {
        "initialize" => {
            let proto = params
                .and_then(|p| p.get("protocolVersion"))
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("2025-03-26");
            JsonRpcResponse::ok(
                id,
                json!({
                    "protocolVersion": proto,
                    "capabilities": {
                        "tools": { "listChanged": false },
                        "resources": { "subscribe": false, "listChanged": false }
                    },
                    "serverInfo": {
                        "name": "projects-mgr",
                        "version": env!("CARGO_PKG_VERSION")
                    }
                }),
            )
        }
        "ping" => JsonRpcResponse::ok(id, json!({})),
        "resources/list" => JsonRpcResponse::ok(
            id,
            json!({
                "resources": [{
                    "uri": APP_RESOURCE_URI,
                    "name": "开发平台工作台 UI",
                    "description": "Self-contained interactive multi-project workbench (Steps / Git / Files / Skills) for Antigravity MCP Apps.",
                    "mimeType": APP_RESOURCE_MIME,
                    "_meta": {
                        "ui": { "prefersBorder": false }
                    }
                }]
            }),
        ),
        "resources/read" => {
            let uri = params
                .and_then(|p| p.get("uri"))
                .and_then(Value::as_str)
                .unwrap_or_default();
            if uri != APP_RESOURCE_URI {
                return JsonRpcResponse::err(
                    id,
                    ERR_INVALID_PARAMS,
                    format!("未知的资源 URI：{uri}"),
                );
            }
            match resolve_and_read_app_html(cfg) {
                Ok(html) => JsonRpcResponse::ok(
                    id,
                    json!({
                        "contents": [{
                            "uri": APP_RESOURCE_URI,
                            "mimeType": APP_RESOURCE_MIME,
                            "text": html,
                            "_meta": {
                                "ui": { "prefersBorder": false }
                            }
                        }]
                    }),
                ),
                Err(err) => JsonRpcResponse::err(id, ERR_INTERNAL, err.to_string()),
            }
        }
        "tools/list" => JsonRpcResponse::ok(id, json!({ "tools": tools::list_tools() })),
        "tools/call" => {
            let Some(name) = params
                .and_then(|p| p.get("name"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                return JsonRpcResponse::err(id, ERR_INVALID_PARAMS, "tools/call 缺少工具名 name");
            };
            let empty_obj = json!({});
            let arguments = params
                .and_then(|p| p.get("arguments"))
                .unwrap_or(&empty_obj);
            match tools::dispatch_tool_call(svc, name, arguments) {
                Ok(result) => JsonRpcResponse::ok(id, result),
                Err(msg) => JsonRpcResponse::ok(
                    id,
                    json!({
                        "isError": true,
                        "content": [{ "type": "text", "text": msg }],
                        "structuredContent": { "error": msg }
                    }),
                ),
            }
        }
        other => JsonRpcResponse::err(id, ERR_METHOD_NOT_FOUND, format!("不支持的 MCP 方法：{other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::io::Cursor;
    use tempfile::TempDir;

    #[test]
    fn stdio_loop_handles_handshake_notifications_resources_and_open_tool() {
        let tmp = TempDir::new().unwrap();
        let html_file = tmp.path().join("agy-app.html");
        fs::write(&html_file, "<!doctype html><html><body>MCP_OK</body></html>").unwrap();

        let svc = WorkspaceService::new_in_dir(tmp.path().join("state")).unwrap();
        let cfg = McpServerConfig {
            data_dir: Some(tmp.path().join("state")),
            app_html_override: Some(html_file),
            plugin_root: None,
        };

        let input = [
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26"}}"#,
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            "",
            r#"{"jsonrpc":"2.0","id":2,"method":"ping"}"#,
            r#"{"jsonrpc":"2.0","id":3,"method":"resources/list"}"#,
            r#"{"jsonrpc":"2.0","id":4,"method":"resources/read","params":{"uri":"ui://projects-mgr/app.html"}}"#,
            r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"open_projects_mgr","arguments":{}}}"#,
            r#"{"jsonrpc":"2.0","id":6,"method":"resources/read","params":{"uri":"ui://invalid"}}"#,
            r#"{"jsonrpc":"2.0","id":7,"method":"tools/list"}"#,
            r#"{"jsonrpc":"2.0","id":8,"method":"tools/call","params":{"name":"pm_system_pick_directory_poll","arguments":{"jobId":"pick-missing"}}}"#,
        ]
        .join("\n")
            + "\n";

        let mut output = Vec::new();
        serve_stdio_loop(Cursor::new(input.as_bytes()), &mut output, &svc, &cfg).unwrap();

        let out_str = String::from_utf8(output).unwrap();
        let lines: Vec<Value> = out_str
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();

        // 通知与空行不回包，共 8 条精准 JSON-RPC 响应
        assert_eq!(lines.len(), 8);
        assert_eq!(lines[0]["id"], 1);
        assert_eq!(lines[0]["result"]["serverInfo"]["name"], "projects-mgr");
        assert_eq!(lines[1]["id"], 2);
        assert_eq!(lines[2]["result"]["resources"][0]["mimeType"], APP_RESOURCE_MIME);
        assert!(
            lines[3]["result"]["contents"][0]["text"]
                .as_str()
                .unwrap()
                .contains("MCP_OK")
        );
        assert_eq!(lines[4]["result"]["structuredContent"]["initialTopic"], "steps");
        assert_eq!(lines[5]["error"]["code"], ERR_INVALID_PARAMS);

        let tool_list = lines[6]["result"]["tools"].as_array().unwrap();
        let start_tool = tool_list
            .iter()
            .find(|t| t["name"] == "pm_system_pick_directory_start")
            .expect("tools/list 应包含 pm_system_pick_directory_start");
        assert_eq!(start_tool["_meta"]["ui"]["visibility"], json!(["app"]));
        assert!(
            tool_list
                .iter()
                .any(|t| t["name"] == "pm_system_pick_directory_poll")
        );
        assert_eq!(
            lines[7]["result"]["structuredContent"]["data"]["status"],
            "error"
        );
    }
}
