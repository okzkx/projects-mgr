---
schema: agy-steps/v1
kind: step
id: 9
title: Agy插件化封装与本地链接
milestone: M9
status: completed
status_label: 全段收官
summary: 零重写复用步骤 8 沉淀的纯 Rust 业务服务层与容器化 React UI，补齐纯 Rust 无头 stdio MCP Server、AGY 单文件前端适配层与插件清单，并直接链接进本机 Antigravity 作为可视化插件运行
updated_at: "2026-12-21"
docs:
  plans:
    - title: 施工计划：Agy插件化封装与本地链接
      path: 施工计划：Agy插件化封装与本地链接.md
---

# 步骤 9：Agy 插件化封装与本地链接

> 状态：**✅ 全段收官（2026-12-21）** ｜ 对应[执行路线图](../学习目标实现步骤.md)

直接复用步骤 8 已经切分干净的纯 Rust 业务服务层与容器化 React 界面，把 `projects-mgr` 封装成标准的 Antigravity（AGY）可视化 MCP App 插件并链接进本机 AGY 客户端，实现一套 Rust 内核、一套 React 前端同时服务独立 Tauri 桌面软件与 AGY 侧边栏/全屏插件；本步骤不改动桌面版核心体验，也不涵盖 DSH 与 Codex 的插件外壳打包（继续留在外置拓展 `#6`）。

## 计划

### 为什么要做这一步

完成步骤 8 后，我们已经拥有一套零 Tauri 耦合的纯 Rust 业务逻辑（多项目监控、原生 Git 工作台、严格单路径 `.agents/steps` 看板、文件预览搜索与技能检测）以及一套完全通过 `Transport` 与 `HostBridge` 交互的容器化 React 界面。继续在 Antigravity 里用单独的 Node.js 后端重写一遍业务既费力又容易漂移；直接把这套纯 Rust 服务套上一层轻量无头 stdio MCP Server、给前端补上 AGY 适配实现并链接进本机 `~/.gemini/config/plugins.json`，就能让桌面版与 AGY 插件共享同一份真相和同一套界面表现。

### 总体打算怎么干

1. **纯 Rust 无头 MCP 服务（`9.1`）**：在纯 Rust 核心库内新增标准 stdio MCP Server（同时支持 `projects-mgr --mcp` 与独立轻量无 Tauri 入口），原样复用步骤 8 的全部纯 Rust 业务服务方法，提供 `ui://projects-mgr/app.html` 界面资源、`open_projects_mgr` 侧栏/全页双入口以及面向前端的 app-only 工具与安全只读模型工具。
2. **前端 AGY 适配层与单文件打包（`9.2`）**：不复制任何业务页面组件，只新增 `McpAppTransport`（经 `app.callServerTool` 调后端并按轻量状态指纹同步）与 `AgyHostBridge`（对接 AGY 宿主主题变量、窄屏侧栏、对话附带上下文/发消息以及侧栏开文件），并通过 `vite-plugin-singlefile` 打成零外链、符合 CSP 的单文件 `dist/agy-app.html`。
3. **AGY 插件清单与本机链接终验（`9.3`）**：补齐 `plugin.json`、`mcp_config.json`、`assets/logo.svg`、`skills/projects-mgr/SKILL.md` 以及工作区跟踪钩子 `hooks.json`/`hooks/track-workspace.mjs`，把 `projects-mgr` 链接进本机 `~/.gemini/config/plugins.json`，通过 `GetAllPlugins`、MCP 协议冒烟与真实界面截图完成双端零退化终验。

### 明确不碰什么（红线）

- 绝不用 Node.js 重新实现一套 Git、步骤解析或文件搜索业务逻辑：Node 仅用于极薄的工作区追踪钩子脚本（与同级 `agy-*` 一致），核心业务 100% 走纯 Rust 服务层。
- 绝不复制第二套 React 业务页面：桌面版与 AGY 插件共享同一套 `ProjectsMgrWorkbench` 与三专题组件，仅通过 `Transport` / `HostBridge` 区分宿主能力。
- 严格守住既有安全红线：MCP 工具绝不返回任何明文 API Key，绝不在后台静默触发收费接口或自动 `git push`，运行时仍严格只认 `<项目根>/.agents/steps`。
- 不在本步骤内处理 DSH（DeepSeek Harness）或 Codex 插件打包，二者继续留存[外置拓展需求](../外置拓展需求/外置拓展需求.md) `#6`。

## 结果

已全段收官（2026-12-21）：里程碑 M9 三个分段（`9.1`～`9.3`）共 9 个小步任务全部落地验收。已零重写复用纯 Rust 业务核心与容器化 React 界面，产出 `4.85 MiB` 无头 MCP 服务 `projects-mgr-mcp.exe` 与 `0.97 MiB` 零外链单文件 `dist/agy-app.html`，幂等链接进本机 `~/.gemini/config/plugins.json` 并获 `GetAllPlugins` 实时发现（`projects-mgr` / `projects-mgr_projects-mgr`）；全仓解耦体检、Clippy 零警告、119 项测试、69 工具 MCP 冒烟以及 Tauri 桌面版 / AGY Global View / AGY Aux Pane 三视图实机截图终验全部通过。

## 施工顺序

| 段 | 文件夹 | 计划做什么 | 实际结果 | 状态 |
|---|---|---|---|---|
| 9.1 | [9.1-纯Rust无头MCP服务与业务复用](9.1-纯Rust无头MCP服务与业务复用/README.md) | 在纯 Rust 核心库实现 SEP-1865 stdio MCP Server，复用步骤 8 全部纯 Rust 服务方法，暴露界面资源、`open_projects_mgr` 双入口与端到端协议测试 | 纯 Rust `src/mcp/` 与无 Tauri 入口 `projects-mgr-mcp` 零耦合落地，1:1 复用 66 项纯 Rust 服务并补齐 `m9_mcp_server_tests` 端到端管道测试，119 项测试全绿 | ✅ 收官 |
| 9.2 | [9.2-前端AGY适配层与单文件打包](9.2-前端AGY适配层与单文件打包/README.md) | 新增 `McpAppTransport` 与 `AgyHostBridge` 零复制复用全套 React 界面，接入 AGY 宿主主题、对话上下文与侧栏开文件，输出单文件 `dist/agy-app.html` | 已落地 `McpAppTransport`、`AgyHostBridge`、窄屏 Aux Pane 响应式布局与 `build:all`，产出零外链 `0.97 MiB` `dist/agy-app.html` 且解耦体检与 119 项测试全绿 | ✅ 收官 |
| 9.3 | [9.3-AGY插件清单与本地链接终验](9.3-AGY插件清单与本地链接终验/README.md) | 补齐 `plugin.json`/`mcp_config.json`/Skill/工作区钩子，注册链接进本机 `~/.gemini/config/plugins.json`，完成 `GetAllPlugins`、MCP 冒烟与双端真机终验 | 已补齐全部插件清单与 `scripts/link-agy-plugin.ps1` 并安全链接进本机 AGY，`GetAllPlugins`、69 工具 MCP 冒烟、119 项测试与三视图实机截图终验全部通过 | ✅ 收官 |

## 详细材料

- [施工计划：Agy插件化封装与本地链接](施工计划：Agy插件化封装与本地链接.md)
- [9.1 纯Rust无头MCP服务与业务复用](9.1-纯Rust无头MCP服务与业务复用/README.md)
- [9.2 前端AGY适配层与单文件打包](9.2-前端AGY适配层与单文件打包/README.md)
- [9.3 AGY插件清单与本地链接终验](9.3-AGY插件清单与本地链接终验/README.md)
