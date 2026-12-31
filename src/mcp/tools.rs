//! MCP 工具清单与调度层（100% 薄转发至 `crate::service::*`，严禁暴露明文 API Key）。

use std::fs;
use std::path::Path;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::mcp::protocol::APP_RESOURCE_URI;
use crate::model::{ActiveTopic, path_compare_key};
use crate::navigation::NavigationTarget;
use crate::service::{
    DirectoryPickerPollReq, DirectoryPickerStartReq, FilesContentSearchReq, FilesCreateReq,
    FilesFuzzySearchReq, FilesListDirReq, FilesPathReq, FilesReadReq, FilesRenameReq,
    FilesResolveLocationReq, FilesSaveReq, GitAutoCommitStartReq, GitBranchCheckoutReq,
    GitBranchCreateReq, GitBranchDeleteReq, GitCloneStartReq, GitCommitDetailReq,
    GitCommitFileDiffReq, GitCommitReq, GitDiscardReq, GitHistoryReq, GitLoadBundleReq,
    GitMergeChainExecuteReq, GitMergeChainPreviewReq, GitRepoStateReq, GitStageReq, GitStashReq,
    GitWorkingDiffReq, PaletteQueryReq, SkillCreateCustomReq, SkillTargetReq, SkillsPreflightReq,
    SkillsScanReq, StepsDocReadReq, StepsLocalAssetReq, StepsWorkspaceReq, WorkspaceService,
    files as files_svc, git as git_svc, navigation as nav_svc, skills as skills_svc,
    steps as steps_svc,
};
use crate::storage::UiLayoutState;

