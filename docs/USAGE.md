# AutoAtlas 使用指南：3 分钟上手（Windows x64 preview）

> **中文** | [English](en/USAGE.md)
> 面向已经装好 `atlas` 的人；安装/卸载/离线见 [INSTALL.md](INSTALL.md)。
> 版本：**v0.3.0-preview**。除特别说明外，命令都在**你的项目根目录**执行；`atlas <cmd> [PATH]` 的 `PATH` 默认 `.`。
> 状态：preview、二进制未签名；下文对未实现/未实测的部分明确标注。

## 0. 先确认能跑

```powershell
atlas --version      # atlas 0.3.0
atlas --help
```

一键安装后若提示 `atlas` 不是可识别的命令：开一个**新终端**（让 User PATH 生效）；或改用完整路径 `& "$env:LOCALAPPDATA\AutoAtlas\bin\atlas.exe" --version`；或 `InstallDir` 用了自定义目录时换成你的路径。

## 1. 最常用的命令（零配置）

| 我想… | 命令 | 退出码 |
|---|---|---|
| 看当前仓库的质量结论 | `atlas audit .` | `0` 通过（PASS / PASS_WITH_ADVISORY）· `1` BLOCKED 或 UNKNOWN（fail closed）· `2` 用法/执行错误 |
| 拿机器可读的结果 | `atlas audit . --json` | 同上（stdout 只有一个 JSON，`kind: "autoatlas.audit"`） |
| 看证据链 | `atlas evidence . --json` | `0` 成功产出（即使 verdict 是 BLOCKED/UNKNOWN）· `2` 缺/坏输入 |
| 生成可分享 badge | `atlas badge . --out docs/badge.svg` | `0` 成功写出（即使 BLOCKED）· `2` 错误；**不是门禁** |
| CI 门禁 | `atlas gate .` | `0` / `1` / `2`（同 audit 语义） |
| 打开图形工作台 | `atlas studio .` | 服务常驻，`Ctrl+C` 停止 |

### 1.1 `atlas audit .` —— 一条命令给出结论

```powershell
atlas audit .
atlas audit . --json
atlas audit examples/polyglot-demo
```

- **零配置**：不需要先 `atlas init`；默认只做静态评估，**不执行** `.autoatlas/quality.yaml` 的 `commands:`，不联网；遵守已有 baseline。
- 会写 `.autoatlas/` 工件（`assessment.json`、`project.map.json`、`assessment.sarif`、`passport.md`、`report.md`、`dependency.graph.json`、`structure-plan.json` 等）——这是后续 `evidence`、`badge --from-json`、`auto-prompt` 的输入。
- 输出形态（仓库自带 `examples/polyglot-demo`，故意埋了循环依赖与边界违规）：

  ```text
  AutoAtlas Audit — polyglot-demo
  Verdict: BLOCKED
  blocking: 8  advisory: 1  cycles: 4  boundary: 4  unresolved: 0  languages: 4
  ```

  退出码 `1` 是预期。干净仓库应 `PASS` / exit `0`。
- PowerShell 里用 `$LASTEXITCODE` 看退出码。`--json` 时 stdout 只有一个紧凑 JSON，退出码仍按 verdict。
- 想调规则/阈值：`atlas init .` 会生成 `.autoatlas/quality.yaml`（`--force` 覆盖已有文件）。不改也能直接跑。

### 1.2 `atlas evidence . --json` —— 只读证据链

```powershell
atlas evidence . --json
atlas evidence . --out .autoatlas/evidence.json
atlas evidence . --json --run <run-id>
```

- 只读投影已有的 `.autoatlas/assessment.json` + `.autoatlas/project.map.json` 为 `autoatlas.evidence` v1：模块 → finding → 证据事件，另有 `gaps[]` / `unknowns[]`。**不重分析、不跑 commands、不改 verdict、不写 assessment**；`--out <file>` 是唯一写操作。
- 缺输入或坏 JSON → exit `2`（先跑 `atlas audit .`，或 `atlas assess .` / `atlas analyze .` 生成 artifacts）。
- 成功产出即 exit `0`，**即使 verdict 是 BLOCKED / UNKNOWN**——它是汇报器不是门禁。
- `--run <id>` 额外读 `.autoatlas/runs/<id>/run.json`，投影该 rewrite run 的 attempts 与真实 before/after comparisons（旧 run 没有快照时回退 attempt 序列，不补造 diff）；run id 只允许单个目录名。
- 完整字段/语义：[docs/EVIDENCE_CHAIN.md](EVIDENCE_CHAIN.md)。

### 1.3 `atlas badge . --out docs/badge.svg` —— 可分享徽章

```powershell
atlas badge . --out docs/badge.svg
atlas badge --from-json .autoatlas/assessment.json --out docs/badge.svg
atlas audit . --json | atlas badge --from-json - --out docs/badge.svg
```

