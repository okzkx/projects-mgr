//! 统一命令面板（`Ctrl+Shift+P`）与全局跨专题聚合检索（`Ctrl+K`）纯 Rust 索引与排序引擎。

use serde::{Deserialize, Serialize};

use crate::files::{ProjectFileIndex, fuzzy_search_files};
use crate::git::GraphRowLayout;
use crate::model::{ActiveTopic, ProjectEntry, ThemeId, shortcut_hint};
use crate::navigation::NavigationTarget;
use crate::steps::{StepsSubTab, StepsWorkspaceData};

/// 悬浮面板模式
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaletteMode {
    #[default]
    Commands,
    CrossTopicSearch,
}

/// 面板条目执行意图
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PaletteAction {
    Navigate(NavigationTarget),
    ToggleSidebar,
    ToggleChatDrawer,
    ToggleSplitFiles,
    RefreshAll,
    FetchAll,
    PullAll,
    PushAll,
    OpenAddProject,
    OpenCloneRepo,
    OpenSettings,
    OpenShortcuts,
    SwitchTheme(ThemeId),
    OpenQuickOpen,
    OpenContentSearch,
    ZoomIn,
    ZoomOut,
    ZoomReset,
}

/// 命令面板 / 跨专题搜索单条候选项
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PaletteEntry {
    pub category: String,
    pub title: String,
    pub subtitle: String,
    pub shortcut: Option<&'static str>,
    pub action: PaletteAction,
}

pub fn fuzzy_score(query: &str, haystack: &str) -> Option<i32> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return Some(10);
    }
    let h = haystack.to_ascii_lowercase();
    if h == q {
        return Some(200);
    }
    if h.starts_with(&q) {
        return Some(150);
    }
    if let Some(pos) = h.find(&q) {
        return Some(120 - (pos.min(40) as i32));
    }
    let mut qi = q.chars().peekable();
    let mut matched = 0i32;
    for hc in h.chars() {
        if qi.peek() == Some(&hc) {
            qi.next();
            matched += 1;
        }
    }
    if qi.peek().is_none() {
        Some(40 + matched)
    } else {
        None
    }
}

