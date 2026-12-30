//! 开发步骤专题（strict `.agents/steps` + `schema: agy-steps/v1`）核心数据模型。

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// 步骤或分段状态
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum StepStatus {
    #[default]
    Planned,
    InProgress,
    Completed,
    Skipped,
}

impl StepStatus {
    pub fn from_raw(status: &str, status_label: &str) -> Self {
        let s = status.trim().to_ascii_lowercase();
        match s.as_str() {
            "completed" | "done" | "finished" => return Self::Completed,
            "in_progress" | "in-progress" | "active" | "wip" => return Self::InProgress,
            "skipped" | "cancelled" => return Self::Skipped,
            "planned" | "todo" | "pending" => return Self::Planned,
            _ => {}
        }
        let l = status_label.trim();
        if l.contains("收官") || l.contains("已完成") || l.contains('✅') {
            Self::Completed
        } else if l.contains("施工中") || l.contains("进行中") || l.contains('🚧') {
            Self::InProgress
        } else if l.contains("跳过") {
            Self::Skipped
        } else {
            Self::Planned
        }
    }

    pub fn label_cn(self) -> &'static str {
        match self {
            Self::Completed => "已收官",
            Self::InProgress => "施工中",
            Self::Planned => "待开工",
            Self::Skipped => "已跳过",
        }
    }
}

/// 步骤附属文档分类
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StepDocKind {
    /// 施工计划（绝不混入笔记库）
    Plan,
    /// 调研、审计、诊断、分析
    Research,
    /// 验收、压测、测试、报告
    Report,
    /// 设计说明、导读与其他笔记
    Design,
}

impl StepDocKind {
    pub fn label_cn(self) -> &'static str {
        match self {
            Self::Plan => "施工计划",
            Self::Research => "调研分析",
            Self::Report => "验收报告",
            Self::Design => "设计笔记",
        }
    }

    pub fn classify_filename(file_name: &str) -> Self {
        let lower = file_name.to_ascii_lowercase();
        if file_name.contains("施工计划") || lower.contains("plan") {
            Self::Plan
        } else if file_name.contains("调研")
            || file_name.contains("审计")
            || file_name.contains("诊断")
            || file_name.contains("分析")
            || file_name.contains("选型")
            || file_name.contains("对比")
            || file_name.contains("对照")
            || file_name.contains("局限")
            || file_name.contains("侦察")
            || lower.contains("research")
            || lower.contains("audit")
        {
            Self::Research
        } else if file_name.contains("验收")
            || file_name.contains("压测")
            || file_name.contains("报告")
            || file_name.contains("测试")
            || lower.contains("report")
            || lower.contains("bench")
        {
            Self::Report
        } else {
            Self::Design
        }
    }
}

/// 指向某个步骤/分段 Markdown 文档的引用
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepDocRef {
    pub title: String,
    /// 相对于项目根目录的 POSIX 路径（例如 `.agents/steps/1-.../施工计划：....md`）
    pub rel_path: String,
    pub abs_path: PathBuf,
    pub kind: StepDocKind,
    pub step_id: Option<u32>,
    pub segment_id: Option<String>,
}

/// `N.M.K` 小步任务行（从 `## 任务与记录` 表格解析）
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubTaskRow {
    pub id: String,
    pub plan: String,
    pub result: String,
    pub record: String,
}

/// 中步骤 / 分段节点（`N.M`）
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SegmentNode {
    pub id: String,
    pub step_id: u32,
    pub title: String,
    pub dir_name: String,
    pub readme_rel_path: Option<String>,
    pub status: StepStatus,
    pub status_label: String,
    pub summary: String,
    pub result_summary: String,
    pub plan_md: String,
    pub result_md: String,
    pub explicit_plan_doc: Option<String>,
    pub tasks: Vec<SubTaskRow>,
    pub docs: Vec<StepDocRef>,
}

impl SegmentNode {
    pub fn plan_doc(&self) -> Option<&StepDocRef> {
        self.docs.iter().find(|d| d.kind == StepDocKind::Plan)
    }

    pub fn plan_doc_rel_path(&self) -> Option<&str> {
        self.explicit_plan_doc
            .as_deref()
            .or_else(|| self.plan_doc().map(|d| d.rel_path.as_str()))
    }
}

/// 大步骤节点（`N`）
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepNode {
    pub id: u32,
    pub title: String,
    pub milestone: Option<String>,
    pub dir_name: String,
    pub readme_rel_path: Option<String>,
    pub status: StepStatus,
    pub status_label: String,
    pub summary: String,
    pub updated_at: Option<String>,
    pub plan_md: String,
    pub result_md: String,
    pub segments: Vec<SegmentNode>,
    pub docs: Vec<StepDocRef>,
}

impl StepNode {
    pub fn plan_doc(&self) -> Option<&StepDocRef> {
        self.docs.iter().find(|d| d.kind == StepDocKind::Plan)
    }

    pub fn completed_segments(&self) -> usize {
        self.segments
            .iter()
            .filter(|s| s.status == StepStatus::Completed)
            .count()
    }
}

/// 待修复条目状态
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FixStatus {
    Open,
    Partial,
    Closed,
}