const APP_ONLY_TOOL_SPECS: &[(&str, &str)] = &[
    // 工作区管理（17）
    ("pm_workspace_bootstrap", "获取工作台引导全量数据"),
    ("pm_workspace_list_projects", "获取全部监控项目与摘要快照"),
    ("pm_workspace_state_signature", "获取工作台轻量状态版本号与指纹"),
    ("pm_workspace_probe_all", "并发重新探测全部监控项目"),
    ("pm_workspace_probe_one", "重新探测单个项目状态"),
    ("pm_workspace_add_project", "添加本地项目到监控清单"),
    ("pm_workspace_add_projects_batch", "批量添加本地项目目录"),
    ("pm_workspace_remove_project", "从监控清单移除项目（不删磁盘目录）"),
    ("pm_workspace_undo_remove_project", "撤销最近一次项目移除"),
    ("pm_workspace_toggle_pin", "切换项目置顶状态"),
    ("pm_workspace_select_project", "切换当前活跃项目"),
    ("pm_workspace_update_note", "更新项目备注"),
    ("pm_workspace_scan_parent_dir", "扫描父目录下的候选项目"),
    ("pm_workspace_preview_legacy_import", "预览旧插件可导入项目清单"),
    ("pm_workspace_import_legacy_plugins", "从旧插件导入项目清单"),
    ("pm_workspace_get_ui_state", "读取持久化界面布局与主题状态"),
    ("pm_workspace_save_ui_state", "保存界面布局与主题状态"),
    ("pm_cache_stats", "查看跨宿主共享磁盘缓存目录、项目数与占用体积"),
    ("pm_cache_clear", "清空单个项目或全部跨宿主共享缓存"),
    ("pm_system_pick_directory_start", "异步打开系统原生文件夹选择窗口并返回会话 ID"),
    ("pm_system_pick_directory_poll", "非阻塞查询系统原生文件夹选择窗口的结果"),
    ("pm_workspace_clone_start", "异步启动 Git 远程仓库克隆并在完成后可选自动加入监控"),
    ("pm_workspace_clone_status", "非阻塞查询 Git 仓库克隆任务进度、阶段与脱敏日志"),
    ("pm_workspace_clone_cancel", "取消正在进行的 Git 仓库克隆并清理本次新建残余目录"),
    // Git 可视化工作台（20）
    ("pm_git_load_bundle", "加载 Git 仓库概览、本地变更与首页提交历史"),
    ("pm_git_get_repo_state", "读取 Git 仓库轻量状态指纹"),
    ("pm_git_get_working_status", "读取工作区四态变更清单"),
    ("pm_git_get_working_diff", "读取工作区单文件词级高亮 Diff"),
    ("pm_git_stage", "暂存指定或全部变更文件"),
    ("pm_git_unstage", "取消暂存指定或全部文件"),
    ("pm_git_discard", "安全放弃工作区本地修改"),
    ("pm_git_commit", "使用中文提交语创建本地提交或 Amend"),
    ("pm_git_get_history", "分页读取多车道提交历史图"),
    ("pm_git_get_commit_detail", "读取单笔提交详情与改动文件列表"),
    ("pm_git_get_commit_file_diff", "读取历史提交单文件 Diff"),
    ("pm_git_checkout_branch", "切换本地或远端分支"),
    ("pm_git_create_branch", "创建新分支"),
    ("pm_git_delete_branch", "安全删除本地分支"),
    ("pm_git_stash_action", "管理 Git Stash 暂存栈"),
    ("pm_git_fetch_repo", "安全同步当前仓库远端分支"),
    ("pm_git_fetch_all_repos", "并发同步全部监控仓库远端分支"),
    ("pm_git_pull_branch", "拉取当前分支的远端更新到本地"),
    ("pm_git_pull_all_repos", "并发拉取全部监控仓库当前分支的远端更新"),
    ("pm_git_push_branch", "用户显式确认后推送当前分支到远端"),
    ("pm_git_push_all_repos", "并发推送全部监控仓库中有待推提交的本地分支"),
    ("pm_git_preview_merge_chain", "预览灯笼合并分支计划与冲突"),
    ("pm_git_execute_merge_chain", "执行灯笼合并分支计划"),
    ("pm_git_auto_commit_status", "查询本地 AI 自动分步提交 CLI 状态与当前任务"),
    ("pm_git_auto_commit_start", "在后台启动本地 AI 自动分步提交任务"),
    ("pm_git_auto_commit_cancel", "取消正在运行的自动分步提交后台任务"),
    ("pm_git_auto_commit_dismiss", "关闭已完成或失败的自动提交横幅记录"),
    // 开发步骤看板（严格单路径 .agents/steps，4）
    ("pm_steps_load_workspace", "解析项目 .agents/steps 完整路线图与登记处"),
    ("pm_steps_get_signature", "获取 .agents/steps 目录指纹"),
    ("pm_steps_read_doc", "读取步骤或笔记 Markdown 文档与目录"),
    ("pm_steps_read_local_asset", "读取步骤文档引用的本地图片为 Data URL"),
    // 文件管理与预览（12）
    ("pm_files_list_dir", "懒加载单层目录条目"),
    ("pm_files_get_git_badges", "获取目录树 Git 状态角标与祖先冒泡圆点"),
    ("pm_files_read_file", "读取代码/Markdown/CSV/图片等文件预览内容"),
    ("pm_files_save_file", "带 mtime 防覆盖校验保存编辑文件"),
    ("pm_files_create_entry", "新建文件或文件夹"),
    ("pm_files_rename_entry", "重命名文件或文件夹"),
    ("pm_files_open_in_explorer", "在系统资源管理器中直接打开目录"),
    ("pm_files_reveal_in_explorer", "在系统资源管理器中定位文件"),
    ("pm_files_open_in_terminal", "在系统终端中打开目录"),
    ("pm_files_fuzzy_search", "全工程文件名模糊定位"),
    ("pm_files_content_search", "全工程并发全文搜索"),
    ("pm_files_resolve_code_location", "解析文档中代码路径与行号引用"),
    // 统一导航栈、命令面板与快捷键（7）
    ("pm_nav_push", "记录跨专题导航历史"),
    ("pm_nav_back", "跨专题导航后退"),
    ("pm_nav_forward", "跨专题导航前进"),
    ("pm_nav_state", "获取导航历史栈状态"),
    ("pm_palette_commands", "查询统一命令面板候选项"),
    ("pm_palette_cross_search", "查询跨专题聚合检索候选项"),
    ("pm_shortcuts_list", "获取全局快捷键注册表"),
    // 两层 .agents/skills 技能中心（8）
    ("pm_skills_scan", "扫描用户全局或项目级 .agents/skills 四态体检报告"),
    ("pm_skills_preflight", "工作流启动前检查核心技能就绪状态"),
    ("pm_skills_install_one", "一键安装单个缺失核心技能"),
    ("pm_skills_install_all_missing", "一键补齐全部缺失核心技能"),
    ("pm_skills_preview_update", "生成技能更新前逐行 Diff 预览"),
    ("pm_skills_apply_update", "先自动备份旧版再更新核心技能"),
    ("pm_skills_rollback", "从最近自动备份逐字节回滚核心技能"),
    ("pm_skills_create_custom", "新建自定义 SKILL.md 骨架"),
];

