//! 严格只认 `<项目根>/.agents/steps` 的路线图、步骤、分段与 `N.M.K` 任务表解析器。
//!
//! 工程铁律：运行时严格只检查 `<项目根>/.agents/steps`，绝不回退扫描 `.agents/docs/开发步骤`、`docs/steps` 或 `.agents/steps.json`。

use std::fs;
use std::path::{Path, PathBuf};

use crate::files::{assert_inside_root, to_rel_posix_path};
use crate::steps::extensions::parse_extensions_file;
use crate::steps::fixes::parse_fixes_file;
use crate::steps::frontmatter::{FrontmatterData, split_and_parse_frontmatter};
use crate::steps::model::{
    SegmentNode, StepDocKind, StepDocRef, StepNode, StepStatus, StepsWorkspaceData, SubTaskRow,
};
use crate::steps::notes::collect_categorized_notes_bundle;

/// 路线图正本候选文件名（按规范优先级匹配）
const ROADMAP_CANDIDATES: &[&str] = &[
    "学习目标实现步骤.md",
    "开发目标实现步骤.md",
    "ROADMAP.md",
    "README.md",
];

/// 解析单个项目根目录下的 `.agents/steps`（严格单路径，绝不回退任何历史路径）。
pub fn parse_steps_workspace_core(project_root: &Path) -> StepsWorkspaceData {
    let steps_dir = project_root.join(".agents").join("steps");
    if !steps_dir.is_dir() {
        return StepsWorkspaceData {
            project_root: project_root.to_path_buf(),
            has_steps_dir: false,
            ..Default::default()
        };
    }

    let mut data = StepsWorkspaceData {
        project_root: project_root.to_path_buf(),
        has_steps_dir: true,
        steps_dir: Some(steps_dir.clone()),
        ..Default::default()
    };

    // 1. 解析路线图正本（优先规范候选名，其次扫描根目录 `kind: roadmap`）
    let roadmap_file = find_roadmap_file(&steps_dir);

    let mut roadmap_fm = FrontmatterData::default();
    if let Some(rm_path) = roadmap_file {
        data.roadmap_rel_path = to_rel_posix_path(project_root, &rm_path).ok();
        if let Ok(content) = fs::read_to_string(&rm_path) {
            let (fm, body) = split_and_parse_frontmatter(&content);
            data.title = fm
                .get("title")
                .map(ToOwned::to_owned)
                .or_else(|| extract_first_h1(&body))
                .unwrap_or_else(|| "开发路线图".to_string());
            data.subtitle = fm.get("subtitle").unwrap_or("").to_string();
            data.updated_at = fm.get("updated_at").map(ToOwned::to_owned);
            data.current_step = fm.get_u32("current_step");
            data.next_segment = fm.get("next_segment").map(ToOwned::to_owned);
            roadmap_fm = fm;
        }
    } else {
        data.title = "开发路线图".to_string();
    }

    // 解析两大登记处（待修复清单 + 外置拓展需求）
    let fixes_rel_in_steps = roadmap_fm
        .get_nested("registries", "fixes")
        .unwrap_or("待修复清单/待修复清单.md");
    let fixes_abs = steps_dir.join(fixes_rel_in_steps);
    if fixes_abs.is_file() {
        data.fixes_rel_path = to_rel_posix_path(project_root, &fixes_abs).ok();
        data.fixes = parse_fixes_file(&fixes_abs);
    }

    let ext_rel_in_steps = roadmap_fm
        .get_nested("registries", "extensions")
        .unwrap_or("外置拓展需求/外置拓展需求.md");
    let ext_abs = steps_dir.join(ext_rel_in_steps);
    if ext_abs.is_file() {
        data.extensions_rel_path = to_rel_posix_path(project_root, &ext_abs).ok();
        let (exts, promoted) = parse_extensions_file(&ext_abs);
        data.extensions = exts;
        data.promoted_extensions = promoted;
    }

    // 2. 扫描 `N-*` 大步骤目录（按数字升序）
    let mut step_dirs: Vec<(u32, String, PathBuf)> = Vec::new();
    if let Ok(entries) = fs::read_dir(&steps_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let dir_name = entry.file_name().to_string_lossy().to_string();
            if let Some(step_id) = parse_step_dir_number(&dir_name) {
                step_dirs.push((step_id, dir_name, path));
            }
        }
    }
    step_dirs.sort_by_key(|(id, _, _)| *id);

    for (step_id, dir_name, step_path) in step_dirs {
        data.steps
            .push(parse_step_directory(project_root, step_id, &dir_name, &step_path));
    }

    // 3. 收集分类笔记（`notes_root` 多级专题与 README 排序优先 + 步骤内附带文档，严格排除所有施工计划）
    let notes_root_decl = roadmap_fm.get("notes_root");
    let notes_bundle =
        collect_categorized_notes_bundle(project_root, &steps_dir, notes_root_decl, &data.steps);
    data.notes = notes_bundle.notes;
    data.note_folder_readmes = notes_bundle.folder_readmes;
    data.note_folder_orders = notes_bundle.folder_orders;

    data
}

