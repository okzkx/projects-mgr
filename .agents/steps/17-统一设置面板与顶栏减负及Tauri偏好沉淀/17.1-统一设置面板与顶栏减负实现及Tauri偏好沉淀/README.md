---
schema: agy-steps/v1
kind: segment
id: "17.1"
step: 17
title: 统一设置面板与顶栏减负实现及Tauri偏好沉淀
status: completed
status_label: 收官
summary: 把主题切换、桌面原生缩放、平台与布局偏好、模型 API、.agents 技能中心和共享缓存集中收口到双栏设置面板，精简顶栏并将应用与 AGY 插件展示名由「项目管理」更名为「开发平台」，完成双宿真机验收并同步沉淀进用户级 .agents Tauri 开发规范
plan_doc: ../施工计划：统一设置面板与顶栏减负及Tauri偏好沉淀.md
---

# 17.1 统一设置面板与顶栏减负实现及 Tauri 偏好沉淀

> 状态：**✅ 收官（2026-12-24）** ｜ 上级：[步骤 17：统一设置面板、顶栏减负、应用更名开发平台与Tauri偏好沉淀](../README.md)

## 计划

用专门的双栏设置面板集中承载主题、桌面原生缩放、工作台与平台设置、模型与 API、`.agents` 技能中心和共享缓存，彻底清理顶栏上拥挤的配置控件并补齐 `Ctrl+,` 入口，将应用与插件展示名统一更名为「开发平台」，完成双宿构建与真机审图验收，同时把「配置项收进独立设置面板、不要全挤在顶栏」这一偏好同步更新到用户级 `~/.agents` 的 Tauri 开发规范中。

### 打算怎么做

1. 在纯 Rust 快捷键注册表补齐 `open_settings`（`Ctrl+,`），更新命令面板设置条目与 `--open-settings` 默认页签，并将应用与插件展示名由「项目管理」统一更名为「开发平台」（保持底层 `projects-mgr` ID 与工具名不变）。
2. 构建左侧分组导航 + 右侧卡片详情的统一设置面板，收纳外观与显示（可视化主题色板卡 + 原生缩放滑块/预设/重置）、工作台与平台（侧栏默认排序/展开/宽度、分屏与 AI 抽屉开关、宿主平台能力矩阵与数据目录/版本）、模型与 API、`.agents` 技能中心及共享缓存，严守双宿能力门控与 `.pm-root` 样式隔离。
3. 从 `TopBar` 移除内嵌的主题三段开关与缩放胶囊，保留干净的 `⚙ 设置` 入口与「开发平台」品牌显示，接通 `Ctrl+,` 与状态栏快捷直达，优化顶栏留白断点、更新自举步骤计数测试并跑通全仓测试、双宿增量 Release 构建与多视角真机审图及 `WM_CLOSE` 实测。
4. 将「独立设置面板收纳配置项 + 顶栏减负」的默认规范与踩坑模板沉淀进用户级 `~/.agents` 四份 Tauri 规则与技能参考并本地提交留痕。

### 明确不碰什么

- 不改纯 Rust 核心业务引擎与跨宿主共享缓存数据结构，不破坏多宿主解耦红线与 `.pm-root` CSS 隔离。
- 不删减 `Ctrl+=`/`-`/`0`/`Ctrl+滚轮` 快捷缩放与命令面板主题/缩放切换能力。
- 不将真机截图或构建产物（`target/`、`dist/`）提交进 Git，不推送用户级 `~/.agents` 仓库。

## 结果

已全面落地双栏统一设置面板、顶栏减负、应用更名「开发平台」以及用户级 `~/.agents` Tauri 开发偏好沉淀，并通过全仓回归、双宿构建与五视角真机审图及 `WM_CLOSE` 退出实测：

