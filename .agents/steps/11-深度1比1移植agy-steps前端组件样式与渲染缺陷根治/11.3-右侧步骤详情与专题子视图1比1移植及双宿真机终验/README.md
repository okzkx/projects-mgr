---
schema: agy-steps/v1
kind: segment
id: "11.3"
step: 11
title: 右侧步骤详情与专题子视图1比1移植及双宿真机终验
status: planned
status_label: 待开工
summary: 1:1 移植 agy-steps 右侧 StepDetailView（根治内联段空白、正文压扁、反引号原样渲染与提交 SHA 重复）及路线图/修复/拓展/笔记子视图，并完成 projects-mgr 与 bevy 19.3 双宿真机截屏及 WM_CLOSE 终验
---

# 11.3 右侧步骤详情与专题子视图1比1移植及双宿真机终验

> 状态：**⬜ 待开工**（2026-12-21 已立案）｜ 上级：[步骤 11：深度1比1移植agy-steps前端组件样式与渲染缺陷根治](../README.md)

## 计划

把开发步骤右侧详情页与四个子视图 1:1 对齐 `agy-steps` 的组件结构与 CSS 质感，彻底修掉实机暴露的内联分段空白、正文卡片压扁、反引号原样输出和提交 SHA 重复渲染，并通过 `projects-mgr` 与 `bevy` 步骤 19（展开 `19.3`）完成桌面 Release 与 AGY 单文件双宿真机终验。

- **打算怎么做**：
  - 新增 `renderInlineMarkdownSafe` 与 `DocReader` 嵌入式模式，1:1 重构 `StepDetailView.tsx` 与 `steps-workbench.css`（补齐 `flex-shrink: 0`、两位步号头部、三页签含嵌入式 `完整 README` 与分类 `计划与笔记`、分段展开必显计划与结果绝不空白、全宽 `.task-row` 去重提交芯片与原地展开 commit 正文抽屉）。
  - 对齐 `agy-steps` 精修 `RoadmapView`（聚焦卡融入 Hero 卡）、`FixesView`（可点击 KPI + 折叠卡片）、`ExtensionsView`（折叠卡片 + Markdown 正文）、`DocsHubView`（四色比例条 Hero + 可折叠分组卡）与 `StepsPane` 37px 顶部子导航条。
  - 全仓回归并重编双宿 Release 产物，完成桌面 Release（`projects-mgr` 与 `bevy` + `WM_CLOSE` `ExitCode=0`）与 AGY 单文件（`projects-mgr` 浅色、`bevy 19.3` 展开核验、深色窄栏）共 5 张实机截屏审图终验。
- **明确不碰什么**：不提交临时截图与构建产物进 Git；不破坏 AGY 宿主门控与桌面原生缩放。

## 结果

尚未开工（2026-12-21 已立案）。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
|---|---|---|---|
| 11.3.1 | 新增 `renderInlineMarkdownSafe` 与嵌入式 `DocReader`，1:1 移植 `StepDetailView` 并根治内联段空白、正文压扁、反引号与重复 SHA 缺陷 | 尚未开工 | 待施工 |
| 11.3.2 | 1:1 对齐 `agy-steps` 精修 `RoadmapView`、`FixesView`、`ExtensionsView`、`DocsHubView` 与 `StepsPane` 子导航条样式 | 尚未开工 | 待施工 |
| 11.3.3 | 跑通 `npm run typecheck && npm run build:all` 与多宿主解耦及 `.pm-root .pane-steps` 样式作用域体检（整步 6 视角 Release 真机审图统一在 `11.4.3` 执行） | 尚未开工 | 待施工 |

## 详细材料

- [施工计划：右侧步骤详情与专题子视图1比1移植及双宿真机终验](施工计划：右侧步骤详情与专题子视图1比1移植及双宿真机终验.md)
- [步骤 11 总纲施工计划](../施工计划：深度1比1移植agy-steps前端组件样式与渲染缺陷根治.md)
