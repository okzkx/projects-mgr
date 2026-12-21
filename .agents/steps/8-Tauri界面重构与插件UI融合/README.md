---
schema: agy-steps/v1
kind: step
id: 8
title: Tauri界面重构与插件UI融合
milestone: M8
status: in_progress
status_label: 施工中
summary: 将现有 GPUI 完整版存档至独立分支，复用纯 Rust 业务内核把主干升级为 Tauri v2 桌面界面，并直接移植融合 agy-git、agy-steps 与 agy-files 前端表现及全量 AI 协同能力
updated_at: "2026-12-21"
docs:
  plans:
    - title: 施工计划：Tauri界面重构与插件UI融合
      path: 施工计划：Tauri界面重构与插件UI融合.md
---

# 步骤 8：Tauri 界面重构与插件 UI 融合

> 状态：**🚧 施工中（2026-12-21）** ｜ 对应[执行路线图](../学习目标实现步骤.md)

先把现有完整收官的 GPUI 版本安全存档到独立分支，再把已经跑稳的纯 Rust 业务内核原样留作后台，把桌面界面整体升级为 Rust Tauri v2 并直接融合 `agy-git`、`agy-steps` 与 `agy-files` 三个成熟插件的交互视觉，为后续在 `main` 分支长期演进一套好看、顺手且易维护的多项目工作台打牢新底座；本步骤不新增外置拓展清单中的长期模块。

## 计划

### 为什么要做这一步

前面 7 大步骤已经把多项目监控、文件读写搜索、原生 Git 引擎、严格单路径 `.agents/steps` 解析器、大模型 CLI/API 调度和 `.agents/skills` 管理等底层硬实力全部跑通，但当前基于 GPUI 手绘的界面质感、排版细腻度和信息交互体验还不够理想。与此同时，本机已有的 `agy-git`、`agy-steps` 和 `agy-files` 三个插件已经打磨出了非常顺手的 React 前端界面，而且后续还希望同一套能力能平滑打包成 AGY（MCP App）、DSH（DeepSeek Harness 侧栏）和 Codex 等多宿主插件。把外壳切换到同样以 Rust 为底座的 Tauri v2，并趁机把前后端解耦边界一次切干净，既能保住已有纯 Rust 核心、马上得到更好看的桌面工作台，又能做到「一套核心 + 一套 React UI，未来零重写适配多种插件外壳」。

### 总体打算怎么干

1. **先存档、立解耦边界、搭底座（`8.1`）**：基于当前 GPUI 终版提交先拉出 `archive/gpui` 永久存档分支；把核心业务层里仅剩的几处 GPUI 类型依赖干净剥离，并建立独立于 Tauri 壳的纯 Rust 业务服务层（零 `tauri::` 框架类型渗入，同时保留事件推送与状态指纹探针）；前端搭好 React + Vite 骨架、通信传输层（`Transport`）、宿主能力桥接（`HostBridge`）与容器化无全局污染的桌面主壳。
2. **分专题直接移植三套成熟插件界面（`8.2`～`8.4`）**：按「Git 工作台（移植 `agy-git`）→ 开发步骤看板（移植 `agy-steps`）→ 文件管理与三大专题有机联动（移植 `agy-files` + 6 向跳转/分屏/全局总览/命令面板）」的顺序逐段搬迁，用容器作用域隔离开三套 CSS，去掉各插件自带的重复工作区切换条，所有业务组件只通过 `Transport` 与 `HostBridge` 交互，不直接耦合 Tauri 桌面独有接口。
3. **按可裁剪边界补齐 AI 协同与发布终验（`8.5`）**：把已经写好的大模型设置、DPAPI 安全密钥、`.agents/skills` 技能管理中心、步骤/Git 一键 AI 流式工作流与右侧上下文 AI 对话抽屉按「宿主能力开关」完整接上新界面（桌面版自带完整 AI，未来嵌进 AGY/DSH 时可直接转交宿主对话），收口双档快捷键速查、三套主题精修、架构解耦体检、文档更新与 Windows Tauri Release 无黑框打包及真机自举终验。

### 明确不碰什么（红线）

- 绝不丢弃或破坏原有 GPUI 完整版本：在动手改代码前必须先用 `archive/gpui` 分支完整留底，随时可切回查阅或编译。
- 绝不重写已经稳定运行的纯 Rust 核心算法（Git 执行与图谱、严格单路径步骤解析、文件安全边界、DPAPI 加密与技能备份回滚），也绝不把 Tauri 框架句柄类型揉进纯 Rust 业务服务层。
- 严格守住既有工程红线：运行时依然只认 `<项目根>/.agents/steps` 绝不回退历史路径；API Key 绝不以明文进入项目仓库或日志；绝不未经用户点击偷偷调用收费接口或自动 `git push`。
- 本步骤只做好面向未来多宿主插件的零负担解耦预留，不直接在本步编写 AGY / DSH / Codex 插件打包与宿主挂载代码；外置拓展需求 `#1`～`#6`（含 `#3` 无头 MCP 服务与 `#6` 多宿主插件外壳打包）全部保留在[外置拓展需求](../外置拓展需求/外置拓展需求.md)中待后续按需转正。

