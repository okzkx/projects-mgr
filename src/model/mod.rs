//! 核心领域模型定义：专题枚举、项目清册条目、监控摘要与侧栏筛选排序模型。

pub mod project;
pub mod shortcuts;
pub mod sidebar_filter;
pub mod summary;
pub mod theme;

pub use project::{
    ProjectEntry, RegistryState, RemovedProjectSnapshot, ScannedProjectCandidate,
    compute_parent_hints, normalize_project_path, path_compare_key, project_name_from_path,
};
pub use shortcuts::{SHORTCUT_REGISTRY, ShortcutEntry, shortcut_hint};
pub use sidebar_filter::{
    SidebarFilter, SidebarSort, count_by_filter, filter_and_sort_projects,
};
pub use summary::{GitSummary, ProjectHealth, ProjectSummary, StepsSummary};
pub use theme::{ThemeId, ThemePalette, contrast_ratio, metrics, relative_luminance};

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
