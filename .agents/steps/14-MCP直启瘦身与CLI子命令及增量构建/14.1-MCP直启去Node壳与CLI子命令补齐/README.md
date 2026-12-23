---
schema: agy-steps/v1
kind: segment
id: "14.1"
step: 14
title: MCP直启去Node壳与CLI子命令补齐
status: completed
status_label: 收官
summary: 在纯 Rust 根库中补齐 list/summary/steps/git/probe 等 CLI 子命令并接入双端二进制，同时将 mcp_config.json 改为直接拉起 projects-mgr-mcp.exe 砍掉常驻 Node 包装进程；本段不改动前端 UI 与构建脚本
---

# 14.1 MCP 直启去 Node 壳与 CLI 子命令补齐

> 状态：**✅ 收官（2026-12-22）** ｜ 上级：[步骤 14：MCP 直启瘦身与 CLI 子命令及增量构建](../README.md)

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

已收官（2026-12-22）：已完成纯 Rust CLI 六大只读子命令（`list`/`summary`/`steps`/`git`/`probe`/`help` + `--json`）并同步接入 `projects-mgr-mcp.exe` 与 `projects-mgr.exe` 双端二进制；已将 `mcp_config.json` 改为直接拉起 `./target/release/projects-mgr-mcp.exe` 并移除冗余常驻 Node 包装脚本 `scripts/launch-mcp.mjs`。全仓 Clippy 零警告、134 项测试全绿、`GetAllPlugins` 实时展开与直启 MCP 73 工具握手全部达标。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
|---|---|---|---|
| 14.1.1 | 扩展纯 Rust `src/cli.rs` 新增 `list`/`summary`/`steps`/`git`/`probe`/`help` 子命令与 `--json` 输出并补齐单元测试 | 已落地六大只读子命令与 `--json` 输出，不启文件监听不改状态文件，Clippy 零警告与 9 项 CLI 单测全绿 | `ea0deb6` |
| 14.1.2 | 将 CLI 子命令接入 `projects-mgr-mcp.exe` 与 `projects-mgr.exe` 双端入口并补齐真实子进程集成测试 | 已双端接入并补齐真实子进程 CLI+MCP 双轨测试，全仓 Clippy 零警告与 `m9_mcp_server_tests` 2 项端到端测试全绿 | `684a124` |
| 14.1.3 | 将 `mcp_config.json` 改为直启 `projects-mgr-mcp.exe` 砍掉常驻 Node 包装进程，同步文档并实测 `GetAllPlugins` 与 MCP 握手 | 已切至 `./target/release/projects-mgr-mcp.exe` 直启并删除 `scripts/launch-mcp.mjs`，同步三处文档与自举计数测试，`GetAllPlugins`、73 工具直启握手与全仓 134 项测试全绿 | `ea2b016`、`af22fa2` |

## 详细材料

- [施工计划：MCP直启瘦身与CLI子命令及增量构建](../施工计划：MCP直启瘦身与CLI子命令及增量构建.md)
- [步骤 14 README](../README.md)
