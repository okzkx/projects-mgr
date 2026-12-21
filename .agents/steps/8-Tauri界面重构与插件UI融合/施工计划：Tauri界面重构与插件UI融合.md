# 施工计划：Tauri界面重构与插件UI融合

先把现有完整收官的 GPUI 版本存档到独立分支，再复用纯 Rust 业务内核把主干桌面界面整体升级为 Tauri v2，并直接移植融合 `agy-git`、`agy-steps` 与 `agy-files` 三个成熟插件的视觉与交互体验，完成里程碑 M8 平稳交接；本步骤不新增外置拓展清单中的长期模块。

> 状态：**⬜ 已立案待开工（2026-12-21）** ｜ 所属：[步骤 8：Tauri界面重构与插件UI融合](README.md) ｜ 上级：[执行路线图](../学习目标实现步骤.md)

## 一、当前现状核实

1. **分支基线干净，具备先存档再重构的条件**：本地与远端目前只有一条干净的 `main` 分支，最新提交 `cd9e3be` 已完成 GPUI 版本的全部 7 步 21 段，尚未建立 `archive/gpui` 或任何 `step/8*` 分支——属实（出处：`git branch -a`、`git log -n 1`）。
2. **纯 Rust 业务内核与 GPUI 高度解耦，几乎可原样复用**：全仓检查 `src/` 与 `tests/` 后，除了 GPUI 专属界面目录（`src/ui/`）和桌面入口（`src/main.rs`），其余所有业务引擎（多项目监控与文件监听、原生 Git 与分支图、严格单路径步骤解析、文件读写搜索、DPAPI 密钥、大模型 CLI/API 调度、技能管理）均不依赖 GPUI；只有三处极小的跨层耦合需要在 `8.1.1` 顺手解开：
   - 代码高亮模块在词法切分之外附带了把颜色转成 GPUI 高亮样式的辅助函数（出处：`src/files/highlight.rs`）；
   - 界面状态持久化结构借用了主题枚举与默认侧栏宽度常量（出处：`src/storage/ui_state.rs`）；
   - 统一导航历史借用了开发步骤子页签枚举（出处：`src/navigation.rs`），另有三个测试文件引用了界面目录下的纯状态结构体（出处：`tests/m2_tree_tests.rs`、`tests/m4_steps_parser_tests.rs`、`tests/m5_cross_topic_tests.rs`）——属实（出处：`src/lib.rs` 及全仓引用核查）。
