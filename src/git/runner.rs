//! 原生 Rust Git 子进程执行层：隐藏 Windows 控制台黑框、强制 UTF-8 输出、只读防锁与超时保护。

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};

/// 默认本地 Git 命令超时时间。
pub const DEFAULT_GIT_CMD_TIMEOUT: Duration = Duration::from_secs(10);

/// 远端网络操作（Fetch / Push）超时时间。
pub const NETWORK_GIT_CMD_TIMEOUT: Duration = Duration::from_secs(45);

/// Git 子进程执行配置。
#[derive(Debug, Clone)]
pub struct GitRunOptions {
    /// 只读查询时自动注入 `--no-optional-locks`，避免与外部 Git 操作抢占 `index.lock`。
    pub read_only: bool,
    /// 命令最大执行时长，超时后主动终止子进程防止界面挂死。
    pub timeout: Duration,
}

impl Default for GitRunOptions {
    fn default() -> Self {
        Self {
            read_only: true,
            timeout: DEFAULT_GIT_CMD_TIMEOUT,
        }
    }
}

impl GitRunOptions {
    pub fn read_only() -> Self {
        Self {
            read_only: true,
            timeout: DEFAULT_GIT_CMD_TIMEOUT,
        }
    }

    pub fn write() -> Self {
        Self {
            read_only: false,
            timeout: DEFAULT_GIT_CMD_TIMEOUT,
        }
    }

    pub fn network() -> Self {
        Self {
            read_only: false,
            timeout: NETWORK_GIT_CMD_TIMEOUT,
        }
    }
}

/// 原始子进程输出（保留字节流以支持 `-z` NUL 分隔与二进制安全解析）。
#[derive(Debug, Clone)]
pub struct GitOutput {
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub exit_code: i32,
}

impl GitOutput {
    pub fn success(&self) -> bool {
        self.exit_code == 0
    }

    pub fn stdout_string(&self) -> String {
        String::from_utf8_lossy(&self.stdout).to_string()
    }

    pub fn stderr_string(&self) -> String {
        String::from_utf8_lossy(&self.stderr).trim().to_string()
    }
}

/// 快速判断目录是否为 Git 仓库（兼容标准 `.git` 目录与 worktree `.git` 指针文件）。
pub fn is_git_repo(dir: &Path) -> bool {
    if !dir.is_dir() {
        return false;
    }
    dir.join(".git").exists()
}

/// 执行原始 Git 子进程，返回 stdout/stderr 字节与退出码。
pub fn run_git_raw(repo_dir: &Path, args: &[&str], opts: GitRunOptions) -> Result<GitOutput> {
    if !repo_dir.is_dir() {
        bail!("目录不存在或不可访问：{}", repo_dir.display());
    }

    let mut cmd = Command::new("git");
    if opts.read_only {
        cmd.arg("--no-optional-locks");
    }
    cmd.args([
        "-c",
        "core.quotePath=false",
        "-c",
        "i18n.logOutputEncoding=utf-8",
        "-c",
        "i18n.commitEncoding=utf-8",
    ])
    .args(args)
    .current_dir(repo_dir)
    .env("GIT_TERMINAL_PROMPT", "0")
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW：彻底禁止在 Windows 桌面端闪现黑色控制台窗口
        cmd.creation_flags(0x0800_0000);
    }

    let mut child = cmd
        .spawn()
        .with_context(|| format!("启动 git {:?} 失败", args.first().copied().unwrap_or("")))?;

    // 独立线程并行排空管道，避免大数据量 Diff 或历史输出塞满 OS 缓冲区导致死锁
    let stdout_handle = child.stdout.take().map(|mut pipe| {
        thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = pipe.read_to_end(&mut buf);
            buf
        })
    });
    let stderr_handle = child.stderr.take().map(|mut pipe| {
        thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = pipe.read_to_end(&mut buf);
            buf
        })
    });

    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => {
                if start.elapsed() >= opts.timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    bail!(
                        "git {} 执行超时（>{} 秒）",
                        args.first().copied().unwrap_or(""),
                        opts.timeout.as_secs()
                    );
                }
                thread::sleep(Duration::from_millis(12));
            }
            Err(err) => bail!("等待 git 进程结束失败：{err}"),
        }
    };

    let stdout = stdout_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();
    let stderr = stderr_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();

    Ok(GitOutput {
        stdout,
        stderr,
        exit_code: status.code().unwrap_or(-1),
    })
}

/// 执行 Git 命令并在退出码非零时将 stderr 转为可读错误。
pub fn run_git_text(repo_dir: &Path, args: &[&str], read_only: bool) -> Result<String> {
    let opts = if read_only {
        GitRunOptions::read_only()
    } else {
        GitRunOptions::write()
    };
    let out = run_git_raw(repo_dir, args, opts)?;
    if !out.success() {
        let err = out.stderr_string();
        if err.is_empty() {
            bail!(
                "git {} 失败（退出码 {}）",
                args.first().copied().unwrap_or(""),
                out.exit_code
            );
        }
        bail!("{err}");
    }
    Ok(out.stdout_string())
}
