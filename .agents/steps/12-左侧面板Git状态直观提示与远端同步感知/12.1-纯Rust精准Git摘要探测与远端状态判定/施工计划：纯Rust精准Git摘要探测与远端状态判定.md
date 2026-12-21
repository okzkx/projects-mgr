# 施工计划：纯 Rust 精准 Git 摘要探测与远端状态判定

本段打牢左侧监控栏的纯 Rust 数据真源，彻底消除左侧变更数与右侧工作台不一致的问题，并让后端直接区分「与远端已最新」「未推送」「待拉取」「分支未发布」和「纯本地无远端」；本段不修改前端 UI 组件与样式。

> 状态：待开工 ｜ 归属：步骤 12 / 分段 `12.1` ｜ 制定日期：2026-12-21

## 一、当前现状核实

1. `src/monitor/git_probe.rs:24-31` 调用 `git --no-optional-locks -c core.quotePath=false status --porcelain=v2 --branch`，缺少 `-uall` 参数 — 属实（出处：`src/monitor/git_probe.rs:24-31`）。
2. `src/git/status.rs:90` 调用 `status --porcelain=v2 --branch -z -uall`，两边未跟踪文件展开策略不一致 — 属实（出处：`src/git/status.rs:90`）。
3. `src/model/summary.rs:7-47` 的 `GitSummary` 未记录仓库是否配置远端（`has_remote`），`src/model/sidebar_filter.rs:48-50` 仅通过 `ahead > 0 || behind > 0` 判断 `SyncPending` — 属实（出处：`src/model/summary.rs:7-47`、`src/model/sidebar_filter.rs:48-50`）。

## 二、小步拆解与验收标准

### `12.1.1` 精准 `-uall` 计数与 `has_remote` 远端状态探测

- **改动落点**：`src/model/summary.rs`、`src/monitor/git_probe.rs`。
- **具体内容**：
  - `probe_git_summary` 参数追加 `-uall`，确保多层未跟踪目录按真实文件数统计。
  - `GitSummary` 新增 `#[serde(default)] pub has_remote: bool` 及辅助方法：
    - `is_unpublished_branch(&self) -> bool`：`is_repo && has_remote && upstream.is_none() && !detached_head && branch.is_some()`。
    - `needs_remote_sync(&self) -> bool`：`has_sync_delta() || is_unpublished_branch()`。
    - `is_synced_with_remote(&self) -> bool`：`is_repo && upstream.is_some() && ahead == 0 && behind == 0 && !is_dirty()`。
  - 在 `parse_porcelain_v2` 解析到 `upstream` 时直接置 `has_remote = true`；若无 `upstream`，调用轻量 `detect_has_remote(project_dir, timeout)`：先读取普通仓库 `.git/config` 扫描 `[remote "` 段（零额外子进程），若 `.git` 为文件（worktree/submodule）或配置含 `[include` 则回退执行 `git --no-optional-locks remote` 检查非空输出。
  - 新增真实临时 Git 仓库单测，验证多层未跟踪目录展开、无远端纯本地、有远端未发布分支、已同步远端、领先与落后远端及 worktree 场景。
- **验收标准**：`cargo test monitor::git_probe` 与 `cargo test model::summary` 全绿。

### `12.1.2` 侧栏筛选口径同步与前端类型对齐

- **改动落点**：`src/model/sidebar_filter.rs`、`ui/src/types/workspace.ts`。
- **具体内容**：
  - `SidebarFilter::SyncPending` 与 `status_rank` 同步采用 `s.git.needs_remote_sync()`（兼容既有单测全部断言并新增未发布分支测试）。
  - `ui/src/types/workspace.ts` 的 `GitSummary` 接口补充 `has_remote?: boolean`。
- **验收标准**：`cargo clippy --workspace --all-targets -- -D warnings` 零警告、`cargo test` 全绿、`npm run typecheck` 通过。
