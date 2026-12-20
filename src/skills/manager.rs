//! `.agents/skills` 安全写入引擎：一键补齐、更新前逐行 Diff 预览、自动备份回滚与新建/导入自定义 Skill。

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, anyhow, bail};
use chrono::Local;
use similar::TextDiff;

use crate::git::{ParsedFileDiff, parse_unified_diff};
use crate::skills::bundled::{
    BundledSkillDef, bundled_core_skills, bundled_skill_fingerprint, find_bundled_skill,
    normalize_line_endings,
};
use crate::skills::scanner::{
    CoreSkillStatus, InstalledSkillRecord, SkillScope, collect_skill_dir_files,
    load_installed_registry, save_installed_registry, scan_skills_in_root,
};

/// 更新预览中单个文件的变化类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillFileChangeKind {
    Added,
    Modified,
    Removed,
}

impl SkillFileChangeKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Added => "新增",
            Self::Modified => "变更",
            Self::Removed => "本地多余文件（将先备份）",
        }
    }
}

/// 单个文件的更新前逐行 Diff。
#[derive(Debug, Clone)]
pub struct SkillUpdateFileDiff {
    pub rel_path: String,
    pub change_kind: SkillFileChangeKind,
    pub parsed_diff: ParsedFileDiff,
}

/// 某个核心 Skill 更新前的完整 Diff 预览结果。
#[derive(Debug, Clone)]
pub struct SkillUpdatePreview {
    pub skill_name: String,
    pub bundled_version: String,
    pub target_dir: PathBuf,
    pub local_is_customized: bool,
    pub files: Vec<SkillUpdateFileDiff>,
    pub total_additions: usize,
    pub total_deletions: usize,
}

/// 自动备份记录信息。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillBackupInfo {
    pub backup_dir: PathBuf,
    pub skill_name: String,
    pub created_label: String,
}

/// 校验 Skill 目录名：必须为英文小写字母开头，仅含小写字母/数字/短横线，长度 2..=49，且不以短横线结尾。
pub fn validate_skill_name(name: &str) -> Result<()> {
    let trimmed = name.trim();
    if trimmed != name {
        bail!("Skill 名称首尾不能包含空白字符");
    }
    let bytes = trimmed.as_bytes();
    if bytes.len() < 2 || bytes.len() > 49 {
        bail!("Skill 名称长度需在 2 到 49 个字符之间");
    }
    if !bytes[0].is_ascii_lowercase() {
        bail!("Skill 名称必须以小写英文字母开头");
    }
    if bytes.ends_with(b"-") {
        bail!("Skill 名称不能以短横线结尾");
    }
    if !bytes
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
    {
        bail!("Skill 名称只能包含小写英文字母、数字和短横线（-）");
    }
    Ok(())
}

/// 一键安装单个缺失的内置核心 Skill（绝不静默覆盖已有同名目录）。
pub fn install_bundled_skill(
    skill_name: &str,
    target_root: &Path,
    data_dir: &Path,
) -> Result<PathBuf> {
    let def = find_bundled_skill(skill_name)
        .ok_or_else(|| anyhow!("未找到内置核心 Skill：{skill_name}"))?;
    validate_skill_name(def.name)?;

    fs::create_dir_all(target_root)
        .with_context(|| format!("创建技能根目录失败: {}", target_root.display()))?;

    let target_dir = target_root.join(def.name);
    if target_dir.exists() {
        bail!(
            "目标目录已存在（{}），为防止覆盖本地内容，请走「查看 Diff 更新」流程",
            target_dir.display()
        );
    }

    let staging = make_staging_dir(target_root, def.name)?;
    if let Err(err) = write_bundled_files_to_dir(def, &staging) {
        let _ = fs::remove_dir_all(&staging);
        return Err(err);
    }
    if let Err(err) = fs::rename(&staging, &target_dir) {
        let _ = fs::remove_dir_all(&staging);
        return Err(err).with_context(|| format!("落盘 Skill 目录失败: {}", target_dir.display()));
    }

    record_installed_skill(def, target_root, data_dir)?;
    Ok(target_dir)
}

