//! 米黄色「.agents 技能管理中心」面板与可复用的前置 Skill 体检引导弹窗（6.2.3）。

use gpui::{AnyElement, Context, FontWeight, SharedString, div, prelude::*, px, rgb};

use crate::skills::{
    CoreSkillEntry, CoreSkillStatus, SkillPreflightResult, SkillScope, SkillUpdatePreview,
    find_latest_backup,
};
use crate::ui::app_view::ProjectsMgrApp;
use crate::ui::git_pane::render_diff_viewer;
use crate::ui::theme::{ThemePalette, badge_pill, color_alpha, metrics};

/// 触发 6.3 工作流前因 Skill 缺失被温和挂起的待继续动作。
#[derive(Debug, Clone)]
pub enum PendingAiWorkflowAction {
    StepInit {
        normalize_existing: bool,
    },
    StepWork {
        target_id: String,
        title: String,
    },
    StepFinish {
        target_id: String,
        title: String,
    },
    StepDesign {
        ext_id: String,
        title: String,
        summary: String,
    },
    GitAutoCommit {
        push_after: bool,
    },
}

/// 前置 Skill 体检弹窗状态。
#[derive(Debug, Clone)]
pub struct PendingSkillPreflight {
    pub preflight: SkillPreflightResult,
    pub install_scope: SkillScope,
    pub action: PendingAiWorkflowAction,
}