fn parse_step_directory(
    project_root: &Path,
    step_id: u32,
    dir_name: &str,
    step_path: &Path,
) -> StepNode {
    let readme_path = step_path.join("README.md");
    let (fm, body) = if readme_path.is_file() {
        fs::read_to_string(&readme_path)
            .map(|c| split_and_parse_frontmatter(&c))
            .unwrap_or_default()
    } else {
        (FrontmatterData::default(), String::new())
    };

    let fallback_title = dir_name
        .split_once('-')
        .map(|(_, rest)| rest)
        .unwrap_or(dir_name)
        .to_string();
    let title = resolve_readme_title(&fm, &body, &fallback_title);
    let milestone = fm.get("milestone").map(ToOwned::to_owned);
    let (status, status_label) = resolve_readme_status(&fm, &body);
    let summary = fm.get("summary").unwrap_or("").to_string();
    let updated_at = fm
        .get("updated_at")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);
    let plan_md = extract_h2_section(&body, "计划");
    let result_md = extract_h2_section(&body, "结果");

    // 扫描 `N.M-*` 分段子目录（按数字升序；存在子目录时忽略内联 `segments[]`）
    let mut seg_dirs: Vec<((u32, u32), String, String, PathBuf)> = Vec::new();
    if let Ok(entries) = fs::read_dir(step_path) {
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_dir() {
                continue;
            }
            let seg_dir_name = entry.file_name().to_string_lossy().to_string();
            if let Some((maj, min, seg_id)) = parse_segment_dir_id(&seg_dir_name)
                && maj == step_id
            {
                seg_dirs.push(((maj, min), seg_id, seg_dir_name, p));
            }
        }
    }
    seg_dirs.sort_by_key(|(key, _, _, _)| *key);

    let segments: Vec<SegmentNode> = if !seg_dirs.is_empty() {
        seg_dirs
            .into_iter()
            .map(|(_, seg_id, seg_dir_name, seg_path)| {
                parse_segment_directory(project_root, step_id, &seg_id, &seg_dir_name, &seg_path)
            })
            .collect()
    } else {
        // 无子目录时回退读取步骤 Frontmatter 内联 `segments[]`（保留 plan_doc 与 summary）
        fm.get_list("segments")
            .iter()
            .filter_map(|item| {
                let seg_id = item.get("id")?.trim().to_string();
                if seg_id.is_empty() {
                    return None;
                }
                let seg_title = item.get("title").cloned().unwrap_or_else(|| seg_id.clone());
                let st_raw = item.get("status").map(String::as_str).unwrap_or("");
                let st_lbl = item.get("status_label").map(String::as_str).unwrap_or("");
                let st = StepStatus::from_raw(st_raw, st_lbl);

                let mut seg_docs = Vec::new();
                let explicit_plan_doc = item.get("plan_doc").and_then(|raw_path| {
                    let doc = resolve_frontmatter_doc_ref(
                        project_root,
                        step_path,
                        None,
                        raw_path,
                        StepDocKind::Plan,
                        Some(step_id),
                        Some(seg_id.clone()),
                    )?;
                    let rel = doc.rel_path.clone();
                    push_unique_doc(&mut seg_docs, doc);
                    Some(rel)
                });

                Some(SegmentNode {
                    id: seg_id,
                    step_id,
                    title: seg_title,
                    dir_name: String::new(),
                    readme_rel_path: None,
                    status: st,
                    status_label: if st_lbl.is_empty() {
                        st.label_cn().to_string()
                    } else {
                        st_lbl.to_string()
                    },
                    summary: item.get("summary").cloned().unwrap_or_default(),
                    result_summary: item.get("result_summary").cloned().unwrap_or_default(),
                    plan_md: String::new(),
                    result_md: String::new(),
                    explicit_plan_doc,
                    tasks: Vec::new(),
                    docs: seg_docs,
                })
            })
            .collect()
    };

    let mut docs = scan_extra_md_docs(project_root, step_path, Some(step_id), None);
    // 合并步骤 Frontmatter 显式登记的跨目录/本目录文档（docs.plans / designs / research / reports）
    for (list_key, kind) in [
        ("docs.plans", StepDocKind::Plan),
        ("docs.designs", StepDocKind::Design),
        ("docs.research", StepDocKind::Research),
        ("docs.reports", StepDocKind::Report),
    ] {
        for item in fm.get_list(list_key) {
            let Some(raw_path) = item.get("path") else {
                continue;
            };
            if let Some(doc) = resolve_frontmatter_doc_ref(
                project_root,
                step_path,
                item.get("title").map(String::as_str),
                raw_path,
                kind,
                Some(step_id),
                None,
            ) {
                push_unique_doc(&mut docs, doc);
            }
        }
    }

    StepNode {
        id: step_id,
        title,
        milestone,
        dir_name: dir_name.to_string(),
        readme_rel_path: readme_path
            .is_file()
            .then(|| to_rel_posix_path(project_root, &readme_path).ok())
            .flatten(),
        status,
        status_label,
        summary,
        updated_at,
        plan_md,
        result_md,
        segments,
        docs,
    }
}

