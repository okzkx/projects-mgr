//! 文件管理与多格式预览专题主视图：左侧工程文件树 + 右侧多标签代码高亮、Markdown、CSV 与图片/SVG 预览区。

pub mod code_view;
pub mod file_tree;
pub mod quick_open;
pub mod search_panel;
pub mod state;
pub mod tabs;

pub use code_view::render_code_editor_view;
pub use file_tree::{render_file_context_menu, render_file_entry_dialog, render_file_tree_panel};
pub use quick_open::render_quick_open_overlay;
pub use search_panel::render_content_search_panel;
pub use state::{
    ContextMenuState, FileDialogMode, FilesLeftPanelMode, FilesWorkspaceState, FlatTreeRow,
    parent_rel_of,
};
pub use tabs::{
    OpenFileTab, render_binary_fallback, render_plain_text_preview, render_tab_bar,
    render_tab_breadcrumb_bar,
};

use std::path::Path;

use gpui::{AnyElement, Context, SharedString, div, prelude::*, px, rgb};

use crate::files::FilePreviewKind;
use crate::model::ProjectEntry;
use crate::ui::app_view::ProjectsMgrApp;
use crate::ui::preview::{render_csv_preview, render_image_preview, render_markdown_document};
use crate::ui::theme::{ThemePalette, metrics};

pub fn render_files_pane(
    app: &ProjectsMgrApp,
    active_project: &ProjectEntry,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let left_panel = match app.files_state.left_panel_mode {
        FilesLeftPanelMode::Tree => render_file_tree_panel(app, cx),
        FilesLeftPanelMode::Search => render_content_search_panel(app, cx),
    };

    let right_area: AnyElement = if let Some(tab) = app.files_state.active_tab().cloned() {
        let tab_bar = render_tab_bar(app, cx);
        let breadcrumb = render_tab_breadcrumb_bar(&tab, app, cx);
        let body = render_tab_body(&tab, Path::new(&active_project.path), app, cx);

        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(t.bg_canvas))
            .child(tab_bar)
            .child(breadcrumb)
            .child(body)
            .into_any_element()
    } else {
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .p(px(24.0))
            .bg(rgb(t.bg_canvas))
            .child(
                div()
                    .max_w(px(640.0))
                    .p(px(18.0))
                    .rounded(px(metrics::RADIUS_LG))
                    .bg(rgb(t.bg_panel))
                    .border_1()
                    .border_color(rgb(t.border_subtle))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_size(px(metrics::FONT_MD))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rgb(t.text_primary))
                            .child(SharedString::from(format!(
                                "{} · 多格式预览与在线编辑已就绪",
                                active_project.name
                            ))),
                    )
                    .child(
                        div()
                            .text_size(px(metrics::FONT_SM))
                            .text_color(rgb(t.text_secondary))
                            .child("点击左侧工程目录树任意文件即可打开多标签预览：支持 25 种语言代码高亮与编辑、Markdown 排版（含代码块复制/表格/本地图片/大纲）、CSV/TSV 表格以及图片/SVG 缩放预览。"),
                    ),
            )
            .into_any_element()
    };

    div()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .size_full()
        .flex()
        .child(left_panel)
        .child(right_area)
        .into_any_element()
}

/// 5.2.3 轻量主副分屏对照右侧副栏：直接复用多标签与预览/编辑区，不含左侧目录树，提供切全屏与关闭分屏
pub fn render_split_files_preview_pane(
    app: &ProjectsMgrApp,
    active_project: &ProjectEntry,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;

    let split_header = div()
        .w_full()
        .h(px(30.0))
        .flex_none()
        .px(px(10.0))
        .bg(rgb(t.bg_panel))
        .border_b_1()
        .border_color(rgb(t.border_subtle))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(6.0))
        .child(
            div()
                .text_size(px(metrics::FONT_XS))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(rgb(t.text_primary))
                .child("副栏对照 · 文件与编辑"),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(5.0))
                .child(
                    div()
                        .id("split-files-expand-full")
                        .cursor_pointer()
                        .px(px(7.0))
                        .py(px(1.5))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(rgb(t.bg_card))
                        .hover(|s| s.bg(rgb(t.bg_card_hover)))
                        .border_1()
                        .border_color(rgb(t.border_subtle))
                        .text_size(px(10.5))
                        .text_color(rgb(t.accent_primary))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.close_split_files(cx);
                            this.select_topic(crate::model::ActiveTopic::Files, cx);
                        }))
                        .child("切全屏文件"),
                )
                .child(
                    div()
                        .id("split-files-close")
                        .cursor_pointer()
                        .px(px(7.0))
                        .py(px(1.5))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(rgb(t.bg_card))
                        .hover(|s| s.bg(rgb(t.bg_card_hover)))
                        .border_1()
                        .border_color(rgb(t.border_subtle))
                        .text_size(px(10.5))
                        .text_color(rgb(t.text_secondary))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.close_split_files(cx);
                        }))
                        .child("关闭分屏"),
                ),
        );

    let body: AnyElement = if let Some(tab) = app.files_state.active_tab().cloned() {
        let tab_bar = render_tab_bar(app, cx);
        let breadcrumb = render_tab_breadcrumb_bar(&tab, app, cx);
        let content = render_tab_body(&tab, Path::new(&active_project.path), app, cx);
        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .size_full()
            .flex()
            .flex_col()
            .child(tab_bar)
            .child(breadcrumb)
            .child(content)
            .into_any_element()
    } else {
        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .p(px(18.0))
            .bg(rgb(t.bg_canvas))
            .child(
                div()
                    .p(px(14.0))
                    .rounded(px(metrics::RADIUS_MD))
                    .bg(rgb(t.bg_panel))
                    .border_1()
                    .border_color(rgb(t.border_subtle))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_size(px(metrics::FONT_SM))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rgb(t.text_primary))
                            .child("左右分屏对照已开启"),
                    )
                    .child(
                        div()
                            .text_size(px(metrics::FONT_XS))
                            .text_color(rgb(t.text_secondary))
                            .child("在左栏点击待修复源码落点、Git Diff 的「打开原文件」或按 Ctrl+P 选文件，即可直接在这里加载源码并支持 Ctrl+S 实时保存。"),
                    ),
            )
            .into_any_element()
    };

    div()
        .w(px(app.split_right_width))
        .flex_none()
        .h_full()
        .min_h_0()
        .flex()
        .flex_col()
        .bg(rgb(t.bg_canvas))
        .child(split_header)
        .child(body)
        .into_any_element()
}

