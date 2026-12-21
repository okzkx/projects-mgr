---
schema: agy-steps/v1
kind: step
id: 11
title: 深度1比1移植agy-steps前端组件样式与渲染缺陷根治
milestone: M11
status: completed
status_label: 全段收官
summary: 保留纯 Rust 核心与 Tauri/AGY 双宿架构，1:1 移植 agy-steps 左侧高密度监控栏、右侧步骤详情与四大子视图以及 Git 自动分步提交引擎与工作台体验，同步补齐内联分段探测、Frontmatter 跨目录文档与提交正文透传，彻底根治内联段点开空白、正文被压扁裁切、反引号原样渲染、提交 SHA 重复显示与 AGY 全屏无自动提交等全部问题
updated_at: "2026-12-21"
docs:
  plans:
    - title: 施工计划：深度1比1移植agy-steps前端组件样式与渲染缺陷根治
      path: 施工计划：深度1比1移植agy-steps前端组件样式与渲染缺陷根治.md
---

# 步骤 11：深度 1 比 1 移植 agy-steps 前端组件样式与渲染缺陷根治

> 状态：**✅ 全段收官（2026-12-21）** ｜ 对应[执行路线图](../学习目标实现步骤.md)

完整保留纯 Rust 业务内核与 Tauri 桌面版 + Antigravity MCP App 双宿架构，将 `agy-steps` 经过充分打磨的左侧多项目监控栏、右侧步骤详情页、全宽小步任务列表、路线图/待修复/外置拓展/笔记库四大视图以及 Git 自动分步提交引擎与工作台 1:1 移植到 `projects-mgr`，并从 Rust 数据层到前端样式层一次性根治实机暴露的全部渲染与交互缺陷；本步骤不替换 Tauri/Rust 框架，也不改变严格单路径 `.agents/steps` 约定。

## 计划

### 为什么要做这一步

对比 `agy-steps` 与 `projects-mgr` 的同屏实机画面后，定位到视觉差距与 UI Bug 并非 Tauri 或 Rust 导致，而是早期移植简化了组件结构和样式，同时遗漏了部分数据解析与后台提交执行器：

1. **内联分段点开一片空白 + 左侧分段总数漏计**：像 `bevy` 步骤 19 这类用 Frontmatter `segments[]` 声明的内联分段，旧版 `StepDetailView` 展开后隐藏了 `summary` 又不展示兜底结果，导致点击下拉出现完全空白的盒子；同时 `probe_steps_summary` 忽略了内联 `segments[]`，导致左侧栏显示 `119/122` 而路线图是 `131/150`。
2. **右侧正文卡片被压扁裁切 + 小步任务表格简陋且露反引号/重复 SHA**：`.detail-scroll` 缺少 `> * { flex-shrink: 0; }` 导致步骤正文卡被 Flexbox 压缩裁切；小步任务用了 4 列窄 `<table>` 且未渲染行内 Markdown，直接打印出 `` `cargo check` `` 原样反引号，且 Git 提交芯片与 Markdown 原文 SHA 重复显示两遍；同时 `parser.rs` 漏读了步骤 Frontmatter 声明的跨目录 `docs.research` 文档和内联 `plan_doc`。
3. **左右边栏密度与精致度明显落后于 `agy-steps`**：左侧监控栏用了大阴影圆角卡片和两排粗边框筛选药丸，缺少 `agy-steps` 的 3px 左侧状态竖条、单排轻筛选、下一段标题预览与底部汇总脚栏；右侧详情页也缺少 `完整 README` 嵌入式页签、施工分段 `全部/未完/已收官` 筛选条和分类文档分组。
4. **Git 管理里在 AGY 全屏视图下看不到「自动提交」**：AGY 全屏视图没有会话发消息能力导致旧的 `aiMode === 'disabled'` 隐藏了所有 AI 分步提交按钮；而 `agy-steps` 提供了不依赖对话权限的后台 `AutoCommitRunner` 与常显发光 `✨ 自动提交`、`Push` 开关及实时进度条。

### 总体打算怎么干

1. **Rust 步骤引擎数据补齐与内联分段修复（`11.1`）**：修复 `probe_steps_summary` 漏计内联 `segments[]` 的 Bug 并补齐 `current_step_title` / `next_segment_title` / 进行中计数；补全 `parser.rs` 与 `service/steps.rs` 的 Frontmatter `docs.*` / `research_docs` / 内联 `plan_doc` / `updated_at` / `result_summary` / 提交正文 `body` 透传，并更新自举测试与 Rust 全量回归。
2. **左侧多项目监控栏 1:1 移植 `agy-steps` 风格（`11.2`）**：按 `agy-steps` 的 `ProjectSidebar` 与精细 CSS 重做左侧边栏（20px 无框轻筛选、扁平紧凑项 + 3px 状态竖条、三行进度/分支/下一段标题预览、悬停渐变操作条与 28px 底部汇总脚栏），接通点击 `修N` 直达待修复、点击分支直达 Git 的快捷跳转。
3. **右侧步骤详情与专题子视图 1:1 移植（`11.3`）**：1:1 移植 `StepDetailView`（补 `flex-shrink: 0`、三页签含嵌入式 `完整 README`、去掉段内嵌套 Tab 卡、内联段必显计划与结果绝不空白、全宽 `.task-row` 渲染行内 Markdown 并去重提交芯片、点击展开 commit 正文抽屉），同步精修路线图融合聚焦卡、待修复/外置拓展折叠卡与笔记库四色比例条。
4. **Git 自动分步提交引擎与工作台 1:1 移植及双宿 6 视角真机终验（`11.4`）**：在纯 Rust 层新增 `AutoCommitRunner` 并接入双宿 4 接口，在 Git 本地变更区与顶栏 1:1 补齐 `Push` 勾选、常显发光 `✨ 自动提交` 与实时进度横幅，最后用 `projects-mgr` 与 `bevy`（含 `19.3` 展开与 Git 本地变更）完成桌面 Release 与 AGY 单文件 6 视角真机截屏审图和 `WM_CLOSE` 终验。

