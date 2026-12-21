# 施工计划：左侧多项目监控栏1比1移植agy-steps风格

以 `agy-steps` 的左侧监控栏为像素蓝本重做 `ProjectSidebar` 与 `shell.css` 侧栏样式，去掉笨重的阴影大卡片与双排大药丸，换成 3px 状态竖条高密度三行条与 28px 底部汇总脚栏，并打通待修复/Git 快捷直达；本段不修改右侧开发步骤视图。

> 状态：**✅ 已收官（2026-12-21）** ｜ 归属：[11.2 左侧多项目监控栏1比1移植agy-steps风格](README.md) ｜ 上级：[步骤 11](../README.md)

## 一、小步拆解与验收标准

### 11.2.1 1:1 移植 `agy-steps` 左侧监控栏结构与样式
- **打算怎么做**：对照 `F:\okzkx\agy-steps\ui\src\components\ProjectSidebar.tsx` 与 `styles.css` 重构 `ui/src/components/ProjectSidebar.tsx`、`ui/src/components/Icons.tsx` 与 `ui/src/styles/shell.css`（全量限定 `.pm-root`），落地 36px 精简顶头、25px 搜索框、20px 无框轻筛选条、扁平 `.pm-pc-card` + 3px 状态竖条、三行紧凑排版（状态点+名称+绿勾/步数比、48px 细进度条+%+`修N`+右对齐分支·脏数、下一段/当前步单行预览）、悬停渐变操作条、28px 底部汇总脚栏及拖拽条双击还原 `264px`。
- **验收标准**：`npm run typecheck` 通过，三套主题及 AGY 宿主变量下无硬编码死色（✅ 已于 `bd52367` 完成）。

### 11.2.2 接通侧栏快捷直达与工作台联调
- **打算怎么做**：在 `ui/src/ProjectsMgrWorkbench.tsx` 为 `ProjectSidebar` 接入 `lastUpdatedAt`、`onSelectProjectToGit`（切项目直达 Git 专题）与 `onSelectProjectToFixes`（切项目直达开发步骤待修复页签），并将默认侧栏宽度微调为 `268px`。
- **验收标准**：`npm run typecheck` 通过，侧栏交互回调完整无遗漏（✅ 已于 `1cb0bf0` 完成）。

### 11.2.3 前端构建与多宿主解耦检查
- **打算怎么做**：执行 `npm run typecheck && npm run build:all` 验证桌面端 `dist/index.html` 与 AGY 单文件 `dist/agy-app.html` 双产物正常产出，核验解耦红线与 CSS 作用域零违规。
- **验收标准**：构建全绿且解耦与作用域检查零违规（✅ `tauri_leaks=0 mcp_leaks=0 shell_unscoped=0`）。
