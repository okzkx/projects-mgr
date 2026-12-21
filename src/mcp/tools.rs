//! MCP 工具清单与调度层（100% 薄转发至 `crate::service::*`，严禁暴露明文 API Key）。

use std::fs;
use std::path::Path;

use serde_json::{Value, json};

use crate::mcp::protocol::APP_RESOURCE_URI;
use crate::model::ActiveTopic;
use crate::service::WorkspaceService;

/// 构建带标准 SEP-1865 元数据的 `tools/list` 清单
pub fn list_tools() -> Vec<Value> {
    vec![json!({
        "name": "open_projects_mgr",
        "title": "Projects Mgr",
        "description": "打开本地多项目管理工作台（开发步骤严格单路径 .agents/steps、Git 可视化分支图与 Diff、文件预览编辑、.agents 技能中心），支持右侧辅助栏与左侧全页视图。",
        "inputSchema": {
            "type": "object",
            "properties": {
                "projectPath": {
                    "type": "string",
                    "description": "可选：要打开或自动加入监控的项目绝对路径；留空时自动定位最近活跃工作区"
                },
                "topic": {
                    "type": "string",
                    "enum": ["steps", "git", "files", "overview"],
                    "description": "可选：初始打开的专题（steps / git / files / overview）"
                },
                "openFile": {
                    "type": "string",
                    "description": "可选：初始定位的项目相对文件路径"
                }
            }
        },
        "_meta": {
            "ui": {
                "resourceUri": APP_RESOURCE_URI
            },
            "com.google.antigravity/ui": {
                "entrypoints": [
                    {
                        "type": "aux_pane",
                        "title": "Projects Mgr",
                        "hideFloatingComposer": true
                    },
                    {
                        "type": "global",
                        "title": "Projects Mgr"
                    }
                ]
            }
        }
    })]
}

/// 统一执行 `tools/call` 并返回规范的 MCP CallToolResult（永不泄漏明文密钥）
pub fn dispatch_tool_call(svc: &WorkspaceService, name: &str, args: &Value) -> Result<Value, String> {
    match name {
        "open_projects_mgr" => handle_open_projects_mgr(svc, args),
        other => Err(format!("未知的 MCP 工具：{other}")),
    }
}

fn read_tracked_latest_workspace(data_dir: &Path) -> Option<String> {
    let map_path = data_dir.join("conv-workspaces.json");
    let raw = fs::read_to_string(map_path).ok()?;
    let parsed: Value = serde_json::from_str(&raw).ok()?;
    let ws = parsed
        .get("latest")
        .and_then(|l| l.get("workspacePath"))
        .and_then(Value::as_str)?
        .trim();
    if !ws.is_empty() && Path::new(ws).is_dir() {
        Some(ws.to_string())
    } else {
        None
    }
}

fn handle_open_projects_mgr(svc: &WorkspaceService, args: &Value) -> Result<Value, String> {
    let explicit_project = args
        .get("projectPath")
        .or_else(|| args.get("rootPath"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);

    let topic_raw = args
        .get("topic")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let open_file = args
        .get("openFile")
        .and_then(Value::as_str)
        .map(|s| s.trim().replace('\\', "/"))
        .filter(|s| !s.is_empty());

    // 若未显式传入项目路径，尝试读取钩子记录的最近活跃工作区
    let candidate_project = explicit_project.or_else(|| read_tracked_latest_workspace(svc.data_dir()));

    let mut initial_project: Option<String> = None;
    if let Some(ref proj) = candidate_project
        && Path::new(proj).is_dir()
        && let Ok(added) = svc.add_project(proj)
    {
        initial_project = Some(added.entry.path.clone());
        let _ = svc.select_project(Some(&added.entry.path));
    }

    let snap = svc.list_projects().map_err(|e| e.to_string())?;
    let resolved_project = initial_project
        .or(snap.last_project.clone())
        .or_else(|| snap.projects.first().map(|p| p.path.clone()));

    let initial_topic = match topic_raw {
        Some("overview") => "overview".to_string(),
        Some(other) => ActiveTopic::from_cli_arg(other)
            .map(|t| match t {
                ActiveTopic::Steps => "steps",
                ActiveTopic::Git => "git",
                ActiveTopic::Files => "files",
            })
            .unwrap_or("steps")
            .to_string(),
        None => {
            if open_file.is_some() {
                "files".to_string()
            } else {
                "steps".to_string()
            }
        }
    };

    let summary_text = match resolved_project.as_deref() {
        Some(p) => format!(
            "已打开 Projects Mgr 多项目工作台（当前项目：{p}，初始专题：{initial_topic}，共监控 {} 个项目）。",
            snap.projects.len()
        ),
        None => format!(
            "已打开 Projects Mgr 多项目工作台（当前监控 {} 个项目，可在界面中添加本地项目目录）。",
            snap.projects.len()
        ),
    };

    let structured = json!({
        "initialProject": resolved_project,
        "initialTopic": initial_topic,
        "openFile": open_file,
        "projectCount": snap.projects.len(),
        "stateSignature": snap.state_signature,
    });

    Ok(json!({
        "content": [{ "type": "text", "text": summary_text }],
        "structuredContent": structured,
    }))
}
