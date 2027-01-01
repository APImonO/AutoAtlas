# AutoAtlas 成果汇总（main `70374d3` + C Studio UI / Change Proof 提交 · plan v3.0 / v0.3.0-preview）

> 面向用户与新贡献者的执行摘要。对应源码：`main` `70374d3` + C Studio UI / Change Proof 提交（lead 收口 commit 后以新 main 为准）· 更新：2027-01-01 上午（Asia/Shanghai）
> **2027-01-01 中午增量**：新增 `-Lite` 轻量安装（约 3.5 MB，浏览器 Studio，无桌面/WebView2）、`atlas studio . --open`、C 面板渐进 3 步向导、完整双语 Studio UI（中文/English 切换；英文真实 E2E 25/25、UI CJK 残留 0）、可选 `-AutoUpdate` 每日自动更新（安装器 218 checks / updater 133 checks）、English Edition 文档（`README.en.md` + `docs/en/*`）与 [GAP_LIST.md](GAP_LIST.md)（31 条）。Rust tests 仍 **281**。2027-01-01 中午后：GitHub-hosted CI 首次全绿（run 53087828484，`ubuntu-latest`，commit db317dc；280/280 Linux 适用测试 + release build + demo 合约 + artifact；本机 281 含 1 个 `#[cfg(windows)]` 测试）；前 3 次失败修复了 3 个 Linux-only 问题（evidence 测试 fixture、link NotADirectory 文案、Studio 测试 stdout SIGPIPE）。
> 本文只写**真实已交付、且有测试或本地实测记录**的部分；未做与未验证项集中在 §6。数字来源：[TRUST_BENCHMARKS.md](TRUST_BENCHMARKS.md)、[studio/README.md](../studio/README.md)、[CHANGE_PROOF.md](CHANGE_PROOF.md) 与本机复跑（见 §3）。
> 系统结构图：[`assets/autoatlas-architecture.svg`](assets/autoatlas-architecture.svg)（PNG 预览：[`assets/autoatlas-architecture.png`](assets/autoatlas-architecture.png)）。

![AutoAtlas 系统结构与数据流](assets/autoatlas-architecture.svg)

## 1. 一句话定位

AutoAtlas 是**语言无关的代码库编译器 / 证据链 / 质量门禁 + agent-agnostic 修复闭环**：把代码库编译成 `ProjectMap` + `DependencyGraph`，用可配置规则给出**唯一 verdict** 的 `Assessment` / findings / gates / passport / SARIF；再把「模块 → finding → 证据事件」投影成统一 `EvidenceBundle` 供 Studio / CLI / CI / MCP 只读消费。修复采用**本地、外部命令驱动**的闭环：验证 → 修复 prompt → 外部 coding agent → 重新验证 → Trust Guard → 有限重试 → `run.json` before/after 快照；一次 run 的已记录事实还可投影成 `atlas proof` Change Proof，并用 `atlas proof verify` 做离线自校验。

- **不内置 LLM、不捆绑 coding agent**：`--agent-cmd` / `ATLAS_AGENT_CMD` 由用户提供；C Studio UI 的 prompt 草稿同样是确定性模板。
- **CI 只做确定性验证**（`audit` / `gate` / 只读 `evidence`）；不启 agent、不自动修。
- **本地自动改写默认关闭**，必须显式人工批准：CLI 为 `--apply --expect-hash … --yes` → `auto-rewrite --approve ID:HASH`；Studio C 面板为只读预览 → 显式保存 → 显式 apply → 显式勾选批准 → 运行（任何一步都不自动执行）。
- **Change Proof（MVP）**：`atlas proof` 只读投影 run.json + evidence → `atlas proof verify` 仅校验结构 / 内部一致性 / `proofHash`（sha256 自校验；**非签名、非来源证明、非重新验证**）。
- 许可 **Apache-2.0**；交付形态 **Windows x64 preview**（CLI `atlas` + Studio Web/Tauri 桌面；未签名；自动更新默认关闭（可选 `-AutoUpdate` 每日任务））。
- 版本：`v0.3.0-preview`（`Cargo.toml` / `atlas --version` = `0.3.0`）。

