---
schema: agy-steps/v1
kind: segment
id: "14.2"
step: 14
title: 一键增量编译构建脚本与全量回归终验
status: completed
status_label: 收官
summary: 落地按源码与配置内容指纹判断改动的一键增量 Release 构建脚本（含 Windows 运行中 exe 锁自动改名避让），让链接脚本复用增量逻辑并完成全仓回归与双宿实测终验
---

# 14.2 一键增量编译构建脚本与全量回归终验

> 状态：**✅ 收官（2026-12-22）** ｜ 上级：[步骤 14：MCP 直启瘦身与 CLI 子命令及增量构建](../README.md)

## 计划

打造一套开箱即用的一键增量 Release 构建脚本（`scripts/build-release.ps1` + `npm run build:release`），对桌面前端、AGY 单文件前端、纯 Rust 无头 MCP/CLI 二进制和 Tauri 桌面版四条产线分别按内容指纹判断是否真有改动，无改动毫秒级跳过、有改动按需重编，并妥善处理 Windows 运行中 `.exe` 被占用的锁定问题，随后完成全步骤回归终验。

### 打算怎么做

1. 编写 `scripts/build-release.ps1` 并在 `package.json` 挂载 `build:release` 与 `build:release:force`，四条产线独立计算 SHA-256 指纹并缓存到 `target/.incremental-build-cache.json`，支持 `-Target`、`-Force`、`-CheckOnly` 及 Windows 运行中 `.exe` 自动改名 `.old` 避让与清理。
2. 改造 `scripts/link-agy-plugin.ps1` 复用增量构建脚本，同步更新 `README.md` 与 `AGENTS.md`，实测验证全量、零改动跳过、单改前端、单改 Rust 与强制重编五种场景。
3. 执行全仓 `typecheck`、`clippy`、`cargo test --workspace`、双宿增量 Release、CLI 实跑与 AGY `GetAllPlugins` 核验。

### 明确不碰什么

- 不强杀用户正在运行的桌面程序或 AGY MCP 进程。
- 不将 `target/`、`dist/` 或构建缓存文件提交进 Git。
- 不改变 Tauri / Vite 既有双宿打包产物路径与 `.pm-root` 隔离红线。

## 结果

已收官（2026-12-22）：已落地四产线内容指纹一键增量 Release 构建脚本 `scripts/build-release.ps1`（`npm run build:release` / `build:release:check` / `build:release:force`），无改动 0.28s 全部跳过，运行中 `.exe` 被 Windows 锁定时自动改名 `.old` 避让；`scripts/link-agy-plugin.ps1` 已复用增量构建（零改动 0.17s 跳过并完成 `GetAllPlugins` 实时发现）；全仓 `tsc`、Clippy 零警告、134 项单元与集成测试、双端 Release CLI 实跑及直启 MCP 76 工具握手全部绿灯通过。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
|---|---|---|---|
| 14.2.1 | 实现 `scripts/build-release.ps1` 四产线内容指纹一键增量构建脚本（含 Windows 锁 `.old` 避让）并接入 `package.json` | 已落地 `ui`/`agy`/`mcp`/`desktop` 四产线 SHA-256 指纹与 `.old` 锁文件避让，首次实测无痛避让运行中 `projects-mgr-mcp.exe` 产出 5.25 MiB + 19.15 MiB，二次零改动 0.28s 全跳过 | `510dd73` |
| 14.2.2 | 改造 `scripts/link-agy-plugin.ps1` 复用增量构建并更新文档，实测零改动跳过与单端增量触发全场景 | 已复用增量构建并修复 `$LASTEXITCODE` 为空误判边界，零改动 0.17s 跳过且 `GetAllPlugins` 实时发现成功，五场景增量判定全部达标 | `294ba34` |
| 14.2.3 | 执行全仓静态检查、单元与集成测试、增量 Release 构建、CLI 实跑与 MCP 直启全量回归终验 | `npm run typecheck`、Clippy 零警告、全仓 134 项测试、双端 Release 二进制 CLI 实跑与直启 MCP 资源/76 工具握手全部通过 | 收官实测通过 |

## 详细材料

- [施工计划：MCP直启瘦身与CLI子命令及增量构建](../施工计划：MCP直启瘦身与CLI子命令及增量构建.md)
- [步骤 14 README](../README.md)
