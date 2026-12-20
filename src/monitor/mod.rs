//! 多项目并发轻量监控与目录变化监听模块（1.1.3 落地完整探测与防抖监听）。

use std::path::Path;

use crate::model::{GitSummary, ProjectSummary, StepsSummary};

/// 最小监控引擎占位（1.1.3 接入并发池、Git 探测、严格 `.agents/steps` 探测与防抖监听）
#[derive(Debug, Default)]
pub struct MonitorEngine;

impl MonitorEngine {
    pub fn new() -> Self {
        Self
    }

    pub fn probe_placeholder(&self, path: &Path) -> ProjectSummary {
        ProjectSummary {
            path: path.to_string_lossy().to_string(),
            exists: path.exists(),
            git: GitSummary::default(),
            steps: StepsSummary {
                has_steps_dir: path.join(".agents").join("steps").is_dir(),
                ..Default::default()
            },
            collected_at_ms: chrono::Utc::now().timestamp_millis(),
        }
    }
}
