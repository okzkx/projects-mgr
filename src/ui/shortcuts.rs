//! 全局统一 Zed 风格快捷键注册表与 `Ctrl+/` 快捷键速查弹窗（7.1.1）。
//!
//! 本模块是全应用快捷键的唯一真源：命令面板右侧提示与速查表弹窗均从 `SHORTCUT_REGISTRY` 读取，防止漂移与冲突。

use gpui::{AnyElement, Context, FontWeight, SharedString, div, prelude::*, px, rgb};

use crate::ui::app_view::ProjectsMgrApp;
use crate::ui::theme::{badge_pill, color_alpha, metrics};

/// 单条全局快捷键元数据。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShortcutEntry {
    pub id: &'static str,
    pub gpui_binding: &'static str,
    pub display_keys: &'static str,
    pub label: &'static str,
    pub category: &'static str,
}

/// 全局唯一快捷键注册表（禁止重复 `gpui_binding` 或重复 `id`）。
pub const SHORTCUT_REGISTRY: &[ShortcutEntry] = &[
    ShortcutEntry {
        id: "topic_overview",
        gpui_binding: "ctrl-0",
        display_keys: "Ctrl+0",
        label: "打开全部项目总览指挥台",
        category: "导航与专题",
    },
    ShortcutEntry {
        id: "topic_steps",
        gpui_binding: "ctrl-1",
        display_keys: "Ctrl+1",
        label: "切换到开发步骤专题",
        category: "导航与专题",
    },
    ShortcutEntry {
        id: "topic_git",
        gpui_binding: "ctrl-2",
        display_keys: "Ctrl+2",
        label: "切换到 Git 管理专题",
        category: "导航与专题",
    },
    ShortcutEntry {
        id: "topic_files",
        gpui_binding: "ctrl-3",
        display_keys: "Ctrl+3",
        label: "切换到文件管理与预览专题",
        category: "导航与专题",
    },
    ShortcutEntry {
        id: "nav_back",
        gpui_binding: "alt-left",
        display_keys: "Alt+←",
        label: "导航后退一步",
        category: "导航与专题",
    },
    ShortcutEntry {
        id: "nav_forward",
        gpui_binding: "alt-right",
        display_keys: "Alt+→",
        label: "导航前进一步",
        category: "导航与专题",
    },
    ShortcutEntry {
        id: "command_palette",
        gpui_binding: "ctrl-shift-p",
        display_keys: "Ctrl+Shift+P",
        label: "打开统一命令面板",
        category: "检索与命令",
    },
    ShortcutEntry {
        id: "cross_topic_search",
        gpui_binding: "ctrl-k",
        display_keys: "Ctrl+K",
        label: "打开跨专题聚合检索",
        category: "检索与命令",
    },
    ShortcutEntry {
        id: "quick_open",
        gpui_binding: "ctrl-p",
        display_keys: "Ctrl+P",
        label: "快速定位工程文件",
        category: "检索与命令",
    },
    ShortcutEntry {
        id: "content_search",
        gpui_binding: "ctrl-shift-f",
        display_keys: "Ctrl+Shift+F",
        label: "全工程全文搜索",
        category: "检索与命令",
    },
    ShortcutEntry {
        id: "find_in_file",
        gpui_binding: "ctrl-f",
        display_keys: "Ctrl+F",
        label: "在当前打开文件内查找",
        category: "编辑与工作区",
    },
    ShortcutEntry {
        id: "save_file",
        gpui_binding: "ctrl-s",
        display_keys: "Ctrl+S",
        label: "保存当前编辑文件",
        category: "编辑与工作区",
    },
    ShortcutEntry {
        id: "toggle_sidebar",
        gpui_binding: "ctrl-b",
        display_keys: "Ctrl+B",
        label: "展开 / 收起左侧项目栏",
        category: "编辑与工作区",
    },
    ShortcutEntry {
        id: "toggle_chat",
        gpui_binding: "ctrl-j",
        display_keys: "Ctrl+J",
        label: "展开 / 收起右侧 AI 对话抽屉",
        category: "编辑与工作区",
    },
    ShortcutEntry {
        id: "refresh_all",
        gpui_binding: "ctrl-r",
        display_keys: "Ctrl+R",
        label: "并发刷新全部监控项目",
        category: "编辑与工作区",
    },
    ShortcutEntry {
        id: "shortcuts_help",
        gpui_binding: "ctrl-/",
        display_keys: "Ctrl+/",
        label: "打开 / 关闭快捷键速查表",
        category: "帮助与系统",
    },
    ShortcutEntry {
        id: "quit_app",
        gpui_binding: "ctrl-q",
        display_keys: "Ctrl+Q",
        label: "安全退出工作台",
        category: "帮助与系统",
    },
];

