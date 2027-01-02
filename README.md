# AutoAtlas

[English](README.en.md)

> **AI 改代码的信任层 · 语言无关的代码库编译器。**
>
> 把任意语言的代码库编译成依赖图、质量护照（Quality Passport）与可执行的门禁；AI 或人改的代码，都先**有图可依，有据可查**。
>
> Slogan：**有图可依，有据可查。** / Map it. Blueprint it. Prove it.

**当前版本：v0.3.0-preview**（Windows x64 预览版；Rust 核心 · 7 语言 adapter · Atlas Studio · Evidence Chain / Change Proof · Auto Rewrite）

[![License: Apache 2.0](https://img.shields.io/badge/License-Apache_2.0-blue.svg)](LICENSE)
[![Tests](https://img.shields.io/badge/tests-291%20passed-brightgreen)](#测试)
[![CI](https://github.com/APImonO/AutoAtlas/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/APImonO/AutoAtlas/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/APImonO/AutoAtlas-releases?include_prereleases&label=release)](https://github.com/APImonO/AutoAtlas-releases/releases)
[![Indexed on TensorBlock MCP Index](https://mcp-index.tensorblock.co/v1/servers/github-apimono-autoatlas-4d7c607b/badge.svg)](https://www.tensorblock.co/mcp/servers/github-apimono-autoatlas-4d7c607b)


> **下载 Windows x64 预览版**：[AutoAtlas-releases](https://github.com/APImonO/AutoAtlas-releases)（CLI + Studio zip、SHA-256 校验）
> 源码：<https://github.com/APImonO/AutoAtlas> · 分发：<https://github.com/APImonO/AutoAtlas-releases>
> 文档：[安装](docs/INSTALL.md) · [3 分钟上手](docs/USAGE.md) · [自动更新](docs/UPDATES.md) · [架构](docs/ARCHITECTURE.md) · [证据链](docs/EVIDENCE_CHAIN.md) · [Change Proof](docs/CHANGE_PROOF.md) · [接入](docs/INTEGRATIONS.md) · [信任基准](docs/TRUST_BENCHMARKS.md) · [供应链](docs/SUPPLY_CHAIN.md) · [空缺清单](docs/GAP_LIST.md) · [English](README.en.md)

- 已接入 7 个语言 family：**TypeScript / JavaScript、Python、Java / Kotlin、C / C++、Go、Rust、C#**。

## 安装（Windows x64 preview）

**推荐：Lite 轻量安装（约 3.5 MB 下载，只装 CLI + 内置浏览器 Studio；无需 WebView2）**。Windows PowerShell 5.1 / PowerShell 7，普通用户即可（不需要管理员）：下载 → 按同一 release 的 `SHA256SUMS.txt` 校验 SHA-256 → 校验通过才解压 → 装到 `%LOCALAPPDATA%\AutoAtlas`（`-InstallDir` 可改），把 `bin` 追加到用户 PATH。**不要把远端脚本管道给 `iex`**，先存成文件：

```powershell
Invoke-WebRequest -Uri "https://raw.githubusercontent.com/APImonO/AutoAtlas/main/scripts/install.ps1" -OutFile "$env:TEMP\install-autoatlas.ps1"
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -Lite
```

安装完成后开一个**新终端**（让 User PATH 生效）：

```powershell
atlas --version        # atlas 0.3.0
atlas audit .          # 当前仓库 → 质量结论（0 通过 / 1 阻断或无法判定 / 2 错误）
atlas studio . --open  # 启动浏览器 Studio 并打开默认浏览器 http://127.0.0.1:4317/
```

- `atlas studio . --open`：用 CLI 内置 `ui\` 资源启动浏览器版 Atlas Studio，并自动打开默认浏览器；换端口用 `atlas studio . --open --port 4320`；不带 `--open` 只启动服务并打印 URL。自动打开失败会打印 URL。旧构建若报 `unexpected argument '--open'`，用 `atlas studio .` 后手动打开打印的 `http://127.0.0.1:4317/`。
- **Full 是可选完整安装**：不带 `-Lite`（默认）会同时安装 CLI + Studio 桌面壳（原生 WebView2 窗口，`%LOCALAPPDATA%\AutoAtlas\studio\autoatlas-desktop.exe <项目>`）。想要独立桌面窗口再选 Full；只需要浏览器 Studio 用 Lite。
- **自动更新默认关闭（可选启用）**：在安装命令末尾加 `-AutoUpdate`（如 `... -Lite -AutoUpdate`）。只有安装成功并写好 `install.json` 后，才登记**当前用户**的每日计划任务（默认本地 **09:00**，任务名 `AutoAtlas Auto Update`；`-TaskName` / `-TaskTime` 可改）；注册不会立刻拉 feed 或更新。登记失败**只 warning，安装仍成功（exit 0，不回滚）**。取消：`powershell -NoProfile -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\AutoAtlas\update.ps1" -UnregisterAutoUpdate`。**`-AutoUpdate` 启用后** `update.ps1` 才会被复制到安装目录，可手动 `-CheckOnly` / `-RegisterAutoUpdate`；未启用时安装目录里没有它——可在源码/发布仓库运行 `scripts/update.ps1 -RegisterAutoUpdate` / `-CheckOnly`。权威说明：[docs/UPDATES.md](docs/UPDATES.md)。

安装根目录默认 `%LOCALAPPDATA%\AutoAtlas`（`-InstallDir` 可改）；下表路径均相对该目录：

| | **Lite（推荐，`-Lite`）** | **Full（默认，不带 `-Lite`）** |
|---|---|---|
| 下载量 | 约 **3.5 MB**（CLI zip 3.50 MB；`atlas.exe` + `ui\` 网页资源 5 个文件） | 约 **19.4 MB**（CLI zip 3.50 MB + Studio zip 15.9 MB） |
| 安装内容 | `bin\atlas.exe`、`bin\LICENSE.txt`、`bin\README.txt`、`bin\ui\`（5 文件：`index.html`、`style.css`、`app.js`、`demo-state.js`、`i18n.js`）、`install.json`（`installMode:"lite"`）；**没有** `studio\` | Lite 全部内容 + `studio\autoatlas-desktop.exe`、`studio\WebView2Loader.dll`、`studio\LICENSE.txt`、`studio\README.txt`、`studio\ui\`（同上 5 文件）；`install.json` 的 `installMode` 为 `"full"` |
| Studio | 浏览器版：`atlas studio . --open`（现代浏览器；可 `--port` 换端口） | 浏览器版 **或** 原生桌面窗口（离线、无地址栏） |
| 额外依赖 | 无（不需要 WebView2 / 桌面壳） | Microsoft Edge WebView2 Runtime |
| 适合 | 只想 audit / evidence / badge / 浏览器 Studio 的多数用户 | 想要独立桌面窗口的完整安装 |

- 脚本参数：`-Lite`、`-Tag`、`-InstallDir`、`-NoPath`、`-FromDirectory`（离线，仍强制 SHA-256）、`-SkipCli` / `-SkipStudio`（`-Lite` 与 `-SkipCli` 互斥）、`-AutoUpdate`、`-TaskName`、`-TaskTime`。`install.json` 的 `installMode` 记录 `lite` / `full`。
- 已装 Full 后想换 Lite：重跑带 `-Lite` 的命令；新版 CLI 验证通过后移除旧 `studio\`，`install.json` 改写为 `"lite"`。Lite → Full：重跑不带 `-Lite` 的命令（约 19.4 MB）。
- 手动 zip、离线校验、升级卸载、自检、完整故障排查：[docs/INSTALL.md](docs/INSTALL.md)。
- 限制：**Windows x64 preview、未签名**（SmartScreen 可能提示）；无 MSI/NSIS 安装包、无系统级安装、无单实例、无后台服务/托盘。自动更新默认关闭、仅当前用户登录时运行、错过时刻不保证补跑；同源 SHA-256 校验**不是签名**。`--open` 在 Windows 用默认浏览器打开（macOS `open` / Linux `xdg-open` 本 preview 未实测）。安装脚本只信任同一 release 的 `SHA256SUMS.txt`；校验失败不会解压，也不会动已有安装。

## 从源码运行 / 5 分钟快速开始：先跑出第一份质量护照

**构建一次**（已有 `atlas` 可跳过；首次 `cargo build --release` 视机器可能需要几分钟）：

```powershell
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"   # Rust 工具链；Windows GNU 目标另需 MinGW dlltool/gcc
cargo build --release
```

**一条命令：`atlas audit .`**（下列命令用 Windows 路径；Linux / macOS 把 `.\target\release\atlas.exe` 换成 `./target/release/atlas`）：

```powershell
.\target\release\atlas.exe audit .
# 输出形态示意（具体数值以实际运行为准）
# AutoAtlas Audit — <repo>
# Verdict: BLOCKED
# blocking: N  advisory: N  cycles: N  boundary: N  unresolved: N  languages: N
```

`audit [PATH] [--json]` 是零配置的静态评估入口（默认**不执行** `quality.yaml` 的 `commands:`、不导入外部 SARIF、遵守已有 baseline），一次运行写出 `.autoatlas/` 工件并打印精简摘要；`--json` 输出单个 `autoatlas.audit` JSON（stdout 只有该对象），退出码仍按 verdict。

| 退出码（门禁类命令 `audit` / `gate`） | 含义 |
|---|---|
| `0` | `PASS` 或 `PASS_WITH_ADVISORY`（通过，允许 advisory） |
| `1` | `BLOCKED` 或 `UNKNOWN`（阻断 / fail closed；CI 应视为失败） |
| `2` | 用法 / 执行错误（stderr 有原因） |

示例仓库 `examples/polyglot-demo` 故意埋了循环依赖与边界违规：`audit examples/polyglot-demo` 预期 `BLOCKED`、退出码 `1`；干净仓库应为 `PASS` / exit `0`。PowerShell 里用 `$LASTEXITCODE` 查看退出码。

**生成可分享的 badge**：

```powershell
.\target\release\atlas.exe badge . --out docs/badge.svg
```

- 确定性 shields 风格 SVG：左段 `AutoAtlas`，右段 `<VERDICT> · <N> blocking`，按 verdict 配色（PASS 绿 / PASS_WITH_ADVISORY 琥珀 / BLOCKED 红 / UNKNOWN 灰）；本地渲染、无网络、无时间戳或随机 id，同一输入字节稳定。
- 不给 `--out` 时输出到 stdout；给 `--out` 自动创建父目录。**`badge` 是渲染器：成功写出 exit `0`（即使 verdict 为 BLOCKED），出错 exit `2`；门禁请看 `audit` / `gate` 的退出码。**
- `--from-json <file|->` 可重渲染 `audit --json` 或 `.autoatlas/assessment.json`，也接受 `-` 读 stdin；按 BOM 识别 UTF-8（可带 BOM）或带 BOM 的 UTF-16LE/BE。
- 本仓库不预置 `docs/badge.svg`，也不提供在线徽章服务；生成后自行提交并在 README 引用。

更多命令、Studio、审批式修复、`proof`、`link`、MCP、CI 见 [docs/USAGE.md](docs/USAGE.md)。

## 当前能力

### CLI

| 命令 | 作用 |
|---|---|
| `atlas audit [path] [--json]` | 零配置静态评估：紧凑摘要 + `.autoatlas/` 工件；退出码 0 / 1 / 2 同 gate |
| `atlas badge [path] [--out <file>] [--from-json <file>]` | 确定性 shields 风格 SVG；stdout 或写文件；成功渲染 exit 0（不是门禁），出错 exit 2 |
| `atlas gate [path] [--no-baseline] [--quiet] [--run-commands] [--sarif <file>]...` | CI 门禁：0 通过（可含 advisory）/ 1 BLOCKED 或 UNKNOWN / 2 用法或执行错误；`--quiet` 只降输出 |
| `atlas evidence [path] [--json] [--out <file>] [--run <id>]` | **只读**证据链投影；成功产出 exit 0（即使 BLOCKED），缺 / 坏 artifacts exit 2；`--out` 是唯一写操作 |
| `atlas proof [path] [--run <id>] [--json] [--out <file>]` · `atlas proof keygen --out <private.json> [--public-out <public.json>] [--force] [--json]` · `atlas proof sign <PROOF.json> --key <private.json> [--out <sig.json>] [--json]` · `atlas proof verify <PROOF.json> [--signature <sig.json> --public-key <pub.json 或 64hex>] [--json]` | 生成 Change Proof / 生成 Ed25519 密钥 / 签名 proofHash / 离线校验；无签名参数时只做 self-integrity；verify：合法 0、篡改或无效 1、不可读或用法错误 2 |
| `atlas auto-prompt [path] [--id <id>] [--json] [--write]` · `--apply <id> --expect-hash <hash> --yes` | 确定性证据草稿；默认只读；`--write` 只写 `.autoatlas/auto/prompts/`；`--apply` 需精确 hash 后才复制为 active prompt |
| `atlas auto-rewrite [path] --approve <id>:<hash> [--agent-cmd <cmd>] ...` | 审批式自动改写；必须显式 `--approve ID:HASH`，始终隔离；不满足批准 / hash / evidence 则 exit 2 不启 agent；**CI 不应调用** |
| `atlas rewrite [path] --agent-cmd <cmd> [--task <id>] [--max-attempts 3] [--in-place] [--run-commands] [--sarif <file>]...` | 手动 / 更宽松的 Agent 闭环；默认隔离，`--in-place` 先快照、失败回滚；Trust Guard |
| `atlas prompt [path] --goal "..." [--module <m>] [--scope <glob>] [--id <id>] [--print]` | 生成任务卡 + 约束提示词；支持 `--max-context-chars` |
| `atlas fix-prompt [path] [--id <id>] [--print] [--run-commands] [--sarif <file>]...` | 把当前 blocking findings 转成带 SCOPE / BLOCKERS 的修复提示词 |
| `atlas link [path] [--dry-run] [--check] [--root DIR] [--json]` | 写 / 更新 `AGENTS.md`、`CLAUDE.md`、`.cursor/rules/autoatlas.mdc` 的 managed block；`--check` 有变更 exit 1；幂等、块外逐字节保留 |
| `atlas mcp [--root <path>]` | stdio MCP server（13 个 `atlas_*` 工具；见下） |
| `atlas studio [path] [--port 4317] [--open]` | 启动浏览器 Studio；`--open` 自动打开默认浏览器；`Ctrl+C` 停止 |
| `atlas baseline set [path]` · `atlas baseline status [path]` | 冻结当前 findings 的 fingerprint / 查看 baseline 数量 |
| `atlas init [path] [--force]` · `atlas analyze [path] [--json]` · `atlas assess [path] ...` · `atlas version` | 生成 `.autoatlas/quality.yaml` / 扫描分析 / 只评估（不作为门禁）/ 版本 |

- **`assess`、`badge`、`evidence`、`proof` 都不是门禁**：即使 `BLOCKED`，它们也可能以 0 退出；CI 结论看 `audit` / `gate` 的退出码。
- `atlas link` 只写三个固定文件；--dry-run 只预览（exit 0），`--check` 供 CI 判断是否过期。详见 [docs/ATLAS_LINK.md](docs/ATLAS_LINK.md)。

### 质量门禁与 strict 证据

- **Verdict**：`PASS` / `PASS_WITH_ADVISORY` / `BLOCKED` / `UNKNOWN`。默认 static-only：不跑 `commands:`、不联网。
- **静态规则**（7 个语言 family 统一执行）：`cycles`（block）、`boundary`（block）、`unresolvedImport`（block）、`largeFile`（warn）、`secret`（block）、`moduleWithoutTests`（off）。`unresolvedImportConfidence: warn|block|off` 默认 `warn`；词法掩码降低注释 / 字符串内假 import。
- **baseline**：`atlas baseline set` 后存量 findings 标 `existing` 且不阻断；`gate --no-baseline` 可重新阻断。
- **外部命令 gates**：只有显式 `--run-commands` 才在仓库根执行 `quality.yaml` 的 `commands`（Windows `cmd /C`、类 Unix `sh -c`；`timeoutSecs` 默认 120）；required 失败 / 超时生成 blocking `command.<id>`，optional 失败为 advisory；命令失败不适用 baseline。`--sarif <file>`（可重复）导入 SARIF 2.1.x，error→blocking、warning / note→advisory。
- **`verification.strict`**（默认 `false`）：为 `true` 时，至少一个 `required: true` 命令已在本 run 实际执行才算有 required evidence。判定顺序：有 blocking → `BLOCKED`；`sourceFiles == 0` → `UNKNOWN`；required 证据不完整 → `UNKNOWN`；否则有 findings → `PASS_WITH_ADVISORY`，否则 `PASS`。不带 `--run-commands` 的 strict 干净仓库是 `UNKNOWN` / exit 1。仅 required 命令计入 evidence；`true` 命令也能满足 evidence（信任配置）；SARIF / coverage / mutation 不计入。详见 [docs/QUALITY_GATES.md](docs/QUALITY_GATES.md)。

### 证据链与 Change Proof

- **Evidence Chain**：`atlas evidence . --json` 把已有 `.autoatlas/assessment.json` + `project.map.json`（+ 可选 `runs/<id>/run.json`）投影为 `autoatlas.evidence` v1：module → finding → evidence event，另有 `gaps[]` / `unknowns[]`。**不重分析、不跑 commands、不改 verdict、不写 assessment**；缺 / 坏输入 exit 2。`--run <id>` 投影该 rewrite run 的 attempts 和真实 before/after 快照；旧 run 无快照时回退 attempt 序列，**不补造 diff**。详见 [docs/EVIDENCE_CHAIN.md](docs/EVIDENCE_CHAIN.md)。
- **Change Proof（MVP）**：`atlas proof . --run <id> --out .autoatlas/change-proof.json` 把一次 rewrite run 的**已记录事实**（run 状态、verdict、attempt 快照、changed files / scope / budget、已执行 command_check、gaps、prompt hash、artifact sha256）投影为 `autoatlas.change_proof`，确定性 `proofHash = sha256(canonical-json(body without proofHash))`。
- `verified=true` 仅表示「已记录结果满足规则」：`run.status=passed`、`finalVerdict ∈ {PASS, PASS_WITH_ADVISORY}`、`policyViolations` / `outOfScopeFiles` 空、`budget.exceeded=false`；缺项或未记录 → `false + reason`。它**不代表证据完整、测试真的跑过或代码正确**。
- `atlas proof verify <file> [--json]` 离线重算 `proofHash` 并校验文件内部一致性：合法 0 / 篡改或无效 1 / 不可读或用法 2。**无签名参数时是 self-integrity only**：不是签名、不是来源证明、不是重新验证，不重读仓库、不重跑 agent / 命令。`proof` 是报告器（即使 `verified=false` 也 exit 0），不是新门禁。详见 [docs/CHANGE_PROOF.md](docs/CHANGE_PROOF.md)。
- **可选 Ed25519 签名（显式 opt-in，非默认）**：`atlas proof keygen --out <private.json> [--public-out <public.json>] [--force] [--json]` 生成密钥对；`atlas proof sign <PROOF.json> --key <private.json> [--out <sig.json>] [--json]` 只对 `proofHash` 签名（不改 proof 文件）；`atlas proof verify <PROOF.json> --signature <sig.json> --public-key <pub.json 或 64hex> [--json]` 用**显式提供**的公钥验签（不信任签名内嵌 key）。域分离 `autoatlas.change_proof.signature.v1\0` + raw32(proofHash)，keyId 来自 sha256。**签名只证明持有私钥者对 `proofHash` 签过名**；公钥需带外可信，身份 / 信任 / 撤销 / 时间戳 / 透明日志 / 重验均未实现。无签名参数时输出 / 行为不变。详见 [docs/CHANGE_PROOF.md](docs/CHANGE_PROOF.md)。
- **独立离线验证器（Node.js 标准库）**：`node scripts/verify_proof.mjs <PROOF.json> [--signature <sig.json>] [--public-key <pub.json|64hex> | --allowed-keys <keys.json>] [--require-signature] [--json]` 用 `node:crypto`（零 npm、与 Rust CLI 不同语言/密码库）独立重算 canonical `proofHash` 并验 Ed25519。`--allowed-keys` 是调用方预信任的公钥白名单（`autoatlas.trusted_public_keys`）；`valid`（签名自洽）≠ `trusted`（命中信任根），内嵌公钥从不单独构成信任；无签名参数是 `integrity-only`（exit 0，但不代表受信任）。fixtures（真实 Rust 生成/签名、无私钥）与双实现复核见 [docs/VERIFY_PROOF.md](docs/VERIFY_PROOF.md)。`--allowed-keys` 只表达「调用方预信任这些 key」，不解决公钥如何被信任 / 身份 / 撤销 / 透明日志 / 时间戳，也不重验事实。

### Auto Rewrite 与人工审批

- AutoAtlas **不内置 LLM**；`auto-prompt` 是确定性字符串拼接草稿（无 LLM、无网络模型），只生成带 SCOPE / blockers / evidence / gaps 的修复 prompt。
- **推荐顺序**：`audit`（生成 artifacts）→ `auto-prompt .` 审阅只读草稿 → `auto-prompt . --write` 可选写草稿 → `--apply <ID> --expect-hash <HASH> --yes` 显式激活 → `auto-rewrite . --approve <ID>:<HASH> --agent-cmd "<本地 agent 命令>"` 才启动隔离 run。少任何一步都不会启动 agent；hash / active prompt / evidence 不一致或过期 → 拒绝（stale）。
- `auto-rewrite` 默认最大 **2** 次 attempt（可调 1..5）、总墙钟 **900s**（硬上限 3600）、最多改 **20** 个文件（硬上限 200）；只有显式 `--run-commands` 才执行 commands。`--agent-cmd` 可省略并回退 `ATLAS_AGENT_CMD`；两者都没有 → exit 2，不启动 agent。始终 **isolated**（改 `.autoatlas/runs/<run-id>/workspace` 副本，原工作树不动）；没有 `--in-place` / `--allow-out-of-scope` flags。退出码：0 passed / already_green；1 exhausted / violation / budget_exceeded 等；2 error 或预检拒绝。
- **Trust Guard**：每轮比对 `.autoatlas/quality.yaml`、`.autoatlas/baseline.json`、`.autoatlas/structure-policy.yaml` 的哈希；agent 篡改 / 删除 / 新建 → violation，并改用可信内存 Config / baseline 重评；prompt `SCOPE` 强制（越界 violation）；总时长 / 改动文件数预算；`--sarif` 输入在 agent 前快照，agent 改报告不能弱化 gate。`status: violation | budget_exceeded` 时 exit 1，**即使 finalVerdict 是 PASS 也不接受**。详见 [docs/AUTO_REWRITE.md](docs/AUTO_REWRITE.md)。
- **Studio 里的 C 面板（`#auto-section`）三步**：证据加载且选中模块后 → ① 只读预览确定性草稿并 **审阅**（id / hash / scope / blockers / gaps / 完整 prompt；`POST /api/auto/draft {write:false}` 不写盘不跑 agent）→ ② **保存草稿 / 应用此草稿**（只写 `.autoatlas/auto/prompts/` / active prompt；apply 需精确 hash，仍不跑 agent）→ ③ 填写 agent 命令与上限 → **勾选「我已审阅并批准该 hash」** → 点「批准并运行」才 `POST /api/auto/rewrite`。没有勾选 / 没有命令就不会启动任何 run；evidence 变化后旧 saved / applied / approval 清空并要求重新保存 / apply / 批准。详见 [docs/AUTO_PROMPT.md](docs/AUTO_PROMPT.md)。
- **CI 永不调用 `auto-rewrite` / `rewrite`**：它们是本地人工工具。gate 判定 `passed` 不等于人工 code review；合并前请自己看 diff、跑项目测试。没有自动合并 / 提 PR。

### Atlas Studio（浏览器推荐 / Tauri 桌面可选）

- **Lite 浏览器 Studio（推荐）**：`atlas studio . --open`（只监听 `127.0.0.1`，`Ctrl+C` 停止）；`--port 4320` 换端口；自动打开失败或旧构建不识别 `--open` 时用 `atlas studio .` 并手动打开打印的 URL。**Full 桌面窗口（可选）**：`%LOCALAPPDATA%\AutoAtlas\studio\autoatlas-desktop.exe <项目>`（需 WebView2 Runtime；也可设 `AUTOATLAS_PROJECT_ROOT`）。
- 两版使用同一套 Studio UI：依赖图 / 模块卡片审计徽标（blocked / advisory / pass / unknown / not_run + finding 数）；Inspector 的 module → finding → 证据事件与 gaps；run 选择器与**真实** before/after 对比（无快照标 "not recorded"，不伪造 diff）；人工审阅 `approved / rejected / needs_work / unreviewed + note` → `.autoatlas/reviews.json`（**只记录，不改 verdict / findings / badge**）；`#auto-section` 证据驱动草稿与审批向导；文件树 / `Ctrl+P` 打开真实源文件编辑保存（`baseHash` 冲突 → 409 对话框、历史版本、查找替换）；结构重做（forbid / allow 依赖、移动 / 重命名 / 提取 / lock → 编译计划 → 任务与 Prompt）。
- **双语 UI（zh-CN / en-US）**：顶栏语言选择器；默认按 `navigator.language`（`zh*` → 中文，其他 → English）；`studio/i18n.js` 提供零依赖、无网络运行时词典（1,035 条 + 12 条规则）。英文为机器翻译草稿 + 术语 override，不是专业母语本地化。
- 截图：[35-auto-guide.png](studio/screenshots/35-auto-guide.png)（中文预览向导）· [36-auto-guide-run.png](studio/screenshots/36-auto-guide-run.png)（applied 待批准）· [37-english-evidence.png](studio/screenshots/37-english-evidence.png)（English 证据）· [38-english-auto.png](studio/screenshots/38-english-auto.png)（English 审批 Step3）。更多：[studio/README.md](studio/README.md)、[desktop/README.md](desktop/README.md)。
- 浏览器版与桌面版都会真实读写你的项目（Prompt / 任务产物写到 `.autoatlas/`；编辑器 `Ctrl+S` 写回源文件）；拿不准时先用 git 保护工作区或对临时副本试用。

### MCP（stdio，13 个工具）

`atlas mcp --root <项目绝对路径>` 运行 stdio MCP server（newline-delimited JSON-RPC 2.0；不是 HTTP 服务、不监听端口）。已注册工具（以 `src/mcp.rs` 为准）：`atlas_get_project_map`、`atlas_get_dependency_graph`、`atlas_get_quality_passport`、`atlas_run_gate`、`atlas_generate_task_prompt`、`atlas_generate_fix_prompt`、`atlas_compile_structure`、`atlas_get_structure_policy`、`atlas_list_plans`、`atlas_list_rewrite_runs`、`atlas_get_evidence`、`atlas_get_change_proof`、`atlas_draft_auto_prompt`。

- 质量工具默认 static-only；`runCommands: true` 才执行 `quality.yaml` 命令；`sarifFiles` 相对 server 的 `--root`。`atlas_compile_structure` 有副作用（只写 `.autoatlas/**`，不改源码、不跑 agent / shell）；`get_structure_policy` / `list_plans` / `list_rewrite_runs` 只读。
- **3 个只读消费工具**：`atlas_get_evidence`（`run?`）投影已有 Evidence Chain；`atlas_get_change_proof`（`run?`）只读构建 Change Proof；`atlas_draft_auto_prompt`（`id?`、`write?`）只读预览 auto-prompt 草稿，`write: true` 被拒绝。三者都不写盘、不重跑 audit/assess、不执行命令 / agent / rewrite；3 个新工具与 3 个既有结构只读工具带 `readOnlyHint` 注解（只是客户端提示，不是权限控制）；MCP **不提供**写草稿 / 批准 / 启动 rewrite / 写 proof 文件 / 执行 agent 的工具。
- 无 auth；只在受信任本地会话使用，不要把 stdin/stdout 暴露到网络；`--root` 是约定边界，不要对含不可信内容的目录开启 `runCommands`。
- 客户端配置示例：[examples/mcp-config.json](examples/mcp-config.json)；字段与示例：[docs/MCP_TOOLS.md](docs/MCP_TOOLS.md)；接入说明：[docs/INTEGRATIONS.md](docs/INTEGRATIONS.md)。

### CI（仓库自用 CI：3 个 job 已在 hosted runner 通过）

- **当前真实 hosted 结果**：`.github/workflows/ci.yml` 的 3 个 job 在 GitHub-hosted runner 全绿——run **[53312817758](https://github.com/APImonO/AutoAtlas/actions/runs/53312817758)**（commit `ff2f09b`，2027-01-02）：`build-test`（ubuntu-latest）**290 passed / 0 failed**（27 suites / result 行；1 个 `#[cfg(windows)]` badge 测试不编译），1m39s；`windows-smoke`（windows-latest）**291 passed / 0 failed**，3m26s，并做 release build / demo analyze / assess / gate 预期 exit 1 / Windows artifact 上传；`docs-check`（ubuntu-latest）**PASS 5/5**（Markdown 链接 / 归档引用 / README·TRUST·GAP_LIST 当前口径），6s。两个 artifact 上传成功；runner 仅出现 Node.js 20 deprecation warning（actions/checkout、upload-artifact），不影响结果。
- **已验证范围**：仅本仓库 `.github/workflows/ci.yml` 的 3 个 job（ubuntu-latest：`build-test` / `docs-check`；windows-latest：`windows-smoke`）。`action.yml` 作为消费方 composite Action（`uses: APImonO/AutoAtlas@v0.3.0-preview`，输入 `path` / `args`，默认 `gate --quiet`）、AI-PR Guardian 示例在真实 PR 上的运行、macOS hosted runner、fork PR 策略、`github/codeql-action/upload-sarif@v3` / code scanning 均**未实测**；示例 workflow 只做过本地 YAML / 结构断言。
- 消费仓库可用 [action.yml](action.yml)（每次从源码 build，无缓存）；示例：[examples/integrations/github-action.yml](examples/integrations/github-action.yml)、[examples/workflows/ai-pr-guardian.yml](examples/workflows/ai-pr-guardian.yml)；说明：[docs/CI_AND_IDE.md](docs/CI_AND_IDE.md)、[docs/AI_PR_GUARDIAN.md](docs/AI_PR_GUARDIAN.md)。

### SBOM 与供应链

- `scripts/sbom.py`（Python 标准库，唯一子进程 `cargo metadata --format-version 1 --locked`）确定性生成 CycloneDX 1.5 [`sbom/autoatlas.cdx.json`](sbom/autoatlas.cdx.json) 与 [`docs/THIRD_PARTY_NOTICES.md`](docs/THIRD_PARTY_NOTICES.md)：当前 **114 packages**（根项目 + 113 第三方）、**189 dependency edges**、**109 SPDX + 4 legacy license 声明**、**0 unknown**；重复生成字节稳定。用法：`python3 scripts/sbom.py --write` 重新生成；`--check` 只读逐字节比较（一致 exit 0、缺失 / 过时 exit 1、运行错误 exit 2）；`--root <DIR>` 指定仓库根。详见 [docs/SUPPLY_CHAIN.md](docs/SUPPLY_CHAIN.md)。
- **限制**：SBOM 只是依赖清单 + 各 crate `Cargo.toml` 的 `license` 元数据声明（不下载 LICENSE 文本、不逐文件审计、不是法律意见）；**未做漏洞扫描**（无 cargo audit / RustSec / OSV）、未做 license allow/deny 策略、未做 SBOM 签名 / attestation、未接入 CI 强制（需人工 `--check`）、未跑 CycloneDX 官方 schema 校验；不含 Rust 工具链 / 系统库 / GitHub Actions 等非 Cargo 成分，也不是二进制组成分析。

## 诚实边界与限制

- **分析是轻量静态 import 级**（regex / tokenizer 级），不是 tree-sitter / LSP / 完整语义分析，也不是 SAST 替代：动态 import、宏展开、反射、Kotlin 顶层函数 / 别名等可能漏或误判；只接入 7 个语言 family（TS/JS、Python、Java/Kotlin、C/C++、Go、Rust、C#）；模块 = 源文件所在目录（启发式）；TS 仅解析最近配置的 `baseUrl` + 单 `*` `paths`（不含 `extends` / project references / package exports）。
- **strict 证据边界**：仅 `commands` 的 required 项计入 evidence；`true` 命令也满足 evidence（信任配置）；dimensions 仍是旧的 checked / partial / not_run；coverage / mutation / 内建 SAST 未实现；SARIF 不计入 evidence。
- **Change Proof 边界**：`verified=true` 只说明已记录的结果满足规则，**不代表证据完整、测试真的跑过或代码正确**。无签名参数的 `proof verify` 仅做 self-integrity；可选 Ed25519 签名（`--signature --public-key`，显式公钥）只证明持有私钥者对 `proofHash` 签名，**不证明身份、时间或记录真实性**；独立 Node 验证器（`scripts/verify_proof.mjs`）与 `--allowed-keys` 只做 hash 重算 + 验签 + 调用方预信任白名单；公钥如何被信任、身份绑定、撤销、时间戳、透明日志与重验事实仍未实现（验证器不全量语义、不读仓库/artifacts）。`proof` / `verify` 不是新门禁。
- **Auto Rewrite 边界**：无内置模型、无 token / 成本预算、无强沙箱、无 git worktree / commit / PR、无自动合并 / PR 自动化；**真实 Claude Code / Codex 等 agent 未评测**，测试只用 Node 假 agent；C3（外部 LLM 改写 prompt 本身）未实现。Trust Guard 是事后检测 + 重评 + 回滚，不是 OS 沙箱；`--in-place` 是 `atlas rewrite` 的宽松路径，失败 / 违规会回滚，强杀 / 断电不保证。
- **审批边界**：Studio 批准是本地申请制：没有登录 / 角色 / 权限 / 多签，批准不是身份签名；重新加载后需重新保存 / apply；运行是同步长 POST，无进度 / 取消；`auto-rewrite` 始终隔离，不 in-place、不 out-of-scope。
- **Studio / 本地 API**：本地 HTTP 有 Host / Origin / JSON / 4MB 体限制，但**无 token 鉴权**；浏览器版与桌面版都会真实读写项目文件；英文 UI 是机器翻译草稿 + 术语 override，不是专业本地化。
- **MCP**：仅在 raw stdio 上做协议测试，**未在真实 Claude Code / Cursor 等 MCP 客户端实测**；无 auth / 多租户 / 速率限制；工具输出即数据（仓库内容），不要当指令执行。
- **CI**：已验证本仓库 `.github/workflows/ci.yml` 的 3 个 job（ubuntu-latest：`build-test` / `docs-check`；windows-latest：`windows-smoke`）；消费方 `action.yml`、AI-PR Guardian 真实 PR、macOS hosted runner、fork PR、SARIF 上传 / code scanning 仍未验证。
- **安装 / 自动更新**：Windows x64 preview、未签名；无 MSI/NSIS、无系统级安装、无单实例、无后台服务 / 托盘；自动更新默认关闭，仅当前用户登录时运行、错过时刻不保证补跑；更新器只做同源 GitHub feed + SHA-256 完整性校验，**不是签名**；`--open` 的 macOS / Linux 行为本 preview 未实测。
- 当前真实缺口清单（不作为营销承诺）：[docs/GAP_LIST.md](docs/GAP_LIST.md)。这些数字与测试来自本地 + GitHub-hosted CI（run 53312817758 的 3 个 job），不是第三方 benchmark / 安全审计，也不代表对任意真实仓库零误报。

## 测试

```powershell
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
cargo test
```

- **本机 Windows**：`cargo test` **291 passed / 0 failed**（27 suites / result 行；lib + 集成测试 + doc-tests）。
- **GitHub-hosted CI（run [53312817758](https://github.com/APImonO/AutoAtlas/actions/runs/53312817758)，commit `ff2f09b`，2027-01-02）**：`build-test`（ubuntu-latest）`cargo test` **290 passed / 0 failed**（27 suites / result 行；1 个 `#[cfg(windows)]` badge 测试不编译，故为 290）；`windows-smoke`（windows-latest）**291 passed / 0 failed**；`docs-check`（ubuntu-latest）**PASS 5/5** + 独立验证器自测 **281 assertions**。
- 同一 run 的 `build-test` / `windows-smoke` 还执行 release build、`analyze` / `assess examples/polyglot-demo`、`gate` 预期 exit 1 断言与 artifact 上传（`autoatlas-assessment` / `autoatlas-assessment-windows`，各含 assessment.sarif / passport.md / assessment.json）。
- **Studio JS 语法检查**：`node --check` 通过 `studio/i18n.js`、`studio/app.js`、`studio/demo-state.js`。
- **独立验证器自测**：`node scripts/test_verify_proof.mjs` → **PASS 281 assertions, 0 failed**（不跑 cargo、不联网）；fixture `examples/change-proof-verification/` 由真实 Rust 工具生成/签名、无私钥；同一 fixture 的 `atlas proof verify --signature --public-key`（Rust）与 `node scripts/verify_proof.mjs --allowed-keys`（Node）均通过。`docs-check` job 运行该自测。
- 这些是本地 + GitHub-hosted ubuntu / windows runner 的测试结果，不是第三方安全审计，也不构成对任意仓库准确率的保证。

## 工程结构

```
AutoAtlas/
  Cargo.toml · Cargo.lock · LICENSE · action.yml
  src/                         # Rust 核心 + CLI
    main.rs / lib.rs / audit.rs / badge.rs / evidence.rs / proof.rs / ...
    adapters/                  # 7 个语言 adapter + mask.rs
  studio/                      # 浏览器 Studio 前端（index.html / app.js / style.css / demo-state.js / i18n.js）
    screenshots/               # 35–38：向导 / English 证据与审批 UI
    README.md
  desktop/                     # 可选 Tauri v2 桌面壳
  docs/                        # INSTALL / USAGE / UPDATES / ARCHITECTURE / CHANGE_PROOF / VERIFY_PROOF / EVIDENCE_CHAIN / MCP_TOOLS / SUPPLY_CHAIN / THIRD_PARTY_NOTICES / ...
    en/                        # English core docs（INSTALL / USAGE / UPDATES / ARCHITECTURE / CHANGE_PROOF / GAP_LIST）
    assets/                    # 架构图 SVG / PNG
  examples/                    # polyglot-demo、adapter-fixtures、integrations/、workflows/、harness/、change-proof-verification/
  scripts/                     # install.ps1、update.ps1、test-install.ps1、test-update.ps1、atlas-link.*、sbom.py、check_docs.py、verify_proof.mjs、test_verify_proof.mjs、pre-commit
  sbom/                        # autoatlas.cdx.json（CycloneDX 1.5；scripts/sbom.py 生成）
  tests/                       # Rust 集成测试（24 个 *.rs）
  .github/workflows/ci.yml     # build-test / windows-smoke / docs-check
```

- 架构与模块边界：[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) · 结构图：[docs/assets/autoatlas-architecture.svg](docs/assets/autoatlas-architecture.svg)（PNG 预览：[autoatlas-architecture.png](docs/assets/autoatlas-architecture.png)）。

## 继续读

- 安装 / 离线 / 升级卸载 / 自检：[docs/INSTALL.md](docs/INSTALL.md) · 使用指南：[docs/USAGE.md](docs/USAGE.md) · 自动更新：[docs/UPDATES.md](docs/UPDATES.md)
- 架构：[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) · 证据链：[docs/EVIDENCE_CHAIN.md](docs/EVIDENCE_CHAIN.md) · Change Proof：[docs/CHANGE_PROOF.md](docs/CHANGE_PROOF.md) · 独立验证：[docs/VERIFY_PROOF.md](docs/VERIFY_PROOF.md) · 质量门禁：[docs/QUALITY_GATES.md](docs/QUALITY_GATES.md) · 结构策略：[docs/STRUCTURE_POLICY.md](docs/STRUCTURE_POLICY.md)
- Auto Rewrite：[docs/AUTO_REWRITE.md](docs/AUTO_REWRITE.md) · Auto Prompt 与审批：[docs/AUTO_PROMPT.md](docs/AUTO_PROMPT.md) · Managed block / `atlas link`：[docs/ATLAS_LINK.md](docs/ATLAS_LINK.md) · MCP：[docs/MCP_TOOLS.md](docs/MCP_TOOLS.md)
- 接入 / CI：[docs/INTEGRATIONS.md](docs/INTEGRATIONS.md) · [docs/CI_AND_IDE.md](docs/CI_AND_IDE.md) · [docs/AI_PR_GUARDIAN.md](docs/AI_PR_GUARDIAN.md) · 信任基准：[docs/TRUST_BENCHMARKS.md](docs/TRUST_BENCHMARKS.md) · 当前空缺：[docs/GAP_LIST.md](docs/GAP_LIST.md) · Studio：[studio/README.md](studio/README.md) · Desktop：[desktop/README.md](desktop/README.md)
- 供应链：[docs/SUPPLY_CHAIN.md](docs/SUPPLY_CHAIN.md) · 第三方声明：[docs/THIRD_PARTY_NOTICES.md](docs/THIRD_PARTY_NOTICES.md) · SBOM：[sbom/autoatlas.cdx.json](sbom/autoatlas.cdx.json)
- English docs: [INSTALL](docs/en/INSTALL.md) · [USAGE](docs/en/USAGE.md) · [UPDATES](docs/en/UPDATES.md) · [ARCHITECTURE](docs/en/ARCHITECTURE.md) · [CHANGE_PROOF](docs/en/CHANGE_PROOF.md) · [GAP_LIST](docs/en/GAP_LIST.md)

## 许可证

**Apache License, Version 2.0（Apache-2.0）**。完整条款见 [LICENSE](LICENSE)。你可以再分发、修改和商用，但须遵守 Apache-2.0（保留版权与许可证声明、在修改过的文件中注明变更等）；许可证含明确的专利授权，软件按「AS IS」提供、不附带担保。第三方依赖保留各自许可证。
