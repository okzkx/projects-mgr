# 施工计划：MCP 直启瘦身与 CLI 子命令及增量构建

一句话说明：在不损失任何 Antigravity 内嵌面板功能的前提下，砍掉中间常驻的 Node 包装进程改为直启纯 Rust MCP 二进制，为双端可执行文件补齐实用 CLI 子命令，并落地一套只有源码或配置真改动才重编的一键增量 Release 编译脚本；本计划不改动前端交互样式，也不碰 API Key / DPAPI 安全红线。

> 状态：**⬜ 已立案待开工（2026-12-22）** ｜ 归属：[步骤 14 README](README.md) ｜ 路线图：[学习目标实现步骤](../学习目标实现步骤.md)

## 一、当前现状核实

1. **AGY 插件目前多挂了一层常驻 Node.js 进程** — 属实（出处：`mcp_config.json:1-12`、`scripts/launch-mcp.mjs:1-56`、实测 `GetAllPlugins` 实时返回）。当前配置通过 `node ${PLUGIN_ROOT}/scripts/launch-mcp.mjs` 启动 `target/release/projects-mgr-mcp.exe`，而 `launch-mcp.mjs` 运行期间除了转发信号外不承担任何业务逻辑，白白增加一个常驻 Node 进程内存开销；实测 AGY 运行时已经把 `${PLUGIN_ROOT}` 正确展开且把 `cwd` 设为插件根目录。
2. **双端二进制的命令行能力仍停留在启动参数层** — 属实（出处：`src/cli.rs:10-190`、`src/bin/projects-mgr-mcp.rs:1-22`、`src-tauri/src/main.rs:8-37`）。`projects-mgr-mcp.exe` 当前无条件进入 stdio MCP 循环（仅支持 `--version`），无法直接执行查询类 CLI 命令；`projects-mgr.exe` 仅支持 `--version`、`--self-check` 和窗口定位参数，缺少面向日常终端与脚本的 `list`、`summary`、`steps`、`git`、`probe` 等子命令及 `--json` 机器可读输出。
3. **构建与链接脚本缺少一键增量编译与 Windows 锁文件避让** — 属实（出处：`package.json:7-16`、`scripts/link-agy-plugin.ps1:20-38`、实测本机进程列表）。目前 `package.json` 仅有 `build` / `build:agy` / `build:all` / `tauri:build`，没有一键同时构建双端 Release `.exe` 的脚本；`link-agy-plugin.ps1` 每次运行都会无条件重新执行 `npm run build:all` 和 `cargo build --release --bin projects-mgr-mcp`；同时在 Windows 上当 `projects-mgr.exe` 或 `projects-mgr-mcp.exe` 处于运行状态时，直接覆盖目标 `.exe` 会触发文件占用锁定，需要在脚本中通过同盘改名为 `.old` 的无痛方式安全避让。
4. **纯 Rust 核心服务已具备全部只读查询能力** — 属实（出处：`src/service/mod.rs:1-80`、`src/mcp/tools.rs:208-265`）。`WorkspaceService`、`MonitorEngine`、`steps_load_workspace`、`git_get_working_status` 均位于零 `tauri::` 耦合的根 crate 中，CLI 子命令可以直接 1:1 复用，零业务逻辑重复。

## 二、分段拆解与验收标准

### 14.1 MCP 直启去 Node 壳与 CLI 子命令补齐

- **一句话目标**：让 AGY 直接拉起纯 Rust `projects-mgr-mcp.exe` 彻底省掉常驻 Node 包装进程，并让双端二进制同时拥有顺手、安全、支持人读与 `--json` 的 CLI 子命令。
- **交付内容**：
  1. `14.1.1`：扩展 `src/cli.rs`（必要时配轻量纯 Rust 命令执行函数），新增 `list`（监控项目清单）、`summary [路径]`（Git 与 `.agents/steps` 综合摘要）、`steps [路径]`（严格单路径开发步骤路线图进度与下一待办段）、`git [路径]`（当前分支、同步状态与四态变更统计）、`probe [路径]`（单仓实时探测）与 `help` 子命令，统一支持 `--json`、`--state-dir` / `--data-dir` 与清晰中文人读输出，补齐单元测试。
  2. `14.1.2`：将 CLI 子命令同时接入 `src/bin/projects-mgr-mcp.rs`（默认无子命令或带 `--mcp` 启动 stdio MCP Server；带子命令则直接执行退出）与 `src-tauri/src/main.rs`（带子命令时挂回父控制台执行退出、不弹出桌面窗口），补齐真实子进程集成测试（覆盖 CLI 子命令、JSON 校验、错误退出码以及不破坏既有 MCP 握手与 69 工具）。
  3. `14.1.3`：更新 `mcp_config.json` 直接指向 `${PLUGIN_ROOT}/target/release/projects-mgr-mcp.exe`（传 `--mcp --plugin-root=${PLUGIN_ROOT} --data_dir=${PLUGIN_DATA}`）砍掉常驻 `node` 进程，清理或退役不再需要的 `scripts/launch-mcp.mjs`，同步更新 `AGENTS.md`、`README.md` 与 `skills/projects-mgr/SKILL.md`，实测 `GetAllPlugins` 展开结果与纯二进制 MCP 管道握手。
