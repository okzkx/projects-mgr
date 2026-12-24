# 开发平台（projects-mgr）— 本地多项目开发平台桌面工作台

> 基于 **Rust 2024 + Tauri v2 + React / Vite** 打造的 Windows 本地多项目开发平台桌面工作台，支持**暖纸浅色**、**深色**与温润护眼的**米黄羊皮纸**三套主题一键无闪烁切换。早期的 GPUI 版本已完整归档在本地 `archive/gpui` 分支备查。

`projects-mgr` 采用「**纯 Rust 业务核心 + 薄宿主壳 + 多宿主解耦 React UI**」架构，将多项目全局监控与「**开发步骤**（严格只认 `.agents/steps`）」「**Git 管理**」「**文件管理与预览**」三大专题有机打通，同时接入安全可控的大模型 CLI / HTTP API 调度中心、两层 `.agents/skills` 技能管理中心以及右侧上下文 AI 对话抽屉。

---

## 架构与多宿主解耦边界

- **纯 Rust 业务核心（根 crate `src/`）**：完整承载项目监控、Git、开发步骤解析、文件预览检索、导航栈、AI 引擎与 `.agents/skills` 管理，对外通过 `src/service/` 暴露纯 JSON 契约，**零 `tauri::` / GPUI 耦合**，可同时供独立桌面壳与外部宿主（如 AGY MCP App）100% 复用。
- **薄桌面壳（`src-tauri/`）**：仅负责原生窗口恢复、系统目录对话框、事件转发（`pm://project-updated` / `pm://ai-stream`）与薄命令映射。
- **多宿主解耦前端（`ui/src/`）**：
  - 所有后端调用统一经由 `ProjectsMgrTransport` 接口：桌面端仅 `ui/src/transport/tauriTransport.ts` 允许导入 `@tauri-apps/api`，AGY 插件端仅 `ui/src/transport/mcpAppTransport.ts` 通过 `app.callServerTool` 转发至纯 Rust 无头 stdio MCP Server。
  - 宿主能力差异（目录选择器、窗口标题、主题变量接管、AI 模式 `builtin` / `host_session` / `disabled`、快捷键档位 `desktop_full` / `embedded_safe`、侧栏打开源码文件）统一收口在 `HostBridge`（桌面端 `tauriHostBridge.ts`、AGY 插件端 `agyHostBridge.ts`）。
  - 所有组件样式严格挂载在 `.pm-root` 命名空间下，页面级复位独立存于 `ui/src/desktop-host.css`，不污染外部宿主页面。
- **纯 Rust 无头 MCP Server（`src/mcp/` + `src/bin/projects-mgr-mcp.rs`）**：直接 1:1 复用 `src/service/` 全部 66 项纯 Rust 业务服务方法，经标准 SEP-1865 stdio JSON-RPC 2.0 协议为 Antigravity 提供 `ui://projects-mgr/app.html` 界面资源与 `open_projects_mgr` 侧栏（`aux_pane`）/ 全页（`global`）双入口，严禁暴露任何明文 API Key 或 DPAPI 密钥工具。

---

## 核心能力一览

### 1. 多项目全局监控与总览指挥台
- 支持单目录添加、父目录两层批量扫描，以及一键从旧版 `agy-projects` / `agy-steps` 插件导入项目清单。
- 左侧项目栏支持按名称/分支/路径搜索、6 态筛选（全部 / 进行中 / 有变更 / 待同步 / 有修复 / 有步骤）、4 维排序与置顶。
- 「全部项目总览」（`Ctrl+0`）一屏汇聚所有项目的 Git 脏文件、分支超前/落后与开发步骤进度，支持全量 Fetch 与一键跳转任意专题。
- 内置受控并发探测与防抖文件监听（活跃监听上限 `16` 个并按 LRU 自动置顶保活当前项目），同时监控 20+ 项目不卡顿。

