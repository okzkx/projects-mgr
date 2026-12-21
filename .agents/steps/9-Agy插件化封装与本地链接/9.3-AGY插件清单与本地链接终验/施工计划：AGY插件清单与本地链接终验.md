# 施工计划：AGY插件清单与本地链接终验

在工程根目录补齐标准 AGY 插件清单、图标、Skill 与工作区追踪钩子，将 `projects-mgr` 链接进本机 `~/.gemini/config/plugins.json`，并通过 `GetAllPlugins`、MCP 协议冒烟与双端真实渲染截图完成里程碑 M9 终验；本段绝不触碰 `~/.gemini/config/config.json`，也不停用或改动既有同级插件。

> 状态：**⬜ 待开工（2026-12-21 已立案）** ｜ 归属：[9.3 AGY插件清单与本地链接终验](README.md) ｜ 上级：[步骤 9](../README.md)

## 一、当前现状核实

1. **本机 AGY 插件注册表与命名空间清晰无冲突**：通过 `GetAllPlugins` 实测，当前已加载插件为 `gdrive`、`gemini-api`、`dsh-dashboard`、`agy-files`、`agy-git`、`agy-steps`、`swarm`，尚未存在名为 `projects-mgr` 的插件或 MCP 服务，可安全使用 `name: "projects-mgr"` 与 MCP 服务名 `projects-mgr`（加载后命名空间为 `projects-mgr_projects-mgr`）——属实（出处：`GetAllPlugins` 实测输出）。
2. **本机 `~/.gemini/config/plugins.json` 已有 `F:/okzkx` 入口**：其中 `include_only` 当前为 `["agy-git", "agy-files", "agy-steps"]`，只需安全追加 `"projects-mgr"` 即可把当前源码仓库原位链接进 Antigravity，后续代码编译与单文件构建原地生效——属实（出处：`C:\Users\zengkaixiang\.gemini\config\plugins.json`）。

## 二、小步拆解与验收标准

### 9.3.1 补齐 AGY 插件标准清单、图标、Skill 与工作区追踪钩子
- **打算怎么做**：
  - 创建 `plugin.json`（严格只含规范允许字段：`name: "projects-mgr"`、`displayName: "Projects Mgr"`、`version: "0.1.0"`、`description`、`logo: "assets/logo.svg"`、3 条中文 `suggestedPrompts`）；
  - 创建 `mcp_config.json`（拉起编译好的纯 Rust 无头服务并传入 `--mcp` 与 `--data_dir=${PLUGIN_DATA}`，支持 `PROJECTS_MGR_APP_HTML` 热更新覆盖，且在 Windows 路径与二进制落点上提供清晰构建脚本）；
  - 创建高对比透明底方形 `assets/logo.svg`（适配浅色/深色主题）；
  - 创建 `skills/projects-mgr/SKILL.md`（指导 Agent 在用户要求打开多项目工作台、查开发步骤/Git/文件三合一面板时调用 `open_projects_mgr` 并传入当前工作区路径与初始专题）；
  - 参考同级 `agy-git` 创建 `hooks.json` 与 `hooks/track-workspace.mjs`（轻量记录最近活跃 AGY 会话工作区，便于无参打开时自动定位当前工程）；
  - 同步更新 `README.md` 与 `AGENTS.md`，清楚记录 Tauri 桌面版与 AGY 插件双形态构建及本地链接方式。
- **验收标准**：`plugin.json`、`mcp_config.json`、`hooks.json` 全部通过严格 JSON 语法校验；`SKILL.md` 携带规范 Frontmatter；不把任何本地凭据或运行态缓存写入仓库。
- **明确不碰**：不把 `target/` 下大体积编译产物提交进 Git（由构建脚本生成到本地路径，并在文档与脚本中标明一键构建方式）。

### 9.3.2 编写链接脚本并链接进本机 Antigravity
- **打算怎么做**：在 `scripts/link-agy-plugin.ps1` 提供幂等的一键构建并链接脚本（构建单文件 UI + Release 无头 Rust MCP 二进制，并幂等更新 `~/.gemini/config/plugins.json` 将 `"projects-mgr"` 加入 `F:/okzkx` 的 `include_only`）；实际运行该脚本完成本机链接，随后调用只读 `GetAllPlugins` 接口核验 `projects-mgr` 插件、Skill 与 `projects-mgr_projects-mgr` MCP 服务均已进入 AGY 发现列表（如当前会话支持则给出 `[Projects Mgr](customization://projects-mgr)` 管理链接）。
- **验收标准**：`~/.gemini/config/plugins.json` 格式完好且保留全部既有插件；`GetAllPlugins` 准确返回 `name: "projects-mgr"`, `dir: "projects-mgr"`, `mcp: ["projects-mgr_projects-mgr"]`。
- **明确不碰**：严禁直接修改 `~/.gemini/config/config.json`，严禁影响 `agy-git`、`agy-files`、`agy-steps`、`dsh_dashboard` 的现有状态。

### 9.3.3 双端全流程冒烟与真机视觉终验
- **打算怎么做**：跑通全仓 `cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`、`npm run typecheck`、`npm run build`、`npm run build:agy` 与 Tauri Release 构建；运行 MCP stdio 全链路冒烟脚本验证 `projects-mgr` MCP 服务可直接返回自包含 `dist/agy-app.html` 与本仓库实时 9 步路线图/Git/文件数据；完成 Tauri 桌面版与 AGY 单文件页面（宽屏 Global View 与窄屏 Aux Pane）的真实截图视觉核验，确保双端体验一致且零退化。
- **验收标准**：全部 Rust、前端、MCP 冒烟与视觉验收项全绿，桌面版与 AGY 插件端共用同一套纯 Rust 核心与 React 界面且无架构回归。
- **明确不碰**：不附带额外遥测、自动更新或未转正外置拓展。
