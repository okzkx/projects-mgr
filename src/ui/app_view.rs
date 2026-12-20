//! 主工作台根视图 ProjectsMgrApp：协调默认米黄色主题、公共桌面组件（IME 输入框/虚拟列表/拖拽分割线/Toast/确认弹窗）、多项目监控与防抖监听。

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui::{
    App, ClipboardItem, Context, Entity, FocusHandle, Focusable, KeyBinding, MouseButton,
    MouseMoveEvent, MouseUpEvent, Window, WindowBounds, actions, div, prelude::*, rgb,
};

use crate::ai::{
    AiCancelToken, AiConfigStore, AiProfile, AiProviderKind, AiRunRequest, AiStreamEvent,
    AiTaskKind, AiTaskRecord, AiTaskStatus, ChatContextChip, ChatContextKind, ChatMessage,
    ChatRole, ConnectivityResult, DetectedCli, ProjectChatStore, SecretRef, SecretStore,
    attach_context_chip_dedup, build_auto_commit_prompt, build_commit_message_prompt,
    build_diff_explain_prompt, build_step_design_prompt, build_step_finish_prompt,
    build_step_init_prompt, build_step_work_prompt, collect_step_init_clues, compose_chat_prompt,
    detect_local_clis, load_project_chat_store, load_task_history, new_cancel_token,
    parse_generated_commit_message, run_ai_request_streaming, save_project_chat_store,
    save_task_history, test_profile_connectivity,
};
use crate::cli::CliOptions;
use crate::files::{
    ContentSearchError, ContentSearchOptions, ContentSearchResult, FilePreviewKind,
    GitFileBadgeMap, ProjectFileIndex, SaveOutcome, assert_inside_root, collect_git_badge_map,
    create_workspace_entry, load_file_for_preview, open_with_system_default,
    rename_workspace_entry, reveal_in_explorer, save_file_with_mtime_check,
    search_workspace_content,
};
use crate::git::{
    BranchInfo, CommitDetail, CommitSummary, DiffViewMode, FetchRepoResult, GitChangeGroup,
    GitWorkingStatus, MergeChainExecuteRequest, MergeChainOutcome, MergeChainPreview, MergeMode,
    ParsedFileDiff, StashEntry, StepGitTrackerData, WorktreeInfo, build_commit_graph,
    build_step_git_tracker, checkout_branch, create_branch, create_commit, delete_branch_safe,
    discard_tracked_files, discard_untracked_files, execute_merge_chain,
    fetch_all_repos_concurrent, fetch_repo, get_commit_detail, get_commit_file_diff,
    get_commit_history, get_working_file_diff, get_working_status, list_branches, list_stashes,
    list_worktrees, preview_merge_chain, push_branch_safe, stage_all, stage_files, stash_apply,
    stash_drop, stash_pop, stash_save, unstage_all, unstage_files,
};
use crate::logging;
use crate::model::{
    ActiveTopic, ProjectEntry, ProjectSummary, RemovedProjectSnapshot, ScannedProjectCandidate,
    SidebarFilter, SidebarSort, compute_parent_hints, path_compare_key,
};
use crate::monitor::{DEFAULT_DEBOUNCE_WINDOW, MonitorEngine, ProjectWatcher, WatchEvent};
use crate::navigation::{NavigationHistory, NavigationTarget};
use crate::skills::{
    SkillScope, SkillUpdatePreview, SkillsScanReport, check_skill_availability,
    create_custom_skill, import_skill_from_folder, install_all_missing_bundled_skills,
    install_bundled_skill, preview_skill_update_diffs, resolve_skills_root,
    rollback_skill_from_latest_backup, scan_skills_in_root, update_skill_with_backup,
};
use crate::steps::{FixStatus, NoteGroupMode, StepsWorkspaceData, parse_steps_workspace};
use crate::storage::{
    LegacyImportPreview, ProjectStore, UiLayoutState, UiStateStore, import_from_legacy_plugins,
    preview_legacy_plugins, scan_parent_directory,
};
use crate::ui::add_project_modal::{AddModalTab, render_add_project_modal};
use crate::ui::ai_chat_drawer::{clamp_chat_drawer_width, render_ai_chat_drawer};
use crate::ui::command_palette::{
    PaletteAction, PaletteEntry, PaletteMode, build_command_palette_entries,
    build_cross_topic_entries, render_command_palette_overlay,
};
use crate::ui::components::{
    ConfirmAction, ConfirmDialogState, TextInput, TextInputEvent, ToastAction, ToastItem,
    ToastKind, clamp_sidebar_width, render_confirm_dialog, render_toast_stack,
    render_vertical_splitter,
};
use crate::ui::files_pane::{
    ContextMenuState, FileDialogMode, FilesLeftPanelMode, FilesWorkspaceState, parent_rel_of,
    render_file_context_menu, render_file_entry_dialog, render_quick_open_overlay,
};
use crate::ui::git_pane::{
    GitSubTab, GitWorkspaceState, SelectedGitChange, render_merge_chain_modal,
};
use crate::ui::settings_modal::{SettingsTab, render_settings_modal};
use crate::ui::shortcuts::render_shortcuts_modal;
use crate::ui::sidebar::render_sidebar;
use crate::ui::skills_center::{
    PendingAiWorkflowAction, PendingSkillPreflight, render_skill_preflight_modal,
};
use crate::ui::statusbar::render_statusbar;
use crate::ui::steps_pane::{StepsFilterMode, StepsSubTab, StepsWorkspaceState};
use crate::ui::theme::{ThemeId, ThemePalette};
use crate::ui::topbar::render_topbar;
use crate::ui::workspace_placeholder::render_workspace_area;

actions!(
    projects_mgr_nav,
    [
        TopicOverview,
        TopicSteps,
        TopicGit,
        TopicFiles,
        ToggleSidebar,
        ToggleChatDrawer,
        ToggleShortcutsModal,
        DismissTopOverlay,
        RefreshAll,
        FindInFile,
        SaveActiveFile,
        QuickOpenFile,
        SearchInProject,
        NavBack,
        NavForward,
        OpenCommandPalette,
        OpenCrossTopicSearch,
        QuitApp,
    ]
);

/// 绑定应用级全局快捷键（全部与 `shortcuts::SHORTCUT_REGISTRY` 唯一真源保持一致）
pub fn bind_app_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-0", TopicOverview, None),
        KeyBinding::new("ctrl-1", TopicSteps, None),
        KeyBinding::new("ctrl-2", TopicGit, None),
        KeyBinding::new("ctrl-3", TopicFiles, None),
        KeyBinding::new("ctrl-b", ToggleSidebar, None),
        KeyBinding::new("ctrl-j", ToggleChatDrawer, None),
        KeyBinding::new("ctrl-/", ToggleShortcutsModal, None),
        KeyBinding::new("escape", DismissTopOverlay, None),
        KeyBinding::new("ctrl-r", RefreshAll, None),
        KeyBinding::new("ctrl-f", FindInFile, None),
        KeyBinding::new("ctrl-s", SaveActiveFile, None),
        KeyBinding::new("ctrl-p", QuickOpenFile, None),
        KeyBinding::new("ctrl-shift-f", SearchInProject, None),
        KeyBinding::new("ctrl-shift-p", OpenCommandPalette, None),
        KeyBinding::new("ctrl-k", OpenCrossTopicSearch, None),
        KeyBinding::new("alt-left", NavBack, None),
        KeyBinding::new("alt-right", NavForward, None),
        KeyBinding::new("ctrl-q", QuitApp, None),
    ]);
}

/// 桌面工作台主根视图
pub struct ProjectsMgrApp {
    pub focus_handle: FocusHandle,
    pub theme: ThemePalette,
    pub store: ProjectStore,
    pub ui_state_store: UiStateStore,
    pub layout_state: UiLayoutState,
    layout_save_scheduled: bool,
    pub monitor: Arc<MonitorEngine>,
    pub watcher: Option<ProjectWatcher>,
    pub summaries: HashMap<String, ProjectSummary>,
    pub parent_hints: HashMap<String, String>,
    pub selected_project: Option<String>,
    pub active_topic: ActiveTopic,
    pub sidebar_collapsed: bool,
    pub sidebar_width: f32,
    pub is_resizing_sidebar: bool,
    pub sidebar_query: String,
    pub sidebar_filter: SidebarFilter,
    pub sidebar_sort: SidebarSort,
    pub last_removed: Option<RemovedProjectSnapshot>,
    pub is_refreshing: bool,
    pub is_fetching_all: bool,
    pub status_notice: String,

    // 可复用中文 IME 单行输入框实例
    pub search_input: Entity<TextInput>,
    pub single_path_input: Entity<TextInput>,
    pub scan_parent_input: Entity<TextInput>,
    pub file_entry_input: Entity<TextInput>,
    pub file_find_input: Entity<TextInput>,
    pub code_line_input: Entity<TextInput>,
    pub quick_open_input: Entity<TextInput>,
    pub content_search_input: Entity<TextInput>,
    pub git_commit_subject_input: Entity<TextInput>,
    pub git_commit_body_input: Entity<TextInput>,
    pub git_history_keyword_input: Entity<TextInput>,
    pub git_history_file_input: Entity<TextInput>,
    pub git_branch_filter_input: Entity<TextInput>,
    pub git_new_branch_input: Entity<TextInput>,
    pub git_stash_message_input: Entity<TextInput>,
    pub git_merge_title_input: Entity<TextInput>,
    pub steps_fixes_search_input: Entity<TextInput>,
    pub palette_input: Entity<TextInput>,
    pub settings_name_input: Entity<TextInput>,
    pub settings_endpoint_input: Entity<TextInput>,
    pub settings_model_input: Entity<TextInput>,
    pub settings_secret_input: Entity<TextInput>,
    pub skill_create_name_input: Entity<TextInput>,
    pub skill_create_summary_input: Entity<TextInput>,
    pub skill_create_trigger_input: Entity<TextInput>,
    pub skill_import_path_input: Entity<TextInput>,
    pub skill_import_name_input: Entity<TextInput>,
    pub chat_input: Entity<TextInput>,

    // 文件管理专题状态（2.1 目录树 + 2.2 多标签预览）
    pub files_state: FilesWorkspaceState,
    // Git 管理专题状态（3.1 本地变更与 Diff + 3.2 提交历史 + 3.3 分支与 Merge Chain）
    pub git_state: GitWorkspaceState,
    // 开发步骤专题状态（4.1 严格单路径解析 + 4.2 路线图与阅读器 + 4.3 登记处与笔记库）
    pub steps_state: StepsWorkspaceState,
    // 应用级统一导航历史栈（5.1.1）与轻量主副分屏对照状态（5.2.3）
    pub nav_history: NavigationHistory,
    pub split_files_open: bool,
    pub split_right_width: f32,
    pub is_resizing_split: bool,
    pub overview_mode: bool,
    pub palette_open: bool,
    pub palette_mode: PaletteMode,
    pub palette_query: String,
    pub palette_selected: usize,
    pub shortcuts_modal_open: bool,

    // 步骤 6 大模型 CLI / API 与设置中心状态
    pub ai_config: AiConfigStore,
    pub secret_store: SecretStore,
    pub detected_clis: Vec<DetectedCli>,
    pub settings_open: bool,
    pub settings_tab: SettingsTab,
    pub settings_new_kind: AiProviderKind,
    pub settings_secret_use_dpapi: bool,
    pub profile_probe_results: HashMap<String, String>,
    pub skills_scope: SkillScope,
    pub skills_report: Option<SkillsScanReport>,
    pub skill_diff_preview: Option<SkillUpdatePreview>,
    pub skill_diff_selected_file: usize,
    pub skill_diff_mode: DiffViewMode,
    pub skill_create_open: bool,
    pub skill_import_open: bool,
    pub pending_skill_preflight: Option<PendingSkillPreflight>,
    pub ai_tasks: Vec<AiTaskRecord>,
    pub ai_active_cancel: Option<(String, AiCancelToken)>,
    pub ai_log_drawer_open: bool,
    pub ai_selected_task_id: Option<String>,
    pub git_auto_commit_push: bool,
    pub git_ai_generating_msg: bool,
    pub git_ai_explain_text: Option<String>,
    pub git_ai_explain_running: bool,
    pub chat_drawer_open: bool,
    pub chat_drawer_width: f32,
    pub is_resizing_chat: bool,
    pub chat_profile_id: Option<String>,
    pub chat_store: ProjectChatStore,
    pub chat_context_chips: Vec<ChatContextChip>,
    pub chat_streaming: bool,
    pub chat_stream_buffer: String,
    pub chat_cancel: Option<AiCancelToken>,

    // Toast 与二次确认弹窗
    pub toasts: Vec<ToastItem>,
    next_toast_id: u64,
    pub confirm_dialog: Option<ConfirmDialogState>,

    // 添加项目三模式弹窗状态
    pub add_modal_open: bool,
    pub add_modal_tab: AddModalTab,
    pub single_path_draft: String,
    pub scan_parent_draft: String,
    pub scan_candidates: Vec<ScannedProjectCandidate>,
    pub scan_selected_keys: HashSet<String>,
    pub is_scanning_dir: bool,
    pub legacy_preview: LegacyImportPreview,
    pub modal_feedback: Option<String>,
}

impl ProjectsMgrApp {
    pub fn new(
        opts: CliOptions,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let CliOptions {
            state_dir,
            target_dir: initial_target_dir,
            initial_topic,
            open_file: initial_open_file,
            search_query: initial_search_query,
            git_tab: initial_git_tab,
            steps_tab: initial_steps_tab,
            overview: initial_overview,
            open_chat: initial_open_chat,
            open_settings: initial_open_settings,
            ..
        } = opts;
        let state_dir_for_ai = state_dir.clone();
        let mut store = match state_dir {
            Some(dir) => ProjectStore::open_in_dir(dir),
            None => ProjectStore::open_default(),
        }
        .unwrap_or_else(|err| {
            logging::warn("app", format!("打开默认清册失败，回退当前临时目录: {err}"));
            ProjectStore::open_in_dir(std::env::temp_dir().join("projects-mgr-fallback"))
                .expect("无法初始化回退清册目录")
        });

        let ui_state_store = UiStateStore::in_data_dir(store.data_dir());
        let mut layout_state = ui_state_store.load();

        let mut selected_project = layout_state
            .last_selected_project
            .clone()
            .filter(|p| store.find_by_path(p).is_some())
            .or_else(|| store.last_project().map(ToOwned::to_owned));

        if let Some(target) = initial_target_dir
            && target.is_dir()
            && let Ok((entry, _)) = store.add_project(&target.to_string_lossy())
        {
            let _ = store.touch_last_opened(&entry.path);
            selected_project = Some(entry.path);
        }
        if selected_project.is_none() {
            selected_project = store.projects().first().map(|p| p.path.clone());
        }

        let active_topic = initial_topic.unwrap_or(layout_state.active_topic);
        layout_state.active_topic = active_topic;
        layout_state.last_selected_project = selected_project.clone();
        let sidebar_collapsed = layout_state.sidebar_collapsed;
        let sidebar_width = clamp_sidebar_width(layout_state.sidebar_width);
        let chat_drawer_open = initial_open_chat || layout_state.chat_drawer_open;
        let chat_drawer_width = clamp_chat_drawer_width(layout_state.chat_drawer_width);
        let _ = ui_state_store.save(&layout_state);

        let theme = ThemePalette::for_id(layout_state.theme_id);
        let search_input = cx.new(|cx| {
            TextInput::new("搜索项目名 / 分支 / 路径（支持中文输入）...", theme, cx)
                .with_height(28.0)
        });
        let single_path_input = cx.new(|cx| {
            TextInput::new(r"例如：D:\Workspace\GithubSelf\projects-mgr", theme, cx)
                .with_height(30.0)
                .with_monospace(true)
        });
        let scan_parent_input = cx.new(|cx| {
            TextInput::new(r"例如：D:\Workspace\GithubSelf", theme, cx)
                .with_height(30.0)
                .with_monospace(true)
        });
        let file_entry_input = cx.new(|cx| {
            TextInput::new("输入文件或文件夹名称...", theme, cx)
                .with_height(30.0)
                .with_monospace(true)
        });
        let file_find_input = cx.new(|cx| {
            TextInput::new("页内查找中英文关键词（回车跳下一个）...", theme, cx)
                .with_height(26.0)
        });
        let code_line_input = cx.new(|cx| {
            TextInput::new("编辑当前行内容（回车跳下一行）...", theme, cx)
                .with_height(26.0)
                .with_monospace(true)
        });
        let quick_open_input = cx.new(|cx| {
            TextInput::new("输入文件名或路径片段（例如 theme / ui readme）...", theme, cx)
                .with_height(30.0)
                .with_monospace(true)
        });
        let content_search_input = cx.new(|cx| {
            TextInput::new("输入关键词或正则进行全工程搜索...", theme, cx)
                .with_height(28.0)
        });
        let git_commit_subject_input = cx.new(|cx| {
            TextInput::new("提交标题（例如 feat(3.1): 中文提交说明）...", theme, cx)
                .with_height(28.0)
        });
        let git_commit_body_input = cx.new(|cx| {
            TextInput::new("可选详细正文（支持中文输入）...", theme, cx)
                .with_height(26.0)
        });
        let git_history_keyword_input = cx.new(|cx| {
            TextInput::new("按提交消息关键词过滤...", theme, cx)
                .with_height(26.0)
        });
        let git_history_file_input = cx.new(|cx| {
            TextInput::new("按相对文件路径过滤（如 src/lib.rs）...", theme, cx)
                .with_height(26.0)
                .with_monospace(true)
        });
        let git_branch_filter_input = cx.new(|cx| {
            TextInput::new("过滤本地 / 远端分支名...", theme, cx)
                .with_height(26.0)
                .with_monospace(true)
        });
        let git_new_branch_input = cx.new(|cx| {
            TextInput::new("新分支名（如 feat/demo）...", theme, cx)
                .with_height(26.0)
                .with_monospace(true)
        });
        let git_stash_message_input = cx.new(|cx| {
            TextInput::new("可选 Stash 说明（支持中文）...", theme, cx)
                .with_height(26.0)
        });
        let git_merge_title_input = cx.new(|cx| {
            TextInput::new("灯笼合并提交标题（支持中文）...", theme, cx)
                .with_height(28.0)
        });
        let steps_fixes_search_input = cx.new(|cx| {
            TextInput::new("按编号/分类/现象/落点筛选...", theme, cx)
                .with_height(26.0)
        });
        let ai_config = AiConfigStore::open_in_dir(state_dir_for_ai.as_deref())
            .unwrap_or_else(|_| AiConfigStore::open_in_dir(Some(std::env::temp_dir().as_path())).expect("fallback ai config"));
        let secret_store = SecretStore::open_in_dir(state_dir_for_ai.as_deref())
            .unwrap_or_else(|_| SecretStore::open_in_dir(Some(std::env::temp_dir().as_path())).expect("fallback secret store"));
        let ai_tasks = load_task_history(store.data_dir());
        let palette_input = cx.new(|cx| {
            TextInput::new("输入命令、项目名、步骤分段、文件名或提交关键词...", theme, cx)
                .with_height(30.0)
        });
        let settings_name_input = cx.new(|cx| {
            TextInput::new("配置名称（例如 我的 DeepSeek）...", theme, cx)
                .with_height(26.0)
        });
        let settings_endpoint_input = cx.new(|cx| {
            TextInput::new("CLI 命令或 Base URL（如 https://api.openai.com/v1）...", theme, cx)
                .with_height(26.0)
                .with_monospace(true)
        });
        let settings_model_input = cx.new(|cx| {
            TextInput::new("模型名（如 gpt-4o-mini / claude-sonnet-4）...", theme, cx)
                .with_height(26.0)
                .with_monospace(true)
        });
        let settings_secret_input = cx.new(|cx| {
            TextInput::new("环境变量名（如 OPENAI_API_KEY）...", theme, cx)
                .with_height(26.0)
                .with_monospace(true)
        });
        let skill_create_name_input = cx.new(|cx| {
            TextInput::new("英文短横线名称（如 my-check）...", theme, cx)
                .with_height(26.0)
                .with_monospace(true)
        });
        let skill_create_summary_input = cx.new(|cx| {
            TextInput::new("一句话中文用途说明...", theme, cx)
                .with_height(26.0)
        });
        let skill_create_trigger_input = cx.new(|cx| {
            TextInput::new("可选触发场景（如 用户要求检查配置时）...", theme, cx)
                .with_height(26.0)
        });
        let skill_import_path_input = cx.new(|cx| {
            TextInput::new("粘贴含 SKILL.md 的本地目录路径...", theme, cx)
                .with_height(26.0)
                .with_monospace(true)
        });
        let skill_import_name_input = cx.new(|cx| {
            TextInput::new("可选目标名称（默认用目录名）...", theme, cx)
                .with_height(26.0)
                .with_monospace(true)
        });
        let chat_input = cx.new(|cx| {
            TextInput::new("围绕当前项目与上下文胶囊提问（Enter 发送）...", theme, cx)
                .with_height(30.0)
        });
        let chat_store = selected_project
            .as_deref()
            .map(|p| load_project_chat_store(store.data_dir(), p))
            .unwrap_or_default();

        cx.subscribe(&chat_input, |this, _, event: &TextInputEvent, cx| {
            if let TextInputEvent::Submitted(_) = event {
                this.chat_send_message(cx);
            }
        })
        .detach();

        cx.subscribe(&palette_input, |this, _, event: &TextInputEvent, cx| {
            match event {
                TextInputEvent::Changed(text) => {
                    this.palette_query = text.clone();
                    this.palette_selected = 0;
                    cx.notify();
                }
                TextInputEvent::Submitted(_) => {
                    this.confirm_palette_selection_no_window(cx);
                }
                TextInputEvent::Cancelled => {
                    this.close_command_palette(cx);
                }
            }
        })
        .detach();

        cx.subscribe(&steps_fixes_search_input, |this, _, event: &TextInputEvent, cx| {
            match event {
                TextInputEvent::Changed(text) | TextInputEvent::Submitted(text) => {
                    this.steps_state.fixes_keyword = text.clone();
                    cx.notify();
                }
                TextInputEvent::Cancelled => {
                    this.steps_state.fixes_keyword.clear();
                    cx.notify();
                }
            }
        })
        .detach();

        cx.subscribe(&search_input, |this, _, event: &TextInputEvent, cx| {
            match event {
                TextInputEvent::Changed(text) | TextInputEvent::Submitted(text) => {
                    this.sidebar_query = text.clone();
                    cx.notify();
                }
                TextInputEvent::Cancelled => {
                    this.clear_sidebar_query(cx);
                }
            }
        })
        .detach();

        cx.subscribe(&single_path_input, |this, _, event: &TextInputEvent, cx| {
            match event {
                TextInputEvent::Changed(text) => {
                    this.single_path_draft = text.clone();
                    this.modal_feedback = None;
                    cx.notify();
                }
                TextInputEvent::Submitted(text) => {
                    this.single_path_draft = text.clone();
                    this.submit_single_path_add(cx);
                }
                TextInputEvent::Cancelled => {
                    this.close_add_modal(cx);
                }
            }
        })
        .detach();

        cx.subscribe(&scan_parent_input, |this, _, event: &TextInputEvent, cx| {
            match event {
                TextInputEvent::Changed(text) => {
                    this.scan_parent_draft = text.clone();
                    this.modal_feedback = None;
                    cx.notify();
                }
                TextInputEvent::Submitted(text) => {
                    this.scan_parent_draft = text.clone();
                    this.start_batch_directory_scan(cx);
                }
                TextInputEvent::Cancelled => {
                    this.close_add_modal(cx);
                }
            }
        })
        .detach();

        cx.subscribe(&file_entry_input, |this, _, event: &TextInputEvent, cx| {
            match event {
                TextInputEvent::Changed(_) => {
                    this.files_state.entry_dialog_error = None;
                    cx.notify();
                }
                TextInputEvent::Submitted(_) => {
                    this.submit_file_entry_dialog(cx);
                }
                TextInputEvent::Cancelled => {
                    this.close_file_entry_dialog(cx);
                }
            }
        })
        .detach();

        cx.subscribe(&file_find_input, |this, _, event: &TextInputEvent, cx| {
            match event {
                TextInputEvent::Changed(text) => {
                    this.files_state.find_query = text.clone();
                    this.files_state.recompute_in_file_find();
                    if let Some(first) = this.files_state.find_matches.first() {
                        let line = first.line_idx + 1;
                        this.files_state.scroll_to_line(line);
                    }
                    cx.notify();
                }
                TextInputEvent::Submitted(_) => {
                    this.step_file_find_match(true, cx);
                }
                TextInputEvent::Cancelled => {
                    this.close_file_find_bar(cx);
                }
            }
        })
        .detach();

        cx.subscribe(&code_line_input, |this, _, event: &TextInputEvent, cx| {
            match event {
                TextInputEvent::Changed(text) => {
                    let idx = this.files_state.editing_line_idx;
                    if let Some(tab) = this.files_state.active_tab_mut()
                        && tab.edit_mode
                        && tab.editor_buffer.update_line(idx, text.clone())
                    {
                        tab.dirty = true;
                        tab.sync_text_from_buffer();
                        cx.notify();
                    }
                }
                TextInputEvent::Submitted(_) => {
                    this.editor_insert_line_below(cx);
                }
                TextInputEvent::Cancelled => {}
            }
        })
        .detach();

        cx.subscribe(&quick_open_input, |this, _, event: &TextInputEvent, cx| {
            match event {
                TextInputEvent::Changed(text) => {
                    this.files_state.quick_open_query = text.clone();
                    this.files_state.recompute_quick_open();
                    cx.notify();
                }
                TextInputEvent::Submitted(_) => {
                    this.confirm_quick_open_selection(cx);
                }
                TextInputEvent::Cancelled => {
                    this.close_quick_open(cx);
                }
            }
        })
        .detach();

        cx.subscribe(&content_search_input, |this, _, event: &TextInputEvent, cx| {
            match event {
                TextInputEvent::Changed(text) => {
                    this.files_state.content_search_query = text.clone();
                    this.trigger_content_search(cx);
                }
                TextInputEvent::Submitted(text) => {
                    this.files_state.content_search_query = text.clone();
                    this.trigger_content_search(cx);
                }
                TextInputEvent::Cancelled => {}
            }
        })
        .detach();

        cx.subscribe(&git_commit_subject_input, |this, _, event: &TextInputEvent, cx| {
            match event {
                TextInputEvent::Changed(text) => {
                    this.git_state.commit_subject = text.clone();
                    cx.notify();
                }
                TextInputEvent::Submitted(text) => {
                    this.git_state.commit_subject = text.clone();
                    this.git_submit_commit(cx);
                }
                TextInputEvent::Cancelled => {}
            }
        })
        .detach();

        cx.subscribe(&git_commit_body_input, |this, _, event: &TextInputEvent, cx| {
            match event {
                TextInputEvent::Changed(text) => {
                    this.git_state.commit_body = text.clone();
                    cx.notify();
                }
                TextInputEvent::Submitted(text) => {
                    this.git_state.commit_body = text.clone();
                    this.git_submit_commit(cx);
                }
                TextInputEvent::Cancelled => {}
            }
        })
        .detach();

        cx.subscribe(&git_history_keyword_input, |this, _, event: &TextInputEvent, cx| {
            match event {
                TextInputEvent::Changed(text) => {
                    this.git_state.history_filter.keyword = text.clone();
                }
                TextInputEvent::Submitted(text) => {
                    this.git_state.history_filter.keyword = text.clone();
                    this.git_apply_history_filter(cx);
                }
                TextInputEvent::Cancelled => {}
            }
        })
        .detach();

        cx.subscribe(&git_history_file_input, |this, _, event: &TextInputEvent, cx| {
            match event {
                TextInputEvent::Changed(text) => {
                    this.git_state.history_filter.file_path = text.clone();
                }
                TextInputEvent::Submitted(text) => {
                    this.git_state.history_filter.file_path = text.clone();
                    this.git_apply_history_filter(cx);
                }
                TextInputEvent::Cancelled => {}
            }
        })
        .detach();

        cx.subscribe(&git_branch_filter_input, |this, _, event: &TextInputEvent, cx| {
            if let TextInputEvent::Changed(text) | TextInputEvent::Submitted(text) = event {
                this.git_state.branch_filter_query = text.clone();
                cx.notify();
            }
        })
        .detach();

        cx.subscribe(&git_new_branch_input, |this, _, event: &TextInputEvent, cx| {
            match event {
                TextInputEvent::Changed(text) => {
                    this.git_state.new_branch_draft = text.clone();
                }
                TextInputEvent::Submitted(text) => {
                    this.git_state.new_branch_draft = text.clone();
                    this.git_create_new_branch(cx);
                }
                TextInputEvent::Cancelled => {}
            }
        })
        .detach();

        cx.subscribe(&git_stash_message_input, |this, _, event: &TextInputEvent, cx| {
            match event {
                TextInputEvent::Changed(text) => {
                    this.git_state.stash_message_draft = text.clone();
                }
                TextInputEvent::Submitted(text) => {
                    this.git_state.stash_message_draft = text.clone();
                    this.git_stash_save(cx);
                }
                TextInputEvent::Cancelled => {}
            }
        })
        .detach();

        cx.subscribe(&git_merge_title_input, |this, _, event: &TextInputEvent, cx| {
            match event {
                TextInputEvent::Changed(text) => {
                    this.git_state.merge_chain.merge_title = text.clone();
                }
                TextInputEvent::Submitted(text) => {
                    this.git_state.merge_chain.merge_title = text.clone();
                }
                TextInputEvent::Cancelled => {
                    this.git_close_merge_chain_modal(cx);
                }
            }
        })
        .detach();

        let parent_hints = compute_parent_hints(store.projects());
        let (watcher, watch_rx) = match ProjectWatcher::start(DEFAULT_DEBOUNCE_WINDOW) {
            Ok((mut w, rx)) => {
                let paths: Vec<String> = store.projects().iter().map(|p| p.path.clone()).collect();
                w.set_watched_projects(&paths);
                (Some(w), Some(rx))
            }
            Err(err) => {
                logging::warn(
                    "watcher",
                    format!("初始化文件防抖监听失败（不影响手动刷新）: {err}"),
                );
                (None, None)
            }
        };

        let mut app = Self {
            focus_handle: cx.focus_handle(),
            theme,
            store,
            ui_state_store,
            layout_state,
            layout_save_scheduled: false,
            monitor: Arc::new(MonitorEngine::new()),
            watcher,
            summaries: HashMap::new(),
            parent_hints,
            selected_project,
            active_topic,
            sidebar_collapsed,
            sidebar_width,
            is_resizing_sidebar: false,
            sidebar_query: String::new(),
            sidebar_filter: SidebarFilter::All,
            sidebar_sort: SidebarSort::Default,
            last_removed: None,
            is_refreshing: false,
            is_fetching_all: false,
            status_notice: "就绪".to_string(),
            search_input,
            single_path_input,
            scan_parent_input,
            file_entry_input,
            file_find_input,
            code_line_input,
            quick_open_input,
            content_search_input,
            git_commit_subject_input,
            git_commit_body_input,
            git_history_keyword_input,
            git_history_file_input,
            git_branch_filter_input,
            git_new_branch_input,
            git_stash_message_input,
            git_merge_title_input,
            steps_fixes_search_input,
            palette_input,
            settings_name_input,
            settings_endpoint_input,
            settings_model_input,
            settings_secret_input,
            skill_create_name_input,
            skill_create_summary_input,
            skill_create_trigger_input,
            skill_import_path_input,
            skill_import_name_input,
            chat_input,
            files_state: FilesWorkspaceState::default(),
            git_state: GitWorkspaceState::default(),
            steps_state: StepsWorkspaceState::default(),
            nav_history: NavigationHistory::default(),
            split_files_open: false,
            split_right_width: 480.0,
            is_resizing_split: false,
            overview_mode: initial_overview,
            palette_open: false,
            palette_mode: PaletteMode::Commands,
            palette_query: String::new(),
            palette_selected: 0,
            shortcuts_modal_open: false,
            ai_config,
            secret_store,
            detected_clis: Vec::new(),
            settings_open: false,
            settings_tab: SettingsTab::AiProviders,
            settings_new_kind: AiProviderKind::LocalCli,
            settings_secret_use_dpapi: false,
            profile_probe_results: HashMap::new(),
            skills_scope: SkillScope::UserGlobal,
            skills_report: None,
            skill_diff_preview: None,
            skill_diff_selected_file: 0,
            skill_diff_mode: DiffViewMode::Unified,
            skill_create_open: false,
            skill_import_open: false,
            pending_skill_preflight: None,
            ai_tasks,
            ai_active_cancel: None,
            ai_log_drawer_open: false,
            ai_selected_task_id: None,
            git_auto_commit_push: false,
            git_ai_generating_msg: false,
            git_ai_explain_text: None,
            git_ai_explain_running: false,
            chat_drawer_open,
            chat_drawer_width,
            is_resizing_chat: false,
            chat_profile_id: None,
            chat_store,
            chat_context_chips: Vec::new(),
            chat_streaming: false,
            chat_stream_buffer: String::new(),
            chat_cancel: None,
            toasts: Vec::new(),
            next_toast_id: 1,
            confirm_dialog: None,
            add_modal_open: false,
            add_modal_tab: AddModalTab::SinglePath,
            single_path_draft: String::new(),
            scan_parent_draft: String::new(),
            scan_candidates: Vec::new(),
            scan_selected_keys: HashSet::new(),
            is_scanning_dir: false,
            legacy_preview: LegacyImportPreview::default(),
            modal_feedback: None,
        };

        if let Some(tab_arg) = initial_open_settings {
            let tab = if tab_arg.eq_ignore_ascii_case("skills") {
                SettingsTab::SkillsCenter
            } else {
                SettingsTab::AiProviders
            };
            app.open_settings_modal(tab, cx);
        }

        if let Some(rx) = watch_rx {
            app.spawn_watch_listener(rx, cx);
        }

        // 关闭窗口前确保最后一次窗口尺寸与位置立即落盘
        let app_entity = cx.entity().downgrade();
        window.on_window_should_close(cx, move |window, cx| {
            if let Some(entity) = app_entity.upgrade() {
                entity.update(cx, |this, _cx| {
                    this.capture_window_bounds(window);
                    this.persist_layout_now();
                });
            }
            true
        });

        if !app.store.projects().is_empty() {
            app.refresh_all_projects(true, cx);
        }
        app.sync_files_workspace_for_active_project(cx);
        if let Some(gt) = initial_git_tab.as_deref().and_then(GitSubTab::from_cli_arg) {
            app.git_state.sub_tab = gt;
        }
        app.sync_git_workspace_for_active_project(cx);
        if let Some(st) = initial_steps_tab.as_deref().and_then(StepsSubTab::from_cli_arg) {
            app.steps_state.sub_tab = st;
        }
        app.sync_steps_workspace_for_active_project(cx);
        app.refresh_local_cli_detection(cx);
        if let Some(proj) = app.selected_project.clone() {
            app.nav_history.push(NavigationTarget::ProjectTopic {
                project_path: proj,
                topic: app.active_topic,
            });
        }
        if let Some(watcher) = app.watcher.as_mut() {
            watcher.set_active_project(app.selected_project.as_deref());
        }
        if let Some(rel_file) = initial_open_file {
            app.open_file_in_tab(&rel_file, cx);
        }
        if let Some(query) = initial_search_query {
            app.files_state.left_panel_mode = FilesLeftPanelMode::Search;
            app.files_state.content_search_query = query.clone();
            app.content_search_input
                .update(cx, |input, cx| input.set_text(query, cx));
            app.trigger_content_search(cx);
        }
        app
    }

