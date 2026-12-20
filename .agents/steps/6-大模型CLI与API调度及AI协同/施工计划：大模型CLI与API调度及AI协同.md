# 施工计划：大模型CLI与API调度及AI协同

为 `projects-mgr` 构建安全可控的大模型 CLI / HTTP API Key 调度引擎、用户与项目 `.agents/skills` 技能检测/添加/安全更新中心，并把 AI 能力有机接入开发步骤、Git 工作台与右侧上下文对话抽屉；本步骤严守凭据安全、绝不静默覆盖用户技能、绝不未经点击发收费请求。

> 状态：**⬜ 已立案待开工（2026-12-21）** ｜ 所属：[步骤 6：大模型CLI与API调度及AI协同](README.md) ｜ 上级：[执行路线图](../学习目标实现步骤.md)

## 一、当前现状核实

1. **本机已安装的本地 AI CLI 已核实**：当前 Windows 环境 PATH 上已检测到 `agy`（`C:\Users\zkx\AppData\Local\agy\bin\agy.exe`）、`claude`（`C:\Users\zkx\.local\bin\claude.exe`）与 `codex`（`C:\Users\zkx\AppData\Local\Programs\OpenAI\Codex\bin\codex.exe`）；`gemini` 当前不在 PATH 上（设计为可自动探测并支持用户手动指定路径或自定义命令行模板）——属实（出处：本机 `Get-Command` 核实）。
2. **本机用户级 `.agents/skills` 目录结构已核实**：`C:\Users\zkx\.agents\skills\` 下已包含 `step-design`（`SKILL.md`）、`step-work`（`SKILL.md` + `agents/openai.yaml`）、`step-finish`（`SKILL.md`）、`auto-commit`（`SKILL.md`）、`merge-chain`（`SKILL.md` + `agents/openai.yaml` + `scripts/chain_merge.py`），说明部分 Skill 除了主文件 `SKILL.md` 外还会附带子目录脚本或配置——属实（出处：本机 `C:\Users\zkx\.agents\skills` 目录核查）。
3. **自动提交与步骤施工提示词有成熟参照**：现有 `agy-projects/server/auto-commit-runner.mjs` 验证了探测 `agy` CLI、清理冲突环境变量、流式解析 JSON 输出、超时保护与 `taskkill /T /F` 清理子进程树做法；`agy-steps/server/session-store.mjs` 验证了 `/step-work`、`/step-finish` 提示词拼接与分段任务记录格式——属实（出处：`D:\Workspace\GithubSelf\agy-projects\server\auto-commit-runner.mjs`、`D:\Workspace\GithubSelf\agy-steps\server\session-store.mjs`）。
4. **Rust 侧 HTTP/SSE 客户端与 Windows DPAPI 封装待施工时钉明**：HTTP 客户端（如 `reqwest` 或轻量阻塞/异步 HTTP 库）与 Windows DPAPI（`windows` crate 中 `Win32_Security_Cryptography` 的 `CryptProtectData`/`CryptUnprotectData`）具体实现细节在 `6.1` 开工时实测锁定。

## 二、分段拆解与验收标准

### 6.1 大模型配置凭据安全与流式调用引擎

先把底层「怎么连上本地 CLI 或远端 API Key、怎么安全藏好密钥、怎么实时拿到流式输出并随时能叫停」彻底打通，为 `6.3` 工作流与 `6.4` 对话抽屉提供统一可靠的调用底座；本段不做具体业务按钮和 Skill 管理。

- **打算做成什么**：
  - 设计多套 Profile 配置方案与清爽的设置面板：支持「本地 CLI 通道」（自动扫描发现 `agy`/`claude`/`codex`/`gemini` 可执行文件，也支持自定义命令路径、参数模板与工作目录规则）和「HTTP API Key 通道」（支持 OpenAI 兼容协议与 Anthropic 协议，配置 Base URL、模型名、超时与代理）。
  - 落地 API Key 安全存储：支持直接绑定系统环境变量名（如 `OPENAI_API_KEY`），或用 Windows DPAPI 加密后写入应用独立数据目录（`%LOCALAPPDATA%\projects-mgr\secrets.dat`），严禁明文落在仓库或日志中；并提供一键「测试连通性」按钮。
  - 实现统一异步调度器：CLI 通道自动切到当前项目目录并清理冲突宿主环境变量、逐行解析流式输出/进度阶段、支持超时自动终止和 `taskkill` 干净杀掉整个子进程树；HTTP 通道支持标准 SSE 流式增量吐字与取消令牌，并沉淀任务执行日志。
- **怎么判断算过关（判定线草案）**：
  - 单元测试验证：DPAPI 加密/解密往返正确且磁盘文件不含明文密钥、CLI 自动探测与自定义模板拼接无误、超时与手动取消能干净终止子进程无残留。
  - 使用本地 Mock HTTP SSE 服务实测流式接收与中途取消正常。
- **明确不碰什么**：不做 `.agents/skills` 扫描更新（归 `6.2`）；不做步骤卡片按钮和对话抽屉（归 `6.3`、`6.4`）。

### 6.2 用户Agents技能检测添加与安全更新

在真正调用 `/step-init`、`/step-work`、`/step-design`、`/step-finish`、`/auto-commit` 等工作流之前，先让应用自身具备「检测、添加、安全更新」用户与项目 `.agents/skills` 的能力，避免换一台电脑或规则升级后因为缺 Skill 或版本陈旧导致 AI 跑偏；本段绝不静默覆盖用户自定义内容。

- **打算做成什么**：
  - 扫描检测引擎：支持检测用户全局目录（`%USERPROFILE%\.agents\skills`）与当前项目目录（`<项目根>\.agents\skills`）；应用内置一份核心工作流 Skill 标准清单与打包资源（涵盖 `step-init`、`step-design`、`step-work`、`step-finish`、`auto-commit`、`merge-chain` 及其附属子目录文件；其中 `step-init` 明确规范必须先查阅项目既有文档、Git 提交历史与具体源码实现，再还原并标准化为 `.agents/steps`），通过解析 `SKILL.md` Frontmatter 与目录内容哈希，把每个核心 Skill 清晰标记为「已就绪 / 缺失 / 可更新 / 本地已自定义」，同时一并列出用户自己安装的其余 Skill。
  - 安全添加与预览更新：缺失项支持单条或「一键补齐全部缺失核心 Skill」；点「更新」时必须先弹出**逐行 Diff 预览**（直接复用 `3.1` 的 Diff 视图）让用户看清变动，确认后先自动把旧版备份到 `%LOCALAPPDATA%\projects-mgr\skill-backups\` 再原子写入新版，并支持一键回滚到最近备份；同时支持「新建自定义 Skill 骨架」和「从本地目录导入 Skill」添加到全局或当前项目 `.agents/skills`。
  - 米黄色「`.agents` 技能管理中心」面板与前置体检接口：在设置/顶栏提供集中管理视图，支持点任意 Skill 直接跳去文件专题查看或编辑 `SKILL.md`，并对外暴露轻量的前置体检弹窗接口供 `6.3` 启动 AI 工作流前直接调用。
- **怎么判断算过关（判定线草案）**：
  - 在临时隔离测试目录（绝不触碰真实 `%USERPROFILE%\.agents`）跑通全套单测：准确识别四种状态、一键安装多文件 Skill（含子目录脚本）、更新前生成完整 Diff 且备份旧版、回滚后逐字节恢复原文件、新建与导入合法性校验均通过。
  - 真机打开技能管理中心可只读准确列出本机 `~/.agents/skills` 真实状态并一键跳文件专题查看 `SKILL.md`。
- **明确不碰什么**：绝不在未展示 Diff 与未经用户确认的情况下覆盖用户已有的 Skill；不向远程第三方市场静默拉取并执行未知脚本。

### 6.3 开发步骤与Git专题AI一键工作流

把 `6.1` 的流式执行引擎与 `6.2` 的 Skill 前置体检直接接入「开发步骤」和「Git 管理」两大专题，让用户点一下就能启动规范施工、收官、立案、自动分步提交或生成中文提交语；本段不做右侧自由聊天抽屉。

- **打算做成什么**：
  - **开发步骤 AI 驱动**：在无 `.agents/steps` 空态页与步骤顶栏提供一键 **`/step-init`**（应用先只读收集项目旧文档路径、Git 分支/提交概览与顶层结构线索，驱动大模型 CLI 查阅文档、Git 提交与具体源码实现，把已有开发过程还原并标准化生成/对齐到 `.agents/steps`，严禁凭空编造已完成项或静默删除旧文档）；在路线图「下一步推进」、步骤详情与分段卡片支持一键调用选定 CLI 发起 `/step-work <N.M>`、`/step-work <N>`、`/step-finish <N.M>`、`/step-finish <N>`，在外置拓展卡片支持一键发起 `/step-design` 立案；以上全部入口启动前自动调 `6.2` 校验对应 Skill 是否就绪（缺失时温和引导一键补齐再继续），并持久化执行记录、实时状态与流式日志，完成后自动刷新步骤看板与 Git 状态。
  - **Git AI 助手**：复刻并增强 `agy-projects` 的「AI 自动分步提交」（走本地 CLI，启动前校验 `auto-commit` 技能，在左侧多项目卡片实时展示进度阶段）；新增「API 一键生成中文提交消息」（读取暂存 Diff 并结合当前步骤分支上下文，生成 `type(N.M.K): 摘要` 与大白话正文一键回填提交框，仍由用户确认点击提交）以及「AI 解读当前变更/冲突辅助」。
- **怎么判断算过关（判定线草案）**：
  - 使用模拟 CLI 脚本与本地 Mock HTTP SSE 服务跑通集成测试：验证缺失 Skill 时拦截引导、正常启动后流式进度更新、任务失败与用户手动中止处理、生成提交语准确回填输入框且不自动提交或推送。
- **明确不碰什么**：AI 生成提交消息只回填提交框，绝不擅自自动提交或 `git push`；不实现自由多轮聊天抽屉（归 `6.4`）。

### 6.4 上下文AI对话抽屉与反向跳转闭环

在主界面右侧落地 Zed Assistant 风格的上下文 AI 对话抽屉，让三大专题里的任意文件、选中代码、Git Diff、施工计划或待修复条目都能一键挂进对话，同时把 AI 回复里提到的路径、提交哈希与步骤号变成可点击的反向跳转链接，完成里程碑 M6 闭环。

- **打算做成什么**：
  - 在窗口右侧实现可折叠、可调宽的米黄色 AI 对话抽屉：顶栏可切换已配置的 CLI 或 API Profile、新建/切换本项目的历史对话、流式渲染 Markdown 与带复制按钮的代码块、支持随时点「停止生成」。
  - 实现三大专题上下文一键注入：文件专题支持把当前文件或选中行段「发送到 AI 上下文」，Git 专题支持把当前 Diff 或提交详情塞入上下文，开发步骤支持把施工计划或待修复条目塞入上下文；输入框上方以清晰胶囊展示已挂上下文、估算字数与单条移除按钮。
  - 实现 AI 回复反向链接识别：自动把回答里出现的本工程相对文件路径（含行号）、已存在提交短哈希和步骤/分段号渲染为可点击芯片，点一下经步骤 5 统一导航路由直接跳转定位。
- **怎么判断算过关（判定线草案）**：
  - 单元测试覆盖上下文胶囊字数统计/去重以及回复文本中路径、短哈希、步骤号反向链接提取（防止误伤普通数字与不存在路径）。
  - 真机验收完整跑通「挂文件+Diff 提问 → 流式 Markdown 展示 → 点回复中的文件路径与步骤号直跳对应专题」。
- **明确不碰什么**：抽屉默认只做问答与建议，绝不未经用户明确点击直接静默改写本地源码文件。