fn parse_segment_directory(
    project_root: &Path,
    step_id: u32,
    seg_id: &str,
    seg_dir_name: &str,
    seg_path: &Path,
) -> SegmentNode {
    let readme_path = seg_path.join("README.md");
    let (fm, body) = if readme_path.is_file() {
        fs::read_to_string(&readme_path)
            .map(|c| split_and_parse_frontmatter(&c))
            .unwrap_or_default()
    } else {
        (FrontmatterData::default(), String::new())
    };

    let fallback_title = seg_dir_name
        .split_once('-')
        .map(|(_, rest)| rest)
        .unwrap_or(seg_dir_name)
        .to_string();
    let title = resolve_readme_title(&fm, &body, &fallback_title);
    let (status, status_label) = resolve_readme_status(&fm, &body);
    let summary = fm.get("summary").unwrap_or("").to_string();
    let plan_md = extract_h2_section(&body, "计划");
    let result_md = extract_h2_section(&body, "结果");
    let result_summary = extract_concise_result_summary(&result_md);
    let tasks_section = extract_h2_section(&body, "任务与记录");
    let tasks = parse_subtask_table(&tasks_section);
    let mut docs = scan_extra_md_docs(
        project_root,
        seg_path,
        Some(step_id),
        Some(seg_id.to_string()),
    );
    // 合并分段 Frontmatter 声明的 research_docs[]
    for item in fm.get_list("research_docs") {
        let Some(raw_path) = item.get("path") else {
            continue;
        };
        if let Some(doc) = resolve_frontmatter_doc_ref(
            project_root,
            seg_path,
            item.get("title").map(String::as_str),
            raw_path,
            StepDocKind::Research,
            Some(step_id),
            Some(seg_id.to_string()),
        ) {
            push_unique_doc(&mut docs, doc);
        }
    }
    let explicit_plan_doc = fm.get("plan_doc").and_then(|raw_path| {
        let doc = resolve_frontmatter_doc_ref(
            project_root,
            seg_path,
            None,
            raw_path,
            StepDocKind::Plan,
            Some(step_id),
            Some(seg_id.to_string()),
        )?;
        let rel = doc.rel_path.clone();
        push_unique_doc(&mut docs, doc);
        Some(rel)
    });

    SegmentNode {
        id: seg_id.to_string(),
        step_id,
        title,
        dir_name: seg_dir_name.to_string(),
        readme_rel_path: readme_path
            .is_file()
            .then(|| to_rel_posix_path(project_root, &readme_path).ok())
            .flatten(),
        status,
        status_label,
        summary,
        result_summary,
        plan_md,
        result_md,
        explicit_plan_doc,
        tasks,
        docs,
    }
}