/// 构建带标准 SEP-1865 元数据的 `tools/list` 清单
pub fn list_tools() -> Vec<Value> {
    let mut out = Vec::with_capacity(APP_ONLY_TOOL_SPECS.len() + 3);

    // 1. 主界面入口工具（模型 + 应用可见，带 aux_pane 与 global 双入口）
    out.push(json!({
        "name": "open_projects_mgr",
        "title": "开发平台",
        "description": "打开本地开发平台工作台（开发步骤严格单路径 .agents/steps、Git 可视化分支图与 Diff、文件预览编辑、.agents 技能中心），支持右侧辅助栏与左侧全页视图。",
        "inputSchema": {
            "type": "object",
            "properties": {
                "projectPath": {
                    "type": "string",
                    "description": "可选：要打开或自动加入监控的项目绝对路径；留空时自动定位最近活跃工作区"
                },
                "topic": {
                    "type": "string",
                    "enum": ["steps", "git", "files", "overview"],
                    "description": "可选：初始打开的专题（steps / git / files / overview）"
                },
                "openFile": {
                    "type": "string",
                    "description": "可选：初始定位的项目相对文件路径"
                }
            }
        },
        "_meta": {
            "ui": {
                "resourceUri": APP_RESOURCE_URI
            },
            "com.google.antigravity/ui": {
                "entrypoints": [
                    {
                        "type": "aux_pane",
                        "title": "开发平台",
                        "hideFloatingComposer": true
                    },
                    {
                        "type": "global",
                        "title": "开发平台"
                    }
                ]
            }
        }
    }));

    // 2. 只读模型可见辅助工具（供 AGY 对话直接读取多项目状态）
    out.push(json!({
        "name": "list_monitored_projects",
        "title": "List Monitored Projects",
        "description": "只读列出 projects-mgr 当前监控的所有本地项目及其 Git 分支、未提交文件数与 .agents/steps 开发步骤进度。",
        "inputSchema": {
            "type": "object",
            "properties": {}
        }
    }));

    out.push(json!({
        "name": "get_project_summary",
        "title": "Get Project Summary",
        "description": "只读查询指定项目目录的 Git 分支/变更数与严格单路径 .agents/steps 开发步骤进度摘要。",
        "inputSchema": {
            "type": "object",
            "properties": {
                "projectPath": {
                    "type": "string",
                    "description": "本地项目根目录绝对路径"
                }
            },
            "required": ["projectPath"]
        }
    }));

    // 3. 纯前端可见的 app-only 业务工具（1:1 映射步骤 8 纯 Rust 服务层）
    for (name, desc) in APP_ONLY_TOOL_SPECS {
        out.push(json!({
            "name": name,
            "description": desc,
            "inputSchema": {
                "type": "object",
                "additionalProperties": true
            },
            "_meta": {
                "ui": {
                    "visibility": ["app"]
                }
            }
        }));
    }

    out
}

