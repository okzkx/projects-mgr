//! 虚拟滚动代码高亮、页内查找（Ctrl+F）与带 mtime 冲突防护的在线编辑视图。

use std::ops::Range;

use gpui::{
    AnyElement, Context, SharedString, StyledText, div, prelude::*, px, rgb, uniform_list,
};

use crate::files::{SyntaxLang, build_line_highlights, format_file_size};
use crate::ui::app_view::ProjectsMgrApp;
use crate::ui::files_pane::tabs::OpenFileTab;
use crate::ui::theme::{badge_pill, color_alpha, metrics};

/// 渲染代码/文本标签页主内容（工具条 + 冲突条 + 查找条 + 虚拟滚动语法高亮或行内编辑）
pub fn render_code_editor_view(
    tab: &OpenFileTab,
    app: &ProjectsMgrApp,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let lang = SyntaxLang::detect(&tab.name, tab.ext.as_deref());
    let abs_open = tab.abs_path.clone();

    // 1. 顶部精简工具条（语言、换行、查找、编辑、保存）
    let mut toolbar = div()
        .w_full()
        .h(px(30.0))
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
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(badge_pill(lang.label(), t.accent_violet))
                .when(tab.edit_mode, |el| el.child(badge_pill("编辑中", t.accent_amber)))
                .when(tab.highlight_line.is_some(), |el| {
                    let ln = tab.highlight_line.unwrap_or(1);
                    el.child(badge_pill(format!("定位第 {ln} 行"), t.accent_primary))
                }),
        );

    let mut actions = div().flex().items_center().gap(px(5.0));
    actions = actions
        .child(small_btn(
            "code-toggle-wrap",
            if tab.word_wrap { "换行 ✓" } else { "换行" },
            tab.word_wrap,
            t,
            cx.listener(|this, _, _, cx| this.toggle_active_tab_word_wrap(cx)),
        ))
        .child(small_btn(
            "code-toggle-find",
            "查找 Ctrl+F",
            app.files_state.find_bar_open,
            t,
            cx.listener(|this, _, _, cx| this.toggle_file_find_bar(cx)),
        ));

    if !tab.truncated {
        actions = actions.child(small_btn(
            "code-toggle-edit",
            if tab.edit_mode { "退出编辑" } else { "编辑" },
            tab.edit_mode,
            t,
            cx.listener(|this, _, _, cx| this.toggle_active_tab_edit_mode(cx)),
        ));
        if tab.edit_mode || tab.dirty {
            actions = actions
                .child(small_btn(
                    "code-undo",
                    "撤销",
                    false,
                    t,
                    cx.listener(|this, _, _, cx| this.editor_undo_active_tab(cx)),
                ))
                .child(
                    div()
                        .id("code-save-btn")
                        .cursor_pointer()
                        .px(px(8.0))
                        .py(px(2.0))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(if tab.dirty {
                            rgb(t.accent_emerald)
                        } else {
                            rgb(t.bg_card)
                        })
                        .border_1()
                        .border_color(if tab.dirty {
                            rgb(t.accent_emerald)
                        } else {
                            rgb(t.border_subtle)
                        })
                        .text_size(px(11.0))
                        .text_color(if tab.dirty {
                            rgb(t.text_on_accent)
                        } else {
                            rgb(t.text_secondary)
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.save_active_tab(false, cx);
                        }))
                        .child("保存 Ctrl+S"),
                );
        }
    }
    toolbar = toolbar.child(actions);

    // 2. 外部修改冲突提示条（mtime 冲突保护）
    let conflict_banner = tab.external_conflict_mtime.map(|_| {
        div()
            .w_full()
            .px(px(12.0))
            .py(px(7.0))
            .bg(color_alpha(t.accent_rose, 0x1A))
            .border_b_1()
            .border_color(color_alpha(t.accent_rose, 0x55))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .child(
                div()
                    .text_size(px(metrics::FONT_XS))
                    .text_color(rgb(t.accent_rose))
                    .child("检测到该文件在外部被修改过！已拦截静默覆盖，请选择处理方式："),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(
                        div()
                            .id("code-conflict-reload")
                            .cursor_pointer()
                            .px(px(8.0))
                            .py(px(2.5))
                            .rounded(px(metrics::RADIUS_SM))
                            .bg(rgb(t.bg_panel))
                            .border_1()
                            .border_color(rgb(t.border_strong))
                            .text_size(px(11.0))
                            .text_color(rgb(t.text_primary))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.reload_active_tab_from_disk(cx);
                            }))
                            .child("放弃本地修改并重新加载"),
                    )
                    .child(
                        div()
                            .id("code-conflict-overwrite")
                            .cursor_pointer()
                            .px(px(8.0))
                            .py(px(2.5))
                            .rounded(px(metrics::RADIUS_SM))
                            .bg(rgb(t.accent_rose))
                            .text_size(px(11.0))
                            .text_color(rgb(t.text_on_accent))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.save_active_tab(true, cx);
                            }))
                            .child("强制覆盖保存"),
                    ),
            )
    });

    // 3. 页内查找条（Ctrl+F）
    let find_bar = if app.files_state.find_bar_open {
        let total = app.files_state.find_matches.len();
        let current = if total == 0 {
            0
        } else {
            app.files_state.find_current_idx + 1
        };
        Some(
            div()
                .w_full()
                .px(px(12.0))
                .py(px(5.0))
                .bg(rgb(t.bg_panel))
                .border_b_1()
                .border_color(rgb(t.border_subtle))
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(div().w(px(260.0)).child(app.file_find_input.clone()))
                .child(
                    div()
                        .font_family(t.font_mono)
                        .text_size(px(metrics::FONT_XS))
                        .text_color(rgb(t.text_muted))
                        .child(SharedString::from(format!("{current}/{total}"))),
                )
                .child(small_btn(
                    "find-prev-btn",
                    "上一个",
                    false,
                    t,
                    cx.listener(|this, _, _, cx| this.step_file_find_match(false, cx)),
                ))
                .child(small_btn(
                    "find-next-btn",
                    "下一个",
                    false,
                    t,
                    cx.listener(|this, _, _, cx| this.step_file_find_match(true, cx)),
                ))
                .child(small_btn(
                    "find-close-btn",
                    "关闭",
                    false,
                    t,
                    cx.listener(|this, _, _, cx| this.close_file_find_bar(cx)),
                )),
        )
    } else {
        None
    };

    // 4. 在线编辑当前行工具条（编辑模式下点击任意行即可带中文 IME 编辑、Tab 缩进、插行与删行）
    let edit_line_bar = if tab.edit_mode {
        let line_no = app.files_state.editing_line_idx + 1;
        Some(
            div()
                .w_full()
                .px(px(12.0))
                .py(px(6.0))
                .bg(rgb(t.bg_card))
                .border_b_1()
                .border_color(rgb(t.border_strong))
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(
                    div()
                        .flex_none()
                        .font_family(t.font_mono)
                        .text_size(px(metrics::FONT_XS))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(rgb(t.accent_amber))
                        .child(SharedString::from(format!("编辑第 {line_no} 行："))),
                )
                .child(div().flex_1().min_w_0().child(app.code_line_input.clone()))
                .child(small_btn(
                    "edit-tab-indent",
                    "Tab缩进",
                    false,
                    t,
                    cx.listener(|this, _, _, cx| this.editor_indent_current_line(cx)),
                ))
                .child(small_btn(
                    "edit-insert-below",
                    "+下方插行",
                    false,
                    t,
                    cx.listener(|this, _, _, cx| this.editor_insert_line_below(cx)),
                ))
                .child(small_btn(
                    "edit-delete-line",
                    "删本行",
                    false,
                    t,
                    cx.listener(|this, _, _, cx| this.editor_delete_current_line(cx)),
                )),
        )
    } else {
        None
    };

    // 5. 虚拟滚动语法高亮代码主体（固定 21px 行高，支持万行大文件零卡顿与精准滚行高亮）
    let line_count = tab.lines_for_display().len();
    let scroll_handle = app.files_state.code_scroll_handle.clone();
    let code_body = div()
        .flex_1()
        .min_h_0()
        .w_full()
        .bg(rgb(t.bg_canvas))
        .py(px(6.0))
        .child(
            uniform_list(
                "code-viewer-vlist",
                line_count,
                cx.processor(move |this, range: Range<usize>, _window, cx| {
                    let t = this.theme;
                    let Some(active) = this.files_state.active_tab() else {
                        return Vec::new();
                    };
                    let lang = SyntaxLang::detect(&active.name, active.ext.as_deref());
                    let edit_mode = active.edit_mode;
                    let editing_idx = this.files_state.editing_line_idx;
                    let highlight_line = active.highlight_line;
                    let find_matches = &this.files_state.find_matches;
                    let lines = active.lines_for_display();

                    let mut rows = Vec::with_capacity(range.len());
                    for line_idx in range {
                        let raw_line = lines.get(line_idx).map(String::as_str).unwrap_or("");
                        let display_text = if raw_line.is_empty() { " " } else { raw_line };
                        let line_hits: Vec<Range<usize>> = find_matches
                            .iter()
                            .filter(|m| m.line_idx == line_idx)
                            .map(|m| m.byte_range.clone())
                            .collect();
                        let highlights =
                            build_line_highlights(display_text, lang, t, &line_hits);
                        let is_target = highlight_line == Some(line_idx + 1);
                        let is_editing_row = edit_mode && editing_idx == line_idx;

                        let row_bg = if is_editing_row {
                            color_alpha(t.accent_primary, 0x16)
                        } else if is_target {
                            color_alpha(t.accent_amber, 0x28)
                        } else {
                            rgb(t.bg_canvas).into()
                        };

                        let styled = if highlights.is_empty() {
                            StyledText::new(SharedString::from(display_text.to_string()))
                        } else {
                            StyledText::new(SharedString::from(display_text.to_string()))
                                .with_highlights(highlights)
                        };

                        rows.push(
                            div()
                                .id(("code-line", line_idx))
                                .w_full()
                                .h(px(21.0))
                                .px(px(10.0))
                                .bg(row_bg)
                                .when(edit_mode, |el| el.cursor_pointer())
                                .flex()
                                .items_center()
                                .gap(px(12.0))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if this.files_state.active_tab().is_some_and(|tb| tb.edit_mode) {
                                        this.editor_select_line(line_idx, cx);
                                    }
                                }))
                                .child(
                                    div()
                                        .w(px(44.0))
                                        .flex_none()
                                        .font_family(t.font_mono)
                                        .text_size(px(11.0))
                                        .text_color(if is_editing_row || is_target {
                                            rgb(t.accent_primary)
                                        } else {
                                            rgb(t.text_muted)
                                        })
                                        .child(SharedString::from(format!("{:>4}", line_idx + 1))),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .font_family(t.font_mono)
                                        .text_size(px(metrics::FONT_SM))
                                        .text_color(rgb(t.text_primary))
                                        .child(styled),
                                ),
                        );
                    }
                    rows
                }),
            )
            .track_scroll(&scroll_handle)
            .size_full(),
        );

    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .child(toolbar)
        .when(tab.truncated, |el| {
            el.child(
                div()
                    .w_full()
                    .px(px(12.0))
                    .py(px(6.0))
                    .bg(color_alpha(t.accent_amber, 0x1E))
                    .border_b_1()
                    .border_color(color_alpha(t.accent_amber, 0x55))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(metrics::FONT_XS))
                            .text_color(rgb(t.accent_amber))
                            .child(SharedString::from(format!(
                                "文件体积过大（{}），为防卡顿仅只读截断展示前 512 KB 内容。",
                                format_file_size(tab.size_bytes)
                            ))),
                    )
                    .child(
                        div()
                            .id("large-text-open-external")
                            .cursor_pointer()
                            .px(px(8.0))
                            .py(px(2.0))
                            .rounded(px(metrics::RADIUS_SM))
                            .bg(rgb(t.bg_panel))
                            .border_1()
                            .border_color(rgb(t.border_subtle))
                            .text_size(px(10.0))
                            .text_color(rgb(t.text_primary))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.open_path_in_system_default(&abs_open, cx);
                            }))
                            .child("外部程序打开"),
                    ),
            )
        })
        .when_some(conflict_banner, |el, b| el.child(b))
        .when_some(find_bar, |el, f| el.child(f))
        .when_some(edit_line_bar, |el, e| el.child(e))
        .child(code_body)
        .into_any_element()
}

fn small_btn(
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
            rgb(t.bg_card)
        })
        .hover(|s| s.bg(rgb(t.bg_card_hover)))
        .border_1()
        .border_color(if active {
            rgb(t.accent_primary)
        } else {
            rgb(t.border_subtle)
        })
        .text_size(px(11.0))
        .text_color(if active {
            rgb(t.accent_primary)
        } else {
            rgb(t.text_secondary)
        })
        .on_click(on_click)
        .child(label)
        .into_any_element()
}
