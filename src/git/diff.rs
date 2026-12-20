//! 逐行与行内词级 Diff 解析器：支持 Unified 与 Split 双模式、忽略空白、未跟踪新文件合成 Diff 与超大截断保护。

use std::fs;
use std::ops::Range;
use std::path::Path;

use anyhow::Result;
use similar::{ChangeTag, TextDiff};

use crate::files::{BINARY_SNIFF_BYTES, assert_inside_root};
use crate::git::runner::{GitRunOptions, run_git_raw};

/// 单个文件 Diff 最多渲染的行数上限，防止巨型生成文件拖垮界面
pub const MAX_DIFF_LINES: usize = 4000;

/// 未跟踪新文件合成 Diff 读取上限（512 KiB）
const MAX_UNTRACKED_DIFF_BYTES: usize = 512 * 1024;

/// Diff 视图模式
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DiffViewMode {
    #[default]
    Unified,
    Split,
}

/// 单行 Diff 类型
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffLineKind {
    Context,
    Added,
    Removed,
    Meta,
}

/// 单行 Diff 数据（含旧/新行号与行内词级 UTF-8 字节高亮区间）
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffLine {
    pub old_lineno: Option<usize>,
    pub new_lineno: Option<usize>,
    pub kind: DiffLineKind,
    pub text: String,
    pub word_highlights: Vec<Range<usize>>,
}

/// Split 左右对照视图的一行（左侧旧版本、右侧新版本）
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitDiffRow {
    pub left: Option<DiffLine>,
    pub right: Option<DiffLine>,
}

/// 单个 Hunk 区块
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffHunk {
    pub header: String,
    pub old_start: usize,
    pub new_start: usize,
    pub lines: Vec<DiffLine>,
    pub split_rows: Vec<SplitDiffRow>,
}

/// 单个文件的结构化 Diff 结果
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParsedFileDiff {
    pub file_path: String,
    pub is_binary: bool,
    pub truncated: bool,
    pub additions: usize,
    pub deletions: usize,
    pub hunks: Vec<DiffHunk>,
}

impl ParsedFileDiff {
    pub fn is_empty(&self) -> bool {
        !self.is_binary && self.hunks.is_empty()
    }
}

/// 获取工作区单个文件的结构化 Diff（兼容已暂存、未暂存与未跟踪新文件）
pub fn get_working_file_diff(
    repo_dir: &Path,
    rel_path: &str,
    staged: bool,
    untracked: bool,
    ignore_whitespace: bool,
) -> Result<ParsedFileDiff> {
    if untracked {
        return build_untracked_file_diff(repo_dir, rel_path);
    }
    let mut args: Vec<&str> = vec!["diff", "--no-color", "--unified=3"];
    if staged {
        args.push("--cached");
    }
    if ignore_whitespace {
        args.push("-w");
    }
    args.push("--");
    args.push(rel_path);

    let out = run_git_raw(repo_dir, &args, GitRunOptions::read_only())?;
    let raw = String::from_utf8_lossy(&out.stdout);
    Ok(parse_unified_diff(&raw, rel_path))
}

/// 获取指定提交中单个文件的结构化 Diff（供 3.2 提交历史详情复用）
pub fn get_commit_file_diff(
    repo_dir: &Path,
    commit_hash: &str,
    rel_path: &str,
    ignore_whitespace: bool,
) -> Result<ParsedFileDiff> {
    let mut args: Vec<&str> = vec![
        "show",
        "--format=",
        "--patch",
        "--no-color",
        "--unified=3",
        "-m",
        "--first-parent",
    ];
    if ignore_whitespace {
        args.push("-w");
    }
    args.push(commit_hash);
    args.push("--");
    args.push(rel_path);

    let out = run_git_raw(repo_dir, &args, GitRunOptions::read_only())?;
    let raw = String::from_utf8_lossy(&out.stdout);
    Ok(parse_unified_diff(&raw, rel_path))
}

