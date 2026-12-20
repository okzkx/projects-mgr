//! 开发步骤专题后端引擎：严格只认 `<项目根>/.agents/steps` 的 `agy-steps/v1` 解析器与目录指纹签名。

pub mod frontmatter;
pub mod model;
pub mod parser;

pub use model::{
    ExtensionEntry, FixEntry, FixStatus, NoteItem, PromotedExtension, SegmentNode, StepDocKind,
    StepDocRef, StepNode, StepStatus, StepsWorkspaceData, SubTaskRow,
};
pub use parser::parse_steps_workspace_core;