## 结果

施工中（2026-12-21）：分段 `8.1`（GPUI 存档、纯 Rust 服务层与 Tauri 容器化主壳）、分段 `8.2`（移植 `agy-git` 可视化 Git 工作台）、分段 `8.3`（移植 `agy-steps` 开发步骤看板）与分段 `8.4`（移植 `agy-files` 文件管理与三大专题联动）均已收官并合入 `step/8`，即将推进分段 `8.5`（接入 AI 协同、技能中心与 Tauri 发布终验）。

## 施工顺序

| 段 | 文件夹 | 计划做什么 | 实际结果 | 状态 |
|---|---|---|---|---|
| 8.1 | [8.1-GPUI分支存档与Tauri工程底座](8.1-GPUI分支存档与Tauri工程底座/README.md) | 创建 `archive/gpui` 存档分支，剥离纯 Rust 内核对 GPUI 的零星依赖并立起纯 Rust 业务服务层，搭建 Tauri v2 + React/Vite 底座、前端 `Transport`/`HostBridge` 抽象与容器化多项目主壳 | `archive/gpui` 存档就绪，Workspace 双包与纯 Rust 服务层零 `tauri::` 耦合，容器化三主题主壳与多项目侧栏 125% DPI 真机截屏验收通过，101 项测试与 Clippy 零警告全绿 | ✅ 收官 |
| 8.2 | [8.2-移植agy-git可视化Git工作台](8.2-移植agy-git可视化Git工作台/README.md) | 封装现有纯 Rust Git 引擎为 Tauri 命令，移植 `agy-git` 的本地变更、双模式词级 Diff、多车道提交分支图、分支/Stash 与 Merge Chain 弹窗 | 纯 Rust `src/service/git.rs` 与 20 条 Tauri 薄命令零耦合落地；`.pane-git` 作用域隔离移植四态变更树、Unified/Split 词级 Diff、8 色多车道分支图、分支/Worktree/Stash、单仓/全仓同步与 Merge Chain，103 项测试全绿且双视角高 DPI 真机截屏验收通过 | ✅ 收官 |
| 8.3 | [8.3-移植agy-steps开发步骤看板](8.3-移植agy-steps开发步骤看板/README.md) | 封装严格单路径 `.agents/steps` 引擎为 Tauri 命令，移植 `agy-steps` 的路线图看板、步骤分段详情、待修复/外置拓展、分类文档库与阅读器并自举验收 | 纯 Rust `src/service/steps.rs` 与 4 条 Tauri 薄命令零耦合落地；`.pane-steps` 作用域隔离移植路线图、步骤分段详情、`marked`+`highlight.js` 阅读器、搜索、待修复、外置拓展与三视角笔记库，107 项测试与双主题自举截图验收全绿 | ✅ 收官 |
| 8.4 | [8.4-移植agy-files文件管理与三大专题联动](8.4-移植agy-files文件管理与三大专题联动/README.md) | 移植 `agy-files` 的目录树、多标签富预览编辑与全文搜索，打通统一导航栈、三专题 6 向双向跳转、左右分屏对照、全局项目总览与命令面板 | 纯 Rust `files.rs`/`navigation.rs` 与 16 条 Tauri 薄命令零耦合落地；`.pane-files` 隔离移植树/富预览编辑/搜索，打通 6 向双向跳转、可拖拽左右分屏、全部项目总览与命令面板/跨专题检索，112 项测试与双视角真机截图验收全绿 | ✅ 收官 |
| 8.5 | [8.5-接入AI协同技能中心与Tauri发布终验](8.5-接入AI协同技能中心与Tauri发布终验/README.md) | 按宿主可裁剪边界接入大模型设置、`.agents/skills` 技能中心、步骤/Git 一键 AI 工作流与右侧上下文 AI 抽屉，收口双档快捷键、架构解耦体检、文档更新与 Tauri Release 终验 | 尚未开工 | ⬜ 待开工 |

## 详细材料

- [施工计划：Tauri界面重构与插件UI融合](施工计划：Tauri界面重构与插件UI融合.md)
- [8.1 GPUI分支存档与Tauri工程底座](8.1-GPUI分支存档与Tauri工程底座/README.md)
- [8.2 移植agy-git可视化Git工作台](8.2-移植agy-git可视化Git工作台/README.md)
- [8.3 移植agy-steps开发步骤看板](8.3-移植agy-steps开发步骤看板/README.md)
- [8.4 移植agy-files文件管理与三大专题联动](8.4-移植agy-files文件管理与三大专题联动/README.md)
- [8.5 接入AI协同技能中心与Tauri发布终验](8.5-接入AI协同技能中心与Tauri发布终验/README.md)