3. **两处自举集成测试硬编码了旧步骤总数与旧拓展数，开工时需同步调整**：自举测试当前把本仓库的步骤数量写死断言为 `7 步 / 21 段 / 61 小步`，并把外置拓展数量写死断言为 `5 条（#1～#5）`，同时校验每一步、每一段都配有施工计划文档——属实（出处：`tests/m1_integration.rs` 第 133～134 行、`tests/m4_steps_parser_tests.rs` 第 19～21、45～47 与 101～102 行）。本次纯文档立案严守零代码改动，这些断言将在 `8.1.1` 开工改代码时一并更新。
4. **三套本机 `agy-*` 插件前端同根同源，可直接借鉴移植**：同级目录下的三个插件都使用同一套 React 19 + TypeScript + Vite 前端技术栈，并且样式表共用同一批浅色/深色语义变量（背景、表面、文字、边框、强调色等），视觉天生协调：
   - Git 插件具备完整的变更树、双模式 Diff、多车道提交图、灯笼合并弹窗与多仓侧栏组件（出处：`F:\okzkx\agy-git\package.json`、`F:\okzkx\agy-git\ui\src\`）；
   - 开发步骤插件具备完整的路线图看板、步骤分段详情、待修复清单、外置拓展、分类文档库、Markdown 渲染与搜索弹窗组件（出处：`F:\okzkx\agy-steps\package.json`、`F:\okzkx\agy-steps\ui\src\`）；
   - 文件浏览插件具备完整的目录树、多格式预览与在线编辑、全文搜索组件（出处：`F:\okzkx\agy-files\package.json`、`F:\okzkx\agy-files\ui\src\`）——属实。
5. **本机 Windows 编译与运行环境已齐全**：已核实本机装有 `rustc 1.100.1`、`cargo 1.100.1`、`Node v24.14.0`、`npm 11.9.0` 以及系统内置 `Microsoft Edge WebView2 Runtime 159.0.4402.72`，无需额外安装浏览器内核；本机未装全局 `cargo-tauri`，施工时直接在项目内通过 npm `@tauri-apps/cli` 与 Rust `tauri` v2 依赖管理固定版本即可——属实（出处：本机工具链实测）。
6. **本机三类未来目标插件宿主机制已核实，可一次性预留兼容缝隙**：
   - **AGY 插件（Antigravity MCP App）**：由 `plugin.json`、`mcp_config.json`（启动本地 `stdio` MCP Server）、`hooks/track-workspace.mjs`、`skills/` 以及通过 `vite-plugin-singlefile` 打成的单文件 `dist/app.html` 组成；前端经 `app.callServerTool` 调后台、靠轻量 `signature/token` 轮询触发按需刷新，并用 `applyHostStyleVariables` 跟随宿主主题——属实（出处：`F:\okzkx\agy-git\plugin.json`、`mcp_config.json`、`vite.config.ts`、`ui\src\App.tsx`）；
   - **DSH 插件（DeepSeek Harness）**：遵循 Cordis 插件机制，在 `package.json` 声明 `dsh` 节点（`cordis.patch.yml`、前端 `platform: "web"`、`inject: ["slots", "sessions"]`、`external: ["react"]` 防双 React 实例冲突），后端 `index.js` 可转发本地服务并注册 AI 工具，前端 `client.js` 以 React Web 组件挂载进左侧栏槽位——属实（出处：`F:\Pook\dsh_dashboard\package.json`、`mcp_config.json`、`README.md`）；
   - **Codex 插件**：采用 `.codex-plugin/plugin.json`、可选 `.mcp.json`（本地 `stdio` MCP Server）、`skills/` 与 `hooks/` 结构，以无头 MCP 工具加技能协作为主，可视化需求可按需唤起独立桌面工作台或本地页面——属实（出处：`plugin-creator` Skill 规范）。
7. **需在施工时实测钉明的细节（计划不写死）**：Tauri v2 具体目录排布（标准 `src-tauri/` 还是根目录 Cargo workspace 双包以兼顾根目录直接运行 `cargo test`）、复用既有 `assets/projects-mgr.ico` 生成 Tauri 打包图标集的方式，以及最终 Windows 产物形式（单 exe 绿色版还是附带 NSIS/MSI 安装包），均留待 `8.1.2` 与 `8.5.3` 施工时结合实测结果钉明。

## 二、多宿主架构预留原则（一次搭正、兼顾未来 AGY / DSH / Codex 插件）

步骤 8 专注交付好用的 Tauri 桌面工作台，不把 AGY / DSH / Codex 的插件打包塞进本步拖慢节奏；但趁架构重构之初顺手守住下面 5 条零额外成本的边界，未来就能做到「一套纯 Rust 核心 + 一套 React UI，换个薄外壳就能出多端插件」：

1. **后端纯 Rust 业务服务层与 Tauri 壳严格分离**：所有业务能力先沉淀在独立的纯 Rust 服务函数里，**严禁把 Tauri 的窗口、应用句柄或框架状态类型渗入业务函数**；统一纯 JSON 请求/响应结构，并同时保留「主动事件推送（供 Tauri）」和「轻量版本号/指纹探针 `signature/token`（供 AGY MCP App 或 HTTP 轮询）」。Tauri 命令层只写 2～5 行薄转发，未来加一个 `--mcp`（stdio）或仅限 `127.0.0.1` 的本地 HTTP 服务入口即可零重写复用全部 Rust 能力。
2. **前端通信传输层（`Transport`）彻底隔离**：所有业务页面与组件**严禁直接引用 `@tauri-apps/api`**，一律通过统一的 `Transport` 客户端模块发请求和订阅变化；将来移植成 AGY 的 `callServerTool` 或 DSH 的本地 HTTP/RPC，只需替换这一个适配文件。
3. **前端宿主能力桥接（`HostBridge`）抽离环境差异**：用一份统一的宿主能力声明与桥接接口处理不同宿主的差异——包括 AI 模式（桌面内置大模型与右侧抽屉 vs 插件直投宿主当前对话）、窗口控制与系统选目录、宿主主题 CSS 变量跟随，以及快捷键档位（桌面全量档 vs 嵌入宿主避让档）。
4. **容器化可嵌入 UI 与零全局样式污染**：前端根组件接收 `Transport`、`HostBridge` 与可选初始项目入参，按父容器 `100%` 宽高自适应，不假定独占整个浏览器窗口；所有样式全部锁在 `.pm-root` 与 `.pane-git` / `.pane-steps` / `.pane-files` 作用域及语义变量内，不写污染全局 HTML 标签的样式，并保持标准 React 写法兼容 DSH 的 `external: ["react"]` 与 AGY 单文件打包。
5. **内置 AI 调度与抽屉按宿主能力可裁剪**：大模型 Key 配置弹窗与右侧 AI 聊天抽屉挂在「桌面内置 AI 模式」开关下；桌面版体验完整，未来跑在 AGY / DSH 插件里时可直接隐藏套娃配置，把「`+ AI` 注入上下文」和「发起 `/step-work` / 自动提交」直接发给宿主当前对话。实际插件壳打包与无头服务模式统一登记在[外置拓展需求](../外置拓展需求/外置拓展需求.md)的 `#3` 与 `#6`，待步骤 8 收官后按需转正。

