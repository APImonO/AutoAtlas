# Atlas Studio — 图形化结构重做工作台

Atlas Studio 是 AutoAtlas 的本地图形界面：在架构图上重做软件结构、查看审计证据与 run 对比、做人工审阅、按证据生成并审批 Auto Rewrite，以及直接编辑真实源文件。JetBrains New UI 风格的暗色界面，纯 HTML + CSS + 原生 JavaScript，无构建、无 CDN、无外部字体或图片资源；界面支持**中文 / English**。

- 当前版本：`v0.3.0`
- 界面语言：简体中文（`zh-CN`）/ English（`en-US`），顶栏 `#lang-select` 切换
- 目标浏览器：现代常青浏览器（原生 `<dialog>`、`ResizeObserver`、`:focus-visible`、`DataTransfer`）；以 Chromium / Edge 实测，最小窗口 1200×680，目标 1280×800 及以上

## 目录

1. [运行方式](#1-运行方式)
2. [界面与操作](#2-界面与操作)
3. [后端 API 契约](#3-后端-api-契约)
4. [离线演示](#4-离线演示)
5. [界面语言（中文 / English）](#5-界面语言中文--english)
6. [视觉设计](#6-视觉设计)
7. [截图索引](#7-截图索引)
8. [当前验证结论](#8-当前验证结论)
9. [已知限制](#9-已知限制)
10. [延伸阅读](#10-延伸阅读)

---

## 1. 运行方式

### 1.1 Lite 浏览器模式（推荐）

在项目目录运行：

```powershell
atlas studio . --open               # 启动本地 Studio，并用默认浏览器打开 http://127.0.0.1:4317/
atlas studio . --open --port 4320   # 换端口
atlas studio .                      # 只启动服务并打印 URL；手动在浏览器打开
```

- `atlas studio [PATH] --port <PORT>` 只监听回环地址 `127.0.0.1`，`Ctrl+C` 停止。
- Lite 安装只包含 `atlas` CLI 与随包的 `ui\` 静态资源，不需要源码仓库、不需要 WebView2（见 [完整安装与用法](../docs/USAGE.md)）。
- `--open` 自动拉起系统默认浏览器；若自动打开失败，终端会打印 URL / warning，手动打开即可。
- Studio 会真实读写你指定的项目：编译 / Prompt / 证据工作流产物写入 `<项目>/.autoatlas/`；编辑器的「保存」「Ctrl+S」通过 `POST /api/file` 真实写回源文件。建议先用 git 保护工作区，或先在项目副本上试用。

### 1.2 从源码运行

在仓库根目录（Rust 工具链已安装）：

```powershell
cargo build --release
.\target\release\atlas.exe studio examples\polyglot-demo --open
# 等价：cargo run --release -- studio examples\polyglot-demo --open
```

`AUTOATLAS_STUDIO_DIR` 可显式指定含 `index.html` 的静态目录；未设置时优先使用可执行文件旁的 `ui\` / 项目内 `studio\` 等资源。静态页面位于 `studio/`：`index.html`、`style.css`、`app.js`、`i18n.js`、`demo-state.js`，无构建步骤。

### 1.3 桌面壳（Full 安装 / Tauri v2）

完整安装额外提供原生窗口 `autoatlas-desktop.exe`（需要 Microsoft Edge WebView2 Runtime），与浏览器版使用同一套 Studio 界面与内嵌 server：

```powershell
# 已安装（Full）：传入项目路径；或设置 AUTOATLAS_PROJECT_ROOT
& "$env:LOCALAPPDATA\AutoAtlas\studio\autoatlas-desktop.exe" D:\path\to\your\project

# 从源码构建并运行
cargo build --manifest-path desktop/Cargo.toml
cargo run --manifest-path desktop/Cargo.toml -- examples/polyglot-demo
```

桌面壳从空闲回环端口启动内嵌 Studio server 并加载页面。详见 [桌面壳说明](../desktop/README.md) 与 [桌面发行说明](../docs/DESKTOP_RELEASE.md)。

### 1.4 直接打开（离线演示）

直接双击 `studio/index.html`，或用任意静态服务器托管 `studio/`。此模式不请求 `/api/*`（`file://` 下跳过；HTTP 请求失败 / 非 JSON / 无 `projectMap` 时回退），使用内置 `demo-state.js` 的 polyglot-demo 数据与浏览器端 mock 编译，标题栏 chip 显示「离线演示」。不能编辑真实文件，也不会写入磁盘。详见 [§4](#4-离线演示)。

---

## 2. 界面与操作

**先选模块，再操作**：点击画布卡片，右侧 Inspector 显示路径、LOC、文件数、fanIn / fanOut、关联 findings；下方依次是度量、审计证据链、run 对比 / 人工审阅、Auto Rewrite 向导。Project 树里的**文件名**与文件 chip 的**文件名**打开可编辑文件标签；展开后的**勾选框**只用于「提取 / 拖拽」结构操作。

顶部：标题栏（项目名、分支 / commit、连接 chip、语言选择器 `#lang-select`、主题）→ 菜单栏（文件 / 编辑 / 视图 / 构建 / 帮助；桌面模式另有「窗口」）→ 主工具栏（撤销、清空、快速打开、模块筛选、门禁 chip、构建计划）→ 编辑器标签栏 → 左右工具窗与中间工作区 → 底部 Problems 与状态栏。左右 rail（Architecture / Project / Problems / Inspector / Atlas 助手）可折叠与切 tab。

### 2.1 画布与结构重做

| 目标 | 操作 |
|---|---|
| 查看模块 | 点击卡片选中；Inspector 显示路径、LOC、文件数、fanIn/fanOut、原有 findings、审计证据与审阅 / 自动修复面板。卡片显示依赖边、违规着色、审计徽标与 finding 计数。 |
| 展开文件 chips | 点卡片左上角展开箭头、双击卡片，或卡片聚焦时 `→` / `←`；每行有勾选框（提取多选）、文件图标 / 文件名按钮（打开编辑器）、拖拽手柄。 |
| 移动文件 | 把文件 chip 拖到另一张模块卡片；或右键文件 chip →「移入其他模块…」→ 点目标；`Esc` 取消。 |
| 提取新模块 | 勾选 ≥1 个文件 → Inspector「提取为新模块…」→ 填写新路径 → 添加；画布出现绿色虚线 ghost 卡。 |
| 重命名模块 | Inspector「重命名…」或 `F2` → 输入新路径；校验空路径、`..`、非法字符与冲突。 |
| 禁止 / 允许依赖 | Inspector 点「禁止依赖」或「允许依赖」→ 点目标模块；也可右键模块 / 依赖连线；`Esc` 取消。 |
| 锁定契约 | Inspector「锁定契约」（toggle）或右键模块；再点解除。 |
| 确认与撤销 | 待确认变更在 Inspector 底部固定区列出，每条可比单删；`撤销` 弹出最后一笔（`Ctrl+Z`），`清空` 全部清除。待确认变更只改目标模型，不改源码。 |
| 编译计划 | 点工具栏「编译计划」、右侧构建计划按钮或 `Ctrl+Enter`。成功后自动切到「构建计划」并显示任务 DAG、warnings 与 summary。 |
| 看 Prompt | 点任务卡 → 新标签 `T0x · Prompt`（等宽、行号、轻量 Markdown 着色、复制 Prompt）。计划任务卡上的复制图标可原地复制。 |
| 查看源码 / 配置 | 标签 `Architecture.atlas`（画布）、`quality.yaml`（`state.config` 只读 YAML）、`assessment.json`（只读 JSON）；Project 树对应项也可打开。 |

**结构操作列表（StudioOp）**：`forbidEdge` / `allowEdge` / `moveFile` / `renameModule` / `extractModule` / `lockContract`。重复 / 相反 / 相互冲突操作会在待确认列表中合并或原位更新；自环与冲突路径被拒绝并给出错误。`allowEdge` / `lockContract` 只产生 warnings，不生成代码任务；空任务计划有说明。编译后的 plan 绑定当时的 ops 签名，之后再增删变更会标「已过期」并提示重新编译。

**Problems**：底部面板按「全部 / 阻断 / 提示」筛选；点问题行会选中并滚动到对应模块，展开 Inspector 中对应 finding。门禁 chip 点击可展开 Problems 并过滤阻断问题。工具栏筛选框按模块名 / 路径 / 文件名过滤，不匹配项淡出；`/` 聚焦筛选，`Esc` 清空。`←` / `→` 或分隔条可调宽 / 调高面板。

### 2.2 文件编辑、查找替换、冲突与历史

| 功能 | 行为 |
|---|---|
| 打开文件 | Project 树点文件名；展开模块后点文件 chip 文件名；`Ctrl+P` 快速打开后 `Enter`；或工具栏打开图标。加载真实内容用 `GET /api/file`；离线显示不可用说明态，不伪造内容。 |
| 编辑 / 保存 | 等宽 `<textarea>` + 行号 gutter；无自动保存。输入后标签 / 工具栏 / 面包屑 / 标题出现未保存标记。`Ctrl+S` 或「保存」→ `POST /api/file`（带 `baseHash`）。保存失败保留内容和 dirty，显示 banner + 重试。 |
| 关闭未保存标签 | `×` → 三选对话框：取消 / 不保存 / 保存。有未保存文件时关闭窗口或重载会先确认。 |
| 快速打开 | `Ctrl+P`：列出 `projectMap.files`，按 basename / 路径 / 子序列打分，命中高亮；`↑↓` 选择、`Enter` 打开、`Esc` 关闭并恢复焦点。 |
| 查找 / 替换 | 可编辑文件内 `Ctrl+F` / `Ctrl+H` 或工具栏按钮打开查找条：字面量、非正则、非重叠；Enter / Shift+Enter 下一个 / 上一个；`Aa` 切换区分大小写；「替换当前」「全部替换」只改当前文件内存内容，不自动保存；`Esc` 关闭。 |
| 保存冲突 | `POST /api/file` 带 `baseHash`。若磁盘自上次读取 / 保存后被外部修改 → HTTP 409 → 冲突对话框显示 path 与 short / full hash，提供三种选择：**取消**（保留本地内容与 dirty、不写盘）、**重新载入磁盘版本**（编辑器换成磁盘当前内容）、**用我的内容覆盖**（以 409 返回的 `currentHash` 为新 `baseHash` 重发当前内容）。再次冲突会更新对话框、不自动循环重试；覆盖前现有磁盘版本进入备份。 |
| 历史版本 | 文件编辑器工具栏「历史版本」→ 备份列表（最新在前，显示时间、大小、路径）；选择后「恢复此版本」。有未保存编辑时先确认。恢复时当前版本先备份，再写回所选备份版本并重读编辑器。备份由服务端在真实覆盖前生成，每文件保留最近 20 个。 |
| 拖拽浮窗 | 原生 dialog（重命名、提取、未保存、帮助、关于、冲突、历史等）与快速打开面板：拖标题栏移动，双击复位居中；偏移仅在当前页面会话内。 |

后端约束：只支持仓库内已存在的 UTF-8 文本；单个文件 / 单次内容 ≤ **2 MB**；拒绝绝对路径、`..`、`.git/`、`node_modules/`。保存 / 恢复后不会自动重跑分析或让已编译计划过期；需手动重新载入 / 重新编译 / 重新 audit。没有文件 watcher：外部改动只在下次保存时以 409 被发现。

### 2.3 审计证据链、run 对比与人工审阅

- **证据链 / 徽标**：本地引擎（`data-conn="api"`）启动时先 `GET /api/state`，再 `GET /api/evidence`（只读）。每个模块卡显示 `.mc-ev-badge`：`blocked` / `advisory` / `pass` / `unknown` / `not_run`，带状态文字、图标与 finding 数；没有匹配节点显示 `unmatched`，证据未加载 / 失败 / 离线则不贴状态。Inspector 的「审计证据链」按 `module → finding → evidence` 展开，显示真实字段与 `gaps`（相关 / 全局 / 其它）；不补造缺失字段。
- **run 选择器**：证据节 `#ev-run-select` 列出「当前审计（无 run）」与真实 runs（`runId · status · finalVerdict · attempts N · attemptsWithBeforeAfter N`）；选择 run 会 `GET /api/evidence?run=<id>`，并加载对应 before/after comparisons。`GET /api/runs` 失败只影响 runs，不清空当前 evidence。
- **真实 before / after**：`comparisons[]` 非空时渲染 `attempt_before_after`（verdict / blocking / advisory / findings 数量 / changedFiles 累计数量与路径等两侧真实差异）与 `attempt_sequence`（相邻 attempt 的已记录字段）。无快照或未记录字段显示 not recorded，不推断 diff / patch 文本。比较快照来自 run.json 的记录值；没有文件级 diff 渲染。
- **人工审阅**：选中已在 evidence 中匹配的模块 → `#ev-review`。当前状态显示 `approved` / `rejected` / `needs_work` / `未审阅 unreviewed`，以及 note / at（仅有真实记录时）。4 个状态按钮为草稿选择（`aria-pressed`）；`#review-note` 最多 4000 字；必须点「保存人审」才发 `POST /api/review`；选 `unreviewed` 是清除操作（不提交 note）。提示显式写明：**只记录，不改变 gate verdict / findings / badge**。
- **存储与范围**：审阅存于 `.autoatlas/reviews.json`（当前 review 由后端合并进 evidence 节点）；只对模块节点提供编辑控件，finding 级仅只读显示 API 已写入的 `review`。审阅是本地人工备注，不是身份认证 / 签名 / 审批链；没有用户、角色、历史记录，多标签 / 多人并发为 last-write-wins。

### 2.4 证据驱动草稿 / Auto Rewrite：三步骤

`#auto-section` 在 API evidence 已加载且选中模块时出现在 Inspector 的证据节下方、Findings 列表上方；离线 / 没有 evidence 时不显示也不请求。整个流程是**确定性模板、无 LLM**，只能由你显式操作推进。

```text
Step 1 审阅草稿  →  Step 2 保存并应用  →  Step 3 批准并运行
```

| 步骤 | 你看到的 / 可以做的 | 写入与边界 |
|---|---|---|
| **1 · 审阅草稿**（默认展开） | 自动 `POST /api/auto/draft {write:false}` 读取只读草稿；header 状态「待审阅 · 只读」，步骤轨、短 hash、blockers/scope 计数与「下一步」引导。展开 Step1 可审阅：`id`、完整 `hash`（可复制）、`evidenceHash`、生成时间、blocked / advisory / scope / gaps / unknowns 真实计数、`SCOPE` 路径与 `BLOCKERS` 列表；**「保存草稿」按钮置顶**，仍只写草稿区。`gaps / unknowns` 与完整 Prompt 收在默认折叠的 `<details>`（`#auto-facts-details`、`#auto-prompt-details`）；prompt 为原文、可滚动、不翻译、不改写。 | 自动请求只有只读预览：不写盘、不改 active prompt、不运行 agent。无 blocked 或 blocker 无合法 file 时后端返回 400，界面显示原文错误并可重试，不伪造草稿。 |
| **2 · 保存并应用**（保存后自动进入） | 点「保存草稿」→ `POST /api/auto/draft {id, write:true}`，只写 `.autoatlas/auto/prompts/<id>.md` 与 `.json`（`written:true`）；成功 toast 后自动切到 Step2，显示 saved 记录与 hash。确认后点「应用此草稿（写入 active prompt）」→ `POST /api/auto/apply {id, hash}`（精确 hash）→ 写 `.autoatlas/prompts/<id>.md` 与 AppliedRecord。 | **保存 ≠ apply**：保存只写草稿区；apply 才写 active prompt；两者都不运行 agent。Apply 按钮只在草稿已保存为当前 hash 时启用；证据变化 / stale hash 会清除 saved / applied 资格。保存成功后可重新点开 Step1（停用保存按钮）或点「下一步」返回 Step2；步骤切换不发请求。 |
| **3 · 批准并运行**（apply 后自动进入） | 显示紧凑的 AppliedRecord（默认折叠 `<details>`：appliedAt、appliedBy、activePrompt、draftPrompt、evidenceHash、完整 hash）；填写 **Agent 命令**（可留空则由后端 `ATLAS_AGENT_CMD` 回退，否则 400）；`高级限制` 默认折叠，summary 显示当前 `attempts / total / files · runCommands`（默认 **2 / 900s / 20 · 关**，点开可改：maxAttempts 1–5 整数、maxTotalSeconds (0,3600]、maxChangedFiles 1–200）；勾选 **「我已审阅此草稿 hash … 并批准在隔离副本中运行」**（含完整 hash）才启用「批准并运行 auto-rewrite」。运行中显示进度文案 / spinner 并禁用控件；完成后显示 `exitCode / runId / status / finalVerdict / finalBlocking / stopReason / changedFiles / runCommands / attempts` 与可展开 summary，自动刷新 evidence + runs 并选中新 run；随后可在证据节看 before/after。 | **只在你勾选批准并点击运行后**才 `POST /api/auto/rewrite`；运行**始终隔离、有界、不 in-place**：改动留在本次 run 的 workspace，不写回源项目、不自动合并、不 commit / push、不是 CI 自动修复。批准不是一次性 token：相同 hash + 同 evidence 可再次运行（每次新 run）；任何证据 / hash 变化都会使 saved / applied / 批准失效，需要重新预览、保存、apply、批准。每次预览 / 保存 / apply / 运行开始或结束 / 载入都会清空批准勾选。HTTP 400 / 409 不启动 agent；失败保留输入、草稿、保存 / apply 记录，需重新勾选批准。 |

**成功 / 失败判定**：运行成功响应仍可能是 `exitCode: 1`（已完成但验证未过）；以 `run.status`（`passed` / `already_green` / `exhausted` / `violation` / `budget_exceeded` / `error`）、`finalVerdict`、`policyViolations` 等实际字段为准。UI 不会自动重试运行请求；同一 Studio server 同时只允许一个 rewrite（409）。运行同步阻塞、无进度流、不能取消；页面刷新会失去当前 UI 结果（磁盘上已完成的 run 仍在）。

**步骤轨与折叠**：`.auto-step-head` 是原生按钮（`aria-expanded` / `aria-controls`），点开当前步会收起、再点可展开，同一时刻最多一个步骤展开；`.auto-rail` 用 ✓ / ● / ○ + 文字表示完成 / 当前 / 待办。状态保存 / 切换只改 `autoUi.openStep`，不发请求。原生 `<details>` 的展开状态在重渲染后回到默认收起；输入值保留在 `autoUi.inputs`，advanced summary 始终反映当前值。整页 reload 会重新开始预览；已写出的草稿 / active / applied 文件仍在磁盘，但页面内 saved / applied / approval 状态不恢复。

**信任边界**：这是本地人工审批入口，不是身份认证或安全沙箱：后端校验 `id:hash`、evidenceHash、active prompt 与上限；任何能访问 Studio API 的本机进程也能直接调用路由。隔离 workspace 只是本次 run 的副本；agent 命令以你本机权限执行，Studio 不内置、不安装、不检查 agent 是否存在。`runCommands` 默认关闭；勾选后验证通过时才运行 `quality.yaml` 中配置的外部验证命令。

### 2.5 直接执行改写（Prompt 标签的 Auto Rewrite）

面向已有 Prompt 任务的改写对话框：打开任一 `T0x · Prompt` 标签 → 头部「执行改写」或 构建 →「执行改写…」→ `#dlg-rewrite`。

| 字段 | 说明 |
|---|---|
| `taskId` | 当前 Prompt 标签的任务 id（只读）；要求 `.autoatlas/prompts/<taskId>.md` 已存在（先编译并打开任务）。 |
| `agentCmd` | 必填 shell 字符串，`trim()` 后非空、≤4000 字符；Prompt 写入其 stdin，cwd 为本次运行工作区。字段默认读取 / 保存于 `localStorage['autoatlas-studio:agent-cmd']`。Studio 不内置 agent。 |
| `inPlace` | 默认**隔离运行**（推荐）：在 `.autoatlas/runs/<runId>/workspace` 副本中改并验证，源项目不动。可选「直接改写原项目（--in-place）」：运行前 snapshot，失败 / 违规 / 超预算会尝试自动回滚（`run.restored:true` 才算生效）；**passed 后的改写真写入源项目**。存在 dirty 文件标签时会阻止原位提交。 |
| `maxAttempts` | 1–20 整数，默认 3。 |
| `runCommands` | 可选，默认 false；true 时验证通过后执行 `.autoatlas/quality.yaml` 配置的外部验证命令。 |

运行同步阻塞、无流式进度、没有取消 API；运行中关闭 / 取消 / × 禁用，Esc / 遮罩不关闭。结果面板显示 status 徽标、exitCode、attempts、finalVerdict / finalBlocking / finalAdvisory、stopReason、restored、changedFiles、policyViolations、outOfScopeFiles、warnings / error、budget、runDir（可复制）与 summary 原文。`inPlace` 完成后若状态有变会按确认流程重载项目；隔离运行不改源项目、只保留结果面板。

### 2.6 快速打开、菜单、快捷键与桌面窗口

- **快速打开**：`Ctrl+P` 顶部居中浮层，支持过滤、`↑↓` / `Enter` / `Esc`、鼠标选择；只列 `projectMap.files`，不搜索源码内容、不含 `.autoatlas` 的只读配置文件。
- **菜单栏**：文件（快速打开 / 保存当前文件 / 关闭标签 / 重新载入状态 / 导出 Studio 快照… / 操作指南）；编辑（编辑器撤销 / 重做、撤销最后一笔待确认变更、清空、复制待确认 Ops JSON）；视图（切换 Project / Problems / 右侧面板、打开各只读标签、展开 / 折叠目录、重置面板宽度 / 浮窗位置）；构建（编译计划、显示构建计划、复制当前 Prompt、执行改写…）；帮助（快捷键与操作指南、关于 AutoAtlas Studio…）；桌面模式额外有窗口菜单。
- **可访问性 / 键盘**：原生 button / dialog / label 与 `aria-expanded` / `aria-selected` / `aria-pressed` / `aria-live`；错误 `role=alert`，状态 `role=status`；重渲染恢复 `data-focus-key` 焦点；卡片支持 Enter / Space / ←→；颜色状态同时带文字或图标；`prefers-reduced-motion` 关闭动画。未做真实屏幕阅读器全面审计。

| 快捷键 | 行为 |
|---|---|
| `Ctrl+P` | 打开 / 关闭快速打开 |
| `Ctrl+S` | 保存当前文件标签（带 `baseHash`）；冲突时打开冲突对话框 |
| `Ctrl+F` / `Ctrl+H` | 可编辑文件内查找 / 替换；非 file 标签时 `Ctrl+F` 聚焦模块筛选 |
| `Tab`（编辑器） | 插入两个空格（Shift+Tab 不反缩进） |
| `Ctrl+Z` / `Ctrl+Shift+Z` | 编辑器原生撤销 / 重做；非编辑状态 `Ctrl+Z` 撤销最后一笔待确认变更 |
| `Ctrl+Enter` | 编译计划 |
| `Alt+1` / `Alt+2` / `Alt+3` | 切换 Project / Problems / 右侧面板（对话框或快速打开时不响应） |
| `F2` | 重命名当前选中模块 |
| `/` | 聚焦模块筛选（焦点不在输入框时） |
| `Esc` | 关闭浮层 / 取消模式 / 清空筛选 / 收起 finding（原生 dialog 由浏览器处理） |
| `↑↓ Home End Enter Esc` | 菜单 / 快速打开 / 历史列表 / 分隔条的键盘操作（分隔条 `←→` 调宽 ±12px，Shift ±40） |

**桌面窗口（Tauri）**：仅当存在 `window.__TAURI__.window.getCurrentWindow` 时进入桌面模式（`html.is-desktop`），显示最小化 / 最大化 / 关闭按钮（46px，Windows 标题栏风格）与「窗口」菜单；拖标题栏移动，双击空白最大化 / 还原；关闭时若有未保存文件先确认。浏览器模式下窗口控件不显示，拖拽 / 窗口菜单不生效。桌面壳实现见 [desktop/README.md](../desktop/README.md)。

---

## 3. 后端 API 契约

Studio 只调用同源 JSON 接口。未启动本地 server（离线演示）时不请求 `/api/*`。所有失败响应为 JSON `{ "error": "…" }`（个别带 `runId`），UI 保留错误原文并加本地化前缀；默认不自动重试有副作用的写请求。

### 3.1 路由总表

| 方法 & 路径 | 用途 | 请求 / 查询 | 成功响应关键字段 |
|---|---|---|---|
| `GET /api/state` | 仓库状态与初始 artifact | — | `{repo, projectMap, assessment, config}` |
| `POST /api/compile` | StudioOp → 任务 DAG / Prompt | `{ops:[...]}` | `{plan:{schemaVersion,ops,tasks[],warnings[],summary}, prompts:[{id,title,prompt,scope}]}` |
| `GET /api/health` | 健康检查 | — | `{ok:true}` |
| `GET /api/file?path=<rel>` | 读取源文件 | URL 编码仓库相对路径 | `{path, content, bytes, hash}` |
| `POST /api/file` | 保存（乐观并发） | `{path, content, baseHash}` | `{ok:true, path, bytes, hash, backup, unchanged}`；磁盘变化 → 409 `{error, code:"conflict", path, currentHash, currentContent, bytes}` |
| `GET /api/file/history?path=<rel>` | 备份列表（最新在前） | 路径 | `{path, backups:[{name, bytes, file}]}` |
| `POST /api/file/restore` | 恢复一个备份（先备份当前版本） | `{path, backup:"<name>.bak"}` | 保存响应 + `restoredFrom` |
| `POST /api/rewrite` | 直接执行 Auto Rewrite | `{taskId, agentCmd, inPlace, maxAttempts, runCommands}` | `{completed:true, exitCode, runId, run, summary}` |
| `GET /api/evidence` | 当前审计证据链 | 可选 `?run=<id>` | EvidenceBundle（`schemaVersion`, `kind:"autoatlas.evidence"`, `generatedAt`, `repo`, `subject`, `verdict`, `nodes`, `evidence`, `comparisons`, `gaps`, `unknowns`） |
| `GET /api/runs` | run 列表（最新在前） | — | `{runs:[{runId,status,finalVerdict,finalBlocking,stopReason,mode,startedAt,finishedAt,attempts,attemptsWithBeforeAfter,runDir}]}` |
| `POST /api/review` | 人工审阅备注 | `{nodeId, state, note?}` | `{ok:true, nodeId, review:{state,note?,at?}|null}`；`unreviewed` 清除，不保存 note |
| `POST /api/auto/draft` | 证据驱动草稿（只读预览 / 保存草稿） | `{write:false}` 或 `{id?, write:true}` | `{draft, written}`；`draft` 含 `id,hash,prompt,scope,evidenceHash,generatedAt,…` |
| `POST /api/auto/apply` | 显式 apply 已审阅草稿 | `{id, hash}` | AppliedRecord（`schemaVersion:"1"`, `kind:"autoatlas.auto_prompt_applied"`, `id`, `hash`, `evidenceHash`, `appliedAt`, `appliedBy`, `activePrompt`, `draftPrompt`, `draftMetadata`） |
| `POST /api/auto/rewrite` | 审批后的隔离 Auto Rewrite | `{approve:"<id>:<hash>", agentCmd?, maxAttempts?, maxTotalSeconds?, maxChangedFiles?, runCommands?}` | `{completed:true, exitCode, runId, run, summary}` |

### 3.2 状态、编译与 StudioOp

`GET /api/state` 的 `projectMap.modules[]` 提供模块 `path / name / files / loc / fanIn / fanOut`，`projectMap.files[]` 提供 `path / language / module / isTest / imports[].{specifier,line,kind,resolved}`；`assessment` 提供 `verdict / blockingCount / advisoryCount / findings[] / metrics / provenance`；`config` 用于 `quality.yaml` 只读视图。`assessment.gates / dimensions / unknowns` 等不在 Studio 单独展示。

**StudioOp**（UI 只发送以下字段）：

| type | JSON | 入口 | 编译结果 |
|---|---|---|---|
| `forbidEdge` | `{"type":"forbidEdge","from":"<module>","to":"<module>"}` | Inspector 禁止依赖 → 点目标；或右键模块 / 依赖边 | 有现存 import → `boundary` 任务；否则仅 warning |
| `allowEdge` | `{"type":"allowEdge","from":"…","to":"…"}` | 同上「允许依赖」 | 仅 policy warning，不生成代码任务 |
| `moveFile` | `{"type":"moveFile","file":"<file>","toModule":"<module>"}` | 拖文件 chip 到另一卡片；或右键「移入其他模块…」 | `refactor` 任务，scope=[file] |
| `renameModule` | `{"type":"renameModule","from":"…","to":"…"}` | Inspector「重命名…」/ F2 | `refactor` 任务，scope=模块全部文件 |
| `extractModule` | `{"type":"extractModule","module":"<new module>","files":["…"]}` | 勾选文件 →「提取为新模块…」 | `structure` 任务，scope=所选文件 |
| `lockContract` | `{"type":"lockContract","module":"…"}` | Inspector「锁定契约」toggle | 不变量 / warning，不单独生成任务 |

`POST /api/compile` 校验 `plan.tasks` 与 `prompts` 均为数组；`prompts` 缺少任务或 `plan.tasks` 为空时给出说明，不伪造。非法响应 / HTTP 错误显示错误横幅并保留上一次成功计划（标可能过期）+ 重试编译。

### 3.3 文件、冲突、历史

- `GET /api/file` 的 `hash` 是文件字节 SHA-256；UI 的真实保存始终带 `baseHash = savedHash`。相同内容不产生新备份（`backup:null, unchanged:true`）。
- 409 `conflict` 响应带 `currentHash` 与 `currentContent`；UI 显示冲突对话框，用户可选取消 / 重新载入 / 用当前内容覆盖。覆盖以 `currentHash` 重发当前内容；再次冲突需再次选择，不自动循环重发。
- 每次真正改写前，后端把原文件字节备份到 `.autoatlas/backups/files/<rel>/<timestamp>.bak`，每文件保留最近 20 个；history 最新在前，`file` 为仓库相对路径。restore 先备份当前磁盘版本；若所选与当前内容相同则 `unchanged:true` 不加备份。
- 后端仅接受仓库内已存在的 UTF-8 文本；单文件 / 单次内容 ≤ 2 MB、请求体 ≤ 4 MB；拒绝 `.git/`、`node_modules/`、绝对路径与 `..`；写入走同目录临时文件 + rename；不支持新建 / 删除 / 重命名磁盘文件。保存或恢复后需手动重新载入 / 重新 audit 才更新分析结果。

### 3.4 证据、run 对比与人工审阅

`GET /api/evidence` 只读：返回 `kind:"autoatlas.evidence"`、`nodes`、`evidence`、`comparisons`、`gaps`、`unknowns` 等真实字段；`?run=<id>` 读取某 run 的投影（读取 run.json / 快照记录；不执行命令、不重算 verdict）。`GET /api/runs` 只读并跳过损坏的 run.json。comparisons 的 `kind` 可为 `attempt_before_after` / `attempt_sequence`；没有快照时明确显示 not recorded，不生成 diff。evidence 节点上由后端合并 `review` 字段；审阅只改 `.autoatlas/reviews.json`，**不影响 verdict、findings、run.json 或门禁**。

`POST /api/review`：`state ∈ {approved, rejected, needs_work, unreviewed}`（`unreviewed` 为清除动作，不落盘为当前状态）；`note` 最多 4000 字，仅非 unreviewed 可提交；目标是当前 evidence bundle 的模块节点 id（`mod:<path>`）。成功返回 `{ok:true,nodeId,review:{state,note?,at?}|null}`；400 / 500 或格式不符时保留草稿与已保存 review，可重试。review 无身份、签名、审批链、版本历史，最后写入覆盖先前值。

### 3.5 Auto 三步骤 API

- **草稿** `POST /api/auto/draft`：`{write:false}`（默认）只生成预览；`{id?,write:true}` 保存到 `.autoatlas/auto/prompts/<id>.md` 与 `.json`、返回 `written:true`；响应 `{draft, written}`。`draft` 关键字段：`id`、`prompt`、`hash`（prompt UTF-8 的 SHA-256）、`scope`（排序去重的 blocked finding 文件）、`evidenceHash`（evidence pretty JSON SHA-256）、`generatedAt`、`blockers` / `gaps` / `unknowns` 等。草稿由确定性模板生成，**无 LLM**；只含 blocked 且带 file 的 finding；从不写 active prompt、不运行 agent。
- **Apply** `POST /api/auto/apply`：`{id, hash}` 必须匹配已保存草稿；成功写 `.autoatlas/prompts/<id>.md` 与 `.applied.json`，返回 AppliedRecord（`kind:"autoatlas.auto_prompt_applied"`、`hash`、`evidenceHash`、`appliedAt`、`appliedBy:"atlas auto-prompt --apply"`、`activePrompt`、`draftPrompt`、`draftMetadata`）。hash 不匹配 / 未保存 / 证据 stale → 400 且不写；不运行 agent。
- **审批运行** `POST /api/auto/rewrite`：`approve` 必须是 `<id>:<hash>`，且该 draft 已 apply 到 active prompt、hash / evidenceHash 一致。其余字段可选：`agentCmd`（缺省回退后端 `ATLAS_AGENT_CMD` / `AUTOATLAS_AGENT_CMD`；都无则 400，不启动）、`maxAttempts`（默认 2；上限 5）、`maxTotalSeconds`（默认 900；上限 3600）、`maxChangedFiles`（默认 20；上限 200）、`runCommands`（默认 false）。运行**始终隔离**（`inPlace` 不可用）、禁止越界改动；产物在 `.autoatlas/runs/<runId>/`（workspace、run.json、summary.md 等），响应 `{completed:true, exitCode, runId, run, summary}`。同一 server 同时只允许一个 rewrite（409）；参数 / 未 apply / hash 不匹配 → 400；运行期错误 500 可带 runId。无自动重试、无取消、无进度流。

---

## 4. 离线演示

- 直接打开 `studio/index.html`（`file://`）或静态托管 `studio/`；不请求 `/api/*`，使用 `demo-state.js` 内置的 polyglot-demo 数据（15 模块 / 多语言 / 9 findings / 8 blocking + 1 advisory）与浏览器端 mock compile。标题栏显示「离线演示」chip；真实 server 请求失败回退时说明原因，`/api/compile` 失败不会偷偷回退 mock。
- mock compile 复刻 `src/structure.rs` 的桶顺序（extract → rename → move → forbid）、去重、`T01…` 编号、`dependsOn` 轻量规则、warnings 与 summary 形状；Prompt 原文明确标注 offline demo、不读源码、不含真实行号上下文；计划与 Prompt 都标「离线模拟」。
- 离线不能打开 / 编辑真实文件（标签显示不可用说明，不创建 textarea、不写任何内容）；`Ctrl+P` 仍可浏览 `projectMap.files`。画布、结构 ops、mock compile、Prompt、quality.yaml / assessment.json 只读视图可用；证据链 / 人审 / Auto Rewrite 需要本地引擎 evidence，不显示、不请求。
- 离线 mock 与真实 Rust 编译器不是同一实现；后端结构行为变更时需同步 `demo-state.js`。

---

## 5. 界面语言（中文 / English）

- **切换**：顶栏右侧语言选择器 **`#lang-select`**（`.lang-switch`，原生 `<select>`，选项 `中文` / `English`）；`change` 立即生效，不刷新页面、不重渲染、不重发请求，保留当前选择 / 草稿 / applied / run 结果等状态。键盘可聚焦操作。
- **默认与持久化**：优先读 `localStorage['autoatlas.lang']`（`zh` / `en`）；没有值时按 `navigator.language`：以 `zh` 开头 → 中文，其他（en / fr 等）→ English，空 / 缺失 → 中文。默认判定不写 localStorage；用户切换后才写。刷新后保持所选语言。
- **同步**：`document.documentElement.lang` 为 `zh-CN` / `en-US`；`document.title` 副标题为 `— 结构蓝图工作台` / `— Structural Blueprint Workbench`（repo / 文件名保持原文）；`meta[name=description]` 同步本地化。
- **实现**：`studio/i18n.js` 在 `app.js` 前加载；`window.AutoAtlasI18n` 提供 `getLang / setLang / t / apply / translateString` 等。运行时使用 **1,035 条 zh→en 词条 + 12 条动态模板规则** 遍历 DOM 文本与 `title / placeholder / aria-label / aria-description / alt / aria-valuetext / content`，并用 MutationObserver 处理动态渲染；切回中文时恢复原文。无需构建、零网络、无外部依赖。英文词典由离线机器翻译 + 术语 / override 校对整理，**非专业母语本地化**。
- **翻译范围**：Studio 自身静态与动态 chrome 均本地化——顶栏 / 菜单 / 工具栏 / Project 树 / 画布与 Inspector / Problems / 证据链 / run 选择与对比 / 人审 / Auto 三步骤 / 文件编辑 / 查找替换 / 冲突与历史 / 结构操作 / 对话框 / 快捷帮助 / 错误前缀 / toast / 空态 / tooltip / aria 等。
- **不翻译（保留原文）**：`demo-state.js` 数据、Prompt 原文、`pre / code / textarea` 内容、JSON 与 evidence 原始字段、路径 / 文件名 / repo、finding message / evidence、你输入的备注与命令、后端错误与 summary 原文。错误提示的 chrome 前缀会翻译，原文保留在后面。`pre / code / textarea` 的 UI 属性（placeholder / aria-label / title）属于 chrome，仍会翻译。
- **扫描结论**：英文模式下 8 个核心状态（初始预览、保存、apply、语言切回、run 结果、evidence、人审保存、刷新）全 DOM 文本 + 上述属性扫描：**UI 中文残留 0**；唯一允许的 CJK 是语言选项 `中文` 本身。菜单（File / Edit / View / Build / Help）、快速打开、操作指南、文件编辑器、`Ctrl+F` 查找条的扩展扫描：**UI 残留 0**。中文模式下界面保持原文，未出现翻译 key 泄漏。
- **已知边界**：词典为页面级动态本地化，不是完整 ICU / 复数 / 日期 locale 框架；时间戳、数字、文件名按数据原样显示。未做 RTL、其他语言、跨 tab 的 storage 同步、屏幕阅读器逐语言验收；部分长句由机器翻译产生，可能略显生硬。语言切换不会翻译已输入文本。

---

## 6. 视觉设计

JetBrains New UI Dark：扁平面板 + 1px 分隔线 + 克制蓝，6px 卡片圆角 / 8px 面板，细而清晰的字号（UI 12–12.5、辅助 10.5–11.5、代码 12/20 等宽），高信息密度；无渐变、无阴影卡片（阴影仅用于弹层 / tooltip / dialog / toast）。

| 类别 | 主色值 | 用途 |
|---|---|---|
| 表面 | `#1e1f22` / `#2b2d30` / `#232528` / `#2d2f33` | 编辑器 / 面板 / 内嵌块 / 菜单 |
| 交互 | hover `#35373b`、pressed `#3d4046`、selected `#2e436e`、card-selected `#273246` | 悬停 / 按下 / 选中 |
| 描边与焦点 | `#393b40`、`#43464c`、焦点 `#5c95ff` | 面板 / 控件 / focus ring |
| 文本 | `#dfe1e5`、`#bcbec4`、`#8c9199`、`#6f747c` | 四级层次 |
| 强调 | `#3574f0`（hover `#4682fa`、pressed `#2c63d4`、文本 `#8ab4ff`） | 主按钮 / 选中边 / tab / focus |
| 语义 | 红 `#f75464`、琥珀 `#e5b14a`、绿 `#5fb865` | 阻断 / 警告 / 通过；始终配图标或文字 |

- **字体**：不打包、不联网；UI 栈优先 `Inter / Segoe UI Variable Text / Segoe UI / Microsoft YaHei UI / system-ui`；等宽栈 `JetBrains Mono / Cascadia Mono / Cascadia Code / Consolas`。
- **布局**：标题栏 34px、菜单栏 25px、主工具栏 38px；Project 200px（宽屏 214）、Inspector / Atlas 296px（宽屏 308）；Problems 默认 142px、可拖 96px–56vh；状态栏 24px；左右 rail 34px；画布按顶层目录分区成列，卡片 6px 圆角，列间距 14px，最大宽 1300px 居中。可拖分隔条调整面板宽度（168–430 / 236–480），可收起面板。
- **状态**：卡片 hover / selected 蓝框 / focus-visible 2px / 拖放绿框 / ghost 绿色虚线；模式横幅（禁止红 / 允许绿 / 移入蓝）；依赖边循环红实线、边界红虚线、选中关联加亮并显示 tag；滚动条 10px；画布淡点阵；过渡 0.1–0.16s；`prefers-reduced-motion` 全关；图标为 `index.html` 内联 SVG symbol，favicon data URI，无外部请求。
- **弹窗与编辑**：文件编辑器 gutter 56px / 行高 20px / 等宽 12.5px；错误 banner 红；快速打开面板 596px 居中；原生动 dialog 可拖标题栏、双击复位、6px 视口 clamp；菜单 max-height 可滚；toast 位于右下，`aria-live=polite`。

---

## 7. 截图索引

演示夹具为 `polyglot-demo`（15 模块、多语言、8 blocking + 1 advisory）与最小 2 文件循环夹具；以下文件均位于 [`screenshots/`](screenshots/)。截图记录当时的功能状态；实际数据、文件路径与你的项目为准。

| 截图 | 内容 |
|---|---|
| [01-overview-1280x800.png](screenshots/01-overview-1280x800.png) | 主界面总览（1280×800）：Project 树、多语言模块画布、Inspector、Problems。 |
| [02-pending-ops.png](screenshots/02-pending-ops.png) | 待确认结构操作列表、目标模型提示、编译按钮计数。 |
| [03-build-plan.png](screenshots/03-build-plan.png) | 构建计划：任务 DAG / 任务卡、scope、warning 与 summary。 |
| [04-real-prompt.png](screenshots/04-real-prompt.png) | 真实编译生成的 Prompt 标签：等宽、行号、Markdown 着色、复制。 |
| [05-quality-yaml.png](screenshots/05-quality-yaml.png) | 只读 `quality.yaml` 标签（来自 `state.config`）。 |
| [06-offline-demo-plan.png](screenshots/06-offline-demo-plan.png) | 离线演示的 mock 构建计划（标注离线模拟）。 |
| [07-offline-demo-prompt.png](screenshots/07-offline-demo-prompt.png) | 离线模拟 Prompt：明确不读取源码、无真实行号上下文。 |
| [08-file-editor.png](screenshots/08-file-editor.png) | 文件编辑器：行号、状态、定位 / 保存、面包屑。 |
| [09-file-editor-dirty.png](screenshots/09-file-editor-dirty.png) | 未保存状态：dirty 点、保存按钮、行号同步。 |
| [10-unsaved-dialog.png](screenshots/10-unsaved-dialog.png) | 关闭未保存标签的确认对话框（取消 / 不保存 / 保存）。 |
| [11-quick-open.png](screenshots/11-quick-open.png) | `Ctrl+P` 快速打开：过滤、高亮、计数与键盘提示。 |
| [12-desktop-window.png](screenshots/12-desktop-window.png) | 桌面样式外观（浏览器中注入 Tauri mock）：窗口按钮与标题栏。 |
| [13-real-tauri-window.png](screenshots/13-real-tauri-window.png) | 真实 Tauri 桌面窗口：模块、Inspector、窗口控件。 |
| [14-real-tauri-file-editor.png](screenshots/14-real-tauri-file-editor.png) | 桌面窗口中的文件编辑器（真实读取 / 保存）。 |
| [15-view-menu.png](screenshots/15-view-menu.png) | 视图菜单：面板开关、Alt 快捷键、只读标签、重置项。 |
| [16-sidebars-resized.png](screenshots/16-sidebars-resized.png) | 拖宽后的 Project / Inspector 面板与已打开文件。 |
| [17-unsaved-dialog-dragged.png](screenshots/17-unsaved-dialog-dragged.png) | 拖动未保存确认对话框后的位置（标题栏拖动 / 双击复位）。 |
| [18-window-menu-tauri.png](screenshots/18-window-menu-tauri.png) | 桌面样式外观的「窗口」菜单：最小化 / 最大化 / 关闭。 |
| [19-rewrite-passed.png](screenshots/19-rewrite-passed.png) | 执行改写对话框结果：passed、exitCode、finalVerdict、changedFiles、summary。 |
| [20-rewrite-violation.png](screenshots/20-rewrite-violation.png) | violation 结果：策略违规、越界文件、退出码与摘要。 |
| [21-rewrite-inplace-dirty.png](screenshots/21-rewrite-inplace-dirty.png) | 原位运行前检测到未保存文件，阻止提交并提示。 |
| [22-rewrite-inplace-restored.png](screenshots/22-rewrite-inplace-restored.png) | 原位运行 violation + `restored:true`：回滚结果与摘要。 |
| [23-rewrite-running-spinner.png](screenshots/23-rewrite-running-spinner.png) | 改写运行中状态：控件禁用、进度文案、不可取消。 |
| [24-conflict-dialog.png](screenshots/24-conflict-dialog.png) | 保存冲突对话框：路径、base / current hash、三种选择。 |
| [25-conflict-overwrite-saved.png](screenshots/25-conflict-overwrite-saved.png) | 用本地内容覆盖后的保存结果与备份提示。 |
| [26-history-dialog.png](screenshots/26-history-dialog.png) | 历史版本列表：时间、大小、路径与恢复按钮。 |
| [27-history-restored.png](screenshots/27-history-restored.png) | 恢复历史版本后的编辑器状态与提示。 |
| [28-search-replace.png](screenshots/28-search-replace.png) | 当前文件查找 / 替换条：匹配计数、上一个 / 下一个、Aa、替换当前 / 全部。 |
| [29-node-audit.png](screenshots/29-node-audit.png) | 模块审计徽标（blocked / advisory / pass）与 Inspector 证据摘要。 |
| [30-evidence-chain.png](screenshots/30-evidence-chain.png) | 展开的审计证据链：finding → evidence events 真实字段。 |
| [31-run-before-after.png](screenshots/31-run-before-after.png) | 证据范围 / run 选择器与真实 before / after 对比。 |
| [32-human-review.png](screenshots/32-human-review.png) | 人工审阅：当前状态、备注、四状态草稿按钮、保存。 |
| [33-auto-prompt.png](screenshots/33-auto-prompt.png) | 证据驱动草稿预览与审批表单（长表单完整视图）。 |
| [34-auto-approved-run.png](screenshots/34-auto-approved-run.png) | 批准运行后的结果与自动选中的新 run / before-after。 |
| [35-auto-guide.png](screenshots/35-auto-guide.png) | 三步骤向导：Step 1 审阅草稿首屏（中文）。 |
| [36-auto-guide-run.png](screenshots/36-auto-guide-run.png) | 三步骤向导：applied Step 3，批准与运行区（中文）。 |
| [37-english-evidence.png](screenshots/37-english-evidence.png) | English 界面：证据链 / run 对比 + 英文人审 toast（1280×800）。 |
| [38-english-auto.png](screenshots/38-english-auto.png) | English 界面：Auto 向导 applied Step 3 首屏（语言选择器、高级限制、批准与 Run）。 |

---

## 8. 当前验证结论

下列为当前回归基线（本地临时 CDP / Edge headless 脚本，未随仓库提交；脚本以真实 HTTP 与最小夹具加 fake agent 运行；不是 CI 门禁或对任意项目的保证）。结果只表示对应场景通过：

| 场景 | 结果 |
|---|---|
| Auto 向导真实链路（preview → save → apply → approve → run，fake agent，真实 HTTP，1280×800） | **auto-flow 30/30** |
| Auto 向导 stub：错误 / 竞态 / limits / stale / 离线 | **auto-stub-flow 47/47** |
| 真实 demo 自动草稿探针（8 blockers / 5 scope，保存 + apply，无 agent / 无 runs） | **auto-demo-probe 4/4** |
| English 真实链路：`#lang-select` 默认 / 持久化 / 状态保持、auto 向导、run、evidence、真实人审、toast | **i18n-en-flow 25/25** |
| 默认语言（en-US / zh-CN / fr-FR / navigator 空） | **i18n-defaults 4/4** |
| 英文残留 CJK 扫描：8 个核心状态全 DOM + 属性；菜单 / 快速打开 / 帮助 / 编辑器 / 查找条扩展 crawl | **UI 残留 0**（唯一允许 CJK = 语言选项「中文」） |
| Evidence 链（真实 demo，15 模块 / 证据链 / run selector） | **evidence-flow 36/36** |
| Runs / before-after 对比（真实 run） | **runs-flow 17/17** |
| 人工审阅（真实 POST /api/review、磁盘持久化、四种状态） | **review-flow 28/28** |
| 其它已有回归最近结果 | file-flow 97/97、polish-flow 147/147、final-reg 22/22、file-offline 16/16 |

- 静态检查：`node --check studio/app.js studio/demo-state.js studio/i18n.js` 通过。
- 真实链路使用本机 `atlas.exe studio`（v0.3.0，回环端口）+ 临时项目副本 + fake Node agent；没有使用真实 LLM agent，也没有对真实业务仓库做写入测试。
- English 文案覆盖成功 / 失败提示的共享渲染路径与初始全 DOM 扫描；未单独为英文跑完整 auto-stub 的每个失败 / 竞态分支。其余未覆盖项见 [§9](#9-已知限制)。

---

## 9. 已知限制

**画布 / 结构重做**

- 画布是确定性的分区列布局，不是自由拖拽节点图：模块不能拖动改坐标；无缩放 / 小地图 / 框选 / 多选模块；分区按顶层目录划分，同目录混语言时只按该目录第一个文件着色。
- 跨分区依赖用卡片后方曲线，可能被中间卡片遮挡；同区边过多时可能共用轨。finding ↔ 模块归因是前端启发式（路径字符串出现在 fingerprint / message / evidence 中即涉及）。
- 没有 redo 栈（只有单删 / 撤销最后一笔 / 清空）；待确认操作不持久化、不导出 ops 文件；重新载入会清空待确认项。没有合并模块、symbol 级操作。
- `allowEdge` / `lockContract` 只产生 warning，不生成代码任务；空任务计划会说明。
- 离线 mock 仅模拟结构编译的排序 / 去重 / dependsOn / warnings，不读源码、不含真实 Prompt 上下文；与 Rust 实现不是同一份代码。

**文件编辑 / 查找替换 / 冲突与历史**

- 编辑器是轻量 `<textarea>`：无语法高亮 / 自动缩进 / 括号匹配 / 多光标；`Tab` 固定插两个空格，`Shift+Tab` 不反缩进；保存时 textarea 的换行为 LF。无自动保存；无外部编辑器 dirty 检测；切换文件保留未保存内容。
- 只支持仓库内已存在 UTF-8 文本，单文件 / 单次 ≤2 MB；不能新建 / 删除 / 重命名磁盘文件。保存 / 恢复后不自动重跑分析或让计划过期。
- 冲突只在保存时发现（无 watcher / 轮询）；不提供 diff / 三方合并，只有整文件「取消 / 重新载入磁盘版本 / 用我的内容覆盖」。覆盖是显式动作，无额外 undo；重新载入会丢失未保存本地编辑（除非已有备份）；文件 watcher 不存在。
- 历史备份由后端在真实覆盖前自动产生（每文件最近 20 个）；没有预览 / diff / 删除 / 批量恢复 / 分页；从未被改写或未产生备份的文件没有历史。
- 查找 / 替换是当前文件的内存字面量操作：非正则、非重叠、单行输入（不能查换行）、无全项目搜索 / 全量高亮叠层；直接赋值改 `textarea.value` 后原生 `Ctrl+Z` 不保证能撤回替换（保存前可核对，历史备份仅在写入时生成）；只高亮当前匹配。
- 拖拽浮窗仅指针（无键盘移动浮窗）；偏移只存在当前页面会话。

**证据链 / run 对比 / 人审**

- Evidence 依赖后端 `GET /api/evidence`；证据不合法或失败时清空证据、显示非致命错误并保留重试，不保留过期状态、不编造。没有自定义 run 名输入；runs 列表只读。
- 对比只渲染真实记录的 `attempt_before_after` / `attempt_sequence` 字段；没有记录的快照 / 文件 diff / patch 文本不显示，不推断。部分 `violation` run 的 `finalVerdict` 可能仍是上次验证的 PASS，UI 以 status / stopReason / policyViolations 为准并同时原样显示 finalVerdict。
- 人审仅模块节点可编辑；finding 级 review 只读；不提供 root / attempt 审阅。审阅只是本地备注，不是签名 / 身份认证；无用户、权限、审计链、版本历史；多标签 / 多人并发 last-write-wins。草稿按 nodeId 保存在页面内存，刷新 / 重置会清空；成功保存只更新对应节点，不改变 gate。
- 徽标 / 节点按 `node.id → node.path → node.label` 匹配；找不到显示 unmatched；额外 synthetic 节点没有画布卡片。gaps 列出整个 bundle，按相关 / 全局 / 其它标注。

**Auto 向导 / 执行改写**

- 自动草稿无 LLM：确定性模板；只有 blocked 且带 file 的 finding 进入 scope / blockers；无 blocker 或 blocker 无合法 file 时 400 并显示原文；advisory / gaps / unknowns 不会变成 blocker。C3 类「AI 生成 / 改写 prompt」不提供。
- 三步骤严格显式：自动请求只有只读草稿预览；保存、apply、批准、运行都由你逐次点击。approval 是本地确认，不是身份 / 签名，不是一次性 token；相同 hash + 同 evidence 可重复运行，每次产生新 run；证据或 hash 改变后原有 saved / applied / approval 失效，需重新预览、保存、apply、批准。批准勾选在每次预览 / 保存 / apply / run 开始与结束 / 重载后清空。
- `<details>` 的展开状态不持久：重渲染后回到默认收起（prompt、gaps、AppliedRecord、高级限制、边界说明）；输入值保存在内存，重渲染后 advanced summary 反映当前值。整页 reload 不恢复页面内 saved / applied / approval 状态（磁盘上的草稿 / active / applied 文件仍在）。
- 运行同步阻塞、无进度流 / SSE / 取消 / 超时中止；运行中刷新或关闭页面会丢失当前 UI 等待与结果（磁盘上已完成的 run 仍在）。没有后台轮询或自动重试。界面不校验 agent 命令是否存在 / 可执行；agent 以本机权限运行，隔离 workspace 不是安全沙箱。没有密码 / 角色 / 多用户隔离。
- Auto 向导始终 isolated、有界，不能 in-place；不自动合并、不 commit / push、不自动修复 CI。运行结果可能是 exitCode 1（已完成但验证未过），需结合 status / finalVerdict 等判断，不能把 exit 0 单独当 gate PASS。`runCommands` 默认关，开启会执行项目配置的外部验证命令。
- 直接改写 `/api/rewrite`（Prompt 标签）可选原位 `--in-place`：有 dirty 标签时阻止，但不检测未在 Studio 打开的文件 / 外部编辑；`passed` 后的改动直接写源项目，snapshot 回滚只在失败 / 违规 / 超预算时尝试。该表单不暴露后端全部参数（timeoutSecs / maxTotalSeconds / maxChangedFiles / noBaseline / allowOutOfScope / runId）；`agentCmd` 必填。Auto 向导与直接改写都依赖外部 agent；Studio 不内置、不安装、不验证任何 agent。
- 同一 server 同时只允许一个 rewrite（409）；直接改写的 inPlace 完成后重载可能需要确认，隔离运行不重载源项目。

**界面 / 语言 / 可访问性**

- 英文是离线机器翻译 + 术语 override 的草稿，不是专业母语终校；长句 / 动态混合模板可能出现略生硬、重复词或间距瑕疵（例如审阅徽标可能出现 `Unreviewed unreviewed`）。词典 / 规则为 DOM 本地化，不是完整 ICU：日期、时间、数字、复数不 locale 化；未做 RTL / 其他语言；跨 tab `storage` 事件未监听，private / 禁用 localStorage 时切换只在当前页生效；默认判断只看 `navigator.language` 的 `zh*` 前缀。未逐一验证每个隐藏 dialog 失败态、未做英文 auto-stub 全套；扫描结论仅覆盖已测核心状态与已测交互。
- 数据原文有意保留：Prompt、代码 / pre / textarea、JSON、路径 / 文件名、repo、用户输入、finding message / evidence、后端错误 / summary 不翻译；若后端 / demo 返回中文数据，英文模式会原样显示。语言切换不翻译已输入文本。
- 浏览器实测仅 Chromium / Edge（headless）；Firefox / Safari / 移动端 / 触摸 / IME / 高对比度 / 屏幕阅读器未验证；未做完整 ARIA 审计；浮窗拖动仅指针。字号与对比度按暗色主题设计，无浅色主题。
- 数据展示范围：`assessment.gates / dimensions / unknowns` 未在 Studio 单独展示（quality.yaml / assessment.json 只读标签保留原始内容）；`project.map.json` / `report.md` / `passport.md` 等未提供只读标签；Problems 表头固定三列，窄屏下长路径可能被截断。截图中的 demo 数值、路径与 run id 仅用于说明界面状态。
- 安全：写入 HTML 的 state / plan / prompt / 文件内容均经转义；文件内容仅写入 `textarea.value`；user 输入不拼 HTML。除显式保存、编译 / 写入工作流的后端操作、以及用户触发的 rewrite 外，UI 不做本地持久化（面板宽度、树展开、语言选择存 localStorage）。

---

## 10. 延伸阅读

- [AutoAtlas 项目 README](../README.md) · [English project README](../README.en.md)
- [完整安装与使用（USAGE）](../docs/USAGE.md) · [桌面发行说明](../docs/DESKTOP_RELEASE.md) · [桌面壳 README](../desktop/README.md)
- [Auto Rewrite 协议](../docs/AUTO_REWRITE.md) · [Auto Prompt 说明](../docs/AUTO_PROMPT.md) · [证据链 schema](../docs/EVIDENCE_CHAIN.md)
- [Before / After 变更证明](../docs/CHANGE_PROOF.md) · [信任基线与基准](../docs/TRUST_BENCHMARKS.md) · [已知缺口清单](../docs/GAP_LIST.md)
- [文件安全](../docs/FILE_SAFETY.md) · [质量门禁](../docs/QUALITY_GATES.md) · [结构策略](../docs/STRUCTURE_POLICY.md)

本 README 描述当前 Studio 界面；API / 证据 schema / 安全模型以实现与上述文档为准。