- 确定性 shields 风格 SVG：左段 `AutoAtlas`、右段 `<VERDICT> · <N> blocking`，按 verdict 配色；本地渲染、无网络、无时间戳或随机 id；同一输入重复生成字节稳定。
- 不给 `--out` 时输出到 stdout；给 `--out` 时自动创建父目录。
- 从已有 JSON 重渲染：`--from-json <FILE|->` 接受 `atlas audit --json` 的紧凑 JSON 或完整 `assessment.json`；`-` 读 stdin。输入按 BOM 识别 **UTF-8（可带 BOM）或带 BOM 的 UTF-16LE/BE**（无 BOM 按 UTF-8）。PowerShell 5.1 的 `>` 会写 UTF-16LE BOM，`badge --from-json` 能读；其它工具消费时请自行注意编码。
- **`badge` 是渲染器：成功写出即 exit `0`（即使 verdict=BLOCKED），出错 exit `2`。门禁请看 `audit` / `gate`。**
- 在 README 里用 Markdown 图片语法引用 `docs/badge.svg` 即可（alt 文本自定）；本仓库不提供在线徽章服务，也不预置该文件。

## 2. Atlas Studio（图形工作台）

> **推荐：Lite 安装（`-Lite`，约 3.5 MB）自带的浏览器 Studio**——只需要 `atlas` CLI（CLI zip 内含 `ui\` 网页资源），**不需要桌面壳，也不需要 WebView2**。完整安装（默认 Full，约 19.4 MB）额外提供可选的原生桌面窗口。

### 2.1 轻量模式：`atlas studio . --open`（推荐）

在项目目录：

```powershell
atlas studio . --open               # 启动浏览器 Studio，并自动用默认浏览器打开 http://127.0.0.1:4317/
atlas studio . --open --port 4320   # 换端口
atlas studio .                      # 不自动开浏览器：只启动服务并打印 URL
```

- `--open`：起服务后自动打开默认浏览器（Windows 已实测：起服并拉起默认浏览器；macOS 用 `open`、Linux 用 `xdg-open`，本 preview 未实测）。自动打开失败会打印 `warning: could not open the default browser ...; open <url> manually`，**手动打开终端打印的 URL** 即可（默认 `http://127.0.0.1:4317/`）；`--port` 可换端口。
- 若报 `unexpected argument '--open'`：你的二进制是旧版本，用 `atlas studio .` 并手动打开它打印的 `http://127.0.0.1:4317/`，或重装当前 release。
- 服务只监听回环地址 `127.0.0.1`；`Ctrl+C` 停止。用 CLI zip 自带的 `bin\ui\` 静态资源：**不需要源码仓库、不需要 WebView2**。
- 浏览器版与桌面版是同一套 Studio 界面（下方「能做什么」两者都适用）。

### 2.2 可选：完整安装的桌面窗口（Full）

- 完整安装（默认，不带 `-Lite`）额外装 `studio\`：`autoatlas-desktop.exe` + `WebView2Loader.dll` + `ui\`。只需浏览器 Studio 就用 `-Lite`（推荐，省约 15 MB 下载）；要独立原生窗口/离线桌面应用再装 Full。
- 启动（传项目路径）：

  ```powershell
  & "$env:LOCALAPPDATA\AutoAtlas\studio\autoatlas-desktop.exe" D:\path\to\your\project
  # 或：$env:AUTOATLAS_PROJECT_ROOT = "D:\path\to\your\project"; & "$env:LOCALAPPDATA\AutoAtlas\studio\autoatlas-desktop.exe"
  ```

  需要 Microsoft Edge WebView2 Runtime；`autoatlas-desktop.exe` 与 `WebView2Loader.dll` 必须同目录。桌面壳会从 4317 起探测空闲回环端口并内嵌同一个 Studio 服务；项目路径用第一个参数或 `AUTOATLAS_PROJECT_ROOT` 指定（未指定时默认指向构建机的示例仓库，通常不存在）。
- **随包 UI 资源**：CLI zip 与 Studio zip 都内置 `ui\` 网页静态资源（安装后为 `bin\ui\` 与 `studio\ui\`）；`atlas studio .` / 桌面壳会使用可执行文件同目录的 `ui\`（在 `$env:AUTOATLAS_STUDIO_DIR` 与 `<项目>\studio` 之后优先于源码路径），不需要源码仓库、不需要联网即可使用。也可用 `$env:AUTOATLAS_STUDIO_DIR` 显式指定含 `index.html` 的目录。Lite 只有 `bin\ui\`，没有 `studio\`。
- **能做什么**（详见 [studio/README.md](../studio/README.md)、[desktop/README.md](../desktop/README.md)）：
  - 依赖图 / 模块卡片上的审计徽标（blocked / advisory / pass / unknown / not_run + finding 数）；Inspector 里 module → finding → 证据事件、gaps；
  - run 选择器与**真实** before/after comparisons（只显示记录值；没有快照就标 "not recorded"，不伪造 diff）；
  - 人工审阅：approved / rejected / needs_work / unreviewed + note → `.autoatlas/reviews.json`；**只记录，不改变 gate verdict / findings / badge**；
  - **证据驱动草稿 / Auto Rewrite（`#auto-section`）**：证据加载且选中模块后，Inspector 里只读预览 `POST /api/auto/draft {write:false}`（id / hash / evidenceHash / blockers / scope / gaps / unknowns / 完整 prompt；确定性、无 LLM，不写盘不跑 agent）→ 显式「保存草稿」（只写 `.autoatlas/auto/prompts/`）→ 显式 apply（需精确 hash；才复制为 active prompt）→ **显式勾选批准**并填写 agent 命令与上限后才 `POST /api/auto/rewrite` 启动隔离 run。不勾选 / 不填命令就不会启动任何 run；详见 [docs/AUTO_PROMPT.md](AUTO_PROMPT.md) 与 [studio/README.md](../studio/README.md)；
  - 文件树 / `Ctrl+P` 打开真实源文件并编辑保存（`baseHash` 冲突时 409 对话框、历史版本恢复、查找替换）；
  - 结构重做（禁止/允许依赖 → 提取/重命名/锁定 → 编译计划 → 任务 DAG / Prompt）与 Auto Rewrite 对话框。
