---
schema: agy-steps/v1
kind: segment
id: "18.3"
step: 18
title: 全链路丝滑交互过渡与微动效闭环
status: planned
status_label: 待开工
summary: 补齐零依赖 usePresence/useRetainedValue 原语覆盖全站弹层抽屉菜单气泡与 Toast 双态入退场、页签滑移指示器与面板淡入、Grid 折叠展开、侧栏拖拽隔离与主题渐变、原地成功确认与里程碑扫光及全局减动效降级，完成双宿构建与真机终验
plan_doc: ../施工计划：仓库克隆支持与Tauri交互规范全面对齐.md
---

# 18.3 全链路丝滑交互过渡与微动效闭环

> 状态：**⬜ 待开工**（2026-12-31 已立案）｜ 上级：[步骤 18：仓库克隆支持与 Tauri 交互规范全面对齐](../README.md)

## 计划

对照 `/tauri` 规范第 9 节「全链路丝滑微动效、进出场过渡与完成反馈」，系统消除全应用所有「打开生硬、关闭秒闪、折叠瞬跳、反馈全丢 Toast」的交互断点，确保只驱动合成属性与 CSS Grid 轨道、全部可中断且严格兼容 `prefers-reduced-motion: reduce`，最后完成内置浏览器交互核验、双宿 Release 构建与多主题真机审图及 `WM_CLOSE` 终验。

### 打算怎么做

1. 新增零依赖动效工具 `ui/src/utils/usePresence.ts`（`usePresence` 含 `animateOnMount`、`useRetainedValue`、`useTransientFeedback` 及减动效快路径），为全部 7 个模态框、2 个抽屉、全局右键菜单（含按翻转方向动态 `--pop-origin`）、3 个下拉气泡、技能预检横幅与 Toast 通知栈补齐可中断双态入/退场过渡与退场 `aria-hidden`。
2. 为顶栏专题 Tab 与弹窗分段控件补齐 `ResizeObserver` 测量滑移指示器 `.pm-tab-indicator` 与内容区轻淡入短位移（不销毁保活专题草稿）；将开发步骤分段手风琴、已收官步骤折叠、提交正文抽屉、Git 四态分组、克隆高级选项与侧栏搜索条改造为 Grid `0fr ↔ 1fr` 平滑展开与旋转箭头；补齐侧栏收展过渡与手动拖拽 `.is-resizing` 隔离，以及切主题瞬间 `.is-theme-switching` 平滑渐变（260ms 自动移除）。
3. 落地操作成功原地确认（文件保存 `✓ 已保存`、路径/SHA/代码块复制 `✓ 已复制`、测试连接与清理缓存原地确认、新增/克隆项目卡片 `.is-arriving` + `.card-just-succeeded` 轻绿描边）与里程碑达成边沿触发扫光（路线图 100% 跃迁触发一次），并补齐全局 `@media (prefers-reduced-motion: reduce)` 无障碍降级。
4. 跑通全仓静态检查、解耦与 `.pm-root` 作用域审计、`cargo clippy`、`cargo test --workspace`，通过内置浏览器连接本地 Vite 实测克隆交互、三主题与全链路动效，再执行 `npm run build:release` 完成双宿增量构建与多主题真机审图及 `WM_CLOSE` 3 秒退出终验。

### 明确不碰什么

- 严禁引入重型第三方动画库，严禁动画驱动 `height`/`top`/`left` 或常驻全站 `* { transition }` / `will-change`。
- 数据写入必须在点击瞬间发起，绝不为动画延迟落盘；里程碑扫光严格边沿触发，刷新或初始即 100% 不重放。
- 严禁把临时真机截图或构建产物（`target/`、`dist/`）提交进 Git。

## 结果

尚未开工（2026-12-31 已立案）。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
|---|---|---|---|
| 18.3.1 | 落地零依赖 `usePresence`/`useRetainedValue` 动效原语，为全站 7 个模态框、2 个抽屉、右键菜单、3 个下拉气泡、预检横幅与 Toast 通知栈补齐可中断双态入/退场过渡 | 尚未开工 | 待施工 |
| 18.3.2 | 落地顶栏与分段滑移指示器、保活内容轻淡入、Grid `0fr ↔ 1fr` 手风琴与折叠展开、侧栏拖拽 `.is-resizing` 隔离及切主题 `.is-theme-switching` 平滑渐变 | 尚未开工 | 待施工 |
| 18.3.3 | 落地文件保存/复制/测试/清缓存原地成功确认、新增/克隆项目落位高亮、100% 里程碑边沿扫光与全局 `prefers-reduced-motion: reduce` 无障碍降级 | 尚未开工 | 待施工 |
| 18.3.4 | 全仓回归测试、多宿主解耦与 `.pm-root` 审计、内置浏览器交互实测、双宿增量 Release 构建与多主题真机审图及 `WM_CLOSE` 退出终验 | 尚未开工 | 待施工 |

## 详细材料

- [施工计划：仓库克隆支持与Tauri交互规范全面对齐](../施工计划：仓库克隆支持与Tauri交互规范全面对齐.md)
- [步骤 18 README](../README.md)
