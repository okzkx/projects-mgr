---
schema: agy-steps/v1
kind: segment
id: "6.2"
step: 6
title: 用户Agents技能检测添加与安全更新
status: planned
status_label: 待开工
summary: 实现用户全局与项目级 .agents/skills 扫描检测、内置核心工作流 Skill 一键添加与新建导入、更新前逐行 Diff 预览与自动备份回滚，以及米黄色技能管理中心面板
---

# 6.2 用户Agents技能检测添加与安全更新

> 状态：**⬜ 待开工（2026-12-21 已立案）** ｜ 上级：[步骤 6：大模型CLI与API调度及AI协同](../README.md)

## 计划

让 `projects-mgr` 原生具备对用户全局 `.agents/skills`（如 `%USERPROFILE%\.agents\skills`）和当前项目 `.agents/skills` 中所需核心 Skill（如 `step-init`、`step-design`、`step-work`、`step-finish`、`auto-commit`、`merge-chain` 等）的检测、添加与安全更新能力，并在更新前展示逐行 Diff 与自动备份旧版以保护用户本地定制，为 `6.3` 一键驱动步骤初始化与施工、Git AI 工作流做好前置保障；本段绝不静默覆盖用户已修改的 Skill。

- **打算怎么做**：
  - 实现两层作用域（用户全局与当前项目）的 `.agents/skills` 扫描检测引擎，内置本应用依赖的核心工作流 Skill 标准清单与目录内容指纹，精准识别「已就绪 / 缺失 / 可更新 / 本地已自定义」并列出用户其余自有 Skill。
  - 实现安全安装添加与预览更新引擎：支持一键补齐缺失核心 Skill、更新前逐行 Diff 预览（复用 `3.1` Diff 组件）并自动备份旧版支持一键回滚，同时支持新建自定义 Skill 骨架或从本地目录导入添加。
  - 落地米黄色「`.agents` 技能管理中心」设置面板（支持点开跳文件专题编辑 `SKILL.md`）以及供 `6.3` 调用的前置体检弹窗接口，并在临时隔离目录跑通全套单测。
- **明确不碰什么**：绝不未经逐行 Diff 确认覆盖已有 Skill；不从不受信任的外部网址静默拉取可执行脚本；测试绝不修改本机真实 `%USERPROFILE%\.agents`。

## 结果

尚未开工（2026-12-21 已立案）。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
|---|---|---|---|
| 6.2.1 | 实现用户全局 `.agents/skills`（如 `%USERPROFILE%\.agents\skills`）与当前项目 `.agents/skills` 扫描检测引擎及内置核心工作流 Skill 清单（涵盖 `step-init`、`step-design`、`step-work`、`step-finish`、`auto-commit`、`merge-chain` 及附属脚本/配置，基于规范版本与内容指纹识别「已就绪 / 缺失 / 可更新 / 本地已自定义」） | 尚未开工 | 见提交 |
| 6.2.2 | 实现安全安装添加与预览更新引擎：支持一键补齐缺失的核心 Skill、更新前逐行 Diff 预览（复用步骤 3 Diff 组件）与自动备份旧版到 `%LOCALAPPDATA%\projects-mgr\skill-backups\` 防止覆盖本地定制（支持一键回滚），并支持新建自定义 Skill 骨架或从本地目录导入添加到用户/项目 `.agents/skills` | 尚未开工 | 见提交 |
| 6.2.3 | 落地米黄色「`.agents` 技能管理中心」面板与一键跳转文件专题编辑 `SKILL.md`，提供给 `6.3` 的前置体检弹窗接口，并在临时隔离目录跑通检测/添加/Diff 更新/备份回滚全套单测（绝不污染真实用户 `.agents` 目录） | 尚未开工 | 见提交 |

## 详细材料

- [施工计划：用户Agents技能检测添加与安全更新](施工计划：用户Agents技能检测添加与安全更新.md)
- [步骤 6 总纲施工计划](../施工计划：大模型CLI与API调度及AI协同.md)
