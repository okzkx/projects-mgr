# projects-mgr — Agent 行为总纲

> 基于 Rust + Tauri v2 + React/Vite（支持浅色 / 深色 / 米黄羊皮纸三套主题）的本地多项目开发平台工作台，同时以**独立 Tauri 桌面软件**与 **Antigravity（AGY）MCP App 插件**双形态运行并 100% 共享同一套纯 Rust 核心与 React 界面，整合开发步骤（严格只认 `.agents/steps`）、Git 管理、文件管理与预览三大专题以及大模型 CLI / API Key 协同与 `.agents` 技能中心能力。早期 GPUI 版本已归档在本地 `archive/gpui` 分支。

本文件是 Agent 在本工程内协作的最高优先级约定；细则沉淀到 `.agents/` 对应目录，不在本文件展开。

## 目录职责

| 路径 | 职责 |
|------|------|
| `.agents/steps/` | 本工程的开发步骤根目录（同时也是本软件运行时唯一识别的步骤目录约定），遵循 `schema: agy-steps/v1` |
| `.agents/docs/` | 背景知识、设计取舍、排查结论；解释型知识，不是运行时配置 |
| `.agents/rules/` | 稳定的必须/禁止行为约束；不会被自动注入，相关任务必须显式引用 |
| `.agents/skills/` | 可执行流程与工具封装；每个 Skill 必含 `SKILL.md`，`description` 承担自动匹配触发 |

## 工程核心硬约束

- **开发步骤路径单一约定**：本软件运行时只识别 `<项目根>/.agents/steps`，不回退扫描其他历史步骤路径；本工程自身全部步骤文档也统一落在 `.agents/steps/`。
- **多宿主解耦红线**：纯 Rust 核心根包（`src/`，含 `src/mcp/` 无头 stdio MCP Server）严禁出现 `tauri::` 或 GPUI 依赖；前端 `ui/src/` 仅允许 `ui/src/transport/tauriTransport.ts` 与 `ui/src/host/tauriHostBridge.ts` 导入 `@tauri-apps/`，仅允许 `ui/src/transport/mcpAppTransport.ts`、`ui/src/host/agyHostBridge.ts` 与 `ui/src/agy-main.tsx` 导入 `@modelcontextprotocol/ext-apps`；组件样式严格限定在 `.pm-root` 命名空间内（桌面整页样式仅放 `ui/src/desktop-host.css`）。
- **AGY 插件形态约定**：根目录提供 `plugin.json`、`mcp_config.json`（直接拉起编译后的纯 Rust 无头二进制 `./target/release/projects-mgr-mcp.exe`，不经过常驻 Node 包装进程）、`assets/logo.svg`、`skills/projects-mgr/SKILL.md` 与 `hooks.json` / `hooks/track-workspace.mjs`；通过 `scripts/build-release.ps1`（`npm run build:release`）按内容指纹一键增量构建双端产物（含运行中 `.exe` 锁 `.old` 避让），并通过 `scripts/link-agy-plugin.ps1` 增量构建并幂等链接进 `~/.gemini/config/plugins.json`（严禁手改 `~/.gemini/config/config.json` 或将 `target/`、`dist/` 产物提交进 Git）。
- **两级分支与文档粒度**：大步骤 `N` 与分段 `N.M` 建目录与独立文档（`N-中文名/`、`N.M-中文名/`），小步骤 `N.M.K` 不单独建文档或子目录，其任务摘要记在所属 `N.M` 文档、改动细节写入 `step/<N.M>` 分支上的 `type(<N.M.K>): 摘要` 提交正文。
- **全程大白话**：路线图、步骤/段 README、施工计划、登记处以及 Git 提交说明都用普通人一眼能看懂的大白话写清楚，不堆砌术语或代码符号墙。
- **安全与隐私红线**：严禁把任何 API Key、凭据、会话临时产物或 Harness 运行态（缓存、数据库、日志）写入本仓库。

## 沉淀约定

- 先识别已有上下文，再决定去向：开发步骤进 `steps/`，约束进 `rules/`，知识进 `docs/`，流程进 `skills/`。
- 优先复用已有 Skill 与文档，不为同一工作流维护两套等价正文。

## 工作约定

- 新生成的文本文件默认 UTF-8、CRLF、不带 BOM；Windows 文件名冒号一律使用中文全角 `：`。
- 优先最小、可读、可维护的实现；除非用户明确要求先出计划，任务直接执行。