/// 扫描步骤或分段目录内的额外 Markdown 文档（排除 `README.md` 与 `N.M.K-*` 历史日志）
fn scan_extra_md_docs(
    project_root: &Path,
    dir: &Path,
    step_id: Option<u32>,
    segment_id: Option<String>,
) -> Vec<StepDocRef> {
    let mut docs = Vec::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return docs;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let fname = entry.file_name().to_string_lossy().to_string();
        if !fname.to_ascii_lowercase().ends_with(".md") {
            continue;
        }
        if fname.eq_ignore_ascii_case("README.md") || is_substep_log_filename(&fname) {
            continue;
        }
        let kind = StepDocKind::classify_filename(&fname);
        let title = fname.trim_end_matches(".md").to_string();
        let Ok(rel_path) = to_rel_posix_path(project_root, &p) else {
            continue;
        };
        docs.push(StepDocRef {
            title,
            rel_path,
            abs_path: p,
            kind,
            step_id,
            segment_id: segment_id.clone(),
        });
    }
    docs.sort_by(|a, b| a.title.cmp(&b.title));
    docs
}

/// 解析 3～5 列 `## 任务与记录` Markdown 表格，按表头语义自动映射编号/计划/结果/记录列
pub fn parse_subtask_table(section_md: &str) -> Vec<SubTaskRow> {
    let lines: Vec<&str> = section_md
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with('|'))
        .collect();
    if lines.len() < 3 {
        return Vec::new();
    }

    let headers = split_md_table_row(lines[0]);
    if headers.len() < 3 {
        return Vec::new();
    }

    let mut id_col = 0usize;
    let mut plan_col = 1usize;
    let mut result_col = 2usize;
    let mut record_col = headers.len().checked_sub(1);

    for (idx, h) in headers.iter().enumerate() {
        let hl = h.to_ascii_lowercase();
        if h.contains("编号") || hl == "id" || h.contains("任务") && idx == 0 {
            id_col = idx;
        } else if h.contains("打算") || h.contains("计划") || h.contains("内容") || hl.contains("plan") {
            plan_col = idx;
        } else if h.contains("结果") || h.contains("状态") || hl.contains("result") {
            result_col = idx;
        } else if h.contains("记录") || h.contains("提交") || hl.contains("commit") {
            record_col = Some(idx);
        }
    }

    let mut rows = Vec::new();
    for line in lines.iter().skip(2) {
        if is_separator_row(line) {
            continue;
        }
        let cells = split_md_table_row(line);
        if cells.len() < 3 {
            continue;
        }
        let id = cells
            .get(id_col)
            .map(|s| s.trim_matches('`').trim().to_string())
            .unwrap_or_default();
        if id.is_empty() {
            continue;
        }
        let plan = cells.get(plan_col).cloned().unwrap_or_default();
        let result = cells.get(result_col).cloned().unwrap_or_default();
        let record = record_col
            .and_then(|c| if c != result_col { cells.get(c) } else { None })
            .cloned()
            .unwrap_or_default();
        rows.push(SubTaskRow {
            id,
            plan,
            result,
            record,
        });
    }
    rows
}

pub fn split_md_table_row(line: &str) -> Vec<String> {
    let trimmed = line.trim().trim_start_matches('|').trim_end_matches('|');
    trimmed
        .split('|')
        .map(|cell| cell.trim().to_string())
        .collect()
}

pub fn is_separator_row(line: &str) -> bool {
    let trimmed = line.trim().trim_matches('|');
    !trimmed.is_empty()
        && trimmed
            .chars()
            .all(|c| matches!(c, '-' | ':' | '|' | ' '))
}

