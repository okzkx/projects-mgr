---
schema: agy-steps/v1
kind: segment
id: "18.2"
step: 18
title: Tauri三大主题对齐与原生规范补齐
status: completed
status_label: 收官
summary: 对照 /tauri 规范将旧 warm_beige 无损升迁为清爽浅白模式 clean_white，根治 MCP 嵌入顶栏侧栏漂白，补齐首帧防白闪、Windows NSIS 中文 both 打包配置、未保存文件关窗防误关、滚动容器防压扁与设置页 Switch 滑块
plan_doc: ../施工计划：仓库克隆支持与Tauri交互规范全面对齐.md
---

# 18.2 Tauri 三大主题对齐与原生规范补齐

> 状态：**✅ 收官（2026-12-31）** ｜ 上级：[步骤 18：仓库克隆支持与 Tauri 交互规范全面对齐](../README.md)

## 计划

逐项落实对照 `/tauri` 规则自查出的三主题色板升级、MCP 防漂白红线、首帧防白闪、Windows NSIS 安装包默认偏好、未保存改动关窗防误关、纵向 Flex 滚动防压扁以及设置页 Switch 控件统一，为 `18.3` 的全链路丝滑交互动效打好视觉与宿主底座。

### 打算怎么做

1. 在 `src/model/theme.rs`、`ui/src/types/workspace.ts`、`ui/src/styles/theme.css`、`SettingsModal.tsx`、`StatusBar.tsx` 将旧 `warm_beige` 无损升迁为「浅白模式（`clean_white`）」（保留 `#[serde(alias = "warm_beige")]` 与前端 `normalizeThemeId` 兼容旧 `ui_state.json`），补齐 6 级浅白表面、选中态纯白微透蓝与 WCAG 2.1 对比度测试。
2. 将 `light` / `dark` 下 `--bg-topbar` 与 `--bg-rail` 改为 `color-mix` 由 `--bg-canvas`/`--bg-elevated` 动态派生，彻底取消裸绑 `--color-background-secondary`；在 `ui/index.html`、`ui/src/desktop-host.css` 与 `ProjectsMgrWorkbench.tsx` 补齐 `html[data-theme]` 首帧底色防白闪；在 `src-tauri/tauri.conf.json` 补齐 Windows NSIS `installMode: "both"` 与简体中文默认语言。
3. 将 `FilesPane` 未保存文件计数同步到工作台，在 `tauriHostBridge` 接入 `onCloseRequested`（配 `disposed` 清理守卫与 `force_close_window` 兜底，干净态秒退、脏态弹出应用内确认窗）；补齐所有纵向 Flex 滚动容器 `> * { flex-shrink: 0; }`；将设置中心「工作台与平台」布尔按钮升级为紧凑 Switch 滑块。

### 明确不碰什么

- 不改动用户已有 `ui_state.json` 中的其他布局偏好，绝不因删除 `warm_beige` 导致老配置加载失败。
- 干净态关闭窗口必须保持 `WM_CLOSE` 3 秒内无拦截秒退，绝不误拦正常退出。
- 不在本段铺开全站双态入退场与微动效改造（归 `18.3`）。

## 结果

已逐项落地 `/tauri` 三大主题升迁、MCP 防漂白、首帧防白闪、Windows NSIS 中文配置、未保存防误关、滚动防压扁与 Switch 控件，并通过全部解耦审计、Clippy 与核心单测：

1. **无损升迁浅白模式 `clean_white`（`18.2.1`，`b92a6bb`）**：在 `src/model/theme.rs` 与前端类型/样式中以 `clean_white` 替代旧 `warm_beige`（保留 `#[serde(alias = "warm_beige")]` 与 `normalizeThemeId` 向下兼容），补齐 6 级浅白表面与纯白微浮细节，更新设置中心可视化主题卡与状态栏显示名，三主题全项通过 WCAG 2.1 对比度单测。
2. **MCP 防漂白、首帧防白闪与 NSIS 中文配置（`18.2.2`，`43863d9`）**：将 `theme.css` 中 `light`/`dark` 的 `--bg-topbar` 与 `--bg-rail` 改为 `color-mix` 动态派生根治 SEP-1865 嵌入漂白；补齐 `ui/index.html`、`desktop-host.css` 与 `ProjectsMgrWorkbench.tsx` 的 `html[data-theme]` 三主题首帧底色防白闪；在 `src-tauri/tauri.conf.json` 配齐 Windows NSIS `installMode: "both"` 与 `["SimpChinese", "English"]`。
3. **未保存防误关、滚动防压扁与 Switch 滑块（`18.2.3`，`6331bd9`）**：`FilesPane` 实时上报未保存文件数，`tauriHostBridge` 接入 `onCloseRequested`（干净态秒退、脏态弹应用内确认窗配 `force_close_window` 兜底）；补齐 `shell.css`/`ai.css` 纵向 Flex 滚动容器 `> * { flex-shrink: 0; }`；设置中心三个布局开关升级为紧凑 Switch 滑块；解耦审计 0 违规、Clippy 0 警告、134 项核心单测与双宿构建全绿。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
|---|---|---|---|
| 18.2.1 | 将旧 `warm_beige` 无损升迁为清爽浅白模式 `clean_white`（前后端兼容别名、6 级表面与纯白微浮细节、设置页主题预览卡与 WCAG 对比度单测） | 已完成；三主题 WCAG 2.1 与历史 `warm_beige` 反序列化兼容单测全绿 | `b92a6bb` |
| 18.2.2 | 改用 `color-mix` 动态派生 `--bg-topbar`/`--bg-rail` 根治 MCP 嵌入漂白，补齐首帧底色防白闪与 `tauri.conf.json` Windows NSIS 中文 `both` 配置 | 已完成；防漂白派生、三主题首帧底色与 NSIS 中文 `both` 校验全绿 | `43863d9` |
| 18.2.3 | 接入未保存文件关窗防误关拦截（干净态秒退、脏态应用内确认）、补齐纵向 Flex 滚动容器 `flex-shrink: 0` 并将设置页布尔开关升级为紧凑 Switch 滑块 | 已完成；防误关、滚动防压扁与 Switch 滑块落地，解耦审计 0 违规且全测全绿 | `6331bd9` |

## 详细材料

- [施工计划：仓库克隆支持与Tauri交互规范全面对齐](../施工计划：仓库克隆支持与Tauri交互规范全面对齐.md)
- [步骤 18 README](../README.md)
