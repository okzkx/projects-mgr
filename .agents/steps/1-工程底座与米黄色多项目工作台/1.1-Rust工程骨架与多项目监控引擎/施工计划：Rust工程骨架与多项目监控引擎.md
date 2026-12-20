# 施工计划：Rust工程骨架与多项目监控引擎

搭建 `projects-mgr` 的 Rust 2024 + GPUI 0.3 工程骨架，并落地多项目清册原子存储、两层目录扫描、旧插件清单导入与跨项目并发轻量监控引擎，为 `1.2` 米黄色桌面主壳与多项目侧栏提供真实可靠的数据源；本段不做完整桌面界面样式，也不实现三大专题详细解析。

> 状态：**⬜ 待开工（2026-12-21 已立案）** ｜ 归属：[1.1 Rust工程骨架与多项目监控引擎](README.md) ｜ 上级：[步骤 1](../README.md)

## 一、当前现状核实

1. **当前仓库尚未包含 Rust 工程配置与代码**：仅存在 `README.md`、`AGENTS.md` 与 `.agents/`，便于按清晰分层从零搭建——属实（出处：当前工作区 `d:\Workspace\GithubSelf\projects-mgr`）。
2. **本机工具链与 GPUI 参考配置已验证可行**：本机具备 `rustc 1.87.0`、`cargo 1.87.0`、`git 2.46.0`；邻近工程 `win-software-mgr` 已在 Windows 上成功运行 Rust 2024 + `gpui = "0.3.0"` + `gpui_platform = "0.3.0"`——属实（出处：本机命令输出与 `D:\Workspace\GithubSelf\win-software-mgr\Cargo.toml`）。
3. **既有插件数据格式明确可参考**：`agy-projects` 默认将监控仓库保存在 `~/.gemini/config/agy-projects-data/state.json`，`agy-steps` 默认将监控工作区保存在 `~/.gemini/config/agy-steps-data/state.json`——属实（出处：`D:\Workspace\GithubSelf\agy-projects\server\index.mjs`、`D:\Workspace\GithubSelf\agy-steps\server\index.mjs`）。
4. **文件监听与异步运行时选型待施工时钉明**：例如选用 `notify` 做防抖监听、`serde`/`serde_json`/`dirs` 做配置落盘，在 `1.1.1` 引入依赖时实测编译速度与兼容性后再钉死版本。

## 二、小步拆解与验收标准（对应 `/step-work` 逐小步提交）

### 1.1.1 搭建 Rust 2024 + GPUI 0.3 工程骨架、日志系统与分层目录结构
- **打算怎么做**：初始化 `Cargo.toml`、`rust-toolchain.toml`、`.gitignore` 与 `src/` 模块骨架（划分为 `model`、`storage`、`monitor`、`ui`），配置清晰的日志输出入口，并写一个最小可执行入口验证 GPUI 依赖在本机可正常编译通过。
- **验收标准**：`cargo build`、`cargo test` 与 `cargo clippy --all-targets -- -D warnings` 均零警告通过；运行最小程序可正常启动并干净退出。
- **明确不碰**：不写业务色板、侧栏卡片或复杂布局（留给 `1.2`）。

### 1.1.2 实现多项目清册原子持久化、路径增删撤销、父目录两层批量扫描与旧插件导入
- **打算怎么做**：设计统一的项目条目模型（绝对路径、显示名、重名父目录提示、置顶标记、加入时间、最近打开时间与自定义备注）；把清册以“先写临时文件再原子替换”的方式存入 `%LOCALAPPDATA%\projects-mgr\state.json`（单测支持传入临时目录）；实现路径校验、移除后短期撤销缓存、父目录最多 2 层批量扫描（跳过 `node_modules`/`target`/`.git` 等内部目录，识别是否为 Git 仓库以及是否存在 `.agents/steps`），并提供可选的一键读取导入本机 `agy-projects`/`agy-steps` 已监控清单功能（只读不改写旧插件文件）。
- **验收标准**：单元测试覆盖原子保存与重启读回、重复路径规范化去重（忽略大小写与末尾斜杠）、移除后撤销恢复、临时目录两层扫描分类准确，以及读取模拟旧插件 JSON 清单合并无重复且不改动源文件。
- **明确不碰**：绝不修改 `~/.gemini/config/` 下原有插件的任何文件；不做界面弹窗（留给 `1.2`）。

### 1.1.3 实现跨项目并发轻量摘要采集与目录防抖监听底座
- **打算怎么做**：为每个监控项目实现低开销的并发轻量探测：带超时调用只读 `git status --porcelain=v2 --branch` 获取分支、脏改动计数与远端 ahead/behind；仅检查 `<项目根>/.agents/steps` 是否存在并快速读取路线图 Frontmatter 拿到当前步骤与待开工段摘要（不展开全文解析）；同时封装带防抖窗口与数量上限的文件变化监听底座，对外发出轻量刷新事件。
- **验收标准**：在包含普通目录、真实 Git 临时仓库、含 `.agents/steps` 仓库与失效路径的混合测试集上，并发刷新全部返回准确健康态且单个失效路径不影响其他项目；监听防抖测试在短时间连续改写多次文件后仅触发合并通知；`clippy` 与测试全绿。
- **明确不碰**：不实现完整 `agy-steps/v1` 全量解析（归 `4.1`）；不实现 Git 提交图谱与 Diff（归步骤 3）。
