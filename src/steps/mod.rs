//! 开发步骤专题后端引擎：严格只认 `<项目根>/.agents/steps` 的 `agy-steps/v1` 解析器、登记处/笔记扫描与目录指纹签名。

pub mod extensions;
pub mod fixes;
pub mod frontmatter;
pub mod model;
pub mod notes;
pub mod parser;

pub use extensions::{parse_extensions_file, parse_extensions_markdown};
pub use fixes::{extract_backtick_paths, parse_fixes_file, parse_fixes_markdown};
pub use model::{
    ExtensionEntry, FixEntry, FixStatus, NoteItem, PromotedExtension, SegmentNode, StepDocKind,
    StepDocRef, StepNode, StepStatus, StepsWorkspaceData, SubTaskRow,
};
pub use notes::{NoteGroupMode, collect_categorized_notes, group_notes};
pub use parser::parse_steps_workspace_core;
