//! 原生 Rust Git 仓库克隆引擎：URL 校验防参数注入、文件夹名推导、凭据脱敏、实时进度解析与安全取消清理。

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};

use crate::ai::kill_process_tree;
use crate::model::normalize_project_path;

/// 仓库克隆最长允许耗时（15 分钟，兼顾大仓库网络拉取）
pub const CLONE_CMD_TIMEOUT: Duration = Duration::from_secs(15 * 60);

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// 克隆参数请求（纯领域结构）
#[derive(Debug, Clone)]
pub struct CloneRepoOptions {
    pub url: String,
    pub parent_dir: String,
    pub folder_name: Option<String>,
    pub branch: Option<String>,
    pub depth: Option<u32>,
    pub recurse_submodules: bool,
}

/// 经完整校验与路径规范化后的克隆执行计划
#[derive(Debug, Clone)]
pub struct ResolvedClonePlan {
    pub raw_url: String,
    pub display_url: String,
    pub parent_dir: PathBuf,
    pub folder_name: String,
    pub target_path: PathBuf,
    pub target_existed_before: bool,
    pub branch: Option<String>,
    pub depth: Option<u32>,
    pub recurse_submodules: bool,
}

/// 克隆过程中解析出的实时进度事件
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloneProgressUpdate {
    pub phase: Option<String>,
    pub progress_pct: Option<u8>,
    pub log_line: Option<String>,
}

/// 脱敏仓库 URL 中的内嵌认证信息（例如 `https://user:token@github.com/a/b.git` -> `https://***@github.com/a/b.git`）
pub fn sanitize_clone_url(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(scheme_pos) = trimmed.find("://") {
        let after_scheme = scheme_pos + 3;
        let rest = &trimmed[after_scheme..];
        let host_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let authority = &rest[..host_end];
        if let Some(at_pos) = authority.rfind('@') {
            let host = &authority[at_pos + 1..];
            let tail = &rest[host_end..];
            return format!("{}***@{host}{tail}", &trimmed[..after_scheme]);
        }
    }
    trimmed.to_string()
}

/// 对任意日志或报错文本执行仓库 URL 凭据脱敏
pub fn sanitize_clone_text(text: &str, raw_url: &str, display_url: &str) -> String {
    if raw_url == display_url || raw_url.is_empty() {
        return text.to_string();
    }
    let mut cleaned = text.replace(raw_url, display_url);
    // 同时遮蔽裸露的 `user:token@` 片段，防止 git 报错截取部分 URL 时泄露凭据
    if let Some(scheme_pos) = raw_url.find("://") {
        let rest = &raw_url[scheme_pos + 3..];
        let host_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let authority = &rest[..host_end];
        if let Some(at_pos) = authority.rfind('@') {
            let secret_part = &authority[..at_pos];
            if !secret_part.is_empty() {
                cleaned = cleaned.replace(secret_part, "***");
            }
        }
    }
    cleaned
}

/// 校验并清理 Git 仓库地址（严禁以 `-` 开头防参数注入，支持 HTTPS/HTTP/SSH/Git/File、SCP 风格与本地路径）
pub fn validate_clone_url(raw: &str) -> Result<String> {
    let cleaned = raw
        .trim()
        .trim_matches(|c| c == '"' || c == '\'')
        .trim()
        .to_string();
    if cleaned.is_empty() {
        bail!("仓库地址不能为空");
    }
    if cleaned.starts_with('-') {
        bail!("仓库地址不能以 '-' 开头，已拦截潜在参数注入");
    }
    if cleaned.chars().any(|c| c.is_control()) {
        bail!("仓库地址包含非法控制字符");
    }

    let lower = cleaned.to_ascii_lowercase();
    let is_scheme_url = lower.starts_with("https://")
        || lower.starts_with("http://")
        || lower.starts_with("ssh://")
        || lower.starts_with("git://")
        || lower.starts_with("file://");
    let is_scp_ssh = !cleaned.contains("://")
        && !cleaned.contains(' ')
        && cleaned.contains('@')
        && cleaned
            .split_once(':')
            .is_some_and(|(left, right)| !left.is_empty() && !right.is_empty() && left.contains('@'));
    let is_local_path = Path::new(&cleaned).exists();

    if !is_scheme_url && !is_scp_ssh && !is_local_path {
        bail!("请填写有效的 Git 仓库地址（支持 HTTPS、SSH、git@host:org/repo.git 或存在的本地仓库路径）");
    }

    Ok(cleaned)
}

