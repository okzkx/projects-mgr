//! 「全部项目总览」多项目全局指挥台：一屏俯瞰全部监控项目的 Git 脏改动、同步状态、.agents/steps 进度与开放待修复并一步直达。

use gpui::{AnyElement, Context, FontWeight, SharedString, div, prelude::*, px, rgb};

use crate::model::{ActiveTopic, ProjectEntry, ProjectSummary, path_compare_key};
use crate::navigation::NavigationTarget;
use crate::ui::app_view::ProjectsMgrApp;
use crate::ui::theme::{ThemePalette, badge_pill, color_alpha, metrics, micro_bar};

pub fn render_overview_pane(
    app: &ProjectsMgrApp,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let projects = app.store.projects();

    let mut total_with_steps = 0usize;
    let mut total_dirty = 0usize;
    let mut total_sync = 0usize;
    let mut total_open_fixes = 0usize;

    for proj in projects {
        let key = path_compare_key(&proj.path);
        if let Some(s) = app.summaries.get(&key) {
            if s.steps.has_steps_dir {
                total_with_steps += 1;
                total_open_fixes += s.steps.open_fixes;
            }
            if s.git.is_repo && s.git.is_dirty() {
                total_dirty += 1;
            }
            if s.git.is_repo && (s.git.ahead > 0 || s.git.behind > 0) {
                total_sync += 1;
            }
        }
    }

    let kpi_bar = div()
        .w_full()
        .flex_none()
        .p(px(14.0))
        .bg(rgb(t.bg_panel))
        .border_b_1()
        .border_color(rgb(t.border_subtle))
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .child(
                            div()
                                .text_size(px(metrics::FONT_LG))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(t.text_primary))
                                .child("全部项目总览"),
                        )
                        .child(
                            div()
                                .text_size(px(metrics::FONT_XS))
                                .text_color(rgb(t.text_muted))
                                .child("一屏掌握全部监控项目的 Git 分支变更与 .agents/steps 进度，点击任意入口一步直达对应专题"),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(action_btn(
                            "overview-refresh-all",
                            if app.is_refreshing { "刷新中..." } else { "全部刷新" },
                            false,
                            t,
                            cx.listener(|this, _, _, cx| {
                                this.refresh_all_projects(true, cx);
                            }),
                        ))
                        .child(action_btn(
                            "overview-fetch-all",
                            if app.is_fetching_all { "拉取中..." } else { "一键全量 Fetch" },
                            false,
                            t,
                            cx.listener(|this, _, _, cx| {
                                this.fetch_all_projects(cx);
                            }),
                        ))
                        .child(action_btn(
                            "overview-add-project",
                            "+ 添加 / 扫描项目",
                            true,
                            t,
                            cx.listener(|this, _, _, cx| {
                                this.open_add_project_action(cx);
                            }),
                        )),
                ),
        )
        .child(
            div()
                .w_full()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(10.0))
                .child(kpi_card("监控总项目", projects.len().to_string(), t.accent_primary, t))
                .child(kpi_card("含 .agents/steps", total_with_steps.to_string(), t.accent_violet, t))
                .child(kpi_card("有未提交改动", total_dirty.to_string(), t.accent_amber, t))
                .child(kpi_card("待同步远端", total_sync.to_string(), t.accent_emerald, t))
                .child(kpi_card(
                    "开放待修复总数",
                    total_open_fixes.to_string(),
                    if total_open_fixes > 0 { t.accent_rose } else { t.text_muted },
                    t,
                )),
        );

    let mut list_scroll = div()
        .id("overview-projects-scroll")
        .flex_1()
        .min_w_0()
        .min_h_0()
        .overflow_y_scroll()
        .p(px(14.0))
        .bg(rgb(t.bg_canvas))
        .flex()
        .flex_col()
        .gap(px(8.0));

    if projects.is_empty() {
        list_scroll = list_scroll.child(
            div()
                .max_w(px(560.0))
                .p(px(18.0))
                .rounded(px(metrics::RADIUS_LG))
                .bg(rgb(t.bg_panel))
                .border_1()
                .border_color(rgb(t.border_subtle))
                .text_size(px(metrics::FONT_SM))
                .text_color(rgb(t.text_secondary))
                .child("当前尚无监控项目，请点击右上角「+ 添加 / 扫描项目」或顶栏「导入旧插件」。"),
        );
    } else {
        // 置顶项目优先，其次保持原有顺序
        let mut ordered: Vec<(usize, &ProjectEntry)> = projects.iter().enumerate().collect();
        ordered.sort_by_key(|(idx, p)| (!p.pinned, *idx));

        for (idx, proj) in ordered {
            let key = path_compare_key(&proj.path);
            let summary = app.summaries.get(&key);
            let parent_hint = app.parent_hints.get(&key).map(String::as_str);
            list_scroll = list_scroll.child(render_overview_project_row(
                idx,
                proj,
                summary,
                parent_hint,
                t,
                cx,
            ));
        }
    }

    div()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .size_full()
        .flex()
        .flex_col()
        .bg(rgb(t.bg_canvas))
        .child(kpi_bar)
        .child(list_scroll)
        .into_any_element()
}