## 三、分段拆解与验收标准

### 8.1 GPUI分支存档与Tauri工程底座

先把当前完整 GPUI 版本安全存档到独立分支，剥离纯 Rust 内核仅剩的几处 GPUI 依赖并立起与框架解耦的服务层，搭好 Tauri v2 + React/Vite 桌面底座、前端 `Transport`/`HostBridge` 抽象与容器化多项目主壳，为后续逐专题移植插件界面及未来多宿主扩展铺平道路；本段不实现三大专题的完整业务页面。

- **打算做成什么**：
  - 从当前 GPUI 终版基线拉出永久存档分支 `archive/gpui`（默认仅在本地建分支，是否推送远端由用户开工时确认），把那几处跨层枚举和状态类型挪出 `src/ui/`，剥离语法高亮对 GPUI 样式的依赖并同步修正自举测试中的旧步骤数与外置拓展数硬编码。
  - 移除 `gpui` 与 `gpui_platform` 依赖，在后端立起独立于 Tauri 的纯 Rust 服务层（零 `tauri::` 类型渗入、统一 JSON 契约并附带状态指纹），Tauri 命令仅做薄转发，完整保留命令行启动参数与 `--self-check` 自检；在前端初始化 React 19 + TypeScript + Vite 工程，落地 `Transport` 通信层与 `HostBridge` 宿主桥接层。
  - 做出容器化可嵌入的桌面工作台主壳：根组件接收 `Transport`/`HostBridge` 入参并 `100%` 适应父容器，CSS 锁死在 `.pm-root` 作用域零全局标签污染；包含顶部导航条、可拖拽左侧多项目监控栏（融合 `agy-git` 高密度质感与步骤进度摘要，支持搜索/6 态筛选/4 维排序/置顶及添加/批量扫描/导入旧清单弹窗）、窗口与侧栏状态持久化，以及支持外部宿主变量接管的三套主题框架（默认对齐 `agy-*` 清爽浅色，内置深色与米黄羊皮纸切换）。
- **怎么判断算过关（判定线草案）**：
  - `archive/gpui` 指向完整 GPUI 终版且随时可检出编译；主分支核心 Rust 服务层零 GPUI 与零 `tauri::` 反向依赖，前端业务组件零裸引 `@tauri-apps/api`，编译与单测全绿。
  - Tauri 桌面窗体在 Windows 真机顺利启动，能添加/扫描/导入本地项目并实时显示 Git 与步骤摘要，窗口大小、侧栏宽度与主题切换重启后准确记住。
- **明确不碰什么**：本段只搭主壳、解耦底座与多项目侧栏，不在本段里塞入三大专题的详细业务视图，也不编写 AGY / DSH / Codex 插件打包脚本。

### 8.2 移植agy-git可视化Git工作台

把 `agy-git` 插件成熟顺手的本地变更树、双模式词级 Diff、多车道提交分支图、分支/Stash 与 Merge Chain 弹窗完整搬进 Tauri 工作台并对接现有纯 Rust Git 引擎，让 Git 管理专题一步到位达到清爽直观的桌面体验；本段不接步骤↔Git 业务关联与 AI 自动提交。