/// 渲染设置弹窗内的「.agents 技能管理中心」主体。
pub fn render_skills_center_tab(
    app: &ProjectsMgrApp,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let scope = app.skills_scope;
    let has_project = app.selected_project.is_some();
    let report = app.skills_report.as_ref();

    let (ready, missing, updatable, customized, custom) = report
        .map(|r| {
            (
                r.summary.ready_count,
                r.summary.missing_count,
                r.summary.updatable_count,
                r.summary.customized_count,
                r.summary.custom_count,
            )
        })
        .unwrap_or((0, 0, 0, 0, 0));

    let root_path_text = report
        .map(|r| r.root_dir.to_string_lossy().to_string())
        .unwrap_or_else(|| "未检测到可用作用域路径".to_string());

    let mut content = div()
        .id("skills-center-scroll")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .p(px(14.0))
        .flex()
        .flex_col()
        .gap(px(10.0));

    // 顶部作用域切换与全局操作栏
    content = content.child(
        div()
            .p(px(10.0))
            .rounded(px(metrics::RADIUS_MD))
            .bg(rgb(t.bg_canvas))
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
                    .gap(px(8.0))
                    .flex_wrap()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(scope_pill(
                                "skills-scope-user",
                                "用户全局 ~/.agents/skills",
                                scope == SkillScope::UserGlobal,
                                true,
                                t,
                                cx.listener(|this, _, _, cx| {
                                    this.skills_set_scope(SkillScope::UserGlobal, cx);
                                }),
                            ))
                            .child(scope_pill(
                                "skills-scope-project",
                                "当前项目 .agents/skills",
                                scope == SkillScope::ProjectLocal,
                                has_project,
                                t,
                                cx.listener(|this, _, _, cx| {
                                    this.skills_set_scope(SkillScope::ProjectLocal, cx);
                                }),
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .when(missing > 0, |el| {
                                el.child(action_btn(
                                    "skills-install-all-missing",
                                    format!("一键补齐缺失 ({missing})"),
                                    t.accent_primary,
                                    true,
                                    t,
                                    cx.listener(|this, _, _, cx| {
                                        this.skills_install_all_missing(cx);
                                    }),
                                ))
                            })
                            .child(action_btn(
                                "skills-toggle-create",
                                if app.skill_create_open {
                                    "收起新建"
                                } else {
                                    "新建 Skill"
                                }
                                .to_string(),
                                t.text_primary,
                                false,
                                t,
                                cx.listener(|this, _, _, cx| {
                                    this.skills_toggle_create_form(cx);
                                }),
                            ))
                            .child(action_btn(
                                "skills-toggle-import",
                                if app.skill_import_open {
                                    "收起导入"
                                } else {
                                    "本地导入"
                                }
                                .to_string(),
                                t.text_primary,
                                false,
                                t,
                                cx.listener(|this, _, _, cx| {
                                    this.skills_toggle_import_form(cx);
                                }),
                            ))
                            .child(action_btn(
                                "skills-rescan",
                                "重新检测".to_string(),
                                t.text_secondary,
                                false,
                                t,
                                cx.listener(|this, _, _, cx| {
                                    this.refresh_skills_report(cx);
                                }),
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .flex_wrap()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(badge_pill(format!("已就绪 {ready}"), t.accent_emerald))
                            .child(badge_pill(format!("缺失 {missing}"), t.accent_rose))
                            .child(badge_pill(format!("可更新 {updatable}"), t.accent_primary))
                            .child(badge_pill(
                                format!("本地已自定义 {customized}"),
                                t.accent_amber,
                            ))
                            .child(badge_pill(format!("其他自定义 {custom}"), t.text_muted)),
                    )
                    .child(
                        div()
                            .text_size(px(metrics::FONT_XS))
                            .font_family(t.font_mono)
                            .text_color(rgb(t.text_muted))
                            .child(SharedString::from(root_path_text)),
                    ),
            ),
    );

    // 可折叠「新建自定义 Skill」表单
    if app.skill_create_open {
        content = content.child(render_create_skill_form(app, cx));
    }

    // 可折叠「从本地目录导入 Skill」表单
    if app.skill_import_open {
        content = content.child(render_import_skill_form(app, cx));
    }

    // 更新前逐行 Diff 预览卡片（必须展示 Diff 后由用户点确认，绝不静默覆盖）
    if let Some(preview) = app.skill_diff_preview.as_ref() {
        content = content.child(render_skill_diff_preview_card(app, preview, cx));
    }

    // 核心工作流 Skill 列表
    if let Some(rep) = report {
        content = content.child(
            div()
                .text_size(px(metrics::FONT_SM))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(t.text_primary))
                .child("核心工作流 Skill（6 项内置标准清单）"),
        );

        let data_dir = app.store.data_dir();
        let mut list = div().flex().flex_col().gap(px(6.0));
        for entry in &rep.core_skills {
            let has_backup = find_latest_backup(&entry.name, data_dir).is_some();
            list = list.child(render_core_skill_card(entry, has_backup, t, cx));
        }
        content = content.child(list);

        // 其他自定义 Skill 汇总
        content = content.child(
            div()
                .mt(px(4.0))
                .text_size(px(metrics::FONT_SM))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(t.text_primary))
                .child(format!("目录内其他自定义 Skill（{}）", rep.custom_skills.len())),
        );

        if rep.custom_skills.is_empty() {
            content = content.child(
                div()
                    .p(px(10.0))
                    .rounded(px(metrics::RADIUS_MD))
                    .bg(rgb(t.bg_canvas))
                    .border_1()
                    .border_color(rgb(t.border_subtle))
                    .text_size(px(metrics::FONT_SM))
                    .text_color(rgb(t.text_muted))
                    .child("当前作用域下暂无其他自定义 Skill，可通过上方「新建 Skill」或「本地导入」添加。"),
            );
        } else {
            let mut custom_box = div().flex().flex_col().gap(px(5.0));
            for item in &rep.custom_skills {
                let open_path = item.skill_md_path.clone();
                let item_id = format!("custom-skill-open-{}", item.name);
                custom_box = custom_box.child(
                    div()
                        .p(px(8.0))
                        .rounded(px(metrics::RADIUS_MD))
                        .bg(rgb(t.bg_canvas))
                        .border_1()
                        .border_color(rgb(t.border_subtle))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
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
                                                .font_family(t.font_mono)
                                                .text_color(rgb(t.text_primary))
                                                .child(SharedString::from(item.name.clone())),
                                        )
                                        .child(badge_pill(
                                            format!("{} 文件", item.files.len()),
                                            t.text_muted,
                                        ))
                                        .when_some(item.parse_warning.as_ref(), |el, warn| {
                                            el.child(badge_pill(
                                                format!("提示: {warn}"),
                                                t.accent_amber,
                                            ))
                                        }),
                                )
                                .child(
                                    div()
                                        .text_size(px(metrics::FONT_XS))
                                        .text_color(rgb(t.text_secondary))
                                        .child(SharedString::from(item.description.clone())),
                                ),
                        )
                        .child(action_btn(
                            item_id,
                            "查看 SKILL.md".to_string(),
                            t.text_secondary,
                            false,
                            t,
                            cx.listener(move |this, _, _, cx| {
                                this.skills_open_skill_md(&open_path, cx);
                            }),
                        )),
                );
            }
            content = content.child(custom_box);
        }
    }

    content.into_any_element()
}

