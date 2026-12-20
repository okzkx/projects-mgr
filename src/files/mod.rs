//! 文件管理与多格式预览后端引擎模块：安全目录遍历、Git 角标映射、预览加载与检索。

pub mod fs_engine;
pub mod git_badges;
pub mod preview;

pub use fs_engine::{
    DirEntryNode, assert_inside_root, create_workspace_entry, list_directory,
    open_with_system_default, rename_workspace_entry, reveal_in_explorer, to_rel_posix_path,
    validate_entry_name,
};
pub use git_badges::{
    GitFileBadgeMap, GitFileStatus, collect_git_badge_map, parse_porcelain_v1_badges,
};
pub use preview::{
    BINARY_SNIFF_BYTES, FilePreviewKind, LoadedFile, MAX_FULL_TEXT_BYTES,
    TRUNCATED_PREVIEW_BYTES, file_mtime_ms, format_file_size, load_file_for_preview,
};
