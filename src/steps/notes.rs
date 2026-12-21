//! 分类笔记库扫描与三视角归类（按专题 / 按步骤 / 按类型）；严禁将任何 `施工计划` 或 `N.M.K-*` 日志混入笔记库。

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::files::{assert_inside_root, to_rel_posix_path};
use crate::steps::model::{NoteItem, StepDocKind, StepNode, StepStatus};
use crate::steps::parser::is_substep_log_filename;

/// 笔记库三种归类视角
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NoteGroupMode {
    #[default]
    ByTopic,
    ByStep,
    ByKind,
}

impl NoteGroupMode {
    pub fn label_cn(self) -> &'static str {
        match self {
            Self::ByTopic => "按专题",
            Self::ByStep => "按步骤",
            Self::ByKind => "按类型",
        }
    }
}

/// 收集步骤内的非施工计划文档（调研/验收/设计）以及可选 `notes_root` 目录下的项目笔记
pub fn collect_categorized_notes(
    project_root: &Path,
    steps_dir: &Path,
    notes_root_decl: Option<&str>,
    steps: &[StepNode],
) -> Vec<NoteItem> {
    let mut notes = Vec::new();

    // 1. 收集大步骤与分段内的非 `施工计划` 文档
    for step in steps {
        let step_completed = step.status == StepStatus::Completed;
        for doc in &step.docs {
            if doc.kind == StepDocKind::Plan {
                continue;
            }
            notes.push(NoteItem {
                title: doc.title.clone(),
                rel_path: doc.rel_path.clone(),
                abs_path: doc.abs_path.clone(),
                kind: doc.kind,
                topic_group: format!("步骤 {}：{}", step.id, step.title),
                step_id: Some(step.id),
                step_title: Some(step.title.clone()),
                step_completed,
                segment_id: None,
            });
        }
        for seg in &step.segments {
            for doc in &seg.docs {
                if doc.kind == StepDocKind::Plan {
                    continue;
                }
                notes.push(NoteItem {
                    title: doc.title.clone(),
                    rel_path: doc.rel_path.clone(),
                    abs_path: doc.abs_path.clone(),
                    kind: doc.kind,
                    topic_group: format!("步骤 {}：{}", step.id, step.title),
                    step_id: Some(step.id),
                    step_title: Some(step.title.clone()),
                    step_completed,
                    segment_id: Some(seg.id.clone()),
                });
            }
        }
    }

    // 2. 若路线图显式声明 `notes_root` 且严格位于项目根内，递归扫描其下的项目笔记
    if let Some(decl) = notes_root_decl
        && !decl.trim().is_empty()
    {
        let joined = steps_dir.join(decl.trim());
        let rel_candidate = joined
            .strip_prefix(project_root)
            .ok()
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .unwrap_or_else(|| decl.trim().to_string());
        if let Ok(safe_dir) = assert_inside_root(project_root, &rel_candidate)
            && safe_dir.is_dir()
        {
            scan_notes_root_recursive(project_root, &safe_dir, &safe_dir, &mut notes);
        }
    }

    // 去重并稳定排序
    notes.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    notes.dedup_by(|a, b| a.rel_path == b.rel_path);
    notes
}