## 2. 已交付模块（按层）

| 层 | 模块 / 入口 | 已交付内容（真实边界） | 文档 |
|---|---|---|---|
| 确定性分析 | `src/adapters/*`、`src/analyze.rs`、`src/graph.rs` | **7 个语言 family**：TS/JS、Python、Java/Kotlin、C/C++、Go、Rust、C#。词法掩码（`mask.rs`）过滤注释/字符串里的假 import；`ImportRef.confidence` 分 High / Medium / Low；扫描 → `ProjectMap` + `DependencyGraph`（`.autoatlas/project.map.json`、`dependency.graph.json`）。轻量静态提取，不是 tree-sitter/LSP。 | [IMPORT_CONFIDENCE.md](IMPORT_CONFIDENCE.md) |
| 评估 / 门禁 | `src/assess.rs`（**唯一 verdict 判定**）、`src/quality.rs`、`src/policy.rs`、`src/config.rs` | 静态规则、命令 gates、SARIF 导入、`baseline`、`strict` + verification coverage（required 命令证据）；structure-policy（forbid / allow / lock）与 `SCOPE`；产出 `assessment.json`、`assessment.sarif`、`passport.md`。`atlas audit`（紧凑摘要 / `--json`）、`gate`（exit 0/1/2）、`badge`（只渲染 SVG，不是门禁）。 | [QUALITY_GATES.md](QUALITY_GATES.md)、[STRUCTURE_POLICY.md](STRUCTURE_POLICY.md) |
| 证据链 v1 | `src/evidence.rs`、`atlas evidence` | 只读、确定性 `autoatlas.evidence` **schema v1**：root → module → finding → evidence 事件；`nodes` / `evidence` / `comparisons` / `gaps` / `unknowns`。缺数据记 gap，不伪造 before/after；`--run <id>` 为有真实 `attempts[].before/after` 的新 run 生成 `attempt_before_after`，旧 run 回退 `attempt_sequence`；只有 `--out` 才写 `evidence.json`（可重建，磁盘 artifacts 仍是事实来源）。 | [EVIDENCE_CHAIN.md](EVIDENCE_CHAIN.md) |
| Studio 证据画布（B1–B4 + C UI） | `src/studio.rs` + `studio/app.js`（Web / Tauri） | `GET /api/evidence[?run=]`、`GET /api/runs`、`POST /api/review`：模块审计徽标（blocked / advisory / pass / unknown / not_run + finding 数，a11y text/aria）；可折叠检查器「模块 → finding → 证据事件」、gaps、错误重试/离线降级；run 选择器 + 真实 before/after 对比；**人审**（approved / rejected / needs_work / unreviewed + note）写 `.autoatlas/reviews.json`，evidence 投影只**合并** `review` 字段，**不改 verdict/findings**；坏 store → `reviews_unreadable` gap。**C UI（task-41）**：证据加载后自动只读预览 `POST /api/auto/draft {write:false}` → 显式保存草稿 → 显式 apply → 显式勾选批准 + 填 agent 命令/上限 → `POST /api/auto/rewrite {approve:id:hash,…}`；默认不执行（截图 33/34）。 | [studio/README.md](../studio/README.md) |
| 本地修复闭环 | `src/rewrite.rs`、`atlas rewrite` | Agent-agnostic：`--agent-cmd` / `ATLAS_AGENT_CMD` 调外部命令；**默认隔离副本**（`--in-place` 才改原项目，先备份，失败/违规回滚）；**Trust Guard** 不可关：quality.yaml / baseline / structure-policy 防篡改、SCOPE 强制、attempts / 墙钟 / 改动文件数预算、有限重试；`run.json` + summary；新 run 记 `attempts[].before/after` EvidenceSnapshot；原始 SARIF 输入快照。 | [AUTO_REWRITE.md](AUTO_REWRITE.md) |
| C 阶段审批式自动化（CLI + Studio UI） | `src/auto_prompt.rs`、`atlas auto-prompt` / `auto-rewrite`；Studio `#auto-section` | **C1/C2**：从证据生成**确定性草稿**（默认只读、无 LLM）；CLI `--write` 只写 `.autoatlas/auto/prompts/<id>.md` + `<id>.json`（带 hash / evidenceHash）；`--apply <ID> --expect-hash <HASH> --yes` 精确匹配且 evidence 未过期才写 active prompt `.autoatlas/prompts/<id>.md`；stale/hash 不符 → exit 2。**C4**：`auto-rewrite --approve ID:HASH` 要 draft hash = active prompt hash = 批准值、evidenceHash 未过期，才调用既有隔离 rewrite；永远隔离、无 in-place / out-of-scope；`--max-attempts` 1..5 默认 2、总时长 ≤3600 默认 900、改文件 ≤200 默认 20；`--run-commands` 仅显式；无批准/失败 exit 2 不启 agent。**Studio（task-41）**：同一后端约束下，证据加载/刷新时自动只读预览 → 显式保存 → 显式 apply → 显式勾选批准并填 agent 命令/上限 → `POST /api/auto/rewrite`；除只读预览外不会自动写盘、apply 或运行。 | [AUTO_PROMPT.md](AUTO_PROMPT.md) |
| Change Proof MVP | `src/proof.rs`、`atlas proof` / `atlas proof verify` | 只读把一次 rewrite 的 `run.json` + evidence（经 `build_evidence(root, Some(run))`）+ prompt/applied 记录与 artifact sha256 投影为 `autoatlas.change_proof` **schema v1**；`proofHash = sha256(canonical-json(body without proofHash))`；`outcome.verified` 仅当 `run.status=passed`、`finalVerdict ∈ {PASS, PASS_WITH_ADVISORY}`、`policyViolations` / `outOfScopeFiles` 为空、`budget.exceeded=false` 才 true（缺字段 → false + reason；旧 run 缺 before/after → `null` + gap，不伪造）；`atlas proof verify <FILE>`：合法 exit 0 / 篡改或无效 exit 1 / 不可读或用法 exit 2。**自校验（tamper-evident），不是签名、认证、来源证明或重新验证**。 | [CHANGE_PROOF.md](CHANGE_PROOF.md) |
| MCP / 接入 | `src/mcp.rs`、`src/link.rs`、`desktop/` | stdio MCP **10 工具**（只读 / 受控写；没有执行任意 agent 的工具）；`atlas link` 写 AGENTS.md / CLAUDE.md / Cursor 规则的托管块（不动块外内容）；Tauri 桌面壳（`desktop/`，WebView2）。 | [MCP_TOOLS.md](MCP_TOOLS.md)、[ATLAS_LINK.md](ATLAS_LINK.md)、[DESKTOP_RELEASE.md](DESKTOP_RELEASE.md) |
| CI / 集成模板 | `.github/workflows/ci.yml`、`action.yml`、`docs/AI_PR_GUARDIAN.md` | 本仓库 CI workflow 已上传并在真实 GitHub-hosted `ubuntu-latest` 运行通过：run **53087828484**（2027-01-01，commit db317dc，1m31s；`cargo test` 280/280 Linux 适用 + release build + analyze/assess/gate 合约 + artifact `autoatlas-assessment`）。另有 composite action、AI-PR Guardian 示例与集成文档；**`action.yml` 消费方示例 / AI-PR Guardian 尚未在真实 PR 上实测**。 | [CI_AND_IDE.md](CI_AND_IDE.md)、[AI_PR_GUARDIAN.md](AI_PR_GUARDIAN.md)、[INTEGRATIONS.md](INTEGRATIONS.md) |

