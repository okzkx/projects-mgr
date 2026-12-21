//! MCP JSON-RPC 2.0 协议帧结构、SEP-1865 常量与 `ui://projects-mgr/app.html` 安全读取器。

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::cli::CliOptions;

/// SEP-1865 UI 资源 URI
pub const APP_RESOURCE_URI: &str = "ui://projects-mgr/app.html";
/// SEP-1865 MCP App MIME 类型
pub const APP_RESOURCE_MIME: &str = "text/html;profile=mcp-app";
/// Antigravity 宿主允许的单文件 HTML 体积上限（10 MiB）
pub const MAX_APP_HTML_BYTES: usize = 10 * 1024 * 1024;
/// 支持热更新前端单文件的环境变量名
pub const ENV_APP_HTML: &str = "PROJECTS_MGR_APP_HTML";

pub const JSONRPC_VERSION: &str = "2.0";
pub const ERR_PARSE: i64 = -32700;
pub const ERR_INVALID_REQUEST: i64 = -32600;
pub const ERR_METHOD_NOT_FOUND: i64 = -32601;
pub const ERR_INVALID_PARAMS: i64 = -32602;
pub const ERR_INTERNAL: i64 = -32603;

/// MCP Server 运行期配置
#[derive(Debug, Clone, Default)]
pub struct McpServerConfig {
    pub data_dir: Option<PathBuf>,
    pub app_html_override: Option<PathBuf>,
    pub plugin_root: Option<PathBuf>,
}

impl McpServerConfig {
    pub fn from_cli_options(opts: &CliOptions) -> Self {
        Self {
            data_dir: opts.state_dir.clone(),
            app_html_override: opts.app_html.clone(),
            plugin_root: opts.plugin_root.clone(),
        }
    }
}

/// JSON-RPC 2.0 请求或通知
#[derive(Debug, Clone, Deserialize)]
pub struct JsonRpcRequest {
    #[serde(default)]
    pub jsonrpc: Option<String>,
    #[serde(default)]
    pub id: Option<Value>,
    pub method: String,
    #[serde(default)]
    pub params: Option<Value>,
}

/// JSON-RPC 2.0 错误对象
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct JsonRpcError {
    pub code: i64,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

/// JSON-RPC 2.0 响应对象
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JsonRpcResponse {
    pub jsonrpc: &'static str,
    pub id: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<JsonRpcError>,
}

impl JsonRpcResponse {
    pub fn ok(id: Value, result: Value) -> Self {
        Self {
            jsonrpc: JSONRPC_VERSION,
            id,
            result: Some(result),
            error: None,
        }
    }

    pub fn err(id: Value, code: i64, message: impl Into<String>) -> Self {
        Self {
            jsonrpc: JSONRPC_VERSION,
            id,
            result: None,
            error: Some(JsonRpcError {
                code,
                message: message.into(),
                data: None,
            }),
        }
    }
}

/// 解析并校验单文件 HTML 资源（优先 `PROJECTS_MGR_APP_HTML` -> `--app-html` -> `<plugin_root>/dist/agy-app.html` -> 可执行文件祖先目录 -> 开发仓库目录）。
pub fn resolve_app_html_path(cfg: &McpServerConfig) -> Result<PathBuf> {
    if let Ok(env_val) = std::env::var(ENV_APP_HTML) {
        let trimmed = env_val.trim();
        if !trimmed.is_empty() {
            return Ok(PathBuf::from(trimmed));
        }
    }
    if let Some(ref explicit) = cfg.app_html_override {
        return Ok(explicit.clone());
    }
    if let Some(ref root) = cfg.plugin_root {
        let candidate = root.join("dist").join("agy-app.html");
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        for ancestor in exe.ancestors().skip(1).take(5) {
            let candidate = ancestor.join("dist").join("agy-app.html");
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        let candidate = cwd.join("dist").join("agy-app.html");
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    let manifest_candidate = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("dist")
        .join("agy-app.html");
    if manifest_candidate.is_file() {
        return Ok(manifest_candidate);
    }

    bail!(
        "未找到 AGY 单文件界面 dist/agy-app.html（请先执行 `npm run build:agy` 或设置环境变量 {ENV_APP_HTML}）"
    )
}

/// 读取并严格校验 `ui://projects-mgr/app.html` 单文件：非空、合法 UTF-8、字节数严格 `<= 10 MiB`。
pub fn read_validated_app_html(path: &Path) -> Result<String> {
    if !path.is_file() {
        bail!("单文件界面不存在：{}", path.display());
    }
    let meta = fs::metadata(path)
        .with_context(|| format!("读取单文件界面元信息失败：{}", path.display()))?;
    let len = usize::try_from(meta.len()).unwrap_or(usize::MAX);
    if len == 0 {
        bail!("单文件界面为空：{}", path.display());
    }
    if len > MAX_APP_HTML_BYTES {
        bail!(
            "单文件界面体积超限（{} bytes > 上限 {} bytes）",
            len,
            MAX_APP_HTML_BYTES
        );
    }
    let bytes = fs::read(path)
        .with_context(|| format!("读取单文件界面失败：{}", path.display()))?;
    if bytes.is_empty() || bytes.len() > MAX_APP_HTML_BYTES {
        bail!("单文件界面体积异常：{} bytes", bytes.len());
    }
    let text = String::from_utf8(bytes)
        .with_context(|| format!("单文件界面不是合法 UTF-8：{}", path.display()))?;
    if text.trim().is_empty() {
        bail!("单文件界面正文为空：{}", path.display());
    }
    Ok(text)
}

pub fn resolve_and_read_app_html(cfg: &McpServerConfig) -> Result<String> {
    let path = resolve_app_html_path(cfg)?;
    read_validated_app_html(&path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn validates_app_html_non_empty_and_10mib_ceiling() {
        let tmp = TempDir::new().unwrap();

        let empty_path = tmp.path().join("empty.html");
        fs::write(&empty_path, b"").unwrap();
        assert!(read_validated_app_html(&empty_path).is_err());

        let ok_path = tmp.path().join("ok.html");
        fs::write(&ok_path, b"<!doctype html><html><body>OK</body></html>").unwrap();
        let text = read_validated_app_html(&ok_path).unwrap();
        assert!(text.contains("OK"));

        let huge_path = tmp.path().join("huge.html");
        let huge = vec![b'a'; MAX_APP_HTML_BYTES + 1];
        fs::write(&huge_path, huge).unwrap();
        let err = read_validated_app_html(&huge_path).unwrap_err();
        assert!(err.to_string().contains("超限"));
    }
}
