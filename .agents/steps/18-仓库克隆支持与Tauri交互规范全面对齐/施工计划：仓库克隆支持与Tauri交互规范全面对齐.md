# 施工计划：仓库克隆支持与 Tauri 交互规范全面对齐

给「开发平台」补齐从远程地址一键 `git clone` 仓库并自动加入监控的双宿 + CLI 完整能力，同时把对照 `/tauri` 规范自查出的全部主题、防漂白、原生配置与全链路交互动效短板分三段一次补齐；为后续多仓库日常克隆拉新与高质感桌面体验铺路，不改动既有数据存储格式与多宿主解耦红线。

> 归属：[步骤 18：仓库克隆支持与 Tauri 交互规范全面对齐](README.md) ｜ 里程碑：`M18` ｜ 状态：**⬜ 已立案待开工（2026-12-31）** ｜ 对应路线图：[学习目标实现步骤](../学习目标实现步骤.md)

## 一、当前现状核实

以下结论均基于仓库当前源码逐项核实：

1. **添加项目尚不支持克隆远程仓库**：属实（出处：`ui/src/components/AddProjectModal.tsx`、`src/service/workspace.rs`、`src/git/mod.rs`）。当前弹窗只有「添加本地项目」单个输入框和原生文件夹选择按钮，后端缺少 `git clone` 执行器、非阻塞进度调度、MCP 工具与 CLI `clone` 子命令。
2. **三主题仍为旧 `warm_beige` 且存在 MCP 嵌入漂白风险**：属实（出处：`src/model/theme.rs`、`ui/src/styles/theme.css` 第 7/9/127/129 行、`ui/src/components/SettingsModal.tsx`、`ui/src/components/StatusBar.tsx`）。第三套主题仍是与默认暖纸相近的「米黄羊皮纸」，而非规范要求的清爽「浅白模式（`clean_white`）」；且 `light`/`dark` 下 `--bg-topbar` 与 `--bg-rail` 裸绑 `--color-background-secondary`，未按防漂白铁律用 `color-mix` 动态派生；`ui/index.html` 与 `ui/src/desktop-host.css` 缺少首帧防白闪背景色。
3. **弹层、抽屉、右键菜单、下拉气泡与 Toast 全部缺少双态退场过渡**：属实（出处：`AddProjectModal.tsx`、`SettingsModal.tsx`、`PaletteModal.tsx`、`ShortcutsModal.tsx`、`MergeChainDialog.tsx`、`QuickOpenModal.tsx`、`SearchModal.tsx`、`AiChatDrawer.tsx`、`AiWorkflowDrawer.tsx`、`ContextMenu.tsx`、`ProjectSidebar.tsx`、`BranchStashMenu.tsx`、`ToastBar.tsx`）。所有组件均为关闭瞬间直接条件卸载，缺少 `usePresence` / `useRetainedValue` 退场保护与 Toast 零跳动收拢。
4. **页签切换、手风琴折叠、侧栏显隐与主题切换过渡缺失**：属实（出处：`TopBar.tsx`、`StepDetailView.tsx`、`RoadmapView.tsx`、`ChangesView.tsx`、`ProjectsMgrWorkbench.tsx`、`ui/src/styles/shell.css`、`ui/src/styles/ai.css`）。顶栏专题 Tab 无平滑滑移指示器；折叠区均为瞬开瞬合无 Grid `0fr ↔ 1fr` 与旋转箭头；手动拖拽侧栏/分屏时未在根节点挂 `.is-resizing` 隔离过渡；主题切换无短暂 `.is-theme-switching` 平滑过渡；设置页布局切换使用大号 `.pm-btn-primary` 按钮而非紧凑 Switch 滑块。
5. **操作成功原地确认、里程碑微动效与全局减动效降级不完整**：属实（出处：`FileViewer.tsx`、`StepDetailView.tsx`、`RoadmapView.tsx`、`SettingsModal.tsx`、`ui/src/styles/shell.css` 第 2523 行）。保存/复制/同步成功缺少按钮原地绿勾反馈与新项目落位闪边；100% 完成态缺少边沿触发进度扫光；`@media (prefers-reduced-motion: reduce)` 仅覆盖 `.pm-ctx-menu` 一处。
6. **原生配置与滚动防压扁小项待补齐**：属实（出处：`src-tauri/tauri.conf.json`、`ui/src/host/tauriHostBridge.ts`、`ui/src/panes/files/FilesPane.tsx`、`ui/src/styles/shell.css`、`ui/src/styles/ai.css`）。`tauri.conf.json` 缺少 `bundle.windows.nsis`（`installMode: "both"`、`languages: ["SimpChinese", "English"]`）；桌面端尚未在存在未保存文件改动时拦截 `onCloseRequested` 防误关；部分纵向 Flex 滚动容器漏配 `> * { flex-shrink: 0; }`。