/// 一键补齐目标作用域下所有缺失的核心工作流 Skill（已存在项保持原样不动）。
pub fn install_all_missing_bundled_skills(
    target_root: &Path,
    data_dir: &Path,
) -> Result<Vec<String>> {
    fs::create_dir_all(target_root)
        .with_context(|| format!("创建技能根目录失败: {}", target_root.display()))?;

    let mut installed = Vec::new();
    for def in bundled_core_skills() {
        let skill_dir = target_root.join(def.name);
        if !skill_dir.exists() {
            install_bundled_skill(def.name, target_root, data_dir)?;
            installed.push(def.name.to_string());
        }
    }
    Ok(installed)
}

/// 更新前生成本地现有版本与内置新版之间的逐文件逐行 Diff 预览（只读，不修改磁盘）。
pub fn preview_skill_update_diffs(
    skill_name: &str,
    target_root: &Path,
    data_dir: &Path,
) -> Result<SkillUpdatePreview> {
    let def = find_bundled_skill(skill_name)
        .ok_or_else(|| anyhow!("未找到内置核心 Skill：{skill_name}"))?;
    let target_dir = target_root.join(def.name);

    let report = scan_skills_in_root(SkillScope::ProjectLocal, target_root, data_dir);
    let local_is_customized = report
        .core_skills
        .iter()
        .find(|e| e.name.eq_ignore_ascii_case(def.name))
        .is_some_and(|e| e.status == CoreSkillStatus::LocallyCustomized);

    let mut all_paths: BTreeSet<String> = BTreeSet::new();
    for file in def.files {
        all_paths.insert(file.rel_path.to_string());
    }
    if target_dir.is_dir() {
        for rel in collect_skill_dir_files(&target_dir) {
            all_paths.insert(rel);
        }
    }

    let mut files = Vec::new();
    let mut total_additions = 0usize;
    let mut total_deletions = 0usize;

    for rel_path in all_paths {
        let bundled_content = def
            .files
            .iter()
            .find(|f| f.rel_path == rel_path)
            .map(|f| normalize_line_endings(f.content));

        let local_path = target_dir.join(&rel_path);
        let local_content = if local_path.is_file() {
            Some(
                fs::read(&local_path)
                    .map(|bytes| normalize_line_endings(&String::from_utf8_lossy(&bytes)))
                    .with_context(|| format!("读取本地文件失败: {}", local_path.display()))?,
            )
        } else {
            None
        };

        let (change_kind, old_text, new_text) = match (local_content, bundled_content) {
            (Some(old), Some(new)) => {
                if old == new {
                    continue;
                }
                (SkillFileChangeKind::Modified, old, new)
            }
            (None, Some(new)) => (SkillFileChangeKind::Added, String::new(), new),
            (Some(old), None) => (SkillFileChangeKind::Removed, old, String::new()),
            (None, None) => continue,
        };

        let old_header = format!("a/{rel_path}");
        let new_header = format!("b/{rel_path}");
        let unified = TextDiff::from_lines(&old_text, &new_text)
            .unified_diff()
            .context_radius(3)
            .header(&old_header, &new_header)
            .to_string();
        let parsed_diff = parse_unified_diff(&unified, &rel_path);
        total_additions += parsed_diff.additions;
        total_deletions += parsed_diff.deletions;

        files.push(SkillUpdateFileDiff {
            rel_path,
            change_kind,
            parsed_diff,
        });
    }

    Ok(SkillUpdatePreview {
        skill_name: def.name.to_string(),
        bundled_version: def.version.to_string(),
        target_dir,
        local_is_customized,
        files,
        total_additions,
        total_deletions,
    })
}

