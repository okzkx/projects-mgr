//! 全工程文件名模糊索引与支持取消的并发全文内容检索。
//!
//! 设计约束：
//! - 尊重项目 `.gitignore`，同时硬跳过 `.git`、`node_modules`、`target`、`dist`、`build`、`Library` 等噪声目录；
//! - 保留 `.agents` 等点开头工程配置目录可被检索；
//! - 全文搜索自动跳过二进制文件（前 8 KiB 含空字节）与超大文件（默认 >2 MiB），并发执行并支持通过 `AtomicBool` 立即取消旧查询。

use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use ignore::WalkBuilder;
use rayon::prelude::*;
use regex::RegexBuilder;
use thiserror::Error;

use crate::files::fs_engine::to_rel_posix_path;
use crate::files::preview::{BINARY_SNIFF_BYTES, MAX_FULL_TEXT_BYTES};

/// 单个项目文件名索引上限，防止超大目录耗尽内存。
pub const MAX_INDEXED_FILES: usize = 120_000;

/// 全文内容搜索默认最大命中条数。
pub const DEFAULT_MAX_CONTENT_MATCHES: usize = 500;

/// 单个文件内最多收集的命中行数，避免单文件（如压缩日志）占满全部配额。
const MAX_MATCHES_PER_FILE: usize = 80;

/// 始终跳过的噪声目录名（大小写不敏感匹配）。
const NOISE_DIRS: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    "dist",
    "build",
    "library",
    "temp",
    ".next",
    ".nuxt",
    ".cache",
    ".venv",
    "__pycache__",
    ".idea",
    ".vs",
    "coverage",
    ".turbo",
];

/// 判断目录名是否为默认跳过的噪声目录。
pub fn is_noise_dir_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    NOISE_DIRS.iter().any(|d| *d == lower)
}

/// 文件名索引中的单条文件元数据。
#[derive(Debug, Clone)]
pub struct IndexedFileEntry {
    pub rel_path: String,
    pub file_name: String,
    pub file_name_lower: String,
    pub rel_path_lower: String,
    pub size_bytes: u64,
}

/// 单个项目的文件名轻量内存索引。
#[derive(Debug, Clone)]
pub struct ProjectFileIndex {
    pub root: PathBuf,
    pub entries: Vec<IndexedFileEntry>,
    pub truncated: bool,
}

/// 模糊文件搜索单条命中。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FuzzyFileMatch {
    pub rel_path: String,
    pub file_name: String,
    pub score: i32,
    /// 在 `rel_path` 中命中的字符下标（按 Unicode char 计数，升序）。
    pub matched_char_indices: Vec<usize>,
    /// 在 `rel_path` 中命中的 UTF-8 字节区间（已合并相邻字符，可直接传给 GPUI `StyledText`）。
    pub matched_byte_ranges: Vec<Range<usize>>,
}

/// 全文内容搜索选项。
#[derive(Debug, Clone)]
pub struct ContentSearchOptions {
    pub query: String,
    pub case_sensitive: bool,
    pub use_regex: bool,
    pub max_matches: usize,
    pub max_file_bytes: u64,
}

impl ContentSearchOptions {
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: query.into(),
            case_sensitive: false,
            use_regex: false,
            max_matches: DEFAULT_MAX_CONTENT_MATCHES,
            max_file_bytes: MAX_FULL_TEXT_BYTES,
        }
    }
}

/// 单行全文命中摘录。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentMatchLine {
    /// 1-based 行号。
    pub line_number: usize,
    /// 1-based 起始列号（按原行字符计）。
    pub col_start: usize,
    /// 裁剪后的单行显示摘录。
    pub snippet: String,
    /// 命中子串在 `snippet` 中的 UTF-8 字节区间。
    pub match_range_in_snippet: Range<usize>,
}

/// 按文件分组的全文搜索命中。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileContentMatches {
    pub rel_path: String,
    pub file_name: String,
    pub matches: Vec<ContentMatchLine>,
}

/// 全文搜索完整结果。
#[derive(Debug, Clone, Default)]
pub struct ContentSearchResult {
    pub files: Vec<FileContentMatches>,
    pub total_matches: usize,
    pub scanned_files: usize,
    pub truncated: bool,
    pub cancelled: bool,
}