1. **快捷键真源、命令面板与应用更名「开发平台」（`17.1.1`，`9db3def`）**：在 `src/model/shortcuts.rs` 注册 `open_settings`（`Ctrl+,`），升级 `src/palette.rs` 统一设置面板条目并对齐 `src/cli.rs` `--open-settings` 默认页签为 `appearance`；将 `plugin.json`、`src/mcp/tools.rs`（`open_projects_mgr` 与 `aux_pane`/`global` 双入口标题）、`src/mcp/server.rs`、`src-tauri/tauri.conf.json`、`assets/app.rc`、`ui/index.html`、`ui/agy-app.html`、`skills/projects-mgr/SKILL.md` 及文档展示名统一更名为「开发平台」，底层 ID 与工具名零破坏；`cargo test --lib` 122 项与 `m9_mcp_server_tests` 3 项全绿。
2. **双栏统一设置面板落地（`17.1.2`，`a106793`）**：新增 `ui/src/components/SettingsModal.tsx` 与分区图标，左侧分类导航 + 右侧卡片详情（`<= 760px` 自动折成顶部横向导航兼容 AGY 窄栏），整合「外观与显示（3 套可视化缩略图主题卡 + 原生缩放滑块/9 档预设/一键重置）」「工作台与平台（侧栏默认排序、展开与宽度滑块、分屏与 AI 抽屉开关、版本/数据目录/快捷键入口与宿主能力矩阵）」「模型与 API」「`.agents` 技能中心」「共享缓存」五大分区，严格遵循双宿能力门控与 `.pm-root` 样式隔离。
3. **顶栏彻底减负与双宿五视角真机终验（`17.1.3`，`1c9c5b9`）**：从 `TopBar.tsx` 与 `shell.css` 彻底移除内嵌缩放胶囊和三段式主题切换器，收口为紧凑的 `⚙ 设置` 按钮并将品牌/窗体标题同步为「开发平台」，删除旧版 `SettingsSkillsModal.tsx`，接通 `Ctrl+,` 与状态栏主题/自定义缩放轻入口；更新 `tests/m4_steps_parser_tests.rs` 至 `17 步 / 46 段 / 136 小步`；`npm run typecheck`、解耦与 `.pm-root` 审计 0 违规、`cargo clippy` 0 警告、`cargo test --workspace` 146/146 全绿；`npm run build:release` 产出 `projects-mgr.exe`（20.53 MiB）、`projects-mgr-mcp.exe`（6.54 MiB）与 `dist/agy-app.html`（1.20 MiB）；`GetAllPlugins` 实时发现正常；实跑 `projects-mgr.exe` 完成暖纸常规、设置中心「外观与显示」、设置中心「工作台与平台」、`130%` 最大化与深色设置中心 5 视角 `PrintWindow` 目视审图，顶部零白边、顶栏留白充裕、设置面板层次清晰，5 轮 `WM_CLOSE` 均 3 秒内 `ExitCode=0` 退出。
4. **用户级 `.agents` Tauri 偏好沉淀（`17.1.4`，`~/.agents` `7dda98a`）**：同步更新 `~/.agents/rules/tauri-desktop-standards.md`、`skills/tauri/SKILL.md`、`references/ui-style-and-ux.md` 与 `references/architecture-and-pitfalls.md`，确立「配置项统一收口至独立双栏设置面板、顶栏严禁堆砌主题/缩放等配置控件」为默认规范，已在 `~/.agents` 本地提交留痕（未推送）。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
|---|---|---|---|
| 17.1.1 | 在纯 Rust 快捷键真源补齐 `Ctrl+,` 打开设置面板、升级命令面板设置条目与 `--open-settings` 默认页签，并将应用与插件展示名由「项目管理」统一更名为「开发平台」（保留底层 `projects-mgr` ID 不变） | 已完成；补齐 `Ctrl+,` 与命令面板入口，全仓展示名与 MCP 双入口统一更名为「开发平台」，122 项核心单测与 3 项 MCP 测试全绿 | `9db3def` |
| 17.1.2 | 打造双栏统一设置面板，集中收纳外观主题色板卡、桌面原生缩放、工作台与平台偏好及宿主能力信息，整合模型 API、技能中心与共享缓存 | 已完成；落地 `SettingsModal.tsx` 五大分区与可视化主题卡/缩放面板，`.pm-root` 作用域审计 0 违规且 `tsc` 全绿 | `a106793` |
| 17.1.3 | 移除顶栏主题开关与缩放胶囊并精简为齿轮设置入口，顶栏品牌与窗体标题统一显示「开发平台」，接通 `Ctrl+,` 与状态栏直达，完成全仓回归、双宿增量构建与多视角真机审图及 `WM_CLOSE` 终验 | 已完成；顶栏彻底减负并删除旧设置弹窗，146/146 测试与 Clippy 零警告，5 视角真机审图零缺陷且 5 轮 `WM_CLOSE` 全 `ExitCode=0` | `1c9c5b9` |
| 17.1.4 | 将“配置项统一收进设置面板、顶栏减负”偏好与规范同步更新到用户级 `~/.agents` 四份 Tauri 规则与技能参考并本地留痕 | 已完成；更新 `~/.agents` 4 份 Tauri 规范与技能参考并在本地提交留痕（未推送） | `~/.agents` `7dda98a` |

## 详细材料

- [施工计划：统一设置面板与顶栏减负及Tauri偏好沉淀](../施工计划：统一设置面板与顶栏减负及Tauri偏好沉淀.md)
- [步骤 17 README](../README.md)
