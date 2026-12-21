---
schema: agy-steps/v1
kind: segment
id: "11.3"
step: 11
title: 右侧步骤详情与专题子视图1比1移植及双宿真机终验
status: completed
status_label: 已收官
summary: 1:1 移植 agy-steps 右侧 StepDetailView（根治内联段空白、正文压扁、反引号原样渲染与提交 SHA 重复）及路线图/修复/拓展/笔记子视图，并完成双宿构建与样式作用域体检
---

# 11.3 右侧步骤详情与专题子视图1比1移植及双宿真机终验

> 状态：**✅ 已收官**（2026-12-21）｜ 上级：[步骤 11：深度1比1移植agy-steps前端组件样式与渲染缺陷根治](../README.md)

## 计划

把开发步骤右侧详情页与四个子视图 1:1 对齐 `agy-steps` 的组件结构与 CSS 质感，彻底修掉实机暴露的内联分段空白、正文卡片压扁、反引号原样输出和提交 SHA 重复渲染，并验证双宿构建、多宿主解耦与 `.pm-root .pane-steps` 作用域零违规（整步 6 视角 Release 真机审图统一在追加段 `11.4.3` 执行）。

- **打算怎么做**：
  - 新增 `renderInlineMarkdownSafe` 与 `DocReader` 嵌入式模式，1:1 重构 `StepDetailView.tsx` 与 `steps-workbench.css`（补齐 `flex-shrink: 0`、两位步号头部、三页签含嵌入式 `完整 README` 与分类 `计划与笔记`、分段展开必显计划与结果绝不空白、全宽 `.task-row` 去重提交芯片与原地展开 commit 正文抽屉）。
  - 对齐 `agy-steps` 精修 `RoadmapView`（聚焦卡融入 Hero 卡）、`FixesView`（可点击 KPI + 折叠卡片）、`ExtensionsView`（折叠卡片 + Markdown 正文）、`DocsHubView`（四色比例条 Hero + 可折叠分组卡）与 `StepsPane` 37px 顶部子导航条。
  - 跑通 `npm run typecheck && npm run build:all` 与多宿主解耦及 `.pm-root .pane-steps` 作用域检查。
- **明确不碰什么**：不提交临时截图与构建产物进 Git；不破坏 AGY 宿主门控与桌面原生缩放。

## 结果

已收官（2026-12-21）：已 1:1 完成右侧 `StepDetailView`、行内 Markdown 安全渲染、嵌入式 `DocReader` 及 `RoadmapView`/`FixesView`/`ExtensionsView`/`DocsHubView` 与 37px 顶部子导航条重构，彻底消除内联分段展开空白、正文卡片被 Flexbox 压扁、原样反引号打印与提交 SHA 重复显示；`npm run typecheck && npm run build:all` 双宿构建全绿，`tauri_leaks=0 mcp_leaks=0 steps_unscoped=0`。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
|---|---|---|---|
| 11.3.1 | 新增 `renderInlineMarkdownSafe` 与嵌入式 `DocReader`，1:1 移植 `StepDetailView` 并根治内联段空白、正文压扁、反引号与重复 SHA 缺陷 | 已落地安全行内渲染、三页签（含嵌入式 README 与分组笔记）、`flex-shrink: 0`、内联段必显计划与结果、全宽 `.task-row` 与提交正文抽屉 | `b844460` |
| 11.3.2 | 1:1 对齐 `agy-steps` 精修 `RoadmapView`、`FixesView`、`ExtensionsView`、`DocsHubView` 与 `StepsPane` 子导航条样式 | 已融合聚焦卡进统一 Hero 卡、改用两位步号与文档微芯片、改用可点击 KPI 与手风琴卡片及四色比例条，并收紧子导航条至 37px | `01a3ce1` |
| 11.3.3 | 跑通 `npm run typecheck && npm run build:all` 与多宿主解耦及 `.pm-root .pane-steps` 样式作用域体检（整步 6 视角 Release 真机审图统一在 `11.4.3` 执行） | 桌面版 `dist/index.html` 与 AGY 单文件 `dist/agy-app.html`（1.20 MB）全绿，`tauri_leaks=0 mcp_leaks=0 steps_unscoped=0` | 本段收官验证通过 |

## 详细材料

- [施工计划：右侧步骤详情与专题子视图1比1移植及双宿真机终验](施工计划：右侧步骤详情与专题子视图1比1移植及双宿真机终验.md)
- [步骤 11 总纲施工计划](../施工计划：深度1比1移植agy-steps前端组件样式与渲染缺陷根治.md)