### 计划项速览（plan v3）

| 计划项 | 状态 |
|---|---|
| A1（导入置信度 T1-1、集成文档 T1-2、Apache-2.0） | ✅ 已交付 |
| A2（真实 GitHub hosted CI） | ✅ 已生效：GitHub-hosted `ubuntu-latest` run **53087828484** 全绿（2027-01-01，db317dc，1m31s；280/280 Linux 适用 tests、release build、demo analyze/assess/gate、artifact）。前 3 次失败暴露并修复 3 个 Linux 平台问题。Windows/macOS hosted runner 未跑 |
| A3（evidence 投影） | ✅ 已交付 |
| A4（ARCHITECTURE 文档） | ✅ 文档已写；`src/core/` 抽象（`audit_service` 等）**未做**，当前仍由 `src/evidence.rs` 等直接提供 |
| A5（真实 agent / 用户提供 Gemini CLI） | ❌ 待用户提供；真实 agent 未实测 |
| B1/B2/B3/B4（证据画布、run 对比、人审） | ✅ 已交付（见 §2、§3.3） |
| B5（拆 `studio/app.js`） | ❌ 未做 |
| C1/C2/C4（auto-prompt / auto-rewrite） | ✅ 已交付（**CLI + Studio C 面板**） |
| C3（外部 LLM 改写 prompt） | ❌ 未做：无任何 LLM 调用（Studio C 草稿同样是确定性模板） |
| C Studio UI（`#auto-section`） | ✅ 已交付（task-41）：只读预览 → 显式保存 → 显式 apply → 显式勾选批准 → 运行；auto-flow 22/22、demo 探针 4/4、stub 38/38；截图 33/34 |
| Change Proof MVP（`atlas proof` / `verify`） | ✅ 已交付：`tests/proof.rs` 13；`docs/CHANGE_PROOF.md`；自校验 hash、非签名；签名 / 独立验证器未做 |
| D 发布 / 反馈 | Release **已刷新到 281-test / f05b15c**（v0.3.0-preview；CLI zip 3,502,342 B / `2a351490…0734f1d`、Studio zip 15,940,115 B / `497e01a4…26c41c9`；均含 bundled `ui/`；5 附件 SHA256SUMS/manifest/notes）；一键安装 `scripts/install.ps1`；外部反馈/商业化后置 |

