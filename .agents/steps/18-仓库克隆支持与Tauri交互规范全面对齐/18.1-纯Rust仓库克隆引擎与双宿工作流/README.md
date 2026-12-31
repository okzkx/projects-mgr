---
schema: agy-steps/v1
kind: segment
id: "18.1"
step: 18
title: 纯Rust仓库克隆引擎与双宿工作流
status: completed
status_label: 收官
summary: 落地纯 Rust 非阻塞 git clone 后台执行器（URL 校验/凭据脱敏/实时进度/取消清理/自动加监控），接通 Tauri、AGY MCP、CLI 与命令面板，并升级 AddProjectModal 为添加本地项目与克隆 Git 仓库双模式弹窗
plan_doc: ../施工计划：仓库克隆支持与Tauri交互规范全面对齐.md
---

# 18.1 纯 Rust 仓库克隆引擎与双宿工作流

> 状态：**✅ 收官（2026-12-31）** ｜ 上级：[步骤 18：仓库克隆支持与 Tauri 交互规范全面对齐](../README.md)

## 计划

把「克隆 Git 远程仓库并自动加入监控」完整落地到纯 Rust 核心、Tauri 桌面端、AGY MCP 插件、纯 Rust CLI 和前端双模式弹窗中，为后续交互体验全面升级提供真实高频场景验证，本段暂不改动主题配色与全站其余弹窗动效。

### 打算怎么做

1. 在 `src/git/clone.rs` 与 `src/service/clone.rs` 实现纯 Rust 仓库克隆引擎与非阻塞后台任务调度（支持 HTTPS/SSH/本地仓库地址校验与防 `-` 参数注入、自动推导目录名与凭据脱敏、解析 `git clone --progress` 实时阶段与进度百分比、`CREATE_NO_WINDOW` 防黑框、取消杀进程树、失败自动清理半成品目录、克隆完成后自动 `add_project` 加入监控），同步更新自举步骤计数测试并补齐本地裸仓库端到端单测。
2. 将 `workspace_clone_start/status/cancel` 接入 Tauri 薄命令、AGY MCP app-only 工具（`pm_workspace_clone_start/status/cancel`）、CLI `clone` 子命令、命令面板「克隆 Git 远程仓库」与前端双宿 `Transport`，补齐 MCP 集成测试。
3. 将 `AddProjectModal` 升级为「添加本地项目 / 克隆 Git 仓库」双模式弹窗（粘贴 URL 自动推导文件夹名与落盘路径预览、智能默认父目录 + 原生文件夹选择器、可折叠分支/浅克隆/递归子模块选项、实时进度条与输出日志、取消按钮、成功后自动选中并高亮新项目），并在侧栏空态、侧栏右键菜单与命令面板补齐直达入口。

### 明确不碰什么

- 不允许在日志、状态 DTO 或错误文案中回显 URL 凭据；不允许未经过 `--` 分隔直接把用户输入传给 `git clone`。
- 失败或取消时绝不删除用户原本已存在的目录。
- 不在本段改动 `ThemeId` / `clean_white` 与全站其余弹窗动效（归 `18.2` / `18.3`）。

## 结果

已全量落地纯 Rust 仓库克隆引擎、双宿/CLI 接口与前端双模式克隆工作流，并通过全仓回归验证：

1. **纯 Rust 非阻塞克隆引擎与调度器（`18.1.1`，`633285b`）**：新增 `src/git/clone.rs` 与 `src/service/clone.rs` 并接入 `WorkspaceService`，实现 URL 校验防 `-` 参数注入、目录名自动推导、URL 凭据脱敏、`git clone --progress` 实时阶段与百分比解析、Windows `CREATE_NO_WINDOW` 双管道排空、取消杀进程树与失败残余目录清理，以及克隆完成后自动 `add_project` 加入监控。
2. **双宿、CLI 与命令面板贯通（`18.1.2`，`7e69ef2`）**：接通 Tauri 薄命令 `workspace_clone_start/status/cancel`、AGY MCP app-only 工具 `pm_workspace_clone_start/status/cancel`、CLI `clone` 子命令（支持 `--name`/`--branch`/`--depth`/`--recurse-submodules`/`--no-add`/`--json`）、命令面板 `open_clone_repo` 动作及前端双宿 `Transport`，补齐离线裸仓库 MCP 与 CLI 端到端集成测试。
3. **双模式克隆弹窗与全入口落地（`18.1.3`，`879816e`）**：将 `AddProjectModal` 升级为「添加本地项目 / 克隆 Git 仓库」双模式弹窗（URL 自动推导目录名与落盘位置预览、智能默认父目录与记忆、可折叠高级选项、非阻塞进度条与实时日志、取消按钮），并在侧栏空态/右键菜单、总览指挥台与命令面板补齐直达入口；`tsc`、`npm run build:all`、`cargo clippy --workspace` 0 警告与全仓测试全绿。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
|---|---|---|---|
| 18.1.1 | 落地纯 Rust `src/git/clone.rs` 与非阻塞 `GitCloneRunner`（URL 校验/脱敏/实时进度/取消清理/自动加入监控），更新自举步骤计数测试并补齐本地裸仓库端到端单测 | 已完成；纯 Rust 克隆引擎与调度器落地，Clippy 0 警告、134 项核心单测与 4 项步骤自举测试全绿 | `633285b` |
| 18.1.2 | 接通 Tauri 薄命令、AGY MCP app-only 工具、CLI `clone` 子命令、命令面板条目与前端双宿 `Transport`，补齐 MCP 与 CLI 集成测试 | 已完成；双宿与 CLI `clone` 全链路打通，4 项 MCP/CLI 端到端集成测试与 `tsc` 全绿 | `7e69ef2` |
| 18.1.3 | 升级 `AddProjectModal` 为添加本地项目/克隆 Git 仓库双模式弹窗（路径预览、智能父目录、可折叠高级选项、实时进度与取消），补齐侧栏与命令面板直达入口 | 已完成；双模式克隆弹窗与全入口落地，双宿构建（`agy-app.html` 1.24 MiB）与全仓测试全绿 | `879816e` |

## 详细材料

- [施工计划：仓库克隆支持与Tauri交互规范全面对齐](../施工计划：仓库克隆支持与Tauri交互规范全面对齐.md)
- [步骤 18 README](../README.md)
