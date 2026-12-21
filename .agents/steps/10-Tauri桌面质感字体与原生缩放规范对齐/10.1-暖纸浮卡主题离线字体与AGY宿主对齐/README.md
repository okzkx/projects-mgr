---
schema: agy-steps/v1
kind: segment
id: "10.1"
step: 10
title: 暖纸浮卡主题离线字体与AGY宿主对齐
status: completed
status_label: 已收官
summary: 升级默认浅色为暖纸浮卡主视觉并改用 color-mix 动态派生、去除点击粗黑焦点框、接入离线拉丁可变字体与防截断中文回退栈，并完成 AGY 双宿主题与字体能力门控
---

# 10.1 暖纸浮卡主题离线字体与AGY宿主对齐

> 状态：**✅ 已收官**（2026-12-21）｜ 上级：[步骤 10：Tauri桌面质感字体与原生缩放规范对齐](../README.md)

## 计划

把 `projects-mgr` 的基础配色、投影、焦点环、离线字体与 AGY 宿主主题跟随能力全面对齐用户级 `.agents` Tauri 视觉基线；本段不修改桌面缩放权限与原生 `set_zoom` 命令（归 `10.2`）。

- **打算怎么做**：
  - 将默认浅色主题升级为暖米画布（`#f8f4d8`）+ 象牙白浮卡（`#fcfcf3`）+ 暖亚麻边（`#ddd6b8`）+ 三层暖褐投影 + 深墨蓝主色（`#1b568e`），把全部状态徽章底色与代码块底色改为 `color-mix()` 动态派生，并补齐去鼠标点击粗黑框与 `:focus-visible` 柔和光环。
  - 安装 `@fontsource-variable/inter` 与 `@fontsource-variable/jetbrains-mono`，新增 `ui/src/styles/fonts.css` 仅引入两个拉丁可变 `.woff2`，把中文字体回退栈移到 `var()` 逗号外侧防止 AGY 宿主截断。
  - 扩展 `HostBridge` 增补 `canToggleTheme` / `canZoomUi` / `setUiZoom?`，在 AGY 模式下接入 `applyHostFonts`、`colorScheme`、`data-host="mcp"` 并自动隐藏手动主题切换。
- **明确不碰什么**：不引入无关语种大体积字体，不改变 AGY 单文件 CSP 零外链红线。

## 结果

已收官（2026-12-21）：已将默认浅色全面升级为暖纸浮卡主视觉（`#f8f4d8` 画布 + `#fcfcf3` 象牙白浮卡 + `#ddd6b8` 暖亚麻边 + 三层暖褐投影 + `#1b568e` 深墨蓝主色）与全量 `color-mix()` 动态派生并去除鼠标点击粗黑焦点框；已接入离线 Inter / JetBrains Mono 拉丁可变 `.woff2`（合计 `88.77 kB`）并将中文回退栈移至 `var()` 外侧；已在 `HostBridge` 补齐 `canToggleTheme`/`canZoomUi`/`setUiZoom?`，AGY 模式下自动接入 `applyHostFonts`/`colorScheme`/`data-host="mcp"` 并隐藏手动主题开关。`dist/agy-app.html` 为 `1,143.42 kB`（约 `1.09 MiB`）零外链，多宿主解耦审计与 119 项测试全绿。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
|---|---|---|---|
| 10.1.1 | 升级默认浅色为暖纸浮卡主视觉、全量切换 `color-mix()` 动态派生与去点击粗黑焦点框，并同步更新步骤自举测试计数 | 已落地暖纸浮卡色板、三层暖褐投影、`color-mix()` 动态派生与 `:focus-visible` 焦点环，WCAG 单测与 119 项测试全绿 | `ac41536` |
| 10.1.2 | 安装并仅打包 Inter / JetBrains Mono 拉丁可变 `.woff2`，将中文回退栈移出 `var()` 外侧并补齐排版特征 | 已接入 `ui/src/styles/fonts.css`（两份拉丁可变字体共 `88.77 kB`）、外置中文回退栈与编辑器禁连字，`dist/agy-app.html` 零外链 | `9249095` |
| 10.1.3 | 扩展 `HostBridge` 宿主能力标志，对齐 AGY `applyHostFonts` / `colorScheme` / `data-host` 并在插件端隐藏手动主题开关 | 已补齐 `canToggleTheme`/`canZoomUi`、`applyHostFonts`、`colorScheme`、`data-host` 并隐藏 AGY 手动主题开关，解耦审计全绿 | `945b66c` |

## 详细材料

- [施工计划：暖纸浮卡主题离线字体与AGY宿主对齐](施工计划：暖纸浮卡主题离线字体与AGY宿主对齐.md)
- [步骤 10 总纲施工计划](../施工计划：Tauri桌面质感字体与原生缩放规范对齐.md)
