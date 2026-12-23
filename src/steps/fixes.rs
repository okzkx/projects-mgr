//! `待修复清单/待修复清单.md` 解析器：识别状态分节（未修复/部分闭环/已关闭）与七列表格，提取反引号包裹的源码落点路径。

use std::fs;
use std::path::Path;

use crate::steps::frontmatter::split_and_parse_frontmatter;
use crate::steps::model::{FixEntry, FixStatus};
use crate::steps::parser::{is_separator_row, split_md_table_row};

/// 从文件路径读取并解析待修复清单（空台账返回空 Vec 绝不报错）
pub fn parse_fixes_file(path: &Path) -> Vec<FixEntry> {
    let Ok(raw) = fs::read_to_string(path) else {
        return Vec::new();
    };
    parse_fixes_markdown(&raw)
}

/// 解析待修复清单 Markdown 正文
pub fn parse_fixes_markdown(raw: &str) -> Vec<FixEntry> {
    let (_fm, body) = split_and_parse_frontmatter(raw);
    let mut entries = Vec::new();
    let mut current_section: Option<FixStatus> = None;
    let mut in_table_header_skipped = false;

    for raw_line in body.lines() {
        let line = raw_line.trim();
        if let Some(h2) = line.strip_prefix("## ") {
            let h2_clean = h2.trim();
            current_section = if h2_clean.contains("未修复") || h2_clean.contains("开放") {
                Some(FixStatus::Open)
            } else if h2_clean.contains("部分闭环") || h2_clean.contains("部分") {
                Some(FixStatus::Partial)
            } else if h2_clean.contains("已关闭") || h2_clean.contains("已修复") {
                Some(FixStatus::Closed)
            } else {
                None
            };
            in_table_header_skipped = false;
            continue;
        }

        let Some(sec_status) = current_section else {
            continue;
        };

        if !line.starts_with('|') {
            continue;
        }
        if is_separator_row(line) {
            in_table_header_skipped = true;
            continue;
        }
        let cells = split_md_table_row(line);
        if cells.len() < 5 {
            continue;
        }
        // 跳过表头行
        if !in_table_header_skipped
            && (cells[0].contains("编号") || cells[0].eq_ignore_ascii_case("id"))
        {
            continue;
        }

        let id = cells[0].trim_matches('`').trim().to_string();
        if id.is_empty() || is_placeholder_fix_id(&id) {
            continue;
        }

        let (priority, category, status_cell, title_and_symptom, loc_cell, conclusion) =
            if cells.len() >= 7 {
                (
                    cells[1].clone(),
                    cells[2].clone(),
                    cells[3].clone(),
                    cells[4].clone(),
                    cells[5].clone(),
                    cells[6].clone(),
                )
            } else if cells.len() == 6 {
                (
                    cells[1].clone(),
                    cells[2].clone(),
                    sec_status.label_cn().to_string(),
                    cells[3].clone(),
                    cells[4].clone(),
                    cells[5].clone(),
                )
            } else {
                (
                    cells[1].clone(),
                    String::new(),
                    sec_status.label_cn().to_string(),
                    cells[2].clone(),
                    cells[3].clone(),
                    cells[4].clone(),
                )
            };

        let status = classify_fix_status(&status_cell, sec_status);
        let locations = extract_backtick_paths(&loc_cell);

        entries.push(FixEntry {
            id,
            priority: priority.trim_matches('`').trim().to_string(),
            category,
            status,
            status_label: if status_cell.is_empty() {
                status.label_cn().to_string()
            } else {
                status_cell
            },
            title_and_symptom,
            locations,
            conclusion,
        });
    }

    // 未修复置顶，其次部分闭环，最后已关闭；同状态按优先级 P1 > P2 > P3 排序
    entries.sort_by(|a, b| {
        status_rank(a.status)
            .cmp(&status_rank(b.status))
            .then_with(|| priority_rank(&a.priority).cmp(&priority_rank(&b.priority)))
            .then_with(|| a.id.cmp(&b.id))
    });
    entries
}

