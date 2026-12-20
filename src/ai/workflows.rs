//! 开发步骤与 Git 专题 AI 一键工作流提示词拼装、只读仓库线索采集与任务日志持久化（6.3）。

use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use chrono::Local;
use serde::{Deserialize, Serialize};

use crate::git::run_git_text;

/// 单次提交语生成读取的 Diff 最大字符数（超出温和截断）
const MAX_COMMIT_DIFF_CHARS: usize = 16_000;
/// 最多持久化的历史任务条数
const MAX_SAVED_TASKS: usize = 50;

/// `/step-init` 启动前由应用快速采集的只读仓库线索。
#[derive(Debug, Clone, Default)]
pub struct StepInitClues {
    pub existing_docs: Vec<String>,
    pub legacy_step_dirs: Vec<String>,
    pub top_level_dirs: Vec<String>,
    pub git_branch: Option<String>,
    pub recent_commits: Vec<String>,
}

/// 只读采集项目已有文档、历史步骤目录、顶层代码目录与近期 Git 提交，帮助 `/step-init` 实事求是盘点。
pub fn collect_step_init_clues(project_root: &Path) -> StepInitClues {
    let mut clues = StepInitClues::default();

    for candidate in [
        "README.md",
        "CHANGELOG.md",
        "TODO.md",
        "AGENTS.md",
        "CONTRIBUTING.md",
        "docs/README.md",
    ] {
        if project_root.join(candidate).is_file() {
            clues.existing_docs.push(candidate.to_string());
        }
    }

    for legacy in [
        ".agents/docs/开发步骤",
        ".agents/docs/steps",
        "docs/steps",
        "plans",
        "docs/plans",
    ] {
        if project_root.join(legacy).is_dir() {
            clues.legacy_step_dirs.push(legacy.to_string());
        }
    }

    if let Ok(entries) = fs::read_dir(project_root) {
        let mut dirs = Vec::new();
        for entry in entries.flatten() {
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if !ft.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if matches!(
                name.as_str(),
                ".git" | "target" | "node_modules" | "dist" | "build" | ".idea" | ".vscode"
            ) {
                continue;
            }
            dirs.push(name);
        }
        dirs.sort();
        dirs.truncate(24);
        clues.top_level_dirs = dirs;
    }

    if let Ok(branch) = run_git_text(project_root, &["rev-parse", "--abbrev-ref", "HEAD"], true) {
        let trimmed = branch.trim();
        if !trimmed.is_empty() {
            clues.git_branch = Some(trimmed.to_string());
        }
    }

    if let Ok(log_out) = run_git_text(
        project_root,
        &["log", "-n", "15", "--oneline", "--no-decorate"],
        true,
    ) {
        clues.recent_commits = log_out
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(ToOwned::to_owned)
            .collect();
    }

    clues
}

/// 拼装 `/step-init` 提示词：明确要求先查既有文档、Git 历史与源码，严禁套空壳模板或编造已完成结果。
pub fn build_step_init_prompt(
    project_root: &Path,
    clues: &StepInitClues,
    normalize_existing: bool,
) -> String {
    let mode_label = if normalize_existing {
        "规范化与对齐现有 `.agents/steps`"
    } else {
        "为当前项目智能初始化 `.agents/steps`"
    };

    let docs_str = if clues.existing_docs.is_empty() {
        "（未发现常见根目录文档）".to_string()
    } else {
        clues.existing_docs.join("、")
    };
    let legacy_str = if clues.legacy_step_dirs.is_empty() {
        "（未发现历史步骤目录）".to_string()
    } else {
        clues.legacy_step_dirs.join("、")
    };
    let dirs_str = if clues.top_level_dirs.is_empty() {
        "（空目录）".to_string()
    } else {
        clues.top_level_dirs.join("、")
    };
    let branch_str = clues
        .git_branch
        .as_deref()
        .unwrap_or("（非 Git 仓库或尚未提交）");
    let commits_str = if clues.recent_commits.is_empty() {
        "（无最近提交记录）".to_string()
    } else {
        clues
            .recent_commits
            .iter()
            .map(|c| format!("  - {c}"))
            .collect::<Vec<_>>()
            .join("\n")
    };

    format!(
        "/step-init 请为项目 `{root}` 执行「{mode_label}」。\n\n\
        【已自动采集的只读线索】\n\
        - 根目录现有文档：{docs_str}\n\
        - 发现的旧步骤/计划目录：{legacy_str}\n\
        - 顶层目录：{dirs_str}\n\
        - 当前 Git 分支：{branch_str}\n\
        - 最近提交记录：\n{commits_str}\n\n\
        【必须遵守的硬约束】\n\
        1. 严禁只套空壳模板！请先实盘查阅项目已有文档、Git 提交历史与关键源码实现，核实已落地、进行中与尚未开始的真实进度。\n\
        2. 严格按 projects-mgr 单路径约定落盘到 `<项目根>/.agents/steps/`（遵循 `schema: agy-steps/v1`，包含 `学习目标实现步骤.md`、步骤/分段 README 与两大登记处）。\n\
        3. 绝不编造已完成结果；所有文字用普通人一眼看懂的大白话。\n\
        4. 如存在历史旧步骤文档，迁移对齐后务必保留原文件，绝不静默删除，且默认不要擅自执行 git commit 或 git push。",
        root = project_root.display()
    )
}

