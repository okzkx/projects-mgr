---
schema: agy-steps/v1
kind: segment
id: "16.1"
step: 16
title: 无边框自定义集成标题栏实现与Tauri偏好沉淀
status: completed
status_label: 收官
summary: 关闭桌面端 Windows 原生白色标题栏，将拖拽区与最小化/最大化还原/关闭按钮无缝整合进 TopBar 并完成双宿构建与真机审图终验，同时将该样式与权限避坑偏好沉淀到用户级 .agents Tauri 开发规范
plan_doc: ../施工计划：无边框自定义集成标题栏与Tauri桌面规范沉淀.md
---

# 16.1 无边框自定义集成标题栏实现与 Tauri 偏好沉淀

> 状态：**✅ 收官（2026-12-23）** ｜ 上级：[步骤 16：无边框自定义集成标题栏与Tauri桌面规范沉淀](../README.md)

## 计划

把 `projects-mgr` 桌面端改造成与 Antigravity 同款的无边框自定义集成标题栏，彻底消除顶部原生白边、释放垂直空间，保持 AGY 插件视图零侵入，并将该桌面审美与权限模板沉淀进用户级 `~/.agents` 的 Tauri 开发偏好中。

### 打算怎么做

1. 修改 `src-tauri/tauri.conf.json` 关闭原生标题栏（`"decorations": false`）并显式保留 `"shadow": true`，在 `src-tauri/capabilities/default.json` 补齐 `allow-start-dragging`、`allow-minimize`、`allow-toggle-maximize`，并在 `HostBridge` / `TauriHostBridge` 收口窗口最小化、最大化切换、关闭和最大化状态监听。
2. 在 `TopBar` 桌面模式启用 `data-tauri-drag-region="deep"`（下拉菜单与按钮精准防误拖），最右侧贴边接入极简 `— □/❐ ×` 窗口控制按钮并随窗口最大化状态切换图标，顺手收紧 130% 缩放与窄屏断点布局，确保 AGY 插件端零显示变化。
3. 跑通静态检查、多宿主解耦审计、Clippy、全仓单元测试与双宿增量 Release 构建，实跑编译出的 `projects-mgr.exe` 完成多视角截屏审图（常规暖纸、最大化、深色）与 `WM_CLOSE` 点 `X` 退出实测。
4. 将无边框自定义集成标题栏默认偏好、权限清单与 `data-tauri-drag-region="deep"` 防坑模板同步沉淀进用户级 `~/.agents` 的 Tauri 规则与技能参考。

### 明确不碰什么

- 不改动纯 Rust 核心业务引擎与跨宿主共享缓存逻辑，不引入第三方原生窗口钩子库。
- 不破坏多宿主解耦红线（除 `tauriTransport.ts` / `tauriHostBridge.ts` 外零裸引 `@tauri-apps/`）与 `.pm-root` CSS 命名空间。
- 不把真机验收截图或 `target/`、`dist/` 构建产物提交进 Git；不推送用户级 `~/.agents` 仓库。

## 结果

已全面落地桌面端无边框自定义集成标题栏并完成双宿回归、三视角真机审图、`WM_CLOSE` 退出实测以及用户级 `~/.agents` Tauri 开发规范沉淀：

