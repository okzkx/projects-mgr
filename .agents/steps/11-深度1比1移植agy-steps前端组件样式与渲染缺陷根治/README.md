---
schema: agy-steps/v1
kind: step
id: 11
title: 深度1比1移植agy-steps前端组件样式与渲染缺陷根治
milestone: M11
status: in_progress
status_label: 施工中
summary: 保留纯 Rust 核心与 Tauri/AGY 双宿架构，1:1 移植 agy-steps 左侧高密度监控栏、右侧步骤详情与四大子视图组件样式，同步补齐内联分段探测、Frontmatter 跨目录文档与提交正文透传，彻底根治内联段点开空白、正文被压扁裁切、反引号原样渲染与提交 SHA 重复显示等渲染缺陷
updated_at: "2026-12-21"
docs:
  plans:
    - title: 施工计划：深度1比1移植agy-steps前端组件样式与渲染缺陷根治
      path: 施工计划：深度1比1移植agy-steps前端组件样式与渲染缺陷根治.md
---

# 步骤 11：深度 1 比 1 移植 agy-steps 前端组件样式与渲染缺陷根治

> 状态：**🚧 施工中（2026-12-21）** ｜ 对应[执行路线图](../学习目标实现步骤.md)

完整保留纯 Rust 业务内核与 Tauri 桌面版 + Antigravity MCP App 双宿架构，将 `agy-steps` 经过充分打磨的左侧多项目监控栏、右侧步骤详情页、全宽小步任务列表以及路线图/待修复/外置拓展/笔记库四大视图 1:1 移植到 `projects-mgr`，并从 Rust 数据层到前端样式层一次性根治实机暴露的全部渲染与数据缺陷；本步骤不替换 Tauri/Rust 框架，也不改变严格单路径 `.agents/steps` 约定。

## 计划

### 为什么要做这一步

对比 `agy-steps` 与 `projects-mgr` 的同屏实机画面后，定位到视觉差距与 UI Bug 并非 Tauri 或 Rust 导致，而是早期移植简化了组件结构和样式，同时遗漏了部分数据解析：

1. **内联分段点开一片空白 + 左侧分段总数漏计**：像 `bevy` 步骤 19 这类用 Frontmatter `segments[]` 声明的内联分段，旧版 `StepDetailView` 展开后隐藏了 `summary` 又不展示兜底结果，导致点击下拉出现完全空白的盒子；同时 `probe_steps_summary` 忽略了内联 `segments[]`，导致左侧栏显示 `119/122` 而路线图是 `131/150`。
2. **右侧正文卡片被压扁裁切 + 小步任务表格简陋且露反引号/重复 SHA**：`.detail-scroll` 缺少 `> * { flex-shrink: 0; }` 导致步骤正文卡被 Flexbox 压缩裁切；小步任务用了 4 列窄 `<table>` 且未渲染行内 Markdown，直接打印出 `` `cargo check` `` 原样反引号，且 Git 提交芯片与 Markdown 原文 SHA 重复显示两遍；同时 `parser.rs` 漏读了步骤 Frontmatter 声明的跨目录 `docs.research` 文档和内联 `plan_doc`。
3. **左右边栏密度与精致度明显落后于 `agy-steps`**：左侧监控栏用了大阴影圆角卡片和两排粗边框筛选药丸，缺少 `agy-steps` 的 3px 左侧状态竖条、单排轻筛选、下一段标题预览与底部汇总脚栏；右侧详情页也缺少 `完整 README` 嵌入式页签、施工分段 `全部/未完/已收官` 筛选条和分类文档分组。

### 总体打算怎么干

