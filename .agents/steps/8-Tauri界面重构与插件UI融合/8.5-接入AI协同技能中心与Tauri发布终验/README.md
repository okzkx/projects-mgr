---
schema: agy-steps/v1
kind: segment
id: "8.5"
step: 8
title: 接入AI协同技能中心与Tauri发布终验
status: planned
status_label: 待开工
summary: 接入现有纯 Rust 大模型 CLI/API 调度器、两层 .agents/skills 技能中心与右侧上下文 AI 对话抽屉，收口快捷键速查、多主题精修、文档更新与 Windows Tauri Release 全流程终验
---

# 8.5 接入AI协同技能中心与Tauri发布终验

> 状态：**⬜ 待开工**（2026-12-21 已立案）｜ 上级：[步骤 8：Tauri界面重构与插件UI融合](../README.md)

## 计划

把现有纯 Rust 的大模型 CLI/API 安全调度引擎、两层 `.agents/skills` 技能管理中心以及右侧上下文 AI 对话抽屉完整接入 Tauri 桌面界面，再集中打磨全局快捷键速查、三套主题高 DPI 细节、文档同步与 Windows Tauri Release 打包终验，完成 `main` 分支从 GPUI 到 Tauri 的平稳交接；本段不引入外置拓展清单中的长期需求。

- **打算怎么做**：
  - 将 `src/ai/` 与 `src/skills/` 先收口到纯 Rust 服务层再薄转发为 Tauri 命令与流式输出事件，并按 `HostBridge.aiMode` 可选能力边界挂接前端面板（桌面版提供完整内置 AI，未来嵌进 AGY/DSH 时可直接裁剪 Key 设置与聊天框并转交宿主对话）：落地多 Profile 供应方配置与探活弹窗（保持 Windows DPAPI 零明文加密存 Key）、两层 `.agents/skills` 四态体检/逐行 Diff 预览/自动备份回滚中心，以及开发步骤与 Git 的一键 AI 流式工作流抽屉。
  - 在主壳右侧落地可折叠上下文 AI 对话抽屉（`Ctrl+J`），在三专题接入一键「+ AI」上下文胶囊并在 AI 回复中生成已校验的可点击源码路径/提交哈希/步骤号反向直达芯片。
  - 统一清理 WebView 快捷键冲突并区分「桌面全量 / 嵌入宿主避让」双档位、落地 `Ctrl+/` 速查表弹窗，精修三套主题高 DPI 视觉一致性，执行多宿主架构解耦体检（纯 Rust 服务层零 `tauri::` 耦合、前端业务组件零裸引 `@tauri-apps/api`），同步更新 `README.md` 与 `AGENTS.md`，跑通全仓 Rust 与前端自动化检查及 Tauri Windows Release 无黑框打包与真机自举终验。
- **明确不碰什么**：绝不未经用户点击触发收费 API 或自动 `git push`，绝不把 API Key 写入任何项目仓库，不引入自动更新器、遥测统计或外置拓展 `#1`～`#6`。

## 结果

尚未开工（2026-12-21 已立案）。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
|---|---|---|---|
| 8.5.1 | 封装 `src/ai/` 与 `src/skills/` 为 Tauri 命令及流式事件，落地大模型多供应方设置面板、两层 `.agents/skills` 技能管理中心以及步骤/Git 一键 AI 流式工作流抽屉 | 尚未开工 | 待施工 |
| 8.5.2 | 落地右侧可折叠上下文 AI 对话抽屉（`Ctrl+J`，按项目隔离持久化）、三专题「+ AI」上下文胶囊与 AI 回复内源码/提交/步骤号反向直达芯片 | 尚未开工 | 待施工 |
| 8.5.3 | 落地双档无冲突全局快捷键与 `Ctrl+/` 速查表、多主题高 DPI 精修、多宿主架构解耦体检与文档同步，完成全仓测试零警告与 Windows Tauri Release 真机自举全流程终验 | 尚未开工 | 待施工 |

## 详细材料

- [施工计划：接入AI协同技能中心与Tauri发布终验](施工计划：接入AI协同技能中心与Tauri发布终验.md)
- [步骤 8 总纲施工计划](../施工计划：Tauri界面重构与插件UI融合.md)