pub fn build_step_work_prompt(target_id: &str, title: &str) -> String {
    format!(
        "/step-work {target_id}\n\n请按 `.agents/steps` 中对应计划推进「{target_id} {title}」的施工，逐小步验证并通过测试后单笔清晰提交。"
    )
}

pub fn build_step_finish_prompt(target_id: &str, title: &str) -> String {
    format!(
        "/step-finish {target_id}\n\n请对「{target_id} {title}」执行收官验收、大白话文档同步、保留分支历史的 `--no-ff` 合并与安全清理分支。"
    )
}

pub fn build_step_design_prompt(ext_id: &str, title: &str, summary: &str) -> String {
    format!(
        "/step-design 请将外置拓展需求 {ext_id}「{title}」转正立案登记进 `.agents/steps`（纯文档立案、自动续号、零代码改动、不提交不推送）。\n\n需求背景摘要：{summary}"
    )
}

pub fn build_auto_commit_prompt(push_after: bool) -> String {
    if push_after {
        "/auto-commit 请按功能与依赖顺序拆分当前工作区变更、精确暂存并逐笔生成规范中文 Git 提交（UTF-8 无 BOM），确认无凭据或临时文件后推送到匹配的远端跟踪分支。".to_string()
    } else {
        "/auto-commit no-push 请按功能与依赖顺序拆分当前工作区变更、精确暂存并逐笔生成规范中文 Git 提交（UTF-8 无 BOM），仅在本地提交，严禁执行 git push。".to_string()
    }
}

/// 构造「AI 生成规范中文提交语」的系统与用户提示词（仅使用已暂存 Diff）。
pub fn build_commit_message_prompt(
    staged_diff: &str,
    step_context: Option<&str>,
) -> (String, String) {
    let system = "你是一名严谨的中文软件工程师。请根据提供的已暂存 Git Diff，生成规范的中文提交消息：\n\
        1. 第一行为标题：`type(scope): 一句话中文摘要`（不超过 60 字，若提供了步骤上下文请将其写入 scope，例如 `feat(6.3.2): ...`）。\n\
        2. 空一行后用 2～4 条简明大白话要点说明改了什么、为什么改。\n\
        3. 只输出纯提交消息文本，不要包裹 Markdown 代码块，也不要附加额外解释。"
        .to_string();

    let (diff_snippet, truncated) = truncate_utf8_chars(staged_diff, MAX_COMMIT_DIFF_CHARS);
    let ctx_line = step_context
        .map(|c| format!("当前所处开发步骤上下文：{c}\n"))
        .unwrap_or_default();
    let trunc_note = if truncated {
        "\n[注：已暂存 Diff 较长，已自动截取前 16000 字符]\n"
    } else {
        ""
    };
    let user = format!("{ctx_line}以下是本次已暂存（staged）的 Git Diff：\n\n{diff_snippet}{trunc_note}");
    (system, user)
}

/// 将模型流式返回的提交消息拆分为「单行标题」与「多行正文」，自动清理可能带有的 Markdown 围栏。
pub fn parse_generated_commit_message(raw: &str) -> (String, String) {
    let normalized = raw.replace("\r\n", "\n");
    let mut cleaned_lines: Vec<&str> = Vec::new();
    for line in normalized.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            continue;
        }
        cleaned_lines.push(line.trim_end());
    }
    let first_non_empty = cleaned_lines.iter().position(|l| !l.trim().is_empty());
    let Some(idx) = first_non_empty else {
        return (String::new(), String::new());
    };
    let subject = cleaned_lines[idx].trim().to_string();
    let rest: Vec<&str> = cleaned_lines[(idx + 1)..]
        .iter()
        .copied()
        .skip_while(|l| l.trim().is_empty())
        .collect();
    let body = rest.join("\n").trim().to_string();
    (subject, body)
}

/// 构造「AI 解读当前变更 / 冲突排查」的系统与用户提示词。
pub fn build_diff_explain_prompt(file_path: &str, diff_text: &str) -> (String, String) {
    let system = "你是一名熟悉代码评审的助手。请用简洁大白话（3～5 句）概括当前文件变更的核心意图、潜在影响面以及需要注意的风险点或冲突排查建议。".to_string();
    let (snippet, truncated) = truncate_utf8_chars(diff_text, 12_000);
    let note = if truncated { "\n[Diff 已截断]" } else { "" };
    let user = format!("文件路径：`{file_path}`\n\n变更内容：\n{snippet}{note}");
    (system, user)
}

pub fn truncate_utf8_chars(input: &str, max_chars: usize) -> (String, bool) {
    let count = input.chars().count();
    if count <= max_chars {
        return (input.to_string(), false);
    }
    let clipped: String = input.chars().take(max_chars).collect();
    (clipped, true)
}

/// AI 工作流任务类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiTaskKind {
    StepInit,
    StepWork,
    StepFinish,
    StepDesign,
    GitAutoCommit,
}