fn render_core_skill_card(
    entry: &CoreSkillEntry,
    has_backup: bool,
    t: ThemePalette,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let status_color = match entry.status {
        CoreSkillStatus::Ready => t.accent_emerald,
        CoreSkillStatus::Missing => t.accent_rose,
        CoreSkillStatus::Updatable => t.accent_primary,
        CoreSkillStatus::LocallyCustomized => t.accent_amber,
    };

    let skill_name_install = entry.name.clone();
    let skill_name_diff = entry.name.clone();
    let skill_name_rollback = entry.name.clone();
    let skill_md_path = entry.skill_md_path.clone();

    let mut actions = div().flex().items_center().gap(px(6.0)).flex_none();

    match entry.status {
        CoreSkillStatus::Missing => {
            actions = actions.child(action_btn(
                format!("skill-install-{}", entry.name),
                "安装添加".to_string(),
                t.accent_primary,
                true,
                t,
                cx.listener(move |this, _, _, cx| {
                    this.skills_install_one(&skill_name_install, cx);
                }),
            ));
        }
        CoreSkillStatus::Updatable | CoreSkillStatus::LocallyCustomized => {
            actions = actions.child(action_btn(
                format!("skill-diff-{}", entry.name),
                "查看 Diff 更新".to_string(),
                if entry.status == CoreSkillStatus::Updatable {
                    t.accent_primary
                } else {
                    t.accent_amber
                },
                entry.status == CoreSkillStatus::Updatable,
                t,
                cx.listener(move |this, _, _, cx| {
                    this.skills_preview_update(&skill_name_diff, cx);
                }),
            ));
        }
        CoreSkillStatus::Ready => {}
    }

    if has_backup {
        actions = actions.child(action_btn(
            format!("skill-rollback-{}", entry.name),
            "回滚最近备份".to_string(),
            t.accent_amber,
            false,
            t,
            cx.listener(move |this, _, _, cx| {
                this.skills_rollback_one(&skill_name_rollback, cx);
            }),
        ));
    }

    if entry.status != CoreSkillStatus::Missing {
        actions = actions.child(action_btn(
            format!("skill-open-{}", entry.name),
            "查看 SKILL.md".to_string(),
            t.text_secondary,
            false,
            t,
            cx.listener(move |this, _, _, cx| {
                this.skills_open_skill_md(&skill_md_path, cx);
            }),
        ));
    }

    div()
        .p(px(10.0))
        .rounded(px(metrics::RADIUS_MD))
        .bg(rgb(t.bg_card))
        .border_1()
        .border_color(rgb(t.border_subtle))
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
                        .items_center()
                        .gap(px(6.0))
                        .flex_wrap()
                        .child(
                            div()
                                .text_size(px(metrics::FONT_SM))
                                .font_weight(FontWeight::SEMIBOLD)
                                .font_family(t.font_mono)
                                .text_color(rgb(t.text_primary))
                                .child(SharedString::from(entry.name.clone())),
                        )
                        .child(badge_pill(entry.trigger_hint.clone(), t.accent_violet))
                        .child(badge_pill(
                            format!("v{}", entry.bundled_version),
                            t.text_muted,
                        ))
                        .child(badge_pill(entry.status.label(), status_color))
                        .when(!entry.local_files.is_empty(), |el| {
                            el.child(badge_pill(
                                format!("{} 文件", entry.local_files.len()),
                                t.text_muted,
                            ))
                        }),
                )
                .child(
                    div()
                        .text_size(px(metrics::FONT_XS))
                        .text_color(rgb(t.text_secondary))
                        .child(SharedString::from(entry.summary_cn.clone())),
                ),
        )
        .child(actions)
        .into_any_element()
}

