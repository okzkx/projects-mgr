//! 原子文件读写与损坏备份回退工具：确保写盘中途崩溃也不会破坏原有清册或界面状态文件。

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::Duration;

use anyhow::{Context, Result};
use chrono::Utc;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::logging;

static TMP_SEQ: AtomicU64 = AtomicU64::new(1);

/// 原子写入任意字节：先写同目录临时文件并 `sync_all`，保存一份 `.bak` 备份后再原子替换目标文件
pub fn atomic_write_bytes(target: &Path, bytes: &[u8]) -> Result<()> {
    atomic_write_bytes_inner(target, bytes, true)
}

/// 免 `.bak` 的轻量原子写盘：适用于可随时重算的共享缓存分片，避免写倍增与垃圾 `.bak` 文件
pub fn atomic_write_bytes_no_backup(target: &Path, bytes: &[u8]) -> Result<()> {
    atomic_write_bytes_inner(target, bytes, false)
}

/// 原子写入紧凑 UTF-8 JSON（免 `.bak` 备份，适用于共享磁盘缓存）
pub fn atomic_write_json_no_backup<T: Serialize>(target: &Path, value: &T) -> Result<()> {
    let content = serde_json::to_vec(value).context("序列化缓存 JSON 失败")?;
    atomic_write_bytes_no_backup(target, &content)
}

fn atomic_write_bytes_inner(target: &Path, bytes: &[u8], keep_backup: bool) -> Result<()> {
    let parent = target
        .parent()
        .context("原子写入目标路径缺少父目录")?;
    fs::create_dir_all(parent)
        .with_context(|| format!("创建父目录失败: {}", parent.display()))?;

    let file_name = target
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("data.json");
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_name = format!(
        "{file_name}.tmp.{}.{}.{}",
        std::process::id(),
        seq,
        Utc::now().timestamp_nanos_opt().unwrap_or_default()
    );
    let tmp_path = parent.join(tmp_name);

    {
        let mut file = File::create(&tmp_path)
            .with_context(|| format!("创建临时写入文件失败: {}", tmp_path.display()))?;
        file.write_all(bytes)
            .with_context(|| format!("写入临时文件失败: {}", tmp_path.display()))?;
        if keep_backup {
            file.sync_all()
                .with_context(|| format!("同步临时文件落盘失败: {}", tmp_path.display()))?;
        }
    }

    // 重要清册保留上一版健康文件为 `.bak`，即使极端掉电也能回退恢复
    if keep_backup && target.exists() {
        let bak_path = backup_path_for(target);
        let _ = fs::copy(target, &bak_path);
    }

    // Windows 跨进程并发读/写同一分片时，短暂重试以避让瞬时文件句柄占用
    let mut last_err = None;
    for attempt in 0..5 {
        match replace_file_atomically(&tmp_path, target) {
            Ok(()) => {
                last_err = None;
                break;
            }
            Err(err) => {
                last_err = Some(err);
                if attempt < 4 {
                    thread::sleep(Duration::from_millis(6 * (attempt as u64 + 1)));
                }
            }
        }
    }
    if let Some(err) = last_err {
        let _ = fs::remove_file(&tmp_path);
        return Err(err).with_context(|| format!("原子替换目标文件失败: {}", target.display()));
    }

    Ok(())
}

/// 原子写入格式化的 UTF-8 JSON
pub fn atomic_write_json<T: Serialize>(target: &Path, value: &T) -> Result<()> {
    let content = serde_json::to_string_pretty(value).context("序列化 JSON 失败")?;
    atomic_write_bytes(target, content.as_bytes())
}

/// 容错读取 JSON：若主文件损坏，自动隔离备份为 `.corrupt.<ts>` 并尝试从 `.bak` 恢复，均失败则回退默认值
pub fn read_json_with_recovery<T: DeserializeOwned + Default>(target: &Path) -> T {
    if !target.exists() {
        return T::default();
    }

    match fs::read_to_string(target)
        .ok()
        .and_then(|raw| serde_json::from_str::<T>(&raw).ok())
    {
        Some(parsed) => parsed,
        None => {
            quarantine_corrupt_file(target);
            let bak = backup_path_for(target);
            if let Ok(raw) = fs::read_to_string(&bak)
                && let Ok(recovered) = serde_json::from_str::<T>(&raw)
            {
                logging::warn(
                    "storage",
                    format!(
                        "主状态文件 {} 已损坏，已自动从备份 {} 恢复",
                        target.display(),
                        bak.display()
                    ),
                );
                let _ = fs::copy(&bak, target);
                return recovered;
            }
            logging::warn(
                "storage",
                format!("主状态文件 {} 损坏且无可用备份，回退默认空状态", target.display()),
            );
            T::default()
        }
    }
}

pub fn backup_path_for(target: &Path) -> PathBuf {
    let mut os = target.as_os_str().to_os_string();
    os.push(".bak");
    PathBuf::from(os)
}

fn quarantine_corrupt_file(target: &Path) {
    let mut os = target.as_os_str().to_os_string();
    os.push(format!(".corrupt.{}", Utc::now().timestamp()));
    let corrupt_path = PathBuf::from(os);
    let _ = fs::rename(target, corrupt_path);
}

#[cfg(target_os = "windows")]
fn replace_file_atomically(from: &Path, to: &Path) -> Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Storage::FileSystem::{
        MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
    };
    use windows::core::PCWSTR;

    let from_wide: Vec<u16> = from
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let to_wide: Vec<u16> = to
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    // SAFETY: 两个指针均指向有效以 NUL 结尾的 UTF-16 缓冲区，且仅在本次调用期间借用
    unsafe {
        MoveFileExW(
            PCWSTR(from_wide.as_ptr()),
            PCWSTR(to_wide.as_ptr()),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    }
    .map_err(|err| anyhow::anyhow!("MoveFileExW 替换失败: {err}"))?;
    Ok(())
}

#[cfg(not(target_os = "windows"))]
fn replace_file_atomically(from: &Path, to: &Path) -> Result<()> {
    fs::rename(from, to)?;
    Ok(())
}
