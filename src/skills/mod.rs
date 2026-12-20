//! `.agents/skills` 两层技能管理引擎（内置核心清单、只读扫描检测与安全安装更新）。

pub mod bundled;
pub mod manager;
pub mod scanner;

pub use bundled::{
    BundledSkillDef, BundledSkillFile, bundled_core_skills, bundled_skill_fingerprint,
    compute_files_sha256, find_bundled_skill, normalize_line_endings,
};
pub use manager::{
    SkillBackupInfo, SkillFileChangeKind, SkillUpdateFileDiff, SkillUpdatePreview,
    create_custom_skill, find_latest_backup, import_skill_from_folder,
    install_all_missing_bundled_skills, install_bundled_skill, preview_skill_update_diffs,
    rollback_skill_from_latest_backup, update_skill_with_backup, validate_skill_name,
};
pub use scanner::{
    CoreSkillEntry, CoreSkillStatus, CustomSkillEntry, InstalledSkillRecord,
    InstalledSkillsRegistry, SkillFrontmatterMeta, SkillPreflightResult, SkillScope,
    SkillsScanReport, SkillsScanSummary, check_skill_availability, collect_skill_dir_files,
    compute_dir_fingerprint, load_installed_registry, parse_skill_frontmatter,
    resolve_skills_root, save_installed_registry, scan_skills_in_root,
};
