---
schema: agy-steps/v1
kind: segment
id: "15.3"
step: 15
title: 前端专题热保活秒开SWR与跨宿主终验
status: completed
status_label: 收官
summary: 改造前端切专题热保活与按项目轻量快照缓存，将三大专题升级为先秒显缓存再后台静默校准（SWR），新增共享缓存统计与一键清理入口，并完成桌面客户端与 AGY 插件跨宿主实机终验
plan_doc: ../施工计划：跨宿主共享缓存与专题切换秒开.md
---

# 15.3 前端专题热保活、秒开 SWR 与跨宿主终验

> 状态：**✅ 收官（2026-12-22）** ｜ 上级：[步骤 15：跨宿主共享缓存与专题切换秒开](../README.md)

## 计划

把 `15.1` 和 `15.2` 沉淀的跨宿主共享缓存能力完整转化为用户指尖可见的“零白屏秒开”体验：切换「开发步骤 / Git 管理 / 文件管理」不再销毁重建，切换项目先秒显缓存再后台静默刷新，同时在设置中提供极简透明的跨平台共享缓存管理，最后在 Tauri 桌面版和 AGY 插件两端完成实测对比与真机验收。

### 打算怎么做

1. 改造 `ui/src/ProjectsMgrWorkbench.tsx`，对当前项目的三大专题采用按需挂载 + 隐藏保活（保留树展开、选中项与滚动位置，隐藏时暂停不必要轮询），并建立轻量前端按项目 LRU 内存快照（如最近 8 个项目）消除项目间来回切换时的白屏闪烁。
2. 将 `StepsPane.tsx`、`GitPane.tsx`、`FilesPane.tsx` 升级为 Stale-While-Revalidate：有内存或跨宿主磁盘缓存时先直接渲染内容并在工具条展示轻柔刷新指示，后台静默校验指纹并在有新改动时平滑刷新；手点刷新穿透强刷并回写共享磁盘；`GitPane` 在步骤分支上复用已缓存步骤快照不再重复全量加载；同步补齐双端 `Transport` 适配。
3. 在 `SettingsSkillsModal.tsx` 补齐「跨平台共享缓存」状态与一键清理入口，执行多宿主解耦与 `.pm-root` 作用域审计、全仓静态检查与单元测试、一键增量 Release 构建，完成客户端 ↔ AGY 跨进程共享命中耗时对比、双主题真机审图与 `WM_CLOSE` `ExitCode=0` 终验。

### 明确不碰什么

- 不引入额外前端重型状态管理框架，保持简洁可控的 React 原生状态与内存上限。
- 严禁破坏前端多宿主解耦红线（除 `transport/` 与 `host/` 指定适配文件外零裸引平台 SDK）与 `.pm-root` CSS 隔离。
- 严禁将构建产物（`target/`、`dist/`）或真机验收临时截图提交进 Git。

## 结果

已全面落地前端专题热保活、按项目轻量 LRU 快照、三大专题先秒显后静默校准（SWR）以及设置页「共享缓存」独立页签，并完成双端 Release 构建与跨宿主真机终验：

1. **切专题零卸载零白屏**：新增 `ui/src/utils/topicSnapshotCache.ts`（最多保留最近 8 个项目的步骤/Git/文件轻量内存快照），改造 `ProjectsMgrWorkbench.tsx` 为按需挂载 + `.pm-topic-host` 隐藏保活，来回切换开发步骤/Git/文件保留树展开与选中状态，隐藏态暂停非必要刷新防空转。
2. **三大专题 SWR 秒开与强刷穿透**：补齐 `TauriTransport` / `McpAppTransport` 的 `getCacheStats` / `clearCache` 与 `cacheMode`/`forceRefresh` 协议；`StepsPane`、`GitPane`、`FilesPane` 切项目优先 0ms 呈现前端快照或 `prefer_cache` 毫秒直出跨宿主共享磁盘缓存，若 `cacheStale` 则后台静默校准；手点刷新穿透强刷并回写磁盘；`GitPane` 在步骤分支上直接复用已缓存步骤快照不再重复全量扫描。
3. **设置页跨平台共享缓存管理**：在 `SettingsSkillsModal.tsx` 顶栏新增「共享缓存」独立页签（桌面客户端与 AGY 插件共见），直观展示共享缓存位置、项目数、分片数与总占用体积，支持按当前项目或全部一键清理。
4. **验收结论与实测数据**：多宿主解耦审计 0 违规、`npm run typecheck` 零报错、`cargo clippy --workspace --all-targets -- -D warnings` 零警告、`cargo test --workspace` 145/145 全绿；`npm run build:release` 产出 `dist/agy-app.html`（1.17 MiB）、`projects-mgr-mcp.exe`（6.55 MiB）与 `projects-mgr.exe`（20.53 MiB）；Release 跨宿主实测：`steps` 冷采 **2379ms** → 跨进程共享磁盘热命中 **64ms**，独立 `--data_dir` 的 AGY MCP 跨宿主热命中 `pm_steps_load_workspace` **36ms**、`pm_git_load_bundle` **15ms**（对比冷采 **864ms**）；桌面 Release 三视角（开发步骤、Git 管理、共享缓存设置页签）真机截屏审图清晰达标且 `WM_CLOSE` 全部 `ExitCode=0`。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
|---|---|---|---|
| 15.3.1 | 改造 `ProjectsMgrWorkbench.tsx` 落地三大专题按需挂载隐藏保活与按项目轻量 LRU 前端快照缓存，切换零销毁零白屏 | 已完成；新增 `topicSnapshotCache.ts` 与 `.pm-topic-host` 隐藏保活容器并传递 `isActive` 激活态，`tsc` 全绿 | `3505b79` |
| 15.3.2 | 将 `StepsPane`/`GitPane`/`FilesPane` 升级为先秒显后静默校准（SWR）并补齐双宿 `Transport` 适配、手动强刷穿透与步骤快照复用 | 已完成；全量接入前端快照 + `prefer_cache` 秒显 + 后台校准、手点强刷与隐藏态防空转，双宿前端打包全绿 | `0e1b4f6` |
| 15.3.3 | 新增设置页「跨平台共享缓存」查看与一键清理入口，完成全仓回归、解耦审计、双宿增量构建及客户端↔AGY 跨宿主秒开与真机终验 | 已完成；新增设置页「共享缓存」独立页签，145 项测试全绿，Release 跨宿主热命中 15～36ms，三视角真机审图与 `WM_CLOSE` 全绿 | `2226dc6` |

## 详细材料

- [施工计划：跨宿主共享缓存与专题切换秒开](../施工计划：跨宿主共享缓存与专题切换秒开.md)
- [步骤 15 README](../README.md)
