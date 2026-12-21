---
schema: agy-steps/v1
kind: segment
id: "9.3"
step: 9
title: AGY插件清单与本地链接终验
status: planned
status_label: 待开工
summary: 补齐 AGY 插件标准清单、图标、Skill 与工作区钩子，安全链接进本机 ~/.gemini/config/plugins.json，完成 GetAllPlugins、MCP 冒烟与双端真机终验
---

# 9.3 AGY插件清单与本地链接终验

> 状态：**⬜ 待开工**（2026-12-21 已立案）｜ 上级：[步骤 9：Agy插件化封装与本地链接](../README.md)

## 计划

在工程根目录补齐 Antigravity 插件所需的全部标准清单与生态资产，将本仓库安全链接进本机 `~/.gemini/config/plugins.json`，完成 `GetAllPlugins` 发现校验、MCP stdio 全链路冒烟以及 Tauri 桌面版与 AGY 插件单文件页面的双端真机验收，实现里程碑 M9 圆满交付；本段不涉及 DSH / Codex 插件打包，也不修改 `~/.gemini/config/config.json`。

- **打算怎么做**：
  - 在仓库根目录创建 `plugin.json`、`mcp_config.json`、`assets/logo.svg`、`skills/projects-mgr/SKILL.md` 与工作区追踪钩子 `hooks.json` / `hooks/track-workspace.mjs`，并在 `README.md` 与 `AGENTS.md` 补充桌面版与 AGY 插件双形态构建及热迭代说明。
  - 提供一键链接脚本，并将 `"projects-mgr"` 安全追加到本机 `C:\Users\zengkaixiang\.gemini\config\plugins.json` 的 `F:/okzkx` `include_only` 列表中（完整保留既有 `agy-git`/`agy-files`/`agy-steps`），调用 `GetAllPlugins` 确认插件、`projects-mgr_projects-mgr` MCP 服务与 Skill 均被准确识别。
  - 跑通全仓 Rust `clippy`/`test`、桌面版与 AGY 单文件双端构建、MCP stdio 全流程冒烟脚本以及真实界面视觉截图终验。
- **明确不碰什么**：绝不手工编辑 `~/.gemini/config/config.json`，不删改或停用用户既有的 `agy-git`/`agy-files`/`agy-steps` 插件，不引入未转正的外置拓展模块。

## 结果

尚未开工（2026-12-21 已立案）。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
|---|---|---|---|
| 9.3.1 | 补齐根目录 `plugin.json`、`mcp_config.json`、`assets/logo.svg`、`skills/projects-mgr/SKILL.md` 及工作区追踪钩子，并同步更新 `README.md` 与 `AGENTS.md` | 尚未开工 | 待施工 |
| 9.3.2 | 编写可复现链接脚本并将 `"projects-mgr"` 安全注册进本机 `~/.gemini/config/plugins.json`，通过 `GetAllPlugins` 核验插件与 MCP 服务发现 | 尚未开工 | 待施工 |
| 9.3.3 | 跑通全仓 Rust/前端零警告检查、桌面版与 AGY 单文件双端构建、MCP stdio 全链路冒烟及双端视觉截图终验 | 尚未开工 | 待施工 |

## 详细材料

- [施工计划：AGY插件清单与本地链接终验](施工计划：AGY插件清单与本地链接终验.md)
- [步骤 9 总纲施工计划](../施工计划：Agy插件化封装与本地链接.md)
