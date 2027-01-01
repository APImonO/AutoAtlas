# AutoAtlas

[English](README.en.md)

> **AI 改代码的信任层 · 语言无关的代码库编译器。**
>
> 把任意语言的代码库编译成依赖图、质量护照（Quality Passport）与可执行的门禁；AI 或人改的代码，都先**有图可依，有据可查**。
>
> Slogan：**有图可依，有据可查。** / Map it. Blueprint it. Prove it.

**当前版本：v0.3.0（Rust 核心 · 7 语言 adapter · Atlas Studio 桌面画布 · 质量深度 · Auto Rewrite 闭环 · SARIF / MCP / CI 模板）**

[![License: Apache 2.0](https://img.shields.io/badge/License-Apache_2.0-blue.svg)](LICENSE)
[![Tests](https://img.shields.io/badge/tests-281%20passed-brightgreen)](#测试)
[![CI](https://github.com/APImonO/AutoAtlas/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/APImonO/AutoAtlas/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/APImonO/AutoAtlas-releases?include_prereleases&label=release)](https://github.com/APImonO/AutoAtlas-releases/releases)

> **下载 Windows 预览版**：[AutoAtlas-releases](https://github.com/APImonO/AutoAtlas-releases)（CLI + Studio 桌面 zip、SHA-256 校验）
> 源码主页：<https://github.com/APImonO/AutoAtlas> · 分发仓库：<https://github.com/APImonO/AutoAtlas-releases>
> 发布/宣发：[docs/launch/LAUNCH_PLAN.md](docs/launch/LAUNCH_PLAN.md) · 信任基准：[docs/TRUST_BENCHMARKS.md](docs/TRUST_BENCHMARKS.md) · 证据链：[docs/EVIDENCE_CHAIN.md](docs/EVIDENCE_CHAIN.md) · 接入：[docs/INTEGRATIONS.md](docs/INTEGRATIONS.md) · 架构：[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) · 自动更新：[docs/UPDATES.md](docs/UPDATES.md) · 空缺清单：[docs/GAP_LIST.md](docs/GAP_LIST.md) · [English](README.en.md) · 许可证：[Apache-2.0](LICENSE)

- 已接入 7 个语言 family：**TypeScript / JavaScript、Python、Java / Kotlin、C / C++、Go、Rust、C#**
- 之前的 TypeScript v0.1 原型已归档到 `prototype/ts-v0.1/`，只作参考，不再是主线。

## 安装（Windows x64 preview）

**推荐：轻量安装（约 3.5 MB 下载，只装 CLI + 内置的浏览器 Studio；无需桌面壳、无需 WebView2）**。Windows PowerShell 5.1 / PowerShell 7，无需管理员：下载 → 按 release 的 `SHA256SUMS.txt` 校验 SHA-256 → 校验通过才解压；装到 `%LOCALAPPDATA%\AutoAtlas`，并把 `bin` 追加到**用户 PATH**。**不要把远端脚本管道给 `iex`**，先存成文件再运行：

```powershell
Invoke-WebRequest -Uri "https://raw.githubusercontent.com/APImonO/AutoAtlas/main/scripts/install.ps1" -OutFile "$env:TEMP\install-autoatlas.ps1"
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -Lite
```

安装完成后开一个**新终端**（让 User PATH 生效）：

```powershell
atlas --version        # atlas 0.3.0
atlas audit .          # 当前仓库 → 质量结论（退出码 0 通过 / 1 阻断 / 2 错误）
atlas studio . --open  # 自动打开默认浏览器 http://127.0.0.1:4317/（失败时打印 URL）
```

- `atlas studio . --open`：启动用 CLI 内置 `ui\` 资源的浏览器版 Atlas Studio，并自动打开默认浏览器（当前 f05b15c 构建已包含 `--open`）。自动打开失败时终端会打印 warning 与 URL，可手动打开；旧构建不认识 `--open` 会报 `unexpected argument '--open'`，用 `atlas studio .` 起服务后手动打开打印的地址。换端口：`atlas studio . --open --port 4320`；不带 `--open` 仍只启动服务并打印地址。
- **桌面壳是可选完整安装**：不带 `-Lite`（默认 full）才同时下载并安装 CLI + Studio 桌面壳（`%LOCALAPPDATA%\AutoAtlas\studio\autoatlas-desktop.exe <项目>`，需要 WebView2 Runtime）。
- **自动更新默认关闭（可选启用）**：在安装命令末尾加 `-AutoUpdate`（如 `... -Lite -AutoUpdate`），安装成功并写好 `install.json` 后才会登记**当前用户**的每日计划任务（默认每天 **09:00**，任务名 `AutoAtlas Auto Update`；`-TaskName` / `-TaskTime` 可改）。登记失败只会 warning，安装仍算成功（exit 0）；注册不会立刻拉 feed 或更新。取消：`powershell -NoProfile -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\AutoAtlas\update.ps1" -UnregisterAutoUpdate`。**`-AutoUpdate` 启用后**该 `update.ps1` 会被复制到安装目录，可手动 `-CheckOnly` / `-RegisterAutoUpdate`；未启用时安装目录里没有它——可在源码/发布仓库里运行 `scripts/update.ps1 -RegisterAutoUpdate` / `-CheckOnly`。权威说明（机制、任务、限制、安全边界）：[docs/UPDATES.md](docs/UPDATES.md)（[English](docs/en/UPDATES.md)）。

> 下表与安装路径均相对安装根目录 `%LOCALAPPDATA%\AutoAtlas`（可用 `-InstallDir` 改）。

| | **Lite（推荐，`-Lite`）** | **Full（默认，不带 `-Lite`）** |
|---|---|---|
| 下载量 | 约 **3.5 MB**（仅 CLI zip 3.50 MB；内含 `atlas.exe` + `ui\` 网页资源 5 个文件） | 约 **19.4 MB**（CLI zip 3.50 MB + Studio zip 15.9 MB） |
| 安装内容 | `bin\atlas.exe`、`bin\LICENSE.txt`、`bin\README.txt`、`bin\ui\`（5 文件：`index.html`、`style.css`、`app.js`、`demo-state.js`、`i18n.js`）、`install.json`（`installMode:"lite"`）；**没有** `studio\` 桌面组件 | Lite 全部内容 + `studio\autoatlas-desktop.exe`、`studio\WebView2Loader.dll`、`studio\LICENSE.txt`、`studio\README.txt`、`studio\ui\`（同上 5 文件）；`install.json` 的 `installMode` 为 `"full"` |
| Studio | 浏览器版：`atlas studio . --open`（现代浏览器；可 `--port` 换端口） | 浏览器版 **或** 原生桌面窗口（离线、无地址栏） |
| 额外依赖 | 无（不需要 WebView2 / 桌面壳） | Microsoft Edge WebView2 Runtime |
| 适合 | 只想 audit / evidence / badge / 浏览器 Studio 的大多数用户 | 想要独立桌面窗口的完整安装 |

- 脚本参数：`-Lite`、`-Tag`、`-InstallDir`、`-NoPath`、`-FromDirectory`（离线，仍强制 SHA-256）、`-SkipCli` / `-SkipStudio`（`-Lite` 与 `-SkipCli` 互斥）。`install.json` 的 `installMode` 记录 `lite` / `full`。
- 已装 full 后想换 Lite：直接重跑带 `-Lite` 的命令——只取 CLI zip 并保留其 `ui\`，新版 CLI 校验通过后移除旧的 `studio\` 桌面组件，`install.json` 改写为 `"lite"`。
- 安装 / 手动 zip / 源码构建 / 升级卸载 / 故障排查：[docs/INSTALL.md](docs/INSTALL.md)
- 3 分钟任务导向上手（audit → evidence → badge、Studio、AI 修复审批流、`proof`、`link`、MCP、CI）：[docs/USAGE.md](docs/USAGE.md)
- 结果与验证摘要：[docs/RESULTS_SUMMARY.md](docs/RESULTS_SUMMARY.md) ｜ 结构图：[docs/assets/autoatlas-architecture.svg](docs/assets/autoatlas-architecture.svg)
- 限制：Windows x64 **preview**；二进制未签名（SmartScreen 可能提示）。**自动更新默认关闭**：仅显式 `-AutoUpdate`（或手动 `scripts/update.ps1 -RegisterAutoUpdate`）才登记当前用户每日任务（默认 09:00，任务名 `AutoAtlas Auto Update`；仅登录时运行；无后台服务/托盘、无系统级安装、无签名）；登记失败只 warning、不回滚安装。更新器只做同源 SHA-256 校验，不是签名。详见 [docs/UPDATES.md](docs/UPDATES.md)（[English](docs/en/UPDATES.md)）。安装脚本只信任同一 release 的 `SHA256SUMS.txt`；校验失败不会解压，也不会动已有安装。`--open` 自动打开浏览器在 Windows 已实现（Windows 默认浏览器；macOS/Linux 走 `open` / `xdg-open` 但本 preview 未实测）；失败时手动打开打印的 URL。

---

## 从源码运行 / 5 分钟快速开始：先跑出第一份质量护照

> **入口层（先看这里）**：`atlas audit .` 一条命令 → `atlas badge` 生成可分享徽章 → [AI-PR Guardian](docs/AI_PR_GUARDIAN.md) 给 Bot 开的 PR 多加一道门禁。
> 首次编译之后，5 分钟内能跑出第一份结果；零配置、不联网。**旧命令、退出码与全部既有功能保持不变。**

### 1. 构建一次（已有 `atlas` 可跳过）

首次 `cargo build --release` 视机器可能需要几分钟；下面沿用 Windows PowerShell 写法（Linux / macOS 把 `.\target\release\atlas.exe` 换成 `./target/release/atlas`）。

```powershell
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
cargo build --release
```

### 2. 一条命令：`atlas audit .`

```powershell
.\target\release\atlas.exe audit .
# 已把 atlas 加入 PATH 时可简写为：atlas audit .
```

`audit [PATH] [--json]` 复用 Gate 的静态评估（默认不执行 `commands`、不导入外部 SARIF，遵守已有 baseline），一次运行给出紧凑摘要并写出 `.autoatlas/` 工件。

```text
# 输出形态示意（具体数值以实际运行为准）
AutoAtlas Audit — <repo>
Verdict: BLOCKED
blocking: N  advisory: N  cycles: N  boundary: N  unresolved: N  languages: N
```

| 退出码 | 含义 |
|---|---|
| `0` | `PASS` 或 `PASS_WITH_ADVISORY`（通过，允许 advisory） |
| `1` | `BLOCKED` 或 `UNKNOWN`（阻断 / fail closed；CI 应视为失败） |
| `2` | 用法 / 执行错误（stderr 有错误信息） |

示例仓库故意埋了循环依赖与边界违规：`.\target\release\atlas.exe audit examples/polyglot-demo` 预期 `BLOCKED`、退出码 `1`；没有 blocking 的干净仓库退出码 `0`。在 PowerShell 里用 `$LASTEXITCODE` 查看上一条原生命令的退出码。需要机器可读结果时加 `--json`：stdout 只有一个紧凑 JSON（`kind: "autoatlas.audit"`），退出码仍按 verdict（`BLOCKED` → `1`）。

### 3. 生成可分享的 badge

```powershell
.\target\release\atlas.exe badge . --out docs/badge.svg
```

- 确定性 shields 风格 SVG：左段 `AutoAtlas`，右段 `<VERDICT> · <N> blocking`，按 verdict 配色（PASS 绿 / PASS_WITH_ADVISORY 琥珀 / BLOCKED 红 / UNKNOWN 灰）；本地渲染、无网络、无时间戳或随机 id，同一输入重复生成字节稳定。
- 不给 `--out` 时 SVG 输出到 stdout；给 `--out` 时自动创建父目录、stdout 为空。**`badge` 是渲染器：成功写出即退出 `0`（即使 verdict 为 BLOCKED），用法 / 执行错误退出 `2`——门禁请看 `audit` / `gate` 的退出码，不要看 `badge`。**
- 想从已有摘要重渲染：`atlas audit . --json | atlas badge --from-json - --out docs/badge.svg`；`--from-json` 也接受 `.autoatlas/assessment.json` 文件，输入按字节 BOM 识别 **UTF-8（可带 BOM）或带 BOM 的 UTF-16LE/BE**（不会猜编码，无 BOM 按 UTF-8）。Windows PowerShell 5.1 的 `>` 会写 UTF-16LE BOM，所以 `atlas audit . --json > audit.json; atlas badge --from-json audit.json --out docs/badge.svg` 也可直接跑（`audit` 在 BLOCKED 时退出 1 属预期）。
- 生成后自行提交到仓库并在 README 引用：`![AutoAtlas quality](docs/badge.svg)`。**本仓库当前没有提交 `docs/badge.svg`，也不提供在线徽章服务**；上面只是用法示例。

### 4. 谁该先看什么：入口层 / 信任层 / 深度层

| 层 | 是什么 | 从哪里进 |
|---|---|---|
| **入口层**（先看） | `atlas audit` / `atlas badge`、AI-PR Guardian、`action.yml` | 本节；[docs/AI_PR_GUARDIAN.md](docs/AI_PR_GUARDIAN.md)；[docs/CI_AND_IDE.md](docs/CI_AND_IDE.md) |
| **信任层**（为什么可信） | 语言无关 IR 与 7 个 adapter、Gate 退出码 0/1/2、Quality Passport、baseline、SARIF、结构策略、Trust Guard、`verification.strict` | 下方 [CLI](#cli) 表与「质量规则」；[docs/QUALITY_GATES.md](docs/QUALITY_GATES.md)；[docs/STRUCTURE_POLICY.md](docs/STRUCTURE_POLICY.md) |
| **深度层**（按需） | Atlas Studio 画布、Auto Rewrite 闭环、任务卡 / 提示词、MCP、`atlas link`、Tauri 桌面端 | [docs/AUTO_REWRITE.md](docs/AUTO_REWRITE.md)；[studio/README.md](studio/README.md)；[desktop/README.md](desktop/README.md)；[docs/MCP_TOOLS.md](docs/MCP_TOOLS.md)；[docs/ATLAS_LINK.md](docs/ATLAS_LINK.md) |

**计划与路线**：[plan.md](plan.md)（入口层 T0 实施计划）· [PROJECT_MASTER_PLAN.md](PROJECT_MASTER_PLAN.md)（全项目总计划）· [docs/GAP_ANALYSIS_AND_PLAN.md](docs/GAP_ANALYSIS_AND_PLAN.md)（长期全量台账）· [CORE_GAP_AND_COMPLETION_PLAN.md](CORE_GAP_AND_COMPLETION_PLAN.md)（核心空缺清单）。

> **验证状态（诚实标注）**：`audit` / `badge` 是本轮新增入口（实现见 `src/audit.rs` / `src/badge.rs`，测试 `tests/audit.rs` / `tests/badge.rs`）。写作时用当前源码的隔离 debug 构建实跑：`audit examples/polyglot-demo` → `BLOCKED` / exit 1；干净临时仓库 → `PASS` / exit 0；`badge --out` 两次输出 SHA-256 一致；`--from-json`（含 stdin 管道与 PowerShell 5.1 `>` 写出的 UTF-16LE BOM 文件）可用；`cargo test --test audit --test badge` 24 项通过（10 + 14）。全量 `cargo test` 以当前实跑为准（下方「测试」节的 144 是旧文本的历史记录，本轮未改它）。本页用法按 CLI 契约与上述实跑写；**本轮未在 GitHub 托管 runner 实测**。AI-PR Guardian 只是示例 workflow，本地只做了 YAML 解析与结构断言（⚠ 详见 [docs/AI_PR_GUARDIAN.md](docs/AI_PR_GUARDIAN.md) §8）；徽章需要你自己生成，仓库里尚无现成 SVG。

---

## 快速开始（Windows PowerShell）

```powershell
cd D:\Project\repository\AutoAtlas

# Rust 工具链在 %USERPROFILE%\.cargo\bin；Windows GNU 目标还需要 MinGW 的 dlltool/gcc（本机已通过 winget 安装 WinLibs）
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
cargo build --release

.\target\release\atlas.exe --help
```

## 桌面端（Tauri v2）——推荐入口

```powershell
# 首次需要先构建桌面壳（独立 crate，复用同一套 Studio server）
cargo build --manifest-path desktop/Cargo.toml
cargo run --manifest-path desktop/Cargo.toml -- examples/polyglot-demo
# 或直接运行：desktop\target\debug\autoatlas-desktop.exe [projectRoot]
```

- 原生无边框窗口（1600×1000，最小 1280×760，WebView2 运行时）：**顶栏空白处拖拽窗口**、双击最大化；右上角自绘最小化 / 最大化 / 关闭。窗口控制只在桌面模式显示，浏览器版仍可用。
- **文件打开与手动编辑**：Project 树点击文件名 / 文件 chip / `Ctrl+P` 快速打开 → 中央可编辑代码 Tab（行号、dirty 圆点、`Ctrl+S` 保存、关闭未保存确认）。后端 `GET /api/file?path=…` / `POST /api/file`（只读 UTF-8 文本、≤2 MiB、只允许项目根内已有文件，拒绝 `..` / 绝对路径 / `.git` / `node_modules`）；**保存带 `baseHash` 乐观锁：磁盘被外部改动 → 409 冲突对话框（取消 / 重载磁盘版 / 用我的内容覆盖）；每次覆盖前备份上一版（每文件 20 份）、历史版本可恢复**。
- **菜单栏**：文件 / 编辑 / 视图 / 构建 / 窗口（仅桌面）/ 帮助，含 Ctrl+P、Ctrl+S、Alt+1/2/3、编辑撤销/重做、面板开关、窗口控制、关于 v0.3.0。
- **左右边栏**：拖拽分隔条调宽（localStorage 记忆、双击复位、键盘微调）；Project 树带刷新/展开全部与 active/open 高亮；竖栏图标 active/收起；Problems 可折叠。
- **小浮窗可拖**：全部 dialog（重命名 / 提取 / 帮助 / 未保存 / 关于）与快速打开面板都可用顶部拖动、视口内 clamp、双击复位，不劫持输入/按钮。
- 桌面端详细：[desktop/README.md](desktop/README.md) ｜ UI 操作/快捷键/API：[studio/README.md](studio/README.md) ｜ **全项目完善总计划：[PROJECT_MASTER_PLAN.md](PROJECT_MASTER_PLAN.md)** ｜ 核心空缺清单：[CORE_GAP_AND_COMPLETION_PLAN.md](CORE_GAP_AND_COMPLETION_PLAN.md) ｜ 长期全量台账：[docs/GAP_ANALYSIS_AND_PLAN.md](docs/GAP_ANALYSIS_AND_PLAN.md)。

**当前桌面/编辑器的边界**：还没有 MSI/NSIS 安装包 / 代码签名 / 默认开启的自动更新 / 单实例；自动更新为**可选**的当前用户每日计划任务（`install.ps1 -AutoUpdate` 或 `scripts/update.ps1 -RegisterAutoUpdate`，默认关闭，见 [docs/UPDATES.md](docs/UPDATES.md)），不是桌面端内建的 Tauri updater；桌面 release 未单独构建（debug 已实测）；没有原生“打开文件夹/最近项目”对话框（启动时用 CLI 参数或 `AUTOATLAS_PROJECT_ROOT` 指定根）；编辑器是轻量 textarea（无语法高亮/多光标/查找替换；保存冲突已做 hash+409 对话框，但无 watcher/自动重读/自动保存草稿/崩溃恢复/三方合并）；浮窗位置仅当前会话保存；本地 API 已加 Host/Origin/JSON/4MB 体限制，但尚无 token 鉴权。

演示仓库（同一个仓库里同时有 TS、Python、Java/Kotlin、C++）：

```powershell
.\target\release\atlas.exe analyze examples/polyglot-demo
.\target\release\atlas.exe assess  examples/polyglot-demo
.\target\release\atlas.exe gate    examples/polyglot-demo --quiet    # exit 1 → BLOCKED

.\target\release\atlas.exe prompt examples/polyglot-demo `
  --module python/app/billing --id T-demo `
  --goal "Break the billing/auth boundary and the invoice/order cycle without changing public APIs"
```

演示仓库的评估结果（v0.2.0 实测）：

```
Verdict: BLOCKED · 8 blocking · 1 advisory
✗ cycles   ts/billing/invoice.ts ↔ ts/orders/order.ts
✗ cycles   python/app/billing/invoice.py ↔ python/app/orders/order.py
✗ cycles   java/src/main/java/com/acme/billing/Invoice.java ↔ .../orders/Order.java
✗ cycles   cpp/src/billing/invoice.hpp ↔ cpp/src/orders/order.hpp
✗ boundary 4 种语言各自的 billing → auth（同一份边界规则，语言无关）
! largeFile python/app/legacy/giant.py 411 lines (limit 400)
unresolvedImport = pass
```

---

## CLI

| 命令 | 作用 |
|---|---|
| `atlas init [path] [--force]` | 生成 `.autoatlas/quality.yaml` |
| `atlas analyze [path] [--json]` | 扫描仓库 → `project.map.json`、`dependency.graph.json`、`report.md` |
| `atlas assess [path] [--no-baseline] [--json] [--run-commands] [--sarif <file>]...` | Quality Passport → `assessment.json`、`passport.md`、`assessment.sarif` |
| `atlas gate [path] [--no-baseline] [--quiet] [--run-commands] [--sarif <file>]...` | CI 门禁：`0` 通过（含 advisory）/ `1` BLOCKED 或 UNKNOWN / `2` 执行错误 |
| `atlas audit [path] [--json]` | **零配置入口**：一次静态评估给出紧凑摘要（Verdict、blocking / advisory、cycles、boundary、unresolved、languages）；`--json` 输出单个 `autoatlas.audit` JSON；退出码同 gate（`0` 通过 / `1` BLOCKED·UNKNOWN / `2` 错误） |
| `atlas badge [path] [--out <file>] [--from-json <file>]` | **可分享徽章**：确定性 shields 风格 SVG（verdict 配色 + blocking 数）；默认 stdout，`--out` 写文件，`--from-json` 接 `audit --json` / `assessment.json`（`-` 读 stdin；UTF-8 可带 BOM，或带 BOM 的 UTF-16LE/BE）；成功渲染 exit `0`（不是门禁），出错 exit `2` |
| `atlas evidence [path] [--json] [--out <file>] [--run <id>]` | **证据链投影（A3，只读）**：读已有 `.autoatlas/assessment.json` + `project.map.json`（+可选 `runs/<id>/run.json`），产出 `autoatlas.evidence` v1：模块 → finding → 证据事件；缺数据进 `gaps`，不执行 agent/commands、不写 assessment；成功产出 exit `0`（即使 BLOCKED），缺/坏 artifacts exit `2`；详见 [docs/EVIDENCE_CHAIN.md](docs/EVIDENCE_CHAIN.md) |
| `atlas prompt [path] --goal "..." --module <module>` | 自动生成任务卡 + 提示词；也支持 `--scope <glob>`、`--id`、`--max-context-chars`、`--print` |
| `atlas fix-prompt [path] [--id <id>] [--print] [--run-commands] [--sarif <file>]...` | 把当前 blocking findings 自动转成带 BLOCKERS 列表的修复提示词（可 opt-in 命令/SARIF blockers；command-only 无文件仍无法生成 scope） |
| `atlas rewrite [path] --agent-cmd <cmd> [--task <id>] [--max-attempts 3] [--timeout-secs 600] [--in-place] [--run-commands] [--sarif <file>]... [--allow-out-of-scope] [--max-total-seconds 1800] [--max-changed-files 50] [--id <id>] [--json]` | **Auto Rewrite 闭环**：Gate → Fix Prompt → Agent（stdin）→ 重验 → 反馈重试；默认隔离工作副本，`--in-place` 快照+失败回滚；**Trust Guard**：policy/baseline 防篡改、SCOPE 强制、总时间/改动数预算；`--sarif` 输入快照防 agent 篡改 |
| `atlas auto-prompt [path] [--id <id>] [--json] [--write]` / `--apply <id> --expect-hash <hash> --yes` | **C1/C2 证据驱动 prompt 草稿**：只读证据生成确定性修复 prompt（无 LLM、不跑 agent）；默认只打印/不写；`--write` 只写 `.autoatlas/auto/prompts/<id>.{md,json}`；`--apply --expect-hash --yes` 才复制到 active `.autoatlas/prompts/<id>.md`（evidence 变更→stale 拒绝） |
| `atlas auto-rewrite [path] --approve <id>:<hash> --agent-cmd <cmd> ...` | **C4 审批式自动 rewrite**：必须显式 `--approve ID:HASH` 匹配当前草稿与已 apply 的 active prompt；always isolated、不 in-place/out-of-scope、max-attempts 1..5（默认2）、总时长 ≤3600s（默认900）、改文件 ≤200（默认20）；`--run-commands` 才跑命令；失败/无批准 exit2 不启 agent；CI 不应调用 |
| `atlas proof [path] [--run <id>] [--json] [--out <file>]` | **Change Proof MVP**：只读把一次 rewrite run 的已记录事实写成 `autoatlas.change_proof`（run 状态/verdict/before-after 快照/改动文件/SCOPE/预算/命令/证据 gaps/prompt 与 artifact sha256/limitations）；确定性 `proofHash = sha256(canonical-json(body without proofHash))`；`verified` 仅当五个 recorded 门控全过才 true（缺失 false+reason，不推断）；`--out` 原子写；report 不是 gate（false 仍 exit0）；不改 artifacts、不重跑验证 |
| `atlas proof verify <file> [--json]` | 离线**自校验** proof 的结构/内部一致性/proofHash：合法 exit0 / 篡改或无效 exit1 / 不可读用法 exit2；**self-integrity only（防无意篡改），不是签名、来源认证或重新执行验证** |
| `atlas mcp [--root <path>]` | stdio MCP server：项目地图 / 依赖图 / 质量护照 / run gate / 生成任务与修复提示词 |
| `atlas studio [path] [--port 4317]` | 启动本地 Atlas Studio：JetBrains 风格图形界面（http://127.0.0.1:4317/） |
| `atlas link [path] [--dry-run] [--check] [--root DIR] [--json]` | **Auto Link CLI**：把托管块写入/更新 `AGENTS.md` / `CLAUDE.md` / `.cursor/rules/autoatlas.mdc`（块外逐字节保留、BOM/UTF-16/CRLF 保留、幂等、all-or-nothing；`--check` 有变更 exit 1；`--dry-run` 不写） |
| `atlas baseline set [path]` | 把当前 findings 的 fingerprint 冻结为 baseline |
| `atlas baseline status [path]` | 查看 baseline 数量 |
| `atlas version` | 版本 |

> 退出码（门禁类命令 `audit` / `gate`）：`0` = 通过（允许 advisory）；`1` = 策略阻断或 `UNKNOWN`（fail closed）；`2` = 用法 / 执行错误。`badge` 是渲染器：成功写出即 `0`（即使 verdict 为 BLOCKED），出错 `2`，不要拿它当门禁；`atlas link --check` 有变更时 `1`（见上表）。

---

## Atlas Studio（图形化结构重做，JetBrains New UI 风格）

```powershell
.\target\release\atlas.exe studio examples/polyglot-demo --port 4317
# 浏览器打开 http://127.0.0.1:4317/
```

- 界面：JetBrains New UI 暗色 IDE 风格 —— 顶部菜单/工具栏、左右 tool window 栏、Project 工具窗、编辑器 tab、中央架构画布、右侧 Inspector / Atlas 助手面板、底部状态栏与 Problems。
- 在画布上做图形操作 → 产生 StudioOp → 点「编译计划」→ `POST /api/compile` → 返回 StructurePlan（tasks / warnings）+ 每个任务的 Prompt；可预览完整提示词并复制。
- 支持的 StudioOp：
  - `forbidEdge` / `allowEdge`（选中模块后点击目标模块；**编译时落盘 `.autoatlas/structure-policy.yaml` 并进入 Gate**）
  - `moveFile`（展开模块后把文件 chip 拖到另一个模块卡片 → 任务）
  - `renameModule`（模块重命名 → 任务）
  - `extractModule`（多选文件 → 提取为新模块 → 任务）
  - `lockContract`（**锁定模块当前文件内容 SHA-256**；文件改动/缺失 → `boundary` finding）
- 后端接口：`GET /api/state`（projectMap + assessment + config）、`POST /api/compile`（ops → plan+prompts+policy report）、`POST /api/rewrite`（Studio 执行改写）、`GET/POST /api/file`、`GET /api/health`；静态资源来自 `studio/`。
- 编译预览会写入 `.autoatlas/structure-plan.json`、`.autoatlas/prompts/Txx.md`、`.autoatlas/tasks/Txx.yaml`，以及策略操作时的 `.autoatlas/structure-policy.yaml`。
- **Studio 画布本身不直接改代码**；可由「执行改写」调用 `atlas rewrite` 驱动外部 agent（并经过 Gate 重验）。
- **R2a 结构策略**（权威文档 [docs/STRUCTURE_POLICY.md](docs/STRUCTURE_POLICY.md)）：
  - `forbidEdge(from,to)`：任何 Internal import 从模块 from 指向模块 to → `ruleId=boundary`、`Forbidden edge violation`；无现存依赖也落规则供未来使用。
  - `allowEdge(from,to)`：模块对级别的全局例外；可放行 `quality.yaml` glob boundary 与 policy forbid（但不豁免 cycles / lock）。
  - `lockContract(module)`：记录该模块所有源文件的 SHA-256（内容锁，不是 API 符号锁）；之后任一文件 hash 变化/缺失 → `ruleId=boundary`、`Locked contract changed`。再次 `lockContract` 可刷新锁；没有 unlock op（手删 yaml 条目）。
  - `load_config` 合并 `quality.yaml` boundaries + structure policy；`assess`/`gate` 统一执行；`compile_value` 返回 `policy` report（changed / counts / warnings）。
  - 限制：lock 会阻止 `atlas rewrite` 自动改该模块；`rename/move/extract` 不迁移已有规则；被 allow 的模块对全局优先；详见文档。

---

## v0.2 实际实现（语言无关核心）

### 核心 IR（不绑定任何语言）

- `ImportKind`：`internal / package / builtin / system / unresolved`
- `SourceFile`、`ModuleInfo`、`ProjectMap`、`DependencyGraph`
- `Finding`（fingerprint / evidence / freshness / blocking）、`GateSummary`、`DimensionSummary`
- `Assessment`（Verdict、metrics、findings、unknowns、provenance）
- `LanguageCoverage`：每种语言的 adapter、文件数、能力矩阵、已做 / 未做检查

JSON 输出使用 camelCase 字段（Schema v0.2）。

### 多语言适配器（`src/adapters/`）

`LanguageAdapter` trait 的接口很小：

```rust
trait LanguageAdapter {
    fn id(&self) -> &'static str;
    fn display_name(&self) -> &'static str;
    fn extensions(&self) -> &'static [&'static str];
    fn capabilities(&self) -> Capabilities;
    fn analyze(&self, path: &str, text: &str) -> ParsedFile;
    fn resolve(&self, from: &str, raw: &RawImport, view: &ProjectView) -> ResolvedSpec;
}
```

新增语言只需注册一个 adapter；核心的图、循环检测、边界、Finding、Passport、Prompt 都不用改。

| 适配器 | 语言 | 当前能解析的导入 | 解析方式 |
|---|---|---|---|
| `typescript` | TS / TSX / JS / JSX / MJS / CJS | `import ... from`、`export ... from`、`require()`、动态 `import()` | 轻量静态提取 + 相对路径与扩展名解析 |
| `python` | `.py` / `.pyi` | `import x, y`、`from a.b import c`、相对导入 `from .x import y` | 以源码路径生成 dotted module 索引；常见 stdlib 归为 builtin |
| `jvm` | `.java` / `.kt` / `.kts` | `import a.b.C`、`import static`、`package` 声明 | 以 `package + 文件名 → 类` 的近似 FQN 索引解析；Java/Kotlin stdlib 归为 builtin |
| `clike` | `.c` `.h` `.cc` `.cpp` `.cxx` `.hpp` `.hh` `.hxx` | `#include "..."`、`#include <...>` | 相对路径 / 仓库后缀匹配；找不到的尖括号头文件视为 system |
| `go` | `.go` | `import "x"`、别名 / 点 / 空白导入、分组 `import (...)` | go.mod module 前缀 → 目录包文件；无点号首段 → stdlib；带点 → 外部 package |
| `rust` | `.rs` | `use crate/self/super::...`、分组 use-tree、glob、`mod foo;` | Cargo `src/foo.rs` / `src/foo/mod.rs` 布局映射；std/core/alloc → builtin |
| `csharp` | `.cs` | `using`、`using static`、`global using`、别名；`namespace` | namespace → .cs 映射；`System.*` → builtin |
| 尚未加入 | Ruby、PHP、Swift ... | — | 语言无关核心已准备好，适配器尚未实现 |

**当前所有 adapter 的能力矩阵**：`imports = true`；`exports = false`、`complexity = false`、`package_graph = false`（在 `project.map.json` 的 `languageCoverage` 里如实声明）。

**TypeScript 别名（R3 前置）**：`typescript` adapter 会读取每个源文件最近的 `tsconfig.json` / `jsconfig.json`，解析 `compilerOptions.baseUrl` + `paths`（单 `*` 通配、exact、多候选、JSONC 注释/trailing comma）；命中但目标缺失 → `Unresolved`，不再静默当 `Package`。不解析 `extends` / project references / package exports；`baseUrl` 未命中时仍按原规则回落。测试：`tests/tsconfig_alias.rs` 7 项 + demo `examples/tsconfig-alias-demo/`。

### 质量规则（对全部已接入语言统一执行）

| ruleId | 维度 | 默认 gate | 查什么 |
|---|---|---|---|
| `cycles` | architecture | block | 文件级循环依赖（Tarjan SCC） |
| `boundary` | architecture | block | 任意语言的 internal import 违反 `architecture.boundaries`（glob → 目标 glob） |
| `unresolvedImport` | correctness | block | 适配器判定为 unresolved 的导入 |
| `largeFile` | architecture | warn | 文件行数超过阈值 |
| `secret` | security | block | 硬编码密钥模式（输出不含明文） |
| `moduleWithoutTests` | test-strength | off | 模块没有测试文件（可手动开启） |

- **Verdict**：`PASS` / `PASS_WITH_ADVISORY` / `BLOCKED` / `UNKNOWN`。
- **Baseline**：`atlas baseline set` 后，存量 findings 标 `existing` 且不阻断；`--no-baseline` 可重新阻塞。
- **Assessment**：`dimensions` 八维里如实标 `checked / partial / not_run`；`unknowns` 写明未测内容。
- **确定性**：同一 repo / 配置重复运行，fingerprint 与 verdict 稳定（测试覆盖）。
- 配置示例：`examples/polyglot-demo/.autoatlas/quality.yaml`（一份 `**/billing/** → **/auth/**` 规则同时命中 4 种语言）。

### Auto Prompt

- `--module <path|唯一短名>` 或 `--scope <glob>` 选目标。
- 上下文顺序：**scope 目标文件 → 直接内部依赖 → 相关测试 → importer**；行号化；受 `--max-context-chars` 总预算约束。
- 自动注入：通用 invariants + 配置里的所有 boundary 规则 + `package.json` scripts 生成的 verify 命令 + `atlas gate .`。
- 产物：`.autoatlas/tasks/<id>.yaml`、`.autoatlas/prompts/<id>.md`、`.autoatlas/prompts/<id>.context.json`。
- 提示词骨架：`ROLE / TASK / SCOPE / READ / INVARIANTS / DONE WHEN / FORBIDDEN / OUTPUT`。

---

## v0.2.1 新增：闭环与连接

### Gate → Fix Prompt

- `atlas fix-prompt` 读取当前 assessment 的 **blocking findings**，自动生成一份带 `BLOCKERS:` 列表的修复提示词：scope 覆盖 finding 文件、cycle 的全部文件、boundary 的目标文件；上下文仍按依赖图切片。
- 若 gate 已绿或 findings 已被 baseline 冻结 → 拒绝生成（`No blocking findings — nothing to fix.`）。
- 演示：`atlas fix-prompt examples/polyglot-demo --id T-fix-demo`（8 blockers → 13 scope files）。

### SARIF 2.1.0

- 每次 `assess` / `gate` 都写出 `.autoatlas/assessment.sarif`。
- 映射：blocking → `error`；advisory 且 critical/high → `warning`；其余 → `note`。
- 每条 result 带 `ruleId`、`locations`、`partialFingerprints["autoatlas/v1"]`、`properties.evidence` / `remediation`。
- 任何支持 SARIF 的 CI / IDE 都可消费；GitHub Code Scanning 上传尚未接。

### MCP stdio server

- `atlas mcp --root <repo>`：newline-delimited JSON-RPC 2.0，支持 `initialize` / `ping` / `tools/list` / `tools/call`。
- 6 个工具：`atlas_get_project_map`、`atlas_get_dependency_graph`、`atlas_get_quality_passport`、`atlas_run_gate`、`atlas_generate_task_prompt`、`atlas_generate_fix_prompt`。
- 通用客户端配置示例：`examples/mcp-config.json`（按你的路径改 command/args）。
- 已通过原始 stdio JSON-RPC 集成测试；**尚未在具体 harness 客户端实测**。

---

## Auto Rewrite：Gate → Fix Prompt → Agent → 重验 → 重试（核心闭环）

```powershell
# 1) 默认隔离：在 .autoatlas/runs/<id>/workspace 副本上跑，原项目不动
.\target\release\atlas.exe rewrite . --id fix-demo `
  --agent-cmd "<你的 coding-agent CLI：从 stdin 读 prompt，在 cwd 直接改文件>" --max-attempts 3

# 2) 直接把验证通过的改动写进原项目；先自动快照，失败/异常自动恢复
.\target\release\atlas.exe rewrite . --agent-cmd "<...>" --in-place

# 3) 执行 Studio / prompt 生成的任务（首次 prompt 读 .autoatlas/prompts/<ID>.md）
.\target\release\atlas.exe rewrite . --task T01 --agent-cmd "<...>"
```

- **闭环**：初检（analyze + assess）→ 生成/读取 Prompt → 把完整 prompt 写入 agent stdin、cwd=工作区（注入 `ATLAS_RUN_ID` / `ATLAS_ATTEMPT` / `ATLAS_PROMPT_FILE` / `ATLAS_REWRITE=1`）→ 捕获 stdout/stderr → 重新 analyze + assess → 成功条件 `verdict` 非 BLOCKED/UNKNOWN 且 `blockingCount==0`；否则用**最新 blockers** 重新生成 Fix Prompt 重试（默认 3 次）。
- **隔离与回滚**：默认复制到 `.autoatlas/runs/<run-id>/workspace`（跳过 target/.git/node_modules 等），成功保留 workspace 并报告 changed files；`--in-place` 先快照到 `runs/<id>/backup`，成功保留改动和备份，失败/异常恢复被改/删/新文件并重验，`restored:true`。重复 `--id` 拒绝覆盖。
- **Trust Guard（R1 + R2）**：每轮比对 `.autoatlas/quality.yaml` / `.autoatlas/baseline.json` / **`.autoatlas/structure-policy.yaml`** 的哈希，agent 篡改/删除/新建其一 → **violation** 并改用内存中的可信 Config/baseline 重新评估；隔离复制与 in-place snapshot/恢复也包含 structure policy；prompt `SCOPE` 强制（越界默认 violation，`--allow-out-of-scope` 才降 warning）；总预算 `--max-total-seconds`（默认 1800，0 关闭）与 `--max-changed-files`（默认 50，0 关闭）。`status: violation | budget_exceeded` 时 exit 1，**即使 `finalVerdict` 是 PASS 也不接受**（消费方以 status/exitCode 为准）。
- **产物**：`attempt-NN.prompt.md`（实际 stdin 全文）、`attempt-NN.log`、`run.json`（status/mode/attempts/finalVerdict/changedFiles/restored；R1 增 `scope` / `outOfScopeFiles` / `policyViolations` / `allowOutOfScope` / `budget` / `stopReason` / `totalDurationMs`）、`summary.md`（违规显示 NOT ACCEPTED）；`--json` 输出 run.json。
- **退出码**：`0` passed 或 already_green；`1` exhausted / violation / budget_exceeded；`2` 参数 / IO / 内部错误。已绿仓库不调用 agent。
- **Agent 契约**：任何 CLI agent 均可；runner 在 prompt 末尾追加“直接改 cwd 文件”的 `AUTO-REWRITE RUNNER CONTRACT`（覆盖原 Fix Prompt 的 diff-only 输出要求），原文保留在 prompt 文件中。
- **真实 LLM / 真实 agent（Claude Code / Codex 等）尚未实测**；测试用 Node 假 agent 验证闭环（27 项）。没有内置模型调用、git worktree/commit/PR、token/模型成本预算、强沙箱；`--timeout-secs` 只限单次 agent（总预算另有 `--max-total-seconds`，但不中途抢占正在跑的验证）；成功隔离副本需人工审阅后应用；`--in-place` 不备份跳过重目录/symlink 的变化，强杀/断电无法自动回滚；Trust Guard 是事后检测而非 OS 沙箱（看不到被跳过目录/仓库外改动）。详见 [docs/AUTO_REWRITE.md](docs/AUTO_REWRITE.md)。
- **R1 手测（lead，2026-12-31）**：假 agent 修好循环但关掉 `cycles` gate → `status=violation`、`policyViolations=.autoatlas/quality.yaml`、`stopReason=policy_tamper+scope_violation`、exit 1、原项目 policy 未变；summary NOT ACCEPTED。
- **R2b Studio「执行改写」**：在 Prompt 标签头部点 **执行改写**（或 Build 菜单「执行改写…」）→ 弹出可拖动 dialog：填 agent 命令、选择「隔离运行（默认）」或「直接改写原项目（in-place）」、maxAttempts（1–20）、可选同时执行 quality.yaml 外部命令 → `POST /api/rewrite` 同步等待 → 结果面板显示 status 徽标、exitCode、attempts、finalVerdict/finalBlocking、changedFiles、policyViolations/outOfScopeFiles、budget/stopReason、runDir 与 summary。原位模式必须先保存/关闭 dirty 文件并确认警示；完成后自动重载状态；隔离模式成功不会自动合入源项目。运行中不可取消/关闭 dialog；409 = 已有运行。限制：同步阻塞无流式、无取消、仅暴露部分选项、agent 命令为明文 shell（不内置/不验证 agent）。

---

## R3：Gate truth + 入口一致 + 计划版本 + 文件保存可靠性（2026-12-31；当前全量 281 tests）

### Gate 说真话：`verification.strict`

`.autoatlas/quality.yaml` 可写：

```yaml
verification:
  strict: true            # 默认 false = 兼容旧 verdict
commands:
  - id: unit-tests
    command: "npm test"
    required: true        # required 命令才计入 required evidence
    timeoutSecs: 300
```

- **默认 `strict: false`**：旧 verdict/退出码完全不变（兼容）。
- **`strict: true`** 真值表（优先级从上到下）：`blocking>0 → BLOCKED`；`sourceFiles==0 → UNKNOWN`；**required 证据不完整 → UNKNOWN**；否则有 findings → `PASS_WITH_ADVISORY`，否则 `PASS`。
- required evidence = `commands` 中 `required: true` 的 id；`evidenceComplete` 仅当 required 非空且全部出现在 `executedChecks`；required fail/timeout 仍算“已测”，但 finding 会 BLOCKED；仅 optional 命令或没有 commands → `evidenceComplete=false` → strict 下 UNKNOWN。
- `Assessment.verification` 新字段：`strict / requiredCommands / executedRequired / missingRequired / evidenceComplete / reasons`；strict 缺证时 reasons 也进 `unknowns`；`passport.md` 有 `## Verification` 段落；`atlas gate` 既有 UNKNOWN→exit 1 自动生效。
- 例：strict、required=unit；不带 `--run-commands` → `UNKNOWN`/exit 1；带 `--run-commands` → `PASS`/exit 0（lead 实测）。
- **限制**：只有命令 gates 算 required evidence；dimensions 仍是旧 checked/partial/not_run（五态未做）；SARIF/coverage/mutation 不计入 coverage；`true` 命令也会满足 evidence —— 信任配置。文档：[docs/QUALITY_GATES.md](docs/QUALITY_GATES.md)。

### 入口一致（runCommands / sarif / strict）

| 入口 | runCommands | sarif | 说明 |
|---|---|---|---|
| `atlas assess` / `gate` | `--run-commands` | `--sarif` ×N | cwd 相对 |
| `atlas fix-prompt` | 新增 `--run-commands` | 新增 `--sarif` ×N | blockers 可含 command/SARIF；command-only 无 file → 仍 exit 2 不伪造 scope；strict UNKNOWN 报 gap |
| MCP `get_quality_passport` / `run_gate` / `generate_fix_prompt` | `runCommands` bool | `sarifFiles` string[] | root 相对→绝对；gate 额外返回 `verification`、`unknowns` |
| Studio `GET /api/state` | `?runCommands=1` | `?sarif=<rel>` ×N | 默认静态；`state_value(root)` 仍默认；新增 `state_value_with_options` |
| Studio `POST /api/rewrite` | `runCommands` | `sarifFiles` | `sarifFiles` root 相对；UI 只发自身已有字段 |
| `atlas rewrite` | `--run-commands` | **新增 `--sarif` ×N** | cwd 相对；输入字节在 agent 前读入内存并快照到 `runs/<id>/inputs/`；agent 改原报告/inputs 不能弱化 gate；缺失提前 exit 2 |

- 细节、路径解析、限制：[docs/ENTRY_CONSISTENCY.md](docs/ENTRY_CONSISTENCY.md)。**Studio UI 尚无 state 级 runCommands 开关**（API/helper opt-in）；strict 下不传该选项的 clean 树按设计 UNKNOWN。

### 计划版本化（S2-05）

- `StructurePlan` 新增 **`planHash`**（64 hex SHA-256，材料 = schemaVersion + ops + tasks + warnings + summary + baseCommit；不含时间/prompt）与 **`baseCommit`**（有 git 时 full HEAD；无 git 时省略）。
- Studio compile 归档：`.autoatlas/structure-plans/<hash>.json` + `<hash>/prompts/Txx.md` + `<hash>/tasks/Txx.yaml`（不可变、旧 hash 不覆盖）；latest `.autoatlas/structure-plan.json` / `.autoatlas/prompts` 仍保留兼容（旧的 latest 会被新编译覆盖）；`.autoatlas/structure-plans/index.json` 去重索引。
- 同一 ops 重复编译 hash 相同、归档与 index 不重复；不同 ops 或新 commit → 新 hash、旧档保留。`dependsOn` 现显式排序去重；DAG 语义仍仅 scope 交集（module 级依赖未加）。
- **限制**：无 `--plan` 选择器 / 旧归档 task 不能一键重放（rewrite 仍读 latest prompt）；无 git 不绑定 commit；ops 顺序入 hash；无 GC/签名/并发锁。详见 [docs/PLAN_VERSIONING.md](docs/PLAN_VERSIONING.md)。

### 文件保存可靠性（S3-04，2026-12-31）

- `GET /api/file` 返回 `hash`（文件字节 SHA-256）；`POST /api/file` 接受 `baseHash`：磁盘 hash 不符 → **HTTP 409** `{code:"conflict", currentHash, currentContent, bytes, error}`，不写盘不备份；成功返回 `{hash, backup, unchanged}`。
- Studio 保存自动带 baseHash；409 → 可拖动冲突对话框：**取消**（保留本地 dirty）/ **重新载入磁盘版本** / **用我的内容覆盖**（用 currentHash 重试；再次 409 不自动循环）；成功更新 savedHash + toast 提示上一版已备份。
- 写前备份到 `.autoatlas/backups/files/<rel>/<timestamp>-<ns>-<NN>.bak`（每文件保留最新 20）；编辑工具栏「历史版本」→ 列表 → 恢复旧版（当前版本也先备份，恢复可逆；dirty 时先 confirm）；API：`GET /api/file/history?path=`、`POST /api/file/restore {path, backup}`。
- 测试：`tests/file_safety.rs` 7（hash/正确 baseHash 保存+备份/过期 409 完整磁盘态/相同内容 no-op/legacy 无 baseHash/history+restore 可逆/路径校验/20 上限）；lead HTTP 手测：stale → 409 conflict/hash len 64/磁盘未变；good save 200 + backup；history 1；restore 200 restoredFrom；`atlas link` dry-run/check/写入另测。
- UI 真实 E2E 33/33（真实 409 + 取消/重载/覆盖 + 历史恢复 + dirty confirm）；stub 66/66；旧回归 flow 165、file-flow 97、final-reg 22、polish 147、tauri 21、rewrite-flow 80、rewrite-e2e 38、offline 16 全过。截图 `studio/screenshots/24-conflict-dialog.png`…`27-history-restored.png`。
- **限制**：仅在保存时检测（无 watcher/自动重读）；无自动保存草稿/崩溃恢复/搜索替换；无 diff/三方合并；覆盖无二次确认；备份仅 20 份、非加密、非 git 替代；删除文件不在 history；URL/HTTP 路径仍未 token 鉴权（loopback Host/Origin 守卫生效）。文档：[docs/FILE_SAFETY.md](docs/FILE_SAFETY.md)。

### R4a：`atlas link` CLI（Auto Link）

- `atlas link [PATH] [--dry-run | --check] [--root DIR] [--json]`：写/更新 `AGENTS.md`、`CLAUDE.md`、`.cursor/rules/autoatlas.mdc` 的 managed block（`<!-- BEGIN AutoAtlas managed block -->` / END）。
- 状态 `created / appended / replaced / unchanged`（预览 `would-*`）；块外逐字节保留；保留 UTF-8 BOM、UTF-16 LE/BE BOM、CRLF/LF；新文件 UTF-8 no BOM + LF；幂等；all-or-nothing（任何目标 marker 重复/半截/编码错误 → exit 2 不写任何目标）；`--check` would-change exit 1；`--dry-run` exit 0；`--json` 输出数组。
- canonical 块 = `examples/harness/AGENTS.atlas.md`（`include_str!` 同一份）；旧的 `scripts/atlas-link.ps1/.sh` 保留；`docs/CI_AND_IDE.md` 已指新 CLI。
- 测试 `tests/link.rs` 19；当前全量 281；lead 手测：dry-run 3 would-create / no files；写 created 3；check exit0；第二遍 unchanged。文档：[docs/ATLAS_LINK.md](docs/ATLAS_LINK.md)。
- **限制**：只写三个固定文件；不支持纯 CR/UTF-32/无 BOM UTF-16/GBK；无锁/并发检测；不装 pre-commit、不改 workflow、不动示例块；未在 Linux/macOS 实机跑。

---

## v0.3.0 新增：质量深度 + 更多语言

### 外部命令 gates（`--run-commands`）

在 `.autoatlas/quality.yaml` 增加：

```yaml
commands:
  - id: tests
    command: "npm test"        # Windows cmd /C，类 Unix sh -c
    timeoutSecs: 120           # 默认 120，可为小数
    required: true             # 默认 true
    dimension: correctness     # 默认 correctness
```

- 只有 `atlas assess --run-commands` / `atlas gate --run-commands` 才执行；**默认完全不跑命令**。
- 捕获 exit code、耗时、stdout/stderr 尾部（最多 4000 chars、截断标记）；超时杀整棵进程树。
- 写入 `assessment.executedChecks[]`（id / command / status / exitCode / durationMs / outputTail / outputTruncated / required / dimension）。
- 失败生成 `command.<id>` finding：required 失败 → blocking（verdict BLOCKED）；optional 失败 → advisory。`render_passport` 有 `## Checks` 表与失败输出块。
- 命令失败**不适用 baseline**（run-local 语义）；`baseline set` 不执行命令。仅 assess/gate 支持——MCP、Studio、fix-prompt 仍是纯静态评估。

### SARIF 导入（`--sarif <file>`，可重复）

- 支持 SARIF 2.1.x：任意语言的 linter / SAST 结果可作为外部 findings 进入统一 Assessment。
- `error` → high + blocking（verdict 可 BLOCKED）；`warning` → medium advisory；`note` → low advisory；`kind: pass/notApplicable` 跳过。
- ruleId 变成 `sarif.<tool>.<ruleId>`；文件/行号来自 `physicalLocation`；稳定 fingerprint = `sarif:<tool>:<rule>:<file>:<line>:hash(message)`，同指纹去重；`baseline set --sarif` 可冻结外部 findings。
- `invocations[].executionSuccessful=false` 生成 blocking 的 `sarif.<tool>.invocation`，避免分析器崩溃却被当作通过。
- 非法 JSON / 版本非 2.1.x / 缺 runs / 文件缺失 → CLI exit 2，不会静默通过。
- 示例：`atlas gate . --run-commands --sarif reports/eslint.sarif --sarif reports/codeql.sarif`

### 语言适配器扩展到 7 个 family

- 新增 **Go、Rust、C#**（`src/adapters/go.rs` / `rustlang.rs` / `csharp.rs`），`registry()` 现为 7 个 adapter。
- `tests/adapters_extra.rs` 7 项 + `examples/adapter-fixtures/{go,rust,csharp}`：Go 的 go.mod 前缀映射、Rust 的 Cargo 布局 / use-tree、C# 的 namespace 映射。
- 依然都是轻量静态提取（tokenizer / lexer 级，不是 tree-sitter / LSP）；能力矩阵 `imports=true`，其余 false；见 `languageCoverage.checksNotApplied`。

---

## 当前未实现 / 诚实边界

- **Auto Rewrite 已提供 agent-agnostic 的 `atlas rewrite` 闭环**（隔离副本 / `--in-place` 备份回滚 / 重验 / 有限重试 / `run.json` / summary / Trust Guard：quality + baseline + structure-policy 防篡改、SCOPE 强制、墙钟与改动文件预算），且 **Studio 已有「执行改写」入口**（`POST /api/rewrite`，需用户提供 agent 命令）。但尚无内置 LLM provider、无真实 Agent 实测、无 git worktree / commit / PR、无 token/模型成本预算、无强沙箱；同步调用无取消/流式进度；**Auto Scaffold / Auto Host 仍未实现**。
- 图形化 **Atlas Studio 画布 + StudioOp → StructurePlan** 已实现（`studio/` + `src/structure.rs`）；`forbidEdge` / `allowEdge` / `lockContract` 现在会落 `.autoatlas/structure-policy.yaml` 并在 `assess/gate` 生效（见 [docs/STRUCTURE_POLICY.md](docs/STRUCTURE_POLICY.md)），`moveFile` / `renameModule` / `extractModule` 仍只生成任务与 Prompt。
- 已提供 GitHub Action 模板 / CI workflow / Auto Link 脚本与文档（见 `docs/CI_AND_IDE.md`），；本仓库 CI workflow 已在 GitHub-hosted `ubuntu-latest` 真实通过（run 53087828484，2027-01-01：280 个 Linux 适用测试 + release build + demo analyze/assess/gate 合约 + artifact）；**`action.yml` 消费方示例 / AI-PR Guardian 与 Windows/macOS hosted runner 尚未实测**；无 PR 行内注释 / GitLab 集成 / LSP / VS Code 扩展；MCP 服务器只通过原始 stdio JSON-RPC 测试，尚未在具体 harness 实测。
- 质量语义：`verification.strict: true` 时 required 命令未测/未配置 → `UNKNOWN`（blocking 优先）；**默认 `strict: false` 仍是兼容的旧行为**。仅 `commands` 的 required entries 计入 evidence；dimensions 仍是旧 checked/partial/not_run（五态未做）；coverage / mutation / 内建 SAST 未实现。`--run-commands` / `--sarif` 已 opt-in 接到 CLI assess/gate/fix-prompt、MCP 三工具、Studio state query/rewrite API、rewrite CLI（Studio UI 仅 rewrite dialog 的 runCommands 勾选；state 级无 UI 开关）。`command.*` 无文件位置时不能生成 scoped fix prompt。
- 适配器是 **v0.3.0 轻量静态版本**（regex / tokenizer 级），不是 tree-sitter / LSP 语义级：动态 import、宏展开、反射、Kotlin 顶层函数 / 别名等可能漏或误判。TS 已支持最近配置的 `baseUrl` + 单 `*` `paths` 别名；仍不解析 `extends` / project references / package exports，多 `*` pattern 跳过。
- 复杂度、exports、package graph 未实现；`languageCoverage.checksNotApplied` 明示。
- 模块 = 源文件所在目录（启发式），不是架构师手工划分的模块。
- 已接入 7 个语言 family（TS/JS、Python、Java/Kotlin、C/C++、Go、Rust、C#）；Ruby / PHP / Swift 等尚未接入。

---

## 测试

```powershell
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
cargo test
```

`cargo test` 共 **281 个测试**全部通过（lib 46 + `tests/adapters_extra.rs` 7 + `tests/audit.rs` 10 + `tests/auto_prompt.rs` 11 + `tests/badge.rs` 14 + `tests/entry_consistency.rs` 10 + `tests/evidence.rs` 14 + `tests/file_safety.rs` 7 + `tests/gate_truth.rs` 10 + `tests/import_confidence.rs` 17 + `tests/link.rs` 19 + `tests/loops.rs` 3 + `tests/mcp_tools.rs` 5 + `tests/pipeline.rs` 4 + `tests/plan_version.rs` 5 + `tests/proof.rs` 13 + `tests/policy.rs` 15 + `tests/quality.rs` 13 + `tests/review.rs` 3 + `tests/rewrite.rs` 29 + `tests/structure.rs` 4 + `tests/studio.rs` 5 + `tests/studio_evidence.rs` 6 + `tests/studio_file.rs` 4 + `tests/tsconfig_alias.rs` 7）：

- **证据链投影（A3，2026-12-31）**：`atlas evidence` 只读生成 EvidenceBundle（`schemaVersion:"1"`, `kind:"autoatlas.evidence"`；root → module → finding；`evidence[]`/`gaps[]`/`unknowns[]`）；demo → 25 nodes / 10 evidence / 1 gap；`--run <id>` 支持 attempt 节点与相邻 attempt 序列比较（旧 run 无 before 快照 → 不伪造 diff）；`--out`/`--json`/人读；成功 exit0，坏 artifacts exit2；不修改 artifacts。新 `tests/evidence.rs` 14 + lib 5；全量 281。
- **证据链画布（B1/B2 + B3 后端，2026-12-31 深夜）**：`GET /api/evidence[?run=]`（same `autoatlas.evidence` v1；Studio 只读加载）+ `GET /api/runs`（最新 run 列表给选择器）；模块节点审计徽标（blocked/advisory/pass/unknown/not_run + finding 数；a11y text/aria）；检查器 **模块 → finding → 证据事件** 原生 button 折叠/展开、全部展开/收起、gaps、空态/错误重试、未记录对比显式提示；新 rewrite run 在 `attempts[].before/after` 记录真实 EvidenceSnapshot（verdict/blocking/advisory/findings 摘要/累计 changedFiles/verificationComplete；旧 run 兼容缺省 None）；`atlas evidence --run` 用真实 before/after → `attempt_before_after` comparison，旧 run 回退 attempt_sequence；不存 patch 文本、不伪造 diff。**B3 UI**：`GET /api/runs` → Studio run 选择器（当前审计/各 run）→ 真实 before/after verdict/blocking/findings/changedFiles 对比（无快照仍 not recorded）；真实 E2E runs-flow 17/17。新 `tests/review.rs` 3 + `tests/rewrite.rs` 29、`tests/evidence.rs` 14、`tests/studio_evidence.rs` 6；全量 **281**。截图 `studio/screenshots/29-node-audit.png`、`30-evidence-chain.png`、`31-run-before-after.png`。
**B4 人审**：`POST /api/review` + `.autoatlas/reviews.json`（approved/rejected/needs_work/unreviewed + note；独立于 gate artifacts）；evidence nodes 合并 `review`；模块级人审控件（草稿/保存/清除/错误重试/离线不显示）；**只记录、不改 verdict/findings**；坏 reviews.json → `reviews_unreadable` gap；真实 E2E review-flow 28/28、run probe 6/6、stub 18/18；截图 32；新增 tests/review.rs 3 + lib 1 + studio_evidence +1 → **281 tests**。限制：UI 暂无 run 选择器/真实对比展示分支未 E2E；B3 快照仅摘要、无 patch/diff。
- **C1/C2/C4 证据驱动提示词与审批式 rewrite（2026-12-31 深夜 / 2027-01-01）**：`atlas auto-prompt`（默认只读预览；`--write` 仅草稿；`--apply --expect-hash --yes` 人工确认后激活）；`atlas auto-rewrite --approve ID:HASH`（草稿 hash + active hash + evidence 必须一致，stale/哈希不符/未 apply → exit2 不启 agent；isolated、无 in-place/out-of-scope、有限 attempts/时长/改文件；`--run-commands` 仅显式；CI 禁用）；确定性草稿含 SCOPE/blockers/evidence/gaps；`tests/auto_prompt.rs` 11；未做 C3 外部 LLM 改 prompt；详见 [docs/AUTO_PROMPT.md](docs/AUTO_PROMPT.md)。
- **C Studio UI + Change Proof MVP（2027-01-01 上午）**：Studio Inspector 新增 `#auto-section`（证据加载后只读预览 `POST /api/auto/draft {write:false}` → 显式保存草稿 → 显式 apply → 显式勾选批准+agent 命令/上限 → `POST /api/auto/rewrite {approve:id:hash,...}`）；真实 E2E auto-flow 22/22（2-file cycle+fake agent，exit0 新 run/前后对比自动出现）、demo 探针 4/4、stub 38/38；截图 33/34；`atlas proof` + `atlas proof verify`：run.json+evidence → `autoatlas.change_proof`（281 tests 中的 13 项 proof 测试）；**自校验不是签名**；`docs/CHANGE_PROOF.md`。

- **导入置信度（T1-1，2026-12-31）**：`src/adapters/mask.rs` 词法掩码（注释/字符串内假 import 不再产生依赖；TS 动态 import/require 为 Medium；代码区 High）；`ImportConfidence` serde 默认 High；`gates.unresolvedImportConfidence: warn|block|off`（默认 warn；仅 High unresolved 走原 block 逻辑）；旧 181 tests 全绿，demo audit 数值不变；限制见 [docs/IMPORT_CONFIDENCE.md](docs/IMPORT_CONFIDENCE.md)。新增 `tests/import_confidence.rs` 17 + mask 单测 28（lib 40）。

- 4 个语言 family 的导入解析 / 内部解析 / 边聚合 / 能力矩阵
- 多语言 `BLOCKED`（8 blocking + 1 advisory）、确定性、baseline 幂等
- 语言无关 prompt（Python 模块范围 + 依赖/测试上下文 + boundary invariant）
- CLI 端到端：`analyze → gate(1) → prompt → baseline set → gate(0) → gate --no-baseline(1)`
- `fix-prompt`：从 8 个 blockers 生成 13 个 scope 文件；baseline 后拒绝生成
- SARIF 2.1：所有 findings 一一映射、artifact 落盘
- MCP stdio：initialize / tools/list / atlas_run_gate / atlas_generate_task_prompt / atlas_get_project_map
- Structure compiler：6 种 StudioOp（camelCase JSON）→ 有序任务 + warnings + dependsOn；op 顺序无关的确定性
- Studio API：`state_value`（四语言 state）与 `compile_value`（plan + prompts + 落盘 artifacts）
- 新增 adapter（Go / Rust / C#）：module / crate / namespace → 内部文件解析、builtin/package 分类、循环 finding
- 外部命令 gates：pass / fail / timeout / optional、截断、进程树杀死、executedChecks、verdict 重算、passport Checks 表、非法配置与 CLI 退出码
- SARIF 导入：level 映射、ruleIndex、kind 过滤、去重、verdict、baseline、invocation 失败、非法 SARIF 与 CLI
- Studio 文件 API：UTF-8 读、原子写回、路径沙箱（traversal / 绝对路径 / .git / node_modules / 二进制 / >2MiB 拒绝）
- **Auto Rewrite（tests/rewrite.rs 27 项）**：already_green 不调 agent；隔离成功/原项目不变；基于最新 blockers 的反馈重试；`--task` 首次 prompt；in-place 成功保留；in-place 耗尽自动恢复并删除新建文件；超时杀树且记录 timedOut；agent 非零退出但仍验证；baseline/`--no-baseline`/`--run-commands`；重复 run id；`--json` 与 run.json 一致；R1 新增 policy tamper / baseline tamper / scope violation / `--allow-out-of-scope` / task SCOPE 解析 / 总时长预算 / 最大改动文件 / in-place violation 回滚；R2 新增 structure-policy 篡改/新建、隔离复制生效、in-place 成功/篡改恢复并校验 SHA
- **结构策略（tests/policy.rs 15）**：apply 幂等/排序/未知模块 warning；forbid→boundary finding；allow 放行 glob boundary 与 forbid；lock 变更/缺失/刷新；无 policy 时 assessment 不变；load_config 合并；Studio compile 落盘并返回 policy report
- **TS 别名（tests/tsconfig_alias.rs 7 + lib 单测 3）**：paths 通配/exact/多候选、baseUrl 裸导入、最近 tsconfig 优先、JSONC、缺失→Unresolved、未命中仍 Package、相对导入回归
- **Gate truth（tests/gate_truth.rs 10）**：strict=false legacy 行为；strict=true 无 commands / required 未跑 → UNKNOWN（CLI exit 1）；required pass+`--run-commands` → PASS（exit 0）；only optional → UNKNOWN；required fail/timeout → BLOCKED 且 executedRequired 含 id；静态 blocking 优先；advisory + required pass → PASS_WITH_ADVISORY；verification coverage/passport/old JSON 兼容/模板
- **入口一致（tests/entry_consistency.rs 10）**：fix-prompt 的 `--run-commands`/`--sarif`；MCP 三工具 schema + runCommands/sarifFiles + verification/unknowns；Studio `state_value_with_options` 与真实 `/api/state?runCommands=1&sarif=...`；`/api/rewrite` sarifFiles；rewrite `--sarif` 的 blocked/缺失 exit2/agent 篡改输入无效
- **计划版本化（tests/plan_version.rs 5）**：planHash 确定性/与时间无关/baseCommit；同 ops 归档与 index 不重复；不同 ops 旧归档保留；latest 指向新 hash；写盘失败返回 Err；临时 git repo 的 baseCommit 绑定
- **Studio 执行改写 E2E（studio-ui，真实 release）**：38/38——真实 isolated passed（run.json 读取/磁盘校验）、真实 isolated violation、inPlace + dirty 阻止、inPlace + fake-tamper 违规→restored=true→磁盘恢复→重载状态；0 console error；另有 stub 80/80 覆盖 200/400/409/500/slow spinner。截图 `studio/screenshots/19-rewrite-passed.png` 等
- **R3 lead 手测**：strict+required 命令 fixture：无 `--run-commands` → `UNKNOWN`/exit1（evidenceComplete=false, missing=unit）；带 → `PASS`/exit0；加一份 error SARIF → `BLOCKED` 1 blocking `sarif.DemoLint.X1`/exit1；MCP tools/list 的 `atlas_run_gate` schema 含 `runCommands,sarifFiles`（6 tools）
- **文件保存可靠性（tests/file_safety.rs 7）**：GET hash；baseHash 匹配保存+备份旧字节；stale → Conflict 含当前磁盘态且不写/不备份；相同内容 no-op；legacy unchecked write；history newest-first+restore 可逆；路径遍历/未知 backup 拒绝；备份 ≤20；lead HTTP 手测 409/200/history/restore + `atlas link` dry-run/check/write
- **Auto Link（tests/link.rs 19）**：新建/追加/替换/幂等/块外逐字节保留/UTF-8 BOM/UTF-16 LE·BE/CRLF/LF/重复与半截 marker 不写/`--dry-run`/`--check` exit codes/`--json`/canonical 块一致
- **Studio 文件可靠性 E2E（studio-ui，真实 release）**：33/33（真实 409 三分支、覆盖成功、备份内容、历史恢复、dirty confirm）；stub 66/66；旧回归 flow 165、file-flow 97、final-reg 22、polish 147、tauri 21、rewrite-flow 80、rewrite-e2e 38、offline 16 全部重跑通过
- **Auto Rewrite 手测（lead）**：2 文件 JS 循环 fixture → 假 agent 一次修复 → `status=passed`、`attempts=1`、`final=PASS`、`changed=src/b.js`；源项目不变、workspace 已修；attempt prompt/log、run.json、summary.md 俱在；R1 篡改手测见上（violation / exit 1 / NOT ACCEPTED）；R2 policy 手测：Studio compile + forbid/allow/lock → `structure-policy.yaml` 生成、state config 合并 1/1/1、`Forbidden edge violation` 入 findings；`/api/rewrite` 400/409/200 实测

**桌面端 / 编辑器 / 菜单边栏实测（Playwright + 真实 Tauri WebView CDP + Win32）**：
- 真实 `autoatlas-desktop.exe`：MainWindowTitle=AutoAtlas Studio，`window.__TAURI__` 可用、`is-desktop=true`、`data-conn=api`、15 个模块卡、BLOCKED 可见、6 组菜单；Tauri 页面内 `GET /api/file` 200 / `POST /api/file` 同内容 200；`win-controls` 显示。
- 真实鼠标拖拽标题栏：窗口坐标 `(53,9) → (213,99)`，delta=(160,90)，宽高不变。
- studio-ui 自测：文件打开/编辑/Ctrl+S/dirty 确认/Ctrl+P 96 项 + 22 项回归、菜单/边栏/浮窗 147/147、Tauri 窗口 16/16、旧回归 165/165、离线 16/16。菜单 6 组，边栏拖宽持久化、dialog 拖动/clamp/复位均验证。
- 本地 API 安全：evil Host/Origin → 403；`text/plain` POST → 415；4 个 idle socket 时 `/api/health` 仍 200（56ms，每连接线程）。

**UI 实测（Playwright + 无头 Edge，默认 1600×1000）**：
加载 `/api/state` 后画布 15 个模块卡；选中 `ts/billing` → 禁止依赖 → 点 `ts/auth` 生成 pending op → 编译得到 T01 boundary → 点任务看到带 `ROLE/SCOPE` 的真实 Prompt（0 console error）；文件 chip 拖到 `ts/orders` 生成 `moveFile`、多选提取 dialog、撤销均通过。

---

## 工程结构

```
AutoAtlas/
  Cargo.toml
  src/
    main.rs             # atlas CLI (clap)
    lib.rs
    model.rs            # 语言无关 IR / Findings / Assessment
    config.rs           # .autoatlas/quality.yaml
    util.rs
    analyze.rs          # 扫描、adapter 调用、模块聚合、图、report
    graph.rs            # Tarjan SCC 循环检测
    assess.rs           # Finding / Verdict / Passport / baseline / SARIF 2.1 导出
    quality.rs          # --run-commands 外部命令 gates + --sarif 外部结果导入
    rewrite.rs          # Auto Rewrite：隔离/回滚、agent 监督、Gate→Fix Prompt→重验→重试闭环、run.json
    prompt.rs           # 任务卡 + 提示词编译器 + fix prompt
    mcp.rs              # MCP stdio server（6 个工具）
    structure.rs        # Atlas Studio 图形操作 → StructurePlan（tasks/warnings/dependsOn）
    studio.rs           # 本地 Studio HTTP server（/api/state、/api/compile、/api/file、静态资源、Host/Origin/body 安全守卫）
    adapters/
      mod.rs            # LanguageAdapter trait + registry（7 个）
      typescript.rs, python.rs, jvm.rs, clike.rs, go.rs, rustlang.rs, csharp.rs
  studio/                   # JetBrains 风格 Atlas Studio 前端（index.html/app.js/style.css/demo-state.js + README + screenshots）
  desktop/                  # Tauri v2 桌面壳（无边框窗口、窗口权限/拖拽、内嵌 Studio server、README、icons）
  docs/screenshots/         # Playwright 实测截图；docs/CI_AND_IDE.md = CI / MCP / hooks 接入文档
  PROJECT_MASTER_PLAN.md           # Lead 自主全项目完善总计划（R1–R5 阶梯 + Sprint 任务）
  CORE_GAP_AND_COMPLETION_PLAN.md  # 核心功能空缺清单 + Core v1.0 完成计划（330 行，项目根）
  docs/GAP_ANALYSIS_AND_PLAN.md    # 全量长期台账（含各轮验收补记）
  .github/workflows/ci.yml, action.yml, scripts/atlas-link.*、pre-commit、examples/harness/
  tests/pipeline.rs, loops.rs, structure.rs, studio.rs, studio_file.rs, quality.rs, rewrite.rs, adapters_extra.rs,
        policy.rs, gate_truth.rs, entry_consistency.rs, plan_version.rs, tsconfig_alias.rs, file_safety.rs, link.rs
  docs/AUTO_REWRITE.md      # Auto Rewrite CLI / agent 契约 / 产物 / 回滚 / 限制
  docs/STRUCTURE_POLICY.md  # 结构策略 forbid/allow/lock 语义与限制
  docs/QUALITY_GATES.md     # verification.strict 真值表 / coverage / 限制
  docs/ENTRY_CONSISTENCY.md # 各入口 runCommands/sarif 支持矩阵、路径解析
  docs/PLAN_VERSIONING.md   # planHash / baseCommit / 不可变归档
  docs/FILE_SAFETY.md       # 保存 hash/baseHash/409/备份/history/restore
  docs/ATLAS_LINK.md        # atlas link CLI / managed block / --check
  src/link.rs               # Auto Link CLI（托管块写入/编码保留）
  examples/polyglot-demo/   # 4 语言演示仓库（含故意埋的问题）
  examples/adapter-fixtures/ # Go / Rust / C# 适配器夹具
  examples/mcp-config.json  # MCP 客户端配置示例
  prototype/ts-v0.1/        # 已归档的 TypeScript 原型（仅供参考）
  PRODUCT_PLAN.md
  ATLAS_STUDIO_SPEC.md
  QUALITY_CI_INTEGRATION_SPEC.md
  LANGUAGE_EVALUATION.md
  README.md
```

---

## 下一步（按依赖顺序）

0. **桌面端加固**：安装包 / 签名 / 桌面端内建更新（Tauri updater；当前仅有可选的脚本级每日任务，见 [docs/UPDATES.md](docs/UPDATES.md)）/ 单实例；原生打开文件夹 / 最近项目；本地 API token 鉴权；编辑器搜索替换 / 高亮 / 多光标。
1. **CI / Harness 实测**：把 GitHub Action 模板在真实仓库跑一次；PR 行内注释 / required check / GitLab；在具体 harness 客户端验证 `atlas mcp` 并补 LSP / VS Code 扩展。
2. **质量内建**：coverage / mutation、Semgrep / Gitleaks / OSV 适配（当前已支持外部命令 gates + 导入外部 SARIF）。
3. **语义升级**：LSP / tree-sitter、tsconfig paths、Kotlin 符号、Ruby/PHP/Swift 等更多 adapter。
4. **Auto Rewrite 强化**：真实 agent / 内置模型适配、git worktree、commit/PR、token 与成本预算、强沙箱、Studio “执行改写”按钮；再补 Auto Scaffold / Auto Host。
5. **Atlas Studio 深化**：真实 AI 执行、缩放/小地图/redo/持久化、更多 ArchOp。

---

## 许可证

**Apache License, Version 2.0（Apache-2.0）**。完整条款见 [LICENSE](LICENSE)。

AutoAtlas 使用宽松开源许可：你可以再分发、修改和商用，但须遵守 Apache-2.0 的条款（保留版权与许可证声明、在修改过的文件中注明变更、如项目提供 NOTICE 则保留其声明等）。许可证含明确的专利授权，软件按“AS IS”提供、不附带担保。第三方依赖保留各自许可证；分发仓库中的 Windows 构建包内附同一份 `LICENSE.txt`。
