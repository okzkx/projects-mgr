//! 应用随附的六大核心工作流 Skill 标准清单与规范化 SHA-256 指纹计算。

use sha2::{Digest, Sha256};

/// 内置 Skill 包含的单个文件条目。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BundledSkillFile {
    /// 相对于 `<skill_name>/` 根目录的路径（统一使用正斜杠 `/`）。
    pub rel_path: &'static str,
    /// UTF-8 无 BOM 文件正文。
    pub content: &'static str,
}

/// 应用依赖的核心工作流 Skill 标准定义。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BundledSkillDef {
    pub name: &'static str,
    pub version: &'static str,
    pub summary_cn: &'static str,
    pub trigger_hint: &'static str,
    pub files: &'static [BundledSkillFile],
}

const STEP_INIT_SKILL_MD: &str = r#"---
name: step-init
description: 为尚未接入或历史格式不统一的仓库智能初始化/规范化 `<项目根>/.agents/steps`（schema: agy-steps/v1）。必须先盘点项目现有文档、Git 历史与具体源码实现，严禁套空壳模板或编造已完成结果，绝不静默删除历史旧文档。
compatibility: projects-mgr >= 0.1.0, agy-steps/v1
---

# step-init — 智能初始化与规范化 `.agents/steps`

## 核心红线（执行前必读）

1. **严禁套空壳模板**：必须先实盘阅读目标项目已有资料，再动笔写文档。
2. **先查证再立案**：
   - 检查项目根目录与文档目录（`README.md`、`CHANGELOG.md`、历史步骤目录如 `.agents/docs/开发步骤`、`docs/`、`TODO.md` 等）；
   - 检查 Git 分支结构、最近提交历史与标签，核实哪些功能已经真实落地、哪些做到一半；
   - 核对关键源码目录与入口文件，确认技术栈与实际模块现状。
3. **单一路径落地**：所有规范化后的路线图、步骤/段 README、施工计划、待修复清单与外置拓展需求，统一写入 `<项目根>/.agents/steps/`（遵循 `schema: agy-steps/v1`）。
4. **绝不编造已完成结果**：只把已经查到源码或提交依据的功能记为已完成；未核实或尚未动工的部分如实记为待开工或施工中。
5. **保留历史旧文档**：如项目中存在旧版步骤目录或历史文档，迁移或对齐后务必保留原文件供人工复核，严禁静默删除。
6. **全程大白话**：用普通人一眼能看懂的中文写清背景、计划、结果与边界，不堆砌术语墙。

## 标准产出结构

- `<项目根>/.agents/steps/学习目标实现步骤.md`（`kind: roadmap`）
- `<项目根>/.agents/steps/<N>-<步骤中文名>/README.md`（`kind: step`）
- `<项目根>/.agents/steps/<N>-<步骤中文名>/<N.M>-<分段中文名>/README.md`（`kind: segment`）
- `<项目根>/.agents/steps/待修复清单/待修复清单.md`（`kind: fixes`）
- `<项目根>/.agents/steps/外置拓展需求/外置拓展需求.md`（`kind: extensions`）
"#;

const STEP_INIT_SCHEMA_REF: &str = r#"# agy-steps/v1 字段速查（projects-mgr 严格单路径）

- 根目录唯一约定：`<项目根>/.agents/steps/`
- `schema`: 固定 `agy-steps/v1`
- `id`: 大步骤写整数（如 `id: 1`），分段写双引号字符串（如 `id: "1.1"`）
- `updated_at` / `next_segment`: 使用双引号字符串（如 `"2026-12-21"`、`"1.1"`）
- 小步骤 `N.M.K` 不单独建文件或子目录，记录在所属分段 README 的任务表与 Git 提交正文中。
"#;

const STEP_DESIGN_SKILL_MD: &str = r#"---
name: step-design
description: 步骤执行三步走第一步：按 agy-steps/v1 统一规范把新需求、增补段、新步骤或外置拓展转正拆解并纯文档立案登记到 `.agents/steps`，零代码改动、不提交不推送。
compatibility: projects-mgr >= 0.1.0, agy-steps/v1
---

# step-design — 步骤设计与立案登记

## 执行原则

1. **纯文档立案**：本流程只读写 `<项目根>/.agents/steps/` 下文档，不修改业务源码、不执行 Git 提交或推送。
2. **先读现状再续号**：读取 `学习目标实现步骤.md` 与对应大步骤目录，未指定编号时按已有最大号 `+1` 续号。
3. **两级文档粒度**：为大步骤 `N` 与分段 `N.M` 建立目录与 `README.md` + `施工计划：*.md`；小步骤 `N.M.K` 写在分段任务表与施工计划内，不建零散单文件。
4. **登记处联动**：如来源为外置拓展需求 `#编号`，同步更新外置拓展清单状态并双向引用。
5. **全程大白话**：写清「打算怎么做」「验收标准」「明确不碰什么」，确保接手人一眼看懂。
"#;