- 浏览器版 `atlas studio .` 与桌面版都会真实读写你的项目（Prompt/任务产物写到 `.autoatlas/`；编辑器 `Ctrl+S` 会写回源文件）。拿不准时先用 git 保护工作区，或对临时副本试用。

## 3. 修 AI 写过的代码：先证据 → 再草稿 → 人工批准才执行

> 目标：让修复有明确 SCOPE、前后重新验证、预算与回滚。AutoAtlas **不内置 LLM**，也不替你合并/提 PR。

### 3.1 推荐闭环（`auto-prompt` → `auto-rewrite`）

**前提**：先在项目里跑过 `atlas audit .`（生成 `.autoatlas/assessment.json` 与 `project.map.json`），且存在**至少一个带文件的 blocking finding**。没有 blocker、只有 advisory、或 blocker 没有文件 → `auto-prompt` exit 2（不生成、不猜 SCOPE）。

1. **看草稿**（默认只读：不写任何文件、不跑 agent、不跑验证命令）：

   ```powershell
   atlas auto-prompt .
   atlas auto-prompt . --json            # 草稿 JSON 到 stdout
   ```

   输出给出 `id`（默认 `auto-<evidenceHash 前 12 hex>`）、`hash`（prompt sha256）、`evidenceHash`、verdict、blocking 数、scope、gaps，并打印激活命令。
2. **写草稿文件**（只写 `.autoatlas/auto/prompts/<ID>.md` 与 `<ID>.json`；active prompt 不动）：

   ```powershell
   atlas auto-prompt . --write
   atlas auto-prompt . --id my-fix --write
   ```

   同一 id 已存在会用本次新草稿/新 hash 覆盖草稿；`.autoatlas/prompts/`（active）绝不触碰。
3. **人读草稿 → 显式激活**（`--apply` 必须同时带 `--expect-hash <HASH>` 与 `--yes`；hash、草稿一致性或 evidence 过期都会拒绝）：

   ```powershell
   atlas auto-prompt . --apply <ID> --expect-hash <HASH> --yes
   ```

   成功输出 `AutoAtlas Auto Prompt - applied <ID>`；active prompt 为 `.autoatlas/prompts/<ID>.md`，applied 记录在 `.autoatlas/auto/prompts/<ID>.applied.json`。**这一步也不跑 agent。**
4. **显式批准并运行**（本地、隔离、有限预算；`--approve <ID>:<HASH>` 必须同时匹配当前草稿与已 apply 的 active prompt，且证据仍新鲜）：

   ```powershell
   atlas auto-rewrite . --approve <ID>:<HASH> --agent-cmd "<你的本地 CLI agent 命令>"
   # 例（仅命令形状示意，未对真实 agent 实测）：
   # atlas auto-rewrite . --approve auto-<12 hex>:<sha256> --agent-cmd "claude -p"
   ```

   - 默认：最多 **2** 次 attempt；总墙钟 **900s**（硬上限 3600）；最多改 **20** 个文件（硬上限 200）；`--run-commands` 才执行 `quality.yaml` 的 commands。
   - **永远隔离**：agent 在 `.autoatlas/runs/<run-id>/workspace` 的副本里改，原工作树不动；**没有** `--in-place` / `--allow-out-of-scope` / `--no-baseline` / `--sarif` / `--timeout-secs` / `--id` 这些旗标。
   - `--agent-cmd` 省略时回退环境变量 `ATLAS_AGENT_CMD`；两者都没有 → exit 2，**不启动 agent**（即使仓库已经绿也要求先给命令）。
   - 可选 `--max-attempts`、`--max-total-seconds`、`--max-changed-files`、`--run-commands`、`--json`（`--json` 直接透传 `run.json`）。
   - 退出码：`0` passed / already_green；`1` exhausted / violation / budget_exceeded 等；`2` error 或预检拒绝（不创建 run、不启动 agent）。
   - **CI 绝不调用 `auto-rewrite`**——它是本地人工工具。gate 判定 `passed` 不等于人工 code review；合并前请自己看 diff、跑项目测试。

