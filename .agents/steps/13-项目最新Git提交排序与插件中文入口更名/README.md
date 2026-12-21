---
schema: agy-steps/v1
kind: step
id: 13
title: 项目最新Git提交排序与插件中文入口更名
milestone: M13
status: completed
status_label: 全段收官
summary: 为纯 Rust Git 探测补齐最新提交时间戳并新增可持久化的「最新 Git 提交」项目排序，同时将 Antigravity 侧边栏入口名 Projects Mgr 改为「项目管理」并联动把 Agent Mgr 改为「智能体管理」
updated_at: "2026-12-21"
docs:
  plans:
    - title: 施工计划：项目最新Git提交排序与插件中文入口更名
      path: 施工计划：项目最新Git提交排序与插件中文入口更名.md
---

# 步骤 13：项目最新 Git 提交排序与插件中文入口更名

> 状态：**✅ 全段收官（2026-12-21）** ｜ 对应[执行路线图](../学习目标实现步骤.md)

让多项目列表能够直接按各仓库最近一次 Git 提交时间从新到旧排序（并记住用户排序偏好），同时把 Antigravity 左侧栏的英文插件入口 `Projects Mgr` 与联动插件 `Agent Mgr` 统一更名为中文「项目管理」与「智能体管理」，与其他中文侧栏入口保持视觉风格一致；本步骤不改变纯 Rust 核心与双宿架构。

## 计划

### 为什么要做这一步

1. **多项目按活跃度置顶查看的强需求**：现有左侧排序仅有「默认顺序 / 状态优先 / 最近打开 / 名称 A-Z」，当用户在命令行或外部编辑器里刚提交了某个仓库时，想一键把最近有 Git 提交的项目排到最前面目前做不到，且侧栏排序切换后没有持久化记忆。
2. **AGY 左侧导航栏命名中英文混排**：当前 Antigravity 左侧已有「美术工作台」「场景管理」「开发步骤」「大世界仪表盘」等中文入口，唯独 `Projects Mgr` 与 `Agent Mgr` 仍显示英文，需要分别改为更直观统一的「项目管理」与「智能体管理」。

### 总体打算怎么干

1. **纯 Rust 最新 Git 提交时间探测与排序持久化（`13.1`）**：在 `GitSummary` 新增 `last_commit_at` 字段、`git_probe.rs` 轻量读取 HEAD 提交 Unix 时间戳，在 `SidebarSort` 新增 `LatestGitCommit` 并持久化进 `UiLayoutState.sidebar_sort`，前端左侧监控栏与全部项目总览同步接通「最新 Git 提交」排序与悬停提交时间展示。
2. **双插件 AGY 入口中文更名与双宿真机终验（`13.2`）**：将 `projects-mgr` 的 `plugin.json` 与 `src/mcp/tools.rs` 入口标题统一改为「项目管理」，联动将 `F:\okzkx\agent-mgr` 的 `plugin.json` 与 `agent_mgr_mcp.rs` 入口标题统一改为「智能体管理」并重编更新两款 MCP 二进制，最终完成全仓测试、双宿 Release 构建及真机按最新 Git 提交排序的截图验收。

### 明确不碰什么（红线）

- 不改两款插件的内部唯一标识 `name`（保持 `projects-mgr` / `agent-mgr`）与既有工具名（`open_projects_mgr` / `open_agent_mgr`），避免破坏已有配置与调用协议。
- 绝不手工改写 `~/.gemini/config/config.json`；绝不破坏多宿主解耦边界或提交构建产物/临时截图进 Git。

## 结果

全段收官（2026-12-21）：步骤 13 全部 2 个分段（`13.1`～`13.2`，5 个小步）均已收官验收。纯 Rust 轻量探测已补齐 HEAD 最新提交时间戳 `last_commit_at`，左侧监控栏与全部项目总览均已支持可持久化的「最新 Git 提交」排序与悬停提交时间展示；`projects-mgr` 已将插件展示名与 MCP 入口标题统一更名为「项目管理」，联动仓库 `F:\okzkx\agent-mgr` 已更名为「智能体管理」并重编更新 `bin/agent-mgr-mcp.exe`（独立提交 `062e4fb`）；全仓 Clippy 零警告、128 项测试全绿、`GetAllPlugins` 实时插件发现及 2 视角真机排序截屏与 `WM_CLOSE` `ExitCode=0` 全部达标。

## 施工顺序

| 段 | 文件夹 | 计划做什么 | 实际结果 | 状态 |
|---|---|---|---|---|
| 13.1 | [13.1-最新Git提交时间探测与可持久化项目排序](13.1-最新Git提交时间探测与可持久化项目排序/README.md) | 补齐 `last_commit_at` 探测、新增 `LatestGitCommit` 排序与 `ui_state` 持久化并在前端侧栏与总览接通 | 已补齐最新提交时间探测、侧栏/总览排序与布局持久化，Clippy 零警告、单测与 `tsc` 全绿 | ✅ 收官 |
| 13.2 | [13.2-双插件AGY入口中文更名与双宿构建终验](13.2-双插件AGY入口中文更名与双宿构建终验/README.md) | 将 `Projects Mgr` 改为「项目管理」、联动将 `Agent Mgr` 改为「智能体管理」，重编双宿产物并完成真机审图终验 | 双插件已更名并更新 MCP 产物，Clippy 零警告、128 项测试与 2 视角真机排序审图及 `WM_CLOSE` `ExitCode=0` 全绿 | ✅ 收官 |

## 详细材料

- [施工计划：项目最新Git提交排序与插件中文入口更名](施工计划：项目最新Git提交排序与插件中文入口更名.md)
- [13.1 最新Git提交时间探测与可持久化项目排序](13.1-最新Git提交时间探测与可持久化项目排序/README.md)
- [13.2 双插件AGY入口中文更名与双宿构建终验](13.2-双插件AGY入口中文更名与双宿构建终验/README.md)
