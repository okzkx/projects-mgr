//! 只读步骤↔Git 两级分支与 `N.M.K` 小步提交追踪引擎。
//!
//! 严格坚持「文档为主、Git 仅作可选增强」：非 Git 目录或历史不规范的仓库一律平稳返回空追踪信息，绝不报错。

use std::collections::{HashMap, HashSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::git::branches::list_branches;
use crate::git::runner::{is_git_repo, run_git_text};
use crate::steps::StepsWorkspaceData;

/// 合并提交对应的步骤/分段目标
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MergeTarget {
    Step(u32),
    Segment(String),
}

/// 步骤或分段关联的 Git 分支与合入状态
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct StepBranchLink {
    pub branch_name: Option<String>,
    pub is_current: bool,
    pub ahead: usize,
    pub behind: usize,
    pub merged_commit_oid: Option<String>,
    pub merged_short_oid: Option<String>,
    pub merged_subject: Option<String>,
}

/// 单个 `N.M.K` 小步任务对应的 Git 提交记录
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskCommitLink {
    pub oid: String,
    pub short_oid: String,
    pub subject: String,
    pub body: String,
    pub date_short: String,
}

/// Git 提交图谱与详情页上可点击跳回开发步骤的暖色徽章
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CommitStepBadge {
    StepMerge {
        step_id: u32,
    },
    SegmentMerge {
        step_id: u32,
        segment_id: String,
    },
    Task {
        step_id: u32,
        segment_id: String,
        task_id: String,
    },
}

impl CommitStepBadge {
    pub fn label(&self) -> String {
        match self {
            Self::StepMerge { step_id } => format!("步 {step_id}"),
            Self::SegmentMerge { segment_id, .. } => format!("合入 {segment_id}"),
            Self::Task { task_id, .. } => task_id.clone(),
        }
    }

    pub fn step_id(&self) -> u32 {
        match self {
            Self::StepMerge { step_id }
            | Self::SegmentMerge { step_id, .. }
            | Self::Task { step_id, .. } => *step_id,
        }
    }

    pub fn segment_id(&self) -> Option<String> {
        match self {
            Self::StepMerge { .. } => None,
            Self::SegmentMerge { segment_id, .. } | Self::Task { segment_id, .. } => {
                Some(segment_id.clone())
            }
        }
    }

    pub fn task_id(&self) -> Option<String> {
        match self {
            Self::Task { task_id, .. } => Some(task_id.clone()),
            _ => None,
        }
    }
}

/// 单个项目的步骤↔Git 完整关联追踪快照
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StepGitTrackerData {
    pub is_git_repo: bool,
    pub current_branch: Option<String>,
    pub current_step_id: Option<u32>,
    pub current_segment_id: Option<String>,
    pub step_branches: HashMap<u32, StepBranchLink>,
    pub segment_branches: HashMap<String, StepBranchLink>,
    pub task_commits: HashMap<String, Vec<TaskCommitLink>>,
    pub commit_badges: HashMap<String, Vec<CommitStepBadge>>,
}

/// 从分支名提取大步骤号（匹配 `step/<N>`、`step/<N>-*`、`goal/<N>` 等，严格排除 `N.M`）
pub fn extract_step_id_from_branch(
    branch_name: &str,
    valid_steps: Option<&HashSet<u32>>,
) -> Option<(u32, u8)> {
    let raw = branch_name.trim();
    let lower = raw.to_ascii_lowercase();
    let candidates: [(&str, u8, u8); 5] = [
        ("step/", 100, 96),
        ("goal/", 92, 88),
        ("milestone/", 84, 80),
        ("stage/", 84, 80),
        ("phase/", 84, 80),
    ];

    for (prefix, exact_prio, suffix_prio) in candidates {
        if let Some(rest) = lower.strip_prefix(prefix) {
            let digits_end = rest
                .find(|c: char| !c.is_ascii_digit())
                .unwrap_or(rest.len());
            if digits_end == 0 {
                continue;
            }
            let num_str = &rest[..digits_end];
            let tail = &rest[digits_end..];
            // 排除 `step/4.2` 这类分段分支
            if tail.starts_with('.') {
                continue;
            }
            let prio = if tail.is_empty() {
                exact_prio
            } else if tail.starts_with('-') || tail.starts_with('_') {
                suffix_prio
            } else {
                continue;
            };
            if let Ok(step_id) = num_str.parse::<u32>()
                && valid_steps.is_none_or(|set| set.is_empty() || set.contains(&step_id))
            {
                return Some((step_id, prio));
            }
        }
    }
    None
}

/// 从分支名提取分段号（匹配 `step/<N.M>`、`goal/<N.M>` 及带后缀变体，严格排除 `N.M.K`）
pub fn extract_segment_id_from_branch(
    branch_name: &str,
    valid_segs: Option<&HashSet<String>>,
) -> Option<(String, u8)> {
    let lower = branch_name.trim().to_ascii_lowercase();
    let candidates: [(&str, u8, u8); 8] = [
        ("step/", 100, 96),
        ("goal/", 98, 95),
        ("seg/", 92, 90),
        ("segment/", 92, 90),
        ("feat/", 92, 90),
        ("fix/", 92, 90),
        ("task/", 92, 90),
        ("work/", 92, 90),
    ];

    for (prefix, exact_prio, suffix_prio) in candidates {
        if let Some(rest) = lower.strip_prefix(prefix)
            && let Some((seg_id, tail)) = parse_leading_two_part_id(rest)
        {
            if tail.starts_with('.') {
                continue;
            }
            let prio = if tail.is_empty() {
                exact_prio
            } else if tail.starts_with('-') || tail.starts_with('_') || tail.starts_with('/') {
                suffix_prio
            } else {
                continue;
            };
            if valid_segs.is_none_or(|set| set.is_empty() || set.contains(&seg_id)) {
                return Some((seg_id, prio));
            }
        }
    }
    None
}

/// 从提交标题中提取所有 `N.M.K` 小步任务号（优先 Conventional Commit 括号 scope）
pub fn extract_task_ids_from_commit_subject(
    subject: &str,
    valid_segs: Option<&HashSet<String>>,
) -> Vec<String> {
    let text = subject.trim();
    if text.is_empty() {
        return Vec::new();
    }

    // 1. 优先检查 `type(scope): ...` 的 scope 括号内
    if let Some((prefix, _rest)) = split_conventional_prefix(text)
        && let Some(open) = prefix.find('(')
        && let Some(close) = prefix[open + 1..].find(')')
    {
        let scope = &prefix[open + 1..open + 1 + close];
        let scope_ids = scan_three_part_ids(scope, valid_segs);
        if !scope_ids.is_empty() {
            return scope_ids;
        }
    }

    // 2. 回退扫描整行标题里的独立 `N.M.K` 编号
    scan_three_part_ids(text, valid_segs)
}

/// 从合并提交标题或常规分段收官合并标题中识别目标步骤或分段
pub fn extract_merge_target_from_subject(
    subject: &str,
    is_merge_commit: bool,
    valid_steps: Option<&HashSet<u32>>,
    valid_segs: Option<&HashSet<String>>,
) -> Option<MergeTarget> {
    let trimmed = subject.trim();
    if trimmed.is_empty() {
        return None;
    }

    // 1. 标准 Git Merge 消息：`Merge branch 'step/4.2' into step/4` / `Merge branch 'goal/2.1'`
    for quote in ['\'', '"'] {
        if let Some(after_merge) = trimmed.strip_prefix("Merge branch ")
            && let Some(rest) = after_merge.strip_prefix(quote)
            && let Some(end) = rest.find(quote)
        {
            let branch = &rest[..end];
            if let Some((seg_id, _)) = extract_segment_id_from_branch(branch, valid_segs) {
                return Some(MergeTarget::Segment(seg_id));
            }
            if let Some((step_id, _)) = extract_step_id_from_branch(branch, valid_steps) {
                return Some(MergeTarget::Step(step_id));
            }
        }
    }

    // 2. 自定义灯笼合并消息（仅当真实拥有 >=2 个父提交的合并提交才按 scope 认定为收官合入）
    if is_merge_commit
        && let Some((prefix, _)) = split_conventional_prefix(trimmed)
        && let Some(open) = prefix.find('(')
        && let Some(close) = prefix[open + 1..].find(')')
    {
        let scope = prefix[open + 1..open + 1 + close].trim();
        // `feat(step-4): ...` 或 `feat(step/4): ...`
        let lower_scope = scope.to_ascii_lowercase();
        for p in ["step-", "step/", "goal-", "goal/"] {
            if let Some(rest) = lower_scope.strip_prefix(p)
                && let Ok(step_id) = rest.parse::<u32>()
                && valid_steps.is_none_or(|set| set.is_empty() || set.contains(&step_id))
            {
                return Some(MergeTarget::Step(step_id));
            }
        }
        // `feat(4.2): ...`
        if let Some((seg_id, tail)) = parse_leading_two_part_id(scope)
            && tail.is_empty()
            && valid_segs.is_none_or(|set| set.is_empty() || set.contains(&seg_id))
        {
            return Some(MergeTarget::Segment(seg_id));
        }
    }

    None
}

/// 基于只读 Git 查询与已解析的 `.agents/steps` 数据构建完整双向关联索引
pub fn build_step_git_tracker(
    repo_root: &Path,
    steps_data: &StepsWorkspaceData,
) -> StepGitTrackerData {
    let mut tracker = StepGitTrackerData::default();
    if !steps_data.has_steps_dir || !is_git_repo(repo_root) {
        return tracker;
    }
    tracker.is_git_repo = true;

    let valid_steps: HashSet<u32> = steps_data.steps.iter().map(|s| s.id).collect();
    let valid_segs: HashSet<String> = steps_data
        .steps
        .iter()
        .flat_map(|s| s.segments.iter().map(|seg| seg.id.clone()))
        .collect();

    // 1. 扫描本地分支（两级 `step/<N>`、`step/<N.M>` 及兼容 `goal/<N.M>`）
    let mut step_prios: HashMap<u32, u8> = HashMap::new();
    let mut seg_prios: HashMap<String, u8> = HashMap::new();

    if let Ok(branches) = list_branches(repo_root) {
        let default_base = branches
            .iter()
            .find(|b| !b.is_remote && (b.name == "main" || b.name == "master"))
            .map(|b| b.name.clone());

        for br in branches {
            if br.is_remote {
                continue;
            }
            if br.is_current {
                tracker.current_branch = Some(br.name.clone());
                if let Some((seg_id, _)) = extract_segment_id_from_branch(&br.name, Some(&valid_segs))
                {
                    tracker.current_segment_id = Some(seg_id.clone());
                    if let Some(step_id) = seg_id.split('.').next().and_then(|p| p.parse::<u32>().ok())
                    {
                        tracker.current_step_id = Some(step_id);
                    }
                } else if let Some((step_id, _)) =
                    extract_step_id_from_branch(&br.name, Some(&valid_steps))
                {
                    tracker.current_step_id = Some(step_id);
                }
            }

            if let Some((seg_id, prio)) = extract_segment_id_from_branch(&br.name, Some(&valid_segs))
            {
                let cur_prio = seg_prios.get(&seg_id).copied().unwrap_or(0);
                if prio > cur_prio || (prio == cur_prio && br.is_current) {
                    seg_prios.insert(seg_id.clone(), prio);
                    let parent_step_branch = seg_id
                        .split('.')
                        .next()
                        .map(|s| format!("step/{s}"));
                    let (ahead, behind) = parent_step_branch
                        .as_deref()
                        .and_then(|b| rev_list_ahead_behind(repo_root, b, &br.name))
                        .or_else(|| {
                            default_base
                                .as_deref()
                                .and_then(|b| rev_list_ahead_behind(repo_root, b, &br.name))
                        })
                        .unwrap_or((0, 0));
                    tracker.segment_branches.insert(
                        seg_id,
                        StepBranchLink {
                            branch_name: Some(br.name.clone()),
                            is_current: br.is_current,
                            ahead,
                            behind,
                            ..Default::default()
                        },
                    );
                }
            } else if let Some((step_id, prio)) =
                extract_step_id_from_branch(&br.name, Some(&valid_steps))
            {
                let cur_prio = step_prios.get(&step_id).copied().unwrap_or(0);
                if prio > cur_prio || (prio == cur_prio && br.is_current) {
                    step_prios.insert(step_id, prio);
                    let (ahead, behind) = default_base
                        .as_deref()
                        .and_then(|b| rev_list_ahead_behind(repo_root, b, &br.name))
                        .unwrap_or((0, 0));
                    tracker.step_branches.insert(
                        step_id,
                        StepBranchLink {
                            branch_name: Some(br.name.clone()),
                            is_current: br.is_current,
                            ahead,
                            behind,
                            ..Default::default()
                        },
                    );
                }
            }
        }
    }

    // 2. 单次只读 `git log --all -n 400` 扫出所有小步提交与灯笼收官合并提交
    let args = [
        "log",
        "--all",
        "-n",
        "400",
        "--date=short",
        "--pretty=format:%H%x1f%h%x1f%P%x1f%cs%x1f%s%x1f%b%x1e",
    ];
    let Ok(stdout) = run_git_text(repo_root, &args, true) else {
        return tracker;
    };

    for rec in stdout.split('\x1e') {
        let rec = rec.trim();
        if rec.is_empty() {
            continue;
        }
        let mut fields = rec.splitn(6, '\x1f');
        let Some(oid) = fields.next().map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        let short_oid = fields.next().map(str::trim).unwrap_or("").to_string();
        let parents = fields.next().map(str::trim).unwrap_or("");
        let date_short = fields.next().map(str::trim).unwrap_or("").to_string();
        let subject = fields.next().map(str::trim).unwrap_or("").to_string();
        let body = fields.next().map(str::trim).unwrap_or("").to_string();

        let is_merge = parents.split_whitespace().count() >= 2;
        let mut badges: Vec<CommitStepBadge> = Vec::new();

        // 2a. 合并提交映射到步骤或分段
        if let Some(target) = extract_merge_target_from_subject(
            &subject,
            is_merge,
            Some(&valid_steps),
            Some(&valid_segs),
        ) {
            match target {
                MergeTarget::Step(step_id) => {
                    let link = tracker.step_branches.entry(step_id).or_default();
                    if link.merged_commit_oid.is_none() {
                        link.merged_commit_oid = Some(oid.to_string());
                        link.merged_short_oid = Some(short_oid.clone());
                        link.merged_subject = Some(subject.clone());
                    }
                    badges.push(CommitStepBadge::StepMerge { step_id });
                }
                MergeTarget::Segment(seg_id) => {
                    let link = tracker.segment_branches.entry(seg_id.clone()).or_default();
                    if link.merged_commit_oid.is_none() {
                        link.merged_commit_oid = Some(oid.to_string());
                        link.merged_short_oid = Some(short_oid.clone());
                        link.merged_subject = Some(subject.clone());
                    }
                    if let Some(step_id) =
                        seg_id.split('.').next().and_then(|p| p.parse::<u32>().ok())
                    {
                        badges.push(CommitStepBadge::SegmentMerge {
                            step_id,
                            segment_id: seg_id,
                        });
                    }
                }
            }
        }

        // 2b. 提取 `N.M.K` 小步任务提交
        let task_ids = extract_task_ids_from_commit_subject(&subject, Some(&valid_segs));
        for task_id in task_ids {
            tracker
                .task_commits
                .entry(task_id.clone())
                .or_default()
                .push(TaskCommitLink {
                    oid: oid.to_string(),
                    short_oid: short_oid.clone(),
                    subject: subject.clone(),
                    body: body.clone(),
                    date_short: date_short.clone(),
                });
            let mut parts = task_id.split('.');
            if let (Some(step_s), Some(seg_minor)) = (parts.next(), parts.next())
                && let Ok(step_id) = step_s.parse::<u32>()
            {
                let segment_id = format!("{step_id}.{seg_minor}");
                badges.push(CommitStepBadge::Task {
                    step_id,
                    segment_id,
                    task_id,
                });
            }
        }

        if !badges.is_empty() {
            tracker.commit_badges.insert(oid.to_string(), badges);
        }
    }

    tracker
}

fn rev_list_ahead_behind(repo_root: &Path, base: &str, head: &str) -> Option<(usize, usize)> {
    if base == head {
        return Some((0, 0));
    }
    let range = format!("{base}...{head}");
    let out = run_git_text(repo_root, &["rev-list", "--left-right", "--count", &range], true).ok()?;
    let mut parts = out.split_whitespace();
    let behind = parts.next()?.parse::<usize>().ok()?;
    let ahead = parts.next()?.parse::<usize>().ok()?;
    Some((ahead, behind))
}

fn split_conventional_prefix(text: &str) -> Option<(&str, &str)> {
    let colon_pos = text.find(':').or_else(|| text.find('：'))?;
    let prefix = text[..colon_pos].trim();
    if prefix.is_empty() || !prefix.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    Some((prefix, text[colon_pos + 1..].trim()))
}

fn parse_leading_two_part_id(s: &str) -> Option<(String, &str)> {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == 0 || i >= bytes.len() || bytes[i] != b'.' {
        return None;
    }
    let dot = i;
    i += 1;
    let second_start = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == second_start {
        return None;
    }
    let _ = dot;
    Some((s[..i].to_string(), &s[i..]))
}

fn scan_three_part_ids(text: &str, valid_segs: Option<&HashSet<String>>) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut i = 0;

    while i < bytes.len() {
        if !bytes[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        // 前边界不能是字母、数字或点号
        if i > 0
            && (bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'.')
        {
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            continue;
        }

        let start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'.' {
            continue;
        }
        let p1_end = i;
        i += 1;
        let p2_start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == p2_start || i >= bytes.len() || bytes[i] != b'.' {
            continue;
        }
        let p2_end = i;
        i += 1;
        let p3_start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == p3_start {
            continue;
        }
        // 后边界不能是数字或点号（避免误匹配四段版本号 1.2.3.4）
        if i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
            continue;
        }

        let seg_id = &text[start..p2_end];
        let _ = p1_end;
        let full = &text[start..i];
        if valid_segs.is_none_or(|set| set.is_empty() || set.contains(seg_id))
            && seen.insert(full.to_string())
        {
            out.push(full.to_string());
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::steps::{SegmentNode, StepNode, StepStatus};
    use std::fs;
    use tempfile::tempdir;

    fn make_steps_data(root: &Path) -> StepsWorkspaceData {
        StepsWorkspaceData {
            project_root: root.to_path_buf(),
            has_steps_dir: true,
            steps: vec![
                StepNode {
                    id: 1,
                    title: "第一步".to_string(),
                    milestone: Some("M1".to_string()),
                    dir_name: "1-第一步".to_string(),
                    readme_rel_path: None,
                    status: StepStatus::InProgress,
                    status_label: "施工中".to_string(),
                    summary: String::new(),
                    updated_at: None,
                    plan_md: String::new(),
                    result_md: String::new(),
                    segments: vec![SegmentNode {
                        id: "1.1".to_string(),
                        step_id: 1,
                        title: "第一段".to_string(),
                        dir_name: "1.1-第一段".to_string(),
                        readme_rel_path: None,
                        status: StepStatus::InProgress,
                        status_label: "施工中".to_string(),
                        summary: String::new(),
                        result_summary: String::new(),
                        plan_md: String::new(),
                        result_md: String::new(),
                        explicit_plan_doc: None,
                        tasks: Vec::new(),
                        docs: Vec::new(),
                    }],
                    docs: Vec::new(),
                },
                StepNode {
                    id: 2,
                    title: "第二步".to_string(),
                    milestone: Some("M2".to_string()),
                    dir_name: "2-第二步".to_string(),
                    readme_rel_path: None,
                    status: StepStatus::Planned,
                    status_label: "待开工".to_string(),
                    summary: String::new(),
                    updated_at: None,
                    plan_md: String::new(),
                    result_md: String::new(),
                    segments: vec![SegmentNode {
                        id: "2.1".to_string(),
                        step_id: 2,
                        title: "兼容段".to_string(),
                        dir_name: "2.1-兼容段".to_string(),
                        readme_rel_path: None,
                        status: StepStatus::Planned,
                        status_label: "待开工".to_string(),
                        summary: String::new(),
                        result_summary: String::new(),
                        plan_md: String::new(),
                        result_md: String::new(),
                        explicit_plan_doc: None,
                        tasks: Vec::new(),
                        docs: Vec::new(),
                    }],
                    docs: Vec::new(),
                },
            ],
            ..Default::default()
        }
    }

    fn git(dir: &Path, args: &[&str]) {
        run_git_text(dir, args, false)
            .unwrap_or_else(|e| panic!("git {:?} failed: {}", args, e));
    }

    #[test]
    fn extracts_step_segment_and_task_ids_accurately() {
        assert_eq!(extract_step_id_from_branch("step/4", None), Some((4, 100)));
        assert_eq!(extract_step_id_from_branch("step/4.2", None), None);
        assert_eq!(
            extract_segment_id_from_branch("step/4.2", None),
            Some(("4.2".to_string(), 100))
        );
        assert_eq!(
            extract_segment_id_from_branch("goal/2.1", None),
            Some(("2.1".to_string(), 98))
        );
        assert_eq!(
            extract_task_ids_from_commit_subject("feat(5.1.2, 5.1.3): 联动追踪", None),
            vec!["5.1.2".to_string(), "5.1.3".to_string()]
        );
        assert_eq!(
            extract_merge_target_from_subject("Merge branch 'step/1.1' into step/1", true, None, None),
            Some(MergeTarget::Segment("1.1".to_string()))
        );
        assert_eq!(
            extract_merge_target_from_subject("feat(step-4): 收官", true, None, None),
            Some(MergeTarget::Step(4))
        );
    }

    #[test]
    fn tracks_two_level_step_and_legacy_goal_topologies_and_handles_non_git() {
        // 1. 非 Git 目录优雅返回空追踪
        let non_git = tempdir().unwrap();
        let non_git_data = make_steps_data(non_git.path());
        let empty = build_step_git_tracker(non_git.path(), &non_git_data);
        assert!(!empty.is_git_repo);
        assert!(empty.task_commits.is_empty());

        // 2. 标准两级 main -> step/1 -> step/1.1 -> feat(1.1.1) + 兼容旧版 goal/2.1
        let repo = tempdir().unwrap();
        let root = repo.path();
        git(root, &["init", "-b", "main"]);
        git(root, &["config", "user.name", "tester"]);
        git(root, &["config", "user.email", "tester@example.com"]);
        fs::write(root.join("README.md"), "init\n").unwrap();
        git(root, &["add", "."]);
        git(root, &["commit", "-m", "chore: init"]);

        git(root, &["switch", "-c", "step/1"]);
        git(root, &["switch", "-c", "step/1.1"]);
        fs::write(root.join("a.txt"), "1.1.1\n").unwrap();
        git(root, &["add", "."]);
        git(root, &["commit", "-m", "feat(1.1.1): 落地核心模块"]);

        git(root, &["switch", "step/1"]);
        git(root, &["merge", "--no-ff", "step/1.1", "-m", "feat(1.1): 收官 1.1"]);

        git(root, &["switch", "-c", "goal/2.1", "main"]);
        fs::write(root.join("b.txt"), "2.1.1\n").unwrap();
        git(root, &["add", "."]);
        git(root, &["commit", "-m", "feat(2.1.1): 兼容旧 goal 分支"]);

        let steps = make_steps_data(root);
        let tracker = build_step_git_tracker(root, &steps);

        assert!(tracker.is_git_repo);
        assert_eq!(tracker.current_branch.as_deref(), Some("goal/2.1"));
        assert_eq!(tracker.current_step_id, Some(2));
        assert_eq!(tracker.current_segment_id.as_deref(), Some("2.1"));

        assert_eq!(
            tracker
                .step_branches
                .get(&1)
                .and_then(|b| b.branch_name.as_deref()),
            Some("step/1")
        );
        let seg11 = tracker.segment_branches.get("1.1").unwrap();
        assert_eq!(seg11.branch_name.as_deref(), Some("step/1.1"));
        assert!(seg11.merged_commit_oid.is_some());

        assert_eq!(
            tracker
                .segment_branches
                .get("2.1")
                .and_then(|b| b.branch_name.as_deref()),
            Some("goal/2.1")
        );
        assert_eq!(tracker.task_commits.get("1.1.1").map(Vec::len), Some(1));
        assert_eq!(tracker.task_commits.get("2.1.1").map(Vec::len), Some(1));
        assert!(!tracker.commit_badges.is_empty());
    }
}
