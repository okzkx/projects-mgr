---
schema: agy-steps/v1
kind: segment
id: "9.1"
step: 9
title: 纯Rust无头MCP服务与业务复用
status: completed
status_label: 已收官
summary: 在纯 Rust 核心库内实现 SEP-1865 stdio MCP Server，原样复用步骤 8 全部纯 Rust 业务服务并暴露界面资源、双入口工具与端到端协议测试
---

# 9.1 纯Rust无头MCP服务与业务复用

> 状态：**✅ 已收官**（2026-12-21）｜ 上级：[步骤 9：Agy插件化封装与本地链接](../README.md)

## 计划

在纯 Rust 核心库内补齐一套标准的 SEP-1865 stdio JSON-RPC 2.0 MCP Server，直接转发调用步骤 8 沉淀的全部纯 Rust 业务服务，既提供 `ui://projects-mgr/app.html` 界面资源与 `open_projects_mgr` 双入口，又保证不重写一行 Node.js 业务逻辑、不引入任何 Tauri 依赖；本段不编写前端 AGY 适配层，也不修改本机 AGY 插件配置。

- **打算怎么做**：
  - 在纯 Rust 库中新增 `src/mcp/` 协议内核，实现 JSON-RPC 2.0 读写帧、`initialize`、`resources/list`、`resources/read`（返回 `text/html;profile=mcp-app`，支持 `PROJECTS_MGR_APP_HTML` 热更新覆盖并校验 10 MiB 体积上限）与 `open_projects_mgr` 入口工具（声明 `aux_pane` 隐藏底部悬浮输入框与 `global` 全页入口，支持空参 `{}` 启动）。
  - 将步骤 8 的全部纯 Rust 服务（多项目清册与监控、Git 工作台、严格单路径开发步骤、文件管理与搜索、技能检测）映射为 app-only 工具（`_meta.ui.visibility: ["app"]`）与安全只读模型工具，并同时接通主程序 `--mcp` 模式与轻量无 Tauri 入口 `projects-mgr-mcp`。
  - 编写 `tests/m9_mcp_server_tests.rs` 端到端 stdio 集成测试，验证协议握手、资源读取、空参打开与三专题核心工具完整往返。
- **明确不碰什么**：绝不暴露明文 API Key，绝不提供自动 `git push` 或静默调收费接口的工具，不修改本机 `~/.gemini/config/` 下任何文件。

## 结果

本段全部 3 个小步已在 `step/9.1` 依次落地并验绿（2026-12-21）：

- **纯 Rust SEP-1865 stdio MCP 内核**：新增 `src/mcp/{mod,protocol,server,tools}.rs`（根包 `src/` 零 `tauri::`/GPUI 耦合），日志只落文件绝不污染 `stdout` 协议流；提供 `ui://projects-mgr/app.html`（MIME `text/html;profile=mcp-app`，支持 `PROJECTS_MGR_APP_HTML` 环境变量热覆盖与 10 MiB 体积安全校验）与 `open_projects_mgr`（声明 `aux_pane` + `hideFloatingComposer: true` 与 `global` 双入口，空参自动定位最近活跃工作区）。
- **100% 复用纯 Rust 服务层与双无头入口**：1:1 映射步骤 8 的全部 66 项纯 Rust 服务为 app-only 工具（`_meta.ui.visibility: ["app"]`），外加 `list_monitored_projects` 与 `get_project_summary` 两个只读模型工具，严禁暴露明文 API Key 或 DPAPI 凭据读写；同时落地独立无 Tauri 入口 `src/bin/projects-mgr-mcp.rs` 与桌面主程序 `--mcp` 无窗口模式。
- **端到端子进程管道集成验收**：新增 `tests/m9_mcp_server_tests.rs` 真实拉起 `projects-mgr-mcp` 子进程验通全套协议与三专题实时业务往返；全仓 Clippy `-D warnings` 零警告、`cargo test --workspace` **119/119** 全绿。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
|---|---|---|---|
| 9.1.1 | 在纯 Rust 核心库新增 `src/mcp/` 实现 SEP-1865 stdio JSON-RPC 2.0、`ui://projects-mgr/app.html` 资源读取与 `open_projects_mgr` 双入口声明 | 已落地并通过协议帧与 10 MiB 边界单测 | `922ad5e` |
| 9.1.2 | 将步骤 8 全部纯 Rust 业务服务映射为 app-only 工具与安全只读模型工具，并接通 `--mcp` 模式与轻量无 Tauri 二进制入口 `projects-mgr-mcp` | 66 项 app-only + 2 项只读工具与双入口落地，根包零耦合审计全绿 | `acff9ed` |
| 9.1.3 | 编写 `tests/m9_mcp_server_tests.rs` 端到端 stdio 协议集成测试，验证握手、资源返回、空参启动与三专题业务工具往返全绿 | 真实子进程管道端到端验通，全仓 119 项测试与 Clippy 零警告全绿 | `269c11c` |

## 详细材料

- [施工计划：纯Rust无头MCP服务与业务复用](施工计划：纯Rust无头MCP服务与业务复用.md)
- [步骤 9 总纲施工计划](../施工计划：Agy插件化封装与本地链接.md)
