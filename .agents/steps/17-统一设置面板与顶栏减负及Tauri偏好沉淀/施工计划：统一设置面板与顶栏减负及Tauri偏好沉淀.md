# 施工计划：统一设置面板与顶栏减负及 Tauri 偏好沉淀

把原本挤在顶栏上的主题切换、桌面原生缩放等配置控件收进一个专门的双栏设置面板，同时补齐平台与工作台偏好设置，释放顶栏呼吸空间与无边框拖拽留白，并把这一设计原则写进用户级 `.agents` 的 Tauri 开发偏好；本计划不修改纯 Rust 核心业务引擎，也完整保留缩放与主题的快捷键和命令面板能力。

> 状态：**✅ 分段 17.1 已收官（2026-12-24）** ｜ 所属步骤：[步骤 17：统一设置面板、顶栏减负、应用更名开发平台与Tauri偏好沉淀](README.md) ｜ 编号：`17.1`（含 `17.1.1`～`17.1.4`）

## 一、当前现状核实

1. **顶栏右侧控件过度拥挤**：
   - 核实属实（出处：`ui/src/components/TopBar.tsx` 第 270–425 行、`ui/src/styles/shell.css` 第 870–1018、2245–2290 行）：当前顶栏右侧同时摆放了 `检索 Ctrl+K`、`分屏对照`、`− 100% +` 原生缩放胶囊（含弹出菜单）、`暖纸 / 深色 / 羊皮纸` 三段式主题切换器、`刷新`、`AI 对话`、`技能 / 设置`、`添加项目` 与桌面无边框三键。缩放胶囊与主题开关合计占用约 235px 以上宽度，逼得样式表在 `<=1640px` 就隐藏品牌名、在 `<=1460px` 就隐藏分支/变更/步骤胶囊。
2. **原有设置弹窗承载能力不足且缺少外观/平台分区**：
   - 核实属实（出处：`ui/src/components/SettingsSkillsModal.tsx` 第 27、480–530 行）：当前弹窗顶部只有横向三页签（`模型与 API`、`.agents 技能中心`、`共享缓存`），既没有收纳主题与原生缩放，也没有提供工作台布局与宿主平台设置的集中视图。
3. **底层持久化与宿主能力桥接已完全就绪**：
   - 核实属实（出处：`src/storage/ui_state.rs` 第 30–59 行、`ui/src/types/workspace.ts` 第 103–160 行、`ui/src/host/types.ts`）：`UiLayoutState` 已持久化 `theme_id`、`ui_zoom`、`sidebar_collapsed`、`sidebar_width`、`sidebar_sort`、`chat_drawer_open`，`BootstrapDto` 已返回 `version` 与 `data_dir`，`HostBridge` 已完整暴露 `hostKind`、`aiMode`、`shortcutProfile`、`canPickDirectory`、`canControlWindow`、`canToggleTheme`、`canZoomUi`、`canSendMessage` 与 `openHostFile`，无需改动存储结构即可构建真实可用的双栏设置面板。
4. **全局快捷键尚缺标准设置键位 `Ctrl+,`**：
   - 核实属实（出处：`src/model/shortcuts.rs`、`src/service/navigation.rs`、`src/palette.rs`、`src/cli.rs`）：当前快捷键真源未注册 `ctrl-,`，命令面板的 `OpenSettings` 条目尚无快捷键提示且标题只提到了模型/API/技能，`--open-settings` 无值时默认打开 `ai`。
5. **用户级 `.agents` Tauri 规范仍要求把缩放胶囊放顶栏**：
   - 核实属实（出处：`C:\Users\zengkaixiang\.agents\rules\tauri-desktop-standards.md` 第 13 行、`skills/tauri/SKILL.md`、`skills/tauri/references/ui-style-and-ux.md` 第 177–184 行、`architecture-and-pitfalls.md`）：旧版规范写的是“在顶栏提供紧凑缩放胶囊 `− / 100% / +`”，与用户最新「用独立设置面板集中控制主题、平台设置、缩放等配置项，不要全挤在顶栏」的偏好不一致，需要同步更新四份文档。

## 二、分段拆解与验收标准

### 段 `17.1`：统一设置面板与顶栏减负实现及 Tauri 偏好沉淀

