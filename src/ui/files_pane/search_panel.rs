//! Zed 风格 `Ctrl+Shift+F` 全工程全文内容搜索面板：支持区分大小写、正则开关、按文件分组折叠与点击跳行高亮。

use gpui::{
    AnyElement, Context, FontWeight, HighlightStyle, SharedString, StyledText, div, prelude::*, px,
    rgb,
};

use crate::ui::app_view::ProjectsMgrApp;
use crate::ui::files_pane::state::{FilesLeftPanelMode, parent_rel_of};
use crate::ui::theme::{color_alpha, metrics};

/// 渲染全工程全文搜索左侧面板（与目录树共享左栏位置，可随时切回工程文件树）。
pub fn render_content_search_panel(
    app: &ProjectsMgrApp,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let fs_state = &app.files_state;
    let panel_width = fs_state.tree_width.max(300.0);

    // 顶部切换条（工程文件 | 全文搜索 + 快开按钮）
    let header = div()
        .w_full()
        .h(px(30.0))
        .flex_none()
        .px(px(8.0))
        .bg(rgb(t.bg_sidebar))
        .border_b_1()
        .border_color(rgb(t.border_subtle))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(4.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(4.0))
                .child(mode_pill(
                    "left-mode-tree",
                    "工程文件",
                    fs_state.left_panel_mode == FilesLeftPanelMode::Tree,
                    t,
                    cx.listener(|this, _, _, cx| {
                        this.set_files_left_panel_mode(FilesLeftPanelMode::Tree, cx);
                    }),
                ))
                .child(mode_pill(
                    "left-mode-search",
                    "全文搜索",
                    fs_state.left_panel_mode == FilesLeftPanelMode::Search,
                    t,
                    cx.listener(|this, _, _, cx| {
                        this.set_files_left_panel_mode(FilesLeftPanelMode::Search, cx);
                    }),
                )),
        )
        .child(
            div()
                .id("search-open-quick-open")
                .cursor_pointer()
                .px(px(6.0))
                .py(px(2.0))
                .rounded(px(metrics::RADIUS_SM))
                .bg(rgb(t.bg_card))
                .hover(|s| s.bg(rgb(t.bg_card_hover)))
                .border_1()
                .border_color(rgb(t.border_subtle))
                .text_size(px(10.0))
                .text_color(rgb(t.text_secondary))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.open_quick_open(window, cx);
                }))
                .child("Ctrl+P"),
        );

    // 搜索输入框与开关行
    let controls = div()
        .w_full()
        .flex_none()
        .p(px(8.0))
        .border_b_1()
        .border_color(rgb(t.border_subtle))
        .bg(rgb(t.bg_card))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(app.content_search_input.clone())
        .child(
            div()
                .w_full()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(4.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .child(toggle_pill(
                            "search-toggle-case",
                            "Aa 区分大小写",
                            fs_state.content_search_case_sensitive,
                            t,
                            cx.listener(|this, _, _, cx| {
                                this.toggle_content_search_case_sensitive(cx);
                            }),
                        ))
                        .child(toggle_pill(
                            "search-toggle-regex",
                            ".* 正则",
                            fs_state.content_search_use_regex,
                            t,
                            cx.listener(|this, _, _, cx| {
                                this.toggle_content_search_regex(cx);
                            }),
                        )),
                )
                .child(
                    div()
                        .id("search-run-btn")
                        .cursor_pointer()
                        .px(px(8.0))
                        .py(px(2.0))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(rgb(t.accent_primary))
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(t.text_on_accent))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.trigger_content_search(cx);
                        }))
                        .child("搜索"),
                ),
        );

    // 摘要状态栏或错误提示
    let summary_bar: AnyElement = if let Some(err) = fs_state.content_search_error.as_deref() {
        div()
            .w_full()
            .flex_none()
            .px(px(10.0))
            .py(px(6.0))
            .bg(color_alpha(t.accent_rose, 0x1F))
            .border_b_1()
            .border_color(color_alpha(t.accent_rose, 0x55))
            .text_size(px(metrics::FONT_XS))
            .text_color(rgb(t.accent_rose))
            .child(SharedString::from(err.to_string()))
            .into_any_element()
    } else {
        let summary_text = if fs_state.content_search_running {
            "正在全工程并发检索中...".to_string()
        } else if fs_state.content_search_query.is_empty() {
            "输入关键词后实时检索，点击结果直达目标行".to_string()
        } else {
            let res = &fs_state.content_search_result;
            let cap_note = if res.truncated {
                "（已达上限 500 处）"
            } else {
                ""
            };
            format!(
                "{} 处命中 · {} 个文件（扫描 {} 个文本文件）{}",
                res.total_matches,
                res.files.len(),
                res.scanned_files,
                cap_note
            )
        };
        div()
            .w_full()
            .flex_none()
            .px(px(10.0))
            .py(px(5.0))
            .bg(rgb(t.bg_sidebar))
            .border_b_1()
            .border_color(rgb(t.border_subtle))
            .text_size(px(11.0))
            .text_color(rgb(t.text_secondary))
            .child(SharedString::from(summary_text))
            .into_any_element()
    };

    // 按文件分组可折叠的结果列表
    let mut results_scroll = div()
        .id("content-search-results-scroll")
        .flex_1()
        .min_h_0()
        .w_full()
        .overflow_y_scroll()
        .p(px(6.0))
        .flex()
        .flex_col()
        .gap(px(4.0));

    let files = &fs_state.content_search_result.files;
    if !fs_state.content_search_running
        && fs_state.content_search_error.is_none()
        && !fs_state.content_search_query.is_empty()
        && files.is_empty()
    {
        results_scroll = results_scroll.child(
            div()
                .px(px(8.0))
                .py(px(14.0))
                .text_size(px(metrics::FONT_SM))
                .text_color(rgb(t.text_muted))
                .child("未在项目文本文件中找到匹配内容（已自动跳过二进制与噪声目录）。"),
        );
    } else {
        for (file_idx, file_group) in files.iter().enumerate() {
            let is_collapsed = fs_state
                .content_search_collapsed_files
                .contains(&file_group.rel_path);
            let rel_toggle = file_group.rel_path.clone();
            let parent_dir = parent_rel_of(&file_group.rel_path);

            let mut group_el = div()
                .w_full()
                .flex()
                .flex_col()
                .rounded(px(metrics::RADIUS_MD))
                .bg(rgb(t.bg_card))
                .border_1()
                .border_color(rgb(t.border_subtle))
                .child(
                    div()
                        .id(("search-file-hdr", file_idx))
                        .cursor_pointer()
                        .w_full()
                        .px(px(8.0))
                        .py(px(5.0))
                        .bg(rgb(t.bg_sidebar))
                        .hover(|s| s.bg(rgb(t.bg_card_hover)))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(6.0))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.toggle_content_search_file_group(&rel_toggle, cx);
                        }))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .text_color(rgb(t.text_muted))
                                        .child(if is_collapsed { "▸" } else { "▾" }),
                                )
                                .child(
                                    div()
                                        .text_size(px(metrics::FONT_XS))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(t.text_primary))
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .child(SharedString::from(file_group.file_name.clone())),
                                )
                                .when(!parent_dir.is_empty(), |el| {
                                    el.child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .text_size(px(10.0))
                                            .font_family(t.font_mono)
                                            .text_color(rgb(t.text_muted))
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .child(SharedString::from(parent_dir)),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .flex_none()
                                .px(px(5.0))
                                .py(px(1.0))
                                .rounded(px(99.0))
                                .bg(rgb(t.bg_card_active))
                                .text_size(px(10.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(t.text_primary))
                                .child(SharedString::from(file_group.matches.len().to_string())),
                        ),
                );

            if !is_collapsed {
                let mut rows = div().w_full().flex().flex_col().py(px(2.0));
                for (m_idx, hit) in file_group.matches.iter().enumerate() {
                    let rel_jump = file_group.rel_path.clone();
                    let line_no = hit.line_number;

                    let range = &hit.match_range_in_snippet;
                    let snippet_styled = if range.start < range.end
                        && range.end <= hit.snippet.len()
                        && hit.snippet.is_char_boundary(range.start)
                        && hit.snippet.is_char_boundary(range.end)
                    {
                        StyledText::new(SharedString::from(hit.snippet.clone())).with_highlights(
                            vec![(
                                range.clone(),
                                HighlightStyle {
                                    color: Some(rgb(t.accent_primary).into()),
                                    background_color: Some(color_alpha(t.accent_amber, 0x45)),
                                    font_weight: Some(FontWeight::SEMIBOLD),
                                    ..Default::default()
                                },
                            )],
                        )
                    } else {
                        StyledText::new(SharedString::from(hit.snippet.clone()))
                    };

                    rows = rows.child(
                        div()
                            .id(("search-hit", file_idx * 1000 + m_idx))
                            .cursor_pointer()
                            .w_full()
                            .px(px(8.0))
                            .py(px(3.0))
                            .hover(|s| s.bg(rgb(t.bg_card_hover)))
                            .flex()
                            .items_start()
                            .gap(px(6.0))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.open_file_at_line(&rel_jump, line_no, cx);
                            }))
                            .child(
                                div()
                                    .w(px(34.0))
                                    .flex_none()
                                    .text_size(px(10.0))
                                    .font_family(t.font_mono)
                                    .text_color(rgb(t.text_muted))
                                    .child(SharedString::from(format!("L{line_no}"))),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(11.0))
                                    .font_family(t.font_mono)
                                    .text_color(rgb(t.text_primary))
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .child(snippet_styled),
                            ),
                    );
                }
                group_el = group_el.child(rows);
            }

            results_scroll = results_scroll.child(group_el);
        }
    }

    div()
        .w(px(panel_width))
        .flex_none()
        .h_full()
        .min_h_0()
        .flex()
        .flex_col()
        .bg(rgb(t.bg_panel))
        .border_r_1()
        .border_color(rgb(t.border_subtle))
        .child(header)
        .child(controls)
        .child(summary_bar)
        .child(results_scroll)
        .into_any_element()
}

fn mode_pill(
    id: &'static str,
    label: &'static str,
    active: bool,
    t: crate::ui::theme::ThemePalette,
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
            rgb(t.bg_sidebar)
        })
        .hover(|s| s.bg(rgb(t.bg_card_hover)))
        .text_size(px(metrics::FONT_XS))
        .font_weight(if active {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::NORMAL
        })
        .text_color(if active {
            rgb(t.text_primary)
        } else {
            rgb(t.text_secondary)
        })
        .on_click(on_click)
        .child(label)
        .into_any_element()
}

fn toggle_pill(
    id: &'static str,
    label: &'static str,
    active: bool,
    t: crate::ui::theme::ThemePalette,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .cursor_pointer()
        .px(px(6.0))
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
        .text_size(px(10.0))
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
