//! 本机大模型 CLI 自动探测：无黑框检查 `agy`、`claude`、`codex`、`gemini` 在 PATH 与常见目录中的可用性与绝对路径。

use std::process::Command;

/// 本机探测到的单个大模型 CLI 状态
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectedCli {
    pub binary_name: String,
    pub display_name: String,
    pub available: bool,
    pub resolved_path: Option<String>,
}

const KNOWN_CLIS: [(&str, &str); 4] = [
    ("agy", "Antigravity (agy)"),
    ("claude", "Claude Code"),
    ("codex", "OpenAI Codex"),
    ("gemini", "Gemini CLI"),
];

/// 探测本机已知大模型 CLI（使用隐藏窗口 `where.exe` / `which`，零阻塞无黑框）
pub fn detect_local_clis() -> Vec<DetectedCli> {
    KNOWN_CLIS
        .iter()
        .map(|(bin, label)| {
            let resolved = locate_binary_on_path(bin);
            DetectedCli {
                binary_name: (*bin).to_string(),
                display_name: (*label).to_string(),
                available: resolved.is_some(),
                resolved_path: resolved,
            }
        })
        .collect()
}

/// 在 PATH 中查找可执行文件首条匹配路径（Windows 下使用 `where.exe` 且严格设置 `CREATE_NO_WINDOW`）
pub fn locate_binary_on_path(binary_name: &str) -> Option<String> {
    let clean = binary_name.trim();
    if clean.is_empty() {
        return None;
    }

    // 若用户直接填了绝对路径，直接判断文件存在
    let direct = std::path::Path::new(clean);
    if direct.is_absolute() && direct.is_file() {
        return Some(clean.to_string());
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let out = Command::new("where.exe")
            .arg(clean)
            .creation_flags(0x0800_0000)
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let stdout = String::from_utf8_lossy(&out.stdout);
        // 优先 `.exe` / `.cmd` / `.bat`，否则取第一行
        let lines: Vec<String> = stdout
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(str::to_string)
            .collect();
        if lines.is_empty() {
            return None;
        }
        lines
            .iter()
            .find(|l| {
                let low = l.to_ascii_lowercase();
                low.ends_with(".exe") || low.ends_with(".cmd") || low.ends_with(".bat")
            })
            .cloned()
            .or_else(|| lines.into_iter().next())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let out = Command::new("which").arg(clean).output().ok()?;
        if !out.status.success() {
            return None;
        }
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty())
            .map(str::to_string)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_known_clis_without_panicking() {
        let list = detect_local_clis();
        assert_eq!(list.len(), 4);
        assert!(locate_binary_on_path("nonexistent_binary_xyz_9999").is_none());
    }
}
