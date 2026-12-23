---
schema: agy-steps/v1
kind: step
id: 16
title: 无边框自定义集成标题栏与Tauri桌面规范沉淀
milestone: M16
status: completed
status_label: 全段收官
summary: 去掉 Windows 原生白色标题栏，采用无边框自定义集成标题栏方案将窗口拖拽区与最小化/最大化还原/关闭按钮自然融入顶部栏，同步兼顾 130% 缩放与窄屏排版、零侵入 AGY 插件，并将该默认样式与避坑规范沉淀进用户级 .agents Tauri 开发偏好
updated_at: "2026-12-23"
docs:
  plans:
    - title: 施工计划：无边框自定义集成标题栏与Tauri桌面规范沉淀
      path: 施工计划：无边框自定义集成标题栏与Tauri桌面规范沉淀.md
---

# 步骤 16：无边框自定义集成标题栏与 Tauri 桌面规范沉淀

> 状态：**✅ 全段收官（2026-12-23）** ｜ 对应[执行路线图](../学习目标实现步骤.md)

去掉桌面端顶部与暖纸/深色/羊皮纸画布格格不入的 Windows 原生白色标题栏，把窗口拖拽、双击最大化还原和 `— □/❐ ×` 窗口按钮无缝融合进应用第一行顶栏（对齐 Antigravity / VS Code 的全屏一体化观感），同时保持 AGY 插件模式零变化，并把「桌面端默认采用无边框自定义集成标题栏」这一偏好和关键权限/避坑经验沉淀到用户级 `~/.agents` 的 Tauri 开发规范与技能参考中；本步骤不改纯 Rust 业务引擎，也不引入额外原生第三方窗口插件。

## 计划

### 为什么要做这一步

1. **顶部原生白边割裂视觉、浪费垂直空间**：当前 `src-tauri/tauri.conf.json` 开启了系统原生标题栏（`"decorations": true`），Windows 浅色主题下默认渲染成纯白色条，压在暖米色/深色/羊皮纸主题的 `TopBar` 上方，既出现突兀“白边”，又白白多占一行高度。
2. **现代桌面工作台默认期待一体化顶栏**：借助 Tauri 2.13 / `tao` 0.38 在 Windows 11 上已原生完善的无边框阴影、最大化不遮挡任务栏和四边拖拽调尺寸能力，只需要关闭原生标题栏并在现有 `TopBar` 空白处加上拖拽区、最右侧补齐 `— □/❐ ×` 按钮，就能以极低复杂度获得干净一体、贴边不留白的桌面体验。
3. **跨项目复用这套审美与避坑偏好**：用户希望以后所有新建或改版的 Tauri 桌面应用都默认直接采用无边框自定义集成标题栏，不再反复出现顶部白边或漏配 `allow-start-dragging` 等权限坑，因此需要同步更新用户级 `~/.agents` 的 Tauri 规则与技能参考。

### 总体打算怎么干

1. **无边框自定义集成标题栏实现与 Tauri 偏好沉淀（`16.1`）**：
   - `16.1.1`：关闭主窗口原生装饰并显式保留窗口阴影（`src-tauri/tauri.conf.json`），补齐 `capabilities/default.json` 窗口拖拽/最小化/最大化切换权限，扩展前端 `HostBridge` 窗口控制与最大化状态订阅（严格收口在 `tauriHostBridge.ts`，AGY 宿主保持静默关闭）。
   - `16.1.2`：在 `TopBar` 桌面端启用 `data-tauri-drag-region="deep"` 整栏拖拽与双击最大化（下拉菜单与按钮精准防误拖），最右侧贴边接入 Windows 风格 `—`、`□`/`❐`（自动随最大化态切换）、`×` 按钮，微调 `130%` 缩放与窄屏断点下的间距与换行顺位，确保窗口按钮始终稳稳钉在第一行右上角且 AGY 插件零变化。
   - `16.1.3`：运行多宿主解耦审计、`tsc`、`cargo clippy`、`cargo test` 与双宿增量 Release 构建，实跑编译后的 `projects-mgr.exe` 完成常规态/最大化态/深色态截屏审图（确认顶部零白边、三按钮与按钮排布不拥挤）与 `WM_CLOSE` 点 `X` 3 秒内 `ExitCode=0` 实测，核验 `dist/agy-app.html` 体积与零额外窗口按钮。
   - `16.1.4`：将「默认采用无边框自定义集成标题栏」视觉基线、`capabilities` 必配权限、`data-tauri-drag-region="deep"` 模板与踩坑记录同步沉淀至用户级 `~/.agents/rules/tauri-desktop-standards.md`、`skills/tauri/SKILL.md` 及两份参考文档。