/// 校验单个目标文件夹名称（严禁路径穿越、分隔符或 Windows 非法字符）
pub fn validate_folder_name(raw: &str) -> Result<String> {
    let name = raw.trim().trim_end_matches(['.', ' ']).to_string();
    if name.is_empty() {
        bail!("目标文件夹名不能为空");
    }
    if name == "." || name == ".." || name.contains("..") {
        bail!("目标文件夹名不能包含相对路径穿越符");
    }
    if name.contains('/') || name.contains('\\') {
        bail!("目标文件夹名只能是单层目录名，不能包含路径分隔符");
    }
    const ILLEGAL: &[char] = &['<', '>', ':', '"', '|', '?', '*'];
    if name.chars().any(|c| c.is_control() || ILLEGAL.contains(&c)) {
        bail!("目标文件夹名包含系统不支持的字符");
    }
    Ok(name)
}

/// 从仓库 URL 或本地路径自动推导默认文件夹名（去掉尾部 `/` 与 `.git`）
pub fn derive_repo_folder_name(raw_url: &str) -> Option<String> {
    let trimmed = raw_url.trim().trim_matches(|c| c == '"' || c == '\'').trim();
    if trimmed.is_empty() {
        return None;
    }
    let without_query = trimmed.split(['?', '#']).next().unwrap_or(trimmed);
    let without_slash = without_query.trim_end_matches(['/', '\\']);
    if without_slash.is_empty() {
        return None;
    }
    // 同时兼容 URL `/`、Windows `\` 与 SCP SSH `git@host:org/repo.git` 的 `:`
    let last_seg = without_slash
        .rsplit(['/', '\\', ':'])
        .find(|seg| !seg.trim().is_empty())?;
    let stripped = if last_seg.len() > 4 && last_seg[last_seg.len() - 4..].eq_ignore_ascii_case(".git")
    {
        &last_seg[..last_seg.len() - 4]
    } else {
        last_seg
    };
    validate_folder_name(stripped).ok()
}

/// 校验并构造完整克隆执行计划
pub fn resolve_clone_plan(opts: &CloneRepoOptions) -> Result<ResolvedClonePlan> {
    let raw_url = validate_clone_url(&opts.url)?;
    let display_url = sanitize_clone_url(&raw_url);

    let parent_norm = normalize_project_path(&opts.parent_dir);
    if parent_norm.is_empty() {
        bail!("请选择或输入存放仓库的父目录路径");
    }
    let parent_path = PathBuf::from(&parent_norm);
    if !parent_path.is_dir() {
        bail!("父目录不存在或不是文件夹：{}", parent_path.display());
    }

    let folder_name = match opts
        .folder_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(custom) => validate_folder_name(custom)?,
        None => derive_repo_folder_name(&raw_url)
            .ok_or_else(|| anyhow::anyhow!("无法从仓库地址自动推导文件夹名，请手动填写目录名"))?,
    };

    let target_path = parent_path.join(&folder_name);
    let target_existed_before = target_path.exists();
    if target_existed_before {
        if !target_path.is_dir() {
            bail!("目标路径已存在同名文件：{}", target_path.display());
        }
        let mut entries = fs::read_dir(&target_path)
            .with_context(|| format!("无法检查目标目录：{}", target_path.display()))?;
        if entries.next().is_some() {
            bail!("目标文件夹已存在且不为空：{}", target_path.display());
        }
    }

    let branch = match opts
        .branch
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(b) => {
            if b.starts_with('-') || b.chars().any(|c| c.is_whitespace() || c.is_control()) {
                bail!("指定的分支或标签名称格式不合法：{b}");
            }
            Some(b.to_string())
        }
        None => None,
    };

    let depth = opts.depth.filter(|&d| d > 0);

    Ok(ResolvedClonePlan {
        raw_url,
        display_url,
        parent_dir: parent_path,
        folder_name,
        target_path,
        target_existed_before,
        branch,
        depth,
        recurse_submodules: opts.recurse_submodules,
    })
}

/// 从单行 `git clone --progress` 输出中提取百分比（如 `Receiving objects:  45%`）
fn extract_percent(line: &str) -> Option<u8> {
    let pct_pos = line.find('%')?;
    let prefix = &line[..pct_pos];
    let digits: String = prefix
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit())
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    if digits.is_empty() {
        return None;
    }
    digits.parse::<u8>().ok().map(|v| v.min(100))
}