fn render_overview_project_row(
    idx: usize,
    proj: &ProjectEntry,
    summary: Option<&ProjectSummary>,
    parent_hint: Option<&str>,
    t: ThemePalette,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let exists = summary.map(|s| s.exists).unwrap_or(true);
    let path_pin = proj.path.clone();
    let path_steps = proj.path.clone();
    let path_git = proj.path.clone();
    let path_files = proj.path.clone();

    let next_step_target = summary.and_then(|s| {
        if !s.steps.has_steps_dir {
            return None;
        }
        s.steps.current_step.map(|step_id| NavigationTarget::StepSegment {
            project_path: proj.path.clone(),
            step_id,
            segment_id: s.steps.next_segment.clone(),
            highlight_task: None,
        })
    });

    // Git 摘要区域
    let git_col: AnyElement = match summary {
        Some(s) if !s.exists => badge_pill("路径失效", t.accent_rose).into_any_element(),
        Some(s) if s.git.is_repo => {
            let br_color = if s.git.conflicts > 0 {
                t.accent_rose
            } else if s.git.is_dirty() {
                t.accent_amber
            } else {
                t.accent_emerald
            };
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(5.0))
                .child(badge_pill(s.git.display_branch(), br_color))
                .when(s.git.is_dirty(), |el| {
                    el.child(badge_pill(
                        format!(
                            "冲{} 暂{} 改{} 新{}",
                            s.git.conflicts, s.git.staged, s.git.unstaged, s.git.untracked
                        ),
                        t.accent_amber,
                    ))
                })
                .when(s.git.ahead > 0 || s.git.behind > 0, |el| {
                    el.child(badge_pill(
                        format!("↑{} ↓{}", s.git.ahead, s.git.behind),
                        t.accent_primary,
                    ))
                })
                .into_any_element()
        }
        Some(_) => badge_pill("普通目录", t.text_muted).into_any_element(),
        None => badge_pill("探测中", t.text_muted).into_any_element(),
    };

    // 开发步骤摘要区域
    let steps_col: AnyElement = match summary {
        Some(s) if s.steps.has_steps_dir => {
            let total = s.steps.total_segments;
            let done = s.steps.completed_segments;
            let ratio = if total == 0 {
                0.0
            } else {
                done as f32 / total as f32
            };
            let label = match (s.steps.current_step, s.steps.next_segment.as_deref()) {
                (Some(step), Some(next)) => format!("步 {step} · 下 {next}"),
                (Some(step), None) => format!("步 {step} 全段齐"),
                _ => format!("{done}/{total} 段"),
            };
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(badge_pill(label, t.accent_violet))
                .child(micro_bar(ratio, t.accent_emerald, t.bg_track, 100.0))
                .child(
                    div()
                        .font_family(t.font_mono)
                        .text_size(px(11.0))
                        .text_color(rgb(t.text_muted))
                        .child(SharedString::from(format!("{done}/{total}"))),
                )
                .when(s.steps.open_fixes > 0, |el| {
                    el.child(badge_pill(format!("修 {}", s.steps.open_fixes), t.accent_rose))
                })
                .into_any_element()
        }
        _ => div()
            .text_size(px(11.0))
            .text_color(rgb(t.text_muted))
            .child("无 .agents/steps")
            .into_any_element(),
    };

    div()
        .w_full()
        .px(px(12.0))
        .py(px(10.0))
        .rounded(px(metrics::RADIUS_MD))
        .bg(rgb(t.bg_panel))
        .border_1()
        .border_color(if !exists {
            color_alpha(t.accent_rose, 0x66)
        } else if proj.pinned {
            color_alpha(t.accent_amber, 0x66)
        } else {
            color_alpha(t.border_subtle, 0xFF)
        })
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        // 左侧：置顶星标 + 项目名与路径
        .child(
            div()
                .w(px(260.0))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .id(("ov-pin", idx))
                        .cursor_pointer()
                        .text_size(px(metrics::FONT_MD))
                        .text_color(if proj.pinned {
                            rgb(t.accent_amber)
                        } else {
                            rgb(t.text_muted)
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.toggle_pin_project(&path_pin, cx);
                        }))
                        .child(if proj.pinned { "★" } else { "☆" }),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .text_size(px(metrics::FONT_SM))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(t.text_primary))
                                        .child(SharedString::from(proj.name.clone())),
                                )
                                .when_some(parent_hint, |el, hint| {
                                    el.child(badge_pill(hint.to_string(), t.text_muted))
                                }),
                        )
                        .child(
                            div()
                                .font_family(t.font_mono)
                                .text_size(px(10.5))
                                .text_color(rgb(t.text_muted))
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .child(SharedString::from(proj.path.clone())),
                        ),
                ),
        )
        // 中部：Git + Steps 双状态列
        .child(
            div()
                .flex_1()
                .min_w(px(300.0))
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(12.0))
                .child(git_col)
                .child(steps_col),
        )
        // 右侧：三大专题一步直达按钮
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(5.0))
                .child(jump_pill(
                    ("ov-go-steps", idx),
                    "步骤",
                    t.accent_violet,
                    cx.listener(move |this, _, _, cx| {
                        let target = next_step_target.clone().unwrap_or_else(|| {
                            NavigationTarget::ProjectTopic {
                                project_path: path_steps.clone(),
                                topic: ActiveTopic::Steps,
                            }
                        });
                        this.navigate_to(target, cx);
                    }),
                ))
                .child(jump_pill(
                    ("ov-go-git", idx),
                    "Git",
                    t.accent_amber,
                    cx.listener(move |this, _, _, cx| {
                        this.navigate_to(
                            NavigationTarget::ProjectTopic {
                                project_path: path_git.clone(),
                                topic: ActiveTopic::Git,
                            },
                            cx,
                        );
                    }),
                ))
                .child(jump_pill(
                    ("ov-go-files", idx),
                    "文件",
                    t.accent_primary,
                    cx.listener(move |this, _, _, cx| {
                        this.navigate_to(
                            NavigationTarget::ProjectTopic {
                                project_path: path_files.clone(),
                                topic: ActiveTopic::Files,
                            },
                            cx,
                        );
                    }),
                )),
        )
        .into_any_element()
}

