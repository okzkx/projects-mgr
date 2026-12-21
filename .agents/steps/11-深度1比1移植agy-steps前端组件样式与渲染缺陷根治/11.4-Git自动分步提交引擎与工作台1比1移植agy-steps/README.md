---
schema: agy-steps/v1
kind: segment
id: "11.4"
step: 11
title: Git自动分步提交引擎与工作台1比1移植agy-steps
status: planned
status_label: 待开工
summary: 在纯 Rust 业务层 1:1 移植 agy-steps 的自动分步提交后台执行器（AutoCommitRunner + 4 个双宿接口），在 Git 工作台补齐 Push 勾选、常显发光「✨ 自动提交」按钮、顶栏触发入口与实时进度条，并完成桌面版与 AGY 单文件 6 视角真机截屏及 WM_CLOSE 终验
---

# 11.4 Git自动分步提交引擎与工作台1比1移植agy-steps

> 状态：**⬜ 待开工**（2026-12-21 已立案）｜ 上级：[步骤 11：深度1比1移植agy-steps前端组件样式与渲染缺陷根治](../README.md)

## 计划

把 `agy-steps` 里非常好用的「一键 ✨ 自动提交（按功能拆分并中文提交，可选 Push，且不依赖对话权限）」完整搬进 `projects-mgr`：后端用纯 Rust 编写 `AutoCommitRunner`（不依赖 Node.js，不引入 `tauri::`），前端在 Git 管理本地变更区与顶栏 1:1 复刻 `agy-steps` 的发光自动提交按钮、Push 开关和实时状态横幅，让桌面版、AGY 全局全屏和 AGY 侧栏都能一键使用；最后完成涵盖步骤 11 全量改动的 6 视角双宿真机终验。

- **打算怎么做**：
  - 在纯 Rust `src/service/auto_commit.rs` 1:1 移植 `agy-steps/server/auto-commit-runner.mjs`（自动定位本机 `agy` CLI 并支持回退已配置默认 CLI、剥离 `ANTIGRAVITY_*` 环境变量、`CREATE_NO_WINDOW` 防黑框、10 分钟超时、`stream-json` 实时进度解析、进程树中止与完成后统计新建提交数与剩余脏文件），通过 `WorkspaceService` 暴露 4 个状态/启动/取消/关闭接口到 Tauri 与 MCP（app-only）双宿。
  - 在 `ChangesView.tsx`、`GitPane.tsx`、`git-workbench.css`（严格限定 `.pm-root .pane-git`）1:1 移植 `agy-steps` 的 `Amend` + `Push` 开关、常显发光 `✨ 自动提交` 按钮、顶栏 `✨ 自动提交` 带脏数入口、1.2 秒轮询 `.wb-auto-commit-banner` 实时进度横幅与三档执行策略（AGY 侧栏对话→本地 Rust 后台执行器→剪贴板兜底），同时保留未提交 `N.M.K` 小步快填芯片。
  - 跑通全仓 Clippy 零警告与全部测试，重编 Release `projects-mgr-mcp.exe` 与 `projects-mgr.exe`，完成 6 张真机截图审图（桌面版 `projects-mgr` 与 `bevy` 含 `WM_CLOSE` `ExitCode=0`；AGY 浅色 `projects-mgr`、`bevy` 步骤 19 展开 `19.3`、Git 本地变更 `Push` + `✨ 自动提交` 视图、深色窄栏）。
- **明确不碰什么**：绝不在未勾选 `Push` 时推送远端；绝不在纯 Rust 层引入 `tauri::`；绝不把临时截图或构建产物提交进 Git。

## 结果

尚未开工（2026-12-21 已立案）。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
|---|---|---|---|
| 11.4.1 | 新增纯 Rust `AutoCommitRunner` 并贯通 `WorkspaceService`、Tauri 命令、MCP app-only 工具与双宿前端 Transport | 尚未开工 | 待施工 |
| 11.4.2 | 在 `ChangesView` / `GitPane` 1:1 移植 `agy-steps` 的 `Push` 勾选、发光 `✨ 自动提交`、顶栏入口与实时进度条横幅 | 尚未开工 | 待施工 |
| 11.4.3 | 全仓回归、重编双宿 Release 产物并完成 6 张真机截屏审图、`WM_CLOSE` 与 AGY 插件链接终验 | 尚未开工 | 待施工 |

## 详细材料

- [施工计划：Git自动分步提交引擎与工作台1比1移植agy-steps](施工计划：Git自动分步提交引擎与工作台1比1移植agy-steps.md)
- [步骤 11 总纲施工计划](../施工计划：深度1比1移植agy-steps前端组件样式与渲染缺陷根治.md)
