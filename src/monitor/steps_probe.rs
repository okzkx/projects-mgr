//! 轻量开发步骤摘要探测：严格只认 `<项目根>/.agents/steps`，绝不回退扫描其他历史路径。

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::model::StepsSummary;
use crate::steps::StepStatus;
use crate::steps::frontmatter::split_and_parse_frontmatter;

/// 严格按单一路径约定探测 `<project_dir>/.agents/steps` 的轻量进度与开放待修复数
pub fn probe_steps_summary(project_dir: &Path) -> StepsSummary {
    let steps_root = project_dir.join(".agents").join("steps");
    if !steps_root.is_dir() {
        return StepsSummary {
            has_steps_dir: false,
            ..Default::default()
        };
    }

    let mut summary = StepsSummary {
        has_steps_dir: true,
        ..Default::default()
    };

    // 1. 定位并轻量读取路线图 Frontmatter
    if let Some(roadmap_path) = find_roadmap_file(&steps_root)
        && let Ok(content) = fs::read_to_string(&roadmap_path)
    {
        let fm = parse_light_frontmatter(&content);
        summary.roadmap_title = fm.get("title").cloned();
        summary.current_step = fm.get("current_step").and_then(|v| v.parse::<u32>().ok());
        summary.next_segment = fm
            .get("next_segment")
            .cloned()
            .filter(|s| !s.is_empty());
    }

    // 2. 轻量统计一层大步骤 `N-*` 与二层分段 `N.M-*`（无子目录时兼容步骤 Frontmatter 内联 `segments[]`）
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
            if let Some(step_id) = parse_step_dir_id(step_name) {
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
        let (step_fm, _) = step_readme_content
            .as_deref()
            .map(split_and_parse_frontmatter)
            .unwrap_or_default();

        let step_status = StepStatus::from_raw(
            step_fm.get("status").unwrap_or(""),
            step_fm.get("status_label").unwrap_or(""),
        );
        match step_status {
            StepStatus::Completed => summary.completed_steps += 1,
            StepStatus::InProgress => summary.in_progress_steps += 1,
            StepStatus::Planned | StepStatus::Skipped => {}
        }

        let step_title = step_fm
            .get("title")
            .filter(|s| !s.trim().is_empty())
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| {
                step_name
                    .split_once('-')
                    .map(|(_, rest)| rest.to_string())
                    .unwrap_or_else(|| step_name.clone())
            });

        if summary.current_step == Some(step_id) {
            summary.current_step_title = Some(step_title.clone());
        }
        if fallback_step.is_none()
            && matches!(step_status, StepStatus::InProgress | StepStatus::Planned)
        {
            fallback_step = Some((step_id, step_title.clone()));
        }
        last_step_info = Some((step_id, step_title));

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
                let (seg_fm, _) = seg_content
                    .as_deref()
                    .map(split_and_parse_frontmatter)
                    .unwrap_or_default();

                let seg_status = StepStatus::from_raw(
                    seg_fm.get("status").unwrap_or(""),
                    seg_fm.get("status_label").unwrap_or(""),
                );
                match seg_status {
                    StepStatus::Completed => summary.completed_segments += 1,
                    StepStatus::InProgress => summary.in_progress_segments += 1,
                    StepStatus::Planned | StepStatus::Skipped => {}
                }

                let seg_title = seg_fm
                    .get("title")
                    .filter(|s| !s.trim().is_empty())
                    .map(ToOwned::to_owned)
                    .unwrap_or_else(|| {
                        seg_name
                            .split_once('-')
                            .map(|(_, rest)| rest.to_string())
                            .unwrap_or_else(|| seg_name.clone())
                    });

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
                let seg_status = StepStatus::from_raw(
                    item.get("status").map(String::as_str).unwrap_or(""),
                    item.get("status_label").map(String::as_str).unwrap_or(""),
                );
                match seg_status {
                    StepStatus::Completed => summary.completed_segments += 1,
                    StepStatus::InProgress => summary.in_progress_segments += 1,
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

    // 3. 轻量统计待修复清单中的未关闭条目数
    let fixes_path = steps_root.join("待修复清单").join("待修复清单.md");
    if fixes_path.is_file()
        && let Ok(content) = fs::read_to_string(&fixes_path)
    {
        summary.open_fixes = count_open_fixes_light(&content);
    }

    summary
}

fn find_roadmap_file(steps_root: &Path) -> Option<PathBuf> {
    let preferred = steps_root.join("学习目标实现步骤.md");
    if preferred.is_file() {
        return Some(preferred);
    }

    let entries = fs::read_dir(steps_root).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file()
            && path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("md"))
            && let Ok(content) = fs::read_to_string(&path)
        {
            let fm = parse_light_frontmatter(&content);
            if fm.get("kind").map(String::as_str) == Some("roadmap") {
                return Some(path);
            }
        }
    }
    None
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

