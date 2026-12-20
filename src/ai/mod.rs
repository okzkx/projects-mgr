//! 大模型 CLI 与 HTTP API 调度中心：多 Profile 配置持久化、本机 CLI 探测、安全凭据管理与流式异步执行器。

pub mod chat;
pub mod cli_probe;
pub mod config;
pub mod probe;
pub mod runner;
pub mod secrets;
pub mod workflows;

pub use chat::{
    AiReplyLink, AiReplyLinkKind, ChatContextChip, ChatContextKind, ChatMessage, ChatRole,
    ChatSession, MAX_CHAT_CONTEXT_TOTAL_CHARS, ProjectChatStore, attach_context_chip_dedup,
    chat_store_path, compose_chat_prompt, extract_ai_reply_links, load_project_chat_store,
    save_project_chat_store,
};

pub use cli_probe::{DetectedCli, detect_local_clis};
pub use config::{
    AiConfigStore, AiProfile, AiProfilesFile, AiProviderKind, CliStreamFormat, SecretRef,
    default_profiles_for_detected_clis,
};
pub use probe::{ConnectivityResult, test_profile_connectivity};
pub use runner::{
    AiCancelToken, AiRunLogEntry, AiRunRequest, AiStreamEvent, kill_process_tree,
    load_recent_run_logs, new_cancel_token, run_ai_request_streaming,
};
pub use secrets::{SecretStore, redact_secret, scrub_secret_from_text};
pub use workflows::{
    AiTaskKind, AiTaskRecord, AiTaskStatus, StepInitClues, build_auto_commit_prompt,
    build_commit_message_prompt, build_diff_explain_prompt, build_step_design_prompt,
    build_step_finish_prompt, build_step_init_prompt, build_step_work_prompt,
    collect_step_init_clues, load_task_history, parse_generated_commit_message, save_task_history,
    truncate_utf8_chars,
};
