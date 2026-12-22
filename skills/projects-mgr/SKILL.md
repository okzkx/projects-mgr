---
name: projects-mgr
description: 打开本地多项目管理工作台（Projects Mgr MCP App，Tauri 桌面版与 AGY 插件双宿共用同一套纯 Rust 核心与 React 界面），整合多项目监控、严格单路径 .agents/steps 开发步骤看板、Git 多车道分支图与词级 Diff、多格式文件预览编辑以及 .agents 技能中心。当用户要求打开多项目工作台、查看项目总览、同时查看开发步骤/Git/文件三合一面板或通过 Projects Mgr 查看某仓库状态时使用。
---

# Projects Mgr 多项目管理工作台

当用户希望在 Antigravity 右侧辅助栏或全页视图中交互式浏览本地多个项目的开发步骤、Git 分支图与变更 Diff、工程文件或 `.agents/skills` 技能状态时，调用 `projects-mgr` MCP Server 提供的 `open_projects_mgr` 工具。

## 工具路由与调用建议

1. **打开可视化工作台（`open_projects_mgr`）**：
   - 优先传入 `projectPath` 为当前活跃工作区绝对路径（若留空，服务端会自动回退到工作区追踪钩子记录的最近活跃目录或最近打开的项目）。
   - 按用户意图选择初始专题 `topic`：
     - 查看开发步骤路线图、施工计划与待修复/外置拓展：`topic: "steps"`
     - 查看本地变更 Diff、提交历史多车道分支图、分支/Stash 与 Merge Chain：`topic: "git"`
     - 浏览目录树、代码/Markdown/CSV/图片预览编辑与全文搜索：`topic: "files"`（可附带 `openFile` 相对路径直接定位文件）
     - 查看多项目全局状态与批量刷新总览：`topic: "overview"`
   - 打开面板后，不要在聊天中大段照抄路线图或完整 Diff；用 2～4 句简明中文汇报已定位的项目、专题与关键摘要即可，让用户在交互面板中直接操作。
2. **只读状态查询（无需弹窗时）**：
   - `list_monitored_projects`：只读获取已监控项目列表、当前 Git 分支、脏文件计数与 `.agents/steps` 进度摘要。
   - `get_project_summary`：只读查询指定目录的实时 Git 与 `.agents/steps` 进度概览。

## 核心规则与安全红线

- **开发步骤严格单路径**：运行时只识别 `<项目根>/.agents/steps`，绝不回退扫描其他历史步骤目录；缺失该目录时在界面清晰展示单路径引导。
- **凭据与破坏性操作红线**：MCP Server 绝不暴露任何明文 API Key 或 Windows DPAPI 密钥接口，也不在后台静默执行 `git push` 或收费大模型请求。
- **零重写双端共享**：本插件直接拉起编译好的纯 Rust 无头二进制 `./target/release/projects-mgr-mcp.exe`（无中间常驻 Node 包装进程），与独立 Tauri 桌面版共享 100% 同一套业务逻辑与 React 组件，仅按宿主能力裁剪 AI 交互模式（Aux Pane 走宿主对话上下文/消息，Global View 自动隐藏对话专属按钮）；该二进制同时支持 `list` / `summary` / `steps` / `git` / `probe` / `help` 只读 CLI 子命令（加 `--json` 输出 JSON）。