fn build_untracked_file_diff(repo_dir: &Path, rel_path: &str) -> Result<ParsedFileDiff> {
    let abs = assert_inside_root(repo_dir, rel_path)?;
    if !abs.is_file() {
        return Ok(ParsedFileDiff {
            file_path: rel_path.to_string(),
            ..Default::default()
        });
    }
    let bytes = fs::read(&abs)?;
    let sniff_len = bytes.len().min(BINARY_SNIFF_BYTES);
    if bytes[..sniff_len].contains(&0) {
        return Ok(ParsedFileDiff {
            file_path: rel_path.to_string(),
            is_binary: true,
            ..Default::default()
        });
    }

    let truncated_by_size = bytes.len() > MAX_UNTRACKED_DIFF_BYTES;
    let slice = if truncated_by_size {
        &bytes[..MAX_UNTRACKED_DIFF_BYTES]
    } else {
        &bytes[..]
    };
    let text = String::from_utf8_lossy(slice);
    let mut lines = Vec::new();
    let mut split_rows = Vec::new();
    let mut truncated = truncated_by_size;

    for (idx, raw_line) in text.lines().enumerate() {
        if lines.len() >= MAX_DIFF_LINES {
            truncated = true;
            break;
        }
        let dl = DiffLine {
            old_lineno: None,
            new_lineno: Some(idx + 1),
            kind: DiffLineKind::Added,
            text: raw_line.trim_end_matches('\r').to_string(),
            word_highlights: Vec::new(),
        };
        split_rows.push(SplitDiffRow {
            left: None,
            right: Some(dl.clone()),
        });
        lines.push(dl);
    }

    let additions = lines.len();
    let hunks = if lines.is_empty() {
        Vec::new()
    } else {
        vec![DiffHunk {
            header: format!("@@ -0,0 +1,{additions} @@ 新建未跟踪文件"),
            old_start: 0,
            new_start: 1,
            lines,
            split_rows,
        }]
    };

    Ok(ParsedFileDiff {
        file_path: rel_path.to_string(),
        is_binary: false,
        truncated,
        additions,
        deletions: 0,
        hunks,
    })
}

/// 解析标准 unified diff 文本，生成逐行与行内词级高亮及对齐后的 Split 行。
pub fn parse_unified_diff(raw: &str, file_path: &str) -> ParsedFileDiff {
    let mut result = ParsedFileDiff {
        file_path: file_path.to_string(),
        ..Default::default()
    };

    if raw.trim().is_empty() {
        return result;
    }

    let mut current_hunk: Option<DiffHunk> = None;
    let mut old_line = 0usize;
    let mut new_line = 0usize;
    let mut total_lines = 0usize;

    for raw_line in raw.lines() {
        let line = raw_line.trim_end_matches('\r');
        if line.starts_with("Binary files ") || line.starts_with("GIT binary patch") {
            result.is_binary = true;
            result.hunks.clear();
            return result;
        }
        if line.starts_with("@@ ") {
            if let Some(mut finished) = current_hunk.take() {
                finalize_hunk(&mut finished);
                result.hunks.push(finished);
            }
            let (os, ns) = parse_hunk_header_starts(line);
            old_line = os;
            new_line = ns;
            current_hunk = Some(DiffHunk {
                header: line.to_string(),
                old_start: os,
                new_start: ns,
                lines: Vec::new(),
                split_rows: Vec::new(),
            });
            continue;
        }

        let Some(hunk) = current_hunk.as_mut() else {
            continue;
        };

        if total_lines >= MAX_DIFF_LINES {
            result.truncated = true;
            break;
        }

        if let Some(rest) = line.strip_prefix('+') {
            hunk.lines.push(DiffLine {
                old_lineno: None,
                new_lineno: Some(new_line),
                kind: DiffLineKind::Added,
                text: rest.to_string(),
                word_highlights: Vec::new(),
            });
            new_line += 1;
            result.additions += 1;
            total_lines += 1;
        } else if let Some(rest) = line.strip_prefix('-') {
            hunk.lines.push(DiffLine {
                old_lineno: Some(old_line),
                new_lineno: None,
                kind: DiffLineKind::Removed,
                text: rest.to_string(),
                word_highlights: Vec::new(),
            });
            old_line += 1;
            result.deletions += 1;
            total_lines += 1;
        } else if let Some(rest) = line.strip_prefix(' ') {
            hunk.lines.push(DiffLine {
                old_lineno: Some(old_line),
                new_lineno: Some(new_line),
                kind: DiffLineKind::Context,
                text: rest.to_string(),
                word_highlights: Vec::new(),
            });
            old_line += 1;
            new_line += 1;
            total_lines += 1;
        } else if line.starts_with("\\ No newline") {
            hunk.lines.push(DiffLine {
                old_lineno: None,
                new_lineno: None,
                kind: DiffLineKind::Meta,
                text: line.to_string(),
                word_highlights: Vec::new(),
            });
        }
    }

    if let Some(mut finished) = current_hunk.take() {
        finalize_hunk(&mut finished);
        result.hunks.push(finished);
    }

    result
}