1. **无边框窗口配置、权限与宿主桥接（`16.1.1`，`e958e4b`）**：将 `src-tauri/tauri.conf.json` 主窗口设为 `"decorations": false` 并显式保留 `"shadow": true`，彻底消除 Windows 原生白色标题栏；在 `src-tauri/capabilities/default.json` 补齐 `core:window:allow-start-dragging`、`allow-minimize`、`allow-toggle-maximize`；在 `ui/src/host/types.ts` 与 `ui/src/host/tauriHostBridge.ts` 集中实现窗口控制与基于 `onResized` + `disposed` 标记的最大化状态订阅，AGY 宿主保持 `canControlWindow = false` 零侵入。
2. **顶栏集成拖拽区、三键与高缩放防挤压（`16.1.2`、`16.1.3`，`f9ce8f1`、`1e200e6`）**：在 `Icons.tsx` 新增 4 枚细线窗口控制图标；在 `TopBar.tsx` 与 `ProjectsMgrWorkbench.tsx` 桌面端启用 `data-tauri-drag-region="deep"`（专题条、缩放菜单、主题开关与三键区加 `"false"` 防误拖），最右侧贴边排布 `—`、`□`/`❐`（自动随最大化态切换）、`×`；按实机审图反馈在 `shell.css`（严格收口 `.pm-root`）补充 `<=1640px` 隐藏重复品牌名与 `<=1460px` 收起次要状态胶囊，保证 `1320px` 常规窗与 `130%` 最大化窗均完整显示项目名并留出充裕拖拽空白区。
3. **全仓回归与真机闭环验收（`16.1.3`，`1e200e6`）**：同步更新 `tests/m4_steps_parser_tests.rs` 至 `16 步 / 45 段 / 132 小步`；`npm run typecheck`、多宿主解耦与 `.pm-root` 作用域审计 0 违规、`cargo clippy` 0 警告、`cargo test --workspace` 146/146 全绿；`npm run build:release` 产出 `projects-mgr.exe`（20.52 MiB）、`dist/agy-app.html`（1.17 MiB，无桌面窗口按钮）与 `projects-mgr-mcp.exe`（6.54 MiB）；真机实跑暖纸常规（`1320×820`）、`130%` 最大化（`2578×1408`，自动切换 `❐` 且不遮挡任务栏）与深色常规三视角截图目视复核零白边无裁切，三轮 `WM_CLOSE` 均 3 秒内 `ExitCode=0` 退出。
4. **用户级 `.agents` Tauri 偏好沉淀（`16.1.4`，`~/.agents` `f4914ee`）**：同步更新 `~/.agents/rules/tauri-desktop-standards.md`、`skills/tauri/SKILL.md`、`references/ui-style-and-ux.md` 与 `references/architecture-and-pitfalls.md` 并已在 `~/.agents` 本地提交留痕（未推送）。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
|---|---|---|---|
| 16.1.1 | 关闭 Tauri 主窗口原生装饰并显式保留阴影，补齐拖拽与窗口控制 `capabilities` 权限，扩展 `HostBridge` / `TauriHostBridge` 窗口控制与最大化状态监听 | 已完成；关闭原生白边并补齐三项窗口控制权限与桌面宿主桥接，`tsc` 与 `cargo check` 全绿 | `e958e4b` |
| 16.1.2 | 在 `TopBar` 集成 `data-tauri-drag-region="deep"` 拖拽区、最大化状态感知与贴边 `— □/❐ ×` 按钮，优化 130% 缩放与窄屏排版并保持 AGY 零侵入 | 已完成；接入 4 枚细线窗口图标、防误拖标记与贴边三键，双宿前端构建与解耦/CSS 作用域 0 违规 | `f9ce8f1` |
| 16.1.3 | 执行全仓回归、解耦审计、双宿增量 Release 构建，完成无边框常规/最大化/深色真机截屏审图与 `WM_CLOSE` 关闭实测 | 已完成；精修 `<=1640px`/`<=1460px` 顶栏左侧防挤压留白并更新自举测试，146 项测试全绿、三视角真机审图零白边且 `WM_CLOSE` 全 `ExitCode=0` | `1e200e6` |
| 16.1.4 | 将无边框自定义集成标题栏默认偏好、权限清单与防坑模板同步沉淀进用户级 `~/.agents` Tauri 规则与技能参考 | 已完成；更新 `~/.agents` 4 份 Tauri 规则与技能参考并本地提交留痕（未推送） | `~/.agents` `f4914ee` |

## 详细材料

- [施工计划：无边框自定义集成标题栏与Tauri桌面规范沉淀](../施工计划：无边框自定义集成标题栏与Tauri桌面规范沉淀.md)
- [步骤 16 README](../README.md)
