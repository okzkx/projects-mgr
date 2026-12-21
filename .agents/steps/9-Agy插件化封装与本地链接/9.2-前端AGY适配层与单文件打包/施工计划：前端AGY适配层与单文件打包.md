# 施工计划：前端AGY适配层与单文件打包

在不复制任何业务组件的前提下，通过新增 `McpAppTransport` 与 `AgyHostBridge` 两个薄适配层把同一套容器化 `ProjectsMgrWorkbench` 接入 Antigravity MCP Apps，并产出满足沙箱 CSP 的单文件 `dist/agy-app.html`；本段不修改桌面版构建流，也不触碰本机 AGY 全局插件配置。

> 状态：**⬜ 待开工（2026-12-21 已立案）** ｜ 归属：[9.2 前端AGY适配层与单文件打包](README.md) ｜ 上级：[步骤 9](../README.md)

## 一、当前现状核实

1. **前端已具备完整的双抽象层与容器化样式隔离**：步骤 8 的所有业务页面统一通过 `ProjectsMgrTransport` 与 `HostBridge` 交互，所有样式严格锁死在 `.pm-root` 容器作用域内，且语义 CSS 变量与 `agy-git`/`agy-steps`/`agy-files` 完全同源，天然支持宿主变量注入与父容器 `100%` 自适应——属实（出处：`ui/src/transport/types.ts`、`ui/src/host/types.ts`、`ui/src/styles/`）。
2. **AGY iframe 沙箱约束已明确**：AGY 默认 CSP 为 `default-src 'none'`（允许内联脚本/样式与 `data:`/`blob:`），浏览器 `localStorage` 关闭即丢弃，因此所有持久化必须落回 Rust 服务端，且最终 UI 必须用 `vite-plugin-singlefile` 打成单个自包含 HTML 文件（`< 10 MiB`）——属实（出处：`mcp-app-development` 规范、`F:\okzkx\agy-git\vite.config.ts`）。

## 二、小步拆解与验收标准

### 9.2.1 实现 `McpAppTransport` 与轻量状态指纹轮询
- **打算怎么做**：安装 `@modelcontextprotocol/ext-apps`（配套轻量 `zod` 供扩展请求校验）与 `vite-plugin-singlefile`；新建 `ui/src/transport/mcpAppTransport.ts`，基于 `App` 实例的 `callServerTool` 实现 `ProjectsMgrTransport` 全部接口（统一解包 `structuredContent` 并保留可读错误提示），并基于 `workspace_state_signature` 轮询实现 `subscribeProjectUpdates`（页面不可见时自动降频或暂停，避免空转）。
- **验收标准**：`npm run typecheck` 零错通过；静态审计确认 `@modelcontextprotocol/ext-apps` 仅出现在 `mcpAppTransport.ts`、`agyHostBridge.ts` 与 `agy-main.tsx`，业务组件零直接引用。
- **明确不碰**：不改动 `TauriTransport` 或桌面版行为。

### 9.2.2 实现 `AgyHostBridge` 与 AGY 深度交互能力
- **打算怎么做**：新建 `ui/src/host/agyHostBridge.ts`，声明 `hostKind: 'agy'`、`aiMode: 'host_session'`、`shortcutProfile: 'embedded_safe'`、`canPickDirectory: false`、`canControlWindow: false`；连接时与 `onhostcontextchanged` 时实时同步宿主 `theme`（浅/深）与 `styles.variables` 到 `.pm-root` 主题变量；按 `app.getHostCapabilities()` 探测 `message` 与 `updateModelContext` 能力——在侧栏对话视图（Aux Pane）把三专题「`+ AI` 附带上下文」接入 `app.updateModelContext`（附人类可读胶囊标签）、把「发起 `/step-work` / AI 解读」接入 `app.sendMessage`，在无对话的 Global View 自动优雅隐藏这些按钮；接入 `com.google.antigravity/toggle-aux-pane`（`tabType: 'fileView'`），支持在插件里一键用 AGY 侧栏打开真实源码文件；针对 Aux Pane 较窄宽度（如 420px～640px）补齐左侧栏自动折叠收纳与顶部切换适配。
- **验收标准**：窄屏 Aux Pane 与宽屏 Global View 切换均无横向溢出或遮挡，宿主浅色/深色主题变量切换即时生效，桌面版内置 AI 抽屉在 AGY 模式自动隐藏不留空白。
- **明确不碰**：不把 AGY 专属判断散落到业务组件内，统一收口在 `HostBridge` 能力标志。

### 9.2.3 搭建单文件构建管线并完成双端兼容核验
- **打算怎么做**：新增 `ui/agy-app.html`、`ui/src/agy-main.tsx`（先注册 `ontoolinput`/`ontoolresult`/`onhostcontextchanged` 回调再调用 `await app.connect()`，严格遵循 SDK 握手顺序，把初始 `open_projects_mgr` 入参透传给 `ProjectsMgrWorkbench`）与 `vite.agy.config.ts`（`viteSingleFile()`、`cssCodeSplit: false`、`assetsInlineLimit: 100_000_000`，输出至 `dist/agy-app.html`）；在 `package.json` 增加 `build:agy` 脚本，确保桌面端 `npm run build` 与插件端 `npm run build:agy` 互不覆盖或可统一构建。
- **验收标准**：`npm run typecheck && npm run build && npm run build:agy` 全绿；核查 `dist/agy-app.html` 为自包含单文件（无外部 `<script src>`/`<link href>`）且体积远低于 10 MiB。
- **明确不碰**：不破坏 `src-tauri/tauri.conf.json` 对 `../dist` 的桌面端构建引用。
