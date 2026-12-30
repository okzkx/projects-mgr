//! 分类笔记库扫描与三视角归类（按多级专题树 / 按步骤 / 按类型）；
//! 支持读取各级 `README.md` 中的链接出现顺序来为目录和笔记排序，严禁将任何 `施工计划` 或 `N.M.K-*` 日志混入笔记库。

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::files::{assert_inside_root, to_rel_posix_path};
use crate::steps::model::{NoteItem, NoteStepRef, StepDocKind, StepNode, StepStatus};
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

/// 笔记扫描汇总产物（笔记条目 + 各层 README 导览映射 + README 驱动的目录排序权重）
#[derive(Debug, Clone, Default)]
pub struct CategorizedNotesBundle {
    pub notes: Vec<NoteItem>,
    pub folder_readmes: BTreeMap<String, String>,
    pub folder_orders: BTreeMap<String, u32>,
}

/// 单份 `README.md` 内部提取出的子目录与文件顺序表（仅统计严格位于该 README 同目录之内的链接）
#[derive(Debug, Default)]
struct ReadmeOrderTable {
    folder_orders: BTreeMap<String, u32>,
    file_orders: BTreeMap<String, u32>,
}

/// 收集分类笔记（向后兼容接口，仅返回笔记列表）。
pub fn collect_categorized_notes(
    project_root: &Path,
    steps_dir: &Path,
    notes_root_decl: Option<&str>,
    steps: &[StepNode],
) -> Vec<NoteItem> {
    collect_categorized_notes_bundle(project_root, steps_dir, notes_root_decl, steps).notes
}

/// 收集分类笔记与目录 README 导览映射（向后兼容接口）。
pub fn collect_categorized_notes_with_readmes(
    project_root: &Path,
    steps_dir: &Path,
    notes_root_decl: Option<&str>,
    steps: &[StepNode],
) -> (Vec<NoteItem>, BTreeMap<String, String>) {
    let bundle = collect_categorized_notes_bundle(project_root, steps_dir, notes_root_decl, steps);
    (bundle.notes, bundle.folder_readmes)
}

/// 收集 `notes_root` 多级目录笔记、各层 `README.md` 导览与排序权重，以及步骤内非施工计划文档。
///
/// 关键优先级：
/// 1. `notes_root` 先行入库，确定多级专题归属（`topic_path` / `from_notes_root = true`）；
/// 2. 各层目录与文档优先按最近上级 `README.md` 中链接出现顺序赋予 `folder_orders` / `sort_order`；
/// 3. 随后合并步骤/分段 `docs` 引用时绝不覆盖 `notes_root` 的专题归属，仅补充步骤关联列表（`step_refs`）。
pub fn collect_categorized_notes_bundle(
    project_root: &Path,
    steps_dir: &Path,
    notes_root_decl: Option<&str>,
    steps: &[StepNode],
) -> CategorizedNotesBundle {
    let mut by_path: BTreeMap<String, NoteItem> = BTreeMap::new();
    let mut folder_readmes: BTreeMap<String, String> = BTreeMap::new();
    let mut readme_tables: BTreeMap<String, ReadmeOrderTable> = BTreeMap::new();

    // 1. 优先递归扫描路线图显式声明的 `notes_root`（严格限定在项目根内），保留完整多级目录层次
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
            scan_notes_root_recursive(
                project_root,
                &safe_dir,
                &safe_dir,
                &mut by_path,
                &mut folder_readmes,
                &mut readme_tables,
            );
        }
    }

    // 2. 基于各层级 README 链接顺序，按「就近覆盖、逐级向上兜底」解析每个目录和每篇笔记的排序权重
    let folder_orders = apply_readme_orders(&mut by_path, &readme_tables);

    // 3. 合并大步骤与分段内的非 `施工计划` 文档；若命中 `notes_root` 已有文档，仅补录步骤引用，绝不劫持其专题归属
    for step in steps {
        let step_completed = step.status == StepStatus::Completed;
        for doc in &step.docs {
            if doc.kind == StepDocKind::Plan {
                continue;
            }
            merge_step_doc_into_notes(&mut by_path, doc, step, step_completed, None);
        }
        for seg in &step.segments {
            for doc in &seg.docs {
                if doc.kind == StepDocKind::Plan {
                    continue;
                }
                merge_step_doc_into_notes(
                    &mut by_path,
                    doc,
                    step,
                    step_completed,
                    Some(seg.id.clone()),
                );
            }
        }
    }

    let mut notes: Vec<NoteItem> = by_path.into_values().collect();
    notes.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    CategorizedNotesBundle {
        notes,
        folder_readmes,
        folder_orders,
    }
}

