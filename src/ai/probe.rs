//! AI 供应方一键连通性探活：CLI 通道检测可执行性与版本输出，HTTP 通道轻量只读探活并返回延迟或清晰鉴权原因。

use std::process::Command;
use std::time::{Duration, Instant};

use crate::ai::cli_probe::locate_binary_on_path;
use crate::ai::config::{AiProfile, AiProviderKind};
use crate::ai::secrets::scrub_secret_from_text;

/// 连通性测试结果
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectivityResult {
    pub ok: bool,
    pub latency_ms: u64,
    pub summary: String,
}

/// 探测指定 AI Profile 的可用性与响应延迟（只读轻量请求，绝不写入任何文件或打印明文 Key）
pub fn test_profile_connectivity(
    profile: &AiProfile,
    api_key: Option<&str>,
) -> ConnectivityResult {
    let start = Instant::now();
    match profile.kind {
        AiProviderKind::LocalCli => probe_local_cli(profile, start),
        AiProviderKind::OpenAiCompat => probe_http_openai(profile, api_key, start),
        AiProviderKind::Anthropic => probe_http_anthropic(profile, api_key, start),
    }
}

fn probe_local_cli(profile: &AiProfile, start: Instant) -> ConnectivityResult {
    let cmd = profile.cli_command.trim();
    if cmd.is_empty() {
        return ConnectivityResult {
            ok: false,
            latency_ms: 0,
            summary: "未填写 CLI 命令或路径".to_string(),
        };
    }
    let Some(resolved) = locate_binary_on_path(cmd) else {
        return ConnectivityResult {
            ok: false,
            latency_ms: start.elapsed().as_millis() as u64,
            summary: format!("未在 PATH 中找到可执行程序：{cmd}"),
        };
    };

    let output = run_hidden_version(&resolved);
    let ms = start.elapsed().as_millis() as u64;
    match output {
        Ok(ver) => {
            let line = ver.lines().next().unwrap_or("可执行").trim();
            let short = if line.chars().count() > 48 {
                format!("{}…", line.chars().take(48).collect::<String>())
            } else if line.is_empty() {
                "已就绪".to_string()
            } else {
                line.to_string()
            };
            ConnectivityResult {
                ok: true,
                latency_ms: ms,
                summary: format!("可用 ({ms}ms) · {short}"),
            }
        }
        Err(err) => ConnectivityResult {
            ok: false,
            latency_ms: ms,
            summary: format!("执行失败：{err}"),
        },
    }
}

fn run_hidden_version(bin: &str) -> Result<String, String> {
    let mut cmd = build_platform_command(bin, &["--version"]);
    let out = cmd.output().map_err(|e| e.to_string())?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    if out.status.success() {
        Ok(if stdout.is_empty() { stderr } else { stdout })
    } else if !stdout.is_empty() || !stderr.is_empty() {
        // 部分 CLI 不支持 --version 但进程本身能启动，返回温和可读信息
        Ok(if !stdout.is_empty() { stdout } else { stderr })
    } else {
        Err(format!("退出码 {:?}", out.status.code()))
    }
}

pub(crate) fn build_platform_command(bin: &str, args: &[&str]) -> Command {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let low = bin.to_ascii_lowercase();
        let mut cmd = if low.ends_with(".cmd") || low.ends_with(".bat") {
            let mut c = Command::new("cmd.exe");
            c.arg("/C").arg(bin);
            c
        } else {
            Command::new(bin)
        };
        cmd.args(args);
        cmd.creation_flags(0x0800_0000);
        cmd
    }
    #[cfg(not(target_os = "windows"))]
    {
        let mut cmd = Command::new(bin);
        cmd.args(args);
        cmd
    }
}

fn probe_http_openai(
    profile: &AiProfile,
    api_key: Option<&str>,
    start: Instant,
) -> ConnectivityResult {
    let base = profile.base_url.trim().trim_end_matches('/');
    if base.is_empty() {
        return ConnectivityResult {
            ok: false,
            latency_ms: 0,
            summary: "未填写 Base URL".to_string(),
        };
    }
    let url = format!("{base}/models");
    let agent = build_http_agent(profile, Duration::from_secs(8));
    let mut req = agent.get(&url);
    if let Some(key) = api_key.map(str::trim).filter(|k| !k.is_empty()) {
        req = req.set("Authorization", &format!("Bearer {key}"));
    }
    evaluate_probe_response(req.call(), api_key, start)
}

