# 施工计划：无边框自定义集成标题栏与 Tauri 桌面规范沉淀

去掉桌面端顶部突兀的 Windows 原生白色标题栏，把窗口拖拽和最小化/最大化/关闭按钮自然融合进应用顶栏，并把这套默认样式与防坑模板沉淀到用户级 `.agents` 的 Tauri 开发偏好中；本计划不碰纯 Rust 核心业务逻辑，也不改变 AGY 插件形态的顶栏展示。

> 状态：**⬜ 已立案待开工（2026-12-23）** ｜ 所属步骤：[步骤 16：无边框自定义集成标题栏与Tauri桌面规范沉淀](README.md) ｜ 编号：`16.1`（含 `16.1.1`～`16.1.4`）

## 一、当前现状核实

1. **为什么顶部多出一条白边**：
   - 核实属实（出处：`src-tauri/tauri.conf.json` 第 13–24 行）：主窗口配置了 `"decorations": true`，在 Windows 浅色主题下系统会自动在页面上方画一条纯白色原生标题栏，不会随应用内「暖纸 / 深色 / 羊皮纸」主题同步变色，与下方暖米色 `TopBar` 形成两层割裂感。
2. **Tauri 2.13 / `tao` 0.38 原生无边框能力已完备**：
   - 核实属实（出处：`Cargo.lock` 中 `tauri 2.13.1`、`tao 0.38.0`；`tao-0.38.0/src/platform_impl/windows/event_loop.rs`）：设置 `"decorations": false` 且保留 `"shadow": true`（默认开启）时，Windows 上已原生处理 `WM_NCCALCSIZE` 最大化工作区贴合（不遮挡任务栏，兼容自动隐藏任务栏）、无边框阴影与顶部边缘缩放（`HTTOP`）。
   - 核实属实（出处：`tauri-2.13.1/src/window/scripts/drag.js`）：支持 `data-tauri-drag-region="deep"` 属性，可让整条顶栏的任意非交互子元素（品牌文字、项目路径、空白间隙）直接响应左键拖动窗口和双击最大化/还原，同时自动放行 `<button>`、`<a>`、`<input>`、`role="tab"`、`role="radio"` 及标记了 `data-tauri-drag-region="false"` 的下拉菜单与控件区域。
3. **当前权限与宿主桥接缺口**：
   - 核实属实（出处：`src-tauri/capabilities/default.json` 与 `src-tauri/gen/schemas/desktop-schema.json`）：已声明 `core:window:allow-maximize`、`allow-unmaximize`、`allow-close`、`allow-destroy` 等权限，但缺少无边框标题栏必需的 `core:window:allow-start-dragging`、`core:window:allow-minimize`、`core:window:allow-toggle-maximize`（这三项均不包含在 `core:default` 中）。
   - 核实属实（出处：`ui/src/host/types.ts`、`ui/src/host/tauriHostBridge.ts`、`ui/src/host/agyHostBridge.ts`）：`HostBridge` 已具备 `canControlWindow` 能力位（桌面端 `true`、AGY 插件端 `false`），只需在其上按需扩展最小化、最大化切换、关闭窗口与最大化状态订阅方法，即可天然保证桌面端生效、AGY 插件端零侵入。
4. **130% 缩放与窄屏顶栏拥挤风险**：
   - 核实属实（出处：`ui/src/components/TopBar.tsx` 与 `ui/src/styles/shell.css` 第 576–615、2190–2280 行）：130% 缩放时顶栏右侧工具较多，直接追加 3 个窗口按钮需适当收紧顶栏右侧内边距（最右侧 `padding-right: 0` 让关闭按钮贴紧窗口右上角，符合 Windows 操作习惯）与间距，并在 `<= 1080px` 换行断点把窗口按钮组固定留在第一行最右端，防止折到第二行。
5. **用户级 `.agents` Tauri 开发偏好现状**：
   - 核实属实（出处：`C:\Users\zengkaixiang\.agents\rules\tauri-desktop-standards.md`、`skills/tauri/SKILL.md`、`skills/tauri/references/ui-style-and-ux.md`、`skills/tauri/references/architecture-and-pitfalls.md`）：当前四份规范文件涵盖暖纸浮卡、离线字体、原生缩放、1:1 移植与 `WM_CLOSE` 验窗，但尚未把「桌面端默认采用无边框自定义集成标题栏（`decorations: false` + 顶栏拖拽与右上角三键 + 对应 `capabilities` 权限）」纳入默认视觉基线与参考模板。

## 二、分段拆解与验收标准

### 段 `16.1`：无边框自定义集成标题栏实现与 Tauri 偏好沉淀

