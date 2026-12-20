---
schema: agy-steps/v1
kind: segment
id: "6.1"
step: 6
title: 大模型配置凭据安全与流式调用引擎
status: completed
status_label: 已完成
summary: 搭建多套本地 CLI 与 OpenAI/Anthropic HTTP API Profile 配置、Windows DPAPI 安全存 Key 与探活，以及支持流式输出和超时中止的统一异步执行器
---

# 6.1 大模型配置凭据安全与流式调用引擎

> 状态：**✅ 已完成（2026-12-21）** ｜ 上级：[步骤 6：大模型CLI与API调度及AI协同](../README.md)

## 计划

先搭好安全、通用、可随时叫停的大模型执行底层：把本机 CLI 工具（`agy`/`claude`/`codex`/`gemini`/自定义）和 OpenAI/Anthropic HTTP API Key 统一收口到多 Profile 配置面板中，用 Windows DPAPI 或环境变量保护密钥安全，并跑通流式输出、超时保护与任务日志持久化，为 `6.3` 工作流与 `6.4` 对话抽屉提供可靠底座；本段不做具体业务按钮与 Skill 管理。

- **打算怎么做**：
  - 设计多 Profile 模型配置与设置界面（本地 CLI 自动探测与自定义命令模板 + OpenAI 兼容 / Anthropic HTTP API 参数）。
  - 实现 API Key 安全落盘（Windows DPAPI 加密存入独立数据目录或引用环境变量名，绝不明文写入仓库/日志）与一键连通性探活测试。
  - 实现统一异步流式调度器（按项目隔离工作目录、清理冲突宿主环境变量、流式解析、超时中止与 `taskkill` 清理进程树、HTTP SSE 流式拉取与任务日志持久化）。
- **明确不碰什么**：不做 `.agents/skills` 检测与更新（留给 `6.2`）；不做步骤卡片触发和对话抽屉（留给 `6.3`、`6.4`）。

## 结果

已完整落地大模型多 Profile 供应方配置、Windows DPAPI 本地加密凭据保护、多通道连通性探活以及统一异步流式执行引擎，85 项自动化测试与 Clippy 零代码警告全部通过：

- **多供应方配置与米黄色设置弹窗（`6.1.1`）**：新增 `src/ai/config.rs` 与 `src/ai/cli_probe.rs`，支持多套 Profile 在「本机命令行工具（自动探测 `agy`/`claude`/`codex`/`gemini` 及自定义模板）」「OpenAI 兼容接口」「Anthropic 原生接口」间自由切换，普通配置落盘到应用独立数据目录 `ai_profiles.json`（绝不写入项目仓库），顶栏新增「设置」按钮并接入 `Ctrl+Shift+P` 命令面板。
- **DPAPI 凭据加密、日志脱敏与探活（`6.1.2`）**：新增 `src/ai/secrets.rs` 与 `src/ai/probe.rs`，通过 Windows 原生 DPAPI（`CryptProtectData`/`CryptUnprotectData`）将 API Key 加密写入独立数据目录 `secrets.dat` 或绑定环境变量名，提供密钥脱敏工具与本机/HTTP 一键探活测试，单测验证加解密往返、落盘零明文及 Mock HTTP 200/401 响应。
- **统一流式调度器与进程树保护（`6.1.3`）**：新增 `src/ai/runner.rs`，实现按项目目录隔离运行的 CLI 流式执行器（隐藏窗口、自动剥离宿主冲突环境变量、支持纯文本与 StreamJson 解析、取消或超时时通过 `taskkill /T /F` 清理整棵进程树）以及 OpenAI/Anthropic HTTP SSE 逐行流式拉取，并将脱敏后的任务运行记录追加至独立数据目录 `ai_logs/runs.jsonl`。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
|---|---|---|---|
| 6.1.1 | 设计大模型供应方配置模型与设置视图：支持多套 Profile 切换，覆盖「本地 CLI 通道」（自动探测 `agy`/`claude`/`codex`/`gemini` 及自定义命令行模板）与「HTTP API Key 通道」（OpenAI 兼容与 Anthropic 协议、Base URL、模型名、超时与代理） | 已完成 | `9954757` |
| 6.1.2 | 实现 API Key 安全存储（使用 Windows DPAPI 本地加密落盘至应用独立数据目录或绑定环境变量名，严禁明文写入项目仓库和日志）与一键连通性探活测试 | 已完成 | `9186c3e` |
| 6.1.3 | 实现统一异步 AI 调度器：按当前项目隔离工作目录执行 CLI 子进程（清理冲突环境变量、逐行流式输出解析、超时与 `taskkill` 中止、并发队列）与 HTTP SSE 流式拉取，并持久化任务运行日志 | 已完成 | `18b80f4` |

## 详细材料

- [施工计划：大模型配置凭据安全与流式调用引擎](施工计划：大模型配置凭据安全与流式调用引擎.md)
- [步骤 6 总纲施工计划](../施工计划：大模型CLI与API调度及AI协同.md)
