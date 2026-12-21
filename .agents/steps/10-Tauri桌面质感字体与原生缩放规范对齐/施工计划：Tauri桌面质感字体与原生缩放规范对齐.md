# 施工计划：Tauri桌面质感字体与原生缩放规范对齐

对照用户级 `.agents` 的 Tauri 2 桌面开发与 UI 规范，为 `projects-mgr` 补齐暖纸浮卡浅色主视觉、离线拉丁可变字体、AGY 双宿主题门控以及 `80%–150%` 原生 WebView 百分比缩放与权限，并通过真机截屏及 `WM_CLOSE` 关闭实测；本步骤不新增业务专题，也不改写既有纯 Rust 引擎接口。

> 状态：**⬜ 已立案待开工（2026-12-21）** ｜ 所属：[步骤 10：Tauri桌面质感字体与原生缩放规范对齐](README.md) ｜ 上级：[执行路线图](../学习目标实现步骤.md)

## 一、当前现状核实

1. **默认浅色视觉与动态派生尚不符合暖纸浮卡规范**：`ui/src/styles/theme.css:5-25` 默认 `light` 主题仍使用纯白 `#ffffff` 画布配 `#2563eb` 亮蓝，且 `theme.css:98-100, 228-230` 硬编码了 `--code-bg` 与暗色 `--st-*-bg`；`ui/src/styles/shell.css` 缺少 `.pm-root :focus { outline: none; }` 与 `:focus-visible` 柔和光环——属实（出处：`ui/src/styles/theme.css`、`ui/src/styles/shell.css`、`src/model/theme.rs`）。
2. **离线可变字体缺失且中文回退链有被宿主截断风险**：`package.json` 尚未安装 `@fontsource-variable/inter` 与 `@fontsource-variable/jetbrains-mono`；`ui/src/styles/theme.css:112-130` 把 `'Microsoft YaHei UI'` 写进了 `var(--font-sans, ...)` 内侧，AGY 宿主注入 `--font-sans` 时整条中文回退会被截断；`src-tauri/tauri.conf.json:28` 已正确配置 `font-src 'self' data:;`——属实（出处：`package.json`、`ui/src/styles/theme.css`、`src-tauri/tauri.conf.json`）。
3. **桌面原生缩放与对应权限完全缺失**：`src-tauri/capabilities/default.json` 缺少 `core:window:allow-destroy` 与 `core:webview:allow-set-webview-zoom`；`src/storage/ui_state.rs` 的 `UiLayoutState` 尚未包含 `ui_zoom`；`src-tauri/src/lib.rs` 未暴露 `set_ui_zoom` 命令也未在 `setup()` 恢复缩放；`src/model/shortcuts.rs` 中 `Ctrl+0` 当前绑定在 `topic_overview`，将总览顺移至 `Ctrl+4`（与顶栏 4 专题 `Ctrl+1..4` 连续对应）即可让 `Ctrl+0` 无冲突归位缩放重置——属实（出处：`src-tauri/capabilities/default.json`、`src/storage/ui_state.rs`、`src-tauri/src/lib.rs`、`src/model/shortcuts.rs`）。
4. **AGY 模式仍显示手动主题开关且缺宿主字体同步**：`TopBar.tsx:215` 未按宿主能力隐藏手动主题切换，`ui/src/host/agyHostBridge.ts` 尚未调用 `applyHostFonts`、未同步 `colorScheme` 与 `data-host="mcp"`——属实（出处：`ui/src/components/TopBar.tsx`、`ui/src/host/agyHostBridge.ts`）。

## 二、分段拆解与验收标准

### 10.1 暖纸浮卡主题离线字体与AGY宿主对齐

统一升级默认浅色为暖纸浮卡主视觉、全量切换 `color-mix()` 动态派生、去点击粗黑焦点框、接入离线拉丁可变字体与防截断中文回退栈，并完成 AGY 双宿主题/字体门控；本段暂不接入原生 WebView 缩放命令。