fn merge_step_doc_into_notes(
    by_path: &mut BTreeMap<String, NoteItem>,
    doc: &crate::steps::model::StepDocRef,
    step: &StepNode,
    step_completed: bool,
    segment_id: Option<String>,
) {
    let key = doc.rel_path.to_ascii_lowercase();
    let step_ref = NoteStepRef {
        step_id: step.id,
        step_title: step.title.clone(),
        step_completed,
        segment_id: segment_id.clone(),
    };

    if let Some(existing) = by_path.get_mut(&key) {
        if existing.step_id.is_none() {
            existing.step_id = Some(step.id);
            existing.step_title = Some(step.title.clone());
            existing.step_completed = step_completed;
            existing.segment_id = segment_id;
        }
        if !existing
            .step_refs
            .iter()
            .any(|r| r.step_id == step_ref.step_id && r.segment_id == step_ref.segment_id)
        {
            existing.step_refs.push(step_ref);
            existing
                .step_refs
                .sort_by(|a, b| a.step_id.cmp(&b.step_id).then(a.segment_id.cmp(&b.segment_id)));
        }
        if existing.kind == StepDocKind::Design
            && matches!(doc.kind, StepDocKind::Research | StepDocKind::Report)
        {
            existing.kind = doc.kind;
        }
        return;
    }

    let topic_group = format!("步骤 {}：{}", step.id, step.title);
    let mut topic_path = vec![topic_group.clone()];
    if let Some(ref seg_id) = segment_id {
        topic_path.push(seg_id.clone());
    }

    by_path.insert(
        key,
        NoteItem {
            title: doc.title.clone(),
            rel_path: doc.rel_path.clone(),
            abs_path: doc.abs_path.clone(),
            kind: doc.kind,
            topic_group,
            topic_path,
            from_notes_root: false,
            sort_order: None,
            step_id: Some(step.id),
            step_title: Some(step.title.clone()),
            step_completed,
            segment_id,
            step_refs: vec![step_ref],
        },
    );
}