- **过关判定线**：
  - `cargo clippy --workspace --all-targets -- -D warnings` 零警告、`cargo test --workspace` 全绿；
  - `projects-mgr-mcp.exe` 与 `projects-mgr.exe` 均实测跑通 `list`、`summary`、`steps`、`git`、`probe` 与 `--json`；
  - `mcp_config.json` 中不再出现 `node` 启动器，实测 `GetAllPlugins` 准确返回直启 `projects-mgr-mcp.exe` 且协议握手与 `open_projects_mgr` 正常。
- **明确不碰什么**：不改 `open_projects_mgr` 等既有 MCP 工具名与前端协议；不向 CLI 暴露明文 API Key、DPAPI 密钥或破坏性 Git 推送操作。

### 14.2 一键增量编译构建脚本与全量回归终验

- **一句话目标**：提供一套真正按内容指纹判断改动的一键增量 Release 构建工具，没改动的产线毫秒跳过、有改动的按需编译，且能无痛处理 Windows 运行中 `.exe` 文件锁。
- **交付内容**：
  1. `14.2.1`：新增 `scripts/build-release.ps1` 并在 `package.json` 添加 `build:release` / `build:release:force` 快捷命令。将构建拆分为 4 条可独立跳过/触发的产线：`ui`（桌面 `dist/index.html`）、`agy`（单文件 `dist/agy-app.html`）、`mcp`（`target/release/projects-mgr-mcp.exe`）、`desktop`（`target/release/projects-mgr.exe`，依赖 `ui` 内嵌）。每条产线按实际输入文件列表与内容计算 SHA-256 指纹（排除 `target/`、`dist/`、`node_modules/`、`.git/` 与 `.agents/`），对比产物是否存在及 `target/.incremental-build-cache.json` 中记录的指纹；若某目标 `.exe` 正在运行被 Windows 锁定，自动先改名为 `*.old` 让 Cargo 顺利落盘新二进制，并在后续运行时自动清理已解锁的 `.old` 残留；支持 `-Target all|mcp|desktop|ui|agy`、`-Force`、`-CheckOnly` 参数。
  2. `14.2.2`：改造 `scripts/link-agy-plugin.ps1` 内部调用 `scripts/build-release.ps1 -Target agy,mcp` 实现增量链接构建（兼容既有 `-SkipBuild` 与 `-CheckOnly`），同步更新 `README.md` 与 `AGENTS.md` 构建手册；实测验证“首次完整构 → 零改动二次全跳过 → 单改前端仅重编前端 → 单改纯 Rust 仅重编 Rust → 强制重编”全部场景。
  3. `14.2.3`：运行全仓 `npm run typecheck`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`、一键增量 Release 构建、CLI 子命令实测、MCP 直启冒烟与 `GetAllPlugins` 核验。
- **过关判定线**：
  - 零改动二次运行 `scripts/build-release.ps1` 时 4 条产线全部显示跳过并在数秒内完成；
  - 仅修改 `ui/` 时不触发 `projects-mgr-mcp.exe` 重编；仅修改 `src/` 时不触发 `vite build`；
  - 目标 `.exe` 在运行中时增量重编不报 `Access is denied` 失败，新 `.exe` 正常落盘；
  - 全仓静态检查、单测、集成测试、双宿产物与 AGY 插件发现全部通过。
- **明确不碰什么**：不把 `target/`、`dist/` 或 `.incremental-build-cache.json` 提交进 Git；不强行 `Stop-Process` 杀掉用户正在使用的桌面窗口或 AGY 进程。