### 2. 开发步骤专题与严格单路径引擎
- **严格单路径约定**：运行时**只识别 `<项目根>/.agents/steps`**（遵循 `schema: agy-steps/v1`），绝不回退扫描历史路径；无 `.agents/steps` 的项目会给出清晰单路径空态页并支持一键触发 `/step-init`。
- 完整呈现路线图总体进度条、暖琥珀「下一步推进」聚焦卡、已收官步骤折叠收纳、大步骤/分段「计划 vs 结果」对照、`N.M.K` 小步任务表、待修复清单、外置拓展需求与三视角项目笔记库。
- 内置 Markdown 阅读器与本地图片加载，保存文档后通过目录指纹防抖静默刷新且保留当前展开状态。

### 3. Git 管理可视化工作台
- 原生 Git 执行层（强制 UTF-8、防锁冲突），支持四态本地变更树（冲突 / 已暂存 / 未暂存 / 未跟踪）、单文件与批量暂存/撤暂存/安全放弃、中文提交与 Amend 修正。
- 内置 Unified 与 Split 双模式词级高亮 Diff 阅读器。
- 支持分页加载的 8 色多车道提交历史分支图（10,000 笔提交亚秒级排布）、分支与 Worktree 切换/新建/安全删除、Stash 暂存栈、单仓与全局一键 Fetch/Push，以及交互式 **Merge Chain** 灯笼合并（含按指定截止提交部分合入）。

### 4. 文件管理、多格式预览与在线编辑
- 懒加载安全目录树（防路径越界、显示 Git 状态角标与祖先冒泡圆点）、新建/重命名/资源管理器定位。
- 主区多标签支持 25+ 语言语法高亮、大文件/二进制安全分流、Markdown / CSV 表格 / SVG / 位图富预览，以及行内编辑与 `mtime` 外部修改防覆盖保护（`Ctrl+S`）。
- 支持 `Ctrl+P` 全工程文件名模糊定位与 `Ctrl+Shift+F` 并发全文搜索（跳过构建噪声目录但保留 `.agents/steps`）。

### 5. 三大专题有机联动与左右分屏
- 应用级统一导航栈支持 `Alt+←` / `Alt+→` 跨项目跨专题无缝前进后退。
- 完整打通 **步骤 ↔ Git**（自动追踪两级分支 `step/<N>` / `step/<N.M>` 与 `N.M.K` 任务提交）、**步骤 ↔ 文件**（待修复代码落点直达行号、文件内步骤文档一键回看板）与 **Git ↔ 文件** 6 向直达，并支持可拖拽左右主副分屏对照编辑。
- `Ctrl+Shift+P` 统一命令面板与 `Ctrl+K` 跨专题聚合检索。

### 6. 大模型 CLI/API 安全调度、`.agents` 技能中心与上下文 AI 抽屉
- **多供应方配置与安全红线**：支持多套 Profile 在本机 CLI（自动探测 `agy` / `claude` / `codex` / `gemini` 及自定义模板）与 OpenAI 兼容 / Anthropic HTTP API 间自由切换；API Key 通过 **Windows 原生 DPAPI** 加密存于独立数据目录（`%LOCALAPPDATA%\projects-mgr\secrets.dat`）或绑定环境变量名，**严禁以明文写入任何项目仓库、前端响应或日志**。
- **两层 `.agents/skills` 技能管理中心**：内置 `step-init`、`step-design`、`step-work`、`step-finish`、`auto-commit`、`merge-chain` 六大核心技能清单；扫描用户全局与当前项目两层目录，精准区分「已就绪 / 缺失 / 可更新 / 本地已自定义」；更新前必展示逐行 Diff 并自动备份旧目录至独立数据目录 `skill-backups/`，支持逐字节一键回滚。
- **一键 AI 工作流**：开发步骤支持 `/step-init`、`/step-work`、`/step-finish`、`/step-design`（缺失核心技能自动预检并提供一键补齐）及实时流式执行抽屉（支持强杀进程树中止与重跑）；Git 侧支持「AI 自动分步提交」（默认仅本地）、「AI 生成提交语」（仅读已暂存 Diff 并仅回填提交框不自动提交）与「AI 解读变更」。
- **右侧可折叠 AI 对话抽屉（`Ctrl+J`）**：按 `HostBridge.aiMode === 'builtin'` 门控挂载，按项目路径哈希独立持久化在应用数据目录 `chats/` 下；三大专题均可点「+ AI」一键挂入源码/选区/Diff/提交/分段/修复上下文胶囊（自动去重、12,000 字温和截断）；AI 回复中的真实源码路径、提交短哈希与步骤号自动生成经过校验的可点击反向跳转芯片。