/// 解析 `@@ -12,7 +14,9 @@` 中的旧/新起始行号
fn parse_hunk_header_starts(header: &str) -> (usize, usize) {
    let mut old_start = 1usize;
    let mut new_start = 1usize;
    for tok in header.split_whitespace() {
        if let Some(rest) = tok.strip_prefix('-') {
            let num = rest.split(',').next().unwrap_or("1");
            if let Ok(v) = num.parse::<usize>() {
                old_start = v;
            }
        } else if let Some(rest) = tok.strip_prefix('+') {
            let num = rest.split(',').next().unwrap_or("1");
            if let Ok(v) = num.parse::<usize>() {
                new_start = v;
            }
        }
    }
    (old_start, new_start)
}

/// 为 Hunk 内相邻的「删除块 + 新增块」计算行内词/字符级高亮区间，并生成对齐的 Split 行
fn finalize_hunk(hunk: &mut DiffHunk) {
    let len = hunk.lines.len();
    let mut i = 0;

    while i < len {
        match hunk.lines[i].kind {
            DiffLineKind::Context => {
                let dl = hunk.lines[i].clone();
                hunk.split_rows.push(SplitDiffRow {
                    left: Some(dl.clone()),
                    right: Some(dl),
                });
                i += 1;
            }
            DiffLineKind::Meta => {
                i += 1;
            }
            DiffLineKind::Removed => {
                let rem_start = i;
                while i < len && hunk.lines[i].kind == DiffLineKind::Removed {
                    i += 1;
                }
                let rem_end = i;
                let add_start = i;
                while i < len && hunk.lines[i].kind == DiffLineKind::Added {
                    i += 1;
                }
                let add_end = i;

                let rem_count = rem_end - rem_start;
                let add_count = add_end - add_start;
                let pair_count = rem_count.min(add_count);

                // 对一一对应的删增行计算精细行内差异高亮
                for k in 0..pair_count {
                    let old_text = hunk.lines[rem_start + k].text.clone();
                    let new_text = hunk.lines[add_start + k].text.clone();
                    let (old_hi, new_hi) = compute_inline_highlights(&old_text, &new_text);
                    hunk.lines[rem_start + k].word_highlights = old_hi;
                    hunk.lines[add_start + k].word_highlights = new_hi;
                }

                let max_rows = rem_count.max(add_count);
                for k in 0..max_rows {
                    let left = (k < rem_count).then(|| hunk.lines[rem_start + k].clone());
                    let right = (k < add_count).then(|| hunk.lines[add_start + k].clone());
                    hunk.split_rows.push(SplitDiffRow { left, right });
                }
            }
            DiffLineKind::Added => {
                let dl = hunk.lines[i].clone();
                hunk.split_rows.push(SplitDiffRow {
                    left: None,
                    right: Some(dl),
                });
                i += 1;
            }
        }
    }
}