/// 全文搜索错误（非法正则等返回友好错误而不是崩溃）。
#[derive(Debug, Error)]
pub enum ContentSearchError {
    #[error("正则表达式语法有误：{0}")]
    InvalidRegex(String),
    #[error("读取项目目录失败：{0}")]
    Io(String),
}

impl ProjectFileIndex {
    /// 遍历项目目录构建内存文件索引（尊重 `.gitignore` 并跳过噪声目录）。
    pub fn build(root: &Path, cancel: Option<&Arc<AtomicBool>>) -> anyhow::Result<Self> {
        let canonical_root = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
        let mut entries = Vec::with_capacity(256);
        let mut truncated = false;

        let mut builder = WalkBuilder::new(&canonical_root);
        builder
            .hidden(false) // 保留 `.agents/steps`、`.gitignore` 等点开头文件
            .git_ignore(true)
            .git_global(false)
            .git_exclude(true)
            .ignore(true)
            .require_git(false)
            .follow_links(false)
            .filter_entry(|entry| {
                if entry.depth() == 0 {
                    return true;
                }
                let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
                if is_dir
                    && let Some(name) = entry.file_name().to_str()
                    && is_noise_dir_name(name)
                {
                    return false;
                }
                true
            });

        for result in builder.build() {
            if let Some(flag) = cancel
                && flag.load(Ordering::Relaxed)
            {
                break;
            }
            let Ok(dent) = result else { continue };
            let Some(ft) = dent.file_type() else { continue };
            if !ft.is_file() {
                continue;
            }
            let path = dent.path();
            let Ok(rel_path) = to_rel_posix_path(&canonical_root, path) else {
                continue;
            };
            if rel_path.is_empty() {
                continue;
            }
            let file_name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| rel_path.clone());
            let size_bytes = dent.metadata().map(|m| m.len()).unwrap_or(0);
            entries.push(IndexedFileEntry {
                file_name_lower: file_name.to_lowercase(),
                rel_path_lower: rel_path.to_lowercase(),
                rel_path,
                file_name,
                size_bytes,
            });
            if entries.len() >= MAX_INDEXED_FILES {
                truncated = true;
                break;
            }
        }

        entries.sort_by(|a, b| a.rel_path_lower.cmp(&b.rel_path_lower));

        Ok(Self {
            root: canonical_root,
            entries,
            truncated,
        })
    }

    pub fn entries(&self) -> &[IndexedFileEntry] {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// 按关键词模糊检索文件路径，返回按打分降序排列的前 `limit` 条命中。
    pub fn fuzzy_search(&self, query: &str, limit: usize) -> Vec<FuzzyFileMatch> {
        fuzzy_search_files(&self.entries, query, limit)
    }
}

/// 在文件索引切片中执行模糊路径匹配与打分排序。
pub fn fuzzy_search_files(
    entries: &[IndexedFileEntry],
    query: &str,
    limit: usize,
) -> Vec<FuzzyFileMatch> {
    if limit == 0 {
        return Vec::new();
    }
    let query_chars: Vec<char> = query
        .trim()
        .to_lowercase()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();

    if query_chars.is_empty() {
        return entries
            .iter()
            .take(limit)
            .map(|entry| FuzzyFileMatch {
                rel_path: entry.rel_path.clone(),
                file_name: entry.file_name.clone(),
                score: 0,
                matched_char_indices: Vec::new(),
                matched_byte_ranges: Vec::new(),
            })
            .collect();
    }

    let query_compact: String = query_chars.iter().collect();
    let mut hits: Vec<FuzzyFileMatch> = entries
        .iter()
        .filter_map(|entry| score_entry(entry, &query_chars, &query_compact))
        .collect();

    hits.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| a.rel_path.len().cmp(&b.rel_path.len()))
            .then_with(|| a.rel_path.cmp(&b.rel_path))
    });
    hits.truncate(limit);
    hits
}