/// 统一执行 `tools/call` 并返回规范的 MCP CallToolResult（永不泄漏明文密钥）
pub fn dispatch_tool_call(
    svc: &WorkspaceService,
    name: &str,
    args: &Value,
) -> Result<Value, String> {
    match name {
        // 模型可见入口与只读摘要
        "open_projects_mgr" => handle_open_projects_mgr(svc, args),
        "list_monitored_projects" => handle_list_monitored_projects(svc),
        "get_project_summary" => handle_get_project_summary(svc, args),

        // 工作区（17）
        "pm_workspace_bootstrap" => wrap_ok(svc.get_bootstrap().map_err(err_s)?),
        "pm_workspace_list_projects" => wrap_ok(svc.list_projects().map_err(err_s)?),
        "pm_workspace_state_signature" => wrap_ok(svc.get_state_signature()),
        "pm_workspace_probe_all" => {
            let force = arg_bool(args, "force", false);
            wrap_ok(svc.probe_all_projects(force).map_err(err_s)?)
        }
        "pm_workspace_probe_one" => {
            let path = req_str(args, "path")?;
            let force = arg_bool(args, "force", false);
            wrap_ok(svc.probe_one_project(&path, force).map_err(err_s)?)
        }
        "pm_workspace_add_project" => {
            let path = req_str(args, "path")?;
            wrap_ok(svc.add_project(&path).map_err(err_s)?)
        }
        "pm_workspace_add_projects_batch" => {
            let paths: Vec<String> = parse_field(args, "paths")?;
            wrap_ok(svc.add_projects_batch(&paths).map_err(err_s)?)
        }
        "pm_workspace_remove_project" => {
            let path = req_str(args, "path")?;
            wrap_ok(svc.remove_project(&path).map_err(err_s)?)
        }
        "pm_workspace_undo_remove_project" => wrap_ok(svc.undo_remove_project().map_err(err_s)?),
        "pm_workspace_toggle_pin" => {
            let path = req_str(args, "path")?;
            wrap_ok(svc.toggle_pin_project(&path).map_err(err_s)?)
        }
        "pm_workspace_select_project" => {
            let path = opt_str(args, "path");
            wrap_ok(svc.select_project(path.as_deref()).map_err(err_s)?)
        }
        "pm_workspace_update_note" => {
            let path = req_str(args, "path")?;
            let note = opt_str(args, "note");
            wrap_ok(svc.update_project_note(&path, note).map_err(err_s)?)
        }
        "pm_workspace_scan_parent_dir" => {
            let parent_dir = req_str(args, "parentDir")?;
            wrap_ok(svc.scan_parent_directory(&parent_dir).map_err(err_s)?)
        }
        "pm_workspace_preview_legacy_import" => wrap_ok(svc.preview_legacy_import()),
        "pm_workspace_import_legacy_plugins" => {
            wrap_ok(svc.import_legacy_plugins().map_err(err_s)?)
        }
        "pm_workspace_get_ui_state" => wrap_ok(svc.get_ui_state()),
        "pm_workspace_save_ui_state" => {
            let ui_state: UiLayoutState = parse_field(args, "uiState")?;
            wrap_ok(svc.save_ui_state(ui_state).map_err(err_s)?)
        }
        "pm_cache_stats" => wrap_ok(svc.cache_stats()),
        "pm_cache_clear" => {
            let repo_path = opt_str(args, "repoPath");
            wrap_ok(svc.clear_cache(repo_path.as_deref()).map_err(err_s)?)
        }
        "pm_system_pick_directory_start" => {
            let req: DirectoryPickerStartReq = parse_req(args)?;
            wrap_ok(svc.directory_picker_runner().start(&req).map_err(err_s)?)
        }
        "pm_system_pick_directory_poll" => {
            let req: DirectoryPickerPollReq = parse_req(args)?;
            wrap_ok(svc.directory_picker_runner().poll(&req.job_id))
        }
        "pm_workspace_clone_start" => {
            let req: GitCloneStartReq = parse_req(args)?;
            wrap_ok(svc.clone_repo_start(&req).map_err(err_s)?)
        }
        "pm_workspace_clone_status" => {
            let job_id = req_str(args, "jobId")?;
            wrap_ok(svc.clone_repo_status(&job_id).map_err(err_s)?)
        }
        "pm_workspace_clone_cancel" => {
            let job_id = req_str(args, "jobId")?;
            wrap_ok(svc.clone_repo_cancel(&job_id).map_err(err_s)?)
        }

        // Git（20）
        "pm_git_load_bundle" => {
            let req: GitLoadBundleReq = parse_req(args)?;
            wrap_ok(git_svc::git_load_bundle(&req).map_err(err_s)?)
        }
        "pm_git_get_repo_state" => {
            let req: GitRepoStateReq = parse_req(args)?;
            wrap_ok(git_svc::git_get_repo_state(&req).map_err(err_s)?)
        }
        "pm_git_get_working_status" => {
            let repo_path = req_str(args, "repoPath")?;
            wrap_ok(git_svc::git_get_working_status(&repo_path).map_err(err_s)?)
        }
        "pm_git_get_working_diff" => {
            let req: GitWorkingDiffReq = parse_req(args)?;
            wrap_ok(git_svc::git_get_working_diff(&req).map_err(err_s)?)
        }
        "pm_git_stage" => {
            let req: GitStageReq = parse_req(args)?;
            wrap_ok(git_svc::git_stage(&req).map_err(err_s)?)
        }
        "pm_git_unstage" => {
            let req: GitStageReq = parse_req(args)?;
            wrap_ok(git_svc::git_unstage(&req).map_err(err_s)?)
        }
        "pm_git_discard" => {
            let req: GitDiscardReq = parse_req(args)?;
            wrap_ok(git_svc::git_discard(&req).map_err(err_s)?)
        }
        "pm_git_commit" => {
            let req: GitCommitReq = parse_req(args)?;
            wrap_ok(git_svc::git_commit(&req).map_err(err_s)?)
        }
        "pm_git_get_history" => {
            let req: GitHistoryReq = parse_req(args)?;
            wrap_ok(git_svc::git_get_history(&req).map_err(err_s)?)
        }
        "pm_git_get_commit_detail" => {
            let req: GitCommitDetailReq = parse_req(args)?;
            wrap_ok(git_svc::git_get_commit_detail(&req).map_err(err_s)?)
        }
        "pm_git_get_commit_file_diff" => {
            let req: GitCommitFileDiffReq = parse_req(args)?;
            wrap_ok(git_svc::git_get_commit_file_diff(&req).map_err(err_s)?)
        }
        "pm_git_checkout_branch" => {
            let req: GitBranchCheckoutReq = parse_req(args)?;
            git_svc::git_checkout_branch(&req).map_err(err_s)?;
            wrap_ok(Value::Null)
        }
        "pm_git_create_branch" => {
            let req: GitBranchCreateReq = parse_req(args)?;
            git_svc::git_create_branch(&req).map_err(err_s)?;
            wrap_ok(Value::Null)
        }
        "pm_git_delete_branch" => {
            let req: GitBranchDeleteReq = parse_req(args)?;
            git_svc::git_delete_branch(&req).map_err(err_s)?;
            wrap_ok(Value::Null)
        }
        "pm_git_stash_action" => {
            let req: GitStashReq = parse_req(args)?;
            wrap_ok(git_svc::git_stash_action(&req).map_err(err_s)?)
        }
        "pm_git_fetch_repo" => {
            let repo_path = req_str(args, "repoPath")?;
            wrap_ok(git_svc::git_fetch_repo(&repo_path).map_err(err_s)?)
        }
        "pm_git_fetch_all_repos" => {
            let paths = svc.all_project_paths();
            wrap_ok(git_svc::git_fetch_all_repos(&paths))
        }
        "pm_git_pull_branch" => {
            let repo_path = req_str(args, "repoPath")?;
            wrap_ok(git_svc::git_pull_branch(&repo_path).map_err(err_s)?)
        }
        "pm_git_pull_all_repos" => {
            let paths = svc.all_project_paths();
            wrap_ok(git_svc::git_pull_all_repos(&paths))
        }
        "pm_git_push_branch" => {
            let repo_path = req_str(args, "repoPath")?;
            wrap_ok(git_svc::git_push_branch(&repo_path).map_err(err_s)?)
        }
        "pm_git_push_all_repos" => {
            let paths = svc.all_project_paths();
            wrap_ok(git_svc::git_push_all_repos(&paths))
        }
        "pm_git_preview_merge_chain" => {
            let req: GitMergeChainPreviewReq = parse_req(args)?;
            wrap_ok(git_svc::git_preview_merge_chain(&req).map_err(err_s)?)
        }
        "pm_git_execute_merge_chain" => {
            let req: GitMergeChainExecuteReq = parse_req(args)?;
            wrap_ok(git_svc::git_execute_merge_chain(&req).map_err(err_s)?)
        }
        "pm_git_auto_commit_status" => {
            let repo_path = req_str(args, "repoPath")?;
            wrap_ok(svc.auto_commit_runner().status(&repo_path))
        }
        "pm_git_auto_commit_start" => {
            let req: GitAutoCommitStartReq = parse_req(args)?;
            wrap_ok(svc.auto_commit_runner().start(&req).map_err(err_s)?)
        }
        "pm_git_auto_commit_cancel" => {
            let repo_path = req_str(args, "repoPath")?;
            wrap_ok(svc.auto_commit_runner().cancel(&repo_path))
        }
        "pm_git_auto_commit_dismiss" => {
            let repo_path = req_str(args, "repoPath")?;
            wrap_ok(svc.auto_commit_runner().dismiss(&repo_path))
        }

        // Steps（4）
        "pm_steps_load_workspace" => {
            let req: StepsWorkspaceReq = parse_req(args)?;
            wrap_ok(steps_svc::steps_load_workspace(&req).map_err(err_s)?)
        }
        "pm_steps_get_signature" => {
            let repo_path = req_str(args, "repoPath")?;
            wrap_ok(steps_svc::steps_get_signature(&repo_path).map_err(err_s)?)
        }
        "pm_steps_read_doc" => {
            let req: StepsDocReadReq = parse_req(args)?;
            wrap_ok(steps_svc::steps_read_doc(&req).map_err(err_s)?)
        }
        "pm_steps_read_local_asset" => {
            let req: StepsLocalAssetReq = parse_req(args)?;
            wrap_ok(steps_svc::steps_read_local_asset(&req).map_err(err_s)?)
        }

        // Files（10）
        "pm_files_list_dir" => {
            let req: FilesListDirReq = parse_req(args)?;
            wrap_ok(files_svc::files_list_dir(&req).map_err(err_s)?)
        }
        "pm_files_get_git_badges" => {
            let repo_path = req_str(args, "repoPath")?;
            wrap_ok(files_svc::files_get_git_badges(&repo_path).map_err(err_s)?)
        }
        "pm_files_read_file" => {
            let req: FilesReadReq = parse_req(args)?;
            wrap_ok(files_svc::files_read_file(&req).map_err(err_s)?)
        }
        "pm_files_save_file" => {
            let req: FilesSaveReq = parse_req(args)?;
            wrap_ok(files_svc::files_save_file(&req).map_err(err_s)?)
        }
        "pm_files_create_entry" => {
            let req: FilesCreateReq = parse_req(args)?;
            wrap_ok(files_svc::files_create_entry(&req).map_err(err_s)?)
        }
        "pm_files_rename_entry" => {
            let req: FilesRenameReq = parse_req(args)?;
            wrap_ok(files_svc::files_rename_entry(&req).map_err(err_s)?)
        }
        "pm_files_open_in_explorer" => {
            let req: FilesPathReq = parse_req(args)?;
            files_svc::files_open_in_explorer(&req).map_err(err_s)?;
            wrap_ok(Value::Null)
        }
        "pm_files_reveal_in_explorer" => {
            let req: FilesPathReq = parse_req(args)?;
            files_svc::files_reveal_in_explorer(&req).map_err(err_s)?;
            wrap_ok(Value::Null)
        }
        "pm_files_open_in_terminal" => {
            let req: FilesPathReq = parse_req(args)?;
            files_svc::files_open_in_terminal(&req).map_err(err_s)?;
            wrap_ok(Value::Null)
        }
        "pm_files_fuzzy_search" => {
            let req: FilesFuzzySearchReq = parse_req(args)?;
            wrap_ok(files_svc::files_fuzzy_search(&req).map_err(err_s)?)
        }
        "pm_files_content_search" => {
            let req: FilesContentSearchReq = parse_req(args)?;
            wrap_ok(files_svc::files_content_search(&req).map_err(err_s)?)
        }
        "pm_files_resolve_code_location" => {
            let req: FilesResolveLocationReq = parse_req(args)?;
            wrap_ok(files_svc::files_resolve_code_location(&req).map_err(err_s)?)
        }

        // Navigation / Palette / Shortcuts（7）
        "pm_nav_push" => {
            let target: NavigationTarget = parse_field(args, "target")?;
            wrap_ok(svc.nav_push(target))
        }
        "pm_nav_back" => wrap_ok(svc.nav_back()),
        "pm_nav_forward" => wrap_ok(svc.nav_forward()),
        "pm_nav_state" => wrap_ok(svc.nav_state()),
        "pm_palette_commands" => {
            let req: PaletteQueryReq = parse_req(args)?;
            wrap_ok(nav_svc::palette_commands(svc, &req))
        }
        "pm_palette_cross_search" => {
            let req: PaletteQueryReq = parse_req(args)?;
            wrap_ok(nav_svc::palette_cross_search(svc, &req))
        }
        "pm_shortcuts_list" => wrap_ok(nav_svc::list_shortcuts()),

        // Skills（8）
        "pm_skills_scan" => {
            let req: SkillsScanReq = parse_req(args)?;
            wrap_ok(
                skills_svc::skills_scan(svc, req.repo_path.as_deref(), req.scope).map_err(err_s)?,
            )
        }
        "pm_skills_preflight" => {
            let req: SkillsPreflightReq = parse_req(args)?;
            wrap_ok(skills_svc::skills_preflight(
                svc,
                req.repo_path.as_deref(),
                &req.skill_names,
            ))
        }
        "pm_skills_install_one" => {
            let req: SkillTargetReq = parse_req(args)?;
            wrap_ok(
                skills_svc::skills_install_one(
                    svc,
                    req.repo_path.as_deref(),
                    req.scope,
                    &req.skill_name,
                )
                .map_err(err_s)?,
            )
        }
        "pm_skills_install_all_missing" => {
            let req: SkillsScanReq = parse_req(args)?;
            wrap_ok(
                skills_svc::skills_install_all_missing(svc, req.repo_path.as_deref(), req.scope)
                    .map_err(err_s)?,
            )
        }
        "pm_skills_preview_update" => {
            let req: SkillTargetReq = parse_req(args)?;
            wrap_ok(
                skills_svc::skills_preview_update(
                    svc,
                    req.repo_path.as_deref(),
                    req.scope,
                    &req.skill_name,
                )
                .map_err(err_s)?,
            )
        }
        "pm_skills_apply_update" => {
            let req: SkillTargetReq = parse_req(args)?;
            wrap_ok(
                skills_svc::skills_apply_update(
                    svc,
                    req.repo_path.as_deref(),
                    req.scope,
                    &req.skill_name,
                )
                .map_err(err_s)?,
            )
        }
        "pm_skills_rollback" => {
            let req: SkillTargetReq = parse_req(args)?;
            wrap_ok(
                skills_svc::skills_rollback(
                    svc,
                    req.repo_path.as_deref(),
                    req.scope,
                    &req.skill_name,
                )
                .map_err(err_s)?,
            )
        }
        "pm_skills_create_custom" => {
            let req: SkillCreateCustomReq = parse_req(args)?;
            wrap_ok(
                skills_svc::skills_create_custom(
                    svc,
                    req.repo_path.as_deref(),
                    req.scope,
                    &req.name,
                    &req.summary_cn,
                    &req.trigger_hint,
                )
                .map_err(err_s)?,
            )
        }

        other => Err(format!("未知的 MCP 工具：{other}")),
    }
}