pub fn extract_h2_section(md: &str, heading_keyword: &str) -> String {
    let mut in_section = false;
    let mut buf = Vec::new();
    for raw_line in md.lines() {
        let trimmed = raw_line.trim();
        if let Some(rest) = trimmed.strip_prefix("## ") {
            if in_section {
                break;
            }
            if rest.trim().contains(heading_keyword) {
                in_section = true;
            }
            continue;
        }
        if in_section {
            buf.push(raw_line);
        }
    }
    buf.join("\n").trim().to_string()
}

/// 查找 `.agents/steps` 下的路线图正本文件（按规范候选名优先，否则扫描根目录 `kind: roadmap`）
pub(crate) fn find_roadmap_file(steps_dir: &Path) -> Option<PathBuf> {
    if let Some(found) = ROADMAP_CANDIDATES
        .iter()
        .map(|name| steps_dir.join(name))
        .find(|p| p.is_file())
    {
        return Some(found);
    }

    let entries = fs::read_dir(steps_dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file()
            && path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("md"))
            && let Ok(content) = fs::read_to_string(&path)
        {
            let (fm, _) = split_and_parse_frontmatter(&content);
            if fm.get("kind") == Some("roadmap") {
                return Some(path);
            }
        }
    }
    None
}

/// 统一按 Frontmatter 优先、正文首 H1 其次、回退标题兜底提取步骤/分段标题
pub(crate) fn resolve_readme_title(fm: &FrontmatterData, body: &str, fallback: &str) -> String {
    fm.get("title")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .or_else(|| extract_first_h1(body))
        .unwrap_or_else(|| fallback.to_string())
}

/// 统一按 Frontmatter `status` / `status_label` 优先、正文 `> 状态：...` 引用行兜底解析状态（左右监控与详情 100% 同源）
pub(crate) fn resolve_readme_status(fm: &FrontmatterData, body: &str) -> (StepStatus, String) {
    let raw_status = fm.get("status").unwrap_or("");
    let raw_label = fm
        .get("status_label")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .or_else(|| extract_quote_status(body))
        .unwrap_or_default();
    let status = StepStatus::from_raw(raw_status, &raw_label);
    let status_label = if raw_label.is_empty() {
        status.label_cn().to_string()
    } else {
        raw_label
    };
    (status, status_label)
}

pub(crate) fn extract_first_h1(md: &str) -> Option<String> {
    md.lines()
        .map(str::trim)
        .find_map(|l| l.strip_prefix("# ").map(|t| t.trim().to_string()))
        .filter(|s| !s.is_empty())
}

pub(crate) fn extract_quote_status(md: &str) -> Option<String> {
    md.lines().map(str::trim).find_map(|l| {
        if l.starts_with('>') && l.contains("状态") {
            Some(l.to_string())
        } else {
            None
        }
    })
}

pub(crate) fn parse_step_dir_number(dir_name: &str) -> Option<u32> {
    let (prefix, _) = dir_name.split_once('-')?;
    if prefix.is_empty() || !prefix.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    prefix.parse::<u32>().ok()
}

pub(crate) fn parse_segment_dir_id(dir_name: &str) -> Option<(u32, u32, String)> {
    let (prefix, _) = dir_name.split_once('-')?;
    let (maj_s, min_s) = prefix.split_once('.')?;
    if maj_s.is_empty()
        || min_s.is_empty()
        || !maj_s.chars().all(|c| c.is_ascii_digit())
        || !min_s.chars().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let maj = maj_s.parse::<u32>().ok()?;
    let min = min_s.parse::<u32>().ok()?;
    Some((maj, min, format!("{maj}.{min}")))
}