const STEP_WORK_SKILL_MD: &str = r#"---
name: step-work
description: 步骤执行三步走第二步：按 agy-steps/v1 两级分支规范（main -> step/<N> -> step/<N.M>）推进开发步骤施工，按小步骤 N.M.K 独立验收并单笔提交。
compatibility: projects-mgr >= 0.1.0, agy-steps/v1
---

# step-work — 开发步骤施工执行

## 执行流程

1. **核对分支与计划**：读取 `<项目根>/.agents/steps/` 对应步骤与分段施工计划，确保从 `main` 建 `step/<N>`，从 `step/<N>` 建 `step/<N.M>`。
2. **逐小步落地**：按 `N.M.1`、`N.M.2`、`N.M.3` 顺序最小化修改，每完成一个小步运行测试与静态检查确认全绿。
3. **单笔清晰提交**：提交信息采用 `type(N.M.K): 大白话摘要`，在正文中说明改了什么、验证了什么。
4. **完成后衔接收官**：分段全部小步验证通过后，进入 `/step-finish` 同步文档并 `--no-ff` 合回 `step/<N>`。
"#;

const STEP_FINISH_SKILL_MD: &str = r#"---
name: step-finish
description: 步骤执行三步走第三步：对分段 N.M 或大步骤 N 执行收官验收、大白话文档同步、保留分支历史的 --no-ff 合并与安全删除已合并分支。
compatibility: projects-mgr >= 0.1.0, agy-steps/v1
---

# step-finish — 步骤收官与两级合并

## 执行清单

1. **全量验收**：运行单元测试、集成测试与静态检查，确认工作区干净且零警告。
2. **文档收口**：用大白话更新分段 `README.md`、所属大步骤 `README.md` 与 `学习目标实现步骤.md`（结果、提交哈希、下一步默认启动点）。
3. **保留结构合回**：
   - 分段完成：`step/<N.M>` 通过 `git merge --no-ff` 合回 `step/<N>`；
   - 大步骤全段完成：`step/<N>` 通过 `git merge --no-ff` 合回 `main`。
4. **安全清理**：先确认 `git merge-base --is-ancestor` 成立且无占用 worktree，再使用 `git branch -d`（绝不用 `-D`）删除已合入分支。
"#;

const AUTO_COMMIT_SKILL_MD: &str = r#"---
name: auto-commit
description: 按功能与依赖顺序拆分当前工作区变更，精确暂存并逐笔生成规范中文 Git 提交（UTF-8 无 BOM），绝不混入临时文件或凭据。
compatibility: projects-mgr >= 0.1.0
---

# auto-commit — 分功能中文 Git 自动提交

## 执行规则

1. **先盘点变更**：运行 `git status` 与 `git diff`，排除任何密钥、临时日志或构建产物。
2. **按功能分组**：将相关改动拆分为逻辑清晰的若干提交单元，优先提交底层依赖，再提交上层界面与文档。
3. **精确暂存与中文说明**：只暂存当前分组涉及的文件，使用 UTF-8 无 BOM 提交信息写清动机、改动范围与验证结论。
4. **默认不自动推送**：除非用户明确要求，不在本地提交完成后擅自 `git push`。
"#;

const MERGE_CHAIN_SKILL_MD: &str = r#"---
name: merge-chain
description: 将当前开发分支整理并以灯笼状（--no-ff）合并回分叉基分支，保留清晰历史脉络，同时支持按指定截止提交做部分合入。
compatibility: projects-mgr >= 0.1.0
---

# merge-chain — 灯笼状规范合并工作流

## 执行规则

1. **保护工作区**：若工作区有未提交改动，先暂存并在合并完成后安全恢复。
2. **识别分叉基分支**：定位当前分支对应的目标基分支（如 `step/<N>` 或 `main`），避免合错分支。
3. **灯笼合并**：优先变基到目标基分支最新提交，再以 `git merge --no-ff` 形成清晰可追溯的合并节点；若指定截止提交则仅合入该节点之前链条。
4. **安全收尾**：验证祖先关系成立后才用 `git branch -d` 清理已完整合入的源分支。
"#;

static STEP_INIT_FILES: &[BundledSkillFile] = &[
    BundledSkillFile {
        rel_path: "SKILL.md",
        content: STEP_INIT_SKILL_MD,
    },
    BundledSkillFile {
        rel_path: "references/agy-steps-v1.md",
        content: STEP_INIT_SCHEMA_REF,
    },
];

static STEP_DESIGN_FILES: &[BundledSkillFile] = &[BundledSkillFile {
    rel_path: "SKILL.md",
    content: STEP_DESIGN_SKILL_MD,
}];

static STEP_WORK_FILES: &[BundledSkillFile] = &[BundledSkillFile {
    rel_path: "SKILL.md",
    content: STEP_WORK_SKILL_MD,
}];

static STEP_FINISH_FILES: &[BundledSkillFile] = &[BundledSkillFile {
    rel_path: "SKILL.md",
    content: STEP_FINISH_SKILL_MD,
}];

static AUTO_COMMIT_FILES: &[BundledSkillFile] = &[BundledSkillFile {
    rel_path: "SKILL.md",
    content: AUTO_COMMIT_SKILL_MD,
}];