    /// 同步文件专题状态到当前选中项目并后台刷新目录树 Git 状态角标
    pub fn sync_files_workspace_for_active_project(&mut self, cx: &mut Context<Self>) {
        let active = self.selected_project.clone();
        self.files_state.sync_project(active.as_deref());
        if let Some(root) = active {
            self.refresh_file_tree_git_badges(&root, cx);
        }
    }

    pub fn refresh_files_workspace(&mut self, cx: &mut Context<Self>) {
        self.files_state.refresh_preserving_expanded();
        if let Some(root) = self.files_state.project_root.clone() {
            self.refresh_file_tree_git_badges(&root, cx);
        }
        cx.notify();
    }

    fn refresh_file_tree_git_badges(&mut self, project_root: &str, cx: &mut Context<Self>) {
        let target_root = project_root.to_string();
        let target_key = path_compare_key(&target_root);
        let slot: Arc<Mutex<Option<GitFileBadgeMap>>> = Arc::new(Mutex::new(None));
        let worker_slot = Arc::clone(&slot);

        let _ = std::thread::Builder::new()
            .name("projects-mgr-file-git-badges".to_string())
            .spawn(move || {
                let badges = collect_git_badge_map(std::path::Path::new(&target_root));
                if let Ok(mut guard) = worker_slot.lock() {
                    *guard = Some(badges);
                }
            });

        cx.spawn(async move |this, cx| {
            let badges = loop {
                if let Ok(mut guard) = slot.lock()
                    && let Some(b) = guard.take()
                {
                    break b;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(30))
                    .await;
            };
            let _ = this.update(cx, |this, cx| {
                if this
                    .files_state
                    .project_root
                    .as_deref()
                    .is_some_and(|p| path_compare_key(p) == target_key)
                {
                    this.files_state.git_badges = badges;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn on_file_tree_click(&mut self, rel_path: &str, is_dir: bool, cx: &mut Context<Self>) {
        self.files_state.context_menu = None;
        self.files_state.selected_rel_path = Some(rel_path.to_string());
        if is_dir {
            self.files_state.toggle_expand(rel_path);
            cx.notify();
        } else {
            self.open_file_in_tab(rel_path, cx);
        }
    }

    /// 打开或激活指定相对路径的文件标签（含大文件与二进制安全分流）
    pub fn open_file_in_tab(&mut self, rel_path: &str, cx: &mut Context<Self>) {
        let Some(root_str) = self.files_state.project_root.clone() else {
            return;
        };
        if self.files_state.find_tab(rel_path).is_some() {
            self.files_state.active_tab_rel = Some(rel_path.to_string());
            self.files_state.selected_rel_path = Some(rel_path.to_string());
            cx.notify();
            return;
        }
        match load_file_for_preview(std::path::Path::new(&root_str), rel_path) {
            Ok(loaded) => {
                let clean_rel = loaded.rel_path.clone();
                self.files_state.open_or_activate_tab(loaded);
                self.files_state.selected_rel_path = Some(clean_rel);
                cx.notify();
            }
            Err(err) => {
                self.push_toast(
                    ToastKind::Warning,
                    format!("打开文件失败：{err}"),
                    None,
                    None,
                    cx,
                );
            }
        }
    }

    /// 打开指定文件并立即滚动高亮到目标 1-based 行号（供全文搜索点击直达及后续跨专题跳转复用）
    pub fn open_file_at_line(&mut self, rel_path: &str, line_1based: usize, cx: &mut Context<Self>) {
        self.active_topic = ActiveTopic::Files;
        self.open_file_in_tab(rel_path, cx);
        if let Some(tab) = self.files_state.active_tab_mut()
            && matches!(
                tab.kind,
                FilePreviewKind::Markdown | FilePreviewKind::CsvTable
            )
        {
            tab.show_source_mode = true;
        }
        self.files_state.scroll_to_line(line_1based);
        cx.notify();
    }

    /// 切换文件专题左侧面板模式（工程目录树 vs 全文搜索）
    pub fn set_files_left_panel_mode(&mut self, mode: FilesLeftPanelMode, cx: &mut Context<Self>) {
        self.files_state.left_panel_mode = mode;
        if mode == FilesLeftPanelMode::Search {
            self.ensure_file_index_loaded(cx);
        }
        cx.notify();
    }

    /// 打开 `Ctrl+P` 快速定位浮层并确保项目文件索引在后台建立
    pub fn open_quick_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.files_state.project_root.is_none() {
            self.push_toast(ToastKind::Info, "请先在左侧选择一个项目", None, None, cx);
            return;
        }
        self.active_topic = ActiveTopic::Files;
        self.files_state.quick_open_visible = true;
        self.files_state.quick_open_query.clear();
        self.files_state.quick_open_selected_idx = 0;
        self.quick_open_input
            .update(cx, |input, cx| input.clear(cx));
        let focus = self.quick_open_input.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
        self.ensure_file_index_loaded(cx);
        self.files_state.recompute_quick_open();
        cx.notify();
    }

    pub fn close_quick_open(&mut self, cx: &mut Context<Self>) {
        self.files_state.quick_open_visible = false;
        cx.notify();
    }

    pub fn move_quick_open_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        let len = self.files_state.quick_open_results.len();
        if len == 0 {
            return;
        }
        let cur = self.files_state.quick_open_selected_idx as isize;
        let next = (cur + delta).rem_euclid(len as isize) as usize;
        self.files_state.quick_open_selected_idx = next;
        cx.notify();
    }

    pub fn confirm_quick_open_selection(&mut self, cx: &mut Context<Self>) {
        let selected = self
            .files_state
            .quick_open_results
            .get(self.files_state.quick_open_selected_idx)
            .map(|m| m.rel_path.clone());
        if let Some(rel) = selected {
            self.open_file_from_quick_open(&rel, cx);
        }
    }

    pub fn open_file_from_quick_open(&mut self, rel_path: &str, cx: &mut Context<Self>) {
        self.files_state.quick_open_visible = false;
        self.open_file_in_tab(rel_path, cx);
    }

    /// 打开 `Ctrl+Shift+F` 全工程全文搜索面板并聚焦输入框
    pub fn open_content_search_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.files_state.project_root.is_none() {
            self.push_toast(ToastKind::Info, "请先在左侧选择一个项目", None, None, cx);
            return;
        }
        self.active_topic = ActiveTopic::Files;
        self.files_state.left_panel_mode = FilesLeftPanelMode::Search;
        self.ensure_file_index_loaded(cx);
        let focus = self.content_search_input.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
        cx.notify();
    }

    pub fn toggle_content_search_case_sensitive(&mut self, cx: &mut Context<Self>) {
        self.files_state.content_search_case_sensitive =
            !self.files_state.content_search_case_sensitive;
        self.trigger_content_search(cx);
    }

    pub fn toggle_content_search_regex(&mut self, cx: &mut Context<Self>) {
        self.files_state.content_search_use_regex = !self.files_state.content_search_use_regex;
        self.trigger_content_search(cx);
    }

    pub fn toggle_content_search_file_group(&mut self, rel_path: &str, cx: &mut Context<Self>) {
        self.files_state.toggle_search_file_collapsed(rel_path);
        cx.notify();
    }

    /// 按需在独立 OS 线程建立项目文件名索引（避免阻塞 UI 渲染与受 EcoQoS 节流）
    pub fn ensure_file_index_loaded(&mut self, cx: &mut Context<Self>) {
        if self.files_state.file_index.is_some() || self.files_state.is_indexing_files {
            return;
        }
        let Some(root_str) = self.files_state.project_root.clone() else {
            return;
        };
        let target_key = path_compare_key(&root_str);
        self.files_state.is_indexing_files = true;

        let slot: Arc<Mutex<Option<Option<Arc<ProjectFileIndex>>>>> = Arc::new(Mutex::new(None));
        let worker_slot = Arc::clone(&slot);

        let _ = std::thread::Builder::new()
            .name("projects-mgr-file-index".to_string())
            .spawn(move || {
                let built = ProjectFileIndex::build(std::path::Path::new(&root_str), None)
                    .ok()
                    .map(Arc::new);
                if let Ok(mut guard) = worker_slot.lock() {
                    *guard = Some(built);
                }
            });

        cx.spawn(async move |this, cx| {
            let built = loop {
                if let Ok(mut guard) = slot.lock()
                    && let Some(res) = guard.take()
                {
                    break res;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(25))
                    .await;
            };
            let _ = this.update(cx, |this, cx| {
                if this
                    .files_state
                    .project_root
                    .as_deref()
                    .is_some_and(|p| path_compare_key(p) == target_key)
                {
                    this.files_state.is_indexing_files = false;
                    this.files_state.file_index = built;
                    this.files_state.recompute_quick_open();
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// 触发可取消的并发全工程内容检索（新查询自动取消旧查询，防止乱序回写）
    pub fn trigger_content_search(&mut self, cx: &mut Context<Self>) {
        if let Some(prev_cancel) = self.files_state.content_search_cancel.take() {
            prev_cancel.store(true, Ordering::Relaxed);
        }
        self.files_state.content_search_generation =
            self.files_state.content_search_generation.wrapping_add(1);
        let search_gen = self.files_state.content_search_generation;

        let query = self.files_state.content_search_query.clone();
        if query.is_empty() {
            self.files_state.content_search_running = false;
            self.files_state.content_search_error = None;
            self.files_state.content_search_result = ContentSearchResult::default();
            cx.notify();
            return;
        }
        let Some(root_str) = self.files_state.project_root.clone() else {
            return;
        };

        let target_key = path_compare_key(&root_str);
        let cancel_flag = Arc::new(AtomicBool::new(false));
        self.files_state.content_search_cancel = Some(Arc::clone(&cancel_flag));
        self.files_state.content_search_running = true;
        self.files_state.content_search_error = None;
        cx.notify();

        let mut options = ContentSearchOptions::new(query);
        options.case_sensitive = self.files_state.content_search_case_sensitive;
        options.use_regex = self.files_state.content_search_use_regex;
        let cached_index = self.files_state.file_index.clone();

        let slot: Arc<Mutex<Option<Result<ContentSearchResult, ContentSearchError>>>> =
            Arc::new(Mutex::new(None));
        let worker_slot = Arc::clone(&slot);

        let _ = std::thread::Builder::new()
            .name("projects-mgr-content-search".to_string())
            .spawn(move || {
                let slice = cached_index.as_deref().map(|i| i.entries());
                let result = search_workspace_content(
                    std::path::Path::new(&root_str),
                    slice,
                    &options,
                    Some(&cancel_flag),
                );
                if let Ok(mut guard) = worker_slot.lock() {
                    *guard = Some(result);
                }
            });

        cx.spawn(async move |this, cx| {
            let outcome = loop {
                if let Ok(mut guard) = slot.lock()
                    && let Some(res) = guard.take()
                {
                    break res;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(25))
                    .await;
            };
            let _ = this.update(cx, |this, cx| {
                if this.files_state.content_search_generation != search_gen {
                    return;
                }
                if !this
                    .files_state
                    .project_root
                    .as_deref()
                    .is_some_and(|p| path_compare_key(p) == target_key)
                {
                    return;
                }
                this.files_state.content_search_running = false;
                match outcome {
                    Ok(res) if !res.cancelled => {
                        this.files_state.content_search_error = None;
                        this.files_state.content_search_result = res;
                    }
                    Ok(_) => {}
                    Err(err) => {
                        this.files_state.content_search_error = Some(err.to_string());
                        this.files_state.content_search_result = ContentSearchResult::default();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn activate_file_tab(&mut self, rel_path: &str, cx: &mut Context<Self>) {
        if self.files_state.find_tab(rel_path).is_some() {
            self.files_state.active_tab_rel = Some(rel_path.to_string());
            self.files_state.selected_rel_path = Some(rel_path.to_string());
            self.files_state.recompute_in_file_find();
            self.sync_editor_line_input(cx);
            cx.notify();
        }
    }

    pub fn toggle_active_tab_word_wrap(&mut self, cx: &mut Context<Self>) {
        if let Some(tab) = self.files_state.active_tab_mut() {
            tab.word_wrap = !tab.word_wrap;
            cx.notify();
        }
    }

    pub fn toggle_active_tab_source_mode(&mut self, cx: &mut Context<Self>) {
        if let Some(tab) = self.files_state.active_tab_mut() {
            tab.show_source_mode = !tab.show_source_mode;
            if !tab.show_source_mode {
                tab.edit_mode = false;
            }
            cx.notify();
        }
    }

    pub fn toggle_markdown_toc(&mut self, cx: &mut Context<Self>) {
        self.files_state.show_md_toc = !self.files_state.show_md_toc;
        cx.notify();
    }

    pub fn set_active_image_zoom(&mut self, zoom: f32, cx: &mut Context<Self>) {
        if let Some(tab) = self.files_state.active_tab_mut() {
            tab.image_zoom = zoom;
            cx.notify();
        }
    }

    pub fn copy_code_snippet(&mut self, code: String, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(code));
        self.push_toast(ToastKind::Success, "已复制代码块到剪贴板", None, None, cx);
    }

    pub fn toggle_file_find_bar(&mut self, cx: &mut Context<Self>) {
        self.files_state.find_bar_open = !self.files_state.find_bar_open;
        if self.files_state.find_bar_open {
            self.files_state.recompute_in_file_find();
        }
        cx.notify();
    }

    pub fn close_file_find_bar(&mut self, cx: &mut Context<Self>) {
        self.files_state.find_bar_open = false;
        self.files_state.find_matches.clear();
        cx.notify();
    }

    pub fn step_file_find_match(&mut self, forward: bool, cx: &mut Context<Self>) {
        let total = self.files_state.find_matches.len();
        if total == 0 {
            return;
        }
        if forward {
            self.files_state.find_current_idx = (self.files_state.find_current_idx + 1) % total;
        } else {
            self.files_state.find_current_idx =
                (self.files_state.find_current_idx + total - 1) % total;
        }
        let target_line = self.files_state.find_matches[self.files_state.find_current_idx].line_idx + 1;
        self.files_state.scroll_to_line(target_line);
        cx.notify();
    }

    pub fn toggle_active_tab_edit_mode(&mut self, cx: &mut Context<Self>) {
        if let Some(tab) = self.files_state.active_tab_mut() {
            if tab.truncated {
                return;
            }
            tab.edit_mode = !tab.edit_mode;
            if tab.edit_mode {
                tab.show_source_mode = true;
                self.files_state.editing_line_idx = tab
                    .highlight_line
                    .map(|l| l.saturating_sub(1))
                    .unwrap_or(0)
                    .min(tab.editor_buffer.lines.len().saturating_sub(1));
            }
        }
        self.sync_editor_line_input(cx);
        cx.notify();
    }

    fn sync_editor_line_input(&mut self, cx: &mut Context<Self>) {
        let idx = self.files_state.editing_line_idx;
        let line_text = self
            .files_state
            .active_tab()
            .and_then(|t| t.editor_buffer.lines.get(idx))
            .cloned()
            .unwrap_or_default();
        self.code_line_input
            .update(cx, |input, cx| input.set_text(line_text, cx));
    }

    pub fn editor_select_line(&mut self, line_idx: usize, cx: &mut Context<Self>) {
        self.files_state.editing_line_idx = line_idx;
        self.sync_editor_line_input(cx);
        cx.notify();
    }

    pub fn editor_indent_current_line(&mut self, cx: &mut Context<Self>) {
        let idx = self.files_state.editing_line_idx;
        if let Some(tab) = self.files_state.active_tab_mut()
            && tab.editor_buffer.indent_line(idx)
        {
            tab.dirty = true;
            tab.sync_text_from_buffer();
        }
        self.sync_editor_line_input(cx);
        cx.notify();
    }

    pub fn editor_insert_line_below(&mut self, cx: &mut Context<Self>) {
        let idx = self.files_state.editing_line_idx;
        let mut next_idx = idx;
        if let Some(tab) = self.files_state.active_tab_mut() {
            next_idx = tab.editor_buffer.insert_line_after(idx, String::new());
            tab.dirty = true;
            tab.sync_text_from_buffer();
        }
        self.files_state.editing_line_idx = next_idx;
        self.sync_editor_line_input(cx);
        self.files_state.scroll_to_line(next_idx + 1);
        cx.notify();
    }

    pub fn editor_delete_current_line(&mut self, cx: &mut Context<Self>) {
        let idx = self.files_state.editing_line_idx;
        let mut next_idx = idx;
        if let Some(tab) = self.files_state.active_tab_mut() {
            next_idx = tab.editor_buffer.delete_line(idx);
            tab.dirty = true;
            tab.sync_text_from_buffer();
        }
        self.files_state.editing_line_idx = next_idx;
        self.sync_editor_line_input(cx);
        cx.notify();
    }

    pub fn editor_undo_active_tab(&mut self, cx: &mut Context<Self>) {
        let mut max_line_idx = None;
        if let Some(tab) = self.files_state.active_tab_mut()
            && tab.editor_buffer.undo()
        {
            tab.sync_text_from_buffer();
            max_line_idx = Some(tab.editor_buffer.lines.len().saturating_sub(1));
        }
        if let Some(max_idx) = max_line_idx {
            self.files_state.editing_line_idx = self.files_state.editing_line_idx.min(max_idx);
        }
        self.sync_editor_line_input(cx);
        cx.notify();
    }

    pub fn save_active_tab(&mut self, force_overwrite: bool, cx: &mut Context<Self>) {
        let Some(root_str) = self.files_state.project_root.clone() else {
            return;
        };
        let Some((rel_path, content, expected_mtime, name)) = self.files_state.active_tab().map(|t| {
            (
                t.rel_path.clone(),
                t.editor_buffer.to_text(),
                t.mtime_ms,
                t.name.clone(),
            )
        }) else {
            return;
        };

        match save_file_with_mtime_check(
            std::path::Path::new(&root_str),
            &rel_path,
            &content,
            expected_mtime,
            force_overwrite,
        ) {
            Ok(SaveOutcome::Saved { new_mtime_ms }) => {
                if let Some(tab) = self.files_state.active_tab_mut() {
                    tab.mtime_ms = new_mtime_ms;
                    tab.dirty = false;
                    tab.external_conflict_mtime = None;
                    tab.sync_text_from_buffer();
                }
                self.refresh_file_tree_git_badges(&root_str, cx);
                self.push_toast(
                    ToastKind::Success,
                    format!("已保存文件「{name}」"),
                    None,
                    None,
                    cx,
                );
            }
            Ok(SaveOutcome::Conflict { disk_mtime_ms }) => {
                if let Some(tab) = self.files_state.active_tab_mut() {
                    tab.external_conflict_mtime = Some(disk_mtime_ms);
                }
                self.push_toast(
                    ToastKind::Warning,
                    format!("「{name}」在外部已被改动，已拦截静默覆盖"),
                    None,
                    None,
                    cx,
                );
            }
            Err(err) => {
                self.push_toast(
                    ToastKind::Warning,
                    format!("保存失败：{err}"),
                    None,
                    None,
                    cx,
                );
            }
        }
    }

    pub fn reload_active_tab_from_disk(&mut self, cx: &mut Context<Self>) {
        let Some(root_str) = self.files_state.project_root.clone() else {
            return;
        };
        let Some(rel_path) = self.files_state.active_tab_rel.clone() else {
            return;
        };
        match load_file_for_preview(std::path::Path::new(&root_str), &rel_path) {
            Ok(loaded) => {
                if let Some(tab) = self.files_state.active_tab_mut() {
                    *tab = crate::ui::files_pane::OpenFileTab::from_loaded(loaded);
                }
                self.sync_editor_line_input(cx);
                self.push_toast(ToastKind::Info, "已从磁盘重新加载最新内容", None, None, cx);
            }
            Err(err) => {
                self.push_toast(
                    ToastKind::Warning,
                    format!("重新加载失败：{err}"),
                    None,
                    None,
                    cx,
                );
            }
        }
    }

    pub fn request_close_file_tab(&mut self, rel_path: &str, cx: &mut Context<Self>) {
        if let Some(tab) = self.files_state.find_tab(rel_path).cloned()
            && tab.dirty
        {
            self.confirm_dialog = Some(ConfirmDialogState {
                title: "放弃未保存修改并关闭标签？".to_string(),
                message: format!(
                    "文件「{}」有尚未保存的改动，直接关闭将丢失本次编辑内容，确定关闭吗？",
                    tab.name
                ),
                confirm_label: "放弃并关闭".to_string(),
                dangerous: true,
                action: ConfirmAction::CloseDirtyTab(tab.rel_path),
            });
            cx.notify();
            return;
        }
        self.files_state.close_tab(rel_path);
        cx.notify();
    }

    pub fn close_other_file_tabs(&mut self, keep_rel: &str, cx: &mut Context<Self>) {
        self.files_state.close_other_tabs(keep_rel);
        cx.notify();
    }

    pub fn open_path_in_system_default(&mut self, abs_path: &std::path::Path, cx: &mut Context<Self>) {
        match open_with_system_default(abs_path) {
            Ok(()) => self.push_toast(ToastKind::Info, "已调用系统默认程序打开", None, None, cx),
            Err(err) => self.push_toast(
                ToastKind::Warning,
                format!("打开失败：{err}"),
                None,
                None,
                cx,
            ),
        }
    }

    pub fn files_collapse_all(&mut self, cx: &mut Context<Self>) {
        self.files_state.collapse_all();
        cx.notify();
    }

    pub fn files_toggle_hidden(&mut self, cx: &mut Context<Self>) {
        self.files_state.toggle_show_hidden();
        cx.notify();
    }

    pub fn open_file_context_menu(&mut self, menu: ContextMenuState, cx: &mut Context<Self>) {
        self.files_state.selected_rel_path = Some(menu.target_rel.clone());
        self.files_state.context_menu = Some(menu);
        cx.notify();
    }

    pub fn close_file_context_menu(&mut self, cx: &mut Context<Self>) {
        if self.files_state.context_menu.take().is_some() {
            cx.notify();
        }
    }

    pub fn open_create_file_dialog(
        &mut self,
        parent_override: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let parent_rel =
            parent_override.unwrap_or_else(|| self.files_state.active_create_parent_rel());
        self.files_state.entry_dialog = Some(FileDialogMode::CreateFile { parent_rel });
        self.files_state.entry_dialog_error = None;
        self.file_entry_input.update(cx, |input, cx| input.clear(cx));
        cx.notify();
    }

    pub fn open_create_folder_dialog(
        &mut self,
        parent_override: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let parent_rel =
            parent_override.unwrap_or_else(|| self.files_state.active_create_parent_rel());
        self.files_state.entry_dialog = Some(FileDialogMode::CreateFolder { parent_rel });
        self.files_state.entry_dialog_error = None;
        self.file_entry_input.update(cx, |input, cx| input.clear(cx));
        cx.notify();
    }

    pub fn open_rename_dialog(&mut self, old_rel: &str, cx: &mut Context<Self>) {
        let current_name = old_rel
            .rsplit_once('/')
            .map(|(_, n)| n)
            .unwrap_or(old_rel)
            .to_string();
        self.files_state.entry_dialog = Some(FileDialogMode::Rename {
            old_rel: old_rel.to_string(),
            current_name: current_name.clone(),
        });
        self.files_state.entry_dialog_error = None;
        self.file_entry_input
            .update(cx, |input, cx| input.set_text(current_name, cx));
        cx.notify();
    }

    pub fn close_file_entry_dialog(&mut self, cx: &mut Context<Self>) {
        self.files_state.entry_dialog = None;
        self.files_state.entry_dialog_error = None;
        cx.notify();
    }

    pub fn submit_file_entry_dialog(&mut self, cx: &mut Context<Self>) {
        let Some(mode) = self.files_state.entry_dialog.clone() else {
            return;
        };
        let Some(root_str) = self.files_state.project_root.clone() else {
            return;
        };
        let root = std::path::Path::new(&root_str);
        let raw_name = self.file_entry_input.read(cx).text().trim().to_string();

        let result = match &mode {
            FileDialogMode::CreateFile { parent_rel } => {
                create_workspace_entry(root, parent_rel, &raw_name, false).map(|_| {
                    let new_rel = if parent_rel.is_empty() {
                        raw_name.clone()
                    } else {
                        format!("{parent_rel}/{raw_name}")
                    };
                    (parent_rel.clone(), new_rel, format!("已新建文件：{raw_name}"))
                })
            }
            FileDialogMode::CreateFolder { parent_rel } => {
                create_workspace_entry(root, parent_rel, &raw_name, true).map(|_| {
                    let new_rel = if parent_rel.is_empty() {
                        raw_name.clone()
                    } else {
                        format!("{parent_rel}/{raw_name}")
                    };
                    (parent_rel.clone(), new_rel, format!("已新建文件夹：{raw_name}"))
                })
            }
            FileDialogMode::Rename { old_rel, .. } => {
                rename_workspace_entry(root, old_rel, &raw_name).map(|_| {
                    let parent = parent_rel_of(old_rel);
                    let new_rel = if parent.is_empty() {
                        raw_name.clone()
                    } else {
                        format!("{parent}/{raw_name}")
                    };
                    (parent, new_rel, format!("已重命名为：{raw_name}"))
                })
            }
        };

        match result {
            Ok((parent_rel, new_rel, toast_msg)) => {
                self.files_state.entry_dialog = None;
                self.files_state.entry_dialog_error = None;
                self.files_state.ensure_expanded(&parent_rel);
                self.files_state.refresh_preserving_expanded();
                self.files_state.selected_rel_path = Some(new_rel);
                self.refresh_file_tree_git_badges(&root_str, cx);
                self.push_toast(ToastKind::Success, toast_msg, None, None, cx);
            }
            Err(err) => {
                self.files_state.entry_dialog_error = Some(err.to_string());
                cx.notify();
            }
        }
    }

    pub fn copy_file_rel_path(&mut self, rel_path: &str, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(rel_path.to_string()));
        self.push_toast(
            ToastKind::Info,
            format!("已复制相对路径：{rel_path}"),
            None,
            None,
            cx,
        );
    }

    pub fn copy_file_abs_path(&mut self, rel_path: &str, cx: &mut Context<Self>) {
        let Some(root_str) = self.files_state.project_root.as_deref() else {
            return;
        };
        if let Ok(abs) = assert_inside_root(std::path::Path::new(root_str), rel_path) {
            let clean = crate::model::normalize_project_path(&abs.to_string_lossy());
            cx.write_to_clipboard(ClipboardItem::new_string(clean.clone()));
            self.push_toast(
                ToastKind::Info,
                format!("已复制绝对路径：{clean}"),
                None,
                None,
                cx,
            );
        }
    }

    pub fn reveal_file_in_explorer(&mut self, rel_path: &str, cx: &mut Context<Self>) {
        let Some(root_str) = self.files_state.project_root.as_deref() else {
            return;
        };
        match assert_inside_root(std::path::Path::new(root_str), rel_path)
            .and_then(|abs| reveal_in_explorer(&abs))
        {
            Ok(()) => self.push_toast(ToastKind::Info, "已在资源管理器中定位", None, None, cx),
            Err(err) => {
                self.push_toast(ToastKind::Warning, format!("定位失败：{err}"), None, None, cx)
            }
        }
    }

    /// 采集当前窗口位置与尺寸到内存布局结构，若有变化则返回 true
    pub fn capture_window_bounds(&mut self, window: &Window) -> bool {
        let (bounds, maximized) = match window.window_bounds() {
            WindowBounds::Windowed(b) => (b, false),
            WindowBounds::Maximized(b) => (b, true),
            WindowBounds::Fullscreen(b) => (b, true),
        };
        let x: f32 = bounds.origin.x.into();
        let y: f32 = bounds.origin.y.into();
        let w: f32 = bounds.size.width.into();
        let h: f32 = bounds.size.height.into();
        if w < 200.0 || h < 200.0 {
            return false;
        }
        let changed = self.layout_state.window_x.map(|v| (v - x).abs() >= 1.0).unwrap_or(true)
            || self.layout_state.window_y.map(|v| (v - y).abs() >= 1.0).unwrap_or(true)
            || (self.layout_state.window_width - w).abs() >= 1.0
            || (self.layout_state.window_height - h).abs() >= 1.0
            || self.layout_state.maximized != maximized;
        if changed {
            self.layout_state.window_x = Some(x);
            self.layout_state.window_y = Some(y);
            self.layout_state.window_width = w;
            self.layout_state.window_height = h;
            self.layout_state.maximized = maximized;
        }
        changed
    }

    pub fn persist_layout_now(&mut self) {
        self.layout_state.sidebar_collapsed = self.sidebar_collapsed;
        self.layout_state.sidebar_width = self.sidebar_width;
        self.layout_state.last_selected_project = self.selected_project.clone();
        self.layout_state.active_topic = self.active_topic;
        self.layout_state.chat_drawer_open = self.chat_drawer_open;
        self.layout_state.chat_drawer_width = self.chat_drawer_width;
        self.layout_state.theme_id = self.theme.id;
        if let Err(err) = self.ui_state_store.save(&self.layout_state) {
            logging::warn("ui_state", format!("保存窗口布局状态失败: {err}"));
        }
    }

    fn schedule_layout_save(&mut self, cx: &mut Context<Self>) {
        if self.layout_save_scheduled {
            return;
        }
        self.layout_save_scheduled = true;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(400))
                .await;
            let _ = this.update(cx, |this, _cx| {
                this.layout_save_scheduled = false;
                this.persist_layout_now();
            });
        })
        .detach();
    }

    pub fn push_toast(
        &mut self,
        kind: ToastKind,
        message: impl Into<String>,
        action_label: Option<&str>,
        action: Option<ToastAction>,
        cx: &mut Context<Self>,
    ) {
        let id = self.next_toast_id;
        self.next_toast_id += 1;
        self.toasts.push(ToastItem {
            id,
            kind,
            message: message.into(),
            action_label: action_label.map(ToOwned::to_owned),
            action,
        });
        // 最多同时展示 3 条 Toast，避免遮挡工作区
        if self.toasts.len() > 3 {
            let overflow = self.toasts.len() - 3;
            self.toasts.drain(0..overflow);
        }
        cx.notify();

        // 5 秒后自动消失
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(5)).await;
            let _ = this.update(cx, |this, cx| {
                this.dismiss_toast(id, cx);
            });
        })
        .detach();
    }

    pub fn dismiss_toast(&mut self, id: u64, cx: &mut Context<Self>) {
        let before = self.toasts.len();
        self.toasts.retain(|t| t.id != id);
        if self.toasts.len() != before {
            cx.notify();
        }
    }

    pub fn handle_toast_action(&mut self, id: u64, action: ToastAction, cx: &mut Context<Self>) {
        self.dismiss_toast(id, cx);
        match action {
            ToastAction::UndoRemoveProject => self.undo_last_remove(cx),
        }
    }

    pub fn handle_confirm_action(&mut self, action: ConfirmAction, cx: &mut Context<Self>) {
        self.confirm_dialog = None;
        match action {
            ConfirmAction::RemovePinnedProject(path) => self.execute_remove_project(&path, cx),
            ConfirmAction::CloseDirtyTab(rel_path) => {
                self.files_state.close_tab(&rel_path);
                cx.notify();
            }
            ConfirmAction::DiscardGitFile { path, untracked } => {
                self.git_execute_discard_file(path, untracked, cx);
            }
            ConfirmAction::DiscardAllGitChanges => {
                self.git_execute_discard_all(cx);
            }
            ConfirmAction::DropGitStash { index } => {
                self.git_execute_drop_stash(index, cx);
            }
            ConfirmAction::DeleteGitBranch { name } => {
                self.git_execute_delete_branch(name, cx);
            }
        }
    }

    pub fn cancel_confirm_dialog(&mut self, cx: &mut Context<Self>) {
        self.confirm_dialog = None;
        cx.notify();
    }

    fn spawn_watch_listener(
        &self,
        rx: std::sync::mpsc::Receiver<WatchEvent>,
        cx: &mut Context<Self>,
    ) {
        let rx_shared = Arc::new(Mutex::new(rx));
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(250))
                    .await;
                let mut dirty_paths = Vec::new();
                if let Ok(guard) = rx_shared.lock() {
                    while let Ok(WatchEvent::ProjectDirty(path)) = guard.try_recv() {
                        dirty_paths.push(path);
                    }
                }
                if dirty_paths.is_empty() {
                    continue;
                }
                let updated = this.update(cx, |this, cx| {
                    let active_key = this.files_state.project_root.as_deref().map(path_compare_key);
                    for path in dirty_paths {
                        this.monitor.invalidate(&path);
                        this.refresh_single_project(&path, cx);
                        if active_key.as_deref() == Some(path_compare_key(&path).as_str()) {
                            this.refresh_files_workspace(cx);
                            this.refresh_git_workspace(cx);
                            this.refresh_steps_workspace(false, cx);
                        }
                    }
                });
                if updated.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    fn sync_watcher_roots(&mut self) {
        if let Some(watcher) = self.watcher.as_mut() {
            let paths: Vec<String> = self.store.projects().iter().map(|p| p.path.clone()).collect();
            watcher.set_watched_projects(&paths);
        }
    }

    pub fn active_project_entry(&self) -> Option<&ProjectEntry> {
        let selected = self.selected_project.as_deref()?;
        self.store.find_by_path(selected)
    }

    pub fn active_project_summary(&self) -> Option<&ProjectSummary> {
        let selected = self.selected_project.as_deref()?;
        self.summaries.get(&path_compare_key(selected))
    }

    pub fn select_project(&mut self, path: &str, cx: &mut Context<Self>) {
        self.select_project_inner(path, true, cx);
    }

    fn select_project_inner(&mut self, path: &str, record_nav: bool, cx: &mut Context<Self>) {
        if let Some(entry) = self.store.find_by_path(path).cloned() {
            let _ = self.store.touch_last_opened(&entry.path);
            self.overview_mode = false;
            self.selected_project = Some(entry.path.clone());
            self.persist_layout_now();
            self.sync_files_workspace_for_active_project(cx);
            self.sync_git_workspace_for_active_project(cx);
            self.sync_steps_workspace_for_active_project(cx);
            self.sync_chat_store_for_active_project();
            if let Some(watcher) = self.watcher.as_mut() {
                watcher.set_active_project(self.selected_project.as_deref());
            }
            if record_nav {
                self.nav_history.push(NavigationTarget::ProjectTopic {
                    project_path: entry.path,
                    topic: self.active_topic,
                });
            }
            cx.notify();
        }
    }

    pub fn select_topic(&mut self, topic: ActiveTopic, cx: &mut Context<Self>) {
        self.select_topic_inner(topic, true, cx);
    }

    fn select_topic_inner(&mut self, topic: ActiveTopic, record_nav: bool, cx: &mut Context<Self>) {
        let was_overview = self.overview_mode;
        self.overview_mode = false;
        if self.active_topic != topic || was_overview {
            self.active_topic = topic;
            self.persist_layout_now();
            if topic == ActiveTopic::Git {
                self.refresh_git_workspace(cx);
            } else if topic == ActiveTopic::Steps {
                self.refresh_steps_workspace(false, cx);
            }
            if record_nav
                && let Some(proj) = self.selected_project.clone()
            {
                self.nav_history.push(NavigationTarget::ProjectTopic {
                    project_path: proj,
                    topic,
                });
            }
            cx.notify();
        }
    }

    // ==================== 步骤 5 统一导航路由与历史栈 ====================

    pub fn navigate_to(&mut self, target: NavigationTarget, cx: &mut Context<Self>) {
        self.nav_history.push(target.clone());
        self.apply_navigation_target(target, cx);
    }

    pub fn navigate_back(&mut self, cx: &mut Context<Self>) {
        if let Some(target) = self.nav_history.back() {
            self.apply_navigation_target(target, cx);
        }
    }

    pub fn navigate_forward(&mut self, cx: &mut Context<Self>) {
        if let Some(target) = self.nav_history.forward() {
            self.apply_navigation_target(target, cx);
        }
    }

    pub fn open_command_palette(
        &mut self,
        mode: PaletteMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.palette_open = true;
        self.palette_mode = mode;
        self.palette_query.clear();
        self.palette_selected = 0;
        self.palette_input.update(cx, |input, cx| {
            input.clear(cx);
        });
        let focus = self.palette_input.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
        if mode == PaletteMode::CrossTopicSearch && self.files_state.file_index.is_none() {
            self.ensure_file_index_loaded(cx);
        }
        cx.notify();
    }

    pub fn close_command_palette(&mut self, cx: &mut Context<Self>) {
        self.palette_open = false;
        self.palette_query.clear();
        self.palette_selected = 0;
        cx.notify();
    }

    pub fn move_palette_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        let len = self.current_palette_entries().len();
        if len == 0 {
            self.palette_selected = 0;
            return;
        }
        let next = (self.palette_selected as isize + delta).rem_euclid(len as isize) as usize;
        self.palette_selected = next;
        cx.notify();
    }

    pub fn current_palette_entries(&self) -> Vec<PaletteEntry> {
        match self.palette_mode {
            PaletteMode::Commands => build_command_palette_entries(
                &self.palette_query,
                self.store.projects(),
                self.selected_project.as_deref(),
            ),
            PaletteMode::CrossTopicSearch => build_cross_topic_entries(
                &self.palette_query,
                self.store.projects(),
                self.selected_project.as_deref(),
                &self.steps_state.data,
                self.files_state.file_index.as_deref(),
                &self.git_state.history_rows,
            ),
        }
    }

    pub fn execute_palette_action(
        &mut self,
        action: PaletteAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_command_palette(cx);
        match action {
            PaletteAction::Navigate(target) => self.navigate_to(target, cx),
            PaletteAction::ToggleSidebar => self.toggle_sidebar(cx),
            PaletteAction::ToggleChatDrawer => self.toggle_chat_drawer(cx),
            PaletteAction::ToggleSplitFiles => self.toggle_split_files(cx),
            PaletteAction::RefreshAll => self.refresh_all_projects(true, cx),
            PaletteAction::FetchAll => self.fetch_all_projects(cx),
            PaletteAction::OpenAddProject => self.open_add_project_action(cx),
            PaletteAction::OpenSettings => self.open_settings_modal(SettingsTab::AiProviders, cx),
            PaletteAction::OpenShortcuts => self.toggle_shortcuts_modal(cx),
            PaletteAction::SwitchTheme(id) => self.set_theme(id, cx),
            PaletteAction::OpenQuickOpen => self.open_quick_open(window, cx),
            PaletteAction::OpenContentSearch => self.open_content_search_panel(window, cx),
        }
    }

    fn confirm_palette_selection_no_window(&mut self, cx: &mut Context<Self>) {
        let entries = self.current_palette_entries();
        if entries.is_empty() {
            return;
        }
        let idx = self.palette_selected.min(entries.len() - 1);
        let action = entries[idx].action.clone();
        self.close_command_palette(cx);
        match action {
            PaletteAction::Navigate(target) => self.navigate_to(target, cx),
            PaletteAction::ToggleSidebar => self.toggle_sidebar(cx),
            PaletteAction::ToggleChatDrawer => self.toggle_chat_drawer(cx),
            PaletteAction::ToggleSplitFiles => self.toggle_split_files(cx),
            PaletteAction::RefreshAll => self.refresh_all_projects(true, cx),
            PaletteAction::FetchAll => self.fetch_all_projects(cx),
            PaletteAction::OpenAddProject => self.open_add_project_action(cx),
            PaletteAction::OpenSettings => self.open_settings_modal(SettingsTab::AiProviders, cx),
            PaletteAction::OpenShortcuts => self.toggle_shortcuts_modal(cx),
            PaletteAction::SwitchTheme(id) => self.set_theme(id, cx),
            PaletteAction::OpenQuickOpen => {
                self.select_topic(ActiveTopic::Files, cx);
                self.files_state.quick_open_visible = true;
                self.ensure_file_index_loaded(cx);
                cx.notify();
            }
            PaletteAction::OpenContentSearch => {
                self.select_topic(ActiveTopic::Files, cx);
                self.files_state.left_panel_mode = FilesLeftPanelMode::Search;
                cx.notify();
            }
        }
    }

    fn ensure_project_selected_for_nav(&mut self, project_path: &str, cx: &mut Context<Self>) {
        let same = self
            .selected_project
            .as_deref()
            .is_some_and(|p| path_compare_key(p) == path_compare_key(project_path));
        if !same {
            self.select_project_inner(project_path, false, cx);
        }
    }

    fn apply_navigation_target(&mut self, target: NavigationTarget, cx: &mut Context<Self>) {
        match target {
            NavigationTarget::Overview => {
                self.overview_mode = true;
                cx.notify();
            }
            NavigationTarget::ProjectTopic {
                project_path,
                topic,
            } => {
                self.overview_mode = false;
                self.ensure_project_selected_for_nav(&project_path, cx);
                self.select_topic_inner(topic, false, cx);
            }
            NavigationTarget::StepSegment {
                project_path,
                step_id,
                segment_id,
                highlight_task,
            } => {
                self.ensure_project_selected_for_nav(&project_path, cx);
                self.select_topic_inner(ActiveTopic::Steps, false, cx);
                self.steps_state.sub_tab = StepsSubTab::Roadmap;
                self.steps_state.active_doc_rel = None;
                self.steps_state.selected_step_id = Some(step_id);
                if let Some(seg) = segment_id {
                    self.steps_state.expanded_segments.insert(seg);
                }
                self.steps_state.highlighted_task_id = highlight_task;
                cx.notify();
            }
            NavigationTarget::StepDoc {
                project_path,
                rel_path,
            } => {
                self.ensure_project_selected_for_nav(&project_path, cx);
                self.select_topic_inner(ActiveTopic::Steps, false, cx);
                self.steps_open_doc(rel_path, cx);
            }
            NavigationTarget::StepRegistry {
                project_path,
                sub_tab,
            } => {
                self.ensure_project_selected_for_nav(&project_path, cx);
                self.select_topic_inner(ActiveTopic::Steps, false, cx);
                self.steps_state.sub_tab = sub_tab;
                self.steps_state.active_doc_rel = None;
                cx.notify();
            }
            NavigationTarget::GitCommit {
                project_path,
                oid,
                branch_filter,
                file_filter,
            } => {
                self.ensure_project_selected_for_nav(&project_path, cx);
                self.select_topic_inner(ActiveTopic::Git, false, cx);
                self.git_state.sub_tab = GitSubTab::History;
                self.git_state.history_filter.branch = branch_filter;
                self.git_state.history_filter.file_path = file_filter.clone().unwrap_or_default();
                self.git_history_file_input.update(cx, |input, cx| {
                    input.set_text(file_filter.unwrap_or_default(), cx);
                });
                self.load_git_history(true, cx);
                if let Some(hash) = oid {
                    self.git_select_commit(hash, cx);
                }
                cx.notify();
            }
            NavigationTarget::GitChangeFile {
                project_path,
                rel_path,
            } => {
                self.ensure_project_selected_for_nav(&project_path, cx);
                self.select_topic_inner(ActiveTopic::Git, false, cx);
                self.git_state.sub_tab = GitSubTab::Changes;
                let st = &self.git_state.status;
                let group = if st.conflicted.iter().any(|c| c.path == rel_path) {
                    GitChangeGroup::Conflicted
                } else if st.staged.iter().any(|c| c.path == rel_path) {
                    GitChangeGroup::Staged
                } else if st.untracked.iter().any(|c| c.path == rel_path) {
                    GitChangeGroup::Untracked
                } else {
                    GitChangeGroup::Unstaged
                };
                self.git_select_change(rel_path, group, cx);
                cx.notify();
            }
            NavigationTarget::FileLocation {
                project_path,
                rel_path,
                line,
                open_in_split,
            } => {
                self.ensure_project_selected_for_nav(&project_path, cx);
                if open_in_split && self.active_topic != ActiveTopic::Files {
                    self.split_files_open = true;
                } else {
                    self.select_topic_inner(ActiveTopic::Files, false, cx);
                }
                if let Some(ln) = line {
                    self.open_file_at_line(&rel_path, ln, cx);
                } else {
                    self.open_file_in_tab(&rel_path, cx);
                }
            }
        }
    }

    // ==================== 步骤 6 大模型与设置中心方法 ====================

    pub fn open_settings_modal(&mut self, tab: SettingsTab, cx: &mut Context<Self>) {
        self.settings_open = true;
        self.settings_tab = tab;
        if tab == SettingsTab::SkillsCenter {
            self.refresh_skills_report(cx);
        }
        cx.notify();
    }

    pub fn open_skills_center(&mut self, cx: &mut Context<Self>) {
        self.open_settings_modal(SettingsTab::SkillsCenter, cx);
    }

    pub fn close_settings_modal(&mut self, cx: &mut Context<Self>) {
        self.settings_open = false;
        self.skill_diff_preview = None;
        cx.notify();
    }

    pub fn set_settings_tab(&mut self, tab: SettingsTab, cx: &mut Context<Self>) {
        self.settings_tab = tab;
        if tab == SettingsTab::SkillsCenter {
            self.refresh_skills_report(cx);
        }
        cx.notify();
    }

    pub fn settings_set_new_kind(&mut self, kind: AiProviderKind, cx: &mut Context<Self>) {
        self.settings_new_kind = kind;
        cx.notify();
    }

    pub fn settings_set_secret_use_dpapi(&mut self, use_dpapi: bool, cx: &mut Context<Self>) {
        self.settings_secret_use_dpapi = use_dpapi;
        cx.notify();
    }

    pub fn settings_test_profile_connectivity(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(profile) = self
            .ai_config
            .config()
            .profiles
            .iter()
            .find(|p| p.id == id)
            .cloned()
        else {
            return;
        };
        let resolved_key = self
            .secret_store
            .resolve_secret_ref(&profile.secret_ref)
            .ok()
            .flatten();
        let pid = profile.id.clone();
        self.profile_probe_results
            .insert(pid.clone(), "探活中...".to_string());
        cx.notify();

        let slot: Arc<Mutex<Option<ConnectivityResult>>> = Arc::new(Mutex::new(None));
        let worker_slot = Arc::clone(&slot);
        let _ = std::thread::Builder::new()
            .name("projects-mgr-ai-probe".to_string())
            .spawn(move || {
                let res = test_profile_connectivity(&profile, resolved_key.as_deref());
                if let Ok(mut guard) = worker_slot.lock() {
                    *guard = Some(res);
                }
            });

        cx.spawn(async move |this, cx| {
            let res = loop {
                if let Ok(mut guard) = slot.lock()
                    && let Some(r) = guard.take()
                {
                    break r;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(30))
                    .await;
            };
            let _ = this.update(cx, |this, cx| {
                let prefix = if res.ok { "✓ " } else { "✗ " };
                this.profile_probe_results
                    .insert(pid, format!("{prefix}{}", res.summary));
                cx.notify();
            });
        })
        .detach();
    }

    pub fn refresh_local_cli_detection(&mut self, cx: &mut Context<Self>) {
        let slot: Arc<Mutex<Option<Vec<DetectedCli>>>> = Arc::new(Mutex::new(None));
        let worker_slot = Arc::clone(&slot);
        let _ = std::thread::Builder::new()
            .name("projects-mgr-cli-detect".to_string())
            .spawn(move || {
                let detected = detect_local_clis();
                if let Ok(mut guard) = worker_slot.lock() {
                    *guard = Some(detected);
                }
            });

        cx.spawn(async move |this, cx| {
            let detected = loop {
                if let Ok(mut guard) = slot.lock()
                    && let Some(d) = guard.take()
                {
                    break d;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(30))
                    .await;
            };
            let _ = this.update(cx, |this, cx| {
                this.detected_clis = detected.clone();
                let _ = this.ai_config.seed_defaults_if_empty(&detected);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn settings_set_default_profile(&mut self, id: &str, cx: &mut Context<Self>) {
        let kind = self
            .ai_config
            .config()
            .profiles
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.kind);
        if let Some(k) = kind {
            if k == AiProviderKind::LocalCli {
                self.ai_config.config_mut().default_cli_profile_id = Some(id.to_string());
            } else {
                self.ai_config.config_mut().default_api_profile_id = Some(id.to_string());
            }
            let _ = self.ai_config.save();
            cx.notify();
        }
    }

    pub fn settings_remove_profile(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.ai_config.config_mut().remove_profile(id) {
            let _ = self.ai_config.save();
            self.profile_probe_results.remove(id);
            cx.notify();
        }
    }

    pub fn settings_add_profile(&mut self, cx: &mut Context<Self>) {
        let name = self.settings_name_input.read(cx).text().trim().to_string();
        let endpoint = self
            .settings_endpoint_input
            .read(cx)
            .text()
            .trim()
            .to_string();
        let model = self.settings_model_input.read(cx).text().trim().to_string();
        let secret = self
            .settings_secret_input
            .read(cx)
            .text()
            .trim()
            .to_string();

        if name.is_empty() || endpoint.is_empty() {
            self.push_toast(
                ToastKind::Warning,
                "请先填写配置名称与 CLI 命令或 Base URL",
                None,
                None,
                cx,
            );
            return;
        }

        let id = format!(
            "custom-{}",
            chrono::Utc::now().timestamp_millis()
        );
        let secret_ref = if !self.settings_new_kind.is_http() || secret.is_empty() {
            SecretRef::None
        } else if self.settings_secret_use_dpapi {
            let key_id = format!("key-{id}");
            if let Err(err) = self.secret_store.set_secret(&key_id, &secret) {
                self.push_toast(
                    ToastKind::Warning,
                    format!("DPAPI 加密保存 API Key 失败：{err}"),
                    None,
                    None,
                    cx,
                );
                return;
            }
            SecretRef::DpapiKey(key_id)
        } else {
            SecretRef::EnvVar(secret)
        };
        let profile = match self.settings_new_kind {
            AiProviderKind::LocalCli => AiProfile::new_local_cli(
                id,
                name,
                endpoint,
                vec!["{prompt}".to_string()],
            ),
            AiProviderKind::OpenAiCompat => AiProfile::new_openai_compat(
                id,
                name,
                endpoint,
                if model.is_empty() {
                    "gpt-4o-mini".to_string()
                } else {
                    model
                },
                secret_ref,
            ),
            AiProviderKind::Anthropic => AiProfile::new_anthropic(
                id,
                name,
                endpoint,
                if model.is_empty() {
                    "claude-sonnet-4-20250514".to_string()
                } else {
                    model
                },
                secret_ref,
            ),
        };

        self.ai_config.config_mut().upsert_profile(profile);
        if let Err(err) = self.ai_config.save() {
            self.push_toast(
                ToastKind::Warning,
                format!("保存模型配置失败：{err}"),
                None,
                None,
                cx,
            );
            return;
        }
        self.settings_name_input.update(cx, |i, cx| i.clear(cx));
        self.settings_endpoint_input.update(cx, |i, cx| i.clear(cx));
        self.settings_model_input.update(cx, |i, cx| i.clear(cx));
        self.settings_secret_input.update(cx, |i, cx| i.clear(cx));
        self.push_toast(ToastKind::Success, "已保存模型配置", None, None, cx);
        cx.notify();
    }

    // ==================== 步骤 6.2 .agents 技能管理中心方法 ====================

    fn active_skills_root(&self, scope: SkillScope) -> Option<PathBuf> {
        let proj = self.selected_project.as_deref().map(std::path::Path::new);
        resolve_skills_root(scope, proj)
    }

    pub fn refresh_skills_report(&mut self, cx: &mut Context<Self>) {
        if self.skills_scope == SkillScope::ProjectLocal && self.selected_project.is_none() {
            self.skills_scope = SkillScope::UserGlobal;
        }
        let Some(root) = self.active_skills_root(self.skills_scope) else {
            self.skills_report = None;
            cx.notify();
            return;
        };
        let report = scan_skills_in_root(self.skills_scope, &root, self.store.data_dir());
        self.skills_report = Some(report);
        cx.notify();
    }

    pub fn skills_set_scope(&mut self, scope: SkillScope, cx: &mut Context<Self>) {
        if scope == SkillScope::ProjectLocal && self.selected_project.is_none() {
            self.push_toast(
                ToastKind::Warning,
                "请先在左侧选中一个项目再切换项目级技能视图",
                None,
                None,
                cx,
            );
            return;
        }
        self.skills_scope = scope;
        self.skill_diff_preview = None;
        self.refresh_skills_report(cx);
    }

    pub fn skills_toggle_create_form(&mut self, cx: &mut Context<Self>) {
        self.skill_create_open = !self.skill_create_open;
        if self.skill_create_open {
            self.skill_import_open = false;
        }
        cx.notify();
    }

    pub fn skills_toggle_import_form(&mut self, cx: &mut Context<Self>) {
        self.skill_import_open = !self.skill_import_open;
        if self.skill_import_open {
            self.skill_create_open = false;
        }
        cx.notify();
    }

    pub fn skills_install_one(&mut self, skill_name: &str, cx: &mut Context<Self>) {
        let Some(root) = self.active_skills_root(self.skills_scope) else {
            return;
        };
        match install_bundled_skill(skill_name, &root, self.store.data_dir()) {
            Ok(_) => {
                self.push_toast(
                    ToastKind::Success,
                    format!("已安装核心技能「{skill_name}」到{}", self.skills_scope.short_label()),
                    None,
                    None,
                    cx,
                );
                self.refresh_skills_report(cx);
            }
            Err(err) => {
                self.push_toast(
                    ToastKind::Warning,
                    format!("安装技能失败：{err}"),
                    None,
                    None,
                    cx,
                );
            }
        }
    }

    pub fn skills_install_all_missing(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.active_skills_root(self.skills_scope) else {
            return;
        };
        match install_all_missing_bundled_skills(&root, self.store.data_dir()) {
            Ok(installed) if installed.is_empty() => {
                self.push_toast(ToastKind::Info, "当前作用域没有缺失的核心技能", None, None, cx);
            }
            Ok(installed) => {
                self.push_toast(
                    ToastKind::Success,
                    format!("已补齐 {} 个缺失技能：{}", installed.len(), installed.join("、")),
                    None,
                    None,
                    cx,
                );
                self.refresh_skills_report(cx);
            }
            Err(err) => {
                self.push_toast(
                    ToastKind::Warning,
                    format!("批量补齐失败：{err}"),
                    None,
                    None,
                    cx,
                );
            }
        }
    }

    pub fn skills_preview_update(&mut self, skill_name: &str, cx: &mut Context<Self>) {
        let Some(root) = self.active_skills_root(self.skills_scope) else {
            return;
        };
        match preview_skill_update_diffs(skill_name, &root, self.store.data_dir()) {
            Ok(preview) => {
                if preview.files.is_empty() {
                    self.push_toast(
                        ToastKind::Info,
                        format!("「{skill_name}」与内置标准版本内容完全一致"),
                        None,
                        None,
                        cx,
                    );
                    self.skill_diff_preview = None;
                } else {
                    self.skill_diff_selected_file = 0;
                    self.skill_diff_preview = Some(preview);
                }
                cx.notify();
            }
            Err(err) => {
                self.push_toast(
                    ToastKind::Warning,
                    format!("生成 Diff 预览失败：{err}"),
                    None,
                    None,
                    cx,
                );
            }
        }
    }

    pub fn skills_confirm_update(&mut self, skill_name: &str, cx: &mut Context<Self>) {
        let Some(root) = self.active_skills_root(self.skills_scope) else {
            return;
        };
        match update_skill_with_backup(skill_name, &root, self.store.data_dir()) {
            Ok(backup) => {
                self.skill_diff_preview = None;
                self.push_toast(
                    ToastKind::Success,
                    format!("已更新「{skill_name}」（旧版已备份：{}）", backup.created_label),
                    None,
                    None,
                    cx,
                );
                self.refresh_skills_report(cx);
            }
            Err(err) => {
                self.push_toast(
                    ToastKind::Warning,
                    format!("安全更新失败：{err}"),
                    None,
                    None,
                    cx,
                );
            }
        }
    }

    pub fn skills_rollback_one(&mut self, skill_name: &str, cx: &mut Context<Self>) {
        let Some(root) = self.active_skills_root(self.skills_scope) else {
            return;
        };
        match rollback_skill_from_latest_backup(skill_name, &root, self.store.data_dir()) {
            Ok(backup) => {
                self.skill_diff_preview = None;
                self.push_toast(
                    ToastKind::Success,
                    format!("已将「{skill_name}」回滚到备份 {}", backup.created_label),
                    None,
                    None,
                    cx,
                );
                self.refresh_skills_report(cx);
            }
            Err(err) => {
                self.push_toast(
                    ToastKind::Warning,
                    format!("回滚备份失败：{err}"),
                    None,
                    None,
                    cx,
                );
            }
        }
    }

    pub fn skills_submit_create_custom(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.active_skills_root(self.skills_scope) else {
            return;
        };
        let name = self.skill_create_name_input.read(cx).text().trim().to_string();
        let summary = self
            .skill_create_summary_input
            .read(cx)
            .text()
            .trim()
            .to_string();
        let trigger = self
            .skill_create_trigger_input
            .read(cx)
            .text()
            .trim()
            .to_string();
        match create_custom_skill(&name, &summary, &trigger, &root) {
            Ok(_) => {
                self.skill_create_name_input.update(cx, |i, cx| i.clear(cx));
                self.skill_create_summary_input.update(cx, |i, cx| i.clear(cx));
                self.skill_create_trigger_input.update(cx, |i, cx| i.clear(cx));
                self.skill_create_open = false;
                self.push_toast(
                    ToastKind::Success,
                    format!("已创建自定义技能「{name}」"),
                    None,
                    None,
                    cx,
                );
                self.refresh_skills_report(cx);
            }
            Err(err) => {
                self.push_toast(
                    ToastKind::Warning,
                    format!("新建 Skill 失败：{err}"),
                    None,
                    None,
                    cx,
                );
            }
        }
    }

    pub fn skills_submit_import_folder(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.active_skills_root(self.skills_scope) else {
            return;
        };
        let src = self.skill_import_path_input.read(cx).text().trim().to_string();
        let override_name = self.skill_import_name_input.read(cx).text().trim().to_string();
        let override_opt = if override_name.is_empty() {
            None
        } else {
            Some(override_name.as_str())
        };
        match import_skill_from_folder(std::path::Path::new(&src), &root, override_opt) {
            Ok(imported) => {
                self.skill_import_path_input.update(cx, |i, cx| i.clear(cx));
                self.skill_import_name_input.update(cx, |i, cx| i.clear(cx));
                self.skill_import_open = false;
                let dir_name = imported
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("skill");
                self.push_toast(
                    ToastKind::Success,
                    format!("已安全导入自定义技能「{dir_name}」"),
                    None,
                    None,
                    cx,
                );
                self.refresh_skills_report(cx);
            }
            Err(err) => {
                self.push_toast(
                    ToastKind::Warning,
                    format!("导入 Skill 失败：{err}"),
                    None,
                    None,
                    cx,
                );
            }
        }
    }

    pub fn skills_open_skill_md(&mut self, path: &std::path::Path, cx: &mut Context<Self>) {
        if let Some(proj) = self.selected_project.clone() {
            let proj_path = std::path::Path::new(&proj);
            if let Ok(rel) = path.strip_prefix(proj_path) {
                let rel_str = rel.to_string_lossy().replace('\\', "/");
                self.settings_open = false;
                self.navigate_to(
                    NavigationTarget::FileLocation {
                        project_path: proj,
                        rel_path: rel_str,
                        line: None,
                        open_in_split: false,
                    },
                    cx,
                );
                return;
            }
        }
        if let Err(err) = open_with_system_default(path) {
            self.push_toast(
                ToastKind::Warning,
                format!("打开 SKILL.md 失败：{err}"),
                None,
                None,
                cx,
            );
        }
    }

    /// 供 6.3 各工作流入口复用的前置 Skill 体检门禁：若已就绪直接执行，否则弹出温和补齐引导。
    pub fn ensure_skill_or_prompt(
        &mut self,
        skill_name: &str,
        action: PendingAiWorkflowAction,
        cx: &mut Context<Self>,
    ) {
        let proj = self.selected_project.as_deref().map(std::path::Path::new);
        let preflight = check_skill_availability(skill_name, self.store.data_dir(), proj);
        if preflight.available {
            self.execute_ai_workflow_action(action, cx);
        } else {
            let install_scope = preflight.recommended_scope;
            self.pending_skill_preflight = Some(PendingSkillPreflight {
                preflight,
                install_scope,
                action,
            });
            cx.notify();
        }
    }

    pub fn cancel_skill_preflight(&mut self, cx: &mut Context<Self>) {
        self.pending_skill_preflight = None;
        cx.notify();
    }

    pub fn confirm_skill_preflight_and_continue(&mut self, cx: &mut Context<Self>) {
        let Some(pending) = self.pending_skill_preflight.take() else {
            return;
        };
        let Some(root) = self.active_skills_root(pending.install_scope) else {
            self.push_toast(
                ToastKind::Warning,
                "无法解析目标 .agents/skills 目录",
                None,
                None,
                cx,
            );
            return;
        };
        match install_bundled_skill(&pending.preflight.skill_name, &root, self.store.data_dir()) {
            Ok(_) => {
                self.push_toast(
                    ToastKind::Success,
                    format!(
                        "已补齐核心技能「{}」，继续执行工作流",
                        pending.preflight.skill_name
                    ),
                    None,
                    None,
                    cx,
                );
                self.refresh_skills_report(cx);
                self.execute_ai_workflow_action(pending.action, cx);
            }
            Err(err) => {
                self.push_toast(
                    ToastKind::Warning,
                    format!("补齐技能失败：{err}"),
                    None,
                    None,
                    cx,
                );
            }
        }
    }

    /// 6.3 实际 AI 工作流分派入口：通过本地 CLI 通道在项目隔离工作目录下流式执行。
    pub fn execute_ai_workflow_action(
        &mut self,
        action: PendingAiWorkflowAction,
        cx: &mut Context<Self>,
    ) {
        let Some(project_path) = self.selected_project.clone() else {
            self.push_toast(
                ToastKind::Warning,
                "请先在左侧选中一个项目再触发 AI 工作流",
                None,
                None,
                cx,
            );
            return;
        };

        if self.ai_active_cancel.is_some() {
            self.push_toast(
                ToastKind::Warning,
                "当前已有 AI 工作流任务正在运行，请先等待完成或点击「中止任务」",
                None,
                None,
                cx,
            );
            self.ai_log_drawer_open = true;
            cx.notify();
            return;
        }

        let Some(profile) = self.ai_config.config().default_cli_profile().cloned() else {
            self.push_toast(
                ToastKind::Warning,
                "尚未配置可用的本机大模型 CLI（如 agy/claude/codex/gemini），已为你打开设置中心",
                None,
                None,
                cx,
            );
            self.open_settings_modal(SettingsTab::AiProviders, cx);
            return;
        };

        let root_path = PathBuf::from(&project_path);
        let (kind, label, target_id, prompt) = match action {
            PendingAiWorkflowAction::StepInit { normalize_existing } => {
                let clues = collect_step_init_clues(&root_path);
                let prompt = build_step_init_prompt(&root_path, &clues, normalize_existing);
                let lbl = if normalize_existing {
                    "/step-init 对齐规范".to_string()
                } else {
                    "/step-init 智能初始化".to_string()
                };
                (AiTaskKind::StepInit, lbl, "steps".to_string(), prompt)
            }
            PendingAiWorkflowAction::StepWork { target_id, title } => {
                let prompt = build_step_work_prompt(&target_id, &title);
                let lbl = format!("/step-work {target_id}");
                (AiTaskKind::StepWork, lbl, target_id, prompt)
            }
            PendingAiWorkflowAction::StepFinish { target_id, title } => {
                let prompt = build_step_finish_prompt(&target_id, &title);
                let lbl = format!("/step-finish {target_id}");
                (AiTaskKind::StepFinish, lbl, target_id, prompt)
            }
            PendingAiWorkflowAction::StepDesign {
                ext_id,
                title,
                summary,
            } => {
                let prompt = build_step_design_prompt(&ext_id, &title, &summary);
                let lbl = format!("/step-design {ext_id}");
                (AiTaskKind::StepDesign, lbl, ext_id, prompt)
            }
            PendingAiWorkflowAction::GitAutoCommit { push_after } => {
                let prompt = build_auto_commit_prompt(push_after);
                let lbl = if push_after {
                    "AI 自动分步提交并推送".to_string()
                } else {
                    "AI 自动分步提交".to_string()
                };
                (
                    AiTaskKind::GitAutoCommit,
                    lbl,
                    "git".to_string(),
                    prompt,
                )
            }
        };

        self.launch_ai_workflow_task(project_path, profile, kind, label, target_id, prompt, cx);
    }

    #[allow(clippy::too_many_arguments)]
    fn launch_ai_workflow_task(
        &mut self,
        project_path: String,
        profile: AiProfile,
        kind: AiTaskKind,
        label: String,
        target_id: String,
        prompt: String,
        cx: &mut Context<Self>,
    ) {
        let record = AiTaskRecord::new_running(
            project_path.clone(),
            kind,
            label.clone(),
            target_id,
            prompt.clone(),
        );
        let task_id = record.id.clone();
        self.ai_tasks.push(record);
        self.ai_selected_task_id = Some(task_id.clone());
        self.ai_log_drawer_open = true;
        self.status_notice = format!("AI 任务运行中：{label}");

        let cancel = new_cancel_token();
        self.ai_active_cancel = Some((task_id.clone(), Arc::clone(&cancel)));
        let _ = save_task_history(self.store.data_dir(), &self.ai_tasks);
        cx.notify();

        let (tx, rx) = std::sync::mpsc::channel::<AiStreamEvent>();
        let data_dir = self.store.data_dir().join("ai_logs");
        let req = AiRunRequest {
            timeout_secs: profile.timeout_secs.max(120),
            profile,
            api_key: None,
            working_dir: PathBuf::from(&project_path),
            system_prompt: None,
            user_prompt: prompt,
        };

        let _ = std::thread::Builder::new()
            .name(format!("projects-mgr-ai-{task_id}"))
            .spawn(move || {
                let _ = run_ai_request_streaming(req, cancel, Some(&data_dir), |ev| {
                    let _ = tx.send(ev);
                });
            });

        let finish_project = project_path;
        let finish_label = label;
        let task_id_poll = task_id;

        cx.spawn(async move |this, cx| {
            let mut finished = false;
            while !finished {
                let mut batch = Vec::new();
                while let Ok(ev) = rx.try_recv() {
                    batch.push(ev);
                }
                if !batch.is_empty() {
                    let _ = this.update(cx, |this, cx| {
                        let mut need_refresh = false;
                        for ev in batch {
                            match ev {
                                AiStreamEvent::Started => {
                                    if let Some(rec) =
                                        this.ai_tasks.iter_mut().find(|r| r.id == task_id_poll)
                                    {
                                        rec.output_log.push_str("[已启动本地 CLI 流式任务]\n");
                                    }
                                }
                                AiStreamEvent::Stage(stage) => {
                                    if let Some(rec) =
                                        this.ai_tasks.iter_mut().find(|r| r.id == task_id_poll)
                                    {
                                        rec.output_log.push_str(&format!("[阶段] {stage}\n"));
                                    }
                                    this.status_notice = format!("{finish_label} · {stage}");
                                }
                                AiStreamEvent::Chunk(chunk) => {
                                    if let Some(rec) =
                                        this.ai_tasks.iter_mut().find(|r| r.id == task_id_poll)
                                    {
                                        rec.output_log.push_str(&chunk);
                                    }
                                }
                                AiStreamEvent::Finished { elapsed_ms, .. } => {
                                    if let Some(rec) =
                                        this.ai_tasks.iter_mut().find(|r| r.id == task_id_poll)
                                    {
                                        rec.status = AiTaskStatus::Succeeded;
                                        rec.exit_code = Some(0);
                                        rec.finished_at =
                                            Some(chrono::Local::now().format("%H:%M:%S").to_string());
                                        rec.output_log.push_str(&format!(
                                            "\n[完成] 耗时 {:.1} 秒\n",
                                            elapsed_ms as f64 / 1000.0
                                        ));
                                    }
                                    this.ai_active_cancel = None;
                                    this.status_notice = format!("已完成：{finish_label}");
                                    this.push_toast(
                                        ToastKind::Success,
                                        format!("AI 任务已完成：{finish_label}"),
                                        None,
                                        None,
                                        cx,
                                    );
                                    need_refresh = true;
                                    finished = true;
                                }
                                AiStreamEvent::Failed(err) => {
                                    if let Some(rec) =
                                        this.ai_tasks.iter_mut().find(|r| r.id == task_id_poll)
                                    {
                                        rec.status = AiTaskStatus::Failed;
                                        rec.error_summary = Some(err.clone());
                                        rec.finished_at =
                                            Some(chrono::Local::now().format("%H:%M:%S").to_string());
                                        rec.output_log.push_str(&format!("\n[失败] {err}\n"));
                                    }
                                    this.ai_active_cancel = None;
                                    this.status_notice = format!("任务失败：{finish_label}");
                                    this.push_toast(
                                        ToastKind::Warning,
                                        format!("AI 任务失败：{err}"),
                                        None,
                                        None,
                                        cx,
                                    );
                                    need_refresh = true;
                                    finished = true;
                                }
                                AiStreamEvent::Cancelled => {
                                    if let Some(rec) =
                                        this.ai_tasks.iter_mut().find(|r| r.id == task_id_poll)
                                    {
                                        rec.status = AiTaskStatus::Cancelled;
                                        rec.finished_at =
                                            Some(chrono::Local::now().format("%H:%M:%S").to_string());
                                        rec.output_log.push_str("\n[已由用户中止]\n");
                                    }
                                    this.ai_active_cancel = None;
                                    this.status_notice = format!("已中止：{finish_label}");
                                    this.push_toast(
                                        ToastKind::Info,
                                        format!("已中止 AI 任务：{finish_label}"),
                                        None,
                                        None,
                                        cx,
                                    );
                                    need_refresh = true;
                                    finished = true;
                                }
                            }
                        }
                        if need_refresh {
                            let _ = save_task_history(this.store.data_dir(), &this.ai_tasks);
                            this.refresh_single_project(&finish_project, cx);
                            if this
                                .selected_project
                                .as_deref()
                                .is_some_and(|p| path_compare_key(p) == path_compare_key(&finish_project))
                            {
                                this.refresh_steps_workspace(true, cx);
                                this.refresh_git_workspace(cx);
                            }
                        }
                        cx.notify();
                    });
                }
                if !finished {
                    cx.background_executor()
                        .timer(Duration::from_millis(35))
                        .await;
                }
            }
        })
        .detach();
    }

    pub fn ai_cancel_running_task(&mut self, cx: &mut Context<Self>) {
        if let Some((_, token)) = self.ai_active_cancel.as_ref() {
            token.store(true, Ordering::SeqCst);
            self.status_notice = "正在中止 AI 任务并清理子进程树...".to_string();
            cx.notify();
        }
    }

    pub fn ai_rerun_task(&mut self, task_id: &str, cx: &mut Context<Self>) {
        let Some(rec) = self.ai_tasks.iter().find(|r| r.id == task_id).cloned() else {
            return;
        };
        if self.ai_active_cancel.is_some() {
            self.push_toast(
                ToastKind::Warning,
                "当前已有任务在运行，请先中止后再重跑",
                None,
                None,
                cx,
            );
            return;
        }
        let Some(profile) = self.ai_config.config().default_cli_profile().cloned() else {
            self.open_settings_modal(SettingsTab::AiProviders, cx);
            return;
        };
        self.launch_ai_workflow_task(
            rec.project_path,
            profile,
            rec.kind,
            rec.label,
            rec.target_id,
            rec.prompt,
            cx,
        );
    }

    pub fn ai_toggle_log_drawer(&mut self, cx: &mut Context<Self>) {
        self.ai_log_drawer_open = !self.ai_log_drawer_open;
        cx.notify();
    }

    pub fn ai_select_task(&mut self, task_id: String, cx: &mut Context<Self>) {
        self.ai_selected_task_id = Some(task_id);
        cx.notify();
    }

    pub fn active_project_tasks(&self) -> Vec<&AiTaskRecord> {
        let Some(proj) = self.selected_project.as_deref() else {
            return Vec::new();
        };
        let key = path_compare_key(proj);
        self.ai_tasks
            .iter()
            .rev()
            .filter(|r| path_compare_key(&r.project_path) == key)
            .collect()
    }

    pub fn running_task_for_project(&self, project_path: &str) -> Option<&AiTaskRecord> {
        let key = path_compare_key(project_path);
        self.ai_tasks
            .iter()
            .rev()
            .find(|r| r.status == AiTaskStatus::Running && path_compare_key(&r.project_path) == key)
    }

    // ==================== 步骤 6.3.2 Git AI 助手方法 ====================

    pub fn git_toggle_auto_commit_push(&mut self, cx: &mut Context<Self>) {
        self.git_auto_commit_push = !self.git_auto_commit_push;
        cx.notify();
    }

    pub fn git_trigger_ai_auto_commit(&mut self, cx: &mut Context<Self>) {
        let push_after = self.git_auto_commit_push;
        self.ensure_skill_or_prompt(
            "auto-commit",
            PendingAiWorkflowAction::GitAutoCommit { push_after },
            cx,
        );
    }

    /// 仅读取当前已暂存 Diff 并流式回填中文提交标题与正文（绝不自动执行 git commit 或 push）。
    pub fn git_ai_generate_commit_message(&mut self, cx: &mut Context<Self>) {
        if self.git_ai_generating_msg {
            return;
        }
        let Some(root_str) = self.git_state.project_root.clone() else {
            return;
        };
        if self.git_state.status.staged.is_empty() {
            self.push_toast(
                ToastKind::Warning,
                "当前没有已暂存（Staged）的改动，请先暂存文件后再生成提交语",
                None,
                None,
                cx,
            );
            return;
        }
        let Some(profile) = self
            .ai_config
            .config()
            .default_api_profile()
            .or_else(|| self.ai_config.config().default_cli_profile())
            .cloned()
        else {
            self.push_toast(
                ToastKind::Warning,
                "请先在设置中心配置 HTTP API 或本机 CLI 模型后再生成提交语",
                None,
                None,
                cx,
            );
            self.open_settings_modal(SettingsTab::AiProviders, cx);
            return;
        };
        let api_key = if profile.kind.is_http() {
            self.secret_store.resolve_secret_ref(&profile.secret_ref).ok().flatten()
        } else {
            None
        };
        let step_ctx = self
            .steps_state
            .git_tracker
            .current_segment_id
            .clone()
            .map(|seg| format!("分支 {}（分段 {seg}）", self.git_state.status.display_branch()));

        self.git_ai_generating_msg = true;
        self.status_notice = "正在根据已暂存 Diff 生成规范中文提交语...".to_string();
        cx.notify();

        let (tx, rx) = std::sync::mpsc::channel::<AiStreamEvent>();
        let data_dir = self.store.data_dir().join("ai_logs");
        let cancel = new_cancel_token();

        let _ = std::thread::Builder::new()
            .name("projects-mgr-ai-commit-msg".to_string())
            .spawn(move || {
                let root = PathBuf::from(&root_str);
                let staged_diff = match crate::git::run_git_text(
                    &root,
                    &["diff", "--cached", "--no-color"],
                    true,
                ) {
                    Ok(diff) if !diff.trim().is_empty() => diff,
                    Ok(_) => {
                        let _ = tx.send(AiStreamEvent::Failed(
                            "已暂存区没有文本差异内容，无法生成提交语".to_string(),
                        ));
                        return;
                    }
                    Err(err) => {
                        let _ = tx.send(AiStreamEvent::Failed(format!("读取已暂存 Diff 失败：{err}")));
                        return;
                    }
                };
                let (sys, usr) = build_commit_message_prompt(&staged_diff, step_ctx.as_deref());
                let req = AiRunRequest {
                    timeout_secs: profile.timeout_secs.max(60),
                    profile,
                    api_key,
                    working_dir: root,
                    system_prompt: Some(sys),
                    user_prompt: usr,
                };
                let _ = run_ai_request_streaming(req, cancel, Some(&data_dir), |ev| {
                    let _ = tx.send(ev);
                });
            });

        cx.spawn(async move |this, cx| {
            let mut accumulated = String::new();
            let mut done = false;
            while !done {
                let mut batch = Vec::new();
                while let Ok(ev) = rx.try_recv() {
                    batch.push(ev);
                }
                if !batch.is_empty() {
                    let _ = this.update(cx, |this, cx| {
                        for ev in batch {
                            match ev {
                                AiStreamEvent::Chunk(chunk) => {
                                    accumulated.push_str(&chunk);
                                    let (subj, body) = parse_generated_commit_message(&accumulated);
                                    this.git_state.commit_subject = subj.clone();
                                    this.git_state.commit_body = body.clone();
                                    this.git_commit_subject_input
                                        .update(cx, |i, cx| i.set_text(subj, cx));
                                    this.git_commit_body_input
                                        .update(cx, |i, cx| i.set_text(body, cx));
                                }
                                AiStreamEvent::Finished { full_text, .. } => {
                                    let final_raw = if full_text.trim().is_empty() {
                                        accumulated.as_str()
                                    } else {
                                        full_text.as_str()
                                    };
                                    let (subj, body) = parse_generated_commit_message(final_raw);
                                    this.git_state.commit_subject = subj.clone();
                                    this.git_state.commit_body = body.clone();
                                    this.git_commit_subject_input
                                        .update(cx, |i, cx| i.set_text(subj, cx));
                                    this.git_commit_body_input
                                        .update(cx, |i, cx| i.set_text(body, cx));
                                    this.git_ai_generating_msg = false;
                                    this.status_notice =
                                        "已回填 AI 生成的提交语（未自动提交，请审阅后点击提交）"
                                            .to_string();
                                    this.push_toast(
                                        ToastKind::Success,
                                        "已回填中文提交语，审阅修改后可点击提交",
                                        None,
                                        None,
                                        cx,
                                    );
                                    done = true;
                                }
                                AiStreamEvent::Failed(err) => {
                                    this.git_ai_generating_msg = false;
                                    this.status_notice = "生成提交语失败".to_string();
                                    this.push_toast(
                                        ToastKind::Warning,
                                        format!("生成提交语失败：{err}"),
                                        None,
                                        None,
                                        cx,
                                    );
                                    done = true;
                                }
                                AiStreamEvent::Cancelled => {
                                    this.git_ai_generating_msg = false;
                                    done = true;
                                }
                                AiStreamEvent::Started | AiStreamEvent::Stage(_) => {}
                            }
                        }
                        cx.notify();
                    });
                }
                if !done {
                    cx.background_executor()
                        .timer(Duration::from_millis(35))
                        .await;
                }
            }
        })
        .detach();
    }

    pub fn git_ai_explain_current_diff(&mut self, cx: &mut Context<Self>) {
        if self.git_ai_explain_running {
            return;
        }
        let Some(root_str) = self.git_state.project_root.clone() else {
            return;
        };
        let Some(diff) = self.git_state.working_diff.as_ref() else {
            self.push_toast(
                ToastKind::Warning,
                "请先在左侧点选一个变更文件查看 Diff 后再调用 AI 解读",
                None,
                None,
                cx,
            );
            return;
        };
        let Some(profile) = self
            .ai_config
            .config()
            .default_api_profile()
            .or_else(|| self.ai_config.config().default_cli_profile())
            .cloned()
        else {
            self.push_toast(
                ToastKind::Warning,
                "请先在设置中心配置大模型 Profile",
                None,
                None,
                cx,
            );
            self.open_settings_modal(SettingsTab::AiProviders, cx);
            return;
        };
        let file_path = diff.file_path.clone();
        let mut diff_text = String::new();
        for hunk in &diff.hunks {
            diff_text.push_str(&hunk.header);
            diff_text.push('\n');
            for line in &hunk.lines {
                let prefix = match line.kind {
                    crate::git::DiffLineKind::Added => '+',
                    crate::git::DiffLineKind::Removed => '-',
                    crate::git::DiffLineKind::Context => ' ',
                    crate::git::DiffLineKind::Meta => '@',
                };
                diff_text.push(prefix);
                diff_text.push_str(&line.text);
                diff_text.push('\n');
            }
        }
        let api_key = if profile.kind.is_http() {
            self.secret_store.resolve_secret_ref(&profile.secret_ref).ok().flatten()
        } else {
            None
        };

        self.git_ai_explain_running = true;
        self.git_ai_explain_text = Some("正在用大白话解读当前文件变更...".to_string());
        cx.notify();

        let (tx, rx) = std::sync::mpsc::channel::<AiStreamEvent>();
        let data_dir = self.store.data_dir().join("ai_logs");
        let cancel = new_cancel_token();
        let (sys, usr) = build_diff_explain_prompt(&file_path, &diff_text);

        let _ = std::thread::Builder::new()
            .name("projects-mgr-ai-explain-diff".to_string())
            .spawn(move || {
                let req = AiRunRequest {
                    timeout_secs: profile.timeout_secs.max(60),
                    profile,
                    api_key,
                    working_dir: PathBuf::from(&root_str),
                    system_prompt: Some(sys),
                    user_prompt: usr,
                };
                let _ = run_ai_request_streaming(req, cancel, Some(&data_dir), |ev| {
                    let _ = tx.send(ev);
                });
            });

        cx.spawn(async move |this, cx| {
            let mut accumulated = String::new();
            let mut done = false;
            while !done {
                let mut batch = Vec::new();
                while let Ok(ev) = rx.try_recv() {
                    batch.push(ev);
                }
                if !batch.is_empty() {
                    let _ = this.update(cx, |this, cx| {
                        for ev in batch {
                            match ev {
                                AiStreamEvent::Chunk(chunk) => {
                                    accumulated.push_str(&chunk);
                                    this.git_ai_explain_text = Some(accumulated.clone());
                                }
                                AiStreamEvent::Finished { full_text, .. } => {
                                    this.git_ai_explain_running = false;
                                    this.git_ai_explain_text = Some(if full_text.trim().is_empty() {
                                        accumulated.clone()
                                    } else {
                                        full_text
                                    });
                                    done = true;
                                }
                                AiStreamEvent::Failed(err) => {
                                    this.git_ai_explain_running = false;
                                    this.git_ai_explain_text = Some(format!("AI 解读失败：{err}"));
                                    done = true;
                                }
                                AiStreamEvent::Cancelled => {
                                    this.git_ai_explain_running = false;
                                    done = true;
                                }
                                AiStreamEvent::Started | AiStreamEvent::Stage(_) => {}
                            }
                        }
                        cx.notify();
                    });
                }
                if !done {
                    cx.background_executor()
                        .timer(Duration::from_millis(35))
                        .await;
                }
            }
        })
        .detach();
    }

    pub fn git_dismiss_ai_explain(&mut self, cx: &mut Context<Self>) {
        self.git_ai_explain_text = None;
        self.git_ai_explain_running = false;
        cx.notify();
    }

    // ==================== 步骤 6.4 右侧上下文 AI 对话抽屉方法 ====================

    pub fn sync_chat_store_for_active_project(&mut self) {
        self.chat_context_chips.clear();
        if let Some(proj) = self.selected_project.as_deref() {
            self.chat_store = load_project_chat_store(self.store.data_dir(), proj);
        } else {
            self.chat_store = ProjectChatStore::default();
        }
    }

    pub fn toggle_chat_drawer(&mut self, cx: &mut Context<Self>) {
        self.chat_drawer_open = !self.chat_drawer_open;
        self.persist_layout_now();
        cx.notify();
    }

    pub fn start_chat_resize(&mut self, cx: &mut Context<Self>) {
        self.is_resizing_chat = true;
        cx.notify();
    }

    pub fn active_chat_profile(&self) -> Option<&AiProfile> {
        let cfg = self.ai_config.config();
        if let Some(id) = self.chat_profile_id.as_deref()
            && let Some(p) = cfg.profiles.iter().find(|p| p.id == id)
        {
            return Some(p);
        }
        cfg.default_api_profile()
            .or_else(|| cfg.default_cli_profile())
            .or_else(|| cfg.profiles.first())
    }

    pub fn chat_cycle_profile(&mut self, cx: &mut Context<Self>) {
        let profiles = &self.ai_config.config().profiles;
        if profiles.is_empty() {
            return;
        }
        let cur_idx = self
            .active_chat_profile()
            .and_then(|p| profiles.iter().position(|x| x.id == p.id))
            .unwrap_or(0);
        let next = &profiles[(cur_idx + 1) % profiles.len()];
        self.chat_profile_id = Some(next.id.clone());
        cx.notify();
    }

    pub fn chat_new_session(&mut self, cx: &mut Context<Self>) {
        self.chat_store.create_new_session();
        if !self.chat_store.project_path.is_empty() {
            let _ = save_project_chat_store(self.store.data_dir(), &self.chat_store);
        }
        cx.notify();
    }

    pub fn chat_select_session(&mut self, session_id: String, cx: &mut Context<Self>) {
        self.chat_store.active_session_id = Some(session_id);
        if !self.chat_store.project_path.is_empty() {
            let _ = save_project_chat_store(self.store.data_dir(), &self.chat_store);
        }
        cx.notify();
    }

    pub fn chat_clear_active_session(&mut self, cx: &mut Context<Self>) {
        self.chat_store.clear_active_session();
        if !self.chat_store.project_path.is_empty() {
            let _ = save_project_chat_store(self.store.data_dir(), &self.chat_store);
        }
        cx.notify();
    }

    pub fn attach_chat_context_chip(&mut self, chip: ChatContextChip, cx: &mut Context<Self>) {
        let label = chip.label.clone();
        let was_truncated = chip.truncated;
        let added = attach_context_chip_dedup(&mut self.chat_context_chips, chip);
        if !self.chat_drawer_open {
            self.chat_drawer_open = true;
            self.persist_layout_now();
        }
        let msg = if was_truncated {
            format!("已加入 AI 上下文「{label}」（内容较长已自动温和截断）")
        } else if added {
            format!("已加入 AI 上下文「{label}」")
        } else {
            format!("已更新 AI 上下文「{label}」（自动去重）")
        };
        self.push_toast(ToastKind::Info, msg, None, None, cx);
        cx.notify();
    }

    pub fn chat_remove_context_chip(&mut self, chip_id: &str, cx: &mut Context<Self>) {
        self.chat_context_chips.retain(|c| c.id != chip_id);
        cx.notify();
    }

    pub fn chat_attach_active_file(&mut self, cx: &mut Context<Self>) {
        let Some(tab) = self.files_state.active_tab() else {
            self.push_toast(ToastKind::Warning, "当前没有打开的文件标签", None, None, cx);
            return;
        };
        let rel = tab.rel_path.clone();
        let raw_text = tab.text_content.as_deref().unwrap_or("");
        let (kind, detail, content) = if let Some(line) = tab.highlight_line {
            let lines: Vec<&str> = raw_text.lines().collect();
            let start = line.saturating_sub(25).max(1);
            let end = (line + 25).min(lines.len().max(1));
            let slice = lines
                .get(start.saturating_sub(1)..end.min(lines.len()))
                .unwrap_or(&[])
                .iter()
                .enumerate()
                .map(|(i, l)| format!("{}: {l}", start + i))
                .collect::<Vec<_>>()
                .join("\n");
            (
                ChatContextKind::CodeSelection,
                format!("（第 {start}～{end} 行）"),
                slice,
            )
        } else {
            (ChatContextKind::File, String::new(), raw_text.to_string())
        };
        let chip = ChatContextChip::new(format!("file:{rel}"), kind, rel, detail, &content);
        self.attach_chat_context_chip(chip, cx);
    }

    pub fn chat_attach_current_git_diff(&mut self, cx: &mut Context<Self>) {
        let Some(diff) = self.git_state.working_diff.as_ref() else {
            self.push_toast(
                ToastKind::Warning,
                "请先在 Git 变更区选择一个文件查看 Diff",
                None,
                None,
                cx,
            );
            return;
        };
        let file_path = diff.file_path.clone();
        let mut text = String::new();
        for hunk in &diff.hunks {
            text.push_str(&hunk.header);
            text.push('\n');
            for line in &hunk.lines {
                let prefix = match line.kind {
                    crate::git::DiffLineKind::Added => '+',
                    crate::git::DiffLineKind::Removed => '-',
                    crate::git::DiffLineKind::Context => ' ',
                    crate::git::DiffLineKind::Meta => '@',
                };
                text.push(prefix);
                text.push_str(&line.text);
                text.push('\n');
            }
        }
        let chip = ChatContextChip::new(
            format!("diff:{file_path}"),
            ChatContextKind::GitDiff,
            format!("{file_path} Diff"),
            format!("(+{} / -{})", diff.additions, diff.deletions),
            &text,
        );
        self.attach_chat_context_chip(chip, cx);
    }

    pub fn chat_attach_selected_commit(&mut self, cx: &mut Context<Self>) {
        let Some(detail) = self.git_state.selected_commit_detail.as_ref() else {
            return;
        };
        let short: String = detail.hash.chars().take(7).collect();
        let files_list = detail
            .files
            .iter()
            .map(|f| format!("- {} ({})", f.path, f.status))
            .collect::<Vec<_>>()
            .join("\n");
        let body = format!(
            "提交：{} ({})\n作者：{}\n标题：{}\n\n{}\n\n涉及文件：\n{}",
            detail.hash, short, detail.author_name, detail.subject, detail.body, files_list
        );
        let chip = ChatContextChip::new(
            format!("commit:{short}"),
            ChatContextKind::GitCommit,
            format!("提交 {short}"),
            detail.subject.clone(),
            &body,
        );
        self.attach_chat_context_chip(chip, cx);
    }

    pub fn chat_attach_step_segment(
        &mut self,
        seg_id: String,
        title: String,
        summary: String,
        cx: &mut Context<Self>,
    ) {
        let chip = ChatContextChip::new(
            format!("step:{seg_id}"),
            ChatContextKind::StepSegment,
            format!("分段 {seg_id}"),
            title.clone(),
            &format!("分段 {seg_id}：{title}\n\n{summary}"),
        );
        self.attach_chat_context_chip(chip, cx);
    }

    pub fn chat_attach_fix_item(
        &mut self,
        id: String,
        title: String,
        content: String,
        cx: &mut Context<Self>,
    ) {
        let chip = ChatContextChip::new(
            format!("fix:{id}"),
            ChatContextKind::FixItem,
            format!("待修复 {id}"),
            title,
            &content,
        );
        self.attach_chat_context_chip(chip, cx);
    }

    pub fn chat_stop_streaming(&mut self, cx: &mut Context<Self>) {
        if let Some(cancel) = self.chat_cancel.as_ref() {
            cancel.store(true, Ordering::SeqCst);
        }
        cx.notify();
    }

    pub fn chat_send_message(&mut self, cx: &mut Context<Self>) {
        if self.chat_streaming {
            return;
        }
        let question = self.chat_input.read(cx).text().trim().to_string();
        if question.is_empty() {
            return;
        }
        let Some(project_path) = self.selected_project.clone() else {
            self.push_toast(
                ToastKind::Warning,
                "请先在左侧选中一个项目再向 AI 助手提问",
                None,
                None,
                cx,
            );
            return;
        };
        let Some(profile) = self.active_chat_profile().cloned() else {
            self.push_toast(
                ToastKind::Warning,
                "尚未配置可用的大模型 Profile，已为你打开设置中心",
                None,
                None,
                cx,
            );
            self.open_settings_modal(SettingsTab::AiProviders, cx);
            return;
        };

        let project_name = self
            .active_project_entry()
            .map(|e| e.name.clone())
            .unwrap_or_else(|| "当前项目".to_string());

        let chips = std::mem::take(&mut self.chat_context_chips);
        let chip_labels: Vec<String> = chips
            .iter()
            .map(|c| format!("[{}] {}", c.kind.short_tag(), c.label))
            .collect();

        let history_snapshot = self
            .chat_store
            .active_session()
            .map(|s| s.messages.clone())
            .unwrap_or_default();

        let (sys_prompt, user_prompt, any_truncated) =
            compose_chat_prompt(&project_name, &history_snapshot, &chips, &question);

        if any_truncated {
            self.push_toast(
                ToastKind::Info,
                "附带上下文总长度超过 12,000 字符，已自动温和截断",
                None,
                None,
                cx,
            );
        }

        // 记录用户消息并清空输入框
        self.chat_store.project_path = project_path.clone();
        let session = self.chat_store.ensure_active_session_mut();
        if session.messages.is_empty() {
            let short_title: String = question.chars().take(18).collect();
            session.title = short_title;
        }
        session.updated_at = chrono::Local::now().format("%m-%d %H:%M").to_string();
        session
            .messages
            .push(ChatMessage::new(ChatRole::User, question, chip_labels));
        let _ = save_project_chat_store(self.store.data_dir(), &self.chat_store);

        self.chat_input.update(cx, |i, cx| i.clear(cx));
        self.chat_streaming = true;
        self.chat_stream_buffer.clear();
        let cancel = new_cancel_token();
        self.chat_cancel = Some(Arc::clone(&cancel));
        cx.notify();

        let api_key = if profile.kind.is_http() {
            self.secret_store.resolve_secret_ref(&profile.secret_ref).ok().flatten()
        } else {
            None
        };
        let log_dir = self.store.data_dir().join("ai_logs");
        let (tx, rx) = std::sync::mpsc::channel::<AiStreamEvent>();

        let _ = std::thread::Builder::new()
            .name("projects-mgr-ai-chat".to_string())
            .spawn(move || {
                let req = AiRunRequest {
                    timeout_secs: profile.timeout_secs.max(90),
                    profile,
                    api_key,
                    working_dir: PathBuf::from(&project_path),
                    system_prompt: Some(sys_prompt),
                    user_prompt,
                };
                let _ = run_ai_request_streaming(req, cancel, Some(&log_dir), |ev| {
                    let _ = tx.send(ev);
                });
            });

        cx.spawn(async move |this, cx| {
            let mut done = false;
            while !done {
                let mut batch = Vec::new();
                while let Ok(ev) = rx.try_recv() {
                    batch.push(ev);
                }
                if !batch.is_empty() {
                    let _ = this.update(cx, |this, cx| {
                        for ev in batch {
                            match ev {
                                AiStreamEvent::Chunk(chunk) => {
                                    this.chat_stream_buffer.push_str(&chunk);
                                }
                                AiStreamEvent::Finished { full_text, .. } => {
                                    let reply = if full_text.trim().is_empty() {
                                        this.chat_stream_buffer.clone()
                                    } else {
                                        full_text
                                    };
                                    this.chat_streaming = false;
                                    this.chat_cancel = None;
                                    this.chat_stream_buffer.clear();
                                    let sess = this.chat_store.ensure_active_session_mut();
                                    sess.updated_at =
                                        chrono::Local::now().format("%m-%d %H:%M").to_string();
                                    sess.messages.push(ChatMessage::new(
                                        ChatRole::Assistant,
                                        reply,
                                        Vec::new(),
                                    ));
                                    let _ = save_project_chat_store(
                                        this.store.data_dir(),
                                        &this.chat_store,
                                    );
                                    done = true;
                                }
                                AiStreamEvent::Cancelled => {
                                    let partial = this.chat_stream_buffer.trim().to_string();
                                    this.chat_streaming = false;
                                    this.chat_cancel = None;
                                    this.chat_stream_buffer.clear();
                                    if !partial.is_empty() {
                                        let sess = this.chat_store.ensure_active_session_mut();
                                        sess.messages.push(ChatMessage::new(
                                            ChatRole::Assistant,
                                            format!("{partial}\n\n（已停止生成）"),
                                            Vec::new(),
                                        ));
                                        let _ = save_project_chat_store(
                                            this.store.data_dir(),
                                            &this.chat_store,
                                        );
                                    }
                                    done = true;
                                }
                                AiStreamEvent::Failed(err) => {
                                    this.chat_streaming = false;
                                    this.chat_cancel = None;
                                    this.chat_stream_buffer.clear();
                                    this.push_toast(
                                        ToastKind::Warning,
                                        format!("AI 对话调用失败：{err}"),
                                        None,
                                        None,
                                        cx,
                                    );
                                    done = true;
                                }
                                AiStreamEvent::Started | AiStreamEvent::Stage(_) => {}
                            }
                        }
                        cx.notify();
                    });
                }
                if !done {
                    cx.background_executor()
                        .timer(Duration::from_millis(35))
                        .await;
                }
            }
        })
        .detach();
    }

    // ==================== 步骤 4 开发步骤专题方法 ====================

    pub fn sync_steps_workspace_for_active_project(&mut self, cx: &mut Context<Self>) {
        let active = self.selected_project.clone();
        self.steps_state.sync_project(active.as_deref());
        if active.is_some() {
            self.refresh_steps_workspace(true, cx);
        }
    }

    pub fn refresh_steps_workspace(&mut self, force: bool, cx: &mut Context<Self>) {
        let Some(root_str) = self.steps_state.project_root.clone() else {
            return;
        };
        let target_key = path_compare_key(&root_str);
        let prev_sig = self.steps_state.data.signature;
        let had_steps = self.steps_state.data.has_steps_dir;
        self.steps_state.loading = true;
        cx.notify();

        type StepsRefreshResult = (StepsWorkspaceData, StepGitTrackerData);
        let slot: Arc<Mutex<Option<StepsRefreshResult>>> = Arc::new(Mutex::new(None));
        let worker_slot = Arc::clone(&slot);

        let _ = std::thread::Builder::new()
            .name("projects-mgr-steps-parse".to_string())
            .spawn(move || {
                let root_path = std::path::Path::new(&root_str);
                let parsed = parse_steps_workspace(root_path);
                let tracker = build_step_git_tracker(root_path, &parsed);
                if let Ok(mut guard) = worker_slot.lock() {
                    *guard = Some((parsed, tracker));
                }
            });

        cx.spawn(async move |this, cx| {
            let (parsed, tracker) = loop {
                if let Ok(mut guard) = slot.lock()
                    && let Some(d) = guard.take()
                {
                    break d;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(20))
                    .await;
            };
            let _ = this.update(cx, |this, cx| {
                if !this
                    .steps_state
                    .project_root
                    .as_deref()
                    .is_some_and(|p| path_compare_key(p) == target_key)
                {
                    return;
                }
                this.steps_state.loading = false;
                this.steps_state.git_tracker = tracker;
                if force || parsed.has_steps_dir != had_steps || parsed.signature != prev_sig {
                    this.steps_state.data = parsed;
                    this.steps_state.reconcile_selection();
                    if let (Some(root_p), Some(rel)) = (
                        this.steps_state.project_root.as_deref(),
                        this.steps_state.active_doc_rel.as_deref(),
                    ) && let Ok(abs) = crate::files::assert_inside_root(std::path::Path::new(root_p), rel)
                        && let Ok(fresh_text) = std::fs::read_to_string(&abs)
                    {
                        this.steps_state.active_doc_content = Some(fresh_text);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn select_steps_sub_tab(&mut self, tab: StepsSubTab, cx: &mut Context<Self>) {
        self.steps_state.sub_tab = tab;
        self.steps_state.active_doc_rel = None;
        cx.notify();
    }

    pub fn steps_set_filter_mode(&mut self, mode: StepsFilterMode, cx: &mut Context<Self>) {
        self.steps_state.filter_mode = mode;
        if mode == StepsFilterMode::Completed {
            self.steps_state.show_completed_steps = true;
        }
        cx.notify();
    }

    pub fn steps_jump_to_segment(
        &mut self,
        step_id: u32,
        seg_id: String,
        cx: &mut Context<Self>,
    ) {
        self.steps_state.sub_tab = StepsSubTab::Roadmap;
        self.steps_state.active_doc_rel = None;
        self.steps_state.selected_step_id = Some(step_id);
        self.steps_state.expanded_segments.insert(seg_id);
        cx.notify();
    }

    pub fn steps_select_step(&mut self, step_id: u32, cx: &mut Context<Self>) {
        self.steps_state.selected_step_id = Some(step_id);
        self.steps_state.active_doc_rel = None;
        cx.notify();
    }

    pub fn steps_toggle_completed_group(&mut self, cx: &mut Context<Self>) {
        self.steps_state.show_completed_steps = !self.steps_state.show_completed_steps;
        cx.notify();
    }

    pub fn steps_toggle_segment(&mut self, seg_id: String, cx: &mut Context<Self>) {
        self.steps_state.toggle_segment_expanded(&seg_id);
        cx.notify();
    }

    pub fn steps_open_doc(&mut self, rel_path: String, cx: &mut Context<Self>) {
        let Some(root_str) = self.steps_state.project_root.clone() else {
            return;
        };
        let root = std::path::Path::new(&root_str);
        let abs = match crate::files::assert_inside_root(root, &rel_path) {
            Ok(p) => p,
            Err(err) => {
                self.push_toast(
                    ToastKind::Warning,
                    format!("无法打开文档：{err}"),
                    None,
                    None,
                    cx,
                );
                return;
            }
        };
        match std::fs::read_to_string(&abs) {
            Ok(content) => {
                if let Some(prev) = self.steps_state.active_doc_rel.clone()
                    && prev != rel_path
                    && self.steps_state.doc_history.last() != Some(&prev)
                {
                    self.steps_state.doc_history.push(prev);
                }
                self.steps_state.active_doc_rel = Some(rel_path);
                self.steps_state.active_doc_content = Some(content);
                cx.notify();
            }
            Err(err) => {
                self.push_toast(
                    ToastKind::Warning,
                    format!("读取文档失败：{err}"),
                    None,
                    None,
                    cx,
                );
            }
        }
    }

    pub fn steps_handle_doc_link(&mut self, rel_path: String, cx: &mut Context<Self>) {
        if rel_path.to_ascii_lowercase().ends_with(".md") {
            self.steps_open_doc(rel_path, cx);
        } else {
            self.select_topic(ActiveTopic::Files, cx);
            self.open_file_in_tab(&rel_path, cx);
        }
    }

    pub fn steps_doc_back(&mut self, cx: &mut Context<Self>) {
        let Some(prev) = self.steps_state.doc_history.pop() else {
            return;
        };
        let Some(root_str) = self.steps_state.project_root.clone() else {
            return;
        };
        if let Ok(abs) = crate::files::assert_inside_root(std::path::Path::new(&root_str), &prev)
            && let Ok(content) = std::fs::read_to_string(&abs)
        {
            self.steps_state.active_doc_rel = Some(prev);
            self.steps_state.active_doc_content = Some(content);
            cx.notify();
        }
    }

    pub fn steps_close_doc(&mut self, cx: &mut Context<Self>) {
        self.steps_state.active_doc_rel = None;
        self.steps_state.active_doc_content = None;
        self.steps_state.doc_history.clear();
        cx.notify();
    }

    pub fn steps_toggle_doc_toc(&mut self, cx: &mut Context<Self>) {
        self.steps_state.doc_show_toc = !self.steps_state.doc_show_toc;
        cx.notify();
    }

    pub fn steps_toggle_doc_source(&mut self, cx: &mut Context<Self>) {
        self.steps_state.doc_show_source = !self.steps_state.doc_show_source;
        cx.notify();
    }

    pub fn steps_set_fixes_status_filter(
        &mut self,
        status: Option<FixStatus>,
        cx: &mut Context<Self>,
    ) {
        self.steps_state.fixes_status_filter = status;
        cx.notify();
    }

    pub fn steps_set_fixes_priority_filter(
        &mut self,
        priority: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.steps_state.fixes_priority_filter = priority;
        cx.notify();
    }

    pub fn steps_toggle_fix_expanded(&mut self, fix_id: String, cx: &mut Context<Self>) {
        self.steps_state.toggle_fix_expanded(&fix_id);
        cx.notify();
    }

    pub fn steps_highlight_extension(&mut self, ext_id: u32, cx: &mut Context<Self>) {
        self.steps_state.highlighted_extension_id = Some(ext_id);
        self.push_toast(
            ToastKind::Info,
            format!("已定位并高亮外置拓展 #{ext_id}"),
            None,
            None,
            cx,
        );
        cx.notify();
    }

    pub fn steps_toggle_promoted_extensions(&mut self, cx: &mut Context<Self>) {
        self.steps_state.show_promoted_extensions = !self.steps_state.show_promoted_extensions;
        cx.notify();
    }

    pub fn steps_set_notes_group_mode(&mut self, mode: NoteGroupMode, cx: &mut Context<Self>) {
        self.steps_state.notes_group_mode = mode;
        cx.notify();
    }

    pub fn steps_toggle_completed_step_notes(&mut self, cx: &mut Context<Self>) {
        self.steps_state.show_completed_step_notes = !self.steps_state.show_completed_step_notes;
        cx.notify();
    }

    pub fn steps_toggle_task_commit_body(&mut self, oid: String, cx: &mut Context<Self>) {
        if self.steps_state.expanded_task_commit_oids.contains(&oid) {
            self.steps_state.expanded_task_commit_oids.remove(&oid);
        } else {
            self.steps_state.expanded_task_commit_oids.insert(oid);
        }
        cx.notify();
    }

    pub fn git_toggle_only_step_commits(&mut self, cx: &mut Context<Self>) {
        self.git_state.history_only_step_commits = !self.git_state.history_only_step_commits;
        cx.notify();
    }

    pub fn git_prefill_commit_subject(&mut self, prefix: String, cx: &mut Context<Self>) {
        self.git_state.commit_subject = prefix.clone();
        self.git_commit_subject_input
            .update(cx, |input, cx| input.set_text(prefix, cx));
        cx.notify();
    }

    pub fn git_open_diff_source_file(
        &mut self,
        rel_path: String,
        line: Option<usize>,
        cx: &mut Context<Self>,
    ) {
        let Some(root_str) = self.git_state.project_root.clone() else {
            return;
        };
        let root = std::path::Path::new(&root_str);
        match crate::files::assert_inside_root(root, &rel_path) {
            Ok(abs) if abs.is_file() => {
                self.navigate_to(
                    NavigationTarget::FileLocation {
                        project_path: root_str,
                        rel_path,
                        line,
                        open_in_split: self.split_files_open,
                    },
                    cx,
                );
            }
            _ => {
                self.push_toast(
                    ToastKind::Warning,
                    format!("文件已删除或不在当前工作区，无法打开原文件：{rel_path}"),
                    None,
                    None,
                    cx,
                );
            }
        }
    }

    // ==================== 步骤 3 Git 管理专题方法 ====================

    pub fn sync_git_workspace_for_active_project(&mut self, cx: &mut Context<Self>) {
        let active = self.selected_project.clone();
        self.git_state.sync_project(active.as_deref());
        self.git_commit_subject_input
            .update(cx, |input, cx| input.clear(cx));
        self.git_commit_body_input
            .update(cx, |input, cx| input.clear(cx));
        self.git_history_keyword_input
            .update(cx, |input, cx| input.clear(cx));
        self.git_history_file_input
            .update(cx, |input, cx| input.clear(cx));
        if active.is_some() {
            self.refresh_git_workspace(cx);
        }
    }

    pub fn select_git_sub_tab(&mut self, tab: GitSubTab, cx: &mut Context<Self>) {
        self.git_state.sub_tab = tab;
        if tab == GitSubTab::History && self.git_state.history_rows.is_empty() {
            self.load_git_history(false, cx);
        } else if tab == GitSubTab::BranchesStash && self.git_state.branches.is_empty() {
            self.load_git_branches_and_stashes(cx);
        }
        cx.notify();
    }

    pub fn refresh_git_workspace(&mut self, cx: &mut Context<Self>) {
        let Some(root_str) = self.git_state.project_root.clone() else {
            return;
        };
        let target_key = path_compare_key(&root_str);
        self.git_state.loading_status = true;
        cx.notify();

        let slot: Arc<Mutex<Option<anyhow::Result<GitWorkingStatus>>>> = Arc::new(Mutex::new(None));
        let worker_slot = Arc::clone(&slot);

        let _ = std::thread::Builder::new()
            .name("projects-mgr-git-status".to_string())
            .spawn(move || {
                let res = get_working_status(std::path::Path::new(&root_str));
                if let Ok(mut guard) = worker_slot.lock() {
                    *guard = Some(res);
                }
            });

        cx.spawn(async move |this, cx| {
            let outcome = loop {
                if let Ok(mut guard) = slot.lock()
                    && let Some(r) = guard.take()
                {
                    break r;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(25))
                    .await;
            };
            let _ = this.update(cx, |this, cx| {
                if !this
                    .git_state
                    .project_root
                    .as_deref()
                    .is_some_and(|p| path_compare_key(p) == target_key)
                {
                    return;
                }
                this.git_state.loading_status = false;
                match outcome {
                    Ok(st) => {
                        this.git_state.status = st;
                        this.git_state.last_error = None;
                        this.git_state.reconcile_selected_change();
                        this.load_selected_working_diff(cx);
                        if this.git_state.sub_tab == GitSubTab::History {
                            this.load_git_history(false, cx);
                        } else if this.git_state.sub_tab == GitSubTab::BranchesStash {
                            this.load_git_branches_and_stashes(cx);
                        }
                    }
                    Err(err) => {
                        this.git_state.last_error = Some(err.to_string());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn git_select_commit(&mut self, hash: String, cx: &mut Context<Self>) {
        self.git_state.selected_commit_hash = Some(hash.clone());
        self.git_state.selected_commit_file = None;
        self.git_state.commit_file_diff = None;
        self.load_selected_commit_detail(hash, cx);
        cx.notify();
    }

    pub fn load_git_history(&mut self, append: bool, cx: &mut Context<Self>) {
        let Some(root_str) = self.git_state.project_root.clone() else {
            return;
        };
        let target_key = path_compare_key(&root_str);
        self.git_state.history_generation = self.git_state.history_generation.wrapping_add(1);
        let gen_id = self.git_state.history_generation;

        if !append {
            self.git_state.history_filter.skip = 0;
        } else {
            self.git_state.history_filter.skip = self.git_state.history_rows.len();
        }
        let filter = self.git_state.history_filter.clone();
        self.git_state.history_loading = true;
        cx.notify();

        type HistoryPageResult = anyhow::Result<(Vec<CommitSummary>, bool)>;
        let slot: Arc<Mutex<Option<HistoryPageResult>>> = Arc::new(Mutex::new(None));
        let worker_slot = Arc::clone(&slot);

        let _ = std::thread::Builder::new()
            .name("projects-mgr-git-history".to_string())
            .spawn(move || {
                let res = get_commit_history(std::path::Path::new(&root_str), &filter);
                if let Ok(mut guard) = worker_slot.lock() {
                    *guard = Some(res);
                }
            });

        cx.spawn(async move |this, cx| {
            let outcome = loop {
                if let Ok(mut guard) = slot.lock()
                    && let Some(r) = guard.take()
                {
                    break r;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(25))
                    .await;
            };
            let _ = this.update(cx, |this, cx| {
                if this.git_state.history_generation != gen_id {
                    return;
                }
                if !this
                    .git_state
                    .project_root
                    .as_deref()
                    .is_some_and(|p| path_compare_key(p) == target_key)
                {
                    return;
                }
                this.git_state.history_loading = false;
                match outcome {
                    Ok((new_commits, has_more)) => {
                        let mut all_commits: Vec<CommitSummary> = if append {
                            this.git_state
                                .history_rows
                                .iter()
                                .map(|r| r.commit.clone())
                                .collect()
                        } else {
                            Vec::new()
                        };
                        all_commits.extend(new_commits);
                        let head_oid = this.git_state.status.head_oid.clone();
                        let rows = build_commit_graph(all_commits, head_oid.as_deref());
                        let max_lanes = rows
                            .iter()
                            .map(|r| r.lanes_count)
                            .max()
                            .unwrap_or(2)
                            .clamp(2, 9);
                        this.git_state.history_rows = rows;
                        this.git_state.history_max_lanes = max_lanes;
                        this.git_state.history_has_more = has_more;
                        this.git_state.last_error = None;
                        if this.git_state.selected_commit_hash.is_none()
                            && let Some(first) = this.git_state.history_rows.first()
                        {
                            let h = first.commit.hash.clone();
                            this.git_select_commit(h, cx);
                        }
                    }
                    Err(err) => {
                        this.git_state.last_error = Some(err.to_string());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn load_selected_commit_detail(&mut self, hash: String, cx: &mut Context<Self>) {
        let Some(root_str) = self.git_state.project_root.clone() else {
            return;
        };
        let target_key = path_compare_key(&root_str);
        self.git_state.commit_detail_generation =
            self.git_state.commit_detail_generation.wrapping_add(1);
        let gen_id = self.git_state.commit_detail_generation;
        self.git_state.loading_commit_detail = true;

        let slot: Arc<Mutex<Option<anyhow::Result<CommitDetail>>>> = Arc::new(Mutex::new(None));
        let worker_slot = Arc::clone(&slot);

        let _ = std::thread::Builder::new()
            .name("projects-mgr-git-commit-detail".to_string())
            .spawn(move || {
                let res = get_commit_detail(std::path::Path::new(&root_str), &hash);
                if let Ok(mut guard) = worker_slot.lock() {
                    *guard = Some(res);
                }
            });

        cx.spawn(async move |this, cx| {
            let outcome = loop {
                if let Ok(mut guard) = slot.lock()
                    && let Some(r) = guard.take()
                {
                    break r;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(20))
                    .await;
            };
            let _ = this.update(cx, |this, cx| {
                if this.git_state.commit_detail_generation != gen_id {
                    return;
                }
                if !this
                    .git_state
                    .project_root
                    .as_deref()
                    .is_some_and(|p| path_compare_key(p) == target_key)
                {
                    return;
                }
                this.git_state.loading_commit_detail = false;
                match outcome {
                    Ok(detail) => {
                        let first_file = detail.files.first().map(|f| f.path.clone());
                        let commit_hash = detail.hash.clone();
                        this.git_state.selected_commit_detail = Some(detail);
                        if let Some(fp) = first_file {
                            this.git_select_commit_file(commit_hash, fp, cx);
                        }
                    }
                    Err(err) => {
                        this.git_state.selected_commit_detail = None;
                        this.git_state.last_error = Some(err.to_string());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn git_select_commit_file(
        &mut self,
        commit_hash: String,
        rel_path: String,
        cx: &mut Context<Self>,
    ) {
        let Some(root_str) = self.git_state.project_root.clone() else {
            return;
        };
        let target_key = path_compare_key(&root_str);
        self.git_state.selected_commit_file = Some(rel_path.clone());
        self.git_state.loading_commit_diff = true;
        let ignore_ws = self.git_state.diff_ignore_whitespace;
        let expected_hash = commit_hash.clone();
        let expected_path = rel_path.clone();

        let slot: Arc<Mutex<Option<anyhow::Result<ParsedFileDiff>>>> = Arc::new(Mutex::new(None));
        let worker_slot = Arc::clone(&slot);

        let _ = std::thread::Builder::new()
            .name("projects-mgr-git-commit-diff".to_string())
            .spawn(move || {
                let res = get_commit_file_diff(
                    std::path::Path::new(&root_str),
                    &commit_hash,
                    &rel_path,
                    ignore_ws,
                );
                if let Ok(mut guard) = worker_slot.lock() {
                    *guard = Some(res);
                }
            });

        cx.spawn(async move |this, cx| {
            let outcome = loop {
                if let Ok(mut guard) = slot.lock()
                    && let Some(r) = guard.take()
                {
                    break r;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(20))
                    .await;
            };
            let _ = this.update(cx, |this, cx| {
                if !this
                    .git_state
                    .project_root
                    .as_deref()
                    .is_some_and(|p| path_compare_key(p) == target_key)
                {
                    return;
                }
                if this.git_state.selected_commit_hash.as_deref() != Some(expected_hash.as_str())
                    || this.git_state.selected_commit_file.as_deref()
                        != Some(expected_path.as_str())
                {
                    return;
                }
                this.git_state.loading_commit_diff = false;
                this.git_state.commit_file_diff = outcome.ok();
                cx.notify();
            });
        })
        .detach();
    }

    pub fn git_toggle_group(&mut self, group: GitChangeGroup, cx: &mut Context<Self>) {
        self.git_state.toggle_group_collapsed(group);
        cx.notify();
    }

    pub fn git_select_change(&mut self, path: String, group: GitChangeGroup, cx: &mut Context<Self>) {
        self.git_state.selected_change = Some(SelectedGitChange { path, group });
        self.load_selected_working_diff(cx);
        cx.notify();
    }

    pub fn git_set_diff_mode(&mut self, mode: DiffViewMode, cx: &mut Context<Self>) {
        if self.git_state.diff_mode != mode {
            self.git_state.diff_mode = mode;
            cx.notify();
        }
    }

    pub fn git_toggle_diff_ignore_whitespace(&mut self, cx: &mut Context<Self>) {
        self.git_state.diff_ignore_whitespace = !self.git_state.diff_ignore_whitespace;
        self.load_selected_working_diff(cx);
        if let (Some(h), Some(f)) = (
            self.git_state.selected_commit_hash.clone(),
            self.git_state.selected_commit_file.clone(),
        ) {
            self.git_select_commit_file(h, f, cx);
        }
        cx.notify();
    }

    pub fn git_set_history_branch_scope(
        &mut self,
        branch: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.git_state.history_filter.branch = branch;
        self.git_apply_history_filter(cx);
    }

    pub fn git_apply_history_filter(&mut self, cx: &mut Context<Self>) {
        self.git_state.selected_commit_hash = None;
        self.git_state.selected_commit_detail = None;
        self.git_state.selected_commit_file = None;
        self.git_state.commit_file_diff = None;
        self.load_git_history(false, cx);
    }

    pub fn git_clear_history_filter(&mut self, cx: &mut Context<Self>) {
        self.git_state.history_filter.branch = None;
        self.git_state.history_filter.keyword.clear();
        self.git_state.history_filter.file_path.clear();
        self.git_history_keyword_input
            .update(cx, |input, cx| input.clear(cx));
        self.git_history_file_input
            .update(cx, |input, cx| input.clear(cx));
        self.git_apply_history_filter(cx);
    }

    pub fn git_copy_commit_hash(&mut self, hash: String, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(hash.clone()));
        let short: String = hash.chars().take(7).collect();
        self.push_toast(
            ToastKind::Info,
            format!("已复制完整提交哈希（{short}）"),
            None,
            None,
            cx,
        );
    }

    pub fn load_git_branches_and_stashes(&mut self, cx: &mut Context<Self>) {
        let Some(root_str) = self.git_state.project_root.clone() else {
            return;
        };
        let target_key = path_compare_key(&root_str);
        type BranchStashBundle = (Vec<BranchInfo>, Vec<WorktreeInfo>, Vec<StashEntry>);
        let slot: Arc<Mutex<Option<BranchStashBundle>>> = Arc::new(Mutex::new(None));
        let worker_slot = Arc::clone(&slot);

        let _ = std::thread::Builder::new()
            .name("projects-mgr-git-branches".to_string())
            .spawn(move || {
                let p = std::path::Path::new(&root_str);
                let branches = list_branches(p).unwrap_or_default();
                let worktrees = list_worktrees(p).unwrap_or_default();
                let stashes = list_stashes(p).unwrap_or_default();
                if let Ok(mut guard) = worker_slot.lock() {
                    *guard = Some((branches, worktrees, stashes));
                }
            });

        cx.spawn(async move |this, cx| {
            let bundle = loop {
                if let Ok(mut guard) = slot.lock()
                    && let Some(b) = guard.take()
                {
                    break b;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(25))
                    .await;
            };
            let _ = this.update(cx, |this, cx| {
                if this
                    .git_state
                    .project_root
                    .as_deref()
                    .is_some_and(|p| path_compare_key(p) == target_key)
                {
                    this.git_state.branches = bundle.0;
                    this.git_state.worktrees = bundle.1;
                    this.git_state.stashes = bundle.2;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn git_checkout_branch(&mut self, name: String, is_remote: bool, cx: &mut Context<Self>) {
        let label = format!("已切换到分支：{name}");
        self.run_git_write_op(
            "checkout",
            Some(label),
            move |root| checkout_branch(&root, &name, is_remote),
            cx,
        );
    }

    pub fn git_create_new_branch(&mut self, cx: &mut Context<Self>) {
        let name = self.git_state.new_branch_draft.trim().to_string();
        if name.is_empty() {
            self.push_toast(ToastKind::Warning, "请先输入新分支名", None, None, cx);
            return;
        }
        self.git_state.new_branch_draft.clear();
        self.git_new_branch_input
            .update(cx, |input, cx| input.clear(cx));
        let label = format!("已新建并切换到分支：{name}");
        self.run_git_write_op(
            "create-branch",
            Some(label),
            move |root| create_branch(&root, &name, true),
            cx,
        );
    }

    pub fn git_prompt_delete_branch(&mut self, name: String, cx: &mut Context<Self>) {
        self.confirm_dialog = Some(ConfirmDialogState {
            title: "安全删除已合入分支".to_string(),
            message: format!(
                "确定使用安全模式（git branch -d）删除本地分支「{name}」吗？若该分支仍有未合入提交，Git 会自动拒绝删除以保护代码。"
            ),
            confirm_label: "安全删除".to_string(),
            dangerous: true,
            action: ConfirmAction::DeleteGitBranch { name },
        });
        cx.notify();
    }

    fn git_execute_delete_branch(&mut self, name: String, cx: &mut Context<Self>) {
        let label = format!("已安全删除分支：{name}");
        self.run_git_write_op(
            "delete-branch",
            Some(label),
            move |root| delete_branch_safe(&root, &name),
            cx,
        );
    }

    pub fn git_stash_save(&mut self, cx: &mut Context<Self>) {
        let msg = self.git_state.stash_message_draft.trim().to_string();
        self.git_state.stash_message_draft.clear();
        self.git_stash_message_input
            .update(cx, |input, cx| input.clear(cx));
        self.run_git_write_op(
            "stash-save",
            Some("已将当前改动存入 Stash".to_string()),
            move |root| stash_save(&root, &msg, true),
            cx,
        );
    }

    pub fn git_stash_apply(&mut self, index: usize, cx: &mut Context<Self>) {
        self.run_git_write_op(
            "stash-apply",
            Some(format!("已应用 stash@{{{index}}}")),
            move |root| stash_apply(&root, index),
            cx,
        );
    }

    pub fn git_stash_pop(&mut self, index: usize, cx: &mut Context<Self>) {
        self.run_git_write_op(
            "stash-pop",
            Some(format!("已弹出 stash@{{{index}}}")),
            move |root| stash_pop(&root, index),
            cx,
        );
    }

    pub fn git_prompt_drop_stash(&mut self, index: usize, cx: &mut Context<Self>) {
        self.confirm_dialog = Some(ConfirmDialogState {
            title: "确认删除 Stash 条目".to_string(),
            message: format!("确定删除 stash@{{{index}}} 吗？删除后该条暂存改动将无法恢复。"),
            confirm_label: "确认删除".to_string(),
            dangerous: true,
            action: ConfirmAction::DropGitStash { index },
        });
        cx.notify();
    }

    fn git_execute_drop_stash(&mut self, index: usize, cx: &mut Context<Self>) {
        self.run_git_write_op(
            "stash-drop",
            Some(format!("已删除 stash@{{{index}}}")),
            move |root| stash_drop(&root, index),
            cx,
        );
    }

    pub fn git_fetch_current_repo(&mut self, cx: &mut Context<Self>) {
        let Some(root_str) = self.git_state.project_root.clone() else {
            return;
        };
        if self.git_state.fetching_repo {
            return;
        }
        self.git_state.fetching_repo = true;
        cx.notify();

        let root_for_refresh = root_str.clone();
        let slot: Arc<Mutex<Option<FetchRepoResult>>> = Arc::new(Mutex::new(None));
        let worker_slot = Arc::clone(&slot);

        let _ = std::thread::Builder::new()
            .name("projects-mgr-git-fetch".to_string())
            .spawn(move || {
                let res = fetch_repo(std::path::Path::new(&root_str));
                if let Ok(mut guard) = worker_slot.lock() {
                    *guard = Some(res);
                }
            });

        cx.spawn(async move |this, cx| {
            let res = loop {
                if let Ok(mut guard) = slot.lock()
                    && let Some(r) = guard.take()
                {
                    break r;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(35))
                    .await;
            };
            let _ = this.update(cx, |this, cx| {
                this.git_state.fetching_repo = false;
                match res {
                    FetchRepoResult::Fetched => {
                        this.monitor.invalidate(&root_for_refresh);
                        this.refresh_single_project(&root_for_refresh, cx);
                        this.refresh_git_workspace(cx);
                        this.push_toast(ToastKind::Success, "远端 Fetch 完成", None, None, cx);
                    }
                    FetchRepoResult::SkippedNoRemote => {
                        this.push_toast(
                            ToastKind::Info,
                            "当前仓库未配置远端，已安静跳过 Fetch",
                            None,
                            None,
                            cx,
                        );
                    }
                    FetchRepoResult::Failed(err) => {
                        this.git_state.last_error = Some(err.clone());
                        this.push_toast(
                            ToastKind::Warning,
                            format!("Fetch 失败：{err}"),
                            None,
                            None,
                            cx,
                        );
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn git_push_current_repo(&mut self, cx: &mut Context<Self>) {
        let Some(root_str) = self.git_state.project_root.clone() else {
            return;
        };
        if self.git_state.pushing_repo {
            return;
        }
        self.git_state.pushing_repo = true;
        cx.notify();

        let root_for_refresh = root_str.clone();
        let slot: Arc<Mutex<Option<anyhow::Result<String>>>> = Arc::new(Mutex::new(None));
        let worker_slot = Arc::clone(&slot);

        let _ = std::thread::Builder::new()
            .name("projects-mgr-git-push".to_string())
            .spawn(move || {
                let res = push_branch_safe(std::path::Path::new(&root_str));
                if let Ok(mut guard) = worker_slot.lock() {
                    *guard = Some(res);
                }
            });

        cx.spawn(async move |this, cx| {
            let res = loop {
                if let Ok(mut guard) = slot.lock()
                    && let Some(r) = guard.take()
                {
                    break r;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(35))
                    .await;
            };
            let _ = this.update(cx, |this, cx| {
                this.git_state.pushing_repo = false;
                match res {
                    Ok(msg) => {
                        this.monitor.invalidate(&root_for_refresh);
                        this.refresh_single_project(&root_for_refresh, cx);
                        this.refresh_git_workspace(cx);
                        this.push_toast(ToastKind::Success, msg, None, None, cx);
                    }
                    Err(err) => {
                        this.git_state.last_error = Some(err.to_string());
                        this.push_toast(
                            ToastKind::Warning,
                            format!("Push 失败：{err}"),
                            None,
                            None,
                            cx,
                        );
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// 顶栏全局一键并发 Fetch 全部监控仓库（单仓失败不中断其余仓库，无远端静默跳过）
    pub fn fetch_all_projects(&mut self, cx: &mut Context<Self>) {
        if self.is_fetching_all {
            return;
        }
        let paths: Vec<String> = self.store.projects().iter().map(|p| p.path.clone()).collect();
        if paths.is_empty() {
            return;
        }
        self.is_fetching_all = true;
        self.status_notice = format!("正在并发 Fetch {} 个项目...", paths.len());
        cx.notify();

        type FetchAllResults = Vec<(String, FetchRepoResult)>;
        let slot: Arc<Mutex<Option<FetchAllResults>>> = Arc::new(Mutex::new(None));
        let worker_slot = Arc::clone(&slot);

        let _ = std::thread::Builder::new()
            .name("projects-mgr-fetch-all".to_string())
            .spawn(move || {
                let results = fetch_all_repos_concurrent(&paths);
                if let Ok(mut guard) = worker_slot.lock() {
                    *guard = Some(results);
                }
            });

        cx.spawn(async move |this, cx| {
            let results = loop {
                if let Ok(mut guard) = slot.lock()
                    && let Some(r) = guard.take()
                {
                    break r;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(45))
                    .await;
            };
            let _ = this.update(cx, |this, cx| {
                this.is_fetching_all = false;
                let mut ok_cnt = 0usize;
                let mut skip_cnt = 0usize;
                let mut fail_cnt = 0usize;
                for (_, res) in results {
                    match res {
                        FetchRepoResult::Fetched => ok_cnt += 1,
                        FetchRepoResult::SkippedNoRemote => skip_cnt += 1,
                        FetchRepoResult::Failed(_) => fail_cnt += 1,
                    }
                }
                this.status_notice = format!("全部 Fetch 完成（成功 {ok_cnt} / 跳过 {skip_cnt} / 失败 {fail_cnt}）");
                this.refresh_all_projects(true, cx);
                this.refresh_git_workspace(cx);
                this.push_toast(
                    if fail_cnt > 0 {
                        ToastKind::Warning
                    } else {
                        ToastKind::Success
                    },
                    format!("全项目 Fetch 完成：成功 {ok_cnt}，无远端跳过 {skip_cnt}，失败 {fail_cnt}"),
                    None,
                    None,
                    cx,
                );
            });
        })
        .detach();
    }

    pub fn load_selected_working_diff(&mut self, cx: &mut Context<Self>) {
        self.git_state.diff_generation = self.git_state.diff_generation.wrapping_add(1);
        let gen_id = self.git_state.diff_generation;

        let Some(root_str) = self.git_state.project_root.clone() else {
            self.git_state.working_diff = None;
            self.git_state.loading_diff = false;
            return;
        };
        let Some(sel) = self.git_state.selected_change.clone() else {
            self.git_state.working_diff = None;
            self.git_state.loading_diff = false;
            return;
        };

        let staged = sel.group == GitChangeGroup::Staged;
        let untracked = sel.group == GitChangeGroup::Untracked;
        let ignore_ws = self.git_state.diff_ignore_whitespace;
        let target_key = path_compare_key(&root_str);
        self.git_state.loading_diff = true;

        let slot: Arc<Mutex<Option<anyhow::Result<ParsedFileDiff>>>> = Arc::new(Mutex::new(None));
        let worker_slot = Arc::clone(&slot);

        let _ = std::thread::Builder::new()
            .name("projects-mgr-git-diff".to_string())
            .spawn(move || {
                let res = get_working_file_diff(
                    std::path::Path::new(&root_str),
                    &sel.path,
                    staged,
                    untracked,
                    ignore_ws,
                );
                if let Ok(mut guard) = worker_slot.lock() {
                    *guard = Some(res);
                }
            });

        cx.spawn(async move |this, cx| {
            let outcome = loop {
                if let Ok(mut guard) = slot.lock()
                    && let Some(r) = guard.take()
                {
                    break r;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(20))
                    .await;
            };
            let _ = this.update(cx, |this, cx| {
                if this.git_state.diff_generation != gen_id {
                    return;
                }
                if !this
                    .git_state
                    .project_root
                    .as_deref()
                    .is_some_and(|p| path_compare_key(p) == target_key)
                {
                    return;
                }
                this.git_state.loading_diff = false;
                match outcome {
                    Ok(diff) => this.git_state.working_diff = Some(diff),
                    Err(err) => {
                        this.git_state.working_diff = None;
                        this.git_state.last_error = Some(err.to_string());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn run_git_write_op<F>(
        &mut self,
        op_name: &'static str,
        success_toast: Option<String>,
        work: F,
        cx: &mut Context<Self>,
    ) where
        F: FnOnce(PathBuf) -> anyhow::Result<()> + Send + 'static,
    {
        let Some(root_str) = self.git_state.project_root.clone() else {
            return;
        };
        if self.git_state.busy_op {
            return;
        }
        self.git_state.busy_op = true;
        self.git_state.last_error = None;
        cx.notify();

        let root_for_refresh = root_str.clone();
        let slot: Arc<Mutex<Option<anyhow::Result<()>>>> = Arc::new(Mutex::new(None));
        let worker_slot = Arc::clone(&slot);

        let _ = std::thread::Builder::new()
            .name(format!("projects-mgr-git-{op_name}"))
            .spawn(move || {
                let res = work(PathBuf::from(root_str));
                if let Ok(mut guard) = worker_slot.lock() {
                    *guard = Some(res);
                }
            });

        cx.spawn(async move |this, cx| {
            let outcome = loop {
                if let Ok(mut guard) = slot.lock()
                    && let Some(r) = guard.take()
                {
                    break r;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(25))
                    .await;
            };
            let _ = this.update(cx, |this, cx| {
                this.git_state.busy_op = false;
                match outcome {
                    Ok(()) => {
                        this.monitor.invalidate(&root_for_refresh);
                        this.refresh_single_project(&root_for_refresh, cx);
                        this.refresh_git_workspace(cx);
                        this.refresh_files_workspace(cx);
                        if let Some(msg) = success_toast {
                            this.push_toast(ToastKind::Success, msg, None, None, cx);
                        }
                    }
                    Err(err) => {
                        this.git_state.last_error = Some(err.to_string());
                        this.push_toast(
                            ToastKind::Warning,
                            format!("Git 操作失败：{err}"),
                            None,
                            None,
                            cx,
                        );
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn git_stage_paths(&mut self, paths: Vec<String>, cx: &mut Context<Self>) {
        self.run_git_write_op("stage", None, move |root| stage_files(&root, &paths), cx);
    }

    pub fn git_stage_all(&mut self, cx: &mut Context<Self>) {
        self.run_git_write_op(
            "stage-all",
            Some("已暂存全部本地变更".to_string()),
            |root| stage_all(&root),
            cx,
        );
    }

    pub fn git_unstage_paths(&mut self, paths: Vec<String>, cx: &mut Context<Self>) {
        self.run_git_write_op("unstage", None, move |root| unstage_files(&root, &paths), cx);
    }

    pub fn git_unstage_all(&mut self, cx: &mut Context<Self>) {
        self.run_git_write_op(
            "unstage-all",
            Some("已取消暂存全部文件".to_string()),
            |root| unstage_all(&root),
            cx,
        );
    }

    pub fn git_prompt_discard_file(&mut self, path: String, untracked: bool, cx: &mut Context<Self>) {
        let message = if untracked {
            format!("「{path}」是未跟踪的新文件，放弃操作会直接从磁盘删除该文件且无法恢复，确定继续吗？")
        } else {
            format!("确定放弃「{path}」在工作区中的所有未暂存改动吗？此操作无法撤销。")
        };
        self.confirm_dialog = Some(ConfirmDialogState {
            title: if untracked {
                "确认删除未跟踪文件".to_string()
            } else {
                "确认放弃本地修改".to_string()
            },
            message,
            confirm_label: if untracked {
                "确认删除".to_string()
            } else {
                "确认放弃".to_string()
            },
            dangerous: true,
            action: ConfirmAction::DiscardGitFile { path, untracked },
        });
        cx.notify();
    }

    fn git_execute_discard_file(&mut self, path: String, untracked: bool, cx: &mut Context<Self>) {
        let label = format!("已放弃：{path}");
        self.run_git_write_op(
            "discard",
            Some(label),
            move |root| {
                if untracked {
                    discard_untracked_files(&root, &[path])
                } else {
                    discard_tracked_files(&root, &[path])
                }
            },
            cx,
        );
    }

    fn git_execute_discard_all(&mut self, cx: &mut Context<Self>) {
        let tracked: Vec<String> = self
            .git_state
            .status
            .unstaged
            .iter()
            .map(|e| e.path.clone())
            .collect();
        self.run_git_write_op(
            "discard-all",
            Some("已放弃全部未暂存修改".to_string()),
            move |root| discard_tracked_files(&root, &tracked),
            cx,
        );
    }

    pub fn git_toggle_amend(&mut self, cx: &mut Context<Self>) {
        self.git_state.amend_mode = !self.git_state.amend_mode;
        if self.git_state.amend_mode
            && self.git_state.commit_subject.trim().is_empty()
            && let Some(last_msg) = self.git_state.status.last_commit_message.clone()
        {
            let mut lines = last_msg.lines();
            let subj = lines.next().unwrap_or("").trim().to_string();
            let body = lines.collect::<Vec<_>>().join("\n").trim().to_string();
            self.git_state.commit_subject = subj.clone();
            self.git_state.commit_body = body.clone();
            self.git_commit_subject_input
                .update(cx, |input, cx| input.set_text(subj, cx));
            self.git_commit_body_input
                .update(cx, |input, cx| input.set_text(body, cx));
        }
        cx.notify();
    }

    pub fn git_submit_commit(&mut self, cx: &mut Context<Self>) {
        let subject = self.git_state.commit_subject.trim().to_string();
        if subject.is_empty() {
            self.push_toast(ToastKind::Warning, "请先输入提交标题", None, None, cx);
            return;
        }
        let amend = self.git_state.amend_mode;
        if !amend && self.git_state.status.staged.is_empty() {
            self.push_toast(
                ToastKind::Warning,
                "当前没有已暂存文件，请先暂存或勾选 Amend",
                None,
                None,
                cx,
            );
            return;
        }
        let body = self.git_state.commit_body.trim().to_string();
        let full_msg = if body.is_empty() {
            subject.clone()
        } else {
            format!("{subject}\n\n{body}")
        };

        self.git_state.commit_subject.clear();
        self.git_state.commit_body.clear();
        self.git_state.amend_mode = false;
        self.git_commit_subject_input
            .update(cx, |input, cx| input.clear(cx));
        self.git_commit_body_input
            .update(cx, |input, cx| input.clear(cx));

        let toast = if amend {
            format!("已修正提交：{subject}")
        } else {
            format!("已提交：{subject}")
        };
        self.run_git_write_op(
            "commit",
            Some(toast),
            move |root| {
                create_commit(&root, &full_msg, amend)?;
                Ok(())
            },
            cx,
        );
    }

    pub fn git_open_merge_chain_modal(
        &mut self,
        cutoff_commit: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if self.git_state.project_root.is_none() {
            return;
        }
        self.git_state.merge_chain.open = true;
        self.git_state.merge_chain.cutoff_commit = cutoff_commit;
        self.git_state.merge_chain.target_base_override = None;
        self.git_state.merge_chain.error = None;
        self.git_state.merge_chain.preview = None;
        self.git_refresh_merge_chain_preview(cx);
    }

    pub fn git_close_merge_chain_modal(&mut self, cx: &mut Context<Self>) {
        self.git_state.merge_chain.open = false;
        self.git_state.merge_chain.executing = false;
        cx.notify();
    }

    pub fn git_merge_chain_select_base(&mut self, base: String, cx: &mut Context<Self>) {
        self.git_state.merge_chain.target_base_override = Some(base);
        self.git_refresh_merge_chain_preview(cx);
    }

    pub fn git_merge_chain_toggle_mode(&mut self, cx: &mut Context<Self>) {
        self.git_state.merge_chain.merge_mode = match self.git_state.merge_chain.merge_mode {
            MergeMode::NoFfLantern => MergeMode::FastForward,
            MergeMode::FastForward => MergeMode::NoFfLantern,
        };
        cx.notify();
    }

    pub fn git_merge_chain_toggle_delete(&mut self, cx: &mut Context<Self>) {
        self.git_state.merge_chain.delete_source_branch =
            !self.git_state.merge_chain.delete_source_branch;
        cx.notify();
    }

    pub fn git_merge_chain_toggle_push(&mut self, cx: &mut Context<Self>) {
        self.git_state.merge_chain.push_target = !self.git_state.merge_chain.push_target;
        cx.notify();
    }

    pub fn git_merge_chain_toggle_stash(&mut self, cx: &mut Context<Self>) {
        self.git_state.merge_chain.auto_stash_dirty = !self.git_state.merge_chain.auto_stash_dirty;
        cx.notify();
    }

    pub fn git_refresh_merge_chain_preview(&mut self, cx: &mut Context<Self>) {
        let Some(root_str) = self.git_state.project_root.clone() else {
            return;
        };
        let target_override = self.git_state.merge_chain.target_base_override.clone();
        let cutoff = self.git_state.merge_chain.cutoff_commit.clone();
        self.git_state.merge_chain.loading_preview = true;
        self.git_state.merge_chain.error = None;
        cx.notify();

        let slot: Arc<Mutex<Option<anyhow::Result<MergeChainPreview>>>> =
            Arc::new(Mutex::new(None));
        let worker_slot = Arc::clone(&slot);

        let _ = std::thread::Builder::new()
            .name("projects-mgr-mc-preview".to_string())
            .spawn(move || {
                let res = preview_merge_chain(
                    std::path::Path::new(&root_str),
                    None,
                    target_override.as_deref(),
                    cutoff.as_deref(),
                );
                if let Ok(mut guard) = worker_slot.lock() {
                    *guard = Some(res);
                }
            });

        cx.spawn(async move |this, cx| {
            let outcome = loop {
                if let Ok(mut guard) = slot.lock()
                    && let Some(r) = guard.take()
                {
                    break r;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(25))
                    .await;
            };
            let _ = this.update(cx, |this, cx| {
                this.git_state.merge_chain.loading_preview = false;
                match outcome {
                    Ok(prev) => {
                        let default_title = prev.default_merge_title.clone();
                        this.git_state.merge_chain.merge_title = default_title.clone();
                        this.git_merge_title_input
                            .update(cx, |input, cx| input.set_text(default_title, cx));
                        this.git_state.merge_chain.preview = Some(prev);
                        this.git_state.merge_chain.error = None;
                    }
                    Err(err) => {
                        this.git_state.merge_chain.preview = None;
                        this.git_state.merge_chain.error = Some(err.to_string());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn git_execute_merge_chain(&mut self, cx: &mut Context<Self>) {
        if self.git_state.merge_chain.executing {
            return;
        }
        let Some(root_str) = self.git_state.project_root.clone() else {
            return;
        };
        let Some(prev) = self.git_state.merge_chain.preview.clone() else {
            return;
        };
        let req = MergeChainExecuteRequest {
            source_branch: prev.source_branch,
            target_base: prev.detected_base,
            cutoff_commit: prev.cutoff_commit,
            merge_mode: self.git_state.merge_chain.merge_mode,
            merge_message: self.git_state.merge_chain.merge_title.clone(),
            delete_source_branch: self.git_state.merge_chain.delete_source_branch,
            push_target: self.git_state.merge_chain.push_target,
            auto_stash_dirty: self.git_state.merge_chain.auto_stash_dirty,
        };

        self.git_state.merge_chain.executing = true;
        self.git_state.merge_chain.error = None;
        cx.notify();

        let root_for_refresh = root_str.clone();
        let slot: Arc<Mutex<Option<anyhow::Result<MergeChainOutcome>>>> =
            Arc::new(Mutex::new(None));
        let worker_slot = Arc::clone(&slot);

        let _ = std::thread::Builder::new()
            .name("projects-mgr-mc-exec".to_string())
            .spawn(move || {
                let res = execute_merge_chain(std::path::Path::new(&root_str), &req);
                if let Ok(mut guard) = worker_slot.lock() {
                    *guard = Some(res);
                }
            });

        cx.spawn(async move |this, cx| {
            let outcome = loop {
                if let Ok(mut guard) = slot.lock()
                    && let Some(r) = guard.take()
                {
                    break r;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(35))
                    .await;
            };
            let _ = this.update(cx, |this, cx| {
                this.git_state.merge_chain.executing = false;
                match outcome {
                    Ok(done) => {
                        this.git_state.merge_chain.open = false;
                        this.monitor.invalidate(&root_for_refresh);
                        this.refresh_single_project(&root_for_refresh, cx);
                        this.refresh_git_workspace(cx);
                        this.load_git_history(false, cx);
                        this.load_git_branches_and_stashes(cx);
                        this.push_toast(ToastKind::Success, done.summary, None, None, cx);
                    }
                    Err(err) => {
                        this.git_state.merge_chain.error = Some(err.to_string());
                        this.push_toast(
                            ToastKind::Warning,
                            format!("Merge Chain 中止：{err}"),
                            None,
                            None,
                            cx,
                        );
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.sidebar_collapsed = !self.sidebar_collapsed;
        self.persist_layout_now();
        cx.notify();
    }

    pub fn start_sidebar_resize(&mut self, cx: &mut Context<Self>) {
        self.is_resizing_sidebar = true;
        cx.notify();
    }

    pub fn toggle_split_files(&mut self, cx: &mut Context<Self>) {
        self.split_files_open = !self.split_files_open;
        cx.notify();
    }

    pub fn close_split_files(&mut self, cx: &mut Context<Self>) {
        self.split_files_open = false;
        cx.notify();
    }

    pub fn start_split_resize(&mut self, cx: &mut Context<Self>) {
        self.is_resizing_split = true;
        cx.notify();
    }

    fn on_root_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_resizing_sidebar {
            let x_px: f32 = event.position.x.into();
            let clamped = clamp_sidebar_width(x_px);
            if (clamped - self.sidebar_width).abs() >= 1.0 {
                self.sidebar_width = clamped;
                cx.notify();
            }
        } else if self.is_resizing_split {
            let x_px: f32 = event.position.x.into();
            let win_w: f32 = window.bounds().size.width.into();
            let desired = (win_w - x_px).clamp(300.0, 860.0);
            if (desired - self.split_right_width).abs() >= 1.0 {
                self.split_right_width = desired;
                cx.notify();
            }
        } else if self.is_resizing_chat {
            let x_px: f32 = event.position.x.into();
            let win_w: f32 = window.bounds().size.width.into();
            let desired = clamp_chat_drawer_width(win_w - x_px);
            if (desired - self.chat_drawer_width).abs() >= 1.0 {
                self.chat_drawer_width = desired;
                cx.notify();
            }
        }
    }

    fn on_root_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_resizing_sidebar {
            self.is_resizing_sidebar = false;
            self.persist_layout_now();
            cx.notify();
        }
        if self.is_resizing_split {
            self.is_resizing_split = false;
            cx.notify();
        }
        if self.is_resizing_chat {
            self.is_resizing_chat = false;
            self.persist_layout_now();
            cx.notify();
        }
    }

    pub fn set_sidebar_filter(&mut self, filter: SidebarFilter, cx: &mut Context<Self>) {
        self.sidebar_filter = filter;
        cx.notify();
    }

    pub fn set_sidebar_sort(&mut self, sort: SidebarSort, cx: &mut Context<Self>) {
        self.sidebar_sort = sort;
        cx.notify();
    }

    pub fn clear_sidebar_query(&mut self, cx: &mut Context<Self>) {
        self.sidebar_query.clear();
        self.search_input.update(cx, |input, cx| input.clear(cx));
        cx.notify();
    }

    pub fn toggle_pin_project(&mut self, path: &str, cx: &mut Context<Self>) {
        if let Ok(Some(pinned)) = self.store.toggle_pin(path) {
            let msg = if pinned { "已置顶项目" } else { "已取消置顶" };
            self.status_notice = msg.to_string();
            self.push_toast(ToastKind::Info, msg, None, None, cx);
        }
    }

    /// 移除项目：若为已置顶项目先弹出二次确认，普通项目直接移除并给撤销 Toast
    pub fn request_remove_project(&mut self, path: &str, cx: &mut Context<Self>) {
        if let Some(entry) = self.store.find_by_path(path).cloned()
            && entry.pinned
        {
            self.confirm_dialog = Some(ConfirmDialogState {
                title: "确认移除已置顶项目".to_string(),
                message: format!(
                    "「{}」当前处于置顶状态。移除只会把它从监控清册取消，不会删除磁盘上的任何文件，确定继续吗？",
                    entry.name
                ),
                confirm_label: "确认移除".to_string(),
                dangerous: true,
                action: ConfirmAction::RemovePinnedProject(entry.path),
            });
            cx.notify();
            return;
        }
        self.execute_remove_project(path, cx);
    }

    pub fn execute_remove_project(&mut self, path: &str, cx: &mut Context<Self>) {
        if let Ok(Some(snap)) = self.store.remove_project(path) {
            let name = snap.entry.name.clone();
            if self
                .selected_project
                .as_deref()
                .is_some_and(|p| path_compare_key(p) == path_compare_key(path))
            {
                self.selected_project = self.store.projects().first().map(|p| p.path.clone());
            }
            self.parent_hints = compute_parent_hints(self.store.projects());
            self.sync_watcher_roots();
            self.last_removed = Some(snap);
            self.status_notice = format!("已移除「{name}」");
            self.push_toast(
                ToastKind::Warning,
                format!("已从监控清册移除「{name}」"),
                Some("撤销"),
                Some(ToastAction::UndoRemoveProject),
                cx,
            );
        }
    }

    pub fn undo_last_remove(&mut self, cx: &mut Context<Self>) {
        let Some(snap) = self.last_removed.take() else {
            return;
        };
        let path = snap.entry.path.clone();
        let name = snap.entry.name.clone();
        let was_selected = snap.was_selected;
        if let Ok(true) = self.store.undo_remove(snap) {
            if was_selected {
                self.selected_project = Some(path.clone());
            }
            self.parent_hints = compute_parent_hints(self.store.projects());
            self.sync_watcher_roots();
            self.status_notice = format!("已恢复项目「{name}」");
            self.push_toast(
                ToastKind::Success,
                format!("已恢复项目「{name}」"),
                None,
                None,
                cx,
            );
            self.refresh_single_project(&path, cx);
        }
    }

    pub fn open_add_project_action(&mut self, cx: &mut Context<Self>) {
        self.add_modal_open = true;
        self.modal_feedback = None;
        self.legacy_preview = preview_legacy_plugins();
        cx.notify();
    }

    pub fn close_add_modal(&mut self, cx: &mut Context<Self>) {
        self.add_modal_open = false;
        self.modal_feedback = None;
        cx.notify();
    }

    pub fn set_add_modal_tab(&mut self, tab: AddModalTab, cx: &mut Context<Self>) {
        self.add_modal_tab = tab;
        self.modal_feedback = None;
        if tab == AddModalTab::LegacyImport {
            self.legacy_preview = preview_legacy_plugins();
        }
        cx.notify();
    }

    pub fn fill_single_path_with_cwd(&mut self, cx: &mut Context<Self>) {
        if let Ok(cwd) = std::env::current_dir() {
            let text = cwd.to_string_lossy().to_string();
            self.single_path_draft = text.clone();
            self.single_path_input
                .update(cx, |input, cx| input.set_text(text, cx));
            self.modal_feedback = None;
            cx.notify();
        }
    }

    pub fn submit_single_path_add(&mut self, cx: &mut Context<Self>) {
        let raw = self.single_path_draft.trim().to_string();
        if raw.is_empty() {
            self.modal_feedback = Some("请先输入或粘贴本地目录路径".to_string());
            cx.notify();
            return;
        }
        match self.store.add_project(&raw) {
            Ok((entry, is_new)) => {
                let _ = self.store.touch_last_opened(&entry.path);
                self.selected_project = Some(entry.path.clone());
                self.parent_hints = compute_parent_hints(self.store.projects());
                self.sync_watcher_roots();
                let msg = if is_new {
                    format!("已添加项目「{}」", entry.name)
                } else {
                    format!("项目「{}」已在清册中，已定位选中", entry.name)
                };
                self.status_notice = msg.clone();
                self.single_path_draft.clear();
                self.single_path_input
                    .update(cx, |input, cx| input.clear(cx));
                self.add_modal_open = false;
                self.push_toast(ToastKind::Success, msg, None, None, cx);
                self.refresh_single_project(&entry.path, cx);
            }
            Err(err) => {
                self.modal_feedback = Some(format!("添加失败：{err}"));
                cx.notify();
            }
        }
    }

    pub fn fill_scan_parent_with_cwd_parent(&mut self, cx: &mut Context<Self>) {
        if let Ok(cwd) = std::env::current_dir() {
            let parent = cwd.parent().unwrap_or(&cwd);
            let text = parent.to_string_lossy().to_string();
            self.scan_parent_draft = text.clone();
            self.scan_parent_input
                .update(cx, |input, cx| input.set_text(text, cx));
            self.modal_feedback = None;
            cx.notify();
        }
    }

    pub fn start_batch_directory_scan(&mut self, cx: &mut Context<Self>) {
        let raw = self.scan_parent_draft.trim().to_string();
        if raw.is_empty() {
            self.modal_feedback = Some("请先填入要扫描的父目录路径".to_string());
            cx.notify();
            return;
        }
        if self.is_scanning_dir {
            return;
        }
        self.is_scanning_dir = true;
        self.modal_feedback = Some("正在后台执行父目录两层扫描...".to_string());
        self.scan_candidates.clear();
        self.scan_selected_keys.clear();
        cx.notify();

        let existing_keys = self.store.existing_keys();
        let parent_path = PathBuf::from(raw);
        let result_slot: Arc<Mutex<Option<anyhow::Result<Vec<ScannedProjectCandidate>>>>> =
            Arc::new(Mutex::new(None));
        let worker_slot = Arc::clone(&result_slot);

        let _ = std::thread::Builder::new()
            .name("projects-mgr-dir-scan".to_string())
            .spawn(move || {
                let res = scan_parent_directory(&parent_path, &existing_keys);
                if let Ok(mut guard) = worker_slot.lock() {
                    *guard = Some(res);
                }
            });

        cx.spawn(async move |this, cx| {
            let res = loop {
                if let Ok(mut guard) = result_slot.lock()
                    && let Some(r) = guard.take()
                {
                    break r;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(30))
                    .await;
            };

            let _ = this.update(cx, |this, cx| {
                this.is_scanning_dir = false;
                match res {
                    Ok(candidates) => {
                        let unadded = candidates.iter().filter(|c| !c.already_added).count();
                        for c in &candidates {
                            if !c.already_added && (c.is_git_repo || c.has_steps_dir) {
                                this.scan_selected_keys.insert(path_compare_key(&c.path));
                            }
                        }
                        this.modal_feedback = Some(format!(
                            "扫描完成：共发现 {} 个目录（其中 {} 个未监控）",
                            candidates.len(),
                            unadded
                        ));
                        this.scan_candidates = candidates;
                    }
                    Err(err) => {
                        this.modal_feedback = Some(format!("扫描失败：{err}"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn toggle_scan_candidate(&mut self, key: &str, cx: &mut Context<Self>) {
        if !self.scan_selected_keys.remove(key) {
            self.scan_selected_keys.insert(key.to_string());
        }
        cx.notify();
    }

    pub fn select_all_unadded_scan_candidates(&mut self, cx: &mut Context<Self>) {
        self.scan_selected_keys.clear();
        for c in &self.scan_candidates {
            if !c.already_added {
                self.scan_selected_keys.insert(path_compare_key(&c.path));
            }
        }
        cx.notify();
    }

    pub fn clear_scan_selection(&mut self, cx: &mut Context<Self>) {
        self.scan_selected_keys.clear();
        cx.notify();
    }

    pub fn import_selected_scan_candidates(&mut self, cx: &mut Context<Self>) {
        let chosen: Vec<ProjectEntry> = self
            .scan_candidates
            .iter()
            .filter(|c| {
                !c.already_added && self.scan_selected_keys.contains(&path_compare_key(&c.path))
            })
            .map(|c| ProjectEntry {
                path: c.path.clone(),
                name: c.name.clone(),
                pinned: false,
                added_at: 0,
                last_opened: 0,
                note: None,
            })
            .collect();

        if chosen.is_empty() {
            self.modal_feedback = Some("请至少勾选一个未监控的目录".to_string());
            cx.notify();
            return;
        }

        match self.store.upsert_entries(chosen) {
            Ok(added) => {
                self.parent_hints = compute_parent_hints(self.store.projects());
                if self.selected_project.is_none() {
                    self.selected_project = self.store.projects().first().map(|p| p.path.clone());
                }
                self.sync_watcher_roots();
                let msg = format!("已批量加入 {added} 个项目");
                self.status_notice = msg.clone();
                self.add_modal_open = false;
                self.push_toast(ToastKind::Success, msg, None, None, cx);
                self.refresh_all_projects(true, cx);
            }
            Err(err) => {
                self.modal_feedback = Some(format!("批量加入失败：{err}"));
                cx.notify();
            }
        }
    }

    pub fn refresh_legacy_preview(&mut self, cx: &mut Context<Self>) {
        self.legacy_preview = preview_legacy_plugins();
        cx.notify();
    }

    pub fn add_current_working_directory(&mut self, cx: &mut Context<Self>) {
        let Ok(cwd) = std::env::current_dir() else {
            return;
        };
        match self.store.add_project(&cwd.to_string_lossy()) {
            Ok((entry, is_new)) => {
                let _ = self.store.touch_last_opened(&entry.path);
                self.selected_project = Some(entry.path.clone());
                self.parent_hints = compute_parent_hints(self.store.projects());
                self.sync_watcher_roots();
                let msg = if is_new {
                    format!("已添加项目「{}」", entry.name)
                } else {
                    format!("已定位到项目「{}」", entry.name)
                };
                self.status_notice = msg.clone();
                self.push_toast(ToastKind::Success, msg, None, None, cx);
                self.refresh_all_projects(true, cx);
            }
            Err(err) => {
                self.status_notice = format!("添加失败: {err}");
                cx.notify();
            }
        }
    }

    pub fn import_legacy_projects(&mut self, cx: &mut Context<Self>) {
        match import_from_legacy_plugins(&mut self.store) {
            Ok(report) => {
                self.parent_hints = compute_parent_hints(self.store.projects());
                if self.selected_project.is_none() {
                    self.selected_project = self.store.projects().first().map(|p| p.path.clone());
                }
                self.sync_watcher_roots();
                let msg = if report.sources_found.is_empty() {
                    "本机未发现 agy-projects / agy-steps 旧清单".to_string()
                } else {
                    format!(
                        "从 {} 导入 {} 个项目（重复跳过 {}）",
                        report.sources_found.join("/"),
                        report.imported_count,
                        report.skipped_duplicate
                    )
                };
                self.status_notice = msg.clone();
                self.push_toast(ToastKind::Success, msg, None, None, cx);
                self.refresh_all_projects(true, cx);
            }
            Err(err) => {
                self.status_notice = format!("导入旧插件失败: {err}");
                cx.notify();
            }
        }
    }

    pub fn refresh_single_project(&mut self, path: &str, cx: &mut Context<Self>) {
        let target = path.to_string();
        let monitor = Arc::clone(&self.monitor);
        let result_slot: Arc<Mutex<Option<ProjectSummary>>> = Arc::new(Mutex::new(None));
        let worker_slot = Arc::clone(&result_slot);

        let _ = std::thread::Builder::new()
            .name("projects-mgr-refresh-one".to_string())
            .spawn(move || {
                let summary = monitor.probe_one(&target, true);
                if let Ok(mut guard) = worker_slot.lock() {
                    *guard = Some(summary);
                }
            });

        cx.spawn(async move |this, cx| {
            let summary = loop {
                if let Ok(mut guard) = result_slot.lock()
                    && let Some(s) = guard.take()
                {
                    break s;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(25))
                    .await;
            };
            let _ = this.update(cx, |this, cx| {
                this.summaries
                    .insert(path_compare_key(&summary.path), summary);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn refresh_all_projects(&mut self, force: bool, cx: &mut Context<Self>) {
        let paths: Vec<String> = self.store.projects().iter().map(|p| p.path.clone()).collect();
        if paths.is_empty() {
            self.is_refreshing = false;
            cx.notify();
            return;
        }
        if self.is_refreshing {
            return;
        }

        self.is_refreshing = true;
        self.status_notice = format!("正在并发刷新 {} 个项目...", paths.len());
        cx.notify();

        let monitor = Arc::clone(&self.monitor);
        let result_slot: Arc<Mutex<Option<Vec<ProjectSummary>>>> = Arc::new(Mutex::new(None));
        let worker_slot = Arc::clone(&result_slot);

        let _ = std::thread::Builder::new()
            .name("projects-mgr-refresh".to_string())
            .spawn(move || {
                let batch = monitor.probe_batch(&paths, force);
                if let Ok(mut guard) = worker_slot.lock() {
                    *guard = Some(batch);
                }
            });

        cx.spawn(async move |this, cx| {
            let results = loop {
                if let Ok(mut guard) = result_slot.lock()
                    && let Some(batch) = guard.take()
                {
                    break batch;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(35))
                    .await;
            };

            let _ = this.update(cx, |this, cx| {
                for summary in results {
                    let key = path_compare_key(&summary.path);
                    this.summaries.insert(key, summary);
                }
                this.is_refreshing = false;
                this.status_notice = "刚刚已刷新".to_string();
                cx.notify();
            });
        })
        .detach();
    }

    pub fn toggle_shortcuts_modal(&mut self, cx: &mut Context<Self>) {
        self.shortcuts_modal_open = !self.shortcuts_modal_open;
        cx.notify();
    }

    pub fn set_theme(&mut self, id: ThemeId, cx: &mut Context<Self>) {
        let next = ThemePalette::for_id(id);
        self.theme = next;
        for input in [
            &self.search_input,
            &self.single_path_input,
            &self.scan_parent_input,
            &self.file_entry_input,
            &self.file_find_input,
            &self.code_line_input,
            &self.quick_open_input,
            &self.content_search_input,
            &self.git_commit_subject_input,
            &self.git_commit_body_input,
            &self.git_history_keyword_input,
            &self.git_history_file_input,
            &self.git_branch_filter_input,
            &self.git_new_branch_input,
            &self.git_stash_message_input,
            &self.git_merge_title_input,
            &self.steps_fixes_search_input,
            &self.palette_input,
            &self.settings_name_input,
            &self.settings_endpoint_input,
            &self.settings_model_input,
            &self.settings_secret_input,
            &self.skill_create_name_input,
            &self.skill_create_summary_input,
            &self.skill_create_trigger_input,
            &self.skill_import_path_input,
            &self.skill_import_name_input,
            &self.chat_input,
        ] {
            input.update(cx, |i, cx| i.set_theme(next, cx));
        }
        self.persist_layout_now();
        self.push_toast(
            ToastKind::Info,
            format!("已切换外观主题：{}", next.name),
            None,
            None,
            cx,
        );
        cx.notify();
    }

    pub fn close_shortcuts_modal(&mut self, cx: &mut Context<Self>) {
        if self.shortcuts_modal_open {
            self.shortcuts_modal_open = false;
            cx.notify();
        }
    }

    fn on_topic_overview(&mut self, _: &TopicOverview, _: &mut Window, cx: &mut Context<Self>) {
        self.navigate_to(NavigationTarget::Overview, cx);
    }

    fn on_topic_steps(&mut self, _: &TopicSteps, _: &mut Window, cx: &mut Context<Self>) {
        self.select_topic(ActiveTopic::Steps, cx);
    }

    fn on_topic_git(&mut self, _: &TopicGit, _: &mut Window, cx: &mut Context<Self>) {
        self.select_topic(ActiveTopic::Git, cx);
    }

    fn on_topic_files(&mut self, _: &TopicFiles, _: &mut Window, cx: &mut Context<Self>) {
        self.select_topic(ActiveTopic::Files, cx);
    }

    fn on_toggle_sidebar(&mut self, _: &ToggleSidebar, _: &mut Window, cx: &mut Context<Self>) {
        self.toggle_sidebar(cx);
    }

    fn on_toggle_chat_drawer(
        &mut self,
        _: &ToggleChatDrawer,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.toggle_chat_drawer(cx);
    }

    fn on_toggle_shortcuts_modal(
        &mut self,
        _: &ToggleShortcutsModal,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.toggle_shortcuts_modal(cx);
    }

    fn on_dismiss_top_overlay(
        &mut self,
        _: &DismissTopOverlay,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.confirm_dialog.is_some() {
            self.cancel_confirm_dialog(cx);
        } else if self.pending_skill_preflight.is_some() {
            self.cancel_skill_preflight(cx);
        } else if self.shortcuts_modal_open {
            self.close_shortcuts_modal(cx);
        } else if self.palette_open {
            self.close_command_palette(cx);
        } else if self.settings_open {
            self.close_settings_modal(cx);
        } else if self.git_state.merge_chain.open {
            self.git_close_merge_chain_modal(cx);
        } else if self.add_modal_open {
            self.close_add_modal(cx);
        } else if self.files_state.quick_open_visible {
            self.close_quick_open(cx);
        }
    }

    fn on_refresh_all(&mut self, _: &RefreshAll, _: &mut Window, cx: &mut Context<Self>) {
        self.refresh_all_projects(true, cx);
    }

    fn on_find_in_file(&mut self, _: &FindInFile, _: &mut Window, cx: &mut Context<Self>) {
        if self.active_topic == ActiveTopic::Files && self.files_state.active_tab().is_some() {
            self.files_state.find_bar_open = true;
            self.files_state.recompute_in_file_find();
            cx.notify();
        }
    }

    fn on_save_active_file(&mut self, _: &SaveActiveFile, _: &mut Window, cx: &mut Context<Self>) {
        if (self.active_topic == ActiveTopic::Files || self.split_files_open)
            && self
                .files_state
                .active_tab()
                .is_some_and(|t| t.dirty || t.edit_mode)
        {
            self.save_active_tab(false, cx);
        }
    }

    fn on_quick_open_file(
        &mut self,
        _: &QuickOpenFile,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_quick_open(window, cx);
    }

    fn on_search_in_project(
        &mut self,
        _: &SearchInProject,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_content_search_panel(window, cx);
    }

    fn on_nav_back(&mut self, _: &NavBack, _: &mut Window, cx: &mut Context<Self>) {
        self.navigate_back(cx);
    }

    fn on_nav_forward(&mut self, _: &NavForward, _: &mut Window, cx: &mut Context<Self>) {
        self.navigate_forward(cx);
    }

    fn on_open_command_palette(
        &mut self,
        _: &OpenCommandPalette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_command_palette(PaletteMode::Commands, window, cx);
    }

    fn on_open_cross_topic_search(
        &mut self,
        _: &OpenCrossTopicSearch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_command_palette(PaletteMode::CrossTopicSearch, window, cx);
    }

    fn on_quit(&mut self, _: &QuitApp, _: &mut Window, cx: &mut Context<Self>) {
        cx.quit();
    }
}

impl Focusable for ProjectsMgrApp {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for ProjectsMgrApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.capture_window_bounds(window) {
            self.schedule_layout_save(cx);
        }
        let t = self.theme;
        let active_entry = self.active_project_entry().cloned();
        let active_summary = self.active_project_summary().cloned();
        let parent_hint = active_entry
            .as_ref()
            .and_then(|e| self.parent_hints.get(&path_compare_key(&e.path)))
            .cloned();

        let topbar = render_topbar(
            self,
            active_entry.as_ref(),
            active_summary.as_ref(),
            parent_hint.as_deref(),
            cx,
        );
        let sidebar_and_splitter = if !self.sidebar_collapsed {
            let sidebar = render_sidebar(self, cx);
            let splitter = render_vertical_splitter(
                "sidebar-resize-splitter",
                t,
                self.is_resizing_sidebar,
                cx,
                |this, cx| this.start_sidebar_resize(cx),
            );
            Some((sidebar, splitter))
        } else {
            None
        };
        let workspace = render_workspace_area(
            self,
            active_entry.as_ref(),
            active_summary.as_ref(),
            cx,
        );
        let chat_drawer_and_splitter = if self.chat_drawer_open {
            let splitter = render_vertical_splitter(
                "chat-resize-splitter",
                t,
                self.is_resizing_chat,
                cx,
                |this, cx| this.start_chat_resize(cx),
            );
            let drawer = render_ai_chat_drawer(self, cx);
            Some((splitter, drawer))
        } else {
            None
        };
        let statusbar = render_statusbar(self, active_entry.as_ref(), active_summary.as_ref());
        let modal = if self.add_modal_open {
            Some(render_add_project_modal(self, cx))
        } else {
            None
        };
        let confirm = self.confirm_dialog.as_ref().map(|state| {
            render_confirm_dialog(
                state,
                t,
                cx,
                |this, action, cx| this.handle_confirm_action(action, cx),
                |this, cx| this.cancel_confirm_dialog(cx),
            )
        });
        let active_is_git = active_summary.as_ref().is_some_and(|s| s.git.is_repo);
        let active_proj_path = active_entry.as_ref().map(|e| e.path.clone());
        let file_ctx_menu = self
            .files_state
            .context_menu
            .as_ref()
            .map(|menu| {
                render_file_context_menu(
                    menu,
                    active_is_git,
                    active_proj_path.as_deref(),
                    t,
                    cx,
                )
            });
        let file_entry_dialog = self
            .files_state
            .entry_dialog
            .clone()
            .map(|mode| render_file_entry_dialog(self, &mode, cx));
        let quick_open_overlay = if self.files_state.quick_open_visible {
            Some(render_quick_open_overlay(self, cx))
        } else {
            None
        };
        let merge_chain_overlay = if self.git_state.merge_chain.open {
            Some(render_merge_chain_modal(self, cx))
        } else {
            None
        };
        let command_palette_overlay = if self.palette_open {
            Some(render_command_palette_overlay(self, cx))
        } else {
            None
        };
        let settings_overlay = if self.settings_open {
            Some(render_settings_modal(self, cx))
        } else {
            None
        };
        let preflight_overlay = if self.pending_skill_preflight.is_some() {
            Some(render_skill_preflight_modal(self, cx))
        } else {
            None
        };
        let shortcuts_overlay = if self.shortcuts_modal_open {
            Some(render_shortcuts_modal(self, cx))
        } else {
            None
        };
        let toast_layer = render_toast_stack(
            &self.toasts,
            t,
            cx,
            |this, id, action, cx| this.handle_toast_action(id, action, cx),
            |this, id, cx| this.dismiss_toast(id, cx),
        );

        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(t.bg_canvas))
            .text_color(rgb(t.text_primary))
            .font_family(t.font_ui)
            .track_focus(&self.focus_handle)
            .on_mouse_move(cx.listener(Self::on_root_mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_root_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_root_mouse_up))
            .on_action(cx.listener(Self::on_topic_overview))
            .on_action(cx.listener(Self::on_topic_steps))
            .on_action(cx.listener(Self::on_topic_git))
            .on_action(cx.listener(Self::on_topic_files))
            .on_action(cx.listener(Self::on_toggle_sidebar))
            .on_action(cx.listener(Self::on_toggle_chat_drawer))
            .on_action(cx.listener(Self::on_toggle_shortcuts_modal))
            .on_action(cx.listener(Self::on_dismiss_top_overlay))
            .on_action(cx.listener(Self::on_refresh_all))
            .on_action(cx.listener(Self::on_find_in_file))
            .on_action(cx.listener(Self::on_save_active_file))
            .on_action(cx.listener(Self::on_quick_open_file))
            .on_action(cx.listener(Self::on_search_in_project))
            .on_action(cx.listener(Self::on_nav_back))
            .on_action(cx.listener(Self::on_nav_forward))
            .on_action(cx.listener(Self::on_open_command_palette))
            .on_action(cx.listener(Self::on_open_cross_topic_search))
            .on_action(cx.listener(Self::on_quit))
            .child(topbar)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .flex()
                    .when_some(sidebar_and_splitter, |el, (s, split)| {
                        el.child(s).child(split)
                    })
                    .child(workspace)
                    .when_some(chat_drawer_and_splitter, |el, (split, drawer)| {
                        el.child(split).child(drawer)
                    }),
            )
            .child(statusbar)
            .when_some(modal, |el, m| el.child(m))
            .when_some(file_ctx_menu, |el, m| el.child(m))
            .when_some(file_entry_dialog, |el, d| el.child(d))
            .when_some(quick_open_overlay, |el, qo| el.child(qo))
            .when_some(command_palette_overlay, |el, cp| el.child(cp))
            .when_some(settings_overlay, |el, s| el.child(s))
            .when_some(shortcuts_overlay, |el, sc| el.child(sc))
            .when_some(preflight_overlay, |el, pf| el.child(pf))
            .when_some(merge_chain_overlay, |el, mc| el.child(mc))
            .when_some(confirm, |el, c| el.child(c))
            .when_some(toast_layer, |el, tl| el.child(tl))
    }
}
