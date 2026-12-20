//! 两层 `.agents/skills` 只读扫描检测引擎、容错 Frontmatter 解析与安装指纹登记表。

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::skills::bundled::{
    bundled_core_skills, bundled_skill_fingerprint, compute_files_sha256, find_bundled_skill,
    normalize_line_endings,
};

/// Skill 作用域：用户全局目录或当前项目目录。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillScope {
    UserGlobal,
    ProjectLocal,
}

impl SkillScope {
    pub fn label(self) -> &'static str {
        match self {
            Self::UserGlobal => "用户全局 ~/.agents/skills",
            Self::ProjectLocal => "当前项目 .agents/skills",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::UserGlobal => "用户全局",
            Self::ProjectLocal => "当前项目",
        }
    }
}

/// 核心工作流 Skill 的四类状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CoreSkillStatus {
    /// 与内置标准版本一致，已可直接调用。
    Ready,
    /// 目标作用域下尚未安装或缺少 `SKILL.md`。
    Missing,
    /// 本机版本来自应用早先安装的标准版且未被手工修改，可安全升级到新版。
    Updatable,
    /// 本机已存在该 Skill 但内容与内置标准版不同（用户手工定制或来自外部源）。
    LocallyCustomized,
}

impl CoreSkillStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Ready => "已就绪",
            Self::Missing => "缺失",
            Self::Updatable => "可更新",
            Self::LocallyCustomized => "本地已自定义",
        }
    }

    /// 是否已具备可被 CLI 触发的基本条件（非缺失即可执行）。
    pub fn is_available(self) -> bool {
        !matches!(self, Self::Missing)
    }
}

/// 容错解析出的 `SKILL.md` Frontmatter 摘要。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SkillFrontmatterMeta {
    pub name: Option<String>,
    pub description: Option<String>,
    pub compatibility: Option<String>,
    pub parse_warning: Option<String>,
}

/// 记录由本应用安装/更新过的标准 Skill 指纹，用于后续区分「可更新」与「本地已自定义」。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledSkillRecord {
    pub name: String,
    pub version: String,
    pub installed_hash: String,
    pub installed_at: String,
}

/// 落盘在 `<data_dir>/installed_skills.json` 的安装指纹注册表（绝不写入项目仓库）。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledSkillsRegistry {
    #[serde(default)]
    pub scopes: BTreeMap<String, BTreeMap<String, InstalledSkillRecord>>,
}

impl InstalledSkillsRegistry {
    pub fn scope_key(root_dir: &Path) -> String {
        root_dir
            .to_string_lossy()
            .replace('\\', "/")
            .trim_end_matches('/')
            .to_ascii_lowercase()
    }

    pub fn get_record(&self, root_dir: &Path, skill_name: &str) -> Option<&InstalledSkillRecord> {
        let key = Self::scope_key(root_dir);
        self.scopes
            .get(&key)
            .and_then(|map| map.get(&skill_name.to_ascii_lowercase()))
    }

    pub fn set_record(&mut self, root_dir: &Path, record: InstalledSkillRecord) {
        let key = Self::scope_key(root_dir);
        let name_key = record.name.to_ascii_lowercase();
        self.scopes.entry(key).or_default().insert(name_key, record);
    }
}

/// 单个核心工作流 Skill 的检测条目。
#[derive(Debug, Clone)]
pub struct CoreSkillEntry {
    pub name: String,
    pub bundled_version: String,
    pub summary_cn: String,
    pub trigger_hint: String,
    pub status: CoreSkillStatus,
    pub skill_dir: PathBuf,
    pub skill_md_path: PathBuf,
    pub local_hash: Option<String>,
    pub bundled_hash: String,
    pub installed_version: Option<String>,
    pub local_files: Vec<String>,
    pub frontmatter: Option<SkillFrontmatterMeta>,
}

/// 用户目录下其他非内置自定义 Skill 条目。
#[derive(Debug, Clone)]
pub struct CustomSkillEntry {
    pub name: String,
    pub description: String,
    pub skill_dir: PathBuf,
    pub skill_md_path: PathBuf,
    pub files: Vec<String>,
    pub parse_warning: Option<String>,
}

/// 扫描计数摘要。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SkillsScanSummary {
    pub ready_count: usize,
    pub missing_count: usize,
    pub updatable_count: usize,
    pub customized_count: usize,
    pub custom_count: usize,
}