fn is_placeholder_fix_id(id: &str) -> bool {
    let trimmed = id.trim();
    if trimmed.is_empty() {
        return true;
    }
    if trimmed
        .chars()
        .all(|c| matches!(c, '-' | '—' | '–' | '―' | '/' | '\\' | '·' | ' ' | '　'))
    {
        return true;
    }
    let lower = trimmed.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "无" | "暂无" | "暂无条目" | "none" | "n/a" | "na" | "null" | "nil"
    )
}

fn classify_fix_status(raw: &str, fallback: FixStatus) -> FixStatus {
    if raw.contains("已关闭") || raw.contains("已修复") || raw.contains('✅') {
        FixStatus::Closed
    } else if raw.contains("部分闭环") || raw.contains('🟡') {
        FixStatus::Partial
    } else if raw.contains("未修复") || raw.contains("施工中") || raw.contains('⬜') || raw.contains('🚧') {
        FixStatus::Open
    } else {
        fallback
    }
}

fn status_rank(s: FixStatus) -> u8 {
    match s {
        FixStatus::Open => 0,
        FixStatus::Partial => 1,
        FixStatus::Closed => 2,
    }
}

fn priority_rank(p: &str) -> u8 {
    let up = p.trim().to_ascii_uppercase();
    if up.contains("P0") {
        0
    } else if up.contains("P1") {
        1
    } else if up.contains("P2") {
        2
    } else if up.contains("P3") {
        3
    } else {
        4
    }
}

/// 从落点列中提取所有反引号包裹的源码文件路径（支持 `src/a.rs`、`src/b.rs:42`）
pub fn extract_backtick_paths(cell: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = cell;
    while let Some(start) = rest.find('`') {
        let after = &rest[(start + 1)..];
        let Some(end) = after.find('`') else {
            break;
        };
        let token = after[..end].trim();
        if !token.is_empty() && !out.iter().any(|x| x == token) {
            out.push(token.to_string());
        }
        rest = &after[(end + 1)..];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_empty_and_populated_seven_col_fixes_registry() {
        let empty = "## 未修复\n\n（暂无条目）\n## 已关闭\n\n（无）\n";
        assert!(parse_fixes_markdown(empty).is_empty());

        let placeholder_rows = "\
## 未修复
| 编号 | 优先级 | 分类 | 状态 | 问题与现象 | 落点 | 方向与结论 |
|---|---|---|---|---|---|---|
| — | — | — | — | 暂无未修复登记项 | — | — |

## 部分闭环
| 编号 | 优先级 | 分类 | 状态 | 问题与现象 | 落点 | 方向与结论 |
|---|---|---|---|---|---|---|
| — | — | — | — | 暂无部分闭环项 | — | — |
";
        assert!(parse_fixes_markdown(placeholder_rows).is_empty());

        let md = "\
## 已关闭
| 编号 | 优先级 | 分类 | 状态 | 问题与现象 | 落点 | 方向与结论 |
|---|---|---|---|---|---|---|
| F-01 | P2 | 界面 | ✅ 已关闭 | 按钮裁切 | `src/ui/file_tree.rs` | 已拆双层工具栏 |

## 未修复
| 编号 | 优先级 | 分类 | 状态 | 问题与现象 | 落点 | 方向与结论 |
|---|---|---|---|---|---|---|
| F-02 | P1 | 监控 | ⬜ 未修复 | 偶发超时 | `src/monitor/git_probe.rs`、`src/git/runner.rs:45` | 放宽超时并重试 |
";
        let list = parse_fixes_markdown(md);
        assert_eq!(list.len(), 2);
        // 未修复永远置顶
        assert_eq!(list[0].id, "F-02");
        assert_eq!(list[0].status, FixStatus::Open);
        assert_eq!(list[0].priority, "P1");
        assert_eq!(
            list[0].locations,
            vec!["src/monitor/git_probe.rs", "src/git/runner.rs:45"]
        );
        assert_eq!(list[1].id, "F-01");
        assert_eq!(list[1].status, FixStatus::Closed);
    }
}