fn parse_step_dir_id(name: &str) -> Option<u32> {
    let (prefix, _) = name.split_once('-')?;
    if prefix.is_empty() || !prefix.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    prefix.parse::<u32>().ok()
}

fn parse_segment_dir_id(name: &str) -> Option<(u32, u32, String)> {
    let (prefix, _) = name.split_once('-')?;
    let (major_s, minor_s) = prefix.split_once('.')?;
    if major_s.is_empty()
        || minor_s.is_empty()
        || !major_s.chars().all(|c| c.is_ascii_digit())
        || !minor_s.chars().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let maj = major_s.parse::<u32>().ok()?;
    let min = minor_s.parse::<u32>().ok()?;
    Some((maj, min, prefix.to_string()))
}

/// 轻量统计 `待修复清单.md` 中处于未关闭状态的表格数据行（跳过说明图例节与已关闭节）
pub fn count_open_fixes_light(content: &str) -> usize {
    let mut in_closed_or_legend_section = false;
    let mut open_count = 0usize;

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if let Some(heading) = line.strip_prefix("## ") {
            let h = heading.trim();
            in_closed_or_legend_section =
                h.contains("已关闭") || h.contains("已修复") || h.contains("状态与关闭口径") || h.contains("口径");
            continue;
        }

        if in_closed_or_legend_section {
            continue;
        }

        // 只统计 Markdown 表格数据行，跳过表头与分隔行
        if line.starts_with('|') && line.ends_with('|') {
            let cells: Vec<&str> = line
                .trim_matches('|')
                .split('|')
                .map(str::trim)
                .collect();
            if cells.len() < 3 {
                continue;
            }
            if cells.iter().all(|c| c.chars().all(|ch| ch == '-' || ch == ':' || ch == ' ')) {
                continue;
            }
            if cells[0] == "编号" || cells.iter().any(|c| *c == "优先级" || *c == "问题与现象")
            {
                continue;
            }

            let joined = cells.join(" ");
            let is_closed = joined.contains("✅")
                || joined.contains("已关闭")
                || joined.contains("已修复")
                || joined.to_ascii_lowercase().contains("closed")
                || joined.to_ascii_lowercase().contains("fixed");
            if !is_closed {
                open_count += 1;
            }
        }
    }

    open_count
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
    fn counts_open_fixes_table_rows_only() {
        let sample = "\
## 状态与关闭口径
- ⬜ 未修复：示例说明

## 未修复
| 编号 | 优先级 | 分类 | 状态 | 问题与现象 |
|---|---|---|---|---|
| F-01 | P1 | UI | ⬜ 未修复 | 窗口缩放偶发裁切 |
| F-02 | P2 | Git | 🟡 部分闭环 | 冲突计数待补充 |

## 已关闭
| 编号 | 优先级 | 分类 | 状态 | 问题与现象 |
|---|---|---|---|---|
| F-00 | P1 | Core | ✅ 已关闭 | 已修复条目 |
";
        assert_eq!(count_open_fixes_light(sample), 2);
    }
}