/// 按相对路径解析 Frontmatter 登记的文档引用，严格校验目标必须位于项目根目录内且真实存在。
fn resolve_frontmatter_doc_ref(
    project_root: &Path,
    base_dir: &Path,
    title_opt: Option<&str>,
    raw_rel_path: &str,
    kind: StepDocKind,
    step_id: Option<u32>,
    segment_id: Option<String>,
) -> Option<StepDocRef> {
    let trimmed = raw_rel_path.trim();
    if trimmed.is_empty() {
        return None;
    }
    let decoded = trimmed.replace("%20", " ");
    let candidate = base_dir.join(&decoded);
    let candidate_str = candidate.to_string_lossy();
    let safe_abs = assert_inside_root(project_root, &candidate_str).ok()?;
    if !safe_abs.is_file() {
        return None;
    }
    let rel_path = to_rel_posix_path(project_root, &safe_abs).ok()?;
    let fallback_title = safe_abs
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(trimmed)
        .to_string();
    let title = title_opt
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .unwrap_or(fallback_title);
    Some(StepDocRef {
        title,
        rel_path,
        abs_path: safe_abs,
        kind,
        step_id,
        segment_id,
    })
}

fn push_unique_doc(docs: &mut Vec<StepDocRef>, item: StepDocRef) {
    if !docs
        .iter()
        .any(|existing| existing.rel_path.eq_ignore_ascii_case(&item.rel_path))
    {
        docs.push(item);
    }
}

/// 从分段的 `## 结果` 正文中提取精炼可读摘要（首段非空文本）
fn extract_concise_result_summary(result_md: &str) -> String {
    let mut lines = Vec::new();
    for raw in result_md.lines() {
        let line = raw.trim();
        if line.is_empty() {
            if !lines.is_empty() {
                break;
            }
            continue;
        }
        if line.starts_with('#') || line.starts_with('|') || line.starts_with("```") {
            if !lines.is_empty() {
                break;
            }
            continue;
        }
        lines.push(line);
        if lines.len() >= 3 {
            break;
        }
    }
    lines.join(" ")
}

