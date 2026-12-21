# 施工计划：左侧监控栏直观 Git 状态行与一键 Fetch 及双宿终验

本段负责把 `12.1` 的准确 Git 状态数据转化为左侧项目监控栏上一眼可见的语义胶囊与一键 Fetch 刷新交互，并完成桌面版与 AGY 插件双宿真机验收；绝不自动触发 `git push`。

> 状态：待开工 ｜ 归属：步骤 12 / 分段 `12.2` ｜ 制定日期：2026-12-21

## 一、当前现状核实

1. `ui/src/components/ProjectSidebar.tsx:639-685` 将分支和 `·N`/`↑N` 挤在第二行右侧窄槽中，无路线图分支更是漏掉了 `↑`/`↓` 与冲突；卡片 `cardTooltip`（500-520 行）和底栏 `pm-ps-footer`（734-750 行）均未展示 Git 状态汇总 — 属实（出处：`ui/src/components/ProjectSidebar.tsx`）。
2. `ui/src/ProjectsMgrWorkbench.tsx:847-864` 已经具备 `handleFetchAllRepos` 与 `fetchingAll` 状态，目前仅传给了 `OverviewPane`，尚未透传给左侧 `ProjectSidebar` — 属实（出处：`ui/src/ProjectsMgrWorkbench.tsx:847-864, 1330-1360`）。
3. `ui/src/styles/theme.css` 已完整定义三套主题的 `--git-mod`、`--accent`、`--success`、`--danger`、`--st-done`、`--st-planned` 等变量与 `color-mix()` 动态派生机制，可直接用于高对比胶囊着色 — 属实（出处：`ui/src/styles/theme.css`）。

## 二、小步拆解与验收标准

### `12.2.1` 左侧卡片 Git 专属状态胶囊行与底栏/悬停增强

- **改动落点**：`ui/src/components/ProjectSidebar.tsx`、`ui/src/styles/shell.css`、`ui/src/components/Icons.tsx`。
- **具体内容**：
  - 将原先塞在第二行右侧的窄分支提示升级为卡片内独立紧凑的 **Git 状态行**（路线图与无路线图项目统一渲染，点击直达对应项目 Git 专题）：
    - 左侧：分支图标 + 分支名（`min-width: 0; text-overflow: ellipsis`，自动让位给右侧状态胶囊）。
    - 右侧：高对比语义胶囊组（全部 `tabular-nums` 且 `flex-shrink: 0`）：
      - 存在合并冲突：红底红字 `冲突 N`
      - 存在未提交变更：琥珀橙底橙字 `未提交 N`（与右侧 Git 工作台数量严格一致）
      - 领先远端未推：亮蓝底蓝字 `未推 ↑N`
      - 已配远端但当前分支未设上游：靛蓝/紫底 `未发布`
      - 落后远端待拉取：青蓝底 `待拉 ↓N`
      - 工作区干净且与上游完全一致（`ahead === 0 && behind === 0`）：柔和翠绿底绿字 `✓ 已最新`
      - 工作区干净且无远端配置：柔和灰底 `纯本地`
      - 当同时存在「未提交」与「未推/待拉」时并行显示，互不遮挡。
  - 筛选条：`变更` 更名为更直白的 `未提交`、`同步` 更名为 `待同步`（命中数包含未发布分支，并赋予醒目色值）。
  - 底部脚栏 `pm-ps-footer` 增加可点击切换筛选的 Git 摘要（`N 未提交` / `M 待同步`）。
  - 完善 `cardTooltip` 补齐分支、上游、暂存/未暂存/未跟踪/冲突条数以及领先/落后/最新中文说明。
- **验收标准**：`npm run typecheck` 通过，三主题与 210px 窄宽下胶囊均不截断、不换行错位。

### `12.2.2` 左侧栏一键全量 Fetch 快捷入口与总览口径对齐

- **改动落点**：`ui/src/components/ProjectSidebar.tsx`、`ui/src/components/Icons.tsx`、`ui/src/ProjectsMgrWorkbench.tsx`、`ui/src/components/OverviewPane.tsx`。
- **具体内容**：
  - 在 `ProjectSidebar` 头部操作区新增「全量 Fetch 远端」按钮（复用 `handleFetchAllRepos` 与 `fetchingAll`，点击并发 fetch 所有有远端的仓库并刷新左侧最新领先/落后状态，绝不 push）。
  - 同步 `OverviewPane.tsx` 的待同步筛选与卡片徽章，补齐「未发布分支」与「已与远端最新」状态呈现，保证总览与侧栏口径一致。
- **验收标准**：`npm run typecheck && npm run build:all` 全绿，多宿主解耦审计与 `.pm-root` CSS 作用域审计零违规。

### `12.2.3` 全量回归、双宿构建与真机截图审图终验

- **具体内容**：
  - 运行 `cargo clippy --workspace --all-targets -- -D warnings` 与 `cargo test`。
  - 构建桌面 Release 与 AGY 单文件产物（`npm run build:all`、`cargo build --release`、`cargo build --release --bin projects-mgr-mcp`）。
  - 真机启动桌面应用截屏并逐张读取审图（核验暖纸浅色、深色主题、左侧不同 Git 状态：`projects-mgr` 未推、`bevy` 准确未提交、`agy-art-studio`/`agent-mgr` 已最新、`.agents` 完整 Git 提示），确认 `WM_CLOSE` 正常退出（`ExitCode=0`）且仓库无临时产物残留。
- **验收标准**：全部测试、静态检查、双宿构建、实机审图与退出验收全绿。
