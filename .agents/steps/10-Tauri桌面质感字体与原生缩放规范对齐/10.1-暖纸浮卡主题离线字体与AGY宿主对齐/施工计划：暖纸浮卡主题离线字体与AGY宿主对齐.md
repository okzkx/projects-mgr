# 施工计划：暖纸浮卡主题离线字体与AGY宿主对齐

把桌面版默认浅色升级为暖纸浮卡质感、全量切到 `color-mix()` 动态派生、去点击粗黑焦点框、接入精简离线可变字体与防截断中文回退栈，并在 AGY 宿主下隐藏手动主题切换；本段不碰原生缩放命令与权限（归 `10.2`）。

> 状态：**⬜ 待开工（2026-12-21 已立案）** ｜ 归属：[10.1 暖纸浮卡主题离线字体与AGY宿主对齐](README.md) ｜ 上级：[步骤 10](../README.md)

## 一、小步拆解与验收标准

### 10.1.1 暖纸浮卡浅色主视觉、`color-mix()` 动态派生与去黑框焦点环
- **打算怎么做**：更新 `src/model/theme.rs` 默认浅色色板与 `ui/src/styles/theme.css`（暖米画布 `#f8f4d8`、象牙白浮卡 `#fcfcf3`、暖亚麻边 `#ddd6b8`、深墨蓝 `#1b568e`、三层暖褐投影；浅/深分支全部状态徽章与代码块底色改用 `color-mix()` 动态派生）；在 `ui/src/styles/shell.css` 为核心卡片加柔和投影并配置 `.pm-root :focus { outline: none; }` 与 `:focus-visible` 墨蓝光环；同步更新 `TopBar`/`StatusBar` 标签与 `tests/m4_steps_parser_tests.rs` 计数（10 步 / 31 段 / 91 小步）。
- **验收标准**：`npm run typecheck` 与 `cargo test --workspace`（含 WCAG 对比度单测与自举解析测试）全部通过。

### 10.1.2 离线拉丁可变字体与防截断中文回退栈
- **打算怎么做**：安装 `@fontsource-variable/inter` 与 `@fontsource-variable/jetbrains-mono`，新建 `ui/src/styles/fonts.css` 仅引入两份拉丁可变 `.woff2`（约 88.8 KB），在 `ProjectsMgrWorkbench.tsx` 早于 `theme.css` 导入；把 `theme.css` 中 `--font-ui` 与 `--font-code` 的中文回退链移到 `var()` 逗号外侧；在 `shell.css` 补齐 `optimizeLegibility` 与 `cv02..cv11`，源码编辑器禁用连字。
- **验收标准**：`npm run build:all` 成功，核对 `dist/agy-app.html` 仍远低于 `10 MiB`（约 `1.1–1.2 MiB`）且零外链字体/脚本。

### 10.1.3 AGY 双宿主题跟随、字体同步与能力门控
- **打算怎么做**：在 `ui/src/host/types.ts` 为 `HostBridge` 增补 `canToggleTheme`、`canZoomUi`、`setUiZoom?`；`TauriHostBridge` 设 `true/true` 并打 `data-host="tauri"`；`AgyHostBridge` 设 `false/false`、打 `data-host="mcp"`、调用 `applyHostFonts` 与同步 `colorScheme`；`ProjectsMgrWorkbench` 在 `!canToggleTheme` 且宿主下发主题时严禁偏好覆盖 `ctx.theme`，并在 `TopBar` 隐藏手动主题开关。
- **验收标准**：`npm run typecheck && npm run build:all`、多宿主解耦审计与 `cargo test --workspace` 全绿。
