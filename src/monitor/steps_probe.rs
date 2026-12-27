//! 轻量开发步骤摘要探测：严格只认 `<项目根>/.agents/steps`，绝不回退扫描其他历史路径。
//!
//! 关键约束：路线图查找、步骤/分段状态与标题判定、待修复计数必须与 `crate::steps::parser` / `crate::steps::fixes`
//! 100% 同源，杜绝左侧项目监控栏与右侧开发步骤详情页出现进度或数量分歧。

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::git::step_tracker::{extract_segment_id_from_branch, extract_step_id_from_branch};
use crate::model::StepsSummary;
use crate::steps::frontmatter::{FrontmatterData, split_and_parse_frontmatter};
use crate::steps::parser::{
    extract_first_h1, find_roadmap_file, parse_segment_dir_id, parse_step_dir_number,
    resolve_readme_status, resolve_readme_title,
};
use crate::steps::{FixStatus, StepStatus, parse_fixes_file, parse_fixes_markdown};

/// 严格按单一路径约定探测 `<project_dir>/.agents/steps` 的轻量进度与开放待修复数
pub fn probe_steps_summary(project_dir: &Path) -> StepsSummary {
    probe_steps_summary_with_branch(project_dir, None)
}

/// 探测 `.agents/steps` 轻量进度，并结合当前 Git 分支将活跃施工中的「待开工」步骤/分段与右侧步骤面板同源识别为进行中
pub fn probe_steps_summary_with_branch(
    project_dir: &Path,
    current_branch: Option<&str>,
) -> StepsSummary {
    let steps_root = project_dir.join(".agents").join("steps");
    if !steps_root.is_dir() {
        return StepsSummary {
            has_steps_dir: false,
            ..Default::default()
        };
    }

    let (active_seg_id, active_step_id) =
        match current_branch.map(str::trim).filter(|s| !s.is_empty()) {
            Some(branch) => {
                if let Some((seg_id, _)) = extract_segment_id_from_branch(branch, None) {
                    let step_id = seg_id.split('.').next().and_then(|p| p.parse::<u32>().ok());
                    (Some(seg_id), step_id)
                } else if let Some((step_id, _)) = extract_step_id_from_branch(branch, None) {
                    (None, Some(step_id))
                } else {
                    (None, None)
                }
            }
            None => (None, None),
        };

    let mut summary = StepsSummary {
        has_steps_dir: true,
        ..Default::default()
    };

    // 1. 定位并解析路线图 Frontmatter（与 parser.rs 同源，支持 registries.fixes 与 H1 标题兜底）
    let mut roadmap_fm = FrontmatterData::default();
    if let Some(roadmap_path) = find_roadmap_file(&steps_root)
        && let Ok(content) = fs::read_to_string(&roadmap_path)
    {
        let (fm, body) = split_and_parse_frontmatter(&content);
        summary.roadmap_title = fm
            .get("title")
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .or_else(|| extract_first_h1(&body));
        summary.current_step = fm.get_u32("current_step");
        summary.next_segment = fm
            .get("next_segment")
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);
        roadmap_fm = fm;
    }

    // 2. 统计一层大步骤 `N-*` 与二层分段 `N.M-*`（无子目录时兼容步骤 Frontmatter 内联 `segments[]`）
    let mut step_dirs: Vec<(u32, String, PathBuf)> = Vec::new();
    if let Ok(entries) = fs::read_dir(&steps_root) {
        for entry in entries.flatten() {
            let step_path = entry.path();
            if !step_path.is_dir() {
                continue;
            }
            let Some(step_name) = step_path.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            if let Some(step_id) = parse_step_dir_number(step_name) {
                step_dirs.push((step_id, step_name.to_string(), step_path));
            }
        }
    }
    step_dirs.sort_by_key(|(id, _, _)| *id);

    let mut fallback_step: Option<(u32, String)> = None;
    let mut last_step_info: Option<(u32, String)> = None;
    let mut fallback_next_seg: Option<(String, String)> = None;

    for (step_id, step_name, step_path) in step_dirs {
        summary.total_steps += 1;

        let step_readme_content = fs::read_to_string(step_path.join("README.md")).ok();
        let (step_fm, step_body) = step_readme_content
            .as_deref()
            .map(split_and_parse_frontmatter)
            .unwrap_or_default();

        let (raw_step_status, _) = resolve_readme_status(&step_fm, &step_body);
        let mut any_seg_in_progress = false;

        // 收集该步骤下的 `N.M-*` 分段子目录
        let mut seg_dirs: Vec<((u32, u32), String, String, PathBuf)> = Vec::new();
        if let Ok(seg_entries) = fs::read_dir(&step_path) {
            for seg_entry in seg_entries.flatten() {
                let seg_path = seg_entry.path();
                if !seg_path.is_dir() {
                    continue;
                }
                let Some(seg_name) = seg_path.file_name().and_then(|s| s.to_str()) else {
                    continue;
                };
                if let Some((maj, min, seg_id)) = parse_segment_dir_id(seg_name)
                    && maj == step_id
                {
                    seg_dirs.push(((maj, min), seg_id, seg_name.to_string(), seg_path));
                }
            }
        }
        seg_dirs.sort_by_key(|(key, _, _, _)| *key);

        if !seg_dirs.is_empty() {
            for (_, seg_id, seg_name, seg_path) in seg_dirs {
                summary.total_segments += 1;
                let seg_content = fs::read_to_string(seg_path.join("README.md")).ok();
                let (seg_fm, seg_body) = seg_content
                    .as_deref()
                    .map(split_and_parse_frontmatter)
                    .unwrap_or_default();

                let (raw_seg_status, _) = resolve_readme_status(&seg_fm, &seg_body);
                let seg_status = if raw_seg_status == StepStatus::Planned
                    && active_seg_id.as_deref() == Some(seg_id.as_str())
                {
                    StepStatus::InProgress
                } else {
                    raw_seg_status
                };
                match seg_status {
                    StepStatus::Completed => summary.completed_segments += 1,
                    StepStatus::InProgress => {
                        summary.in_progress_segments += 1;
                        any_seg_in_progress = true;
                    }
                    StepStatus::Planned | StepStatus::Skipped => {}
                }

                let fallback_seg_title = seg_name
                    .split_once('-')
                    .map(|(_, rest)| rest)
                    .unwrap_or(&seg_name);
                let seg_title = resolve_readme_title(&seg_fm, &seg_body, fallback_seg_title);

                if summary.next_segment.as_deref() == Some(seg_id.as_str()) {
                    summary.next_segment_title = Some(seg_title.clone());
                }
                if fallback_next_seg.is_none()
                    && matches!(seg_status, StepStatus::InProgress | StepStatus::Planned)
                {
                    fallback_next_seg = Some((seg_id, seg_title));
                }
            }
        } else {
            // 无子目录时统计步骤 Frontmatter 内联 `segments[]`（与 parser.rs 口径完全一致）
            for item in step_fm.get_list("segments") {
                let Some(seg_id) = item.get("id").map(|s| s.trim()).filter(|s| !s.is_empty())
                else {
                    continue;
                };
                summary.total_segments += 1;
                let raw_seg_status = StepStatus::from_raw(
                    item.get("status").map(String::as_str).unwrap_or(""),
                    item.get("status_label").map(String::as_str).unwrap_or(""),
                );
                let seg_status = if raw_seg_status == StepStatus::Planned
                    && active_seg_id.as_deref() == Some(seg_id)
                {
                    StepStatus::InProgress
                } else {
                    raw_seg_status
                };
                match seg_status {
                    StepStatus::Completed => summary.completed_segments += 1,
                    StepStatus::InProgress => {
                        summary.in_progress_segments += 1;
                        any_seg_in_progress = true;
                    }
                    StepStatus::Planned | StepStatus::Skipped => {}
                }
                let seg_title = item
                    .get("title")
                    .filter(|s| !s.trim().is_empty())
                    .cloned()
                    .unwrap_or_else(|| seg_id.to_string());

                if summary.next_segment.as_deref() == Some(seg_id) {
                    summary.next_segment_title = Some(seg_title.clone());
                }
                if fallback_next_seg.is_none()
                    && matches!(seg_status, StepStatus::InProgress | StepStatus::Planned)
                {
                    fallback_next_seg = Some((seg_id.to_string(), seg_title));
                }
            }
        }

        let step_status = if raw_step_status == StepStatus::Planned
            && (any_seg_in_progress || active_step_id == Some(step_id))
        {
            StepStatus::InProgress
        } else {
            raw_step_status
        };
        match step_status {
            StepStatus::Completed => summary.completed_steps += 1,
            StepStatus::InProgress => summary.in_progress_steps += 1,
            StepStatus::Planned | StepStatus::Skipped => {}
        }

        let fallback_step_title = step_name
            .split_once('-')
            .map(|(_, rest)| rest)
            .unwrap_or(&step_name);
        let step_title = resolve_readme_title(&step_fm, &step_body, fallback_step_title);

        if summary.current_step == Some(step_id) {
            summary.current_step_title = Some(step_title.clone());
        }
        if fallback_step.is_none()
            && matches!(step_status, StepStatus::InProgress | StepStatus::Planned)
        {
            fallback_step = Some((step_id, step_title.clone()));
        }
        last_step_info = Some((step_id, step_title));
    }

    if summary.current_step_title.is_none()
        && let Some((id, title)) = fallback_step.or(last_step_info)
    {
        if summary.current_step.is_none() {
            summary.current_step = Some(id);
        }
        summary.current_step_title = Some(title);
    }
    if summary.next_segment.is_none()
        && let Some((seg_id, seg_title)) = fallback_next_seg
    {
        summary.next_segment = Some(seg_id);
        summary.next_segment_title = Some(seg_title);
    }

    // 3. 复用 fixes.rs 解析器统计未关闭待修复条目数（Open + Partial），与右侧待修复面板 100% 同源
    let fixes_rel = roadmap_fm
        .get_nested("registries", "fixes")
        .unwrap_or("待修复清单/待修复清单.md");
    let fixes_path = steps_root.join(fixes_rel);
    if fixes_path.is_file() {
        summary.open_fixes = parse_fixes_file(&fixes_path)
            .into_iter()
            .filter(|entry| entry.status != FixStatus::Closed)
            .count();
    }

    summary
}