/// 将 `git clone --progress` 输出行翻译为可读中文阶段与综合进度百分比
pub fn parse_git_clone_progress_line(line: &str) -> Option<(String, Option<u8>)> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    let raw_pct = extract_percent(trimmed);

    if lower.starts_with("cloning into") || trimmed.starts_with("正克隆到") {
        return Some(("正在连接远端仓库...".to_string(), Some(5)));
    }
    if lower.contains("enumerating objects") || trimmed.contains("枚举对象") {
        return Some(("远端正在统计对象...".to_string(), Some(10)));
    }
    if lower.contains("counting objects") || trimmed.contains("对象计数") {
        let mapped = raw_pct.map(|p| 10 + (u16::from(p) * 8 / 100) as u8);
        let label = match raw_pct {
            Some(p) => format!("远端正在计数对象 ({p}%)"),
            None => "远端正在计数对象...".to_string(),
        };
        return Some((label, mapped));
    }
    if lower.contains("compressing objects") || trimmed.contains("压缩对象") {
        let mapped = raw_pct.map(|p| 18 + (u16::from(p) * 12 / 100) as u8);
        let label = match raw_pct {
            Some(p) => format!("远端正在压缩对象 ({p}%)"),
            None => "远端正在压缩对象...".to_string(),
        };
        return Some((label, mapped));
    }
    if lower.contains("receiving objects") || trimmed.contains("接收对象") {
        let mapped = raw_pct.map(|p| 30 + (u16::from(p) * 50 / 100) as u8);
        let label = match raw_pct {
            Some(p) => format!("正在下载仓库对象 ({p}%)"),
            None => "正在下载仓库对象...".to_string(),
        };
        return Some((label, mapped));
    }
    if lower.contains("resolving deltas") || trimmed.contains("处理 delta") {
        let mapped = raw_pct.map(|p| 80 + (u16::from(p) * 12 / 100) as u8);
        let label = match raw_pct {
            Some(p) => format!("正在解析增量数据 ({p}%)"),
            None => "正在解析增量数据...".to_string(),
        };
        return Some((label, mapped));
    }
    if lower.contains("updating files")
        || lower.contains("checking out files")
        || trimmed.contains("正在更新文件")
        || trimmed.contains("正在检出文件")
    {
        let mapped = raw_pct.map(|p| 92 + (u16::from(p) * 7 / 100) as u8);
        let label = match raw_pct {
            Some(p) => format!("正在检出工作区文件 ({p}%)"),
            None => "正在检出工作区文件...".to_string(),
        };
        return Some((label, mapped));
    }
    if lower.contains("submodule") || trimmed.contains("子模组") || trimmed.contains("子模块") {
        return Some(("正在拉取子模块...".to_string(), Some(95)));
    }
    None
}

/// 按 `\r` 与 `\n` 实时切分字节流，保证 `git clone --progress` 的同行刷新进度能即时推送
fn pump_progress_stream<R: Read, F: FnMut(&str)>(mut reader: R, mut on_line: F) {
    let mut chunk = [0u8; 1024];
    let mut buf: Vec<u8> = Vec::with_capacity(512);
    loop {
        match reader.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                for &b in &chunk[..n] {
                    if b == b'\r' || b == b'\n' {
                        if !buf.is_empty() {
                            let text = String::from_utf8_lossy(&buf).to_string();
                            buf.clear();
                            on_line(&text);
                        }
                    } else if buf.len() < 4096 {
                        buf.push(b);
                    }
                }
            }
            Err(_) => break,
        }
    }
    if !buf.is_empty() {
        let text = String::from_utf8_lossy(&buf).to_string();
        on_line(&text);
    }
}

/// 安全清理克隆失败/取消后残留的半成品目录（仅当克隆前不存在时才删除，绝不误删已有目录）
fn cleanup_partial_target_if_created(plan: &ResolvedClonePlan) {
    if plan.target_existed_before {
        return;
    }
    if plan.target_path.exists() {
        let _ = fs::remove_dir_all(&plan.target_path);
    }
}

