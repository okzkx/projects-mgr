//! 文件安全读取与格式分流引擎：探测二进制空字节、限制超大文本内存并记录 mtime 供防覆盖校验。

use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use anyhow::{Context, Result, bail};

use crate::files::{assert_inside_root, to_rel_posix_path};

/// 全量加载文本的体积上限（2 MiB）
pub const MAX_FULL_TEXT_BYTES: u64 = 2 * 1024 * 1024;

/// 超大文本截断预览上限（512 KiB）
pub const TRUNCATED_PREVIEW_BYTES: usize = 512 * 1024;

/// 二进制嗅探前导字节数（8 KiB）
pub const BINARY_SNIFF_BYTES: usize = 8 * 1024;

/// 预览格式分流类别
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilePreviewKind {
    CodeOrText,
    Markdown,
    CsvTable,
    Image,
    Binary,
    TooLargeText,
}

impl FilePreviewKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::CodeOrText => "代码/文本",
            Self::Markdown => "Markdown",
            Self::CsvTable => "表格",
            Self::Image => "图片",
            Self::Binary => "二进制",
            Self::TooLargeText => "超大文本(只读截断)",
        }
    }
}

/// 已安全加载的文件预览载荷
#[derive(Debug, Clone)]
pub struct LoadedFile {
    pub rel_path: String,
    pub abs_path: PathBuf,
    pub name: String,
    pub ext: Option<String>,
    pub size_bytes: u64,
    pub mtime_ms: i64,
    pub kind: FilePreviewKind,
    pub text_content: Option<String>,
    pub truncated: bool,
    pub line_count: usize,
}

/// 读取文件最近修改时间戳（毫秒）
pub fn file_mtime_ms(path: &Path) -> Result<i64> {
    let meta = fs::metadata(path)
        .with_context(|| format!("读取文件元数据失败：{}", path.display()))?;
    let modified = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    Ok(modified)
}

/// 按项目根防越界安全加载文件，并自动分流图片、Markdown、CSV/TSV、代码、超大文本与二进制
pub fn load_file_for_preview(root: &Path, rel_path: &str) -> Result<LoadedFile> {
    let abs_path = assert_inside_root(root, rel_path)?;
    if !abs_path.is_file() {
        bail!("目标不是普通文件：{rel_path}");
    }
    let clean_rel = to_rel_posix_path(root, &abs_path)?;
    let meta = fs::metadata(&abs_path)
        .with_context(|| format!("读取文件元数据失败：{}", abs_path.display()))?;
    let size_bytes = meta.len();
    let mtime_ms = file_mtime_ms(&abs_path).unwrap_or(0);
    let name = abs_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(&clean_rel)
        .to_string();
    let ext = Path::new(&name)
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase());

    if is_image_ext(ext.as_deref()) {
        return Ok(LoadedFile {
            rel_path: clean_rel,
            abs_path,
            name,
            ext,
            size_bytes,
            mtime_ms,
            kind: FilePreviewKind::Image,
            text_content: None,
            truncated: false,
            line_count: 0,
        });
    }

    if is_known_binary_ext(ext.as_deref()) {
        return Ok(LoadedFile {
            rel_path: clean_rel,
            abs_path,
            name,
            ext,
            size_bytes,
            mtime_ms,
            kind: FilePreviewKind::Binary,
            text_content: None,
            truncated: false,
            line_count: 0,
        });
    }

    // 读取前 8 KB 嗅探空字节
    let mut file = File::open(&abs_path)
        .with_context(|| format!("打开文件失败：{}", abs_path.display()))?;
    let mut sniff = vec![0u8; BINARY_SNIFF_BYTES.min(size_bytes as usize)];
    let sniff_n = file.read(&mut sniff)?;
    sniff.truncate(sniff_n);
    if sniff.contains(&0) {
        return Ok(LoadedFile {
            rel_path: clean_rel,
            abs_path,
            name,
            ext,
            size_bytes,
            mtime_ms,
            kind: FilePreviewKind::Binary,
            text_content: None,
            truncated: false,
            line_count: 0,
        });
    }

    // 超大文本安全截断保护（> 2 MiB 仅取前 512 KiB 只读展示）
    if size_bytes > MAX_FULL_TEXT_BYTES {
        let mut buf = sniff;
        let remain = TRUNCATED_PREVIEW_BYTES.saturating_sub(buf.len());
        if remain > 0 {
            let mut rest = vec![0u8; remain];
            let n = file.read(&mut rest)?;
            buf.extend_from_slice(&rest[..n]);
        }
        let text = String::from_utf8_lossy(&buf).into_owned();
        let line_count = count_lines(&text);
        return Ok(LoadedFile {
            rel_path: clean_rel,
            abs_path,
            name,
            ext,
            size_bytes,
            mtime_ms,
            kind: FilePreviewKind::TooLargeText,
            text_content: Some(text),
            truncated: true,
            line_count,
        });
    }

    // 正常文本全量读取
    let mut bytes = sniff;
    file.read_to_end(&mut bytes)?;
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let line_count = count_lines(&text);
    let kind = match ext.as_deref() {
        Some("md" | "markdown" | "mdx") => FilePreviewKind::Markdown,
        Some("csv" | "tsv") => FilePreviewKind::CsvTable,
        _ => FilePreviewKind::CodeOrText,
    };

    Ok(LoadedFile {
        rel_path: clean_rel,
        abs_path,
        name,
        ext,
        size_bytes,
        mtime_ms,
        kind,
        text_content: Some(text),
        truncated: false,
        line_count,
    })
}

