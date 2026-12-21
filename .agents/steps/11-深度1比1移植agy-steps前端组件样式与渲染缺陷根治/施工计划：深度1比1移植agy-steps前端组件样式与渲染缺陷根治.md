# 施工计划：深度1比1移植agy-steps前端组件样式与渲染缺陷根治

保留纯 Rust 核心与 Tauri/AGY 双宿架构，将 `agy-steps` 的左侧高密度监控栏、右侧步骤详情页与路线图/待修复/外置拓展/笔记库四大子视图 1:1 搬入 `projects-mgr`，并根治内联分段点开空白、侧栏漏计内联段、正文卡片压扁、反引号原样渲染与提交 SHA 重复显示等全部实机缺陷；本步骤不替换框架，不改动严格单路径 `.agents/steps` 约定。

> 状态：**✅ 全段收官（2026-12-21）** ｜ 所属：[步骤 11：深度1比1移植agy-steps前端组件样式与渲染缺陷根治](README.md) ｜ 上级：[执行路线图](../学习目标实现步骤.md)

## 一、当前现状核实

1. **内联分段点开空白且侧栏漏计内联段**：`ui/src/panes/steps/StepDetailView.tsx:136-297` 在分段展开后不再显示 `seg.summary`，且 `src/steps/parser.rs:186-215` 读取内联 `segments[]` 时未解析 `plan_doc` 与 `research_docs`，导致如 `bevy` 步骤 `19.3` 展开后整块 `.seg-body` 完全空白；同时 `src/monitor/steps_probe.rs:38-75` 只扫描 `N.M-*` 子目录、完全忽略步骤 Frontmatter 里的内联 `segments[]`，导致左侧栏显示 `119/122` 与路线图 `131/150` 不一致——属实（出处：`src/monitor/steps_probe.rs`、`src/steps/parser.rs`、`ui/src/panes/steps/StepDetailView.tsx`）。
2. **步骤跨目录 Frontmatter 文档与提交正文被丢弃**：`src/steps/frontmatter.rs` 已支持解析 `docs.plans` / `docs.designs` / `docs.research` / `docs.reports` 与 `research_docs`，但 `src/steps/parser.rs` 未读取它们也未读取 `updated_at`；`src/git/step_tracker.rs:33-39` 的 `TaskCommitLink` 已带 `body`，但 `src/service/steps.rs:349-355` 映射 `StepsTaskCommitDto` 时未透传——属实（出处：`src/steps/frontmatter.rs`、`src/steps/parser.rs`、`src/git/step_tracker.rs`、`src/service/steps.rs`）。
3. **右侧布局压扁、窄表露反引号与提交 SHA 重复**：`ui/src/panes/steps/steps-workbench.css:1067-1075` 的 `.detail-scroll` 缺少 `> * { flex-shrink: 0; }`，导致 `.prose-switch-card` 在纵向 Flex 容器中被压扁裁切；`StepDetailView.tsx:246-294` 用 4 列窄 `<table>` 纯文本输出 `{task.plan}`/`{task.result}`/`{task.record}` 导致反引号原样显示，且同时输出 Git 提交芯片与原文 SHA 造成重复——属实（出处：`ui/src/panes/steps/steps-workbench.css`、`ui/src/panes/steps/StepDetailView.tsx`）。
4. **左侧边栏与其余子视图视觉密度落后于 `agy-steps`**：`ui/src/components/ProjectSidebar.tsx` 使用带阴影的大圆角卡片与两排筛选药丸，缺少 `agy-steps` 的 3px 状态竖条、20px 单排轻筛选、下一段标题预览与底部汇总脚栏；`RoadmapView`/`FixesView`/`ExtensionsView`/`DocsHubView` 亦未对齐 `agy-steps` 的融合聚焦卡、折叠手风琴与四色比例条——属实（出处：`ui/src/components/ProjectSidebar.tsx`、`ui/src/panes/steps/*.tsx`、`F:\okzkx\agy-steps\ui\src\`）。

## 二、分段拆解与验收标准

### 11.1 Rust步骤引擎数据补齐与内联分段修复

补齐轻量探测与全量解析缺失的数据字段并修复内联分段漏计与跨目录文档漏读；本段暂不改写前端组件结构。

- **打算做成什么**：
  - `11.1.1`：扩展 `StepsSummary`（`in_progress_steps`、`in_progress_segments`、`current_step_title`、`next_segment_title`），修复 `probe_steps_summary` 统计内联 `segments[]` 并提取当前步/下一段标题，补充单测与 TS 类型。
  - `11.1.2`：在 `model.rs` / `parser.rs` / `service/steps.rs` 补齐 `updated_at`、Frontmatter `docs.*` 与 `research_docs` 安全路径解析（防根目录逃逸）、内联段 `plan_doc`、`result_summary` 及提交正文 `body` 透传，补充单测与 TS 类型。
  - `11.1.3`：更新自举测试计数（11 大步 / 34 分段 / 100 小步）并跑通全仓 Clippy 零警告与全部 Rust 测试。
- **怎么判断算过关**：`cargo clippy --workspace --all-targets -- -D warnings` 与 `cargo test --workspace` 全绿，新增单测覆盖内联分段计数、`plan_doc`、跨目录调研文档与提交正文透传。
- **明确不碰什么**：绝不放宽 `.agents/steps` 严格单路径规则，绝不引入 `tauri::` 依赖。

### 11.2 左侧多项目监控栏1比1移植agy-steps风格

以 `agy-steps` 左侧监控栏为像素蓝本重做 `ProjectSidebar` 与 `shell.css` 侧栏样式，并接通快捷直达能力。

- **打算做成什么**：
  - `11.2.1`：1:1 移植 `agy-steps` 左侧监控栏（36px 顶头、25px 搜索框、20px 无框轻筛选行、扁平紧凑条 + 3px 状态竖条、三行「状态点+名称+绿勾/比值」「48px 进度条+%+红修N+右对齐分支·脏数」「下一段/当前步单行预览」、悬停渐变操作组、28px 底部汇总脚栏与双击还原 264px 宽）。
  - `11.2.2`：在 `ProjectsMgrWorkbench.tsx` 接通点击 `修N` 直跳项目待修复、点击分支直跳 Git 专题与 `lastUpdatedAt` 底栏刷新时间，核验三套桌面主题与 AGY 宿主主题变量无硬编码失配。
  - `11.2.3`：跑通 `npm run typecheck && npm run build:all` 与多宿主解耦及 CSS 命名空间审计。
- **怎么判断算过关**：TypeScript 零错、双宿构建通过、全部样式严格在 `.pm-root` 内且零裸引宿主 SDK。
- **明确不碰什么**：不删除 `projects-mgr` 既有的添加/扫目录/导入旧插件弹窗与置顶/刷新/移出撤销功能。

### 11.3 右侧步骤详情与专题子视图1比1移植及双宿真机终验

1:1 移植 `StepDetailView` 并根治全部右侧渲染 Bug，同步对齐四大子视图视觉，完成前端双宿构建与作用域检查（整步 6 视角 Release 真机审图统一放在追加段 `11.4.3` 一次终验）。

- **打算做成什么**：
  - `11.3.1`：新增行内 Markdown 安全渲染器 `renderInlineMarkdownSafe` 与 `DocReader` 的 `embedded` 模式；1:1 移植 `StepDetailView`（补 `flex-shrink: 0` 防压扁、两位等宽步号头部、三页签含嵌入式 `完整 README` 与分组 `计划与笔记`、步骤级始终可展开正文卡、`施工分段` 过滤条、分段展开必显 `计划`/`结果` 绝不空白、全宽 `.task-row` 去重提交芯片与原地展开 commit 正文抽屉）。
  - `11.3.2`：按 `agy-steps` 精修 `RoadmapView`（融合聚焦卡进 Hero 卡 + 两位步号）、`FixesView`（可点击 KPI + 折叠卡片 + 行内 Markdown）、`ExtensionsView`（折叠卡片 + `#dep` 芯片 + Markdown 正文）、`DocsHubView`（四色比例条 Hero + 可折叠分组卡）与 `StepsPane` 37px 子导航条。
  - `11.3.3`：跑通 `npm run typecheck && npm run build:all` 与多宿主解耦及 `.pm-root .pane-steps` 作用域体检。
