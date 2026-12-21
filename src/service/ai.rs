//! 大模型 AI 多通道配置、DPAPI 凭据管理、连通性探活与流式工作流纯 Rust 服务（零界面框架耦合、绝不返回明文 Key）。

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;

use anyhow::{Result, anyhow, bail};
use chrono::Local;
use serde::{Deserialize, Serialize};

use crate::ai::{
    AiConfigStore, AiProfile, AiProviderKind, AiReplyLink, AiReplyLinkKind, AiRunLogEntry,
    AiRunRequest, AiStreamEvent, AiTaskKind, AiTaskRecord, AiTaskStatus, ChatContextChip,
    ChatContextKind, ChatMessage, ChatRole, ChatSession, CliStreamFormat, DetectedCli,
    ProjectChatStore, SecretRef, SecretStore, attach_context_chip_dedup, build_auto_commit_prompt,
    build_commit_message_prompt, build_diff_explain_prompt, build_step_design_prompt,
    build_step_finish_prompt, build_step_init_prompt, build_step_work_prompt,
    collect_step_init_clues, compose_chat_prompt, detect_local_clis, extract_ai_reply_links,
    load_project_chat_store, load_recent_run_logs, load_task_history, new_cancel_token,
    parse_generated_commit_message, run_ai_request_streaming, save_project_chat_store,
    save_task_history, test_profile_connectivity,
};
use crate::git::run_git_text;
use crate::navigation::NavigationTarget;
use crate::service::{ServiceEvent, WorkspaceService};
use crate::steps::{StepsWorkspaceData, parse_steps_workspace};

static RUN_SEQ: AtomicU64 = AtomicU64::new(1);

