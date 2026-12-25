//! 文件管理与多格式预览纯 Rust 业务服务层：
//! 封装懒加载目录树、Git 文件/目录角标、多格式安全预览读取、mtime 防覆盖保存、
//! 新建/重命名/资源管理器定位、文件名模糊搜索、并发全文内容搜索与代码落点解析。
//! 零界面框架耦合，统一 camelCase 纯 JSON 契约。

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};

use crate::files::{
    ContentSearchOptions, DEFAULT_MAX_CONTENT_MATCHES, FilePreviewKind, ProjectFileIndex,
    SaveOutcome, assert_inside_root, create_workspace_entry, fuzzy_search_files, list_directory,
    load_file_for_preview, open_in_explorer, open_in_terminal, parse_code_location_ref,
    rename_workspace_entry, reveal_in_explorer, save_file_with_mtime_check,
    search_workspace_content, to_rel_posix_path,
};
use crate::model::path_compare_key;
use crate::navigation::{NavigationTarget, resolve_steps_target_from_rel_path};
use crate::service::cache_hub::{
    invalidate_repo_files_caches, load_files_git_badges_cached, load_steps_doc_cached,
};
use crate::service::steps::{encode_base64, image_mime_for_ext};
use crate::storage::compute_steps_fingerprint;

const MAX_INLINE_IMAGE_BYTES: u64 = 8 * 1024 * 1024;
const INDEX_CACHE_TTL: Duration = Duration::from_secs(15);

static FILE_INDEX_CACHE: OnceLock<Mutex<HashMap<String, (Instant, ProjectFileIndex)>>> =
    OnceLock::new();

fn index_cache() -> &'static Mutex<HashMap<String, (Instant, ProjectFileIndex)>> {
    FILE_INDEX_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// 获取或构建项目文件名内存索引（15 秒轻量缓存，新建/重命名时自动失效）
pub(crate) fn get_or_build_file_index(root: &Path) -> Result<ProjectFileIndex> {
    let key = path_compare_key(&root.to_string_lossy());
    if let Ok(guard) = index_cache().lock()
        && let Some((ts, idx)) = guard.get(&key)
        && ts.elapsed() < INDEX_CACHE_TTL
    {
        return Ok(idx.clone());
    }
    let built = ProjectFileIndex::build(root, None)?;
    if let Ok(mut guard) = index_cache().lock() {
        if guard.len() > 24 {
            guard.clear();
        }
        guard.insert(key, (Instant::now(), built.clone()));
    }
    Ok(built)
}

