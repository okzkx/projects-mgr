---
schema: agy-steps/v1
kind: segment
id: "10.2"
step: 10
title: 桌面原生WebView缩放权限补齐与真机终验
status: completed
status_label: 已收官
summary: 补齐 Tauri v2 缩放与关窗权限、持久化 ui_zoom 并落地原生 WebviewWindow::set_zoom（80%–150%）顶栏胶囊与快捷键滚轮，完成真机 100%/125% 截屏、WM_CLOSE 关闭与 AGY 双宿终验
---

# 10.2 桌面原生WebView缩放权限补齐与真机终验

> 状态：**✅ 已收官**（2026-12-21 已验收）｜ 上级：[步骤 10：Tauri桌面质感字体与原生缩放规范对齐](../README.md)

## 计划

严格按照用户级 Tauri 桌面规范落地 `80%–150%` 原生 WebView 缩放（绝不用 CSS `zoom` 替代）与 `capabilities/default.json` 必配权限，并通过真实编译出的桌面 Release `.exe` 与 AGY 单文件插件完成全套实机验收；本段不改动业务专题数据契约。

- **打算怎么做**：
  - 在 `src-tauri/capabilities/default.json` 补齐 `core:window:allow-destroy` 与 `core:webview:allow-set-webview-zoom`；在 `UiLayoutState` 新增并钳位持久化 `ui_zoom: f64`（`0.8..=1.5` 默认 `1.0`）；在 `src-tauri/src/lib.rs` 实现 `set_ui_zoom` 与 `force_close_window` 并在 `setup()` 恢复缩放；将总览顺移至 `Ctrl+4`，把 `Ctrl+=` / `Ctrl+-` / `Ctrl+0` 分配给桌面原生缩放并接入命令面板。
  - 在 `TauriHostBridge` 对接 `set_ui_zoom`，在 `TopBar`（仅桌面 `canZoomUi` 为真时显示，AGY 自动隐藏）渲染 `− / 100% / +` 缩放胶囊与预设下拉，并在 `ProjectsMgrWorkbench` 加 `prefsLoaded && canZoomUi` 防启动闪烁门控及 `Ctrl+滚轮`（图片预览自动避让）。
  - 全仓回归并构建双宿 Release 产物，完成桌面 `100%` 与 `125%` 真机截屏审图、`WM_CLOSE` 点 `X` 3 秒 `ExitCode=0` 实测，以及 AGY 单文件浅/深主题实机核验。
- **明确不碰什么**：禁用 CSS `zoom` 替代原生缩放；严禁把临时截图提交进 Git。

## 结果

已于 2026-12-21 全量收官并通过真机实测：

- **Tauri v2 权限与原生缩放底座（`10.2.1`）**：在 `src-tauri/capabilities/default.json` 补齐 `core:window:allow-destroy` 与 `core:webview:allow-set-webview-zoom`；在 `src/storage/ui_state.rs` 新增并钳位持久化 `ui_zoom: f64`（`0.8..=1.5`，默认 `1.0`，兼容旧版无此字段的 `ui_state.json`）；在 `src-tauri/src/lib.rs` 实现 `set_ui_zoom`（调用原生 `WebviewWindow::set_zoom`，未用 CSS `zoom`）、`force_close_window`（`win.destroy()`）并在 `setup()` 内于窗口展示前直接恢复缩放；将「全部项目总览」顺移至 `Ctrl+4`（顶栏 4 专题连续为 `Ctrl+1..4`），把 `Ctrl+=` / `Ctrl+-` / `Ctrl+0` 分配给桌面缩放并接入命令面板。
- **前端顶栏胶囊、防闪烁门控与快捷键/滚轮交互（`10.2.2`）**：在 `TauriHostBridge` 对接 `invoke('set_ui_zoom')`；在 `TopBar`（仅 `canZoomUi` 为真时显示，AGY 自动隐藏）落地 26px 圆角胶囊 `− / 100% / +`（支持 `80%–150%` 预设下拉、双击重置及非 `100%` 墨蓝高亮）；在 `ProjectsMgrWorkbench` 增补 `prefsLoaded && hostBridge.canZoomUi` 防启动闪烁门控以及 `Ctrl+=`/`-`/`0`、`Ctrl+4` 与 `{ passive: false }` `Ctrl+滚轮`（`.fv-image-stage` 自动避让），并同步更新 `README.md`。
- **双宿 Release 构建与真机终验（`10.2.3`）**：构建最新 Release `projects-mgr-mcp.exe`（`4.86 MiB`）、Release `projects-mgr.exe`（`18.58 MiB`）与单文件 `dist/agy-app.html`（`1.10 MiB` 零外链）；实机启动真实桌面 `.exe` 在 `100%` 与预设 `125%` 下分别截屏并逐张审图确认暖纸浮卡、离线字体、顶栏胶囊与启动无闪烁原生缩放均清晰锐利，发送 `WM_CLOSE` 均在 3 秒内以 `ExitCode=0` 优雅退出；同步截取 AGY 单文件 `1280×800` 浅色与 `480×860` 深色窄栏实机画面，确认 `hasZoom: false`、`hasTheme: false`、`hostAttr: "mcp"` 且宿主配色与中文回退无瑕疵。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
|---|---|---|---|
| 10.2.1 | 补齐 `capabilities/default.json` 权限、Rust `ui_zoom` 持久化、`set_ui_zoom`/`force_close_window` 命令、`setup()` 无闪烁恢复及快捷键/命令面板登记 | 已完成并全绿通过 | 提交 `ef5bd45`（Clippy 零警告，120 项测试全绿） |
| 10.2.2 | 实现前端 `TauriHostBridge.setUiZoom`、顶栏 `− / 100% / +` 缩放胶囊、`prefsLoaded` 防启动闪烁门控及 `Ctrl+=`/`-`/`0`/`Ctrl+滚轮` 交互 | 已完成并全绿通过 | 提交 `c2b66eb`（TypeScript、双宿打包与解耦体检全绿） |
| 10.2.3 | 跑通全仓回归与双宿 Release 构建，完成桌面 `100%/125%` 真机截屏、`WM_CLOSE` 3 秒关闭实测及 AGY 单文件双主题视觉终验 | 4 张实机审图与 `WM_CLOSE` 全绿通过 | 双宿 Release 产物、`WM_CLOSE` `ExitCode=0` 与 4 视角真机审图达标 |

## 详细材料

- [施工计划：桌面原生WebView缩放权限补齐与真机终验](施工计划：桌面原生WebView缩放权限补齐与真机终验.md)
- [步骤 10 总纲施工计划](../施工计划：Tauri桌面质感字体与原生缩放规范对齐.md)