fn score_entry(
    entry: &IndexedFileEntry,
    query_chars: &[char],
    query_compact: &str,
) -> Option<FuzzyFileMatch> {
    let rel_chars: Vec<char> = entry.rel_path.chars().collect();
    let rel_lower_chars: Vec<char> = entry.rel_path_lower.chars().collect();
    let fname_char_len = entry.file_name.chars().count();
    let fname_offset = rel_chars.len().saturating_sub(fname_char_len);

    // 优先尝试在文件名内匹配（避免 `"theme"` 误把字母拆到前面的目录里）
    let fname_match = if fname_offset <= rel_lower_chars.len() {
        subsequence_match(
            &rel_chars[fname_offset..],
            &rel_lower_chars[fname_offset..],
            query_chars,
        )
        .map(|(local_score, local_indices)| {
            let mut score = local_score + 80;
            if entry.file_name_lower == query_compact {
                score += 240;
            } else if entry.file_name_lower.starts_with(query_compact) {
                score += 120;
            } else if entry.file_name_lower.contains(query_compact) {
                score += 75;
            }
            let global_indices: Vec<usize> = local_indices
                .into_iter()
                .map(|i| i + fname_offset)
                .collect();
            (score, global_indices)
        })
    } else {
        None
    };

    // 同时尝试在完整相对路径内匹配（支持 `"ui/theme"` 或 `"steps readme"` 跨目录定位）
    let full_match = subsequence_match(&rel_chars, &rel_lower_chars, query_chars).map(
        |(mut score, indices)| {
            if entry.rel_path_lower.contains(query_compact) {
                score += 55;
            }
            let in_fname = indices.iter().filter(|&&i| i >= fname_offset).count() as i32;
            score += in_fname * 8;
            (score, indices)
        },
    );

    let (mut best_score, matched_char_indices) = match (fname_match, full_match) {
        (Some(a), Some(b)) => {
            if a.0 >= b.0 {
                a
            } else {
                b
            }
        }
        (Some(a), None) => a,
        (None, Some(b)) => b,
        (None, None) => return None,
    };

    // 较短路径略微优先
    best_score -= (rel_chars.len() as i32) / 6;
    let matched_byte_ranges = char_indices_to_byte_ranges(&entry.rel_path, &matched_char_indices);

    Some(FuzzyFileMatch {
        rel_path: entry.rel_path.clone(),
        file_name: entry.file_name.clone(),
        score: best_score,
        matched_char_indices,
        matched_byte_ranges,
    })
}

fn subsequence_match(
    orig_chars: &[char],
    lower_chars: &[char],
    query_chars: &[char],
) -> Option<(i32, Vec<usize>)> {
    if query_chars.is_empty() || query_chars.len() > lower_chars.len() {
        return None;
    }

    // 贪心前置匹配并优先选择词边界位置
    let mut indices: Vec<usize> = Vec::with_capacity(query_chars.len());
    let mut cursor = 0usize;
    let mut score: i32 = 0;

    for &qc in query_chars {
        let mut found: Option<usize> = None;
        let mut fallback: Option<usize> = None;

        for (idx, &ch) in lower_chars.iter().enumerate().skip(cursor) {
            if ch == qc {
                if fallback.is_none() {
                    fallback = Some(idx);
                }
                let is_consecutive = indices.last().is_some_and(|&prev| prev + 1 == idx);
                let is_boundary = is_word_boundary(orig_chars, idx);
                if is_consecutive || is_boundary {
                    found = Some(idx);
                    break;
                }
            }
        }

        let pos = found.or(fallback)?;
        let prev = indices.last().copied();
        score += 12;
        if let Some(p) = prev {
            if pos == p + 1 {
                score += 24;
            } else {
                let gap = (pos - p - 1).min(20) as i32;
                score -= gap;
            }
        } else if pos == 0 {
            score += 22;
        }
        if is_word_boundary(orig_chars, pos) {
            score += 18;
        }
        indices.push(pos);
        cursor = pos + 1;
    }

    Some((score, indices))
}

fn is_word_boundary(chars: &[char], idx: usize) -> bool {
    if idx == 0 {
        return true;
    }
    let prev = chars[idx - 1];
    let curr = chars[idx];
    matches!(prev, '/' | '\\' | '_' | '-' | '.' | ' ')
        || (prev.is_lowercase() && curr.is_uppercase())
}