/// 轻量读取 YAML Frontmatter 顶层 `key: value` 对，仅扫描文件开头 `--- ... ---` 区块
pub fn parse_light_frontmatter(content: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let trimmed = content.trim_start_matches('\u{feff}');
    let mut lines = trimmed.lines();
    let Some(first) = lines.next() else {
        return map;
    };
    if first.trim() != "---" {
        return map;
    }

    for line in lines {
        let clean = line.trim_end_matches('\r');
        if clean.trim() == "---" {
            break;
        }
        // 只解析顶层无缩进键值，忽略嵌套对象与注释
        if clean.starts_with(' ') || clean.starts_with('\t') || clean.trim_start().starts_with('#')
        {
            continue;
        }
        if let Some((k, v)) = clean.split_once(':') {
            let key = k.trim();
            let val = v.trim().trim_matches('"').trim_matches('\'').trim();
            if !key.is_empty() {
                map.insert(key.to_string(), val.to_string());
            }
        }
    }
    map
}

/// 统计 `待修复清单.md` 中处于未关闭状态（未修复 + 部分闭环）的条目数（直接复用 `fixes.rs` 解析口径）
pub fn count_open_fixes_light(content: &str) -> usize {
    parse_fixes_markdown(content)
        .into_iter()
        .filter(|entry| entry.status != FixStatus::Closed)
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn strictly_ignores_legacy_steps_paths() {
        let tmp = TempDir::new().unwrap();
        // 仅存在历史目录 .agents/docs/开发步骤，严禁被识别
        fs::create_dir_all(tmp.path().join(".agents").join("docs").join("开发步骤")).unwrap();
        fs::write(
            tmp.path()
                .join(".agents")
                .join("docs")
                .join("开发步骤")
                .join("学习目标实现步骤.md"),
            "---\nschema: agy-steps/v1\nkind: roadmap\ncurrent_step: 1\n---\n",
        )
        .unwrap();

        let summary = probe_steps_summary(tmp.path());
        assert!(!summary.has_steps_dir);
        assert_eq!(summary.total_steps, 0);
    }

    #[test]
    fn probes_current_projects_mgr_repo_accurately() {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let summary = probe_steps_summary(repo_root);
        assert!(summary.has_steps_dir);
        assert_eq!(summary.roadmap_title.as_deref(), Some("学习目标实现步骤"));
        assert!(summary.current_step.is_some_and(|s| s >= 1 && (s as usize) <= summary.total_steps));
        assert!(summary.total_steps >= 11);
        assert!(summary.total_segments >= 34);
        assert_eq!(summary.open_fixes, 0);
    }

    #[test]
    fn counts_inline_segments_and_extracts_step_and_segment_titles() {
        let tmp = TempDir::new().unwrap();
        let steps_root = tmp.path().join(".agents").join("steps");
        fs::create_dir_all(steps_root.join("1-底座/1.1-初始化")).unwrap();
        fs::create_dir_all(steps_root.join("2-次世代表面")).unwrap();

        fs::write(
            steps_root.join("学习目标实现步骤.md"),
            "---\nschema: agy-steps/v1\nkind: roadmap\ntitle: 测试路线图\ncurrent_step: 2\nnext_segment: \"2.2\"\n---\n",
        )
        .unwrap();
        fs::write(
            steps_root.join("1-底座/README.md"),
            "---\nschema: agy-steps/v1\nkind: step\nid: 1\ntitle: 底座\nstatus: completed\n---\n",
        )
        .unwrap();
        fs::write(
            steps_root.join("1-底座/1.1-初始化/README.md"),
            "---\nschema: agy-steps/v1\nkind: segment\nid: \"1.1\"\nstep: 1\ntitle: 初始化\nstatus: completed\n---\n",
        )
        .unwrap();
        fs::write(
            steps_root.join("2-次世代表面/README.md"),
            "---\nschema: agy-steps/v1\nkind: step\nid: 2\ntitle: 次世代表面\nstatus: in_progress\nsegments:\n  - id: \"2.1\"\n    title: 树叶透射\n    status: completed\n  - id: \"2.2\"\n    title: 皮肤次表面散射\n    status: planned\n  - id: \"2.3\"\n    title: 绒毛光泽\n    status: planned\n---\n",
        )
        .unwrap();

        let summary = probe_steps_summary(tmp.path());
        assert!(summary.has_steps_dir);
        assert_eq!(summary.total_steps, 2);
        assert_eq!(summary.completed_steps, 1);
        assert_eq!(summary.in_progress_steps, 1);
        assert_eq!(summary.total_segments, 4);
        assert_eq!(summary.completed_segments, 2);
        assert_eq!(summary.current_step, Some(2));
        assert_eq!(summary.current_step_title.as_deref(), Some("次世代表面"));
        assert_eq!(summary.next_segment.as_deref(), Some("2.2"));
        assert_eq!(summary.next_segment_title.as_deref(), Some("皮肤次表面散射"));
    }

    #[test]
    fn matches_parser_for_plain_markdown_segments_and_placeholder_fixes() {
        let tmp = TempDir::new().unwrap();
        let steps_root = tmp.path().join(".agents").join("steps");
        fs::create_dir_all(steps_root.join("1-底座/1.1-初始化")).unwrap();
        fs::create_dir_all(steps_root.join("1-底座/1.2-纯正文分段")).unwrap();
        fs::create_dir_all(steps_root.join("待修复清单")).unwrap();

        fs::write(
            steps_root.join("学习目标实现步骤.md"),
            "---\nschema: agy-steps/v1\nkind: roadmap\ntitle: 一致性测试\ncurrent_step: 1\nnext_segment: \"\"\n---\n",
        )
        .unwrap();
        fs::write(
            steps_root.join("1-底座/README.md"),
            "---\nschema: agy-steps/v1\nkind: step\nid: 1\ntitle: 底座\nstatus: completed\n---\n",
        )
        .unwrap();
        fs::write(
            steps_root.join("1-底座/1.1-初始化/README.md"),
            "---\nschema: agy-steps/v1\nkind: segment\nid: \"1.1\"\nstep: 1\ntitle: 初始化\nstatus: done\n---\n",
        )
        .unwrap();
        // 无 Frontmatter，仅正文引用状态行（还原 agy-scenes 2.2~5.3 真实格式）
        fs::write(
            steps_root.join("1-底座/1.2-纯正文分段/README.md"),
            "# 1.2 纯正文分段\n\n本段已完成。\n\n> 状态：**✅ 收官（2026-12-21）** ｜ 上级：[步骤 1](../README.md)\n",
        )
        .unwrap();
        fs::write(
            steps_root.join("待修复清单/待修复清单.md"),
            "## 未修复\n| 编号 | 优先级 | 分类 | 状态 | 问题与现象 | 落点 | 方向与结论 |\n|---|---|---|---|---|---|---|\n| — | — | — | — | 暂无未修复登记项 | — | — |\n",
        )
        .unwrap();

        let summary = probe_steps_summary(tmp.path());
        let workspace = crate::steps::parse_steps_workspace_core(tmp.path());

        assert_eq!(summary.total_steps, workspace.steps.len());
        assert_eq!(summary.completed_steps, 1);
        assert_eq!(summary.total_segments, workspace.total_segments());
        assert_eq!(summary.completed_segments, workspace.completed_segments());
        assert_eq!(summary.completed_segments, 2);
        assert_eq!(summary.next_segment, None);
        assert_eq!(summary.open_fixes, 0);
        assert_eq!(workspace.fixes.len(), 0);
    }

    #[test]
    fn counts_open_fixes_table_rows_only() {
        let sample = "\
## 状态与关闭口径
- ⬜ 未修复：示例说明

## 未修复
| 编号 | 优先级 | 分类 | 状态 | 问题与现象 | 落点 | 方向与结论 |
|---|---|---|---|---|---|---|
| F-01 | P1 | UI | ⬜ 未修复 | 窗口缩放偶发裁切 | `ui/src/a.tsx` | 待修 |
| F-02 | P2 | Git | 🟡 部分闭环 | 冲突计数待补充 | `src/git.rs` | 跟进中 |

## 已关闭
| 编号 | 优先级 | 分类 | 状态 | 问题与现象 | 落点 | 方向与结论 |
|---|---|---|---|---|---|---|
| F-00 | P1 | Core | ✅ 已关闭 | 已修复条目 | `src/lib.rs` | 已关 |
";
        assert_eq!(count_open_fixes_light(sample), 2);
    }

    #[test]
    fn promotes_planned_segment_and_step_when_current_branch_matches() {
        let tmp = TempDir::new().unwrap();
        let steps_root = tmp.path().join(".agents").join("steps");
        fs::create_dir_all(steps_root.join("9-渲染/9.4-编辑器")).unwrap();
        fs::write(
            steps_root.join("ROADMAP.md"),
            "---\nschema: agy-steps/v1\nkind: roadmap\ntitle: 测试\ncurrent_step: 9\nnext_segment: \"9.4\"\n---\n",
        )
        .unwrap();
        fs::write(
            steps_root.join("9-渲染/README.md"),
            "---\nschema: agy-steps/v1\nkind: step\nid: 9\ntitle: 渲染\nstatus: planned\n---\n",
        )
        .unwrap();
        fs::write(
            steps_root.join("9-渲染/9.4-编辑器/README.md"),
            "---\nschema: agy-steps/v1\nkind: segment\nid: \"9.4\"\nstep: 9\ntitle: 编辑器\nstatus: planned\nstatus_label: 待开工\n---\n",
        )
        .unwrap();

        let on_main = probe_steps_summary_with_branch(tmp.path(), Some("main"));
        assert_eq!(on_main.in_progress_steps, 0);
        assert_eq!(on_main.in_progress_segments, 0);

        let on_seg = probe_steps_summary_with_branch(tmp.path(), Some("step/9.4"));
        assert_eq!(on_seg.in_progress_steps, 1);
        assert_eq!(on_seg.in_progress_segments, 1);
    }
}