> 记住顺序：**`audit` → `auto-prompt`（看/写草稿）→ `--apply --expect-hash --yes`（激活）→ `--approve ID:HASH`（批准执行）**。少任何一步都不会启动 agent。

#### 3.1.1 在 Studio 里走同一闭环（图形面板，推荐新手）

1. `atlas studio . --open` 打开 Studio（轻量安装的浏览器版即可；旧版本用 `atlas studio .` 并手动打开打印的 URL）。点一个模块（如 `ts/billing`）→ 右侧 Inspector 的 **AI 自动修复** 面板会把证据**只读预览**成确定性草稿（`POST /api/auto/draft {write:false}`；不写盘、不跑 agent）。
2. 检查 **hash / scope / blockers / gaps / 完整 prompt** → 点「保存草稿」（只写 `.autoatlas/auto/prompts/<id>.*`）→ 点「应用此草稿」（写 active prompt，仍不跑 agent）。
3. 填写 agent 命令与上限（默认 maxAttempts=2 / maxTotalSeconds=900 / maxChangedFiles=20；runCommands 默认不勾）→ **勾选「我已审阅并批准该 hash」** → 点「批准并运行」。只有这时才 `POST /api/auto/rewrite`，后端再校验 approve hash、active prompt hash 与 evidenceHash 完全一致；任何不一致/过期 → 400 且不启动 agent。
4. 完成后会自动出现新 run 并选中 → Inspector 里看真实 **before → after** 对比；原项目不改（isolated 副本）。**不会 in-place、不会 out-of-scope、不会自动合并/提 PR；CI 永不调用。**
5. 证据变了草稿会自动刷新为新的只读预览，旧的 saved/applied/approval 在 UI 清空并要求重新保存/apply/批准（stale）。Studio 不读回磁盘上的旧 saved/applied（reload 后需重新保存/apply）。

> 该面板仅在真实 API evidence 加载后显示；offline/demo 状态没有该面板。

### 3.2 手动/更宽松的闭环：`atlas rewrite ...`

```powershell
atlas rewrite . --agent-cmd "claude -p" --max-attempts 3 --timeout-secs 600
```

- 默认**隔离**：agent 改的是 `.autoatlas/runs/<run-id>/workspace` 副本，原项目不动；需要你审阅后自行合并。加 `--in-place` 才直接改原项目（先快照；失败/违规/超预算自动回滚）。
- 常用旗标：`--task <ID>`（第一轮使用 `.autoatlas/prompts/<ID>.md`）、`--max-attempts`（默认 3）、`--timeout-secs`（默认 600，单次 agent 超时）、`--max-total-seconds`（默认 1800，整 run 墙钟）、`--max-changed-files`（默认 50）、`--run-commands`、`--sarif <FILE>`（可重复）、`--allow-out-of-scope`、`--no-baseline`、`--id <RUN_ID>`、`--json`。
- Trust Guard：改 policy/baseline/structure-policy、超出 SCOPE、超预算 → fail closed（exit 1），记录在 `run.json` / `summary.md`；这是**事后检测 + 重新评估 + 回滚**，不是 OS 沙箱。
- `--agent-cmd` 只是把 prompt 写到其 stdin 的 shell 命令（Windows 经 `cmd.exe /D /S /C`）。真实 Claude Code / Codex 等未在本 release 实测；请确认你的 agent 从 stdin 读提示词、在给定工作目录改文件，或包一层自己的 wrapper。
- 其它入口：`atlas fix-prompt .`（把当前 blocking findings 转成带 SCOPE 的修复 prompt，`--print` 打印）、`atlas prompt . --goal "..." --module <m>` / `--scope <glob>`（生成任务卡 + 提示词）。
- 完整规则/Trust Guard/恢复： [docs/AUTO_REWRITE.md](AUTO_REWRITE.md)。

### 3.3 限制

- **不内置 LLM**：`auto-prompt` 是确定性草稿（纯字符串拼接；无网络模型、无生成式 API）；用外部 LLM 改写/润色 prompt 本身不在本版本内。
- 无内置模型、无自动合并/PR 自动化、无 token/成本预算、无强沙箱。Studio 的 `#auto-section` 走同一链路（只读预览→保存→apply→勾选批准→批准并运行），但仍是**本地申请制**：无登录/角色/权限/多签，批准不是身份签名；reload 后需重新保存/apply；运行是同步长 POST，无进度/取消。
- `auto-rewrite` 只接受 `--approve` 强制审批；不要试图在 CI 或无人值守脚本里调用。
- 真实 LLM agent 的修复效果未在本 release 评测；测试使用 Node 假 agent。