pub(crate) fn next_run_id(prefix: &str) -> String {
    let seq = RUN_SEQ.fetch_add(1, Ordering::Relaxed);
    format!(
        "{prefix}-{}-{seq}",
        Local::now().format("%Y%m%d%H%M%S%3f")
    )
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedCliDto {
    pub binary_name: String,
    pub display_name: String,
    pub available: bool,
    pub resolved_path: Option<String>,
}

impl From<DetectedCli> for DetectedCliDto {
    fn from(c: DetectedCli) -> Self {
        Self {
            binary_name: c.binary_name,
            display_name: c.display_name,
            available: c.available,
            resolved_path: c.resolved_path,
        }
    }
}

/// 面向前端的安全 Profile DTO（严禁包含明文 API Key）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiProfileDto {
    pub id: String,
    pub name: String,
    pub kind: AiProviderKind,
    pub kind_label: String,
    pub cli_command: String,
    pub cli_args_template: Vec<String>,
    pub cli_stream_format: CliStreamFormat,
    pub base_url: String,
    pub model: String,
    pub temperature: f32,
    pub timeout_secs: u64,
    pub http_proxy: Option<String>,
    /// "none" | "env_var" | "dpapi_key"
    pub secret_mode: String,
    pub env_var_name: Option<String>,
    pub secret_label: String,
    pub secret_configured: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiTaskRecordDto {
    pub id: String,
    pub project_path: String,
    pub kind: AiTaskKind,
    pub kind_label: String,
    pub label: String,
    pub target_id: String,
    pub status: AiTaskStatus,
    pub status_label: String,
    pub started_at: String,
    pub finished_at: Option<String>,
    pub output_preview: String,
    pub error_summary: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiRunLogEntryDto {
    pub timestamp: String,
    pub project_dir: String,
    pub profile_id: String,
    pub profile_name: String,
    pub kind: AiProviderKind,
    pub status: String,
    pub elapsed_ms: u64,
    pub output_preview: String,
}

impl From<AiRunLogEntry> for AiRunLogEntryDto {
    fn from(e: AiRunLogEntry) -> Self {
        Self {
            timestamp: e.timestamp,
            project_dir: e.project_dir,
            profile_id: e.profile_id,
            profile_name: e.profile_name,
            kind: e.kind,
            status: e.status,
            elapsed_ms: e.elapsed_ms,
            output_preview: e.output_preview,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiOverviewDto {
    pub default_cli_profile_id: Option<String>,
    pub default_api_profile_id: Option<String>,
    pub profiles: Vec<AiProfileDto>,
    pub detected_clis: Vec<DetectedCliDto>,
    pub recent_tasks: Vec<AiTaskRecordDto>,
    pub recent_logs: Vec<AiRunLogEntryDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiSaveProfileReq {
    pub id: String,
    pub name: String,
    pub kind: AiProviderKind,
    #[serde(default)]
    pub cli_command: String,
    #[serde(default)]
    pub cli_args_template: Vec<String>,
    #[serde(default)]
    pub cli_stream_format: CliStreamFormat,
    #[serde(default)]
    pub base_url: String,
    #[serde(default)]
    pub model: String,
    pub temperature: Option<f32>,
    pub timeout_secs: Option<u64>,
    pub http_proxy: Option<String>,
    #[serde(default)]
    pub set_as_default: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiSetSecretReq {
    pub profile_id: String,
    /// "none" | "env_var" | "dpapi_key"
    pub mode: String,
    pub value: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiProbeResultDto {
    pub ok: bool,
    pub latency_ms: u64,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiStartWorkflowReq {
    pub repo_path: String,
    /// "step_init" | "step_design" | "step_work" | "step_finish" | "git_auto_commit" | "git_commit_msg" | "git_diff_explain"
    pub kind: String,
    pub profile_id: Option<String>,
    pub target_id: Option<String>,
    pub title: Option<String>,
    pub summary: Option<String>,
    pub step_context: Option<String>,
    pub file_path: Option<String>,
    pub diff_text: Option<String>,
    #[serde(default)]
    pub normalize_existing: bool,
    #[serde(default)]
    pub push_after: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiWorkflowStartDto {
    pub run_id: String,
    pub kind: String,
    pub title: String,
    pub profile_name: String,
    pub prompt_preview: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiParsedCommitMsgDto {
    pub subject: String,
    pub body: String,
    pub full_message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatContextChipInput {
    pub id: String,
    pub kind: ChatContextKind,
    pub label: String,
    pub detail: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiReplyLinkDto {
    /// "file" | "commit" | "step"
    pub kind: String,
    pub tag: String,
    pub label: String,
    pub target: NavigationTarget,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiChatMessageDto {
    pub id: String,
    pub role: ChatRole,
    pub text: String,
    pub context_labels: Vec<String>,
    pub timestamp: String,
    pub reply_links: Vec<AiReplyLinkDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiChatSessionDto {
    pub id: String,
    pub title: String,
    pub updated_at: String,
    pub messages: Vec<AiChatMessageDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiChatStoreDto {
    pub project_path: String,
    pub active_session_id: Option<String>,
    pub sessions: Vec<AiChatSessionDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiChatSendReq {
    pub repo_path: String,
    pub message: String,
    #[serde(default)]
    pub chips: Vec<ChatContextChipInput>,
    pub profile_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiChatSendResultDto {
    pub run_id: String,
    pub profile_name: String,
    pub truncated: bool,
    pub store: AiChatStoreDto,
}

fn map_profile_dto(profile: &AiProfile, secrets: &SecretStore) -> AiProfileDto {
    let (secret_mode, env_var_name) = match &profile.secret_ref {
        SecretRef::None => ("none".to_string(), None),
        SecretRef::EnvVar(v) => ("env_var".to_string(), Some(v.clone())),
        SecretRef::DpapiKey(_) => ("dpapi_key".to_string(), None),
    };
    let secret_configured = match &profile.secret_ref {
        SecretRef::None => false,
        _ => secrets
            .resolve_secret_ref(&profile.secret_ref)
            .ok()
            .flatten()
            .is_some_and(|v| !v.trim().is_empty()),
    };

    AiProfileDto {
        id: profile.id.clone(),
        name: profile.name.clone(),
        kind: profile.kind,
        kind_label: profile.kind.label_cn().to_string(),
        cli_command: profile.cli_command.clone(),
        cli_args_template: profile.cli_args_template.clone(),
        cli_stream_format: profile.cli_stream_format,
        base_url: profile.base_url.clone(),
        model: profile.model.clone(),
        temperature: profile.temperature,
        timeout_secs: profile.timeout_secs,
        http_proxy: profile.http_proxy.clone(),
        secret_mode,
        env_var_name,
        secret_label: profile.secret_ref.label_cn(),
        secret_configured,
    }
}

fn map_task_dto(t: AiTaskRecord) -> AiTaskRecordDto {
    let preview: String = t.output_log.chars().take(240).collect();
    AiTaskRecordDto {
        id: t.id,
        project_path: t.project_path,
        kind: t.kind,
        kind_label: t.kind.label().to_string(),
        label: t.label,
        target_id: t.target_id,
        status: t.status,
        status_label: t.status.label().to_string(),
        started_at: t.started_at,
        finished_at: t.finished_at,
        output_preview: preview,
        error_summary: t.error_summary,
    }
}

pub(crate) fn open_seeded_config(svc: &WorkspaceService) -> Result<(AiConfigStore, Vec<DetectedCli>)> {
    let mut store = AiConfigStore::open_in_dir(Some(svc.data_dir()))?;
    let detected = detect_local_clis();
    let _ = store.seed_defaults_if_empty(&detected);
    Ok((store, detected))
}

fn build_overview(
    svc: &WorkspaceService,
    store: &AiConfigStore,
    detected: Vec<DetectedCli>,
) -> Result<AiOverviewDto> {
    let secrets = SecretStore::open_in_dir(Some(svc.data_dir()))?;
    let cfg = store.config();
    let profiles = cfg
        .profiles
        .iter()
        .map(|p| map_profile_dto(p, &secrets))
        .collect();
    let mut recent_tasks = load_task_history(svc.data_dir());
    recent_tasks.reverse();
    recent_tasks.truncate(20);
    let recent_logs = load_recent_run_logs(&svc.data_dir().join("ai_logs"), 20)
        .into_iter()
        .map(AiRunLogEntryDto::from)
        .collect();

    Ok(AiOverviewDto {
        default_cli_profile_id: cfg.default_cli_profile_id.clone(),
        default_api_profile_id: cfg.default_api_profile_id.clone(),
        profiles,
        detected_clis: detected.into_iter().map(DetectedCliDto::from).collect(),
        recent_tasks: recent_tasks.into_iter().map(map_task_dto).collect(),
        recent_logs,
    })
}

pub fn ai_get_overview(svc: &WorkspaceService) -> Result<AiOverviewDto> {
    let (store, detected) = open_seeded_config(svc)?;
    build_overview(svc, &store, detected)
}

pub fn ai_save_profile(svc: &WorkspaceService, req: AiSaveProfileReq) -> Result<AiOverviewDto> {
    let clean_id = req.id.trim().to_string();
    let clean_name = req.name.trim().to_string();
    if clean_id.is_empty() {
        bail!("Profile ID 不能为空");
    }
    if clean_name.is_empty() {
        bail!("Profile 名称不能为空");
    }

    let (mut store, detected) = open_seeded_config(svc)?;
    let existing_secret = store
        .config()
        .profiles
        .iter()
        .find(|p| p.id == clean_id)
        .map(|p| p.secret_ref.clone())
        .unwrap_or(SecretRef::None);

    let profile = AiProfile {
        id: clean_id.clone(),
        name: clean_name,
        kind: req.kind,
        cli_command: req.cli_command.trim().to_string(),
        cli_args_template: req.cli_args_template,
        cli_stream_format: req.cli_stream_format,
        base_url: req.base_url.trim().to_string(),
        model: req.model.trim().to_string(),
        temperature: req.temperature.unwrap_or(0.2).clamp(0.0, 2.0),
        timeout_secs: req.timeout_secs.unwrap_or(120).clamp(10, 1800),
        http_proxy: req
            .http_proxy
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        secret_ref: existing_secret,
    };

    store.config_mut().upsert_profile(profile);
    if req.set_as_default {
        match req.kind {
            AiProviderKind::LocalCli => {
                store.config_mut().default_cli_profile_id = Some(clean_id);
            }
            AiProviderKind::OpenAiCompat | AiProviderKind::Anthropic => {
                store.config_mut().default_api_profile_id = Some(clean_id);
            }
        }
    }
    store.save()?;
    build_overview(svc, &store, detected)
}

pub fn ai_delete_profile(svc: &WorkspaceService, profile_id: &str) -> Result<AiOverviewDto> {
    let clean_id = profile_id.trim();
    let (mut store, detected) = open_seeded_config(svc)?;
    let dpapi_key_to_remove = store
        .config()
        .profiles
        .iter()
        .find(|p| p.id == clean_id)
        .and_then(|p| match &p.secret_ref {
            SecretRef::DpapiKey(k) => Some(k.clone()),
            _ => None,
        });

    if !store.config_mut().remove_profile(clean_id) {
        bail!("未找到 ID 为 `{clean_id}` 的 AI Profile");
    }
    store.save()?;

    if let Some(key_id) = dpapi_key_to_remove
        && let Ok(mut secrets) = SecretStore::open_in_dir(Some(svc.data_dir()))
    {
        let _ = secrets.delete_secret(&key_id);
    }

    build_overview(svc, &store, detected)
}

pub fn ai_set_default_profile(svc: &WorkspaceService, profile_id: &str) -> Result<AiOverviewDto> {
    let clean_id = profile_id.trim();
    let (mut store, detected) = open_seeded_config(svc)?;
    let kind = store
        .config()
        .profiles
        .iter()
        .find(|p| p.id == clean_id)
        .map(|p| p.kind)
        .ok_or_else(|| anyhow!("未找到 ID 为 `{clean_id}` 的 AI Profile"))?;

    match kind {
        AiProviderKind::LocalCli => {
            store.config_mut().default_cli_profile_id = Some(clean_id.to_string());
        }
        AiProviderKind::OpenAiCompat | AiProviderKind::Anthropic => {
            store.config_mut().default_api_profile_id = Some(clean_id.to_string());
        }
    }
    store.save()?;
    build_overview(svc, &store, detected)
}

pub fn ai_set_profile_secret(svc: &WorkspaceService, req: AiSetSecretReq) -> Result<AiOverviewDto> {
    let clean_id = req.profile_id.trim();
    let (mut store, detected) = open_seeded_config(svc)?;
    let mut secrets = SecretStore::open_in_dir(Some(svc.data_dir()))?;

    let profile = store
        .config_mut()
        .profiles
        .iter_mut()
        .find(|p| p.id == clean_id)
        .ok_or_else(|| anyhow!("未找到 ID 为 `{clean_id}` 的 AI Profile"))?;

    let old_dpapi_key = match &profile.secret_ref {
        SecretRef::DpapiKey(k) => Some(k.clone()),
        _ => None,
    };

    match req.mode.trim() {
        "none" => {
            if let Some(old_k) = old_dpapi_key {
                let _ = secrets.delete_secret(&old_k);
            }
            profile.secret_ref = SecretRef::None;
        }
        "env_var" => {
            let env_name = req.value.unwrap_or_default().trim().to_string();
            if env_name.is_empty() {
                bail!("请填写环境变量名称（例如 OPENAI_API_KEY）");
            }
            if let Some(old_k) = old_dpapi_key {
                let _ = secrets.delete_secret(&old_k);
            }
            profile.secret_ref = SecretRef::EnvVar(env_name);
        }
        "dpapi_key" => {
            let plaintext = req.value.unwrap_or_default().trim().to_string();
            if plaintext.is_empty() {
                bail!("API Key 不能为空");
            }
            let key_id = format!("profile-{clean_id}");
            secrets.set_secret(&key_id, &plaintext)?;
            profile.secret_ref = SecretRef::DpapiKey(key_id);
        }
        other => bail!("不支持的凭据模式：{other}"),
    }

    store.save()?;
    build_overview(svc, &store, detected)
}

pub fn ai_probe_profile(svc: &WorkspaceService, profile_id: &str) -> Result<AiProbeResultDto> {
    let (store, _) = open_seeded_config(svc)?;
    let profile = store
        .config()
        .profiles
        .iter()
        .find(|p| p.id == profile_id.trim())
        .cloned()
        .ok_or_else(|| anyhow!("未找到指定的 AI Profile"))?;
    let secrets = SecretStore::open_in_dir(Some(svc.data_dir()))?;
    let api_key = secrets.resolve_secret_ref(&profile.secret_ref)?;
    let res = test_profile_connectivity(&profile, api_key.as_deref());
    Ok(AiProbeResultDto {
        ok: res.ok,
        latency_ms: res.latency_ms,
        summary: res.summary,
    })
}

pub(crate) fn select_profile_for_run(
    svc: &WorkspaceService,
    profile_id: Option<&str>,
    prefer_api: bool,
) -> Result<(AiProfile, Option<String>)> {
    let (store, _) = open_seeded_config(svc)?;
    let cfg = store.config();
    let profile = if let Some(pid) = profile_id.map(str::trim).filter(|s| !s.is_empty()) {
        cfg.profiles
            .iter()
            .find(|p| p.id == pid)
            .cloned()
            .ok_or_else(|| anyhow!("未找到所选 AI Profile：{pid}"))?
    } else if prefer_api {
        cfg.default_api_profile()
            .or_else(|| cfg.default_cli_profile())
            .cloned()
            .ok_or_else(|| anyhow!("尚未配置可用的 AI 模型或本地 CLI，请先在「设置 → 模型与 API」中配置"))?
    } else {
        cfg.default_cli_profile()
            .or_else(|| cfg.default_api_profile())
            .cloned()
            .ok_or_else(|| anyhow!("尚未检测到可用的本地 CLI 或 HTTP API，请先在「设置 → 模型与 API」中配置"))?
    };

    let secrets = SecretStore::open_in_dir(Some(svc.data_dir()))?;
    let api_key = secrets.resolve_secret_ref(&profile.secret_ref)?;
    Ok((profile, api_key))
}

pub fn ai_start_workflow(
    svc: &WorkspaceService,
    req: AiStartWorkflowReq,
) -> Result<AiWorkflowStartDto> {
    let repo_dir = PathBuf::from(req.repo_path.trim());
    if !repo_dir.is_dir() {
        bail!("项目目录不存在：{}", repo_dir.display());
    }

    let kind_str = req.kind.trim().to_string();
    let prefer_api = matches!(kind_str.as_str(), "git_commit_msg" | "git_diff_explain");
    let (profile, api_key) = select_profile_for_run(svc, req.profile_id.as_deref(), prefer_api)?;

    let (system_prompt, user_prompt, title, task_kind_opt, target_id) = match kind_str.as_str() {
        "step_init" => {
            let clues = collect_step_init_clues(&repo_dir);
            let prompt = build_step_init_prompt(&repo_dir, &clues, req.normalize_existing);
            let label = if req.normalize_existing {
                "规范化 .agents/steps (/step-init)".to_string()
            } else {
                "智能初始化 .agents/steps (/step-init)".to_string()
            };
            (None, prompt, label, Some(AiTaskKind::StepInit), "init".to_string())
        }
        "step_work" => {
            let tid = req.target_id.clone().unwrap_or_else(|| "全部步骤".to_string());
            let ttitle = req.title.clone().unwrap_or_default();
            let prompt = build_step_work_prompt(&tid, &ttitle);
            (
                None,
                prompt,
                format!("推进施工 /step-work {tid}"),
                Some(AiTaskKind::StepWork),
                tid,
            )
        }
        "step_finish" => {
            let tid = req.target_id.clone().unwrap_or_default();
            if tid.is_empty() {
                bail!("缺少要收官的步骤或分段编号");
            }
            let ttitle = req.title.clone().unwrap_or_default();
            let prompt = build_step_finish_prompt(&tid, &ttitle);
            (
                None,
                prompt,
                format!("收官合并 /step-finish {tid}"),
                Some(AiTaskKind::StepFinish),
                tid,
            )
        }
        "step_design" => {
            let tid = req.target_id.clone().unwrap_or_else(|| "新需求".to_string());
            let ttitle = req.title.clone().unwrap_or_else(|| "新步骤立案".to_string());
            let summary = req.summary.clone().unwrap_or_default();
            let prompt = build_step_design_prompt(&tid, &ttitle, &summary);
            (
                None,
                prompt,
                format!("步骤立案 /step-design {tid}"),
                Some(AiTaskKind::StepDesign),
                tid,
            )
        }
        "git_auto_commit" => {
            let prompt = build_auto_commit_prompt(req.push_after);
            let label = if req.push_after {
                "AI 自动分步提交并推送 (/auto-commit)".to_string()
            } else {
                "AI 自动分步提交（仅本地）(/auto-commit)".to_string()
            };
            (
                None,
                prompt,
                label,
                Some(AiTaskKind::GitAutoCommit),
                "working-tree".to_string(),
            )
        }
        "git_commit_msg" => {
            let staged_diff = run_git_text(&repo_dir, &["diff", "--cached"], true)
                .unwrap_or_default();
            if staged_diff.trim().is_empty() {
                bail!("当前暂存区为空，请先暂存至少一个改动文件再生成提交语");
            }
            let (sys, usr) =
                build_commit_message_prompt(&staged_diff, req.step_context.as_deref());
            (
                Some(sys),
                usr,
                "AI 生成规范中文提交语".to_string(),
                None,
                "staged".to_string(),
            )
        }
        "git_diff_explain" => {
            let file_path = req
                .file_path
                .clone()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "当前变更".to_string());
            let diff_text = req.diff_text.clone().unwrap_or_default();
            if diff_text.trim().is_empty() {
                bail!("当前没有可解读的 Diff 内容");
            }
            let (sys, usr) = build_diff_explain_prompt(&file_path, &diff_text);
            (
                Some(sys),
                usr,
                format!("AI 解读变更：{file_path}"),
                None,
                file_path,
            )
        }
        other => bail!("不支持的工作流类型：{other}"),
    };

    let run_id = next_run_id("wf");
    let cancel = new_cancel_token();
    svc.register_ai_cancel(run_id.clone(), cancel.clone());

    let task_id_opt = if let Some(tk) = task_kind_opt {
        let rec = AiTaskRecord::new_running(
            repo_dir.to_string_lossy().to_string(),
            tk,
            title.clone(),
            target_id,
            user_prompt.clone(),
        );
        let tid = rec.id.clone();
        let mut history = load_task_history(svc.data_dir());
        history.push(rec);
        let _ = save_task_history(svc.data_dir(), &history);
        Some(tid)
    } else {
        None
    };

    let prompt_preview: String = user_prompt.chars().take(200).collect();
    let profile_name = profile.name.clone();
    let timeout_secs = profile.timeout_secs.max(30);
    let run_req = AiRunRequest {
        profile,
        api_key,
        working_dir: repo_dir,
        system_prompt,
        user_prompt,
        timeout_secs,
    };

    let svc_bg = svc.clone();
    let run_id_bg = run_id.clone();
    let log_dir = svc.data_dir().join("ai_logs");

    thread::Builder::new()
        .name(format!("pm-ai-{run_id_bg}"))
        .spawn(move || {
            let res = run_ai_request_streaming(run_req, cancel, Some(&log_dir), |ev| {
                let (stream_kind, text, elapsed_ms) = match ev {
                    AiStreamEvent::Started => ("started".to_string(), None, None),
                    AiStreamEvent::Stage(s) => ("stage".to_string(), Some(s), None),
                    AiStreamEvent::Chunk(c) => ("chunk".to_string(), Some(c), None),
                    AiStreamEvent::Finished {
                        full_text,
                        elapsed_ms,
                    } => ("finished".to_string(), Some(full_text), Some(elapsed_ms)),
                    AiStreamEvent::Failed(e) => ("failed".to_string(), Some(e), None),
                    AiStreamEvent::Cancelled => ("cancelled".to_string(), None, None),
                };
                svc_bg.emit_service_event(ServiceEvent::AiStream {
                    run_id: run_id_bg.clone(),
                    stream_kind,
                    text,
                    elapsed_ms,
                });
            });

            if let Some(tid) = task_id_opt {
                let mut history = load_task_history(svc_bg.data_dir());
                if let Some(rec) = history.iter_mut().find(|r| r.id == tid) {
                    rec.finished_at = Some(Local::now().format("%H:%M:%S").to_string());
                    match res {
                        Ok(full) => {
                            rec.status = AiTaskStatus::Succeeded;
                            rec.output_log = full;
                            rec.exit_code = Some(0);
                        }
                        Err(err) => {
                            let msg = err.to_string();
                            if msg.contains("中止") {
                                rec.status = AiTaskStatus::Cancelled;
                            } else {
                                rec.status = AiTaskStatus::Failed;
                            }
                            rec.error_summary = Some(msg);
                        }
                    }
                    let _ = save_task_history(svc_bg.data_dir(), &history);
                }
            }
            svc_bg.unregister_ai_cancel(&run_id_bg);
        })
        .map_err(|e| anyhow!("启动后台 AI 调度线程失败：{e}"))?;

    Ok(AiWorkflowStartDto {
        run_id,
        kind: kind_str,
        title,
        profile_name,
        prompt_preview,
    })
}

pub fn ai_cancel_run(svc: &WorkspaceService, run_id: &str) -> bool {
    svc.cancel_ai_run(run_id.trim())
}

pub fn ai_parse_commit_message(raw: &str) -> AiParsedCommitMsgDto {
    let (subject, body) = parse_generated_commit_message(raw);
    let full_message = if body.is_empty() {
        subject.clone()
    } else {
        format!("{subject}\n\n{body}")
    };
    AiParsedCommitMsgDto {
        subject,
        body,
        full_message,
    }
}

fn collect_repo_link_context(repo_dir: &std::path::Path) -> (Vec<String>, Option<StepsWorkspaceData>) {
    let commits = run_git_text(repo_dir, &["log", "-n", "120", "--format=%H"], true)
        .map(|raw| {
            raw.lines()
                .map(str::trim)
                .filter(|l| l.len() >= 7)
                .map(ToOwned::to_owned)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let parsed = parse_steps_workspace(repo_dir);
    let steps = parsed.has_steps_dir.then_some(parsed);
    (commits, steps)
}

fn map_reply_link(link: AiReplyLink) -> AiReplyLinkDto {
    let kind = match link.kind {
        AiReplyLinkKind::File => "file",
        AiReplyLinkKind::Commit => "commit",
        AiReplyLinkKind::Step => "step",
    }
    .to_string();
    AiReplyLinkDto {
        kind,
        tag: link.kind.short_tag().to_string(),
        label: link.label,
        target: link.target,
    }
}

fn map_chat_store_dto(store: ProjectChatStore, repo_dir: &std::path::Path) -> AiChatStoreDto {
    let has_assistant_msgs = store
        .sessions
        .iter()
        .any(|s| s.messages.iter().any(|m| m.role == ChatRole::Assistant));
    let (known_commits, steps_data) = if has_assistant_msgs && repo_dir.is_dir() {
        collect_repo_link_context(repo_dir)
    } else {
        (Vec::new(), None)
    };

    let sessions = store
        .sessions
        .into_iter()
        .map(|s: ChatSession| AiChatSessionDto {
            id: s.id,
            title: s.title,
            updated_at: s.updated_at,
            messages: s
                .messages
                .into_iter()
                .map(|m: ChatMessage| {
                    let reply_links = if m.role == ChatRole::Assistant && repo_dir.is_dir() {
                        extract_ai_reply_links(&m.text, repo_dir, &known_commits, steps_data.as_ref())
                            .into_iter()
                            .map(map_reply_link)
                            .collect()
                    } else {
                        Vec::new()
                    };
                    AiChatMessageDto {
                        id: m.id,
                        role: m.role,
                        text: m.text,
                        context_labels: m.context_labels,
                        timestamp: m.timestamp,
                        reply_links,
                    }
                })
                .collect(),
        })
        .collect();

    AiChatStoreDto {
        project_path: store.project_path,
        active_session_id: store.active_session_id,
        sessions,
    }
}

pub fn ai_chat_load(svc: &WorkspaceService, repo_path: &str) -> Result<AiChatStoreDto> {
    let clean = repo_path.trim();
    if clean.is_empty() {
        bail!("项目路径不能为空");
    }
    let store = load_project_chat_store(svc.data_dir(), clean);
    Ok(map_chat_store_dto(store, &PathBuf::from(clean)))
}

pub fn ai_chat_new_session(svc: &WorkspaceService, repo_path: &str) -> Result<AiChatStoreDto> {
    let clean = repo_path.trim();
    if clean.is_empty() {
        bail!("项目路径不能为空");
    }
    let mut store = load_project_chat_store(svc.data_dir(), clean);
    store.create_new_session();
    save_project_chat_store(svc.data_dir(), &store)?;
    Ok(map_chat_store_dto(store, &PathBuf::from(clean)))
}

pub fn ai_chat_select_session(
    svc: &WorkspaceService,
    repo_path: &str,
    session_id: &str,
) -> Result<AiChatStoreDto> {
    let clean = repo_path.trim();
    let mut store = load_project_chat_store(svc.data_dir(), clean);
    if store.sessions.iter().any(|s| s.id == session_id.trim()) {
        store.active_session_id = Some(session_id.trim().to_string());
        save_project_chat_store(svc.data_dir(), &store)?;
    }
    Ok(map_chat_store_dto(store, &PathBuf::from(clean)))
}

pub fn ai_chat_clear_session(svc: &WorkspaceService, repo_path: &str) -> Result<AiChatStoreDto> {
    let clean = repo_path.trim();
    let mut store = load_project_chat_store(svc.data_dir(), clean);
    store.clear_active_session();
    save_project_chat_store(svc.data_dir(), &store)?;
    Ok(map_chat_store_dto(store, &PathBuf::from(clean)))
}

pub fn ai_extract_reply_links(repo_path: &str, text: &str) -> Vec<AiReplyLinkDto> {
    let repo_dir = PathBuf::from(repo_path.trim());
    if !repo_dir.is_dir() || text.trim().is_empty() {
        return Vec::new();
    }
    let (known_commits, steps_data) = collect_repo_link_context(&repo_dir);
    extract_ai_reply_links(text, &repo_dir, &known_commits, steps_data.as_ref())
        .into_iter()
        .map(map_reply_link)
        .collect()
}

pub fn ai_chat_send(svc: &WorkspaceService, req: AiChatSendReq) -> Result<AiChatSendResultDto> {
    let clean_repo = req.repo_path.trim().to_string();
    let repo_dir = PathBuf::from(&clean_repo);
    if !repo_dir.is_dir() {
        bail!("项目目录不存在：{}", repo_dir.display());
    }
    let user_text = req.message.trim().to_string();
    if user_text.is_empty() {
        bail!("请输入要发送给 AI 的问题");
    }

    let (profile, api_key) = select_profile_for_run(svc, req.profile_id.as_deref(), true)?;

    // 去重并做 12,000 字符上限保护
    let mut deduped_chips: Vec<ChatContextChip> = Vec::new();
    for input in req.chips {
        let chip = ChatContextChip::new(
            input.id,
            input.kind,
            input.label,
            input.detail,
            &input.content,
        );
        attach_context_chip_dedup(&mut deduped_chips, chip);
    }

    let mut store = load_project_chat_store(svc.data_dir(), &clean_repo);
    let project_name = repo_dir
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| clean_repo.clone());

    let (system_prompt, prompt_body, truncated, target_session_id) = {
        let session = store.ensure_active_session_mut();
        let (sys, usr, trunc) =
            compose_chat_prompt(&project_name, &session.messages, &deduped_chips, &user_text);
        let ctx_labels: Vec<String> = deduped_chips
            .iter()
            .map(|c| format!("[{}] {}", c.kind.short_tag(), c.label))
            .collect();
        if session.messages.is_empty() && session.title == "新对话" {
            let short_title: String = user_text.chars().take(18).collect();
            session.title = if user_text.chars().count() > 18 {
                format!("{short_title}…")
            } else {
                short_title
            };
        }
        session.updated_at = Local::now().format("%m-%d %H:%M").to_string();
        session
            .messages
            .push(ChatMessage::new(ChatRole::User, user_text, ctx_labels));
        (sys, usr, trunc, session.id.clone())
    };
    save_project_chat_store(svc.data_dir(), &store)?;

    let run_id = next_run_id("chat");
    let cancel = new_cancel_token();
    svc.register_ai_cancel(run_id.clone(), cancel.clone());

    let profile_name = profile.name.clone();
    let timeout_secs = profile.timeout_secs.max(30);
    let run_req = AiRunRequest {
        profile,
        api_key,
        working_dir: repo_dir.clone(),
        system_prompt: Some(system_prompt),
        user_prompt: prompt_body,
        timeout_secs,
    };

    let svc_bg = svc.clone();
    let run_id_bg = run_id.clone();
    let repo_path_bg = clean_repo.clone();
    let log_dir = svc.data_dir().join("ai_logs");

    thread::Builder::new()
        .name(format!("pm-chat-{run_id_bg}"))
        .spawn(move || {
            let res = run_ai_request_streaming(run_req, cancel, Some(&log_dir), |ev| {
                let (stream_kind, text, elapsed_ms) = match ev {
                    AiStreamEvent::Started => ("started".to_string(), None, None),
                    AiStreamEvent::Stage(s) => ("stage".to_string(), Some(s), None),
                    AiStreamEvent::Chunk(c) => ("chunk".to_string(), Some(c), None),
                    AiStreamEvent::Finished {
                        full_text,
                        elapsed_ms,
                    } => ("finished".to_string(), Some(full_text), Some(elapsed_ms)),
                    AiStreamEvent::Failed(e) => ("failed".to_string(), Some(e), None),
                    AiStreamEvent::Cancelled => ("cancelled".to_string(), None, None),
                };
                svc_bg.emit_service_event(ServiceEvent::AiStream {
                    run_id: run_id_bg.clone(),
                    stream_kind,
                    text,
                    elapsed_ms,
                });
            });

            if let Ok(full_reply) = res
                && !full_reply.trim().is_empty()
            {
                let mut latest = load_project_chat_store(svc_bg.data_dir(), &repo_path_bg);
                if let Some(sess) = latest.sessions.iter_mut().find(|s| s.id == target_session_id) {
                    sess.updated_at = Local::now().format("%m-%d %H:%M").to_string();
                    sess.messages.push(ChatMessage::new(
                        ChatRole::Assistant,
                        full_reply,
                        Vec::new(),
                    ));
                    let _ = save_project_chat_store(svc_bg.data_dir(), &latest);
                }
            }
            svc_bg.unregister_ai_cancel(&run_id_bg);
        })
        .map_err(|e| anyhow!("启动后台对话流线程失败：{e}"))?;

    Ok(AiChatSendResultDto {
        run_id,
        profile_name,
        truncated,
        store: map_chat_store_dto(store, &repo_dir),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn ai_profile_and_dpapi_secret_lifecycle_never_exposes_plaintext() {
        let tmp = TempDir::new().unwrap();
        let svc = WorkspaceService::new_in_dir(tmp.path().join("state")).unwrap();

        let ov0 = ai_get_overview(&svc).unwrap();
        assert!(!ov0.profiles.is_empty());

        let saved = ai_save_profile(
            &svc,
            AiSaveProfileReq {
                id: "api-test-custom".to_string(),
                name: "测试兼容接口".to_string(),
                kind: AiProviderKind::OpenAiCompat,
                cli_command: String::new(),
                cli_args_template: Vec::new(),
                cli_stream_format: CliStreamFormat::PlainText,
                base_url: "https://example.invalid/v1".to_string(),
                model: "gpt-4o-mini".to_string(),
                temperature: Some(0.3),
                timeout_secs: Some(60),
                http_proxy: None,
                set_as_default: true,
            },
        )
        .unwrap();
        assert_eq!(
            saved.default_api_profile_id.as_deref(),
            Some("api-test-custom")
        );

        let secret_plain = "sk-dpapi-service-unit-secret-8899";
        let with_sec = ai_set_profile_secret(
            &svc,
            AiSetSecretReq {
                profile_id: "api-test-custom".to_string(),
                mode: "dpapi_key".to_string(),
                value: Some(secret_plain.to_string()),
            },
        )
        .unwrap();

        let serialized_dto = serde_json::to_string(&with_sec).unwrap();
        assert!(
            !serialized_dto.contains(secret_plain),
            "返回给前端的 DTO 严禁包含明文 API Key"
        );

        let prof = with_sec
            .profiles
            .iter()
            .find(|p| p.id == "api-test-custom")
            .unwrap();
        assert_eq!(prof.secret_mode, "dpapi_key");
        assert!(prof.secret_configured);

        let profiles_disk = fs::read_to_string(svc.data_dir().join("ai_profiles.json")).unwrap();
        assert!(!profiles_disk.contains(secret_plain));
        let secrets_disk = fs::read_to_string(svc.data_dir().join("secrets.dat")).unwrap();
        assert!(!secrets_disk.contains(secret_plain));

        // 删除 Profile 同时清理 DPAPI 凭据
        let after_del = ai_delete_profile(&svc, "api-test-custom").unwrap();
        assert!(!after_del.profiles.iter().any(|p| p.id == "api-test-custom"));
        let store = SecretStore::open_in_dir(Some(svc.data_dir())).unwrap();
        assert!(store.get_secret("profile-api-test-custom").unwrap().is_none());

        // 提交语解析
        let parsed = ai_parse_commit_message(
            "```text\nfeat(8.5.1): 接入AI服务层\n\n- 支持多通道与DPAPI加密\n```",
        );
        assert_eq!(parsed.subject, "feat(8.5.1): 接入AI服务层");
        assert!(parsed.full_message.contains("支持多通道与DPAPI加密"));
    }

    #[test]
    fn ai_chat_store_isolates_projects_and_validates_reply_links() {
        let tmp = TempDir::new().unwrap();
        let svc = WorkspaceService::new_in_dir(tmp.path().join("state")).unwrap();
        let repo_a = tmp.path().join("repo-alpha");
        let repo_b = tmp.path().join("repo-beta");
        fs::create_dir_all(repo_a.join("src")).unwrap();
        fs::create_dir_all(&repo_b).unwrap();
        fs::write(repo_a.join("src/main.rs"), "fn main() {}\n").unwrap();

        let path_a = repo_a.to_string_lossy().to_string();
        let path_b = repo_b.to_string_lossy().to_string();

        let loaded_a = ai_chat_load(&svc, &path_a).unwrap();
        assert_eq!(loaded_a.sessions.len(), 1);
        let new_a = ai_chat_new_session(&svc, &path_a).unwrap();
        assert_eq!(new_a.sessions.len(), 2);

        // 项目 B 与项目 A 完全隔离，互不串联
        let loaded_b = ai_chat_load(&svc, &path_b).unwrap();
        assert_eq!(loaded_b.sessions.len(), 1);

        // 反向跳转链接严格校验真实存在性（保留 src/main.rs:1，拒绝假路径与 3.14）
        let links = ai_extract_reply_links(
            &path_a,
            "请检查 `src/main.rs:1` 以及不存在的 `src/ghost.rs:9` 和小数 3.14。",
        );
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].kind, "file");
        assert_eq!(links[0].label, "src/main.rs:1");
    }
}