---

## 环境要求与构建运行

### 环境要求
- Windows 10 / 11（x64），已安装 Microsoft Edge WebView2 Runtime
- Rust 工具链（Edition 2024，MSVC 工具链）、Git 2.30+、Node.js 20+ / npm

### 常用开发、验证与构建命令
```powershell
# 安装前端依赖
npm install

# 前端类型检查与双端构建（dist/index.html 供 Tauri 内嵌 + dist/agy-app.html 供 AGY 单文件加载）
npm run typecheck
npm run build:all

# 前端开发服务（仅桌面开发热重载时使用，监听 127.0.0.1:1420）
npm run dev

# Rust 静态检查（零警告要求）与全量单元/集成/压测测试
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# 一键增量构建双端 Release（按源码/配置 SHA-256 指纹判断，无改动毫秒跳过，运行中 .exe 自动改名 .old 避让）
npm run build:release

# 仅检查哪些产线有改动 / 强制全量重编 / 按目标单独增量构建（可选 ui / agy / mcp / desktop）
npm run build:release:check
npm run build:release:force
pwsh -NoProfile -File scripts/build-release.ps1 -Target agy,mcp
pwsh -NoProfile -File scripts/build-release.ps1 -Target desktop

# 一键增量构建并幂等链接进本机 Antigravity（安全追加 "projects-mgr" 到 ~/.gemini/config/plugins.json）
pwsh -NoProfile -File scripts/link-agy-plugin.ps1
```

### Antigravity（AGY）插件形态与热迭代
- **标准插件清单**：仓库根目录已内置 `plugin.json`、`mcp_config.json`（直接拉起纯 Rust `./target/release/projects-mgr-mcp.exe`，无中间常驻 Node 包装进程）、`assets/logo.svg`、`skills/projects-mgr/SKILL.md` 与 `hooks.json` / `hooks/track-workspace.mjs`。
- **原位链接生效**：执行 `scripts/link-agy-plugin.ps1` 后，本仓库直接以本地源码目录挂载进本机 `~/.gemini/config/plugins.json`（不触碰 `~/.gemini/config/config.json`，也不影响其他同级插件），同时支持左侧导航全页视图（`global`）与对话右侧辅助栏（`aux_pane`）。
- **前端单文件热迭代**：修改前端 UI 后只需执行 `npm run build:agy`（或设置环境变量 `PROJECTS_MGR_APP_HTML` 指向任意构建产物）并重新打开插件面板即可生效，无需重新编译 Rust 二进制。

### 命令行参数与纯 Rust CLI 子命令
```powershell
# 只读 CLI 子命令（projects-mgr-mcp.exe 与 projects-mgr.exe 均支持，加 --json 输出结构化 JSON）
.\target\release\projects-mgr-mcp.exe list
.\target\release\projects-mgr-mcp.exe list --refresh --json
.\target\release\projects-mgr-mcp.exe summary D:\Workspace\MyRepo --json
.\target\release\projects-mgr-mcp.exe steps D:\Workspace\MyRepo
.\target\release\projects-mgr-mcp.exe git D:\Workspace\MyRepo
.\target\release\projects-mgr-mcp.exe probe --all --json
.\target\release\projects-mgr-mcp.exe help

# 直接打开指定项目目录并定位到指定专题（steps / git / files）
.\target\release\projects-mgr.exe D:\Workspace\MyRepo --topic steps

# 启动时直接进入全部项目总览 / 打开右侧 AI 抽屉 / 打开技能中心
.\target\release\projects-mgr.exe --overview
.\target\release\projects-mgr.exe D:\Workspace\MyRepo --open-chat
.\target\release\projects-mgr.exe D:\Workspace\MyRepo --open-settings=skills

# 使用独立状态目录（适合隔离测试，不污染默认配置）
.\target\release\projects-mgr.exe --state-dir C:\Temp\pm_state

# 版本与命令行环境自检（打印当前目录 Git 与 .agents/steps 探测结果）
.\target\release\projects-mgr.exe --version
.\target\release\projects-mgr.exe --self-check
```

