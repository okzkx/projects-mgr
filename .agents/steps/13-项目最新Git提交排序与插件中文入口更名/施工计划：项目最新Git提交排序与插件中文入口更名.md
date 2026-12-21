# 施工计划：项目最新 Git 提交排序与插件中文入口更名

本计划一方面为 `projects-mgr` 新增并持久化「最新 Git 提交」项目排序，另一方面将 Antigravity 左侧栏里的 `Projects Mgr` 与 `Agent Mgr` 分别统一更名为「项目管理」与「智能体管理」；保持插件内部 ID、MCP 工具名与多宿主架构边界不变。

> 状态：已立案待开工 ｜ 归属：步骤 13 ｜ 编号范围：`13.1`～`13.2` ｜ 制定日期：2026-12-21

## 一、当前现状核实

1. **项目排序缺少按最新 Git 提交排序且未持久化** — 属实（出处：`src/model/sidebar_filter.rs:62-86`、`ui/src/components/ProjectSidebar.tsx:51-56, 144`、`src/storage/ui_state.rs:30-57`）。当前仅有 `Default / StatusPriority / RecentOpened / NameAsc` 四种排序，且前端仅存于组件本地 `useState('default')`；`GitSummary`（出处：`src/model/summary.rs:7-20`）尚未携带最新提交时间戳。
2. **`Projects Mgr` 显示名落点明确** — 属实（出处：`plugin.json:3`、`src/mcp/tools.rs:112, 140, 145`）。AGY 左侧导航入口由 `open_projects_mgr` 的 `_meta["com.google.antigravity/ui"].entrypoints[].title` 与 `plugin.json` 的 `displayName` 共同呈现。
3. **联动插件 `Agent Mgr` 显示名与可执行落点明确** — 属实（出处：`F:\okzkx\agent-mgr\plugin.json:3`、`F:\okzkx\agent-mgr\src-tauri\src\bin\agent_mgr_mcp.rs:158, 184-185`、`F:\okzkx\agent-mgr\bin\launch-mcp.mjs:7-8`）。AGY 通过 `bin/launch-mcp.mjs` 启动 `bin/agent-mgr-mcp.exe`，改完源码后需重新编译并原子替换 `bin/agent-mgr-mcp.exe`。

## 二、分段拆解与验收标准

### 分段 `13.1`：最新 Git 提交时间探测与可持久化项目排序

- **一句话目标**：让左侧多项目监控栏与全部项目总览均支持按「最新 Git 提交」降序排序，并持久化记住用户选择的排序方式。
- **交付内容**：
  - `13.1.1`：`src/model/summary.rs` 为 `GitSummary` 新增 `#[serde(default)] pub last_commit_at: Option<i64>`；`src/monitor/git_probe.rs` 在非空仓库（已解析出 `head_oid`）时轻量读取 `git --no-optional-locks log -1 --format=%ct` 填充 `last_commit_at`；`src/model/sidebar_filter.rs` 新增 `SidebarSort::LatestGitCommit`（置顶始终优先，其余按 `last_commit_at` 降序、无提交沉底、同值按名称 A-Z）；`src/storage/ui_state.rs` 新增 `#[serde(default)] pub sidebar_sort: SidebarSort` 持久化，补齐全部 Rust 单元测试。
  - `13.1.2`：`ui/src/types/workspace.ts`、`ui/src/components/ProjectSidebar.tsx`、`ui/src/ProjectsMgrWorkbench.tsx`、`ui/src/components/OverviewPane.tsx` 接通「最新 Git 提交」排序项、持久化回写与悬停最近提交时间展示，同步更新 `tests/m4_steps_parser_tests.rs` 自举断言。
- **过关判定线草案**：
  - `cargo clippy --workspace --all-targets -- -D warnings` 零警告、`cargo test` 全绿（新增最新提交时间探测、`LatestGitCommit` 排序与 `ui_state` 持久化单测）、`npm run typecheck` 通过。

### 分段 `13.2`：双插件 AGY 入口中文更名与双宿构建终验

- **一句话目标**：将 `Projects Mgr` 改为「项目管理」、联动将 `Agent Mgr` 改为「智能体管理」，更新两款插件的 MCP 可执行产物并通过全量测试与真机审图。
- **交付内容**：
  - `13.2.1`：修改 `projects-mgr` 的 `plugin.json`、`src/mcp/tools.rs`、`src/mcp/server.rs` 将入口与展示名改为「项目管理」，在 `tests/m9_mcp_server_tests.rs` 新增入口标题断言并验证通过。
  - `13.2.2`：修改 `F:\okzkx\agent-mgr` 的 `plugin.json`、`src-tauri/src/bin/agent_mgr_mcp.rs`、`src-tauri/tests/mcp_stdio.rs` 将入口与展示名改为「智能体管理」，编译 Release 二进制并安全更新 `bin/agent-mgr-mcp.exe`，跑通 `mcp_stdio` 集成测试并在 `agent-mgr` 仓库独立提交。
  - `13.2.3`：`projects-mgr` 全量回归、双宿构建（`dist/index.html`、`dist/agy-app.html`、`projects-mgr-mcp.exe`、`projects-mgr.exe`）、`link-agy-plugin.ps1 -CheckOnly` 核查，并真机启动切换「最新 Git 提交」排序截屏审图及验证 `WM_CLOSE` `ExitCode=0`。
- **过关判定线草案**：
  - 两款插件的 MCP `tools/list` 入口标题测试全部精确命中「项目管理」与「智能体管理」；
  - `projects-mgr` 全量 Clippy、测试、双宿产物、真机截屏核验「最新 Git 提交」排序生效与 `WM_CLOSE` `ExitCode=0` 全部通过。
