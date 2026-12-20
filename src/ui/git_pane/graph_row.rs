//! 使用 GPUI 0.3 原生 `canvas` + `PathBuilder` 绘制 8 色多车道分支图谱行与 Ref 胶囊。

use gpui::{
    AnyElement, Bounds, Context, FontWeight, PathBuilder, SharedString, canvas, div, fill, point,
    prelude::*, px, rgb, size,
};

use crate::git::{CommitStepBadge, GraphEdge, GraphRowLayout, LANE_COLORS_WARM, RefKind};
use crate::navigation::NavigationTarget;
use crate::ui::app_view::ProjectsMgrApp;
use crate::ui::theme::{ThemePalette, color_alpha, metrics};

pub const GRAPH_ROW_HEIGHT: f32 = 30.0;
const LANE_SPACING: f32 = 15.0;
const LANE_LEFT_PAD: f32 = 12.0;

/// 渲染单行提交历史：左侧原生 Canvas 8 色分支曲线 + Ref 徽章 + 步骤任务徽章 + 提交标题 + 短哈希与作者时间
#[allow(clippy::too_many_arguments)]
pub fn render_commit_graph_row(
    idx: usize,
    row: &GraphRowLayout,
    max_lanes: usize,
    is_selected: bool,
    step_badges: &[CommitStepBadge],
    project_path: &str,
    t: ThemePalette,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let lanes = max_lanes.clamp(2, 9);
    let graph_width = LANE_LEFT_PAD * 2.0 + (lanes.saturating_sub(1) as f32) * LANE_SPACING;
    let hash_for_click = row.commit.hash.clone();

    let top_edges = row.top_edges.clone();
    let bottom_edges = row.bottom_edges.clone();
    let commit_lane = row.lane;
    let commit_color = LANE_COLORS_WARM[row.color_idx % LANE_COLORS_WARM.len()];
    let is_merge = row.is_merge;
    let is_head = row.is_head;
    let panel_bg = if is_selected {
        t.bg_card_active
    } else {
        t.bg_panel
    };

    let graph_canvas = canvas(
        |_bounds, _window, _cx| (),
        move |bounds, _, window, _cx| {
            let x_of = |lane: usize| -> f32 {
                let bx: f32 = bounds.origin.x.into();
                bx + LANE_LEFT_PAD + (lane.min(8) as f32) * LANE_SPACING
            };
            let top_y: f32 = bounds.origin.y.into();
            let h: f32 = bounds.size.height.into();
            let mid_y = top_y + h * 0.5;
            let bot_y = top_y + h;

            // 上半段连线（从顶部到行中点）
            for edge in &top_edges {
                paint_graph_edge(window, edge, x_of, top_y, mid_y, true);
            }
            // 下半段连线（从行中点到底部）
            for edge in &bottom_edges {
                paint_graph_edge(window, edge, x_of, mid_y, bot_y, false);
            }

            // 绘制提交圆点（HEAD 带柔和光环，合并节点双环空心，普通提交实心）
            let cx_dot = x_of(commit_lane);
            if is_head {
                let halo_r = 6.5;
                window.paint_quad(
                    fill(
                        Bounds::new(
                            point(px(cx_dot - halo_r), px(mid_y - halo_r)),
                            size(px(halo_r * 2.0), px(halo_r * 2.0)),
                        ),
                        color_alpha(commit_color, 0x38),
                    )
                    .corner_radii(px(halo_r)),
                );
            }

            let outer_r = if is_head || is_merge { 4.5 } else { 3.6 };
            window.paint_quad(
                fill(
                    Bounds::new(
                        point(px(cx_dot - outer_r), px(mid_y - outer_r)),
                        size(px(outer_r * 2.0), px(outer_r * 2.0)),
                    ),
                    rgb(commit_color),
                )
                .corner_radii(px(outer_r)),
            );

            if is_merge {
                let inner_r = 2.0;
                window.paint_quad(
                    fill(
                        Bounds::new(
                            point(px(cx_dot - inner_r), px(mid_y - inner_r)),
                            size(px(inner_r * 2.0), px(inner_r * 2.0)),
                        ),
                        rgb(panel_bg),
                    )
                    .corner_radii(px(inner_r)),
                );
            }
        },
    )
    .w(px(graph_width))
    .h(px(GRAPH_ROW_HEIGHT))
    .flex_none();

    let mut refs_row = div().flex().items_center().gap(px(4.0)).flex_none();
    for badge in row.commit.refs.iter().take(4) {
        let (bg_color, fg_color, border_color) = match badge.kind {
            RefKind::Head => (t.accent_amber, t.text_on_accent, t.accent_amber),
            RefKind::LocalBranch if badge.is_current => {
                (t.accent_primary, t.text_on_accent, t.accent_primary)
            }
            RefKind::LocalBranch => (t.bg_card_active, t.text_primary, t.border_strong),
            RefKind::RemoteBranch => (t.bg_sidebar, t.accent_violet, t.border_subtle),
            RefKind::Tag => (t.bg_card, t.accent_emerald, t.accent_emerald),
        };
        refs_row = refs_row.child(
            div()
                .px(px(5.0))
                .py(px(1.0))
                .rounded(px(metrics::RADIUS_SM))
                .bg(rgb(bg_color))
                .border_1()
                .border_color(rgb(border_color))
                .text_size(px(10.0))
                .font_family(t.font_mono)
                .font_weight(if badge.is_current {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
                .text_color(rgb(fg_color))
                .child(SharedString::from(badge.name.clone())),
        );
    }

    let mut step_badges_row = div().flex().items_center().gap(px(3.0)).flex_none();
    for (b_idx, sb) in step_badges.iter().take(2).enumerate() {
        let nav_proj = project_path.to_string();
        let step_id = sb.step_id();
        let seg_id = sb.segment_id();
        let task_id = sb.task_id();
        let accent = match sb {
            CommitStepBadge::StepMerge { .. } => t.accent_emerald,
            CommitStepBadge::SegmentMerge { .. } => t.accent_violet,
            CommitStepBadge::Task { .. } => t.accent_amber,
        };
        step_badges_row = step_badges_row.child(
            div()
                .id(("git-row-step-badge", idx * 10 + b_idx))
                .cursor_pointer()
                .px(px(5.0))
                .py(px(1.0))
                .rounded(px(metrics::RADIUS_SM))
                .bg(color_alpha(accent, 0x1E))
                .hover(|s| s.bg(color_alpha(accent, 0x35)))
                .border_1()
                .border_color(color_alpha(accent, 0x66))
                .font_family(t.font_mono)
                .text_size(px(10.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(accent))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.navigate_to(
                        NavigationTarget::StepSegment {
                            project_path: nav_proj.clone(),
                            step_id,
                            segment_id: seg_id.clone(),
                            highlight_task: task_id.clone(),
                        },
                        cx,
                    );
                }))
                .child(SharedString::from(sb.label())),
        );
    }

    let text_color = if row.is_head_ancestor {
        t.text_primary
    } else {
        t.text_secondary
    };

    div()
        .id(("git-history-row", idx))
        .cursor_pointer()
        .w_full()
        .h(px(GRAPH_ROW_HEIGHT))
        .px(px(6.0))
        .bg(rgb(panel_bg))
        .hover(|s| {
            if is_selected {
                s
            } else {
                s.bg(rgb(t.bg_card_hover))
            }
        })
        .border_b_1()
        .border_color(color_alpha(t.border_subtle, 0x55))
        .flex()
        .items_center()
        .gap(px(6.0))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.git_select_commit(hash_for_click.clone(), cx);
        }))
        .child(graph_canvas)
        .when(!row.commit.refs.is_empty(), |el| el.child(refs_row))
        .when(!step_badges.is_empty(), |el| el.child(step_badges_row))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(metrics::FONT_SM))
                .font_weight(if row.is_head || row.is_merge {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
                .text_color(rgb(text_color))
                .overflow_hidden()
                .whitespace_nowrap()
                .child(SharedString::from(row.commit.subject.clone())),
        )
        .child(
            div()
                .flex_none()
                .text_size(px(10.5))
                .font_family(t.font_mono)
                .text_color(rgb(t.accent_primary))
                .child(SharedString::from(row.commit.short_hash.clone())),
        )
        .child(
            div()
                .w(px(74.0))
                .flex_none()
                .text_size(px(10.5))
                .text_color(rgb(t.text_muted))
                .overflow_hidden()
                .whitespace_nowrap()
                .child(SharedString::from(row.commit.author_name.clone())),
        )
        .child(
            div()
                .w(px(68.0))
                .flex_none()
                .text_size(px(10.0))
                .text_color(rgb(t.text_muted))
                .overflow_hidden()
                .whitespace_nowrap()
                .child(SharedString::from(row.commit.rel_date.clone())),
        )
        .into_any_element()
}

