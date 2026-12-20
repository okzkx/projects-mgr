//! 添加项目三模式模态弹窗：单目录添加、父目录两层批量扫描勾选导入、既有旧插件清单只读导入。

use gpui::{AnyElement, Context, SharedString, div, prelude::*, px, rgb};

use crate::model::path_compare_key;
use crate::ui::app_view::ProjectsMgrApp;
use crate::ui::theme::{badge_pill, color_alpha, metrics};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum AddModalTab {
    #[default]
    SinglePath,
    BatchScan,
    LegacyImport,
}

impl AddModalTab {
    pub const ALL: [(Self, &'static str); 3] = [
        (Self::SinglePath, "添加单个目录"),
        (Self::BatchScan, "父目录两层批量扫描"),
        (Self::LegacyImport, "导入旧插件清单"),
    ];
}

pub fn render_add_project_modal(
    app: &ProjectsMgrApp,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;

    let mut tab_row = div()
        .w_full()
        .flex()
        .items_center()
        .gap(px(6.0))
        .border_b_1()
        .border_color(rgb(t.border_subtle))
        .pb(px(10.0));

    for (idx, (tab, label)) in AddModalTab::ALL.into_iter().enumerate() {
        let active = app.add_modal_tab == tab;
        tab_row = tab_row.child(
            div()
                .id(("add-modal-tab", idx))
                .cursor_pointer()
                .px(px(10.0))
                .py(px(5.0))
                .rounded(px(metrics::RADIUS_SM))
                .bg(if active {
                    rgb(t.accent_primary)
                } else {
                    rgb(t.bg_card)
                })
                .border_1()
                .border_color(if active {
                    rgb(t.accent_primary)
                } else {
                    rgb(t.border_subtle)
                })
                .text_size(px(metrics::FONT_SM))
                .text_color(if active {
                    rgb(t.text_on_accent)
                } else {
                    rgb(t.text_secondary)
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.set_add_modal_tab(tab, cx);
                }))
                .child(label),
        );
    }

    let body = match app.add_modal_tab {
        AddModalTab::SinglePath => render_single_path_tab(app, cx),
        AddModalTab::BatchScan => render_batch_scan_tab(app, cx),
        AddModalTab::LegacyImport => render_legacy_import_tab(app, cx),
    };

    div()
        .id("add-project-modal-backdrop")
        .absolute()
        .inset_0()
        .bg(color_alpha(t.bg_modal_backdrop, 0x66))
        .flex()
        .items_center()
        .justify_center()
        .on_click(cx.listener(|this, _, _, cx| {
            this.close_add_modal(cx);
        }))
        .child(
            div()
                .id("add-project-modal-card")
                .w(px(620.0))
                .max_h(px(560.0))
                .p(px(18.0))
                .rounded(px(metrics::RADIUS_LG))
                .bg(rgb(t.bg_panel))
                .border_1()
                .border_color(rgb(t.border_strong))
                .flex()
                .flex_col()
                .gap(px(12.0))
                .on_click(|_, _, cx| {
                    cx.stop_propagation();
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(metrics::FONT_LG))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(rgb(t.text_primary))
                                .child("添加或批量导入本地监控项目"),
                        )
                        .child(
                            div()
                                .id("add-modal-close")
                                .cursor_pointer()
                                .px(px(8.0))
                                .py(px(3.0))
                                .rounded(px(metrics::RADIUS_SM))
                                .bg(rgb(t.bg_card))
                                .hover(|s| s.bg(rgb(t.bg_card_hover)))
                                .text_size(px(metrics::FONT_SM))
                                .text_color(rgb(t.text_secondary))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.close_add_modal(cx);
                                }))
                                .child("关闭"),
                        ),
                )
                .child(tab_row)
                .child(body)
                .when_some(app.modal_feedback.as_ref(), |el, msg| {
                    el.child(
                        div()
                            .px(px(10.0))
                            .py(px(6.0))
                            .rounded(px(metrics::RADIUS_SM))
                            .bg(rgb(t.bg_card))
                            .border_1()
                            .border_color(rgb(t.border_subtle))
                            .text_size(px(metrics::FONT_SM))
                            .text_color(rgb(t.text_secondary))
                            .child(SharedString::from(msg.clone())),
                    )
                }),
        )
        .into_any_element()
}

