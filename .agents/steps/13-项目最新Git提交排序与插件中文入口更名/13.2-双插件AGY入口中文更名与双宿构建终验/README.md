---
schema: agy-steps/v1
kind: segment
id: "13.2"
step: 13
title: 双插件AGY入口中文更名与双宿构建终验
status: completed
status_label: 收官
summary: 将 projects-mgr 的 AGY 入口名改为「项目管理」，联动将 agent-mgr 改为「智能体管理」并重编更新 MCP 二进制，最终完成全仓回归、双宿构建与真机按最新 Git 提交排序的截图终验
---

# 13.2 双插件 AGY 入口中文更名与双宿构建终验

> 状态：**✅ 收官**（2026-12-21）｜ 上级：[步骤 13：项目最新Git提交排序与插件中文入口更名](../README.md)

## 计划

把 Antigravity 左侧栏中的 `Projects Mgr` 与 `Agent Mgr` 两个英文插件名统一更名为中文「项目管理」与「智能体管理」，同步重编两款插件的 MCP 二进制并跑通双端集成测试与桌面端真机审图终验；绝不改动插件 `name` 标识或手工修改 `config.json`。

- **打算怎么做**：
  - 在 `projects-mgr` 中修改 `plugin.json`、`src/mcp/tools.rs`、`src/mcp/server.rs`，把 `displayName` 与 `open_projects_mgr` 的 `aux_pane`/`global` 入口 `title` 统一改为「项目管理」，在 `tests/m9_mcp_server_tests.rs` 增加入口标题断言。
  - 在联动仓库 `F:\okzkx\agent-mgr` 中修改 `plugin.json`、`src-tauri/src/bin/agent_mgr_mcp.rs`、`src-tauri/tests/mcp_stdio.rs`，将 `displayName` 与 `open_agent_mgr` 的 `aux_pane`/`global` 入口 `title` 统一改为「智能体管理」，编译 Release 并安全更新 `bin/agent-mgr-mcp.exe`，跑通测试并在该仓库独立提交。
  - 重编 `projects-mgr` 双宿产物（桌面 Release + `projects-mgr-mcp.exe` + `dist/agy-app.html`），跑全量 Clippy、测试与插件链接体检，真机以 `sidebar_sort: "latest_git_commit"` 启动截屏审图核验排序效果与 `WM_CLOSE` `ExitCode=0`。
- **明确不碰什么**：不改插件 ID（`projects-mgr`/`agent-mgr`）与工具名；不手改 `~/.gemini/config/config.json`；不提交构建产物或临时截图。

## 结果

已收官（2026-12-21）：已将 `projects-mgr` 的 `plugin.json` 与 MCP `aux_pane`/`global` 入口统一更名为「项目管理」，并联动将 `F:\okzkx\agent-mgr` 的 `plugin.json` 与 MCP 入口统一更名为「智能体管理」、重编更新 `bin/agent-mgr-mcp.exe` 并在其仓库提交 `062e4fb`（`mcp_stdio` 断言全绿）；`projects-mgr` 全仓 Clippy 零警告、128 项 Rust 测试、`tsc --noEmit`、双宿构建（`dist/agy-app.html` 1.22 MB、`projects-mgr-mcp.exe`、`projects-mgr.exe`）、`GetAllPlugins` 实时插件核验以及 2 视角真机「最新 Git 提交」排序审图与 `WM_CLOSE` `ExitCode=0` 全部达标。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
|---|---|---|---|
| 13.2.1 | 将 `projects-mgr` 的 `plugin.json` 与 MCP 入口标题统一改为「项目管理」并补 `m9_mcp_server_tests` 断言 | 已完成，入口标题与资源名称已更名为「项目管理」，`m9_mcp_server_tests` 断言全绿 | `fa700f4` |
| 13.2.2 | 联动将 `F:\okzkx\agent-mgr` 入口改为「智能体管理」、重编更新 `bin/agent-mgr-mcp.exe` 并验证提交 | 已完成，重编更新 `bin/agent-mgr-mcp.exe`、`mcp_stdio` 全绿并在 `agent-mgr` 仓库提交 `062e4fb` | `agent-mgr@062e4fb` |
| 13.2.3 | `projects-mgr` 全量回归、双宿构建、插件链接核查与真机「最新 Git 提交」排序截屏及 `WM_CLOSE` 终验 | 已完成，Clippy 零警告、128 项测试、`GetAllPlugins` 实时发现与 2 视角真机审图及 `WM_CLOSE` `ExitCode=0` 全绿 | 本段收官提交 |

## 详细材料

- [施工计划：双插件AGY入口中文更名与双宿构建终验](施工计划：双插件AGY入口中文更名与双宿构建终验.md)
- [步骤 13 总纲施工计划](../施工计划：项目最新Git提交排序与插件中文入口更名.md)
