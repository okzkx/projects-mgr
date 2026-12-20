//! 文件管理与多格式预览专题主视图：左侧工程文件树 + 右侧多标签高亮预览与在线编辑区。

pub mod code_view;
pub mod file_tree;
pub mod state;
pub mod tabs;

pub use code_view::render_code_editor_view;
pub use file_tree::{render_file_context_menu, render_file_entry_dialog, render_file_tree_panel};
pub use state::{ContextMenuState, FileDialogMode, FilesWorkspaceState, FlatTreeRow, parent_rel_of};
pub use tabs::{
    OpenFileTab, render_binary_fallback, render_plain_text_preview, render_tab_bar,
    render_tab_breadcrumb_bar,
};

use gpui::{AnyElement, Context, SharedString, div, prelude::*, px, rgb};

use crate::files::FilePreviewKind;
use crate::model::ProjectEntry;
use crate::ui::app_view::ProjectsMgrApp;
use crate::ui::theme::metrics;

pub fn render_files_pane(
    app: &ProjectsMgrApp,
    active_project: &ProjectEntry,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let tree = render_file_tree_panel(app, cx);

    let right_area: AnyElement = if let Some(tab) = app.files_state.active_tab().cloned() {
        let tab_bar = render_tab_bar(app, cx);
        let breadcrumb = render_tab_breadcrumb_bar(&tab, app, cx);
        let body = match tab.kind {
            FilePreviewKind::Binary => render_binary_fallback(&tab, app, cx),
            _ => render_code_editor_view(&tab, app, cx),
        };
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
                    .max_w(px(620.0))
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
                                "{} · 多标签代码预览与编辑已就绪",
                                active_project.name
                            ))),
                    )
                    .child(
                        div()
                            .text_size(px(metrics::FONT_SM))
                            .text_color(rgb(t.text_secondary))
                            .child("点击左侧工程目录树任意文件即可打开多标签预览；支持 24+ 语言米黄暖调语法高亮、Ctrl+F 页内查找与带 mtime 冲突保护的 Ctrl+S 在线编辑保存。"),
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
        .child(tree)
        .child(right_area)
        .into_any_element()
}
