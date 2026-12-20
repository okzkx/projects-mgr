---
schema: agy-steps/v1
kind: segment
id: "3.3"
step: 3
title: 分支Stash远端同步与MergeChain
status: completed
status_label: 收官
summary: 实现分支与 Worktree 切换、Stash 暂存栈、单仓与全局一键 Fetch/Push，以及支持截止提交部分合入的交互式 Merge Chain 灯笼合并
---

# 3.3 分支Stash远端同步与MergeChain

> 状态：**✅ 收官（2026-12-21）** ｜ 上级：[步骤 3：Git管理专题与可视化工作台](../README.md)

## 计划

补齐 Git 工作台的分支切换、Stash 暂存栈、远端拉取推送和交互式 Merge Chain（灯笼合并）全套写操作，并把「一键全项目 Fetch」接入步骤 1 的左侧多项目侧栏，完成里程碑 M3 闭环验收；本段严守安全边界，绝不提供静默强推或强删分支，也不接入 AI 自动解冲突。

- **打算怎么做**：
  - 在 Git 顶栏实现本地/远端分支与 Worktree 切换菜单、新建与安全删除分支、Stash 暂存栈查看与存取删操作，以及单仓库与全局侧栏一键 `Fetch` 和带上游分支识别的 `Push`。
  - 实现交互式 Merge Chain 引擎与弹窗：自动推测当前分支的分叉基分支、预览待合并提交链与冲突风险、支持选定截止提交部分合入（剩余提交自动变基到新端点）、可选 `--no-ff` 灯笼提交或 FF、保留/删除源分支与合后推送。
  - 在本地临时裸仓库与克隆仓库上跑通端到端 Git 集成测试并完成 M3 真机界面验收。
- **明确不碰什么**：严禁默认 `--force` 强推或 `git branch -D` 强删；不做 AI 冲突解决或步骤收官自动触发（归步骤 5、6）。

## 结果

已完成全部 3 个小步骤并通过 61 项自动化测试、Clippy 零警告与 Windows 175% DPI 双视角真机截图验收：

- **分支/Worktree 管理、Stash 暂存栈与单仓/全局 Fetch & Push**：落地 `src/git/branches.rs` 与 `src/ui/git_pane/branches_stash_view.rs`，支持本地/远端分支切换、新建分支、严格仅用 `git branch -d` 的安全删分支（带二次确认）、Worktree 列表与 Stash 存/应用/弹出/确认删除；在 Git 顶栏接入单仓 `Fetch`/`Push`，在全局顶栏接入并发 `全部 Fetch`（无远端仓库安静跳过，绝不 `--force` 强推）。
- **交互式 Merge Chain（灯笼合并）引擎与弹窗**：落地 `src/git/merge_chain.rs` 与 `src/ui/git_pane/merge_chain_modal.rs`，自动推测分叉基分支（优先匹配两级 `step/N` 与 `main`），通过 `git merge-tree --write-tree` 非破坏性预警冲突文件，完整支持全分支 `--no-ff`/FF 灯笼合并与选定截止提交部分合入（剩余提交自动 `git rebase --onto` 保留在源分支）、未提交改动自动暂存恢复以及冲突自动中止回退。
- **M3 全流程集成测试与真机截图核验**：新增 `tests/m3_git_integration.rs` 基于临时本地裸远端与克隆仓跑通全套 Git 操作，全仓 61 项测试全绿，并在 Windows 175% DPI 下实拍本地变更词级 Diff 与 8 色原生分支图谱截图核验通过。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
|---|---|---|---|
| 3.3.1 | 实现本地/远端分支与 Worktree 切换菜单、新建/删除分支、Stash 暂存栈管理（保存/应用/弹出/删除）及单仓库与全项目一键 `Fetch` / 带上游检测 `Push` | 已完成：分支/Worktree、Stash 暂存栈、单仓 Fetch/Push 与顶栏并发「全部 Fetch」落地 | `181e08e` |
| 3.3.2 | 实现交互式 Merge Chain（灯笼合并）引擎与弹窗：自动识别分叉基分支、预览待合入链与冲突提示、支持截止提交部分合并、`--no-ff` 与 FF 模式、删留源分支及合后推送选项 | 已完成：支持基分支探测、非破坏性冲突预警、全量与截止提交部分合入的 Merge Chain 引擎与弹窗落地 | `7af5187` |
| 3.3.3 | 在临时本地 Git 仓库跑通全流程集成测试（含 Merge Chain）并完成 M3 真机验收 | 已完成：61 项测试与 Clippy 零警告全绿，本地变更词级 Diff 与 8 色分支图谱双视角真机截图核验通过 | `fb334ef` |

## 详细材料

- [施工计划：分支Stash远端同步与MergeChain](施工计划：分支Stash远端同步与MergeChain.md)
- [步骤 3 总纲施工计划](../施工计划：Git管理专题与可视化工作台.md)