fn scan_notes_root_recursive(
    project_root: &Path,
    notes_root: &Path,
    cur_dir: &Path,
    by_path: &mut BTreeMap<String, NoteItem>,
    folder_readmes: &mut BTreeMap<String, String>,
    readme_tables: &mut BTreeMap<String, ReadmeOrderTable>,
) {
    let Ok(entries) = fs::read_dir(cur_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || name == "_assets" || name == "node_modules" {
            continue;
        }
        if p.is_dir() {
            scan_notes_root_recursive(
                project_root,
                notes_root,
                &p,
                by_path,
                folder_readmes,
                readme_tables,
            );
            continue;
        }
        if !name.to_ascii_lowercase().ends_with(".md") || is_substep_log_filename(&name) {
            continue;
        }

        // 记录目录级 `README.md` 作为导览快捷入口，同时提取其内部链接顺序供本层及下层排序
        if name.eq_ignore_ascii_case("README.md") {
            if let Ok(rel_path) = to_rel_posix_path(project_root, &p) {
                let raw_folder_key = extract_folder_segments(notes_root, &p).join("/");
                let readme_map_key = if raw_folder_key.is_empty() {
                    ".".to_string()
                } else {
                    raw_folder_key.clone()
                };
                folder_readmes.insert(readme_map_key, rel_path);

                if let Ok(content) = fs::read_to_string(&p) {
                    let table = parse_readme_order_table(project_root, notes_root, cur_dir, &content);
                    readme_tables.insert(raw_folder_key, table);
                }
            }
            continue;
        }

        let kind = StepDocKind::classify_filename(&name);
        if kind == StepDocKind::Plan {
            continue;
        }
        let Ok(rel_path) = to_rel_posix_path(project_root, &p) else {
            continue;
        };

        let mut topic_path = extract_folder_segments(notes_root, &p);
        if topic_path.is_empty() {
            topic_path.push("通用项目笔记".to_string());
        }
        let topic_group = topic_path[0].clone();

        let key = rel_path.to_ascii_lowercase();
        by_path.insert(
            key,
            NoteItem {
                title: name.trim_end_matches(".md").to_string(),
                rel_path,
                abs_path: p,
                kind,
                topic_group,
                topic_path,
                from_notes_root: true,
                sort_order: None,
                step_id: None,
                step_title: None,
                step_completed: false,
                segment_id: None,
                step_refs: Vec::new(),
            },
        );
    }
}

/// 按「最近层级 README 优先、逐级向上兜底」解析每个分类目录与每篇笔记的排序序号。
fn apply_readme_orders(
    by_path: &mut BTreeMap<String, NoteItem>,
    readme_tables: &BTreeMap<String, ReadmeOrderTable>,
) -> BTreeMap<String, u32> {
    let mut folder_paths: BTreeSet<Vec<String>> = BTreeSet::new();

    for note in by_path.values_mut() {
        if !note.from_notes_root {
            continue;
        }
        // 收集该笔记经过的每一级分类目录路径
        for depth in 1..=note.topic_path.len() {
            folder_paths.insert(note.topic_path[..depth].to_vec());
        }

        // 文件排序：优先查自己所在目录的 README，再逐级向上查父目录直至 notes_root 根目录 README
        let file_key = note.rel_path.to_ascii_lowercase();
        for depth in (0..=note.topic_path.len()).rev() {
            let ancestor_key = note.topic_path[..depth].join("/");
            if let Some(table) = readme_tables.get(&ancestor_key)
                && let Some(&order) = table.file_orders.get(&file_key)
            {
                note.sort_order = Some(order);
                break;
            }
        }
    }

    // 目录排序：对任意目录 `s[0..k]`，优先查其直接父目录 `s[0..k-1]` 的 README，其次向上兜底
    let mut resolved_folder_orders = BTreeMap::new();
    for segs in folder_paths {
        let target_key = segs.join("/");
        for parent_depth in (0..segs.len()).rev() {
            let parent_key = segs[..parent_depth].join("/");
            if let Some(table) = readme_tables.get(&parent_key)
                && let Some(&order) = table.folder_orders.get(&target_key)
            {
                resolved_folder_orders.insert(target_key, order);
                break;
            }
        }
    }
    resolved_folder_orders
}