/// 确认更新：先将本地整个旧 Skill 目录完整备份到 `<data_dir>/skill-backups/<name>-<时间戳>/`，再原子替换为内置新版。
pub fn update_skill_with_backup(
    skill_name: &str,
    target_root: &Path,
    data_dir: &Path,
) -> Result<SkillBackupInfo> {
    let def = find_bundled_skill(skill_name)
        .ok_or_else(|| anyhow!("未找到内置核心 Skill：{skill_name}"))?;
    validate_skill_name(def.name)?;

    fs::create_dir_all(target_root)
        .with_context(|| format!("创建技能根目录失败: {}", target_root.display()))?;
    let target_dir = target_root.join(def.name);
    if !target_dir.is_dir() {
        bail!("本地尚未安装 `{}`，请直接使用安装添加功能", def.name);
    }

    // 1. 完整备份旧目录到独立应用数据目录（绝不写入项目仓库）
    let backup_info = create_skill_backup(def.name, &target_dir, data_dir)?;

    // 2. 在临时目录准备好新版文件
    let staging = make_staging_dir(target_root, def.name)?;
    if let Err(err) = write_bundled_files_to_dir(def, &staging) {
        let _ = fs::remove_dir_all(&staging);
        return Err(err);
    }

    // 3. 安全替换：先移走旧目录到同级临时路径，再把新版移入，失败时立即还原
    let displaced = make_displaced_path(target_root, def.name);
    fs::rename(&target_dir, &displaced)
        .with_context(|| format!("暂移旧版 Skill 失败: {}", target_dir.display()))?;

    if let Err(err) = fs::rename(&staging, &target_dir) {
        let _ = fs::rename(&displaced, &target_dir);
        let _ = fs::remove_dir_all(&staging);
        return Err(err).with_context(|| format!("替换新版 Skill 失败: {}", target_dir.display()));
    }
    let _ = fs::remove_dir_all(&displaced);

    record_installed_skill(def, target_root, data_dir)?;
    Ok(backup_info)
}

/// 查找某个 Skill 最近一次自动备份记录。
pub fn find_latest_backup(skill_name: &str, data_dir: &Path) -> Option<SkillBackupInfo> {
    let backups_root = data_dir.join("skill-backups");
    let prefix = format!("{}-", skill_name.to_ascii_lowercase());
    let entries = fs::read_dir(backups_root).ok()?;
    let mut matches: Vec<(String, PathBuf)> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            if !path.is_dir() {
                return None;
            }
            let dir_name = entry.file_name().to_string_lossy().to_string();
            if dir_name.to_ascii_lowercase().starts_with(&prefix) {
                Some((dir_name, path))
            } else {
                None
            }
        })
        .collect();
    matches.sort_by(|a, b| b.0.cmp(&a.0));
    let (dir_name, backup_dir) = matches.into_iter().next()?;
    let created_label = dir_name
        .strip_prefix(&prefix)
        .unwrap_or(&dir_name)
        .to_string();
    Some(SkillBackupInfo {
        backup_dir,
        skill_name: skill_name.to_string(),
        created_label,
    })
}

/// 一键从最近一次自动备份逐字节还原整个 Skill 目录。
pub fn rollback_skill_from_latest_backup(
    skill_name: &str,
    target_root: &Path,
    data_dir: &Path,
) -> Result<SkillBackupInfo> {
    validate_skill_name(skill_name)?;
    let backup = find_latest_backup(skill_name, data_dir)
        .ok_or_else(|| anyhow!("未找到 `{skill_name}` 的历史备份记录"))?;

    fs::create_dir_all(target_root)
        .with_context(|| format!("创建技能根目录失败: {}", target_root.display()))?;
    let target_dir = target_root.join(skill_name);

    let staging = make_staging_dir(target_root, skill_name)?;
    if let Err(err) = copy_dir_recursive_safe(&backup.backup_dir, &staging) {
        let _ = fs::remove_dir_all(&staging);
        return Err(err);
    }

    let displaced = make_displaced_path(target_root, skill_name);
    let had_existing = target_dir.exists();
    if had_existing {
        fs::rename(&target_dir, &displaced)
            .with_context(|| format!("暂移当前 Skill 失败: {}", target_dir.display()))?;
    }

    if let Err(err) = fs::rename(&staging, &target_dir) {
        if had_existing {
            let _ = fs::rename(&displaced, &target_dir);
        }
        let _ = fs::remove_dir_all(&staging);
        return Err(err).with_context(|| format!("回滚还原 Skill 失败: {}", target_dir.display()));
    }
    if had_existing {
        let _ = fs::remove_dir_all(&displaced);
    }

    Ok(backup)
}

