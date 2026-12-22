---
schema: agy-steps/v1
kind: step
id: 14
title: MCP直启瘦身与CLI子命令及增量构建
milestone: M14
status: completed
status_label: 全段收官
summary: 砍掉 Antigravity 插件中常驻的 Node 包装进程改为直接拉起纯 Rust MCP 二进制，为双端二进制补齐实用 CLI 子命令，并落地按内容指纹判断改动的一键增量 Release 编译脚本
updated_at: "2026-12-22"
docs:
  plans:
    - title: 施工计划：MCP直启瘦身与CLI子命令及增量构建
      path: 施工计划：MCP直启瘦身与CLI子命令及增量构建.md
---

# 步骤 14：MCP 直启瘦身与 CLI 子命令及增量构建

> 状态：**✅ 全段收官（2026-12-22）** ｜ 对应[执行路线图](../学习目标实现步骤.md)

完整保留 Antigravity（AGY）内嵌可视化工作台与全部 MCP 工具能力，砍掉中间常驻的 Node.js 包装进程以直接降低内存占用，同时在纯 Rust 二进制中补齐可直接从终端调用的 CLI 子命令，并提供一套真正“只有改动才重新编译”的一键增量 Release 构建脚本；本步骤不破坏既有双宿解耦边界，也不改动任何 API Key / DPAPI 安全红线。

## 计划

### 为什么要做这一步

1. **去掉多余的常驻 Node 进程降内存**：当前 `mcp_config.json` 通过 `node scripts/launch-mcp.mjs` 间接拉起 `projects-mgr-mcp.exe`，导致 AGY 运行时会白白常驻一个只做信号转发的 Node.js 进程；改为直接拉起纯 Rust 二进制即可零功能损失省下这层进程开销。
2. **让二进制本身直接好用**：目前 `projects-mgr-mcp.exe` 只能作为 stdio MCP 服务端运行，`projects-mgr.exe` 也只有零散启动参数；补齐标准 CLI 子命令（查监控列表、项目摘要、开发步骤进度、Git 工作区状态、单仓实时探测与 `--json` 输出）后，在终端、脚本或其他不支持 MCP 的 Agent 中也能秒查状态。
3. **解决每次全量重编耗时与 Windows 文件锁痛点**：目前重编桌面版和插件版需要手敲多条前端与 Cargo 命令，且 `link-agy-plugin.ps1` 每次都会无条件重新打包前端并编译 Rust；更麻烦的是桌面版或 MCP 进程正在运行时，Windows 会锁定目标 `.exe` 导致覆盖失败。需要一套按输入文件指纹判断改动、无改动毫秒级跳过且能无痛避让运行中 `.exe` 锁的一键增量构建脚本。

### 总体打算怎么干

1. **MCP 直启去 Node 壳与 CLI 子命令补齐（`14.1`）**：在纯 Rust 根 crate `src/cli.rs` 中新增 `list`、`summary`、`steps`、`git`、`probe`、`help` 子命令与 `--json` 输出，零 Tauri 耦合同时接入 `projects-mgr-mcp.exe` 与 `projects-mgr.exe`；将 `mcp_config.json` 改为直接启动编译好的 `projects-mgr-mcp.exe` 并移除冗余常驻 Node 壳，同步更新文档并完成 MCP 直启与 CLI 子进程实测。
2. **一键增量编译构建脚本与全量回归终验（`14.2`）**：新增 `scripts/build-release.ps1`（并暴露 `npm run build:release`），对桌面前端、AGY 单文件前端、纯 Rust 无头 MCP/CLI 二进制、Tauri 桌面版四条产线分别计算源码/配置/锁文件 SHA-256 指纹并缓存到 `target/.incremental-build-cache.json`，无改动直接跳过、有改动仅编受影响目标，遇到运行中 `.exe` 被 Windows 锁定时自动改名 `.old` 避让；让 `scripts/link-agy-plugin.ps1` 复用增量构建，最后完成全仓静态检查、测试与增量/双宿实机终验。

### 明确不碰什么（红线）

- 绝不删除或削弱 AGY 内嵌 MCP App 面板（`ui://projects-mgr/app.html`、`open_projects_mgr` 双入口与 66 项 app-only 工具保持 100% 完整）。
- CLI 子命令与 MCP 同样严禁暴露任何明文 API Key 或 Windows DPAPI 密钥接口，也不在无显式授权时静默执行 `git push` 或收费大模型请求。
- 绝不手工改写 `~/.gemini/config/config.json`，也绝不把 `target/`、`dist/` 或增量构建缓存提交进 Git。

## 结果

全段收官（2026-12-22）：步骤 14 全部 2 个分段（`14.1`～`14.2`，6 个小步）均已收官验收。`mcp_config.json` 已切至直启纯 Rust 二进制 `./target/release/projects-mgr-mcp.exe` 并删除冗余常驻 `scripts/launch-mcp.mjs`，完整保留 Antigravity 内嵌可视化面板与 76 项工具；纯 Rust 根库及双端二进制已补齐 `list`/`summary`/`steps`/`git`/`probe`/`help` 与 `--json` 只读 CLI 子命令；`scripts/build-release.ps1`（`npm run build:release`）与 `scripts/link-agy-plugin.ps1` 已落地四产线 SHA-256 内容指纹一键增量构建（零改动 `0.28s` 全跳过，运行中 `.exe` 自动改名 `.old` 无痛避让）。全仓 `tsc`、Clippy 零警告、134 项测试、双端 Release CLI 实跑、直启 MCP 握手及 `GetAllPlugins` 实时发现全部通过。

## 施工顺序

| 段 | 文件夹 | 计划做什么 | 实际结果 | 状态 |
|---|---|---|---|---|
| 14.1 | [14.1-MCP直启去Node壳与CLI子命令补齐](14.1-MCP直启去Node壳与CLI子命令补齐/README.md) | 纯 Rust 补齐 `list`/`summary`/`steps`/`git`/`probe` CLI 子命令接入双端二进制，并将 `mcp_config.json` 改为直启 `projects-mgr-mcp.exe` 砍掉常驻 Node 壳 | 已落地六大只读 CLI 子命令并切至直启纯 Rust MCP 二进制，移除常驻 Node 壳，Clippy 零警告、134 项测试与直启握手全绿 | ✅ 收官 |
| 14.2 | [14.2-一键增量编译构建脚本与全量回归终验](14.2-一键增量编译构建脚本与全量回归终验/README.md) | 落地按内容指纹判改动的 `scripts/build-release.ps1`（含 Windows 锁文件 `.old` 避让）与 `link-agy-plugin.ps1` 复用，并完成全量回归与双宿终验 | 已落地四产线增量构建（零改动 0.28s 跳过、锁文件无痛 `.old` 避让）与 `link-agy-plugin.ps1` 复用，全仓 134 项测试与双端 Release 实跑全绿 | ✅ 收官 |

## 详细材料

- [施工计划：MCP直启瘦身与CLI子命令及增量构建](施工计划：MCP直启瘦身与CLI子命令及增量构建.md)
- [14.1 MCP直启去Node壳与CLI子命令补齐](14.1-MCP直启去Node壳与CLI子命令补齐/README.md)
- [14.2 一键增量编译构建脚本与全量回归终验](14.2-一键增量编译构建脚本与全量回归终验/README.md)