- **怎么判断算过关**：TypeScript 零错、双宿构建通过、解耦与作用域零违规。
- **明确不碰什么**：绝不引入宿主裸依赖或全局裸样式。

### 11.4 Git自动分步提交引擎与工作台1比1移植agy-steps

在纯 Rust 业务层 1:1 移植 `agy-steps` 的后台自动分步提交执行器，并在 Git 管理本地变更区与顶栏补齐 `Push` 开关、常显发光 `✨ 自动提交` 按钮与实时进度横幅，最后完成涵盖步骤 11 全量改动的 6 视角双宿真机审图与 `WM_CLOSE` 终验。

- **打算做成什么**：
  - `11.4.1`：新建纯 Rust `src/service/auto_commit.rs`（自动探测 `agy` CLI 并支持回退已配置默认 CLI、剥离 `ANTIGRAVITY_*`、`CREATE_NO_WINDOW`、10 分钟超时、`stream-json` 实时解析、进程树取消与提交数/脏数统计），贯通 `WorkspaceService`、Tauri、MCP app-only 工具与双宿 Transport。
  - `11.4.2`：在 `ChangesView`、`GitPane` 与 `git-workbench.css`（`.pm-root .pane-git`）1:1 移植 `Push` 勾选、常显发光 `✨ 自动提交`、顶栏自动提交入口、1.2 秒轮询 `.wb-auto-commit-banner` 进度横幅与三档执行策略。
  - `11.4.3`：全仓回归并重编双宿 Release 产物，完成 6 张真机截图审图（桌面版 `projects-mgr` 与 `bevy` 含 `WM_CLOSE` `ExitCode=0`；AGY 浅色 `projects-mgr`、`bevy 19.3` 展开、Git 自动提交视图、深色窄栏）及 `link-agy-plugin.ps1 -SkipBuild` 验证。
- **怎么判断算过关**：Clippy 零警告、全仓测试全绿、6 张实机截图审图全部达标、`WM_CLOSE` `ExitCode=0`。
- **明确不碰什么**：未勾选 `Push` 绝不推送远端；绝不提交临时截图与构建产物进 Git；绝不破坏 AGY 隐藏手动主题/缩放门控。

## 三、全步验收结论（2026-12-21）

- [x] `11.1` Rust 步骤引擎数据补齐与内联分段修复（`eeeede4`）
- [x] `11.2` 左侧多项目监控栏 1:1 移植 `agy-steps` 风格（`d349d61`）
- [x] `11.3` 右侧步骤详情与专题子视图 1:1 移植（`444e0df`）
- [x] `11.4` Git 自动分步提交引擎与工作台 1:1 移植及 6 视角双宿真机终验（Clippy 零警告、125 项测试全绿、6 张实机截屏审图全部达标、`WM_CLOSE` `ExitCode=0`）