## 3. 实测数字（本机，2027-01-01 上午复跑/复核）

### 3.1 测试规模：**281 passed / 0 failed · 27 个 `test result` 行**

撰写本文前在本机 Windows x64 重新运行 `cargo test`（cargo 1.101.0 / GNU）：

```text
cargo_test_exit=0
result_lines=27
passed=281 failed=0 ignored=0
```

- 组成：**lib 46** + **24 个集成测试文件**（`tests/adapters_extra.rs` 7、`tests/audit.rs` 10、`tests/auto_prompt.rs` 11、`tests/badge.rs` 14、`tests/entry_consistency.rs` 10、`tests/evidence.rs` 14、`tests/file_safety.rs` 7、`tests/gate_truth.rs` 10、`tests/import_confidence.rs` 17、`tests/link.rs` 19、`tests/loops.rs` 3、`tests/mcp_tools.rs` 5、`tests/pipeline.rs` 4、`tests/plan_version.rs` 5、`tests/policy.rs` 15、`tests/proof.rs` 13、`tests/quality.rs` 13、`tests/review.rs` 3、`tests/rewrite.rs` 29、`tests/structure.rs` 4、`tests/studio.rs` 5、`tests/studio_evidence.rs` 6、`tests/studio_file.rs` 4、`tests/tsconfig_alias.rs` 7）+ 另有 2 行 0 项的 target（`src/main.rs` bin 单测与 doc-tests）。本次新增 `tests/proof.rs` 13、`tests/studio_evidence.rs` 5→6（`/api/auto/*` 路由），合计 **281**。
- 说明：这是**本地测试数**，不是第三方 benchmark，也不代表覆盖真实仓库的全部边角或安全审计；分项与历史记录见 [TRUST_BENCHMARKS.md](TRUST_BENCHMARKS.md) §1。

### 3.2 demo 实测（`examples/polyglot-demo`，C UI/proof 改动后复跑，数值不变）

```text
atlas audit examples/polyglot-demo
→ Verdict: BLOCKED
→ blocking: 8  advisory: 1  cycles: 4  boundary: 4  unresolved: 0  languages: 4   (exit 1)

atlas evidence examples/polyglot-demo --json
→ nodes 25 / evidence 10 / gaps 1 / unknowns 5                                     (exit 0)
```

