//! 项目级上下文 AI 对话模型、独立数据目录持久化与上下文胶囊去重/超长保护（6.4）。

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use chrono::Local;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::ai::workflows::truncate_utf8_chars;
use crate::files::parse_code_location_ref;
use crate::model::path_compare_key;
use crate::navigation::NavigationTarget;
use crate::steps::StepsWorkspaceData;

/// 单次发送附带的上下文总字符预算（超过时温和截断并提示，避免爆 Token）
pub const MAX_CHAT_CONTEXT_TOTAL_CHARS: usize = 12_000;
/// 最多保留最近多少轮历史上下文拼入提示词
const MAX_HISTORY_MESSAGES_IN_PROMPT: usize = 12;

/// 消息角色。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChatRole {
    User,
    Assistant,
}

/// 三大专题可一键注入的上下文来源类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChatContextKind {
    File,
    CodeSelection,
    GitDiff,
    GitCommit,
    StepSegment,
    FixItem,
}

impl ChatContextKind {
    pub fn short_tag(self) -> &'static str {
        match self {
            Self::File => "文件",
            Self::CodeSelection => "选区",
            Self::GitDiff => "Diff",
            Self::GitCommit => "提交",
            Self::StepSegment => "步骤",
            Self::FixItem => "修复",
        }
    }
}

/// 挂在对话输入框上方的单条上下文胶囊。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatContextChip {
    pub id: String,
    pub kind: ChatContextKind,
    pub label: String,
    pub detail: String,
    pub content: String,
    pub char_count: usize,
    pub truncated: bool,
}

impl ChatContextChip {
    pub fn new(
        id: impl Into<String>,
        kind: ChatContextKind,
        label: impl Into<String>,
        detail: impl Into<String>,
        raw_content: &str,
    ) -> Self {
        let (clipped, truncated) = truncate_utf8_chars(raw_content, MAX_CHAT_CONTEXT_TOTAL_CHARS);
        let char_count = clipped.chars().count();
        Self {
            id: id.into(),
            kind,
            label: label.into(),
            detail: detail.into(),
            content: clipped,
            char_count,
            truncated,
        }
    }
}

/// 单条对话消息。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessage {
    pub id: String,
    pub role: ChatRole,
    pub text: String,
    #[serde(default)]
    pub context_labels: Vec<String>,
    pub timestamp: String,
}

impl ChatMessage {
    pub fn new(role: ChatRole, text: String, context_labels: Vec<String>) -> Self {
        let now = Local::now();
        Self {
            id: format!("msg-{}", now.format("%Y%m%d%H%M%S%3f")),
            role,
            text,
            context_labels,
            timestamp: now.format("%H:%M:%S").to_string(),
        }
    }
}

/// 单个多轮会话。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatSession {
    pub id: String,
    pub title: String,
    pub updated_at: String,
    #[serde(default)]
    pub messages: Vec<ChatMessage>,
}

impl ChatSession {
    pub fn new_empty() -> Self {
        let now = Local::now();
        Self {
            id: format!("chat-{}", now.format("%Y%m%d%H%M%S%3f")),
            title: "新对话".to_string(),
            updated_at: now.format("%m-%d %H:%M").to_string(),
            messages: Vec::new(),
        }
    }
}

/// 按项目路径哈希隔离存储的对话记录总表（落盘在 `<data_dir>/chats/<hash16>.json`）。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectChatStore {
    pub project_path: String,
    #[serde(default)]
    pub sessions: Vec<ChatSession>,
    #[serde(default)]
    pub active_session_id: Option<String>,
}

impl ProjectChatStore {
    pub fn active_session(&self) -> Option<&ChatSession> {
        if let Some(id) = self.active_session_id.as_deref()
            && let Some(s) = self.sessions.iter().find(|s| s.id == id)
        {
            return Some(s);
        }
        self.sessions.first()
    }

