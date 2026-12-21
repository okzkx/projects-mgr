---
schema: agy-steps/v1
kind: segment
id: "12.1"
step: 12
title: 纯Rust精准Git摘要探测与远端状态判定
status: completed
status_label: 收官
summary: 升级轻量 Git 探测使用 -uall 对齐右侧变更文件计数，补齐远端存在性探测与未发布/已最新状态判定方法，并同步筛选逻辑与前端类型定义
---

# 12.1 纯 Rust 精准 Git 摘要探测与远端状态判定

> 状态：**✅ 收官**（2026-12-21）｜ 上级：[步骤 12：左侧面板Git状态直观提示与远端同步感知](../README.md)

## 计划

从纯 Rust 监控探测底座入手，一次性修掉左侧轻量探测把未跟踪目录折叠成 1 条导致的计数失真问题，并补全仓库远端存在性与「未发布分支 / 与远端已最新」状态判定，为分段 `12.2` 的左侧直观视觉呈现提供准确无误的数据真源；本段不改动 React 界面布局与样式。

- **打算怎么做**：
  - 在 `src/monitor/git_probe.rs` 中将轻量探测命令升级为 `git status --porcelain=v2 --branch -uall`，让未跟踪文件数与右侧 Git 工作台完全对齐。
  - 在 `src/model/summary.rs` 为 `GitSummary` 增加 `#[serde(default)] pub has_remote: bool` 以及 `is_unpublished_branch()`、`is_synced_with_remote()`、`needs_remote_sync()` 辅助方法；在 `git_probe.rs` 中实现零开销优先的远端检测（有 upstream 直接为 true；无 upstream 先轻量扫描 `.git/config`，对 worktree 或 include 配置回退 `git --no-optional-locks remote`）。
  - 同步更新 `src/model/sidebar_filter.rs`（`SyncPending` 纳入未发布本地分支）与 `ui/src/types/workspace.ts`（补 `has_remote?: boolean`），补全覆盖未跟踪子目录、已最新、未推送、未发布、纯本地与 worktree 的单元测试。
- **明确不碰什么**：不碰 `src/git/` 写操作与 Diff 引擎；不碰前端界面组件与 CSS；绝不引入任何 `tauri::*` 依赖。

## 结果

已收官（2026-12-21）：已将左侧轻量 Git 探测升级为 `-uall` 对齐右侧变更文件数，并在 `GitSummary` 新增 `has_remote` 远端配置探测（优先零子进程读取 `.git/config`，worktree/include 场景自动兜底）及未发布分支/已同步远端判定方法；同步更新了侧栏待同步筛选、前端 `GitSummary` 类型与 M4 自举测试，全仓 Clippy 零警告、127 项 Rust 测试与 `tsc --noEmit` 全绿通过。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
|---|---|---|---|
| 12.1.1 | `git_probe.rs` 启用 `-uall` 对齐变更计数并新增 `GitSummary.has_remote` 及未发布/已最新判定与单测 | 已完成，补齐 `-uall` 与零开销优先远端探测及真实仓库/裸远端/worktree 五态单测 | `9f05521` |
| 12.1.2 | 同步 `sidebar_filter.rs` 待同步口径与 `ui/src/types/workspace.ts` 类型并跑通全仓 Clippy 与测试 | 已完成，待同步筛选纳入未发布分支，127 项测试、Clippy 与 `tsc --noEmit` 全绿 | `9a5d818` |

## 详细材料

- [施工计划：纯Rust精准Git摘要探测与远端状态判定](施工计划：纯Rust精准Git摘要探测与远端状态判定.md)
- [步骤 12 总纲施工计划](../施工计划：左侧面板Git状态直观提示与远端同步感知.md)
