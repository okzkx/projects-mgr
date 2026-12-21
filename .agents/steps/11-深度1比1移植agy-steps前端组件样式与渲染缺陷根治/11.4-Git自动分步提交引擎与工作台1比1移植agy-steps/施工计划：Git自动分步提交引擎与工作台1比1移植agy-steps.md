# 施工计划：Git自动分步提交引擎与工作台1比1移植agy-steps

在纯 Rust 业务层 1:1 移植 `agy-steps` 的后台自动分步提交执行器，并在 Git 管理工作台补齐 `Push` 勾选、常显发光 `✨ 自动提交` 按钮、顶栏触发入口与实时进度条横幅（解决 AGY 全屏视图因 `aiMode === 'disabled'` 看不到自动提交的问题），最后以 6 视角真机截图完成步骤 11 整体终验。

> 状态：**✅ 已收官（2026-12-21）** ｜ 归属：[11.4 Git自动分步提交引擎与工作台1比1移植agy-steps](README.md) ｜ 上级：[步骤 11](../README.md)

## 一、小步拆解与验收标准

### 11.4.1 纯 Rust `AutoCommitRunner` 与双宿 4 接口贯通
- **打算怎么做**：新建 `src/service/auto_commit.rs`（零 `tauri::` 依赖），1:1 移植 `F:\okzkx\agy-steps\server\auto-commit-runner.mjs` 的全部语义：定位 `agy` CLI（支持 `AGY_CLI_BIN`、`%LOCALAPPDATA%\agy\bin\agy.exe`、`%USERPROFILE%\.local\bin\agy.exe`、`where.exe agy` 及回退 `AiConfigStore` 默认 CLI）、剥离 `ANTIGRAVITY_*` 环境变量、Windows `CREATE_NO_WINDOW` 防黑框、10 分钟超时、解析 `stream-json` 实时阶段与摘要、Windows `taskkill /PID <pid> /T /F` 进程树中止、完成后统计 `commitsCreated` 与 `remainingDirty`。在 `WorkspaceService` 挂载 `Arc<AutoCommitRunner>`，暴露 `git_auto_commit_status` / `git_auto_commit_start` / `git_auto_commit_cancel` / `git_auto_commit_dismiss` 到 `src-tauri/src/lib.rs`、`src/mcp/tools.rs`（`pm_git_auto_commit_*` app-only）、`ui/src/types/git.ts` 与 `ui/src/transport/`，补充 Rust 单测与 `m9_mcp_server_tests` 校验。
- **验收标准**：`cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` 全绿。

### 11.4.2 Git 工作台 1:1 移植 `agy-steps` 自动提交体验
- **打算怎么做**：在 `HostBridge` / `AgyHostBridge` 增补 `canSendMessage` 标志；在 `ui/src/panes/git/GitIcons.tsx` 新增 `IconSparkle`；在 `ui/src/panes/git/git-workbench.css`（严格限定 `.pm-root .pane-git`）移植 `agy-steps` 发光自动提交按钮与 `.wb-auto-commit-banner` 样式；升级 `ChangesView.tsx`（左侧 `Amend` + `Push` 勾选，右侧在存在未提交改动或运行中时始终展示发光 `✨ 自动提交` 按钮，同时保留未提交 `N.M.K` 小步快填条）与 `GitPane.tsx`（顶栏新增 `✨ 自动提交` 带脏数入口、1.2 秒轮询 `.wb-auto-commit-banner` 进度条与取消/关闭按钮、完成后自动刷新 Git 与多项目摘要、三档执行策略优先走侧栏对话/本地 Rust 后台执行器/剪贴板兜底），在 `ProjectsMgrWorkbench.tsx` 完成透传。
- **验收标准**：`npm run typecheck && npm run build:all` 全绿，桌面端与 AGY 全局/侧栏均稳定展示 `Push` 与 `✨ 自动提交`。

### 11.4.3 全仓回归、双宿 Release 构建与 6 视角真机终验
- **打算怎么做**：执行全仓 TypeScript、双宿构建、Clippy 零警告与全部 Rust 测试；重编 Release `projects-mgr-mcp.exe` 与 `projects-mgr.exe`；完成 6 张真实截图并逐张调用看图工具审图：① 桌面 Release `projects-mgr` 多项目视图（100%，`WM_CLOSE` `ExitCode=0`）、② 桌面 Release `bevy` 视图（100%，`WM_CLOSE` `ExitCode=0`）、③ AGY 浅色 `projects-mgr` 开发步骤视图、④ AGY 浅色 `bevy` 步骤 19 展开 `19.3`（验证侧栏 150 段准确、5 篇关联文档、`.seg-body` 含计划与尚未开工及施工计划按钮）、⑤ AGY 浅色 Git 管理本地变更（验证 `Push` 勾选、发光 `✨ 自动提交` 与顶栏入口清晰可见）、⑥ AGY 深色窄栏（验证宿主门控与文字对比度）。最后执行 `scripts/link-agy-plugin.ps1 -SkipBuild` 确认插件链接完好。
- **验收标准**：Clippy 零警告、全仓测试全绿、6 张真机截图审图全部达标、`WM_CLOSE` `ExitCode=0`、工作区零未追踪临时文件。

## 二、实测与验收记录（2026-12-21）

- [x] `11.4.1`（`44685d1`）：纯 Rust `AutoCommitRunner` 与 Tauri / MCP 双宿 4 接口全量落地，新增 3 项自动提交单测与 `m9_mcp_server_tests` 校验，Clippy 零警告、125 项测试全绿。
- [x] `11.4.2`（`6e7f483`）：Git 工作台 1:1 补齐 `Push` 开关、常显发光 `✨ 自动提交`、顶栏带脏数入口、1.2 秒轮询 `.wb-auto-commit-banner` 实时进度条与未提交 `N.M.K` 回填芯片，`typecheck`、`build:all` 与解耦/作用域审计零违规。
- [x] `11.4.3`：重编双宿 Release 产物并完成 6 张实机截图审图（桌面版 `projects-mgr` 与 `bevy` 均 `WM_CLOSE` `ExitCode=0`；AGY 浅色 `projects-mgr`、`bevy` 步骤 19 展开 `19.3`、AGY 全局 Git 自动提交视图、AGY 深色窄栏均逐张核验通过），本机 AGY 插件幂等链接完好。
