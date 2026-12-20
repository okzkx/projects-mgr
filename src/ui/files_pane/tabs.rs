//! 文件专题多标签栏、路径面包屑、大文件与二进制安全分流视图。

use std::path::PathBuf;

use gpui::{AnyElement, Context, SharedString, div, prelude::*, px, rgb};

use crate::files::{EditableLinesBuffer, FilePreviewKind, LoadedFile, format_file_size};
use crate::navigation::{NavigationTarget, resolve_steps_target_from_rel_path};
use crate::ui::app_view::ProjectsMgrApp;
use crate::ui::theme::{badge_pill, color_alpha, color_dot, metrics};

/// 单个已打开的文件标签状态
#[derive(Debug, Clone)]
pub struct OpenFileTab {
    pub rel_path: String,
    pub abs_path: PathBuf,
    pub name: String,
    pub ext: Option<String>,
    pub kind: FilePreviewKind,
    pub size_bytes: u64,
    pub mtime_ms: i64,
    pub text_content: Option<String>,
    pub editor_buffer: EditableLinesBuffer,
    pub dirty: bool,
    pub truncated: bool,
    pub line_count: usize,
    pub show_source_mode: bool,
    pub word_wrap: bool,
    pub edit_mode: bool,
    pub image_zoom: f32,
    pub highlight_line: Option<usize>,
    pub external_conflict_mtime: Option<i64>,
}

impl OpenFileTab {
    pub fn from_loaded(loaded: LoadedFile) -> Self {
        let editor_buffer = EditableLinesBuffer::from_text(
            loaded.text_content.as_deref().unwrap_or(""),
        );
        Self {
            rel_path: loaded.rel_path,
            abs_path: loaded.abs_path,
            name: loaded.name,
            ext: loaded.ext,
            kind: loaded.kind,
            size_bytes: loaded.size_bytes,
            mtime_ms: loaded.mtime_ms,
            text_content: loaded.text_content,
            editor_buffer,
            dirty: false,
            truncated: loaded.truncated,
            line_count: loaded.line_count,
            show_source_mode: false,
            word_wrap: false,
            edit_mode: false,
            image_zoom: 1.0,
            highlight_line: None,
            external_conflict_mtime: None,
        }
    }

    pub fn lines_for_display(&self) -> &[String] {
        &self.editor_buffer.lines
    }

    pub fn sync_text_from_buffer(&mut self) {
        let text = self.editor_buffer.to_text();
        self.line_count = self.editor_buffer.lines.len();
        self.size_bytes = text.len() as u64;
        self.text_content = Some(text);
    }
}