pub fn format_file_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.2} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

fn count_lines(text: &str) -> usize {
    if text.is_empty() {
        0
    } else {
        text.lines().count().max(1)
    }
}

fn is_image_ext(ext: Option<&str>) -> bool {
    matches!(
        ext,
        Some("png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "ico" | "svg")
    )
}

fn is_known_binary_ext(ext: Option<&str>) -> bool {
    matches!(
        ext,
        Some(
            "exe"
                | "dll"
                | "pdb"
                | "lib"
                | "so"
                | "dylib"
                | "zip"
                | "7z"
                | "rar"
                | "gz"
                | "tar"
                | "pdf"
                | "mp4"
                | "mp3"
                | "wav"
                | "ogg"
                | "woff"
                | "woff2"
                | "ttf"
                | "otf"
                | "sqlite"
                | "db"
                | "bin"
                | "wasm"
        )
    )
}

/// 默认文件预览/高亮缓存容量上限（超出自动淘汰最久未使用条目，防止内存无限增长）
pub const MAX_PREVIEW_CACHE_ENTRIES: usize = 64;

/// 有界 LRU 缓存：用于文件预览、语法高亮与项目摘要等高频热点数据，保证长期运行内存平稳。
#[derive(Debug, Clone)]
pub struct BoundedLruCache<K, V> {
    capacity: usize,
    entries: Vec<(K, V)>,
}

impl<K: PartialEq, V> BoundedLruCache<K, V> {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(1),
            entries: Vec::new(),
        }
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn get(&mut self, key: &K) -> Option<&V> {
        let pos = self.entries.iter().position(|(k, _)| k == key)?;
        let item = self.entries.remove(pos);
        self.entries.push(item);
        self.entries.last().map(|(_, v)| v)
    }

    pub fn insert(&mut self, key: K, value: V) {
        if let Some(pos) = self.entries.iter().position(|(k, _)| k == &key) {
            self.entries.remove(pos);
        } else if self.entries.len() >= self.capacity {
            self.entries.remove(0);
        }
        self.entries.push((key, value));
    }

    pub fn remove(&mut self, key: &K) -> Option<V> {
        let pos = self.entries.iter().position(|(k, _)| k == key)?;
        Some(self.entries.remove(pos).1)
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn classifies_binary_large_text_markdown_csv_image_and_code() {
        let tmp = TempDir::new().unwrap();
        fs::write(tmp.path().join("bin.dat"), [0x7F, b'E', b'L', b'F', 0x00, 0x01]).unwrap();
        fs::write(tmp.path().join("doc.md"), "# 标题\n正文").unwrap();
        fs::write(tmp.path().join("data.csv"), "a,b\n1,2\n").unwrap();
        fs::write(tmp.path().join("pic.png"), [0x89, b'P', b'N', b'G']).unwrap();
        fs::write(tmp.path().join("main.rs"), "fn main() {}\n").unwrap();

        // 构造超过 2 MiB 的大文本
        let big = "hello world line 1234567890\n".repeat(90_000);
        assert!(big.len() as u64 > MAX_FULL_TEXT_BYTES);
        fs::write(tmp.path().join("huge.log"), &big).unwrap();

        let f_bin = load_file_for_preview(tmp.path(), "bin.dat").unwrap();
        assert_eq!(f_bin.kind, FilePreviewKind::Binary);
        assert!(f_bin.text_content.is_none());

        let f_md = load_file_for_preview(tmp.path(), "doc.md").unwrap();
        assert_eq!(f_md.kind, FilePreviewKind::Markdown);
        assert_eq!(f_md.line_count, 2);

        let f_csv = load_file_for_preview(tmp.path(), "data.csv").unwrap();
        assert_eq!(f_csv.kind, FilePreviewKind::CsvTable);

        let f_img = load_file_for_preview(tmp.path(), "pic.png").unwrap();
        assert_eq!(f_img.kind, FilePreviewKind::Image);

        let f_rs = load_file_for_preview(tmp.path(), "main.rs").unwrap();
        assert_eq!(f_rs.kind, FilePreviewKind::CodeOrText);

        let f_big = load_file_for_preview(tmp.path(), "huge.log").unwrap();
        assert_eq!(f_big.kind, FilePreviewKind::TooLargeText);
        assert!(f_big.truncated);
        assert!(f_big.text_content.as_ref().unwrap().len() <= TRUNCATED_PREVIEW_BYTES + 16);
    }
}