- **打算做成什么**：
  - `10.1.1`：更新 `src/model/theme.rs` 与 `ui/src/styles/theme.css` / `shell.css` 落地暖纸浮卡色板（`#f8f4d8` / `#fcfcf3` / `#ddd6b8` / `#1b568e` + 三层暖褐投影）、`color-mix()` 动态派生与 `.pm-root :focus` / `:focus-visible` 焦点环，同步更新 `tests/m4_steps_parser_tests.rs` 步骤计数断言。
  - `10.1.2`：安装 `@fontsource-variable/inter` 与 `@fontsource-variable/jetbrains-mono`，新增 `ui/src/styles/fonts.css` 仅引入两个拉丁可变 `.woff2`，将中文字体回退栈移到 `var()` 逗号外侧并补齐 `optimizeLegibility` / `tabular-nums` / 编辑器禁连字。
  - `10.1.3`：扩展 `HostBridge` 增补 `canToggleTheme` / `canZoomUi` / `setUiZoom?`，在 `AgyHostBridge` 中接入 `applyHostFonts`、`colorScheme`、`data-host="mcp"` 并禁止本地偏好覆盖宿主 `ctx.theme`，在 `TopBar` 按 `canToggleTheme` 自动隐藏 AGY 下的手动主题切换。
- **怎么判断算过关**：`npm run typecheck && npm run build:all`、`cargo test --workspace` 全绿，`dist/agy-app.html` 体积远低于 10 MiB 且零外链，WCAG 对比度单测全绿。
- **明确不碰什么**：不引入多语种大体积字体文件，不修改纯 Rust 服务接口签名。

### 10.2 桌面原生WebView缩放权限补齐与真机终验

补齐 Tauri v2 缩放与关窗权限、持久化 `ui_zoom`、落地原生 `WebviewWindow::set_zoom`（禁用 CSS `zoom`）与顶栏缩放胶囊及快捷键/滚轮控制，并完成真机 `100%/125%` 截屏、`WM_CLOSE` 关闭实测与 AGY 双主题核验。

- **打算做成什么**：
  - `10.2.1`：在 `capabilities/default.json` 补齐 `core:window:allow-destroy` 与 `core:webview:allow-set-webview-zoom`；在 `UiLayoutState` 增加 `ui_zoom: f64`（钳位 `0.8..=1.5` 默认 `1.0`）及单测；在 `src-tauri/src/lib.rs` 实现 `set_ui_zoom` 与 `force_close_window` 并在 `setup()` 阶段恢复缩放；在 `shortcuts.rs` / `palette.rs` / `navigation.rs` 将总览顺移至 `Ctrl+4` 并登记 `Ctrl+=` / `Ctrl+-` / `Ctrl+0` 缩放快捷键与命令面板入口。
  - `10.2.2`：在 `TauriHostBridge` 接入 `invoke('set_ui_zoom', { zoom })`，在 `TopBar`（仅 `canZoomUi` 为真）渲染紧凑 `− / 100% / +` 缩放胶囊（含 `80%–150%` 预设与非 `100%` 墨蓝提示），在 `ProjectsMgrWorkbench` 实现 `prefsLoaded && canZoomUi` 防启动闪烁门控以及 `Ctrl+=`/`-`/`0`/`Ctrl+滚轮`（图片预览区自动避让）。
  - `10.2.3`：全仓回归并构建 Release `projects-mgr-mcp.exe` 与 `projects-mgr.exe`，实机截屏核验桌面 `100%` 与 `125%` 原生缩放效果、实测 `WM_CLOSE` 3 秒内 `ExitCode=0` 优雅退出，以及 AGY 单文件浅/深双主题真实渲染核验。
- **怎么判断算过关**：Clippy 零警告、全仓测试全绿、桌面 `100%/125%` 与 AGY 浅/深共 4 张真机截图审图全部清晰无瑕疵、`WM_CLOSE` 实测 `ExitCode=0`。
- **明确不碰什么**：绝不用 CSS `zoom` 替代原生缩放；绝不把临时截图提交进 Git。