---

## 全局快捷键速查（应用内按 `Ctrl+/` 随时查看）

> 快捷键受 `HostBridge.shortcutProfile` 管控：独立桌面版启用全量档（`desktop_full`），未来嵌入外部宿主时自动切换宿主安全档（`embedded_safe`），避让宿主冲突键位。

| 分类 | 快捷键 | 功能 | 宿主安全档 |
|---|---|---|---|
| 导航与专题 | `Ctrl+1` / `Ctrl+2` / `Ctrl+3` / `Ctrl+4` | 切换到开发步骤 / Git 管理 / 文件与预览 / 全部项目总览 | 仅桌面 |
| 视图与缩放 | `Ctrl+=` / `Ctrl+-` / `Ctrl+0` / `Ctrl+滚轮` | 桌面端原生 WebView 缩放（80%–150%，10% 步进）与重置 100% | 仅桌面 |
| 导航与专题 | `Alt+←` / `Alt+→` | 跨专题导航后退 / 前进 | 通用 |
| 检索与命令 | `Ctrl+Shift+P` | 打开统一命令面板（支持切主题、切项目与全功能入口） | 仅桌面 |
| 检索与命令 | `Ctrl+K` | 打开跨专题聚合检索（项目、步骤、文件、提交） | 通用 |
| 检索与命令 | `Ctrl+P` | 快速定位工程文件 | 仅桌面 |
| 检索与命令 | `Ctrl+Shift+F` | 全工程全文搜索 | 仅桌面 |
| 编辑与工作区 | `Ctrl+F` | 在当前打开文件内查找 | 通用 |
| 编辑与工作区 | `Ctrl+S` | 保存当前编辑文件 | 通用 |
| 编辑与工作区 | `Ctrl+B` | 展开 / 收起左侧项目栏 | 仅桌面 |
| 编辑与工作区 | `Ctrl+J` | 展开 / 收起右侧 AI 对话抽屉（builtin 模式） | 仅桌面 |
| 编辑与工作区 | `Ctrl+R` | 并发刷新全部监控项目 | 仅桌面 |
| 帮助与系统 | `Ctrl+/` | 打开 / 关闭快捷键速查表弹窗 | 通用 |
| 帮助与系统 | `Esc` | 按层级关闭最顶层弹窗或浮层 | 通用 |

---

## 数据存储与隐私安全说明

所有运行时配置、加密凭据、任务日志、Skill 自动备份与项目对话记录均统一存放在应用独立数据目录（默认 `%LOCALAPPDATA%\projects-mgr\`，可通过 `--state-dir` 重定向），**绝不向被管理的任何项目仓库写入密钥、缓存或运行态文件**：

- `projects.json`：监控项目清册（原子写入 + 损坏备份恢复）
- `ui_state.json`：窗口位置、侧栏/AI 抽屉宽度与主题选择
- `ai_profiles.json`：非敏感模型配置（不含明文 Key）
- `secrets.dat`：经 Windows DPAPI 当前用户上下文加密的 API Key 密文
- `installed_skills.json` 与 `skill-backups/`：核心 Skill 安装指纹与更新前整目录自动备份
- `ai_logs/runs.jsonl` 与 `ai_tasks_history.json`：脱敏后的 AI 运行日志与工作流历史
- `chats/<项目路径哈希>.json`：按项目隔离的多轮上下文对话记录