fn render_tab_body(
    tab: &OpenFileTab,
    project_root: &Path,
    app: &ProjectsMgrApp,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    match tab.kind {
        FilePreviewKind::Binary => render_binary_fallback(tab, app, cx),
        FilePreviewKind::Image => render_image_preview(
            &tab.abs_path,
            tab.ext.as_deref(),
            tab.size_bytes,
            tab.image_zoom,
            t,
            cx,
            |this, next_zoom, cx| this.set_active_image_zoom(next_zoom, cx),
        ),
        FilePreviewKind::Markdown => {
            let mode_bar = render_rich_mode_bar(
                tab.show_source_mode,
                Some(app.files_state.show_md_toc),
                "Markdown 富格式预览",
                t,
                cx,
            );
            let inner = if tab.show_source_mode || tab.edit_mode {
                render_code_editor_view(tab, app, cx)
            } else {
                render_markdown_document(
                    tab.text_content.as_deref().unwrap_or(""),
                    project_root,
                    &tab.rel_path,
                    t,
                    app.files_state.show_md_toc,
                    cx,
                    |this, code, cx| this.copy_code_snippet(code, cx),
                    |this, rel, cx| this.open_file_in_tab(&rel, cx),
                )
            };
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .child(mode_bar)
                .child(inner)
                .into_any_element()
        }
        FilePreviewKind::CsvTable => {
            let mode_bar = render_rich_mode_bar(tab.show_source_mode, None, "CSV/TSV 表格预览", t, cx);
            let inner = if tab.show_source_mode || tab.edit_mode {
                render_code_editor_view(tab, app, cx)
            } else {
                render_csv_preview(tab.text_content.as_deref().unwrap_or(""), tab.ext.as_deref(), t)
            };
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .child(mode_bar)
                .child(inner)
                .into_any_element()
        }
        FilePreviewKind::CodeOrText | FilePreviewKind::TooLargeText => {
            render_code_editor_view(tab, app, cx)
        }
    }
}

fn render_rich_mode_bar(
    show_source: bool,
    show_toc: Option<bool>,
    title: &'static str,
    t: ThemePalette,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    div()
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
        .child(
            div()
                .text_size(px(metrics::FONT_XS))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(rgb(t.text_secondary))
                .child(title),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(5.0))
                .when_some(show_toc, |el, toc_on| {
                    el.child(
                        div()
                            .id("rich-toggle-toc")
                            .cursor_pointer()
                            .px(px(7.0))
                            .py(px(2.0))
                            .rounded(px(metrics::RADIUS_SM))
                            .bg(if toc_on {
                                rgb(t.bg_card_active)
                            } else {
                                rgb(t.bg_card)
                            })
                            .border_1()
                            .border_color(rgb(t.border_subtle))
                            .text_size(px(11.0))
                            .text_color(rgb(t.text_secondary))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.toggle_markdown_toc(cx);
                            }))
                            .child(if toc_on { "隐藏大纲" } else { "显示大纲" }),
                    )
                })
                .child(
                    div()
                        .id("rich-toggle-source")
                        .cursor_pointer()
                        .px(px(8.0))
                        .py(px(2.0))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(if show_source {
                            rgb(t.accent_primary)
                        } else {
                            rgb(t.bg_card)
                        })
                        .border_1()
                        .border_color(if show_source {
                            rgb(t.accent_primary)
                        } else {
                            rgb(t.border_subtle)
                        })
                        .text_size(px(11.0))
                        .text_color(if show_source {
                            rgb(t.text_on_accent)
                        } else {
                            rgb(t.text_primary)
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toggle_active_tab_source_mode(cx);
                        }))
                        .child(if show_source { "切回富格式预览" } else { "源码 / 编辑" }),
                ),
        )
        .into_any_element()
}
