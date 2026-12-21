//! 轻量开发步骤摘要探测：严格只认 `<项目根>/.agents/steps`，绝不回退扫描其他历史路径。

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::model::StepsSummary;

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

    // 2. 轻量统计一层大步骤 `N-*` 与二层分段 `N.M-*` 的完成进度
    if let Ok(entries) = fs::read_dir(&steps_root) {
        for entry in entries.flatten() {
            let step_path = entry.path();
            if !step_path.is_dir() {
                continue;
            }
            let Some(step_name) = step_path.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            if !is_step_dir_name(step_name) {
                continue;
            }

            summary.total_steps += 1;
            if is_readme_completed(&step_path.join("README.md")) {
                summary.completed_steps += 1;
            }

            if let Ok(seg_entries) = fs::read_dir(&step_path) {
                for seg_entry in seg_entries.flatten() {
                    let seg_path = seg_entry.path();
                    if !seg_path.is_dir() {
                        continue;
                    }
                    let Some(seg_name) = seg_path.file_name().and_then(|s| s.to_str()) else {
                        continue;
                    };
                    if !is_segment_dir_name(seg_name) {
                        continue;
                    }
                    summary.total_segments += 1;
                    if is_readme_completed(&seg_path.join("README.md")) {
                        summary.completed_segments += 1;
                    }
                }
            }
        }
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

fn is_step_dir_name(name: &str) -> bool {
    let Some((prefix, _)) = name.split_once('-') else {
        return false;
    };
    !prefix.is_empty() && prefix.chars().all(|c| c.is_ascii_digit())
}

fn is_segment_dir_name(name: &str) -> bool {
    let Some((prefix, _)) = name.split_once('-') else {
        return false;
    };
    let Some((major, minor)) = prefix.split_once('.') else {
        return false;
    };
    !major.is_empty()
        && !minor.is_empty()
        && major.chars().all(|c| c.is_ascii_digit())
        && minor.chars().all(|c| c.is_ascii_digit())
}

fn is_readme_completed(readme_path: &Path) -> bool {
    let Ok(content) = fs::read_to_string(readme_path) else {
        return false;
    };
    let fm = parse_light_frontmatter(&content);
    matches!(
        fm.get("status").map(String::as_str),
        Some("completed" | "done")
    )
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
        assert!(summary.total_steps >= 10);
        assert!(summary.total_segments >= 31);
        assert_eq!(summary.open_fixes, 0);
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
