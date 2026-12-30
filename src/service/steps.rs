//! 开发步骤专题纯 Rust 业务服务层：
//! 严格只认 `<项目根>/.agents/steps`，零 `tauri::` / 界面框架耦合，统一纯 JSON 契约，
//! 同时提供只读 Git 两级分支/小步提交摘要、目录指纹探针、Markdown 只读阅读与本地图片安全编码。

use std::collections::{BTreeMap, HashMap};
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

use anyhow::{Context, Result, bail};
use chrono::Local;
use serde::{Deserialize, Serialize};

use crate::files::{assert_inside_root, to_rel_posix_path};
use crate::git::{StepBranchLink, StepGitTrackerData};
use crate::service::cache_hub::{
    CacheHitSource, load_step_git_tracker_cached, load_steps_doc_cached,
    read_steps_workspace_cached, write_steps_workspace_cached,
};
use crate::steps::frontmatter::split_and_parse_frontmatter;
use crate::steps::{FixStatus, StepDocKind, StepStatus};
use crate::storage::{SharedCache, compute_git_fast_fingerprint, compute_steps_fingerprint};

const MAX_DOC_BYTES: usize = 512 * 1024;
const MAX_ASSET_BYTES: usize = 8 * 1024 * 1024;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepsWorkspaceReq {
    pub repo_path: String,
    /// 可选：为 `true` 时穿透双层缓存强制重新解析并回写共享磁盘（向后兼容，缺省 `false`）
    #[serde(default)]
    pub force_refresh: Option<bool>,
    /// 可选缓存模式：`normal`（默认，按指纹校验命中）/ `prefer_cache`（优先秒出共享缓存，必要时标记 `cacheStale`）/ `force_refresh`
    #[serde(default)]
    pub cache_mode: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepsDocReadReq {
    pub repo_path: String,
    pub rel_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepsLocalAssetReq {
    pub repo_path: String,
    pub base_rel_path: String,
    pub asset_href: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepsSignatureDto {
    pub found: bool,
    pub signature: String,
    pub checked_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepsBranchSummaryDto {
    pub branch_name: Option<String>,
    pub is_current: bool,
    pub ahead: usize,
    pub behind: usize,
    pub merged_short_oid: Option<String>,
    pub merged_subject: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepsTaskCommitDto {
    pub oid: String,
    pub short_oid: String,
    pub subject: String,
    pub body: String,
    pub date_short: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepsSubTaskDto {
    pub id: String,
    pub plan: String,
    pub result: String,
    pub record: String,
    pub commits: Vec<StepsTaskCommitDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepsDocRefDto {
    pub title: String,
    pub rel_path: String,
    pub kind: String,
    pub kind_label: String,
    pub step_id: Option<u32>,
    pub segment_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepsSegmentDto {
    pub id: String,
    pub step_id: u32,
    pub title: String,
    pub dir_name: String,
    pub readme_rel_path: Option<String>,
    pub status: String,
    pub status_label: String,
    pub summary: String,
    pub result_summary: String,
    pub plan_md: String,
    pub result_md: String,
    pub plan_doc_path: Option<String>,
    pub tasks: Vec<StepsSubTaskDto>,
    pub docs: Vec<StepsDocRefDto>,
    pub git: Option<StepsBranchSummaryDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepsStepDto {
    pub id: u32,
    pub title: String,
    pub milestone: Option<String>,
    pub dir_name: String,
    pub readme_rel_path: Option<String>,
    pub status: String,
    pub status_label: String,
    pub summary: String,
    pub updated_at: Option<String>,
    pub plan_md: String,
    pub result_md: String,
    pub plan_doc_path: Option<String>,
    pub completed_segments: usize,
    pub total_segments: usize,
    pub segments: Vec<StepsSegmentDto>,
    pub docs: Vec<StepsDocRefDto>,
    pub git: Option<StepsBranchSummaryDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepsNextFocusDto {
    pub step_id: u32,
    pub step_title: String,
    pub segment_id: String,
    pub segment_title: String,
    pub summary: String,
    pub plan_doc_path: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepsStatsDto {
    pub total_steps: usize,
    pub completed_steps: usize,
    pub in_progress_steps: usize,
    pub planned_steps: usize,
    pub total_segments: usize,
    pub completed_segments: usize,
    pub in_progress_segments: usize,
    pub planned_segments: usize,
    pub total_subtasks: usize,
    pub progress_pct: u32,
    pub open_fixes: usize,
    pub partial_fixes: usize,
    pub closed_fixes: usize,
    pub total_extensions: usize,
    pub promoted_extensions: usize,
    pub total_notes: usize,
    pub next_focus: Option<StepsNextFocusDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepsFixDto {
    pub id: String,
    pub priority: String,
    pub category: String,
    pub status: String,
    pub status_label: String,
    pub title_and_symptom: String,
    pub locations: Vec<String>,
    pub conclusion: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepsExtensionBulletDto {
    pub label: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepsExtensionDto {
    pub id: u32,
    pub title: String,
    pub group: String,
    pub status: String,
    pub relations: String,
    pub bullets: Vec<StepsExtensionBulletDto>,
    pub ref_ids: Vec<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepsPromotedExtDto {
    pub id: String,
    pub title: String,
    pub promoted_to: String,
    pub date: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepsNoteStepRefDto {
    pub step_id: u32,
    pub step_title: String,
    pub step_completed: bool,
    pub segment_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepsNoteDto {
    pub title: String,
    pub rel_path: String,
    pub kind: String,
    pub kind_label: String,
    pub topic_group: String,
    #[serde(default)]
    pub topic_path: Vec<String>,
    #[serde(default)]
    pub from_notes_root: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sort_order: Option<u32>,
    pub step_id: Option<u32>,
    pub step_title: Option<String>,
    pub step_completed: bool,
    pub segment_id: Option<String>,
    #[serde(default)]
    pub step_refs: Vec<StepsNoteStepRefDto>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepsGitContextDto {
    pub is_git_repo: bool,
    pub current_branch: Option<String>,
    pub current_step_id: Option<u32>,
    pub current_segment_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepsWorkspaceDto {
    pub found: bool,
    pub root_path: String,
    pub steps_root_rel: String,
    pub roadmap_rel_path: Option<String>,
    pub fixes_rel_path: Option<String>,
    pub extensions_rel_path: Option<String>,
    pub title: String,
    pub subtitle: String,
    pub updated_at: Option<String>,
    pub current_step: Option<u32>,
    pub next_segment: Option<String>,
    pub signature: String,
    pub stats: StepsStatsDto,
    pub steps: Vec<StepsStepDto>,
    pub fixes: Vec<StepsFixDto>,
    pub extensions: Vec<StepsExtensionDto>,
    pub promoted_extensions: Vec<StepsPromotedExtDto>,
    pub notes: Vec<StepsNoteDto>,
    #[serde(default)]
    pub note_folder_readmes: BTreeMap<String, String>,
    #[serde(default)]
    pub note_folder_orders: BTreeMap<String, u32>,
    pub git_context: StepsGitContextDto,
    /// 是否命中双层缓存（进程内或跨宿主共享磁盘）
    #[serde(default)]
    pub cache_hit: bool,
    /// 数据来源：`memory` / `disk` / `fresh`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_source: Option<String>,
    /// 缓存采样毫秒时间戳
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cached_at_ms: Option<i64>,
    /// 仅在 `prefer_cache` 模式下返回了指纹已变化的旧快照时为 `true`，提示前端后台静默校准
    #[serde(default)]
    pub cache_stale: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepsTocHeadingDto {
    pub depth: u8,
    pub text: String,
    pub slug: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepsDocReadDto {
    pub rel_path: String,
    pub abs_path: String,
    pub name: String,
    pub size: u64,
    pub truncated: bool,
    pub has_frontmatter: bool,
    pub body: String,
    pub raw: String,
    pub toc: Vec<StepsTocHeadingDto>,
}

/// 加载单个项目的严格 `.agents/steps` 开发步骤完整快照（接入进程内 + 跨宿主共享磁盘双层缓存，拆分文档解析与 Git 追踪按需重算）。
pub fn steps_load_workspace(req: &StepsWorkspaceReq) -> Result<StepsWorkspaceDto> {
    steps_load_workspace_with_cache(req, None)
}

/// 可指定共享缓存实例的加载入口（供单测完全隔离测试或自定义缓存目录）
pub fn steps_load_workspace_with_cache(
    req: &StepsWorkspaceReq,
    disk_override: Option<&SharedCache>,
) -> Result<StepsWorkspaceDto> {
    let root = Path::new(req.repo_path.trim());
    if !root.is_dir() {
        bail!("项目目录不存在或不可访问：{}", req.repo_path);
    }

    let root_path_str = root.to_string_lossy().to_string();
    let steps_dir = root.join(".agents").join("steps");
    if !steps_dir.is_dir() {
        return Ok(StepsWorkspaceDto {
            found: false,
            root_path: root_path_str,
            steps_root_rel: ".agents/steps".to_string(),
            roadmap_rel_path: None,
            fixes_rel_path: None,
            extensions_rel_path: None,
            title: String::new(),
            subtitle: String::new(),
            updated_at: None,
            current_step: None,
            next_segment: None,
            signature: String::new(),
            stats: StepsStatsDto::default(),
            steps: Vec::new(),
            fixes: Vec::new(),
            extensions: Vec::new(),
            promoted_extensions: Vec::new(),
            notes: Vec::new(),
            note_folder_readmes: BTreeMap::new(),
            note_folder_orders: BTreeMap::new(),
            git_context: StepsGitContextDto::default(),
            cache_hit: false,
            cache_source: Some(CacheHitSource::Fresh.as_str().to_string()),
            cached_at_ms: Some(chrono::Utc::now().timestamp_millis()),
            cache_stale: false,
        });
    }

    let mode = req
        .cache_mode
        .as_deref()
        .unwrap_or("normal")
        .trim()
        .to_ascii_lowercase();
    let force_refresh = req.force_refresh.unwrap_or(false) || mode == "force_refresh";
    let prefer_cache = !force_refresh && mode == "prefer_cache";

    // 零子进程毫秒级双指纹：分别跟踪文档树与 Git 历史/分支变化
    let steps_fp = compute_steps_fingerprint(root);
    let git_fp = compute_git_fast_fingerprint(root);
    let combined_fp = format!("{steps_fp}:{}", git_fp.history_fp);

    if !force_refresh
        && let Some((mut cached_dto, source, cached_at_ms, is_stale)) =
            read_steps_workspace_cached(&root_path_str, &combined_fp, prefer_cache, disk_override)
    {
        cached_dto.cache_hit = true;
        cached_dto.cache_source = Some(source.as_str().to_string());
        cached_dto.cached_at_ms = Some(cached_at_ms);
        cached_dto.cache_stale = is_stale;
        return Ok(cached_dto);
    }

    // 拆分文档解析与 Git 追踪：只改代码不改文档时直接复用文档缓存，只改文档不提交时按需重算
    let (ws, _) = load_steps_doc_cached(root, &steps_fp, force_refresh, disk_override);
    if !ws.has_steps_dir {
        return Ok(StepsWorkspaceDto {
            found: false,
            root_path: root_path_str,
            steps_root_rel: ".agents/steps".to_string(),
            roadmap_rel_path: None,
            fixes_rel_path: None,
            extensions_rel_path: None,
            title: String::new(),
            subtitle: String::new(),
            updated_at: None,
            current_step: None,
            next_segment: None,
            signature: String::new(),
            stats: StepsStatsDto::default(),
            steps: Vec::new(),
            fixes: Vec::new(),
            extensions: Vec::new(),
            promoted_extensions: Vec::new(),
            notes: Vec::new(),
            note_folder_readmes: BTreeMap::new(),
            note_folder_orders: BTreeMap::new(),
            git_context: StepsGitContextDto::default(),
            cache_hit: false,
            cache_source: Some(CacheHitSource::Fresh.as_str().to_string()),
            cached_at_ms: Some(chrono::Utc::now().timestamp_millis()),
            cache_stale: false,
        });
    }

    let (tracker, _) = load_step_git_tracker_cached(
        root,
        &ws,
        &steps_fp,
        &git_fp.history_fp,
        force_refresh,
        disk_override,
    );

    let mut completed_steps = 0usize;
    let mut in_progress_steps = 0usize;
    let mut planned_steps = 0usize;
    let mut total_segments = 0usize;
    let mut completed_segments = 0usize;
    let mut in_progress_segments = 0usize;
    let mut planned_segments = 0usize;
    let mut total_subtasks = 0usize;

    let mut steps_dto = Vec::with_capacity(ws.steps.len());
    for step in &ws.steps {
        let mut any_seg_in_progress = false;
        let mut segs_dto = Vec::with_capacity(step.segments.len());
        for seg in &step.segments {
            total_segments += 1;

            let mut tasks_dto = Vec::with_capacity(seg.tasks.len());
            for task in &seg.tasks {
                total_subtasks += 1;
                let commits = tracker
                    .task_commits
                    .get(&task.id)
                    .map(|list| {
                        list.iter()
                            .map(|c| StepsTaskCommitDto {
                                oid: c.oid.clone(),
                                short_oid: c.short_oid.clone(),
                                subject: c.subject.clone(),
                                body: c.body.clone(),
                                date_short: c.date_short.clone(),
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                tasks_dto.push(StepsSubTaskDto {
                    id: task.id.clone(),
                    plan: task.plan.clone(),
                    result: task.result.clone(),
                    record: task.record.clone(),
                    commits,
                });
            }

            // 文档仍为「待开工」但 Git 已检出分段分支、存在领先提交或未合入小步提交时，动态识别为「施工中」
            let seg_branch = tracker.segment_branches.get(&seg.id);
            let matched_task_commits_by_prefix = count_segment_task_commits(&tracker, &seg.id);
            let committed_tasks = if tasks_dto.is_empty() {
                matched_task_commits_by_prefix
            } else {
                tasks_dto.iter().filter(|t| !t.commits.is_empty()).count()
            };
            let seg_branch_active = seg_branch.is_some_and(is_branch_actively_in_progress);
            let seg_has_unmerged_task_commits = (committed_tasks > 0
                || matched_task_commits_by_prefix > 0)
                && seg_branch.is_none_or(|b| b.merged_commit_oid.is_none());
            let seg_promoted_by_git = seg.status == StepStatus::Planned
                && (seg_branch_active || seg_has_unmerged_task_commits);
            let effective_seg_status = if seg_promoted_by_git {
                StepStatus::InProgress
            } else {
                seg.status
            };
            let effective_seg_label = if seg_promoted_by_git {
                StepStatus::InProgress.label_cn().to_string()
            } else if seg.status_label.trim().is_empty() {
                seg.status.label_cn().to_string()
            } else {
                seg.status_label.clone()
            };

            match effective_seg_status {
                StepStatus::Completed => completed_segments += 1,
                StepStatus::InProgress => {
                    in_progress_segments += 1;
                    any_seg_in_progress = true;
                }
                StepStatus::Planned => planned_segments += 1,
                StepStatus::Skipped => {}
            }

            let (result_summary, result_md) = if seg_promoted_by_git
                && is_unstarted_result_placeholder(&seg.result_summary)
                && is_unstarted_result_placeholder(&seg.result_md)
            {
                let dynamic_summary = build_git_in_progress_result_summary(
                    seg_branch,
                    committed_tasks,
                    tasks_dto.len(),
                );
                (dynamic_summary.clone(), dynamic_summary)
            } else {
                (seg.result_summary.clone(), seg.result_md.clone())
            };

            let seg_docs = seg
                .docs
                .iter()
                .map(|d| StepsDocRefDto {
                    title: d.title.clone(),
                    rel_path: d.rel_path.clone(),
                    kind: doc_kind_key(d.kind).to_string(),
                    kind_label: d.kind.label_cn().to_string(),
                    step_id: d.step_id,
                    segment_id: d.segment_id.clone(),
                })
                .collect();

            segs_dto.push(StepsSegmentDto {
                id: seg.id.clone(),
                step_id: seg.step_id,
                title: seg.title.clone(),
                dir_name: seg.dir_name.clone(),
                readme_rel_path: seg.readme_rel_path.clone(),
                status: step_status_key(effective_seg_status).to_string(),
                status_label: effective_seg_label,
                summary: seg.summary.clone(),
                result_summary,
                plan_md: seg.plan_md.clone(),
                result_md,
                plan_doc_path: seg.plan_doc_rel_path().map(ToOwned::to_owned),
                tasks: tasks_dto,
                docs: seg_docs,
                git: seg_branch.and_then(branch_link_to_dto),
            });
        }

        let step_branch = tracker.step_branches.get(&step.id);
        let step_promoted_by_git = step.status == StepStatus::Planned
            && (any_seg_in_progress || step_branch.is_some_and(is_branch_actively_in_progress));
        let effective_step_status = if step_promoted_by_git {
            StepStatus::InProgress
        } else {
            step.status
        };
        let effective_step_label = if step_promoted_by_git {
            StepStatus::InProgress.label_cn().to_string()
        } else if step.status_label.trim().is_empty() {
            step.status.label_cn().to_string()
        } else {
            step.status_label.clone()
        };

        match effective_step_status {
            StepStatus::Completed => completed_steps += 1,
            StepStatus::InProgress => in_progress_steps += 1,
            StepStatus::Planned => planned_steps += 1,
            StepStatus::Skipped => {}
        }

        let step_docs = step
            .docs
            .iter()
            .map(|d| StepsDocRefDto {
                title: d.title.clone(),
                rel_path: d.rel_path.clone(),
                kind: doc_kind_key(d.kind).to_string(),
                kind_label: d.kind.label_cn().to_string(),
                step_id: d.step_id,
                segment_id: d.segment_id.clone(),
            })
            .collect();

        steps_dto.push(StepsStepDto {
            id: step.id,
            title: step.title.clone(),
            milestone: step.milestone.clone(),
            dir_name: step.dir_name.clone(),
            readme_rel_path: step.readme_rel_path.clone(),
            status: step_status_key(effective_step_status).to_string(),
            status_label: effective_step_label,
            summary: step.summary.clone(),
            updated_at: step.updated_at.clone(),
            plan_md: step.plan_md.clone(),
            result_md: step.result_md.clone(),
            plan_doc_path: step.plan_doc().map(|d| d.rel_path.clone()),
            completed_segments: step.completed_segments(),
            total_segments: step.segments.len(),
            segments: segs_dto,
            docs: step_docs,
            git: step_branch.and_then(branch_link_to_dto),
        });
    }

    let mut open_fixes = 0usize;
    let mut partial_fixes = 0usize;
    let mut closed_fixes = 0usize;
    let mut fixes_dto: Vec<StepsFixDto> = ws
        .fixes
        .iter()
        .map(|f| {
            match f.status {
                FixStatus::Open => open_fixes += 1,
                FixStatus::Partial => partial_fixes += 1,
                FixStatus::Closed => closed_fixes += 1,
            }
            StepsFixDto {
                id: f.id.clone(),
                priority: f.priority.clone(),
                category: f.category.clone(),
                status: fix_status_key(f.status).to_string(),
                status_label: if f.status_label.trim().is_empty() {
                    f.status.label_cn().to_string()
                } else {
                    f.status_label.clone()
                },
                title_and_symptom: f.title_and_symptom.clone(),
                locations: f.locations.clone(),
                conclusion: f.conclusion.clone(),
            }
        })
        .collect();

    fixes_dto.sort_by(|a, b| {
        fix_status_rank(&a.status)
            .cmp(&fix_status_rank(&b.status))
            .then_with(|| priority_rank(&a.priority).cmp(&priority_rank(&b.priority)))
            .then_with(|| a.id.cmp(&b.id))
    });

    let extensions_dto: Vec<StepsExtensionDto> = ws
        .extensions
        .iter()
        .map(|e| StepsExtensionDto {
            id: e.id,
            title: e.title.clone(),
            group: e.group.clone(),
            status: e.status.clone(),
            relations: e.relations.clone(),
            bullets: e
                .bullets
                .iter()
                .map(|(label, text)| StepsExtensionBulletDto {
                    label: label.clone(),
                    text: text.clone(),
                })
                .collect(),
            ref_ids: e.ref_ids.clone(),
        })
        .collect();

    let promoted_dto: Vec<StepsPromotedExtDto> = ws
        .promoted_extensions
        .iter()
        .map(|p| StepsPromotedExtDto {
            id: p.id.clone(),
            title: p.title.clone(),
            promoted_to: p.promoted_to.clone(),
            date: p.date.clone(),
        })
        .collect();

    let notes_dto: Vec<StepsNoteDto> = ws
        .notes
        .iter()
        .filter(|n| n.kind != StepDocKind::Plan)
        .map(|n| StepsNoteDto {
            title: n.title.clone(),
            rel_path: n.rel_path.clone(),
            kind: doc_kind_key(n.kind).to_string(),
            kind_label: n.kind.label_cn().to_string(),
            topic_group: n.topic_group.clone(),
            topic_path: n.topic_path.clone(),
            from_notes_root: n.from_notes_root,
            sort_order: n.sort_order,
            step_id: n.step_id,
            step_title: n.step_title.clone(),
            step_completed: n.step_completed,
            segment_id: n.segment_id.clone(),
            step_refs: n
                .step_refs
                .iter()
                .map(|r| StepsNoteStepRefDto {
                    step_id: r.step_id,
                    step_title: r.step_title.clone(),
                    step_completed: r.step_completed,
                    segment_id: r.segment_id.clone(),
                })
                .collect(),
        })
        .collect();

    let next_focus = ws.resolve_next_target().map(|(step_id, seg_id, seg_title, summary)| {
        let step = steps_dto.iter().find(|s| s.id == step_id);
        let step_title = step.map(|s| s.title.clone()).unwrap_or_default();
        let plan_doc_path = step
            .and_then(|s| s.segments.iter().find(|seg| seg.id == seg_id))
            .and_then(|seg| seg.plan_doc_path.clone())
            .or_else(|| step.and_then(|s| s.plan_doc_path.clone()));
        StepsNextFocusDto {
            step_id,
            step_title,
            segment_id: seg_id,
            segment_title: seg_title,
            summary,
            plan_doc_path,
        }
    });

    let progress_pct = if total_segments > 0 {
        ((completed_segments as f64 / total_segments as f64) * 100.0).round() as u32
    } else if !steps_dto.is_empty() {
        ((completed_steps as f64 / steps_dto.len() as f64) * 100.0).round() as u32
    } else {
        0
    };

    let stats = StepsStatsDto {
        total_steps: steps_dto.len(),
        completed_steps,
        in_progress_steps,
        planned_steps,
        total_segments,
        completed_segments,
        in_progress_segments,
        planned_segments,
        total_subtasks,
        progress_pct,
        open_fixes,
        partial_fixes,
        closed_fixes,
        total_extensions: extensions_dto.len(),
        promoted_extensions: promoted_dto.len(),
        total_notes: notes_dto.len(),
        next_focus,
    };

    let mut dto = StepsWorkspaceDto {
        found: true,
        root_path: root_path_str.clone(),
        steps_root_rel: ".agents/steps".to_string(),
        roadmap_rel_path: ws.roadmap_rel_path,
        fixes_rel_path: ws.fixes_rel_path,
        extensions_rel_path: ws.extensions_rel_path,
        title: ws.title,
        subtitle: ws.subtitle,
        updated_at: ws.updated_at,
        current_step: ws.current_step,
        next_segment: ws.next_segment,
        signature: combined_fp.clone(),
        stats,
        steps: steps_dto,
        fixes: fixes_dto,
        extensions: extensions_dto,
        promoted_extensions: promoted_dto,
        notes: notes_dto,
        note_folder_readmes: ws.note_folder_readmes,
        note_folder_orders: ws.note_folder_orders,
        git_context: StepsGitContextDto {
            is_git_repo: tracker.is_git_repo,
            current_branch: tracker.current_branch,
            current_step_id: tracker.current_step_id,
            current_segment_id: tracker.current_segment_id,
        },
        cache_hit: false,
        cache_source: Some(CacheHitSource::Fresh.as_str().to_string()),
        cached_at_ms: None,
        cache_stale: false,
    };

    let saved_at_ms = write_steps_workspace_cached(
        &root_path_str,
        &combined_fp,
        &steps_fp,
        &dto,
        disk_override,
    );
    dto.cached_at_ms = Some(saved_at_ms);
    Ok(dto)
}

/// 轻量探针：检查严格 `.agents/steps` 目录是否存在并合成「步骤文档 SHA-256 + Git 历史快速指纹」（零子进程，兼顾文档与新提交感知）。
pub fn steps_get_signature(repo_path: &str) -> Result<StepsSignatureDto> {
    let root = Path::new(repo_path.trim());
    if !root.is_dir() {
        bail!("项目目录不存在或不可访问：{repo_path}");
    }
    let steps_dir = root.join(".agents").join("steps");
    let checked_at = Local::now().to_rfc3339();
    if !steps_dir.is_dir() {
        return Ok(StepsSignatureDto {
            found: false,
            signature: String::new(),
            checked_at,
        });
    }
    let steps_fp = compute_steps_fingerprint(root);
    let git_fp = compute_git_fast_fingerprint(root);
    Ok(StepsSignatureDto {
        found: true,
        signature: format!("{steps_fp}:{}", git_fp.history_fp),
        checked_at,
    })
}

/// 只读读取项目内的 Markdown 文档，剥离 YAML Frontmatter 并提取 ATX 标题目录（严格路径越界防护）。
pub fn steps_read_doc(req: &StepsDocReadReq) -> Result<StepsDocReadDto> {
    let root = Path::new(req.repo_path.trim());
    if !root.is_dir() {
        bail!("项目目录不存在或不可访问：{}", req.repo_path);
    }
    let safe_path = assert_inside_root(root, &req.rel_path)?;
    if !safe_path.is_file() {
        bail!("目标文档不存在或不是普通文件：{}", req.rel_path);
    }

    let meta = fs::metadata(&safe_path)
        .with_context(|| format!("读取文件元数据失败：{}", safe_path.display()))?;
    let size = meta.len();
    let truncated = size > MAX_DOC_BYTES as u64;

    let mut file = File::open(&safe_path)
        .with_context(|| format!("打开文档失败：{}", safe_path.display()))?;
    let mut buf = Vec::with_capacity((size as usize).min(MAX_DOC_BYTES));
    file.by_ref()
        .take(MAX_DOC_BYTES as u64)
        .read_to_end(&mut buf)
        .with_context(|| format!("读取文档内容失败：{}", safe_path.display()))?;

    let raw = decode_utf8_prefix_lossy(&buf);
    let has_frontmatter = detect_has_frontmatter(&raw);
    let (_fm, body) = split_and_parse_frontmatter(&raw);
    let toc = extract_markdown_toc(&body);

    let rel_path = to_rel_posix_path(root, &safe_path)
        .unwrap_or_else(|_| req.rel_path.replace('\\', "/"));
    let name = safe_path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| rel_path.clone());

    Ok(StepsDocReadDto {
        rel_path,
        abs_path: safe_path.to_string_lossy().to_string(),
        name,
        size,
        truncated,
        has_frontmatter,
        body,
        raw,
        toc,
    })
}

/// 安全读取文档内引用的本地相对图片并编码为 base64 data URL（拒绝外链、越界路径与超大文件）。
pub fn steps_read_local_asset(req: &StepsLocalAssetReq) -> Result<Option<String>> {
    let root = Path::new(req.repo_path.trim());
    if !root.is_dir() {
        bail!("项目目录不存在或不可访问：{}", req.repo_path);
    }

    let href = req.asset_href.trim();
    if href.is_empty()
        || href.starts_with('#')
        || href.starts_with("http://")
        || href.starts_with("https://")
        || href.starts_with("data:")
        || href.starts_with("mailto:")
    {
        return Ok(None);
    }

    let clean_href = href
        .split(['?', '#'])
        .next()
        .unwrap_or("")
        .trim();
    if clean_href.is_empty() {
        return Ok(None);
    }

    let decoded = percent_decode(clean_href).replace('\\', "/");
    let joined_rel = if let Some(stripped) = decoded.strip_prefix('/') {
        stripped.to_string()
    } else {
        let base_norm = req.base_rel_path.trim().replace('\\', "/");
        match base_norm.rsplit_once('/') {
            Some((dir, _)) if !dir.is_empty() => format!("{dir}/{decoded}"),
            _ => decoded,
        }
    };

    let safe_path = assert_inside_root(root, &joined_rel)?;
    if !safe_path.is_file() {
        return Ok(None);
    }

    let ext = safe_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    let Some(mime) = image_mime_for_ext(&ext) else {
        return Ok(None);
    };

    let meta = fs::metadata(&safe_path)?;
    if meta.len() > MAX_ASSET_BYTES as u64 {
        return Ok(None);
    }

    let bytes = fs::read(&safe_path)?;
    let encoded = encode_base64(&bytes);
    Ok(Some(format!("data:{mime};base64,{encoded}")))
}

fn step_status_key(st: StepStatus) -> &'static str {
    match st {
        StepStatus::Completed => "completed",
        StepStatus::InProgress => "in_progress",
        StepStatus::Planned => "planned",
        StepStatus::Skipped => "skipped",
    }
}

fn fix_status_key(st: FixStatus) -> &'static str {
    match st {
        FixStatus::Open => "open",
        FixStatus::Partial => "partial",
        FixStatus::Closed => "closed",
    }
}

fn fix_status_rank(status: &str) -> u8 {
    match status {
        "open" => 0,
        "partial" => 1,
        "closed" => 2,
        _ => 3,
    }
}

fn priority_rank(priority: &str) -> u8 {
    match priority.trim().to_ascii_uppercase().as_str() {
        "P0" => 0,
        "P1" => 1,
        "P2" => 2,
        "P3" => 3,
        _ => 4,
    }
}

fn doc_kind_key(kind: StepDocKind) -> &'static str {
    match kind {
        StepDocKind::Plan => "plan",
        StepDocKind::Research => "research",
        StepDocKind::Report => "report",
        StepDocKind::Design => "design",
    }
}

fn branch_link_to_dto(link: &StepBranchLink) -> Option<StepsBranchSummaryDto> {
    if link.branch_name.is_none() && link.merged_short_oid.is_none() {
        return None;
    }
    Some(StepsBranchSummaryDto {
        branch_name: link.branch_name.clone(),
        is_current: link.is_current,
        ahead: link.ahead,
        behind: link.behind,
        merged_short_oid: link.merged_short_oid.clone(),
        merged_subject: link.merged_subject.clone(),
    })
}

/// 判断本地分支是否处于活跃施工状态（当前检出分支或存在未合入领先提交）
fn is_branch_actively_in_progress(link: &StepBranchLink) -> bool {
    link.branch_name.is_some() && (link.is_current || link.ahead > 0)
}

/// 统计指定分段下已匹配到 Git 提交的小步任务数量
fn count_segment_task_commits(tracker: &StepGitTrackerData, seg_id: &str) -> usize {
    let prefix = format!("{seg_id}.");
    tracker
        .task_commits
        .iter()
        .filter(|(task_id, commits)| task_id.starts_with(&prefix) && !commits.is_empty())
        .count()
}

/// 判断文档中的「结果」摘要是否仅为单行「尚未开工」占位文案（保留多行手写正文）
fn is_unstarted_result_placeholder(text: &str) -> bool {
    let mut non_empty_lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    let Some(first) = non_empty_lines.next() else {
        return true;
    };
    if non_empty_lines.next().is_some() {
        return false;
    }
    let cleaned = first
        .trim_start_matches(['⬜', '🚧', '🔵', '*', '`', ' '])
        .trim();
    if cleaned.is_empty() {
        return true;
    }
    const PLACEHOLDER_PREFIXES: &[&str] = &[
        "尚未开工",
        "暂未开工",
        "未开工",
        "待开工",
        "待施工",
        "暂未开始",
        "尚未开始",
    ];
    PLACEHOLDER_PREFIXES
        .iter()
        .any(|prefix| cleaned.starts_with(prefix))
        || cleaned.chars().all(|c| matches!(c, '-' | '—' | '–' | ' '))
}

/// 为由 Git 活跃分支/提交推升为施工中的分段生成事实性进度摘要
fn build_git_in_progress_result_summary(
    branch: Option<&StepBranchLink>,
    committed_tasks: usize,
    total_tasks: usize,
) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(link) = branch
        && let Some(ref name) = link.branch_name
    {
        if link.ahead > 0 {
            parts.push(format!("分支 `{name}` 已有 {} 笔提交", link.ahead));
        } else {
            parts.push(format!("已切至分支 `{name}`"));
        }
    }
    if committed_tasks > 0 {
        if total_tasks > 0 {
            parts.push(format!("已追踪 {committed_tasks}/{total_tasks} 项任务提交"));
        } else {
            parts.push(format!("已追踪 {committed_tasks} 项任务提交"));
        }
    }
    if parts.is_empty() {
        "施工中（收官时将同步文档结果）。".to_string()
    } else {
        format!("施工中（{}，收官时将同步文档结果）。", parts.join("，"))
    }
}

fn detect_has_frontmatter(raw: &str) -> bool {
    let stripped = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    let mut lines = stripped.lines();
    if lines.next().map(str::trim) != Some("---") {
        return false;
    }
    lines.any(|l| l.trim() == "---")
}

fn decode_utf8_prefix_lossy(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(err) => {
            // 若在截断边界劈开多字节 UTF-8，回退到 valid_up_to 避免尾部乱码
            let valid = err.valid_up_to();
            if bytes.len() - valid < 4 && bytes.len() == MAX_DOC_BYTES {
                String::from_utf8_lossy(&bytes[..valid]).into_owned()
            } else {
                String::from_utf8_lossy(bytes).into_owned()
            }
        }
    }
}

/// 生成与前端 `markdown.ts` 完全一致的标题锚点 slug。
pub fn slugify_heading(text: &str) -> String {
    let stripped = strip_inline_markdown(text);
    let mut out = String::new();
    let mut last_dash = false;
    for ch in stripped.trim().chars() {
        if ch.is_whitespace() || ch == '-' {
            if !out.is_empty() && !last_dash {
                out.push('-');
                last_dash = true;
            }
        } else if ch.is_ascii_alphanumeric() || ch == '_' || !ch.is_ascii() {
            if ch.is_ascii() {
                out.push(ch.to_ascii_lowercase());
            } else if !is_cjk_punct(ch) {
                out.push(ch);
            }
            last_dash = false;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "section".to_string()
    } else {
        trimmed
    }
}

fn is_cjk_punct(ch: char) -> bool {
    matches!(
        ch,
        '，' | '。'
            | '：'
            | '；'
            | '！'
            | '？'
            | '（'
            | '）'
            | '【'
            | '】'
            | '《'
            | '》'
            | '「'
            | '」'
            | '、'
            | '·'
            | '“'
            | '”'
            | '‘'
            | '’'
            | '—'
    )
}

fn strip_inline_markdown(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '`' | '*' | '~' => {
                i += 1;
            }
            '[' => {
                // 提取 `[label](url)` 的 label
                if let Some(close_br) = chars[i + 1..].iter().position(|c| *c == ']') {
                    let abs_close = i + 1 + close_br;
                    if abs_close + 1 < chars.len() && chars[abs_close + 1] == '('
                        && let Some(close_paren) =
                            chars[abs_close + 2..].iter().position(|c| *c == ')')
                    {
                        for c in &chars[i + 1..abs_close] {
                            if *c != '`' && *c != '*' {
                                out.push(*c);
                            }
                        }
                        i = abs_close + 2 + close_paren + 1;
                        continue;
                    }
                }
                out.push(chars[i]);
                i += 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

fn extract_markdown_toc(body: &str) -> Vec<StepsTocHeadingDto> {
    let mut out = Vec::new();
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut in_fence: Option<char> = None;

    for raw_line in body.lines() {
        let trimmed = raw_line.trim_start();
        if let Some(fence_ch) = in_fence {
            if (fence_ch == '`' && trimmed.starts_with("```"))
                || (fence_ch == '~' && trimmed.starts_with("~~~"))
            {
                in_fence = None;
            }
            continue;
        }
        if trimmed.starts_with("```") {
            in_fence = Some('`');
            continue;
        }
        if trimmed.starts_with("~~~") {
            in_fence = Some('~');
            continue;
        }

        let hashes = trimmed.chars().take_while(|c| *c == '#').count();
        if (1..=4).contains(&hashes) {
            let rest = &trimmed[hashes..];
            if let Some(after_space) = rest.strip_prefix(' ') {
                let text = after_space.trim().trim_end_matches('#').trim();
                if text.is_empty() {
                    continue;
                }
                let display = strip_inline_markdown(text);
                let base_slug = slugify_heading(text);
                let count = seen.entry(base_slug.clone()).or_insert(0);
                *count += 1;
                let slug = if *count == 1 {
                    base_slug
                } else {
                    format!("{base_slug}-{}", *count)
                };
                out.push(StepsTocHeadingDto {
                    depth: hashes as u8,
                    text: display,
                    slug,
                });
            }
        }
    }

    out
}

pub(crate) fn image_mime_for_ext(ext: &str) -> Option<&'static str> {
    match ext {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        "svg" => Some("image/svg+xml"),
        "bmp" => Some("image/bmp"),
        "ico" => Some("image/x-icon"),
        _ => None,
    }
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(h), Some(l)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2]))
        {
            out.push((h << 4) | l);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

pub(crate) fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use tempfile::tempdir;

    #[test]
    fn rejects_legacy_step_dirs_when_dot_agents_steps_missing() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join(".agents/docs/开发步骤")).unwrap();
        fs::write(
            root.join(".agents/docs/开发步骤/学习目标实现步骤.md"),
            "---\nschema: agy-steps/v1\nkind: roadmap\ntitle: 旧目录\n---\n# 旧目录\n",
        )
        .unwrap();
        fs::create_dir_all(root.join("docs/steps")).unwrap();
        fs::write(root.join("docs/steps/README.md"), "# legacy\n").unwrap();

        let repo_path = root.to_string_lossy().to_string();
        let ws = steps_load_workspace(&StepsWorkspaceReq {
            repo_path: repo_path.clone(),
            ..Default::default()
        })
        .unwrap();
        assert!(!ws.found);
        assert!(ws.steps.is_empty());

        let sig = steps_get_signature(&repo_path).unwrap();
        assert!(!sig.found);
        assert!(sig.signature.is_empty());
    }

    #[test]
    fn loads_self_host_projects_mgr_workspace_accurately() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let ws = steps_load_workspace(&StepsWorkspaceReq {
            repo_path: root.to_string_lossy().to_string(),
            ..Default::default()
        })
        .unwrap();

        assert!(ws.found);
        assert!(ws.steps.len() >= 11);
        assert!(ws.stats.total_segments >= 34);
        assert!(ws.stats.total_subtasks >= 100);

        let mut ext_ids: Vec<u32> = ws.extensions.iter().map(|e| e.id).collect();
        ext_ids.sort_unstable();
        assert_eq!(ext_ids, vec![1, 2, 4, 5, 6]);
        assert!(
            ws.promoted_extensions.iter().any(|p| p.id.contains('3')),
            "应包含已转正的外置拓展 #3"
        );
        assert!(
            ws.notes.iter().all(|n| n.kind != "plan"),
            "分类笔记库绝不能混入施工计划"
        );
        assert!(ws.git_context.is_git_repo);
        assert!(!ws.signature.is_empty());
    }

    #[test]
    fn reads_doc_strips_frontmatter_extracts_toc_and_blocks_traversal() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let repo_path = root.to_string_lossy().to_string();

        let doc = steps_read_doc(&StepsDocReadReq {
            repo_path: repo_path.clone(),
            rel_path: ".agents/steps/学习目标实现步骤.md".to_string(),
        })
        .unwrap();
        assert!(doc.has_frontmatter);
        assert!(!doc.toc.is_empty());
        assert!(!doc.body.trim_start().starts_with("---"));
        assert!(!doc.truncated);

        let traversal = steps_read_doc(&StepsDocReadReq {
            repo_path,
            rel_path: "../outside.md".to_string(),
        });
        assert!(traversal.is_err());
    }

    #[test]
    fn reads_local_image_asset_and_detects_signature_changes() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        let steps_dir = root.join(".agents/steps");
        let assets_dir = steps_dir.join("_images");
        fs::create_dir_all(&assets_dir).unwrap();
        let roadmap = steps_dir.join("学习目标实现步骤.md");
        fs::write(
            &roadmap,
            "---\nschema: agy-steps/v1\nkind: roadmap\ntitle: 测试路线图\n---\n# 测试路线图\n",
        )
        .unwrap();
        let svg_path = assets_dir.join("demo.svg");
        fs::write(&svg_path, "<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>").unwrap();

        let repo_path = root.to_string_lossy().to_string();
        let data_url = steps_read_local_asset(&StepsLocalAssetReq {
            repo_path: repo_path.clone(),
            base_rel_path: ".agents/steps/学习目标实现步骤.md".to_string(),
            asset_href: "_images/demo.svg".to_string(),
        })
        .unwrap();
        assert!(
            data_url
                .as_deref()
                .is_some_and(|u| u.starts_with("data:image/svg+xml;base64,"))
        );

        let escaped = steps_read_local_asset(&StepsLocalAssetReq {
            repo_path: repo_path.clone(),
            base_rel_path: ".agents/steps/学习目标实现步骤.md".to_string(),
            asset_href: "../../../../secret.png".to_string(),
        });
        assert!(escaped.is_err());

        let sig_before = steps_get_signature(&repo_path).unwrap();
        assert!(sig_before.found);

        fs::write(
            &roadmap,
            "---\nschema: agy-steps/v1\nkind: roadmap\ntitle: 测试路线图已更新\n---\n# 测试路线图已更新\n补充内容\n",
        )
        .unwrap();
        let sig_after = steps_get_signature(&repo_path).unwrap();
        assert_ne!(sig_before.signature, sig_after.signature);

        let ws_after = steps_load_workspace(&StepsWorkspaceReq {
            repo_path,
            ..Default::default()
        })
        .unwrap();
        assert_eq!(ws_after.title, "测试路线图已更新");
    }

    #[test]
    fn steps_dual_layer_shared_cache_hits_across_instances_and_invalidates_on_edit_or_commit() {
        use std::process::Command;

        fn run_git(dir: &Path, args: &[&str]) {
            let mut cmd = Command::new("git");
            cmd.args(args).current_dir(dir);
            #[cfg(target_os = "windows")]
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(0x0800_0000);
            }
            assert!(cmd.status().unwrap().success(), "git {:?} 失败", args);
        }

        let tmp = tempdir().unwrap();
        let repo = tmp.path().join("demo-repo");
        let shared_dir = tmp.path().join("shared-cache-v1");
        let steps_dir = repo.join(".agents").join("steps");
        fs::create_dir_all(&steps_dir).unwrap();

        let roadmap = steps_dir.join("学习目标实现步骤.md");
        fs::write(
            &roadmap,
            "---\nschema: agy-steps/v1\nkind: roadmap\ntitle: 初版路线图\n---\n# 初版路线图\n",
        )
        .unwrap();

        run_git(&repo, &["init", "-b", "main"]);
        run_git(&repo, &["config", "user.email", "test@example.com"]);
        run_git(&repo, &["config", "user.name", "Tester"]);
        run_git(&repo, &["add", "."]);
        run_git(&repo, &["commit", "-m", "feat(1.1.1): init roadmap"]);

        let repo_str = repo.to_string_lossy().to_string();

        // 1. 模拟桌面端冷加载写入共享磁盘缓存
        let cache_a = SharedCache::in_dir(shared_dir.clone()).unwrap();
        let fresh = steps_load_workspace_with_cache(
            &StepsWorkspaceReq {
                repo_path: repo_str.clone(),
                ..Default::default()
            },
            Some(&cache_a),
        )
        .unwrap();
        assert!(fresh.found);
        assert!(!fresh.cache_hit);
        assert_eq!(fresh.cache_source.as_deref(), Some("fresh"));
        assert_eq!(fresh.title, "初版路线图");

        // 2. 模拟 AGY 插件冷进程（全新 SharedCache 实例，无内存缓存）直接命中共享磁盘，且核心内容 100% 一致
        let cache_b = SharedCache::in_dir(shared_dir).unwrap();
        let hit = steps_load_workspace_with_cache(
            &StepsWorkspaceReq {
                repo_path: repo_str.clone(),
                ..Default::default()
            },
            Some(&cache_b),
        )
        .unwrap();
        assert!(hit.cache_hit);
        assert_eq!(hit.cache_source.as_deref(), Some("disk"));
        assert_eq!(hit.title, fresh.title);
        assert_eq!(hit.signature, fresh.signature);
        assert_eq!(hit.steps.len(), fresh.steps.len());

        // 3. 修改步骤文档：prefer_cache 返回旧快照并标 cache_stale=true；normal 模式精准失效重算
        fs::write(
            &roadmap,
            "---\nschema: agy-steps/v1\nkind: roadmap\ntitle: 文档改版路线图\n---\n# 文档改版路线图\n新增长文本\n",
        )
        .unwrap();
        let stale_preview = steps_load_workspace_with_cache(
            &StepsWorkspaceReq {
                repo_path: repo_str.clone(),
                cache_mode: Some("prefer_cache".to_string()),
                ..Default::default()
            },
            Some(&cache_b),
        )
        .unwrap();
        assert!(stale_preview.cache_hit);
        assert!(stale_preview.cache_stale);
        assert_eq!(stale_preview.title, "初版路线图");

        let refreshed = steps_load_workspace_with_cache(
            &StepsWorkspaceReq {
                repo_path: repo_str.clone(),
                ..Default::default()
            },
            Some(&cache_b),
        )
        .unwrap();
        assert!(!refreshed.cache_hit);
        assert!(!refreshed.cache_stale);
        assert_eq!(refreshed.title, "文档改版路线图");

        // 4. 新 Git 提交应改变 steps_get_signature 并触发重新追踪
        let sig_before_commit = steps_get_signature(&repo_str).unwrap().signature;
        fs::write(repo.join("code.txt"), "hello\n").unwrap();
        run_git(&repo, &["add", "code.txt"]);
        run_git(&repo, &["commit", "-m", "feat(1.1.2): add code"]);
        let sig_after_commit = steps_get_signature(&repo_str).unwrap().signature;
        assert_ne!(sig_before_commit, sig_after_commit);
    }

    #[test]
    fn promotes_planned_segment_and_step_to_in_progress_from_git_activity() {
        use std::process::Command;

        fn run_git(dir: &Path, args: &[&str]) {
            let mut cmd = Command::new("git");
            cmd.args(args).current_dir(dir);
            #[cfg(target_os = "windows")]
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(0x0800_0000);
            }
            assert!(cmd.status().unwrap().success(), "git {:?} 失败", args);
        }

        let tmp = tempdir().unwrap();
        let repo = tmp.path().join("storm-like");
        let cache = SharedCache::in_dir(tmp.path().join("cache")).unwrap();
        let steps_dir = repo.join(".agents").join("steps");
        let step9 = steps_dir.join("9-渲染升级");
        let seg91 = step9.join("9.1-定调");
        let seg94 = step9.join("9.4-中文编辑器");
        let seg95 = step9.join("9.5-天空盒");
        let step10 = steps_dir.join("10-建筑设计");
        let seg101 = step10.join("10.1-酒馆");
        for d in [&seg91, &seg94, &seg95, &seg101] {
            fs::create_dir_all(d).unwrap();
        }

        fs::write(
            steps_dir.join("ROADMAP.md"),
            "---\nschema: agy-steps/v1\nkind: roadmap\ntitle: 测试路线图\ncurrent_step: 9\nnext_segment: \"9.4\"\n---\n# 测试路线图\n",
        )
        .unwrap();
        fs::write(
            step9.join("README.md"),
            "---\nschema: agy-steps/v1\nkind: step\nid: 9\ntitle: 渲染升级\nstatus: in_progress\nstatus_label: 施工中\n---\n# 步骤 9\n",
        )
        .unwrap();
        fs::write(
            seg91.join("README.md"),
            "---\nschema: agy-steps/v1\nkind: segment\nid: \"9.1\"\nstep: 9\ntitle: 定调\nstatus: completed\nstatus_label: 收官\n---\n# 9.1\n\n## 结果\n已完成。\n",
        )
        .unwrap();
        fs::write(
            seg94.join("README.md"),
            "---\nschema: agy-steps/v1\nkind: segment\nid: \"9.4\"\nstep: 9\ntitle: 中文编辑器\nstatus: planned\nstatus_label: 待开工\n---\n# 9.4\n\n## 结果\n尚未开工（2026-12-27 已立案）。\n\n## 任务与记录\n| 编号 | 打算做什么 | 结果 | 记录 |\n|---|---|---|---|\n| 9.4.1 | 搭底座 | 尚未开工 | 待施工 |\n| 9.4.2 | 挂载 | 尚未开工 | 待施工 |\n",
        )
        .unwrap();
        fs::write(
            seg95.join("README.md"),
            "---\nschema: agy-steps/v1\nkind: segment\nid: \"9.5\"\nstep: 9\ntitle: 天空盒\nstatus: planned\nstatus_label: 待开工\n---\n# 9.5\n\n## 结果\n尚未开工。\n",
        )
        .unwrap();
        fs::write(
            step10.join("README.md"),
            "---\nschema: agy-steps/v1\nkind: step\nid: 10\ntitle: 建筑设计\nstatus: planned\nstatus_label: 已立案待开工\n---\n# 步骤 10\n",
        )
        .unwrap();
        fs::write(
            seg101.join("README.md"),
            "---\nschema: agy-steps/v1\nkind: segment\nid: \"10.1\"\nstep: 10\ntitle: 酒馆\nstatus: planned\nstatus_label: 待开工\n---\n# 10.1\n\n## 结果\n尚未开工。\n\n保留的多行自定义备注。\n",
        )
        .unwrap();

        run_git(&repo, &["init", "-b", "main"]);
        run_git(&repo, &["config", "user.email", "test@example.com"]);
        run_git(&repo, &["config", "user.name", "Tester"]);
        run_git(&repo, &["add", "."]);
        run_git(&repo, &["commit", "-m", "chore: init"]);

        // 1. 切到 step/9 -> step/9.4 并提交 9.4.1，9.4 文档仍是 planned，应自动识别为施工中
        run_git(&repo, &["switch", "-c", "step/9"]);
        run_git(&repo, &["switch", "-c", "step/9.4"]);
        fs::write(repo.join("editor.cs"), "class DawnShaderGUI {}\n").unwrap();
        run_git(&repo, &["add", "editor.cs"]);
        run_git(&repo, &["commit", "-m", "feat(9.4.1): 搭建 DawnShaderGUI 底座"]);

        let repo_str = repo.to_string_lossy().to_string();
        let ws = steps_load_workspace_with_cache(
            &StepsWorkspaceReq {
                repo_path: repo_str.clone(),
                force_refresh: Some(true),
                ..Default::default()
            },
            Some(&cache),
        )
        .unwrap();

        let s9 = ws.steps.iter().find(|s| s.id == 9).unwrap();
        let d91 = s9.segments.iter().find(|s| s.id == "9.1").unwrap();
        let d94 = s9.segments.iter().find(|s| s.id == "9.4").unwrap();
        let d95 = s9.segments.iter().find(|s| s.id == "9.5").unwrap();
        assert_eq!(d91.status, "completed");
        assert_eq!(d94.status, "in_progress");
        assert_eq!(d94.status_label, "施工中");
        assert!(d94.result_summary.contains("step/9.4"));
        assert!(d94.result_summary.contains("1 笔提交"));
        assert!(d94.result_summary.contains("1/2 项任务提交"));
        assert_eq!(d95.status, "planned");
        assert_eq!(d95.status_label, "待开工");
        assert_eq!(ws.stats.completed_segments, 1);
        assert_eq!(ws.stats.in_progress_segments, 1);
        assert_eq!(ws.stats.planned_segments, 2);

        // 2. 临时切回 main，step/9.4 仍有领先提交，应继续保持施工中
        run_git(&repo, &["switch", "main"]);
        let ws_on_main = steps_load_workspace_with_cache(
            &StepsWorkspaceReq {
                repo_path: repo_str.clone(),
                force_refresh: Some(true),
                ..Default::default()
            },
            Some(&cache),
        )
        .unwrap();
        let d94_main = ws_on_main
            .steps
            .iter()
            .find(|s| s.id == 9)
            .unwrap()
            .segments
            .iter()
            .find(|s| s.id == "9.4")
            .unwrap();
        assert_eq!(d94_main.status, "in_progress");
        assert_eq!(d94_main.status_label, "施工中");

        // 3. 切到刚创建且 0 提交的 step/10.1：10.1 与父步骤 10 均推升为施工中，且多行手写结果保留不覆盖
        run_git(&repo, &["switch", "-c", "step/10.1"]);
        let ws_on_10 = steps_load_workspace_with_cache(
            &StepsWorkspaceReq {
                repo_path: repo_str.clone(),
                force_refresh: Some(true),
                ..Default::default()
            },
            Some(&cache),
        )
        .unwrap();
        let s10 = ws_on_10.steps.iter().find(|s| s.id == 10).unwrap();
        let d101 = s10.segments.iter().find(|s| s.id == "10.1").unwrap();
        assert_eq!(s10.status, "in_progress");
        assert_eq!(s10.status_label, "施工中");
        assert_eq!(d101.status, "in_progress");
        assert_eq!(d101.status_label, "施工中");
        assert!(d101.result_md.contains("保留的多行自定义备注"));
        assert_eq!(ws_on_10.stats.in_progress_steps, 2);
        assert_eq!(ws_on_10.stats.planned_steps, 0);

        // 4. 若 step/9.4 已合并回 step/9 且不在该分支、ahead=0，即使文档漏改也不误报施工中
        run_git(&repo, &["switch", "step/9"]);
        run_git(&repo, &["merge", "--no-ff", "step/9.4", "-m", "feat(9.4): 收官 9.4"]);
        let ws_after_merge = steps_load_workspace_with_cache(
            &StepsWorkspaceReq {
                repo_path: repo_str,
                force_refresh: Some(true),
                ..Default::default()
            },
            Some(&cache),
        )
        .unwrap();
        let d94_merged = ws_after_merge
            .steps
            .iter()
            .find(|s| s.id == 9)
            .unwrap()
            .segments
            .iter()
            .find(|s| s.id == "9.4")
            .unwrap();
        assert_eq!(d94_merged.status, "planned");
    }
}
