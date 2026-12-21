---
schema: agy-steps/v1
kind: segment
id: "13.1"
step: 13
title: 最新Git提交时间探测与可持久化项目排序
status: completed
status_label: 收官
summary: 在纯 Rust 轻量探测中补齐 HEAD 最新提交时间戳，新增 LatestGitCommit 排序并持久化进 ui_state.json，同步接入左侧监控栏与全部项目总览排序体验
---

# 13.1 最新 Git 提交时间探测与可持久化项目排序

> 状态：**✅ 收官**（2026-12-21）｜ 上级：[步骤 13：项目最新Git提交排序与插件中文入口更名](../README.md)

## 计划

把「按最新 Git 提交时间排序」从底层探测、纯 Rust 排序与布局持久化一直打通到左侧监控栏和全部项目总览界面，让刚提交过代码的项目能一键置顶排前并长期记住排序偏好；本段不改动插件名称与 MCP 入口元数据。

- **打算怎么做**：
  - `src/model/summary.rs` 新增 `last_commit_at: Option<i64>`，`src/monitor/git_probe.rs` 在非空仓库下轻量查询 `git --no-optional-locks log -1 --format=%ct` 填充该时间戳。
  - `src/model/sidebar_filter.rs` 新增 `SidebarSort::LatestGitCommit`（置顶最前，其余按最近提交时间降序，无提交或非 Git 仓库排后并按名称 A-Z 兜底）；`src/storage/ui_state.rs` 新增 `sidebar_sort` 持久化字段。
  - 前端 `workspace.ts`、`ProjectSidebar.tsx`、`ProjectsMgrWorkbench.tsx`、`OverviewPane.tsx` 接通「最新 Git 提交」排序选项、回写 `ui_state` 以及卡片悬停显示最近提交时间，并同步更新 `tests/m4_steps_parser_tests.rs`。
- **明确不碰什么**：不改动既有 4 种排序逻辑与默认排序值；不修改 MCP 入口名称与外部插件仓库。

## 结果

已收官（2026-12-21）：已在纯 Rust 轻量探测补齐 `GitSummary.last_commit_at`（HEAD 最新提交 Unix 时间戳），新增 `SidebarSort::LatestGitCommit` 与 `UiLayoutState.sidebar_sort` 持久化字段，并在前端左侧监控栏与全部项目总览接通「最新 Git 提交」排序与悬停提交时间展示；Clippy 零警告、相关单测、`m4_steps_parser_tests`（13 步 / 39 段 / 113 小步）与 `tsc --noEmit` 全部通过。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
|---|---|---|---|
| 13.1.1 | 补齐 `GitSummary.last_commit_at` 探测、`SidebarSort::LatestGitCommit` 排序与 `ui_state` 持久化及全套 Rust 单测 | 已完成，补齐最新提交时间采集、降序排序与布局持久化并全绿通过单测与 Clippy | `d6c7513` |
| 13.1.2 | 前端接通左侧栏与总览「最新 Git 提交」排序、排序记忆与悬停提交时间并同步 M4 自举测试 | 已完成，侧栏排序持久化、总览排序切换、悬停时间与 M4 自举测试全部通过 | `78780ec` |

## 详细材料

- [施工计划：最新Git提交时间探测与可持久化项目排序](施工计划：最新Git提交时间探测与可持久化项目排序.md)
- [步骤 13 总纲施工计划](../施工计划：项目最新Git提交排序与插件中文入口更名.md)
