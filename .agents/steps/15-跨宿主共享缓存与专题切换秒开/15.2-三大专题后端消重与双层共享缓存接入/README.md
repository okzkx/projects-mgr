---
schema: agy-steps/v1
kind: segment
id: "15.2"
step: 15
title: 三大专题后端消重与双层共享缓存接入
status: completed
status_label: 收官
summary: 彻底消除 Git 与开发步骤服务中一次加载重复执行 3～4 次全量解析与 git log 的冗余开销，将步骤快照、Git 初始包与目录树角标全部接入内存+跨宿主磁盘双层缓存并接通双宿与 CLI 入口；本段不改前端页面保活
plan_doc: ../施工计划：跨宿主共享缓存与专题切换秒开.md
---

# 15.2 三大专题后端消重与双层共享缓存接入

> 状态：**✅ 收官（2026-12-22）** ｜ 上级：[步骤 15：跨宿主共享缓存与专题切换秒开](../README.md)

## 计划

把 `15.1` 搭好的跨宿主共享缓存底座真正接到日常最慢的三大纯 Rust 服务（开发步骤、Git 管理、文件管理）上，重点消灭 Git 管理一次打开重复 3～4 次全量步骤追踪计算、串行跑十几个 `git` 进程和文件树反复跑 `git status` 的浪费，让客户端、AGY 插件和 CLI 任意一端算完后，其他平台立刻能秒命中；本段只改纯 Rust 服务与薄转发层，不改前端 UI。

### 打算怎么做

1. 为 `src/service/steps.rs` 与 `src/git/step_tracker.rs` 接入内存 + 跨宿主磁盘双层缓存，将“文档解析（按 `steps_fp`）”与“Git 追踪（按 `steps_fp + git_history_fp`）”拆分按需重算，支持 `forceRefresh` 强制穿透刷新回写。
2. 改造 `src/service/git.rs`：① 在 `git_load_bundle`、`git_get_history`、`git_get_commit_detail` 中复用同一份 `StepGitTracker` 缓存彻底消重；② 使用 `rayon::join` 并行采集概览、工作区状态与首页历史；③ 为 `git_load_bundle` 接入共享缓存与 `cacheMode`（支持 `prefer_cache` 毫秒直出与 `force_refresh` 强刷）；④ 在全部 Git 写操作成功及文件监听 `ProjectDirty` 时精确失效对应仓库缓存。
3. 为 `src/service/files.rs` 的目录树 Git 角标接入共享短时缓存，消除打开文件管理与逐层展开子目录重复拉起 `git status`；在 Tauri 命令、AGY MCP 工具中透传 `forceRefresh`/`cacheMode` 并暴露 `pm_cache_stats` / `pm_cache_clear`，同时让 `src/cli.rs` 子命令共享同一套磁盘热缓存。

### 明确不碰什么

- 不破坏既有 MCP 工具名、Tauri 命令签名向后兼容性，所有新参数均为向后兼容的可选字段。
- 严守多宿主解耦红线：纯 Rust 核心库绝不引入 `tauri::`，严禁缓存大文件内容或敏感凭据。
- 本段不改动前端组件渲染与切专题保活逻辑（归 `15.3`）。

## 结果

已将开发步骤、Git 管理、文件管理三大纯 Rust 核心服务全面接入「进程内 L1 + 本机跨宿主共享磁盘 L2」双层缓存并彻底消除重复计算与串行阻塞：

1. **开发步骤与追踪器分层缓存**：新增 `src/service/cache_hub.rs`，将文档解析（按 `steps_fp`）与步骤↔Git 追踪图（按 `steps_fp + git_history_fp`）拆分按需重算；`steps_load_workspace` 支持 `forceRefresh`/`cacheMode` 与缓存命中元信息，`steps_get_signature` 同步纳入 `git_history_fp` 感知新提交。
2. **Git 初始包消重与并行化**：`git_load_bundle`、`git_get_history`、`git_get_commit_detail` 统一复用单次缓存的 `StepGitTrackerData`，并用 `rayon::join` 并行化工作区状态、概览元数据、步骤追踪与首页提交历史采集；全部 15 项 Git 写操作与文件监听 `ProjectDirty` 接入成功后精准失效。
3. **文件树角标缓存与全端入口打通**：`files_list_dir`/`files_get_git_badges` 接入 `worktree_fp + 4s TTL` 共享缓存消除重复 `git status`，保存/新建/重命名自动失效；Tauri 与 AGY MCP 统一暴露 `pm_cache_stats` / `pm_cache_clear`，CLI 的 `list`/`steps`/`git` 全面共享与预热同一套跨宿主磁盘缓存并支持 `--refresh`。
4. **验收结论与实测数据**：`cargo clippy --workspace --all-targets -- -D warnings` 零警告、`cargo test --workspace` 145/145 全绿；Debug 模式本仓跨进程实测：`steps` 冷采 **3110ms** → 跨进程共享磁盘热命中 **68ms**；`git` 冷采 **1200ms** → 独立 `--data_dir` 的 AGY MCP 跨宿主热命中 `pm_git_load_bundle` **29ms**、`pm_steps_load_workspace` **98ms**。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
|---|---|---|---|
| 15.2.1 | 为 `steps_load_workspace` 与 `build_step_git_tracker` 接入双层共享缓存并拆分文档/Git 按需重算，补齐跨实例命中与变更失效测试 | 已完成；新增 `src/service/cache_hub.rs`，拆分文档与追踪缓存并纳入 `git_history_fp` 签名感知，5 项单测全绿 | `aa79a52` |
| 15.2.2 | 根治 `git_load_bundle` 重复步骤追踪与串行瓶颈（`rayon::join` 并行化），接入双层共享缓存、`cacheMode` 与全量 Git 写操作/监听精准失效 | 已完成；消除 3～4 次重复解析并实现 `rayon::join` 并行采集、全量写操作与监听精准失效，单测验证跨实例一致与变更失效 | `f204114` |
| 15.2.3 | 为文件树 Git 角标接入缓存消除重复 `git status`，在 Tauri / AGY MCP / CLI 薄入口统一接通共享缓存、`forceRefresh` 与统计/清理接口 | 已完成；文件角标、Tauri/MCP `pm_cache_stats`/`pm_cache_clear` 与 CLI 全端贯通，145 项测试全绿，跨进程热命中降至 29～98ms | `c1d2b4f` |

## 详细材料

- [施工计划：跨宿主共享缓存与专题切换秒开](../施工计划：跨宿主共享缓存与专题切换秒开.md)
- [步骤 15 README](../README.md)