/// 单个作用域的完整扫描报告。
#[derive(Debug, Clone)]
pub struct SkillsScanReport {
    pub scope: SkillScope,
    pub root_dir: PathBuf,
    pub root_exists: bool,
    pub core_skills: Vec<CoreSkillEntry>,
    pub custom_skills: Vec<CustomSkillEntry>,
    pub summary: SkillsScanSummary,
}

/// 工作流触发前对单个核心 Skill 的体检结果（同时检查项目级与用户全局两层）。
#[derive(Debug, Clone)]
pub struct SkillPreflightResult {
    pub skill_name: String,
    pub summary_cn: String,
    pub trigger_hint: String,
    pub available: bool,
    pub found_scope: Option<SkillScope>,
    pub user_status: Option<CoreSkillStatus>,
    pub project_status: Option<CoreSkillStatus>,
    pub recommended_scope: SkillScope,
}

/// 解析目标作用域的 `.agents/skills` 目录绝对路径（只计算路径，不创建目录）。
pub fn resolve_skills_root(scope: SkillScope, project_root: Option<&Path>) -> Option<PathBuf> {
    match scope {
        SkillScope::UserGlobal => resolve_user_home_dir().map(|home| home.join(".agents").join("skills")),
        SkillScope::ProjectLocal => {
            project_root.map(|root| root.join(".agents").join("skills"))
        }
    }
}

fn resolve_user_home_dir() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .filter(|path| !path.as_os_str().is_empty())
}

pub fn installed_registry_path(data_dir: &Path) -> PathBuf {
    data_dir.join("installed_skills.json")
}

/// 只读加载安装指纹注册表；文件缺失或损坏时返回空表。
pub fn load_installed_registry(data_dir: &Path) -> InstalledSkillsRegistry {
    let path = installed_registry_path(data_dir);
    let Ok(raw) = fs::read_to_string(path) else {
        return InstalledSkillsRegistry::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

/// 原子保存安装指纹注册表到 `<data_dir>/installed_skills.json`。
pub fn save_installed_registry(data_dir: &Path, registry: &InstalledSkillsRegistry) -> Result<()> {
    fs::create_dir_all(data_dir).with_context(|| format!("创建数据目录失败: {}", data_dir.display()))?;
    let target = installed_registry_path(data_dir);
    let tmp = data_dir.join("installed_skills.json.tmp");
    let json = serde_json::to_string_pretty(registry).context("序列化已安装 Skill 记录失败")?;
    fs::write(&tmp, json.as_bytes()).with_context(|| format!("写入临时文件失败: {}", tmp.display()))?;
    if target.exists() {
        let _ = fs::remove_file(&target);
    }
    fs::rename(&tmp, &target).with_context(|| format!("替换已安装 Skill 记录失败: {}", target.display()))?;
    Ok(())
}

/// 容错解析 `SKILL.md` 的 YAML Frontmatter，单个坏文件绝不导致整批中断。
pub fn parse_skill_frontmatter(raw: &str) -> SkillFrontmatterMeta {
    let normalized = normalize_line_endings(raw);
    let mut lines = normalized.lines();
    let Some(first_line) = lines.next() else {
        return SkillFrontmatterMeta {
            parse_warning: Some("SKILL.md 内容为空".to_string()),
            ..Default::default()
        };
    };
    if first_line.trim() != "---" {
        return SkillFrontmatterMeta {
            parse_warning: Some("缺少开头的 YAML Frontmatter（---）".to_string()),
            ..Default::default()
        };
    }

    let mut yaml_lines = Vec::new();
    let mut closed = false;
    for line in lines {
        if line.trim() == "---" {
            closed = true;
            break;
        }
        yaml_lines.push(line);
    }

    if !closed {
        return SkillFrontmatterMeta {
            parse_warning: Some("YAML Frontmatter 未正常闭合（缺少结束 ---）".to_string()),
            ..Default::default()
        };
    }

    let mut meta = SkillFrontmatterMeta::default();
    let mut bad_lines = 0usize;
    let mut i = 0usize;
    while i < yaml_lines.len() {
        let line = yaml_lines[i];
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            i += 1;
            continue;
        }
        // 跳过缩进子项（非顶层键）
        if line.starts_with(' ') || line.starts_with('\t') {
            i += 1;
            continue;
        }
        let Some((k, raw_v)) = line.split_once(':') else {
            bad_lines += 1;
            i += 1;
            continue;
        };
        let key = k.trim();
        let val_trimmed = raw_v.trim();
        let value = if val_trimmed == "|" || val_trimmed == ">" || val_trimmed == "|-" || val_trimmed == ">-" {
            let mut block = Vec::new();
            i += 1;
            while i < yaml_lines.len() {
                let next = yaml_lines[i];
                if next.starts_with(' ') || next.starts_with('\t') || next.trim().is_empty() {
                    if !next.trim().is_empty() {
                        block.push(next.trim());
                    }
                    i += 1;
                } else {
                    break;
                }
            }
            block.join(" ")
        } else {
            if (val_trimmed.starts_with('[') && !val_trimmed.ends_with(']'))
                || (val_trimmed.starts_with('"') && !val_trimmed.ends_with('"') && val_trimmed.len() > 1)
            {
                bad_lines += 1;
            }
            i += 1;
            val_trimmed
                .trim_matches('"')
                .trim_matches('\'')
                .trim()
                .to_string()
        };

        if !value.is_empty() {
            match key {
                "name" if meta.name.is_none() => meta.name = Some(value),
                "description" if meta.description.is_none() => meta.description = Some(value),
                "compatibility" if meta.compatibility.is_none() => meta.compatibility = Some(value),
                _ => {}
            }
        }
    }

    if bad_lines > 0 {
        meta.parse_warning = Some("Frontmatter 存在格式瑕疵，已采用容错读取".to_string());
    } else if meta.name.is_none() && meta.description.is_none() {
        meta.parse_warning = Some("Frontmatter 缺少 name 或 description 字段".to_string());
    }
    meta
}

/// 递归列出 Skill 目录下的所有相对文件路径（排序、正斜杠、跳过 `.git` 等噪声）。
pub fn collect_skill_dir_files(skill_dir: &Path) -> Vec<String> {
    let mut files = Vec::new();
    collect_recursive(skill_dir, skill_dir, &mut files);
    files.sort();
    files
}

fn collect_recursive(root: &Path, current: &Path, out: &mut Vec<String>) {
    let Ok(read_dir) = fs::read_dir(current) else {
        return;
    };
    for entry in read_dir.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str == ".git" || name_str == "__pycache__" || name_str == ".DS_Store" {
            continue;
        }
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            collect_recursive(root, &path, out);
        } else if file_type.is_file()
            && let Ok(rel) = path.strip_prefix(root)
        {
            out.push(rel.to_string_lossy().replace('\\', "/"));
        }
    }
}