1. **Rust 步骤引擎数据补齐与内联分段修复（`11.1`）**：修复 `probe_steps_summary` 漏计内联 `segments[]` 的 Bug 并补齐 `current_step_title` / `next_segment_title` / 进行中计数；补全 `parser.rs` 与 `service/steps.rs` 的 Frontmatter `docs.*` / `research_docs` / 内联 `plan_doc` / `updated_at` / `result_summary` / 提交正文 `body` 透传，并更新自举测试与 Rust 全量回归。
2. **左侧多项目监控栏 1:1 移植 `agy-steps` 风格（`11.2`）**：按 `agy-steps` 的 `ProjectSidebar` 与 1,160 行精细 CSS 重做左侧边栏（20px 无框轻筛选、扁平紧凑项 + 3px 状态竖条、三行进度/分支/下一段标题预览、悬停渐变操作条与 28px 底部汇总脚栏），接通点击 `修N` 直达待修复、点击分支直达 Git 的快捷跳转。
3. **右侧步骤详情与专题子视图 1:1 移植及双宿真机终验（`11.3`）**：1:1 移植 `StepDetailView`（补 `flex-shrink: 0`、三页签含嵌入式 `完整 README`、去掉段内嵌套 Tab 卡、内联段必显计划与结果绝不空白、全宽 `.task-row` 渲染行内 Markdown 并去重提交芯片、点击展开 commit 正文抽屉），同步精修路线图融合聚焦卡、待修复/外置拓展折叠卡与笔记库四色比例条，最后用 `projects-mgr` 自身与 `bevy` 步骤 19（展开 `19.3`）完成桌面 Release 与 AGY 单文件双宿实机截屏审图和 `WM_CLOSE` 终验。

### 明确不碰什么（红线）

- 绝不替换纯 Rust 内核或 Tauri v2 / React 架构，绝不破坏纯 Rust 零 `tauri::*` 耦合与前端多宿主传输/桥接隔离边界。
- 所有移植样式必须严格限定在 `.pm-root`（及 `.pm-root .pane-steps`）命名空间内，完整兼容暖纸浅色、深色、羊皮纸三主题及 AGY 宿主主题变量。
- 严格坚守「运行时只认 `<项目根>/.agents/steps`」单一路径规则，绝不把 `target/`、`dist/` 或临时验收截图提交进 Git。

## 结果

施工中（2026-12-21）：分段 `11.1`（Rust 步骤引擎数据补齐与内联分段修复）已收官验收（122 项测试与 Clippy 零警告全绿），即将推进分段 `11.2`（左侧多项目监控栏 1:1 移植 `agy-steps` 风格）。

## 施工顺序

| 段 | 文件夹 | 计划做什么 | 实际结果 | 状态 |
|---|---|---|---|---|
| 11.1 | [11.1-Rust步骤引擎数据补齐与内联分段修复](11.1-Rust步骤引擎数据补齐与内联分段修复/README.md) | 修复轻量探测漏计内联 `segments[]` 并补齐侧栏标题摘要、Frontmatter 跨目录文档、内联 `plan_doc`、`updated_at` 与提交正文 `body` 透传 | 已补齐轻量探测内联段计数与标题摘要、Frontmatter 跨目录安全文档解析、内联 `plan_doc`、`result_summary` 与提交正文透传，Clippy 零警告、122 项测试全绿 | ✅ 收官 |
| 11.2 | [11.2-左侧多项目监控栏1比1移植agy-steps风格](11.2-左侧多项目监控栏1比1移植agy-steps风格/README.md) | 1:1 移植 `agy-steps` 左侧监控栏布局与样式（3px 状态竖条、单排轻筛选、三行进度/分支/下一段标题、底部汇总条）并接通快捷直达 | 尚未开工 | ⬜ 待开工 |
| 11.3 | [11.3-右侧步骤详情与专题子视图1比1移植及双宿真机终验](11.3-右侧步骤详情与专题子视图1比1移植及双宿真机终验/README.md) | 1:1 移植右侧 `StepDetailView`（根治内联段空白、正文压扁、反引号与重复 SHA）及路线图/修复/拓展/笔记子视图，完成 `projects-mgr` + `bevy 19.3` 双宿真机终验 | 尚未开工 | ⬜ 待开工 |

## 详细材料

- [施工计划：深度1比1移植agy-steps前端组件样式与渲染缺陷根治](施工计划：深度1比1移植agy-steps前端组件样式与渲染缺陷根治.md)
- [11.1 Rust步骤引擎数据补齐与内联分段修复](11.1-Rust步骤引擎数据补齐与内联分段修复/README.md)
- [11.2 左侧多项目监控栏1比1移植agy-steps风格](11.2-左侧多项目监控栏1比1移植agy-steps风格/README.md)
- [11.3 右侧步骤详情与专题子视图1比1移植及双宿真机终验](11.3-右侧步骤详情与专题子视图1比1移植及双宿真机终验/README.md)
