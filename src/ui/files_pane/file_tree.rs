//! Zed 风格工程文件树视图：虚拟滚动、缩进参考线、扩展名图标、Git 角标/目录圆点与右键菜单。

use gpui::{AnyElement, Context, MouseButton, MouseDownEvent, SharedString, div, prelude::*, px, rgb};

use crate::files::{DirEntryNode, GitFileStatus};
use crate::navigation::NavigationTarget;
use crate::ui::app_view::ProjectsMgrApp;
use crate::ui::components::virtual_list;
use crate::ui::files_pane::state::{ContextMenuState, FileDialogMode, parent_rel_of};
use crate::ui::theme::{ThemePalette, color_alpha, color_dot, metrics};

pub fn render_file_tree_panel(
    app: &ProjectsMgrApp,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let fs_state = &app.files_state;
    let row_count = fs_state.flat_rows.len();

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
                .child(
                    div()
                        .px(px(7.0))
                        .py(px(2.0))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(rgb(t.bg_card_active))
                        .text_size(px(metrics::FONT_XS))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(rgb(t.text_primary))
                        .child("工程文件"),
                )
                .child(
                    div()
                        .id("ft-switch-search")
                        .cursor_pointer()
                        .px(px(7.0))
                        .py(px(2.0))
                        .rounded(px(metrics::RADIUS_SM))
                        .hover(|s| s.bg(rgb(t.bg_card_hover)))
                        .text_size(px(metrics::FONT_XS))
                        .text_color(rgb(t.text_secondary))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.open_content_search_panel(window, cx);
                        }))
                        .child("全文搜索"),
                ),
        )
        .child(
            div()
                .id("ft-quick-open")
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

    let toolbar = div()
        .w_full()
        .h(px(28.0))
        .flex_none()
        .px(px(8.0))
        .bg(rgb(t.bg_card))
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
                .child(toolbar_btn(
                    "ft-new-file",
                    "+文件",
                    false,
                    t,
                    cx.listener(|this, _, _, cx| this.open_create_file_dialog(None, cx)),
                ))
                .child(toolbar_btn(
                    "ft-new-dir",
                    "+文件夹",
                    false,
                    t,
                    cx.listener(|this, _, _, cx| this.open_create_folder_dialog(None, cx)),
                )),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(4.0))
                .child(toolbar_btn(
                    "ft-toggle-hidden",
                    if fs_state.show_hidden { "隐✓" } else { "隐" },
                    fs_state.show_hidden,
                    t,
                    cx.listener(|this, _, _, cx| this.files_toggle_hidden(cx)),
                ))
                .child(toolbar_btn(
                    "ft-collapse-all",
                    "折叠",
                    false,
                    t,
                    cx.listener(|this, _, _, cx| this.files_collapse_all(cx)),
                ))
                .child(toolbar_btn(
                    "ft-refresh",
                    "刷新",
                    false,
                    t,
                    cx.listener(|this, _, _, cx| this.refresh_files_workspace(cx)),
                )),
        );

    let list_area: AnyElement = if row_count == 0 {
        div()
            .flex_1()
            .min_h_0()
            .p(px(12.0))
            .text_size(px(metrics::FONT_SM))
            .text_color(rgb(t.text_muted))
            .child("当前目录为空或不可读。")
            .into_any_element()
    } else {
        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .py(px(4.0))
            .child(virtual_list(
                "files-tree-vlist",
                row_count,
                cx,
                move |this, range, _window, cx| {
                    let t = this.theme;
                    let selected = this.files_state.selected_rel_path.clone();
                    let mut rows = Vec::with_capacity(range.len());
                    for idx in range {
                        let Some(row) = this.files_state.flat_rows.get(idx).cloned() else {
                            continue;
                        };
                        let git_status = this
                            .files_state
                            .git_badges
                            .status_for(&row.node.rel_path, row.node.is_dir);
                        let is_selected = selected.as_deref() == Some(row.node.rel_path.as_str());
                        rows.push(render_tree_row(
                            idx,
                            &row.node,
                            row.depth,
                            row.is_expanded,
                            git_status,
                            is_selected,
                            t,
                            cx,
                        ));
                    }
                    rows
                },
            ))
            .into_any_element()
    };

    div()
        .w(px(fs_state.tree_width))
        .flex_none()
        .h_full()
        .min_h_0()
        .flex()
        .flex_col()
        .bg(rgb(t.bg_panel))
        .border_r_1()
        .border_color(rgb(t.border_subtle))
        .child(header)
        .child(toolbar)
        .child(list_area)
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn render_tree_row(
    idx: usize,
    node: &DirEntryNode,
    depth: usize,
    is_expanded: bool,
    git_status: Option<GitFileStatus>,
    is_selected: bool,
    t: ThemePalette,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let rel_click = node.rel_path.clone();
    let rel_rclick = node.rel_path.clone();
    let is_dir = node.is_dir;

    let (icon_text, icon_color) = file_type_tag(node, t);
    let name_color = match git_status {
        Some(GitFileStatus::Conflicted) => t.accent_rose,
        Some(GitFileStatus::Modified | GitFileStatus::Deleted) => t.accent_amber,
        Some(GitFileStatus::Added | GitFileStatus::Untracked | GitFileStatus::Renamed) => {
            t.accent_emerald
        }
        None if node.is_hidden => t.text_muted,
        None => t.text_primary,
    };

    let mut indent = div().flex().items_center().h_full().flex_none();
    for _ in 0..depth {
        indent = indent.child(
            div()
                .w(px(14.0))
                .h_full()
                .flex()
                .justify_center()
                .child(div().w(px(1.0)).h_full().bg(color_alpha(t.border_subtle, 0x90))),
        );
    }

    let chevron = if is_dir {
        if is_expanded { "▾" } else { "▸" }
    } else {
        " "
    };

    let badge_el: Option<AnyElement> = git_status.map(|st| {
        let color = match st {
            GitFileStatus::Conflicted => t.accent_rose,
            GitFileStatus::Modified | GitFileStatus::Deleted => t.accent_amber,
            GitFileStatus::Added | GitFileStatus::Untracked | GitFileStatus::Renamed => {
                t.accent_emerald
            }
        };
        if is_dir {
            color_dot(color, 6.0)
        } else {
            div()
                .flex_none()
                .font_family(t.font_mono)
                .text_size(px(10.0))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(rgb(color))
                .child(st.badge_char())
                .into_any_element()
        }
    });

    div()
        .id(("ft-row", idx))
        .w_full()
        .h(px(26.0))
        .px(px(6.0))
        .cursor_pointer()
        .bg(if is_selected {
            rgb(t.bg_card_active)
        } else {
            rgb(t.bg_panel)
        })
        .hover(|s| {
            if is_selected {
                s
            } else {
                s.bg(rgb(t.bg_card_hover))
            }
        })
        .flex()
        .items_center()
        .justify_between()
        .gap(px(4.0))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.on_file_tree_click(&rel_click, is_dir, cx);
        }))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                let x: f32 = ev.position.x.into();
                let y: f32 = ev.position.y.into();
                this.open_file_context_menu(
                    ContextMenuState {
                        target_rel: rel_rclick.clone(),
                        is_dir,
                        x,
                        y,
                    },
                    cx,
                );
            }),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(4.0))
                .h_full()
                .min_w_0()
                .overflow_hidden()
                .child(indent)
                .child(
                    div()
                        .w(px(12.0))
                        .flex_none()
                        .text_size(px(11.0))
                        .text_color(rgb(t.text_muted))
                        .child(chevron),
                )
                .child(
                    div()
                        .flex_none()
                        .px(px(3.0))
                        .py(px(0.5))
                        .rounded(px(3.0))
                        .bg(color_alpha(icon_color, 0x1A))
                        .font_family(t.font_mono)
                        .text_size(px(9.0))
                        .text_color(rgb(icon_color))
                        .child(icon_text),
                )
                .child(
                    div()
                        .text_size(px(metrics::FONT_SM))
                        .text_color(rgb(name_color))
                        .child(SharedString::from(node.name.clone())),
                ),
        )
        .when_some(badge_el, |el, b| el.child(b))
        .into_any_element()
}

