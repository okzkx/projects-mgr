# 施工计划：GPUI分支存档与Tauri工程底座

先把现有完整的 GPUI 桌面版本存档到独立分支，干净剥离纯 Rust 业务内核仅剩的几处 GPUI 依赖，并搭建 Tauri v2 + React/Vite 桌面骨架与带多项目监控侧栏的统一工作台主壳，为后续逐专题移植插件 UI 做好承接；本段不实现三大专题的具体业务页面。

> 状态：**⬜ 待开工（2026-12-21 已立案）** ｜ 归属：[8.1 GPUI分支存档与Tauri工程底座](README.md) ｜ 上级：[步骤 8](../README.md)

## 一、当前现状核实

1. **GPUI 终版基线清晰可随时存档**：当前 `main` 分支位于步骤 7 收官提交 `cd9e3be`，尚无 `archive/gpui` 分支，可以直接从该提交切出存档分支保全整个 GPUI 工程——属实（出处：`git branch -a`、`git log -n 1`）。
2. **纯 Rust 业务内核仅存在 3 处极小跨层耦合**：除 `src/ui/` 与 `src/main.rs` 外，仅三处业务文件引用了 GPUI 或界面目录：词法高亮的 GPUI 样式转换函数（出处：`src/files/highlight.rs`）、界面布局状态引用的主题枚举与侧栏默认宽度（出处：`src/storage/ui_state.rs`）、统一导航引用的步骤子页签枚举（出处：`src/navigation.rs`）；另有 3 个测试文件引用了界面目录下的纯状态类型（出处：`tests/m2_tree_tests.rs`、`tests/m4_steps_parser_tests.rs`、`tests/m5_cross_topic_tests.rs`）——属实。
3. **两处自举测试硬编码了旧步骤数与旧拓展数**：`tests/m1_integration.rs`（第 133～134 行）与 `tests/m4_steps_parser_tests.rs`（第 19～21、45～47、101～102 行）把本仓步骤数写死为 `7 步 / 21 段 / 61 小步`、把外置拓展数写死为 `5 条（#1～#5）`，本段 `8.1.1` 解耦测试时需一并修正——属实。
4. **未来多宿主插件复用诉求已明确**：除独立 Tauri 桌面版外，后续还计划复用同一套核心与前端 UI 适配 AGY（MCP App）、DSH（DeepSeek Harness 侧栏插件，要求 `external: ["react"]` 与容器级无污染样式）与 Codex（`.codex-plugin` + `.mcp.json`）等插件——属实（出处：步骤 8 总纲计划与外置拓展 `#3`/`#6`）。
5. **本机 Tauri v2 构建与运行条件已具备**：本机已有 `rustc 1.100.1`、`Node v24.14.0`、`npm 11.9.0` 与系统内置 `WebView2 Runtime 159.x`——属实（出处：本机环境实测）。具体采用 `src-tauri/` 单包还是 Cargo workspace 双包布局、以及现有 `assets/projects-mgr.ico` 转为 Tauri 图标集的配置细节，留待 `8.1.2` 施工时实测钉明。

## 二、小步拆解与验收标准（对应 `/step-work` 逐小步提交）

### 8.1.1 存档 GPUI 分支并剥离纯 Rust 内核的 GPUI 耦合
- **打算怎么做**：基于 GPUI 终版基线（`cd9e3be`）先建好永久存档分支 `archive/gpui`（默认仅本地创建，是否推送远端由用户确认），确保老版随时可切换查阅与编译。随后将 `ThemeId`、默认侧栏宽度常量、`StepsSubTab` 及测试用到的纯状态结构迁入核心领域模块（如 `src/model/` 或各自业务模块），去掉 `src/files/highlight.rs` 中把词法区间转 GPUI 样式的耦合代码（保留纯 Rust 语言识别与词法切分），并同步修正 `tests/m1_integration.rs`、`tests/m4_steps_parser_tests.rs` 等集成测试中写死旧步骤数（7 步 21 段）、旧拓展数（5 条）与旧模块路径的断言。
- **验收标准**：`git branch` 可见 `archive/gpui` 且指向完整 GPUI 版本；核心业务模块除即将替换的 GPUI 壳外不再依赖 `gpui`；全部纯 Rust 单元与集成测试及 `cargo clippy` 零警告通过。
- **明确不碰**：本小步先不删掉外层启动框架，也不开始写前端页面，专注把后端内核解耦干净。

