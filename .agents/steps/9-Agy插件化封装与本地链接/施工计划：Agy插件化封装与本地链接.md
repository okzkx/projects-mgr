# 施工计划：Agy插件化封装与本地链接

复用步骤 8 沉淀的纯 Rust 业务服务层与容器化 React UI，补齐纯 Rust 无头 stdio MCP Server、AGY 前端适配层与单文件打包以及插件清单和本机 `~/.gemini/config/plugins.json` 链接，让 `projects-mgr` 零重写接入 Antigravity 作为可视化插件运行；本步骤不改动桌面版核心架构，也不做 DSH / Codex 插件打包（仍保留在外置拓展 `#6`）。

> 状态：**⬜ 已立案待开工（2026-12-21）** ｜ 所属：[步骤 9：Agy插件化封装与本地链接](README.md) ｜ 上级：[执行路线图](../学习目标实现步骤.md)

## 一、当前现状核实

1. **纯 Rust 业务服务层与前端双抽象边界已在步骤 `8.1` 落地**：当前仓库已拆为根目录纯 Rust 核心库（`projects-mgr`，零 `tauri::` 反向耦合）与 `src-tauri/` 桌面薄壳双包，业务能力集中在 `src/service/` 并自带轻量状态指纹 `state_signature`；前端所有业务组件统一通过 `ui/src/transport/types.ts`（`ProjectsMgrTransport`）与 `ui/src/host/types.ts`（`HostBridge`）解耦桌面独有接口——属实（出处：`Cargo.toml`、`src/service/workspace.rs`、`ui/src/transport/`、`ui/src/host/`）。
2. **本机 Antigravity 的本地插件链接机制已核实清晰**：本机 `C:\Users\zengkaixiang\.gemini\config\plugins.json` 通过 `F:/okzkx` 目录下的 `include_only: ["agy-git", "agy-files", "agy-steps"]` 直接链接本地源码目录作为全局插件，无需复制源码；且可通过本地 Language Server 的 `GetAllPlugins` 接口直接确认插件名、路径与已挂载的 MCP Server——属实（出处：`C:\Users\zengkaixiang\.gemini\config\plugins.json`、`GetAllPlugins` 实测返回）。
3. **Antigravity MCP App（SEP-1865）规范已核实**：同级 `agy-git`、`agy-steps`、`agy-files` 均通过 `plugin.json`、`mcp_config.json`、`hooks.json`、`skills/` 与 `vite-plugin-singlefile` 产出的单文件 HTML（MIME `text/html;profile=mcp-app`，体积上限 10 MiB）接入 AGY 的右侧辅助栏（`aux_pane`）和左侧全页入口（`global`）；前端使用 `@modelcontextprotocol/ext-apps` 的 `App` 实例连接宿主，按 `getHostCapabilities()` 优雅切换侧栏对话能力与全页模式——属实（出处：`F:\okzkx\agy-git\plugin.json`、`mcp_config.json`、`README.md` 与 `mcp-app-development` 规范）。
4. **外置拓展登记处联动清晰**：原外置拓展 `#3`（无头 MCP Server 模式）已随本步骤正式转正至 `9.1`；`#6`（多宿主插件外壳）中的 AGY 插件部分转正至 `9.2`～`9.3`，剩余 DSH / Codex 外壳打包继续留在 `#6` 中跟踪——属实（出处：`外置拓展需求/外置拓展需求.md`）。

## 二、分段拆解与验收标准

### 9.1 纯Rust无头MCP服务与业务复用

在纯 Rust 核心库内补齐 SEP-1865 stdio JSON-RPC 2.0 MCP Server，1:1 映射步骤 8 的全部纯 Rust 业务服务方法，并同时提供主程序 `--mcp` 无窗口模式与独立轻量无 Tauri 入口，让 AGY 后台零重写直接跑 Rust 核心；本段不写前端适配代码，也不改动本机 AGY 全局配置。

- **打算做成什么**：
  - 实现纯 Rust stdio MCP 协议循环、能力声明（`resources` + `tools`）、`ui://projects-mgr/app.html` 单文件资源读取（支持 `PROJECTS_MGR_APP_HTML` 环境变量热加载，严格校验非空且小于 10 MiB）以及 `open_projects_mgr` 入口工具（声明 `aux_pane` 并隐藏底部悬浮输入框，同时提供 `global` 全页入口，空参 `{}` 直接返回默认可用视图）。
  - 将步骤 8 沉淀的多项目监控、Git 工作台、严格单路径步骤看板、文件浏览搜索与技能体检服务全部映射为 app-only 工具（`_meta.ui.visibility: ["app"]`）外加少量安全只读模型工具（如列出监控项目与读取项目总览），严守绝不返回明文 API Key 与绝不自动 `git push` 的红线。
  - 提供独立集成测试 `tests/m9_mcp_server_tests.rs`，通过真实管道往返测试协议握手、资源读取、空参打开与三专题工具调用。