/// 执行阻塞式 `git clone --progress`（供后台任务线程与 CLI 复用）
pub fn run_git_clone_blocking<F>(
    plan: &ResolvedClonePlan,
    cancel_flag: &Arc<AtomicBool>,
    on_progress: F,
) -> Result<()>
where
    F: FnMut(CloneProgressUpdate) + Send + 'static,
{
    let mut cmd = Command::new("git");
    cmd.args([
        "-c",
        "core.quotePath=false",
        "-c",
        "i18n.logOutputEncoding=utf-8",
        "clone",
        "--progress",
    ]);
    if let Some(ref branch) = plan.branch {
        cmd.args(["--branch", branch.as_str()]);
    }
    if let Some(depth) = plan.depth {
        cmd.args(["--depth", &depth.to_string()]);
    }
    if plan.recurse_submodules {
        cmd.arg("--recurse-submodules");
    }
    // 严格通过 `--` 分隔参数与用户输入，彻底杜绝参数注入
    cmd.arg("--")
        .arg(&plan.raw_url)
        .arg(&plan.target_path)
        .current_dir(&plan.parent_dir)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_MESSAGES", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = cmd.spawn().context("启动 git clone 进程失败，请确认本机已安装 Git")?;
    let pid = child.id();

    let raw_url_for_err = plan.raw_url.clone();
    let display_url_for_err = plan.display_url.clone();
    let cb = Arc::new(std::sync::Mutex::new(on_progress));
    let last_err_line = Arc::new(std::sync::Mutex::new(String::new()));

    let cb_err = Arc::clone(&cb);
    let err_tail = Arc::clone(&last_err_line);
    let stderr_handle = child.stderr.take().map(|pipe| {
        thread::spawn(move || {
            pump_progress_stream(pipe, |raw_line| {
                let safe = sanitize_clone_text(raw_line, &raw_url_for_err, &display_url_for_err);
                let trimmed = safe.trim();
                if trimmed.is_empty() {
                    return;
                }
                if let Ok(mut tail) = err_tail.lock() {
                    *tail = trimmed.to_string();
                }
                let parsed = parse_git_clone_progress_line(trimmed);
                if let Ok(mut f) = cb_err.lock() {
                    f(CloneProgressUpdate {
                        phase: parsed.as_ref().map(|(p, _)| p.clone()),
                        progress_pct: parsed.and_then(|(_, pct)| pct),
                        log_line: Some(trimmed.to_string()),
                    });
                }
            });
        })
    });

    let raw_url_for_out = plan.raw_url.clone();
    let display_url_for_out = plan.display_url.clone();
    let cb_out = Arc::clone(&cb);
    let stdout_handle = child.stdout.take().map(|pipe| {
        thread::spawn(move || {
            pump_progress_stream(pipe, |raw_line| {
                let safe = sanitize_clone_text(raw_line, &raw_url_for_out, &display_url_for_out);
                let trimmed = safe.trim();
                if trimmed.is_empty() {
                    return;
                }
                if let Ok(mut f) = cb_out.lock() {
                    f(CloneProgressUpdate {
                        phase: None,
                        progress_pct: None,
                        log_line: Some(trimmed.to_string()),
                    });
                }
            });
        })
    });

    let start = Instant::now();
    let mut cancelled = false;
    let mut timed_out = false;
    let status = loop {
        if cancel_flag.load(Ordering::Relaxed) {
            cancelled = true;
            kill_process_tree(pid);
            let _ = child.kill();
            break child.wait().ok();
        }
        match child.try_wait() {
            Ok(Some(st)) => break Some(st),
            Ok(None) => {
                if start.elapsed() >= CLONE_CMD_TIMEOUT {
                    timed_out = true;
                    kill_process_tree(pid);
                    let _ = child.kill();
                    break child.wait().ok();
                }
                thread::sleep(Duration::from_millis(40));
            }
            Err(err) => {
                kill_process_tree(pid);
                let _ = child.kill();
                let _ = child.wait();
                if let Some(h) = stdout_handle {
                    let _ = h.join();
                }
                if let Some(h) = stderr_handle {
                    let _ = h.join();
                }
                cleanup_partial_target_if_created(plan);
                bail!("等待 git clone 进程失败：{err}");
            }
        }
    };

    if let Some(h) = stdout_handle {
        let _ = h.join();
    }
    if let Some(h) = stderr_handle {
        let _ = h.join();
    }

    if cancelled {
        cleanup_partial_target_if_created(plan);
        bail!("已取消仓库克隆");
    }
    if timed_out {
        cleanup_partial_target_if_created(plan);
        bail!("仓库克隆超时（超过 {} 分钟）", CLONE_CMD_TIMEOUT.as_secs() / 60);
    }

    if !status.is_some_and(|s| s.success()) {
        cleanup_partial_target_if_created(plan);
        let detail = last_err_line
            .lock()
            .ok()
            .map(|g| g.clone())
            .filter(|s| !s.is_empty());
        match detail {
            Some(msg) => bail!("克隆仓库失败：{msg}"),
            None => bail!("克隆仓库失败（git 退出码非 0）"),
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::run_git_text;
    use tempfile::tempdir;

    #[test]
    fn derives_folder_names_sanitizes_credentials_and_blocks_injection() {
        assert_eq!(
            derive_repo_folder_name("https://github.com/okzkx/projects-mgr.git"),
            Some("projects-mgr".to_string())
        );
        assert_eq!(
            derive_repo_folder_name("https://github.com/okzkx/projects-mgr/"),
            Some("projects-mgr".to_string())
        );
        assert_eq!(
            derive_repo_folder_name("git@github.com:okzkx/agent-mgr.git"),
            Some("agent-mgr".to_string())
        );
        assert_eq!(
            derive_repo_folder_name("ssh://git@example.com:2222/team/demo-app.git?ref=main"),
            Some("demo-app".to_string())
        );

        assert_eq!(
            sanitize_clone_url("https://alice:ghp_secret123@github.com/okzkx/demo.git"),
            "https://***@github.com/okzkx/demo.git"
        );
        assert_eq!(
            sanitize_clone_url("https://ghp_onlytoken@github.com/okzkx/demo.git"),
            "https://***@github.com/okzkx/demo.git"
        );
        let sanitized_log = sanitize_clone_text(
            "fatal: Authentication failed for 'https://alice:ghp_secret123@github.com/okzkx/demo.git/'",
            "https://alice:ghp_secret123@github.com/okzkx/demo.git",
            "https://***@github.com/okzkx/demo.git",
        );
        assert!(!sanitized_log.contains("ghp_secret123"));
        assert!(sanitized_log.contains("***@github.com"));

        assert!(validate_clone_url("--upload-pack=calc.exe").is_err());
        assert!(validate_clone_url("").is_err());
        assert!(validate_folder_name("../escape").is_err());
        assert!(validate_folder_name("a/b").is_err());
        assert!(validate_folder_name("bad:name").is_err());
    }

    #[test]
    fn parses_git_clone_progress_lines_into_phases_and_percentages() {
        let (phase1, pct1) =
            parse_git_clone_progress_line("Receiving objects:  50% (10/20), 1.2 MiB | 2.0 MiB/s")
                .unwrap();
        assert!(phase1.contains("50%"));
        assert_eq!(pct1, Some(55));

        let (phase2, pct2) =
            parse_git_clone_progress_line("Resolving deltas: 100% (8/8), done.").unwrap();
        assert!(phase2.contains("100%"));
        assert_eq!(pct2, Some(92));
    }

    #[test]
    fn clones_local_bare_repo_and_rejects_existing_non_empty_target() {
        let tmp = tempdir().unwrap();
        let src_dir = tmp.path().join("src-repo");
        let bare_dir = tmp.path().join("origin-demo.git");
        let workspace_parent = tmp.path().join("workspace");
        fs::create_dir_all(&src_dir).unwrap();
        fs::create_dir_all(&workspace_parent).unwrap();

        run_git_text(&src_dir, &["init", "-b", "main"], false).unwrap();
        run_git_text(&src_dir, &["config", "user.email", "dev@example.com"], false).unwrap();
        run_git_text(&src_dir, &["config", "user.name", "Dev"], false).unwrap();
        fs::write(src_dir.join("README.md"), "# Clone Demo\n").unwrap();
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

        let opts = CloneRepoOptions {
            url: bare_dir.to_string_lossy().to_string(),
            parent_dir: workspace_parent.to_string_lossy().to_string(),
            folder_name: None,
            branch: Some("main".to_string()),
            depth: Some(1),
            recurse_submodules: false,
        };
        let plan = resolve_clone_plan(&opts).unwrap();
        assert_eq!(plan.folder_name, "origin-demo");
        assert!(!plan.target_existed_before);

        let cancel = Arc::new(AtomicBool::new(false));
        let updates = Arc::new(std::sync::Mutex::new(Vec::new()));
        let updates_cb = Arc::clone(&updates);
        run_git_clone_blocking(&plan, &cancel, move |u| {
            updates_cb.lock().unwrap().push(u);
        })
        .unwrap();

        assert!(plan.target_path.join(".git").exists());
        assert_eq!(
            fs::read_to_string(plan.target_path.join("README.md"))
                .unwrap()
                .trim(),
            "# Clone Demo"
        );

        // 再次克隆到同一非空目录必须被前置拦截，不覆盖已有代码
        assert!(resolve_clone_plan(&opts).is_err());
    }
}