/// 将有序字符下标转换为合并后的 UTF-8 字节区间，供 GPUI `StyledText` 高亮使用。
pub fn char_indices_to_byte_ranges(text: &str, char_indices: &[usize]) -> Vec<Range<usize>> {
    if char_indices.is_empty() {
        return Vec::new();
    }
    let mut ranges: Vec<Range<usize>> = Vec::new();
    let mut target_iter = char_indices.iter().copied().peekable();

    for (ci, (byte_idx, ch)) in text.char_indices().enumerate() {
        while let Some(&target) = target_iter.peek() {
            if target < ci {
                target_iter.next();
            } else {
                break;
            }
        }
        if target_iter.peek() == Some(&ci) {
            target_iter.next();
            let end = byte_idx + ch.len_utf8();
            if let Some(last) = ranges.last_mut()
                && last.end == byte_idx
            {
                last.end = end;
            } else {
                ranges.push(byte_idx..end);
            }
        }
    }
    ranges
}

/// 在项目范围内并发执行全文内容搜索，支持取消、区分大小写、正则与命中上限保护。
pub fn search_workspace_content(
    root: &Path,
    cached_index: Option<&[IndexedFileEntry]>,
    options: &ContentSearchOptions,
    cancel: Option<&Arc<AtomicBool>>,
) -> Result<ContentSearchResult, ContentSearchError> {
    if options.query.is_empty() || options.max_matches == 0 {
        return Ok(ContentSearchResult::default());
    }

    let pattern = if options.use_regex {
        options.query.clone()
    } else {
        regex::escape(&options.query)
    };
    let regex = RegexBuilder::new(&pattern)
        .case_insensitive(!options.case_sensitive)
        .build()
        .map_err(|e| ContentSearchError::InvalidRegex(e.to_string()))?;

    let owned_index;
    let entries: &[IndexedFileEntry] = match cached_index {
        Some(slice) => slice,
        None => {
            owned_index = ProjectFileIndex::build(root, cancel)
                .map_err(|e| ContentSearchError::Io(e.to_string()))?;
            owned_index.entries()
        }
    };

    if is_cancelled(cancel) {
        return Ok(ContentSearchResult {
            cancelled: true,
            ..Default::default()
        });
    }

    let canonical_root = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let total_hits = AtomicUsize::new(0);
    let scanned_files = AtomicUsize::new(0);
    let truncated = AtomicBool::new(false);
    let max_matches = options.max_matches;
    let max_file_bytes = options.max_file_bytes;

    let mut grouped: Vec<FileContentMatches> = entries
        .par_iter()
        .filter_map(|entry| {
            if is_cancelled(cancel) || truncated.load(Ordering::Relaxed) {
                return None;
            }
            if entry.size_bytes == 0 || entry.size_bytes > max_file_bytes {
                return None;
            }

            let abs_path = canonical_root.join(&entry.rel_path);
            let bytes = fs::read(&abs_path).ok()?;
            if bytes.is_empty() || bytes.len() as u64 > max_file_bytes {
                return None;
            }

            // 跳过二进制文件（前 8 KiB 包含 NUL 字节）
            let sniff_len = bytes.len().min(BINARY_SNIFF_BYTES);
            if bytes[..sniff_len].contains(&0) {
                return None;
            }

            scanned_files.fetch_add(1, Ordering::Relaxed);
            let text = String::from_utf8_lossy(&bytes);
            let mut file_matches = Vec::new();

            for (idx, raw_line) in text.lines().enumerate() {
                if is_cancelled(cancel) {
                    return None;
                }
                let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
                if let Some(m) = regex.find(line) {
                    let prev = total_hits.fetch_add(1, Ordering::Relaxed);
                    if prev >= max_matches {
                        total_hits.fetch_sub(1, Ordering::Relaxed);
                        truncated.store(true, Ordering::Relaxed);
                        break;
                    }
                    let col_start = line[..m.start()].chars().count() + 1;
                    let (snippet, match_range_in_snippet) =
                        build_line_snippet(line, m.start()..m.end(), 140);
                    file_matches.push(ContentMatchLine {
                        line_number: idx + 1,
                        col_start,
                        snippet,
                        match_range_in_snippet,
                    });
                    if file_matches.len() >= MAX_MATCHES_PER_FILE {
                        break;
                    }
                }
            }

            if file_matches.is_empty() {
                None
            } else {
                Some(FileContentMatches {
                    rel_path: entry.rel_path.clone(),
                    file_name: entry.file_name.clone(),
                    matches: file_matches,
                })
            }
        })
        .collect();

    if is_cancelled(cancel) {
        return Ok(ContentSearchResult {
            cancelled: true,
            scanned_files: scanned_files.load(Ordering::Relaxed),
            ..Default::default()
        });
    }

    grouped.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    let total_matches: usize = grouped.iter().map(|f| f.matches.len()).sum();

    Ok(ContentSearchResult {
        files: grouped,
        total_matches,
        scanned_files: scanned_files.load(Ordering::Relaxed),
        truncated: truncated.load(Ordering::Relaxed),
        cancelled: false,
    })
}

