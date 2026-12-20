//! 可复用 Markdown 富格式渲染器（同时服务步骤 2 文件预览与步骤 4 开发步骤内置文档阅读器）。

use std::path::{Path, PathBuf};

use gpui::{AnyElement, Context, SharedString, StyledText, div, img, prelude::*, px, rgb};
use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

use crate::files::{SyntaxLang, assert_inside_root, build_line_highlights, to_rel_posix_path};
use crate::ui::theme::{ThemePalette, badge_pill, color_alpha, metrics};

/// 目录大纲条目
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MdTocEntry {
    pub level: u8,
    pub text: String,
    pub block_idx: usize,
}

/// 解析后的块级 Markdown 结构
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MdBlock {
    Heading {
        level: u8,
        text: String,
    },
    Paragraph {
        text: String,
        links: Vec<(String, String)>,
        images: Vec<(String, String)>,
    },
    BlockQuote(String),
    ListItem {
        ordered: bool,
        index: usize,
        task_checked: Option<bool>,
        text: String,
        links: Vec<(String, String)>,
    },
    CodeBlock {
        lang: String,
        code: String,
    },
    Table {
        headers: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    Rule,
}

/// 完整解析结果（含可选 Frontmatter 摘要、大纲与块列表）
#[derive(Debug, Clone, Default)]
pub struct ParsedMarkdown {
    pub frontmatter: Vec<(String, String)>,
    pub toc: Vec<MdTocEntry>,
    pub blocks: Vec<MdBlock>,
}

/// 解析 GFM Markdown（支持标题、表格、任务清单、引用块、代码块、链接与本地相对图片）
pub fn parse_markdown_document(raw: &str) -> ParsedMarkdown {
    let (frontmatter, body) = split_yaml_frontmatter(raw);
    let mut opts = Options::empty();
    opts.insert(Options::ENABLE_TABLES);
    opts.insert(Options::ENABLE_TASKLISTS);
    opts.insert(Options::ENABLE_STRIKETHROUGH);

    let parser = Parser::new_ext(body, opts);
    let mut blocks = Vec::new();
    let mut toc = Vec::new();

    // 状态机累积当前块内容
    let mut in_heading: Option<u8> = None;
    let mut in_blockquote = false;
    let mut in_code_block: Option<String> = None;
    let mut list_stack: Vec<(bool, usize)> = Vec::new();
    let mut in_item = false;
    let mut item_task: Option<bool> = None;

    let mut in_table = false;
    let mut in_table_head = false;
    let mut table_headers: Vec<String> = Vec::new();
    let mut table_rows: Vec<Vec<String>> = Vec::new();
    let mut current_row: Vec<String> = Vec::new();
    let mut current_cell = String::new();
    let mut in_cell = false;

    let mut cur_text = String::new();
    let mut cur_links: Vec<(String, String)> = Vec::new();
    let mut cur_images: Vec<(String, String)> = Vec::new();
    let mut active_link_dest: Option<(String, usize)> = None;
    let mut active_img_dest: Option<(String, usize)> = None;

    for event in parser {
        match event {
            Event::Start(tag) => match tag {
                Tag::Heading { level, .. } => {
                    in_heading = Some(heading_level_num(level));
                    cur_text.clear();
                }
                Tag::Paragraph => {
                    if !in_item && !in_blockquote {
                        cur_text.clear();
                        cur_links.clear();
                        cur_images.clear();
                    }
                }
                Tag::BlockQuote(_) => {
                    in_blockquote = true;
                    cur_text.clear();
                }
                Tag::CodeBlock(kind) => {
                    let lang = match kind {
                        CodeBlockKind::Fenced(info) => info
                            .split_whitespace()
                            .next()
                            .unwrap_or("")
                            .to_string(),
                        CodeBlockKind::Indented => String::new(),
                    };
                    in_code_block = Some(lang);
                    cur_text.clear();
                }
                Tag::List(start_num) => {
                    list_stack.push((start_num.is_some(), start_num.unwrap_or(1) as usize));
                }
                Tag::Item => {
                    in_item = true;
                    item_task = None;
                    cur_text.clear();
                    cur_links.clear();
                }
                Tag::Table(_) => {
                    in_table = true;
                    table_headers.clear();
                    table_rows.clear();
                }
                Tag::TableHead => {
                    in_table_head = true;
                    current_row.clear();
                }
                Tag::TableRow => {
                    current_row.clear();
                }
                Tag::TableCell => {
                    in_cell = true;
                    current_cell.clear();
                }
                Tag::Link { dest_url, .. } => {
                    active_link_dest = Some((dest_url.to_string(), cur_text.len()));
                }
                Tag::Image { dest_url, .. } => {
                    active_img_dest = Some((dest_url.to_string(), cur_text.len()));
                }
                _ => {}
            },
            Event::End(tag_end) => match tag_end {
                TagEnd::Heading(_) => {
                    if let Some(level) = in_heading.take() {
                        let text = cur_text.trim().to_string();
                        if !text.is_empty() {
                            let block_idx = blocks.len();
                            toc.push(MdTocEntry {
                                level,
                                text: text.clone(),
                                block_idx,
                            });
                            blocks.push(MdBlock::Heading { level, text });
                        }
                        cur_text.clear();
                    }
                }
                TagEnd::Paragraph => {
                    if !in_item && !in_blockquote {
                        let text = cur_text.trim().to_string();
                        if !text.is_empty() || !cur_images.is_empty() {
                            blocks.push(MdBlock::Paragraph {
                                text,
                                links: std::mem::take(&mut cur_links),
                                images: std::mem::take(&mut cur_images),
                            });
                        }
                        cur_text.clear();
                    } else if in_blockquote && !cur_text.is_empty() {
                        cur_text.push('\n');
                    }
                }
                TagEnd::BlockQuote(_) => {
                    in_blockquote = false;
                    let text = cur_text.trim().to_string();
                    if !text.is_empty() {
                        blocks.push(MdBlock::BlockQuote(text));
                    }
                    cur_text.clear();
                }
                TagEnd::CodeBlock => {
                    if let Some(lang) = in_code_block.take() {
                        let code = cur_text.trim_end_matches('\n').to_string();
                        blocks.push(MdBlock::CodeBlock { lang, code });
                        cur_text.clear();
                    }
                }
                TagEnd::List(_) => {
                    list_stack.pop();
                }
                TagEnd::Item => {
                    in_item = false;
                    let (ordered, index) = list_stack
                        .last_mut()
                        .map(|(ord, idx)| {
                            let cur = *idx;
                            *idx += 1;
                            (*ord, cur)
                        })
                        .unwrap_or((false, 0));
                    let text = cur_text.trim().to_string();
                    if !text.is_empty() {
                        blocks.push(MdBlock::ListItem {
                            ordered,
                            index,
                            task_checked: item_task.take(),
                            text,
                            links: std::mem::take(&mut cur_links),
                        });
                    }
                    cur_text.clear();
                }
                TagEnd::TableCell => {
                    in_cell = false;
                    current_row.push(current_cell.trim().to_string());
                    current_cell.clear();
                }
                TagEnd::TableHead => {
                    in_table_head = false;
                    table_headers = std::mem::take(&mut current_row);
                }
                TagEnd::TableRow => {
                    if !in_table_head {
                        table_rows.push(std::mem::take(&mut current_row));
                    }
                }
                TagEnd::Table => {
                    in_table = false;
                    blocks.push(MdBlock::Table {
                        headers: std::mem::take(&mut table_headers),
                        rows: std::mem::take(&mut table_rows),
                    });
                }
                TagEnd::Link => {
                    if let Some((dest, start)) = active_link_dest.take() {
                        let label = cur_text
                            .get(start..)
                            .unwrap_or("")
                            .trim()
                            .to_string();
                        cur_links.push((
                            if label.is_empty() { dest.clone() } else { label },
                            dest,
                        ));
                    }
                }
                TagEnd::Image => {
                    if let Some((dest, start)) = active_img_dest.take() {
                        let alt = cur_text
                            .get(start..)
                            .unwrap_or("")
                            .trim()
                            .to_string();
                        cur_images.push((alt, dest));
                    }
                }
                _ => {}
            },
            Event::Text(text) => {
                if in_cell {
                    current_cell.push_str(&text);
                } else {
                    cur_text.push_str(&text);
                }
            }
            Event::Code(code) => {
                if in_cell {
                    current_cell.push('`');
                    current_cell.push_str(&code);
                    current_cell.push('`');
                } else {
                    cur_text.push('`');
                    cur_text.push_str(&code);
                    cur_text.push('`');
                }
            }
            Event::SoftBreak => {
                if in_cell {
                    current_cell.push(' ');
                } else {
                    cur_text.push(' ');
                }
            }
            Event::HardBreak => {
                if in_cell {
                    current_cell.push(' ');
                } else {
                    cur_text.push('\n');
                }
            }
            Event::Rule => {
                if !in_table {
                    blocks.push(MdBlock::Rule);
                }
            }
            Event::TaskListMarker(checked) => {
                item_task = Some(checked);
            }
            _ => {}
        }
    }

    ParsedMarkdown {
        frontmatter,
        toc,
        blocks,
    }
}

/// 安全解析 Markdown 中指向同仓库的相对链接或图片路径（拦截外网 URL、锚点及越界 `../`）
pub fn resolve_doc_relative_path(
    project_root: &Path,
    doc_rel_path: &str,
    href: &str,
) -> Option<(PathBuf, String)> {
    let clean = href.trim().split('#').next().unwrap_or("").trim();
    if clean.is_empty()
        || clean.starts_with("http://")
        || clean.starts_with("https://")
        || clean.starts_with("mailto:")
        || clean.starts_with("data:")
    {
        return None;
    }

    // 处理 URL 百分号编码（如空格 `%20`）
    let decoded = clean.replace("%20", " ");
    let base_dir = Path::new(doc_rel_path)
        .parent()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default();
    let combined_rel = if base_dir.is_empty() {
        decoded
    } else {
        format!("{base_dir}/{decoded}")
    };

    let abs = assert_inside_root(project_root, &combined_rel).ok()?;
    if !abs.is_file() {
        return None;
    }
    let rel = to_rel_posix_path(project_root, &abs).ok()?;
    Some((abs, rel))
}

/// 渲染可复用的 Markdown 阅读视图（支持正文、高亮代码块一键复制、表格、本地图片与可收起大纲）
#[allow(clippy::too_many_arguments)]
pub fn render_markdown_document<V: 'static>(
    raw: &str,
    project_root: &Path,
    doc_rel_path: &str,
    theme: ThemePalette,
    show_toc: bool,
    cx: &mut Context<V>,
    on_copy_code: impl Fn(&mut V, String, &mut Context<V>) + Clone + 'static,
    on_open_link: impl Fn(&mut V, String, &mut Context<V>) + Clone + 'static,
) -> AnyElement {
    let parsed = parse_markdown_document(raw);

    let mut content = div()
        .id("md-doc-body-scroll")
        .flex_1()
        .min_w_0()
        .min_h_0()
        .overflow_y_scroll()
        .p(px(20.0))
        .bg(rgb(theme.bg_canvas))
        .flex()
        .flex_col()
        .gap(px(10.0));

    // 若存在 YAML Frontmatter，以紧凑暖米黄元信息条展示而非堆砌原始 YAML
    if !parsed.frontmatter.is_empty() {
        let mut fm_bar = div()
            .p(px(10.0))
            .rounded(px(metrics::RADIUS_MD))
            .bg(rgb(theme.bg_panel))
            .border_1()
            .border_color(rgb(theme.border_subtle))
            .flex()
            .flex_wrap()
            .gap(px(6.0));
        for (k, v) in parsed.frontmatter.iter().take(8) {
            fm_bar = fm_bar.child(badge_pill(format!("{k}: {v}"), theme.accent_violet));
        }
        content = content.child(fm_bar);
    }

    for (block_idx, block) in parsed.blocks.into_iter().enumerate() {
        match block {
            MdBlock::Heading { level, text } => {
                let (size_px, mt_px) = match level {
                    1 => (20.0, 6.0),
                    2 => (16.5, 10.0),
                    3 => (14.5, 8.0),
                    _ => (13.5, 6.0),
                };
                content = content.child(
                    div()
                        .mt(px(mt_px))
                        .pb(px(if level <= 2 { 4.0 } else { 0.0 }))
                        .when(level <= 2, |el| {
                            el.border_b_1().border_color(rgb(theme.border_subtle))
                        })
                        .text_size(px(size_px))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(rgb(theme.text_primary))
                        .child(SharedString::from(text)),
                );
            }
            MdBlock::Paragraph {
                text,
                links,
                images,
            } => {
                if !text.is_empty() {
                    content = content.child(
                        div()
                            .text_size(px(metrics::FONT_BASE))
                            .line_height(px(22.0))
                            .text_color(rgb(theme.text_primary))
                            .child(SharedString::from(text)),
                    );
                }

                // 同仓可点击相对链接胶囊
                let local_links: Vec<(String, String)> = links
                    .into_iter()
                    .filter_map(|(label, href)| {
                        resolve_doc_relative_path(project_root, doc_rel_path, &href)
                            .map(|(_, rel)| (label, rel))
                    })
                    .collect();
                if !local_links.is_empty() {
                    let mut link_row = div().flex().flex_wrap().gap(px(6.0));
                    for (l_idx, (label, rel)) in local_links.into_iter().enumerate() {
                        let cb = on_open_link.clone();
                        link_row = link_row.child(
                            div()
                                .id(("md-link", block_idx * 32 + l_idx))
                                .cursor_pointer()
                                .px(px(8.0))
                                .py(px(2.0))
                                .rounded(px(metrics::RADIUS_SM))
                                .bg(color_alpha(theme.accent_primary, 0x16))
                                .border_1()
                                .border_color(color_alpha(theme.accent_primary, 0x45))
                                .text_size(px(metrics::FONT_XS))
                                .text_color(rgb(theme.accent_primary))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cb(this, rel.clone(), cx);
                                }))
                                .child(SharedString::from(format!("打开：{label}"))),
                        );
                    }
                    content = content.child(link_row);
                }

                // 本地相对图片安全渲染
                for (alt, href) in images {
                    if let Some((abs_img, _)) =
                        resolve_doc_relative_path(project_root, doc_rel_path, &href)
                    {
                        content = content.child(
                            div()
                                .p(px(8.0))
                                .rounded(px(metrics::RADIUS_MD))
                                .bg(rgb(theme.bg_panel))
                                .border_1()
                                .border_color(rgb(theme.border_subtle))
                                .flex()
                                .flex_col()
                                .gap(px(4.0))
                                .child(img(abs_img).max_w(px(720.0)).max_h(px(420.0)))
                                .when(!alt.is_empty(), |el| {
                                    el.child(
                                        div()
                                            .text_size(px(metrics::FONT_XS))
                                            .text_color(rgb(theme.text_muted))
                                            .child(SharedString::from(alt)),
                                    )
                                }),
                        );
                    }
                }
            }
            MdBlock::BlockQuote(text) => {
                content = content.child(
                    div()
                        .pl(px(12.0))
                        .py(px(6.0))
                        .pr(px(10.0))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(rgb(theme.bg_card))
                        .border_l_3()
                        .border_color(rgb(theme.accent_amber))
                        .text_size(px(metrics::FONT_SM))
                        .text_color(rgb(theme.text_secondary))
                        .child(SharedString::from(text)),
                );
            }
            MdBlock::ListItem {
                ordered,
                index,
                task_checked,
                text,
                links,
            } => {
                let marker = match task_checked {
                    Some(true) => "[✓]".to_string(),
                    Some(false) => "[ ]".to_string(),
                    None if ordered => format!("{index}."),
                    None => "•".to_string(),
                };
                let mut item_col = div().flex().flex_col().gap(px(4.0)).child(
                    div()
                        .flex()
                        .items_start()
                        .gap(px(8.0))
                        .pl(px(6.0))
                        .child(
                            div()
                                .flex_none()
                                .font_family(theme.font_mono)
                                .text_size(px(metrics::FONT_SM))
                                .text_color(rgb(theme.accent_primary))
                                .child(SharedString::from(marker)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(metrics::FONT_BASE))
                                .line_height(px(21.0))
                                .text_color(rgb(theme.text_primary))
                                .child(SharedString::from(text)),
                        ),
                );
                for (l_idx, (label, href)) in links.into_iter().enumerate() {
                    if let Some((_, rel)) =
                        resolve_doc_relative_path(project_root, doc_rel_path, &href)
                    {
                        let cb = on_open_link.clone();
                        item_col = item_col.child(
                            div()
                                .id(("md-item-link", block_idx * 32 + l_idx))
                                .cursor_pointer()
                                .ml(px(22.0))
                                .px(px(6.0))
                                .py(px(1.5))
                                .rounded(px(metrics::RADIUS_SM))
                                .bg(color_alpha(theme.accent_primary, 0x14))
                                .text_size(px(metrics::FONT_XS))
                                .text_color(rgb(theme.accent_primary))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cb(this, rel.clone(), cx);
                                }))
                                .child(SharedString::from(format!("→ {label}"))),
                        );
                    }
                }
                content = content.child(item_col);
            }
            MdBlock::CodeBlock { lang, code } => {
                let syntax = SyntaxLang::detect(&format!("x.{lang}"), Some(&lang));
                let copy_payload = code.clone();
                let copy_cb = on_copy_code.clone();
                let mut code_lines = div()
                    .p(px(10.0))
                    .font_family(theme.font_mono)
                    .text_size(px(metrics::FONT_SM))
                    .flex()
                    .flex_col()
                    .gap(px(2.0));
                for line in code.lines() {
                    let disp = if line.is_empty() { " " } else { line };
                    let hl = build_line_highlights(disp, syntax, theme, &[]);
                    let styled = if hl.is_empty() {
                        StyledText::new(SharedString::from(disp.to_string()))
                    } else {
                        StyledText::new(SharedString::from(disp.to_string())).with_highlights(hl)
                    };
                    code_lines = code_lines.child(styled);
                }

                content = content.child(
                    div()
                        .rounded(px(metrics::RADIUS_MD))
                        .bg(rgb(theme.bg_panel))
                        .border_1()
                        .border_color(rgb(theme.border_subtle))
                        .overflow_hidden()
                        .child(
                            div()
                                .px(px(10.0))
                                .py(px(4.0))
                                .bg(rgb(theme.bg_sidebar))
                                .border_b_1()
                                .border_color(rgb(theme.border_subtle))
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .font_family(theme.font_mono)
                                        .text_size(px(10.0))
                                        .text_color(rgb(theme.text_muted))
                                        .child(SharedString::from(if lang.is_empty() {
                                            "code".to_string()
                                        } else {
                                            lang
                                        })),
                                )
                                .child(
                                    div()
                                        .id(("md-copy-code", block_idx))
                                        .cursor_pointer()
                                        .px(px(7.0))
                                        .py(px(1.5))
                                        .rounded(px(metrics::RADIUS_SM))
                                        .bg(rgb(theme.bg_card))
                                        .hover(|s| s.bg(rgb(theme.bg_card_hover)))
                                        .border_1()
                                        .border_color(rgb(theme.border_subtle))
                                        .text_size(px(10.0))
                                        .text_color(rgb(theme.accent_primary))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            copy_cb(this, copy_payload.clone(), cx);
                                        }))
                                        .child("复制代码"),
                                ),
                        )
                        .child(code_lines),
                );
            }
            MdBlock::Table { headers, rows } => {
                let mut table_el = div()
                    .w_full()
                    .rounded(px(metrics::RADIUS_MD))
                    .bg(rgb(theme.bg_panel))
                    .border_1()
                    .border_color(rgb(theme.border_subtle))
                    .overflow_hidden()
                    .flex()
                    .flex_col();

                if !headers.is_empty() {
                    let mut hrow = div()
                        .w_full()
                        .flex()
                        .bg(rgb(theme.bg_sidebar))
                        .border_b_1()
                        .border_color(rgb(theme.border_subtle));
                    for h in headers {
                        hrow = hrow.child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .px(px(8.0))
                                .py(px(5.0))
                                .text_size(px(metrics::FONT_XS))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(rgb(theme.text_primary))
                                .child(SharedString::from(h)),
                        );
                    }
                    table_el = table_el.child(hrow);
                }

                for (r_idx, row) in rows.into_iter().enumerate() {
                    let mut r_el = div()
                        .w_full()
                        .flex()
                        .bg(if r_idx % 2 == 1 {
                            rgb(theme.bg_card)
                        } else {
                            rgb(theme.bg_panel)
                        })
                        .border_b_1()
                        .border_color(color_alpha(theme.border_subtle, 0x80));
                    for cell in row {
                        r_el = r_el.child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .px(px(8.0))
                                .py(px(5.0))
                                .text_size(px(metrics::FONT_XS))
                                .text_color(rgb(theme.text_secondary))
                                .child(SharedString::from(cell)),
                        );
                    }
                    table_el = table_el.child(r_el);
                }

                content = content.child(table_el);
            }
            MdBlock::Rule => {
                content = content.child(div().my(px(4.0)).h(px(1.0)).w_full().bg(rgb(theme.border_subtle)));
            }
        }
    }

    // 右侧可收起目录大纲（TOC）
    let toc_panel = if show_toc && !parsed.toc.is_empty() {
        let mut toc_list = div()
            .id("md-toc-scroll")
            .w(px(210.0))
            .flex_none()
            .h_full()
            .overflow_y_scroll()
            .p(px(10.0))
            .bg(rgb(theme.bg_sidebar))
            .border_l_1()
            .border_color(rgb(theme.border_subtle))
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(
                div()
                    .pb(px(4.0))
                    .border_b_1()
                    .border_color(rgb(theme.border_subtle))
                    .text_size(px(metrics::FONT_XS))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(rgb(theme.text_secondary))
                    .child("目录大纲"),
            );
        for entry in parsed.toc {
            let indent = (entry.level.saturating_sub(1) as f32) * 10.0;
            toc_list = toc_list.child(
                div()
                    .pl(px(indent))
                    .py(px(2.0))
                    .text_size(px(metrics::FONT_XS))
                    .text_color(if entry.level <= 2 {
                        rgb(theme.text_primary)
                    } else {
                        rgb(theme.text_muted)
                    })
                    .child(SharedString::from(entry.text)),
            );
        }
        Some(toc_list)
    } else {
        None
    };

    div()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .size_full()
        .flex()
        .child(content)
        .when_some(toc_panel, |el, toc| el.child(toc))
        .into_any_element()
}