fn kpi_card(label: &'static str, value: String, accent: u32, t: ThemePalette) -> AnyElement {
    div()
        .px(px(12.0))
        .py(px(7.0))
        .rounded(px(metrics::RADIUS_MD))
        .bg(rgb(t.bg_canvas))
        .border_1()
        .border_color(rgb(t.border_subtle))
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(
            div()
                .text_size(px(metrics::FONT_XS))
                .text_color(rgb(t.text_secondary))
                .child(label),
        )
        .child(
            div()
                .font_family(t.font_mono)
                .text_size(px(metrics::FONT_MD))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(accent))
                .child(SharedString::from(value)),
        )
        .into_any_element()
}

fn action_btn(
    id: &'static str,
    label: &'static str,
    primary: bool,
    t: ThemePalette,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .cursor_pointer()
        .px(px(10.0))
        .py(px(4.5))
        .rounded(px(metrics::RADIUS_SM))
        .bg(if primary {
            rgb(t.accent_primary)
        } else {
            rgb(t.bg_card)
        })
        .hover(|s| {
            s.bg(if primary {
                rgb(t.accent_primary)
            } else {
                rgb(t.bg_card_hover)
            })
        })
        .border_1()
        .border_color(if primary {
            rgb(t.accent_primary)
        } else {
            rgb(t.border_subtle)
        })
        .text_size(px(metrics::FONT_XS))
        .font_weight(if primary {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::NORMAL
        })
        .text_color(if primary {
            rgb(t.text_on_accent)
        } else {
            rgb(t.text_primary)
        })
        .on_click(on_click)
        .child(label)
        .into_any_element()
}

fn jump_pill(
    id: impl Into<gpui::ElementId>,
    label: &'static str,
    accent: u32,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .cursor_pointer()
        .px(px(8.0))
        .py(px(3.0))
        .rounded(px(metrics::RADIUS_SM))
        .bg(color_alpha(accent, 0x16))
        .hover(|s| s.bg(color_alpha(accent, 0x2C)))
        .border_1()
        .border_color(color_alpha(accent, 0x55))
        .text_size(px(11.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(accent))
        .on_click(on_click)
        .child(label)
        .into_any_element()
}