fn is_cancelled(cancel: Option<&Arc<AtomicBool>>) -> bool {
    cancel.is_some_and(|c| c.load(Ordering::Relaxed))
}

/// 裁剪过长的代码行（如压缩 JSON）为命中居中的可读摘录，保证返回合法的 UTF-8 字节区间。
fn build_line_snippet(
    line: &str,
    match_bytes: Range<usize>,
    max_chars: usize,
) -> (String, Range<usize>) {
    let trimmed_leading = line.trim_start();
    let leading_removed = line.len() - trimmed_leading.len();

    let (base, adj_start, adj_end) = if match_bytes.start >= leading_removed {
        (
            trimmed_leading,
            match_bytes.start - leading_removed,
            match_bytes.end - leading_removed,
        )
    } else {
        (line, match_bytes.start, match_bytes.end)
    };

    let total_chars = base.chars().count();
    if total_chars <= max_chars {
        return (base.to_string(), adj_start..adj_end);
    }

    let match_start_char = base[..adj_start].chars().count();
    let match_end_char = base[..adj_end].chars().count();
    let match_len_chars = match_end_char.saturating_sub(match_start_char).max(1);

    let budget_around = max_chars.saturating_sub(match_len_chars);
    let left_ctx = (budget_around / 3).min(match_start_char);
    let start_char = match_start_char.saturating_sub(left_ctx);
    let end_char = (start_char + max_chars).min(total_chars);

    let byte_start = char_to_byte_offset(base, start_char);
    let byte_end = char_to_byte_offset(base, end_char);
    let slice = &base[byte_start..byte_end];

    let mut out = String::new();
    let mut prefix_bytes = 0usize;
    if start_char > 0 {
        out.push('…');
        prefix_bytes = '…'.len_utf8();
    }
    out.push_str(slice);
    if end_char < total_chars {
        out.push('…');
    }

    let rel_start = adj_start.saturating_sub(byte_start) + prefix_bytes;
    let rel_end = (adj_end.saturating_sub(byte_start) + prefix_bytes).min(out.len());
    (out, rel_start..rel_end)
}