复现命令（PowerShell）：

```powershell
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
cargo test
cargo run -- audit examples/polyglot-demo
cargo run -- evidence examples/polyglot-demo --json
```

### 3.3 Studio 端到端：本地临时脚本的实测结果（**不是 cargo tests**）

| 流程 | 结果 | 覆盖（摘自 [studio/README.md](../studio/README.md)） |
|---|---:|---|
| `evidence-flow`（真实 E2E） | **36/36** | `/api/evidence` 真实 HTTP；15 张模块卡徽标（4 blocked 等）；模块 → finding → 证据事件折叠；gap；错误/重试；覆盖夹具边界（仅页面内存注入） |
| `runs-flow`（真实 E2E） | **17/17** | `/api/runs` + run 选择器；真实 `b3-fixture` run 的 before/after 对比；legacy 回退；400/竞态/切回当前审计 |
| `review-flow`（真实 E2E） | **28/28** | 人审四态 + note；显式保存；整页 reload 持久化；真实落盘 `.autoatlas/reviews.json`；gate 仍 BLOCKED；坏 state 400 |
| `review-run-probe`（真实 E2E） | **6/6** | run 选择器下的对比 + 同一 review；run 下清除 → unreviewed、comparison 保留 |
| `review-stub-flow`（stub） | **18/18** | 人审错误/降级路径（500 / 400 / malformed / `reviews_unreadable` gap） |
| `runs-stub-flow`（stub） | **27/27** | run 选择器边界（无 run / 旧 run / 慢响应竞态 / 400） |
| **`auto-flow`（真实 E2E，task-41）** | **22/22** | C Studio UI：全新 2-file cycle 临时 fixture + Node fake agent（非 LLM）；自动只读预览不写盘 → 显式保存草稿 → 显式 apply → 显式勾选批准 + 填命令/上限 → 运行；exit 0，新 run 与 before/after 对比自动出现；root 源文件字节不变（隔离） |
| **`auto-demo-probe`（真实探针，task-41）** | **4/4** | polyglot-demo：8 blockers / 5 scope / advisory 1 / gaps 1 / unknowns 5；只读预览 → 保存 → apply 全程 0 `/api/auto/rewrite`、0 runs、无 agent |
| **`auto-stub-flow`（stub，task-41）** | **38/38** | 预览 400、保存 500、apply hash mismatch、approval/limits gating、runCommands false/true、exit 0/1、400/409/网络错误、stale、race、无 evidence、offline |

- 真实 E2E 在本地 release 构建 + 真实 HTTP + 临时 fixtures（demo 副本 / `b3-fixture` / `c-e2e`）上用 headless Edge（Chromium）1280×800 / 1280×1000 / 1280×1860（C 面板截图 33/34）视口执行。task-41 后回归：真实 `evidence-flow` 36/36、`runs-flow` 17/17、`review-flow` 28/28、`find-flow` 60/60、`file-flow` 97/97、`polish-flow` 147/147、`final-reg` 22/22、`file-offline` 16/16；stub `runs-stub-flow` 27/27、`flow` 165/165、`rewrite-flow` 80/80、`reliability-flow` 66/66。更早的 `rewrite-e2e` 38/38、`reliability-e2e` 33/33 在最后一轮**未重跑**。
- ⚠ **这些脚本是本地一次性 CDP 驱动**（`%TEMP%/autoatlas-studio-tools`），**不在仓库交付范围内，也不属于 `cargo test`**；`studio/` 中没有测试依赖或构建产物。仓库内没有可一键重跑的 E2E 测试命令。
- **没有第三方 benchmark，也没有真实 LLM / 真实 coding agent 的 E2E**（`auto-flow` 的 agent 同样是 Node fake agent；C 面板不调用 LLM）。

## 4. 版本与发布

