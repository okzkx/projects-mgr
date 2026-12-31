//! 命令行参数解析与纯 Rust CLI 子命令执行层：
//! 支持桌面启动定位参数、MCP 服务端选项，以及 `list` / `summary` / `steps` / `git` / `probe` / `help` 只读子命令（支持 `--json` 输出）。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::git::{CloneRepoOptions, resolve_clone_plan, run_git_clone_blocking};
use crate::model::{
    ActiveTopic, ProjectSummary, normalize_project_path, path_compare_key,
};
use crate::monitor::MonitorEngine;
use crate::service::{
    GitLoadBundleReq, StepsWorkspaceReq,
};
use crate::storage::{
    ProjectStore, SharedCache, resolve_app_data_dir,
};

/// 命令行只读子命令（不弹出桌面窗口、不启动文件监听、严禁暴露任何明文凭据）
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CliCommand {
    Help,
    List {
        #[serde(default)]
        refresh: bool,
    },
    Summary {
        path: Option<PathBuf>,
    },
    Steps {
        path: Option<PathBuf>,
        #[serde(default)]
        refresh: bool,
    },
    Git {
        path: Option<PathBuf>,
        #[serde(default)]
        refresh: bool,
    },
    Probe {
        path: Option<PathBuf>,
        #[serde(default)]
        all: bool,
    },
    Clone {
        url: Option<String>,
        parent_dir: Option<PathBuf>,
        folder_name: Option<String>,
        branch: Option<String>,
        depth: Option<u32>,
        #[serde(default)]
        recurse_submodules: bool,
        #[serde(default)]
        no_add: bool,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CliOptions {
    pub show_version: bool,
    pub self_check: bool,
    pub target_dir: Option<PathBuf>,
    pub initial_topic: Option<ActiveTopic>,
    pub state_dir: Option<PathBuf>,
    #[serde(default)]
    pub cache_dir: Option<PathBuf>,
    pub open_file: Option<String>,
    pub search_query: Option<String>,
    pub git_tab: Option<String>,
    pub steps_tab: Option<String>,
    pub overview: bool,
    pub open_chat: bool,
    pub open_settings: Option<String>,
    pub mcp_mode: bool,
    pub app_html: Option<PathBuf>,
    pub plugin_root: Option<PathBuf>,
    #[serde(default)]
    pub command: Option<CliCommand>,
    #[serde(default)]
    pub json_output: bool,
}

impl CliOptions {
    pub fn parse_from<I, S>(args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let items: Vec<String> = args.into_iter().map(Into::into).collect();
        let mut opts = Self::default();
        let mut refresh_flag = false;
        let mut all_flag = false;
        let mut clone_folder_name: Option<String> = None;
        let mut clone_branch: Option<String> = None;
        let mut clone_depth: Option<u32> = None;
        let mut clone_submodules = false;
        let mut clone_no_add = false;
        let mut idx = 1;
        while idx < items.len() {
            let arg = items[idx].as_str();
            if arg == "--version" || arg == "-V" {
                opts.show_version = true;
            } else if arg == "--help" || arg == "-h" {
                opts.command = Some(CliCommand::Help);
            } else if arg == "--json" {
                opts.json_output = true;
            } else if arg == "--refresh" || arg == "--force" {
                refresh_flag = true;
            } else if arg == "--all" {
                all_flag = true;
            } else if arg == "--no-add" {
                clone_no_add = true;
            } else if arg == "--recurse-submodules" {
                clone_submodules = true;
            } else if arg == "--name" {
                if let Some(val) = items.get(idx + 1) {
                    let clean = val.trim().to_string();
                    if !clean.is_empty() {
                        clone_folder_name = Some(clean);
                    }
                    idx += 1;
                }
            } else if let Some(val) = arg.strip_prefix("--name=") {
                let clean = val.trim().to_string();
                if !clean.is_empty() {
                    clone_folder_name = Some(clean);
                }
            } else if arg == "--branch" || arg == "-b" {
                if let Some(val) = items.get(idx + 1) {
                    let clean = val.trim().to_string();
                    if !clean.is_empty() {
                        clone_branch = Some(clean);
                    }
                    idx += 1;
                }
            } else if let Some(val) = arg.strip_prefix("--branch=") {
                let clean = val.trim().to_string();
                if !clean.is_empty() {
                    clone_branch = Some(clean);
                }
            } else if arg == "--depth" {
                if let Some(val) = items.get(idx + 1) {
                    if let Ok(d) = val.trim().parse::<u32>()
                        && d > 0
                    {
                        clone_depth = Some(d);
                    }
                    idx += 1;
                }
            } else if let Some(val) = arg.strip_prefix("--depth=") {
                if let Ok(d) = val.trim().parse::<u32>()
                    && d > 0
                {
                    clone_depth = Some(d);
                }
            } else if arg == "--self-check" {
                opts.self_check = true;
            } else if arg == "--overview" {
                opts.overview = true;
            } else if arg == "--open-chat" {
                opts.open_chat = true;
            } else if arg == "--open-settings" {
                if let Some(val) = items.get(idx + 1)
                    && !val.starts_with('-')
                {
                    opts.open_settings = Some(val.trim().to_string());
                    idx += 1;
                } else {
                    opts.open_settings = Some("appearance".to_string());
                }
            } else if let Some(val) = arg.strip_prefix("--open-settings=") {
                let clean = val.trim().to_string();
                opts.open_settings = Some(if clean.is_empty() {
                    "appearance".to_string()
                } else {
                    clean
                });
            } else if arg == "--topic" {
                if let Some(val) = items.get(idx + 1) {
                    opts.initial_topic = ActiveTopic::from_cli_arg(val);
                    idx += 1;
                }
            } else if let Some(val) = arg.strip_prefix("--topic=") {
                opts.initial_topic = ActiveTopic::from_cli_arg(val);
            } else if arg == "--mcp" {
                opts.mcp_mode = true;
            } else if arg == "--data-dir" || arg == "--data_dir" {
                if let Some(val) = items.get(idx + 1) {
                    let norm = normalize_project_path(val);
                    if !norm.is_empty() {
                        opts.state_dir = Some(PathBuf::from(norm));
                    }
                    idx += 1;
                }
            } else if let Some(val) = arg
                .strip_prefix("--data_dir=")
                .or_else(|| arg.strip_prefix("--data-dir="))
            {
                let norm = normalize_project_path(val);
                if !norm.is_empty() {
                    opts.state_dir = Some(PathBuf::from(norm));
                }
            } else if arg == "--app-html" {
                if let Some(val) = items.get(idx + 1) {
                    let norm = normalize_project_path(val);
                    if !norm.is_empty() {
                        opts.app_html = Some(PathBuf::from(norm));
                    }
                    idx += 1;
                }
            } else if let Some(val) = arg.strip_prefix("--app-html=") {
                let norm = normalize_project_path(val);
                if !norm.is_empty() {
                    opts.app_html = Some(PathBuf::from(norm));
                }
            } else if arg == "--plugin-root" {
                if let Some(val) = items.get(idx + 1) {
                    let norm = normalize_project_path(val);
                    if !norm.is_empty() {
                        opts.plugin_root = Some(PathBuf::from(norm));
                    }
                    idx += 1;
                }
            } else if let Some(val) = arg.strip_prefix("--plugin-root=") {
                let norm = normalize_project_path(val);
                if !norm.is_empty() {
                    opts.plugin_root = Some(PathBuf::from(norm));
                }
            } else if arg == "--state-dir" {
                if let Some(val) = items.get(idx + 1) {
                    let norm = normalize_project_path(val);
                    if !norm.is_empty() {
                        opts.state_dir = Some(PathBuf::from(norm));
                    }
                    idx += 1;
                }
            } else if let Some(val) = arg.strip_prefix("--state-dir=") {
                let norm = normalize_project_path(val);
                if !norm.is_empty() {
                    opts.state_dir = Some(PathBuf::from(norm));
                }
            } else if arg == "--cache-dir" || arg == "--cache_dir" {
                if let Some(val) = items.get(idx + 1) {
                    let norm = normalize_project_path(val);
                    if !norm.is_empty() {
                        opts.cache_dir = Some(PathBuf::from(norm));
                    }
                    idx += 1;
                }
            } else if let Some(val) = arg
                .strip_prefix("--cache-dir=")
                .or_else(|| arg.strip_prefix("--cache_dir="))
            {
                let norm = normalize_project_path(val);
                if !norm.is_empty() {
                    opts.cache_dir = Some(PathBuf::from(norm));
                }
            } else if arg == "--open-file" {
                if let Some(val) = items.get(idx + 1) {
                    let clean = val.trim().trim_matches('"').replace('\\', "/");
                    if !clean.is_empty() {
                        opts.open_file = Some(clean);
                    }
                    idx += 1;
                }
            } else if let Some(val) = arg.strip_prefix("--open-file=") {
                let clean = val.trim().trim_matches('"').replace('\\', "/");
                if !clean.is_empty() {
                    opts.open_file = Some(clean);
                }
            } else if arg == "--search" {
                if let Some(val) = items.get(idx + 1) {
                    let clean = val.trim().to_string();
                    if !clean.is_empty() {
                        opts.search_query = Some(clean);
                    }
                    idx += 1;
                }
            } else if let Some(val) = arg.strip_prefix("--search=") {
                let clean = val.trim().to_string();
                if !clean.is_empty() {
                    opts.search_query = Some(clean);
                }
            } else if arg == "--git-tab" {
                if let Some(val) = items.get(idx + 1) {
                    let clean = val.trim().to_string();
                    if !clean.is_empty() {
                        opts.git_tab = Some(clean);
                    }
                    idx += 1;
                }
            } else if let Some(val) = arg.strip_prefix("--git-tab=") {
                let clean = val.trim().to_string();
                if !clean.is_empty() {
                    opts.git_tab = Some(clean);
                }
            } else if arg == "--steps-tab" {
                if let Some(val) = items.get(idx + 1) {
                    let clean = val.trim().to_string();
                    if !clean.is_empty() {
                        opts.steps_tab = Some(clean);
                    }
                    idx += 1;
                }
            } else if let Some(val) = arg.strip_prefix("--steps-tab=") {
                let clean = val.trim().to_string();
                if !clean.is_empty() {
                    opts.steps_tab = Some(clean);
                }
            } else if !arg.starts_with('-') {
                if opts.command.is_none() && opts.target_dir.is_none() {
                    match arg.trim().to_ascii_lowercase().as_str() {
                        "help" => {
                            opts.command = Some(CliCommand::Help);
                            idx += 1;
                            continue;
                        }
                        "list" | "ls" => {
                            opts.command = Some(CliCommand::List { refresh: false });
                            idx += 1;
                            continue;
                        }
                        "summary" | "status" => {
                            opts.command = Some(CliCommand::Summary { path: None });
                            idx += 1;
                            continue;
                        }
                        "steps" => {
                            opts.command = Some(CliCommand::Steps {
                                path: None,
                                refresh: false,
                            });
                            idx += 1;
                            continue;
                        }
                        "git" => {
                            opts.command = Some(CliCommand::Git {
                                path: None,
                                refresh: false,
                            });
                            idx += 1;
                            continue;
                        }
                        "probe" => {
                            opts.command = Some(CliCommand::Probe {
                                path: None,
                                all: false,
                            });
                            idx += 1;
                            continue;
                        }
                        "clone" => {
                            opts.command = Some(CliCommand::Clone {
                                url: None,
                                parent_dir: None,
                                folder_name: None,
                                branch: None,
                                depth: None,
                                recurse_submodules: false,
                                no_add: false,
                            });
                            idx += 1;
                            continue;
                        }
                        _ => {}
                    }
                }

                if let Some(CliCommand::Clone {
                    url, parent_dir, ..
                }) = opts.command.as_mut()
                {
                    if url.is_none() {
                        let raw = arg.trim().trim_matches(|c| c == '"' || c == '\'').trim();
                        if !raw.is_empty() {
                            *url = Some(raw.to_string());
                        }
                        idx += 1;
                        continue;
                    }
                    if parent_dir.is_none() {
                        let norm = normalize_project_path(arg);
                        if !norm.is_empty() {
                            *parent_dir = Some(PathBuf::from(norm));
                        }
                        idx += 1;
                        continue;
                    }
                }

                let norm = normalize_project_path(arg);
                if !norm.is_empty() {
                    match opts.command.as_mut() {
                        Some(
                            CliCommand::Summary { path }
                            | CliCommand::Steps { path, .. }
                            | CliCommand::Git { path, .. }
                            | CliCommand::Probe { path, .. },
                        ) if path.is_none() => {
                            *path = Some(PathBuf::from(norm));
                        }
                        None if opts.target_dir.is_none() => {
                            opts.target_dir = Some(PathBuf::from(norm));
                        }
                        _ => {}
                    }
                }
            }
            idx += 1;
        }

        if let Some(cmd) = opts.command.as_mut() {
            match cmd {
                CliCommand::List { refresh }
                | CliCommand::Steps { refresh, .. }
                | CliCommand::Git { refresh, .. }
                    if refresh_flag =>
                {
                    *refresh = true;
                }
                CliCommand::Probe { all, .. } if all_flag => {
                    *all = true;
                }
                CliCommand::Clone {
                    folder_name,
                    branch,
                    depth,
                    recurse_submodules,
                    no_add,
                    ..
                } => {
                    *folder_name = clone_folder_name;
                    *branch = clone_branch;
                    *depth = clone_depth;
                    *recurse_submodules = clone_submodules;
                    *no_add = clone_no_add;
                }
                _ => {}
            }
        }

        opts
    }
}

/// Release 构建采用 windows 子系统避免双击闪黑框；命令行执行 `--version`/`--self-check` 或 CLI 子命令时挂回父控制台输出
pub fn attach_parent_console_if_needed() {
    #[cfg(all(windows, not(debug_assertions)))]
    unsafe {
        let _ = windows::Win32::System::Console::AttachConsole(
            windows::Win32::System::Console::ATTACH_PARENT_PROCESS,
        );
    }
}

/// 生成帮助文本
pub fn format_cli_help(bin_name: &str) -> String {
    format!(
        "开发平台 (projects-mgr {version}) — 本地多项目开发平台 CLI 与无头 MCP 服务\n\
\n\
用法：\n\
  {bin_name} <子命令> [路径] [选项]\n\
\n\
常用子命令（纯只读查询，零界面弹窗、不暴露任何凭据）：\n\
  list [--refresh] [--json]       列出已监控的全部本地项目、Git 分支与 .agents/steps 进度\n\
  summary [路径] [--json]         查看指定目录（默认当前目录）的 Git 与 .agents/steps 综合摘要\n\
  steps [路径] [--refresh] [--json] 严格只认 <路径>/.agents/steps 解析路线图并复用跨宿主共享缓存\n\
  git [路径] [--refresh] [--json]   查看指定仓库当前分支、远端同步差与四态工作区变更并复用共享缓存\n\
  probe [路径 | --all] [--json]   实时探测单个目录或全部已监控项目状态\n\
  clone <仓库地址> [父目录] [--name 目录名] [--branch 分支] [--depth N] [--recurse-submodules] [--no-add] [--json]\n\
                                  克隆远程 Git 仓库到本地并默认加入监控列表\n\
  help                            显示本帮助说明\n\
\n\
通用选项：\n\
  --json                          以结构化 JSON 输出（适合脚本或 Agent 直接解析）\n\
  --refresh, --force              穿透共享缓存强制重新采集并回写跨宿主磁盘缓存\n\
  --state-dir <目录>              指定独立状态目录（同 --data-dir / --data_dir）\n\
  --cache-dir <目录>              指定跨宿主共享缓存目录（默认 %LOCALAPPDATA%\\projects-mgr\\shared-cache\\v1）\n\
  --self-check                    输出简洁环境自检报告\n\
  --version, -V                   打印版本号\n\
  --mcp                           以 stdio JSON-RPC 2.0 模式启动 Antigravity MCP App 服务端\n\
\n\
桌面启动参数（仅 projects-mgr.exe 生效）：\n\
  projects-mgr.exe [目录] [--topic steps|git|files] [--overview] [--open-file <相对路径>]\n",
        version = env!("CARGO_PKG_VERSION"),
        bin_name = bin_name,
    )
}

/// 解析目标目录：优先子命令显式路径 -> 位置参数 -> 当前工作目录
fn resolve_target_path(cmd_path: Option<&Path>, opts: &CliOptions) -> Result<String> {
    let raw = if let Some(p) = cmd_path {
        p.to_path_buf()
    } else if let Some(ref p) = opts.target_dir {
        p.clone()
    } else {
        std::env::current_dir().context("无法获取当前工作目录")?
    };
    let abs = if raw.is_absolute() {
        raw
    } else {
        std::env::current_dir()
            .context("无法解析相对路径")?
            .join(raw)
    };
    let norm = normalize_project_path(&abs.to_string_lossy());
    if norm.is_empty() {
        bail!("目标路径为空");
    }
    Ok(norm)
}

fn format_git_sync_tag(summary: &ProjectSummary) -> String {
    if !summary.git.is_repo {
        return "非 Git 仓库".to_string();
    }
    let mut parts = vec![format!("分支 {}", summary.git.display_branch())];
    if summary.git.conflicts > 0 {
        parts.push(format!("冲突 {}", summary.git.conflicts));
    }
    let dirty = summary.git.total_dirty();
    if dirty > 0 {
        parts.push(format!("未提交 {dirty}"));
    } else {
        parts.push("工作区干净".to_string());
    }
    if summary.git.ahead > 0 || summary.git.behind > 0 {
        parts.push(format!("↑{} ↓{}", summary.git.ahead, summary.git.behind));
    } else if summary.git.is_unpublished_branch() {
        parts.push("未发布分支".to_string());
    } else if summary.git.is_synced_with_remote() {
        parts.push("与远端同步".to_string());
    } else if !summary.git.has_remote {
        parts.push("纯本地".to_string());
    }
    parts.join(" | ")
}

fn format_steps_tag(summary: &ProjectSummary) -> String {
    if !summary.steps.has_steps_dir {
        return "无 .agents/steps".to_string();
    }
    let mut s = format!(
        "步骤 {}/{} · 分段 {}/{}",
        summary.steps.completed_steps,
        summary.steps.total_steps,
        summary.steps.completed_segments,
        summary.steps.total_segments
    );
    if let Some(ref next) = summary.steps.next_segment
        && !next.trim().is_empty()
    {
        s.push_str(&format!(" · 下一步 {next}"));
    }
    if summary.steps.open_fixes > 0 {
        s.push_str(&format!(" · 待修复 {}", summary.steps.open_fixes));
    }
    s
}

/// 执行纯 Rust CLI 只读子命令（不启文件监听、不改 `ui_state.json`、严禁输出任何密钥）
pub fn execute_cli_command(
    cmd: &CliCommand,
    opts: &CliOptions,
    bin_name: &str,
) -> Result<String> {
    match cmd {
        CliCommand::Help => Ok(format_cli_help(bin_name)),
        CliCommand::List { refresh } => {
            let data_dir = resolve_app_data_dir(opts.state_dir.as_deref())?;
            let store = ProjectStore::open_in_dir(data_dir.clone())?;
            let projects = store.projects().to_vec();
            let paths: Vec<String> = projects.iter().map(|p| p.path.clone()).collect();
            let shared_cache = SharedCache::open(opts.cache_dir.as_deref()).ok();
            let mut map: HashMap<String, ProjectSummary> = if !*refresh {
                shared_cache
                    .as_ref()
                    .map(SharedCache::read_summaries)
                    .unwrap_or_default()
            } else {
                HashMap::new()
            };
            let missing_or_all: Vec<String> = if *refresh {
                paths.clone()
            } else {
                paths
                    .iter()
                    .filter(|p| !map.contains_key(&path_compare_key(p)))
                    .cloned()
                    .collect()
            };
            if !missing_or_all.is_empty() {
                let engine = MonitorEngine::new();
                let probed = engine.probe_batch(&missing_or_all, *refresh);
                if let Some(ref c) = shared_cache {
                    let _ = c.merge_write_summaries(&probed);
                }
                for s in probed {
                    map.insert(path_compare_key(&s.path), s);
                }
            }

            if opts.json_output {
                let items: Vec<serde_json::Value> = projects
                    .iter()
                    .map(|p| {
                        let sum = map.get(&path_compare_key(&p.path));
                        json!({
                            "name": p.name,
                            "path": p.path,
                            "pinned": p.pinned,
                            "note": p.note,
                            "exists": sum.map(|s| s.exists).unwrap_or(false),
                            "health": sum.map(|s| s.health()),
                            "git": sum.map(|s| &s.git),
                            "steps": sum.map(|s| &s.steps),
                        })
                    })
                    .collect();
                let payload = json!({
                    "dataDir": data_dir.to_string_lossy(),
                    "count": items.len(),
                    "lastProject": store.last_project(),
                    "projects": items,
                });
                return Ok(serde_json::to_string_pretty(&payload)?);
            }

            if projects.is_empty() {
                return Ok(format!(
                    "当前未监控任何本地项目（状态目录：{}）。",
                    data_dir.display()
                ));
            }

            let mut lines = vec![format!(
                "当前共监控 {} 个本地项目（状态目录：{}）：",
                projects.len(),
                data_dir.display()
            )];
            for p in &projects {
                let pin = if p.pinned { "[置顶] " } else { "" };
                if let Some(sum) = map.get(&path_compare_key(&p.path)) {
                    let missing = if sum.exists { "" } else { " [路径缺失]" };
                    lines.push(format!(
                        "- {pin}{}{missing} ({})\n  Git: {}  |  开发步骤: {}",
                        p.name,
                        p.path,
                        format_git_sync_tag(sum),
                        format_steps_tag(sum),
                    ));
                } else {
                    lines.push(format!("- {pin}{} ({})", p.name, p.path));
                }
            }
            Ok(lines.join("\n"))
        }
        CliCommand::Summary { path } => {
            let target = resolve_target_path(path.as_deref(), opts)?;
            let engine = MonitorEngine::new();
            let summary = engine.probe_one(&target, true);
            if opts.json_output {
                return Ok(serde_json::to_string_pretty(&json!({
                    "path": summary.path,
                    "exists": summary.exists,
                    "health": summary.health(),
                    "summary": summary,
                }))?);
            }
            if !summary.exists {
                bail!("目录不存在：{}", summary.path);
            }
            Ok(format!(
                "项目：{}\nGit：{}\n开发步骤：{}",
                summary.path,
                format_git_sync_tag(&summary),
                format_steps_tag(&summary),
            ))
        }
        CliCommand::Steps { path, refresh } => {
            let target = resolve_target_path(path.as_deref(), opts)?;
            if !Path::new(&target).exists() {
                bail!("目录不存在：{target}");
            }
            let disk_override = opts
                .cache_dir
                .as_deref()
                .and_then(|d| SharedCache::in_dir(d.to_path_buf()).ok());
            let ws = crate::service::steps::steps_load_workspace_with_cache(
                &StepsWorkspaceReq {
                    repo_path: target.clone(),
                    force_refresh: Some(*refresh),
                    ..Default::default()
                },
                disk_override.as_ref(),
            )?;
            if opts.json_output {
                return Ok(serde_json::to_string_pretty(&ws)?);
            }
            if !ws.found {
                return Ok(format!(
                    "项目 {target} 未启用开发步骤（严格只认 <项目根>/.agents/steps）。"
                ));
            }
            let mut lines = vec![format!(
                "项目：{} | {}\n总体进度：{}%（步骤 {}/{}，分段 {}/{}，小步 {}，待修复 {}，外置拓展 {}）",
                ws.root_path,
                ws.title,
                ws.stats.progress_pct,
                ws.stats.completed_steps,
                ws.stats.total_steps,
                ws.stats.completed_segments,
                ws.stats.total_segments,
                ws.stats.total_subtasks,
                ws.stats.open_fixes,
                ws.stats.total_extensions,
            )];
            if let Some(ref focus) = ws.stats.next_focus {
                lines.push(format!(
                    "下一步聚焦：{} {}（步骤 {}：{}）",
                    focus.segment_id, focus.segment_title, focus.step_id, focus.step_title
                ));
            } else {
                lines.push("下一步聚焦：当前路线图已全段收官".to_string());
            }
            for step in &ws.steps {
                lines.push(format!(
                    "- 步骤 {:>2} [{}] {}（分段 {}/{}）",
                    step.id,
                    step.status_label,
                    step.title,
                    step.completed_segments,
                    step.total_segments,
                ));
            }
            Ok(lines.join("\n"))
        }
        CliCommand::Git { path, refresh } => {
            let target = resolve_target_path(path.as_deref(), opts)?;
            if !Path::new(&target).exists() {
                bail!("目录不存在：{target}");
            }
            let disk_override = opts
                .cache_dir
                .as_deref()
                .and_then(|d| SharedCache::in_dir(d.to_path_buf()).ok());
            let bundle = crate::service::git::git_load_bundle_with_cache(
                &GitLoadBundleReq {
                    repo_path: target.clone(),
                    force_refresh: Some(*refresh),
                    ..Default::default()
                },
                disk_override.as_ref(),
            )?;
            let engine = MonitorEngine::new();
            let summary = engine.probe_one(&target, *refresh);
            if !bundle.is_git_repo || !summary.git.is_repo {
                if opts.json_output {
                    return Ok(serde_json::to_string_pretty(&json!({
                        "repoPath": target,
                        "isRepo": false,
                        "git": summary.git,
                    }))?);
                }
                return Ok(format!("目录 {target} 不是 Git 仓库。"));
            }
            let status = match bundle.status {
                Some(s) => s,
                None => crate::service::git_get_working_status(&target)?,
            };
            if opts.json_output {
                return Ok(serde_json::to_string_pretty(&json!({
                    "repoPath": target,
                    "isRepo": true,
                    "cacheHit": bundle.cache_hit,
                    "cacheSource": bundle.cache_source,
                    "summary": summary.git,
                    "working": status,
                }))?);
            }
            let mut lines = vec![
                format!("仓库：{target}"),
                format!("状态：{}", format_git_sync_tag(&summary)),
                format!(
                    "变更统计：总计 {}（冲突 {} / 已暂存 {} / 未暂存 {} / 未跟踪 {}）",
                    status.counts.total,
                    status.counts.conflicted,
                    status.counts.staged,
                    status.counts.unstaged,
                    status.counts.untracked,
                ),
            ];
            let append_group = |lines: &mut Vec<String>, label: &str, files: &[crate::service::GitWorkingFileDto]| {
                if !files.is_empty() {
                    lines.push(format!("{label}（{}）：", files.len()));
                    for f in files.iter().take(20) {
                        lines.push(format!("  [{}] {}", f.status, f.path));
                    }
                    if files.len() > 20 {
                        lines.push(format!("  ... 其余 {} 项已省略（传 --json 查看完整列表）", files.len() - 20));
                    }
                }
            };
            append_group(&mut lines, "冲突文件", &status.conflicted);
            append_group(&mut lines, "已暂存", &status.staged);
            append_group(&mut lines, "未暂存", &status.unstaged);
            append_group(&mut lines, "未跟踪", &status.untracked);
            Ok(lines.join("\n"))
        }
        CliCommand::Probe { path, all } => {
            let engine = MonitorEngine::new();
            if *all {
                let data_dir = resolve_app_data_dir(opts.state_dir.as_deref())?;
                let store = ProjectStore::open_in_dir(data_dir)?;
                let paths: Vec<String> = store.projects().iter().map(|p| p.path.clone()).collect();
                let results = engine.probe_batch(&paths, true);
                if opts.json_output {
                    return Ok(serde_json::to_string_pretty(&json!({
                        "count": results.len(),
                        "summaries": results,
                    }))?);
                }
                let mut lines = vec![format!("已实时探测 {} 个已监控项目：", results.len())];
                for sum in &results {
                    lines.push(format!(
                        "- {} | Git: {} | 步骤: {}",
                        sum.path,
                        format_git_sync_tag(sum),
                        format_steps_tag(sum),
                    ));
                }
                return Ok(lines.join("\n"));
            }

            let target = resolve_target_path(path.as_deref(), opts)?;
            let summary = engine.probe_one(&target, true);
            if opts.json_output {
                return Ok(serde_json::to_string_pretty(&summary)?);
            }
            Ok(format!(
                "实时探测：{}\n存在：{}\nGit：{}\n开发步骤：{}",
                summary.path,
                summary.exists,
                format_git_sync_tag(&summary),
                format_steps_tag(&summary),
            ))
        }
        CliCommand::Clone {
            url,
            parent_dir,
            folder_name,
            branch,
            depth,
            recurse_submodules,
            no_add,
        } => {
            let raw_url = url
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| anyhow::anyhow!("请提供要克隆的 Git 仓库地址，例如：clone https://github.com/org/repo.git"))?;
            let resolved_parent = resolve_target_path(parent_dir.as_deref(), opts)?;
            let plan = resolve_clone_plan(&CloneRepoOptions {
                url: raw_url.to_string(),
                parent_dir: resolved_parent,
                folder_name: folder_name.clone(),
                branch: branch.clone(),
                depth: *depth,
                recurse_submodules: *recurse_submodules,
            })?;
            let cancel = Arc::new(AtomicBool::new(false));
            run_git_clone_blocking(&plan, &cancel, |_| {})?;

            let target_str = normalize_project_path(&plan.target_path.to_string_lossy());
            let mut added_project = None;
            if !*no_add {
                let data_dir = resolve_app_data_dir(opts.state_dir.as_deref())?;
                let mut store = ProjectStore::open_in_dir(data_dir)?;
                let (entry, _) = store.add_project(&target_str)?;
                added_project = Some(entry);
            }

            if opts.json_output {
                return Ok(serde_json::to_string_pretty(&json!({
                    "ok": true,
                    "displayUrl": plan.display_url,
                    "folderName": plan.folder_name,
                    "targetPath": target_str,
                    "addedToMonitor": added_project.is_some(),
                    "project": added_project,
                }))?);
            }
            let suffix = if added_project.is_some() {
                "并已自动加入监控列表"
            } else {
                "（未加入监控列表）"
            };
            Ok(format!(
                "仓库克隆完成：{target_str}（来源：{}），{suffix}。",
                plan.display_url
            ))
        }
    }
}

/// 生成与原版兼容的 `--self-check` 自检摘要文本（纯 Rust，不启动桌面窗口）
pub fn format_self_check_report(opts: &CliOptions, data_dir: Option<&Path>) -> String {
    let engine = MonitorEngine::new();
    let target = opts
        .target_dir
        .clone()
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
    let probe = engine.probe_one(&target.to_string_lossy(), true);
    let data_dir_str = data_dir
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "<unavailable>".to_string());
    format!(
        "projects-mgr self-check OK\nversion: {}\ndata_dir: {}\ntarget: {} (exists={}, git={}, branch={}, dirty={}, has_steps_dir={}, steps={}/{}, segments={}/{})",
        env!("CARGO_PKG_VERSION"),
        data_dir_str,
        probe.path,
        probe.exists,
        probe.git.is_repo,
        probe.git.display_branch(),
        probe.git.total_dirty(),
        probe.steps.has_steps_dir,
        probe.steps.completed_steps,
        probe.steps.total_steps,
        probe.steps.completed_segments,
        probe.steps.total_segments,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn parses_self_check_and_version_flags() {
        let opts = CliOptions::parse_from(["projects-mgr", "--self-check", "--version"]);
        assert!(opts.self_check);
        assert!(opts.show_version);
        assert!(opts.command.is_none());
    }

    #[test]
    fn parses_target_dir_with_spaces_topic_and_state_dir() {
        let opts = CliOptions::parse_from([
            "projects-mgr",
            r#"D:\My Projects\demo repo\"#,
            "--topic",
            "git",
            "--state-dir=C:/Temp/pm_state/",
            "--unknown-flag",
        ]);
        assert_eq!(
            opts.target_dir,
            Some(PathBuf::from(r"D:\My Projects\demo repo"))
        );
        assert_eq!(opts.initial_topic, Some(ActiveTopic::Git));
        assert_eq!(opts.state_dir, Some(PathBuf::from(r"C:\Temp\pm_state")));
        assert!(opts.command.is_none());
    }

    #[test]
    fn ignores_invalid_topic_gracefully() {
        let opts = CliOptions::parse_from(["projects-mgr", "--topic=nonexistent"]);
        assert_eq!(opts.initial_topic, None);
    }

    #[test]
    fn parses_open_file_option() {
        let opts = CliOptions::parse_from([
            "projects-mgr",
            "--topic",
            "files",
            "--open-file",
            r"src\ui\theme.rs",
            "--search",
            "ThemePalette",
        ]);
        assert_eq!(opts.initial_topic, Some(ActiveTopic::Files));
        assert_eq!(opts.open_file.as_deref(), Some("src/ui/theme.rs"));
        assert_eq!(opts.search_query.as_deref(), Some("ThemePalette"));
    }

    #[test]
    fn parses_mcp_and_data_dir_flags() {
        let opts = CliOptions::parse_from([
            "projects-mgr-mcp",
            "--mcp",
            "--data_dir=C:/Temp/pm_mcp_data/",
            "--app-html=D:/repo/dist/agy-app.html",
            "--plugin-root=D:/repo/",
        ]);
        assert!(opts.mcp_mode);
        assert_eq!(opts.state_dir, Some(PathBuf::from(r"C:\Temp\pm_mcp_data")));
        assert_eq!(
            opts.app_html,
            Some(PathBuf::from(r"D:\repo\dist\agy-app.html"))
        );
        assert_eq!(opts.plugin_root, Some(PathBuf::from(r"D:\repo")));
        assert!(opts.command.is_none());
    }

    #[test]
    fn parses_cli_subcommands_and_json_flags_in_any_order() {
        let list_opts = CliOptions::parse_from(["projects-mgr-mcp", "--json", "list", "--refresh"]);
        assert_eq!(list_opts.command, Some(CliCommand::List { refresh: true }));
        assert!(list_opts.json_output);

        let steps_opts = CliOptions::parse_from([
            "projects-mgr",
            "steps",
            r"F:\okzkx\projects-mgr\",
            "--json",
        ]);
        assert_eq!(
            steps_opts.command,
            Some(CliCommand::Steps {
                path: Some(PathBuf::from(r"F:\okzkx\projects-mgr")),
                refresh: false,
            })
        );
        assert!(steps_opts.json_output);

        let probe_all = CliOptions::parse_from(["projects-mgr-mcp", "probe", "--all"]);
        assert_eq!(
            probe_all.command,
            Some(CliCommand::Probe {
                path: None,
                all: true
            })
        );

        let help_opts = CliOptions::parse_from(["projects-mgr-mcp", "-h"]);
        assert_eq!(help_opts.command, Some(CliCommand::Help));

        let settings_default = CliOptions::parse_from(["projects-mgr", "--open-settings"]);
        assert_eq!(
            settings_default.open_settings,
            Some("appearance".to_string())
        );

        let settings_platform =
            CliOptions::parse_from(["projects-mgr", "--open-settings=platform"]);
        assert_eq!(
            settings_platform.open_settings,
            Some("platform".to_string())
        );

        let clone_opts = CliOptions::parse_from([
            "projects-mgr-mcp",
            "clone",
            "https://github.com/okzkx/demo.git",
            r"F:\okzkx\",
            "--name",
            "demo-local",
            "--branch",
            "main",
            "--depth",
            "1",
            "--recurse-submodules",
            "--no-add",
            "--json",
        ]);
        assert_eq!(
            clone_opts.command,
            Some(CliCommand::Clone {
                url: Some("https://github.com/okzkx/demo.git".to_string()),
                parent_dir: Some(PathBuf::from(r"F:\okzkx")),
                folder_name: Some("demo-local".to_string()),
                branch: Some("main".to_string()),
                depth: Some(1),
                recurse_submodules: true,
                no_add: true,
            })
        );
        assert!(clone_opts.json_output);
    }

    #[test]
    fn executes_cli_list_summary_steps_git_and_probe_json() {
        let tmp = TempDir::new().unwrap();
        let state_dir = tmp.path().join("cli_state");
        let repo_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));

        let mut store = ProjectStore::open_in_dir(state_dir.clone()).unwrap();
        store.add_project(&repo_path.to_string_lossy()).unwrap();

        // 1. list --json
        let list_opts = CliOptions {
            state_dir: Some(state_dir.clone()),
            json_output: true,
            ..Default::default()
        };
        let list_out =
            execute_cli_command(&CliCommand::List { refresh: false }, &list_opts, "projects-mgr-mcp")
                .unwrap();
        let list_val: serde_json::Value = serde_json::from_str(&list_out).unwrap();
        assert_eq!(list_val["count"], 1);
        assert_eq!(list_val["projects"][0]["steps"]["has_steps_dir"], true);

        // 2. summary --json
        let summary_out = execute_cli_command(
            &CliCommand::Summary {
                path: Some(repo_path.clone()),
            },
            &list_opts,
            "projects-mgr-mcp",
        )
        .unwrap();
        let summary_val: serde_json::Value = serde_json::from_str(&summary_out).unwrap();
        assert_eq!(summary_val["exists"], true);
        assert_eq!(summary_val["summary"]["git"]["is_repo"], true);

        // 3. steps --json
        let steps_out = execute_cli_command(
            &CliCommand::Steps {
                path: Some(repo_path.clone()),
                refresh: false,
            },
            &list_opts,
            "projects-mgr-mcp",
        )
        .unwrap();
        let steps_val: serde_json::Value = serde_json::from_str(&steps_out).unwrap();
        assert_eq!(steps_val["found"], true);
        assert!(steps_val["stats"]["totalSteps"].as_u64().unwrap() >= 14);

        // 4. git --json
        let git_out = execute_cli_command(
            &CliCommand::Git {
                path: Some(repo_path.clone()),
                refresh: false,
            },
            &list_opts,
            "projects-mgr-mcp",
        )
        .unwrap();
        let git_val: serde_json::Value = serde_json::from_str(&git_out).unwrap();
        assert_eq!(git_val["isRepo"], true);
        assert!(git_val["working"]["counts"].is_object());

        // 5. probe --all (human readable)
        let human_opts = CliOptions {
            state_dir: Some(state_dir),
            json_output: false,
            ..Default::default()
        };
        let probe_out = execute_cli_command(
            &CliCommand::Probe {
                path: None,
                all: true,
            },
            &human_opts,
            "projects-mgr-mcp",
        )
        .unwrap();
        assert!(probe_out.contains("已实时探测 1 个已监控项目"));
    }
}
