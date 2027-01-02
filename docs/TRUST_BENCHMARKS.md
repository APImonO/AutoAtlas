# AutoAtlas 信任基准（v0.3.0-preview）

> 本页记录可复现的本地 / 托管 CI 测试与手测事实，用于核对 AutoAtlas 的验证状态。它不是第三方 benchmark、不是客户案例，也不构成安全审计。未验证的能力明确标 ⚠。
> 数字以本页为单一来源；其它文档引用测试数字时以本页为准。CI 细节见 [CI_AND_IDE.md](CI_AND_IDE.md)；已知缺口见 [GAP_LIST.md](GAP_LIST.md)。

## 1. 测试基线

| 环境 | 命令 | 结果 |
|---|---|---|
| Windows x64 本地（cargo 1.101.0 / GNU） | `cargo test` | **291 passed / 0 failed / 0 ignored**；**27 个 `test result` 行**（lib 46 + 24 个集成测试文件 + 2 个 0 项 target：`src/main.rs` bin 单测与 doc-tests） |
| GitHub-hosted CI：`ubuntu-latest` · `build-test`（[`.github/workflows/ci.yml`](../.github/workflows/ci.yml)，run [53312817758](https://github.com/APImonO/AutoAtlas/actions/runs/53312817758)，commit `ff2f09b`，2027-01-02） | `cargo test` + `cargo build --release` + demo 合约 | **290 passed / 0 failed**；27 个 `test result` 行；Linux 上 1 个 `#[cfg(windows)]` badge 测试不编译（291 − 1 = 290）；1m39s；release build、`analyze`、`assess`（exit 0，BLOCKED）、gate 断言 exit 1、artifact 上传均成功 |
| GitHub-hosted CI：`windows-latest` · `windows-smoke`（同一 run） | `cargo test` + `cargo build --release` + demo 合约（`atlas.exe` + Git Bash） | **291 passed / 0 failed**；27 个 `test result` 行；3m26s；同合约的 `analyze` / `assess`（exit 0，BLOCKED）/ gate 断言 exit 1 / Windows artifact（`autoatlas-assessment-windows`）均成功 |
| GitHub-hosted CI：`ubuntu-latest` · `docs-check`（同一 run） | `python3 scripts/check_docs.py` + `node scripts/test_verify_proof.mjs` | **PASS 5/5**（Markdown 相对链接 / 归档文档引用 / README·TRUST·GAP_LIST 当前口径）+ 独立验证器自测 **281 assertions, 0 failed**；6s |

同一 run `53312817758`（commit `ff2f09b`，2027-01-02）的三个 job 全绿；两个 artifacts 上传成功；runner 仅出现 Node.js 20 deprecation warning（`actions/checkout`、`actions/upload-artifact`），不影响结果。`windows-smoke` 的 291 与 Windows 本地计数一致。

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
| MCP | `tests/mcp_tools.rs` 9 | raw stdio **13 工具**；3 个新增只读消费工具（get_evidence / get_change_proof / draft_auto_prompt 的参数校验、`write:true` 拒绝、只读性）；compile_structure/policy/plans/runs |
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

### 3.6 MCP（`tests/mcp_tools.rs` 9 项，raw stdio）

- **13 工具**：`atlas_get_project_map`、`atlas_get_dependency_graph`、`atlas_get_quality_passport`、`atlas_run_gate`、`atlas_generate_task_prompt`、`atlas_generate_fix_prompt`、`atlas_compile_structure`、`atlas_get_structure_policy`、`atlas_list_plans`、`atlas_list_rewrite_runs`、`atlas_get_evidence`、`atlas_get_change_proof`、`atlas_draft_auto_prompt`。
- **3 个只读消费工具**：`atlas_get_evidence {run?}` 投影已有 Evidence Chain；`atlas_get_change_proof {run?}` 只读构建 Change Proof；`atlas_draft_auto_prompt {id?, write?}` 只读预览草稿、`write:true` 被拒绝。三者不写盘、不重跑 audit/assess、不执行 commands / agent / rewrite；均带 `readOnlyHint: true` 注解（连同 3 个既有结构 / 历史只读工具共 6 个带该注解）；注解只是客户端提示，不是权限控制。
- `tests/mcp_tools.rs` 9 项覆盖 13 工具的 raw stdio 列表与调用、新工具与 CLI / library 的一致性、`run` 参数、`write:true` 拒绝、空仓库 / 坏输入的只读性；`compile_structure` 写 policy / prompts / plan archive；list plans/runs 的排序、limit、空结果。MCP **没有**写草稿、批准、启动 rewrite、写 proof 文件或执行 agent 的工具。
- **⚠ 未在真实 Claude Code / Cursor 等 MCP 客户端实测**；仅 raw stdio 协议测试；无 auth。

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

### 3.10 Change Proof 可选 Ed25519 签名（`tests/proof.rs` 19 项，其中 6 项为签名覆盖）

- `atlas proof` / `verify` 的既有语义、输出与退出码不变：无签名参数时 `verify` 仍是 sha256 自校验（self-integrity）。签名是显式可选（opt-in）的附加能力：
  - `atlas proof keygen --out <private.json> [--public-out <public.json>] [--force] [--json]`：生成 Ed25519 密钥对；默认拒绝覆盖已有 key 文件（`--force` 才覆盖）；私钥不打印到 stdout。
  - `atlas proof sign <PROOF.json> --key <private.json> [--out <sig.json>] [--json]`：只对 `proofHash` 签名，**不修改 proof 文件**；`--out` 缺省为 `<PROOF.json>.sig.json`。
  - `atlas proof verify <PROOF.json> --signature <sig.json> --public-key <pub.json 或 64hex> [--json]`：必须显式提供公钥（不信任签名内嵌 key）；exit 0 合法 / 1 篡改或错 key / 2 不可读或用法错误。
- 域分离 `autoatlas.change_proof.signature.v1\0` + raw32(proofHash)；`keyId` 来自 sha256。测试覆盖：keygen / sign / verify 往返、keygen 拒绝覆盖与默认 public 输出、坏 proof / 坏 key 不写签名、proof 或 signature 篡改拒绝、错误或篡改公钥拒绝、签名 flags 用法错误与无签名向后兼容。
- **独立离线验证器（Node.js 标准库）**：`scripts/verify_proof.mjs` 用 `node:crypto` 独立重算 canonical `proofHash` 并验 Ed25519（与 Rust 不同语言/密码库；零 npm）；`--public-key`、`--allowed-keys`（`autoatlas.trusted_public_keys` 白名单）、`--require-signature`、`--json`；`valid`（签名自洽）≠ `trusted`（命中信任根）；无签名参数 = integrity-only；`untrusted`/篡改 exit 1，usage/坏配置 exit 2。`scripts/test_verify_proof.mjs` **281 assertions**；fixtures `examples/change-proof-verification/`（真实 Rust 生成/签名、无私钥；Rust 与 Node 双通过）；`docs-check` job 运行该自测。详见 [VERIFY_PROOF.md](VERIFY_PROOF.md)。
- **限制**：可选 Ed25519 签名只证明「持有对应私钥者对这份 `proofHash` 签过名」；**不证明签名者身份、签名时间或记录真实性**，不重跑 gate / agent，也不重新验证已记录事实。`--allowed-keys` 只表达调用方预信任的公钥白名单；独立 Node 验证器只做 hash + 验签 + 白名单，不全量语义、不读仓库/artifacts、不重验事实（G-03 未解决：身份绑定、公钥分发/信任、撤销/轮换/多签、透明日志、可信时间戳、第三方审计、重放/重验）。无签名参数时行为 / 退出码与原先一致。

### 3.11 SBOM 与第三方许可（`scripts/sbom.py`，**不属于 `cargo test`，当前未接入 CI**）

- `python3 scripts/sbom.py --write` 生成确定性 CycloneDX 1.5 `sbom/autoatlas.cdx.json` 与 `docs/THIRD_PARTY_NOTICES.md`；`--check` 重算并逐字节比较（一致 exit 0、缺失或过时 exit 1、运行错误 exit 2）；`--root <DIR>` 可指定仓库根。唯一子进程是 `cargo metadata --format-version 1 --locked`（Python 标准库，无网络 I/O）。
- 当前产物：**114 packages**（根项目 + 113 第三方）、**189 dependency edges**、**109 SPDX + 4 legacy license 声明**、**0 unknown**；重复生成字节稳定，`--check` 通过。详见 [SUPPLY_CHAIN.md](SUPPLY_CHAIN.md) 与 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。
- **限制**：只是依赖清单 + 各 crate `Cargo.toml` 的 `license` 元数据声明（不下载 LICENSE 文本、不逐文件审计、不是法律意见）；**未做漏洞扫描**（无 cargo audit / RustSec / OSV）、无 license allow/deny 策略、无 SBOM 签名 / attestation、未接入 CI 强制（workflow 只有 `build-test` / `windows-smoke` / `docs-check`）、未跑官方 CycloneDX schema 校验；不含 Rust 工具链 / 系统库 / GitHub Actions 等非 Cargo 成分，也不是二进制组成分析。

## 4. 变更后如何复核

1. **全量测试**：在 Windows 上运行 `cargo test`，期望 291 passed / 0 failed、27 个 `test result` 行；在 GitHub-hosted CI（run 53312817758）上：`ubuntu-latest` 的 `build-test` 期望 290 passed / 0 failed（少 1 个 Windows-only badge 测试），`windows-latest` 的 `windows-smoke` 期望 291 passed / 0 failed，`ubuntu-latest` 的 `docs-check` 期望 PASS 5/5。任何新增/删除测试都应同步本页 §1 与覆盖率表。
2. **Demo 契约**：`atlas audit examples/polyglot-demo`（期望 BLOCKED、blocking 8 / advisory 1 / cycles 4 / boundary 4 / unresolved 0 / languages 4，exit 1）与 `atlas evidence examples/polyglot-demo --json`（期望 nodes 25 / evidence 10 / gaps 1 / unknowns 5，exit 0）。
3. **CI**：`.github/workflows/ci.yml` 的 3 个 job —— `build-test`（ubuntu-latest）、`windows-smoke`（windows-latest）、`docs-check`（ubuntu-latest）—— 全绿；改动 workflow 或测试时重新触发并确认 run 结论与退出码。
4. **Studio**：按 `studio/README.md` 重跑对应的本地 E2E 脚本（临时脚本，不入库）。
5. **SBOM**：运行 `python3 scripts/sbom.py --check`（期望 exit 0）；若依赖或 lockfile 变化，先 `--write` 重新生成 `sbom/autoatlas.cdx.json` 与 `docs/THIRD_PARTY_NOTICES.md`，再 `--check`。
5b. **独立验证器**：运行 `node scripts/test_verify_proof.mjs`（期望 PASS 281 assertions）；对 fixture 运行 `node scripts/verify_proof.mjs examples/change-proof-verification/proof.json --signature examples/change-proof-verification/proof.sig.json --allowed-keys examples/change-proof-verification/allowed-keys.json --require-signature --json`（期望 exit 0 / `signed-trusted`），并用 Rust `atlas proof verify … --signature … --public-key … --json` 交叉复核（期望 `valid=true` / `signature.verified=true`）。详见 [VERIFY_PROOF.md](VERIFY_PROOF.md)。
6. **安装器 / 更新器**：分别运行 `scripts/test-install.ps1`、`scripts/test-update.ps1`。
7. **文档同步**：测试数字只在本页更新；README 与其它文档引用本页，不另造数字。

## 5. 不能从这些数字推出的结论

- 不能推出“在任意真实仓库零误报 / 零漏报”；import 级分析不等于完整语义 / LSP；7 个语言之外未覆盖。
- 不能推出“对真实 LLM agent 有效”；rewrite / auto-rewrite / auto-flow 只用了确定性的 Node 假 agent；真实 Claude Code / Codex / Gemini CLI 未实测。
- 不能推出“GitHub Actions workflow 在所有 runner / 消费仓库都成立”：本仓库 `ci.yml` 的 3 个 job 已在 GitHub-hosted runner 通过（run 53312817758：ubuntu-latest `build-test` 290/290 Linux 适用 tests + release build + demo analyze/assess + gate exit-1 断言 + artifact；windows-latest `windows-smoke` 291/291 + 同合约 + Windows artifact；ubuntu-latest `docs-check` 5/5）；但 `action.yml` 作为消费方 Action、AI-PR Guardian 真实 PR、macOS hosted runner、fork PR 策略仍未实测。
- 不能推出“MCP 兼容所有客户端”；仅原始 stdio 协议测试（13 工具），未在真实 MCP 客户端实测，也无 auth。只读工具带 `readOnlyHint` 注解不等于权限控制，完整只读边界以实现为准。
- 不能推出“安全认证 / 签名 / 合规”；二进制未签名、无认证、无强沙箱，无第三方 security audit。Change Proof 的 `verify` 在无签名参数时只做 sha256 自校验（tamper-evident）；可选 Ed25519 签名只证明持有对应私钥者对 `proofHash` 签名；独立 Node 验证器（`scripts/verify_proof.mjs`）与 `--allowed-keys` 只做 hash 重算、验签与调用方预信任白名单，**没有身份绑定 / 公钥分发信任 / 撤销 / 时间戳 / 透明日志 / 重验事实**，不是来源证明或合规签名。
- 不能推出“供应链合规 / 无漏洞”：SBOM 是 `cargo metadata` 的依赖清单 + license 元数据声明；未做漏洞扫描 / license policy / SBOM 签名或 attestation，未接入 CI，也未经官方 schema 校验。
- 不能推出“已验证所有平台与浏览器”：Studio 仅在 Chromium Edge（headless）测过；安装器 / 更新器只在 Windows PowerShell 5.1 上实测；本仓库 CI 已验证 ubuntu-latest（`build-test` / `docs-check`）与 windows-latest（`windows-smoke`），但 macOS hosted runner 未测，Linux / Windows 也没有对应的发布产物验证。
- 不构成第三方 benchmark / 排名；数字为本地与 CI 的测试快照，范围与命令见本页。
