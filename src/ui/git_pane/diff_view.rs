//! 可复用的米黄色高对比 Unified / Split 词级 Diff 阅读器（服务 3.1 本地变更与 3.2 提交历史详情）。

use gpui::{
    AnyElement, Context, FontWeight, HighlightStyle, SharedString, StyledText, div, prelude::*, px,
    rgb,
};

use crate::git::{DiffLine, DiffLineKind, DiffViewMode, ParsedFileDiff};
use crate::ui::theme::{ThemePalette, badge_pill, color_alpha, metrics};

/// 提取 Diff 首个变动行对应的新文件行号（1-based），用于「打开原文件」直接滚到修改处
fn first_changed_new_line(diff: &ParsedFileDiff) -> Option<usize> {
    for hunk in &diff.hunks {
        for line in &hunk.lines {
            if matches!(line.kind, DiffLineKind::Added)
                && let Some(n) = line.new_lineno
            {
                return Some(n);
            }
        }
        if hunk.new_start > 0 {
            return Some(hunk.new_start);
        }
    }
    None
}

/// 渲染通用文件 Diff 视图（顶部工具条 + 截断/二进制提示 + Unified 单栏或 Split 左右分栏）
#[allow(clippy::too_many_arguments)]
pub fn render_diff_viewer<V: 'static>(
    diff: Option<&ParsedFileDiff>,
    loading: bool,
    mode: DiffViewMode,
    ignore_ws: bool,
    t: ThemePalette,
    id_prefix: &'static str,
    cx: &mut Context<V>,
    on_set_mode: impl Fn(&mut V, DiffViewMode, &mut Context<V>) + Clone + 'static,
    on_toggle_ignore_ws: impl Fn(&mut V, &mut Context<V>) + 'static,
    on_open_source: impl Fn(&mut V, String, Option<usize>, &mut Context<V>) + 'static,
) -> AnyElement {
    let on_unified = on_set_mode.clone();
    let on_split = on_set_mode;
    let open_src_info = diff.map(|d| (d.file_path.clone(), first_changed_new_line(d)));

    let title = diff
        .map(|d| d.file_path.clone())
        .unwrap_or_else(|| "未选择文件".to_string());

    let toolbar = div()
        .w_full()
        .h(px(32.0))
        .flex_none()
        .px(px(12.0))
        .bg(rgb(t.bg_sidebar))
        .border_b_1()
        .border_color(rgb(t.border_subtle))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .text_size(px(metrics::FONT_SM))
                        .font_family(t.font_mono)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(t.text_primary))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .child(SharedString::from(title)),
                )
                .when_some(diff, |el, d| {
                    el.when(d.additions > 0 || d.deletions > 0, |inner| {
                        inner
                            .child(badge_pill(format!("+{}", d.additions), t.accent_emerald))
                            .child(badge_pill(format!("-{}", d.deletions), t.accent_rose))
                    })
                }),
        )
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(5.0))
                .when_some(open_src_info, |el, (path, line)| {
                    el.child(
                        div()
                            .id((id_prefix, 4usize))
                            .cursor_pointer()
                            .px(px(7.0))
                            .py(px(2.0))
                            .rounded(px(metrics::RADIUS_SM))
                            .bg(color_alpha(t.accent_primary, 0x16))
                            .hover(|s| s.bg(color_alpha(t.accent_primary, 0x2C)))
                            .border_1()
                            .border_color(color_alpha(t.accent_primary, 0x55))
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(t.accent_primary))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                on_open_source(this, path.clone(), line, cx);
                            }))
                            .child("打开原文件 →"),
                    )
                })
                .child(diff_ctrl_btn(
                    (id_prefix, 1usize),
                    "Unified",
                    mode == DiffViewMode::Unified,
                    t,
                    cx.listener(move |this, _, _, cx| {
                        on_unified(this, DiffViewMode::Unified, cx);
                    }),
                ))
                .child(diff_ctrl_btn(
                    (id_prefix, 2usize),
                    "Split",
                    mode == DiffViewMode::Split,
                    t,
                    cx.listener(move |this, _, _, cx| {
                        on_split(this, DiffViewMode::Split, cx);
                    }),
                ))
                .child(diff_ctrl_btn(
                    (id_prefix, 3usize),
                    if ignore_ws { "忽略空白✓" } else { "忽略空白" },
                    ignore_ws,
                    t,
                    cx.listener(move |this, _, _, cx| {
                        on_toggle_ignore_ws(this, cx);
                    }),
                )),
        );

    let body: AnyElement = if loading {
        empty_diff_card("正在加载文件差异...", "请稍候，正在通过只读防锁 Git 引擎解析 Diff。", t)
    } else if let Some(d) = diff {
        if d.is_binary {
            empty_diff_card(
                "二进制文件差异",
                "检测到该文件包含非文本二进制内容，已安全跳过逐行文本对比。",
                t,
            )
        } else if d.is_empty() {
            empty_diff_card(
                "无可见文本差异",
                "当前文件内容与对比基线一致（或仅含空白变动且已开启忽略空白）。",
                t,
            )
        } else {
            let mut scroll = div()
                .id((id_prefix, 99usize))
                .flex_1()
                .min_h_0()
                .w_full()
                .overflow_y_scroll()
                .bg(rgb(t.bg_canvas))
                .flex()
                .flex_col();

            if d.truncated {
                scroll = scroll.child(
                    div()
                        .w_full()
                        .px(px(12.0))
                        .py(px(6.0))
                        .bg(color_alpha(t.accent_amber, 0x24))
                        .border_b_1()
                        .border_color(color_alpha(t.accent_amber, 0x55))
                        .text_size(px(metrics::FONT_XS))
                        .text_color(rgb(t.accent_amber))
                        .child("该文件 Diff 行数超过 4000 行，已自动截断保护流畅度。"),
                );
            }

            for hunk in &d.hunks {
                scroll = scroll.child(
                    div()
                        .w_full()
                        .px(px(12.0))
                        .py(px(4.0))
                        .bg(rgb(t.bg_sidebar))
                        .border_y_1()
                        .border_color(rgb(t.border_subtle))
                        .text_size(px(11.0))
                        .font_family(t.font_mono)
                        .text_color(rgb(t.accent_primary))
                        .child(SharedString::from(hunk.header.clone())),
                );

                match mode {
                    DiffViewMode::Unified => {
                        for line in &hunk.lines {
                            scroll = scroll.child(render_unified_line(line, t));
                        }
                    }
                    DiffViewMode::Split => {
                        for row in &hunk.split_rows {
                            scroll = scroll.child(
                                div()
                                    .w_full()
                                    .flex()
                                    .border_b_1()
                                    .border_color(color_alpha(t.border_subtle, 0x45))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .border_r_1()
                                            .border_color(rgb(t.border_subtle))
                                            .child(render_split_cell(row.left.as_ref(), true, t)),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .child(render_split_cell(row.right.as_ref(), false, t)),
                                    ),
                            );
                        }
                    }
                }
            }

            scroll.into_any_element()
        }
    } else {
        empty_diff_card(
            "选择左侧变更文件查看 Diff",
            "点击任意已暂存、未暂存或未跟踪文件，即可在此切换 Unified 单栏与 Split 左右词级对比。",
            t,
        )
    };

    div()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .size_full()
        .flex()
        .flex_col()
        .bg(rgb(t.bg_canvas))
        .child(toolbar)
        .child(body)
        .into_any_element()
}