/// 从单份 `README.md` 正文中按出现顺序提取指向当前目录内部的相对 Markdown 链接排序表。
fn parse_readme_order_table(
    project_root: &Path,
    notes_root: &Path,
    readme_dir: &Path,
    content: &str,
) -> ReadmeOrderTable {
    let mut table = ReadmeOrderTable::default();
    let mut next_folder_order = 0u32;
    let mut next_file_order = 0u32;

    let readme_depth = readme_dir
        .strip_prefix(notes_root)
        .ok()
        .map(|p| {
            p.components()
                .filter(|c| matches!(c, Component::Normal(_)))
                .count()
        })
        .unwrap_or(0);

    for href in extract_markdown_link_hrefs(content) {
        let cleaned = href.split('#').next().unwrap_or("").trim();
        if cleaned.is_empty()
            || cleaned.starts_with('#')
            || cleaned.contains("://")
            || cleaned.starts_with("mailto:")
        {
            continue;
        }
        let decoded = percent_decode_utf8(cleaned);
        let Some(resolved) = normalize_relative_join(readme_dir, &decoded) else {
            continue;
        };
        // 严格限定：只认指向当前 README 所在目录之内的子目录或子文档，忽略指向兄弟/上级目录的互链
        if resolved == readme_dir || !resolved.starts_with(readme_dir) {
            continue;
        }
        let Ok(rel_in_notes) = resolved.strip_prefix(notes_root) else {
            continue;
        };
        let mut comps: Vec<String> = rel_in_notes
            .components()
            .filter_map(|c| match c {
                Component::Normal(part) => {
                    let s = part.to_string_lossy().trim().to_string();
                    (!s.is_empty()).then_some(s)
                }
                _ => None,
            })
            .collect();
        if comps.is_empty() {
            continue;
        }

        let is_dir_link = resolved.is_dir() || decoded.ends_with('/');
        let is_readme_file = !is_dir_link
            && comps
                .last()
                .is_some_and(|last| last.eq_ignore_ascii_case("README.md"));

        if is_dir_link || is_readme_file {
            if is_readme_file {
                comps.pop();
            }
            if comps.len() <= readme_depth {
                continue;
            }
            for d in (readme_depth + 1)..=comps.len() {
                let folder_key = comps[..d].join("/");
                table.folder_orders.entry(folder_key).or_insert_with(|| {
                    let ord = next_folder_order;
                    next_folder_order += 1;
                    ord
                });
            }
            continue;
        }

        if resolved.is_file()
            && resolved
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("md"))
        {
            // 先按首次出现顺序登记该文档经过的所有子目录（使二级 README 只需列出子目录内文档即可顺带决定二级目录顺序）
            let dir_depth = comps.len().saturating_sub(1);
            if dir_depth > readme_depth {
                for d in (readme_depth + 1)..=dir_depth {
                    let folder_key = comps[..d].join("/");
                    table.folder_orders.entry(folder_key).or_insert_with(|| {
                        let ord = next_folder_order;
                        next_folder_order += 1;
                        ord
                    });
                }
            }
            if let Ok(rel_proj) = to_rel_posix_path(project_root, &resolved) {
                let file_key = rel_proj.to_ascii_lowercase();
                table.file_orders.entry(file_key).or_insert_with(|| {
                    let ord = next_file_order;
                    next_file_order += 1;
                    ord
                });
            }
        }
    }

    table
}

/// 逐行扫描 Markdown 非代码块正文的普通链接目标（跳过图片 `![...]` 与围栏代码块）。
fn extract_markdown_link_hrefs(md: &str) -> Vec<String> {
    let mut hrefs = Vec::new();
    let mut in_fence = false;
    let mut fence_char = '`';

    for line in md.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            let ch = trimmed.chars().next().unwrap_or('`');
            if !in_fence {
                in_fence = true;
                fence_char = ch;
            } else if ch == fence_char {
                in_fence = false;
            }
            continue;
        }
        if in_fence {
            continue;
        }

        let bytes = line.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'[' {
                let is_image = i > 0 && bytes[i - 1] == b'!';
                if !is_image
                    && let Some(close_bracket_rel) = line[i + 1..].find(']')
                {
                    let close_bracket = i + 1 + close_bracket_rel;
                    if close_bracket + 1 < bytes.len() && bytes[close_bracket + 1] == b'(' {
                        let href_start = close_bracket + 2;
                        if let Some(close_paren_rel) = line[href_start..].find(')') {
                            let raw_href = line[href_start..href_start + close_paren_rel].trim();
                            // 剥离可选 `<...>` 包裹和链接 title
                            let href_token = if let Some(inner) =
                                raw_href.strip_prefix('<').and_then(|s| s.strip_suffix('>'))
                            {
                                inner.trim()
                            } else {
                                raw_href.split_whitespace().next().unwrap_or("")
                            };
                            if !href_token.is_empty() {
                                hrefs.push(href_token.to_string());
                            }
                            i = href_start + close_paren_rel + 1;
                            continue;
                        }
                    }
                }
            }
            i += 1;
        }
    }
    hrefs
}

