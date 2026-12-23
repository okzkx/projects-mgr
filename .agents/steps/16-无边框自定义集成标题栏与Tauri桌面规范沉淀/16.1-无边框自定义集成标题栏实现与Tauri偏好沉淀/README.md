---
schema: agy-steps/v1
kind: segment
id: "16.1"
step: 16
title: 无边框自定义集成标题栏实现与Tauri偏好沉淀
status: planned
status_label: 待开工
summary: 关闭桌面端 Windows 原生白色标题栏，将拖拽区与最小化/最大化还原/关闭按钮无缝整合进 TopBar 并完成双宿构建与真机审图终验，同时将该样式与权限避坑偏好沉淀到用户级 .agents Tauri 开发规范
plan_doc: ../施工计划：无边框自定义集成标题栏与Tauri桌面规范沉淀.md
---

# 16.1 无边框自定义集成标题栏实现与 Tauri 偏好沉淀

> 状态：**⬜ 待开工**（2026-12-23 已立案）｜ 上级：[步骤 16：无边框自定义集成标题栏与Tauri桌面规范沉淀](../README.md)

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

尚未开工（2026-12-23 已立案）。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
|---|---|---|---|
| 16.1.1 | 关闭 Tauri 主窗口原生装饰并显式保留阴影，补齐拖拽与窗口控制 `capabilities` 权限，扩展 `HostBridge` / `TauriHostBridge` 窗口控制与最大化状态监听 | 尚未开工 | — |
| 16.1.2 | 在 `TopBar` 集成 `data-tauri-drag-region="deep"` 拖拽区、最大化状态感知与贴边 `— □/❐ ×` 按钮，优化 130% 缩放与窄屏排版并保持 AGY 零侵入 | 尚未开工 | — |
| 16.1.3 | 执行全仓回归、解耦审计、双宿增量 Release 构建，完成无边框常规/最大化/深色真机截屏审图与 `WM_CLOSE` 关闭实测 | 尚未开工 | — |
| 16.1.4 | 将无边框自定义集成标题栏默认偏好、权限清单与防坑模板同步沉淀进用户级 `~/.agents` Tauri 规则与技能参考 | 尚未开工 | — |

## 详细材料

- [施工计划：无边框自定义集成标题栏与Tauri桌面规范沉淀](../施工计划：无边框自定义集成标题栏与Tauri桌面规范沉淀.md)
- [步骤 16 README](../README.md)