- **源码**：GitHub `APImonO/AutoAtlas`，`main` = `70374d3` + C Studio UI / Change Proof 提交（lead 收口后以新 main 为准）；许可 Apache-2.0（`LICENSE` + `Cargo.toml`）。
- **分发**：`APImonO/AutoAtlas-releases`。当前交付形态 **Windows x64 preview**（CLI + Studio 桌面 zip；均含 bundled `ui/`）：**未签名；自动更新默认关闭（可选 `-AutoUpdate` 每日任务）、无 MSI/NSIS 安装器**；提供 **`scripts/install.ps1` 一键安装**（SHA-256 校验、staging/回滚、可选 User PATH；未签名 preview）。
- **release 资产状态**：已刷新到当前 **281-test** 源码 `f05b15c`（含 C Studio UI 与 Change Proof MVP）：v0.3.0-preview 的 CLI zip 3,502,342 B / sha256 `2a351490…0734f1d`，Studio zip 15,940,115 B / sha256 `497e01a4…26c41c9`，均含 bundled `ui/`；GitHub Release 6 个附件已更新（两个 zip + SHA256SUMS/manifest/RELEASE_NOTES）。**最终以 GitHub Release 当前资产与 `manifest.json` / `SHA256SUMS.txt` 为准**；本文件不硬编码易过期的 hash 或旧测试数。下载后先核对校验值，再以 `atlas.exe --version` / `atlas audit` 确认可运行。
- 安装/校验/桌面使用说明见 [README.md](../README.md)、[INSTALL.md](INSTALL.md)、[USAGE.md](USAGE.md)、[INTEGRATIONS.md](INTEGRATIONS.md)、[DESKTOP_RELEASE.md](DESKTOP_RELEASE.md)。

## 5. 安全姿态（当前代码的真实约束，不是营销口号）

- **verdict 单一来源**：`assess` 是唯一判定实现；Studio / MCP / evidence 投影 / CI 只消费，不重算（`evidence` 不因 BLOCKED/UNKNOWN 返回非零，exit 2 只表示缺/坏输入或写输出失败）。
- **事实来源**：磁盘 artifacts（`assessment.json`、`run.json`、reviews 等）> 投影缓存 `evidence.json` > UI 本地草稿。`reviews.json` 与 gate artifacts 独立；人审只记录，不改 verdict。
- **CI 只读边界**：CI / AI-PR Guardian 只跑确定性 `audit` / `gate` / 只读 `evidence`；不启 agent、不自动修。`auto-prompt` / `auto-rewrite` / `rewrite` 都不应进 CI。
- **人工门**：`--apply` 需 `--expect-hash` + `--yes`；`--approve ID:HASH` 需 draft = active = 批准值，且 evidenceHash 未过期；任何拒绝都发生在启动 agent 之前（exit 2，不建 run、不跑命令）。Studio C 面板走同一后端校验：加载/刷新证据时只自动发只读 `POST /api/auto/draft {write:false}`；保存草稿、apply、勾选批准、点击「批准并运行」都必须由人显式触发（勾选批准本身不会运行）；审批只是本地确认 + 后端 hash/stale 校验，**不是登录/身份/签名/一次性 token**。
- **Trust Guard**：策略文件（quality.yaml / baseline.json / structure-policy.yaml）被改、越 SCOPE、超改动文件数/总时长预算 → fail closed（violation / budget_exceeded，exit 1）；`--in-place` 下失败/违规回滚。它是**事后检测 + 重验 + 回滚**，不是 OS sandbox。
- **Trust Guard 不可关**；`auto-rewrite`（含 Studio `/api/auto/rewrite`）永远隔离（无 `--in-place`、无 out-of-scope 旗标），单次 agent 超时 600s 且受剩余总预算截断；结果不自动写回源项目、不 commit/push。
- **Change Proof 的真实边界**：`atlas proof` 只读投影 run.json + evidence（不运行 agent / 命令、不重新 analyze/assess，不修改 artifacts）；`proofHash = sha256(canonical-json(body without proofHash))` 是**无密钥自校验和**；`verify` 只读 proof 文件本身，不访问仓库、不核对 artifacts 与磁盘现状、不重验；无签名 / 公钥身份 / 透明日志。`outcome.verified=true` 只表示 run 记录的 5 个门控字段（`status=passed`、`finalVerdict ∈ {PASS, PASS_WITH_ADVISORY}`、无 policyViolations、无 outOfScopeFiles、`budget.exceeded=false`）全部满足，**不代表证据完整或代码正确**（旧 run 缺快照仍可 `verified=true`，缺口由 gaps/flags 表达）。

