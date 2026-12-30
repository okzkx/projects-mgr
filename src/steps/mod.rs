//! 开发步骤专题后端引擎：严格只认 `<项目根>/.agents/steps` 的 `agy-steps/v1` 解析器、登记处/笔记扫描与目录指纹签名。

pub mod extensions;
pub mod fixes;
pub mod frontmatter;
pub mod model;
pub mod notes;
pub mod parser;
pub mod state;

use std::path::Path;

pub use extensions::{parse_extensions_file, parse_extensions_markdown};
pub use fixes::{extract_backtick_paths, parse_fixes_file, parse_fixes_markdown};
pub use model::{
    ExtensionEntry, FixEntry, FixStatus, NoteItem, NoteStepRef, PromotedExtension, SegmentNode,
    StepDocKind, StepDocRef, StepNode, StepStatus, StepsWorkspaceData, SubTaskRow,
};
pub use notes::{
    CategorizedNotesBundle, NoteGroupMode, collect_categorized_notes,
    collect_categorized_notes_bundle, collect_categorized_notes_with_readmes, group_notes,
};
pub use parser::parse_steps_workspace_core;
pub use state::{StepsFilterMode, StepsSubTab, StepsWorkspaceState};

/// 完整解析项目根下的 `.agents/steps` 并附加确定性 SHA-256 目录指纹签名（供监听与跨宿主缓存校验）。
pub fn parse_steps_workspace(project_root: &Path) -> StepsWorkspaceData {
    let mut data = parse_steps_workspace_core(project_root);
    if let Some(ref steps_dir) = data.steps_dir {
        data.signature = compute_steps_dir_signature(steps_dir);
    }
    data
}

/// 计算 `.agents/steps` 目录的确定性 SHA-256 签名（跨进程/跨编译版本稳定，跳过 `_assets`/`.git`）。
pub fn compute_steps_dir_signature(steps_dir: &Path) -> u64 {
    crate::storage::compute_steps_dir_sha256_u64(steps_dir)
}
