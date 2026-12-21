---
schema: agy-steps/v1
kind: segment
id: "9.1"
step: 9
title: 纯Rust无头MCP服务与业务复用
status: planned
status_label: 待开工
summary: 在纯 Rust 核心库内实现 SEP-1865 stdio MCP Server，原样复用步骤 8 全部纯 Rust 业务服务并暴露界面资源、双入口工具与端到端协议测试
---

# 9.1 纯Rust无头MCP服务与业务复用

> 状态：**⬜ 待开工**（2026-12-21 已立案）｜ 上级：[步骤 9：Agy插件化封装与本地链接](../README.md)

## 计划

在纯 Rust 核心库内补齐一套标准的 SEP-1865 stdio JSON-RPC 2.0 MCP Server，直接转发调用步骤 8 沉淀的全部纯 Rust 业务服务，既提供 `ui://projects-mgr/app.html` 界面资源与 `open_projects_mgr` 双入口，又保证不重写一行 Node.js 业务逻辑、不引入任何 Tauri 依赖；本段不编写前端 AGY 适配层，也不修改本机 AGY 插件配置。

- **打算怎么做**：
  - 在纯 Rust 库中新增 `src/mcp/` 协议内核，实现 JSON-RPC 2.0 读写帧、`initialize`、`resources/list`、`resources/read`（返回 `text/html;profile=mcp-app`，支持 `PROJECTS_MGR_APP_HTML` 热更新覆盖并校验 10 MiB 体积上限）与 `open_projects_mgr` 入口工具（声明 `aux_pane` 隐藏底部悬浮输入框与 `global` 全页入口，支持空参 `{}` 启动）。
  - 将步骤 8 的全部纯 Rust 服务（多项目清册与监控、Git 工作台、严格单路径开发步骤、文件管理与搜索、技能检测）映射为 app-only 工具（`_meta.ui.visibility: ["app"]`）与安全只读模型工具，并同时接通主程序 `--mcp` 模式与轻量无 Tauri 入口 `projects-mgr-mcp`。
  - 编写 `tests/m9_mcp_server_tests.rs` 端到端 stdio 集成测试，验证协议握手、资源读取、空参打开与三专题核心工具完整往返。
- **明确不碰什么**：绝不暴露明文 API Key，绝不提供自动 `git push` 或静默调收费接口的工具，不修改本机 `~/.gemini/config/` 下任何文件。

## 结果

尚未开工（2026-12-21 已立案）。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
|---|---|---|---|
| 9.1.1 | 在纯 Rust 核心库新增 `src/mcp/` 实现 SEP-1865 stdio JSON-RPC 2.0、`ui://projects-mgr/app.html` 资源读取与 `open_projects_mgr` 双入口声明 | 尚未开工 | 待施工 |
| 9.1.2 | 将步骤 8 全部纯 Rust 业务服务映射为 app-only 工具与安全只读模型工具，并接通 `--mcp` 模式与轻量无 Tauri 二进制入口 `projects-mgr-mcp` | 尚未开工 | 待施工 |
| 9.1.3 | 编写 `tests/m9_mcp_server_tests.rs` 端到端 stdio 协议集成测试，验证握手、资源返回、空参启动与三专题业务工具往返全绿 | 尚未开工 | 待施工 |

## 详细材料

- [施工计划：纯Rust无头MCP服务与业务复用](施工计划：纯Rust无头MCP服务与业务复用.md)
- [步骤 9 总纲施工计划](../施工计划：Agy插件化封装与本地链接.md)