/// 渲染主工作区顶部多标签栏
pub fn render_tab_bar(app: &ProjectsMgrApp, cx: &mut Context<ProjectsMgrApp>) -> AnyElement {
    let t = app.theme;
    let tabs = &app.files_state.open_tabs;
    let active_rel = app.files_state.active_tab_rel.as_deref();

    let mut strip = div()
        .id("files-tab-strip")
        .flex_1()
        .min_w_0()
        .h_full()
        .flex()
        .items_center()
        .overflow_x_scroll();

    for (idx, tab) in tabs.iter().enumerate() {
        let is_active = active_rel == Some(tab.rel_path.as_str());
        let rel_select = tab.rel_path.clone();
        let rel_close = tab.rel_path.clone();

        strip = strip.child(
            div()
                .id(("file-tab", idx))
                .cursor_pointer()
                .flex_none()
                .h_full()
                .px(px(10.0))
                .flex()
                .items_center()
                .gap(px(6.0))
                .bg(if is_active {
                    rgb(t.bg_canvas)
                } else {
                    rgb(t.bg_sidebar)
                })
                .hover(|s| {
                    if is_active {
                        s
                    } else {
                        s.bg(rgb(t.bg_card_hover))
                    }
                })
                .border_r_1()
                .border_color(rgb(t.border_subtle))
                .border_b_2()
                .border_color(if is_active {
                    rgb(t.accent_primary)
                } else {
                    rgb(t.border_subtle)
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.activate_file_tab(&rel_select, cx);
                }))
                .when(tab.dirty, |el| el.child(color_dot(t.accent_amber, 6.0)))
                .child(
                    div()
                        .text_size(px(metrics::FONT_SM))
                        .font_weight(if is_active {
                            gpui::FontWeight::SEMIBOLD
                        } else {
                            gpui::FontWeight::NORMAL
                        })
                        .text_color(if is_active {
                            rgb(t.text_primary)
                        } else {
                            rgb(t.text_secondary)
                        })
                        .child(SharedString::from(tab.name.clone())),
                )
                .child(
                    div()
                        .id(("file-tab-close", idx))
                        .cursor_pointer()
                        .px(px(4.0))
                        .py(px(1.0))
                        .rounded(px(3.0))
                        .hover(|s| s.bg(color_alpha(t.accent_rose, 0x25)))
                        .text_size(px(11.0))
                        .text_color(rgb(t.text_muted))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.request_close_file_tab(&rel_close, cx);
                        }))
                        .child("×"),
                ),
        );
    }

    let mut bar = div()
        .w_full()
        .h(px(32.0))
        .flex_none()
        .bg(rgb(t.bg_sidebar))
        .border_b_1()
        .border_color(rgb(t.border_subtle))
        .flex()
        .items_center()
        .justify_between()
        .child(strip);

    if tabs.len() > 1
        && let Some(active) = active_rel
    {
        let keep = active.to_string();
        bar = bar.child(
            div()
                .id("files-close-other-tabs")
                .cursor_pointer()
                .flex_none()
                .mx(px(6.0))
                .px(px(6.0))
                .py(px(2.0))
                .rounded(px(metrics::RADIUS_SM))
                .bg(rgb(t.bg_card))
                .hover(|s| s.bg(rgb(t.bg_card_hover)))
                .border_1()
                .border_color(rgb(t.border_subtle))
                .text_size(px(10.0))
                .text_color(rgb(t.text_secondary))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.close_other_file_tabs(&keep, cx);
                }))
                .child("关闭其他"),
        );
    }

    bar.into_any_element()
}