static MERGE_CHAIN_FILES: &[BundledSkillFile] = &[BundledSkillFile {
    rel_path: "SKILL.md",
    content: MERGE_CHAIN_SKILL_MD,
}];

static BUNDLED_CORE_SKILLS: &[BundledSkillDef] = &[
    BundledSkillDef {
        name: "step-init",
        version: "1.0.0",
        summary_cn: "智能盘点项目现有文档、Git 历史与源码，初始化或规范化 .agents/steps",
        trigger_hint: "/step-init",
        files: STEP_INIT_FILES,
    },
    BundledSkillDef {
        name: "step-design",
        version: "1.0.0",
        summary_cn: "将新需求、增补段或外置拓展纯文档立案登记到 .agents/steps",
        trigger_hint: "/step-design",
        files: STEP_DESIGN_FILES,
    },
    BundledSkillDef {
        name: "step-work",
        version: "1.0.0",
        summary_cn: "按两级分支规范逐小步推进施工、独立验收并提交",
        trigger_hint: "/step-work",
        files: STEP_WORK_FILES,
    },
    BundledSkillDef {
        name: "step-finish",
        version: "1.0.0",
        summary_cn: "收官验收、大白话同步文档并以 --no-ff 合回上级分支",
        trigger_hint: "/step-finish",
        files: STEP_FINISH_FILES,
    },
    BundledSkillDef {
        name: "auto-commit",
        version: "1.0.0",
        summary_cn: "按功能顺序精准暂存并逐笔生成规范中文 Git 提交",
        trigger_hint: "/auto-commit",
        files: AUTO_COMMIT_FILES,
    },
    BundledSkillDef {
        name: "merge-chain",
        version: "1.0.0",
        summary_cn: "将当前分支以灯笼状（--no-ff）规范合回分叉基分支",
        trigger_hint: "/merge-chain",
        files: MERGE_CHAIN_FILES,
    },
];

/// 返回应用依赖的 6 个核心工作流 Skill 清单。
pub fn bundled_core_skills() -> &'static [BundledSkillDef] {
    BUNDLED_CORE_SKILLS
}

/// 按英文名称查找内置核心 Skill。
pub fn find_bundled_skill(name: &str) -> Option<&'static BundledSkillDef> {
    BUNDLED_CORE_SKILLS
        .iter()
        .find(|item| item.name.eq_ignore_ascii_case(name.trim()))
}

/// 去除 UTF-8 BOM 并统一换行为 `\n`，用于跨平台稳定计算指纹。
pub fn normalize_line_endings(text: &str) -> String {
    let stripped = text.strip_prefix('\u{feff}').unwrap_or(text);
    stripped.replace("\r\n", "\n").replace('\r', "\n")
}

/// 对 `(相对路径, 原始字节)` 列表按路径排序并计算规范化 SHA-256 指纹。
///
/// 对可解码为 UTF-8 的文本文件统一归一化换行符，避免 Windows CRLF 与 LF 造成误判。
pub fn compute_files_sha256(files: &[(String, Vec<u8>)]) -> String {
    let mut sorted: Vec<(String, &[u8])> = files
        .iter()
        .map(|(path, bytes)| (path.replace('\\', "/"), bytes.as_slice()))
        .collect();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));

    let mut hasher = Sha256::new();
    for (rel_path, bytes) in sorted {
        hasher.update(rel_path.as_bytes());
        hasher.update(b"\0");
        if let Ok(text) = std::str::from_utf8(bytes) {
            let normalized = normalize_line_endings(text);
            hasher.update(normalized.as_bytes());
        } else {
            hasher.update(bytes);
        }
        hasher.update(b"\n---\n");
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut hex, "{byte:02x}");
    }
    hex
}

/// 计算某个内置核心 Skill 的标准内容指纹。
pub fn bundled_skill_fingerprint(def: &BundledSkillDef) -> String {
    let entries: Vec<(String, Vec<u8>)> = def
        .files
        .iter()
        .map(|file| (file.rel_path.to_string(), file.content.as_bytes().to_vec()))
        .collect();
    compute_files_sha256(&entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_catalog_contains_six_core_skills_with_step_init_guardrails() {
        let skills = bundled_core_skills();
        assert_eq!(skills.len(), 6);
        let step_init = find_bundled_skill("step-init").expect("should have step-init");
        let md = step_init
            .files
            .iter()
            .find(|f| f.rel_path == "SKILL.md")
            .expect("step-init SKILL.md");
        assert!(md.content.contains("严禁套空壳模板"));
        assert!(md.content.contains("保留历史旧文档"));
        assert!(md.content.contains(".agents/steps"));
        assert!(step_init.files.len() >= 2);
    }

    #[test]
    fn fingerprint_ignores_crlf_and_bom_differences() {
        let a = compute_files_sha256(&[("SKILL.md".to_string(), b"line1\nline2\n".to_vec())]);
        let b = compute_files_sha256(&[(
            "SKILL.md".to_string(),
            "\u{feff}line1\r\nline2\r\n".as_bytes().to_vec(),
        )]);
        assert_eq!(a, b);
    }
}