fn render_single_path_tab(
    app: &ProjectsMgrApp,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;

    div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .text_size(px(metrics::FONT_SM))
                .text_color(rgb(t.text_secondary))
                .child("输入或从剪贴板粘贴本地工程文件夹的绝对路径（不会向该目录写入任何配置文件）："),
        )
        .child(
            div()
                .w_full()
                .h(px(32.0))
                .px(px(10.0))
                .rounded(px(metrics::RADIUS_SM))
                .bg(rgb(t.bg_input))
                .border_1()
                .border_color(rgb(t.border_strong))
                .flex()
                .items_center()
                .font_family(t.font_mono)
                .text_size(px(metrics::FONT_SM))
                .text_color(if app.single_path_draft.is_empty() {
                    rgb(t.text_muted)
                } else {
                    rgb(t.text_primary)
                })
                .child(SharedString::from(if app.single_path_draft.is_empty() {
                    r"例如：D:\Workspace\GithubSelf\projects-mgr".to_string()
                } else {
                    app.single_path_draft.clone()
                })),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .id("modal-single-paste")
                        .cursor_pointer()
                        .px(px(10.0))
                        .py(px(5.0))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(rgb(t.bg_card))
                        .hover(|s| s.bg(rgb(t.bg_card_hover)))
                        .border_1()
                        .border_color(rgb(t.border_subtle))
                        .text_size(px(metrics::FONT_SM))
                        .text_color(rgb(t.text_primary))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.paste_single_path_from_clipboard(cx);
                        }))
                        .child("从剪贴板粘贴路径"),
                )
                .child(
                    div()
                        .id("modal-single-fill-cwd")
                        .cursor_pointer()
                        .px(px(10.0))
                        .py(px(5.0))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(rgb(t.bg_card))
                        .hover(|s| s.bg(rgb(t.bg_card_hover)))
                        .border_1()
                        .border_color(rgb(t.border_subtle))
                        .text_size(px(metrics::FONT_SM))
                        .text_color(rgb(t.text_secondary))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.fill_single_path_with_cwd(cx);
                        }))
                        .child("填入当前工作目录"),
                )
                .child(
                    div()
                        .id("modal-single-submit")
                        .cursor_pointer()
                        .px(px(14.0))
                        .py(px(5.0))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(rgb(t.accent_primary))
                        .hover(|s| s.bg(color_alpha(t.accent_primary, 0xE0)))
                        .text_size(px(metrics::FONT_SM))
                        .text_color(rgb(t.text_on_accent))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.submit_single_path_add(cx);
                        }))
                        .child("确认添加"),
                ),
        )
        .into_any_element()
}

