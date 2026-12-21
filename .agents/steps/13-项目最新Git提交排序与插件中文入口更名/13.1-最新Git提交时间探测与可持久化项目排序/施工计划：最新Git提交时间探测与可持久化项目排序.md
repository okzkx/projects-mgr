# 施工计划：最新 Git 提交时间探测与可持久化项目排序

本段为 `projects-mgr` 打通从纯 Rust Git 轻量探测到前端侧栏/总览界面的「最新 Git 提交」排序能力，并把用户选择的排序方式持久化到 `ui_state.json`；本段不修改插件显示名。

> 状态：待开工 ｜ 归属：步骤 13 / 分段 `13.1` ｜ 制定日期：2026-12-21

## 一、小步拆解与验收标准

### `13.1.1` 纯 Rust 最新提交时间探测、排序枚举与布局持久化

- **改动落点**：`src/model/summary.rs`、`src/monitor/git_probe.rs`、`src/model/sidebar_filter.rs`、`src/storage/ui_state.rs`。
- **具体内容**：
  - `GitSummary` 增加 `#[serde(default)] pub last_commit_at: Option<i64>`。
  - `git_probe.rs` 在解析 `porcelain=v2` 时记录是否已有首次提交（`head_oid.is_some()`）；非空仓库轻量调用 `git --no-optional-locks log -1 --format=%ct`（Windows `CREATE_NO_WINDOW` + 超时保护）解析 Unix 秒级时间戳写入 `last_commit_at`。
  - `SidebarSort` 新增 `LatestGitCommit`（label `"最新 Git 提交"`），`filter_and_sort_projects` 按置顶优先 → `last_commit_at` 降序（`None` 排后）→ 名称 A-Z 排序。
  - `UiLayoutState` 新增 `#[serde(default)] pub sidebar_sort: SidebarSort`，兼容旧版 `ui_state.json`。
  - 补齐 `git_probe`、`sidebar_filter` 与 `ui_state` 单元测试。
- **验收标准**：`cargo test` 相关模块与 `cargo clippy --lib --tests -- -D warnings` 全绿。

### `13.1.2` 前端侧栏与总览排序接入、记忆持久化及自举测试同步

- **改动落点**：`ui/src/types/workspace.ts`、`ui/src/components/ProjectSidebar.tsx`、`ui/src/ProjectsMgrWorkbench.tsx`、`ui/src/components/OverviewPane.tsx`、`tests/m4_steps_parser_tests.rs`。
- **具体内容**：
  - `ProjectSidebar` 排序菜单新增「最新 Git 提交」，改为由 `ProjectsMgrWorkbench` 持久化传入 `sort` 与 `onChangeSort`（写入 `ui_state.sidebar_sort`），悬停提示补齐「最近提交：YYYY-MM-DD HH:mm」。
  - `OverviewPane` 增加简洁排序切换（支持「最近打开 / 最新 Git 提交 / 名称 A-Z」），与侧栏联动一致。
  - 同步 `tests/m4_steps_parser_tests.rs` 校验本仓 13 步 / 39 段 / 113 小步。
- **验收标准**：`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --tests` 与 `npm run typecheck` 全绿。
