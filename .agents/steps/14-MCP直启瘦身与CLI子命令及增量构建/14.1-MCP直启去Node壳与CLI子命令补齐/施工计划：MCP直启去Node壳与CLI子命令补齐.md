# 施工计划：MCP 直启去 Node 壳与 CLI 子命令补齐

一句话说明：把 `mcp_config.json` 改为直接启动纯 Rust 无头二进制 `./target/release/projects-mgr-mcp.exe` 以彻底砍掉中间常驻 Node 进程，并为双端二进制补齐 `list`/`summary`/`steps`/`git`/`probe`/`help` 与 `--json` CLI 子命令；本段不改动前端 UI 与一键增量编译脚本。

> 状态：**🚧 施工中（2026-12-22）** ｜ 归属：[14.1 README](README.md) ｜ 总纲：[步骤 14 施工计划](../施工计划：MCP直启瘦身与CLI子命令及增量构建.md)

## 一、小步拆解与验收标准

1. **14.1.1 扩展纯 Rust `src/cli.rs` 只读子命令**：复用 `ProjectStore`、`MonitorEngine`、`steps_load_workspace`、`git_get_working_status` 提供 `list`、`summary`、`steps`、`git`、`probe`、`help` 与 `--json` 输出，不启文件监听、不改 `ui_state.json`、不暴露任何凭据，补齐单元测试。
2. **14.1.2 接入双端二进制与子进程集成测试**：在 `src/bin/projects-mgr-mcp.rs`（默认 stdio MCP、带子命令直出结果）与 `src-tauri/src/main.rs`（带子命令挂回父控制台无窗退出）统一接入，并在 `tests/m9_mcp_server_tests.rs` 补齐真实子进程 CLI 与 MCP 双轨测试。
3. **14.1.3 切换 `mcp_config.json` 直启纯 Rust 二进制**：经 `GetAllPlugins` 核实 `command` 使用 `./target/release/projects-mgr-mcp.exe`（由宿主设置 `cwd` 为插件根并展开 `args` 里的 `${PLUGIN_ROOT}`），移除冗余 `scripts/launch-mcp.mjs`，同步 `AGENTS.md`/`README.md`/`skills/projects-mgr/SKILL.md` 并实测直启 MCP 握手。