/// 渲染当前标签顶部相对路径面包屑与元信息条
pub fn render_tab_breadcrumb_bar(
    tab: &OpenFileTab,
    app: &ProjectsMgrApp,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let rel_copy = tab.rel_path.clone();
    let rel_reveal = tab.rel_path.clone();
    let steps_back_target = app.files_state.project_root.as_deref().and_then(|root| {
        if app.steps_state.data.has_steps_dir {
            resolve_steps_target_from_rel_path(root, &tab.rel_path, &app.steps_state.data)
        } else {
            None
        }
    });
    let git_jump_ctx = app.files_state.project_root.clone().filter(|_| {
        app.active_project_summary().is_some_and(|s| s.git.is_repo)
    });
    let rel_for_git_diff = tab.rel_path.clone();
    let rel_for_git_hist = tab.rel_path.clone();

    div()
        .w_full()
        .h(px(28.0))
        .flex_none()
        .px(px(12.0))
        .bg(rgb(t.bg_panel))
        .border_b_1()
        .border_color(rgb(t.border_subtle))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(10.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .min_w_0()
                .overflow_hidden()
                .child(
                    div()
                        .font_family(t.font_mono)
                        .text_size(px(metrics::FONT_XS))
                        .text_color(rgb(t.text_secondary))
                        .child(SharedString::from(tab.rel_path.clone())),
                )
                .child(badge_pill(tab.kind.label(), t.accent_primary))
                .when(tab.dirty, |el| el.child(badge_pill("未保存", t.accent_amber))),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .flex_none()
                .child(
                    div()
                        .id("file-breadcrumb-add-to-ai")
                        .cursor_pointer()
                        .px(px(6.0))
                        .py(px(1.5))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(rgb(t.bg_card))
                        .hover(|s| s.bg(rgb(t.bg_card_hover)))
                        .border_1()
                        .border_color(rgb(t.accent_violet))
                        .text_size(px(10.5))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(rgb(t.accent_violet))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.chat_attach_active_file(cx);
                        }))
                        .child("+ AI"),
                )
                .when_some(steps_back_target, |el, nav_target| {
                    el.child(
                        div()
                            .id("tab-jump-steps-board")
                            .cursor_pointer()
                            .px(px(7.0))
                            .py(px(1.5))
                            .rounded(px(metrics::RADIUS_SM))
                            .bg(color_alpha(t.accent_violet, 0x1A))
                            .hover(|s| s.bg(color_alpha(t.accent_violet, 0x30)))
                            .border_1()
                            .border_color(color_alpha(t.accent_violet, 0x66))
                            .text_size(px(10.5))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rgb(t.accent_violet))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.navigate_to(nav_target.clone(), cx);
                            }))
                            .child("在步骤看板定位 →"),
                    )
                })
                .when_some(git_jump_ctx, |el, proj_path| {
                    let p_diff = proj_path.clone();
                    let p_hist = proj_path;
                    el.child(
                        div()
                            .id("tab-jump-git-diff")
                            .cursor_pointer()
                            .px(px(6.0))
                            .py(px(1.5))
                            .rounded(px(metrics::RADIUS_SM))
                            .bg(rgb(t.bg_card))
                            .hover(|s| s.bg(rgb(t.bg_card_hover)))
                            .border_1()
                            .border_color(rgb(t.border_subtle))
                            .text_size(px(10.5))
                            .text_color(rgb(t.accent_amber))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.navigate_to(
                                    NavigationTarget::GitChangeFile {
                                        project_path: p_diff.clone(),
                                        rel_path: rel_for_git_diff.clone(),
                                    },
                                    cx,
                                );
                            }))
                            .child("未提交 Diff"),
                    )
                    .child(
                        div()
                            .id("tab-jump-git-history")
                            .cursor_pointer()
                            .px(px(6.0))
                            .py(px(1.5))
                            .rounded(px(metrics::RADIUS_SM))
                            .bg(rgb(t.bg_card))
                            .hover(|s| s.bg(rgb(t.bg_card_hover)))
                            .border_1()
                            .border_color(rgb(t.border_subtle))
                            .text_size(px(10.5))
                            .text_color(rgb(t.accent_primary))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.navigate_to(
                                    NavigationTarget::GitCommit {
                                        project_path: p_hist.clone(),
                                        oid: None,
                                        branch_filter: None,
                                        file_filter: Some(rel_for_git_hist.clone()),
                                    },
                                    cx,
                                );
                            }))
                            .child("文件历史"),
                    )
                })
                .child(
                    div()
                        .font_family(t.font_mono)
                        .text_size(px(10.0))
                        .text_color(rgb(t.text_muted))
                        .child(SharedString::from(format!(
                            "{}{}",
                            format_file_size(tab.size_bytes),
                            if tab.line_count > 0 {
                                format!(" · {} 行", tab.line_count)
                            } else {
                                String::new()
                            }
                        ))),
                )
                .child(
                    div()
                        .id("tab-copy-rel")
                        .cursor_pointer()
                        .px(px(6.0))
                        .py(px(1.5))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(rgb(t.bg_card))
                        .hover(|s| s.bg(rgb(t.bg_card_hover)))
                        .border_1()
                        .border_color(rgb(t.border_subtle))
                        .text_size(px(10.0))
                        .text_color(rgb(t.text_secondary))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.copy_file_rel_path(&rel_copy, cx);
                        }))
                        .child("复制路径"),
                )
                .child(
                    div()
                        .id("tab-reveal-explorer")
                        .cursor_pointer()
                        .px(px(6.0))
                        .py(px(1.5))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(rgb(t.bg_card))
                        .hover(|s| s.bg(rgb(t.bg_card_hover)))
                        .border_1()
                        .border_color(rgb(t.border_subtle))
                        .text_size(px(10.0))
                        .text_color(rgb(t.text_secondary))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.reveal_file_in_explorer(&rel_reveal, cx);
                        }))
                        .child("定位文件"),
                ),
        )
        .into_any_element()
}

