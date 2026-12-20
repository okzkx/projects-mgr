//! 核心领域模型定义：专题枚举、项目清册条目与跨项目轻量状态摘要。

pub mod project;
pub mod summary;

pub use project::{
    ProjectEntry, RegistryState, RemovedProjectSnapshot, ScannedProjectCandidate,
    compute_parent_hints, normalize_project_path, path_compare_key, project_name_from_path,
};
pub use summary::{GitSummary, ProjectHealth, ProjectSummary, StepsSummary};

use serde::{Deserialize, Serialize};

/// 中部工作区三大核心专题
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActiveTopic {
    #[default]
    Steps,
    Git,
    Files,
}

impl ActiveTopic {
    pub fn label(self) -> &'static str {
        match self {
            Self::Steps => "开发步骤",
            Self::Git => "Git 管理",
            Self::Files => "文件与预览",
        }
    }

    pub fn from_cli_arg(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "steps" | "step" | "roadmap" => Some(Self::Steps),
            "git" | "changes" | "history" => Some(Self::Git),
            "files" | "file" | "preview" => Some(Self::Files),
            _ => None,
        }
    }
}
