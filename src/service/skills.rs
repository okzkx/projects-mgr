//! `.agents/skills` 两层技能中心纯 Rust 业务服务（零界面框架耦合、纯 JSON 契约）。

use std::path::{Path, PathBuf};

use anyhow::{Result, anyhow};
use serde::{Deserialize, Serialize};

use crate::git::DiffLineKind;
use crate::service::WorkspaceService;
use crate::skills::{
    CoreSkillEntry, CoreSkillStatus, CustomSkillEntry, SkillFileChangeKind, SkillPreflightResult,
    SkillScope, SkillUpdateFileDiff, SkillUpdatePreview, SkillsScanReport,
    check_skill_availability, create_custom_skill, find_latest_backup,
    install_all_missing_bundled_skills, install_bundled_skill, preview_skill_update_diffs,
    resolve_skills_root, rollback_skill_from_latest_backup, scan_skills_in_root,
    update_skill_with_backup,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillsScanReq {
    pub repo_path: Option<String>,
    pub scope: SkillScope,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillsPreflightReq {
    pub repo_path: Option<String>,
    pub skill_names: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillTargetReq {
    pub repo_path: Option<String>,
    pub scope: SkillScope,
    pub skill_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillCreateCustomReq {
    pub repo_path: Option<String>,
    pub scope: SkillScope,
    pub name: String,
    pub summary_cn: String,
    pub trigger_hint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoreSkillEntryDto {
    pub name: String,
    pub bundled_version: String,
    pub summary_cn: String,
    pub trigger_hint: String,
    pub status: CoreSkillStatus,
    pub status_label: String,
    pub skill_dir: String,
    pub skill_md_path: String,
    pub installed_version: Option<String>,
    pub local_files: Vec<String>,
    pub parse_warning: Option<String>,
    pub latest_backup_label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomSkillEntryDto {
    pub name: String,
    pub description: String,
    pub skill_dir: String,
    pub skill_md_path: String,
    pub files: Vec<String>,
    pub parse_warning: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillsScanSummaryDto {
    pub ready_count: usize,
    pub missing_count: usize,
    pub updatable_count: usize,
    pub customized_count: usize,
    pub custom_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillsScanReportDto {
    pub scope: SkillScope,
    pub scope_label: String,
    pub root_dir: String,
    pub root_exists: bool,
    pub core_skills: Vec<CoreSkillEntryDto>,
    pub custom_skills: Vec<CustomSkillEntryDto>,
    pub summary: SkillsScanSummaryDto,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillPreflightDto {
    pub skill_name: String,
    pub summary_cn: String,
    pub trigger_hint: String,
    pub available: bool,
    pub found_scope: Option<SkillScope>,
    pub user_status: Option<CoreSkillStatus>,
    pub project_status: Option<CoreSkillStatus>,
    pub recommended_scope: SkillScope,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillsInstallBatchResultDto {
    pub installed_names: Vec<String>,
    pub report: SkillsScanReportDto,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillDiffLineDto {
    pub kind: String,
    pub old_line: Option<usize>,
    pub new_line: Option<usize>,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillDiffHunkDto {
    pub header: String,
    pub lines: Vec<SkillDiffLineDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillUpdateFileDiffDto {
    pub rel_path: String,
    pub change_kind: String,
    pub change_label: String,
    pub additions: usize,
    pub deletions: usize,
    pub hunks: Vec<SkillDiffHunkDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillUpdatePreviewDto {
    pub skill_name: String,
    pub bundled_version: String,
    pub target_dir: String,
    pub local_is_customized: bool,
    pub total_additions: usize,
    pub total_deletions: usize,
    pub files: Vec<SkillUpdateFileDiffDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillBackupActionResultDto {
    pub skill_name: String,
    pub backup_label: String,
    pub backup_dir: String,
    pub report: SkillsScanReportDto,
}

fn resolve_target_root(scope: SkillScope, repo_path: Option<&str>) -> Result<PathBuf> {
    let project_root = repo_path
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);
    resolve_skills_root(scope, project_root.as_deref()).ok_or_else(|| match scope {
        SkillScope::UserGlobal => anyhow!("无法解析当前用户主目录（USERPROFILE / HOME）"),
        SkillScope::ProjectLocal => anyhow!("请先选择一个项目目录再管理项目级 .agents/skills"),
    })
}

fn map_scan_report(report: SkillsScanReport, data_dir: &Path) -> SkillsScanReportDto {
    let core_skills = report
        .core_skills
        .into_iter()
        .map(|entry| map_core_entry(entry, data_dir))
        .collect();
    let custom_skills = report
        .custom_skills
        .into_iter()
        .map(map_custom_entry)
        .collect();

    SkillsScanReportDto {
        scope: report.scope,
        scope_label: report.scope.label().to_string(),
        root_dir: report.root_dir.to_string_lossy().to_string(),
        root_exists: report.root_exists,
        core_skills,
        custom_skills,
        summary: SkillsScanSummaryDto {
            ready_count: report.summary.ready_count,
            missing_count: report.summary.missing_count,
            updatable_count: report.summary.updatable_count,
            customized_count: report.summary.customized_count,
            custom_count: report.summary.custom_count,
        },
    }
}

fn map_core_entry(entry: CoreSkillEntry, data_dir: &Path) -> CoreSkillEntryDto {
    let latest_backup_label =
        find_latest_backup(&entry.name, data_dir).map(|b| b.created_label);
    CoreSkillEntryDto {
        name: entry.name,
        bundled_version: entry.bundled_version,
        summary_cn: entry.summary_cn,
        trigger_hint: entry.trigger_hint,
        status: entry.status,
        status_label: entry.status.label().to_string(),
        skill_dir: entry.skill_dir.to_string_lossy().to_string(),
        skill_md_path: entry.skill_md_path.to_string_lossy().to_string(),
        installed_version: entry.installed_version,
        local_files: entry.local_files,
        parse_warning: entry.frontmatter.and_then(|m| m.parse_warning),
        latest_backup_label,
    }
}

fn map_custom_entry(entry: CustomSkillEntry) -> CustomSkillEntryDto {
    CustomSkillEntryDto {
        name: entry.name,
        description: entry.description,
        skill_dir: entry.skill_dir.to_string_lossy().to_string(),
        skill_md_path: entry.skill_md_path.to_string_lossy().to_string(),
        files: entry.files,
        parse_warning: entry.parse_warning,
    }
}

fn map_preflight(p: SkillPreflightResult) -> SkillPreflightDto {
    SkillPreflightDto {
        skill_name: p.skill_name,
        summary_cn: p.summary_cn,
        trigger_hint: p.trigger_hint,
        available: p.available,
        found_scope: p.found_scope,
        user_status: p.user_status,
        project_status: p.project_status,
        recommended_scope: p.recommended_scope,
    }
}

fn map_update_preview(preview: SkillUpdatePreview) -> SkillUpdatePreviewDto {
    let files = preview
        .files
        .into_iter()
        .map(map_update_file_diff)
        .collect();
    SkillUpdatePreviewDto {
        skill_name: preview.skill_name,
        bundled_version: preview.bundled_version,
        target_dir: preview.target_dir.to_string_lossy().to_string(),
        local_is_customized: preview.local_is_customized,
        total_additions: preview.total_additions,
        total_deletions: preview.total_deletions,
        files,
    }
}

fn map_update_file_diff(file: SkillUpdateFileDiff) -> SkillUpdateFileDiffDto {
    let change_kind = match file.change_kind {
        SkillFileChangeKind::Added => "added",
        SkillFileChangeKind::Modified => "modified",
        SkillFileChangeKind::Removed => "removed",
    }
    .to_string();
    let change_label = file.change_kind.label().to_string();
    let hunks = file
        .parsed_diff
        .hunks
        .into_iter()
        .map(|h| SkillDiffHunkDto {
            header: h.header,
            lines: h
                .lines
                .into_iter()
                .map(|l| SkillDiffLineDto {
                    kind: match l.kind {
                        DiffLineKind::Context => "context",
                        DiffLineKind::Added => "added",
                        DiffLineKind::Removed => "removed",
                        DiffLineKind::Meta => "meta",
                    }
                    .to_string(),
                    old_line: l.old_lineno,
                    new_line: l.new_lineno,
                    content: l.text,
                })
                .collect(),
        })
        .collect();

    SkillUpdateFileDiffDto {
        rel_path: file.rel_path,
        change_kind,
        change_label,
        additions: file.parsed_diff.additions,
        deletions: file.parsed_diff.deletions,
        hunks,
    }
}

pub fn skills_scan(
    svc: &WorkspaceService,
    repo_path: Option<&str>,
    scope: SkillScope,
) -> Result<SkillsScanReportDto> {
    let root = resolve_target_root(scope, repo_path)?;
    let report = scan_skills_in_root(scope, &root, svc.data_dir());
    Ok(map_scan_report(report, svc.data_dir()))
}

pub fn skills_preflight(
    svc: &WorkspaceService,
    repo_path: Option<&str>,
    skill_names: &[String],
) -> Vec<SkillPreflightDto> {
    let project_root = repo_path
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);
    skill_names
        .iter()
        .map(|name| {
            let res = check_skill_availability(name, svc.data_dir(), project_root.as_deref());
            map_preflight(res)
        })
        .collect()
}

pub fn skills_install_one(
    svc: &WorkspaceService,
    repo_path: Option<&str>,
    scope: SkillScope,
    skill_name: &str,
) -> Result<SkillsScanReportDto> {
    let root = resolve_target_root(scope, repo_path)?;
    install_bundled_skill(skill_name, &root, svc.data_dir())?;
    let report = scan_skills_in_root(scope, &root, svc.data_dir());
    Ok(map_scan_report(report, svc.data_dir()))
}

pub fn skills_install_all_missing(
    svc: &WorkspaceService,
    repo_path: Option<&str>,
    scope: SkillScope,
) -> Result<SkillsInstallBatchResultDto> {
    let root = resolve_target_root(scope, repo_path)?;
    let installed_names = install_all_missing_bundled_skills(&root, svc.data_dir())?;
    let report = scan_skills_in_root(scope, &root, svc.data_dir());
    Ok(SkillsInstallBatchResultDto {
        installed_names,
        report: map_scan_report(report, svc.data_dir()),
    })
}

pub fn skills_preview_update(
    svc: &WorkspaceService,
    repo_path: Option<&str>,
    scope: SkillScope,
    skill_name: &str,
) -> Result<SkillUpdatePreviewDto> {
    let root = resolve_target_root(scope, repo_path)?;
    let preview = preview_skill_update_diffs(skill_name, &root, svc.data_dir())?;
    Ok(map_update_preview(preview))
}

pub fn skills_apply_update(
    svc: &WorkspaceService,
    repo_path: Option<&str>,
    scope: SkillScope,
    skill_name: &str,
) -> Result<SkillBackupActionResultDto> {
    let root = resolve_target_root(scope, repo_path)?;
    let backup = update_skill_with_backup(skill_name, &root, svc.data_dir())?;
    let report = scan_skills_in_root(scope, &root, svc.data_dir());
    Ok(SkillBackupActionResultDto {
        skill_name: backup.skill_name,
        backup_label: backup.created_label,
        backup_dir: backup.backup_dir.to_string_lossy().to_string(),
        report: map_scan_report(report, svc.data_dir()),
    })
}

pub fn skills_rollback(
    svc: &WorkspaceService,
    repo_path: Option<&str>,
    scope: SkillScope,
    skill_name: &str,
) -> Result<SkillBackupActionResultDto> {
    let root = resolve_target_root(scope, repo_path)?;
    let backup = rollback_skill_from_latest_backup(skill_name, &root, svc.data_dir())?;
    let report = scan_skills_in_root(scope, &root, svc.data_dir());
    Ok(SkillBackupActionResultDto {
        skill_name: backup.skill_name,
        backup_label: backup.created_label,
        backup_dir: backup.backup_dir.to_string_lossy().to_string(),
        report: map_scan_report(report, svc.data_dir()),
    })
}

pub fn skills_create_custom(
    svc: &WorkspaceService,
    repo_path: Option<&str>,
    scope: SkillScope,
    name: &str,
    summary_cn: &str,
    trigger_hint: &str,
) -> Result<SkillsScanReportDto> {
    let root = resolve_target_root(scope, repo_path)?;
    create_custom_skill(name, summary_cn, trigger_hint, &root)?;
    let report = scan_skills_in_root(scope, &root, svc.data_dir());
    Ok(map_scan_report(report, svc.data_dir()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn skills_service_four_state_diff_update_and_byte_exact_rollback() {
        let tmp = TempDir::new().unwrap();
        let state_dir = tmp.path().join("state");
        let repo_dir = tmp.path().join("demo-repo");
        fs::create_dir_all(&repo_dir).unwrap();
        let repo_str = repo_dir.to_string_lossy().to_string();

        let svc = WorkspaceService::new_in_dir(state_dir).unwrap();

        // 1. 初始全部缺失
        let scan0 = skills_scan(&svc, Some(&repo_str), SkillScope::ProjectLocal).unwrap();
        assert!(scan0.summary.missing_count >= 5);
        assert_eq!(scan0.summary.ready_count, 0);

        // 2. 单个安装 step-init -> 状态变 Ready
        let scan1 =
            skills_install_one(&svc, Some(&repo_str), SkillScope::ProjectLocal, "step-init")
                .unwrap();
        let entry1 = scan1
            .core_skills
            .iter()
            .find(|s| s.name == "step-init")
            .unwrap();
        assert_eq!(entry1.status, CoreSkillStatus::Ready);

        // 3. 手工修改本地 SKILL.md -> 识别为 LocallyCustomized
        let custom_md = "---\r\nname: step-init\r\ndescription: \"自定义改造\"\r\n---\r\n\r\n# 本地定制正文\r\n";
        let md_path = repo_dir.join(".agents/skills/step-init/SKILL.md");
        fs::write(&md_path, custom_md.as_bytes()).unwrap();

        let scan2 = skills_scan(&svc, Some(&repo_str), SkillScope::ProjectLocal).unwrap();
        let entry2 = scan2
            .core_skills
            .iter()
            .find(|s| s.name == "step-init")
            .unwrap();
        assert_eq!(entry2.status, CoreSkillStatus::LocallyCustomized);

        // 4. 更新前预览逐行 Diff 非空且不改磁盘
        let preview =
            skills_preview_update(&svc, Some(&repo_str), SkillScope::ProjectLocal, "step-init")
                .unwrap();
        assert!(preview.local_is_customized);
        assert!(!preview.files.is_empty());
        assert!(preview.total_additions + preview.total_deletions > 0);
        assert_eq!(fs::read_to_string(&md_path).unwrap(), custom_md);

        // 5. 应用更新（自动备份）-> Ready 且带最新备份标签
        let updated =
            skills_apply_update(&svc, Some(&repo_str), SkillScope::ProjectLocal, "step-init")
                .unwrap();
        assert!(!updated.backup_label.is_empty());
        let entry3 = updated
            .report
            .core_skills
            .iter()
            .find(|s| s.name == "step-init")
            .unwrap();
        assert_eq!(entry3.status, CoreSkillStatus::Ready);
        assert!(entry3.latest_backup_label.is_some());

        // 6. 一键回滚 -> 逐字节恢复用户定制内容
        let rolled =
            skills_rollback(&svc, Some(&repo_str), SkillScope::ProjectLocal, "step-init").unwrap();
        assert_eq!(fs::read_to_string(&md_path).unwrap(), custom_md);
        let entry4 = rolled
            .report
            .core_skills
            .iter()
            .find(|s| s.name == "step-init")
            .unwrap();
        assert_eq!(entry4.status, CoreSkillStatus::LocallyCustomized);

        // 7. 新建自定义 Skill
        let scan_custom = skills_create_custom(
            &svc,
            Some(&repo_str),
            SkillScope::ProjectLocal,
            "my-check",
            "本地自定义代码检查",
            "需要做检查时使用",
        )
        .unwrap();
        assert_eq!(scan_custom.summary.custom_count, 1);
        assert_eq!(scan_custom.custom_skills[0].name, "my-check");
    }
}