### 3.3.1 给一次修改开「证据证明」：`atlas proof` / `atlas proof verify`

`atlas proof` 把一次 rewrite run 的**已记录事实**（run 状态、verdict、attempts before/after 快照、changed files/scope/budget、已执行 command_check、gaps、prompt hash 与 artifact sha256）投影为一个 `autoatlas.change_proof` 文件；`atlas proof verify` 离线重算 `proofHash` 并检查内部一致性（防无意篡改）。

```powershell
atlas proof . --run <RUN_ID> --json --out .autoatlas/change-proof.json
atlas proof . --json            # 不传 --run 取 startedAt 最新 run
atlas proof verify .autoatlas/change-proof.json
# 合法 exit0；篡改/无效 exit1；不可读/用法错误 exit2
```

- **`verified=true` 只是「已记录的结果满足规则」**：run.status=passed、finalVerdict ∈ {PASS, PASS_WITH_ADVISORY}、policyViolations/outOfScopeFiles 空、budget.exceeded=false；缺一项或未记录 → `false + reason`。它**不代表证据完整、测试真的跑过或代码正确**。
- **不是签名、不是来源证明、不是重新验证**：没有身份/公钥/时间戳/透明日志；`verify` 只证明 proof 文件内部一致且未变，不重读仓库、不重跑 agent/命令。旧 run 缺 before/after → `null` + gaps，不伪造。
- 完整 schema / proofHash 算法 / 限制：[docs/CHANGE_PROOF.md](CHANGE_PROOF.md)。

## 4. 让 coding agent 先读 AutoAtlas：`atlas link .`

```powershell
atlas link .                 # 写/更新托管块到 AGENTS.md、CLAUDE.md、.cursor/rules/autoatlas.mdc
atlas link . --dry-run       # 只看 would-create / would-append / would-replace，不写；exit 0
atlas link . --check         # CI：有变化 exit 1，已是最新 exit 0，错误 exit 2；不写
atlas link . --json          # JSON 数组输出
atlas link --root D:\repo    # 与位置参数二选一
```