/// 渲染右键菜单浮层
pub fn render_file_context_menu(
    menu: &ContextMenuState,
    is_git_repo: bool,
    project_root: Option<&str>,
    t: ThemePalette,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let parent_for_create = if menu.is_dir {
        menu.target_rel.clone()
    } else {
        parent_rel_of(&menu.target_rel)
    };
    let p_file = parent_for_create.clone();
    let p_dir = parent_for_create;
    let rel_rename = menu.target_rel.clone();
    let rel_copy_rel = menu.target_rel.clone();
    let rel_copy_abs = menu.target_rel.clone();
    let rel_reveal = menu.target_rel.clone();
    let git_ctx = if is_git_repo && !menu.is_dir {
        project_root.map(|r| (r.to_string(), menu.target_rel.clone()))
    } else {
        None
    };

    let left = menu.x.max(8.0);
    let top = menu.y.max(40.0);

    div()
        .id("ft-ctx-backdrop")
        .absolute()
        .inset_0()
        .on_click(cx.listener(|this, _, _, cx| this.close_file_context_menu(cx)))
        .child(
            div()
                .id("ft-ctx-menu")
                .absolute()
                .left(px(left))
                .top(px(top))
                .w(px(188.0))
                .py(px(4.0))
                .rounded(px(metrics::RADIUS_MD))
                .bg(rgb(t.bg_panel))
                .border_1()
                .border_color(rgb(t.border_strong))
                .flex()
                .flex_col()
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(ctx_item("ft-ctx-new-file", "在此处新建文件", t, cx.listener(move |this, _, _, cx| {
                    this.close_file_context_menu(cx);
                    this.open_create_file_dialog(Some(p_file.clone()), cx);
                })))
                .child(ctx_item("ft-ctx-new-dir", "在此处新建文件夹", t, cx.listener(move |this, _, _, cx| {
                    this.close_file_context_menu(cx);
                    this.open_create_folder_dialog(Some(p_dir.clone()), cx);
                })))
                .child(div().my(px(3.0)).h(px(1.0)).w_full().bg(rgb(t.border_subtle)))
                .child(ctx_item("ft-ctx-rename", "重命名", t, cx.listener(move |this, _, _, cx| {
                    this.close_file_context_menu(cx);
                    this.open_rename_dialog(&rel_rename, cx);
                })))
                .child(ctx_item("ft-ctx-copy-rel", "复制相对路径", t, cx.listener(move |this, _, _, cx| {
                    this.close_file_context_menu(cx);
                    this.copy_file_rel_path(&rel_copy_rel, cx);
                })))
                .child(ctx_item("ft-ctx-copy-abs", "复制绝对路径", t, cx.listener(move |this, _, _, cx| {
                    this.close_file_context_menu(cx);
                    this.copy_file_abs_path(&rel_copy_abs, cx);
                })))
                .child(div().my(px(3.0)).h(px(1.0)).w_full().bg(rgb(t.border_subtle)))
                .when_some(git_ctx, |el, (proj_path, rel_path)| {
                    let p_diff = proj_path.clone();
                    let r_diff = rel_path.clone();
                    let p_hist = proj_path;
                    let r_hist = rel_path;
                    el.child(ctx_item("ft-ctx-git-diff", "查看未提交 Diff", t, cx.listener(move |this, _, _, cx| {
                        this.close_file_context_menu(cx);
                        this.navigate_to(
                            NavigationTarget::GitChangeFile {
                                project_path: p_diff.clone(),
                                rel_path: r_diff.clone(),
                            },
                            cx,
                        );
                    })))
                    .child(ctx_item("ft-ctx-git-hist", "查看文件提交历史", t, cx.listener(move |this, _, _, cx| {
                        this.close_file_context_menu(cx);
                        this.navigate_to(
                            NavigationTarget::GitCommit {
                                project_path: p_hist.clone(),
                                oid: None,
                                branch_filter: None,
                                file_filter: Some(r_hist.clone()),
                            },
                            cx,
                        );
                    })))
                    .child(div().my(px(3.0)).h(px(1.0)).w_full().bg(rgb(t.border_subtle)))
                })
                .child(ctx_item("ft-ctx-reveal", "在资源管理器中定位", t, cx.listener(move |this, _, _, cx| {
                    this.close_file_context_menu(cx);
                    this.reveal_file_in_explorer(&rel_reveal, cx);
                }))),
        )
        .into_any_element()
}

