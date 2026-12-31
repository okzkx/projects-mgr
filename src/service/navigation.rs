//! 统一导航历史、命令面板（`Ctrl+Shift+P`）与跨专题聚合检索（`Ctrl+K`）纯 Rust 业务服务层。
//! 复用 `crate::navigation` 与 `crate::palette`，零框架耦合。

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::git::{HistoryFilter, build_commit_graph, get_commit_history, is_git_repo};
use crate::model::{SHORTCUT_REGISTRY, ThemeId};
use crate::navigation::{NavigationHistory, NavigationTarget};
use crate::palette::{
    PaletteAction, PaletteEntry, build_command_palette_entries, build_cross_topic_entries,
};
use crate::service::WorkspaceService;
use crate::service::files::get_or_build_file_index;
use crate::steps::{StepsWorkspaceData, parse_steps_workspace};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NavStateDto {
    pub can_back: bool,
    pub can_forward: bool,
    pub len: usize,
    pub current: Option<NavigationTarget>,
}

impl NavStateDto {
    pub fn from_history(hist: &NavigationHistory) -> Self {
        Self {
            can_back: hist.can_go_back(),
            can_forward: hist.can_go_forward(),
            len: hist.len(),
            current: hist.current().cloned(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NavMoveResultDto {
    pub target: Option<NavigationTarget>,
    pub state: NavStateDto,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaletteQueryReq {
    #[serde(default)]
    pub query: String,
    pub active_project: Option<String>,
}

/// 稳定的内部标签 JSON 动作契约（避免 serde 内部标签对标量新类型变体的序列化限制）
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PaletteActionDto {
    Navigate { target: NavigationTarget },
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
    SwitchTheme { theme_id: ThemeId },
    OpenQuickOpen,
    OpenContentSearch,
    ZoomIn,
    ZoomOut,
    ZoomReset,
}

impl From<PaletteAction> for PaletteActionDto {
    fn from(a: PaletteAction) -> Self {
        match a {
            PaletteAction::Navigate(target) => Self::Navigate { target },
            PaletteAction::ToggleSidebar => Self::ToggleSidebar,
            PaletteAction::ToggleChatDrawer => Self::ToggleChatDrawer,
            PaletteAction::ToggleSplitFiles => Self::ToggleSplitFiles,
            PaletteAction::RefreshAll => Self::RefreshAll,
            PaletteAction::FetchAll => Self::FetchAll,
            PaletteAction::PullAll => Self::PullAll,
            PaletteAction::PushAll => Self::PushAll,
            PaletteAction::OpenAddProject => Self::OpenAddProject,
            PaletteAction::OpenCloneRepo => Self::OpenCloneRepo,
            PaletteAction::OpenSettings => Self::OpenSettings,
            PaletteAction::OpenShortcuts => Self::OpenShortcuts,
            PaletteAction::SwitchTheme(theme_id) => Self::SwitchTheme { theme_id },
            PaletteAction::OpenQuickOpen => Self::OpenQuickOpen,
            PaletteAction::OpenContentSearch => Self::OpenContentSearch,
            PaletteAction::ZoomIn => Self::ZoomIn,
            PaletteAction::ZoomOut => Self::ZoomOut,
            PaletteAction::ZoomReset => Self::ZoomReset,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaletteEntryDto {
    pub category: String,
    pub title: String,
    pub subtitle: String,
    pub shortcut: Option<String>,
    pub action: PaletteActionDto,
}

impl From<PaletteEntry> for PaletteEntryDto {
    fn from(e: PaletteEntry) -> Self {
        Self {
            category: e.category,
            title: e.title,
            subtitle: e.subtitle,
            shortcut: e.shortcut.map(ToOwned::to_owned),
            action: e.action.into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShortcutEntryDto {
    pub id: String,
    pub binding: String,
    pub display_keys: String,
    pub label: String,
    pub category: String,
    pub embedded_safe: bool,
}

/// 同源导出全局快捷键注册表，并标明哪些键位在嵌入式宿主（`embedded_safe`）中可安全启用。
pub fn list_shortcuts() -> Vec<ShortcutEntryDto> {
    SHORTCUT_REGISTRY
        .iter()
        .map(|entry| {
            let embedded_safe = matches!(
                entry.id,
                "nav_back"
                    | "nav_forward"
                    | "cross_topic_search"
                    | "find_in_file"
                    | "save_file"
                    | "shortcuts_help"
            );
            ShortcutEntryDto {
                id: entry.id.to_string(),
                binding: entry.binding.to_string(),
                display_keys: entry.display_keys.to_string(),
                label: entry.label.to_string(),
                category: entry.category.to_string(),
                embedded_safe,
            }
        })
        .collect()
}

/// 查询 `Ctrl+Shift+P` 统一命令面板候选项。
pub fn palette_commands(svc: &WorkspaceService, req: &PaletteQueryReq) -> Vec<PaletteEntryDto> {
    let projects = svc.all_projects_cloned();
    build_command_palette_entries(&req.query, &projects, req.active_project.as_deref())
        .into_iter()
        .map(PaletteEntryDto::from)
        .collect()
}

/// 查询 `Ctrl+K` 跨专题聚合检索候选项（汇总全部监控项目、当前项目步骤/分段/修复/拓展、文件名索引与近 80 笔提交）。
pub fn palette_cross_search(
    svc: &WorkspaceService,
    req: &PaletteQueryReq,
) -> Vec<PaletteEntryDto> {
    let projects = svc.all_projects_cloned();
    let active_opt = req.active_project.as_deref().filter(|s| !s.trim().is_empty());

    let (steps_data, file_index, commit_rows) = if let Some(proj) = active_opt {
        let root = Path::new(proj);
        if root.is_dir() {
            let steps = parse_steps_workspace(root);
            let idx = get_or_build_file_index(root).ok();
            let rows = if is_git_repo(root) {
                let filter = HistoryFilter {
                    branch: None,
                    keyword: String::new(),
                    file_path: String::new(),
                    skip: 0,
                    limit: 80,
                };
                get_commit_history(root, &filter)
                    .map(|(commits, _)| build_commit_graph(commits, None))
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
            (steps, idx, rows)
        } else {
            (StepsWorkspaceData::default(), None, Vec::new())
        }
    } else {
        (StepsWorkspaceData::default(), None, Vec::new())
    };

    build_cross_topic_entries(
        &req.query,
        &projects,
        active_opt,
        &steps_data,
        file_index.as_ref(),
        &commit_rows,
    )
    .into_iter()
    .map(PaletteEntryDto::from)
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ActiveTopic;
    use std::path::PathBuf;
    use tempfile::tempdir;

    #[test]
    fn navigation_history_and_palette_services_work_end_to_end() {
        let tmp = tempdir().unwrap();
        let svc = WorkspaceService::new_in_dir(tmp.path().to_path_buf()).unwrap();
        let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let repo_str = repo.to_string_lossy().to_string();
        svc.add_project(&repo_str).unwrap();

        let s1 = svc.nav_push(NavigationTarget::ProjectTopic {
            project_path: repo_str.clone(),
            topic: ActiveTopic::Steps,
        });
        assert!(!s1.can_back);
        assert_eq!(s1.len, 1);

        let s2 = svc.nav_push(NavigationTarget::FileLocation {
            project_path: repo_str.clone(),
            rel_path: "src/lib.rs".to_string(),
            line: Some(1),
            open_in_split: false,
        });
        assert!(s2.can_back);
        assert!(!s2.can_forward);

        let back = svc.nav_back();
        assert!(matches!(
            back.target,
            Some(NavigationTarget::ProjectTopic {
                topic: ActiveTopic::Steps,
                ..
            })
        ));
        assert!(back.state.can_forward);

        let fwd = svc.nav_forward();
        assert!(matches!(
            fwd.target,
            Some(NavigationTarget::FileLocation { .. })
        ));

        let cmds = palette_commands(
            &svc,
            &PaletteQueryReq {
                query: String::new(),
                active_project: Some(repo_str.clone()),
            },
        );
        // 验证所有命令项（含 SwitchTheme / Navigate）均可稳定序列化为 JSON
        let serialized = serde_json::to_string(&cmds).unwrap();
        assert!(serialized.contains("switch_theme"));
        assert!(serialized.contains("overview"));

        let cross = palette_cross_search(
            &svc,
            &PaletteQueryReq {
                query: "8.4".to_string(),
                active_project: Some(repo_str),
            },
        );
        assert!(
            cross.iter().any(|c| c.category == "开发步骤"),
            "跨专题搜索应命中本仓 8.4 分段"
        );
    }
}