### 8.1.2 搭建纯 Rust 业务服务层、Tauri v2 薄转发后端与 React + Vite 前端抽象骨架
- **打算怎么做**：移除 `Cargo.toml` 中的 `gpui`/`gpui_platform` 依赖与旧 `src/ui/` 目录，在后端建立独立于 Tauri 的纯 Rust 业务服务层（所有服务函数统一使用纯 JSON 友好结构，**严禁把 `tauri::AppHandle` / `Window` / `State` 等框架类型渗入业务函数**，并同时保留「事件主动推送」与「轻量版本号/状态指纹 `signature/token`」双模同步能力，为未来 `--mcp` 或仅限 `127.0.0.1` 的本地 HTTP 服务零重写铺路）；Tauri `#[tauri::command]` 层只做 2～5 行薄转发，并保留原有命令行参数（指定目录、专题、`--overview`、`--state-dir`、`--version`、`--self-check`）与窗口边界安全恢复逻辑。在前端初始化 React 19 + TypeScript + Vite 工程，建立两层核心抽象：① **通信传输层（`Transport`）**：统一收口全部请求与状态变更订阅，**严禁业务组件直接引用 `@tauri-apps/api`**（本步实现 `TauriTransport`，未来换 AGY `callServerTool` 或 DSH HTTP/RPC 只需换这一个适配文件）；② **宿主能力桥接（`HostBridge`）**：统一声明与转发宿主能力（内置 AI 模式 vs 宿主会话模式、窗口控制与系统选目录、主题变量接管、桌面全量快捷键 vs 嵌入宿主避让档位）。先打通多项目清单读取、添加目录、父目录两层批量扫描、导入旧版插件清单、并发状态探测与 `notify` 监听双模同步。
- **验收标准**：`cargo clippy`、`cargo test` 与前端 `typecheck` / `build` 全绿；纯 Rust 服务层零 `tauri::` 引用、前端除 `TauriTransport`/`TauriHostBridge` 外零直接引入 `@tauri-apps/api`；`--self-check` 输出准确；Tauri 开发态成功拉起窗体并能从 Rust 后端拿到实时项目列表。
- **明确不碰**：不在本小步堆叠复杂业务组件样式，也不直接写 AGY / DSH / Codex 插件打包脚本（留给外置拓展 `#3` 与 `#6`）。

### 8.1.3 落地容器化工作台统一主壳与左侧多项目监控栏
- **打算怎么做**：前端根工作台组件接收 `Transport`、`HostBridge` 与可选初始项目作为入参，按父容器 `100%` 宽高自适应布局（不假定独占整个 `window`，天然适配未来嵌进 AGY 侧栏或 DSH Web Slot）；搭建与 `agy-git` / `agy-steps` / `agy-files` 一脉相承的统一 CSS 变量主题体系，所有样式严格锁在 `.pm-root` 容器作用域内、不写污染全局 HTML 标签的规则（兼容 DSH 宿主共存与 `external: ["react"]` 标准写法），默认采用清爽浅色并内置深色与米黄羊皮纸三套主题无闪烁切换，同时预留外部宿主 CSS 变量注入钩子。实现顶部导航栏、可拖拽缩放与折叠的左侧多项目监控栏（融合 `agy-git` 侧栏高密度排版与开发步骤进度徽标，支持搜索、6 态筛选、4 维排序、置顶及添加/扫描/导入弹窗）、底部状态栏，以及经 `HostBridge` 将窗口位置尺寸、侧栏宽度、选中项目与主题同步写入 `ui_state.json`。
- **验收标准**：Windows 真机启动 Tauri 应用，左侧项目栏展示真实本地仓库的 Git 与步骤摘要、搜索筛选排序置顶流畅响应，切主题与重启恢复布局均无闪烁无错位，完成首次真机截图核验。
- **明确不碰**：中部三大专题主区本小步仅保留清晰占位与路由挂载口，完整内容留给 `8.2`～`8.4`。