fn render_skill_diff_preview_card(
    app: &ProjectsMgrApp,
    preview: &SkillUpdatePreview,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    let selected_idx = app
        .skill_diff_selected_file
        .min(preview.files.len().saturating_sub(1));
    let active_file = preview.files.get(selected_idx);
    let skill_name_confirm = preview.skill_name.clone();

    let mut file_pills = div().flex().items_center().gap(px(6.0)).flex_wrap();
    for (idx, file) in preview.files.iter().enumerate() {
        let active = idx == selected_idx;
        let label = format!("{} ({})", file.rel_path, file.change_kind.label());
        file_pills = file_pills.child(
            div()
                .id(SharedString::from(format!("skill-diff-file-{idx}")))
                .px(px(8.0))
                .py(px(3.0))
                .rounded(px(metrics::RADIUS_SM))
                .cursor_pointer()
                .bg(if active {
                    rgb(t.bg_card_active)
                } else {
                    rgb(t.bg_canvas)
                })
                .border_1()
                .border_color(if active {
                    rgb(t.accent_primary)
                } else {
                    rgb(t.border_subtle)
                })
                .text_size(px(metrics::FONT_XS))
                .font_family(t.font_mono)
                .text_color(rgb(t.text_primary))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.skill_diff_selected_file = idx;
                    cx.notify();
                }))
                .child(SharedString::from(label)),
        );
    }

    let diff_body = active_file.map(|f| {
        div()
            .w_full()
            .h(px(220.0))
            .rounded(px(metrics::RADIUS_SM))
            .border_1()
            .border_color(rgb(t.border_subtle))
            .overflow_hidden()
            .child(render_diff_viewer(
                Some(&f.parsed_diff),
                false,
                app.skill_diff_mode,
                false,
                t,
                "skill-update-diff",
                cx,
                |this, mode, cx| {
                    this.skill_diff_mode = mode;
                    cx.notify();
                },
                |_, _| {},
                |_, _, _, _| {},
            ))
    });

    div()
        .p(px(12.0))
        .rounded(px(metrics::RADIUS_MD))
        .bg(rgb(t.bg_canvas))
        .border_1()
        .border_color(rgb(if preview.local_is_customized {
            t.accent_amber
        } else {
            t.accent_primary
        }))
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_size(px(metrics::FONT_SM))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(t.text_primary))
                                .child(SharedString::from(format!(
                                    "更新前 Diff 预览：{} -> v{}",
                                    preview.skill_name, preview.bundled_version
                                ))),
                        )
                        .child(badge_pill(
                            format!(
                                "+{} / -{}",
                                preview.total_additions, preview.total_deletions
                            ),
                            t.accent_primary,
                        )),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(action_btn(
                            "skill-confirm-update",
                            "确认备份并更新".to_string(),
                            t.accent_primary,
                            true,
                            t,
                            cx.listener(move |this, _, _, cx| {
                                this.skills_confirm_update(&skill_name_confirm, cx);
                            }),
                        ))
                        .child(action_btn(
                            "skill-cancel-diff",
                            "取消".to_string(),
                            t.text_secondary,
                            false,
                            t,
                            cx.listener(|this, _, _, cx| {
                                this.skill_diff_preview = None;
                                cx.notify();
                            }),
                        )),
                ),
        )
        .when(preview.local_is_customized, |el| {
            el.child(
                div()
                    .px(px(8.0))
                    .py(px(5.0))
                    .rounded(px(metrics::RADIUS_SM))
                    .bg(color_alpha(t.accent_amber, 0x22))
                    .text_size(px(metrics::FONT_XS))
                    .text_color(rgb(t.accent_amber))
                    .child("注意：该 Skill 包含本地自定义改动。点「确认备份并更新」前会自动把整个旧目录备份到应用独立数据目录，可随时一键回滚。"),
            )
        })
        .child(file_pills)
        .when_some(diff_body, |el, body| el.child(body))
        .into_any_element()
}

