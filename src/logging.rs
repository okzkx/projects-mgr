//! 轻量结构化日志模块：支持输出到标准错误流与独立应用数据目录日志文件，自动控制单文件大小。

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use chrono::Local;

/// 单个日志文件上限（4 MiB），超过后自动轮转一份 `.prev` 备份并重新写入
const MAX_LOG_FILE_BYTES: u64 = 4 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LogLevel {
    Debug,
    Info,
    Warn,
    Error,
}

impl LogLevel {
    fn as_str(self) -> &'static str {
        match self {
            Self::Debug => "DEBUG",
            Self::Info => "INFO",
            Self::Warn => "WARN",
            Self::Error => "ERROR",
        }
    }
}

struct LoggerState {
    min_level: LogLevel,
    log_file: Option<PathBuf>,
    also_stderr: bool,
}

static LOGGER: OnceLock<Mutex<LoggerState>> = OnceLock::new();

fn logger_state() -> &'static Mutex<LoggerState> {
    LOGGER.get_or_init(|| {
        Mutex::new(LoggerState {
            min_level: LogLevel::Info,
            log_file: None,
            also_stderr: true,
        })
    })
}

/// 初始化全局日志输出目录（落在应用独立数据目录下的 `logs/app.log`）
pub fn init_logging(data_dir: Option<&Path>, min_level: LogLevel, also_stderr: bool) {
    let log_file = data_dir.and_then(|dir| {
        let logs_dir = dir.join("logs");
        fs::create_dir_all(&logs_dir).ok()?;
        Some(logs_dir.join("app.log"))
    });
    if let Ok(mut guard) = logger_state().lock() {
        guard.min_level = min_level;
        guard.log_file = log_file;
        guard.also_stderr = also_stderr;
    }
}

/// 写入一条带本地时间戳与模块名的结构化日志
pub fn log_message(level: LogLevel, target: &str, message: &str) {
    let Ok(guard) = logger_state().lock() else {
        return;
    };
    if level < guard.min_level {
        return;
    }

    let timestamp = Local::now().format("%Y-%m-%d %H:%M:%S%.3f");
    let line = format!("[{timestamp}] [{}] [{target}] {message}\n", level.as_str());

    if guard.also_stderr {
        let _ = std::io::stderr().write_all(line.as_bytes());
    }

    if let Some(path) = guard.log_file.as_ref() {
        rotate_if_oversized(path);
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
            let _ = file.write_all(line.as_bytes());
        }
    }
}

fn rotate_if_oversized(path: &Path) {
    if let Ok(meta) = fs::metadata(path)
        && meta.len() >= MAX_LOG_FILE_BYTES
    {
        let backup = path.with_extension("log.prev");
        let _ = fs::remove_file(&backup);
        let _ = fs::rename(path, &backup);
    }
}

pub fn debug(target: &str, message: impl AsRef<str>) {
    log_message(LogLevel::Debug, target, message.as_ref());
}

pub fn info(target: &str, message: impl AsRef<str>) {
    log_message(LogLevel::Info, target, message.as_ref());
}

pub fn warn(target: &str, message: impl AsRef<str>) {
    log_message(LogLevel::Warn, target, message.as_ref());
}

pub fn error(target: &str, message: impl AsRef<str>) {
    log_message(LogLevel::Error, target, message.as_ref());
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn writes_structured_log_line_to_file() {
        let tmp = TempDir::new().expect("创建临时目录失败");
        init_logging(Some(tmp.path()), LogLevel::Debug, false);
        info("test_target", "日志系统启动自检通过");
        let log_path = tmp.path().join("logs").join("app.log");
        let content = fs::read_to_string(&log_path).expect("读取日志文件失败");
        assert!(content.contains("[INFO] [test_target] 日志系统启动自检通过"));
    }
}