fn err_s(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn wrap_ok<T: Serialize>(data: T) -> Result<Value, String> {
    let val = serde_json::to_value(data).map_err(|e| format!("序列化工具结果失败：{e}"))?;
    let text = serde_json::to_string(&val).unwrap_or_else(|_| "{}".to_string());
    Ok(json!({
        "content": [{ "type": "text", "text": text }],
        "structuredContent": { "data": val }
    }))
}

fn parse_req<T: DeserializeOwned>(args: &Value) -> Result<T, String> {
    let target = args.get("req").unwrap_or(args);
    serde_json::from_value(target.clone()).map_err(|e| format!("参数解析失败：{e}"))
}

fn parse_field<T: DeserializeOwned>(args: &Value, key: &str) -> Result<T, String> {
    let val = args
        .get(key)
        .ok_or_else(|| format!("缺少必需参数：{key}"))?;
    serde_json::from_value(val.clone()).map_err(|e| format!("参数 `{key}` 格式无效：{e}"))
}

fn req_str(args: &Value, key: &str) -> Result<String, String> {
    args.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .ok_or_else(|| format!("缺少必需字符串参数：{key}"))
}

fn opt_str(args: &Value, key: &str) -> Option<String> {
    args.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
}

fn arg_bool(args: &Value, key: &str, default_val: bool) -> bool {
    args.get(key).and_then(Value::as_bool).unwrap_or(default_val)
}

fn read_tracked_latest_workspace(data_dir: &Path) -> Option<String> {
    let map_path = data_dir.join("conv-workspaces.json");
    let raw = fs::read_to_string(map_path).ok()?;
    let parsed: Value = serde_json::from_str(&raw).ok()?;
    let ws = parsed
        .get("latest")
        .and_then(|l| l.get("workspacePath"))
        .and_then(Value::as_str)?
        .trim();
    if !ws.is_empty() && Path::new(ws).is_dir() {
        Some(ws.to_string())
    } else {
        None
    }
}

fn handle_open_projects_mgr(svc: &WorkspaceService, args: &Value) -> Result<Value, String> {
    let explicit_project = args
        .get("projectPath")
        .or_else(|| args.get("rootPath"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);

    let topic_raw = args
        .get("topic")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let open_file = args
        .get("openFile")
        .and_then(Value::as_str)
        .map(|s| s.trim().replace('\\', "/"))
        .filter(|s| !s.is_empty());

    let candidate_project =
        explicit_project.or_else(|| read_tracked_latest_workspace(svc.data_dir()));

    let mut initial_project: Option<String> = None;
    if let Some(ref proj) = candidate_project
        && Path::new(proj).is_dir()
        && let Ok(added) = svc.add_project(proj)
    {
        initial_project = Some(added.entry.path.clone());
        let _ = svc.select_project(Some(&added.entry.path));
    }

    let snap = svc.list_projects().map_err(|e| e.to_string())?;
    let resolved_project = initial_project
        .or(snap.last_project.clone())
        .or_else(|| snap.projects.first().map(|p| p.path.clone()));

    let initial_topic = match topic_raw {
        Some("overview") => "overview".to_string(),
        Some(other) => ActiveTopic::from_cli_arg(other)
            .map(|t| match t {
                ActiveTopic::Steps => "steps",
                ActiveTopic::Git => "git",
                ActiveTopic::Files => "files",
            })
            .unwrap_or("steps")
            .to_string(),
        None => {
            if open_file.is_some() {
                "files".to_string()
            } else {
                "steps".to_string()
            }
        }
    };

    let summary_text = match resolved_project.as_deref() {
        Some(p) => format!(
            "已打开开发平台工作台（当前项目：{p}，初始专题：{initial_topic}，共监控 {} 个项目）。",
            snap.projects.len()
        ),
        None => format!(
            "已打开开发平台工作台（当前监控 {} 个项目，可在界面中添加本地项目目录）。",
            snap.projects.len()
        ),
    };

    let structured = json!({
        "initialProject": resolved_project,
        "initialTopic": initial_topic,
        "openFile": open_file,
        "projectCount": snap.projects.len(),
        "stateSignature": snap.state_signature,
    });

    Ok(json!({
        "content": [{ "type": "text", "text": summary_text }],
        "structuredContent": structured,
    }))
}

fn handle_list_monitored_projects(svc: &WorkspaceService) -> Result<Value, String> {
    let snap = svc.list_projects().map_err(err_s)?;
    let items: Vec<Value> = snap
        .projects
        .iter()
        .map(|p| {
            let sum = snap.summaries.get(&path_compare_key(&p.path));
            json!({
                "name": p.name,
                "path": p.path,
                "pinned": p.pinned,
                "branch": sum.map(|s| s.git.display_branch()),
                "dirtyCount": sum.map(|s| s.git.total_dirty()).unwrap_or(0),
                "hasStepsDir": sum.map(|s| s.steps.has_steps_dir).unwrap_or(false),
                "completedSegments": sum.map(|s| s.steps.completed_segments).unwrap_or(0),
                "totalSegments": sum.map(|s| s.steps.total_segments).unwrap_or(0),
                "openFixes": sum.map(|s| s.steps.open_fixes).unwrap_or(0),
            })
        })
        .collect();

    let text = format!("当前共监控 {} 个本地项目。", items.len());
    Ok(json!({
        "content": [{ "type": "text", "text": text }],
        "structuredContent": {
            "count": items.len(),
            "lastProject": snap.last_project,
            "projects": items,
        }
    }))
}

fn handle_get_project_summary(svc: &WorkspaceService, args: &Value) -> Result<Value, String> {
    let project_path = req_str(args, "projectPath")?;
    let summary = svc.probe_one_project(&project_path, false).map_err(err_s)?;
    let text = format!(
        "项目 {}：Git 分支 {}（{} 处未提交变更），.agents/steps {}（{}/{} 分段完成，{} 项待修复）。",
        summary.path,
        summary.git.display_branch(),
        summary.git.total_dirty(),
        if summary.steps.has_steps_dir {
            "已启用"
        } else {
            "未启用"
        },
        summary.steps.completed_segments,
        summary.steps.total_segments,
        summary.steps.open_fixes
    );
    Ok(json!({
        "content": [{ "type": "text", "text": text }],
        "structuredContent": {
            "summary": summary
        }
    }))
}