/// 识别并排除类似 `1.2.3-记录.md` 的历史小步日志文件
pub fn is_substep_log_filename(file_name: &str) -> bool {
    let stem = file_name.trim_end_matches(".md");
    let prefix = stem.split(['-', '_', ' ']).next().unwrap_or("");
    let parts: Vec<&str> = prefix.split('.').collect();
    parts.len() == 3 && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn strictly_rejects_legacy_steps_dirs_when_dot_agents_steps_missing() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join(".agents/docs/开发步骤")).unwrap();
        fs::write(
            root.join(".agents/docs/开发步骤/学习目标实现步骤.md"),
            "# 旧目录路线图\n",
        )
        .unwrap();
        fs::create_dir_all(root.join("docs/steps")).unwrap();
        fs::write(root.join("docs/steps/ROADMAP.md"), "# 另一旧目录\n").unwrap();

        let parsed = parse_steps_workspace_core(root);
        assert!(!parsed.has_steps_dir);
        assert!(parsed.steps.is_empty());
    }

    #[test]
    fn parses_plain_markdown_fallback_3_4_5_col_tables_and_subdir_priority() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        let step1 = root.join(".agents/steps/1-基础架构");
        let seg11 = step1.join("1.1-脚手架");
        fs::create_dir_all(&seg11).unwrap();
        fs::write(
            root.join(".agents/steps/ROADMAP.md"),
            "# 无Frontmatter纯Markdown路线图\n",
        )
        .unwrap();
        // 步骤含内联 segments[]，但同时存在真实子目录 1.1-脚手架，必须优先子目录
        fs::write(
            step1.join("README.md"),
            "---\nschema: agy-steps/v1\nid: 1\ntitle: 基础架构\nstatus: in_progress\nsegments:\n  - id: \"1.9\"\n    title: 应被忽略的内联段\n---\n\n## 计划\n搭架子\n\n## 结果\n进行中\n",
        )
        .unwrap();
        fs::write(
            seg11.join("README.md"),
            "# 1.1 脚手架\n> 状态：**✅ 收官**\n\n## 计划\n初始化\n\n## 结果\n已完成\n\n## 任务与记录\n| 编号 | 打算做什么 | 结果 | 记录 |\n|---|---|---|---|\n| 1.1.1 | 搭骨架 | 完成 | `abc1234` |\n",
        )
        .unwrap();
        fs::write(seg11.join("施工计划：脚手架.md"), "# 计划\n").unwrap();
        fs::write(seg11.join("1.1.1-旧日志.md"), "# 应被排除\n").unwrap();

        let ws = parse_steps_workspace_core(root);
        assert!(ws.has_steps_dir);
        assert_eq!(ws.title, "无Frontmatter纯Markdown路线图");
        assert_eq!(ws.steps.len(), 1);
        assert_eq!(ws.steps[0].segments.len(), 1);
        assert_eq!(ws.steps[0].segments[0].id, "1.1");
        assert_eq!(ws.steps[0].segments[0].status, StepStatus::Completed);
        assert_eq!(ws.steps[0].segments[0].tasks.len(), 1);
        assert_eq!(ws.steps[0].segments[0].tasks[0].id, "1.1.1");
        assert_eq!(ws.steps[0].segments[0].docs.len(), 1);
        assert_eq!(ws.steps[0].segments[0].docs[0].kind, StepDocKind::Plan);

        // 3 列与 5 列表格解析兼容
        let t3 = parse_subtask_table("| 编号 | 计划 | 结果 |\n|---|---|---|\n| 1.1.2 | 做B | 完成 |");
        assert_eq!(t3.len(), 1);
        assert_eq!(t3[0].id, "1.1.2");
        assert_eq!(t3[0].result, "完成");

        let t5 = parse_subtask_table(
            "| 编号 | 阶段 | 打算做什么 | 结果 | 提交记录 |\n|---|---|---|---|---|\n| 1.1.3 | 核心 | 做C | OK | `def5678` |",
        );
        assert_eq!(t5.len(), 1);
        assert_eq!(t5[0].plan, "做C");
        assert_eq!(t5[0].record, "`def5678`");
    }

    #[test]
    fn parses_inline_segment_plan_doc_cross_dir_frontmatter_docs_and_blocks_escape() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        let step19 = root.join(".agents/steps/19-次世代表面");
        let research_dir = root.join(".agents/docs/笔记/光照与材质");
        fs::create_dir_all(&step19).unwrap();
        fs::create_dir_all(&research_dir).unwrap();

        fs::write(
            root.join(".agents/steps/学习目标实现步骤.md"),
            "---\nschema: agy-steps/v1\nkind: roadmap\ntitle: 测试\ncurrent_step: 19\n---\n",
        )
        .unwrap();
        fs::write(step19.join("施工计划：次世代表面.md"), "# 施工计划\n").unwrap();
        fs::write(research_dir.join("Filament BRDF参考.md"), "# BRDF\n").unwrap();
        fs::write(
            step19.join("README.md"),
            "---\nschema: agy-steps/v1\nkind: step\nid: 19\ntitle: 次世代表面\nstatus: planned\nupdated_at: \"2026-12-19\"\ndocs:\n  plans:\n    - title: 施工计划：次世代表面\n      path: 施工计划：次世代表面.md\n  research:\n    - title: Filament BRDF 参考\n      path: ../../docs/笔记/光照与材质/Filament BRDF参考.md\n    - title: 越界文档\n      path: ../../../../../outside.md\nsegments:\n  - id: \"19.3\"\n    title: 皮肤次表面散射\n    status: planned\n    summary: 落地分离式屏幕空间次表面散射\n    plan_doc: 施工计划：次世代表面.md\n---\n\n## 计划\n总计划\n\n## 结果\n尚未开工。\n",
        )
        .unwrap();

        let ws = parse_steps_workspace_core(root);
        assert_eq!(ws.steps.len(), 1);
        let st = &ws.steps[0];
        assert_eq!(st.updated_at.as_deref(), Some("2026-12-19"));
        // 1 篇计划 + 1 篇合法跨目录调研，越界路径被安全拦截
        assert_eq!(st.docs.len(), 2);
        assert!(st.docs.iter().any(|d| d.kind == StepDocKind::Research && d.title == "Filament BRDF 参考"));
        assert!(!st.docs.iter().any(|d| d.title == "越界文档"));

        assert_eq!(st.segments.len(), 1);
        let seg = &st.segments[0];
        assert_eq!(seg.id, "19.3");
        assert_eq!(seg.summary, "落地分离式屏幕空间次表面散射");
        assert_eq!(
            seg.plan_doc_rel_path(),
            Some(".agents/steps/19-次世代表面/施工计划：次世代表面.md")
        );
    }
}