## 6. 诚实限制与未做项（必读）

| 项 | 真实状态 |
|---|---|
| **C3 外部 LLM 改写 prompt** | **未实现**。当前没有任何 LLM / 网络模型调用，也没有被 LLM 改写过的 prompt；`auto-prompt` 与 Studio C 面板的草稿都是纯确定性模板。待用户提供真实 Gemini CLI 路径/命令后再评估接入（若做：默认关、只本地、人审、可回退）。 |
| **C Studio UI 的限制（task-41）** | 只做只读预览 → 显式保存 → 显式 apply → 显式勾选批准 → 运行；无 LLM、无自动 diff 生成。C 面板很长（约 1.5–1.9k px，1280×800 需滚动，截图 33/34 用 1280×1860）；真实 E2E 只跑成功路径（auto-flow 22/22 + demo 探针 4/4），预览 400 / 保存 500 / apply hash mismatch / 409 / 网络错误 / exit 1 / stale / race 等由 stub 38/38 覆盖。运行是同步长 POST（无进度流/SSE/取消/超时）；整页 reload 不恢复已有 saved/applied/结果（须重新保存 → apply → 批准）；同 id 保存/apply 覆盖旧文件、无版本历史；批准不是一次性 token；隔离 run 的 after PASS 只体现在新 run / 对比里，**不写回源项目**，需人工再应用。stale 只看后端 evidence artifacts：改了源文件但未重新 audit/assess 不会让旧 evidenceHash 失效。 |
| **Change Proof MVP 的限制** | **只是文件自校验（tamper-evident），不是签名 / 身份 / 来源证明 / 重新验证**：`proofHash` 是无密钥 sha256，能改文件的人可重算；`verify` 只读该 proof 文件，不访问仓库、不核对 artifacts 与磁盘现状、不重跑 agent/命令/assess。`verified=true` 不代表证据完整、正确或安全（旧 run 缺快照仍可 `verified=true`，缺口由 gaps/flags 表达）。快照只有摘要（verdict / counts / finding 摘要 / changedFiles / verificationComplete），无 patch / 源码 / prompt 正文 / agent 日志；`commands` 来自当前 assessment 的 `executedChecks`，不是逐 attempt 运行日志；仅 CLI + JSON，无 Studio 面板 / PDF / 徽章 / PR 评论；无外部独立验证器 / 签名 / 透明日志。 |
| **B5：`studio/app.js` 抽离** | **未做**。`studio/app.js` 仍是单文件（约 363 KiB / 372,087 字节），证据链 / 人审 / C 面板逻辑只是文件内的命名空间与分区，未拆成独立模块。 |
| **A2：托管 CI** | **未生效**。`.github/workflows/ci.yml` 只是本地文件（且被本机 `.git/info/exclude` 排除、未推送到 GitHub）；token 缺 `workflow` scope；**没有 GitHub-hosted runner 的真实运行记录**。本地仅 YAML 解析 + 结构断言 + 本地执行等价命令。 |
| **release 与源码同步** | 已同步到 281-test / f05b15c（含 C Studio UI 与 Change Proof MVP）；以 GitHub Release / manifest 为准。release 是 Windows x64 preview，**未签名；自动更新默认关闭（可选 `-AutoUpdate` 每日任务）、无 MSI/NSIS / 单实例**；提供 `scripts/install.ps1` 一键安装（User PATH 可选用 `-NoPath` 跳过）。 |
| **真实 coding agent** | **未实测** Claude Code / Codex / Gemini CLI 等；`rewrite` / `auto-rewrite` 及 `auto-flow` 的测试由 **Node 假 agent** 驱动。不能据此宣称对真实 LLM 有效；成本/token 未度量。 |
| **MCP** | 仅用原始 stdio JSON-RPC 测了 10 工具；**未在真实 Claude Code / Cursor 等 MCP 客户端实测**；无 auth；无执行任意 agent 的工具。 |
| **Studio UI 覆盖面** | E2E 仅在 Chromium（headless Edge）1280×800 / 1280×1000（B1–B4）/ 1280×1860（C 面板）视口 + 真实 HTTP 上验证；无其他浏览器/宽度矩阵；无多用户/身份/权限。 |
| **安全 / 分析深度** | **无第三方安全审计**；无强沙箱（Trust Guard 非 OS sandbox）；静态分析是 regex/tokenizer 级 import 提取，不是 LSP/tree-sitter 语义分析；7 语言之外未覆盖，动态 import/宏/反射等可能误判或漏报。 |
| **第三方基准 / 真实仓库** | 无第三方 benchmark / 客户案例；不能从 demo 与本地测试推出「任意真实仓库零误报零漏报」。 |
| **更远的未做** | Change Proof 的签名 / 公钥身份 / 外部独立验证器 / Merkle 透明日志 / 重放验证；Auto Scaffold / Auto Host / 团队版、多平台、代码签名、PR 行内评论、GitLab/LSP/VS Code 扩展、token 成本预算等未做；商业化后置。 |
| **其它历史未实现** | `src/core/` 抽象（`audit_service` / `rewrite_service`）未拆；`dimensions` 五态未做；coverage / mutation / 内建 SAST 未做；`moveFile`/`renameModule`/`extractModule` 仍只生成任务与 prompt（`structure.rs`）。 |