fn probe_http_anthropic(
    profile: &AiProfile,
    api_key: Option<&str>,
    start: Instant,
) -> ConnectivityResult {
    let base = profile.base_url.trim().trim_end_matches('/');
    if base.is_empty() {
        return ConnectivityResult {
            ok: false,
            latency_ms: 0,
            summary: "未填写 Base URL".to_string(),
        };
    }
    let url = if base.ends_with("/v1") {
        format!("{base}/models")
    } else {
        format!("{base}/v1/models")
    };
    let agent = build_http_agent(profile, Duration::from_secs(8));
    let mut req = agent.get(&url).set("anthropic-version", "2023-06-01");
    if let Some(key) = api_key.map(str::trim).filter(|k| !k.is_empty()) {
        req = req.set("x-api-key", key);
    }
    evaluate_probe_response(req.call(), api_key, start)
}

pub(crate) fn build_http_agent(profile: &AiProfile, timeout: Duration) -> ureq::Agent {
    let mut builder = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(timeout)
        .timeout_write(Duration::from_secs(15));
    if let Some(proxy_str) = profile
        .http_proxy
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        && let Ok(proxy) = ureq::Proxy::new(proxy_str)
    {
        builder = builder.proxy(proxy);
    }
    builder.build()
}

fn evaluate_probe_response(
    resp: Result<ureq::Response, ureq::Error>,
    api_key: Option<&str>,
    start: Instant,
) -> ConnectivityResult {
    let ms = start.elapsed().as_millis() as u64;
    match resp {
        Ok(r) => ConnectivityResult {
            ok: true,
            latency_ms: ms,
            summary: format!("连通成功 HTTP {} ({ms}ms)", r.status()),
        },
        Err(ureq::Error::Status(code, _)) => {
            let reason = match code {
                401 => "401 鉴权失败（请检查 API Key）",
                403 => "403 权限拒绝",
                404 => "404 接口路径不存在（请检查 Base URL）",
                429 => "429 触发限流",
                _ => "远端返回错误状态",
            };
            ConnectivityResult {
                ok: false,
                latency_ms: ms,
                summary: format!("HTTP {code}：{reason} ({ms}ms)"),
            }
        }
        Err(ureq::Error::Transport(t)) => ConnectivityResult {
            ok: false,
            latency_ms: ms,
            summary: scrub_secret_from_text(&format!("网络不可达：{t}"), api_key),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::config::SecretRef;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;

    fn spawn_mock_http_once(status_line: &'static str, body: &'static str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 1024];
                let _ = stream.read(&mut buf);
                let resp = format!(
                    "HTTP/1.1 {status_line}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes());
            }
        });
        format!("http://{addr}")
    }

    #[test]
    fn probes_mock_http_200_and_401_cleanly() {
        let ok_url = spawn_mock_http_once("200 OK", r#"{"data":[]}"#);
        let prof_ok = AiProfile::new_openai_compat(
            "m-ok",
            "Mock OK",
            ok_url,
            "gpt-4o-mini",
            SecretRef::None,
        );
        let res_ok = test_profile_connectivity(&prof_ok, Some("sk-test-ok"));
        assert!(res_ok.ok, "200 应判定连通成功: {}", res_ok.summary);

        let unauth_url = spawn_mock_http_once("401 Unauthorized", r#"{"error":"bad key"}"#);
        let prof_401 = AiProfile::new_openai_compat(
            "m-401",
            "Mock 401",
            unauth_url,
            "gpt-4o-mini",
            SecretRef::None,
        );
        let res_401 = test_profile_connectivity(&prof_401, Some("sk-bad-key-999"));
        assert!(!res_401.ok);
        assert!(res_401.summary.contains("401"));
        assert!(!res_401.summary.contains("sk-bad-key-999"));
    }
}
