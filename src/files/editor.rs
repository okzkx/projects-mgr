//! 文件内查找与防覆盖（mtime 校验）在线编辑保存模块。

use std::ops::Range;
use std::path::Path;

use anyhow::Result;

use crate::files::{assert_inside_root, file_mtime_ms};
use crate::storage::atomic::atomic_write_bytes;

/// 页内查找的单处命中位置（0-based 行号与 UTF-8 字节列区间）
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InFileMatch {
    pub line_idx: usize,
    pub byte_range: Range<usize>,
}

/// 在已加载文本的所有行中查找中英文关键词（支持大小写不敏感）
pub fn find_all_in_lines(
    lines: &[String],
    query: &str,
    case_sensitive: bool,
) -> Vec<InFileMatch> {
    if query.is_empty() {
        return Vec::new();
    }
    let needle = if case_sensitive {
        query.to_string()
    } else {
        query.to_lowercase()
    };
    let mut hits = Vec::new();

    for (line_idx, line) in lines.iter().enumerate() {
        if case_sensitive {
            let mut offset = 0;
            while let Some(pos) = line[offset..].find(&needle) {
                let start = offset + pos;
                let end = start + needle.len();
                hits.push(InFileMatch {
                    line_idx,
                    byte_range: start..end,
                });
                offset = end.max(start + 1);
            }
        } else {
            // 逐字符映射小写后定位原始字节偏移，确保中文与混合大小写 UTF-8 字节区间 100% 精确
            let lowered = line.to_lowercase();
            let mut search_from = 0;
            while let Some(pos) = lowered[search_from..].find(&needle) {
                let match_start = search_from + pos;
                let match_end = match_start + needle.len();
                if line.is_char_boundary(match_start) && line.is_char_boundary(match_end) {
                    hits.push(InFileMatch {
                        line_idx,
                        byte_range: match_start..match_end,
                    });
                }
                search_from = match_end.max(match_start + 1);
            }
        }
    }

    hits
}

/// 保存结果：正常保存返回新 mtime，若外部改动过则拦截返回磁盘最新 mtime 供用户决定覆盖或重载
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveOutcome {
    Saved { new_mtime_ms: i64 },
    Conflict { disk_mtime_ms: i64 },
}

/// 带 mtime 乐观锁防覆盖校验的安全保存（严格限制在项目根内，使用原子写入防止写坏文件）
pub fn save_file_with_mtime_check(
    root: &Path,
    rel_path: &str,
    content: &str,
    expected_mtime_ms: i64,
    force_overwrite: bool,
) -> Result<SaveOutcome> {
    let abs = assert_inside_root(root, rel_path)?;
    if !force_overwrite && abs.exists() {
        let current_mtime = file_mtime_ms(&abs)?;
        if expected_mtime_ms > 0 && current_mtime != expected_mtime_ms {
            return Ok(SaveOutcome::Conflict {
                disk_mtime_ms: current_mtime,
            });
        }
    }

    atomic_write_bytes(&abs, content.as_bytes())?;
    let new_mtime_ms = file_mtime_ms(&abs)?;
    Ok(SaveOutcome::Saved { new_mtime_ms })
}

/// 轻量文本行编辑缓冲（支持按行编辑、插行、删行、Tab 缩进与撤销栈）
#[derive(Debug, Clone)]
pub struct EditableLinesBuffer {
    pub lines: Vec<String>,
    pub undo_stack: Vec<Vec<String>>,
    pub use_crlf: bool,
}

impl EditableLinesBuffer {
    pub fn from_text(raw: &str) -> Self {
        let use_crlf = raw.contains("\r\n");
        let lines: Vec<String> = if raw.is_empty() {
            vec![String::new()]
        } else {
            raw.split('\n')
                .map(|l| l.trim_end_matches('\r').to_string())
                .collect()
        };
        Self {
            lines,
            undo_stack: Vec::new(),
            use_crlf,
        }
    }