/// 新建自定义 Skill：校验英文短横线名称、防重名覆盖，生成合规 UTF-8 无 BOM `SKILL.md` 骨架。
pub fn create_custom_skill(
    name: &str,
    summary_cn: &str,
    trigger_hint: &str,
    target_root: &Path,
) -> Result<PathBuf> {
    validate_skill_name(name)?;
    let summary = summary_cn.trim();
    if summary.is_empty() {
        bail!("请填写一句话中文用途说明");
    }
    let trigger = trigger_hint.trim();
    let description = if trigger.is_empty() {
        summary.to_string()
    } else {
        format!("{summary}。触发场景：{trigger}")
    };

    fs::create_dir_all(target_root)
        .with_context(|| format!("创建技能根目录失败: {}", target_root.display()))?;
    let skill_dir = target_root.join(name);
    if skill_dir.exists() {
        bail!("已存在同名 Skill（{}），已阻止覆盖", skill_dir.display());
    }

    let content = format!(
        "---\r\nname: {name}\r\ndescription: \"{desc}\"\r\n---\r\n\r\n# {name}\r\n\r\n## 适用场景\r\n\r\n{summary}\r\n\r\n## 执行步骤\r\n\r\n1. 先核实当前项目上下文与相关文件。\r\n2. 按最小、清晰、可验证的方式落地改动。\r\n3. 完成后汇报结果与验证依据。\r\n",
        desc = description.replace('"', "\\\"")
    );

    fs::create_dir_all(&skill_dir)
        .with_context(|| format!("创建 Skill 目录失败: {}", skill_dir.display()))?;
    let md_path = skill_dir.join("SKILL.md");
    fs::write(&md_path, content.as_bytes())
        .with_context(|| format!("写入 SKILL.md 失败: {}", md_path.display()))?;
    Ok(md_path)
}

/// 从本地文件夹安全导入自定义 Skill（校验含 `SKILL.md`、合法名称与路径边界，防覆盖已有同名 Skill）。
pub fn import_skill_from_folder(
    source_dir: &Path,
    target_root: &Path,
    override_name: Option<&str>,
) -> Result<PathBuf> {
    if !source_dir.is_dir() {
        bail!("导入源路径不是有效目录：{}", source_dir.display());
    }
    let source_md = source_dir.join("SKILL.md");
    if !source_md.is_file() {
        bail!(
            "导入目录缺少必需的 SKILL.md 文件：{}",
            source_dir.display()
        );
    }

    let target_name = match override_name.map(str::trim).filter(|s| !s.is_empty()) {
        Some(n) => n.to_string(),
        None => source_dir
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or_else(|| anyhow!("无法从导入路径推导 Skill 名称"))?
            .to_ascii_lowercase(),
    };
    validate_skill_name(&target_name)?;

    fs::create_dir_all(target_root)
        .with_context(|| format!("创建技能根目录失败: {}", target_root.display()))?;
    let target_dir = target_root.join(&target_name);
    if target_dir.exists() {
        bail!(
            "目标目录已存在同名 Skill（{}），已阻止覆盖",
            target_dir.display()
        );
    }

    let staging = make_staging_dir(target_root, &target_name)?;
    if let Err(err) = copy_dir_recursive_safe(source_dir, &staging) {
        let _ = fs::remove_dir_all(&staging);
        return Err(err);
    }
    if let Err(err) = fs::rename(&staging, &target_dir) {
        let _ = fs::remove_dir_all(&staging);
        return Err(err).with_context(|| format!("导入落盘失败: {}", target_dir.display()));
    }
    Ok(target_dir)
}

fn write_bundled_files_to_dir(def: &BundledSkillDef, dest_dir: &Path) -> Result<()> {
    for file in def.files {
        let rel = Path::new(file.rel_path);
        if rel.is_absolute()
            || rel
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            bail!("内置 Skill 包含非法相对路径: {}", file.rel_path);
        }
        let target = dest_dir.join(rel);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("创建子目录失败: {}", parent.display()))?;
        }
        let clean = file.content.strip_prefix('\u{feff}').unwrap_or(file.content);
        fs::write(&target, clean.as_bytes())
            .with_context(|| format!("写入文件失败: {}", target.display()))?;
    }
    Ok(())
}