- 只动这三个目标文件的 AutoAtlas 托管块（缺失则创建，`.cursor\rules\` 等父目录一并创建）；块外内容逐字节保留；重复运行幂等。
- 详细块内容/格式/冲突处理：[docs/ATLAS_LINK.md](ATLAS_LINK.md)。

## 5. MCP：接入支持 MCP 的客户端

`atlas mcp --root <项目绝对路径>` 运行 **stdio** MCP server（由客户端启动进程、经 stdin/stdout 通信；不是 HTTP 服务、不监听端口）。客户端配置形状因软件而异，示例：

```json
{
  "mcpServers": {
    "autoatlas": {
      "command": "C:\\Users\\<you>\\AppData\\Local\\AutoAtlas\\bin\\atlas.exe",
      "args": ["mcp", "--root", "D:\\path\\to\\your\\project"]
    }
  }
}
```

已注册工具（以 `src/mcp.rs` 为准）：`atlas_get_project_map`、`atlas_get_dependency_graph`、`atlas_get_quality_passport`、`atlas_run_gate`、`atlas_generate_task_prompt`、`atlas_generate_fix_prompt`、`atlas_compile_structure`、`atlas_get_structure_policy`、`atlas_list_plans`、`atlas_list_rewrite_runs`。详见 [docs/MCP_TOOLS.md](MCP_TOOLS.md)。

> 本 release 对 MCP 只做了本地协议测试，**未对真实外部 MCP 客户端实测**。

## 6. CI：只跑只读/门禁命令，永不 auto-rewrite

```powershell
atlas audit . --json        # 机器可读 + 退出码：0 通过 / 1 BLOCKED·UNKNOWN / 2 错误；stdout 单个 JSON
atlas gate .                # 退出码同上；--quiet 更安静
atlas gate . --run-commands # 只有显式加它才执行 quality.yaml 的 commands:
atlas evidence . --json     # 成功产出 exit 0（即使 BLOCKED）；缺 artifacts exit 2
atlas link . --check        # 可选：托管块过期 → exit 1，已最新 → 0
```

- **`gate` 当前没有 `--json`**：机器可读请用 `atlas audit . --json`（`kind: "autoatlas.audit"`）或 `atlas evidence . --json`；门禁判定看 `audit` / `gate` 的退出码。
- `atlas audit . --json` 的 stdout 是单个 JSON；别把 stderr 混进去。PowerShell 5.1 的 `>` 写 UTF-16LE BOM，`badge --from-json` 可读；其它消费者请用 `atlas evidence . --out <file>`（UTF-8）或自己控制编码。
- **CI 中不要调用 `auto-rewrite` / `rewrite`**（它们会尝试启动 agent）。CI 也可以只跑 `gate`（可选 `--run-commands` / `--sarif`）。
- `atlas proof` / `atlas proof verify` 是「把一次已完成的 rewrite run 记录成 proof」与离线自校验工具，**不是新门禁，也不是签名**；门禁仍是 `audit` / `gate`（详见 §3.3.1）。
- 集成文档与示例 workflow：[docs/CI_AND_IDE.md](CI_AND_IDE.md)、[docs/AI_PR_GUARDIAN.md](AI_PR_GUARDIAN.md)、根目录 [action.yml](../action.yml)。
- 当前 CI 状态：本仓库的 `.github/workflows/ci.yml` 三个 job 已在 GitHub-hosted runner 通过（run **53312817758**，commit `ff2f09b`）：`build-test`（`ubuntu-latest`，1m39s）**290 passed / 0 failed / 27 suites**；`windows-smoke`（`windows-latest`，3m26s）**291 passed / 0 failed / 27 suites** + demo analyze/assess/gate 合约；`docs-check`（`ubuntu-latest`，6s）**PASS 5/5**。macOS hosted runner、fork PR、`action.yml` 作为消费方 Action 的真实 PR、SARIF upload / code scanning 未测（详见 [CI_AND_IDE.md](CI_AND_IDE.md)）。

## 7. 常见问题 & 命令速查

| 问题 | 回答 |
|---|---|
| `audit` 会不会执行我的测试 / lint？ | 不会。默认纯静态；`quality.yaml` 的 `commands:` 只有 `assess` / `gate` / `rewrite` 显式加 `--run-commands` 才跑（`audit` 从不跑）。`auto-rewrite` 也只有显式 `--run-commands` 才跑。 |
| `audit` 写了哪些文件？ | `.autoatlas\` 工件：`assessment.json`、`project.map.json`、`passport.md`、`report.md`、`assessment.sarif`、`dependency.graph.json`、`structure-plan.json` 等。 |
| 退出码 1 是不是命令坏了？ | 不是——是门禁阻断（BLOCKED）或无法判定（UNKNOWN，fail closed）。退出码 2 才是用法/执行错误（stderr 有原因）。 |
| `evidence` 为什么 exit 0 但 verdict 是 BLOCKED？ | 它是汇报器：成功投影即 0。门禁看 `audit` / `gate`。 |
| `badge` 能当门禁吗？ | 不能。成功渲染就 exit 0。 |
| `auto-prompt` 会改我的文件 / 跑 agent 吗？ | 默认不会（只打印）；`--write` 只写 `.autoatlas/auto/prompts/` 草稿；`--apply ... --yes` 只复制为 active prompt；**都不跑 agent**。 |
| `auto-rewrite` 改了原项目吗？ | 不会。永远隔离在 `.autoatlas/runs/<run-id>/workspace`；需要你审阅后自己合并。 |
| 为什么 `auto-prompt` exit 2？ | 先 `atlas audit .` 生成 artifacts；需要至少一个带文件的 blocking finding；hash/evidence 过期要重新生成并重新审阅；原因看 stderr。 |
| 怎么知道 run 的结果 / 前后对比？ | `.autoatlas/runs/<id>/run.json`、`summary.md`；`atlas evidence . --run <id>`；Studio 的 run 选择器（只显示真实记录，没有就 "not recorded"）。 |
| `atlas proof` / `verify` 能当签名或新的验证吗？ | 不能。`proof` 把已记录 rewrite run 投影成 `autoatlas.change_proof`（报告器：成功产出即 exit 0，即使 `outcome.verified=false`）；`verify` 重算 `proofHash` 检查文件自身一致性（合法 0 / 篡改或无效 1 / 不可读或用法 2）。**self-integrity only：不是密码学签名、不是来源/身份证明、不重新验证记录的事实**；也不是新门禁（门禁看 `audit` / `gate`）。见 §3.3.1、[docs/CHANGE_PROOF.md](CHANGE_PROOF.md)。 |
| Studio 能批准 auto-rewrite 吗？ | 能，但必须显式：`#auto-section` 只读预览 → 保存草稿 → apply（需精确 hash）→ 勾选批准 + 填 agent 命令/上限 → 才运行；不勾选 / 不填不会启动任何 run。无登录/角色/多签，批准不是身份签名；同步长 POST，无进度/取消。见 §3.1.1。 |
| 如何冻结/查看 baseline？ | `atlas baseline set .` 冻结当前 findings 的 fingerprint；`atlas baseline status .` 查看数量。 |
| 生成的 prompt 在哪？ | 普通任务：`.autoatlas/prompts/<ID>.md`；auto-prompt 草稿：`.autoatlas/auto/prompts/<ID>.md` + `<ID>.json`。 |
| `-Lite` 和默认 `full` 怎么选？ | 推荐 **Lite**（`-Lite`，约 3.5 MB 下载）：只装 CLI + 内置 `ui\`，用浏览器 Studio `atlas studio . --open`，不需要 WebView2，目录只有 `bin\` + `install.json`。要原生桌面窗口/离线桌面应用选默认 **Full**（约 19.4 MB，多 `studio\` 桌面壳与 WebView2）。已装 Full 后重跑 `-Lite` 会移除旧 `studio\`。详见 [INSTALL.md §2.1](INSTALL.md)。 |
| Studio 说找不到 assets？ | 确认 `bin\ui\index.html` 存在（Lite 只有这一份；Full 还有 `studio\ui\index.html`）；手动解压时不要漏 `ui\`；或设 `$env:AUTOATLAS_STUDIO_DIR` 指向含 `index.html` 的目录。 |
| `atlas studio . --open` 报 `unexpected argument '--open'` / 没开浏览器？ | 当前构建已含 `--open`，Windows 上实测可拉起默认浏览器；若是旧版本报错，用 `atlas studio .` 并手动打开打印的 `http://127.0.0.1:4317/`；若 `--open` 失败，按 warning 里打印的 URL 手动打开（可 `--port` 换端口）。 |
| 怎么开启 / 关闭自动更新？ | **默认关闭**。安装时加 `-AutoUpdate`（如 `install.ps1 -Lite -AutoUpdate`；默认任务 `AutoAtlas Auto Update`、每天 09:00，可 `-TaskName` / `-TaskTime`）；登记失败只 warning，安装仍成功（exit 0）。取消：`powershell -NoProfile -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\AutoAtlas\update.ps1" -UnregisterAutoUpdate`（不卸载文件）。也可手动 `scripts/update.ps1 -RegisterAutoUpdate` / `-CheckOnly`。见 §8 与 [docs/UPDATES.md](UPDATES.md)。 |
| 自动更新是后台常驻 / 会弹通知吗？ | 不是：它只是**当前用户、登录时运行**的每日计划任务（Windows Task Scheduler）。到点 `update.ps1 -Quiet -NoPath` 读 release feed，有更高版本才调用 `install.ps1` 按原 `installMode` 更新；无托盘/通知/进度/常驻服务，错点不补跑；同源 SHA-256 不是签名。 |
| 在哪里看安装 / 卸载 / 离线校验？ | [INSTALL.md](INSTALL.md)。 |