fn render_batch_scan_tab(
    app: &ProjectsMgrApp,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;

    let mut list = div()
        .id("modal-scan-results-scroll")
        .w_full()
        .h(px(230.0))
        .overflow_y_scroll()
        .p(px(6.0))
        .rounded(px(metrics::RADIUS_MD))
        .bg(rgb(t.bg_canvas))
        .border_1()
        .border_color(rgb(t.border_subtle))
        .flex()
        .flex_col()
        .gap(px(4.0));

    if app.is_scanning_dir {
        list = list.child(
            div()
                .p(px(12.0))
                .text_size(px(metrics::FONT_SM))
                .text_color(rgb(t.text_muted))
                .child("正在后台扫描最多两层子目录..."),
        );
    } else if app.scan_candidates.is_empty() {
        list = list.child(
            div()
                .p(px(12.0))
                .text_size(px(metrics::FONT_SM))
                .text_color(rgb(t.text_muted))
                .child("填入或粘贴工作区父目录后点击「开始两层扫描」，自动识别 Git 仓库与 .agents/steps 工程。"),
        );
    } else {
        for (idx, item) in app.scan_candidates.iter().enumerate() {
            let key = path_compare_key(&item.path);
            let checked = app.scan_selected_keys.contains(&key);
            let toggle_key = key.clone();
            let already = item.already_added;
            list = list.child(
                div()
                    .id(("scan-candidate", idx))
                    .cursor_pointer()
                    .px(px(8.0))
                    .py(px(6.0))
                    .rounded(px(metrics::RADIUS_SM))
                    .bg(if checked {
                        rgb(t.bg_card_active)
                    } else {
                        rgb(t.bg_panel)
                    })
                    .border_1()
                    .border_color(rgb(t.border_subtle))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !already {
                            this.toggle_scan_candidate(&toggle_key, cx);
                        }
                    }))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .min_w_0()
                            .child(
                                div()
                                    .text_size(px(metrics::FONT_SM))
                                    .text_color(if already {
                                        rgb(t.text_muted)
                                    } else {
                                        rgb(t.accent_primary)
                                    })
                                    .child(if already {
                                        "[已监控]"
                                    } else if checked {
                                        "[✓]"
                                    } else {
                                        "[ ]"
                                    }),
                            )
                            .child(
                                div()
                                    .text_size(px(metrics::FONT_SM))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(t.text_primary))
                                    .child(SharedString::from(item.name.clone())),
                            )
                            .when_some(item.parent_hint.as_ref(), |el, hint| {
                                el.child(
                                    div()
                                        .text_size(px(metrics::FONT_XS))
                                        .text_color(rgb(t.text_muted))
                                        .child(SharedString::from(format!("({hint})"))),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .flex_none()
                            .when(item.is_git_repo, |el| el.child(badge_pill("Git", t.accent_emerald)))
                            .when(item.has_steps_dir, |el| {
                                el.child(badge_pill("Steps", t.accent_violet))
                            })
                            .when(!item.is_git_repo && !item.has_steps_dir, |el| {
                                el.child(badge_pill("目录", t.text_muted))
                            }),
                    ),
            );
        }
    }

    let selected_count = app.scan_selected_keys.len();

    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(
                    div()
                        .flex_1()
                        .h(px(30.0))
                        .px(px(8.0))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(rgb(t.bg_input))
                        .border_1()
                        .border_color(rgb(t.border_strong))
                        .flex()
                        .items_center()
                        .font_family(t.font_mono)
                        .text_size(px(metrics::FONT_SM))
                        .text_color(if app.scan_parent_draft.is_empty() {
                            rgb(t.text_muted)
                        } else {
                            rgb(t.text_primary)
                        })
                        .child(SharedString::from(if app.scan_parent_draft.is_empty() {
                            r"例如：D:\Workspace\GithubSelf".to_string()
                        } else {
                            app.scan_parent_draft.clone()
                        })),
                )
                .child(
                    div()
                        .id("modal-scan-paste")
                        .cursor_pointer()
                        .px(px(8.0))
                        .py(px(5.0))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(rgb(t.bg_card))
                        .border_1()
                        .border_color(rgb(t.border_subtle))
                        .text_size(px(metrics::FONT_XS))
                        .text_color(rgb(t.text_secondary))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.paste_scan_parent_from_clipboard(cx);
                        }))
                        .child("粘贴"),
                )
                .child(
                    div()
                        .id("modal-scan-fill-parent")
                        .cursor_pointer()
                        .px(px(8.0))
                        .py(px(5.0))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(rgb(t.bg_card))
                        .border_1()
                        .border_color(rgb(t.border_subtle))
                        .text_size(px(metrics::FONT_XS))
                        .text_color(rgb(t.text_secondary))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.fill_scan_parent_with_cwd_parent(cx);
                        }))
                        .child("当前父目录"),
                )
                .child(
                    div()
                        .id("modal-scan-run")
                        .cursor_pointer()
                        .px(px(10.0))
                        .py(px(5.0))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(rgb(t.accent_primary))
                        .text_size(px(metrics::FONT_XS))
                        .text_color(rgb(t.text_on_accent))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.start_batch_directory_scan(cx);
                        }))
                        .child("开始扫描"),
                ),
        )
        .child(list)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .id("modal-scan-select-all")
                                .cursor_pointer()
                                .px(px(8.0))
                                .py(px(4.0))
                                .rounded(px(metrics::RADIUS_SM))
                                .bg(rgb(t.bg_card))
                                .border_1()
                                .border_color(rgb(t.border_subtle))
                                .text_size(px(metrics::FONT_XS))
                                .text_color(rgb(t.text_secondary))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.select_all_unadded_scan_candidates(cx);
                                }))
                                .child("全选未监控"),
                        )
                        .child(
                            div()
                                .id("modal-scan-clear-all")
                                .cursor_pointer()
                                .px(px(8.0))
                                .py(px(4.0))
                                .rounded(px(metrics::RADIUS_SM))
                                .bg(rgb(t.bg_card))
                                .border_1()
                                .border_color(rgb(t.border_subtle))
                                .text_size(px(metrics::FONT_XS))
                                .text_color(rgb(t.text_secondary))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.clear_scan_selection(cx);
                                }))
                                .child("清空勾选"),
                        ),
                )
                .child(
                    div()
                        .id("modal-scan-import-selected")
                        .cursor_pointer()
                        .px(px(12.0))
                        .py(px(5.0))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(rgb(t.accent_emerald))
                        .text_size(px(metrics::FONT_SM))
                        .text_color(rgb(t.text_on_accent))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.import_selected_scan_candidates(cx);
                        }))
                        .child(SharedString::from(format!(
                            "批量加入已选（{selected_count}）"
                        ))),
                ),
        )
        .into_any_element()
}

