---
schema: agy-steps/v1
kind: step
id: 10
title: Tauri桌面质感字体与原生缩放规范对齐
milestone: M10
status: in_progress
status_label: 施工中
summary: 对照用户级 .agents Tauri 桌面与 UI 规范补齐全部差距：落地暖纸浮卡浅色主视觉、color-mix 动态派生、去点击粗黑焦点框、离线拉丁可变字体与防截断中文回退栈、AGY 宿主能力门控、Tauri v2 权限及 80%–150% 原生 WebView 缩放并完成真机截屏与 WM_CLOSE 实测
updated_at: "2026-12-21"
docs:
  plans:
    - title: 施工计划：Tauri桌面质感字体与原生缩放规范对齐
      path: 施工计划：Tauri桌面质感字体与原生缩放规范对齐.md
---

# 步骤 10：Tauri 桌面质感字体与原生缩放规范对齐

> 状态：**🚧 施工中（2026-12-21）** ｜ 对应[执行路线图](../学习目标实现步骤.md)

将 `projects-mgr` 的桌面版与 AGY MCP App 双宿视觉和交互体验全面对齐用户级 `.agents` 的 Tauri 2 规范基线（暖纸浮卡浅色主视觉、动态 `color-mix()` 派生、去点击粗黑框、离线精选可变字体与防截断中文回退栈、AGY 宿主自动隐藏主题/缩放控件，以及桌面端 `80%–150%` 原生 `WebviewWindow::set_zoom` 缩放与 Tauri v2 权限补齐）；本步骤不改动纯 Rust 业务引擎契约，也不引入新的业务专题。

## 计划

### 为什么要做这一步

完成步骤 8～9 后，应用已实现 Tauri 桌面版与 AGY MCP App 双宿复用，但对照用户级 `~/.agents/rules/tauri-desktop-standards.md` 与 `tauri` Skill 体检仍存在 7 处明显差距：桌面默认浅色仍是刺眼纯白配亮蓝、代码块与暗色徽章存在硬编码死色、点击按钮出现原生粗黑框、未接入离线 Inter / JetBrains Mono 拉丁可变字体且中文回退被写进了 `var(--font-sans, ...)` 内侧会被 AGY 宿主截断、AGY 模式下顶栏仍暴露手动主题切换，且桌面端缺少基于原生 `WebviewWindow::set_zoom` 的 `80%–150%` 百分比缩放与对应 Tauri v2 权限。把这些基础质感与缩放体验一次对齐到位，桌面端与插件端才真正顺眼、耐看且符合统一规范。

### 总体打算怎么干

1. **暖纸浮卡主题、离线可变字体与 AGY 宿主对齐（`10.1`）**：将默认浅色升级为暖纸浮卡体系（`#f8f4d8` 画布 + `#fcfcf3` 象牙白浮卡 + `#ddd6b8` 暖亚麻边 + 三层暖褐投影 + `#1b568e` 深墨蓝主色），全量改用 `color-mix()` 动态派生并去除鼠标点击粗黑框；接入离线 `@fontsource-variable/inter` 与 `@fontsource-variable/jetbrains-mono` 仅拉丁子集（约 88.8 KB）并将中文回退链移出 `var()` 外侧；在 `HostBridge` 增补 `canToggleTheme` / `canZoomUi` / `setUiZoom`，AGY 模式下同步 `applyHostFonts`、`colorScheme`、`data-host` 并隐藏手动主题与缩放控件。
2. **桌面原生 WebView 缩放、权限补齐与真机终验（`10.2`）**：在 `capabilities/default.json` 补齐 `core:window:allow-destroy` 与 `core:webview:allow-set-webview-zoom`；在 `UiLayoutState` 持久化 `ui_zoom`（`0.8..=1.5` 默认 `1.0`）并在 `setup()` 阶段无闪烁恢复；通过原生 `WebviewWindow::set_zoom`（绝不用 CSS `zoom`）配合顶栏 `− / 100% / +` 胶囊与 `Ctrl+=` / `Ctrl+-` / `Ctrl+0` / `Ctrl+滚轮`（同时将全部项目总览迁至 `Ctrl+4`，使顶栏 4 专题连续为 `Ctrl+1..4`）提供顺滑锐利缩放；最后完成全仓回归、双宿构建、桌面 Release `100%` / `125%` 真机截屏、`WM_CLOSE` 点 `X` 3 秒退出实测与 AGY 双主题核验。

### 明确不碰什么（红线）

- 桌面端严禁用 CSS `zoom` 替代原生 `WebviewWindow::set_zoom`；严禁在 React 偏好加载完成前覆盖 Rust `setup()` 已恢复的缩放导致启动闪烁。
- 离线字体严禁整包引入多语种 CSS 导致 AGY 单文件 `dist/agy-app.html` 体积暴涨，必须仅打包两个拉丁可变 `.woff2`。
- 严禁破坏纯 Rust 核心零 `tauri::*` 耦合与前端 `@tauri-apps/`、`@modelcontextprotocol/ext-apps` 隔离边界。

## 结果

施工中（2026-12-21）：分段 `10.1`（暖纸浮卡浅色主视觉、离线拉丁可变字体与 AGY 宿主门控）已收官验收，即将推进分段 `10.2`（桌面原生 WebView 缩放、Tauri v2 权限补齐与真机终验）。

## 施工顺序

| 段 | 文件夹 | 计划做什么 | 实际结果 | 状态 |
|---|---|---|---|---|
| 10.1 | [10.1-暖纸浮卡主题离线字体与AGY宿主对齐](10.1-暖纸浮卡主题离线字体与AGY宿主对齐/README.md) | 落地暖纸浮卡浅色主视觉、`color-mix()` 动态派生、去点击黑框、离线拉丁可变字体与防截断中文回退栈，以及 AGY 宿主字体/主题门控 | 已落地暖纸浮卡色板、88.77 kB 拉丁可变字体、防截断中文回退栈与 AGY 宿主门控（隐藏手动主题开关），`dist/agy-app.html` 约 1.09 MiB 零外链，119 项测试全绿 | ✅ 收官 |
| 10.2 | [10.2-桌面原生WebView缩放权限补齐与真机终验](10.2-桌面原生WebView缩放权限补齐与真机终验/README.md) | 补齐 Tauri v2 缩放/关窗权限、`ui_zoom` 持久化、原生 `WebviewWindow::set_zoom` 顶栏胶囊与快捷键滚轮，完成真机 `100%/125%` 截屏、`WM_CLOSE` 与 AGY 终验 | 尚未开工 | ⬜ 待开工 |

## 详细材料

- [施工计划：Tauri桌面质感字体与原生缩放规范对齐](施工计划：Tauri桌面质感字体与原生缩放规范对齐.md)
- [10.1 暖纸浮卡主题离线字体与AGY宿主对齐](10.1-暖纸浮卡主题离线字体与AGY宿主对齐/README.md)
- [10.2 桌面原生WebView缩放权限补齐与真机终验](10.2-桌面原生WebView缩放权限补齐与真机终验/README.md)
