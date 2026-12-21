---
schema: agy-steps/v1
kind: segment
id: "9.3"
step: 9
title: AGY插件清单与本地链接终验
status: completed
status_label: 已收官
summary: 补齐 AGY 插件标准清单、图标、Skill 与工作区钩子，安全链接进本机 ~/.gemini/config/plugins.json，完成 GetAllPlugins、MCP 冒烟与双端真机终验
---

# 9.3 AGY插件清单与本地链接终验

> 状态：**✅ 已收官**（2026-12-21）｜ 上级：[步骤 9：Agy插件化封装与本地链接](../README.md)

## 计划

在工程根目录补齐 Antigravity 插件所需的全部标准清单与生态资产，将本仓库安全链接进本机 `~/.gemini/config/plugins.json`，完成 `GetAllPlugins` 发现校验、MCP stdio 全链路冒烟以及 Tauri 桌面版与 AGY 插件单文件页面的双端真机验收，实现里程碑 M9 圆满交付；本段不涉及 DSH / Codex 插件打包，也不修改 `~/.gemini/config/config.json`。

- **打算怎么做**：
  - 在仓库根目录创建 `plugin.json`、`mcp_config.json`、`assets/logo.svg`、`skills/projects-mgr/SKILL.md` 与工作区追踪钩子 `hooks.json` / `hooks/track-workspace.mjs`，并在 `README.md` 与 `AGENTS.md` 补充桌面版与 AGY 插件双形态构建及热迭代说明。
  - 提供一键链接脚本，并将 `"projects-mgr"` 安全追加到本机 `C:\Users\zengkaixiang\.gemini\config\plugins.json` 的 `F:/okzkx` `include_only` 列表中（完整保留既有 `agy-git`/`agy-files`/`agy-steps`），调用 `GetAllPlugins` 确认插件、`projects-mgr_projects-mgr` MCP 服务与 Skill 均被准确识别。
  - 跑通全仓 Rust `clippy`/`test`、桌面版与 AGY 单文件双端构建、MCP stdio 全流程冒烟脚本以及真实界面视觉截图终验。
- **明确不碰什么**：绝不手工编辑 `~/.gemini/config/config.json`，不删改或停用用户既有的 `agy-git`/`agy-files`/`agy-steps` 插件，不引入未转正的外置拓展模块。

## 结果

已收官（2026-12-21）：仓库根目录已补齐标准 AGY 插件清单与配套资产，已通过幂等脚本 `scripts/link-agy-plugin.ps1` 构建并安全链接进本机 `~/.gemini/config/plugins.json`（完整保留其他既有插件，未触碰 `config.json`）。在线 `GetAllPlugins` RPC 实测准确返回 `name: "projects-mgr"`、`dir: "projects-mgr"`、`skills: ["projects-mgr"]`、`hooks: true` 与 `mcp: ["projects-mgr_projects-mgr"]`；全仓多宿主解耦审计零违规、`cargo clippy --workspace --all-targets -- -D warnings` 零警告、119 项单元/集成测试全绿；MCP stdio 全链路冒烟验证 69 项工具（零明文密钥工具）与真实 `dist/agy-app.html`（`1,020.86 kB` / `0.97 MiB`）直连 `projects-mgr-mcp.exe`（`4.85 MiB`），并通过 AGY Global View（`1280×800` 浅色）、AGY Aux Pane（`480×860` 深色）与 Tauri Release 桌面版（`1334×858`）三张实机截图人工审图终验。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
|---|---|---|---|
| 9.3.1 | 补齐根目录 `plugin.json`、`mcp_config.json`、`assets/logo.svg`、`skills/projects-mgr/SKILL.md` 及工作区追踪钩子，并同步更新 `README.md` 与 `AGENTS.md` | 已补齐全部标准清单、`scripts/launch-mcp.mjs` 启动器、图标、Skill、工作区钩子与双形态文档，JSON 校验与钩子隔离冒烟全绿 | `554506f` |
| 9.3.2 | 编写可复现链接脚本并将 `"projects-mgr"` 安全注册进本机 `~/.gemini/config/plugins.json`，通过 `GetAllPlugins` 核验插件与 MCP 服务发现 | 已落地幂等脚本 `scripts/link-agy-plugin.ps1` 并实机链接，二次复跑幂等无重复，`GetAllPlugins` 准确发现 `projects-mgr` 与 `projects-mgr_projects-mgr` | `895f5e9` |
| 9.3.3 | 跑通全仓 Rust/前端零警告检查、桌面版与 AGY 单文件双端构建、MCP stdio 全链路冒烟及双端视觉截图终验 | 全仓解耦审计、Clippy 零警告、119 项测试、69 工具 MCP 冒烟、Release 双产物及 3 视图实机截图审图与精修全部通过 | `0de3a4e` |

## 详细材料

- [施工计划：AGY插件清单与本地链接终验](施工计划：AGY插件清单与本地链接终验.md)
- [步骤 9 总纲施工计划](../施工计划：Agy插件化封装与本地链接.md)
