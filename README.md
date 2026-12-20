# projects-mgr（项目管理器）

> 一款基于 Rust 与 GPUI、偏向 Zed 编辑器高密度克制布局与默认米黄色主题的本地多项目管理桌面工作台，将「开发步骤（严格只认 `.agents/steps`）」「Git 管理」「文件管理与预览」三大专题与大模型 CLI / API Key 协同有机整合在一个应用内，方便同时监控与推进多个本地项目。

## 快速开始

工程初始化于 2026-12-21，当前已完成工程骨架与全套开发步骤路线立案，尚未开始业务代码编写（后续在步骤 1.1 中建立 Rust 2024 + GPUI 0.3 工程配置并逐步落地）。

- 开发总路线图：[`.agents/steps/学习目标实现步骤.md`](.agents/steps/学习目标实现步骤.md)
- 待修复清单：[`.agents/steps/待修复清单/待修复清单.md`](.agents/steps/待修复清单/待修复清单.md)
- 外置拓展需求：[`.agents/steps/外置拓展需求/外置拓展需求.md`](.agents/steps/外置拓展需求/外置拓展需求.md)

### 规划技术栈与核心定位

- **桌面端底座**：Rust 2024 + GPUI（参考同工作区 `win-software-mgr` 的 GPUI 0.3 桌面实践），偏向 Zed 编辑器信息密度与键盘流，默认提供温润米黄色主题。
- **多项目全局管理**：整合现有 `agy-projects` 与 `agy-steps` 插件的全局多项目监控能力，在统一侧栏与全局总览中同时掌握所有项目的分支状态、变更计数、远端同步、步骤进度与待修复数量。
- **三大核心专题与有机联动**：开发步骤专题（**运行时严格只认 `<项目根>/.agents/steps`**，做完后即可直接打开本仓库管理自身开发步骤）、Git 管理专题、文件管理与预览专题，三者之间支持全链路双向跳转、分屏对照与统一命令面板。
- **大模型 CLI / API Key 协同与 `.agents` 技能管理**：支持调用本机 `agy`、`claude`、`codex`、`gemini` 或自定义 CLI，也支持安全配置 OpenAI 兼容 / Anthropic HTTP API Key，内置对用户及项目 `.agents/skills` 所需工作流 Skill（如 `step-init`、`step-design`、`step-work`、`step-finish`、`auto-commit`、`merge-chain`）的检测、添加与安全更新，支持通过 `/step-init` 智能查阅项目既有文档、Git 提交历史与具体源码实现来还原并标准化 `.agents/steps`，并驱动步骤施工收官、Git 自动提交/生成提交语以及带三专题上下文注入的侧边 AI 对话。

## 目录结构

| 路径 | 用途 |
|------|------|
| `AGENTS.md` | Agent 行为总纲与目录约定 |
| `.agents/steps/` | 本工程（亦是本软件运行时唯一识别）的开发步骤路线图、分段计划与登记处 |
| `.agents/docs/` | 背景知识、设计取舍与排查结论（解释型知识，非运行时配置） |
| `.agents/rules/` | 稳定的必须/禁止约束，相关任务显式引用 |
| `.agents/skills/` | 可执行流程、工具封装与显式入口 |

## 参与约定

- Agent 协作规范见 [AGENTS.md](AGENTS.md)。
- 开发步骤遵循 `schema: agy-steps/v1` 规范与两级分支推进方式（`main` → `step/<N>` → `step/<N.M>` → `N.M.K` 单笔提交）。
- 长期知识沉淀到 `.agents/docs/`，硬约束进入 `.agents/rules/`，可执行流程进入 `.agents/skills/`。
