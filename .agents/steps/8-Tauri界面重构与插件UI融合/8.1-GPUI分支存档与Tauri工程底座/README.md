---
schema: agy-steps/v1
kind: segment
id: "8.1"
step: 8
title: GPUI分支存档与Tauri工程底座
status: completed
status_label: 收官
summary: 先把完整 GPUI 版本存档到独立分支，剥离纯 Rust 内核依赖并立起与框架解耦的业务服务层，搭建 Tauri v2 + React/Vite 工程底座、前端 Transport/HostBridge 抽象与容器化多项目主壳
---

# 8.1 GPUI分支存档与Tauri工程底座

> 状态：**✅ 收官**（2026-12-21）｜ 上级：[步骤 8：Tauri界面重构与插件UI融合](../README.md)

## 计划

先把当前完整收官的 GPUI 版本安全存档到 `archive/gpui` 分支，剥离纯 Rust 业务内核里残留的零星 GPUI 依赖并立起独立于 Tauri 的业务服务层，再搭建 Tauri v2 + React/Vite 桌面底座、前端 `Transport`/`HostBridge` 双抽象与容器化多项目工作台主壳，为后续 `8.2`～`8.5` 逐专题移植插件界面及未来平滑适配 AGY / DSH / Codex 等多宿主插件打牢地基；本段不实现三大专题的完整业务页面。

- **打算怎么做**：
  - 先基于当前 GPUI 终版提交创建永久存档分支 `archive/gpui`，把跨层引用的主题枚举、步骤子页签枚举和纯状态结构迁出 `src/ui/`，剥离语法高亮模块对 GPUI 样式的依赖，并更新自举集成测试里硬编码的步骤数与外置拓展数断言，确保纯 Rust 核心独立编译测试全绿。
  - 移除 `gpui`/`gpui_platform` 依赖，在后端立起零 `tauri::` 反向耦合的纯 Rust 业务服务层（统一 JSON 契约 + 双模事件推送/状态指纹探针），Tauri 命令仅做薄转发并保留命令行启动参数与 `--self-check` 自检；在前端搭建 React 19 + TypeScript + Vite 工程及 `Transport` 通信层、`HostBridge` 宿主桥接层。
  - 落地容器化可嵌入的工作台主壳（根组件按父容器 `100%` 自适应、CSS 锁死 `.pm-root` 零全局标签污染、兼容标准 React 与外部主题变量注入），包含顶栏、可拖拽左侧多项目监控栏、布局状态记忆与三套主题切换框架，完成 Tauri 窗体首次真机启动核验。
- **明确不碰什么**：本段不落地三大专题完整业务界面（分别归 `8.2`～`8.4`），不接入大模型界面与 AI 对话抽屉（归 `8.5`），也不直接编写 AGY / DSH / Codex 插件打包脚本（留存外置拓展 `#3` 与 `#6`）。

## 结果

已收官（2026-12-21）：
- 基于 GPUI M7 终版提交 `cd9e3be` 创建本地永久存档分支 `archive/gpui`，完整剥离纯 Rust 内核与测试中的 GPUI/`src/ui/` 耦合，完成 Cargo Workspace 双包架构（根纯 Rust 核心库 `projects-mgr` 零 `tauri::`/零 `gpui` + `src-tauri/` 桌面薄转发壳）与纯 Rust `WorkspaceService`（支持主动事件推送与轻量 `state_signature` 探针双模同步）。
- 搭建 React 19 + TypeScript + Vite 前端工程与 `Transport` / `HostBridge` 双抽象层，落地完全锁死在 `.pm-root` 作用域的三套主题（默认清爽浅色、深色、米黄羊皮纸）、容器化统一主壳与高密度左侧多项目监控栏（搜索、6 态筛选、4 维排序、置顶、添加/两层扫描/旧插件只读导入及撤销移除）。
- 全仓 `npm run typecheck`、`npm run build`、`cargo clippy --workspace --all-targets -- -D warnings` 与 `cargo test --workspace`（101 项）全绿，架构解耦审计 0 违规；Windows 125% DPI 真机启动 Tauri 窗体与全量截图核验清晰无错位，`ui_state.json` 准确落盘恢复。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
|---|---|---|---|
| 8.1.1 | 基于 GPUI 终版创建 `archive/gpui` 存档分支，剥离纯 Rust 内核与测试中残余的 GPUI / `src/ui/` 依赖并同步更新自举测试旧步骤数与拓展数硬编码，确保核心业务零 GPUI 依赖全绿 | 本地 `archive/gpui` 精准指向 `cd9e3be`，主题/快捷键/步骤状态/文件树状态/命令面板引擎全部迁入纯 Rust 模块，106 项测试与 Clippy 零警告全绿 | `743e756` |
| 8.1.2 | 移除 GPUI 依赖并建立纯 Rust 业务服务层（零 `tauri::` 渗入、含推送与状态指纹双模），搭建 Tauri v2 薄转发后端、React/Vite 前端与 `Transport`/`HostBridge` 双抽象并打通多项目清册与监听 | 重构为 Cargo Workspace 双包架构，落地 `src/service/workspace.rs`、`src-tauri/` 薄转发命令与 `TauriTransport`/`TauriHostBridge`，101 项测试、`--self-check` 与解耦审计全绿 | `3417936` |
| 8.1.3 | 落地容器化无全局样式污染的桌面主壳（接收 `Transport`/`HostBridge`、`100%` 父容器自适应）、左侧多项目监控栏、布局状态记忆与支持外部接管的三套主题框架，完成 Tauri 首次真机启动验收 | 落地 `.pm-root` 三套主题、顶栏/左侧多项目监控栏/三页签添加弹窗/状态栏与防抖落盘，125% DPI 真机启动截图核验清晰无错位 | `bee9dc6` |

## 详细材料

- [施工计划：GPUI分支存档与Tauri工程底座](施工计划：GPUI分支存档与Tauri工程底座.md)
- [步骤 8 总纲施工计划](../施工计划：Tauri界面重构与插件UI融合.md)
