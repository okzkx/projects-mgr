---
schema: agy-steps/v1
kind: segment
id: "14.1"
step: 14
title: MCP直启去Node壳与CLI子命令补齐
status: planned
status_label: 待开工
summary: 在纯 Rust 根库中补齐 list/summary/steps/git/probe 等 CLI 子命令并接入双端二进制，同时将 mcp_config.json 改为直接拉起 projects-mgr-mcp.exe 砍掉常驻 Node 包装进程；本段不改动前端 UI 与构建脚本
---

# 14.1 MCP 直启去 Node 壳与 CLI 子命令补齐

> 状态：**⬜ 待开工（2026-12-22 已立案）** ｜ 上级：[步骤 14：MCP 直启瘦身与 CLI 子命令及增量构建](../README.md)

## 计划

在不影响 Antigravity 内嵌可视化面板的前提下，彻底去掉 `mcp_config.json` 中间常驻的 Node.js 包装进程，改为直接拉起纯 Rust `projects-mgr-mcp.exe`，并为双端二进制统一补齐实用、安全、支持 `--json` 输出的 CLI 子命令，为下一步增量构建与全量回归打好底座；本段不碰一键增量编译脚本（归 `14.2`）。

### 打算怎么做

1. 扩展纯 Rust `src/cli.rs` 并复用 `WorkspaceService` / `steps_load_workspace` / `git_get_working_status` / `MonitorEngine`，提供 `list`、`summary`、`steps`、`git`、`probe`、`help` 子命令及 `--json` 输出。
2. 将 CLI 子命令统一接入 `projects-mgr-mcp.exe`（默认仍启动 stdio MCP Server，带子命令时直出结果退出）与 `projects-mgr.exe`（带子命令时挂回父控制台直出结果不弹窗），补齐单测与子进程集成测试。
3. 修改 `mcp_config.json` 直接指向 `${PLUGIN_ROOT}/target/release/projects-mgr-mcp.exe`，移除冗余 `scripts/launch-mcp.mjs`，同步更新 `AGENTS.md` / `README.md` / `skills/projects-mgr/SKILL.md` 并实测 `GetAllPlugins` 与 MCP 直启。

### 明确不碰什么

- 不删除或修改 `open_projects_mgr`、66 项 app-only 工具与 `ui://projects-mgr/app.html` 协议。
- 严禁向 CLI 暴露 API Key 明文、DPAPI 解密能力或自动 `git push`。
- 不在本段修改构建脚本（统一归 `14.2`）。

## 结果

尚未开工（2026-12-22 已立案）。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
|---|---|---|---|
| 14.1.1 | 扩展纯 Rust `src/cli.rs` 新增 `list`/`summary`/`steps`/`git`/`probe`/`help` 子命令与 `--json` 输出并补齐单元测试 | 尚未开工 | - |
| 14.1.2 | 将 CLI 子命令接入 `projects-mgr-mcp.exe` 与 `projects-mgr.exe` 双端入口并补齐真实子进程集成测试 | 尚未开工 | - |
| 14.1.3 | 将 `mcp_config.json` 改为直启 `projects-mgr-mcp.exe` 砍掉常驻 Node 包装进程，同步文档并实测 `GetAllPlugins` 与 MCP 握手 | 尚未开工 | - |

## 详细材料

- [施工计划：MCP直启瘦身与CLI子命令及增量构建](../施工计划：MCP直启瘦身与CLI子命令及增量构建.md)
- [步骤 14 README](../README.md)