/// 渲染新建文件/文件夹或重命名小弹窗
pub fn render_file_entry_dialog(
    app: &ProjectsMgrApp,
    mode: &FileDialogMode,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let subtitle = match mode {
        FileDialogMode::CreateFile { parent_rel } | FileDialogMode::CreateFolder { parent_rel } => {
            if parent_rel.is_empty() {
                "位置：项目根目录".to_string()
            } else {
                format!("位置：{parent_rel}/")
            }
        }
        FileDialogMode::Rename { old_rel, .. } => format!("原路径：{old_rel}"),
    };

    div()
        .id("ft-dialog-backdrop")
        .absolute()
        .inset_0()
        .bg(color_alpha(t.bg_modal_backdrop, 0x55))
        .flex()
        .items_center()
        .justify_center()
        .on_click(cx.listener(|this, _, _, cx| this.close_file_entry_dialog(cx)))
        .child(
            div()
                .id("ft-dialog-card")
                .w(px(420.0))
                .p(px(16.0))
                .rounded(px(metrics::RADIUS_LG))
                .bg(rgb(t.bg_panel))
                .border_1()
                .border_color(rgb(t.border_strong))
                .flex()
                .flex_col()
                .gap(px(10.0))
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .text_size(px(metrics::FONT_MD))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(rgb(t.text_primary))
                        .child(mode.title()),
                )
                .child(
                    div()
                        .font_family(t.font_mono)
                        .text_size(px(metrics::FONT_XS))
                        .text_color(rgb(t.text_muted))
                        .child(SharedString::from(subtitle)),
                )
                .child(app.file_entry_input.clone())
                .when_some(app.files_state.entry_dialog_error.as_ref(), |el, err| {
                    el.child(
                        div()
                            .text_size(px(metrics::FONT_XS))
                            .text_color(rgb(t.accent_rose))
                            .child(SharedString::from(err.clone())),
                    )
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(8.0))
                        .child(
                            div()
                                .id("ft-dialog-cancel")
                                .cursor_pointer()
                                .px(px(10.0))
                                .py(px(4.0))
                                .rounded(px(metrics::RADIUS_SM))
                                .bg(rgb(t.bg_card))
                                .border_1()
                                .border_color(rgb(t.border_subtle))
                                .text_size(px(metrics::FONT_SM))
                                .text_color(rgb(t.text_secondary))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.close_file_entry_dialog(cx);
                                }))
                                .child("取消"),
                        )
                        .child(
                            div()
                                .id("ft-dialog-submit")
                                .cursor_pointer()
                                .px(px(12.0))
                                .py(px(4.0))
                                .rounded(px(metrics::RADIUS_SM))
                                .bg(rgb(t.accent_primary))
                                .text_size(px(metrics::FONT_SM))
                                .text_color(rgb(t.text_on_accent))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.submit_file_entry_dialog(cx);
                                }))
                                .child("确认"),
                        ),
                ),
        )
        .into_any_element()
}

