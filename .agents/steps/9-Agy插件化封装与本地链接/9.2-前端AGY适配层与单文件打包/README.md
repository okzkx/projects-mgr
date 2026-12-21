---
schema: agy-steps/v1
kind: segment
id: "9.2"
step: 9
title: 前端AGY适配层与单文件打包
status: completed
status_label: 已收官
summary: 不复制任何业务组件，新增 McpAppTransport 与 AgyHostBridge 适配 AGY 宿主能力与主题变量，并通过单文件构建输出满足 CSP 的 dist/agy-app.html
---

# 9.2 前端AGY适配层与单文件打包

> 状态：**✅ 已收官**（2026-12-21）｜ 上级：[步骤 9：Agy插件化封装与本地链接](../README.md)

## 计划

在不复制任何一行三专题业务 UI 组件的前提下，为步骤 8 沉淀的容器化 `ProjectsMgrWorkbench` 补齐 AGY 专属通信传输层（`McpAppTransport`）与宿主能力桥接（`AgyHostBridge`），并搭建单文件打包管线输出满足 Antigravity iframe 沙箱与 CSP 要求的 `dist/agy-app.html`；本段不改动桌面版 Tauri 构建产物，也不修改本机 `~/.gemini/config/plugins.json`。

- **打算怎么做**：
  - 安装 `@modelcontextprotocol/ext-apps` 与 `vite-plugin-singlefile`，实现 `ui/src/transport/mcpAppTransport.ts`（经 `app.callServerTool` 调用 `9.1` 的 Rust MCP 工具，并基于轻量 `state_signature` 实现低开销防抖轮询刷新）。
  - 实现 `ui/src/host/agyHostBridge.ts`（`hostKind: 'agy'`、`aiMode: 'host_session'`、`shortcutProfile: 'embedded_safe'`），对接 AGY 宿主主题变量（`applyHostStyleVariables` + `onhostcontextchanged`）、窄屏 Aux Pane 自适应、对话侧栏 `updateModelContext`/`sendMessage`（Global View 按能力自动降级隐藏）与 `com.google.antigravity/toggle-aux-pane` 一键开源码文件。
  - 新增 `ui/agy-app.html`、`ui/src/agy-main.tsx` 与 `vite.agy.config.ts`，添加 `npm run build:agy` 产出单文件 `dist/agy-app.html`，校验零外链、体积远小于 10 MiB 且与桌面端共用同一套业务组件。
- **明确不碰什么**：绝不复制 `ui/src/components/` 下的业务视图，不向业务组件泄露 `@modelcontextprotocol/ext-apps` 直接引用。

## 结果

已收官（2026-12-21）：零复制复用全部 `ProjectsMgrWorkbench` 与三专题业务组件，完成 `McpAppTransport`、`AgyHostBridge` 与 `vite-plugin-singlefile` 单文件构建管线。产出零外链 `dist/agy-app.html`（体积 `1,019,676` 字节 / 约 `0.97 MiB`，gzip `276.56 kB`，远低于 10 MiB 上限），与桌面端 `dist/index.html` 共存无冲突；多宿主解耦体检、`npm run typecheck`、`npm run build:all`、`cargo clippy --workspace --all-targets -- -D warnings` 及全仓 119 项测试全绿。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
|---|---|---|---|
| 9.2.1 | 引入 `@modelcontextprotocol/ext-apps` 与 `vite-plugin-singlefile`，实现 `McpAppTransport` 对接 Rust MCP 工具与轻量状态指纹轮询同步 | 已落地 `ui/src/transport/mcpAppTransport.ts` 全量接口转发与 2500ms 页面可见态指纹轮询，`npm run typecheck` 全绿 | `765bb33` |
| 9.2.2 | 实现 `AgyHostBridge` 对接宿主主题变量实时同步、窄屏 Aux Pane 自适应、对话上下文/发消息能力探测与侧栏打开文件扩展 | 已落地 `ui/src/host/agyHostBridge.ts`、宿主浅深主题同步、能力门控对话交互、侧栏开文件与窄屏响应式 CSS，`npm run build` 全绿 | `0774b7f` |
| 9.2.3 | 搭建 `ui/agy-app.html`、`ui/src/agy-main.tsx` 与 `vite.agy.config.ts` 单文件构建管线，验证零外链 `dist/agy-app.html` 复用主壳与双端零冲突 | 已落地单文件构建与 `build:agy`/`build:all`，产出零外链 `0.97 MiB` `dist/agy-app.html` 且解耦体检与 119 项测试全绿 | `82b864f` |

## 详细材料

- [施工计划：前端AGY适配层与单文件打包](施工计划：前端AGY适配层与单文件打包.md)
- [步骤 9 总纲施工计划](../施工计划：Agy插件化封装与本地链接.md)