- **一句话目标**：交付清爽舒展的精简顶栏与分区明确的双栏统一设置面板，通过双宿回归与真机多视角审图，并将该 Tauri 桌面设计偏好同步沉淀进 `~/.agents`。
- **小步拆解**：
  1. **`17.1.1`（补齐 `Ctrl+,` 设置快捷键、命令面板入口与应用更名「开发平台」）**：
     - 在 `src/model/shortcuts.rs` 新增 `open_settings`（`Ctrl+,`，`帮助与系统` 分组），保持零冲突单测全绿；
     - 在 `src/palette.rs` 将 `OpenSettings` 条目升级为「打开统一设置面板（外观、平台、模型与技能）」并挂载 `Ctrl+,` 快捷键提示；
     - 在 `src/cli.rs` 将 `--open-settings` 无参默认值调整为 `"appearance"`（继续兼容 `ai`/`skills`/`cache`/`platform`/`appearance`）；
     - 将用户可见展示名由「项目管理 / 项目管理器」统一更名为「开发平台」：`plugin.json`（`displayName`、描述与建议提示）、`src/mcp/tools.rs`（`open_projects_mgr` 标题与 `aux_pane`/`global` 双入口标题及回执文案）、`src/mcp/server.rs`（UI 资源名）、`src-tauri/tauri.conf.json`（主窗口默认标题）、`assets/app.rc`、`ui/index.html`、`ui/agy-app.html`、`skills/projects-mgr/SKILL.md`、`README.md`、`package.json`、`Cargo.toml` 与 `tests/m9_mcp_server_tests.rs` 断言（严禁改动内部标识 `projects-mgr`、`open_projects_mgr`、`projects-mgr-mcp.exe` 与数据目录路径）。
  2. **`17.1.2`（打造左侧分组导航双栏统一设置面板，收纳外观缩放与平台设置）**：
     - 在 `ui/src/components/Icons.tsx` 新增 `IconSettings` 细线齿轮图标；
     - 将 `SettingsSkillsModal.tsx` 升级为统一双栏设置面板 `ui/src/components/SettingsModal.tsx`（左侧分组导航栏 + 右侧卡片内容区，宽 `min(960px, 94vw)`，窄屏 `<= 680px` 自动切换为顶部横向分组栏以兼容 AGY 窄侧栏）：
       - **外观与显示（`appearance`）**：桌面端提供三套带真实色块缩略图的主题卡片（暖纸浅色 / 深色 / 米黄羊皮纸，点击即切即时持久化）和原生 WebView 缩放面板（当前比例大字、`−`/`+` 步进、一键重置 `100%`、原生滑块与 9 档预设按钮网格 + 快捷键说明）；AGY 插件端展示只读宿主接管说明；
       - **工作台与平台（`platform`）**：集中管理左侧项目栏默认排序、侧栏展开与宽度调节（含恢复默认 `268px`）、右侧文件分屏对照与桌面端 AI 对话抽屉开关，并透明呈现当前宿主形态、AI 协同模式、快捷键档位（含一键打开快捷键速查表按钮）、应用版本、私有数据目录与能力支持矩阵；
       - **模型与 API（`ai`，仅桌面 `builtin` 模式显示）**：完整保留本机 CLI 自动探测、多 Profile 编辑、Windows DPAPI 零明文密钥与连通性探活；
       - **`.agents` 技能中心（`skills`）**：完整保留用户/项目双作用域扫描、一键补齐、更新前逐行 Diff、自动备份与逐字节回滚；
       - **共享缓存（`cache`）**：完整保留跨宿主缓存路径、体积统计及按项目/全量清空。
     - 在 `ui/src/styles/ai.css`（严格限定 `.pm-root`）补齐双栏设置面板、主题预览卡与缩放调节控件样式，兼顾暖纸/深色/羊皮纸三套主题对比度。
  3. **`17.1.3`（顶栏彻底减负、接入 `Ctrl+,` 与状态栏直达、全仓回归与双宿真机审图验收）**：
     - 精简 `ui/src/components/TopBar.tsx` 与 `ui/src/styles/shell.css`：彻底移除顶栏缩放胶囊/下拉菜单与三段式主题开关，将 `技能 / 设置` 替换为带齿轮图标的紧凑 `设置` 按钮，顶栏品牌文字与窗体标题同步显示「开发平台」，适度放宽顶栏断点保护，让常规与高缩放下左侧项目名、关键胶囊和拖拽留白明显更宽裕；
     - 在 `ui/src/ProjectsMgrWorkbench.tsx` 接入 `SettingsModal`、`Ctrl+,`（桌面全量档）与 `boot.version`/`boot.data_dir` 透传，在 `ui/src/components/StatusBar.tsx` 增加自定义缩放提示与点击主题/缩放直达设置面板外观页的轻入口；
     - 更新 `tests/m4_steps_parser_tests.rs` 自举步骤计数至 `17 步 / 46 段 / 136 小步`，跑通 `npm run typecheck`、解耦与 `.pm-root` 作用域静态审计、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`、`npm run build:release`；
     - 真机启动最新 `projects-mgr.exe` 完成多视角 `PrintWindow` 截屏实看（精简顶栏暖纸常规态、设置面板「外观与显示」页、设置面板「工作台与平台」页、`130%` 缩放常规/最大化态、深色态）及 `WM_CLOSE` 3 秒内 `ExitCode=0` 实测，并核验 `dist/agy-app.html` 体积。
  4. **`17.1.4`（沉淀“配置项进独立设置面板、顶栏减负”偏好进用户级 `~/.agents` Tauri 规范）**：
     - 更新 `C:\Users\zengkaixiang\.agents\rules\tauri-desktop-standards.md`、`skills/tauri/SKILL.md`、`references/ui-style-and-ux.md` 与 `references/architecture-and-pitfalls.md`，将「顶栏只留高频操作 + 独立设置面板集中控制主题、平台/工作台偏好、原生缩放等配置项 + `Ctrl+,` 快捷键」确立为默认规范，并本地提交 `~/.agents` 变更（不推送）。
- **过关判定线**：
  - 顶栏不再出现主题三段开关与缩放胶囊，保留清爽的齿轮「设置」入口，常规宽度与 `130%` 缩放下项目名与拖拽空白区明显更宽敞；
  - 双栏设置面板可在暖纸/深色/羊皮纸及 AGY 窄栏下清晰排版，主题、原生缩放、平台与布局设置、模型 API、技能中心、共享缓存全部真实可用且无闪烁持久化；
  - `Ctrl+=`/`-`/`0`/`Ctrl+滚轮`/`Ctrl+,`/`Ctrl+Shift+P` 均正常响应；
  - `tsc`、解耦审计、`.pm-root` 审计、Clippy、全仓 `cargo test`、`npm run build:release`、多视角真机审图与 `WM_CLOSE`（`ExitCode=0`）全部通过；
  - 用户级 `~/.agents` 4 份 Tauri 文档已同步沉淀最新偏好。
- **明确不碰什么**：不改纯 Rust 核心数据存储格式，不删快捷键缩放能力，不将截图或构建产物入库，不推送 `~/.agents` 远端。