fn render_legacy_import_tab(
    app: &ProjectsMgrApp,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let preview = &app.legacy_preview;

    div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .text_size(px(metrics::FONT_SM))
                .text_color(rgb(t.text_secondary))
                .child("严格只读读取本机 ~/.gemini/config/ 下的 agy-projects 与 agy-steps 状态文件，去重合并到当前清册，绝不修改原插件文件。"),
        )
        .child(
            div()
                .p(px(12.0))
                .rounded(px(metrics::RADIUS_MD))
                .bg(rgb(t.bg_card))
                .border_1()
                .border_color(rgb(t.border_subtle))
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .text_size(px(metrics::FONT_SM))
                        .text_color(rgb(t.text_primary))
                        .child(SharedString::from(if preview.sources_found.is_empty() {
                            "未检测到旧插件状态文件".to_string()
                        } else {
                            format!("已发现来源：{}", preview.sources_found.join("、"))
                        })),
                )
                .child(
                    div()
                        .text_size(px(metrics::FONT_XS))
                        .text_color(rgb(t.text_secondary))
                        .child(SharedString::from(format!(
                            "有效存在目录：{} 个 ｜ 已失效跳过：{} 个",
                            preview.candidates.len(),
                            preview.skipped_missing
                        ))),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .id("modal-legacy-refresh")
                        .cursor_pointer()
                        .px(px(10.0))
                        .py(px(5.0))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(rgb(t.bg_card))
                        .border_1()
                        .border_color(rgb(t.border_subtle))
                        .text_size(px(metrics::FONT_SM))
                        .text_color(rgb(t.text_secondary))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.refresh_legacy_preview(cx);
                        }))
                        .child("重新检测"),
                )
                .child(
                    div()
                        .id("modal-legacy-import-now")
                        .cursor_pointer()
                        .px(px(14.0))
                        .py(px(5.0))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(rgb(t.accent_primary))
                        .text_size(px(metrics::FONT_SM))
                        .text_color(rgb(t.text_on_accent))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.import_legacy_projects(cx);
                            this.close_add_modal(cx);
                        }))
                        .child("一键只读导入"),
                ),
        )
        .into_any_element()
}