### 明确不碰什么（红线）

- 不改纯 Rust 核心业务引擎接口与跨宿主共享缓存逻辑，严禁在纯 Rust `src/` 中引入 `tauri::*` 依赖。
- 严禁在 `tauriHostBridge.ts` 和 `tauriTransport.ts` 以外的任何前端文件裸引 `@tauri-apps/`；严禁把桌面端窗口控制按钮或拖拽属性泄露到 AGY MCP App 插件视图。
- 不为了花哨特效引入重型第三方原生窗口钩子库，优先复用 Tauri 2.13 / `tao` 0.38 内置 Windows 无边框阴影、圆角与防遮挡任务栏机制。
- 严禁将真机验收临时截图或编译产物（`target/`、`dist/`）提交进 Git。

## 结果

已全段收官（`16.1`，共 1 段 4 小步，2026-12-23，合入 `08c0734`）：

1. **桌面无边框自定义集成标题栏落地**：主窗口关闭系统原生白色标题栏并显式保留窗口阴影（`decorations: false` + `shadow: true`），补齐 `allow-start-dragging`、`allow-minimize`、`allow-toggle-maximize` 权限并在 `TauriHostBridge` 集中封装窗口控制与最大化状态订阅；桌面端 `TopBar` 启用 `data-tauri-drag-region="deep"`（交互控件组与下拉菜单加 `"false"` 防误拖），最右侧贴边排布 `— □/❐ ×` 细线窗口按钮并自动同步最大化还原图标，按 `<=1640px`/`<=1460px`/`<=1080px` 精修左侧防挤压与拖拽留白；AGY 插件模式保持零窗口按钮零侵入。
2. **双宿构建与真机终验全绿**：`npm run typecheck`、多宿主解耦与 `.pm-root` 作用域审计 0 违规、`cargo clippy` 0 警告、`cargo test --workspace` 146/146 全绿；`npm run build:release` 产出 `projects-mgr.exe`（20.52 MiB）、`dist/agy-app.html`（1.17 MiB）与 `projects-mgr-mcp.exe`（6.54 MiB）；实跑 `projects-mgr.exe` 暖纸常规、`130%` 最大化与深色三视角截图目视复核顶部零白边、排版无裁切，三轮 `WM_CLOSE` 均在 3 秒内 `ExitCode=0` 退出。
3. **用户级 `.agents` Tauri 开发偏好同步沉淀**：已将无边框自定义集成标题栏默认规范、`capabilities` 必配权限与防坑模板写入 `~/.agents` 四份 Tauri 规则与技能参考并本地提交留痕（`f4914ee`，未推送）。

## 施工顺序

| 段 | 文件夹 | 计划做什么 | 实际结果 | 状态 |
|---|---|---|---|---|
| 16.1 | [16.1-无边框自定义集成标题栏实现与Tauri偏好沉淀](16.1-无边框自定义集成标题栏实现与Tauri偏好沉淀/README.md) | 关闭系统原生白色标题栏，将拖拽区与最小化/最大化还原/关闭控件无缝整合到桌面端 `TopBar` 并完成双宿真机验收，同步将该样式与权限避坑规范沉淀进用户级 `~/.agents` Tauri 开发偏好 | 已落地无边框自定义集成标题栏与三键拖拽，146 项测试全绿，暖纸/`130%` 最大化/深色三视角审图零白边且 `WM_CLOSE` 全 `ExitCode=0`，已同步沉淀至 `~/.agents`（`f4914ee`） | ✅ 收官 |

## 详细材料

- [施工计划：无边框自定义集成标题栏与Tauri桌面规范沉淀](施工计划：无边框自定义集成标题栏与Tauri桌面规范沉淀.md)
- [16.1 无边框自定义集成标题栏实现与Tauri偏好沉淀](16.1-无边框自定义集成标题栏实现与Tauri偏好沉淀/README.md)
