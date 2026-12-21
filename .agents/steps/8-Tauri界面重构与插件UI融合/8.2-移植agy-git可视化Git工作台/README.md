---
schema: agy-steps/v1
kind: segment
id: "8.2"
step: 8
title: 移植agy-git可视化Git工作台
status: planned
status_label: 待开工
summary: 封装现有纯 Rust Git 引擎为 Tauri 命令，以作用域隔离样式完整移植 agy-git 的本地变更树、双模式词级 Diff、多车道提交分支图与 Merge Chain 弹窗
---

# 8.2 移植agy-git可视化Git工作台

> 状态：**⬜ 待开工**（2026-12-21 已立案）｜ 上级：[步骤 8：Tauri界面重构与插件UI融合](../README.md)

## 计划

将本机 `agy-git` 插件成熟顺手的本地变更树、Unified/Split 词级 Diff、多车道提交分支图、分支与 Stash 管理以及 Merge Chain 弹窗完整移植进 Tauri 工作台，并对接现有的纯 Rust 原生 Git 引擎，让 Git 专题直接具备清晰的视觉质感与稳定性能；本段不做步骤↔Git 双向跳转，也不接 AI 自动提交。

- **打算怎么做**：
  - 把 `src/git/` 全部既有能力封装为 Tauri 命令与轻量数据转换层，对齐 `agy-git` 前端组件的数据结构并补齐契约单测。
  - 用 `.pane-git` 作用域隔离移植 `agy-git` 的变更树、双模式词级 Diff 阅读器与核心样式，去掉原插件内多余的工作区切换栏，直接随外层当前项目切换并响应文件变化自动刷新。
  - 移植多车道提交历史分支图、提交详情与单文件 Diff、本地/远端分支与 Worktree 管理、Stash 暂存栈、单仓/全局 Fetch 与 Push 以及交互式 Merge Chain 灯笼合并弹窗，完成真机实测验收。
- **明确不碰什么**：本段聚焦纯 Git 管理工作台，不叠加开发步骤分支追踪徽章（归 `8.4`），也不接 AI 自动分步提交与提交语生成（归 `8.5`）。

## 结果

尚未开工（2026-12-21 已立案）。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
|---|---|---|---|
| 8.2.1 | 将现有纯 Rust `src/git/` 全部核心能力封装为 Tauri 命令与贴合 `agy-git` 前端结构的数据适配层，并补齐前后端契约测试 | 尚未开工 | 待施工 |
| 8.2.2 | 以 `.pane-git` 样式作用域隔离移植 `agy-git` 本地变更分组树、批量暂存/放弃、中文提交/Amend 与 Unified/Split 双模式词级 Diff 阅读器 | 尚未开工 | 待施工 |
| 8.2.3 | 移植 `agy-git` 多车道提交历史分支图、提交详情、分支/Worktree/Stash 管理、单仓与全局 Fetch/Push 及 Merge Chain 弹窗，完成真机验收 | 尚未开工 | 待施工 |

## 详细材料

- [施工计划：移植agy-git可视化Git工作台](施工计划：移植agy-git可视化Git工作台.md)
- [步骤 8 总纲施工计划](../施工计划：Tauri界面重构与插件UI融合.md)