## 二、分段拆解与验收标准

### 18.1 纯 Rust 仓库克隆引擎与双宿工作流

- **一句话目标**：在纯 Rust 内核、Tauri/MCP/CLI 与前端弹窗中端到端打通「克隆 Git 远程仓库并自动加入监控」完整闭环。
- **交付内容**：
  - `18.1.1`：新增 `src/git/clone.rs` 与 `src/service/clone.rs`（URL 校验防 `-` 参数注入、自动推导目录名、凭据脱敏、`git clone --progress` 实时阶段与进度解析、`CREATE_NO_WINDOW` 双管道排空、取消杀进程树、失败自动清理本次新建残余目录、克隆成功后自动 `add_project` 加入监控），集成进 `WorkspaceService` 并同步更新自举步骤计数测试与新增本地裸仓库端到端单测。
  - `18.1.2`：接通 Tauri 薄命令（`workspace_clone_start/status/cancel`）、AGY MCP app-only 工具（`pm_workspace_clone_start/status/cancel`）、CLI `clone` 子命令、命令面板「克隆 Git 远程仓库」条目及前端双宿 `Transport` 实现，补充 MCP 端到端测试。
  - `18.1.3`：将 `AddProjectModal` 升级为「添加本地项目 / 克隆 Git 仓库」双模式弹窗（URL 自动推导目录名与最终路径预览、智能默认父目录与原生文件夹选择、可折叠高级选项含分支/浅克隆/递归子模块/自动加入监控、实时进度条与可展开日志、取消克隆按钮），在侧栏右键/空态与命令面板补齐直达入口。
- **过关判定线**：本地裸仓库单测、MCP 集成测试、CLI `clone` 测试与 `cargo clippy`、`npm run typecheck` 全绿；凭据脱敏、非法 URL/越界文件夹名与取消清理全部经自动化测试验证。
- **明确不碰什么**：本段不修改主题体系、NSIS 配置与全站其余弹窗动效（分别归 `18.2` 与 `18.3`）。

### 18.2 Tauri 三大主题对齐与原生规范补齐

- **一句话目标**：把三主题色板、MCP 嵌入防漂白、首帧底色、NSIS 打包、未保存防误关与布局控件一次性对齐最新 `/tauri` 规范。
- **交付内容**：
  - `18.2.1`：在 `src/model/theme.rs`、`ui/src/types/workspace.ts`、`ui/src/styles/theme.css`、`SettingsModal.tsx`、`StatusBar.tsx` 中将旧 `warm_beige` 无损升迁为清爽浅白模式 `clean_white`（保留 `#[serde(alias = "warm_beige")]` 与前端 `normalizeThemeId` 向下兼容），更新三主题 WCAG 2.1 对比度测试与可视化主题预览卡。
  - `18.2.2`：将 `light`/`dark` 下 `--bg-topbar` 与 `--bg-rail` 改为 `color-mix` 动态派生根治 SEP-1865 嵌入漂白；补齐 `ui/index.html`、`ui/src/desktop-host.css` 与 `ProjectsMgrWorkbench.tsx` 的 `html[data-theme]` 首帧底色防白闪；在 `src-tauri/tauri.conf.json` 补齐 Windows NSIS `installMode: "both"` 与简体中文默认向导配置。
  - `18.2.3`：为 `FilesPane` 暴露未保存文件数并在桌面端 `tauriHostBridge` 接入 `onCloseRequested`（配 `disposed` 守卫与 `force_close_window` 兜底，无未保存改动时秒退、有未保存改动时弹出应用内确认窗）；补齐所有纵向 Flex 滚动容器 `> * { flex-shrink: 0; }`；将设置页「工作台与平台」布局布尔项改为紧凑 Switch 滑块。