pub(crate) fn invalidate_file_index_cache(root: &Path) {
    let key = path_compare_key(&root.to_string_lossy());
    if let Ok(mut guard) = index_cache().lock() {
        guard.remove(&key);
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilesListDirReq {
    pub repo_path: String,
    #[serde(default)]
    pub rel_dir: String,
    #[serde(default)]
    pub show_hidden: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilesEntryDto {
    pub name: String,
    pub rel_path: String,
    pub is_dir: bool,
    pub size_bytes: u64,
    pub is_hidden: bool,
    pub ext: Option<String>,
    pub git_badge: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilesListDirDto {
    pub rel_dir: String,
    pub entries: Vec<FilesEntryDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilesGitBadgesDto {
    pub is_repo: bool,
    pub files: HashMap<String, String>,
    pub dirs: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilesReadReq {
    pub repo_path: String,
    pub rel_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilesReadDto {
    pub rel_path: String,
    pub abs_path: String,
    pub name: String,
    pub ext: Option<String>,
    pub language: String,
    pub size_bytes: u64,
    pub mtime_ms: i64,
    pub kind: String,
    pub kind_label: String,
    pub content: Option<String>,
    pub image_data_url: Option<String>,
    pub delimiter: Option<String>,
    pub truncated: bool,
    pub line_count: usize,
    pub steps_back_target: Option<NavigationTarget>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilesSaveReq {
    pub repo_path: String,
    pub rel_path: String,
    pub content: String,
    #[serde(default)]
    pub expected_mtime_ms: i64,
    #[serde(default)]
    pub force_overwrite: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilesSaveOutcomeDto {
    pub status: String,
    pub new_mtime_ms: Option<i64>,
    pub disk_mtime_ms: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilesCreateReq {
    pub repo_path: String,
    #[serde(default)]
    pub parent_rel_dir: String,
    pub name: String,
    #[serde(default)]
    pub is_dir: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilesRenameReq {
    pub repo_path: String,
    pub rel_path: String,
    pub new_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilesPathReq {
    pub repo_path: String,
    pub rel_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilesFuzzySearchReq {
    pub repo_path: String,
    #[serde(default)]
    pub query: String,
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilesFuzzyMatchDto {
    pub rel_path: String,
    pub file_name: String,
    pub score: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilesFuzzySearchDto {
    pub matches: Vec<FilesFuzzyMatchDto>,
    pub total_indexed: usize,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilesContentSearchReq {
    pub repo_path: String,
    pub query: String,
    #[serde(default)]
    pub case_sensitive: bool,
    #[serde(default)]
    pub use_regex: bool,
    pub max_matches: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilesContentMatchLineDto {
    pub line_number: usize,
    pub col_start: usize,
    pub before: String,
    pub matched: String,
    pub after: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilesContentMatchFileDto {
    pub rel_path: String,
    pub file_name: String,
    pub matches: Vec<FilesContentMatchLineDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilesContentSearchDto {
    pub files: Vec<FilesContentMatchFileDto>,
    pub total_matches: usize,
    pub scanned_files: usize,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilesResolveLocationReq {
    pub repo_path: String,
    pub raw_ref: String,
    pub base_rel_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilesResolvedLocationDto {
    pub rel_path: String,
    pub line: Option<usize>,
}

/// 懒加载单层目录并附带该层条目的 Git 状态角标。
pub fn files_list_dir(req: &FilesListDirReq) -> Result<FilesListDirDto> {
    let root = Path::new(req.repo_path.trim());
    if !root.is_dir() {
        bail!("项目目录不存在或不可访问：{}", req.repo_path);
    }
    let nodes = list_directory(root, &req.rel_dir, req.show_hidden)?;
    let badges = load_files_git_badges_cached(root, false, None);

    let entries = nodes
        .into_iter()
        .map(|n| {
            let git_badge = badges
                .status_for(&n.rel_path, n.is_dir)
                .map(|s| s.badge_char().to_string());
            FilesEntryDto {
                name: n.name,
                rel_path: n.rel_path,
                is_dir: n.is_dir,
                size_bytes: n.size_bytes,
                is_hidden: n.is_hidden,
                ext: n.ext,
                git_badge,
            }
        })
        .collect();

    Ok(FilesListDirDto {
        rel_dir: req.rel_dir.trim().replace('\\', "/"),
        entries,
    })
}

/// 采集整个项目的目录树 Git 状态角标（含祖先目录冒泡映射）。
pub fn files_get_git_badges(repo_path: &str) -> Result<FilesGitBadgesDto> {
    let root = Path::new(repo_path.trim());
    if !root.is_dir() {
        bail!("项目目录不存在或不可访问：{repo_path}");
    }
    let map = load_files_git_badges_cached(root, false, None);
    let files = map
        .file_statuses
        .into_iter()
        .map(|(k, v)| (k, v.badge_char().to_string()))
        .collect();
    let dirs = map
        .dir_statuses
        .into_iter()
        .map(|(k, v)| (k, v.badge_char().to_string()))
        .collect();
    Ok(FilesGitBadgesDto {
        is_repo: map.is_repo,
        files,
        dirs,
    })
}

/// 安全加载文件预览载荷（代码/Markdown/CSV/图片/超大截断/二进制），并在位于 `.agents/steps/` 时自动生成回跳步骤看板目标。
pub fn files_read_file(req: &FilesReadReq) -> Result<FilesReadDto> {
    let root = Path::new(req.repo_path.trim());
    if !root.is_dir() {
        bail!("项目目录不存在或不可访问：{}", req.repo_path);
    }
    let loaded = load_file_for_preview(root, &req.rel_path)?;

    let mut content = loaded.text_content.clone();
    let mut image_data_url = None;
    let mut line_count = loaded.line_count;

    if loaded.kind == FilePreviewKind::Image && loaded.size_bytes <= MAX_INLINE_IMAGE_BYTES {
        let ext = loaded.ext.as_deref().unwrap_or("");
        if let Some(mime) = image_mime_for_ext(ext)
            && let Ok(bytes) = fs::read(&loaded.abs_path)
        {
            image_data_url = Some(format!("data:{mime};base64,{}", encode_base64(&bytes)));
            if ext == "svg" {
                let text = String::from_utf8_lossy(&bytes).into_owned();
                line_count = if text.is_empty() {
                    0
                } else {
                    text.lines().count().max(1)
                };
                content = Some(text);
            }
        }
    }

    let kind = match loaded.kind {
        FilePreviewKind::CodeOrText => "code",
        FilePreviewKind::Markdown => "markdown",
        FilePreviewKind::CsvTable => "csv",
        FilePreviewKind::Image => "image",
        FilePreviewKind::Binary => "binary",
        FilePreviewKind::TooLargeText => "too_large",
    };

    let delimiter = if loaded.kind == FilePreviewKind::CsvTable {
        if loaded.ext.as_deref() == Some("tsv") {
            Some("\t".to_string())
        } else {
            Some(",".to_string())
        }
    } else {
        None
    };

    let steps_back_target = if loaded.rel_path.starts_with(".agents/steps/") {
        let steps_fp = compute_steps_fingerprint(root);
        let (ws, _) = load_steps_doc_cached(root, &steps_fp, false, None);
        resolve_steps_target_from_rel_path(req.repo_path.trim(), &loaded.rel_path, &ws)
    } else {
        None
    };

    let language = detect_highlight_lang(loaded.ext.as_deref(), &loaded.name).to_string();

    Ok(FilesReadDto {
        rel_path: loaded.rel_path,
        abs_path: loaded.abs_path.to_string_lossy().to_string(),
        name: loaded.name,
        ext: loaded.ext,
        language,
        size_bytes: loaded.size_bytes,
        mtime_ms: loaded.mtime_ms,
        kind: kind.to_string(),
        kind_label: loaded.kind.label().to_string(),
        content,
        image_data_url,
        delimiter,
        truncated: loaded.truncated,
        line_count,
        steps_back_target,
    })
}

/// 带 mtime 防覆盖检查的原子保存。
pub fn files_save_file(req: &FilesSaveReq) -> Result<FilesSaveOutcomeDto> {
    let root = Path::new(req.repo_path.trim());
    if !root.is_dir() {
        bail!("项目目录不存在或不可访问：{}", req.repo_path);
    }
    match save_file_with_mtime_check(
        root,
        &req.rel_path,
        &req.content,
        req.expected_mtime_ms,
        req.force_overwrite,
    )? {
        SaveOutcome::Saved { new_mtime_ms } => {
            invalidate_repo_files_caches(&req.repo_path, Some(&req.rel_path), None);
            Ok(FilesSaveOutcomeDto {
                status: "saved".to_string(),
                new_mtime_ms: Some(new_mtime_ms),
                disk_mtime_ms: None,
            })
        }
        SaveOutcome::Conflict { disk_mtime_ms } => Ok(FilesSaveOutcomeDto {
            status: "conflict".to_string(),
            new_mtime_ms: None,
            disk_mtime_ms: Some(disk_mtime_ms),
        }),
    }
}

/// 在项目内新建空白文件或空文件夹。
pub fn files_create_entry(req: &FilesCreateReq) -> Result<FilesEntryDto> {
    let root = Path::new(req.repo_path.trim());
    if !root.is_dir() {
        bail!("项目目录不存在或不可访问：{}", req.repo_path);
    }
    let created = create_workspace_entry(root, &req.parent_rel_dir, &req.name, req.is_dir)?;
    invalidate_file_index_cache(root);
    let created_rel = to_rel_posix_path(root, &created).ok();
    invalidate_repo_files_caches(&req.repo_path, created_rel.as_deref(), None);
    entry_dto_from_abs(root, &created, req.is_dir)
}

/// 同级目录内安全重命名文件或文件夹。
pub fn files_rename_entry(req: &FilesRenameReq) -> Result<FilesEntryDto> {
    let root = Path::new(req.repo_path.trim());
    if !root.is_dir() {
        bail!("项目目录不存在或不可访问：{}", req.repo_path);
    }
    let renamed = rename_workspace_entry(root, &req.rel_path, &req.new_name)?;
    invalidate_file_index_cache(root);
    invalidate_repo_files_caches(&req.repo_path, Some(&req.rel_path), None);
    let is_dir = renamed.is_dir();
    entry_dto_from_abs(root, &renamed, is_dir)
}

/// 在操作系统文件管理器中直接打开目录（若传入文件则定位选中）
pub fn files_open_in_explorer(req: &FilesPathReq) -> Result<()> {
    let root = Path::new(req.repo_path.trim());
    if !root.is_dir() {
        bail!("项目目录不存在或不可访问：{}", req.repo_path);
    }
    let abs = assert_inside_root(root, &req.rel_path)?;
    open_in_explorer(&abs)
}

/// 在操作系统文件管理器中定位并选中指定文件或目录。
pub fn files_reveal_in_explorer(req: &FilesPathReq) -> Result<()> {
    let root = Path::new(req.repo_path.trim());
    if !root.is_dir() {
        bail!("项目目录不存在或不可访问：{}", req.repo_path);
    }
    let abs = assert_inside_root(root, &req.rel_path)?;
    reveal_in_explorer(&abs)
}

/// 在系统终端中打开指定项目目录或文件所在目录。
pub fn files_open_in_terminal(req: &FilesPathReq) -> Result<()> {
    let root = Path::new(req.repo_path.trim());
    if !root.is_dir() {
        bail!("项目目录不存在或不可访问：{}", req.repo_path);
    }
    let abs = assert_inside_root(root, &req.rel_path)?;
    open_in_terminal(&abs)
}

/// 全工程文件名模糊检索（`Ctrl+P` 快速定位）。
pub fn files_fuzzy_search(req: &FilesFuzzySearchReq) -> Result<FilesFuzzySearchDto> {
    let root = Path::new(req.repo_path.trim());
    if !root.is_dir() {
        bail!("项目目录不存在或不可访问：{}", req.repo_path);
    }
    let index = get_or_build_file_index(root)?;
    let limit = req.limit.unwrap_or(40).clamp(1, 100);
    let hits = fuzzy_search_files(index.entries(), &req.query, limit);

    Ok(FilesFuzzySearchDto {
        matches: hits
            .into_iter()
            .map(|h| FilesFuzzyMatchDto {
                rel_path: h.rel_path,
                file_name: h.file_name,
                score: h.score,
            })
            .collect(),
        total_indexed: index.len(),
        truncated: index.truncated,
    })
}

/// 全工程并发全文内容搜索（`Ctrl+Shift+F`），按 UTF-8 字节边界精准切分 `before/matched/after`。
pub fn files_content_search(req: &FilesContentSearchReq) -> Result<FilesContentSearchDto> {
    let root = Path::new(req.repo_path.trim());
    if !root.is_dir() {
        bail!("项目目录不存在或不可访问：{}", req.repo_path);
    }
    let q = req.query.trim();
    if q.is_empty() {
        return Ok(FilesContentSearchDto {
            files: Vec::new(),
            total_matches: 0,
            scanned_files: 0,
            truncated: false,
        });
    }

    let index = get_or_build_file_index(root)?;
    let mut opts = ContentSearchOptions::new(q);
    opts.case_sensitive = req.case_sensitive;
    opts.use_regex = req.use_regex;
    opts.max_matches = req
        .max_matches
        .unwrap_or(DEFAULT_MAX_CONTENT_MATCHES)
        .clamp(1, 1000);

    let res = search_workspace_content(root, Some(index.entries()), &opts, None)
        .map_err(|e| anyhow::anyhow!(e.to_string()))?;

    let files = res
        .files
        .into_iter()
        .map(|f| FilesContentMatchFileDto {
            rel_path: f.rel_path,
            file_name: f.file_name,
            matches: f
                .matches
                .into_iter()
                .map(|m| {
                    let s = &m.snippet;
                    let start = m.match_range_in_snippet.start.min(s.len());
                    let end = m.match_range_in_snippet.end.min(s.len()).max(start);
                    let (before, matched, after) =
                        if s.is_char_boundary(start) && s.is_char_boundary(end) {
                            (
                                s[..start].to_string(),
                                s[start..end].to_string(),
                                s[end..].to_string(),
                            )
                        } else {
                            (s.clone(), String::new(), String::new())
                        };
                    FilesContentMatchLineDto {
                        line_number: m.line_number,
                        col_start: m.col_start,
                        before,
                        matched,
                        after,
                    }
                })
                .collect(),
        })
        .collect();

    Ok(FilesContentSearchDto {
        files,
        total_matches: res.total_matches,
        scanned_files: res.scanned_files,
        truncated: res.truncated,
    })
}

/// 解析待修复代码落点或相对链接，返回校验通过的项目内相对路径与可选 1-based 行号。
pub fn files_resolve_code_location(
    req: &FilesResolveLocationReq,
) -> Result<Option<FilesResolvedLocationDto>> {
    let root = Path::new(req.repo_path.trim());
    if !root.is_dir() {
        bail!("项目目录不存在或不可访问：{}", req.repo_path);
    }

    // 1. 优先按项目根解析（例如 `src/lib.rs:42`、`ui/src/App.tsx#L10`）
    if let Some((rel_path, line)) = parse_code_location_ref(&req.raw_ref, root) {
        return Ok(Some(FilesResolvedLocationDto { rel_path, line }));
    }

    // 2. 若提供了基准文档路径，尝试相对于基准文档所在目录解析
    if let Some(base_rel) = req.base_rel_path.as_deref() {
        let base_norm = base_rel.trim().replace('\\', "/");
        if let Some((dir, _)) = base_norm.rsplit_once('/')
            && !dir.is_empty()
        {
            let combined = format!("{dir}/{}", req.raw_ref.trim());
            if let Some((rel_path, line)) = parse_code_location_ref(&combined, root) {
                return Ok(Some(FilesResolvedLocationDto { rel_path, line }));
            }
        }
    }

    Ok(None)
}

fn entry_dto_from_abs(root: &Path, abs: &Path, is_dir: bool) -> Result<FilesEntryDto> {
    let rel_path = to_rel_posix_path(root, abs)?;
    let name = abs
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| rel_path.clone());
    let size_bytes = if is_dir {
        0
    } else {
        fs::metadata(abs).map(|m| m.len()).unwrap_or(0)
    };
    let ext = if is_dir {
        None
    } else {
        Path::new(&name)
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
    };
    Ok(FilesEntryDto {
        is_hidden: name.starts_with('.'),
        name,
        rel_path,
        is_dir,
        size_bytes,
        ext,
        git_badge: None,
    })
}

fn detect_highlight_lang(ext: Option<&str>, name: &str) -> &'static str {
    if name.eq_ignore_ascii_case("Cargo.toml") || name.eq_ignore_ascii_case("Cargo.lock") {
        return "toml";
    }
    match ext.unwrap_or("") {
        "rs" => "rust",
        "ts" | "tsx" | "mts" | "cts" => "typescript",
        "js" | "jsx" | "mjs" | "cjs" => "javascript",
        "json" | "jsonc" => "json",
        "md" | "markdown" | "mdx" => "markdown",
        "toml" | "ini" | "cfg" => "ini",
        "yml" | "yaml" => "yaml",
        "css" | "scss" | "less" => "css",
        "html" | "htm" | "xml" | "svg" => "xml",
        "sh" | "bash" | "zsh" => "bash",
        "ps1" | "psm1" | "psd1" => "powershell",
        "py" | "pyw" => "python",
        "c" | "h" | "cpp" | "cc" | "hpp" | "cxx" => "cpp",
        "sql" => "sql",
        "diff" | "patch" => "diff",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::thread;
    use tempfile::tempdir;

    #[test]
    fn lists_dir_creates_renames_and_blocks_escape() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        let repo_path = root.to_string_lossy().to_string();

        let created_dir = files_create_entry(&FilesCreateReq {
            repo_path: repo_path.clone(),
            parent_rel_dir: String::new(),
            name: "alpha".to_string(),
            is_dir: true,
        })
        .unwrap();
        assert!(created_dir.is_dir);
        assert_eq!(created_dir.rel_path, "alpha");

        let created_file = files_create_entry(&FilesCreateReq {
            repo_path: repo_path.clone(),
            parent_rel_dir: "alpha".to_string(),
            name: "hello.rs".to_string(),
            is_dir: false,
        })
        .unwrap();
        assert_eq!(created_file.rel_path, "alpha/hello.rs");

        let renamed = files_rename_entry(&FilesRenameReq {
            repo_path: repo_path.clone(),
            rel_path: "alpha/hello.rs".to_string(),
            new_name: "world.rs".to_string(),
        })
        .unwrap();
        assert_eq!(renamed.rel_path, "alpha/world.rs");

        let listing = files_list_dir(&FilesListDirReq {
            repo_path: repo_path.clone(),
            rel_dir: "alpha".to_string(),
            show_hidden: false,
        })
        .unwrap();
        assert_eq!(listing.entries.len(), 1);
        assert_eq!(listing.entries[0].name, "world.rs");

        assert!(
            files_list_dir(&FilesListDirReq {
                repo_path,
                rel_dir: "../outside".to_string(),
                show_hidden: false,
            })
            .is_err()
        );
    }

    #[test]
    fn reads_code_markdown_csv_image_binary_and_saves_with_mtime_conflict_guard() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        fs::write(root.join("code.rs"), "fn hi() {}\n").unwrap();
        fs::write(root.join("doc.md"), "# 标题\n").unwrap();
        fs::write(root.join("table.csv"), "a,b\n1,2\n").unwrap();
        fs::write(root.join("icon.svg"), "<svg></svg>").unwrap();
        fs::write(root.join("raw.bin"), [0x00, 0x01, 0x02]).unwrap();
        let repo_path = root.to_string_lossy().to_string();

        let rs = files_read_file(&FilesReadReq {
            repo_path: repo_path.clone(),
            rel_path: "code.rs".to_string(),
        })
        .unwrap();
        assert_eq!(rs.kind, "code");
        assert_eq!(rs.language, "rust");

        let md = files_read_file(&FilesReadReq {
            repo_path: repo_path.clone(),
            rel_path: "doc.md".to_string(),
        })
        .unwrap();
        assert_eq!(md.kind, "markdown");

        let csv = files_read_file(&FilesReadReq {
            repo_path: repo_path.clone(),
            rel_path: "table.csv".to_string(),
        })
        .unwrap();
        assert_eq!(csv.kind, "csv");
        assert_eq!(csv.delimiter.as_deref(), Some(","));

        let svg = files_read_file(&FilesReadReq {
            repo_path: repo_path.clone(),
            rel_path: "icon.svg".to_string(),
        })
        .unwrap();
        assert_eq!(svg.kind, "image");
        assert!(svg.image_data_url.as_deref().is_some_and(|s| s.starts_with("data:image/svg+xml;base64,")));
        assert_eq!(svg.content.as_deref(), Some("<svg></svg>"));

        let bin = files_read_file(&FilesReadReq {
            repo_path: repo_path.clone(),
            rel_path: "raw.bin".to_string(),
        })
        .unwrap();
        assert_eq!(bin.kind, "binary");

        // 正常保存
        let saved = files_save_file(&FilesSaveReq {
            repo_path: repo_path.clone(),
            rel_path: "code.rs".to_string(),
            content: "fn v2() {}\n".to_string(),
            expected_mtime_ms: rs.mtime_ms,
            force_overwrite: false,
        })
        .unwrap();
        assert_eq!(saved.status, "saved");
        let v2_mtime = saved.new_mtime_ms.unwrap();

        // 模拟外部修改触发冲突保护
        thread::sleep(Duration::from_millis(40));
        fs::write(root.join("code.rs"), "fn external() {}\n").unwrap();
        let conflict = files_save_file(&FilesSaveReq {
            repo_path: repo_path.clone(),
            rel_path: "code.rs".to_string(),
            content: "fn local() {}\n".to_string(),
            expected_mtime_ms: v2_mtime,
            force_overwrite: false,
        })
        .unwrap();
        assert_eq!(conflict.status, "conflict");

        let forced = files_save_file(&FilesSaveReq {
            repo_path,
            rel_path: "code.rs".to_string(),
            content: "fn local() {}\n".to_string(),
            expected_mtime_ms: v2_mtime,
            force_overwrite: true,
        })
        .unwrap();
        assert_eq!(forced.status, "saved");
        assert_eq!(fs::read_to_string(root.join("code.rs")).unwrap(), "fn local() {}\n");
    }

    #[test]
    fn fuzzy_and_content_search_handles_chinese_skips_noise_and_keeps_dot_agents() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("target")).unwrap();
        fs::create_dir_all(root.join(".agents/steps")).unwrap();
        fs::write(root.join("target/noise.rs"), "中文关键字不应被搜到\n").unwrap();
        fs::write(
            root.join(".agents/steps/学习目标实现步骤.md"),
            "这里包含中文关键字测试\n",
        )
        .unwrap();
        let repo_path = root.to_string_lossy().to_string();

        let fuzzy = files_fuzzy_search(&FilesFuzzySearchReq {
            repo_path: repo_path.clone(),
            query: "学习目标".to_string(),
            limit: Some(20),
        })
        .unwrap();
        assert_eq!(fuzzy.matches.len(), 1);
        assert_eq!(fuzzy.matches[0].rel_path, ".agents/steps/学习目标实现步骤.md");

        let content = files_content_search(&FilesContentSearchReq {
            repo_path: repo_path.clone(),
            query: "中文关键字".to_string(),
            case_sensitive: false,
            use_regex: false,
            max_matches: Some(50),
        })
        .unwrap();
        assert_eq!(content.files.len(), 1);
        assert_eq!(content.files[0].matches[0].matched, "中文关键字");
        assert_eq!(content.files[0].matches[0].before, "这里包含");
        assert_eq!(content.files[0].matches[0].after, "测试");

        let bad_regex = files_content_search(&FilesContentSearchReq {
            repo_path,
            query: "[unclosed".to_string(),
            case_sensitive: false,
            use_regex: true,
            max_matches: Some(10),
        });
        assert!(bad_regex.is_err());
    }

    #[test]
    fn resolves_code_location_and_steps_back_target() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let repo_path = root.to_string_lossy().to_string();

        let loc = files_resolve_code_location(&FilesResolveLocationReq {
            repo_path: repo_path.clone(),
            raw_ref: "src/lib.rs:12".to_string(),
            base_rel_path: None,
        })
        .unwrap()
        .unwrap();
        assert_eq!(loc.rel_path, "src/lib.rs");
        assert_eq!(loc.line, Some(12));

        let step_doc = files_read_file(&FilesReadReq {
            repo_path,
            rel_path: ".agents/steps/8-Tauri界面重构与插件UI融合/8.4-移植agy-files文件管理与三大专题联动/README.md".to_string(),
        })
        .unwrap();
        assert!(matches!(
            step_doc.steps_back_target,
            Some(NavigationTarget::StepSegment { step_id: 8, .. })
        ));
    }
}
