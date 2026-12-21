---
schema: agy-steps/v1
kind: segment
id: "11.2"
step: 11
title: 左侧多项目监控栏1比1移植agy-steps风格
status: completed
status_label: 已收官
summary: 按 agy-steps 视觉与交互 1:1 重构左侧 ProjectSidebar 与 shell.css 样式（3px 状态竖条、20px 单排轻筛选、三行进度/分支/下一段标题预览与 28px 底部汇总脚栏），并接通快捷直达回调
---

# 11.2 左侧多项目监控栏1比1移植agy-steps风格

> 状态：**✅ 已收官**（2026-12-21）｜ 上级：[步骤 11：深度1比1移植agy-steps前端组件样式与渲染缺陷根治](../README.md)

## 计划

把 `projects-mgr` 的左侧多项目监控栏按 `agy-steps` 的高密度克制风格 1:1 精修重写，同时保留并顺畅融合多项目 Git 分支/改动快捷直达与添加/扫描/导入功能；本段不改动右侧开发步骤子视图。

- **打算怎么做**：
  - 按 `agy-steps` 的 `ProjectSidebar.tsx` 与 `styles.css` 重构 `ui/src/components/ProjectSidebar.tsx` 和 `ui/src/styles/shell.css`（严格限定 `.pm-root`）：25px 搜索框、20px 无框轻筛选条、无重阴影的扁平项目条 + 3px 左侧状态竖条、三行信息排版（项目名+绿勾/步数比、48px 进度条+%+红色 `修N`+右对齐分支·改动数、下一段/当前步标题单行预览）、悬停渐变操作按钮以及 28px 底部汇总脚栏与双击还原 264px 宽。
  - 在 `ProjectsMgrWorkbench.tsx` 接通点 `修N` 直跳该项目待修复页签、点分支直跳该项目 Git 专题与 `lastUpdatedAt` 刷新时间展示。
  - 跑通 `npm run typecheck && npm run build:all` 与多宿主解耦、命名空间审计。
- **明确不碰什么**：不删除添加/扫目录/导入旧插件弹窗与移除撤销能力；不泄露任何全局 CSS。

## 结果

已收官（2026-12-21）：已 1:1 移植 `agy-steps` 高密度左侧多项目监控栏（36px 顶头、25px 搜索框、20px 无框轻筛选条、3px 左侧状态竖条扁平卡片、三行进度/分支/下一段标题预览、悬停渐变操作组与 28px 底部汇总脚栏），并在主工作台接通点击待修/Git 分支快捷直达与默认 268px 侧栏宽；`npm run typecheck && npm run build:all` 双宿构建全绿，多宿主解耦与 `.pm-root` CSS 作用域审计零违规。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
|---|---|---|---|
| 11.2.1 | 1:1 移植 `agy-steps` 左侧 `ProjectSidebar` 组件与 `.pm-root` 限定样式（3px 竖条、单排轻筛选、三行摘要与底栏脚条） | 已重写 `ProjectSidebar.tsx`、`Icons.tsx` 与 `shell.css`，全量锁定在 `.pm-root` 命名空间并通过 `tsc --noEmit` | `bd52367` |
| 11.2.2 | 在 `ProjectsMgrWorkbench.tsx` 接通点击 `修N` 直达待修复、点击分支直达 Git 与刷新时间透传，校对三主题与 AGY 变量兼容 | 已接入 `lastUpdatedAt`、`onSelectProjectToGit`、`onSelectProjectToFixes` 与 268px 默认侧栏宽 | `1cb0bf0` |
| 11.2.3 | 执行 `npm run typecheck && npm run build:all` 与多宿主解耦及 CSS 命名空间审计 | 桌面版 `dist/index.html` 与 AGY 单文件 `dist/agy-app.html`（1.16 MB）全绿，`tauri_leaks=0 mcp_leaks=0 shell_unscoped=0` | 本段收官验证通过 |

## 详细材料

- [施工计划：左侧多项目监控栏1比1移植agy-steps风格](施工计划：左侧多项目监控栏1比1移植agy-steps风格.md)
- [步骤 11 总纲施工计划](../施工计划：深度1比1移植agy-steps前端组件样式与渲染缺陷根治.md)