### 命令速查（`atlas <cmd> --help` 为准）

```text
atlas audit [PATH] [--json]
atlas gate [PATH] [--no-baseline] [--quiet] [--run-commands] [--sarif <FILE>]...
atlas evidence [PATH] [--json] [--out <FILE>] [--run <ID>]
atlas proof [PATH] [--run <ID>] [--json] [--out <FILE>]
atlas proof verify <FILE> [--json]
atlas badge [PATH] [--out <FILE>] [--from-json <FILE|->]
atlas studio [PATH] [--port <PORT>] [--open]             # 默认 4317
atlas auto-prompt [PATH] [--id <ID>] [--json] [--write]
atlas auto-prompt [PATH] --apply <ID> --expect-hash <HASH> --yes [--json]
atlas auto-rewrite [PATH] --approve <ID>:<HASH> [--agent-cmd <SHELL_CMD>] [--max-attempts 2] [--max-total-seconds 900] [--max-changed-files 20] [--run-commands] [--json]
atlas rewrite [PATH] --agent-cmd <SHELL_CMD> [--task <ID>] [--max-attempts 3] [--timeout-secs 600] [--in-place] [--no-baseline] [--run-commands] [--sarif <FILE>]... [--allow-out-of-scope] [--max-total-seconds 1800] [--max-changed-files 50] [--id <RUN_ID>] [--json]
atlas prompt [PATH] --goal "..." [--module <m>]... [--scope <glob>]... [--id <ID>] [--max-context-chars <N>] [--print]
atlas fix-prompt [PATH] [--id <ID>] [--max-context-chars <N>] [--print] [--run-commands] [--sarif <FILE>]...
atlas link [PATH] [--root <DIR>] [--dry-run | --check] [--json]
atlas mcp [--root <DIR>]
atlas baseline set [PATH] [--sarif <FILE>]...   |   atlas baseline status [PATH]
atlas init [PATH] [--force]
atlas version
```

> `atlas --help` / `atlas <cmd> --help` 是最终准绳。若缺少 `auto-prompt` / `auto-rewrite` / `evidence` / `proof`（或 Studio 没有 `#auto-section`），说明装到的是旧版本：用 [INSTALL.md](INSTALL.md) 的脚本重装当前 `v0.3.0-preview` release。若 GitHub Release 附件不自洽，以分发仓库 `releases/v0.3.0/SHA256SUMS.txt` 为准（用 `-FromDirectory` 从本地目录安装）。

## 8. 自动更新（默认关闭；可选 `-AutoUpdate` 或 `scripts/update.ps1`）

AutoAtlas 默认**不会**自动更新。想每天自动检查并安装新版本时，显式启用：

