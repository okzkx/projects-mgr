//! 米黄色设置中心浮层：涵盖「大模型 CLI 与 API 配置（6.1）」与「.agents 技能管理中心（6.2）」双标签页。

use gpui::{AnyElement, Context, FontWeight, SharedString, div, prelude::*, px, rgb};

use crate::ai::{AiProfile, AiProviderKind};
use crate::ui::app_view::ProjectsMgrApp;
use crate::ui::skills_center::render_skills_center_tab;
use crate::ui::theme::{ThemeId, ThemePalette, badge_pill, color_alpha, metrics};

/// 设置中心二级页签
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsTab {
    #[default]
    AiProviders,
    SkillsCenter,
}

pub fn render_settings_modal(
    app: &ProjectsMgrApp,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let active_tab = app.settings_tab;

    let body: AnyElement = match active_tab {
        SettingsTab::AiProviders => render_ai_providers_tab(app, cx),
        SettingsTab::SkillsCenter => render_skills_center_tab(app, cx),
    };

    div()
        .id("settings-modal-backdrop")
        .absolute()
        .inset_0()
        .bg(color_alpha(t.bg_modal_backdrop, 0x58))
        .flex()
        .items_center()
        .justify_center()
        .on_click(cx.listener(|this, _, _, cx| {
            this.close_settings_modal(cx);
        }))
        .child(
            div()
                .id("settings-modal-card")
                .w(px(780.0))
                .max_w(px(860.0))
                .h(px(620.0))
                .max_h(px(680.0))
                .rounded(px(metrics::RADIUS_LG))
                .bg(rgb(t.bg_panel))
                .border_1()
                .border_color(rgb(t.border_strong))
                .shadow_lg()
                .flex()
                .flex_col()
                .on_click(|_, _, cx| cx.stop_propagation())
                // 顶部栏
                .child(
                    div()
                        .w_full()
                        .h(px(44.0))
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
                                .gap(px(10.0))
                                .child(
                                    div()
                                        .text_size(px(metrics::FONT_MD))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(t.text_primary))
                                        .child("工作台设置"),
                                )
                                .child(tab_pill(
                                    "settings-tab-ai",
                                    "大模型 CLI 与 API",
                                    active_tab == SettingsTab::AiProviders,
                                    t,
                                    cx.listener(|this, _, _, cx| {
                                        this.set_settings_tab(SettingsTab::AiProviders, cx);
                                    }),
                                ))
                                .child(tab_pill(
                                    "settings-tab-skills",
                                    ".agents 技能中心",
                                    active_tab == SettingsTab::SkillsCenter,
                                    t,
                                    cx.listener(|this, _, _, cx| {
                                        this.set_settings_tab(SettingsTab::SkillsCenter, cx);
                                    }),
                                )),
                        )
                        .child({
                            let mut right_bar = div().flex().items_center().gap(px(5.0));
                            for &tid in ThemeId::all_presets() {
                                let is_cur = app.theme.id == tid;
                                right_bar = right_bar.child(
                                    div()
                                        .id(SharedString::from(format!(
                                            "settings-theme-{:?}",
                                            tid
                                        )))
                                        .cursor_pointer()
                                        .px(px(7.0))
                                        .py(px(2.5))
                                        .rounded(px(metrics::RADIUS_SM))
                                        .bg(if is_cur {
                                            rgb(t.bg_card_active)
                                        } else {
                                            rgb(t.bg_card)
                                        })
                                        .hover(|s| s.bg(rgb(t.bg_card_hover)))
                                        .border_1()
                                        .border_color(if is_cur {
                                            rgb(t.accent_primary)
                                        } else {
                                            rgb(t.border_subtle)
                                        })
                                        .text_size(px(10.5))
                                        .font_weight(if is_cur {
                                            FontWeight::SEMIBOLD
                                        } else {
                                            FontWeight::NORMAL
                                        })
                                        .text_color(if is_cur {
                                            rgb(t.accent_primary)
                                        } else {
                                            rgb(t.text_secondary)
                                        })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.set_theme(tid, cx);
                                        }))
                                        .child(tid.short_label()),
                                );
                            }
                            right_bar.child(
                                div()
                                    .id("settings-modal-close")
                                    .cursor_pointer()
                                    .px(px(9.0))
                                    .py(px(3.0))
                                    .rounded(px(metrics::RADIUS_SM))
                                    .bg(rgb(t.bg_card))
                                    .hover(|s| s.bg(rgb(t.bg_card_hover)))
                                    .border_1()
                                    .border_color(rgb(t.border_subtle))
                                    .text_size(px(metrics::FONT_XS))
                                    .text_color(rgb(t.text_secondary))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.close_settings_modal(cx);
                                    }))
                                    .child("关闭"),
                            )
                        }),
                )
                .child(body),
        )
        .into_any_element()
}

