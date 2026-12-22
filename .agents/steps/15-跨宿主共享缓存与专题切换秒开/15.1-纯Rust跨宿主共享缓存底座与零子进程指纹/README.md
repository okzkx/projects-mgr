---
schema: agy-steps/v1
kind: segment
id: "15.1"
step: 15
title: 纯Rust跨宿主共享缓存底座与零子进程指纹
status: completed
status_label: 收官
summary: 在纯 Rust 核心库落地本机跨客户端/AGY/CLI共用的磁盘共享缓存引擎、零子进程毫秒级 Git 与步骤 SHA-256 指纹、LRU 容量治理及冷启动摘要秒显；本段不改三大专题前端界面
plan_doc: ../施工计划：跨宿主共享缓存与专题切换秒开.md
---

# 15.1 纯 Rust 跨宿主共享缓存底座与零子进程指纹

> 状态：**✅ 收官（2026-12-22）** ｜ 上级：[步骤 15：跨宿主共享缓存与专题切换秒开](../README.md)

## 计划

在纯 Rust 根库中先打牢一套所有平台（Tauri 桌面客户端、AGY MCP 插件、双端 CLI 及未来多宿主）都能共同读写的本机磁盘缓存底座，并用纯文件系统毫秒级 SHA-256 指纹替代动辄拉起 `git.exe` 的昂贵校验，同时让应用冷启动能先秒出上次摘要再后台刷新，为 `15.2` 全面接入开发步骤、Git 与文件管理铺好基础；本段不改动前端三大专题页面。

### 打算怎么做

1. 在 `src/storage/cache.rs` 新增跨宿主共享磁盘缓存引擎，默认统一指向本机公共目录 `%LOCALAPPDATA%\projects-mgr\shared-cache\v1`（与 AGY 的 `--data_dir=${PLUGIN_DATA}` 解耦，让客户端和 AGY 读写同一份缓存；支持 `--cache-dir` / 环境变量 / 单测隔离目录），按项目路径 SHA-256 分片原子替换写盘，并发读写安全且损坏自动回退重建。
2. 实现零子进程毫秒级确定性指纹：① Git 双指纹（`history_fp` 跟踪 `HEAD`、目标 ref、`packed-refs` 与 refs 目录元数据；`worktree_fp` 叠加 `index`、`refs/stash` 与合并/变基状态标记，兼容 worktree `.git` 文件）；② 开发步骤确定性 SHA-256 指纹（替代不保证跨进程稳定的 `DefaultHasher`）。
3. 补齐按最近访问时间自动淘汰的 LRU 容量上限（默认 64 个项目 / 64 MiB）、统计与精准清理能力，并接入 `WorkspaceService::new` 让冷启动优先秒显共享磁盘中的项目摘要、后台再异步并发刷新并回写缓存。

### 明确不碰什么

- 绝不向任何被监控的项目仓库目录写入缓存文件，也绝不缓存 API Key、DPAPI 密钥或凭据。
- 不引入 SQLite 或外部常驻守护进程，仅复用已有纯 Rust 依赖（`sha2`、`serde_json`、`dirs` 等）与 Windows `MoveFileExW` 原子替换。
- 本段不改造 `StepsPane`/`GitPane`/`FilesPane` 前端页面（归 `15.3`），也不改写三大专题服务接口（归 `15.2`）。

## 结果

已在纯 Rust 核心库完整落地跨宿主公共共享磁盘缓存引擎、零子进程毫秒级 Git/步骤确定性 SHA-256 指纹与冷启动摘要秒显，并同步跑通全仓回归：

1. **跨宿主公共共享缓存底座**：`src/storage/cache.rs` 默认指向 `%LOCALAPPDATA%\projects-mgr\shared-cache\v1`（与 AGY `--data_dir` 隔离目录解耦，支持 `--cache-dir` / `PROJECTS_MGR_CACHE_DIR` / 单测临时目录隔离），基于 `src/storage/atomic.rs` 免 `.bak` 轻量原子写盘实现按仓库 SHA-256 分片、损坏与版本不符静默自愈、64 项目 / 64 MiB LRU 治理及统计/清理接口。
2. **零子进程毫秒级确定性指纹**：`src/storage/fingerprint.rs` 直接读取 `.git`（兼容普通仓库、worktree 与外置 `--separate-git-dir`），零 `git.exe` 子进程合成 `history_fp` 与 `worktree_fp`；同时以确定性 SHA-256 替换 `src/steps/mod.rs` 中的不稳定 `DefaultHasher`，纳入 `.agents/steps` 与 `notes_root`。
3. **冷启动共享摘要秒显**：`WorkspaceService::new` 启动即读共享 `summaries.json` 零阻塞出卡片，并在后台线程异步并发刷新回写，移除项目时同步清理分片与摘要。
4. **验收结论**：`cargo clippy --workspace --all-targets -- -D warnings` 零警告通过，`cargo test --workspace` 全部 142 项测试（119 单测 + 23 集成测试）全绿。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
|---|---|---|---|
| 15.1.1 | 在纯 Rust `src/storage/cache.rs` 落地本机跨宿主共享磁盘缓存引擎（公共目录解耦、按项目 SHA-256 分片、免 `.bak` 轻量原子替换与损坏自愈）及跨进程单测 | 已完成；新增免 `.bak` 轻量原子写盘与 `SharedCache` 分片读写、损坏自愈、LRU 与 `--cache-dir` 解析，4 项单测全绿 | `eb1304b` |
| 15.1.2 | 实现零子进程毫秒级 Git 历史/工作区双指纹（兼容 worktree）与开发步骤确定性 SHA-256 指纹，补齐全场景变更灵敏度单测 | 已完成；新增 `src/storage/fingerprint.rs` 并替换 `DefaultHasher`，3 项指纹单测覆盖提交/切分支/tag/暂存/worktree/外置 `.git` 全绿 | `15e1215` |
| 15.1.3 | 落地缓存 LRU 容量治理、统计/清理接口，并接入 `WorkspaceService` 冷启动磁盘摘要秒显 + 后台异步并发刷新回写 | 已完成；`WorkspaceService` 接入跨宿主摘要秒显、后台刷新与移除清缓存，全仓 142 项测试与 Clippy 零警告全绿 | `4a5dd93` |

## 详细材料

- [施工计划：跨宿主共享缓存与专题切换秒开](../施工计划：跨宿主共享缓存与专题切换秒开.md)
- [步骤 15 README](../README.md)