/// 渲染二进制文件的安全分流卡片
pub fn render_binary_fallback(
    tab: &OpenFileTab,
    app: &ProjectsMgrApp,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let abs_open = tab.abs_path.clone();
    let rel_reveal = tab.rel_path.clone();

    div()
        .flex_1()
        .min_h_0()
        .size_full()
        .p(px(24.0))
        .bg(rgb(t.bg_canvas))
        .child(
            div()
                .max_w(px(560.0))
                .p(px(18.0))
                .rounded(px(metrics::RADIUS_LG))
                .bg(rgb(t.bg_panel))
                .border_1()
                .border_color(rgb(t.border_subtle))
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
                        .text_size(px(metrics::FONT_MD))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(rgb(t.text_primary))
                        .child("二进制文件（已安全分流，不以文本展开）"),
                )
                .child(
                    div()
                        .text_size(px(metrics::FONT_SM))
                        .text_color(rgb(t.text_secondary))
                        .child(SharedString::from(format!(
                            "文件：{} ｜ 大小：{} ｜ 扩展名：{}",
                            tab.name,
                            format_file_size(tab.size_bytes),
                            tab.ext.as_deref().unwrap_or("无")
                        ))),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .pt(px(4.0))
                        .child(
                            div()
                                .id("binary-open-system")
                                .cursor_pointer()
                                .px(px(12.0))
                                .py(px(5.0))
                                .rounded(px(metrics::RADIUS_SM))
                                .bg(rgb(t.accent_primary))
                                .text_size(px(metrics::FONT_SM))
                                .text_color(rgb(t.text_on_accent))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.open_path_in_system_default(&abs_open, cx);
                                }))
                                .child("用系统默认程序打开"),
                        )
                        .child(
                            div()
                                .id("binary-reveal")
                                .cursor_pointer()
                                .px(px(12.0))
                                .py(px(5.0))
                                .rounded(px(metrics::RADIUS_SM))
                                .bg(rgb(t.bg_card))
                                .border_1()
                                .border_color(rgb(t.border_subtle))
                                .text_size(px(metrics::FONT_SM))
                                .text_color(rgb(t.text_primary))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.reveal_file_in_explorer(&rel_reveal, cx);
                                }))
                                .child("在资源管理器中定位"),
                        ),
                ),
        )
        .into_any_element()
}

/// 2.2.1 阶段纯文本预览（2.2.2 替换为语法高亮+查找+编辑视图）
pub fn render_plain_text_preview(
    tab: &OpenFileTab,
    app: &ProjectsMgrApp,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let abs_open = tab.abs_path.clone();
    let content = tab.text_content.as_deref().unwrap_or("");
    let preview_lines: Vec<String> = content.lines().take(2000).map(ToOwned::to_owned).collect();

    let mut body = div()
        .id("plain-text-preview-scroll")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .p(px(12.0))
        .bg(rgb(t.bg_canvas))
        .font_family(t.font_mono)
        .text_size(px(metrics::FONT_SM))
        .flex()
        .flex_col()
        .gap(px(2.0));

    for (idx, line) in preview_lines.into_iter().enumerate() {
        body = body.child(
            div()
                .flex()
                .items_start()
                .gap(px(10.0))
                .child(
                    div()
                        .w(px(42.0))
                        .flex_none()
                        .text_color(rgb(t.text_muted))
                        .child(SharedString::from(format!("{:>4}", idx + 1))),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_color(rgb(t.text_primary))
                        .child(SharedString::from(if line.is_empty() {
                            " ".to_string()
                        } else {
                            line
                        })),
                ),
        );
    }

    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .when(tab.truncated, |el| {
            el.child(
                div()
                    .w_full()
                    .px(px(12.0))
                    .py(px(6.0))
                    .bg(color_alpha(t.accent_amber, 0x1E))
                    .border_b_1()
                    .border_color(color_alpha(t.accent_amber, 0x55))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(metrics::FONT_XS))
                            .text_color(rgb(t.accent_amber))
                            .child(SharedString::from(format!(
                                "文件体积过大（{}），为防卡顿仅只读截断展示前 512 KB 内容。",
                                format_file_size(tab.size_bytes)
                            ))),
                    )
                    .child(
                        div()
                            .id("large-text-open-external")
                            .cursor_pointer()
                            .px(px(8.0))
                            .py(px(2.0))
                            .rounded(px(metrics::RADIUS_SM))
                            .bg(rgb(t.bg_panel))
                            .border_1()
                            .border_color(rgb(t.border_subtle))
                            .text_size(px(10.0))
                            .text_color(rgb(t.text_primary))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.open_path_in_system_default(&abs_open, cx);
                            }))
                            .child("外部程序打开"),
                    ),
            )
        })
        .child(body)
        .into_any_element()
}