fn create_skill_backup(
    skill_name: &str,
    source_dir: &Path,
    data_dir: &Path,
) -> Result<SkillBackupInfo> {
    let backups_root = data_dir.join("skill-backups");
    fs::create_dir_all(&backups_root)
        .with_context(|| format!("创建备份根目录失败: {}", backups_root.display()))?;
    let created_label = Local::now().format("%Y%m%d-%H%M%S-%3f").to_string();
    let backup_dir = backups_root.join(format!("{skill_name}-{created_label}"));
    fs::create_dir_all(&backup_dir)
        .with_context(|| format!("创建备份目录失败: {}", backup_dir.display()))?;
    if let Err(err) = copy_dir_recursive_safe(source_dir, &backup_dir) {
        let _ = fs::remove_dir_all(&backup_dir);
        return Err(err);
    }
    Ok(SkillBackupInfo {
        backup_dir,
        skill_name: skill_name.to_string(),
        created_label,
    })
}

fn copy_dir_recursive_safe(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir_all(dst).with_context(|| format!("创建目录失败: {}", dst.display()))?;
    for entry in fs::read_dir(src).with_context(|| format!("读取目录失败: {}", src.display()))? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        if file_type.is_symlink() {
            continue;
        }
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str == ".git" || name_str == "__pycache__" {
            continue;
        }
        let from = entry.path();
        let to = dst.join(&name);
        if file_type.is_dir() {
            copy_dir_recursive_safe(&from, &to)?;
        } else if file_type.is_file() {
            fs::copy(&from, &to)
                .with_context(|| format!("复制文件失败: {} -> {}", from.display(), to.display()))?;
        }
    }
    Ok(())
}

fn make_staging_dir(target_root: &Path, skill_name: &str) -> Result<PathBuf> {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let staging = target_root.join(format!(".tmp-skill-{skill_name}-{nanos}"));
    fs::create_dir_all(&staging)
        .with_context(|| format!("创建临时安装目录失败: {}", staging.display()))?;
    Ok(staging)
}

fn make_displaced_path(target_root: &Path, skill_name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    target_root.join(format!(".old-skill-{skill_name}-{nanos}"))
}