impl AiTaskKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::StepInit => "/step-init",
            Self::StepWork => "/step-work",
            Self::StepFinish => "/step-finish",
            Self::StepDesign => "/step-design",
            Self::GitAutoCommit => "/auto-commit",
        }
    }
}

/// AI 工作流任务状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiTaskStatus {
    Running,
    Succeeded,
    Failed,
    Cancelled,
}

impl AiTaskStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Running => "运行中",
            Self::Succeeded => "已完成",
            Self::Failed => "失败",
            Self::Cancelled => "已中止",
        }
    }
}

/// 持久化在 `<data_dir>/ai_tasks_history.json` 中的工作流执行记录。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiTaskRecord {
    pub id: String,
    pub project_path: String,
    pub kind: AiTaskKind,
    pub label: String,
    pub target_id: String,
    pub prompt: String,
    pub status: AiTaskStatus,
    pub started_at: String,
    pub finished_at: Option<String>,
    pub output_log: String,
    pub exit_code: Option<i32>,
    pub error_summary: Option<String>,
}

impl AiTaskRecord {
    pub fn new_running(
        project_path: String,
        kind: AiTaskKind,
        label: String,
        target_id: String,
        prompt: String,
    ) -> Self {
        let now = Local::now();
        Self {
            id: format!("task-{}", now.format("%Y%m%d%H%M%S%3f")),
            project_path,
            kind,
            label,
            target_id,
            prompt,
            status: AiTaskStatus::Running,
            started_at: now.format("%H:%M:%S").to_string(),
            finished_at: None,
            output_log: String::new(),
            exit_code: None,
            error_summary: None,
        }
    }
}

pub fn load_task_history(data_dir: &Path) -> Vec<AiTaskRecord> {
    let path = data_dir.join("ai_tasks_history.json");
    let Ok(raw) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut records: Vec<AiTaskRecord> = serde_json::from_str(&raw).unwrap_or_default();
    // 重启后之前残留的 Running 状态标记为 Cancelled，避免界面卡死在运行中
    for rec in &mut records {
        if rec.status == AiTaskStatus::Running {
            rec.status = AiTaskStatus::Cancelled;
            rec.error_summary = Some("上次会话退出时任务未结束".to_string());
        }
    }
    records
}

pub fn save_task_history(data_dir: &Path, records: &[AiTaskRecord]) -> Result<()> {
    fs::create_dir_all(data_dir)
        .with_context(|| format!("创建数据目录失败: {}", data_dir.display()))?;
    let start = records.len().saturating_sub(MAX_SAVED_TASKS);
    let trimmed = &records[start..];
    let target = data_dir.join("ai_tasks_history.json");
    let tmp = data_dir.join("ai_tasks_history.json.tmp");
    let json = serde_json::to_string_pretty(trimmed).context("序列化 AI 任务历史失败")?;
    fs::write(&tmp, json.as_bytes())?;
    if target.exists() {
        let _ = fs::remove_file(&target);
    }
    fs::rename(&tmp, &target)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn step_init_clues_and_prompt_enforce_real_inspection_and_legacy_safety() {
        let tmp = TempDir::new().unwrap();
        fs::write(tmp.path().join("README.md"), "# demo\n").unwrap();
        fs::create_dir_all(tmp.path().join("docs/steps")).unwrap();
        fs::create_dir_all(tmp.path().join("src")).unwrap();

        let clues = collect_step_init_clues(tmp.path());
        assert!(clues.existing_docs.contains(&"README.md".to_string()));
        assert!(clues.legacy_step_dirs.contains(&"docs/steps".to_string()));
        assert!(clues.top_level_dirs.contains(&"src".to_string()));

        let prompt = build_step_init_prompt(tmp.path(), &clues, false);
        assert!(prompt.contains("/step-init"));
        assert!(prompt.contains("严禁只套空壳模板"));
        assert!(prompt.contains("保留原文件"));
        assert!(prompt.contains("docs/steps"));
    }

    #[test]
    fn parses_commit_message_stripping_fences_and_splitting_subject_body() {
        let raw = "```text\nfeat(6.3.2): 接入 Git 提交语流式生成\n\n- 仅读取已暂存 Diff\n- 仅回填输入框不自动提交\n```\n";
        let (subject, body) = parse_generated_commit_message(raw);
        assert_eq!(subject, "feat(6.3.2): 接入 Git 提交语流式生成");
        assert!(body.contains("仅读取已暂存 Diff"));
        assert!(!body.contains("```"));
    }

    #[test]
    fn task_history_persists_in_data_dir_and_recovers_stale_running() {
        let tmp = TempDir::new().unwrap();
        let rec = AiTaskRecord::new_running(
            "D:/repo".to_string(),
            AiTaskKind::StepWork,
            "启动 /step-work 6.3".to_string(),
            "6.3".to_string(),
            "/step-work 6.3".to_string(),
        );
        save_task_history(tmp.path(), &[rec]).unwrap();
        let loaded = load_task_history(tmp.path());
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].status, AiTaskStatus::Cancelled);
    }
}
