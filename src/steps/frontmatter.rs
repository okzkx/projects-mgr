//! 零依赖宽容 `agy-steps/v1` YAML Frontmatter 解析器：支持顶层标量、两级键值映射与对象列表（如 `segments[]` / `docs.plans` / `promoted_history`）。

use std::collections::HashMap;

/// 解析后的轻量 Frontmatter 结构
#[derive(Debug, Clone, Default)]
pub struct FrontmatterData {
    /// 顶层 `key: value` 标量映射
    pub scalars: HashMap<String, String>,
    /// 两级映射（例如 `registries.fixes` -> `待修复清单/待修复清单.md`）
    pub nested_scalars: HashMap<String, HashMap<String, String>>,
    /// 对象列表（键名如 `segments`、`docs.plans`、`promoted_history`）
    pub object_lists: HashMap<String, Vec<HashMap<String, String>>>,
}

impl FrontmatterData {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.scalars.get(key).map(String::as_str)
    }

    pub fn get_u32(&self, key: &str) -> Option<u32> {
        self.get(key)?.trim().parse::<u32>().ok()
    }

    pub fn get_nested(&self, parent: &str, key: &str) -> Option<&str> {
        self.nested_scalars
            .get(parent)
            .and_then(|m| m.get(key))
            .map(String::as_str)
    }

    pub fn get_list(&self, key: &str) -> &[HashMap<String, String>] {
        self.object_lists
            .get(key)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }
}

/// 分离并解析 Markdown 头部 `--- ... ---` Frontmatter；无合法 Frontmatter 时原样返回正文。
pub fn split_and_parse_frontmatter(raw: &str) -> (FrontmatterData, String) {
    let stripped = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    let lines: Vec<&str> = stripped.lines().collect();
    if lines.first().map(|l| l.trim()) != Some("---") {
        return (FrontmatterData::default(), stripped.to_string());
    }

    let mut end_idx = None;
    for (idx, line) in lines.iter().enumerate().skip(1) {
        if line.trim() == "---" {
            end_idx = Some(idx);
            break;
        }
    }
    let Some(close_idx) = end_idx else {
        return (FrontmatterData::default(), stripped.to_string());
    };

    let yaml_lines = &lines[1..close_idx];
    let body = lines[(close_idx + 1)..].join("\n");
    let data = parse_yaml_subset(yaml_lines);
    (data, body)
}

fn parse_yaml_subset(lines: &[&str]) -> FrontmatterData {
    let mut out = FrontmatterData::default();
    let mut section_l0: Option<String> = None;
    let mut section_l1: Option<String> = None;
    let mut active_list_key: Option<String> = None;

    for raw_line in lines {
        let line = raw_line.trim_end_matches('\r');
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = line.chars().take_while(|c| *c == ' ').count();

        if indent == 0 {
            section_l0 = None;
            section_l1 = None;
            active_list_key = None;
            if let Some((k, v)) = split_kv(trimmed) {
                if v.is_empty() {
                    section_l0 = Some(k.to_string());
                } else if v == "[]" {
                    out.object_lists.entry(k.to_string()).or_default();
                } else {
                    out.scalars.insert(k.to_string(), unquote(v));
                }
            }
            continue;
        }

        // 列表项开头 `- ...`
        if let Some(after_dash) = trimmed.strip_prefix("- ") {
            let list_key = match (&section_l0, &section_l1) {
                (Some(p0), Some(p1)) => format!("{p0}.{p1}"),
                (Some(p0), None) => p0.clone(),
                _ => continue,
            };
            active_list_key = Some(list_key.clone());
            let mut item_map = HashMap::new();
            if let Some((k, v)) = split_kv(after_dash.trim()) {
                item_map.insert(k.to_string(), unquote(v));
            } else {
                item_map.insert("value".to_string(), unquote(after_dash.trim()));
            }
            out.object_lists.entry(list_key).or_default().push(item_map);
            continue;
        }

        // 缩进在列表项内的后续属性（例如 `      path: ...`）
        if let Some(ref list_key) = active_list_key
            && indent >= 4
            && let Some((k, v)) = split_kv(trimmed)
            && let Some(last) = out.object_lists.get_mut(list_key).and_then(|v| v.last_mut())
        {
            last.insert(k.to_string(), unquote(v));
            continue;
        }

        // 二级字段（例如 `  fixes: ...` 或 `  plans:`）
        if let Some(ref p0) = section_l0
            && let Some((k, v)) = split_kv(trimmed)
        {
            active_list_key = None;
            if v.is_empty() {
                section_l1 = Some(k.to_string());
            } else if v == "[]" {
                out.object_lists.entry(format!("{p0}.{k}")).or_default();
                section_l1 = None;
            } else {
                section_l1 = None;
                out.nested_scalars
                    .entry(p0.clone())
                    .or_default()
                    .insert(k.to_string(), unquote(v));
            }
        }
    }

    out
}

fn split_kv(s: &str) -> Option<(&str, &str)> {
    let (k, v) = s.split_once(':')?;
    let key = k.trim();
    if key.is_empty() {
        return None;
    }
    Some((key, v.trim()))
}

fn unquote(raw: &str) -> String {
    let t = raw.trim();
    if t.len() >= 2
        && ((t.starts_with('"') && t.ends_with('"')) || (t.starts_with('\'') && t.ends_with('\'')))
    {
        t[1..t.len() - 1].to_string()
    } else {
        t.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_agy_steps_v1_frontmatter_scalars_maps_and_lists() {
        let md = "\
---
schema: agy-steps/v1
kind: step
id: 4
title: \"开发步骤专题\"
next_segment: \"4.1\"
registries:
  fixes: 待修复清单/待修复清单.md
  extensions: 外置拓展需求/外置拓展需求.md
docs:
  plans:
    - title: 施工计划：开发步骤专题
      path: 施工计划：开发步骤专题.md
promoted_history: []
---

# 正文标题
";
        let (fm, body) = split_and_parse_frontmatter(md);
        assert_eq!(fm.get("schema"), Some("agy-steps/v1"));
        assert_eq!(fm.get_u32("id"), Some(4));
        assert_eq!(fm.get("title"), Some("开发步骤专题"));
        assert_eq!(fm.get("next_segment"), Some("4.1"));
        assert_eq!(
            fm.get_nested("registries", "fixes"),
            Some("待修复清单/待修复清单.md")
        );
        let plans = fm.get_list("docs.plans");
        assert_eq!(plans.len(), 1);
        assert_eq!(plans[0].get("title").map(String::as_str), Some("施工计划：开发步骤专题"));
        assert!(body.contains("# 正文标题"));
    }
}
