//! 开发步骤专题主视图：四子页签切换、严格单路径 `.agents/steps` 空态引导与各子页路由。

pub mod doc_reader;
pub mod roadmap_view;
pub mod state;
pub mod step_detail_view;

pub use doc_reader::render_steps_doc_reader;
pub use roadmap_view::render_roadmap_header;
pub use state::{StepsFilterMode, StepsSubTab, StepsWorkspaceState};
pub use step_detail_view::render_roadmap_split_body;

use gpui::{AnyElement, Context, FontWeight, SharedString, div, prelude::*, px, rgb};

use crate::model::{ActiveTopic, ProjectEntry};
use crate::ui::app_view::ProjectsMgrApp;
use crate::ui::theme::{ThemePalette, badge_pill, metrics};

pub fn render_steps_pane(
    app: &ProjectsMgrApp,
    active_project: &ProjectEntry,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let ss = &app.steps_state;

    if !ss.loading && !ss.data.has_steps_dir {
        return render_no_steps_empty_state(active_project, t, cx);
    }

    let sub_nav = render_steps_sub_nav(app, cx);
    let body: AnyElement = if ss.active_doc_rel.is_some() {
        render_steps_doc_reader(app, cx)
    } else {
        match ss.sub_tab {
            StepsSubTab::Roadmap => div()
                .flex_1()
                .min_h_0()
                .size_full()
                .flex()
                .flex_col()
                .child(render_roadmap_header(app, cx))
                .child(render_roadmap_split_body(app, cx))
                .into_any_element(),
            StepsSubTab::Fixes => render_subtab_stub(
                "待修复清单",
                "待修复清单筛选、未修复置顶与展开详情将在 4.3.1 接入。",
                t,
            ),
            StepsSubTab::Extensions => render_subtab_stub(
                "外置拓展需求",
                "外置拓展方向分组、#编号依赖跳转与已转正历史将在 4.3.2 接入。",
                t,
            ),
            StepsSubTab::Notes => render_subtab_stub(
                "分类笔记库",
                "按专题 / 按步骤 / 按类型三视角笔记库将在 4.3.2 接入。",
                t,
            ),
        }
    };

    div()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .size_full()
        .flex()
        .flex_col()
        .bg(rgb(t.bg_canvas))
        .child(sub_nav)
        .child(body)
        .into_any_element()
}

fn render_steps_sub_nav(
    app: &ProjectsMgrApp,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let ss = &app.steps_state;
    let d = &ss.data;

    let tabs = [
        (
            StepsSubTab::Roadmap,
            format!("路线图 ({}/{})", d.completed_segments(), d.total_segments()),
        ),
        (StepsSubTab::Fixes, format!("待修复 ({})", d.open_fixes_count())),
        (StepsSubTab::Extensions, format!("外置拓展 ({})", d.extensions.len())),
        (StepsSubTab::Notes, format!("笔记库 ({})", d.notes.len())),
    ];

    let mut left = div().flex().items_center().gap(px(4.0));
    for (idx, (tab, label)) in tabs.into_iter().enumerate() {
        let active = ss.sub_tab == tab;
        left = left.child(
            div()
                .id(("steps-subtab", idx))
                .cursor_pointer()
                .px(px(10.0))
                .py(px(3.0))
                .rounded(px(metrics::RADIUS_SM))
                .bg(if active {
                    rgb(t.bg_card_active)
                } else {
                    rgb(t.bg_sidebar)
                })
                .hover(|s| s.bg(rgb(t.bg_card_hover)))
                .border_1()
                .border_color(if active {
                    rgb(t.border_strong)
                } else {
                    rgb(t.bg_sidebar)
                })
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
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.select_steps_sub_tab(tab, cx);
                }))
                .child(SharedString::from(label)),
        );
    }

    div()
        .w_full()
        .h(px(34.0))
        .flex_none()
        .px(px(12.0))
        .bg(rgb(t.bg_sidebar))
        .border_b_1()
        .border_color(rgb(t.border_subtle))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .child(left)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(badge_pill(".agents/steps", t.accent_violet))
                .child(
                    div()
                        .id("steps-toolbar-refresh")
                        .cursor_pointer()
                        .px(px(8.0))
                        .py(px(3.0))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(rgb(t.bg_panel))
                        .hover(|s| s.bg(rgb(t.bg_card_hover)))
                        .border_1()
                        .border_color(rgb(t.border_subtle))
                        .text_size(px(metrics::FONT_XS))
                        .text_color(rgb(t.text_secondary))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.refresh_steps_workspace(true, cx);
                        }))
                        .child(if ss.loading { "解析中..." } else { "刷新" }),
                ),
        )
        .into_any_element()
}

fn render_no_steps_empty_state(
    project: &ProjectEntry,
    t: ThemePalette,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    div()
        .flex_1()
        .size_full()
        .p(px(24.0))
        .bg(rgb(t.bg_canvas))
        .child(
            div()
                .max_w(px(600.0))
                .p(px(20.0))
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
                        .child(
                            div()
                                .text_size(px(metrics::FONT_MD))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(t.text_primary))
                                .child(SharedString::from(format!(
                                    "「{}」未包含 .agents/steps 开发步骤目录",
                                    project.name
                                ))),
                        )
                        .child(badge_pill("严格单路径规则", t.accent_violet)),
                )
                .child(
                    div()
                        .text_size(px(metrics::FONT_SM))
                        .text_color(rgb(t.text_secondary))
                        .child("projects-mgr 严格只识别 <项目根>/.agents/steps（遵循 agy-steps/v1 规范），不会回退扫描 .agents/docs/开发步骤 或 docs/steps 等旧目录。你可以在当前项目建立 .agents/steps 后点刷新立即生效，或先切换至 Git / 文件专题。"),
                )
                .child(
                    div()
                        .pt(px(4.0))
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .id("no-steps-goto-files")
                                .cursor_pointer()
                                .px(px(12.0))
                                .py(px(5.0))
                                .rounded(px(metrics::RADIUS_SM))
                                .bg(rgb(t.accent_primary))
                                .text_size(px(metrics::FONT_SM))
                                .text_color(rgb(t.text_on_accent))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.select_topic(ActiveTopic::Files, cx);
                                }))
                                .child("前往文件与预览"),
                        )
                        .child(
                            div()
                                .id("no-steps-goto-git")
                                .cursor_pointer()
                                .px(px(12.0))
                                .py(px(5.0))
                                .rounded(px(metrics::RADIUS_SM))
                                .bg(rgb(t.bg_card))
                                .hover(|s| s.bg(rgb(t.bg_card_hover)))
                                .border_1()
                                .border_color(rgb(t.border_subtle))
                                .text_size(px(metrics::FONT_SM))
                                .text_color(rgb(t.text_primary))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.select_topic(ActiveTopic::Git, cx);
                                }))
                                .child("前往 Git 管理"),
                        ),
                ),
        )
        .into_any_element()
}

fn render_subtab_stub(title: &'static str, desc: &'static str, t: ThemePalette) -> AnyElement {
    div()
        .flex_1()
        .size_full()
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