## 7. 下一步（plan v3 后续）

1. **A2**：用户补 `workflow` scope → 推送 `.github/workflows/ci.yml` → 观察真实托管 runner，记录 run URL 与结论。
2. **Change Proof 后续（MVP 之外）**：签名 / 公钥身份（Sigstore、cosign、Ed25519 等）；外部独立验证器（复算 artifacts 对当前文件 hash、检测 drift）；更强来源绑定（Merkle 树 / 透明日志）；完整 diff / 内容寻址；逐 attempt 的命令证据；Studio 面板 / PDF / 徽章 / PR 评论等 UI 与导出集成；隔离重放验证。
3. **A5 / C3**：待用户提供真实 Gemini CLI 后验证真实 agent 路径；C3 仍只做**可选** LLM 改 prompt 草稿（默认关、只本地、人审、`--write` 草稿与 hash 校验不变），LLM 永不参与 verdict。C Studio UI（只读预览 → 保存 → apply → 显式批准 → 运行）已交付，不在待办中。
4. **B5**：按证据链、人审、run 对比、C 面板（`#auto-section`）等边界抽离 `studio/app.js`（当前约 363 KiB 单文件），补模块级回归。
5. **D**：收集外部 issue / 反馈，修正真实仓库的误报漏报与文档；商业化后置。

## 8. 延伸阅读

- 架构与模块边界：[ARCHITECTURE.md](ARCHITECTURE.md)（含本文结构图）
- 证据链：[EVIDENCE_CHAIN.md](EVIDENCE_CHAIN.md) · 自动提示词与审批：[AUTO_PROMPT.md](AUTO_PROMPT.md) · 自动改写：[AUTO_REWRITE.md](AUTO_REWRITE.md) · Change Proof：[CHANGE_PROOF.md](CHANGE_PROOF.md)
- 信任基准数据：[TRUST_BENCHMARKS.md](TRUST_BENCHMARKS.md) · Studio 记录：[studio/README.md](../studio/README.md)
- 接入：[INTEGRATIONS.md](INTEGRATIONS.md) · CI/IDE：[CI_AND_IDE.md](CI_AND_IDE.md) · 守卫：[AI_PR_GUARDIAN.md](AI_PR_GUARDIAN.md) · 安装：[INSTALL.md](INSTALL.md) · 用法：[USAGE.md](USAGE.md) · 总览：[README.md](../README.md)
