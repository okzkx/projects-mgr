//! 跨项目轻量监控摘要模型：聚合 Git 摘要、严格 `.agents/steps` 摘要与综合健康度判定。

use serde::{Deserialize, Serialize};

/// 单个项目的轻量 Git 状态摘要
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitSummary {
    pub is_repo: bool,
    pub branch: Option<String>,
    pub detached_head: bool,
    pub upstream: Option<String>,
    #[serde(default)]
    pub has_remote: bool,
    pub ahead: usize,
    pub behind: usize,
    pub staged: usize,
    pub unstaged: usize,
    pub untracked: usize,
    pub conflicts: usize,
    /// 当前 HEAD 最新一次 Git 提交的 Unix 时间戳（秒；空仓库或非 Git 目录为 None）
    #[serde(default)]
    pub last_commit_at: Option<i64>,
    pub error: Option<String>,
}

impl GitSummary {
    pub fn total_dirty(&self) -> usize {
        self.staged + self.unstaged + self.untracked + self.conflicts
    }

    pub fn is_dirty(&self) -> bool {
        self.total_dirty() > 0
    }

    pub fn has_sync_delta(&self) -> bool {
        self.ahead > 0 || self.behind > 0
    }

    /// 仓库已配置远端，但当前本地分支尚未关联上游（从未推送发布）
    pub fn is_unpublished_branch(&self) -> bool {
        self.is_repo
            && self.has_remote
            && self.upstream.is_none()
            && !self.detached_head
            && self.branch.as_deref().is_some_and(|b| !b.is_empty())
    }

    /// 存在待推送/待拉取提交，或当前分支有远端但尚未发布
    pub fn needs_remote_sync(&self) -> bool {
        self.has_sync_delta() || self.is_unpublished_branch()
    }

    /// 工作区干净且当前分支已关联上游、与远端完全保持最新
    pub fn is_synced_with_remote(&self) -> bool {
        self.is_repo
            && self.upstream.is_some()
            && self.ahead == 0
            && self.behind == 0
            && !self.is_dirty()
    }

    pub fn display_branch(&self) -> String {
        if let Some(branch) = self.branch.as_deref().filter(|b| !b.is_empty()) {
            if self.detached_head {
                format!("游离@{branch}")
            } else {
                branch.to_string()
            }
        } else if self.detached_head {
            "游离 HEAD".to_string()
        } else {
            "未知分支".to_string()
        }
    }
}

/// 单个项目的轻量 `.agents/steps` 开发步骤摘要
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepsSummary {
    pub has_steps_dir: bool,
    pub roadmap_title: Option<String>,
    pub current_step: Option<u32>,
    #[serde(default)]
    pub current_step_title: Option<String>,
    pub next_segment: Option<String>,
    #[serde(default)]
    pub next_segment_title: Option<String>,
    pub total_steps: usize,
    pub completed_steps: usize,
    #[serde(default)]
    pub in_progress_steps: usize,
    pub total_segments: usize,
    pub completed_segments: usize,
    #[serde(default)]
    pub in_progress_segments: usize,
    pub open_fixes: usize,
    pub error: Option<String>,
}

impl StepsSummary {
    pub fn progress_ratio(&self) -> f32 {
        if self.total_segments > 0 {
            (self.completed_segments as f32 / self.total_segments as f32).clamp(0.0, 1.0)
        } else if self.total_steps > 0 {
            (self.completed_steps as f32 / self.total_steps as f32).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    pub fn is_in_progress(&self) -> bool {
        self.has_steps_dir
            && (self.in_progress_steps > 0
                || self.in_progress_segments > 0
                || self.next_segment.as_deref().is_some_and(|s| !s.is_empty())
                || (self.total_segments > 0 && self.completed_segments < self.total_segments))
    }
}

/// 项目整体健康状态分级
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectHealth {
    MissingPath,
    Conflict,
    Dirty,
    ActiveSteps,
    Healthy,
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

impl ProjectSummary {
    pub fn health(&self) -> ProjectHealth {
        if !self.exists {
            ProjectHealth::MissingPath
        } else if self.git.conflicts > 0 {
            ProjectHealth::Conflict
        } else if self.git.is_dirty() {
            ProjectHealth::Dirty
        } else if self.steps.is_in_progress() {
            ProjectHealth::ActiveSteps
        } else {
            ProjectHealth::Healthy
        }
    }
}