fn record_installed_skill(
    def: &BundledSkillDef,
    target_root: &Path,
    data_dir: &Path,
) -> Result<()> {
    let mut registry = load_installed_registry(data_dir);
    registry.set_record(
        target_root,
        InstalledSkillRecord {
            name: def.name.to_string(),
            version: def.version.to_string(),
            installed_hash: bundled_skill_fingerprint(def),
            installed_at: Local::now().to_rfc3339(),
        },
    );
    save_installed_registry(data_dir, &registry)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn install_all_missing_copies_multi_file_skills_without_bom_and_refuses_overwrite() {
        let root_tmp = TempDir::new().unwrap();
        let data_tmp = TempDir::new().unwrap();

        let installed = install_all_missing_bundled_skills(root_tmp.path(), data_tmp.path())
            .expect("batch install");
        assert_eq!(installed.len(), 6);
        assert!(
            root_tmp
                .path()
                .join("step-init/references/agy-steps-v1.md")
                .is_file()
        );

        let md_bytes = fs::read(root_tmp.path().join("step-init/SKILL.md")).unwrap();
        assert!(!md_bytes.starts_with(&[0xEF, 0xBB, 0xBF]));

        // 二次直接安装同名应被安全拒绝
        let err = install_bundled_skill("step-init", root_tmp.path(), data_tmp.path())
            .expect_err("should refuse overwrite");
        assert!(err.to_string().contains("查看 Diff 更新"));

        // 扫描应全部为 Ready
        let report = scan_skills_in_root(SkillScope::ProjectLocal, root_tmp.path(), data_tmp.path());
        assert_eq!(report.summary.ready_count, 6);
        assert_eq!(report.summary.missing_count, 0);
    }

    #[test]
    fn update_diff_preview_backup_and_byte_exact_rollback() {
        let root_tmp = TempDir::new().unwrap();
        let data_tmp = TempDir::new().unwrap();

        // 先放一个本地定制版的 step-work，外加一个附属脚本文件
        let work_dir = root_tmp.path().join("step-work");
        fs::create_dir_all(work_dir.join("scripts")).unwrap();
        let original_md = b"---\nname: step-work\ndescription: custom-v1\n---\n# my custom body\n";
        let original_script = b"print('keep me safe')\n";
        fs::write(work_dir.join("SKILL.md"), original_md).unwrap();
        fs::write(work_dir.join("scripts/local.py"), original_script).unwrap();

        // 1. 更新前生成 Diff 预览（必须标出本地已自定义，且覆盖 SKILL.md 修改与 local.py 移除）
        let preview = preview_skill_update_diffs("step-work", root_tmp.path(), data_tmp.path())
            .expect("preview diff");
        assert!(preview.local_is_customized);
        assert!(preview.total_additions > 0);
        assert!(preview.total_deletions > 0);
        assert!(preview.files.iter().any(|f| f.rel_path == "SKILL.md" && f.change_kind == SkillFileChangeKind::Modified));
        assert!(preview.files.iter().any(|f| f.rel_path == "scripts/local.py" && f.change_kind == SkillFileChangeKind::Removed));

        // 2. 确认更新 -> 自动备份旧版并写入新版
        let backup = update_skill_with_backup("step-work", root_tmp.path(), data_tmp.path())
            .expect("update with backup");
        assert!(backup.backup_dir.starts_with(data_tmp.path().join("skill-backups")));
        assert!(backup.backup_dir.join("scripts/local.py").is_file());
        assert!(!work_dir.join("scripts/local.py").exists());

        // 3. 一键回滚 -> 逐字节还原旧版与附属脚本
        rollback_skill_from_latest_backup("step-work", root_tmp.path(), data_tmp.path())
            .expect("rollback");
        assert_eq!(fs::read(work_dir.join("SKILL.md")).unwrap(), original_md);
        assert_eq!(
            fs::read(work_dir.join("scripts/local.py")).unwrap(),
            original_script
        );
    }

    #[test]
    fn custom_skill_creation_and_folder_import_validate_names_and_prevent_overwrite() {
        let root_tmp = TempDir::new().unwrap();

        // 非法名称必须全部拦截
        for bad in ["../escape", "BadCase", "a", "has space", "trailing-", "a/b"] {
            assert!(validate_skill_name(bad).is_err(), "expected invalid: {bad}");
        }

        // 创建合规自定义 Skill
        let md_path = create_custom_skill(
            "my-helper",
            "快速检查工程配置",
            "用户要求检查配置时",
            root_tmp.path(),
        )
        .expect("create custom skill");
        assert!(md_path.is_file());

        // 同名拦截
        assert!(
            create_custom_skill("my-helper", "重复", "", root_tmp.path()).is_err()
        );

        // 从外部目录导入（含子目录脚本）
        let import_src = TempDir::new().unwrap();
        let src_folder = import_src.path().join("team-linter");
        fs::create_dir_all(src_folder.join("scripts")).unwrap();
        fs::write(
            src_folder.join("SKILL.md"),
            "---\nname: team-linter\ndescription: 团队规范检查\n---\n# linter\n",
        )
        .unwrap();
        fs::write(src_folder.join("scripts/run.ps1"), "Write-Output 'ok'\n").unwrap();

        let imported = import_skill_from_folder(&src_folder, root_tmp.path(), None)
            .expect("import folder");
        assert!(imported.join("SKILL.md").is_file());
        assert!(imported.join("scripts/run.ps1").is_file());

        // 重复导入被拦截
        assert!(import_skill_from_folder(&src_folder, root_tmp.path(), None).is_err());

        // 缺少 SKILL.md 的目录被拦截
        let empty_src = TempDir::new().unwrap();
        assert!(import_skill_from_folder(empty_src.path(), root_tmp.path(), Some("empty-one")).is_err());
    }
}