/// 将相对路径在词法层面安全拼接到基准目录上，处理 `.` / `..` 且拒绝盘符或根路径逃逸。
fn normalize_relative_join(base_dir: &Path, rel_href: &str) -> Option<PathBuf> {
    let candidate = Path::new(rel_href);
    if candidate.is_absolute() {
        return None;
    }
    let mut built = base_dir.to_path_buf();
    for comp in candidate.components() {
        match comp {
            Component::Normal(part) => built.push(part),
            Component::CurDir => {}
            Component::ParentDir => {
                if !built.pop() {
                    return None;
                }
            }
            Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    Some(built)
}

/// 轻量 UTF-8 百分号解码（兼容 Markdown 链接里的 `%20` 与编码后的中文目录名）。
fn percent_decode_utf8(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| input.to_string())
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// 提取文件相对于 `notes_root` 的所有父目录分段（不含文件名本身）。
fn extract_folder_segments(notes_root: &Path, file_path: &Path) -> Vec<String> {
    let Ok(rel) = file_path.strip_prefix(notes_root) else {
        return Vec::new();
    };
    let Some(parent) = rel.parent() else {
        return Vec::new();
    };
    parent
        .components()
        .filter_map(|c| {
            let s = c.as_os_str().to_string_lossy().trim().to_string();
            (!s.is_empty()).then_some(s)
        })
        .collect()
}

/// 按所选视角将笔记集合分组返回 `(分组标题, 组内条目列表)`
pub fn group_notes(notes: &[NoteItem], mode: NoteGroupMode) -> Vec<(String, Vec<NoteItem>)> {
    let mut map: BTreeMap<String, Vec<NoteItem>> = BTreeMap::new();
    for item in notes {
        match mode {
            NoteGroupMode::ByTopic => {
                let key = if item.topic_path.is_empty() {
                    item.topic_group.clone()
                } else {
                    item.topic_path.join(" / ")
                };
                map.entry(key).or_default().push(item.clone());
            }
            NoteGroupMode::ByStep => {
                if !item.step_refs.is_empty() {
                    let mut seen_steps = BTreeSet::new();
                    for sr in &item.step_refs {
                        if seen_steps.insert(sr.step_id) {
                            let key = format!("步骤 {:02} · {}", sr.step_id, sr.step_title);
                            map.entry(key).or_default().push(item.clone());
                        }
                    }
                } else if let (Some(id), Some(title)) = (item.step_id, item.step_title.as_deref()) {
                    let key = format!("步骤 {id:02} · {title}");
                    map.entry(key).or_default().push(item.clone());
                } else {
                    map.entry("项目级独立笔记".to_string())
                        .or_default()
                        .push(item.clone());
                }
            }
            NoteGroupMode::ByKind => {
                map.entry(item.kind.label_cn().to_string())
                    .or_default()
                    .push(item.clone());
            }
        }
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

    #[test]
    fn orders_multilevel_folders_and_notes_from_readme_without_numeric_prefixes() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        let steps_dir = root.join(".agents/steps");
        let goal_dir = root.join("docs/目标与步骤/目标");
        let step_dir = root.join("docs/目标与步骤/步骤");
        let arch_dir = root.join("docs/技术/架构");
        let engine_dir = root.join("docs/技术/引擎");
        let sys_dir = root.join("docs/技术/系统");
        for d in [&steps_dir, &goal_dir, &step_dir, &arch_dir, &engine_dir, &sys_dir] {
            fs::create_dir_all(d).unwrap();
        }

        // 根目录 README：明确把「目标与步骤」排在「技术」前（即使按拼音「技术」在「目标」前）
        fs::write(
            root.join("docs/README.md"),
            "# 总导航\n\n| 分类 | 说明 |\n|---|---|\n| [目标与步骤](./目标与步骤/) | 战略 |\n| [技术](./技术/) | 架构 |\n",
        )
        .unwrap();

        // 二级 README：把「目标」排在「步骤」前，并指定每篇文档顺序；还故意放一条外部互链不应影响顺序
        fs::write(
            root.join("docs/目标与步骤/README.md"),
            "# 导览\n\n- [项目愿景](./目标/项目愿景.md)\n- [版本红线](./目标/版本红线.md)\n- [阶段路线](./步骤/阶段路线.md)\n- [互链](../技术/README.md)\n",
        )
        .unwrap();
        fs::write(
            root.join("docs/技术/README.md"),
            "# 技术\n\n- [架构文档](./架构/选型.md)\n- [引擎文档](./引擎/客户端.md)\n- [系统文档](./系统/魔改.md)\n",
        )
        .unwrap();

        let vision = goal_dir.join("项目愿景.md");
        let redline = goal_dir.join("版本红线.md");
        let roadmap = step_dir.join("阶段路线.md");
        let stack = arch_dir.join("选型.md");
        let client = engine_dir.join("客户端.md");
        let mod_sys = sys_dir.join("魔改.md");
        for f in [&vision, &redline, &roadmap, &stack, &client, &mod_sys] {
            fs::write(f, "# doc\n").unwrap();
        }

        let step = StepNode {
            id: 1,
            title: "工程底座".to_string(),
            milestone: None,
            dir_name: "1-工程底座".to_string(),
            readme_rel_path: None,
            status: StepStatus::Planned,
            status_label: "待开工".to_string(),
            summary: String::new(),
            updated_at: None,
            plan_md: String::new(),
            result_md: String::new(),
            segments: Vec::new(),
            docs: vec![StepDocRef {
                title: "选型".to_string(),
                rel_path: to_rel_posix_path(root, &stack).unwrap(),
                abs_path: stack.clone(),
                kind: StepDocKind::Research,
                step_id: Some(1),
                segment_id: None,
            }],
        };

        let bundle =
            collect_categorized_notes_bundle(root, &steps_dir, Some("../../docs"), &[step]);

        // 顶层按 docs/README.md：目标与步骤(0) < 技术(1)
        assert!(bundle.folder_orders["目标与步骤"] < bundle.folder_orders["技术"]);
        // 二级按各自 README：目标 < 步骤；架构 < 引擎 < 系统
        assert!(bundle.folder_orders["目标与步骤/目标"] < bundle.folder_orders["目标与步骤/步骤"]);
        assert!(bundle.folder_orders["技术/架构"] < bundle.folder_orders["技术/引擎"]);
        assert!(bundle.folder_orders["技术/引擎"] < bundle.folder_orders["技术/系统"]);

        // 文档内按 README 顺序：项目愿景 < 版本红线（即使按拼音 版本 < 项目）
        let n_vision = bundle.notes.iter().find(|n| n.title == "项目愿景").unwrap();
        let n_redline = bundle.notes.iter().find(|n| n.title == "版本红线").unwrap();
        assert!(n_vision.sort_order.unwrap() < n_redline.sort_order.unwrap());

        // 被步骤引用的 notes_root 文档仍保留多级分类，且同步记录 step_refs
        let n_stack = bundle.notes.iter().find(|n| n.title == "选型").unwrap();
        assert!(n_stack.from_notes_root);
        assert_eq!(n_stack.topic_path, vec!["技术", "架构"]);
        assert_eq!(n_stack.step_refs.len(), 1);
        assert_eq!(n_stack.step_refs[0].step_id, 1);

        // 根目录 README 使用 "." 键（避免空字符串键兼容问题）
        assert_eq!(
            bundle.folder_readmes.get(".").map(String::as_str),
            Some("docs/README.md")
        );
    }
}