fn heading_level_num(level: HeadingLevel) -> u8 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

fn split_yaml_frontmatter(raw: &str) -> (Vec<(String, String)>, &str) {
    let trimmed = raw.trim_start_matches('\u{feff}');
    if !trimmed.starts_with("---\n") && !trimmed.starts_with("---\r\n") {
        return (Vec::new(), trimmed);
    }
    let after_first = if let Some(rest) = trimmed.strip_prefix("---\r\n") {
        rest
    } else if let Some(rest) = trimmed.strip_prefix("---\n") {
        rest
    } else {
        return (Vec::new(), trimmed);
    };

    let mut pairs = Vec::new();
    let mut offset = 0usize;
    for line in after_first.split_inclusive('\n') {
        let clean = line.trim_end_matches(['\r', '\n']);
        offset += line.len();
        if clean.trim() == "---" {
            return (pairs, &after_first[offset..]);
        }
        if !clean.starts_with(' ')
            && !clean.starts_with('\t')
            && let Some((k, v)) = clean.split_once(':')
        {
            let key = k.trim();
            let val = v.trim().trim_matches('"').trim_matches('\'');
            if !key.is_empty() && !val.is_empty() {
                pairs.push((key.to_string(), val.to_string()));
            }
        }
    }
    (Vec::new(), trimmed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn parses_frontmatter_toc_tables_code_and_tasks() {
        let md = "\
---
schema: agy-steps/v1
title: 测试文档
---

# 一级标题

普通段落 [链接](other.md)

## 二级表格

| 列1 | 列2 |
|---|---|
| A | B |

- [x] 已完成任务
- [ ] 待办任务

```rust
fn demo() {}
```
";
        let parsed = parse_markdown_document(md);
        assert_eq!(parsed.frontmatter.len(), 2);
        assert_eq!(parsed.toc.len(), 2);
        assert_eq!(parsed.toc[0].text, "一级标题");
        assert!(parsed.blocks.iter().any(|b| matches!(b, MdBlock::Table { headers, rows } if headers.len() == 2 && rows.len() == 1)));
        assert!(parsed.blocks.iter().any(|b| matches!(b, MdBlock::CodeBlock { lang, .. } if lang == "rust")));
        assert!(parsed.blocks.iter().any(|b| matches!(b, MdBlock::ListItem { task_checked: Some(true), .. })));
    }

    #[test]
    fn resolves_relative_image_path_safely_and_blocks_escape() {
        let tmp = TempDir::new().unwrap();
        fs::create_dir_all(tmp.path().join("docs").join("img")).unwrap();
        fs::write(tmp.path().join("docs").join("img").join("demo.png"), [0u8; 4]).unwrap();

        let ok = resolve_doc_relative_path(tmp.path(), "docs/guide.md", "img/demo.png");
        assert!(ok.is_some());
        assert_eq!(ok.unwrap().1, "docs/img/demo.png");

        assert!(resolve_doc_relative_path(tmp.path(), "docs/guide.md", "../../secret.png").is_none());
        assert!(resolve_doc_relative_path(tmp.path(), "docs/guide.md", "https://example.com/a.png").is_none());
    }
}
