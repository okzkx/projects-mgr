# 施工计划：纯Rust无头MCP服务与业务复用

在纯 Rust 核心库内实现 SEP-1865 stdio MCP Server，原样复用步骤 8 沉淀的全部纯 Rust 业务服务，暴露单文件界面资源、`open_projects_mgr` 双入口与全量 app-only 业务工具，并通过端到端管道测试锁死协议质量；本段不编写前端适配代码，也不触碰本机 AGY 全局配置。

> 状态：**⬜ 待开工（2026-12-21 已立案）** ｜ 归属：[9.1 纯Rust无头MCP服务与业务复用](README.md) ｜ 上级：[步骤 9](../README.md)

## 一、当前现状核实

1. **纯 Rust 业务服务层已与 Tauri 彻底解耦**：根目录 `projects-mgr` 核心库不依赖任何 `tauri` crate，全部工作区、Git、开发步骤、文件与技能业务函数均采用纯 JSON 友好的结构体返回，且提供轻量 `state_signature` 指纹探针——属实（出处：`Cargo.toml`、`src/service/`）。
2. **SEP-1865 MCP App 协议要求已明确**：服务端需声明 `resources` 与 `tools` 能力；界面资源 URI 以 `ui://` 开头、MIME 为 `text/html;profile=mcp-app`、体积不超过 10 MiB；入口工具须在 `_meta.ui.resourceUri` 与 `_meta["com.google.antigravity/ui"].entrypoints` 中声明 `aux_pane`（带 `hideFloatingComposer: true`）与 `global` 并在空参 `{}` 时返回有效默认视图；纯前端调用的后台工具需声明 `_meta.ui.visibility: ["app"]` 避免向大模型暴露过多噪音——属实（出处：`mcp-app-development` 规范）。

## 二、小步拆解与验收标准

### 9.1.1 实现纯 Rust stdio MCP 协议内核与 `ui://` 界面资源服务
- **打算怎么做**：在纯 Rust 核心库中新建 `src/mcp/`（零 `tauri::` 依赖），实现按行/标准 JSON-RPC 2.0 的 `stdin`/`stdout` 消息循环（日志严格输出到 `stderr` 或日志文件，绝不污染 `stdout` 协议流），支持 `initialize`、`notifications/initialized`、`ping`、`resources/list`、`resources/read`、`tools/list`、`tools/call`；注册 `ui://projects-mgr/app.html` 资源，优先读取 `PROJECTS_MGR_APP_HTML` 环境变量路径，默认读取插件目录下的 `dist/agy-app.html`，并校验文件非空且小于 10 MiB；注册 `open_projects_mgr` 入口工具（带 `aux_pane` + `hideFloatingComposer: true` 和 `global` 双入口，空参 `{}` 直接返回当前活跃项目与工作台默认初始信息）。
- **验收标准**：协议帧解析与序列化单元测试全绿，`stdout` 零杂音日志，资源 MIME 与 10 MiB 防护逻辑经过边界单测验证。
- **明确不碰**：本小步先不映射三专题全部细粒度业务工具。

### 9.1.2 1:1 映射步骤 8 纯 Rust 服务工具并打通 `--mcp` 与轻量二进制入口
- **打算怎么做**：将步骤 8 已封装的纯 Rust 服务方法（多项目清册/扫描/探测/状态指纹、Git 本地变更/Diff/提交/历史图谱/分支/Stash/Merge Chain、严格单路径 `.agents/steps` 看板与文档读取、文件目录树/预览/防覆盖保存/全文搜索、两层 `.agents/skills` 体检与备份回滚）统一映射为 `_meta.ui.visibility: ["app"]` 工具，并额外暴露 2～3 个只读模型可见工具（如 `list_monitored_projects`、`get_project_summary`），供 AGY 对话直接读取多项目状态；同时在 `src/cli.rs` 与 `src-tauri/src/main.rs` 接通 `--mcp` / `--data_dir=` 无窗口模式，并在根 crate 新增轻量无 Tauri 入口 `src/bin/projects-mgr-mcp.rs`（方便快速开发迭代与独立部署）。
- **验收标准**：`cargo clippy --workspace --all-targets -- -D warnings` 零警告；确认任何工具都不会返回明文 API Key 或自动触发 `git push`；根 `src/` 依然零 `tauri::` 耦合。
- **明确不碰**：不重复编写任何 Git、步骤解析或文件搜索算法，全部 100% 委托 `src/service/`。

### 9.1.3 编写端到端 stdio MCP 集成测试
- **打算怎么做**：新建 `tests/m9_mcp_server_tests.rs`，在隔离临时目录中真实拉起 `projects-mgr-mcp` 子进程，通过 `stdin`/`stdout` 完整跑通 `initialize` → `resources/list` → `resources/read` → `tools/list` → `open_projects_mgr({})` → 工作区添加/探测/Git 状态/严格单路径步骤解析/文件列表与搜索等核心工具调用，同时验证异常参数返回规范 JSON-RPC 错误且进程可优雅退出。
- **验收标准**：`cargo test --workspace` 全绿，新增端到端 stdio 测试稳定通过无僵尸进程。
- **明确不碰**：不在测试中访问或修改用户真实的 `~/.gemini/` 配置目录。
