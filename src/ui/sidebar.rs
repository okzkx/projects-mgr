//! 左侧多项目全局监控侧栏：IME 搜索框、状态筛选胶囊、多维排序、虚拟滚动高密度卡片。

use gpui::{AnyElement, Context, SharedString, div, prelude::*, px, rgb};

use crate::model::{
    ProjectEntry, ProjectSummary, SidebarFilter, SidebarSort, count_by_filter,
    filter_and_sort_projects, path_compare_key,
};
use crate::navigation::NavigationTarget;
use crate::ui::app_view::ProjectsMgrApp;
use crate::ui::components::virtual_list;
use crate::ui::theme::{badge_pill, color_alpha, metrics, micro_bar};

pub fn render_sidebar(app: &ProjectsMgrApp, cx: &mut Context<ProjectsMgrApp>) -> AnyElement {
    let t = app.theme;
    let projects = app.store.projects();
    let filter_counts = count_by_filter(projects, &app.summaries);
    let visible_indices = filter_and_sort_projects(
        projects,
        &app.summaries,
        &app.sidebar_query,
        app.sidebar_filter,
        app.sidebar_sort,
    );
    let selected_key = app.selected_project.as_deref().map(path_compare_key);

    // 排序切换
    let mut sort_bar = div().flex().items_center().gap(px(4.0)).flex_wrap();
    for (idx, sort_mode) in SidebarSort::ALL.into_iter().enumerate() {
        let active = app.sidebar_sort == sort_mode;
        sort_bar = sort_bar.child(
            div()
                .id(("sidebar-sort", idx))
                .cursor_pointer()
                .px(px(6.0))
                .py(px(2.0))
                .rounded(px(metrics::RADIUS_SM))
                .bg(if active {
                    rgb(t.bg_card_active)
                } else {
                    rgb(t.bg_sidebar)
                })
                .hover(|s| s.bg(rgb(t.bg_card_hover)))
                .text_size(px(metrics::FONT_XS))
                .text_color(if active {
                    rgb(t.text_primary)
                } else {
                    rgb(t.text_muted)
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.set_sidebar_sort(sort_mode, cx);
                }))
                .child(sort_mode.label()),
        );
    }

    // 6 个状态筛选胶囊
    let mut filter_row = div().flex().items_center().flex_wrap().gap(px(4.0));
    for (idx, filter) in SidebarFilter::ALL.into_iter().enumerate() {
        let active = app.sidebar_filter == filter;
        let count = filter_counts.get(&filter).copied().unwrap_or(0);
        filter_row = filter_row.child(
            div()
                .id(("sidebar-filter", idx))
                .cursor_pointer()
                .px(px(6.0))
                .py(px(2.0))
                .rounded(px(metrics::RADIUS_SM))
                .bg(if active {
                    rgb(t.accent_primary)
                } else {
                    rgb(t.bg_card)
                })
                .hover(|s| {
                    if active {
                        s
                    } else {
                        s.bg(rgb(t.bg_card_hover))
                    }
                })
                .border_1()
                .border_color(if active {
                    rgb(t.accent_primary)
                } else {
                    rgb(t.border_subtle)
                })
                .text_size(px(metrics::FONT_XS))
                .text_color(if active {
                    rgb(t.text_on_accent)
                } else {
                    rgb(t.text_secondary)
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.set_sidebar_filter(filter, cx);
                }))
                .child(SharedString::from(format!("{} {count}", filter.label()))),
        );
    }

    // 支持中文输入法与剪贴板的通用单行搜索框
    let search_bar = div()
        .w_full()
        .flex()
        .items_center()
        .gap(px(4.0))
        .child(div().flex_1().min_w_0().child(app.search_input.clone()))
        .when(!app.sidebar_query.is_empty(), |el| {
            el.child(
                div()
                    .id("sidebar-search-clear")
                    .cursor_pointer()
                    .px(px(6.0))
                    .h(px(28.0))
                    .rounded(px(metrics::RADIUS_SM))
                    .bg(rgb(t.bg_card))
                    .hover(|s| s.bg(rgb(t.bg_card_hover)))
                    .border_1()
                    .border_color(rgb(t.border_subtle))
                    .flex()
                    .items_center()
                    .text_size(px(metrics::FONT_XS))
                    .text_color(rgb(t.accent_rose))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.clear_sidebar_query(cx);
                    }))
                    .child("清空"),
            )
        });

    // 项目卡片虚拟滚动列表（固定 84px 行高，支撑 20+ 乃至百级项目流畅滚动）
    let list_body: AnyElement = if visible_indices.is_empty() {
        let empty_msg = if projects.is_empty() {
            "暂无监控项目，点击顶栏「+ 添加项目」或「导入旧插件」开始管理。"
        } else {
            "当前筛选条件下暂无匹配项目，可切换筛选胶囊或清空关键词。"
        };
        div()
            .flex_1()
            .min_h_0()
            .p(px(8.0))
            .child(
                div()
                    .p(px(12.0))
                    .rounded(px(metrics::RADIUS_MD))
                    .bg(rgb(t.bg_card))
                    .border_1()
                    .border_color(rgb(t.border_subtle))
                    .text_size(px(metrics::FONT_SM))
                    .text_color(rgb(t.text_muted))
                    .child(empty_msg),
            )
            .into_any_element()
    } else {
        let indices_for_list = visible_indices.clone();
        let selected_for_list = selected_key.clone();
        let count = indices_for_list.len();
        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .py(px(4.0))
            .child(virtual_list(
                "sidebar-projects-vlist",
                count,
                cx,
                move |this, range, _window, cx| {
                    let mut rows = Vec::with_capacity(range.len());
                    for row_idx in range {
                        let proj_idx = indices_for_list[row_idx];
                        let Some(proj) = this.store.projects().get(proj_idx).cloned() else {
                            continue;
                        };
                        let pkey = path_compare_key(&proj.path);
                        let summary = this.summaries.get(&pkey).cloned();
                        let parent_hint = this.parent_hints.get(&pkey).cloned();
                        let is_selected = selected_for_list.as_deref() == Some(pkey.as_str());
                        rows.push(
                            div()
                                .id(("sidebar-vrow", row_idx))
                                .w_full()
                                .h(px(84.0))
                                .px(px(8.0))
                                .py(px(3.0))
                                .child(render_project_card(
                                    this,
                                    row_idx,
                                    &proj,
                                    summary.as_ref(),
                                    parent_hint.as_deref(),
                                    is_selected,
                                    cx,
                                )),
                        );
                    }
                    rows
                },
            ))
            .into_any_element()
    };

    div()
        .w(px(app.sidebar_width))
        .flex_none()
        .h_full()
        .min_h_0()
        .flex()
        .flex_col()
        .bg(rgb(t.bg_sidebar))
        .child(
            div()
                .p(px(8.0))
                .border_b_1()
                .border_color(rgb(t.border_subtle))
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .id("sidebar-open-overview")
                        .cursor_pointer()
                        .w_full()
                        .px(px(9.0))
                        .py(px(6.0))
                        .rounded(px(metrics::RADIUS_MD))
                        .bg(if app.overview_mode {
                            rgb(t.bg_card_active)
                        } else {
                            rgb(t.bg_panel)
                        })
                        .hover(|s| s.bg(rgb(t.bg_card_hover)))
                        .border_1()
                        .border_color(if app.overview_mode {
                            rgb(t.accent_primary)
                        } else {
                            rgb(t.border_subtle)
                        })
                        .flex()
                        .items_center()
                        .justify_between()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.navigate_to(NavigationTarget::Overview, cx);
                        }))
                        .child(
                            div()
                                .text_size(px(metrics::FONT_SM))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(if app.overview_mode {
                                    rgb(t.accent_primary)
                                } else {
                                    rgb(t.text_primary)
                                })
                                .child("全部项目总览"),
                        )
                        .child(badge_pill(format!("{} 项", projects.len()), t.accent_primary)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(metrics::FONT_SM))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(rgb(t.text_secondary))
                                .child(SharedString::from(format!(
                                    "监控项目（{}）",
                                    projects.len()
                                ))),
                        )
                        .child(
                            div()
                                .id("sidebar-open-add-modal")
                                .cursor_pointer()
                                .px(px(6.0))
                                .py(px(2.0))
                                .rounded(px(metrics::RADIUS_SM))
                                .bg(rgb(t.bg_card))
                                .hover(|s| s.bg(rgb(t.bg_card_hover)))
                                .border_1()
                                .border_color(rgb(t.border_subtle))
                                .text_size(px(metrics::FONT_XS))
                                .text_color(rgb(t.accent_primary))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.open_add_project_action(cx);
                                }))
                                .child("+ 添加/扫描"),
                        ),
                )
                .child(search_bar)
                .child(filter_row)
                .child(sort_bar),
        )
        .child(list_body)
        .into_any_element()
}