/// 计算本地 Skill 整个目录的规范化 SHA-256 指纹与文件清单。
pub fn compute_dir_fingerprint(skill_dir: &Path) -> Option<(String, Vec<String>)> {
    if !skill_dir.is_dir() {
        return None;
    }
    let rel_paths = collect_skill_dir_files(skill_dir);
    if rel_paths.is_empty() {
        return None;
    }
    let mut items = Vec::with_capacity(rel_paths.len());
    for rel in &rel_paths {
        let abs = skill_dir.join(rel);
        let bytes = fs::read(&abs).ok()?;
        items.push((rel.clone(), bytes));
    }
    Some((compute_files_sha256(&items), rel_paths))
}

/// 只读扫描指定 `.agents/skills` 目录，输出 6 个核心工作流 Skill 与其余自定义 Skill 的状态报告。
pub fn scan_skills_in_root(
    scope: SkillScope,
    root_dir: &Path,
    data_dir: &Path,
) -> SkillsScanReport {
    let registry = load_installed_registry(data_dir);
    let root_exists = root_dir.is_dir();

    let mut core_names = HashSet::new();
    let mut core_skills = Vec::new();
    let mut summary = SkillsScanSummary::default();

    for def in bundled_core_skills() {
        core_names.insert(def.name.to_ascii_lowercase());
        let skill_dir = root_dir.join(def.name);
        let skill_md_path = skill_dir.join("SKILL.md");
        let bundled_hash = bundled_skill_fingerprint(def);
        let installed_rec = registry.get_record(root_dir, def.name);

        let (status, local_hash, local_files, frontmatter) = if !skill_md_path.is_file() {
            (CoreSkillStatus::Missing, None, Vec::new(), None)
        } else {
            let meta = fs::read_to_string(&skill_md_path)
                .ok()
                .map(|raw| parse_skill_frontmatter(&raw));
            let (hash_opt, files) = match compute_dir_fingerprint(&skill_dir) {
                Some((h, f)) => (Some(h), f),
                None => (None, Vec::new()),
            };

            let status = match hash_opt.as_deref() {
                Some(h) if h == bundled_hash => CoreSkillStatus::Ready,
                Some(h) => {
                    if let Some(rec) = installed_rec {
                        if rec.installed_hash == h {
                            // 本地文件与之前由应用安装的版本完全一致，而内置新版已升级 -> 可安全更新
                            CoreSkillStatus::Updatable
                        } else {
                            CoreSkillStatus::LocallyCustomized
                        }
                    } else {
                        CoreSkillStatus::LocallyCustomized
                    }
                }
                None => CoreSkillStatus::Missing,
            };
            (status, hash_opt, files, meta)
        };

        match status {
            CoreSkillStatus::Ready => summary.ready_count += 1,
            CoreSkillStatus::Missing => summary.missing_count += 1,
            CoreSkillStatus::Updatable => summary.updatable_count += 1,
            CoreSkillStatus::LocallyCustomized => summary.customized_count += 1,
        }

        core_skills.push(CoreSkillEntry {
            name: def.name.to_string(),
            bundled_version: def.version.to_string(),
            summary_cn: def.summary_cn.to_string(),
            trigger_hint: def.trigger_hint.to_string(),
            status,
            skill_dir,
            skill_md_path,
            local_hash,
            bundled_hash,
            installed_version: installed_rec.map(|r| r.version.clone()),
            local_files,
            frontmatter,
        });
    }

    // 汇总其他非内置自定义 Skill（同样保持只读与容错）。
    let mut custom_skills = Vec::new();
    if root_exists
        && let Ok(entries) = fs::read_dir(root_dir)
    {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let dir_name = entry.file_name().to_string_lossy().to_string();
            if dir_name.starts_with('.') || core_names.contains(&dir_name.to_ascii_lowercase()) {
                continue;
            }
            let skill_md_path = path.join("SKILL.md");
            if !skill_md_path.is_file() {
                continue;
            }
            let files = collect_skill_dir_files(&path);
            let meta = fs::read_to_string(&skill_md_path)
                .ok()
                .map(|raw| parse_skill_frontmatter(&raw))
                .unwrap_or_default();
            let description = meta
                .description
                .unwrap_or_else(|| "用户自定义 Skill（未在 Frontmatter 中填写简介）".to_string());
            custom_skills.push(CustomSkillEntry {
                name: dir_name,
                description,
                skill_dir: path,
                skill_md_path,
                files,
                parse_warning: meta.parse_warning,
            });
        }
    }
    custom_skills.sort_by_key(|a| a.name.to_ascii_lowercase());
    summary.custom_count = custom_skills.len();

    SkillsScanReport {
        scope,
        root_dir: root_dir.to_path_buf(),
        root_exists,
        core_skills,
        custom_skills,
        summary,
    }
}

