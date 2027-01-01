# AutoAtlas CI 与 IDE / Harness 接入指南

> **2026-12-31 更新 — `atlas link` CLI 已提供。** 本文 §7 与 §10 中「当前 CLI 没有 `atlas link`」等表述记录的是脚本交付时的状态，
> 现已被新的核心子命令取代：`atlas link [PATH] [--dry-run] [--check] [--json]`（旧 `scripts/atlas-link.*` 保留不动，与 CLI 共用同一 canonical 块）。
> 新入口的用法、退出码、字节保留规则与限制见 [`ATLAS_LINK.md`](ATLAS_LINK.md)。

> 适用：本仓库当前工作树（CLI `atlas`；`Cargo.toml` 版本 0.3.0，2026-12-31）。
> 命令与退出码以 `atlas --help` / `atlas gate --help` 与 [`src/main.rs`](../src/main.rs) 为准。
>
> **状态总声明**
> - **本仓库 CI 已在 GitHub-hosted runner 实测通过（2027-01-01）。** [`ci.yml`](../.github/workflows/ci.yml) 在 `ubuntu-latest` 成功完成：run **53087828484**（commit `db317dc`，1m31s；`cargo test` 280 passed / 0 failed、release build、demo analyze/assess、gate 断言 exit 1、artifact `autoatlas-assessment`）。首次 3 个失败 run 暴露并修复了 3 个 Linux-only 问题（evidence 测试 fixture、link NotADirectory 文案、Studio 测试 stdout SIGPIPE）。
> - **仍未实测**：[`action.yml`](../action.yml) 的消费方 Action / AI-PR Guardian 在真实 PR 上的行为、Windows/macOS hosted runner、fork PR 策略、`github/codeql-action/upload-sarif@v3`；本地 YAML 校验与消费示例仍不能替代这些。
> - **MCP 未在具体 harness 客户端实测。** `atlas mcp` 只通过原始 stdio JSON-RPC 验证过
>   （`initialize` / `tools/list`）；Claude Code、Codex、Cursor、DeepSeek Harness 的配置只是常见写法示例。
> - **没有真实 IDE 扩展 / LSP，也没有 AI 执行器。** 详见[当前限制](#10-当前限制)。

相关文件：

| 文件 | 作用 |
|---|---|
| [`.github/workflows/ci.yml`](../.github/workflows/ci.yml) | 本仓库自用的 CI：`cargo test` → `cargo build --release` → analyze / assess demo → 断言 gate 退出 1 → 上传 artifacts |
| [`action.yml`](../action.yml) | 根 composite Action **AutoAtlas Gate**：从 action 自带源码构建 CLI 并对调用方仓库执行 `gate --quiet`（或其它命令） |
| [`scripts/atlas-link.ps1`](../scripts/atlas-link.ps1) | Auto Link（PowerShell 5.1+）：幂等写入 `AGENTS.md` / `CLAUDE.md` / `.cursor/rules/autoatlas.mdc` 的托管块 |
| [`scripts/atlas-link.sh`](../scripts/atlas-link.sh) | Auto Link 的 bash 版本（Linux / macOS / Git Bash） |
| [`scripts/pre-commit`](../scripts/pre-commit) | Git pre-commit hook 示例：`atlas gate . --quiet` |
| [`scripts/test-atlas-link.ps1`](../scripts/test-atlas-link.ps1) | 上列 PowerShell 脚本的临时目录回归测试（10 个场景 / 58 条断言） |
| [`examples/harness/AGENTS.atlas.md`](../examples/harness/AGENTS.atlas.md) | 托管块内容快照（与两个脚本生成的内容一致） |
| [`examples/harness/tasks.json`](../examples/harness/tasks.json) | VS Code 任务示例（复制为消费仓库的 `.vscode/tasks.json`） |
| [`examples/harness/README.md`](../examples/harness/README.md) | 上述片段的用法速记 |
| [`examples/mcp-config.json`](../examples/mcp-config.json) | MCP 客户端配置示例（已有的文件） |

---

## 0. 能力与验证状态速查

| 能力 | 入口 | 本次本地验证 | 仍需注意 |
|---|---|---|---|
| 本仓库 CI | `.github/workflows/ci.yml` | ✅ GitHub-hosted `ubuntu-latest` 真实全绿：run 53087828484，db317dc，1m31s；280/280 Linux 适用 tests、release build、analyze/assess、gate 断言 exit 1、artifact 上传；3 个 Linux-only 测试问题已修 | Windows/macOS hosted runner 未跑；fork PR 策略未验证；`codeql-action/upload-sarif@v3` 未在本 CI 运行 |
| 消费仓库门禁 Action | `action.yml` | YAML 解析通过；Run 步骤的 bash 逻辑用 MinGit bash 5.3 模拟（gate→1、assess→0、缺二进制→2） | **未在 GitHub 托管 runner / 真实 PR 实测**；`cargo build` 步骤未在 bash 下模拟（本仓库 CI 不调用该 action） |
| 规则文件写入（Auto Link） | `scripts/atlas-link.ps1` | PowerShell 5.1 临时目录：**58 断言 / 10 场景全过**（含幂等、-WhatIf、CRLF、异常标记） | 只在本机 PowerShell 5.1 实测 |
| 规则文件写入（bash 版） | `scripts/atlas-link.sh` | MinGit bash 5.3 临时目录：**49 项检查全过**（临时测试脚本，未入库） | 未在 Linux / macOS 真机跑过 |
| pre-commit 示例 | `scripts/pre-commit` | MinGit bash 5.3 + 临时 demo 副本：BLOCKED→1、baseline 后→0、缺二进制→2 | 未真正 `git commit` 触发过；无 `--staged`/diff-only |
| baseline 流程 | `atlas baseline set / status`、`gate --no-baseline` | 临时 demo 副本：gate 1 → set(9 fingerprints) → gate 0 → `--no-baseline` 1 | `.autoatlas/baseline.json` 默认被 `.gitignore` 忽略，CI 要用需显式跟踪 |
| MCP stdio server | `atlas mcp --root <repo>` | 原始 JSON-RPC：initialize 正常、notification 无响应、`tools/list` 返回 6 个工具 | **未在具体 harness 客户端实测**；只实现 4 个方法；无 resources/prompts |
| VS Code 任务 | `examples/harness/tasks.json` | 仅 JSON 结构校验 | 未在 VS Code 里实际运行；不是扩展 |
| IDE 扩展 / LSP | — | 无 | 不要按 LSP 文档配置 |
| AI 执行器 | — | 无 | `prompt` / `fix-prompt` 只产出提示词 |

---

## 1. 命令、退出码与产物速查

所有产物默认写到 `<path>/.autoatlas/`。仓库 `.gitignore` 目前是：

```gitignore
target/
**/.autoatlas/*
!**/.autoatlas/quality.yaml
```

即：除 `.autoatlas/quality.yaml` 外，报告、提示词、baseline 默认都不进版本库；CI 的全新 checkout
需要重新生成（或按 §5 显式跟踪 baseline）。

| 命令 | 退出码 | 写出的文件（除特别说明均在 `<path>/.autoatlas/`） |
|---|---|---|
| `atlas init [path] [--force]` | 0 / 2 | 缺失时创建 `quality.yaml`；不加 `--force` 不覆盖已有文件 |
| `atlas analyze [path] [--json]` | 0 / 2 | `project.map.json`、`dependency.graph.json`、`report.md` |
| `atlas assess [path] [--no-baseline] [--json]` | **0，即使 verdict 是 BLOCKED**；2=执行错误 | `assessment.json`、`passport.md`、`assessment.sarif` |
| `atlas gate [path] [--no-baseline] [--quiet]` | **0** 通过（可含 advisory） · **1** BLOCKED 或 UNKNOWN（fail closed） · **2** 用法 / 执行错误 | 与 `assess` 相同（gate 内部先做 assess） |
| `atlas prompt [path] --goal "<目标>" [--module <m>]... [--scope <glob>]... [--id <id>] [--print]` | 0 / 2 | `tasks/<id>.yaml`、`prompts/<id>.md`、`prompts/<id>.context.json` |
| `atlas fix-prompt [path] [--id <id>] [--print]` | 0 / 2 | 同上；需要存在 blocking findings。gate 已绿 / 全被 baseline 冻结时 **退出 2**，报 `No blocking findings — nothing to fix.` |
| `atlas baseline set [path]` | 0 / 2 | `baseline.json`（冻结**当前全部** findings 的 fingerprint，含 advisory） |
| `atlas baseline status [path]` | 0 | 仅打印 baseline 数量 |
| `atlas mcp --root <repo>` | EOF 时 0 | 直接改写 `.autoatlas/` 的报告 / 提示词（工具调用时） |
| `atlas studio [path] [--port 4317]` | 运行至退出 | 本地网页 UI（已有功能，不是 IDE 扩展） |

补充：

- `gate --quiet` 不向 stdout 打印 verdict（实测输出为空）；判断结果看退出码，细节看
  `assessment.json` / `passport.md`，或去掉 `--quiet` 重跑。
- 当前工作树还给 `assess` / `gate` 增加了两个**可选、默认不启用**的开关（`gate --help` 实测存在）：
  - `--run-commands`：仅当传入时才执行 `.autoatlas/quality.yaml` 中 `commands:` 配置的外部命令；
  - `--sarif <FILE>`（可重复）：导入 SARIF 2.1.0 结果转成 findings。
  本指南的 CI / Action 示例**没有启用**它们；需要时把它们加进 `args`（例如 `args: gate --quiet --run-commands`）。
- `cargo build --release` 产出 `target/release/atlas`（Windows 为 `atlas.exe`）。
  若 `Cargo.lock` 落后于 `Cargo.toml`（当前工作树 `Cargo.toml` 已升到 0.3.0，锁文件里可能仍是旧版本号），
  带 `--locked` 的 cargo 会直接拒绝运行；因此 CI / Action 使用**不带 `--locked`** 的 cargo 命令，让 Cargo
  在 runner 上自行刷新锁文件。提交前建议本地跑一次 `cargo build --release` 更新并提交 `Cargo.lock`。

---

## 2. 本仓库自带 CI（`.github/workflows/ci.yml`）

- 触发：`push`、`pull_request`；权限仅 `contents: read`；`ubuntu-latest`；job 名 **`build-test`**；
  `timeout-minutes: 20`；PR 上并发取消旧 run。
- 步骤与预期：

  | 步骤 | 命令 / action | 预期 |
  |---|---|---|
  | Checkout | `actions/checkout@v4` | — |
  | Rust | `dtolnay/rust-toolchain@stable` | 安装 stable 工具链 |
  | 测试 | `cargo test` | 全部 Rust 测试通过 |
  | 构建 | `cargo build --release` | 生成 `target/release/atlas` |
  | 分析 demo | `./target/release/atlas analyze examples/polyglot-demo` | **退出 0** |
  | 评估 demo | `./target/release/atlas assess examples/polyglot-demo` | **退出 0**；verdict 是 `BLOCKED`（8 blocking / 1 advisory，9 findings） |
  | Gate demo | `./target/release/atlas gate examples/polyglot-demo --quiet` | **必须退出 1**；脚本显式断言，若不是 1 则用 `::error::` 失败 |
  | 上传 artifacts | `actions/upload-artifact@v4`，`if: always()`，`if-no-files-found: warn`，`retention-days: 14` | artifact 名 `autoatlas-assessment`：`assessment.sarif`、`passport.md`、`assessment.json` |

- 为什么 Gate demo 是"断言退出 1"：`examples/polyglot-demo` 是**故意埋了问题**的演示仓库
  （4 条 boundary + 4 条 cycles，另有 1 条 largeFile advisory）。它的 gate 永远是 BLOCKED；
  CI 在这里验证的是"BLOCKED 时退出码确实为 1"这一契约，而不是要求 demo 通过。
- `if: always()` 只保证即使前面的测试/构建失败也尝试上传；如果失败发生在 `assess` 之前，
  artifacts 尚不存在，该步骤会按 `if-no-files-found: warn` 发出警告，不掩盖前面的失败。
- 在 GitHub 上查看：仓库 **Actions → CI → build-test → Artifacts → autoatlas-assessment**。
  job 的结论由 `cargo test` / `cargo build` / `analyze` / `assess` / gate 断言决定。
- **真实 hosted 运行记录（2027-01-01）**：`ubuntu-latest`，run **53087828484**（<https://github.com/APImonO/AutoAtlas/actions/runs/53087828484>），commit `db317dc`，事件 push，耗时 1m31s：
  - `cargo test` → **280 passed / 0 failed**（27 个 result 行；Linux 上 `#[cfg(windows)]` 的 1 个 badge 测试不编译，Windows 本机为 281）；
  - `cargo build --release`、`analyze`、`assess`（exit 0，BLOCKED）、`gate --quiet`（断言 exit 1）全部成功；
  - `upload-artifact@v4` 上传 `autoatlas-assessment`（3 个 artifact，6006 B）。
- **首次 3 个失败 run 的收获（已修复并复跑全绿）**：① `tests/evidence.rs` 的 missing-map 测试假设 `project.map.json` 已在工作树（干净 checkout 只有 tracked `quality.yaml`）→ 改用 `audited_demo()` 先生成；② `src/link.rs` 在 Linux 对父路径为文件返回 `NotADirectory` 而非 `NotFound`，文案落到 `cannot inspect target` → 先分类 parent 问题；③ `tests/studio_evidence.rs` helper 读取 URL 后丢掉子进程 stdout，Unix 下服务下一次 `println!` 触发 SIGPIPE 退出 → 返回并持有 reader 到测试结束。这正是 hosted runner 能发现、Windows 本机漏掉的平台差异。
- **仍未实测**：`action.yml` 消费方 Action / AI-PR Guardian 真实 PR、Windows/macOS hosted runner、fork PR 策略。

本地 equivalents（Git Bash / Linux）：

```bash
cargo test
cargo build --release
./target/release/atlas analyze examples/polyglot-demo
./target/release/atlas assess  examples/polyglot-demo
./target/release/atlas gate    examples/polyglot-demo --quiet; echo "gate exit=$?"   # 期望 1
```

Windows PowerShell：

```powershell
.\target\release\atlas.exe analyze examples/polyglot-demo
.\target\release\atlas.exe assess  examples/polyglot-demo
.\target\release\atlas.exe gate    examples/polyglot-demo --quiet; "gate exit=$LASTEXITCODE"   # 期望 1
```

---

## 3. 消费仓库 workflow：使用 composite Action `AutoAtlas Gate`

[`action.yml`](../action.yml) 是一个 composite action：先用 `dtolnay/rust-toolchain@stable` 安装
stable Rust，然后在 **action 自己的目录**里构建（`github.action_path` 的 `Cargo.toml`，产物放在
`github.action_path/target`），最后回到调用方 workspace 执行命令。

| input | 默认值 | 说明 |
|---|---|---|
| `path` | `.` | 要分析/门禁的仓库或子目录（相对 job workspace）；作为**最后一个位置参数**追加给 atlas |
| `args` | `gate --quiet` | atlas 的子命令与 flags，空白分隔（如 `gate --quiet`、`assess --json`）；**不要把 path 写进 args** |

行为要点：

- 退出码原样传播：`0` 通过（可含 advisory）、`1` BLOCKED / UNKNOWN、`2` 用法/执行错误；
  `--quiet` 不影响退出码。
- `args` 只会做空白分词后按 argv 传递，不经过 `eval` / shell 解释；`path` 作为单独参数带引号传递。
- 每次运行都会重新 `cargo build --release`（动作内**没有**缓存步骤）；构建失败即 action 失败。
- Action 以 `ubuntu-latest` 为目标；脚本里有 `RUNNER_OS=Windows` 时切到 `atlas.exe` 的分支，
  但**未验证** Windows runner。
- `actions/checkout@v4` 必须在它之前；`github.action_path` 指向下载下来的 AutoAtlas action 源码。

### 3.1 基础 consumer workflow（不上传 SARIF）

```yaml
name: AutoAtlas

on:
  pull_request:
  push:
    branches: [main]

permissions:
  contents: read

jobs:
  gate:
    name: AutoAtlas Gate          # ← required check 里选这个名字
    runs-on: ubuntu-latest
    timeout-minutes: 20
    steps:
      - name: Checkout
        uses: actions/checkout@v4

      - name: Run AutoAtlas gate
        uses: <owner>/AutoAtlas@<ref>     # 发布后替换为真实 owner/repo@tag；尚未发布时见下方说明
        with:
          path: .
          args: gate --quiet

      - name: Upload assessment artifacts
        if: always()
        uses: actions/upload-artifact@v4
        with:
          name: autoatlas-assessment
          path: |
            .autoatlas/assessment.sarif
            .autoatlas/assessment.json
            .autoatlas/passport.md
          if-no-files-found: warn
```

- `<owner>/AutoAtlas@<ref>` 是占位符：AutoAtlas 还没发布到 GitHub 时，远端 `uses:` 无法解析。
  在本仓库内自测可在 `actions/checkout@v4` 之后写 `uses: ./`；给外部仓库用需要先 fork / 发布，
  或改写为 `uses: <你的owner>/<你的repo>@<tag>`。**这个 action 没有被发布或在托管 runner 上跑过。**
- 消费仓库需要有自己的 `.autoatlas/quality.yaml`（可在目标仓库运行 `atlas init .` 后提交）；
  没有配置文件时 CLI 会退回内置默认配置，但门禁规则未必符合你的仓库。
- 上传路径是相对 `path` 的。`path: .` 时如上；`path: sub/dir` 时 artifacts 在
  `sub/dir/.autoatlas/`，上传路径要相应修改。
- 在该 workflow 中，`AutoAtlas Gate` 的失败就是 job 失败；artifact 上传步骤 `if: always()` 仍会尝试，
  所以失败时也能拿到 `passport.md` / SARIF 排查。

### 3.2 可选：上传 SARIF 到 GitHub code scanning（未实测）

在同一个 job 的末尾追加（并给 job 增加 `security-events: write` 权限）：

```yaml
permissions:
  contents: read
  security-events: write      # 仅 upload-sarif 需要

jobs:
  gate:
    # ... 同上 ...
    steps:
      # ... 同上 ...
      - name: Upload SARIF to GitHub code scanning (optional, not tested)
        if: always()
        uses: github/codeql-action/upload-sarif@v3
        with:
          sarif_file: .autoatlas/assessment.sarif
        continue-on-error: true
```

- `assess` / `gate` 每次都会写 `.autoatlas/assessment.sarif`：实测开头为
  `"$schema": "https://json.schemastore.org/sarif-2.1.0.json"`、`"version": "2.1.0"`、
  `runs[0].tool.driver.name = "AutoAtlas"`，每条 result 带 `ruleId`、`locations`、`message`。
- `upload-sarif` 对 code scanning 的 schema / 权限要求**没有在此验证**；它被 `continue-on-error: true`
  包住，即使上传失败也不改变 gate 的结论。即使不启用它，SARIF 仍可通过 artifacts 下载。
- 公共仓库一般可直接使用 code scanning；私有仓库是否需要 GitHub Code Security 取决于你的套餐。
  fork PR 的 token 通常是只读的，此时 SARIF 上传可能失败（被 `continue-on-error` 吞掉）；gate 本身
  只需要 `contents: read`。本仓库示例使用 `pull_request`（不是 `pull_request_target`）。
- `@v3` 只是示例版本，以 GitHub 当前文档为准。

---

## 4. Required check 设置

以 GitHub 当前 UI 为准，路径大致是：**Settings → Rules → Rulesets**（或旧界面
**Settings → Branches → Branch protection rules**）→ 保护默认分支 → 勾选
**Require status checks to pass** → 搜索并添加下列名字。

| 场景 | required check 名称 | 对应 job |
|---|---|---|
| 本仓库自带 CI | `build-test` | `.github/workflows/ci.yml` → `jobs.build-test` |
| 消费仓库示例（§3.1） | `AutoAtlas Gate` | `jobs.gate.name` |

要点：

- required check 的名字是 **job 名**（job 的 `name`，没有 `name` 时用 job id），不是 workflow 名；
  改了 job 名等于换了 check 名，需要去重新添加。
- 该 check 必须至少成功/失败地运行过一次，GitHub 的搜索列表里才会出现它；先推一次 workflow 再设置。
- 本仓库的 CI workflow 与 §3 的 consumer 示例都**没有**用 `paths:` 过滤，因此 PR 上不会出现"required job 被跳过、一直 pending"的问题；
  给门禁 job 添加路径过滤时请务必确认这一点。
- UNKNOWN verdict → gate 退出 1 → job 失败，fail closed 自动生效，不需要额外步骤。
- 想要"门禁必须绿才能合并"时，除 required status check 外可再勾选
  `Require branches to be up to date`（可选）。GitHub 的 merge queue 未验证。
- 第三方 action 的版本（`checkout@v4`、`upload-artifact@v4`、`dtolnay/rust-toolchain@stable`）以当前
  GitHub Marketplace / 仓库文档为准；如果新版 action 有不兼容变更，以报错为准。

---

## 5. Baseline 工作流

### 5.1 命令与实测行为

```bash
atlas baseline set .      # 把当前 findings 的 fingerprint 冻结到 .autoatlas/baseline.json
atlas baseline status .   # 打印 baseline 数量
atlas gate . --quiet      # 默认尊重 baseline：existing findings 不再阻断
atlas gate . --no-baseline --quiet   # 忽略 baseline（严格全量审计）
```

在 demo 的临时副本上实测（git 工作区不受影响）：

| 步骤 | 结果 |
|---|---|
| 初始 `atlas gate <copy> --quiet` | 退出 **1** |
| `atlas baseline set <copy>` | 退出 0；`Baseline set: 9 fingerprint(s)`（8 blocking + 1 advisory）→ `.autoatlas/baseline.json` 813 bytes |
| `atlas baseline status <copy>` | `Baseline: 9 fingerprint(s) at .autoatlas/baseline.json.` |
| `atlas gate <copy> --quiet` | 退出 **0** |
| `atlas gate <copy> --no-baseline --quiet` | 退出 **1** |
| 此时 `atlas fix-prompt <copy> --print` | 退出 **2**，`error: No blocking findings — nothing to fix. ...`（已被 baseline 隐藏，属预期） |

### 5.2 注意：baseline 默认不入库

`.gitignore` 里 `**/.autoatlas/*` 会忽略 baseline。**不要在 CI 里每轮 `baseline set`**（runner 是临时的，
冻结了也留不下来，还会掩盖新问题）。要让 CI 尊重 baseline，必须让文件进版本库，二选一：

1. 在 `.gitignore` 增加例外（推荐，适合团队评审）：
   ```gitignore
   !**/.autoatlas/baseline.json
   ```
   然后 `git add .autoatlas/baseline.json` 并提交。本次交付**没有**修改 `.gitignore`。
2. 或单文件强制跟踪：`git add -f .autoatlas/baseline.json`（之后 `.gitignore` 不再拦它，但注意别误提交
   其它被忽略的报告文件）。

### 5.3 建议流程

1. **一次性**：在专门的分支/提交里运行 `atlas baseline set .`，人工审阅 `baseline.json` 的新增
   fingerprint 与理由，连同 `.gitignore` 例外一起提交（例如 PR 标题 "chore: freeze legacy findings"）。
2. 日常 PR：`atlas gate . --quiet`（默认带 baseline）。已有债务不阻断；新引入 / 回归的 findings
   仍会阻断，并在 `passport.md` / `assessment.json` 的 finding freshness 中区分。
3. 需要严格审计或确认没有漏网时：`atlas gate . --no-baseline --quiet`（预期可能重新变红）。
4. gate 变红后：`atlas fix-prompt . --print` 生成修复提示词（只读，不会自动改代码），修完重跑 gate。
5. 只有**有意接受**的债务才更新 baseline；不要为了让某个 PR 变绿而在 PR 里顺手 `baseline set`。

> 注：当前 `baseline set` 会冻结**全部** findings（包括 advisory），不是只冻结 blocking。
> 更新 baseline 时请审阅 diff；对"哪些问题被接受"保持可追溯。

---

## 6. pre-commit 与本地 hooks

[`scripts/pre-commit`](../scripts/pre-commit) 是一个 POSIX `sh` 示例，不是安装器：

- 查找 `atlas` 的顺序：`$ATLAS_BIN` → `command -v atlas` → `./target/release/atlas(.exe)` →
  `./target/debug/atlas(.exe)`；都找不到时**失败关闭**（退出 2，并提示 `cargo build --release` /
  设置 `ATLAS_BIN` / `git commit --no-verify`）。
- 在仓库根运行 `"$ATLAS_BIN" gate . --quiet`：
  - 退出 0 → `gate passed`，允许提交；
  - 退出 1 → 打印 `BLOCKED or UNKNOWN`、查看护照与 `atlas fix-prompt . --print` 的提示，退出 1；
  - 其它（如 2）→ 打印"不是通过"，以原码退出。
- 默认遵守 `.autoatlas/baseline.json`（与 `atlas gate` 一致）。

安装（在目标仓库根；任选其一）：

```bash
# 方式 A：复制到 Git 目录
cp scripts/pre-commit .git/hooks/pre-commit
chmod +x .git/hooks/pre-commit

# 方式 B：让 Git 直接使用 scripts/ 作为 hooks 目录（适合把 hook 纳入版本库）
chmod +x scripts/pre-commit
git config core.hooksPath scripts
```

单独使用：

```bash
# 在需要检查的仓库根目录
ATLAS_BIN=/abs/path/to/atlas sh /path/to/AutoAtlas/scripts/pre-commit
```

实测（MinGit for Windows 自带 bash 5.3 + 临时 demo 副本）：

| 场景 | 退出码 | 输出摘要 |
|---|---|---|
| demo 无 baseline（BLOCKED） | **1** | `BLOCKED or UNKNOWN (exit 1). Commit stopped.` + 修复提示 |
| 对副本 `atlas baseline set` 之后 | **0** | `gate passed (exit 0).` |
| 找不到 atlas 二进制（空目录、未设 `ATLAS_BIN`） | **2** | `atlas binary not found; failing closed.` |

局限与注意：

- 这是 **hook 模板**：当前 CLI 没有 `atlas hook install` / `atlas hook install --staged` 之类子命令，
  需要自己复制或用 `core.hooksPath`。
- 当前 `atlas gate` **没有** `--staged`、`--fast`、`--diff`、diff-only 增量参数。hook 每次都扫描
  仓库根的工作树（`gate .`），不是只查 staged 文件，也不是"仅变更文件"。大仓库或存量债务多的仓库
  请先用 baseline，或接受它会检查到无关文件；不要指望它秒级完成。
- `--quiet` 只是不打印 verdict；完整 detail 在 `.autoatlas/passport.md` / `assessment.json`。
- hook 是本地装置，可被 `git commit --no-verify` 跳过；**服务端 required check（§4）才是强制门禁**。
- hook 需要 POSIX shell：Git for Windows 自带 sh，由 Git 调起 hook；本脚本**未在真实 `git commit` 中**
  触发过（临时目录里直接执行验证了退出码分支）。只用 Windows PowerShell、不装 Git Bash 的环境请直接跑
  CLI 命令。
- 没装 `atlas` 时不要用"跳过检查"当默认；脚本选择失败关闭（退出 2）。

---

## 7. Auto Link：写入 `AGENTS.md` / `CLAUDE.md` / `.cursor/rules/autoatlas.mdc`

当前 CLI **没有** `atlas link` 子命令；仓库提供两个等价脚本（PowerShell 为主、bash 为备）把同一段
**托管块**写入下列文件（仅这三个，位于 `-Root` 下）：

| 目标文件 | 用途 |
|---|---|
| `AGENTS.md` | Codex 等通用 coding agent 的项目指令 |
| `CLAUDE.md` | Claude Code 的项目说明 |
| `.cursor/rules/autoatlas.mdc` | Cursor 项目规则（纯 Markdown 托管块） |

托管块内容 = [`examples/harness/AGENTS.atlas.md`](../examples/harness/AGENTS.atlas.md)，用两行 HTML 注释包裹
（Markdown 中不渲染）：

```html
<!-- BEGIN AutoAtlas managed block -->
... 规则内容 ...
<!-- END AutoAtlas managed block -->
```

### 7.1 用法

```powershell
# 在 AutoAtlas 仓库根执行；-Root 指向要写入的仓库（必须已存在）
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/atlas-link.ps1 -Root D:\path\to\your-repo -WhatIf   # 只预览，不写
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/atlas-link.ps1 -Root D:\path\to\your-repo
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/atlas-link.ps1 -Root .          # 默认 -Root 是当前目录
```

```bash
# bash 版（Linux / macOS / Git Bash）——同一套标记与块内容
scripts/atlas-link.sh --root /path/to/your-repo --what-if
scripts/atlas-link.sh --root /path/to/your-repo
scripts/atlas-link.sh --root=/path/to/your-repo
```

- PowerShell 参数：`-Root <dir>`、`-WhatIf`（`[CmdletBinding(SupportsShouldProcess)]` 自动提供，另有 `-Confirm`）。
- bash 参数：`--root DIR` / `--root=DIR` / `-Root DIR`、`--what-if` / `-n`、`--help`。

### 7.2 行为（安全 / 幂等）

设块标准文本为 `block`：

| 文件状态 | 动作 |
|---|---|
| 不存在 | **create**：创建（含缺失的父目录，如 `.cursor/rules/`），内容为 `block` + 换行；新文件 UTF-8（无 BOM）+ LF |
| 存在但没有标记 | **update**：在文件末尾追加块，与原文之间保留**恰好一个空行**（若原文已以空行结尾则不再多加；若原文结尾无换行则补两个换行） |
| 存在且恰有一个完整块 | **update**：**只替换**从 BEGIN 到 END 的块内容，块前后文字逐字保留；若新内容与原文完全相同则 **unchanged**（不重写文件、不更新 mtime） |
| 内容已经是当前块 | **unchanged**：输出 `unchanged  <file>`，不写 |

- 托管块之外的任何内容都不动；已有文件保持自己的换行风格（LF / CRLF）与编码（PowerShell 版：UTF-8
  带/不带 BOM、UTF-16 LE/BE 带 BOM 都能保持 BOM；新文件永远 UTF-8 无 BOM）。bash 版按行读取，原样保留
  每行的 CR（所以 CRLF 文件追加、替换后仍是 CRLF，块也使用该文件的换行风格）。
- **幂等**：第二次运行三个文件都应输出 `unchanged`，字节级不变（见 §12 实测）。
- **异常保护**（PowerShell 版会报错并以非零退出）：
  - 多于一个完整块 → 报错，文件保持原样（不会猜该替换哪一个）；
  - 只有 BEGIN 或只有 END、或标记出现在行内 / 不完整 → 报错，文件保持原样；
  - 不是合法 UTF-8 且无 UTF-16 BOM（或 UTF-32）→ 报错，文件保持原样（不冒险转码损坏）；
  - 某个目标失败不影响其它目标继续处理；最终退出码非零。bash 版对"不完整 / 重复 / 行内标记"同样拒绝该文件。
- 脚本只读写 `-Root` 下的这三个文件；`-Root` 不存在时报错且不创建目录；支持相对路径与带空格的路径。
- `-WhatIf` / `--what-if` 不写文件、不建目录、不建 `.cursor`。
- 删除托管块：手工删掉从 `<!-- BEGIN ... -->` 到 `<!-- END ... -->` 的行即可（或删掉整个文件，如果该文件
  只有托管块）。

> 本次交付**没有**在 AutoAtlas 仓库自身运行 Auto Link（没有生成仓库根的 `AGENTS.md` / `CLAUDE.md` /
> `.cursor/`）；所有测试都在系统临时目录进行并清理。

### 7.3 实测（PowerShell 5.1，临时目录）

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/test-atlas-link.ps1
# 输出：ALL PASS: 58 assertions in 10 scenarios (temporary directories only).   （退出 0）
```

覆盖：全新根创建；已有 LF / CRLF 内容保留；二次运行字节级不变且报 `unchanged`；已有旧块被替换且块前后
原样；无结尾换行的文件；`-WhatIf` 不写；重复块拒绝；非法 UTF-8 拒绝；UTF-8 BOM 保留；相对 `-Root`；
缺失 `-Root` 不创建。自测脚本只清理自己创建的 `%TEMP%\autoatlas-link-test-<guid>` 目录。

bash 版额外用 MinGit 的 bash 5.3 + GNU awk 在临时目录跑了 49 项检查（全新 / LF / CRLF / 旧块替换 /
无结尾换行 / `--what-if` / 重复与半截 / 行内标记 / 空文件 / 相对根 / 缺失根 / 带空格根），全部通过；
**未在 Linux / macOS 真机或 dash 上运行**。注意：`.sh` 是 bash 脚本（用了数组），不是 POSIX `sh` 脚本。

`scripts/atlas-link.ps1` 以 **UTF-8 带 BOM** 保存（Windows PowerShell 5.1 读取中文脚本字面量需要 BOM）；
编辑它时不要去掉 BOM。脚本不依赖 PowerShell 7。

### 7.4 托管块里写了什么

块内容见 [`examples/harness/AGENTS.atlas.md`](../examples/harness/AGENTS.atlas.md)（两个脚本内嵌同一份文本，
自测会校验 PowerShell 版生成的字节与该快照一致）。摘要：

- 改码前：`atlas analyze .` 读图 → `atlas prompt . --goal "<目标>" --module <模块>`（或 `--scope <glob>`）
  生成并遵守任务卡约束；
- 改码后：`atlas assess .` → `atlas gate . --quiet`（0/1/2 的含义）→ 失败时 `atlas fix-prompt . --print`；
- 不要用删测试 / 放宽配置 / 随手 `baseline set` 来过门禁；
- MCP：`atlas mcp --root <repo>`、6 个工具名与参数、产物与"不是 AI 执行器"的边界；
- 边界：默认只有内置静态规则，`unknowns` 的未测项不代表通过。

Cursor 的 `.mdc` 规则在不同版本里对 frontmatter / 激活方式的支持可能不同；本脚本写的是普通 Markdown 托管块。
如果 Cursor 没有自动加载该规则，请在 Cursor 设置中把它设为 Always / Agent Requested，或把块内容复制到
User Rules；**未在 Cursor 实测**。

---

## 8. MCP 接入（Claude Code / Codex / Cursor / DeepSeek Harness）

### 8.1 启动与配置

先构建：`cargo build --release`（得到 `target/release/atlas`，Windows 为 `atlas.exe`）。
MCP 配置里请使用 **绝对路径**（客户端的工作目录通常不是你的仓库）；`--root` 指向**被分析的仓库**，
通常不是 AutoAtlas 仓库自身。

[`examples/mcp-config.json`](../examples/mcp-config.json)（通用 `mcpServers` 形式，当前内容以本机路径为示例）：

```json
{
  "mcpServers": {
    "autoatlas": {
      "command": "D:/Project/repository/AutoAtlas/target/release/atlas.exe",
      "args": ["mcp", "--root", "D:/Project/repository/AutoAtlas/examples/polyglot-demo"]
    }
  }
}
```

把 `command` 换成本机 `atlas`（Windows 可执行文件是 `atlas.exe`；Linux/macOS 是 `target/release/atlas`），
把 `--root` 换成你的目标仓库。JSON 字符串里的 Windows 反斜杠要写成 `\\` 或直接用 `/`。

各客户端放置位置（**常见格式示例，随客户端版本可能变化；本项目均未在这些客户端实测**）：

- **Claude Code**：项目根的 `.mcp.json` 使用上面的 `mcpServers` 结构（project scope）；也可用 `claude mcp add`
  命令添加，并在提示时批准该 project MCP server。以你所用 Claude Code 版本文档为准。
- **Cursor**：项目级 `.cursor/mcp.json` 或全局 `~/.cursor/mcp.json`，同样是 `mcpServers` 结构；
  在 Cursor 的 MCP 设置里启用该 server（版本不同入口略有差异）。
- **Codex CLI**：`~/.codex/config.toml` 里常见的等价写法是：
  ```toml
  [mcp_servers.autoatlas]
  command = "D:/Project/repository/AutoAtlas/target/release/atlas.exe"
  args = ["mcp", "--root", "D:/Project/repository/your-repo"]
  ```
  （以当前 Codex 版本的 MCP 配置文档为准。）
- **DeepSeek Harness**：按你所用版本的 MCP 配置入口填入同一段 `mcpServers` JSON；本项目没有在具体
  harness 客户端里实测。

### 8.2 `atlas mcp` 的实际协议行为

实现见 [`src/mcp.rs`](../src/mcp.rs)：**newline-delimited JSON-RPC 2.0 over stdio**，按行读 stdin、按行写 stdout。

- 支持的方法：`initialize`、`ping`、`tools/list`、`tools/call`；其它方法返回 JSON-RPC `-32601`。
- `initialize` 会回显（或默认 `2024-11-05`）`protocolVersion`，`capabilities: {tools: {}}`，
  `serverInfo.name = "autoatlas"`。
- 没有 `id` 的通知（如 `notifications/initialized`）不返回任何内容（实测：3 行输入 → 2 行响应）。
- 没有 MCP Resources、Prompts、采样、roots、elicitation 等服务端能力；对客户端的额外请求可能报错。
- 工具失败时返回 `{content:[{type:"text", text:"Error: ..."}], isError:true}`，而不是 JSON-RPC error。
- 读到 stdin EOF 后退出。

原始 JSON-RPC 冒烟（Git Bash；实测通过）：

```bash
printf '%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"smoke","version":"0"}}}' \
  '{"jsonrpc":"2.0","method":"notifications/initialized"}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}' \
  | ./target/release/atlas mcp --root examples/polyglot-demo
```

实测输出：2 行响应；第 1 行 `result.protocolVersion = "2024-11-05"`、`result.serverInfo.name = "autoatlas"`；
第 2 行 `result.tools` 共 **6** 个。

### 8.3 6 个 MCP 工具

| 工具 | 参数 | 行为 / 副作用 |
|---|---|---|
| `atlas_get_project_map` | 无 | 运行 analyze（写 `project.map.json`、`dependency.graph.json`、`report.md`），返回 project map JSON |
| `atlas_get_dependency_graph` | 无 | 运行 analyze，返回依赖图 JSON |
| `atlas_get_quality_passport` | 无 | 运行 assess（写 `assessment.json`、`passport.md`、`assessment.sarif`），返回完整 assessment JSON |
| `atlas_run_gate` | 无 | 运行 assess（尊重 baseline）；返回 JSON 文本：`verdict`、`blockingCount`、`advisoryCount`、`baselineUsed`、`blocking[]`（`ruleId` / `message` / `file` / `line` / `fingerprint`）。**MCP 调用没有进程退出码**，调用方必须读 `verdict` 判断；同时写出 assessment 产物 |
| `atlas_generate_task_prompt` | `goal`（**必填**，非空字符串）、`modules`（string[]，完整路径或唯一短名）、`scopes`（glob string[]）、`id`（可选） | 生成任务卡 + 提示词，写 `.autoatlas/tasks/<id>.yaml`、`prompts/<id>.md`、`prompts/<id>.context.json`；返回提示词文本 + `ARTIFACTS:` 路径 |
| `atlas_generate_fix_prompt` | `id`（可选） | 先 assess，再把当前 blocking findings 转成修复提示词并写上述三类产物；没有 blocking（已绿或被 baseline 隐藏）时返回 `isError:true` 的 `Error: No blocking findings — nothing to fix. ...` |

边界：所有工具**只读源码、写 `.autoatlas/` 产物**，不会修改源码、不会提交、不会开 PR；没有 AI 执行器。
`atlas_generate_task_prompt` 缺少 `goal` 时会返回 `isError:true`（`argument "goal" is required`）。

---

## 9. VS Code 任务与其它编辑器

当前没有 VS Code 扩展 / LSP。最小的编辑器集成是外部任务 + 终端：

1. 先把本仓库构建好（`cargo build --release`）。
2. 把 [`examples/harness/tasks.json`](../examples/harness/tasks.json) 复制到**目标仓库**的 `.vscode/tasks.json`。
3. `Terminal → Run Task...` 选择：
   - `AutoAtlas: Analyze` → `atlas analyze .`
   - `AutoAtlas: Assess` → `atlas assess .`
   - `AutoAtlas: Gate` → `atlas gate .`
   - `AutoAtlas: Fix Prompt (--print)` → `atlas fix-prompt . --print`

任务里的 `command` 默认是 `${workspaceFolder}/target/release/atlas`（Windows 覆盖为 `atlas.exe`）；如果
`atlas` 已在 `PATH` 上，把 `command` 改成 `atlas` 即可。`cwd` 是 `${workspaceFolder}`。这些任务只是
跑 CLI 并显示输出：**没有行内诊断、没有 problem matcher、没有 Code Action / 状态栏**。

- 只想看图形化结构 / 护照：已有 `atlas studio . --port 4317`（打开 `http://127.0.0.1:4317/`）是本地网页
  UI，不是 IDE 扩展；本项目未改动也不在此验收它。
- 任意编辑器：直接在终端运行 §1 的命令即可；规则片段用 `scripts/atlas-link.ps1` 写入。
- 未在 VS Code 里实际执行过 `tasks.json`；仅做了 JSON 解析与任务标签/字段校验。

---

## 10. 当前限制

- **无 IDE 扩展 / LSP**：没有 `textDocument/publishDiagnostics`、Code Action、Code Lens、侧边栏护照、
  VS Code / JetBrains / Neovim 插件，也没有 `atlas lsp` / `atlas link vscode`。
- **MCP 仅原始 JSON-RPC 实测**：`initialize` / `ping` / `tools/list` / `tools/call` 之外没有实现；
  **未在 Claude Code / Codex / Cursor / DeepSeek Harness 等具体 harness 客户端**中实测；客户端配置位置与
  格式按版本可能不同。若客户端要求 resources / prompts 等能力，可能无法使用。
- **无 AI 执行器**：`prompt` / `fix-prompt` 只生成提示词（写到 `.autoatlas/tasks|prompts` 或 `--print`），
  不调用模型、不改代码、不自动回写、不建 PR / worktree。修复仍由人或外部 coding agent 完成。
- **GitHub-hosted 覆盖范围**：本仓库 `.github/workflows/ci.yml` 已在 `ubuntu-latest` 实测通过（run 53087828484，280/280 Linux 适用测试）。仍未验证：`action.yml` 消费方 Action / AI-PR Guardian 真实 PR、Windows/macOS hosted runner、fork PR 策略、`codeql-action/upload-sarif@v3`、code scanning 可用性。
- Node.js 20 deprecation 警告：run 日志提示 `actions/checkout@v4`、`actions/upload-artifact@v4` 被强制跑在 Node 24 上（不失败，仅 warning）；未来需升级 action 版本。
- **没有 PR 评论 / Checks API 行内 annotation / GitHub App**：门禁信号是退出码 + artifacts + 可选的通用
  SARIF 上传；没有专门的 PR 摘要评论机器人，没有把 finding 映射到行内 GitHub annotation。
- **gate 无增量模式**：没有 `--staged` / `--fast` / `--diff` / `--base`，`pre-commit` 做的是工作树全量扫描；
  `baseline` 是当前唯一的"存量债务"机制，且需显式跟踪 baseline 文件。
- **CLI 没有 `atlas ci`、`atlas link`、`atlas hook install`、`atlas hook`**：对应的能力由本仓库的
  workflow / `scripts/*` 示例承担，不是 CLI 子命令。
- **规则写入脚本的验证范围**：PowerShell 版仅在 Windows PowerShell 5.1 的临时目录实测；bash 版仅在
  MinGit 的 bash 5.3 临时目录实测（未在 Linux / macOS / dash 上跑）。Cursor 规则的自动加载未验证。
- **检查深度有限**：默认只跑内置静态规则（循环依赖、架构边界、未解析导入、大文件、密钥等）；
  `--run-commands` 外部命令 gates 与 `--sarif` 导入是当前工作树新增的 opt-in 能力，本指南的 CI / Action
  示例未启用、也未由本次验收实测。适配器仍是轻量静态解析（以 regex 为主，不是 tree-sitter / LSP 语义）；
  `unknowns` / `UNKNOWN` 必须人工看，不代表通过。是否执行 build / tests / SAST 取决于配置，不是默认保证。
- **未在真实 `git commit` 中触发 hook**；未实际调用过 `upload-sarif`；未在 VS Code 内运行 `tasks.json`；
  未实际把 `action.yml` 作为远端 action 引用（`uses: <owner>/AutoAtlas@<ref>` 是占位符）。

---

## 11. 常见问题排查

| 现象 | 原因 / 处理 |
|---|---|
| demo 上 `atlas gate examples/polyglot-demo --quiet` 退出 1 | **预期**：demo 故意 BLOCKED（8 blocking）。CI 里断言的就是 1；`assess` 则是退出 0 |
| `atlas gate` 退出 2 | 用法 / 执行错误，**不是通过**；看 stderr（`error: ...`），如路径不存在、配置解析失败 |
| gate 退出 1 但不知道哪些问题 | `atlas assess .` 后看 `.autoatlas/passport.md` / `assessment.json`；或去掉 `--quiet` 重跑 `gate` |
| `fix-prompt` 退出 2：`No blocking findings — nothing to fix.` | gate 已绿或 blocking 已被 baseline 隐藏；属预期，无需修复提示词 |
| `fix-prompt` 没有生成 | 确认默认/指定路径下有 `.autoatlas/assessment.json` 所需状态；它每次都会先 assess |
| 刚 checkout 的 CI 上 baseline 不生效 | `baseline.json` 默认被 `.gitignore` 忽略；按 §5.2 跟踪 baseline 文件并提交 |
| Action 的 `cargo build` 很慢或失败 | 每次运行都从源码构建、无缓存；确认 runner 上 stable Rust 安装成功，且 `path` 下的仓库能访问；`Cargo.lock` 过旧已通过不用 `--locked` 规避，若仍失败看 cargo 输出 |
| `uses: <owner>/AutoAtlas@<ref>` 报找不到 action | 还是占位符；先发布 / fork 仓库，或在同一仓库里用 `uses: ./`（需先 checkout） |
| pre-commit 提示找不到 atlas | `cargo build --release`，或 `ATLAS_BIN=/abs/path/to/atlas git commit`；临时绕过 `git commit --no-verify` |
| 规则脚本报 "not valid UTF-8" 或 "expected exactly one ..." | 文件不是 UTF-8/UTF-16 BOM，或托管标记损坏/重复；文件未被改动，修正编码/标记后重跑 |
| `scripts/atlas-link.ps1` 中文变乱码 | 确认脚本仍是 UTF-8 **带 BOM**（编辑工具别把 BOM 去掉）；Windows PowerShell 5.1 需要它 |
| MCP 客户端连上了但工具列表空 / 报错 | 先用 §8.2 的原始 JSON-RPC 冒烟确认 `atlas mcp --root` 正常；再确认客户端支持 stdio、newline-delimited JSON-RPC；本 server 没有 resources/prompts |
| VS Code 任务报命令不存在 | 先 `cargo build --release`，或把 `tasks.json` 里的 `command` 改成 `PATH` 上的 `atlas` |

---

## 12. 本次验证记录（本地）

环境：Windows；PowerShell 5.1.26100；`target\release\atlas.exe`（由队友重建，`atlas version` 自报 0.2.1，
当前 `Cargo.toml` 为 0.3.0）；MinGit（bash 5.3 + GNU awk/grep）仅作 shell 测试运行时，位于系统临时目录，
未安装到系统；PyYAML 6 用于 YAML 解析。**没有**在 GitHub 托管 runner、真实 harness 客户端、VS Code 或
真实 git 提交中执行。

### 12.1 CLI（在 demo 或临时副本上）

| 检查 | 结果 |
|---|---|
| `atlas analyze examples/polyglot-demo` | 退出 0；写出 `project.map.json`、`dependency.graph.json`、`report.md` |
| `atlas assess examples/polyglot-demo --json` | 退出 0；`verdict=BLOCKED`，`blockingCount=8`，`advisoryCount=1`，`findings=9`；写出 3 个评估产物 |
| `atlas gate examples/polyglot-demo --quiet` | 退出 1；无 stdout；写出 3 个评估产物 |
| `atlas gate --quiet examples/polyglot-demo`（flags 在 path 前，Action 的传参顺序） | 退出 1 |
| `atlas gate --quiet "<带空格的临时副本路径>"` | 退出 1（路径带引号安全传递） |
| 临时副本：gate → `baseline set` → gate → `gate --no-baseline` | 1 → 0（9 fingerprints）→ 0 → 1 |
| baseline 后 `fix-prompt <copy> --print` | 退出 2；stderr 首行 `error: No blocking findings — nothing to fix. ...` |
| 临时副本：`prompt <copy> --module python/app/billing --id T-ci-link-test --goal "..."` | 退出 0；写出 `tasks/T-ci-link-test.yaml`、`prompts/T-ci-link-test.md`、`prompts/T-ci-link-test.context.json` |
| 临时副本：`fix-prompt <copy> --id T-ci-link-fix`（无 baseline） | 退出 0；8 blocking → 13 scope files；写出对应任务/提示词 |
| 原始 MCP stdio（`initialize` + `notifications/initialized` + `tools/list`） | 3 行请求 → 2 行响应；`serverInfo.name=autoatlas`；`tools` 6 个（名字与 §8.3 一致）；含 `goal` 必填 schema |
| `atlas gate --help` / `assess --help` | 存在 `--run-commands` 与 `--sarif <FILE>`（opt-in；本指南 CI 示例未启用） |

### 12.2 YAML / JSON 结构

用 PyYAML 6 `compose` + `safe_load` / `json.load` 校验（42 条断言全过）：

- `.github/workflows/ci.yml`：顶层键 `name, on, permissions, concurrency, jobs`；`on` 含 `push` 与
  `pull_request`；job `build-test` 在 `ubuntu-latest`；共 8 个 step；包含 `cargo test`、`cargo build --release`、
  analyze & assess demo；gate 断言 step 存在；`actions/upload-artifact@v4` 带 `if: always()` 且 path 含全部
  3 个文件；注释含"未在 GitHub 托管 runner 实测"。
- `action.yml`：`name: AutoAtlas Gate`；`inputs.path.default = "."`；`inputs.args.default = "gate --quiet"`；
  `runs.using = composite`；3 个 step（rust-toolchain@stable → Build → Run）；两个 run step 都带 `shell: bash`；
  Build 用 `cargo build --release ... --manifest-path` 且经 `github.action_path` 传入；Run 通过 env 接收
  `inputs.args` / `inputs.path`；注释含未实测声明。
- `examples/harness/tasks.json`：`version: 2.0.0`，4 个任务标签齐全。
- （未用 `actionlint`；没有真正让 GitHub 解析 / 运行过这些 YAML。）

### 12.3 Action 的 Run 步骤本地模拟（MinGit bash 5.3）

把 `action.yml` 中 "Run AutoAtlas" 的 `run` 脚本原样抽出，用 env 注入 `inputs` 等价物（`ATLAS_ARGS` /
`ATLAS_PATH`）、`CARGO_TARGET_DIR` 指向放了 `atlas.exe` 副本的临时目录、`GITHUB_WORKSPACE` 指向本仓库：

| `ATLAS_ARGS` / `ATLAS_PATH` | 结果 |
|---|---|
| `gate --quiet` / `examples/polyglot-demo` | 退出 **1**；打印 `Running: ... gate --quiet examples/polyglot-demo` 与 `AutoAtlas exit code: 1` |
| `assess --json` / `examples/polyglot-demo` | 退出 **0**；输出 JSON |
| `gate --quiet`，但二进制目录不存在 | 退出 **2**；`::error::AutoAtlas binary not found or not executable: ...` |

未模拟：`cargo build` 步骤本身（需在真实 runner 上由 Cargo 执行）；Windows runner 的 `.exe` 分支在
MinGit 下走了 `RUNNER_OS=Windows` 路径但不等同于真实 Windows runner 验证。

### 12.4 脚本（临时目录）

| 测试 | 结果 |
|---|---|
| `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/test-atlas-link.ps1` | `ALL PASS: 58 assertions in 10 scenarios (temporary directories only).`，退出 0 |
| bash 版临时测试（MinGit bash 5.3，49 项检查；新文件/已有 LF、CRLF/旧块替换/无结尾换行/WhatIf/重复块/半截与行内标记/空文件/相对根/缺失根/带空格根） | `SH TESTS PASS: 49 checks`，退出 0 |
| `scripts/pre-commit`（MinGit bash 5.3，临时 demo 副本，`ATLAS_BIN` 指向本机 atlas.exe） | BLOCKED 时退出 **1**；副本 `baseline set` 后退出 **0**；空目录缺二进制时退出 **2**（fail closed） |

临时目录在测试后均已清理；未改动仓库根或任何队友文件（也未生成仓库根的 `AGENTS.md` / `CLAUDE.md` / `.cursor`）。

### 12.5 未验证（明确列出）

- GitHub 托管 `ubuntu-latest` 上 workflow / action 的端到端运行；第三方 actions 的下载与执行。
- `upload-sarif` 与 GitHub code scanning 的实际接收；required check 在 GitHub 分支保护中的实际拦截。
- Claude Code / Codex / Cursor / DeepSeek Harness 的真实 MCP 客户端连接（只验证原始 JSON-RPC）。
- Linux / macOS 上的 bash 版 `atlas-link.sh`、真实 `git commit` 触发 pre-commit、VS Code 内运行 `tasks.json`。
- `--run-commands` 外部命令 gates 与 `--sarif` 导入（只确认 `--help` 中存在；未纳入本次 CI / 测试）。
- `cargo test`：本次交付没有重跑（由主任务的 Rust 改动方验证；workflow 中按任务要求保留该步）。

---

## 13. AI-PR Guardian（Bot PR 门禁示例，T0-3，⚠ 未在 GitHub 托管 runner 实测）

> 上面的 §0–§12 记录的是常规 CI / Action 接入；本节是新增的 Bot PR 示例入口，未改动前文。
> 顶部的「状态总声明」与旧的验证记录仍适用于常规接入；本节的新增内容单独在下面标注验证状态。

- 说明文档：[`AI_PR_GUARDIAN.md`](AI_PR_GUARDIAN.md)
- workflow 示例：[`examples/workflows/ai-pr-guardian.yml`](../examples/workflows/ai-pr-guardian.yml)
  —— 复制到消费仓库 `.github/workflows/`，并把 `your-org/AutoAtlas@v0.3.0` 换成已发布的真实 `owner/repo@ref`（未发布前无法解析）。
- 结构：`on: pull_request` → job `if: github.event.pull_request.user.type == 'Bot'` → `actions/checkout@v4`
  （PR head，`persist-credentials: false`）→ 清旧产物（不删 `quality.yaml` / baseline）→
  `uses: your-org/AutoAtlas@v0.3.0` + `args: gate --quiet`（`continue-on-error: true`）→ 从 `.autoatlas/passport.md`
  生成评论摘要 → `github/codeql-action/upload-sarif@v3`（`if: always() && hashFiles('.autoatlas/assessment.sarif') != ''`，
  `continue-on-error: true`）→ `gh pr comment`（`GH_TOKEN: ${{ github.token }}`，`continue-on-error: true`）→
  最后的 `Enforce gate result` 在 gate 步骤不是 `success` 时 `exit 1`。
- 权限：顶层 `contents: read`；job 级 `contents: read` + `pull-requests: write` + `security-events: write`。
  不引用 `secrets.*`，不使用 `pull_request_target`。
- 三条边界：(1) `continue-on-error` 只给 gate / 附加步骤，**由没有 `continue-on-error` 的 `Enforce gate result` 让 job
  失败**，所以门禁没有被吞掉；(2) fork / Dependabot PR 的 `GITHUB_TOKEN` 常被 GitHub 降为只读，评论与 SARIF 上传可能失败，
  但 gate 仍会正确失败——不要为此改用 `pull_request_target` 去跑 PR 代码；(3) Bot 类型只是筛选，不是 AI 来源或可信证明，
  常规 `gate` / required check 仍应对所有 PR 保留，工作流与 `.autoatlas/quality.yaml` / baseline 也要用 CODEOWNERS 保护。
- Guardian 本地验证：仅用 PyYAML 6.0 `safe_load` 做了 YAML 解析 + 结构断言（7 个 step、权限、`if`、`continue-on-error`、
  最后 fail-closed 步骤均存在）。**没有在 GitHub 托管 runner 实测**；`gh pr comment`、`upload-sarif`、AutoAtlas Action 均未执行。
  详细安全边界与未验证项见 [`AI_PR_GUARDIAN.md`](AI_PR_GUARDIAN.md) §7–§8。
- `audit` / `badge` 的新契约测试 `tests/audit.rs` 10 项 + `tests/badge.rs` 14 项在本地通过（本轮 docs 核对时用隔离 debug
  target 复跑；demo `audit` → `BLOCKED`/exit 1、干净临时仓库 → `PASS`/exit 0、badge 两次输出哈希一致；`--from-json`
  还通过了 PowerShell 5.1 `>` 写出的 UTF-16LE BOM 文件与 `Out-File -Encoding UTF8` 的 UTF-8 BOM 用例）。完整 `cargo test`
  以当前实跑为准。

### 13.1 新入口速查（audit / badge / link）

| 命令 | 作用 | 退出码 |
|---|---|---|
| `atlas audit [PATH] [--json]` | 零配置一次静态评估（复用 gate 的评估：默认不执行 commands / 不导入 SARIF、遵守 baseline），输出紧凑摘要并写 `.autoatlas/` 工件；`--json` 只输出一个 `autoatlas.audit` JSON | `0` PASS / PASS_WITH_ADVISORY；`1` BLOCKED / UNKNOWN；`2` 用法 / 执行错误 |
| `atlas badge [PATH] [--out <FILE>] [--from-json <FILE>]` | 确定性 shields 风格 SVG（verdict 配色 + blocking 数）；默认 stdout，`--out` 写文件（自动建父目录），`--from-json` 接 `audit --json` / `assessment.json`（`-` 读 stdin；UTF-8 可带 BOM，或带 BOM 的 UTF-16LE/BE，无 BOM 按 UTF-8，不猜编码） | 成功写出 `0`（**即使 verdict 是 BLOCKED**）；出错 `2`。它不是门禁 |
| `atlas link [PATH] [--dry-run] [--check] [--root DIR] [--json]` | 既有 Auto Link：写/更新 `AGENTS.md` / `CLAUDE.md` / `.cursor/rules/autoatlas.mdc` 托管块 | `--check` 有变更 `1`；语义与限制见 [`ATLAS_LINK.md`](ATLAS_LINK.md) |

- 新命令的完整用法、示例与最新构建 / 测试状态以 `atlas --help` 与 [`README.md`](../README.md) 首屏为准；本节 §0–§12 的旧测试数字
  （144 等）是 audit / badge 新增前的记录，未把它们计入。
- `atlas audit` / `atlas badge` 的用法见 [README 的 5 分钟快速开始](../README.md)；workflow 里的 `hashFiles`
  守卫依赖 gate 写出的 `.autoatlas/assessment.sarif`，SARIF 上传的既有说明见本文件 §3.2。
