//! 文件管理与多格式预览后端引擎模块：安全目录遍历、Git 角标映射、预览加载、语法高亮与防覆盖保存。

pub mod editor;
pub mod fs_engine;
pub mod git_badges;
pub mod highlight;
pub mod preview;
pub mod search;
pub mod tree_state;

pub use editor::{
    EditableLinesBuffer, InFileMatch, SaveOutcome, find_all_in_lines, save_file_with_mtime_check,
};
pub use fs_engine::{
    DirEntryNode, assert_inside_root, create_workspace_entry, list_directory, open_in_explorer,
    open_in_terminal, open_with_system_default, parse_code_location_ref, rename_workspace_entry,
    resolve_terminal_dir, reveal_in_explorer, to_rel_posix_path, validate_entry_name,
};
pub use git_badges::{
    GitFileBadgeMap, GitFileStatus, collect_git_badge_map, parse_porcelain_v1_badges,
};
pub use highlight::{HighlightSpan, SyntaxLang, TokenKind, build_semantic_spans, tokenize_line};
pub use preview::{
    BINARY_SNIFF_BYTES, BoundedLruCache, FilePreviewKind, LoadedFile, MAX_FULL_TEXT_BYTES,
    MAX_PREVIEW_CACHE_ENTRIES, TRUNCATED_PREVIEW_BYTES, file_mtime_ms, format_file_size,
    load_file_for_preview,
};
pub use search::{
    ContentMatchLine, ContentSearchError, ContentSearchOptions, ContentSearchResult,
    DEFAULT_MAX_CONTENT_MATCHES, FileContentMatches, FuzzyFileMatch, IndexedFileEntry,
    MAX_INDEXED_FILES, ProjectFileIndex, char_indices_to_byte_ranges, fuzzy_search_files,
    is_noise_dir_name, search_workspace_content,
};
pub use tree_state::{FileTreeState, FlatTreeRow, parent_rel_of};
