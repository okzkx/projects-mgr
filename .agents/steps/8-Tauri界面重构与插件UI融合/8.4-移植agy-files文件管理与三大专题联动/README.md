---
schema: agy-steps/v1
kind: segment
id: "8.4"
step: 8
title: 移植agy-files文件管理与三大专题联动
status: completed
status_label: "✅ 已收官"
summary: 移植 agy-files 目录树、多标签富预览编辑器与搜索面板统一三专题视觉，在 Tauri 中全链路打通统一导航栈、6 向双向跳转、左右分屏对照、全局项目总览与命令面板
---

# 8.4 移植agy-files文件管理与三大专题联动

> 状态：**✅ 已收官**（2026-12-21）｜ 上级：[步骤 8：Tauri界面重构与插件UI融合](../README.md)

## 计划

把本机 `agy-files` 插件的目录树、多标签富预览编辑与全文搜索界面一并移植进来让「开发步骤 / Git / 文件」三大专题视觉完全统一，并把跨专题统一导航栈、三专题 6 向双向跳转、左右主副分屏对照、多项目全部总览与统一命令面板在 Tauri 界面中彻底打通；本段暂不接入大模型设置与 AI 对话抽屉。

- **打算怎么做**：
  - 将现有 `src/files/` 安全目录与搜索引擎封装为 Tauri 命令，以 `.pane-files` 作用域移植 `agy-files` 的懒加载目录树（带 Git 状态角标与冒泡圆点）、多标签富预览编辑器（代码/Markdown/CSV/SVG/位图与 `Ctrl+S` 防覆盖保存）、`Ctrl+P` 快速开文件与 `Ctrl+Shift+F` 全文搜索。
  - 接入 `src/navigation.rs` 统一导航历史（`Alt+←`/`Alt+→`），完整打通步骤↔Git、步骤↔文件、Git↔文件全 6 条双向直达链路，并实现可拖拽左右主副分屏对照。
  - 在主壳内落地「全部项目总览」全局指挥台（`Ctrl+0`）、`Ctrl+Shift+P` 统一命令面板与 `Ctrl+K` 跨专题聚合检索，完成全链路真机端到端验收。
- **明确不碰什么**：本段只做纯本地文件管理与跨专题协同，不引入外部网络请求、大模型配置、技能中心或右侧 AI 对话抽屉（归 `8.5`）。

## 结果

已收官（2026-12-21）：
- **文件管理与多格式预览完整移植**：新增纯 Rust `src/service/files.rs`（10 项纯 JSON 方法、15 秒索引缓存、mtime 乐观锁防覆盖保存、UTF-8 精准切分全文搜索与 `.agents/steps` 回跳识别）及 10 条 Tauri 薄转发命令；以 `.pm-root .pane-files` 严格作用域移植懒加载目录树（带 Git 状态字母与祖先目录冒泡圆点、右键菜单与新建/重命名/定位）、多标签富预览编辑器（代码高亮、Markdown 渲染、CSV 表格、SVG/位图预览、行内编辑 `Ctrl+S` 保存与冲突拦截、`Ctrl+F` 查找）、`Ctrl+P` 快速定位与 `Ctrl+Shift+F` 全文搜索。
- **统一导航栈、6 向双向跳转与可拖拽左右分屏**：新增纯 Rust `src/service/navigation.rs` 并在 `WorkspaceService` 挂载 `NavigationHistory` 历史栈，同时为 Git 历史/详情与变更栏补充只读步骤徽章（`stepBadges`/`stepContext`）；打通步骤↔Git、步骤↔文件、Git↔文件全部 6 条双向直达链路、顶栏 `Alt+←`/`Alt+→` 前进后退以及可拖拽比例的左右主副分屏对照。
- **全局总览、命令面板与真机验收**：落地 `OverviewPane`（全部项目总览指挥台，5 项 KPI、6 态筛选、全量 Git Fetch 与三专题直达按钮）、`PaletteModal`（`Ctrl+Shift+P` 命令面板与 `Ctrl+K` 跨专题聚合检索）以及按 `HostBridge.shortcutProfile` 分档注册的全局快捷键；112 项测试、Clippy 零警告与零耦合审计全绿，浅色文件预览与米黄总览双视角 `1718×1122` 真机截图清晰达标。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
|---|---|---|---|
| 8.4.1 | 封装 `src/files/` 为 Tauri 命令，以 `.pane-files` 作用域移植 `agy-files` 目录树、多标签富预览编辑（`Ctrl+S` 防覆盖保存）、`Ctrl+P` 快速定位与 `Ctrl+Shift+F` 全文搜索 | 已完成纯 Rust `src/service/files.rs`、10 条 Tauri 薄命令及 `.pane-files` 隔离前端全家桶，补齐 4 项单测与契约断言 | `c6350de`（111 项测试与 Clippy 零警告通过） |
| 8.4.2 | 接入统一导航栈（`Alt+←`/`Alt+→`），打通步骤↔Git、步骤↔文件、Git↔文件全 6 向双向直达跳转并落地可拖拽左右主副分屏对照 | 已完成纯 Rust `src/service/navigation.rs`、Git 步骤徽章扩展、6 条双向跳转全链路与可拖拽左右分屏对照 | `830bfc1`（112 项测试与 Clippy 零警告通过） |
| 8.4.3 | 落地「全部项目总览」（`Ctrl+0`）、`Ctrl+Shift+P` 统一命令面板与 `Ctrl+K` 跨专题聚合检索，完成 6 向跳转与分屏真机端到端验收 | 已落地 `OverviewPane`、`PaletteModal`、双档快捷键与 `--open-file` 启动直达；完成零耦合审计及浅色/米黄双视角 `1718×1122` 真机截图核验 | `62fb791`（零耦合审计与双视角真机截图通过） |

## 详细材料

- [施工计划：移植agy-files文件管理与三大专题联动](施工计划：移植agy-files文件管理与三大专题联动.md)
- [步骤 8 总纲施工计划](../施工计划：Tauri界面重构与插件UI融合.md)