### 明确不碰什么（红线）

- 绝不替换纯 Rust 内核或 Tauri v2 / React 架构，绝不破坏纯 Rust 零 `tauri::*` 耦合与前端多宿主传输/桥接隔离边界。
- 所有移植样式必须严格限定在 `.pm-root`（及 `.pm-root .pane-steps` / `.pm-root .pane-git`）命名空间内，完整兼容暖纸浅色、深色、羊皮纸三主题及 AGY 宿主主题变量。
- 严格坚守「运行时只认 `<项目根>/.agents/steps`」单一路径规则，未勾选 `Push` 绝不自动推送，绝不把 `target/`、`dist/` 或临时验收截图提交进 Git。

## 结果

全段收官（2026-12-21）：步骤 11 全部 4 个分段（`11.1`～`11.4`，12 个小步）均已收官验收。在完整保留纯 Rust 内核与 Tauri 桌面版 + AGY MCP App 双宿零复制架构的前提下，1:1 移植了 `agy-steps` 左侧监控栏、右侧步骤详情、四大步骤子视图以及 Git 自动分步提交引擎与工作台体验，从数据解析到前端样式一次性根治了内联分段点开空白、侧栏漏计内联段、正文卡压扁裁切、小步任务反引号原样渲染、提交 SHA 重复显示与 AGY 全屏缺失自动提交按钮等全部实机问题；全仓 Clippy 零警告、125 项测试全绿、6 张双宿实机截屏审图与 `WM_CLOSE` `ExitCode=0` 全部达标。

## 施工顺序

| 段 | 文件夹 | 计划做什么 | 实际结果 | 状态 |
|---|---|---|---|---|
| 11.1 | [11.1-Rust步骤引擎数据补齐与内联分段修复](11.1-Rust步骤引擎数据补齐与内联分段修复/README.md) | 修复轻量探测漏计内联 `segments[]` 并补齐侧栏标题摘要、Frontmatter 跨目录文档、内联 `plan_doc`、`updated_at` 与提交正文 `body` 透传 | 已补齐轻量探测内联段计数与标题摘要、Frontmatter 跨目录安全文档解析、内联 `plan_doc`、`result_summary` 与提交正文透传，Clippy 零警告、122 项测试全绿 | ✅ 收官 |
| 11.2 | [11.2-左侧多项目监控栏1比1移植agy-steps风格](11.2-左侧多项目监控栏1比1移植agy-steps风格/README.md) | 1:1 移植 `agy-steps` 左侧监控栏布局与样式（3px 状态竖条、单排轻筛选、三行进度/分支/下一段标题、底部汇总条）并接通快捷直达 | 已 1:1 重写 `ProjectSidebar` 与 `.pm-root` 样式并接通待修复/Git 快捷直达，双宿构建全绿且解耦与作用域审计零违规 | ✅ 收官 |
| 11.3 | [11.3-右侧步骤详情与专题子视图1比1移植及双宿真机终验](11.3-右侧步骤详情与专题子视图1比1移植及双宿真机终验/README.md) | 1:1 移植右侧 `StepDetailView`（根治内联段空白、正文压扁、反引号与重复 SHA）及路线图/修复/拓展/笔记子视图并做双宿构建与作用域检查 | 已 1:1 完成右侧详情与四大子视图移植，根治内联段空白、正文压扁、反引号与重复 SHA，双宿构建与作用域零违规 | ✅ 收官 |
| 11.4 | [11.4-Git自动分步提交引擎与工作台1比1移植agy-steps](11.4-Git自动分步提交引擎与工作台1比1移植agy-steps/README.md) | 纯 Rust 移植 `AutoCommitRunner` 与双宿 4 接口，在 Git 工作台 1:1 补齐 `Push`、常显发光 `✨ 自动提交` 与实时进度横幅，并完成 6 视角真机截屏与 `WM_CLOSE` 终验 | 已落地纯 Rust `AutoCommitRunner` 与双宿 4 接口，1:1 补齐 `Push`、常显发光 `✨ 自动提交` 与实时进度横幅；Clippy 零警告、125 项测试全绿、6 张双宿实机审图与 `WM_CLOSE` `ExitCode=0` 全部达标 | ✅ 收官 |

## 详细材料

- [施工计划：深度1比1移植agy-steps前端组件样式与渲染缺陷根治](施工计划：深度1比1移植agy-steps前端组件样式与渲染缺陷根治.md)
- [11.1 Rust步骤引擎数据补齐与内联分段修复](11.1-Rust步骤引擎数据补齐与内联分段修复/README.md)
- [11.2 左侧多项目监控栏1比1移植agy-steps风格](11.2-左侧多项目监控栏1比1移植agy-steps风格/README.md)
- [11.3 右侧步骤详情与专题子视图1比1移植及双宿真机终验](11.3-右侧步骤详情与专题子视图1比1移植及双宿真机终验/README.md)
- [11.4 Git自动分步提交引擎与工作台1比1移植agy-steps](11.4-Git自动分步提交引擎与工作台1比1移植agy-steps/README.md)
