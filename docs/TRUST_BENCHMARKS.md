# AutoAtlas 信任基准（v0.3.0-preview）

> 本页记录可复现的本地 / 托管 CI 测试与手测事实，用于核对 AutoAtlas 的验证状态。它不是第三方 benchmark、不是客户案例，也不构成安全审计。未验证的能力明确标 ⚠。
> 数字以本页为单一来源；其它文档引用测试数字时以本页为准。CI 细节见 [CI_AND_IDE.md](CI_AND_IDE.md)；已知缺口见 [GAP_LIST.md](GAP_LIST.md)。

## 1. 测试基线

| 环境 | 命令 | 结果 |
|---|---|---|
| Windows x64 本地（cargo 1.101.0 / GNU） | `cargo test` | **291 passed / 0 failed / 0 ignored**；**27 个 `test result` 行**（lib 46 + 24 个集成测试文件 + 2 个 0 项 target：`src/main.rs` bin 单测与 doc-tests） |
| GitHub-hosted CI：`ubuntu-latest`（[`.github/workflows/ci.yml`](../.github/workflows/ci.yml)，run [53087828484](https://github.com/APImonO/AutoAtlas/actions/runs/53087828484)） | `cargo test` + `cargo build --release` + demo 合约 | **290 passed / 0 failed**；27 个 `test result` 行；Linux 上 1 个 `#[cfg(windows)]` badge 测试不编译（291 − 1 = 290）；release build、`analyze`、`assess`（exit 0，BLOCKED）、gate 断言 exit 1、artifact 上传均成功 |

Windows 本地 `cargo test` 的构成：lib 46；`tests/adapters_extra.rs` 7、`tests/audit.rs` 10、`tests/auto_prompt.rs` 11、`tests/badge.rs` 14、`tests/entry_consistency.rs` 10、`tests/evidence.rs` 14、`tests/file_safety.rs` 7、`tests/gate_truth.rs` 10、`tests/import_confidence.rs` 17、`tests/link.rs` 19、`tests/loops.rs` 3、`tests/mcp_tools.rs` 9、`tests/pipeline.rs` 4、`tests/plan_version.rs` 5、`tests/policy.rs` 15、`tests/proof.rs` 19、`tests/quality.rs` 13、`tests/review.rs` 3、`tests/rewrite.rs` 29、`tests/structure.rs` 4、`tests/studio.rs` 5、`tests/studio_evidence.rs` 6、`tests/studio_file.rs` 4、`tests/tsconfig_alias.rs` 7。

复现（PowerShell）：

```powershell
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
cargo test
```

CI 等价命令（Linux / Git Bash）：

```bash
cargo test
cargo build --release
./target/release/atlas analyze examples/polyglot-demo
./target/release/atlas assess  examples/polyglot-demo
./target/release/atlas gate    examples/polyglot-demo --quiet; echo "gate exit=$?"   # 期望 1
```

> CI 对 demo 的 gate 断言 exit 1：`examples/polyglot-demo` 是故意埋了问题的演示仓库（4 条 boundary + 4 条 cycles，另有 1 条 largeFile advisory），它的 gate 始终是 BLOCKED；CI 验证的是「BLOCKED → exit 1」这一契约，不是要求 demo 通过。`if: always()` 只保证即使前面的步骤失败也尝试上传 artifact；如果失败发生在 `assess` 之前，artifacts 尚不存在，该步骤按 `if-no-files-found: warn` 警告，不掩盖前面的失败。

## 2. 测试覆盖（按主题）

| 主题 | 测试 / 数量 | 覆盖重点 |
|---|---|---|
| Import 置信度 | `tests/import_confidence.rs` 17 + `src/adapters/mask.rs` 单测 28 | 注释/字符串里的假 import、High/Medium/Low、`gates.unresolvedImportConfidence` 的 warn/block/off、兼容旧 JSON、每语言真 import 反向测试 |
| Evidence 投影 | `tests/evidence.rs` 14 + evidence lib 单测 5 | root→module→finding、gaps、unknowns、`--run` 的 attempts/comparisons、真实 before/after snapshot、旧 run 回退、`--out`/`--json`、坏 artifacts exit 2 |
| 人审 | `tests/review.rs` 3 + review lib 1 | `reviews.json` 持久化/校验、evidence 合并 review、不改 verdict、坏 store → `reviews_unreadable` gap、`POST /api/review` |
| 自动提示词与审批 | `tests/auto_prompt.rs` 11 | evidence→确定性草稿/默认只读；`--write`、`--apply --expect-hash --yes`、stale 拒绝；`auto-rewrite --approve` 的 hash/active 一致性；fake agent 真跑；既有 rewrite 行为不变 |
| Change Proof / 签名 | `tests/proof.rs` 19 | `atlas proof` 只读生成、确定性 proofHash、旧 run gaps；`verify` 自校验 + 可选 Ed25519 显式公钥验签（keygen/sign/verify、篡改/错 key 拒绝、usage exit 2）；真实 fake-agent run；无签名参数仍为 self-integrity |
| Auto Rewrite | `tests/rewrite.rs` 29 | 隔离/in-place、重试、预算、Trust Guard、SARIF 快照、before/after EvidenceSnapshot 采集（新 run；旧 run 兼容） |
| Gate 语义 | `tests/gate_truth.rs` 10、`tests/entry_consistency.rs` 10 | strict 真值表、evidence coverage、entry parity；CLI/MCP/Studio/rewrite 的 runCommands/SARIF 一致性 |
| 静态规则 / 结构策略 / 计划 | `tests/quality.rs` 13、`tests/policy.rs` 15、`tests/plan_version.rs` 5 | 静态规则、命令 gates、SARIF、forbid/allow/lock；planHash/baseCommit/归档/index |
| Studio / 文件 / 证据路由 | `tests/studio.rs` 5、`tests/studio_file.rs` 4、`tests/file_safety.rs` 7、`tests/studio_evidence.rs` 6 | state/compile/file hash/409/备份/history/restore；`/api/evidence` 只读投影与 400；`/api/auto/*` 路由 |
| 接入 / 渲染 / 审计 | `tests/link.rs` 19、`tests/badge.rs` 14、`tests/audit.rs` 10 | managed block/编码/幂等/`--check`；badge 颜色/determinism/XML/from-json；audit 摘要/退出码/兼容 |
| MCP | `tests/mcp_tools.rs` 9 | raw stdio 10 工具；compile_structure/policy/plans/runs |
| 其它 | `tests/adapters_extra.rs` 7、`tests/loops.rs` 3、`tests/pipeline.rs` 4、`tests/tsconfig_alias.rs` 7、`tests/structure.rs` 4 | Go/Rust/C# fixtures；cycles/structure/pipeline；TS paths/baseUrl；结构计划 |

## 3. 关键契约与实测

### 3.1 `atlas audit` / `atlas evidence`（`examples/polyglot-demo`）

```powershell
.\target\release\atlas.exe audit examples/polyglot-demo
# AutoAtlas Audit — polyglot-demo / Verdict: BLOCKED
# blocking: 8  advisory: 1  cycles: 4  boundary: 4  unresolved: 0  languages: 4
# exit 1

.\target\release\atlas.exe evidence examples/polyglot-demo --json
# nodes 25 / evidence 10 / gaps 1 / unknowns 5；exit 0
```

- 干净临时仓库（单 JS 文件）：`audit --json` → `verdict:"PASS", blocking:0, advisory:0, cycles:0, boundaryViolations:0, unresolvedImports:0, languages:1`，exit 0。
- `audit` 的退出码/JSON 字段/摘要文案兼容性由 `tests/audit.rs` 断言（`assess --json` 的既有顶层字段、gates、`assess` BLOCKED 仍 exit 0 等）。
- `evidence` 只读、只报告不设门禁：成功产出即 exit 0（无论 verdict 是 BLOCKED/UNKNOWN）；缺/坏 artifacts、坏 `--run`、`--out` 写失败才是 exit 2。

### 3.2 `atlas badge`

- 同一 demo 两次独立生成输出一致（确定性），SVG `role=img`、包含 verdict 颜色与 blocking 数、XML 可解析。
- `--from-json` 支持 audit JSON / `assessment.json` / 最小 `{verdict,blocking}`、stdin、UTF-8（可带 BOM）/ UTF-16LE/BE BOM；与直接评估得到的 SVG 字节相同。
- badge 是渲染器：成功生成即 exit 0（即使 BLOCKED）；错误 exit 2。

### 3.3 strict gate 真值（`tests/gate_truth.rs` + 手测）

| 场景（strict=true，required `unit` = `node -e "process.exit(0)"`） | verdict | exit |
|---|---|---:|
| 不带 `--run-commands`，静态干净 | UNKNOWN（`evidenceComplete=false`, missing=`unit`） | 1 |
| 带 `--run-commands` | PASS | 0 |
| 带 `--run-commands` + 一份 error SARIF | BLOCKED（`blocking=1`, `sarif.DemoLint.X1`） | 1 |
| required 命令 fail/timeout | BLOCKED，executedRequired 含 id | 1 |
| 仅 optional 命令 / 无 commands | UNKNOWN | 1 |
| 默认 strict=false（兼容行为） | 与既有默认一致 | — |

> 限制：只有 `commands` 的 required 项计入 evidence（`true` 命令也会满足 evidence）；dimensions 五态未实现；coverage / mutation / 内建 SAST 未实现。

### 3.4 Auto Rewrite / Trust Guard（`tests/rewrite.rs` + `tests/entry_consistency.rs`）

- agent 改 `.autoatlas/quality.yaml`（试图关掉 gate）→ `status=violation`、`policyViolations` 记录、exit 1；即使 final verdict 计算为 PASS，也不接受为 passed。
- agent 越出 SCOPE / 超改动文件数 / 超总时长 → `violation` 或 `budget_exceeded`，不接受。
- agent 改原始 `--sarif` 文件或 `runs/<id>/inputs/*.sarif` → 重验仍使用启动前内存快照的原始字节，attempt 仍 BLOCKED；持续篡改则 fail-closed error；缺失/坏 SARIF 在创建 run 目录 / 启动 agent 之前 exit 2。
- `--in-place` 失败/违规 → 回滚；已成功的保留。
- **⚠ 未验证**：真实 Claude Code / Codex / Gemini CLI 等 agent、真实 LLM、成本/token、强沙箱、真实 git PR。

### 3.5 文件保存、计划版本化、入口一致性

- 文件保存（`tests/file_safety.rs`）：GET 带 64 hex hash；stale baseHash → 409 `conflict` + `currentContent/currentHash`，磁盘不变不备份；正确 baseHash → 保存 + 写前备份；同内容 no-op；每文件最多 20 个备份；history newest-first；restore 可逆（当前版本先备份）。
- 计划版本化（`tests/plan_version.rs`）：同 ops + 同分析 + 同 baseCommit → 同 planHash；不含时间 / prompt / 绝对路径；不同 ops 或新 commit → 新 hash 并保留旧归档；同 hash 重复编译不重复追加 index；无 git 时省略 baseCommit。
- 入口一致性（`tests/entry_consistency.rs`）：`fix-prompt --run-commands/--sarif`、MCP 工具的 `runCommands/sarifFiles`、Studio `/api/state?runCommands=1&sarif=…`、`/api/rewrite` 的 `sarifFiles`、`rewrite --sarif` 快照一致；默认静态行为兼容。

### 3.6 MCP（`tests/mcp_tools.rs`，raw stdio）

- 10 工具：`atlas_get_project_map`、`atlas_get_dependency_graph`、`atlas_get_quality_passport`、`atlas_run_gate`、`atlas_generate_task_prompt`、`atlas_generate_fix_prompt`、`atlas_compile_structure`、`atlas_get_structure_policy`、`atlas_list_plans`、`atlas_list_rewrite_runs`。
- `compile_structure` 写 policy / prompts / plan archive；list plans/runs 的排序、limit、空结果均有测试；无执行任意 agent 的工具。
- **⚠ 未在真实 Claude Code / Cursor 等 MCP 客户端实测**；无 auth。

### 3.7 Studio 端到端（本地临时脚本，**不在仓库内，也不属于 `cargo test`**）

- 记录见 [studio/README.md](../studio/README.md)。真实 HTTP / headless Edge（Chromium）验证：`evidence-flow` 36/36、`runs-flow` 17/17、`review-flow` 28/28；C 面板向导版 `auto-flow` 30/30（2-file cycle + Node fake agent，exit 0，新 run 与 before/after 对比出现）、`auto-demo-probe` 4/4；stub `auto-stub-flow` 47/47。
- 这些脚本是本地一次性 CDP 驱动，不在仓库中，不能作为仓库内一键回归命令。

### 3.8 安装器 / 更新器离线测试（PowerShell，**不属于 `cargo test`**）

- `scripts/test-install.ps1`：离线安装/升级/卸载/冲突/`-Lite`/`-AutoUpdate` 等，当前记录为 `ALL PASS: 218 checks passed`（见 [INSTALL.md](INSTALL.md)）。
- `scripts/test-update.ps1`：更新器自身（数值版本比较、feed 校验、篡改拒装、计划任务注册/取消、退出码等）133/133 checks；安装器 `-AutoUpdate` 集成路径归 `test-install.ps1`（见 [UPDATES.md](UPDATES.md)）。
- 仅 Windows PowerShell 5.1 实测；PowerShell 7、默认在线路径与真实到点触发等未验证（见 UPDATES.md「未验证/未覆盖」）。

### 3.9 发布产物检查

- 发布资产（CLI/Studio zip、`SHA256SUMS.txt`、notes）与校验值以 [AutoAtlas-releases](https://github.com/APImonO/AutoAtlas-releases) 的 release 为准；安装脚本只做「同一 release 的 `SHA256SUMS.txt` 校验通过后才解压」（SHA-256 不是代码签名）。本仓库不保存 zip 哈希或 manifest。
- 发布形态为 Windows x64 preview：未签名、自动更新为显式 opt-in（默认不登记计划任务）、无 MSI/NSIS 安装器、无单实例；`atlas.exe --version` 应为 `atlas 0.3.0`，`atlas audit` 可运行。离线安装 / `-Lite` / `-AutoUpdate` 的验证见 §3.8 与 [INSTALL.md](INSTALL.md)。

## 4. 变更后如何复核

1. **全量测试**：在 Windows 上运行 `cargo test`，期望 291 passed / 0 failed、27 个 `test result` 行；在 CI（`ubuntu-latest`）上期望 290 passed / 0 failed（少 1 个 Windows-only badge 测试）。任何新增/删除测试都应同步本页 §1 与覆盖率表。
2. **Demo 契约**：`atlas audit examples/polyglot-demo`（期望 BLOCKED、blocking 8 / advisory 1 / cycles 4 / boundary 4 / unresolved 0 / languages 4，exit 1）与 `atlas evidence examples/polyglot-demo --json`（期望 nodes 25 / evidence 10 / gaps 1 / unknowns 5，exit 0）。
3. **CI**：`.github/workflows/ci.yml` 的 `build-test` job 在 `ubuntu-latest` 全绿；改动 workflow 或测试时重新触发并确认 run 结论。
4. **Studio**：按 `studio/README.md` 重跑对应的本地 E2E 脚本（临时脚本，不入库）。
5. **安装器 / 更新器**：分别运行 `scripts/test-install.ps1`、`scripts/test-update.ps1`。
6. **文档同步**：测试数字只在本页更新；README 与其它文档引用本页，不另造数字。

## 5. 不能从这些数字推出的结论

- 不能推出“在任意真实仓库零误报 / 零漏报”；import 级分析不等于完整语义 / LSP；7 个语言之外未覆盖。
- 不能推出“对真实 LLM agent 有效”；rewrite / auto-rewrite / auto-flow 只用了确定性的 Node 假 agent；真实 Claude Code / Codex / Gemini CLI 未实测。
- 不能推出“GitHub Actions workflow 在所有 runner / 消费仓库都成立”：本仓库 `ci.yml` 已在 GitHub-hosted `ubuntu-latest` 实测通过（run 53087828484：290/290 Linux 适用 tests + release build + demo analyze/assess + gate exit-1 断言 + artifact）；但 `action.yml` 作为消费方 Action、AI-PR Guardian 真实 PR、Windows / macOS hosted runner、fork PR 策略仍未实测。
- 不能推出“MCP 兼容所有客户端”；仅原始 stdio 协议测试，未在真实 MCP 客户端实测，也无 auth。
- 不能推出“安全认证 / 签名 / 合规”；未签名、无认证、无强沙箱，无第三方 security audit；Change Proof 的 `verify` 只是 sha256 文件自校验（tamper-evident），不是签名、不是来源证明、也不是重新验证。
- 不能推出“已验证所有平台与浏览器”：Studio 仅在 Chromium Edge（headless）测过；安装器 / 更新器只在 Windows PowerShell 5.1 上实测；macOS / Linux 只有 CI 上的测试，无发布产物验证。
- 不构成第三方 benchmark / 排名；数字为本地与 CI 的测试快照，范围与命令见本页。
