//! 底部状态栏（26px 紧凑 Zed 风格）：展示当前项目绝对路径、Git 摘要、步骤进度与最近刷新状态。

use gpui::{AnyElement, SharedString, div, prelude::*, px, rgb};

use crate::model::{ProjectEntry, ProjectSummary};
use crate::ui::app_view::ProjectsMgrApp;
use crate::ui::theme::{color_dot, metrics};

pub fn render_statusbar(
    app: &ProjectsMgrApp,
    active_project: Option<&ProjectEntry>,
    active_summary: Option<&ProjectSummary>,
) -> AnyElement {
    let t = app.theme;

    let path_text = active_project
        .map(|p| p.path.clone())
        .unwrap_or_else(|| "尚未选择监控项目（可点击右上角导入旧插件或添加本地目录）".to_string());

    let git_segment = match active_summary {
        Some(s) if !s.exists => "目录不存在".to_string(),
        Some(s) if s.git.is_repo => {
            let mut parts = vec![format!("Git: {}", s.git.display_branch())];
            if s.git.total_dirty() > 0 {
                parts.push(format!(
                    "改动 {}（暂{} 改{} 新{} 冲{}）",
                    s.git.total_dirty(),
                    s.git.staged,
                    s.git.unstaged,
                    s.git.untracked,
                    s.git.conflicts
                ));
            } else {
                parts.push("工作区干净".to_string());
            }
            if s.git.ahead > 0 || s.git.behind > 0 {
                parts.push(format!("↑{} ↓{}", s.git.ahead, s.git.behind));
            }
            parts.join(" · ")
        }
        Some(_) => "非 Git 目录".to_string(),
        None => "等待探测".to_string(),
    };

    let steps_segment = match active_summary {
        Some(s) if s.steps.has_steps_dir => {
            let mut text = format!(
                "步骤: {}/{} 段",
                s.steps.completed_segments, s.steps.total_segments
            );
            if s.steps.open_fixes > 0 {
                text.push_str(&format!(" · 待修复 {}", s.steps.open_fixes));
            }
            text
        }
        Some(_) => "无 .agents/steps".to_string(),
        None => String::new(),
    };

    let dot_color = match active_summary {
        Some(s) if !s.exists || s.git.conflicts > 0 => t.accent_rose,
        Some(s) if s.git.is_dirty() => t.accent_amber,
        Some(_) => t.accent_emerald,
        None => t.text_muted,
    };

    div()
        .w_full()
        .h(px(metrics::STATUSBAR_HEIGHT))
        .flex_none()
        .px(px(10.0))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .bg(rgb(t.bg_statusbar))
        .border_t_1()
        .border_color(rgb(t.border_subtle))
        .text_size(px(metrics::FONT_XS))
        .text_color(rgb(t.text_secondary))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .min_w_0()
                .overflow_hidden()
                .child(color_dot(dot_color, 7.0))
                .child(
                    div()
                        .font_family(t.font_mono)
                        .text_color(rgb(t.text_primary))
                        .child(SharedString::from(path_text)),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.0))
                .flex_none()
                .child(SharedString::from(git_segment))
                .when(!steps_segment.is_empty(), |el| {
                    el.child(
                        div()
                            .text_color(rgb(t.accent_violet))
                            .child(SharedString::from(steps_segment)),
                    )
                })
                .child(
                    div()
                        .text_color(rgb(t.text_muted))
                        .child(SharedString::from(format!(
                            "已监控 {} 个项目 · {}",
                            app.store.projects().len(),
                            app.status_notice
                        ))),
                ),
        )
        .into_any_element()
}
