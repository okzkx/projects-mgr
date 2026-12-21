//! 开发步骤专题后端引擎：严格只认 `<项目根>/.agents/steps` 的 `agy-steps/v1` 解析器、登记处/笔记扫描与目录指纹签名。

pub mod extensions;
pub mod fixes;
pub mod frontmatter;
pub mod model;
pub mod notes;
pub mod parser;
pub mod state;

use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::Path;
use std::time::UNIX_EPOCH;

pub use extensions::{parse_extensions_file, parse_extensions_markdown};
pub use fixes::{extract_backtick_paths, parse_fixes_file, parse_fixes_markdown};
pub use model::{
    ExtensionEntry, FixEntry, FixStatus, NoteItem, PromotedExtension, SegmentNode, StepDocKind,
    StepDocRef, StepNode, StepStatus, StepsWorkspaceData, SubTaskRow,
};
pub use notes::{NoteGroupMode, collect_categorized_notes, group_notes};
pub use parser::parse_steps_workspace_core;
pub use state::{StepsFilterMode, StepsSubTab, StepsWorkspaceState};

/// 完整解析项目根下的 `.agents/steps` 并附加目录指纹签名（供监听防抖变更比对）。
pub fn parse_steps_workspace(project_root: &Path) -> StepsWorkspaceData {
    let mut data = parse_steps_workspace_core(project_root);
    if let Some(ref steps_dir) = data.steps_dir {
        data.signature = compute_steps_dir_signature(steps_dir);
    }
    data
}

/// 计算 `.agents/steps` 目录的轻量指纹签名（跳过 `_assets`/`.git`，汇总文件相对路径、体积与修改时间）。
pub fn compute_steps_dir_signature(steps_dir: &Path) -> u64 {
    let mut entries: Vec<(String, u64, u128)> = Vec::new();
    collect_sig_entries(steps_dir, steps_dir, &mut entries);
    entries.sort_by(|a, b| a.0.cmp(&b.0));

    let mut hasher = DefaultHasher::new();
    for item in entries {
        item.hash(&mut hasher);
    }
    hasher.finish()
}

fn collect_sig_entries(root: &Path, dir: &Path, out: &mut Vec<(String, u64, u128)>) {
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name == "_assets" || name == ".git" || name.starts_with('.') {
            continue;
        }
        if path.is_dir() {
            collect_sig_entries(root, &path, out);
            continue;
        }
        if let Ok(meta) = entry.metadata() {
            let rel = path
                .strip_prefix(root)
                .ok()
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .unwrap_or(name);
            let mtime_nanos = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            out.push((rel, meta.len(), mtime_nanos));
        }
    }
}