    fn snapshot_undo(&mut self) {
        if self.undo_stack.len() >= 50 {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(self.lines.clone());
    }

    pub fn update_line(&mut self, idx: usize, new_text: String) -> bool {
        let Some(slot) = self.lines.get_mut(idx) else {
            return false;
        };
        if *slot == new_text {
            return false;
        }
        self.snapshot_undo();
        self.lines[idx] = new_text;
        true
    }

    pub fn insert_line_after(&mut self, idx: usize, text: String) -> usize {
        self.snapshot_undo();
        let pos = (idx + 1).min(self.lines.len());
        self.lines.insert(pos, text);
        pos
    }

    pub fn indent_line(&mut self, idx: usize) -> bool {
        if idx >= self.lines.len() {
            return false;
        }
        self.snapshot_undo();
        self.lines[idx].insert_str(0, "    ");
        true
    }

    pub fn delete_line(&mut self, idx: usize) -> usize {
        if self.lines.len() <= 1 || idx >= self.lines.len() {
            return 0;
        }
        self.snapshot_undo();
        self.lines.remove(idx);
        idx.min(self.lines.len().saturating_sub(1))
    }

    pub fn undo(&mut self) -> bool {
        let Some(prev) = self.undo_stack.pop() else {
            return false;
        };
        self.lines = prev;
        true
    }

    pub fn to_text(&self) -> String {
        let sep = if self.use_crlf { "\r\n" } else { "\n" };
        self.lines.join(sep)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::thread;
    use std::time::Duration;
    use tempfile::TempDir;

    #[test]
    fn finds_chinese_and_english_matches_accurately() {
        let lines = vec![
            "fn hello_world() {".to_string(),
            "    // 你好世界 Hello".to_string(),
            "}".to_string(),
        ];
        let en = find_all_in_lines(&lines, "hello", false);
        assert_eq!(en.len(), 2);
        assert_eq!(en[0].line_idx, 0);
        assert_eq!(en[1].line_idx, 1);

        let zh = find_all_in_lines(&lines, "你好", false);
        assert_eq!(zh.len(), 1);
        assert_eq!(zh[0].line_idx, 1);
        assert_eq!(&lines[1][zh[0].byte_range.clone()], "你好");
    }

    #[test]
    fn saves_with_mtime_check_and_detects_external_modification_conflict() {
        let tmp = TempDir::new().unwrap();
        let file = tmp.path().join("demo.rs");
        fs::write(&file, "fn v1() {}\n").unwrap();
        let initial_mtime = file_mtime_ms(&file).unwrap();

        // 正常保存成功并更新磁盘内容
        let res1 = save_file_with_mtime_check(tmp.path(), "demo.rs", "fn v2() {}\n", initial_mtime, false)
            .unwrap();
        let mtime_v2 = match res1 {
            SaveOutcome::Saved { new_mtime_ms } => new_mtime_ms,
            SaveOutcome::Conflict { .. } => panic!("首次保存不应触发冲突"),
        };
        assert_eq!(fs::read_to_string(&file).unwrap(), "fn v2() {}\n");

        // 模拟外部进程修改文件（等待足够时间让文件系统 mtime 前进）
        thread::sleep(Duration::from_millis(40));
        fs::write(&file, "fn external_edit() {}\n").unwrap();

        // 拿旧的 mtime_v2 保存必须被拦截，绝不静默覆盖
        let conflict = save_file_with_mtime_check(
            tmp.path(),
            "demo.rs",
            "fn local_edit() {}\n",
            mtime_v2,
            false,
        )
        .unwrap();
        assert!(matches!(conflict, SaveOutcome::Conflict { .. }));
        assert_eq!(fs::read_to_string(&file).unwrap(), "fn external_edit() {}\n");

        // 用户显式选择强制覆盖后成功落盘
        let forced = save_file_with_mtime_check(
            tmp.path(),
            "demo.rs",
            "fn local_edit() {}\n",
            mtime_v2,
            true,
        )
        .unwrap();
        assert!(matches!(forced, SaveOutcome::Saved { .. }));
        assert_eq!(fs::read_to_string(&file).unwrap(), "fn local_edit() {}\n");
    }

    #[test]
    fn editable_lines_buffer_supports_edit_insert_indent_delete_and_undo() {
        let mut buf = EditableLinesBuffer::from_text("line1\r\nline2");
        assert!(buf.use_crlf);
        assert!(buf.update_line(0, "line1_mod".to_string()));
        let idx = buf.insert_line_after(0, "mid".to_string());
        assert_eq!(idx, 1);
        assert!(buf.indent_line(1));
        assert_eq!(buf.lines[1], "    mid");
        assert_eq!(buf.to_text(), "line1_mod\r\n    mid\r\nline2");

        assert!(buf.undo());
        assert_eq!(buf.lines[1], "mid");
        assert_eq!(buf.delete_line(1), 1);
        assert_eq!(buf.lines.len(), 2);
    }
}