fn render_create_skill_form(
    app: &ProjectsMgrApp,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    div()
        .p(px(10.0))
        .rounded(px(metrics::RADIUS_MD))
        .bg(rgb(t.bg_canvas))
        .border_1()
        .border_color(rgb(t.border_strong))
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            div()
                .text_size(px(metrics::FONT_SM))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(t.text_primary))
                .child(SharedString::from(format!(
                    "新建自定义 Skill（写入 {}）",
                    app.skills_scope.short_label()
                ))),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(div().w(px(200.0)).child(app.skill_create_name_input.clone()))
                .child(div().flex_1().child(app.skill_create_summary_input.clone())),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(div().flex_1().child(app.skill_create_trigger_input.clone()))
                .child(action_btn(
                    "skill-submit-create",
                    "生成 SKILL.md".to_string(),
                    t.accent_primary,
                    true,
                    t,
                    cx.listener(|this, _, _, cx| {
                        this.skills_submit_create_custom(cx);
                    }),
                )),
        )
        .into_any_element()
}

fn render_import_skill_form(
    app: &ProjectsMgrApp,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let t = app.theme;
    div()
        .p(px(10.0))
        .rounded(px(metrics::RADIUS_MD))
        .bg(rgb(t.bg_canvas))
        .border_1()
        .border_color(rgb(t.border_strong))
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            div()
                .text_size(px(metrics::FONT_SM))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(t.text_primary))
                .child("从本地文件夹导入 Skill（目录需含 SKILL.md，绝不覆盖同名技能）"),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(div().flex_1().child(app.skill_import_path_input.clone()))
                .child(div().w(px(180.0)).child(app.skill_import_name_input.clone()))
                .child(action_btn(
                    "skill-submit-import",
                    "安全导入".to_string(),
                    t.accent_primary,
                    true,
                    t,
                    cx.listener(|this, _, _, cx| {
                        this.skills_submit_import_folder(cx);
                    }),
                )),
        )
        .into_any_element()
}

