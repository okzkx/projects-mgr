---
schema: agy-steps/v1
kind: segment
id: "1.1"
step: 1
title: Rust工程骨架与多项目监控引擎
status: completed
status_label: 收官
summary: 搭建 Rust 2024 + GPUI 0.3 工程骨架、多项目清册持久化、批量扫描、导入旧插件清单以及跨项目轻量摘要与监听底座，为 1.2 桌面主壳提供实时数据
---

# 1.1 Rust工程骨架与多项目监控引擎

> 状态：**✅ 收官（2026-12-21）** ｜ 上级：[步骤 1：工程底座与米黄色多项目工作台](../README.md)

## 计划

从零建起 `projects-mgr` 的 Rust + GPUI 工程骨架，并把多项目清册存储、批量目录扫描、旧插件清单导入以及跨项目轻量状态采集与监听底座跑通，为 `1.2` 的 Zed 风格米黄色侧栏提供真实可用的数据流；本段暂不实现完整窗口样式和三大专题业务页面。

- **打算怎么做**：
  - 创建规范的 `Cargo.toml`、`rust-toolchain.toml` 与分层源码模块，确保在当前 Windows 环境下顺利编译并能弹出最小空白窗口验证 GPUI 依赖连通。
  - 实现落盘于 `%LOCALAPPDATA%\projects-mgr\state.json` 的原子配置读写、单路径/批量两层父目录扫描（识别 Git 仓库、含 `.agents/steps` 工程、普通目录）以及一键从本机 `agy-projects` / `agy-steps` 状态文件导入项目清单。
  - 实现并发受控的跨项目轻量摘要采集（快速读 Git 分支/脏文件/同步差及 `.agents/steps` 进度概要）与防抖目录监听接口。
- **明确不碰什么**：不做复杂界面排版与主题配色（留给 `1.2`）；不解析单文件 Diff、提交图谱或步骤全文（留给步骤 3、4）。

## 结果

已完成 `projects-mgr` 的 Rust 2024 + GPUI 0.3.0 工程骨架搭建、多项目清册原子持久化（支持损坏 `.bak` 自动回退、Windows 路径规范化去重、移除后撤销、父目录两层批量扫描以及本机 `agy-projects` / `agy-steps` 旧插件只读导入），并落地 6 线程受控并发轻量摘要采集（强制 UTF-8 且 Windows 隐藏黑框的只读 Git 探测、严格只认 `.agents/steps` 的进度与开放修复探测）及 300ms 防抖目录监听底座。`cargo test`（17 项单测全绿）、`cargo clippy --all-targets -- -D warnings` 零警告通过，`projects-mgr.exe --self-check` 实跑准确识别本仓库状态。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
|---|---|---|---|
| 1.1.1 | 搭建 Rust 2024 + GPUI 0.3 工程骨架、日志系统与分层目录结构（模型、存储、监控、界面） | 已搭建 `Cargo.toml`、`rust-toolchain.toml`、`src/{cli,logging,model,storage,monitor,ui}` 分层骨架与最小 GPUI 窗口入口，编译与 `--self-check` 通过 | `87f4c2c` |
| 1.1.2 | 实现多项目清册原子持久化（`%LOCALAPPDATA%\projects-mgr\state.json`）、路径增删撤销、父目录两层批量扫描及可选一键导入本机 `agy-projects`/`agy-steps` 已监控清单 | 已实现临时文件 + `MoveFileExW` 原子落盘与 `.bak` 容错、路径规范化去重、重名父目录提示、移除撤销、2 层目录扫描分类及旧插件只读导入 | `733123c` |
| 1.1.3 | 实现跨项目并发轻量摘要采集（分支、脏文件数、远端领先落后、是否含 `.agents/steps` 及步骤进度）与目录防抖监听底座 | 已实现带超时防黑框的 `porcelain=v2` Git 探测、严格只认 `.agents/steps` 的轻量进度与修复计数、6 线程短时缓存并发采集及 `notify` 300ms 防抖监听 | `526a528` |

## 详细材料

- [施工计划：Rust工程骨架与多项目监控引擎](施工计划：Rust工程骨架与多项目监控引擎.md)
- [步骤 1 总纲施工计划](../施工计划：工程底座与米黄色多项目工作台.md)