- **打算做成什么**：
  - 把现有 `src/git/` 全部原生能力封装成 Tauri 命令与轻量数据转换层，对齐 `agy-git` 前端组件所需的字段结构，并用测试锁死前后端数据结构不走样。
  - 给 `agy-git` 的样式加上 `.pane-git` 容器作用域防串扰，去掉原插件自带的重复工作区切换条，直接联动外层当前选中项目，落地四态变更文件树、批量暂存/撤暂存/安全放弃、中文提交与 Amend、Unified 与 Split 双模式词级高亮 Diff 以及工作区改动自动刷新。
  - 移植多车道提交历史分支图（含筛选与单提交详情 Diff）、本地/远端分支与 Worktree 切换新建删除、Stash 暂存栈、单仓与全项目一键 Fetch/Push，以及支持按截止提交部分合入的交互式 Merge Chain 灯笼合并弹窗。
- **怎么判断算过关（判定线草案）**：
  - 在真实 Git 仓库中实测暂存、撤销、中文提交、Amend、Unified/Split 词级 Diff、多车道分支图滚动与筛选、分支/Stash、Fetch/Push 与灯笼合并全部正常无错位。
  - 样式在浅色、深色与米黄羊皮纸三套主题下都清晰易读，不会影响外层主壳或其他专题排版。
- **明确不碰什么**：不做步骤分支追踪徽章跳转（归 `8.4`），也不做 AI 自动分步提交与 AI 生成提交语（归 `8.5`）。

### 8.3 移植agy-steps开发步骤看板

把 `agy-steps` 插件的路线图看板、步骤与分段详情、待修复清单、外置拓展、分类文档库与内置 Markdown 阅读器完整移植进 Tauri 工作台并对接现有严格单路径 Rust 引擎，实现直接打开 `projects-mgr` 自身仓库自举浏览全套 `.agents/steps` 文档；本段不接宿主 Antigravity 会话机制，AI 一键启动归 `8.5`。

- **打算做成什么**：
  - 将现有严格单路径步骤解析器与只读步骤提交追踪结果封装为 Tauri 命令，严守「运行时只认 `<项目根>/.agents/steps`，绝不回退旧目录」的硬规则，并在编辑保存步骤文档后自动推送刷新。
  - 给 `agy-steps` 样式加上 `.pane-steps` 作用域隔离，去掉原插件自带的顶部工作区切换器和面向 Antigravity 宿主会话的绑定弹窗，完整移植路线图总进度条、「下一步推进」聚焦卡、已收官步骤折叠列表、步骤与分段「计划 vs 结果」对照、小步任务表、内置 Markdown/代码高亮阅读器、站内搜索弹窗与清晰的严格单路径空态页。
  - 移植待修复清单（筛选与未修复置顶）、外置拓展需求（分组与 `#编号` 关联）与三视角分类文档库，并用本软件直接打开 `projects-mgr` 自身仓库做完整自举验收。
- **怎么判断算过关（判定线草案）**：
  - 打开不含 `.agents/steps` 但含历史目录的仓库时，严格显示单路径空态页，绝不误读旧目录。
  - 自举打开 `projects-mgr` 自身仓库能清晰渲染全部 8 大步骤、待修复清单、外置拓展 `#1`～`#6` 及本步施工计划，修改任一文档后几秒内自动刷新。
- **明确不碰什么**：不篡改用户 Markdown 文档，不做步骤直跳文件行号/Git 详情（归 `8.4`），也不做一键调大模型执行 `/step-init` 或 `/step-work`（归 `8.5`）。

### 8.4 移植agy-files文件管理与三大专题联动

移植 `agy-files` 的目录树、多标签富预览编辑器与全工程搜索让三大专题视觉浑然一体，同时在 Tauri 界面中把统一导航栈、三专题 6 向双向跳转、左右分屏对照、全局项目总览与统一命令面板全链路打通；本段暂不接入大模型设置与 AI 对话抽屉。

