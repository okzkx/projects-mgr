---
schema: agy-steps/v1
kind: segment
id: "11.1"
step: 11
title: Rust步骤引擎数据补齐与内联分段修复
status: completed
status_label: 已收官
summary: 修复轻量步骤探测漏计内联 segments[] 并补齐侧栏当前步/下一段标题、Frontmatter 跨目录文档、内联段 plan_doc、updated_at、result_summary 与提交正文 body 透传
---

# 11.1 Rust步骤引擎数据补齐与内联分段修复

> 状态：**✅ 已收官**（2026-12-21 已验收）｜ 上级：[步骤 11：深度1比1移植agy-steps前端组件样式与渲染缺陷根治](../README.md)

## 计划

把 Rust 引擎侧缺失的数据字段与内联分段解析一次性补齐，为 `11.2` 左侧高密度边栏与 `11.3` 右侧 `agy-steps` 1:1 详情页提供完整数据底座；本段暂不改写前端页面组件。

- **打算怎么做**：
  - 在 `StepsSummary` 与 `probe_steps_summary` 中补齐内联 `segments[]` 统计以及 `in_progress_steps`、`in_progress_segments`、`current_step_title`、`next_segment_title`，消除侧栏与路线图分段数不一致的问题。
  - 在 `src/steps/{model,parser}.rs` 与 `src/service/steps.rs` 补齐步骤 `updated_at`、Frontmatter `docs.{plans,designs,research,reports}` 及 `research_docs` 安全路径解析、内联段 `plan_doc`、分段 `result_summary` 与小步提交正文 `body` 透传，并同步 TS DTO 类型。
  - 更新自举计数单测（11 步 / 34 段 / 100 小步）并跑通 Clippy 零警告与全仓 Rust 测试。
- **明确不碰什么**：不放宽 `.agents/steps` 严格单路径规则；不改动前端布局组件。

## 结果

已于 2026-12-21 收官验收，纯 Rust 步骤引擎数据与轻量探测缺口全部补齐：

- **轻量探测修复与侧栏摘要补齐（`11.1.1`）**：在 `StepsSummary` 增补 `in_progress_steps`、`in_progress_segments`、`current_step_title`、`next_segment_title` 并同步 `workspace.ts`；修复 `probe_steps_summary` 在步骤目录尚无 `N.M-*` 子目录时漏计内联 `segments[]` 的缺陷，使侧栏分段总数与路线图严格一致。
- **全量解析与 DTO 补齐（`11.1.2`）**：在 `model.rs`/`parser.rs`/`service/steps.rs` 补齐 `StepNode.updated_at`、Frontmatter `docs.{plans,designs,research,reports}` 及 `research_docs` 安全路径解析（经 `assert_inside_root` 防越界）、内联段 `plan_doc`、`result_summary` 与提交正文 `body` 透传，并同步 `steps.ts`。
- **自举回归全绿（`11.1.3`）**：更新自举断言至 11 大步 / 34 分段 / 100 小步，全仓 Clippy 零警告、122 项单测与集成测试全绿通过。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
|---|---|---|---|
| 11.1.1 | 扩展 `StepsSummary` 并修复 `probe_steps_summary` 统计内联 `segments[]` 与当前步/下一段标题摘要，同步 `workspace.ts` 与单测 | 已完成并全绿通过 | 提交 `67018dd` |
| 11.1.2 | 补齐 `parser.rs` / `service/steps.rs` 的 Frontmatter 跨目录文档、内联段 `plan_doc`、`updated_at`、`result_summary` 与提交正文 `body` 透传 | 已完成并全绿通过 | 提交 `c31f09a` |
| 11.1.3 | 更新自举测试计数（11 步 / 34 段 / 100 小步）并通过全仓 Clippy 零警告与 Rust 回归测试 | 已完成并全绿通过 | 提交 `a6b7949`（122 项全绿） |

## 详细材料

- [施工计划：Rust步骤引擎数据补齐与内联分段修复](施工计划：Rust步骤引擎数据补齐与内联分段修复.md)
- [步骤 11 总纲施工计划](../施工计划：深度1比1移植agy-steps前端组件样式与渲染缺陷根治.md)