pub fn render_project_card(
    app: &ProjectsMgrApp,
    row_idx: usize,
    proj: &ProjectEntry,
    summary: Option<&ProjectSummary>,
    parent_hint: Option<&str>,
    is_selected: bool,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let select_path = proj.path.clone();
    let pin_path = proj.path.clone();
    let refresh_path = proj.path.clone();
    let remove_path = proj.path.clone();

    let header = div()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(4.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(5.0))
                .min_w_0()
                .overflow_hidden()
                .child(
                    div()
                        .id(("proj-pin", row_idx))
                        .cursor_pointer()
                        .flex_none()
                        .text_size(px(metrics::FONT_SM))
                        .text_color(if proj.pinned {
                            rgb(t.accent_amber)
                        } else {
                            rgb(t.text_muted)
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.toggle_pin_project(&pin_path, cx);
                        }))
                        .child(if proj.pinned { "★" } else { "☆" }),
                )
                .child(
                    div()
                        .text_size(px(metrics::FONT_BASE))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(rgb(t.text_primary))
                        .child(SharedString::from(proj.name.clone())),
                )
                .when_some(app.running_task_for_project(&proj.path), |el, task| {
                    el.child(badge_pill(task.label.clone(), t.accent_amber))
                })
                .when_some(parent_hint, |el, hint| {
                    el.child(
                        div()
                            .flex_none()
                            .px(px(4.0))
                            .py(px(1.0))
                            .rounded(px(3.0))
                            .bg(rgb(t.bg_track))
                            .text_size(px(10.0))
                            .text_color(rgb(t.text_secondary))
                            .child(SharedString::from(hint.to_string())),
                    )
                }),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(3.0))
                .flex_none()
                .child(
                    div()
                        .id(("proj-refresh", row_idx))
                        .cursor_pointer()
                        .px(px(4.0))
                        .py(px(1.0))
                        .rounded(px(3.0))
                        .hover(|s| s.bg(color_alpha(t.accent_primary, 0x20)))
                        .text_size(px(10.0))
                        .text_color(rgb(t.text_muted))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.refresh_single_project(&refresh_path, cx);
                        }))
                        .child("刷"),
                )
                .child(
                    div()
                        .id(("proj-remove", row_idx))
                        .cursor_pointer()
                        .px(px(4.0))
                        .py(px(1.0))
                        .rounded(px(3.0))
                        .hover(|s| s.bg(color_alpha(t.accent_rose, 0x22)))
                        .text_size(px(10.0))
                        .text_color(rgb(t.text_muted))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.request_remove_project(&remove_path, cx);
                        }))
                        .child("×"),
                ),
        );

    let mut git_row = div()
        .w_full()
        .flex()
        .items_center()
        .gap(px(4.0))
        .overflow_hidden();

    match summary {
        None => {
            git_row = git_row.child(
                div()
                    .text_size(px(metrics::FONT_XS))
                    .text_color(rgb(t.text_muted))
                    .child("正在探测..."),
            );
        }
        Some(s) if !s.exists => {
            git_row = git_row.child(badge_pill("路径失效", t.accent_rose));
        }
        Some(s) if !s.git.is_repo => {
            git_row = git_row.child(badge_pill("目录", t.text_muted));
        }
        Some(s) => {
            let branch_color = if s.git.conflicts > 0 {
                t.accent_rose
            } else if s.git.is_dirty() {
                t.accent_amber
            } else {
                t.accent_emerald
            };
            git_row = git_row.child(badge_pill(s.git.display_branch(), branch_color));

            if s.git.conflicts > 0 {
                git_row = git_row.child(badge_pill(format!("冲{}", s.git.conflicts), t.accent_rose));
            }
            if s.git.staged > 0 {
                git_row = git_row.child(badge_pill(format!("暂{}", s.git.staged), t.accent_emerald));
            }
            if s.git.unstaged > 0 {
                git_row = git_row.child(badge_pill(format!("改{}", s.git.unstaged), t.accent_amber));
            }
            if s.git.untracked > 0 {
                git_row = git_row.child(badge_pill(format!("新{}", s.git.untracked), t.accent_primary));
            }
            if s.git.ahead > 0 || s.git.behind > 0 {
                git_row = git_row.child(badge_pill(
                    format!("↑{} ↓{}", s.git.ahead, s.git.behind),
                    t.accent_primary,
                ));
            }
        }
    }

    let steps_row = match summary {
        Some(s) if s.exists && s.steps.has_steps_dir => {
            let ratio = s.steps.progress_ratio();
            let label = match (s.steps.current_step, s.steps.next_segment.as_deref()) {
                (Some(step), Some(next)) => format!("步{step} · 下{next}"),
                (Some(step), None) => format!("步{step} 全段齐"),
                _ => format!("{}/{}段", s.steps.completed_segments, s.steps.total_segments),
            };
            div()
                .w_full()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(6.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .min_w_0()
                        .child(
                            div()
                                .text_size(px(metrics::FONT_XS))
                                .text_color(rgb(t.accent_violet))
                                .child(SharedString::from(label)),
                        )
                        .child(micro_bar(
                            ratio,
                            t.accent_emerald,
                            if is_selected { t.border_subtle } else { t.bg_track },
                            52.0,
                        ))
                        .child(
                            div()
                                .text_size(px(10.0))
                                .text_color(rgb(t.text_muted))
                                .child(SharedString::from(format!(
                                    "{}/{}",
                                    s.steps.completed_segments, s.steps.total_segments
                                ))),
                        ),
                )
                .when(s.steps.open_fixes > 0, |el| {
                    el.child(badge_pill(
                        format!("修{}", s.steps.open_fixes),
                        t.accent_rose,
                    ))
                })
        }
        _ => div()
            .w_full()
            .text_size(px(10.0))
            .text_color(rgb(t.text_muted))
            .child("无 .agents/steps"),
    };

    div()
        .id(("sidebar-project-card", row_idx))
        .cursor_pointer()
        .size_full()
        .px(px(9.0))
        .py(px(6.0))
        .rounded(px(metrics::RADIUS_MD))
        .bg(if is_selected {
            rgb(t.bg_card_active)
        } else {
            rgb(t.bg_card)
        })
        .hover(|s| {
            if is_selected {
                s
            } else {
                s.bg(rgb(t.bg_card_hover))
            }
        })
        .border_1()
        .border_color(if is_selected {
            rgb(t.border_strong)
        } else {
            rgb(t.border_subtle)
        })
        .flex()
        .flex_col()
        .justify_between()
        .on_click(cx.listener(move |this, _, _, cx| {
            this.select_project(&select_path, cx);
        }))
        .child(header)
        .child(git_row)
        .child(steps_row)
        .into_any_element()
}
