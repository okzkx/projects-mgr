# 施工计划：左侧面板 Git 状态直观提示与远端同步感知

本计划把左侧多项目监控栏的 Git 状态显示从“藏在分支尾巴上的小灰字”升级为“一眼就能分辨未提交、未推送、待拉取、未发布与已与远端最新”的精准直观提示，并为左侧补齐一键全量 Fetch 远端刷新与底部汇总；本计划不改变纯 Rust + 双宿核心架构，也绝不自动触发 `git push`。

> 状态：已立案待开工 ｜ 归属：步骤 12 ｜ 编号范围：`12.1`～`12.2` ｜ 制定日期：2026-12-21

## 一、当前现状核实

以下现状均已在仓库源码中逐一核实：

1. **轻量探测折叠未跟踪目录，导致左右变更数严重不一致** — 属实（出处：`src/monitor/git_probe.rs:24-31` 与 `src/git/status.rs:88-92`）。左侧轻量摘要执行 `git status --porcelain=v2 --branch` 未带 `-uall`，Git 默认将未跟踪文件夹折叠为 1 条记录；而右侧 Git 工作台使用 `-z -uall` 展开全部未跟踪文件，造成同一仓库右侧显示 824 项变更、左侧却只显示 `·1`。
2. **摘要模型缺少仓库远端存在性标记，无法区分「已最新 / 未发布 / 纯本地」** — 属实（出处：`src/model/summary.rs:7-19`、`src/monitor/git_probe.rs:120-179`）。当前 `GitSummary` 仅有 `upstream`、`ahead`、`behind`，当 `upstream` 为空时无法区分“已配远端但当前本地分支从未 push 发布”与“纯本地无远端仓库”。
3. **无路线图项目在左侧卡片漏渲染同步箭头与冲突提示** — 属实（出处：`ui/src/components/ProjectSidebar.tsx:664-685`）。在 `!sum.steps.has_steps_dir` 分支中仅输出了 `·{dirty}`，遗漏了 `ahead`、`behind` 和 `conflicts`。
4. **分支与变更挤在第二行右侧窄槽中，视觉辨识度偏弱且缺 Tooltip/底栏汇总** — 属实（出处：`ui/src/components/ProjectSidebar.tsx:500-520, 639-662, 734-750`、`ui/src/styles/shell.css:1556-1590`）。分支容器 `max-width: 110px`，`↑78` 与 `·1` 均无背景胶囊与高对比色区分；悬停提示未包含 Git 详情；底部脚栏只统计步骤与待修数；左侧顶部也缺少直接调用已有 `gitFetchAllRepos`（出处：`ui/src/ProjectsMgrWorkbench.tsx:847-864`）的入口。

## 二、分段拆解与验收标准

### 分段 `12.1`：纯 Rust 精准 Git 摘要探测与远端状态判定

- **一句话目标**：让底层轻量 Git 探测数字与 Git 工作台 100% 对齐，并准确识别远端配置、未发布本地分支与与远端保持最新状态。
- **交付内容**：
  - `12.1.1`：`src/monitor/git_probe.rs` 启用 `-uall` 展开未跟踪文件；在 `src/model/summary.rs` 为 `GitSummary` 新增 `#[serde(default)] pub has_remote: bool` 以及 `is_unpublished_branch()`、`is_synced_with_remote()`、`needs_remote_sync()` 判定方法；当 `upstream.is_none()` 时先轻读 `.git/config` 判断远端配置，遇 worktree 或 include 场景自动回退 `git --no-optional-locks remote` 兜底，补齐对应单元测试。
  - `12.1.2`：更新 `src/model/sidebar_filter.rs`（将未发布分支纳入 `SyncPending` 感知并保持既有排序与统计规则清晰）和 `ui/src/types/workspace.ts` 中的 `GitSummary` 类型（新增可选 `has_remote?: boolean` 兼容），补齐单测确保全量 Rust 测试与 Clippy 零警告。
- **过关判定线草案**：
  - `cargo test` 全绿且新增测试覆盖：多层未跟踪目录展开计数、已同步远端、领先/落后提交、有远端但未设上游的本地新分支、纯本地无远端仓库、worktree 远端探测。
  - `cargo clippy --workspace --all-targets -- -D warnings` 零警告。
- **明确不碰什么**：不改写 `src/git/` 现有写操作与 Diff 引擎；不引入任何 `tauri::*` 依赖。

### 分段 `12.2`：左侧监控栏直观 Git 状态行与一键 Fetch 及双宿终验

- **一句话目标**：让左侧面板每个项目卡片都能一眼看清「未提交变更 / 未推远端 / 待拉取 / 未发布 / 已与远端最新」，并支持左侧直接一键 Fetch 与全双宿实机验收。
- **交付内容**：
  - `12.2.1`：重构 `ui/src/components/ProjectSidebar.tsx` 与 `ui/src/styles/shell.css`（严格限定 `.pm-root`）：为每个 Git 仓库卡片新增清晰紧凑的 Git 专属状态行（路线图与无路线图项目统一渲染），左侧自适应省略显示分支名，右侧常显高对比语义胶囊——合并冲突（红 `冲突 N`）、未提交变更（橙 `未提交 N`）、领先未推（蓝 `未推 ↑N`）、未发布分支（蓝/紫 `未发布`）、落后远端（青 `待拉 ↓N`）、干干净净且与远端一致（翠绿 `✓ 已最新`）、无远端且干净（柔灰 `纯本地`），支持未提交与未推送同时并排展示；同步升级筛选条 `未提交`/`待同步` 醒目配色、补全卡片悬停中文 Git 详情与底部脚栏可点击 Git 汇总计数。
  - `12.2.2`：在 `ProjectSidebar` 头部操作区接入一键「全量 Git Fetch」快捷按钮（复用 `ProjectsMgrWorkbench` 既有 `handleFetchAllRepos`，新增 `IconCloudSync` 图标并带旋转加载态），同步对齐 `OverviewPane.tsx` 的未发布分支与同步状态胶囊文案，确保全仓状态口径统一。
  - `12.2.3`：运行 `npm run typecheck && npm run build:all`、多宿主解耦与 `.pm-root` CSS 作用域体检、全仓 `cargo clippy` 与 `cargo test`，重编 Tauri Release 与 AGY `projects-mgr-mcp` 产物，并真机启动截屏逐张审图核验（含未提交、未推送、已最新、无路线图项目、窄宽与多主题对比及 `WM_CLOSE` 正常退出）。
- **过关判定线草案**：
  - 前端 `tsc --noEmit`、桌面构建 `dist/index.html` 与 AGY 单文件 `dist/agy-app.html` 全绿，多宿主解耦与 `.pm-root` CSS 作用域审计零违规。
  - 真机实跑截图肉眼清晰可见：不同状态仓库（如 `projects-mgr` 未推、`bevy` 准确未提交数、`agy-art-studio`/`agent-mgr` 已最新、`.agents` 完整 Git 状态）层次分明、不溢出截断，点击 Git 状态行直达 Git 专题，点击一键 Fetch 正常刷新，`WM_CLOSE` `ExitCode=0`。
- **明确不碰什么**：绝不自动触发 `git push`；不改动右侧步骤详情页、文件树与 AI 对话模块核心逻辑；不提交构建产物或临时截图。