```powershell
# 方式 A（推荐）：安装时登记当前用户的每日任务（默认 09:00，任务名 AutoAtlas Auto Update）
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -Lite -AutoUpdate

# 自定义任务名 / 每日本地时间（HH:mm，24 小时制；仅 -AutoUpdate 时生效）
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -Lite -AutoUpdate -TaskName "AutoAtlas Auto Update" -TaskTime 09:00

# 方式 B：已安装后手动登记（用安装目录里的 update.ps1；仓库 scripts\update.ps1 也可）
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\AutoAtlas\update.ps1" -RegisterAutoUpdate -InstallDir "$env:LOCALAPPDATA\AutoAtlas"
```

- 安装时的 `-AutoUpdate` 只在**安装成功且 `install.json` 写好之后**才登记（不拉 feed、不立即更新）；它把 `update.ps1` 复制到 `<InstallDir>\update.ps1`，写 `update-state.json.autoupdate`，创建当前用户的每日任务。**登记失败只 warning**（`installation succeeded, but auto-update was NOT registered` + 手动重试命令），已安装文件不回滚、安装器仍 exit 0。`-SkipCli` 时跳过。不带 `-AutoUpdate` 时不会查找/下载/执行 `update.ps1`，也不建任务。
- 到点运行的是 `powershell.exe -NoProfile -ExecutionPolicy Bypass -File "<InstallDir>\update.ps1" -InstallDir "<InstallDir>" -Quiet -NoPath`：读 release feed → 有更高版本才调用 `install.ps1` 更新（按 `install.json.installMode` 保持 Lite / Full；不改 PATH）→ 写 `update-state.json` / `update.log`。仅当前用户、**登录时**运行（InteractiveToken），普通权限，不需要管理员；无托盘/通知/进度/常驻服务；错过的时刻不保证补跑。
- 手动检查（只读，不写文件）与手动更新：
  ```powershell
  powershell -NoProfile -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\AutoAtlas\update.ps1" -CheckOnly
  powershell -NoProfile -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\AutoAtlas\update.ps1"
  ```
- 取消每日任务（不卸载产品，也不删除 `update.ps1`）：
  ```powershell
  powershell -NoProfile -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\AutoAtlas\update.ps1" -UnregisterAutoUpdate
  # 自定义任务名时：再加 -TaskName "<name>" -InstallDir "<InstallDir>"
  ```
  成功后任务被删、`update-state.json.autoupdate.registered=false`；任务不存在也成功。
- 看状态：`Get-Content "$env:LOCALAPPDATA\AutoAtlas\update-state.json" -Raw`、`update.log`、`schtasks /Query /TN "AutoAtlas Auto Update" /FO LIST /V`。

### 限制与边界

- **默认关闭**；仅显式 `-AutoUpdate` 或手动 `-RegisterAutoUpdate` 才会登记。没有真实签名：更新器依赖同源 GitHub feed + SHA-256（同源被攻破则无法识别，详见 [docs/UPDATES.md](UPDATES.md) 的安全模型）。
- 仅 Windows、当前用户、登录时运行；无系统级服务、无托盘/通知；`-AutoUpdate` 注册失败不会让安装失败；`schtasks /TR` 有长度上限——过长的 `-InstallDir` 可能登记失败（换短路径或手动登记）。
- 已验证：真实注册/查询/XML/取消（`test-install.ps1` 的 `-AutoUpdate` 用例，用唯一临时任务名并在 `finally` 清理）与 `update.ps1` 的离线端到端（133 checks）。**未等到点验证自动触发/真实在线 feed 更新**；`update.ps1` 不在安装器同目录时从 main 下载的回退分支未实测；PS7 未实测。
- 权威文档：[docs/UPDATES.md](UPDATES.md)（[English](en/UPDATES.md)）。

## 9. 继续读

- 自动更新：[docs/UPDATES.md](UPDATES.md)（[English](en/UPDATES.md)）
- 证据链：[docs/EVIDENCE_CHAIN.md](EVIDENCE_CHAIN.md) · Auto Prompt / 审批式 Auto Rewrite：[docs/AUTO_PROMPT.md](AUTO_PROMPT.md) · Trust Guard：[docs/AUTO_REWRITE.md](AUTO_REWRITE.md) · Change Proof：[docs/CHANGE_PROOF.md](CHANGE_PROOF.md)
- 链接块：[docs/ATLAS_LINK.md](ATLAS_LINK.md) · MCP：[docs/MCP_TOOLS.md](MCP_TOOLS.md) · CI/IDE：[docs/CI_AND_IDE.md](CI_AND_IDE.md)
- 质量规则：[docs/QUALITY_GATES.md](QUALITY_GATES.md) · 结构策略：[docs/STRUCTURE_POLICY.md](STRUCTURE_POLICY.md) · 架构：[docs/ARCHITECTURE.md](ARCHITECTURE.md)
- 缺口与信任边界：[docs/GAP_LIST.md](GAP_LIST.md) · [docs/TRUST_BENCHMARKS.md](TRUST_BENCHMARKS.md) · 结构图：[docs/assets/autoatlas-architecture.svg](assets/autoatlas-architecture.svg) · 安装：[INSTALL.md](INSTALL.md)
