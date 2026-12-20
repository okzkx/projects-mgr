//! 文件管理与多格式预览专题主视图：左侧工程文件树 + 右侧文件预览区（2.2 接入多标签预览器）。

pub mod file_tree;
pub mod state;

pub use file_tree::{render_file_context_menu, render_file_entry_dialog, render_file_tree_panel};
pub use state::{ContextMenuState, FileDialogMode, FilesWorkspaceState, FlatTreeRow, parent_rel_of};

use gpui::{AnyElement, Context, SharedString, div, prelude::*, px, rgb};

use crate::model::ProjectEntry;
use crate::ui::app_view::ProjectsMgrApp;
use crate::ui::theme::{badge_pill, metrics};

pub fn render_files_pane(
    app: &ProjectsMgrApp,
    active_project: &ProjectEntry,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let tree = render_file_tree_panel(app, cx);

    let right_placeholder = {
        let selected_rel = app.files_state.selected_rel_path.clone();
        let mut box_el = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .p(px(20.0))
            .bg(rgb(t.bg_canvas))
            .flex()
            .flex_col()
            .gap(px(12.0));

        if let Some(rel) = selected_rel {
            let status = app.files_state.git_badges.file_statuses.get(&rel).copied();
            let rel_reveal = rel.clone();
            let rel_copy = rel.clone();
            box_el = box_el.child(
                div()
                    .max_w(px(680.0))
                    .p(px(16.0))
                    .rounded(px(metrics::RADIUS_LG))
                    .bg(rgb(t.bg_panel))
                    .border_1()
                    .border_color(rgb(t.border_subtle))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .font_family(t.font_mono)
                                    .text_size(px(metrics::FONT_MD))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(t.text_primary))
                                    .child(SharedString::from(rel)),
                            )
                            .when_some(status, |el, st| {
                                el.child(badge_pill(
                                    format!("Git: {}", st.label()),
                                    t.accent_amber,
                                ))
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(metrics::FONT_SM))
                            .text_color(rgb(t.text_secondary))
                            .child("已在左侧目录树选中该节点；多标签代码高亮、Markdown、CSV 表格与图片/SVG 预览将在下一段 2.2 接入此区域。"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .id("files-placeholder-copy-rel")
                                    .cursor_pointer()
                                    .px(px(10.0))
                                    .py(px(4.0))
                                    .rounded(px(metrics::RADIUS_SM))
                                    .bg(rgb(t.bg_card))
                                    .hover(|s| s.bg(rgb(t.bg_card_hover)))
                                    .border_1()
                                    .border_color(rgb(t.border_subtle))
                                    .text_size(px(metrics::FONT_XS))
                                    .text_color(rgb(t.text_primary))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.copy_file_rel_path(&rel_copy, cx);
                                    }))
                                    .child("复制相对路径"),
                            )
                            .child(
                                div()
                                    .id("files-placeholder-reveal")
                                    .cursor_pointer()
                                    .px(px(10.0))
                                    .py(px(4.0))
                                    .rounded(px(metrics::RADIUS_SM))
                                    .bg(rgb(t.bg_card))
                                    .hover(|s| s.bg(rgb(t.bg_card_hover)))
                                    .border_1()
                                    .border_color(rgb(t.border_subtle))
                                    .text_size(px(metrics::FONT_XS))
                                    .text_color(rgb(t.text_primary))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.reveal_file_in_explorer(&rel_reveal, cx);
                                    }))
                                    .child("在资源管理器中定位"),
                            ),
                    ),
            );
        } else {
            box_el = box_el.child(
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
                                "{} · 工程目录树已就绪",
                                active_project.name
                            ))),
                    )
                    .child(
                        div()
                            .text_size(px(metrics::FONT_SM))
                            .text_color(rgb(t.text_secondary))
                            .child("在左侧点击文件夹可按需展开，右键任意节点可新建文件/文件夹、重命名、复制路径或在资源管理器定位。"),
                    ),
            );
        }
        box_el
    };

    div()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .size_full()
        .flex()
        .child(tree)
        .child(right_placeholder)
        .into_any_element()
}