    pub fn ensure_active_session_mut(&mut self) -> &mut ChatSession {
        if self.sessions.is_empty() {
            let s = ChatSession::new_empty();
            self.active_session_id = Some(s.id.clone());
            self.sessions.push(s);
        }
        let target_id = self
            .active_session_id
            .clone()
            .filter(|id| self.sessions.iter().any(|s| s.id == *id))
            .unwrap_or_else(|| self.sessions[0].id.clone());
        self.active_session_id = Some(target_id.clone());
        self.sessions
            .iter_mut()
            .find(|s| s.id == target_id)
            .expect("session exists")
    }

    pub fn create_new_session(&mut self) -> String {
        let s = ChatSession::new_empty();
        let id = s.id.clone();
        self.sessions.insert(0, s);
        self.sessions.truncate(30);
        self.active_session_id = Some(id.clone());
        id
    }

    pub fn clear_active_session(&mut self) {
        let session = self.ensure_active_session_mut();
        session.messages.clear();
        session.title = "新对话".to_string();
        session.updated_at = Local::now().format("%m-%d %H:%M").to_string();
    }
}

/// 计算某项目在应用独立数据目录中的专属对话落盘路径（绝不落入被管理项目仓库）。
pub fn chat_store_path(data_dir: &Path, project_path: &str) -> PathBuf {
    let key = path_compare_key(project_path);
    let mut hasher = Sha256::new();
    hasher.update(key.as_bytes());
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(16);
    for byte in &digest[..8] {
        use std::fmt::Write as _;
        let _ = write!(&mut hex, "{byte:02x}");
    }
    data_dir.join("chats").join(format!("{hex}.json"))
}

pub fn load_project_chat_store(data_dir: &Path, project_path: &str) -> ProjectChatStore {
    let path = chat_store_path(data_dir, project_path);
    let Ok(raw) = fs::read_to_string(path) else {
        let mut store = ProjectChatStore {
            project_path: project_path.to_string(),
            sessions: Vec::new(),
            active_session_id: None,
        };
        store.ensure_active_session_mut();
        return store;
    };
    let mut store: ProjectChatStore = serde_json::from_str(&raw).unwrap_or_else(|_| ProjectChatStore {
        project_path: project_path.to_string(),
        sessions: Vec::new(),
        active_session_id: None,
    });
    store.project_path = project_path.to_string();
    store.ensure_active_session_mut();
    store
}

pub fn save_project_chat_store(data_dir: &Path, store: &ProjectChatStore) -> Result<()> {
    let path = chat_store_path(data_dir, &store.project_path);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("创建对话数据目录失败: {}", parent.display()))?;
    }
    let tmp = path.with_extension("json.tmp");
    let json = serde_json::to_string_pretty(store).context("序列化项目对话失败")?;
    fs::write(&tmp, json.as_bytes())?;
    if path.exists() {
        let _ = fs::remove_file(&path);
    }
    fs::rename(&tmp, &path)?;
    Ok(())
}

/// 注入上下文胶囊：按 `chip.id` 自动去重（重复注入时刷新内容，不产生重复胶囊）。
pub fn attach_context_chip_dedup(chips: &mut Vec<ChatContextChip>, chip: ChatContextChip) -> bool {
    if let Some(existing) = chips.iter_mut().find(|c| c.id == chip.id) {
        *existing = chip;
        return false;
    }
    chips.push(chip);
    true
}

