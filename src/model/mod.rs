//! 核心领域模型定义：专题枚举、项目清册条目与跨项目轻量状态摘要。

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

/// 单个被监控项目的基础清册条目（1.1.2 扩展完整规范化与操作方法）
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectEntry {
    pub path: String,
    pub name: String,
    pub pinned: bool,
    pub added_at: i64,
    pub last_opened: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// 单个项目的轻量 Git 状态摘要
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitSummary {
    pub is_repo: bool,
    pub branch: Option<String>,
    pub detached_head: bool,
    pub upstream: Option<String>,
    pub ahead: usize,
    pub behind: usize,
    pub staged: usize,
    pub unstaged: usize,
    pub untracked: usize,
    pub conflicts: usize,
    pub error: Option<String>,
}

/// 单个项目的轻量 `.agents/steps` 开发步骤摘要
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepsSummary {
    pub has_steps_dir: bool,
    pub roadmap_title: Option<String>,
    pub current_step: Option<u32>,
    pub next_segment: Option<String>,
    pub total_steps: usize,
    pub completed_steps: usize,
    pub total_segments: usize,
    pub completed_segments: usize,
    pub open_fixes: usize,
    pub error: Option<String>,
}

/// 单个项目的综合轻量监控摘要
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectSummary {
    pub path: String,
    pub exists: bool,
    pub git: GitSummary,
    pub steps: StepsSummary,
    pub collected_at_ms: i64,
}