/// 供 6.3 各 AI 工作流入口复用的温和前置 Skill 体检引导弹窗。
pub fn render_skill_preflight_modal(
    app: &ProjectsMgrApp,
    cx: &mut Context<ProjectsMgrApp>,
) -> AnyElement {
    let Some(pending) = app.pending_skill_preflight.as_ref() else {
        return div().into_any_element();
    };
    let t = app.theme;
    let skill_name = pending.preflight.skill_name.clone();
    let trigger = pending.preflight.trigger_hint.clone();
    let summary = pending.preflight.summary_cn.clone();
    let scope = pending.install_scope;
    let has_project = app.selected_project.is_some();

    div()
        .id("skill-preflight-backdrop")
        .absolute()
        .inset_0()
        .bg(color_alpha(t.bg_modal_backdrop, 0x66))
        .flex()
        .items_center()
        .justify_center()
        .on_click(cx.listener(|this, _, _, cx| {
            this.cancel_skill_preflight(cx);
        }))
        .child(
            div()
                .id("skill-preflight-card")
                .w(px(500.0))
                .rounded(px(metrics::RADIUS_LG))
                .bg(rgb(t.bg_panel))
                .border_1()
                .border_color(rgb(t.border_strong))
                .shadow_lg()
                .p(px(18.0))
                .flex()
                .flex_col()
                .gap(px(12.0))
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(badge_pill("前置技能体检", t.accent_amber))
                        .child(
                            div()
                                .text_size(px(metrics::FONT_MD))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(t.text_primary))
                                .child(SharedString::from(format!(
                                    "尚未安装核心技能「{skill_name}」"
                                ))),
                        ),
                )
                .child(
                    div()
                        .text_size(px(metrics::FONT_SM))
                        .text_color(rgb(t.text_secondary))
                        .child(SharedString::from(format!(
                            "当前操作需要配套技能 {trigger}（{summary}），但用户全局与当前项目的 .agents/skills 中均未找到。是否立即从内置标准清单补齐并继续？"
                        ))),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_size(px(metrics::FONT_XS))
                                .text_color(rgb(t.text_muted))
                                .child("安装位置："),
                        )
                        .child(scope_pill(
                            "preflight-scope-user",
                            "用户全局（推荐）",
                            scope == SkillScope::UserGlobal,
                            true,
                            t,
                            cx.listener(|this, _, _, cx| {
                                if let Some(p) = this.pending_skill_preflight.as_mut() {
                                    p.install_scope = SkillScope::UserGlobal;
                                    cx.notify();
                                }
                            }),
                        ))
                        .child(scope_pill(
                            "preflight-scope-project",
                            "仅当前项目",
                            scope == SkillScope::ProjectLocal,
                            has_project,
                            t,
                            cx.listener(|this, _, _, cx| {
                                if let Some(p) = this.pending_skill_preflight.as_mut() {
                                    p.install_scope = SkillScope::ProjectLocal;
                                    cx.notify();
                                }
                            }),
                        )),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(8.0))
                        .child(action_btn(
                            "preflight-cancel",
                            "取消".to_string(),
                            t.text_secondary,
                            false,
                            t,
                            cx.listener(|this, _, _, cx| {
                                this.cancel_skill_preflight(cx);
                            }),
                        ))
                        .child(action_btn(
                            "preflight-open-center",
                            "打开技能中心".to_string(),
                            t.text_primary,
                            false,
                            t,
                            cx.listener(|this, _, _, cx| {
                                this.cancel_skill_preflight(cx);
                                this.open_skills_center(cx);
                            }),
                        ))
                        .child(action_btn(
                            "preflight-install-continue",
                            "一键补齐并继续".to_string(),
                            t.accent_primary,
                            true,
                            t,
                            cx.listener(|this, _, _, cx| {
                                this.confirm_skill_preflight_and_continue(cx);
                            }),
                        )),
                ),
        )
        .into_any_element()
}

fn scope_pill(
    id: &'static str,
    label: &'static str,
    active: bool,
    enabled: bool,
    t: ThemePalette,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let el = div()
        .id(id)
        .px(px(10.0))
        .py(px(4.0))
        .rounded(px(metrics::RADIUS_SM))
        .border_1()
        .border_color(if active {
            rgb(t.accent_primary)
        } else {
            rgb(t.border_subtle)
        })
        .bg(if active {
            rgb(t.bg_card_active)
        } else {
            rgb(t.bg_panel)
        })
        .text_size(px(metrics::FONT_XS))
        .font_weight(if active {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::NORMAL
        })
        .text_color(if !enabled {
            rgb(t.text_muted)
        } else if active {
            rgb(t.accent_primary)
        } else {
            rgb(t.text_secondary)
        });

    if enabled {
        el.cursor_pointer().on_click(on_click).child(label).into_any_element()
    } else {
        el.child(label).into_any_element()
    }
}

fn action_btn(
    id: impl Into<SharedString>,
    label: String,
    accent: u32,
    filled: bool,
    t: ThemePalette,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    div()
        .id(id.into())
        .px(px(9.0))
        .py(px(4.0))
        .rounded(px(metrics::RADIUS_SM))
        .cursor_pointer()
        .bg(if filled {
            rgb(accent)
        } else {
            rgb(t.bg_panel)
        })
        .border_1()
        .border_color(if filled {
            rgb(accent)
        } else {
            rgb(t.border_strong)
        })
        .text_size(px(metrics::FONT_XS))
        .font_weight(if filled {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        })
        .text_color(if filled {
            rgb(t.text_on_accent)
        } else {
            rgb(accent)
        })
        .hover(move |s| {
            if filled {
                s.bg(color_alpha(accent, 0xE6))
            } else {
                s.bg(rgb(t.bg_card_hover))
            }
        })
        .on_click(on_click)
        .child(SharedString::from(label))
        .into_any_element()
}