fn paint_graph_edge(
    window: &mut gpui::Window,
    edge: &GraphEdge,
    x_of: impl Fn(usize) -> f32,
    y0: f32,
    y1: f32,
    is_top: bool,
) {
    let x0 = x_of(edge.from_lane);
    let x1 = x_of(edge.to_lane);
    let color = LANE_COLORS_WARM[edge.color_idx % LANE_COLORS_WARM.len()];

    let mut pb = PathBuilder::stroke(px(1.8));
    if edge.dashed {
        pb = pb.dash_array(&[px(3.0), px(2.0)]);
    }
    pb.move_to(point(px(x0), px(y0)));
    if (x0 - x1).abs() < 0.5 {
        pb.line_to(point(px(x1), px(y1)));
    } else {
        // GPUI 0.3 `cubic_bezier_to(to, control_a, control_b)` —— 终点 `to` 在第一位
        let mid_y = (y0 + y1) * 0.5;
        let (ctrl_a, ctrl_b) = if is_top {
            (point(px(x0), px(mid_y)), point(px(x1), px(y1)))
        } else {
            (point(px(x0), px(y0)), point(px(x1), px(mid_y)))
        };
        pb.cubic_bezier_to(point(px(x1), px(y1)), ctrl_a, ctrl_b);
    }
    if let Ok(path) = pb.build() {
        window.paint_path(path, rgb(color));
    }
}
