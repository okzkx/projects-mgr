//! 开发步骤专题纯 Rust 状态模型：子页签、筛选状态、选中步骤与展开分段记忆、内置文档阅读器历史与登记处/笔记库交互状态。

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::git::StepGitTrackerData;
use crate::model::{normalize_project_path, path_compare_key};
use crate::steps::{FixStatus, NoteGroupMode, StepStatus, StepsWorkspaceData};

/// 开发步骤专题四个二级子页签
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepsSubTab {
    #[default]
    Roadmap,
    Fixes,
    Extensions,
    Notes,
}

impl StepsSubTab {
    pub fn from_cli_arg(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "roadmap" | "steps" | "plan" => Some(Self::Roadmap),
            "fixes" | "bugs" => Some(Self::Fixes),
            "extensions" | "ext" => Some(Self::Extensions),
            "notes" | "docs" => Some(Self::Notes),
            _ => None,
        }
    }
}

/// 路线图状态筛选
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepsFilterMode {
    #[default]
    All,
    InProgress,
    Planned,
    Completed,
}

impl StepsFilterMode {
    pub fn label_cn(self) -> &'static str {
        match self {
            Self::All => "全部",
            Self::InProgress => "施工中",
            Self::Planned => "待开工",
            Self::Completed => "已收官",
        }
    }

    pub fn matches(self, status: StepStatus) -> bool {
        match self {
            Self::All => true,
            Self::InProgress => status == StepStatus::InProgress,
            Self::Planned => status == StepStatus::Planned,
            Self::Completed => status == StepStatus::Completed,
        }
    }
}

/// 开发步骤完整状态（外部文件变动静默刷新时严格保留当前浏览与展开状态）
#[derive(Debug, Clone)]
pub struct StepsWorkspaceState {
    pub project_root: Option<String>,
    pub sub_tab: StepsSubTab,
    pub data: StepsWorkspaceData,
    pub loading: bool,
    pub filter_mode: StepsFilterMode,
    pub selected_step_id: Option<u32>,
    pub expanded_segments: HashSet<String>,
    pub show_completed_steps: bool,

    // 内置只读 Markdown 文档阅读器
    pub active_doc_rel: Option<String>,
    pub active_doc_content: Option<String>,
    pub doc_history: Vec<String>,
    pub doc_show_source: bool,
    pub doc_show_toc: bool,

    // 待修复 / 外置拓展 / 笔记库交互态
    pub fixes_status_filter: Option<FixStatus>,
    pub fixes_priority_filter: Option<String>,
    pub fixes_keyword: String,
    pub expanded_fix_ids: HashSet<String>,
    pub highlighted_extension_id: Option<u32>,
    pub show_promoted_extensions: bool,
    pub notes_group_mode: NoteGroupMode,
    pub show_completed_step_notes: bool,

    // 步骤↔Git 双向追踪与高亮
    pub git_tracker: StepGitTrackerData,
    pub highlighted_task_id: Option<String>,
    pub expanded_task_commit_oids: HashSet<String>,
}

impl Default for StepsWorkspaceState {
    fn default() -> Self {
        Self {
            project_root: None,
            sub_tab: StepsSubTab::Roadmap,
            data: StepsWorkspaceData::default(),
            loading: false,
            filter_mode: StepsFilterMode::All,
            selected_step_id: None,
            expanded_segments: HashSet::new(),
            show_completed_steps: false,
            active_doc_rel: None,
            active_doc_content: None,
            doc_history: Vec::new(),
            doc_show_source: false,
            doc_show_toc: true,
            fixes_status_filter: None,
            fixes_priority_filter: None,
            fixes_keyword: String::new(),
            expanded_fix_ids: HashSet::new(),
            highlighted_extension_id: None,
            show_promoted_extensions: false,
            notes_group_mode: NoteGroupMode::ByTopic,
            show_completed_step_notes: false,
            git_tracker: StepGitTrackerData::default(),
            highlighted_task_id: None,
            expanded_task_commit_oids: HashSet::new(),
        }
    }
}

impl StepsWorkspaceState {
    /// 切换项目时重置步骤状态；同一项目刷新保留所有展开与选中位置
    pub fn sync_project(&mut self, project_path: Option<&str>) -> bool {
        let next_norm = project_path
            .map(normalize_project_path)
            .filter(|p| !p.is_empty());
        let same = match (self.project_root.as_deref(), next_norm.as_deref()) {
            (Some(a), Some(b)) => path_compare_key(a) == path_compare_key(b),
            (None, None) => true,
            _ => false,
        };
        if same {
            return false;
        }
        self.project_root = next_norm;
        self.data = StepsWorkspaceData::default();
        self.loading = false;
        self.filter_mode = StepsFilterMode::All;
        self.selected_step_id = None;
        self.expanded_segments.clear();
        self.show_completed_steps = false;
        self.active_doc_rel = None;
        self.active_doc_content = None;
        self.doc_history.clear();
        self.doc_show_source = false;
        self.fixes_status_filter = None;
        self.fixes_priority_filter = None;
        self.fixes_keyword.clear();
        self.expanded_fix_ids.clear();
        self.highlighted_extension_id = None;
        self.git_tracker = StepGitTrackerData::default();
        self.highlighted_task_id = None;
        self.expanded_task_commit_oids.clear();
        true
    }

    /// 重载数据后确保默认选中当前推进中步骤（但不破坏用户已手工选中的步骤）
    pub fn reconcile_selection(&mut self) {
        let valid = self
            .selected_step_id
            .is_some_and(|id| self.data.steps.iter().any(|s| s.id == id));
        if valid {
            return;
        }
        if let Some((step_id, seg_id, _, _)) = self.data.resolve_next_target() {
            self.selected_step_id = Some(step_id);
            self.expanded_segments.insert(seg_id);
        } else if let Some(first) = self.data.steps.first() {
            self.selected_step_id = Some(first.id);
        }
    }

    pub fn toggle_segment_expanded(&mut self, seg_id: &str) {
        if self.expanded_segments.contains(seg_id) {
            self.expanded_segments.remove(seg_id);
        } else {
            self.expanded_segments.insert(seg_id.to_string());
        }
    }

    pub fn toggle_fix_expanded(&mut self, fix_id: &str) {
        if self.expanded_fix_ids.contains(fix_id) {
            self.expanded_fix_ids.remove(fix_id);
        } else {
            self.expanded_fix_ids.insert(fix_id.to_string());
        }
    }
}