fn render_ai_providers_tab(
    app: &ProjectsMgrApp,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let cfg = app.ai_config.config();
    let default_cli_id = cfg.default_cli_profile_id.as_deref();
    let default_api_id = cfg.default_api_profile_id.as_deref();

    let mut scroll = div()
        .id("settings-ai-scroll")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .p(px(14.0))
        .bg(rgb(t.bg_canvas))
        .flex()
        .flex_col()
        .gap(px(14.0));

    // 1. 本机 CLI 自动探测结果
    let mut cli_grid = div().flex().flex_wrap().gap(px(8.0));
    for cli in &app.detected_clis {
        cli_grid = cli_grid.child(
            div()
                .px(px(10.0))
                .py(px(6.0))
                .rounded(px(metrics::RADIUS_MD))
                .bg(rgb(t.bg_panel))
                .border_1()
                .border_color(if cli.available {
                    color_alpha(t.accent_emerald, 0x66)
                } else {
                    color_alpha(t.border_subtle, 0xFF)
                })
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
                                .text_size(px(metrics::FONT_XS))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(t.text_primary))
                                .child(SharedString::from(cli.display_name.clone())),
                        )
                        .child(badge_pill(
                            if cli.available { "已安装" } else { "未检测到" },
                            if cli.available {
                                t.accent_emerald
                            } else {
                                t.text_muted
                            },
                        )),
                )
                .when_some(cli.resolved_path.as_ref(), |el, path| {
                    el.child(
                        div()
                            .max_w(px(290.0))
                            .font_family(t.font_mono)
                            .text_size(px(10.0))
                            .text_color(rgb(t.text_muted))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .child(SharedString::from(path.clone())),
                    )
                }),
        );
    }

    scroll = scroll.child(
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(metrics::FONT_SM))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(t.text_primary))
                            .child("本机大模型 CLI 探测"),
                    )
                    .child(
                        div()
                            .id("settings-rescan-clis")
                            .cursor_pointer()
                            .px(px(8.0))
                            .py(px(2.5))
                            .rounded(px(metrics::RADIUS_SM))
                            .bg(rgb(t.bg_card))
                            .hover(|s| s.bg(rgb(t.bg_card_hover)))
                            .border_1()
                            .border_color(rgb(t.border_subtle))
                            .text_size(px(11.0))
                            .text_color(rgb(t.accent_primary))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.refresh_local_cli_detection(cx);
                            }))
                            .child("重新探测本机 CLI"),
                    ),
            )
            .child(cli_grid),
    );

    // 2. 已配置的 Profile 列表
    let mut prof_col = div().w_full().flex().flex_col().gap(px(6.0)).child(
        div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_size(px(metrics::FONT_SM))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(t.text_primary))
                    .child(SharedString::from(format!(
                        "已保存模型配置（{}）",
                        cfg.profiles.len()
                    ))),
            )
            .child(
                div()
                    .text_size(px(10.5))
                    .text_color(rgb(t.text_muted))
                    .child("仅保存非敏感元数据至应用数据目录，严禁明文写入 API Key"),
            ),
    );

    for (idx, prof) in cfg.profiles.iter().enumerate() {
        let is_default = default_cli_id == Some(prof.id.as_str())
            || default_api_id == Some(prof.id.as_str());
        let probe_status = app.profile_probe_results.get(&prof.id).cloned();
        prof_col = prof_col.child(render_profile_row(
            prof,
            idx,
            is_default,
            probe_status,
            t,
            cx,
        ));
    }
    scroll = scroll.child(prof_col);

    // 3. 新增 Profile 表单
    let cur_kind = app.settings_new_kind;
    let kinds = [
        AiProviderKind::LocalCli,
        AiProviderKind::OpenAiCompat,
        AiProviderKind::Anthropic,
    ];
    let mut kind_row = div().flex().items_center().gap(px(5.0));
    for (i, k) in kinds.into_iter().enumerate() {
        kind_row = kind_row.child(tab_pill(
            ("settings-new-kind", i),
            k.label_cn(),
            cur_kind == k,
            t,
            cx.listener(move |this, _, _, cx| {
                this.settings_set_new_kind(k, cx);
            }),
        ));
    }

    scroll = scroll.child(
        div()
            .w_full()
            .p(px(12.0))
            .rounded(px(metrics::RADIUS_MD))
            .bg(rgb(t.bg_panel))
            .border_1()
            .border_color(rgb(t.border_subtle))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(metrics::FONT_SM))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(t.text_primary))
                            .child("新增自定义 CLI 或 HTTP API 配置"),
                    )
                    .child(kind_row),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(div().flex_1().child(app.settings_name_input.clone()))
                    .child(div().flex_1().child(app.settings_endpoint_input.clone())),
            )
            .when(cur_kind.is_http(), |el| {
                el.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(div().flex_1().child(app.settings_model_input.clone()))
                        .child(div().flex_1().child(app.settings_secret_input.clone())),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(tab_pill(
                            "settings-secret-mode-env",
                            "引用环境变量名",
                            !app.settings_secret_use_dpapi,
                            t,
                            cx.listener(|this, _, _, cx| {
                                this.settings_set_secret_use_dpapi(false, cx);
                            }),
                        ))
                        .child(tab_pill(
                            "settings-secret-mode-dpapi",
                            "Windows DPAPI 本机加密保存",
                            app.settings_secret_use_dpapi,
                            t,
                            cx.listener(|this, _, _, cx| {
                                this.settings_set_secret_use_dpapi(true, cx);
                            }),
                        )),
                )
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(rgb(t.text_muted))
                            .child(if cur_kind.is_http() {
                                if app.settings_secret_use_dpapi {
                                    "直接粘贴 API Key，将通过 Windows DPAPI 加密存入 secrets.dat（绝不入仓）"
                                } else {
                                    "填写环境变量名（例如 OPENAI_API_KEY），运行时动态读取"
                                }
                            } else {
                                "第二栏填写 CLI 命令或绝对路径（默认自动追加 {prompt} 参数模板）"
                            }),
                    )
                    .child(
                        div()
                            .id("settings-save-new-profile")
                            .cursor_pointer()
                            .px(px(12.0))
                            .py(px(4.5))
                            .rounded(px(metrics::RADIUS_SM))
                            .bg(rgb(t.accent_primary))
                            .text_size(px(metrics::FONT_XS))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(t.text_on_accent))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.settings_add_profile(cx);
                            }))
                            .child("+ 保存配置"),
                    ),
            ),
    );

    scroll.into_any_element()
}

