# 施工计划：双插件 AGY 入口中文更名与双宿构建终验

本段把 `Projects Mgr` 与 `Agent Mgr` 两个 Antigravity 插件的左侧栏与辅助栏标题统一更名为中文「项目管理」和「智能体管理」，并完成双宿产物重编、插件校验与真机排序截图终验。

> 状态：待开工 ｜ 归属：步骤 13 / 分段 `13.2` ｜ 制定日期：2026-12-21

## 一、小步拆解与验收标准

### `13.2.1` `projects-mgr` 入口中文更名为「项目管理」

- **改动落点**：`plugin.json`、`src/mcp/tools.rs`、`src/mcp/server.rs`、`tests/m9_mcp_server_tests.rs`。
- **具体内容**：
  - `plugin.json`：`displayName` 改为 `"项目管理"`，同步 `suggestedPrompts`。
  - `src/mcp/tools.rs`：`open_projects_mgr` 的 `title` 以及 `aux_pane`/`global` 入口的 `title` 均改为 `"项目管理"`。
  - `tests/m9_mcp_server_tests.rs`：补充断言验证 `aux_pane` 和 `global` 入口 `title == "项目管理"`。
- **验收标准**：`cargo test --test m9_mcp_server_tests` 全绿。

### `13.2.2` 联动更名 `F:\okzkx\agent-mgr` 为「智能体管理」并更新 MCP 二进制

- **改动落点**：`F:\okzkx\agent-mgr\plugin.json`、`F:\okzkx\agent-mgr\src-tauri\src\bin\agent_mgr_mcp.rs`、`F:\okzkx\agent-mgr\src-tauri\tests\mcp_stdio.rs`、`F:\okzkx\agent-mgr\bin\agent-mgr-mcp.exe`（运行产物更新）。
- **具体内容**：
  - `plugin.json`：`displayName` 改为 `"智能体管理"`，同步 `suggestedPrompts`。
  - `agent_mgr_mcp.rs`：`open_agent_mgr` 的 `title`、`aux_pane`/`global` 入口 `title`、`app_name` 与资源标题统一改为 `"智能体管理"`。
  - `mcp_stdio.rs`：补充断言验证两个入口 `title == "智能体管理"`。
  - 编译 `cargo build --release --manifest-path F:\okzkx\agent-mgr\src-tauri\Cargo.toml --bin agent-mgr-mcp` 并安全替换 `bin\agent-mgr-mcp.exe`（若被占用则先改名旧文件为 `.old` 再落位），跑通测试并在 `agent-mgr` 仓库独立提交源码改动。
- **验收标准**：`agent-mgr` 的 `mcp_stdio` 集成测试全绿且 `bin\agent-mgr-mcp.exe` 已为最新编译产物。

### `13.2.3` 全仓回归、双宿构建与真机「最新 Git 提交」排序审图终验

- **具体内容**：
  - 运行 `npm run typecheck && npm run build:all`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --tests`。
  - 重编 `projects-mgr-mcp.exe` 与桌面 Release `projects-mgr.exe`（`--features custom-protocol`），运行 `scripts/link-agy-plugin.ps1 -CheckOnly` 核验。
  - 真机启动桌面 Release（设 `sidebar_sort: "latest_git_commit"`）截屏审图，核实项目确实按最近提交时间降序排布（最新提交的 `projects-mgr` / `remote-mobile` 排最前）、排序图标高亮激活、总览页同步支持排序且 `WM_CLOSE` `ExitCode=0`。
