//! 可复用 CSV/TSV 表格预览器：自动识别逗号或制表符分隔，渲染粘性表头与暖米黄斑马行并做行数保护。

use gpui::{AnyElement, SharedString, div, prelude::*, px, rgb};

use crate::ui::theme::{ThemePalette, badge_pill, color_alpha, metrics};

pub const DEFAULT_CSV_ROW_LIMIT: usize = 500;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedCsvTable {
    pub delimiter: u8,
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub total_rows: usize,
    pub truncated: bool,
}

/// 自动识别 CSV/TSV 分隔符并解析表头与前 `max_rows` 行数据
pub fn parse_csv_table(raw: &str, ext: Option<&str>, max_rows: usize) -> ParsedCsvTable {
    let delimiter = detect_delimiter(raw, ext);
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(delimiter)
        .flexible(true)
        .has_headers(true)
        .from_reader(raw.as_bytes());

    let headers: Vec<String> = reader
        .headers()
        .ok()
        .map(|h| h.iter().map(ToOwned::to_owned).collect())
        .unwrap_or_default();

    let mut rows = Vec::new();
    let mut total_rows = 0usize;
    let mut truncated = false;

    for record in reader.records().flatten() {
        total_rows += 1;
        if rows.len() < max_rows {
            rows.push(record.iter().map(ToOwned::to_owned).collect());
        } else {
            truncated = true;
        }
    }

    ParsedCsvTable {
        delimiter,
        headers,
        rows,
        total_rows,
        truncated,
    }
}

fn detect_delimiter(raw: &str, ext: Option<&str>) -> u8 {
    if ext.is_some_and(|e| e.eq_ignore_ascii_case("tsv")) {
        return b'\t';
    }
    let first_line = raw.lines().next().unwrap_or("");
    let tabs = first_line.matches('\t').count();
    let commas = first_line.matches(',').count();
    if tabs > commas { b'\t' } else { b',' }
}

pub fn render_csv_preview(raw: &str, ext: Option<&str>, theme: ThemePalette) -> AnyElement {
    let parsed = parse_csv_table(raw, ext, DEFAULT_CSV_ROW_LIMIT);
    let delim_label = if parsed.delimiter == b'\t' { "TSV" } else { "CSV" };
    let col_count = parsed.headers.len().max(
        parsed
            .rows
            .iter()
            .map(Vec::len)
            .max()
            .unwrap_or(0),
    );

    let mut header_row = div()
        .w_full()
        .flex()
        .bg(rgb(theme.bg_sidebar))
        .border_b_1()
        .border_color(rgb(theme.border_strong));

    header_row = header_row.child(
        div()
            .w(px(46.0))
            .flex_none()
            .px(px(6.0))
            .py(px(5.0))
            .font_family(theme.font_mono)
            .text_size(px(10.0))
            .text_color(rgb(theme.text_muted))
            .child("#"),
    );

    for idx in 0..col_count {
        let label = parsed
            .headers
            .get(idx)
            .cloned()
            .unwrap_or_else(|| format!("列 {}", idx + 1));
        header_row = header_row.child(
            div()
                .flex_1()
                .min_w(px(100.0))
                .px(px(8.0))
                .py(px(5.0))
                .border_l_1()
                .border_color(rgb(theme.border_subtle))
                .text_size(px(metrics::FONT_XS))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(rgb(theme.text_primary))
                .child(SharedString::from(label)),
        );
    }

    let mut body = div()
        .id("csv-table-body-scroll")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .flex()
        .flex_col();

    for (row_idx, row) in parsed.rows.into_iter().enumerate() {
        let mut r_el = div()
            .w_full()
            .flex()
            .bg(if row_idx % 2 == 1 {
                rgb(theme.bg_card)
            } else {
                rgb(theme.bg_panel)
            })
            .border_b_1()
            .border_color(color_alpha(theme.border_subtle, 0x80));

        r_el = r_el.child(
            div()
                .w(px(46.0))
                .flex_none()
                .px(px(6.0))
                .py(px(4.0))
                .font_family(theme.font_mono)
                .text_size(px(10.0))
                .text_color(rgb(theme.text_muted))
                .child(SharedString::from(format!("{}", row_idx + 1))),
        );

        for c_idx in 0..col_count {
            let cell = row.get(c_idx).cloned().unwrap_or_default();
            r_el = r_el.child(
                div()
                    .flex_1()
                    .min_w(px(100.0))
                    .px(px(8.0))
                    .py(px(4.0))
                    .border_l_1()
                    .border_color(color_alpha(theme.border_subtle, 0x70))
                    .text_size(px(metrics::FONT_XS))
                    .text_color(rgb(theme.text_secondary))
                    .child(SharedString::from(cell)),
            );
        }
        body = body.child(r_el);
    }

    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .bg(rgb(theme.bg_canvas))
        .child(
            div()
                .px(px(12.0))
                .py(px(5.0))
                .bg(rgb(theme.bg_panel))
                .border_b_1()
                .border_color(rgb(theme.border_subtle))
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(badge_pill(delim_label, theme.accent_emerald))
                .child(
                    div()
                        .text_size(px(metrics::FONT_XS))
                        .text_color(rgb(theme.text_secondary))
                        .child(SharedString::from(format!(
                            "{col_count} 列 · 共 {} 行{}",
                            parsed.total_rows,
                            if parsed.truncated {
                                format!("（当前仅预览前 {DEFAULT_CSV_ROW_LIMIT} 行）")
                            } else {
                                String::new()
                            }
                        ))),
                ),
        )
        .child(header_row)
        .child(body)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_detects_csv_and_tsv_delimiters_with_quoted_fields() {
        let csv_raw = "名称,描述,数值\n\"项目,A\",\"含逗号描述\",42\n项目B,普通,100\n";
        let t_csv = parse_csv_table(csv_raw, Some("csv"), 500);
        assert_eq!(t_csv.delimiter, b',');
        assert_eq!(t_csv.headers, vec!["名称", "描述", "数值"]);
        assert_eq!(t_csv.rows.len(), 2);
        assert_eq!(t_csv.rows[0][0], "项目,A");

        let tsv_raw = "k\tv\na\t1\nb\t2\n";
        let t_tsv = parse_csv_table(tsv_raw, Some("tsv"), 1);
        assert_eq!(t_tsv.delimiter, b'\t');
        assert_eq!(t_tsv.total_rows, 2);
        assert_eq!(t_tsv.rows.len(), 1);
        assert!(t_tsv.truncated);
    }
}