fn render_profile_row(
    prof: &AiProfile,
    idx: usize,
    is_default: bool,
    probe_status: Option<String>,
    t: ThemePalette,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let id_default = prof.id.clone();
    let id_probe = prof.id.clone();
    let id_remove = prof.id.clone();
    let kind_color = match prof.kind {
        AiProviderKind::LocalCli => t.accent_violet,
        AiProviderKind::OpenAiCompat => t.accent_primary,
        AiProviderKind::Anthropic => t.accent_amber,
    };
    let subtitle = if prof.kind == AiProviderKind::LocalCli {
        format!("命令：{}", prof.cli_command)
    } else {
        format!(
            "{} · 模型 {} · {}",
            prof.base_url,
            prof.model,
            prof.secret_ref.label_cn()
        )
    };

    div()
        .w_full()
        .px(px(10.0))
        .py(px(8.0))
        .rounded(px(metrics::RADIUS_MD))
        .bg(rgb(t.bg_panel))
        .border_1()
        .border_color(if is_default {
            rgb(t.accent_primary)
        } else {
            rgb(t.border_subtle)
        })
        .flex()
        .items_center()
        .justify_between()
        .gap(px(10.0))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(3.0))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(6.0))
                        .child(badge_pill(prof.kind.label_cn(), kind_color))
                        .child(
                            div()
                                .text_size(px(metrics::FONT_SM))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(t.text_primary))
                                .child(SharedString::from(prof.name.clone())),
                        )
                        .when(is_default, |el| {
                            el.child(badge_pill("默认", t.accent_emerald))
                        })
                        .when_some(probe_status, |el, msg| {
                            el.child(badge_pill(msg, t.accent_primary))
                        }),
                )
                .child(
                    div()
                        .font_family(t.font_mono)
                        .text_size(px(11.0))
                        .text_color(rgb(t.text_muted))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .child(SharedString::from(subtitle)),
                ),
        )
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(5.0))
                .when(!is_default, |el| {
                    el.child(
                        div()
                            .id(("prof-set-default", idx))
                            .cursor_pointer()
                            .px(px(7.0))
                            .py(px(2.5))
                            .rounded(px(metrics::RADIUS_SM))
                            .bg(rgb(t.bg_card))
                            .hover(|s| s.bg(rgb(t.bg_card_hover)))
                            .border_1()
                            .border_color(rgb(t.border_subtle))
                            .text_size(px(11.0))
                            .text_color(rgb(t.accent_primary))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.settings_set_default_profile(&id_default, cx);
                            }))
                            .child("设为默认"),
                    )
                })
                .child(
                    div()
                        .id(("prof-test-conn", idx))
                        .cursor_pointer()
                        .px(px(7.0))
                        .py(px(2.5))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(rgb(t.bg_card))
                        .hover(|s| s.bg(rgb(t.bg_card_hover)))
                        .border_1()
                        .border_color(rgb(t.border_subtle))
                        .text_size(px(11.0))
                        .text_color(rgb(t.accent_emerald))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.settings_test_profile_connectivity(&id_probe, cx);
                        }))
                        .child("测试连通性"),
                )
                .child(
                    div()
                        .id(("prof-remove", idx))
                        .cursor_pointer()
                        .px(px(7.0))
                        .py(px(2.5))
                        .rounded(px(metrics::RADIUS_SM))
                        .bg(rgb(t.bg_card))
                        .hover(|s| s.bg(rgb(t.bg_card_hover)))
                        .border_1()
                        .border_color(rgb(t.border_subtle))
                        .text_size(px(11.0))
                        .text_color(rgb(t.accent_rose))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.settings_remove_profile(&id_remove, cx);
                        }))
                        .child("删除"),
                ),
        )
        .into_any_element()
}

fn tab_pill(
    id: impl Into<gpui::ElementId>,
    label: &'static str,
    active: bool,
    t: ThemePalette,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .cursor_pointer()
        .px(px(8.0))
        .py(px(3.0))
        .rounded(px(metrics::RADIUS_SM))
        .bg(if active {
            rgb(t.bg_card_active)
        } else {
            rgb(t.bg_card)
        })
        .hover(|s| s.bg(rgb(t.bg_card_hover)))
        .border_1()
        .border_color(if active {
            rgb(t.accent_primary)
        } else {
            rgb(t.border_subtle)
        })
        .text_size(px(11.0))
        .font_weight(if active {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::NORMAL
        })
        .text_color(if active {
            rgb(t.accent_primary)
        } else {
            rgb(t.text_secondary)
        })
        .on_click(on_click)
        .child(label)
        .into_any_element()
}
