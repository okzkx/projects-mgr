---
schema: agy-steps/v1
kind: segment
id: "3.1"
step: 3
title: 本地变更状态监听与逐行Diff工作台
status: completed
status_label: 收官
summary: 封装原生 Rust Git 执行层与防抖状态监听，落地本地变更分组树操作以及适配米黄色主题的 Unified/Split 词级 Diff 视图
---

# 3.1 本地变更状态监听与逐行Diff工作台

> 状态：**✅ 收官（2026-12-21）** ｜ 上级：[步骤 3：Git管理专题与可视化工作台](../README.md)

## 计划

把日常改动检查、暂存提交和逐行看 Diff 做成顺手可靠的原生 Git 工作台核心，并接上 `.git` 与工作区变动自动防抖刷新，为 `3.2` 提交历史单文件 Diff 复用打好底子；本段不做分支图、Stash、Push 和 AI 自动提交。

- **打算怎么做**：
  - 编写 Rust 原生 Git 执行封装（隐藏黑框、强制 UTF-8 编码、只读加 `--no-optional-locks`、`porcelain=v2` 完整解析）以及 `.git` 元数据 + 工作区防抖自动监听。
  - 实现本地变更分组树（冲突 / 已暂存 / 未暂存 / 未跟踪）及文件级暂存、取消暂存、全部暂存、二次确认放弃更改、普通提交与 Amend（UTF-8 中文消息安全传入）。
  - 实现逐行与词级 Diff 解析器和适配米黄色主题的 Unified / Split 双模式 Diff 视图（含忽略空白与行数统计）。
- **明确不碰什么**：不做提交历史分支图（归 `3.2`）；不做分支切换与 Merge Chain（归 `3.3`）；不做 AI 写提交消息（归 `6.3`）。

## 结果

已完成全部 3 个小步骤并通过 56 项自动化测试、Clippy 零警告与桌面构建验证：

- **原生 UTF-8 防锁 Git 命令层与活跃仓库防抖监听**：在 `src/git/runner.rs` 封装隐藏 Windows 黑框、强制 UTF-8、`GIT_TERMINAL_PROMPT=0`、只读自动加 `--no-optional-locks` 与超时强杀的统一调用层；在 `src/git/status.rs` 完整解析 `porcelain=v2 -z`（覆盖中文与空格路径、重命名、冲突、未跟踪和 `MM` 双态）并补齐行数统计；在 `src/monitor/watcher.rs` 支持活跃项目递归防抖监听与相对路径噪声过滤。
- **本地变更分组树与安全提交**：落地 `src/git/ops.rs` 与 `src/ui/git_pane/{mod,state,changes_view}.rs`，按「合并冲突 / 已暂存 / 未暂存 / 未跟踪」分组展示改动，支持单文件与批量暂存、兼容空仓的取消暂存、二次确认防误删放弃更改，以及通过 UTF-8 无 BOM 临时文件落库的中文提交与 Amend；非 Git 目录展示友好降级界面。
- **逐行与行内词级 Unified / Split Diff 视图**：基于 `similar` 落地 `src/git/diff.rs` 与可复用的 `src/ui/git_pane/diff_view.rs`，支持 Unified 单栏与 Split 左右对照切换、忽略空白、中英文字符级局部差异高亮、未跟踪新文件合成 Diff、二进制识别与 4000 行截断保护。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
|---|---|---|---|
| 3.1.1 | 实现 Rust 原生 Git 命令执行封装（强制 UTF-8、防锁冲突 `--no-optional-locks`、`porcelain=v2` 完整解析）与 `.git`/工作区防抖自动监听 | 已完成：隐藏黑框防锁执行层、`porcelain=v2 -z` 解析与相对路径噪声过滤防抖监听落地并通过单测 | `3eefb78` |
| 3.1.2 | 实现本地变更分组树（冲突 / 已暂存 / 未暂存 / 未跟踪）及文件级操作（暂存、取消暂存、全部暂存、放弃更改二次确认、普通提交与 Amend、UTF-8 中文消息写入） | 已完成：四态分组树、暂存/撤暂存/二次确认放弃与 UTF-8 无 BOM 临时文件中文提交/Amend 全部落地 | `f4c78c1` |
| 3.1.3 | 实现逐行与词级 Diff 解析器及米黄色高对比 Diff 视图（支持 Unified 单栏与 Split 左右分栏切换、忽略空白、增删统计与折叠未变更区） | 已完成：`similar` 词级高亮解析器与可复用 Unified/Split 米黄 Diff 视图落地，56 项测试与 Clippy 零警告通过 | `612039f` |

## 详细材料

- [施工计划：本地变更状态监听与逐行Diff工作台](施工计划：本地变更状态监听与逐行Diff工作台.md)
- [步骤 3 总纲施工计划](../施工计划：Git管理专题与可视化工作台.md)
