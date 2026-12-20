//! 右侧可折叠 Zed Assistant 风格上下文 AI 对话抽屉（6.4.1 / 6.4.2 / 6.4.3）。

use gpui::{AnyElement, Context, FontWeight, SharedString, div, prelude::*, px, rgb};

use crate::ai::{AiReplyLinkKind, ChatContextKind, ChatRole, extract_ai_reply_links};
use crate::ui::app_view::ProjectsMgrApp;
use crate::ui::preview::render_markdown_document;
use crate::ui::theme::{ThemePalette, badge_pill, color_alpha, metrics};

pub const DEFAULT_CHAT_DRAWER_WIDTH: f32 = 360.0;
pub const MIN_CHAT_DRAWER_WIDTH: f32 = 280.0;
pub const MAX_CHAT_DRAWER_WIDTH: f32 = 620.0;

pub fn clamp_chat_drawer_width(width: f32) -> f32 {
    width.clamp(MIN_CHAT_DRAWER_WIDTH, MAX_CHAT_DRAWER_WIDTH)
}

pub fn render_ai_chat_drawer(
    app: &ProjectsMgrApp,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let width = clamp_chat_drawer_width(app.chat_drawer_width);

    let profiles = &app.ai_config.config().profiles;
    let active_profile_name = app
        .active_chat_profile()
        .map(|p| p.name.clone())
        .unwrap_or_else(|| "未配置模型".to_string());

    let project_name = app
        .active_project_entry()
        .map(|e| e.name.clone())
        .unwrap_or_else(|| "未选项目".to_string());

    // 顶部栏：标题、当前模型切换、新建/清空/收起
    let header = div()
        .w_full()
        .flex_none()
        .px(px(10.0))
        .py(px(7.0))
        .bg(rgb(t.bg_sidebar))
        .border_b_1()
        .border_color(rgb(t.border_subtle))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(
            div()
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
                                .text_size(px(metrics::FONT_SM))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(t.text_primary))
                                .child("AI 助手"),
                        )
                        .child(badge_pill(project_name, t.accent_violet)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .child(small_btn(
                            "chat-new-session",
                            "新对话",
                            t,
                            cx.listener(|this, _, _, cx| this.chat_new_session(cx)),
                        ))
                        .child(small_btn(
                            "chat-clear-session",
                            "清空",
                            t,
                            cx.listener(|this, _, _, cx| this.chat_clear_active_session(cx)),
                        ))
                        .child(small_btn(
                            "chat-collapse-btn",
                            "收起",
                            t,
                            cx.listener(|this, _, _, cx| this.toggle_chat_drawer(cx)),
                        )),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(6.0))
                .child(
                    div()
                        .id("chat-cycle-profile")
                        .cursor_pointer()
                        .px(px(7.0))
                        .py(px(2.0))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(rgb(t.bg_panel))
                        .hover(|s| s.bg(rgb(t.bg_card_hover)))
                        .border_1()
                        .border_color(rgb(t.border_subtle))
                        .text_size(px(11.0))
                        .text_color(rgb(t.text_secondary))
                        .on_click(cx.listener(|this, _, _, cx| {
                            if this.ai_config.config().profiles.is_empty() {
                                this.open_settings_modal(
                                    crate::ui::settings_modal::SettingsTab::AiProviders,
                                    cx,
                                );
                            } else {
                                this.chat_cycle_profile(cx);
                            }
                        }))
                        .child(SharedString::from(if profiles.is_empty() {
                            "配置模型 →".to_string()
                        } else {
                            format!("模型：{active_profile_name} ▾")
                        })),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(rgb(t.text_muted))
                        .child(SharedString::from(format!(
                            "会话 {}",
                            app.chat_store.sessions.len()
                        ))),
                ),
        );

    // 历史会话快捷条（当本项目有多个会话时展示）
    let session_bar = if app.chat_store.sessions.len() > 1 {
        let active_id = app.chat_store.active_session_id.as_deref();
        let mut row = div()
            .w_full()
            .flex_none()
            .px(px(8.0))
            .py(px(4.0))
            .bg(rgb(t.bg_canvas))
            .border_b_1()
            .border_color(rgb(t.border_subtle))
            .flex()
            .items_center()
            .gap(px(4.0))
            .overflow_hidden();
        for (idx, sess) in app.chat_store.sessions.iter().take(4).enumerate() {
            let is_active = active_id == Some(sess.id.as_str());
            let sid = sess.id.clone();
            let title_short: String = sess.title.chars().take(12).collect();
            row = row.child(
                div()
                    .id(("chat-sess-pill", idx))
                    .cursor_pointer()
                    .px(px(6.0))
                    .py(px(2.0))
                    .rounded(px(metrics::RADIUS_SM))
                    .bg(if is_active {
                        rgb(t.bg_card_active)
                    } else {
                        rgb(t.bg_panel)
                    })
                    .border_1()
                    .border_color(if is_active {
                        rgb(t.accent_primary)
                    } else {
                        rgb(t.border_subtle)
                    })
                    .text_size(px(10.5))
                    .text_color(if is_active {
                        rgb(t.text_primary)
                    } else {
                        rgb(t.text_muted)
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.chat_select_session(sid.clone(), cx);
                    }))
                    .child(SharedString::from(title_short)),
            );
        }
        Some(row)
    } else {
        None
    };

    // 消息流区
    let mut messages_scroll = div()
        .id("ai-chat-messages-scroll")
        .flex_1()
        .min_h_0()
        .w_full()
        .overflow_y_scroll()
        .p(px(10.0))
        .flex()
        .flex_col()
        .gap(px(10.0));

    let messages = app
        .chat_store
        .active_session()
        .map(|s| s.messages.as_slice())
        .unwrap_or(&[]);

    if messages.is_empty() && !app.chat_streaming {
        messages_scroll = messages_scroll.child(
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
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(t.text_primary))
                        .child("上下文项目 AI 助手已就绪"),
                )
                .child(
                    div()
                        .text_size(px(metrics::FONT_XS))
                        .text_color(rgb(t.text_secondary))
                        .child("你可以直接提问，或在文件、Git、开发步骤三大专题里点击「+ AI」把源码、Diff、施工计划或待修复条目挂为上下文胶囊；本项目的对话记录独立保存在应用数据目录，绝不污染项目仓库。"),
                ),
        );
    } else {
        for (idx, msg) in messages.iter().enumerate() {
            let is_user = msg.role == ChatRole::User;
            let mut bubble = div()
                .w_full()
                .p(px(9.0))
                .rounded(px(metrics::RADIUS_MD))
                .bg(if is_user {
                    color_alpha(t.accent_primary, 0x16)
                } else {
                    color_alpha(t.bg_card, 0xFF)
                })
                .border_1()
                .border_color(if is_user {
                    color_alpha(t.accent_primary, 0x45)
                } else {
                    color_alpha(t.border_subtle, 0xFF)
                })
                .flex()
                .flex_col()
                .gap(px(5.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(10.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if is_user {
                                    rgb(t.accent_primary)
                                } else {
                                    rgb(t.accent_violet)
                                })
                                .child(if is_user { "你" } else { "AI 助手" }),
                        )
                        .child(
                            div()
                                .text_size(px(10.0))
                                .text_color(rgb(t.text_muted))
                                .child(SharedString::from(msg.timestamp.clone())),
                        ),
                );

            if !msg.context_labels.is_empty() {
                let mut ctx_row = div().flex().flex_wrap().gap(px(4.0));
                for lbl in &msg.context_labels {
                    ctx_row = ctx_row.child(badge_pill(lbl.clone(), t.accent_amber));
                }
                bubble = bubble.child(ctx_row);
            }

            if is_user {
                bubble = bubble.child(
                    div()
                        .text_size(px(metrics::FONT_SM))
                        .text_color(rgb(t.text_primary))
                        .child(SharedString::from(msg.text.clone())),
                );
            } else {
                let proj_root = app
                    .selected_project
                    .as_deref()
                    .map(std::path::Path::new)
                    .unwrap_or_else(|| std::path::Path::new("."));
                bubble = bubble.child(render_markdown_document(
                    &msg.text,
                    proj_root,
                    "",
                    t,
                    false,
                    cx,
                    |this, code, cx| this.copy_code_snippet(code, cx),
                    |_, _, _| {},
                ));
                if let Some(proj_str) = app.selected_project.as_deref() {
                    let known_commits: Vec<String> = app
                        .git_state
                        .history_rows
                        .iter()
                        .map(|r| r.commit.hash.clone())
                        .collect();
                    let links = extract_ai_reply_links(
                        &msg.text,
                        std::path::Path::new(proj_str),
                        &known_commits,
                        Some(&app.steps_state.data),
                    );
                    if !links.is_empty() {
                        let mut chips_row = div()
                            .pt(px(4.0))
                            .border_t_1()
                            .border_color(rgb(t.border_subtle))
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(5.0))
                            .child(
                                div()
                                    .text_size(px(10.0))
                                    .text_color(rgb(t.text_muted))
                                    .child("快速直达："),
                            );
                        for (link_idx, link) in links.into_iter().enumerate() {
                            let accent = match link.kind {
                                AiReplyLinkKind::File => t.accent_primary,
                                AiReplyLinkKind::Commit => t.accent_emerald,
                                AiReplyLinkKind::Step => t.accent_violet,
                            };
                            let nav_target = link.target;
                            let chip_text = format!("{} {} →", link.kind.short_tag(), link.label);
                            chips_row = chips_row.child(
                                div()
                                    .id(("chat-reply-link", idx * 100 + link_idx))
                                    .cursor_pointer()
                                    .px(px(6.0))
                                    .py(px(1.5))
                                    .rounded(px(metrics::RADIUS_SM))
                                    .bg(color_alpha(accent, 0x18))
                                    .hover(|s| s.bg(color_alpha(accent, 0x30)))
                                    .border_1()
                                    .border_color(color_alpha(accent, 0x55))
                                    .font_family(t.font_mono)
                                    .text_size(px(10.5))
                                    .text_color(rgb(accent))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.navigate_to(nav_target.clone(), cx);
                                    }))
                                    .child(SharedString::from(chip_text)),
                            );
                        }
                        bubble = bubble.child(chips_row);
                    }
                }
            }

            messages_scroll = messages_scroll.child(bubble);
        }

        if app.chat_streaming {
            let live_text = if app.chat_stream_buffer.is_empty() {
                "正在思考并流式生成回答...".to_string()
            } else {
                app.chat_stream_buffer.clone()
            };
            let proj_root = app
                .selected_project
                .as_deref()
                .map(std::path::Path::new)
                .unwrap_or_else(|| std::path::Path::new("."));
            messages_scroll = messages_scroll.child(
                div()
                    .w_full()
                    .p(px(9.0))
                    .rounded(px(metrics::RADIUS_MD))
                    .bg(rgb(t.bg_card))
                    .border_1()
                    .border_color(rgb(t.accent_amber))
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .child(badge_pill("正在流式回答...", t.accent_amber))
                    .child(render_markdown_document(
                        &live_text,
                        proj_root,
                        "",
                        t,
                        false,
                        cx,
                        |this, code, cx| this.copy_code_snippet(code, cx),
                        |_, _, _| {},
                    )),
            );
        }
    }

    // 上下文胶囊条（6.4.2 挂入的文件/Diff/步骤/修复）
    let chips_bar = if !app.chat_context_chips.is_empty() {
        let mut wrap = div()
            .w_full()
            .flex_none()
            .px(px(8.0))
            .pt(px(6.0))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(5.0));
        for (idx, chip) in app.chat_context_chips.iter().enumerate() {
            let tag_color = match chip.kind {
                ChatContextKind::File | ChatContextKind::CodeSelection => t.accent_primary,
                ChatContextKind::GitDiff | ChatContextKind::GitCommit => t.accent_emerald,
                ChatContextKind::StepSegment | ChatContextKind::FixItem => t.accent_violet,
            };
            let remove_id = chip.id.clone();
            let approx = if chip.char_count >= 1000 {
                format!("{:.1}k字", chip.char_count as f32 / 1000.0)
            } else {
                format!("{}字", chip.char_count)
            };
            wrap = wrap.child(
                div()
                    .px(px(6.0))
                    .py(px(2.5))
                    .rounded(px(metrics::RADIUS_SM))
                    .bg(color_alpha(tag_color, 0x1A))
                    .border_1()
                    .border_color(color_alpha(tag_color, 0x55))
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .text_size(px(10.5))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(tag_color))
                            .child(chip.kind.short_tag()),
                    )
                    .child(
                        div()
                            .text_color(rgb(t.text_primary))
                            .child(SharedString::from(chip.label.clone())),
                    )
                    .child(
                        div()
                            .text_color(rgb(t.text_muted))
                            .child(SharedString::from(if chip.truncated {
                                format!("{approx}·已截断")
                            } else {
                                approx
                            })),
                    )
                    .child(
                        div()
                            .id(("chat-chip-remove", idx))
                            .cursor_pointer()
                            .px(px(2.0))
                            .text_color(rgb(t.text_muted))
                            .hover(|s| s.text_color(rgb(t.accent_rose)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.chat_remove_context_chip(&remove_id, cx);
                            }))
                            .child("×"),
                    ),
            );
        }
        Some(wrap)
    } else {
        None
    };

    // 底部输入与发送/停止栏
    let composer = div()
        .w_full()
        .flex_none()
        .bg(rgb(t.bg_sidebar))
        .border_t_1()
        .border_color(rgb(t.border_subtle))
        .flex()
        .flex_col()
        .when_some(chips_bar, |el, bar| el.child(bar))
        .child(
            div()
                .p(px(8.0))
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(div().flex_1().min_w_0().child(app.chat_input.clone()))
                .child(if app.chat_streaming {
                    div()
                        .id("chat-stop-btn")
                        .cursor_pointer()
                        .flex_none()
                        .px(px(10.0))
                        .py(px(5.0))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(rgb(t.accent_rose))
                        .text_size(px(metrics::FONT_XS))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(t.text_on_accent))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.chat_stop_streaming(cx);
                        }))
                        .child("停止生成")
                } else {
                    div()
                        .id("chat-send-btn")
                        .cursor_pointer()
                        .flex_none()
                        .px(px(10.0))
                        .py(px(5.0))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(rgb(t.accent_primary))
                        .hover(|s| s.bg(color_alpha(t.accent_primary, 0xE6)))
                        .text_size(px(metrics::FONT_XS))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(t.text_on_accent))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.chat_send_message(cx);
                        }))
                        .child("发送")
                }),
        );

    div()
        .w(px(width))
        .flex_none()
        .h_full()
        .min_h_0()
        .bg(rgb(t.bg_panel))
        .border_l_1()
        .border_color(rgb(t.border_subtle))
        .flex()
        .flex_col()
        .child(header)
        .when_some(session_bar, |el, bar| el.child(bar))
        .child(messages_scroll)
        .child(composer)
        .into_any_element()
}

fn small_btn(
    id: &'static str,
    label: &'static str,
    t: ThemePalette,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .cursor_pointer()
        .px(px(6.0))
        .py(px(2.0))
        .rounded(px(metrics::RADIUS_SM))
        .bg(rgb(t.bg_panel))
        .hover(|s| s.bg(rgb(t.bg_card_hover)))
        .border_1()
        .border_color(rgb(t.border_subtle))
        .text_size(px(10.5))
        .text_color(rgb(t.text_secondary))
        .on_click(on_click)
        .child(label)
        .into_any_element()
}