- **打算做成什么**：
  - 将现有 `src/files/` 引擎封装为 Tauri 命令，以 `.pane-files` 作用域移植 `agy-files` 的懒加载目录树（带 Git 状态角标与冒泡圆点、新建/重命名/定位）、多标签富预览与行内编辑（代码高亮、Markdown、CSV 表格、SVG/位图、`Ctrl+S` 防覆盖保存）、`Ctrl+P` 快速定位浮层与 `Ctrl+Shift+F` 全文搜索面板。
  - 接入 `src/navigation.rs` 统一导航历史（`Alt+←`/`Alt+→`），完整打通步骤↔Git（两级分支与 `N.M.K` 提交双向直达）、步骤↔文件（待修复代码落点与相对链接跳行、编辑步骤文档回看板）以及 Git↔文件（变更与提交文件直达预览/历史）全 6 向跳转，落地可拖拽左右主副分屏对照。
  - 落地「全部项目总览」（`Ctrl+0`，一屏看齐全部项目 Git 状态、超前/落后与开发步骤进度并一键跳专题）、`Ctrl+Shift+P` 统一命令面板与 `Ctrl+K` 跨专题聚合检索。
- **怎么判断算过关（判定线草案）**：
  - 文件浏览、多格式预览、在线编辑防覆盖保存及全文搜索流畅稳定。
  - 三专题 6 条双向跳转链路、前进后退、左右分屏、全部项目总览和命令面板端到端真机实测全部一次到位。
- **明确不碰什么**：不引入外部网络请求或大模型配置与对话功能（归 `8.5`）。

### 8.5 接入AI协同技能中心与Tauri发布终验

把现有纯 Rust 的大模型 CLI/API 调度器、两层 `.agents/skills` 技能中心和右侧上下文 AI 对话抽屉完整接入 Tauri 界面，收口快捷键速查、多主题细节、文档同步与 Windows Tauri Release 打包终验，实现 `main` 分支对原 GPUI 版本的全面交接；本段不引入外置拓展清单中的长期需求。

- **打算做成什么**：
  - 将 `src/ai/` 与 `src/skills/` 先收口到纯 Rust 服务层再薄转发为 Tauri 命令与流式输出事件，并在前端全部挂在 `HostBridge` 的内置 AI 模式开关下（未来插件版可直接裁剪并转交宿主对话）：落地多 Profile 供应方配置与探活弹窗（严守 Windows DPAPI 零明文加密存 Key）、两层 `.agents/skills` 技能管理中心（四态体检、一键补齐、更新前逐行 Diff 预览与自动备份一键回滚），以及开发步骤（`/step-init`/`/step-work`/`/step-finish`/`/step-design`）与 Git（AI 自动分步提交/生成提交语/解读变更）的流式日志抽屉与进程强杀中止。
  - 在工作台右侧落地可折叠上下文 AI 对话抽屉（`Ctrl+J`，按项目路径哈希持久化对话历史），在步骤、Git、文件三大专题接入「+ AI」一键上下文胶囊（去重与超长温和截断），并把 AI 回复中的真实源码路径、提交短哈希与步骤号渲染为已校验的可点击反向直达芯片。
  - 统一梳理 WebView 与桌面快捷键并区分「桌面全量 / 嵌入宿主避让」双档位，落地 `Ctrl+/` 速查表弹窗，在多缩放比例下精修三套主题视觉一致性；做一次全仓架构解耦体检（确认纯 Rust 服务层零 `tauri::` 耦合、前端业务组件零裸调 `@tauri-apps/api`）；更新 `README.md` 与 `AGENTS.md`（同步架构为 Tauri 并说明 `archive/gpui` 存档分支），跑通 Rust `clippy`/`test`、前端 `typecheck`/`build`、Windows Tauri Release 无黑框打包与包含自举查看自身 `.agents/steps` 在内的全流程真机截图终验。
- **怎么判断算过关（判定线草案）**：
  - API Key 零明文入库、Skill 更新前展示逐行 Diff 且支持逐字节回滚、未配置 AI 时所有本地功能 100% 可用；多宿主解耦架构体检全通过。
  - 全仓 Rust 与前端检查零警告全绿，Tauri Windows Release 产物双击独立运行无黑框且图标清晰，真机全流程截图验收全部达标。
- **明确不碰什么**：绝不静默触发收费 API 或自动 `git push`，不加入自动更新下载器、遥测上报或外置拓展 `#1`～`#6`。