- **一句话目标**：让 `projects-mgr` 桌面端告别顶部白色原生标题栏、实现与 Antigravity 同款的一体化顶栏体验，并把该偏好和可复用模板沉淀进用户级 `~/.agents` 的 Tauri 开发规范。
- **小步拆解**：
  1. **`16.1.1`（无边框窗口配置、权限与宿主桥接）**：
     - 将 `src-tauri/tauri.conf.json` 主窗口改为 `"decorations": false` 并显式声明 `"shadow": true`；
     - 在 `src-tauri/capabilities/default.json` 补齐 `core:window:allow-start-dragging`、`core:window:allow-minimize`、`core:window:allow-toggle-maximize`；
     - 在 `ui/src/host/types.ts` 为 `HostBridge` 增补可选窗口控制与最大化状态监听方法，仅在 `ui/src/host/tauriHostBridge.ts` 中调用 `@tauri-apps/api/window` 实现（关闭窗口优先 `close()` 触发 `CloseRequested` 持久化窗口边界，失败时兜底 `force_close_window`；监听 `onResized` 时严格使用 `disposed` 标志防 StrictMode 竞态）；`agyHostBridge.ts` 保持 `canControlWindow = false` 不暴露窗口操作。
  2. **`16.1.2`（`TopBar` 集成拖拽区、最大化状态感知与右侧三键及排版精修）**：
     - 在 `ui/src/components/Icons.tsx` 新增极简 1px/1.2px 风格窗口控制图标（`IconWinMinimize`、`IconWinMaximize`、`IconWinRestore`、`IconWinClose`）；
     - 改造 `ui/src/components/TopBar.tsx` 与 `ui/src/ProjectsMgrWorkbench.tsx`：桌面端（`hostBridge.canControlWindow`）给 `<header className="pm-topbar">` 附加 `data-tauri-drag-region="deep"`，给 `.pm-zoom-menu` 与窗口控制区附加 `data-tauri-drag-region="false"` 防误拖，订阅并同步窗口最大化状态，最右侧渲染 `—`（最小化）、`□`/`❐`（最大化/还原）、`×`（关闭，悬停柔和红底白字）；
     - 在 `ui/src/styles/shell.css` 严格限定 `.pm-root` 内完成一体化顶栏样式、130% 缩放紧凑间距与 `<= 1080px` 换行时窗口按钮钉住首行右上角的布局保护，确保 AGY 插件端零变化。
  3. **`16.1.3`（全仓测试、双宿增量构建与真机审图及关闭实测）**：
     - 跑通前端 `npm run typecheck`、多宿主解耦与 `.pm-root` 作用域检查、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace` 与 `npm run build:release`；
     - 启动最新编译出的 `target/release/projects-mgr.exe` 执行真机 `PrintWindow` 截屏实看（常规暖纸态、最大化态、深色态，均落 `%TEMP%` 验完清理）：核对顶部零白边、顶栏按钮在常规与 130% 缩放下不拥挤不折断、窗口圆角阴影正常、最大化后不遮挡任务栏，并实测 `WM_CLOSE` 3 秒内 `ExitCode=0` 正常退出；核对 `dist/agy-app.html` 体积远低于 10 MiB。
  4. **`16.1.4`（同步沉淀至用户级 `~/.agents` Tauri 开发规范与技能参考）**：
     - 更新 `C:\Users\zengkaixiang\.agents\rules\tauri-desktop-standards.md`（把「无边框自定义集成标题栏」列为桌面端默认壳层基线与必配权限红线）；
     - 更新 `C:\Users\zengkaixiang\.agents\skills\tauri\SKILL.md`、 `references/ui-style-and-ux.md`（新增无边框集成标题栏配置、拖拽区与窗口三键复用模板）与 `references/architecture-and-pitfalls.md`（补齐 `capabilities` 权限模板与 `data-tauri-drag-region="deep"` / 漏权限 / 下拉菜单误拖等避坑条目）；
     - 核对 `~/.agents` 仓库状态并按用户确认策略留痕。
- **过关判定线**：
  - 桌面端实跑截屏确认顶部原生白边彻底消失，应用第一行顶栏即窗口最顶部，支持拖拽移动、双击最大化/还原、点击 `— □/❐ ×` 正常响应，`WM_CLOSE` 3 秒内退出（`ExitCode=0`）；
  - 暖纸浅色、深色主题及 130% 缩放下顶栏排版整齐无裁切；
  - AGY 插件构建正常且不包含桌面窗口控制按钮，前端/纯 Rust 解耦红线 0 违规，全仓单测与 Clippy 0 警告；
  - 用户级 `~/.agents` 4 份 Tauri 规范与技能参考已完整记录该偏好。
- **明确不碰什么**：不引入额外第三方窗口插件；不修改纯 Rust 核心业务 DTO 或缓存机制；不向任何远端推送用户级 `~/.agents` 仓库。
