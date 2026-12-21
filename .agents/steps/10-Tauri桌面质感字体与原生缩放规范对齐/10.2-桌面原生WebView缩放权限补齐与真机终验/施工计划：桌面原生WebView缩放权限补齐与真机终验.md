# 施工计划：桌面原生WebView缩放权限补齐与真机终验

为桌面端补齐 `80%–150%` 原生 `WebviewWindow::set_zoom` 缩放能力、Tauri v2 必需权限与防启动闪烁持久化机制，并完成真机截屏与 `WM_CLOSE` 关闭实测；AGY 插件模式下自动隐藏缩放胶囊，不干扰宿主。

> 状态：**⬜ 待开工（2026-12-21 已立案）** ｜ 归属：[10.2 桌面原生WebView缩放权限补齐与真机终验](README.md) ｜ 上级：[步骤 10](../README.md)

## 一、小步拆解与验收标准

### 10.2.1 Tauri 权限、`ui_zoom` 持久化与原生 `WebviewWindow::set_zoom`
- **打算怎么做**：更新 `src-tauri/capabilities/default.json` 增加 `core:window:allow-destroy` 与 `core:webview:allow-set-webview-zoom`；在 `src/storage/ui_state.rs` 新增 `ui_zoom: f64`（默认 `1.0`，`clamp_ui_zoom` 钳位 `0.8..=1.5` 并保留两位小数，平滑兼容无此字段的旧 `ui_state.json`）及单测；在 `src-tauri/src/lib.rs` 实现 `set_ui_zoom` 与 `force_close_window` 并在 `restore_window_bounds` 内于 `window.show()` 之前恢复缩放；在 `shortcuts.rs` / `palette.rs` / `navigation.rs` 将 `topic_overview` 顺移至 `Ctrl+4`，登记 `Ctrl+=` / `Ctrl+-` / `Ctrl+0` 缩放快捷键与命令面板条目。
- **验收标准**：`cargo clippy --workspace --all-targets -- -D warnings` 与 `cargo test --workspace` 全绿。

### 10.2.2 顶栏紧凑缩放胶囊、防闪烁门控与快捷键/滚轮交互
- **打算怎么做**：在 `TauriHostBridge` 接入 `invoke('set_ui_zoom', { zoom })`；在 `TopBar`（仅 `showZoomControl` 为真）渲染紧凑 `26px` 圆角胶囊 `− / 100% / +`（非 `100%` 时用 `var(--accent)` 提示，支持点击展开 `80%–150%` 预设菜单、双击快速重置 `100%`）；在 `ProjectsMgrWorkbench` 增加 `prefsLoaded` 状态，仅在 `prefsLoaded && hostBridge.canZoomUi` 时同步缩放防止把 `setup()` 恢复的缩放闪回 `1.0`，并接线 `Ctrl+=`/`-`/`0`、`Ctrl+4` 总览与 `{ passive: false }` `Ctrl+滚轮`（图片预览区自动避让）；同步更新 `README.md` 快捷键表。
- **验收标准**：`npm run typecheck && npm run build:all`、多宿主解耦审计与 `cargo test --workspace` 全绿。

### 10.2.3 双宿全量构建与真机截屏/`WM_CLOSE` 终验
- **打算怎么做**：构建最新 `projects-mgr-mcp.exe` 与 Release `projects-mgr.exe`（`--features custom-protocol`）；启动真实桌面 `.exe` 分别在 `100%` 与预设 `"ui_zoom": 1.25` 下截屏至 `%TEMP%` 并人工审图核验暖纸浮卡、离线字体、去黑框、顶栏胶囊与清晰锐利的原生缩放；对真实桌面窗口发送 `WM_CLOSE`（`0x0010`）确认 3 秒内 `ExitCode=0` 优雅退出；同步通过 live SEP-1865 通道截取 AGY 单文件浅/深双主题画面核验已隐藏手动主题/缩放且宿主配色与中文回退无瑕疵。
- **验收标准**：4 张实机截图审图全部达标、`WM_CLOSE` 退出码为 `0`、全仓 Clippy 零警告与全部测试全绿。
