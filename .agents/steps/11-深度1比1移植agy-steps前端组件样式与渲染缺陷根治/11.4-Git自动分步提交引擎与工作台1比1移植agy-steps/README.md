---
schema: agy-steps/v1
kind: segment
id: "11.4"
step: 11
title: Git自动分步提交引擎与工作台1比1移植agy-steps
status: completed
status_label: 已收官
summary: 在纯 Rust 业务层 1:1 移植 agy-steps 的自动分步提交后台执行器（AutoCommitRunner + 4 个双宿接口），在 Git 工作台补齐 Push 勾选、常显发光「✨ 自动提交」按钮、顶栏触发入口与实时进度条，并完成桌面版与 AGY 单文件 6 视角真机截屏及 WM_CLOSE 终验
---

# 11.4 Git自动分步提交引擎与工作台1比1移植agy-steps

> 状态：**✅ 已收官**（2026-12-21 已验收）｜ 上级：[步骤 11：深度1比1移植agy-steps前端组件样式与渲染缺陷根治](../README.md)

## 计划

把 `agy-steps` 里非常好用的「一键 ✨ 自动提交（按功能拆分并中文提交，可选 Push，且不依赖对话权限）」完整搬进 `projects-mgr`：后端用纯 Rust 编写 `AutoCommitRunner`（不依赖 Node.js，不引入 `tauri::`），前端在 Git 管理本地变更区与顶栏 1:1 复刻 `agy-steps` 的发光自动提交按钮、Push 开关和实时状态横幅，让桌面版、AGY 全局全屏和 AGY 侧栏都能一键使用；最后完成涵盖步骤 11 全量改动的 6 视角双宿真机终验。

- **打算怎么做**：
  - 在纯 Rust `src/service/auto_commit.rs` 1:1 移植 `agy-steps/server/auto-commit-runner.mjs`（自动定位本机 `agy` CLI 并支持回退已配置默认 CLI、剥离 `ANTIGRAVITY_*` 环境变量、`CREATE_NO_WINDOW` 防黑框、10 分钟超时、`stream-json` 实时进度解析、进程树中止与完成后统计新建提交数与剩余脏文件），通过 `WorkspaceService` 暴露 4 个状态/启动/取消/关闭接口到 Tauri 与 MCP（app-only）双宿。
  - 在 `ChangesView.tsx`、`GitPane.tsx`、`git-workbench.css`（严格限定 `.pm-root .pane-git`）1:1 移植 `agy-steps` 的 `Amend` + `Push` 开关、常显发光 `✨ 自动提交` 按钮、顶栏 `✨ 自动提交` 带脏数入口、1.2 秒轮询 `.wb-auto-commit-banner` 实时进度横幅与三档执行策略（AGY 侧栏对话→本地 Rust 后台执行器→剪贴板兜底），同时保留未提交 `N.M.K` 小步快填芯片。
  - 跑通全仓 Clippy 零警告与全部测试，重编 Release `projects-mgr-mcp.exe` 与 `projects-mgr.exe`，完成 6 张真机截图审图（桌面版 `projects-mgr` 与 `bevy` 含 `WM_CLOSE` `ExitCode=0`；AGY 浅色 `projects-mgr`、`bevy` 步骤 19 展开 `19.3`、Git 本地变更 `Push` + `✨ 自动提交` 视图、深色窄栏）。
- **明确不碰什么**：绝不在未勾选 `Push` 时推送远端；绝不在纯 Rust 层引入 `tauri::`；绝不把临时截图或构建产物提交进 Git。

## 结果

已收官（2026-12-21）：纯 Rust `AutoCommitRunner`、双宿 4 个自动提交接口与 Git 工作台 1:1 移植全部落地，且通过全仓 Clippy 零警告、125 项测试全绿与 6 张双宿实机截屏审图验收：

- **纯 Rust 后台执行器与双宿贯通（`11.4.1`）**：新建零 `tauri::` 依赖的 `src/service/auto_commit.rs`（自动定位 `agy` CLI 并支持回退已配置默认 CLI、剥离 `ANTIGRAVITY_*`、Windows `CREATE_NO_WINDOW` 防黑框、10 分钟超时、`stream-json` 实时阶段解析、进程树取消与新建提交数/剩余脏数统计），经 `WorkspaceService` 完整贯通 Tauri 桌面命令与 MCP `pm_git_auto_commit_*`（app-only）双宿通道。
- **Git 工作台 1:1 移植 `agy-steps`（`11.4.2`）**：补齐 `HostBridge.canSendMessage`，在 `ChangesView` 与 `GitPane` 1:1 复刻 `Amend` + `Push` 开关、有改动常显的发光 `✨ 自动提交` 按钮、顶栏带脏数入口、1.2 秒轮询 `.wb-auto-commit-banner` 实时进度横幅与三档执行链路，并保留未提交 `N.M.K` 小步快填芯片；样式严格收敛于 `.pm-root .pane-git`（解耦与作用域审计零违规）。
- **双宿 Release 与 6 视角真机终验（`11.4.3`）**：重编 Release `projects-mgr-mcp.exe`（5.33 MB）、`projects-mgr.exe`（19.81 MB）与 `dist/agy-app.html`（1.21 MB），逐张审看 6 张实机截屏（桌面版 `projects-mgr` 与 `bevy` 100% 缩放且 `WM_CLOSE` `ExitCode=0`；AGY 浅色 `projects-mgr` 零反引号零重复 SHA、`bevy` 侧栏 `131/150` 一致且步骤 19 展开 `19.3` 完整展示计划/尚未开工/施工计划、AGY 全局模式 Git 本地变更清晰显示 `Push` 勾选与顶栏/提交区发光 `✨ 自动提交`、AGY 深色窄栏对比度清晰且正确隐藏手动主题与缩放）并确认插件链接完好。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
|---|---|---|---|
| 11.4.1 | 新增纯 Rust `AutoCommitRunner` 并贯通 `WorkspaceService`、Tauri 命令、MCP app-only 工具与双宿前端 Transport | 已完成，`src/service/auto_commit.rs` 零 `tauri::` 落地并贯通双宿 4 接口，Clippy 零警告、125 项测试全绿 | `44685d1` |
| 11.4.2 | 在 `ChangesView` / `GitPane` 1:1 移植 `agy-steps` 的 `Push` 勾选、发光 `✨ 自动提交`、顶栏入口与实时进度条横幅 | 已完成，`typecheck`、`build:all` 与解耦/作用域审计（`tauri_leaks=0 mcp_leaks=0 git_unscoped=0`）全绿 | `6e7f483` |
| 11.4.3 | 全仓回归、重编双宿 Release 产物并完成 6 张真机截屏审图、`WM_CLOSE` 与 AGY 插件链接终验 | 已完成，Clippy 零警告、125 项测试全绿、6 张双宿实机审图全部达标且桌面 `WM_CLOSE` `ExitCode=0` | 本段收官提交 |

## 详细材料

- [施工计划：Git自动分步提交引擎与工作台1比1移植agy-steps](施工计划：Git自动分步提交引擎与工作台1比1移植agy-steps.md)
- [步骤 11 总纲施工计划](../施工计划：深度1比1移植agy-steps前端组件样式与渲染缺陷根治.md)