impl FixStatus {
    pub fn label_cn(self) -> &'static str {
        match self {
            Self::Open => "未修复",
            Self::Partial => "部分闭环",
            Self::Closed => "已关闭",
        }
    }
}

/// 待修复清单单条缺陷记录
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FixEntry {
    pub id: String,
    pub priority: String,
    pub category: String,
    pub status: FixStatus,
    pub status_label: String,
    pub title_and_symptom: String,
    pub locations: Vec<String>,
    pub conclusion: String,
}

/// 外置拓展需求条目
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtensionEntry {
    pub id: u32,
    pub title: String,
    pub group: String,
    pub status: String,
    pub relations: String,
    pub bullets: Vec<(String, String)>,
    pub ref_ids: Vec<u32>,
}

/// 已转正的外置拓展历史记录
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PromotedExtension {
    pub id: String,
    pub title: String,
    pub promoted_to: String,
    pub date: String,
}

/// 笔记关联的步骤引用（一份笔记可被多个步骤共同引用）
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoteStepRef {
    pub step_id: u32,
    pub step_title: String,
    pub step_completed: bool,
    pub segment_id: Option<String>,
}

/// 分类笔记库条目（绝不包含 `施工计划` 与 `N.M.K-*` 日志）
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoteItem {
    pub title: String,
    pub rel_path: String,
    pub abs_path: PathBuf,
    pub kind: StepDocKind,
    /// 顶层专题名（对 `notes_root` 文档取一级目录名，对步骤内文档取 `步骤 N：...`）
    pub topic_group: String,
    /// 相对笔记根的多级分类目录路径（如 `["02-技术", "引擎"]`），支持任意层级树形展示
    #[serde(default)]
    pub topic_path: Vec<String>,
    /// 是否归属路线图 `notes_root` 独立笔记库（`false` 表示物理位于 `.agents/steps/` 内的步骤附带文档）
    #[serde(default)]
    pub from_notes_root: bool,
    /// 来自所属/最近上级 `README.md` 的显式排序序号（未列在 README 中时为 `None`，按自然序兜底）
    #[serde(default)]
    pub sort_order: Option<u32>,
    pub step_id: Option<u32>,
    pub step_title: Option<String>,
    pub step_completed: bool,
    pub segment_id: Option<String>,
    /// 全部引用该笔记的步骤列表（供「按步骤」视角无遗漏归类）
    #[serde(default)]
    pub step_refs: Vec<NoteStepRef>,
}

/// 完整解析后的单个项目开发步骤工作区数据
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StepsWorkspaceData {
    pub project_root: PathBuf,
    pub has_steps_dir: bool,
    pub steps_dir: Option<PathBuf>,
    pub roadmap_rel_path: Option<String>,
    pub title: String,
    pub subtitle: String,
    pub updated_at: Option<String>,
    pub current_step: Option<u32>,
    pub next_segment: Option<String>,
    pub steps: Vec<StepNode>,
    pub fixes: Vec<FixEntry>,
    pub fixes_rel_path: Option<String>,
    pub extensions: Vec<ExtensionEntry>,
    pub promoted_extensions: Vec<PromotedExtension>,
    pub extensions_rel_path: Option<String>,
    pub notes: Vec<NoteItem>,
    /// 笔记目录各层级附带的 `README.md` 导览路径（key 为 POSIX 分类路径，`.` 表示笔记根总导航）
    #[serde(default)]
    pub note_folder_readmes: BTreeMap<String, String>,
    /// 笔记目录各层级的显式排序权重（从父/上级 `README.md` 链接出现顺序提取，key 为 POSIX 分类路径）
    #[serde(default)]
    pub note_folder_orders: BTreeMap<String, u32>,
    pub signature: u64,
}

impl StepsWorkspaceData {
    pub fn total_segments(&self) -> usize {
        self.steps.iter().map(|s| s.segments.len()).sum()
    }

    pub fn completed_segments(&self) -> usize {
        self.steps.iter().map(StepNode::completed_segments).sum()
    }

    pub fn total_subtasks(&self) -> usize {
        self.steps
            .iter()
            .flat_map(|s| &s.segments)
            .map(|seg| seg.tasks.len())
            .sum()
    }

    pub fn open_fixes_count(&self) -> usize {
        self.fixes
            .iter()
            .filter(|f| f.status == FixStatus::Open)
            .count()
    }

    pub fn progress_ratio(&self) -> f32 {
        let total = self.total_segments();
        if total == 0 {
            0.0
        } else {
            self.completed_segments() as f32 / total as f32
        }
    }

    /// 定位「下一步推进」目标 `(step_id, segment_id, segment_title, summary)`
    pub fn resolve_next_target(&self) -> Option<(u32, String, String, String)> {
        if let Some(target_id) = self.next_segment.as_deref() {
            for step in &self.steps {
                if let Some(seg) = step.segments.iter().find(|s| s.id == target_id) {
                    return Some((step.id, seg.id.clone(), seg.title.clone(), seg.summary.clone()));
                }
            }
        }
        for step in &self.steps {
            if let Some(seg) = step
                .segments
                .iter()
                .find(|s| s.status != StepStatus::Completed && s.status != StepStatus::Skipped)
            {
                return Some((step.id, seg.id.clone(), seg.title.clone(), seg.summary.clone()));
            }
        }
        None
    }
}
