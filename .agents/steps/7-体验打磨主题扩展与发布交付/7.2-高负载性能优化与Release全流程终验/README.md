---
schema: agy-steps/v1
kind: segment
id: "7.2"
step: 7
title: 高负载性能优化与Release全流程终验
status: completed
status_label: 已完成
summary: 压测多项目并发监控、大目录树与万级提交图谱并完成性能与内存治理，补齐图标、Release 打包与使用手册，通过全流程真机终验
---

# 7.2 高负载性能优化与Release全流程终验

> 状态：**✅ 已完成（2026-12-21）** ｜ 上级：[步骤 7：体验打磨主题扩展与发布交付](../README.md)

## 计划

对完整成型的 `projects-mgr` 做多项目、大目录树、万级提交和大文件高负载压测与内存治理，补齐应用图标、Windows Release 瘦身构建和完整用户手册，并以包含自举打开自身 `.agents/steps` 与检查 `.agents/skills` 在内的全流程真机终验为全套 7 步开发路线画上圆满句号；本段不引入新业务模块。

- **打算怎么做**：
  - 实测 20+ 项目并行监控、10 万级目录树、万级提交图谱与大文件预览，落地旧异步查询自动取消、LRU 缓存淘汰与文件监听器上限治理，保证主线程流畅、内存稳定。
  - 补齐应用图标、Windows Release 构建配置与完整 `README.md` 使用和配置指南，跑通全仓 `clippy` 零警告、全套自动化测试全绿及 Release 全流程真机终验。
- **明确不碰什么**：不加入自动更新器、遥测统计或外置拓展清单中的长期需求。

## 结果

已完成高负载性能压测与资源上限治理、应用图标与 Windows Release 无黑框瘦身构建配置、完整中文用户手册升级以及 Release 175% DPI 真机自举终验，全仓 105 项自动化测试与 Clippy 零警告全绿：

- **高负载压测与内存/监听治理（`7.2.1`）**：将 `ProjectWatcher` 活跃项目监听上限收敛为 `16` 并通过 `select_lru_watched_paths` 始终置顶保活当前项目；在 `src/files/preview.rs` 新增有界 `BoundedLruCache`（默认上限 `64` 条）；新增 `tests/m7_performance_tests.rs` 跑通 25 项目并发探测与监听上限、5,000+ 文件目录树索引与亚秒级模糊检索、10,000 笔提交图谱排布与 LRU 淘汰压测。
- **图标、Release 打包、用户手册与真机终验（`7.2.2`）**：生成并嵌入多尺寸米黄色主题应用图标 `assets/projects-mgr.ico`、`assets/app.rc` 与 `build.rs`；配置 `Cargo.toml` Release 瘦身参数（`thin LTO` + `strip`，产物体积 `25.92 MB`）并在 `src/main.rs` 启用 Release 无黑框 `windows` 子系统（命令行 `--self-check` 按需挂回父控制台）；升级 `README.md` 为完整中文用户手册；Release 产物在 175% DPI 真机打开本仓库自举验收标题栏图标与界面布局清晰达标。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
|---|---|---|---|
| 7.2.1 | 压测 20+ 项目并行监控、10 万级文件目录树、万级提交图谱与大文件预览，落地异步取消、LRU 缓存淘汰与监听数量上限确保主线程零卡顿 | 已完成 | `31b4610` |
| 7.2.2 | 补齐应用图标、Windows Release 瘦身构建配置、更新完整 `README.md` 使用与配置说明，完成全仓 `clippy` 零警告、全套自动化测试全绿及包含自举查看自身 `.agents/steps` 的真机全流程终验 | 已完成 | `b3aca52` |

## 详细材料

- [施工计划：高负载性能优化与Release全流程终验](施工计划：高负载性能优化与Release全流程终验.md)
- [步骤 7 总纲施工计划](../施工计划：体验打磨主题扩展与发布交付.md)