- **过关判定线**：三主题 WCAG 对比度与旧 `warm_beige` 兼容反序列化单测全绿，`.pm-root` 作用域与多宿主解耦审计 0 违规，`cargo test --workspace` 与 `npm run typecheck` 全绿。
- **明确不碰什么**：不重写核心业务解析与缓存引擎，不在本段铺开全站双态退场与微动效改造（归 `18.3`）。

### 18.3 全链路丝滑交互过渡、微动效闭环与双宿终验

- **一句话目标**：对照 `/tauri` 交互规范第 9 节把全应用弹层、页签、折叠、侧栏、主题切换、原地成功确认与里程碑微动效全部做顺做稳，完成双宿与真机全量终验。
- **交付内容**：
  - `18.3.1`：新增零依赖动效工具 `ui/src/utils/usePresence.ts`（`usePresence` 含 `animateOnMount`、`useRetainedValue`、`useTransientFeedback`、`prefers-reduced-motion` 快路径），为全部 7 个模态框、2 个抽屉、全局右键菜单（按翻转方向设 `--pop-origin`）、3 个下拉气泡、缺失技能横幅与 Toast 通知栈补齐可中断双态入/退场过渡与退场 `aria-hidden`。
  - `18.3.2`：为顶栏 `.pm-topic-tabs` 与 `AddProjectModal` 分段控件补齐 `ResizeObserver` 测量滑移指示器与面板轻淡入（不破坏保活草稿）；将步骤分段手风琴、已收官步骤折叠、提交正文抽屉、Git 分组折叠、克隆高级选项与侧栏搜索条改造为 Grid `0fr ↔ 1fr` 平滑展开与旋转箭头；补齐侧栏收展过渡与手动拖拽 `.is-resizing` 隔离，以及切主题瞬间 `.is-theme-switching` 平滑渐变（260ms 自动移除）。
  - `18.3.3`：落地操作成功原地确认（文件保存 `✓ 已保存`、路径/SHA/代码块复制 `✓ 已复制`、测试连接与清理缓存原地确认，以及新添加/克隆项目卡片 `.is-arriving` + `.card-just-succeeded` 轻绿描边）与里程碑达成边沿扫光微动效（路线图 100% 跃迁触发一次），并补齐全局 `@media (prefers-reduced-motion: reduce)` 无障碍降级。
  - `18.3.4`：跑通全仓静态检查、解耦与 `.pm-root` 作用域审计、`cargo clippy`、`cargo test --workspace`，通过内置浏览器连接本地 Vite 实测全链路交互与动效，再执行 `npm run build:release` 产出双宿与单文件产物，并对桌面版完成多主题（暖纸 / 深色 / 浅白 + 克隆弹窗 + 设置中心）高清真机截屏复核与 `WM_CLOSE` 3 秒退出终验。
- **过关判定线**：全仓自动化测试、Clippy、TypeScript 与审计 0 错误 0 警告；内置浏览器实测克隆模式切换、弹层双态进出、滑移指示器、折叠展开与三主题流畅无闪跳；双宿构建 `dist/agy-app.html` 远低于 10 MiB，真机截屏无裁切无漂白且 `WM_CLOSE` 3 秒内 `ExitCode=0` 退出。
- **明确不碰什么**：绝不引入重型第三方动画库，不给静止元素常驻 `will-change` 或全局 `* { transition }`，不提交临时截图或构建产物进 Git。