/// 构建 `Ctrl+Shift+P` 命令面板候选项（按模糊相关度排序）
pub fn build_command_palette_entries(
    query: &str,
    projects: &[ProjectEntry],
    active_project: Option<&str>,
) -> Vec<PaletteEntry> {
    let mut raw: Vec<PaletteEntry> = Vec::new();

    if let Some(proj) = active_project {
        raw.push(PaletteEntry {
            category: "专题切换".to_string(),
            title: "切换到开发步骤专题".to_string(),
            subtitle: "查看当前项目路线图、施工计划与两大登记处".to_string(),
            shortcut: shortcut_hint("topic_steps"),
            action: PaletteAction::Navigate(NavigationTarget::ProjectTopic {
                project_path: proj.to_string(),
                topic: ActiveTopic::Steps,
            }),
        });
        raw.push(PaletteEntry {
            category: "专题切换".to_string(),
            title: "切换到 Git 管理专题".to_string(),
            subtitle: "查看本地变更、提交分支图、分支与 Merge Chain".to_string(),
            shortcut: shortcut_hint("topic_git"),
            action: PaletteAction::Navigate(NavigationTarget::ProjectTopic {
                project_path: proj.to_string(),
                topic: ActiveTopic::Git,
            }),
        });
        raw.push(PaletteEntry {
            category: "专题切换".to_string(),
            title: "切换到文件管理与预览专题".to_string(),
            subtitle: "浏览工程目录树、多格式预览与在线编辑".to_string(),
            shortcut: shortcut_hint("topic_files"),
            action: PaletteAction::Navigate(NavigationTarget::ProjectTopic {
                project_path: proj.to_string(),
                topic: ActiveTopic::Files,
            }),
        });
    }

    raw.push(PaletteEntry {
        category: "全局视图".to_string(),
        title: "打开全部项目总览指挥台".to_string(),
        subtitle: "一屏查看所有监控项目的 Git 与开发步骤状态".to_string(),
        shortcut: shortcut_hint("topic_overview"),
        action: PaletteAction::Navigate(NavigationTarget::Overview),
    });
    raw.push(PaletteEntry {
        category: "工作区".to_string(),
        title: "开关左右分屏对照模式".to_string(),
        subtitle: "左看步骤或 Git Diff、右看并编辑对应源码".to_string(),
        shortcut: None,
        action: PaletteAction::ToggleSplitFiles,
    });
    raw.push(PaletteEntry {
        category: "工作区".to_string(),
        title: "展开 / 收起左侧项目栏".to_string(),
        subtitle: "专注当前工作区阅读空间".to_string(),
        shortcut: shortcut_hint("toggle_sidebar"),
        action: PaletteAction::ToggleSidebar,
    });
    raw.push(PaletteEntry {
        category: "工作区".to_string(),
        title: "展开 / 收起右侧 AI 对话抽屉".to_string(),
        subtitle: "随时带上下文向 AI 助手提问并反向跳转代码与步骤".to_string(),
        shortcut: shortcut_hint("toggle_chat"),
        action: PaletteAction::ToggleChatDrawer,
    });
    raw.push(PaletteEntry {
        category: "检索".to_string(),
        title: "快速定位工程文件".to_string(),
        subtitle: "模糊匹配当前项目文件名或路径".to_string(),
        shortcut: shortcut_hint("quick_open"),
        action: PaletteAction::OpenQuickOpen,
    });
    raw.push(PaletteEntry {
        category: "检索".to_string(),
        title: "全工程内容全文搜索".to_string(),
        subtitle: "并发检索源码与文档关键词或正则".to_string(),
        shortcut: shortcut_hint("content_search"),
        action: PaletteAction::OpenContentSearch,
    });
    raw.push(PaletteEntry {
        category: "同步与监控".to_string(),
        title: "刷新全部监控项目状态".to_string(),
        subtitle: "重新并发探测所有项目的 Git 与步骤摘要".to_string(),
        shortcut: shortcut_hint("refresh_all"),
        action: PaletteAction::RefreshAll,
    });
    raw.push(PaletteEntry {
        category: "同步与监控".to_string(),
        title: "一键全量 Git Fetch".to_string(),
        subtitle: "并发拉取全部监控仓库的远端更新（绝不自动改写本地分支）".to_string(),
        shortcut: None,
        action: PaletteAction::FetchAll,
    });
    raw.push(PaletteEntry {
        category: "同步与监控".to_string(),
        title: "一键全量 Git Pull".to_string(),
        subtitle: "并发拉取全部监控仓库当前分支的远端更新（无远端或已是最新自动跳过）".to_string(),
        shortcut: None,
        action: PaletteAction::PullAll,
    });
    raw.push(PaletteEntry {
        category: "同步与监控".to_string(),
        title: "一键全量 Git Push".to_string(),
        subtitle: "并发安全推送全部监控仓库中有待推提交的本地分支（绝不 --force）".to_string(),
        shortcut: None,
        action: PaletteAction::PushAll,
    });
    raw.push(PaletteEntry {
        category: "项目管理".to_string(),
        title: "添加本地项目".to_string(),
        subtitle: "输入或选择本地工程文件夹路径加入监控".to_string(),
        shortcut: None,
        action: PaletteAction::OpenAddProject,
    });
    raw.push(PaletteEntry {
        category: "项目管理".to_string(),
        title: "克隆 Git 远程仓库".to_string(),
        subtitle: "从 HTTPS / SSH 仓库地址克隆到本地目录并自动加入监控".to_string(),
        shortcut: None,
        action: PaletteAction::OpenCloneRepo,
    });
    raw.push(PaletteEntry {
        category: "设置与 AI".to_string(),
        title: "打开统一设置面板（外观、平台、模型与技能）".to_string(),
        subtitle: "集中调节主题、原生缩放、工作台与平台设置、模型 API、.agents 技能与共享缓存"
            .to_string(),
        shortcut: shortcut_hint("open_settings"),
        action: PaletteAction::OpenSettings,
    });
    raw.push(PaletteEntry {
        category: "视图与缩放".to_string(),
        title: "放大桌面界面缩放（+10%）".to_string(),
        subtitle: "通过原生 WebView 缩放放大工作台界面（最高 150%）".to_string(),
        shortcut: shortcut_hint("zoom_in"),
        action: PaletteAction::ZoomIn,
    });
    raw.push(PaletteEntry {
        category: "视图与缩放".to_string(),
        title: "缩小桌面界面缩放（-10%）".to_string(),
        subtitle: "通过原生 WebView 缩放缩小工作台界面（最低 80%）".to_string(),
        shortcut: shortcut_hint("zoom_out"),
        action: PaletteAction::ZoomOut,
    });
    raw.push(PaletteEntry {
        category: "视图与缩放".to_string(),
        title: "重置桌面界面缩放到 100%".to_string(),
        subtitle: "恢复默认 100% 原生缩放比例".to_string(),
        shortcut: shortcut_hint("zoom_reset"),
        action: PaletteAction::ZoomReset,
    });
    raw.push(PaletteEntry {
        category: "帮助与系统".to_string(),
        title: "查看全局快捷键速查表".to_string(),
        subtitle: "展示全部全局键盘流快捷键".to_string(),
        shortcut: shortcut_hint("shortcuts_help"),
        action: PaletteAction::OpenShortcuts,
    });
    for &tid in ThemeId::all_presets() {
        raw.push(PaletteEntry {
            category: "外观主题".to_string(),
            title: format!("切换主题：{}", tid.short_label()),
            subtitle: "即时无闪烁切换工作台配色并记住选择".to_string(),
            shortcut: None,
            action: PaletteAction::SwitchTheme(tid),
        });
    }

    for proj in projects {
        raw.push(PaletteEntry {
            category: "切换项目".to_string(),
            title: format!("切换项目：{}", proj.name),
            subtitle: proj.path.clone(),
            shortcut: None,
            action: PaletteAction::Navigate(NavigationTarget::ProjectTopic {
                project_path: proj.path.clone(),
                topic: ActiveTopic::Steps,
            }),
        });
    }

    let mut scored: Vec<(i32, usize, PaletteEntry)> = raw
        .into_iter()
        .enumerate()
        .filter_map(|(idx, entry)| {
            let text = format!("{} {} {}", entry.category, entry.title, entry.subtitle);
            fuzzy_score(query, &text).map(|sc| (sc, idx, entry))
        })
        .collect();

    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    scored.into_iter().take(36).map(|(_, _, e)| e).collect()
}