fn scan_notes_root_recursive(
    project_root: &Path,
    notes_root: &Path,
    cur_dir: &Path,
    out: &mut Vec<NoteItem>,
) {
    let Ok(entries) = fs::read_dir(cur_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || name == "_assets" {
            continue;
        }
        if p.is_dir() {
            scan_notes_root_recursive(project_root, notes_root, &p, out);
            continue;
        }
        if !name.to_ascii_lowercase().ends_with(".md")
            || name.eq_ignore_ascii_case("README.md")
            || is_substep_log_filename(&name)
        {
            continue;
        }
        let kind = StepDocKind::classify_filename(&name);
        if kind == StepDocKind::Plan {
            continue;
        }
        let Ok(rel_path) = to_rel_posix_path(project_root, &p) else {
            continue;
        };
        let topic_group = p
            .strip_prefix(notes_root)
            .ok()
            .and_then(|rel| rel.components().next())
            .and_then(|c| {
                let s = c.as_os_str().to_string_lossy().to_string();
                if s.to_ascii_lowercase().ends_with(".md") {
                    None
                } else {
                    Some(s)
                }
            })
            .unwrap_or_else(|| "通用项目笔记".to_string());

        out.push(NoteItem {
            title: name.trim_end_matches(".md").to_string(),
            rel_path,
            abs_path: p,
            kind,
            topic_group,
            step_id: None,
            step_title: None,
            step_completed: false,
            segment_id: None,
        });
    }
}

/// 按所选视角将笔记集合分组返回 `(分组标题, 组内条目列表)`
pub fn group_notes(notes: &[NoteItem], mode: NoteGroupMode) -> Vec<(String, Vec<NoteItem>)> {
    let mut map: BTreeMap<String, Vec<NoteItem>> = BTreeMap::new();
    for item in notes {
        let key = match mode {
            NoteGroupMode::ByTopic => item.topic_group.clone(),
            NoteGroupMode::ByStep => match (item.step_id, item.step_title.as_deref()) {
                (Some(id), Some(title)) => format!("步骤 {id:02} · {title}"),
                _ => "项目级独立笔记".to_string(),
            },
            NoteGroupMode::ByKind => item.kind.label_cn().to_string(),
        };
        map.entry(key).or_default().push(item.clone());
    }
    map.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::steps::model::StepDocRef;
    use tempfile::tempdir;

    #[test]
    fn excludes_construction_plans_and_groups_across_all_three_modes() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        let steps_dir = root.join(".agents/steps");
        let notes_dir = root.join(".agents/docs/渲染专题");
        fs::create_dir_all(&steps_dir).unwrap();
        fs::create_dir_all(&notes_dir).unwrap();
        fs::write(notes_dir.join("GPUI布局调研.md"), "# 调研\n").unwrap();
        fs::write(notes_dir.join("施工计划：绝不能混入.md"), "# 计划\n").unwrap();

        let step = StepNode {
            id: 1,
            title: "工程底座".to_string(),
            milestone: Some("M1".to_string()),
            dir_name: "1-工程底座".to_string(),
            readme_rel_path: None,
            status: StepStatus::Completed,
            status_label: "全段收官".to_string(),
            summary: String::new(),
            updated_at: None,
            plan_md: String::new(),
            result_md: String::new(),
            segments: Vec::new(),
            docs: vec![
                StepDocRef {
                    title: "施工计划：工程底座".to_string(),
                    rel_path: ".agents/steps/1-工程底座/施工计划：工程底座.md".to_string(),
                    abs_path: steps_dir.join("1-工程底座/施工计划：工程底座.md"),
                    kind: StepDocKind::Plan,
                    step_id: Some(1),
                    segment_id: None,
                },
                StepDocRef {
                    title: "DPI压测报告".to_string(),
                    rel_path: ".agents/steps/1-工程底座/DPI压测报告.md".to_string(),
                    abs_path: steps_dir.join("1-工程底座/DPI压测报告.md"),
                    kind: StepDocKind::Report,
                    step_id: Some(1),
                    segment_id: None,
                },
            ],
        };

        let items = collect_categorized_notes(root, &steps_dir, Some("../docs"), &[step]);
        assert_eq!(items.len(), 2);
        assert!(items.iter().all(|n| n.kind != StepDocKind::Plan));

        assert_eq!(group_notes(&items, NoteGroupMode::ByTopic).len(), 2);
        assert_eq!(group_notes(&items, NoteGroupMode::ByStep).len(), 2);
        assert_eq!(group_notes(&items, NoteGroupMode::ByKind).len(), 2);
    }
}
