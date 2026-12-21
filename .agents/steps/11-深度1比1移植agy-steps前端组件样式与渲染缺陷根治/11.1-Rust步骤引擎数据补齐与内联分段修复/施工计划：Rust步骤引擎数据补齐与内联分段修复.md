# 施工计划：Rust步骤引擎数据补齐与内联分段修复

在纯 Rust 核心层修补轻量探测漏计内联 `segments[]` 与全量解析丢弃 Frontmatter 关联文档、内联 `plan_doc`、`updated_at` 和提交正文 `body` 的缺口，为后续 `11.2` / `11.3` 前端 1:1 移植提供完整数据；本段不改写前端视觉组件。

> 状态：**⬜ 待开工（2026-12-21 已立案）** ｜ 归属：[11.1 Rust步骤引擎数据补齐与内联分段修复](README.md) ｜ 上级：[步骤 11](../README.md)

## 一、小步拆解与验收标准

### 11.1.1 轻量探测内联 `segments[]` 计数与侧栏标题摘要
- **打算怎么做**：在 `src/model/summary.rs` 为 `StepsSummary` 增补 `#[serde(default)]` 字段 `in_progress_steps`、`in_progress_segments`、`current_step_title`、`next_segment_title`；在 `src/monitor/steps_probe.rs` 解析每个步骤 `README.md` Frontmatter，统计步骤状态与标题，并在无 `N.M-*` 子目录时统计内联 `segments[]` 与匹配 `next_segment_title`；同步 `ui/src/types/workspace.ts` 并新增隔离单测。
- **验收标准**：`cargo clippy --workspace --all-targets -- -D warnings` 与 `cargo test --lib monitor::steps_probe` 全绿。

### 11.1.2 全量解析 Frontmatter 关联文档、内联 `plan_doc` 与提交正文透传
- **打算怎么做**：在 `src/steps/model.rs` 与 `src/steps/parser.rs` 补齐 `StepNode.updated_at`、`SegmentNode.result_summary` 与 `explicit_plan_doc`；解析并安全校验（`assert_inside_root`）步骤 `docs.{plans,designs,research,reports}`、分段 `research_docs` 与内联 `segments[].plan_doc` 并去重并入文档列表；在 `src/service/steps.rs` 向 `StepsTaskCommitDto` 透传 `body`、向 `StepsSegmentDto` 透传 `result_summary`、向 `StepsStepDto` 透传 `updated_at`；同步 `ui/src/types/steps.ts` 并补充单测。
- **验收标准**：`cargo clippy --workspace --all-targets -- -D warnings` 与 `cargo test --lib` 全绿。

### 11.1.3 自举计数对齐与全仓 Rust 回归
- **打算怎么做**：更新 `tests/m4_steps_parser_tests.rs` 等自举测试断言至 11 大步 / 34 分段 / 100 小步，运行全仓 Clippy 与测试确认全部绿灯。
- **验收标准**：`cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` 全绿。