fn char_to_byte_offset(s: &str, target_char: usize) -> usize {
    s.char_indices()
        .nth(target_char)
        .map(|(b, _)| b)
        .unwrap_or(s.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn index_skips_noise_and_gitignore_but_keeps_agents_steps() {
        let dir = tempdir().unwrap();
        let root = dir.path();

        fs::write(root.join(".gitignore"), "ignored_dir/\n*.log\n").unwrap();
        fs::create_dir_all(root.join("src/ui")).unwrap();
        fs::write(root.join("src/ui/theme.rs"), "pub struct ThemePalette;\n").unwrap();
        fs::create_dir_all(root.join(".agents/steps")).unwrap();
        fs::write(root.join(".agents/steps/roadmap.md"), "# 路线图\n").unwrap();
        // 噪声目录与忽略文件
        fs::create_dir_all(root.join("node_modules/pkg")).unwrap();
        fs::write(root.join("node_modules/pkg/index.js"), "console.log(1);\n").unwrap();
        fs::create_dir_all(root.join("target/debug")).unwrap();
        fs::write(root.join("target/debug/app.exe"), [0u8, 1, 2]).unwrap();
        fs::create_dir_all(root.join("ignored_dir")).unwrap();
        fs::write(root.join("ignored_dir/secret.txt"), "skip me\n").unwrap();
        fs::write(root.join("debug.log"), "skip log\n").unwrap();

        let index = ProjectFileIndex::build(root, None).unwrap();
        let paths: Vec<&str> = index.entries().iter().map(|e| e.rel_path.as_str()).collect();

        assert!(paths.contains(&"src/ui/theme.rs"));
        assert!(paths.contains(&".agents/steps/roadmap.md"));
        assert!(!paths.iter().any(|p| p.contains("node_modules")));
        assert!(!paths.iter().any(|p| p.contains("target/")));
        assert!(!paths.iter().any(|p| p.contains("ignored_dir")));
        assert!(!paths.contains(&"debug.log"));
    }

    #[test]
    fn fuzzy_search_ranks_exact_filename_above_loose_path() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("src/ui")).unwrap();
        fs::create_dir_all(root.join("tests/helpers")).unwrap();
        fs::write(root.join("src/ui/theme.rs"), "").unwrap();
        fs::write(root.join("tests/helpers/my_other_module.rs"), "").unwrap();

        let index = ProjectFileIndex::build(root, None).unwrap();
        let hits = index.fuzzy_search("theme", 10);
        assert!(!hits.is_empty());
        assert_eq!(hits[0].rel_path, "src/ui/theme.rs");
        assert!(!hits[0].matched_byte_ranges.is_empty());

        // 支持带空格的跨目录模糊搜索
        let cross_hits = index.fuzzy_search("ui theme", 10);
        assert_eq!(cross_hits[0].rel_path, "src/ui/theme.rs");
    }

    #[test]
    fn content_search_handles_case_chinese_binary_regex_and_cancel() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(
            root.join("src/hello.rs"),
            "fn main() {\n    // 米黄色工作台主题\n    let Alpha = 1;\n    let alpha = 2;\n}\n",
        )
        .unwrap();
        fs::write(root.join("src/blob.bin"), b"alpha\0binary\0payload").unwrap();

        let index = ProjectFileIndex::build(root, None).unwrap();

        // 不区分大小写且跳过二进制
        let res = search_workspace_content(
            root,
            Some(index.entries()),
            &ContentSearchOptions::new("alpha"),
            None,
        )
        .unwrap();
        assert_eq!(res.files.len(), 1);
        assert_eq!(res.files[0].rel_path, "src/hello.rs");
        assert_eq!(res.total_matches, 2);

        // 区分大小写
        let mut cs_opts = ContentSearchOptions::new("Alpha");
        cs_opts.case_sensitive = true;
        let cs_res =
            search_workspace_content(root, Some(index.entries()), &cs_opts, None).unwrap();
        assert_eq!(cs_res.total_matches, 1);
        assert_eq!(cs_res.files[0].matches[0].line_number, 3);

        // 中文内容检索 + 摘录高亮区间合法
        let zh_res = search_workspace_content(
            root,
            Some(index.entries()),
            &ContentSearchOptions::new("米黄色工作台"),
            None,
        )
        .unwrap();
        assert_eq!(zh_res.total_matches, 1);
        let m = &zh_res.files[0].matches[0];
        assert_eq!(m.line_number, 2);
        assert_eq!(&m.snippet[m.match_range_in_snippet.clone()], "米黄色工作台");

        // 正则开关与非法正则安全报错
        let mut re_opts = ContentSearchOptions::new(r"let\s+[Aa]lpha\s*=\s*\d+");
        re_opts.use_regex = true;
        let re_res =
            search_workspace_content(root, Some(index.entries()), &re_opts, None).unwrap();
        assert_eq!(re_res.total_matches, 2);

        let mut bad_re = ContentSearchOptions::new("[unclosed");
        bad_re.use_regex = true;
        assert!(matches!(
            search_workspace_content(root, Some(index.entries()), &bad_re, None),
            Err(ContentSearchError::InvalidRegex(_))
        ));

        // 取消标志生效
        let cancel = Arc::new(AtomicBool::new(true));
        let cancelled = search_workspace_content(
            root,
            Some(index.entries()),
            &ContentSearchOptions::new("alpha"),
            Some(&cancel),
        )
        .unwrap();
        assert!(cancelled.cancelled);
        assert_eq!(cancelled.total_matches, 0);
    }
}