/// 拼装带上下文胶囊与近期多轮历史的系统/用户提示词，严格执行 12,000 字符总上下文预算。
pub fn compose_chat_prompt(
    project_name: &str,
    history: &[ChatMessage],
    chips: &[ChatContextChip],
    user_message: &str,
) -> (String, String, bool) {
    let system = format!(
        "你是 projects-mgr 桌面工作台内的资深项目协作助手，当前协助项目「{project_name}」。\n\
        请用清晰、克制的大白话中文回答；引用仓库代码、提交或步骤时尽量使用准确的相对路径（如 `src/main.rs:16`）、提交短哈希或分段编号（如 `6.4`），方便工作台生成一键反向跳转。"
    );

    let mut prompt = String::new();
    let mut any_truncated = false;

    if !chips.is_empty() {
        prompt.push_str("【已附带的项目上下文】\n");
        let mut remaining = MAX_CHAT_CONTEXT_TOTAL_CHARS;
        for chip in chips {
            if chip.truncated {
                any_truncated = true;
            }
            if remaining == 0 {
                any_truncated = true;
                prompt.push_str(&format!(
                    "- [{}] {}（超出 12,000 字符总上限，已略去正文）\n",
                    chip.kind.short_tag(),
                    chip.label
                ));
                continue;
            }
            let (snippet, clipped_now) = truncate_utf8_chars(&chip.content, remaining);
            let used = snippet.chars().count();
            remaining = remaining.saturating_sub(used);
            if clipped_now {
                any_truncated = true;
            }
            prompt.push_str(&format!(
                "\n### [{}] {} {}\n{}\n",
                chip.kind.short_tag(),
                chip.label,
                chip.detail,
                snippet
            ));
            if clipped_now {
                prompt.push_str("\n[注：此段上下文因超出总字符上限已温和截断]\n");
            }
        }
        prompt.push('\n');
    }

    let hist_start = history.len().saturating_sub(MAX_HISTORY_MESSAGES_IN_PROMPT);
    if hist_start < history.len() {
        prompt.push_str("【近期对话记录】\n");
        for msg in &history[hist_start..] {
            let role_str = match msg.role {
                ChatRole::User => "用户",
                ChatRole::Assistant => "助手",
            };
            let (snippet, _) = truncate_utf8_chars(&msg.text, 1500);
            prompt.push_str(&format!("{role_str}：{snippet}\n"));
        }
        prompt.push('\n');
    }

    prompt.push_str("【当前问题】\n");
    prompt.push_str(user_message.trim());

    (system, prompt, any_truncated)
}

/// AI 回复中识别出的反向跳转链接类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiReplyLinkKind {
    File,
    Commit,
    Step,
}

impl AiReplyLinkKind {
    pub fn short_tag(self) -> &'static str {
        match self {
            Self::File => "源码",
            Self::Commit => "提交",
            Self::Step => "步骤",
        }
    }
}

/// 经过本地真实项目数据校验的 AI 回复反向跳转链接。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiReplyLink {
    pub kind: AiReplyLinkKind,
    pub label: String,
    pub target: NavigationTarget,
}