/// 按动作 ID 查询统一展示键位文本，供命令面板与按钮同源引用。
pub fn shortcut_hint(id: &str) -> Option<&'static str> {
    SHORTCUT_REGISTRY
        .iter()
        .find(|entry| entry.id == id)
        .map(|entry| entry.display_keys)
}

/// 渲染 `Ctrl+/` 快捷键速查表弹窗。
pub fn render_shortcuts_modal(
    app: &ProjectsMgrApp,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let categories = ["导航与专题", "检索与命令", "编辑与工作区", "帮助与系统"];

    let mut grid = div()
        .id("shortcuts-modal-scroll")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .p(px(16.0))
        .flex()
        .flex_col()
        .gap(px(14.0));

    for cat in categories {
        let mut rows = div().flex().flex_col().gap(px(5.0));
        for entry in SHORTCUT_REGISTRY.iter().filter(|e| e.category == cat) {
            rows = rows.child(
                div()
                    .px(px(10.0))
                    .py(px(6.0))
                    .rounded(px(metrics::RADIUS_SM))
                    .bg(rgb(t.bg_canvas))
                    .border_1()
                    .border_color(rgb(t.border_subtle))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .child(
                        div()
                            .text_size(px(metrics::FONT_SM))
                            .text_color(rgb(t.text_primary))
                            .child(entry.label),
                    )
                    .child(
                        div()
                            .px(px(7.0))
                            .py(px(2.0))
                            .rounded(px(metrics::RADIUS_SM))
                            .bg(rgb(t.bg_panel))
                            .border_1()
                            .border_color(rgb(t.border_strong))
                            .font_family(t.font_mono)
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(t.accent_primary))
                            .child(SharedString::from(entry.display_keys)),
                    ),
            );
        }

        grid = grid.child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .text_size(px(metrics::FONT_XS))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(t.text_secondary))
                        .child(cat),
                )
                .child(rows),
        );
    }

    div()
        .id("shortcuts-modal-backdrop")
        .absolute()
        .inset_0()
        .bg(color_alpha(t.bg_modal_backdrop, 0x58))
        .flex()
        .items_center()
        .justify_center()
        .on_click(cx.listener(|this, _, _, cx| {
            this.close_shortcuts_modal(cx);
        }))
        .child(
            div()
                .id("shortcuts-modal-card")
                .w(px(560.0))
                .h(px(560.0))
                .max_h(px(640.0))
                .rounded(px(metrics::RADIUS_LG))
                .bg(rgb(t.bg_panel))
                .border_1()
                .border_color(rgb(t.border_strong))
                .shadow_lg()
                .flex()
                .flex_col()
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .w_full()
                        .h(px(42.0))
                        .flex_none()
                        .px(px(14.0))
                        .bg(rgb(t.bg_sidebar))
                        .border_b_1()
                        .border_color(rgb(t.border_subtle))
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .text_size(px(metrics::FONT_MD))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(t.text_primary))
                                        .child("全局快捷键速查表"),
                                )
                                .child(badge_pill("Zed 键盘流", t.accent_primary)),
                        )
                        .child(
                            div()
                                .id("shortcuts-modal-close")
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
                                    this.close_shortcuts_modal(cx);
                                }))
                                .child("关闭 (Esc)"),
                        ),
                )
                .child(grid),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn shortcut_registry_has_no_duplicate_ids_or_conflicting_keybindings() {
        let mut seen_ids = HashSet::new();
        let mut seen_bindings = HashSet::new();
        for entry in SHORTCUT_REGISTRY {
            assert!(
                seen_ids.insert(entry.id),
                "duplicate shortcut id: {}",
                entry.id
            );
            assert!(
                seen_bindings.insert(entry.gpui_binding.to_ascii_lowercase()),
                "conflicting keybinding: {}",
                entry.gpui_binding
            );
            assert!(!entry.display_keys.is_empty());
            assert!(!entry.label.is_empty());
        }
        assert_eq!(shortcut_hint("topic_overview"), Some("Ctrl+0"));
        assert_eq!(shortcut_hint("toggle_chat"), Some("Ctrl+J"));
        assert_eq!(shortcut_hint("shortcuts_help"), Some("Ctrl+/"));
    }
}
