//! `外置拓展需求/外置拓展需求.md` 解析器：按方向分组解析 `#编号`、全角 `｜` 元信息行、四要点、`#N` 相互依赖与 `promoted_history`。

use std::fs;
use std::path::Path;

use regex::Regex;

use crate::steps::frontmatter::split_and_parse_frontmatter;
use crate::steps::model::{ExtensionEntry, PromotedExtension};

/// 从文件读取并解析外置拓展需求及已转正历史
pub fn parse_extensions_file(path: &Path) -> (Vec<ExtensionEntry>, Vec<PromotedExtension>) {
    let Ok(raw) = fs::read_to_string(path) else {
        return (Vec::new(), Vec::new());
    };
    parse_extensions_markdown(&raw)
}

/// 解析外置拓展需求 Markdown 正文
pub fn parse_extensions_markdown(raw: &str) -> (Vec<ExtensionEntry>, Vec<PromotedExtension>) {
    let (fm, body) = split_and_parse_frontmatter(raw);

    let promoted: Vec<PromotedExtension> = fm
        .get_list("promoted_history")
        .iter()
        .filter_map(|item| {
            let id = item.get("id").cloned().unwrap_or_default();
            let title = item.get("title").cloned().unwrap_or_default();
            if id.is_empty() && title.is_empty() {
                return None;
            }
            Some(PromotedExtension {
                id,
                title,
                promoted_to: item
                    .get("promoted_to")
                    .or_else(|| item.get("target"))
                    .cloned()
                    .unwrap_or_default(),
                date: item.get("date").cloned().unwrap_or_default(),
            })
        })
        .collect();

    let ref_re = Regex::new(r"#(\d+)").expect("valid ref regex");
    let mut entries: Vec<ExtensionEntry> = Vec::new();
    let mut current_group = "未分组".to_string();
    let mut current: Option<ExtensionEntry> = None;

    for raw_line in body.lines() {
        let line = raw_line.trim();
        if let Some(h2) = line.strip_prefix("## ") {
            if let Some(done) = current.take() {
                entries.push(done);
            }
            current_group = h2.trim().to_string();
            continue;
        }

        if let Some(h3) = line.strip_prefix("### ") {
            if let Some(done) = current.take() {
                entries.push(done);
            }
            if let Some((id, title)) = parse_extension_heading(h3.trim()) {
                current = Some(ExtensionEntry {
                    id,
                    title,
                    group: current_group.clone(),
                    status: "暂无计划".to_string(),
                    relations: String::new(),
                    bullets: Vec::new(),
                    ref_ids: Vec::new(),
                });
            }
            continue;
        }

        let Some(entry) = current.as_mut() else {
            continue;
        };

        if let Some(quote) = line.strip_prefix('>') {
            let q = quote.trim();
            // 解析 `状态：... ｜ 关联：...`（兼容全角 `｜` 与半角 `|`）
            for part in q.split(['｜', '|']) {
                let p = part.trim();
                if let Some(st) = p
                    .strip_prefix("状态：")
                    .or_else(|| p.strip_prefix("状态:"))
                {
                    entry.status = st.trim().to_string();
                } else if let Some(rel) = p
                    .strip_prefix("关联：")
                    .or_else(|| p.strip_prefix("关联:"))
                {
                    entry.relations = rel.trim().to_string();
                }
            }
            collect_ref_ids(&ref_re, q, entry.id, &mut entry.ref_ids);
            continue;
        }

        if let Some(bullet_raw) = line.strip_prefix("- ") {
            let b = bullet_raw.trim();
            if let Some((label, text)) = parse_bold_bullet(b) {
                entry.bullets.push((label, text));
            } else {
                entry.bullets.push(("要点".to_string(), b.to_string()));
            }
            collect_ref_ids(&ref_re, b, entry.id, &mut entry.ref_ids);
        }
    }

    if let Some(done) = current.take() {
        entries.push(done);
    }

    (entries, promoted)
}

fn parse_extension_heading(heading: &str) -> Option<(u32, String)> {
    let rest = heading.strip_prefix('#')?;
    let digits_len = rest.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits_len == 0 {
        return None;
    }
    let id = rest[..digits_len].parse::<u32>().ok()?;
    let title = rest[digits_len..]
        .trim_start_matches([' ', '：', ':', '-', '—'])
        .trim()
        .to_string();
    Some((id, title))
}

fn parse_bold_bullet(b: &str) -> Option<(String, String)> {
    let after_open = b.strip_prefix("**")?;
    let close = after_open.find("**")?;
    let label = after_open[..close].trim().to_string();
    let rest = after_open[(close + 2)..]
        .trim_start_matches(['：', ':', ' '])
        .trim()
        .to_string();
    Some((label, rest))
}

fn collect_ref_ids(re: &Regex, text: &str, self_id: u32, target: &mut Vec<u32>) {
    for cap in re.captures_iter(text) {
        if let Some(m) = cap.get(1)
            && let Ok(num) = m.as_str().parse::<u32>()
            && num != self_id
            && !target.contains(&num)
        {
            target.push(num);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_grouped_extensions_cross_refs_and_promoted_history() {
        let md = "\
---
schema: agy-steps/v1
kind: extensions
next_id: 3
promoted_history:
  - id: \"#0\"
    title: 已转正老拓展
    promoted_to: 步骤 2.3
    date: \"2026-12-20\"
---

## 生态拓展

### #1 离线搬迁向导
> 状态：暂无计划 ｜ 关联：步骤 4.1、参考 #2

- **现状与痛点**：老项目目录分散
- **想做成什么**：一键离线搬移，可联动 #2 终端预览
";
        let (items, promoted) = parse_extensions_markdown(md);
        assert_eq!(promoted.len(), 1);
        assert_eq!(promoted[0].promoted_to, "步骤 2.3");

        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, 1);
        assert_eq!(items[0].group, "生态拓展");
        assert_eq!(items[0].status, "暂无计划");
        assert_eq!(items[0].bullets.len(), 2);
        assert_eq!(items[0].bullets[0].0, "现状与痛点");
        assert_eq!(items[0].ref_ids, vec![2]);
    }
}