/// 构建 `Ctrl+K` 跨专题聚合检索结果（同时覆盖项目、步骤/分段/待修复/拓展、工程文件、Git 提交）
pub fn build_cross_topic_entries(
    query: &str,
    projects: &[ProjectEntry],
    active_project: Option<&str>,
    steps: &StepsWorkspaceData,
    file_index: Option<&ProjectFileIndex>,
    commits: &[GraphRowLayout],
) -> Vec<PaletteEntry> {
    let mut results: Vec<PaletteEntry> = Vec::new();
    let q = query.trim();

    let mut proj_hits: Vec<(i32, PaletteEntry)> = projects
        .iter()
        .filter_map(|p| {
            let hay = format!("{} {}", p.name, p.path);
            fuzzy_score(q, &hay).map(|sc| {
                (
                    sc,
                    PaletteEntry {
                        category: "项目".to_string(),
                        title: p.name.clone(),
                        subtitle: p.path.clone(),
                        shortcut: None,
                        action: PaletteAction::Navigate(NavigationTarget::ProjectTopic {
                            project_path: p.path.clone(),
                            topic: ActiveTopic::Steps,
                        }),
                    },
                )
            })
        })
        .collect();
    proj_hits.sort_by_key(|a| std::cmp::Reverse(a.0));
    results.extend(proj_hits.into_iter().take(6).map(|(_, e)| e));

    let Some(proj_path) = active_project else {
        return results;
    };

    if steps.has_steps_dir {
        let mut step_hits: Vec<(i32, PaletteEntry)> = Vec::new();
        for step in &steps.steps {
            let hay = format!("步骤 {} {} {}", step.id, step.title, step.summary);
            if let Some(sc) = fuzzy_score(q, &hay) {
                step_hits.push((
                    sc + 5,
                    PaletteEntry {
                        category: "开发步骤".to_string(),
                        title: format!("步骤 {}：{}", step.id, step.title),
                        subtitle: step.summary.clone(),
                        shortcut: None,
                        action: PaletteAction::Navigate(NavigationTarget::StepSegment {
                            project_path: proj_path.to_string(),
                            step_id: step.id,
                            segment_id: None,
                            highlight_task: None,
                        }),
                    },
                ));
            }
            for seg in &step.segments {
                let seg_hay = format!("{} {} {}", seg.id, seg.title, seg.summary);
                if let Some(sc) = fuzzy_score(q, &seg_hay) {
                    step_hits.push((
                        sc,
                        PaletteEntry {
                            category: "开发步骤".to_string(),
                            title: format!("分段 {} {}", seg.id, seg.title),
                            subtitle: seg.summary.clone(),
                            shortcut: None,
                            action: PaletteAction::Navigate(NavigationTarget::StepSegment {
                                project_path: proj_path.to_string(),
                                step_id: step.id,
                                segment_id: Some(seg.id.clone()),
                                highlight_task: None,
                            }),
                        },
                    ));
                }
            }
        }
        for fix in &steps.fixes {
            let hay = format!("{} {} {}", fix.id, fix.category, fix.title_and_symptom);
            if let Some(sc) = fuzzy_score(q, &hay) {
                step_hits.push((
                    sc,
                    PaletteEntry {
                        category: "待修复".to_string(),
                        title: format!("{} {}", fix.id, fix.title_and_symptom),
                        subtitle: format!("{} · {}", fix.priority, fix.status.label_cn()),
                        shortcut: None,
                        action: PaletteAction::Navigate(NavigationTarget::StepRegistry {
                            project_path: proj_path.to_string(),
                            sub_tab: StepsSubTab::Fixes,
                        }),
                    },
                ));
            }
        }
        for ext in &steps.extensions {
            let hay = format!("#{} {} {}", ext.id, ext.group, ext.title);
            if let Some(sc) = fuzzy_score(q, &hay) {
                step_hits.push((
                    sc,
                    PaletteEntry {
                        category: "外置拓展".to_string(),
                        title: format!("#{} {}", ext.id, ext.title),
                        subtitle: ext.group.clone(),
                        shortcut: None,
                        action: PaletteAction::Navigate(NavigationTarget::StepRegistry {
                            project_path: proj_path.to_string(),
                            sub_tab: StepsSubTab::Extensions,
                        }),
                    },
                ));
            }
        }
        step_hits.sort_by_key(|a| std::cmp::Reverse(a.0));
        results.extend(step_hits.into_iter().take(12).map(|(_, e)| e));
    }

    if let Some(index) = file_index {
        let matches = fuzzy_search_files(index.entries(), q, 10);
        for m in matches {
            results.push(PaletteEntry {
                category: "工程文件".to_string(),
                title: m.file_name.clone(),
                subtitle: m.rel_path.clone(),
                shortcut: None,
                action: PaletteAction::Navigate(NavigationTarget::FileLocation {
                    project_path: proj_path.to_string(),
                    rel_path: m.rel_path,
                    line: None,
                    open_in_split: false,
                }),
            });
        }
    }

    let mut commit_hits: Vec<(i32, PaletteEntry)> = commits
        .iter()
        .filter_map(|row| {
            let hay = format!(
                "{} {} {}",
                row.commit.short_hash, row.commit.subject, row.commit.author_name
            );
            fuzzy_score(q, &hay).map(|sc| {
                (
                    sc,
                    PaletteEntry {
                        category: "Git 提交".to_string(),
                        title: format!("{} {}", row.commit.short_hash, row.commit.subject),
                        subtitle: format!("{} · {}", row.commit.author_name, row.commit.rel_date),
                        shortcut: None,
                        action: PaletteAction::Navigate(NavigationTarget::GitCommit {
                            project_path: proj_path.to_string(),
                            oid: Some(row.commit.hash.clone()),
                            branch_filter: None,
                            file_filter: None,
                        }),
                    },
                )
            })
        })
        .collect();
    commit_hits.sort_by_key(|a| std::cmp::Reverse(a.0));
    results.extend(commit_hits.into_iter().take(10).map(|(_, e)| e));

    results.truncate(40);
    results
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::steps::{ExtensionEntry, SegmentNode, StepNode, StepStatus};

    fn make_entry(path: &str, name: &str) -> ProjectEntry {
        ProjectEntry {
            path: path.to_string(),
            name: name.to_string(),
            pinned: false,
            added_at: 0,
            last_opened: 0,
            note: None,
        }
    }

    #[test]
    fn command_palette_ranks_fuzzy_matches_and_switches_projects() {
        let projects = vec![make_entry(r"D:\Workspace\projects-mgr", "projects-mgr")];
        let entries = build_command_palette_entries("fetch", &projects, Some(&projects[0].path));
        assert!(!entries.is_empty());
        assert_eq!(entries[0].action, PaletteAction::FetchAll);

        let proj_entries =
            build_command_palette_entries("projects-mgr", &projects, Some(&projects[0].path));
        assert!(proj_entries.iter().any(|e| e.category == "切换项目"));
    }

    #[test]
    fn cross_topic_search_aggregates_projects_steps_and_extensions() {
        let projects = vec![make_entry(r"D:\Workspace\projects-mgr", "projects-mgr")];
        let steps = StepsWorkspaceData {
            has_steps_dir: true,
            steps: vec![StepNode {
                id: 5,
                title: "三大专题有机联动".to_string(),
                milestone: Some("M5".to_string()),
                dir_name: "5-联动".to_string(),
                readme_rel_path: None,
                status: StepStatus::InProgress,
                status_label: "施工中".to_string(),
                summary: "命令面板".to_string(),
                updated_at: None,
                plan_md: String::new(),
                result_md: String::new(),
                segments: vec![SegmentNode {
                    id: "5.3".to_string(),
                    step_id: 5,
                    title: "全部项目总览与统一命令面板".to_string(),
                    dir_name: "5.3-总览".to_string(),
                    readme_rel_path: None,
                    status: StepStatus::InProgress,
                    status_label: "施工中".to_string(),
                    summary: "全局总览".to_string(),
                    result_summary: String::new(),
                    plan_md: String::new(),
                    result_md: String::new(),
                    explicit_plan_doc: None,
                    tasks: Vec::new(),
                    docs: Vec::new(),
                }],
                docs: Vec::new(),
            }],
            extensions: vec![ExtensionEntry {
                id: 2,
                title: "内置轻量集成终端面板".to_string(),
                group: "工作流与生态拓展".to_string(),
                status: "暂无计划".to_string(),
                relations: String::new(),
                bullets: Vec::new(),
                ref_ids: Vec::new(),
            }],
            ..Default::default()
        };

        let results =
            build_cross_topic_entries("面板", &projects, Some(&projects[0].path), &steps, None, &[]);
        assert!(results.iter().any(|r| r.category == "开发步骤"));
        assert!(results.iter().any(|r| r.category == "外置拓展"));
    }
}