fn render_unified_line(line: &DiffLine, t: ThemePalette) -> AnyElement {
    let (bg, marker, marker_color, word_bg) = match line.kind {
        DiffLineKind::Added => (
            color_alpha(t.accent_emerald, 0x1D),
            "+",
            t.accent_emerald,
            color_alpha(t.accent_emerald, 0x48),
        ),
        DiffLineKind::Removed => (
            color_alpha(t.accent_rose, 0x1D),
            "-",
            t.accent_rose,
            color_alpha(t.accent_rose, 0x48),
        ),
        DiffLineKind::Context => (rgb(t.bg_canvas).into(), " ", t.text_muted, color_alpha(t.bg_canvas, 0)),
        DiffLineKind::Meta => (rgb(t.bg_sidebar).into(), "\\", t.text_muted, color_alpha(t.bg_sidebar, 0)),
    };

    let old_no = line
        .old_lineno
        .map(|n| format!("{n:>4}"))
        .unwrap_or_else(|| "    ".to_string());
    let new_no = line
        .new_lineno
        .map(|n| format!("{n:>4}"))
        .unwrap_or_else(|| "    ".to_string());

    div()
        .w_full()
        .bg(bg)
        .px(px(6.0))
        .py(px(1.5))
        .flex()
        .items_start()
        .gap(px(6.0))
        .font_family(t.font_mono)
        .text_size(px(12.0))
        .child(
            div()
                .w(px(36.0))
                .flex_none()
                .text_color(rgb(t.text_muted))
                .child(SharedString::from(old_no)),
        )
        .child(
            div()
                .w(px(36.0))
                .flex_none()
                .text_color(rgb(t.text_muted))
                .child(SharedString::from(new_no)),
        )
        .child(
            div()
                .w(px(12.0))
                .flex_none()
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(marker_color))
                .child(marker),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_color(rgb(t.text_primary))
                .child(build_diff_styled_text(line, word_bg)),
        )
        .into_any_element()
}