/// 体检某个工作流 Skill 在项目级与用户全局两层是否至少有一处已就绪。
pub fn check_skill_availability(
    skill_name: &str,
    data_dir: &Path,
    project_root: Option<&Path>,
) -> SkillPreflightResult {
    let def = find_bundled_skill(skill_name);
    let summary_cn = def
        .map(|d| d.summary_cn.to_string())
        .unwrap_or_else(|| format!("工作流技能 `{skill_name}`"));
    let trigger_hint = def
        .map(|d| d.trigger_hint.to_string())
        .unwrap_or_else(|| format!("/{skill_name}"));

    let project_status = resolve_skills_root(SkillScope::ProjectLocal, project_root).map(|root| {
        let report = scan_skills_in_root(SkillScope::ProjectLocal, &root, data_dir);
        report
            .core_skills
            .iter()
            .find(|item| item.name.eq_ignore_ascii_case(skill_name))
            .map(|item| item.status)
            .unwrap_or(CoreSkillStatus::Missing)
    });

    let user_status = resolve_skills_root(SkillScope::UserGlobal, None).map(|root| {
        let report = scan_skills_in_root(SkillScope::UserGlobal, &root, data_dir);
        report
            .core_skills
            .iter()
            .find(|item| item.name.eq_ignore_ascii_case(skill_name))
            .map(|item| item.status)
            .unwrap_or(CoreSkillStatus::Missing)
    });

    let found_scope = if project_status.is_some_and(CoreSkillStatus::is_available) {
        Some(SkillScope::ProjectLocal)
    } else if user_status.is_some_and(CoreSkillStatus::is_available) {
        Some(SkillScope::UserGlobal)
    } else {
        None
    };

    SkillPreflightResult {
        skill_name: skill_name.to_string(),
        summary_cn,
        trigger_hint,
        available: found_scope.is_some(),
        found_scope,
        user_status,
        project_status,
        recommended_scope: SkillScope::UserGlobal,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn write_bundled(root: &Path, name: &str) {
        let def = find_bundled_skill(name).expect("bundled skill");
        let dir = root.join(name);
        for file in def.files {
            let target = dir.join(file.rel_path);
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).unwrap();
            }
            fs::write(&target, file.content).unwrap();
        }
    }

    #[test]
    fn scanner_classifies_all_five_sample_categories_accurately() {
        let skills_tmp = TempDir::new().unwrap();
        let data_tmp = TempDir::new().unwrap();
        let root = skills_tmp.path();

        // 1. step-init: 完全一致（含子目录 references/agy-steps-v1.md） -> Ready
        write_bundled(root, "step-init");

        // 2. step-design: 旧版本可更新（记录了上次安装哈希，且本地未被手工改动） -> Updatable
        let design_dir = root.join("step-design");
        fs::create_dir_all(&design_dir).unwrap();
        fs::write(
            design_dir.join("SKILL.md"),
            "---\nname: step-design\ndescription: 旧版立案\n---\n# old\n",
        )
        .unwrap();
        let (old_hash, _) = compute_dir_fingerprint(&design_dir).unwrap();
        let mut reg = InstalledSkillsRegistry::default();
        reg.set_record(
            root,
            InstalledSkillRecord {
                name: "step-design".to_string(),
                version: "0.9.0".to_string(),
                installed_hash: old_hash,
                installed_at: "2026-01-01T00:00:00Z".to_string(),
            },
        );
        save_installed_registry(data_tmp.path(), &reg).unwrap();

        // 3. step-work: 本地手工改过内容（含额外附属脚本） -> LocallyCustomized
        let work_dir = root.join("step-work");
        fs::create_dir_all(work_dir.join("scripts")).unwrap();
        fs::write(
            work_dir.join("SKILL.md"),
            "---\nname: step-work\ndescription: 我的定制版\n---\n# custom\n",
        )
        .unwrap();
        fs::write(work_dir.join("scripts/helper.py"), "print('hi')\n").unwrap();

        // 4. step-finish / auto-commit / merge-chain: 完全缺失 -> Missing

        // 5. 包含坏 Frontmatter 的非内置自定义 Skill -> 容错保留且不中断扫描
        let broken_dir = root.join("my-broken-skill");
        fs::create_dir_all(&broken_dir).unwrap();
        fs::write(
            broken_dir.join("SKILL.md"),
            "---\nname: my-broken-skill\ndescription: [unclosed: yaml\n# 忘记闭合",
        )
        .unwrap();

        let report = scan_skills_in_root(SkillScope::ProjectLocal, root, data_tmp.path());
        assert!(report.root_exists);

        let status_of = |name: &str| {
            report
                .core_skills
                .iter()
                .find(|s| s.name == name)
                .unwrap()
                .status
        };

        assert_eq!(status_of("step-init"), CoreSkillStatus::Ready);
        assert_eq!(status_of("step-design"), CoreSkillStatus::Updatable);
        assert_eq!(status_of("step-work"), CoreSkillStatus::LocallyCustomized);
        assert_eq!(status_of("step-finish"), CoreSkillStatus::Missing);
        assert_eq!(status_of("auto-commit"), CoreSkillStatus::Missing);
        assert_eq!(status_of("merge-chain"), CoreSkillStatus::Missing);

        // 确认识别出附属脚本文件
        let init_entry = report.core_skills.iter().find(|s| s.name == "step-init").unwrap();
        assert!(init_entry
            .local_files
            .contains(&"references/agy-steps-v1.md".to_string()));
        let work_entry = report.core_skills.iter().find(|s| s.name == "step-work").unwrap();
        assert!(work_entry
            .local_files
            .contains(&"scripts/helper.py".to_string()));

        // 确认自定义坏 Frontmatter 样本不崩溃并给出温和告警
        assert_eq!(report.custom_skills.len(), 1);
        assert_eq!(report.custom_skills[0].name, "my-broken-skill");
        assert!(report.custom_skills[0].parse_warning.is_some());

        // 汇总计数准确
        assert_eq!(report.summary.ready_count, 1);
        assert_eq!(report.summary.updatable_count, 1);
        assert_eq!(report.summary.customized_count, 1);
        assert_eq!(report.summary.missing_count, 3);
        assert_eq!(report.summary.custom_count, 1);
    }
}