/// 从 AI 回复中安全提取并校验反向跳转链接：
/// - 文件路径（支持 `:行号` / `#L行号`）：必须真实存在于 `project_root` 内且无越界；
/// - 提交短哈希（7～40 位十六进制）：必须命中真实仓库提交集合；
/// - 分段 / 小步编号（`N.M` / `N.M.K`）：必须命中当前解析出的 `.agents/steps` 真实编号（杜绝把 `3.14` 等小数误标为链接）。
pub fn extract_ai_reply_links(
    reply: &str,
    project_root: &Path,
    known_commits: &[String],
    steps_data: Option<&StepsWorkspaceData>,
) -> Vec<AiReplyLink> {
    let project_path = project_root.to_string_lossy().to_string();
    let mut results: Vec<AiReplyLink> = Vec::new();
    let mut seen_keys: std::collections::HashSet<String> = std::collections::HashSet::new();

    for raw_token in reply.split(|c: char| {
        c.is_whitespace()
            || matches!(
                c,
                '`' | '(' | ')' | '[' | ']' | '{' | '}' | ',' | ';' | '"' | '\'' | '<' | '>' | '（' | '）' | '，' | '。' | '、' | '；' | '：' | '「' | '」' | '《' | '》'
            )
    }) {
        let token = raw_token.trim_matches(|c: char| c == '.' || c == ':' || c == '!' || c == '?');
        if token.len() < 3 {
            continue;
        }
        if results.len() >= 12 {
            break;
        }

        // 1. 真实相对文件路径（可选带 :行号 或 #L行号）
        if (token.contains('/') || token.contains('\\') || token.contains('.'))
            && !token.starts_with("http://")
            && !token.starts_with("https://")
            && let Some((rel_path, line)) = parse_code_location_ref(token, project_root)
        {
            let target = NavigationTarget::FileLocation {
                project_path: project_path.clone(),
                rel_path: rel_path.clone(),
                line,
                open_in_split: false,
            };
            let dedup = target.dedup_key();
            if seen_keys.insert(dedup) {
                let label = match line {
                    Some(l) => format!("{rel_path}:{l}"),
                    None => rel_path,
                };
                results.push(AiReplyLink {
                    kind: AiReplyLinkKind::File,
                    label,
                    target,
                });
            }
            continue;
        }

        // 2. 真实 Git 提交短哈希（7..=40 位小写十六进制，且命中仓库已加载提交）
        if (7..=40).contains(&token.len())
            && token
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            && let Some(full_oid) = known_commits.iter().find(|h| h.starts_with(token))
        {
            let short: String = full_oid.chars().take(7).collect();
            let target = NavigationTarget::GitCommit {
                project_path: project_path.clone(),
                oid: Some(full_oid.clone()),
                branch_filter: None,
                file_filter: None,
            };
            let dedup = target.dedup_key();
            if seen_keys.insert(dedup) {
                results.push(AiReplyLink {
                    kind: AiReplyLinkKind::Commit,
                    label: short,
                    target,
                });
            }
            continue;
        }

        // 3. 真实存在的开发步骤分段（N.M）或小步（N.M.K）编号
        if let Some(steps) = steps_data
            && steps.has_steps_dir
            && token.bytes().all(|b| b.is_ascii_digit() || b == b'.')
            && token.contains('.')
        {
            let mut matched: Option<(u32, String, Option<String>)> = None;
            'outer: for step in &steps.steps {
                for seg in &step.segments {
                    if seg.id == token {
                        matched = Some((step.id, seg.id.clone(), None));
                        break 'outer;
                    }
                    if seg.tasks.iter().any(|task| task.id == token) {
                        matched = Some((step.id, seg.id.clone(), Some(token.to_string())));
                        break 'outer;
                    }
                }
            }
            if let Some((step_id, seg_id, task_opt)) = matched {
                let target = NavigationTarget::StepSegment {
                    project_path: project_path.clone(),
                    step_id,
                    segment_id: Some(seg_id),
                    highlight_task: task_opt,
                };
                let dedup = target.dedup_key();
                if seen_keys.insert(dedup) {
                    results.push(AiReplyLink {
                        kind: AiReplyLinkKind::Step,
                        label: token.to_string(),
                        target,
                    });
                }
            }
        }
    }

    results
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn chat_store_persists_isolated_per_project_inside_data_dir() {
        let data_tmp = TempDir::new().unwrap();
        let proj_a = TempDir::new().unwrap();
        let proj_b = TempDir::new().unwrap();

        let mut store_a = load_project_chat_store(data_tmp.path(), &proj_a.path().to_string_lossy());
        store_a
            .ensure_active_session_mut()
            .messages
            .push(ChatMessage::new(ChatRole::User, "项目 A 问题".to_string(), vec![]));
        save_project_chat_store(data_tmp.path(), &store_a).unwrap();

        // 项目目录本身零污染
        assert!(!proj_a.path().join("chats").exists());

        // 项目 A 持久化恢复、项目 B 独立为空
        let loaded_a = load_project_chat_store(data_tmp.path(), &proj_a.path().to_string_lossy());
        assert_eq!(loaded_a.active_session().unwrap().messages.len(), 1);
        assert_eq!(loaded_a.active_session().unwrap().messages[0].text, "项目 A 问题");

        let loaded_b = load_project_chat_store(data_tmp.path(), &proj_b.path().to_string_lossy());
        assert!(loaded_b.active_session().unwrap().messages.is_empty());
    }

    #[test]
    fn context_chips_deduplicate_and_guard_overlong_prompt_budget() {
        let mut chips = Vec::new();
        let c1 = ChatContextChip::new("file:src/main.rs", ChatContextKind::File, "src/main.rs", "", "fn main() {}");
        assert!(attach_context_chip_dedup(&mut chips, c1));
        let c1_dup = ChatContextChip::new("file:src/main.rs", ChatContextKind::File, "src/main.rs", "", "fn main() { /* updated */ }");
        assert!(!attach_context_chip_dedup(&mut chips, c1_dup));
        assert_eq!(chips.len(), 1);
        assert!(chips[0].content.contains("updated"));

        // 超长上下文温和截断（> 12,000 字符）
        let huge = "中".repeat(15_000);
        let c2 = ChatContextChip::new("diff:a.rs", ChatContextKind::GitDiff, "a.rs Diff", "", &huge);
        assert!(c2.truncated);
        attach_context_chip_dedup(&mut chips, c2);

        let (_sys, prompt, any_truncated) = compose_chat_prompt("demo", &[], &chips, "帮我看看这段改动");
        assert!(any_truncated);
        assert!(prompt.contains("帮我看看这段改动"));
        assert!(prompt.contains("已温和截断"));
    }

    #[test]
    fn extract_ai_reply_links_validates_files_commits_steps_and_rejects_false_positives() {
        use crate::steps::{SegmentNode, StepNode, StepStatus, SubTaskRow};

        let repo = TempDir::new().unwrap();
        fs::create_dir_all(repo.path().join("src")).unwrap();
        fs::write(repo.path().join("src/main.rs"), "fn main() {}\n").unwrap();

        let mut steps = StepsWorkspaceData {
            has_steps_dir: true,
            ..Default::default()
        };
        steps.steps.push(StepNode {
            id: 6,
            title: "AI协同".to_string(),
            milestone: Some("M6".to_string()),
            dir_name: "6-AI".to_string(),
            readme_rel_path: None,
            status: StepStatus::InProgress,
            status_label: "施工中".to_string(),
            summary: String::new(),
            updated_at: None,
            plan_md: String::new(),
            result_md: String::new(),
            segments: vec![SegmentNode {
                id: "6.4".to_string(),
                step_id: 6,
                title: "对话抽屉".to_string(),
                dir_name: "6.4-对话".to_string(),
                readme_rel_path: None,
                status: StepStatus::InProgress,
                status_label: "施工中".to_string(),
                summary: String::new(),
                result_summary: String::new(),
                plan_md: String::new(),
                result_md: String::new(),
                explicit_plan_doc: None,
                tasks: vec![SubTaskRow {
                    id: "6.4.3".to_string(),
                    plan: "反向跳转".to_string(),
                    result: String::new(),
                    record: String::new(),
                }],
                docs: Vec::new(),
            }],
            docs: Vec::new(),
        });

        let commits = vec!["1407b6d9a1234567890abcdef1234567890abcde".to_string()];
        let reply = "建议检查 `src/main.rs:12`、提交 `1407b6d` 以及分段 `6.4` 与小步 `6.4.3`。\n\
                     另外注意圆周率 3.14、版本 0.1.0、不存在的 `src/ghost.rs:9`、越界 `../outside.txt` 与假哈希 `deadbee` 都不能误标！";

        let links = extract_ai_reply_links(reply, repo.path(), &commits, Some(&steps));
        assert_eq!(links.len(), 4);
        assert!(links.iter().any(|l| l.kind == AiReplyLinkKind::File && l.label == "src/main.rs:12"));
        assert!(links.iter().any(|l| l.kind == AiReplyLinkKind::Commit && l.label == "1407b6d"));
        assert!(links.iter().any(|l| l.kind == AiReplyLinkKind::Step && l.label == "6.4"));
        assert!(links.iter().any(|l| l.kind == AiReplyLinkKind::Step && l.label == "6.4.3"));
        assert!(!links.iter().any(|l| l.label.contains("3.14") || l.label.contains("ghost") || l.label.contains("outside") || l.label.contains("deadbee")));
    }
}