fn render_split_cell(line: Option<&DiffLine>, is_left: bool, t: ThemePalette) -> AnyElement {
    let Some(line) = line else {
        return div()
            .w_full()
            .h(px(20.0))
            .bg(rgb(t.bg_sidebar))
            .into_any_element();
    };

    let (bg, marker, marker_color, word_bg) = match line.kind {
        DiffLineKind::Added => (
            color_alpha(t.accent_emerald, 0x1D),
            "+",
            t.accent_emerald,
            color_alpha(t.accent_emerald, 0x48),
        ),
        DiffLineKind::Removed => (
            color_alpha(t.accent_rose, 0x1D),
            "-",
            t.accent_rose,
            color_alpha(t.accent_rose, 0x48),
        ),
        DiffLineKind::Context | DiffLineKind::Meta => (
            rgb(t.bg_canvas).into(),
            " ",
            t.text_muted,
            color_alpha(t.bg_canvas, 0),
        ),
    };

    let lineno = if is_left {
        line.old_lineno
    } else {
        line.new_lineno
    }
    .map(|n| format!("{n:>4}"))
    .unwrap_or_else(|| "    ".to_string());

    div()
        .w_full()
        .bg(bg)
        .px(px(6.0))
        .py(px(1.5))
        .flex()
        .items_start()
        .gap(px(5.0))
        .font_family(t.font_mono)
        .text_size(px(11.5))
        .child(
            div()
                .w(px(34.0))
                .flex_none()
                .text_color(rgb(t.text_muted))
                .child(SharedString::from(lineno)),
        )
        .child(
            div()
                .w(px(10.0))
                .flex_none()
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(marker_color))
                .child(marker),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .text_color(rgb(t.text_primary))
                .child(build_diff_styled_text(line, word_bg)),
        )
        .into_any_element()
}

fn build_diff_styled_text(line: &DiffLine, word_bg: gpui::Hsla) -> StyledText {
    if line.text.is_empty() {
        return StyledText::new(SharedString::from(" "));
    }
    if line.word_highlights.is_empty() {
        return StyledText::new(SharedString::from(line.text.clone()));
    }
    let mut highlights = Vec::new();
    for range in &line.word_highlights {
        if range.start < range.end
            && range.end <= line.text.len()
            && line.text.is_char_boundary(range.start)
            && line.text.is_char_boundary(range.end)
        {
            highlights.push((
                range.clone(),
                HighlightStyle {
                    background_color: Some(word_bg),
                    font_weight: Some(FontWeight::SEMIBOLD),
                    ..Default::default()
                },
            ));
        }
    }
    if highlights.is_empty() {
        StyledText::new(SharedString::from(line.text.clone()))
    } else {
        StyledText::new(SharedString::from(line.text.clone())).with_highlights(highlights)
    }
}

fn diff_ctrl_btn(
    id: (&'static str, usize),
    label: &'static str,
    active: bool,
    t: ThemePalette,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .cursor_pointer()
        .px(px(7.0))
        .py(px(2.0))
        .rounded(px(metrics::RADIUS_SM))
        .bg(if active {
            rgb(t.bg_card_active)
        } else {
            rgb(t.bg_panel)
        })
        .border_1()
        .border_color(if active {
            rgb(t.accent_primary)
        } else {
            rgb(t.border_subtle)
        })
        .text_size(px(10.5))
        .font_weight(if active {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::NORMAL
        })
        .text_color(if active {
            rgb(t.accent_primary)
        } else {
            rgb(t.text_secondary)
        })
        .on_click(on_click)
        .child(label)
        .into_any_element()
}

fn empty_diff_card(title: &'static str, desc: &'static str, t: ThemePalette) -> AnyElement {
    div()
        .flex_1()
        .size_full()
        .p(px(20.0))
        .bg(rgb(t.bg_canvas))
        .child(
            div()
                .max_w(px(580.0))
                .p(px(16.0))
                .rounded(px(metrics::RADIUS_LG))
                .bg(rgb(t.bg_panel))
                .border_1()
                .border_color(rgb(t.border_subtle))
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .text_size(px(metrics::FONT_MD))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(t.text_primary))
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(metrics::FONT_SM))
                        .text_color(rgb(t.text_secondary))
                        .child(desc),
                ),
        )
        .into_any_element()
}