- **怎么判断算过关（判定线草案）**：
  - `cargo clippy --workspace --all-targets -- -D warnings` 与 `cargo test --workspace` 全绿，MCP 协议端到端集成测试完整覆盖握手、资源与核心业务工具。
  - 纯 Rust 核心库仍保持零 `tauri::` 反向耦合，桌面版 `--version`、`--self-check` 与窗体启动零退化。
- **明确不碰什么**：不开放任意远程 HTTP 监听端口，不暴露任何明文凭据接口。

### 9.2 前端AGY适配层与单文件打包

在不复制任何业务页面的前提下，为同一套容器化 `ProjectsMgrWorkbench` 补齐 `McpAppTransport` 与 `AgyHostBridge` 两个薄适配文件，并用单文件构建配置输出符合 AGY 沙箱 CSP 要求的 `dist/agy-app.html`；本段不修改本机 `~/.gemini/config/plugins.json`。

- **打算做成什么**：
  - 引入 `@modelcontextprotocol/ext-apps` 与 `vite-plugin-singlefile`，实现 `McpAppTransport`（全部业务读写走 `app.callServerTool` 调 Rust MCP 工具，基于 `state_signature` 做轻开销防抖轮询同步状态变化）。
  - 实现 `AgyHostBridge`：声明 `hostKind: 'agy'`、`aiMode: 'host_session'`（自动隐藏桌面版内置 Key 配置与右侧重复 AI 抽屉）、`shortcutProfile: 'embedded_safe'`（自动避让 AGY 宿主保留快捷键）；实时跟随 AGY 宿主浅色/深色主题变量（`applyHostStyleVariables` + `onhostcontextchanged`）；把三专题的「`+ AI` 附带上下文」接到 `app.updateModelContext`、把「发起步骤/AI 审查」接到 `app.sendMessage`（在无对话的 Global View 按 `getHostCapabilities()` 自动隐藏），并接入 `com.google.antigravity/toggle-aux-pane` 支持一键在 AGY 侧栏打开源码文件。
  - 新增 `ui/agy-app.html`、`ui/src/agy-main.tsx` 与 `vite.agy.config.ts`，输出零外部外链、体积远低于 10 MiB 的单文件 `dist/agy-app.html`，并确保在窄屏 Aux Pane 与宽屏 Global View 均布局顺滑。
- **怎么判断算过关（判定线草案）**：
  - `npm run typecheck`、桌面端 `npm run build` 与 AGY 单文件 `npm run build:agy` 全部零错通过，生成 `dist/agy-app.html` 且无外链脚本/样式。
  - 静态核查确认业务组件零复制、零裸引 `@tauri-apps/` 或 `@modelcontextprotocol/ext-apps`（全部隔离在各自适配层）。
- **明确不碰什么**：不改变桌面版 Tauri 的内置 AI 抽屉与独立构建产物。

### 9.3 AGY插件清单与本地链接终验

在仓库根目录补齐标准 AGY 插件清单、图标、Skill 与工作区追踪钩子，将 `projects-mgr` 安全链接进本机 `~/.gemini/config/plugins.json`，完成 `GetAllPlugins` 发现校验、MCP stdio 全链路冒烟与双端视觉终验；本段不新增外置拓展 `#1`/`#2`/`#4`/`#5`/`#6` 中的未转正功能。

- **打算做成什么**：
  - 在仓库根目录补齐 `plugin.json`、`mcp_config.json`（拉起纯 Rust MCP 服务并传入 `--data_dir=${PLUGIN_DATA}`）、`assets/logo.svg`、`skills/projects-mgr/SKILL.md` 以及工作区追踪钩子 `hooks.json` / `hooks/track-workspace.mjs`，并同步更新 `README.md` 与 `AGENTS.md`。
  - 提供一键链接脚本，并将 `"projects-mgr"` 安全追加到本机 `C:\Users\zengkaixiang\.gemini\config\plugins.json` 中 `F:/okzkx` 的 `include_only` 列表（绝不改动既有 `agy-git`/`agy-files`/`agy-steps` 条目，也不碰 `config.json`），随后调用 `GetAllPlugins` 校验插件、Skill 与 `projects-mgr_projects-mgr` MCP 服务已被 AGY 正确识别。
  - 跑通全仓 Rust 与前端自动化检查、Tauri 桌面版与 AGY 单文件双端构建、MCP stdio 全链路冒烟脚本以及真实界面视觉截图终验。
- **怎么判断算过关（判定线草案）**：
  - `GetAllPlugins` 清晰列出 `projects-mgr` 插件与 `projects-mgr_projects-mgr` MCP 服务；
  - MCP stdio 冒烟测试返回有效的 `ui://projects-mgr/app.html` 单文件资源与实时项目/Git/步骤数据；
  - 桌面版与 AGY 插件单文件页面双视角截图核验清晰无错位，全仓检查零警告全绿。
- **明确不碰什么**：绝不手工编辑 `~/.gemini/config/config.json`，不替代或卸载用户既有的 `agy-git`/`agy-steps`/`agy-files` 插件。