/// 基于 `similar::TextDiff::from_chars` 计算单对旧/新行的局部差异 UTF-8 字节区间（同时精准支持中英文）
fn compute_inline_highlights(old_line: &str, new_line: &str) -> (Vec<Range<usize>>, Vec<Range<usize>>) {
    // 过长行跳过精细字符 Diff 避免 O(N^2) 耗时
    if old_line.len() > 600 || new_line.len() > 600 || old_line == new_line {
        return (Vec::new(), Vec::new());
    }
    let diff = TextDiff::from_chars(old_line, new_line);
    let mut old_ranges: Vec<Range<usize>> = Vec::new();
    let mut new_ranges: Vec<Range<usize>> = Vec::new();
    let mut old_pos = 0usize;
    let mut new_pos = 0usize;

    for change in diff.iter_all_changes() {
        let piece = change.value();
        let len = piece.len();
        match change.tag() {
            ChangeTag::Equal => {
                old_pos += len;
                new_pos += len;
            }
            ChangeTag::Delete => {
                push_merged_range(&mut old_ranges, old_pos..(old_pos + len));
                old_pos += len;
            }
            ChangeTag::Insert => {
                push_merged_range(&mut new_ranges, new_pos..(new_pos + len));
                new_pos += len;
            }
        }
    }

    (old_ranges, new_ranges)
}

fn push_merged_range(target: &mut Vec<Range<usize>>, range: Range<usize>) {
    if range.start >= range.end {
        return;
    }
    if let Some(last) = target.last_mut()
        && last.end == range.start
    {
        last.end = range.end;
    } else {
        target.push(range);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hunks_line_numbers_chinese_word_highlights_and_split_rows() {
        let raw = "\
diff --git a/demo.rs b/demo.rs
--- a/demo.rs
+++ b/demo.rs
@@ -10,3 +10,4 @@ fn demo() {
 let a = 1;
-let title = \"旧米黄主题\";
+let title = \"新温润米黄主题\";
+let extra = true;
 let end = 0;
";
        let parsed = parse_unified_diff(raw, "demo.rs");
        assert!(!parsed.is_binary);
        assert_eq!(parsed.additions, 2);
        assert_eq!(parsed.deletions, 1);
        assert_eq!(parsed.hunks.len(), 1);

        let hunk = &parsed.hunks[0];
        assert_eq!(hunk.old_start, 10);
        assert_eq!(hunk.new_start, 10);

        let rem = &hunk.lines[1];
        let add = &hunk.lines[2];
        assert_eq!(rem.old_lineno, Some(11));
        assert_eq!(add.new_lineno, Some(11));
        assert!(!rem.word_highlights.is_empty());
        assert!(!add.word_highlights.is_empty());

        // 确认所有高亮区间均严格落在合法 UTF-8 字符边界
        for r in &rem.word_highlights {
            assert!(rem.text.is_char_boundary(r.start));
            assert!(rem.text.is_char_boundary(r.end));
            assert_eq!(&rem.text[r.clone()], "旧");
        }
        for r in &add.word_highlights {
            assert!(add.text.is_char_boundary(r.start));
            assert!(add.text.is_char_boundary(r.end));
            assert_eq!(&add.text[r.clone()], "新温润");
        }

        // Split 模式对齐检查：1 Context + 2 Modified/Added + 1 Context = 4 行
        assert_eq!(hunk.split_rows.len(), 4);
        assert!(hunk.split_rows[1].left.is_some() && hunk.split_rows[1].right.is_some());
        assert!(hunk.split_rows[2].left.is_none() && hunk.split_rows[2].right.is_some());
    }

    #[test]
    fn detects_binary_and_empty_diff_cleanly() {
        let bin = parse_unified_diff("Binary files a/icon.png and b/icon.png differ\n", "icon.png");
        assert!(bin.is_binary);
        assert!(bin.hunks.is_empty());

        let empty = parse_unified_diff("", "clean.rs");
        assert!(empty.is_empty());
    }
}