fn toolbar_btn(
    id: &'static str,
    label: &'static str,
    active: bool,
    t: ThemePalette,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .cursor_pointer()
        .px(px(5.0))
        .py(px(2.0))
        .rounded(px(metrics::RADIUS_SM))
        .bg(if active {
            rgb(t.bg_card_active)
        } else {
            rgb(t.bg_card)
        })
        .hover(|s| s.bg(rgb(t.bg_card_hover)))
        .border_1()
        .border_color(rgb(t.border_subtle))
        .text_size(px(10.0))
        .text_color(if active {
            rgb(t.accent_primary)
        } else {
            rgb(t.text_secondary)
        })
        .on_click(on_click)
        .child(label)
        .into_any_element()
}

fn ctx_item(
    id: &'static str,
    label: &'static str,
    t: ThemePalette,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .cursor_pointer()
        .w_full()
        .px(px(10.0))
        .py(px(5.0))
        .hover(|s| s.bg(rgb(t.bg_card_hover)))
        .text_size(px(metrics::FONT_SM))
        .text_color(rgb(t.text_primary))
        .on_click(on_click)
        .child(label)
        .into_any_element()
}

fn file_type_tag(node: &DirEntryNode, t: ThemePalette) -> (&'static str, u32) {
    if node.is_dir {
        return ("DIR", t.accent_amber);
    }
    match node.ext.as_deref() {
        Some("rs") => ("RS", t.accent_amber),
        Some("md" | "mdx") => ("MD", t.accent_violet),
        Some("ts" | "tsx") => ("TS", t.accent_primary),
        Some("js" | "jsx" | "mjs" | "cjs") => ("JS", t.accent_amber),
        Some("json" | "jsonc") => ("JSN", t.accent_emerald),
        Some("toml" | "yaml" | "yml" | "ini") => ("CFG", t.accent_emerald),
        Some("py") => ("PY", t.accent_primary),
        Some("c" | "h" | "cpp" | "hpp" | "cs" | "go" | "java") => ("SRC", t.accent_primary),
        Some("csv" | "tsv") => ("CSV", t.accent_emerald),
        Some("png" | "jpg" | "jpeg" | "webp" | "gif" | "svg" | "ico") => ("IMG", t.accent_rose),
        Some("html" | "css" | "scss" | "xml") => ("WEB", t.accent_violet),
        Some("sh" | "ps1" | "bat" | "cmd") => ("SH", t.accent_emerald),
        _ => ("TXT", t.text_muted),
    }
}
