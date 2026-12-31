# AutoAtlas 成果汇总（main `995dc91` · plan v3.0 / v0.3.0-preview）

> 面向用户与新贡献者的执行摘要。对应源码：`main` `995dc91` 及之前 · 更新：2027-01-01（Asia/Shanghai）
> 本文只写**真实已交付、且有测试或本地实测记录**的部分；未做与未验证项集中在 §6。数字来源：[TRUST_BENCHMARKS.md](TRUST_BENCHMARKS.md)、[studio/README.md](../studio/README.md) 与本机复跑（见 §3）。
> 系统结构图：[`assets/autoatlas-architecture.svg`](assets/autoatlas-architecture.svg)（PNG 预览：[`assets/autoatlas-architecture.png`](assets/autoatlas-architecture.png)）。

![AutoAtlas 系统结构与数据流](assets/autoatlas-architecture.svg)

## 1. 一句话定位

AutoAtlas 是**语言无关的代码库编译器 / 证据链 / 质量门禁 + agent-agnostic 修复闭环**：把代码库编译成 `ProjectMap` + `DependencyGraph`，用可配置规则给出**唯一 verdict** 的 `Assessment` / findings / gates / passport / SARIF；再把「模块 → finding → 证据事件」投影成统一 `EvidenceBundle` 供 Studio / CLI / CI / MCP 只读消费。修复采用**本地、外部命令驱动**的闭环：验证 → 修复 prompt → 外部 coding agent → 重新验证 → Trust Guard → 有限重试 → `run.json` before/after 快照。

- **不内置 LLM、不捆绑 coding agent**：`--agent-cmd` / `ATLAS_AGENT_CMD` 由用户提供。
- **CI 只做确定性验证**（`audit` / `gate` / 只读 `evidence`）；不启 agent、不自动修。
- **本地自动改写默认关闭**，必须显式人工批准（草稿 `--apply --expect-hash … --yes` → `auto-rewrite --approve ID:HASH`）。
- 许可 **Apache-2.0**；交付形态 **Windows x64 preview**（CLI `atlas` + Studio Web/Tauri 桌面；未签名、无自动更新）。
- 版本：`v0.3.0-preview`（`Cargo.toml` / `atlas --version` = `0.3.0`）。

## 2. 已交付模块（按层）

| 层 | 模块 / 入口 | 已交付内容（真实边界） | 文档 |
|---|---|---|---|
| 确定性分析 | `src/adapters/*`、`src/analyze.rs`、`src/graph.rs` | **7 个语言 family**：TS/JS、Python、Java/Kotlin、C/C++、Go、Rust、C#。词法掩码（`mask.rs`）过滤注释/字符串里的假 import；`ImportRef.confidence` 分 High / Medium / Low；扫描 → `ProjectMap` + `DependencyGraph`（`.autoatlas/project.map.json`、`dependency.graph.json`）。轻量静态提取，不是 tree-sitter/LSP。 | [IMPORT_CONFIDENCE.md](IMPORT_CONFIDENCE.md) |
| 评估 / 门禁 | `src/assess.rs`（**唯一 verdict 判定**）、`src/quality.rs`、`src/policy.rs`、`src/config.rs` | 静态规则、命令 gates、SARIF 导入、`baseline`、`strict` + verification coverage（required 命令证据）；structure-policy（forbid / allow / lock）与 `SCOPE`；产出 `assessment.json`、`assessment.sarif`、`passport.md`。`atlas audit`（紧凑摘要 / `--json`）、`gate`（exit 0/1/2）、`badge`（只渲染 SVG，不是门禁）。 | [QUALITY_GATES.md](QUALITY_GATES.md)、[STRUCTURE_POLICY.md](STRUCTURE_POLICY.md) |
| 证据链 v1 | `src/evidence.rs`、`atlas evidence` | 只读、确定性 `autoatlas.evidence` **schema v1**：root → module → finding → evidence 事件；`nodes` / `evidence` / `comparisons` / `gaps` / `unknowns`。缺数据记 gap，不伪造 before/after；`--run <id>` 为有真实 `attempts[].before/after` 的新 run 生成 `attempt_before_after`，旧 run 回退 `attempt_sequence`；只有 `--out` 才写 `evidence.json`（可重建，磁盘 artifacts 仍是事实来源）。 | [EVIDENCE_CHAIN.md](EVIDENCE_CHAIN.md) |
| Studio 证据画布（B1–B4） | `src/studio.rs` + `studio/app.js`（Web / Tauri） | `GET /api/evidence[?run=]`、`GET /api/runs`、`POST /api/review`：模块审计徽标（blocked / advisory / pass / unknown / not_run + finding 数，a11y text/aria）；可折叠检查器「模块 → finding → 证据事件」、gaps、错误重试/离线降级；run 选择器 + 真实 before/after 对比；**人审**（approved / rejected / needs_work / unreviewed + note）写 `.autoatlas/reviews.json`，evidence 投影只**合并** `review` 字段，**不改 verdict/findings**；坏 store → `reviews_unreadable` gap。 | [studio/README.md](../studio/README.md) |
| 本地修复闭环 | `src/rewrite.rs`、`atlas rewrite` | Agent-agnostic：`--agent-cmd` / `ATLAS_AGENT_CMD` 调外部命令；**默认隔离副本**（`--in-place` 才改原项目，先备份，失败/违规回滚）；**Trust Guard** 不可关：quality.yaml / baseline / structure-policy 防篡改、SCOPE 强制、attempts / 墙钟 / 改动文件数预算、有限重试；`run.json` + summary；新 run 记 `attempts[].before/after` EvidenceSnapshot；原始 SARIF 输入快照。 | [AUTO_REWRITE.md](AUTO_REWRITE.md) |
| C 阶段审批式自动化（**仅 CLI**） | `src/auto_prompt.rs`、`atlas auto-prompt` / `auto-rewrite` | **C1/C2**：从证据生成**确定性草稿**（默认只读、无 LLM）；`--write` 只写 `.autoatlas/auto/prompts/<id>.md` + `<id>.json`（带 hash / evidenceHash）；`--apply <ID> --expect-hash <HASH> --yes` 精确匹配且 evidence 未过期才写 active prompt `.autoatlas/prompts/<id>.md`；stale/hash 不符 → exit 2。**C4**：`auto-rewrite --approve ID:HASH` 要 draft hash = active prompt hash = 批准值、evidenceHash 未过期，才调用既有隔离 rewrite；永远隔离、无 in-place / out-of-scope；`--max-attempts` 1..5 默认 2、总时长 ≤3600 默认 900、改文件 ≤200 默认 20；`--run-commands` 仅显式；无批准/失败 exit 2 不启 agent。 | [AUTO_PROMPT.md](AUTO_PROMPT.md) |
| MCP / 接入 | `src/mcp.rs`、`src/link.rs`、`desktop/` | stdio MCP **10 工具**（只读 / 受控写；没有执行任意 agent 的工具）；`atlas link` 写 AGENTS.md / CLAUDE.md / Cursor 规则的托管块（不动块外内容）；Tauri 桌面壳（`desktop/`，WebView2）。 | [MCP_TOOLS.md](MCP_TOOLS.md)、[ATLAS_LINK.md](ATLAS_LINK.md)、[DESKTOP_RELEASE.md](DESKTOP_RELEASE.md) |
| CI / 集成模板 | `.github/workflows/ci.yml`（**本地文件，未上传**）、`action.yml`、`docs/AI_PR_GUARDIAN.md` | 本仓库 CI workflow 与 composite action、AI-PR Guardian 示例、MCP/GitHub Action 集成文档与配置样例。**仅本地 YAML 解析/结构断言，未在 GitHub 托管 runner 跑过**。 | [CI_AND_IDE.md](CI_AND_IDE.md)、[AI_PR_GUARDIAN.md](AI_PR_GUARDIAN.md)、[INTEGRATIONS.md](INTEGRATIONS.md) |

### 计划项速览（plan v3）

| 计划项 | 状态 |
|---|---|
| A1（导入置信度 T1-1、集成文档 T1-2、Apache-2.0） | ✅ 已交付 |
| A2（真实 GitHub hosted CI） | ❌ 未生效：token 缺 `workflow` scope，workflow 仅本地文件 |
| A3（evidence 投影） | ✅ 已交付 |
| A4（ARCHITECTURE 文档） | ✅ 文档已写；`src/core/` 抽象（`audit_service` 等）**未做**，当前仍由 `src/evidence.rs` 等直接提供 |
| A5（真实 agent / 用户提供 Gemini CLI） | ❌ 待用户提供；真实 agent 未实测 |
| B1/B2/B3/B4（证据画布、run 对比、人审） | ✅ 已交付（见 §2、§3.3） |
| B5（拆 `studio/app.js`） | ❌ 未做 |
| C1/C2/C4（auto-prompt / auto-rewrite） | ✅ **仅 CLI** 已交付 |
| C3（外部 LLM 改写 prompt） | ❌ 未做：无任何 LLM 调用 |
| C Studio UI（草稿/审批按钮） | ❌ 未做：目前只有 CLI |
| D 发布 / 反馈 | Release 已刷新为 v0.3.0-preview（267 tests，CLI/Studio zip 均含 bundled `ui/`；`SHA256SUMS.txt` / `manifest.json` / `RELEASE_NOTES.md` 已作为附件）；一键安装 `scripts/install.ps1` 已交付；外部反馈/商业化后置 |

## 3. 实测数字（本机，2027-01-01 复跑/复核）

### 3.1 测试规模：**267 passed / 0 failed · 26 个 `test result` 行**

撰写本文前在本机 Windows x64 重新运行 `cargo test`（cargo 1.101.0 / GNU）：

```text
cargo_test_exit=0
result_lines=26
passed=267 failed=0 ignored=0
```

- 组成：**lib 46** + 23 个集成测试文件（`tests/adapters_extra.rs` 7、`tests/audit.rs` 10、`tests/auto_prompt.rs` 11、`tests/badge.rs` 14、`tests/entry_consistency.rs` 10、`tests/evidence.rs` 14、`tests/file_safety.rs` 7、`tests/gate_truth.rs` 10、`tests/import_confidence.rs` 17、`tests/link.rs` 19、`tests/loops.rs` 3、`tests/mcp_tools.rs` 5、`tests/pipeline.rs` 4、`tests/plan_version.rs` 5、`tests/policy.rs` 15、`tests/quality.rs` 13、`tests/review.rs` 3、`tests/rewrite.rs` 29、`tests/structure.rs` 4、`tests/studio.rs` 5、`tests/studio_evidence.rs` 5、`tests/studio_file.rs` 4、`tests/tsconfig_alias.rs` 7）+ 另有 2 行 0 项的 target（doc-tests 等）。
- 说明：这是**本地测试数**，不是第三方 benchmark，也不代表覆盖真实仓库的全部边角或安全审计；分项与历史记录见 [TRUST_BENCHMARKS.md](TRUST_BENCHMARKS.md) §1。

### 3.2 demo 实测（`examples/polyglot-demo`）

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

- 真实 E2E 在本地 release 构建 + 真实 HTTP + 临时 fixtures（demo 副本 / `b3-fixture`）上用 headless Edge（Chromium）1280×800 / 1280×1000 视口执行；同一轮的其它回归：真实 `file-flow` 97/97、`polish-flow` 147/147、`final-reg` 22/22、`file-offline` 16/16、`find-flow` 60/60；stub `flow` 165/165、`rewrite-flow` 80/80、`reliability-flow` 66/66。更早的 `rewrite-e2e` 38/38、`reliability-e2e` 33/33 在最后一轮**未重跑**。
- ⚠ **这些脚本是本地一次性 CDP 驱动**（`%TEMP%/autoatlas-studio-tools`），**不在仓库交付范围内，也不属于 `cargo test`**；`studio/` 中没有测试依赖或构建产物。仓库内没有可一键重跑的 E2E 测试命令。
- **没有第三方 benchmark，也没有真实 LLM/真实 coding agent 的 E2E**。

## 4. 版本与发布

- **源码**：GitHub `APImonO/AutoAtlas`，`main` = `995dc91`（及之前提交）；许可 Apache-2.0（`LICENSE` + `Cargo.toml`）。
- **分发**：`APImonO/AutoAtlas-releases`。当前交付形态 **Windows x64 preview**（CLI + Studio 桌面 zip；均含 bundled `ui/`）：**未签名、无自动更新、无 MSI/NSIS 安装器**；提供 **`scripts/install.ps1` 一键安装**（SHA-256 校验、staging/回滚、可选 User PATH；离线 90 checks；未签名 preview）。
- **release 资产状态**：已于 2027-01-01 刷新为 `v0.3.0-preview`（对应源码 `main 995dc91` + Studio UI bundled hotfix；CLI zip 3,260,659 B / sha256 `fe169f95…6e518da0`，Studio zip 14,592,764 B / sha256 `8b521b89…d74fbf`；GitHub Release 已上传两个 zip + `SHA256SUMS.txt` / `manifest.json` / `RELEASE_NOTES.md` 共 5 个附件）。**最终以 GitHub Release 当前资产与 `manifest.json` / `SHA256SUMS.txt` 为准**；下载后先核对校验值，再以 `atlas.exe --version` / `atlas audit` 确认可运行。
- 安装/校验/桌面使用说明见 [README.md](../README.md)、[INTEGRATIONS.md](INTEGRATIONS.md)、[DESKTOP_RELEASE.md](DESKTOP_RELEASE.md)。

## 5. 安全姿态（当前代码的真实约束，不是营销口号）

- **verdict 单一来源**：`assess` 是唯一判定实现；Studio / MCP / evidence 投影 / CI 只消费，不重算（`evidence` 不因 BLOCKED/UNKNOWN 返回非零，exit 2 只表示缺/坏输入或写输出失败）。
- **事实来源**：磁盘 artifacts（`assessment.json`、`run.json`、reviews 等）> 投影缓存 `evidence.json` > UI 本地草稿。`reviews.json` 与 gate artifacts 独立；人审只记录，不改 verdict。
- **CI 只读边界**：CI / AI-PR Guardian 只跑确定性 `audit` / `gate` / 只读 `evidence`；不启 agent、不自动修。`auto-prompt` / `auto-rewrite` / `rewrite` 都不应进 CI。
- **人工门**：`--apply` 需 `--expect-hash` + `--yes`；`--approve ID:HASH` 需 draft = active = 批准值，且 evidenceHash 未过期；任何拒绝都发生在启动 agent 之前（exit 2，不建 run、不跑命令）。
- **Trust Guard**：策略文件（quality.yaml / baseline.json / structure-policy.yaml）被改、越 SCOPE、超改动文件数/总时长预算 → fail closed（violation / budget_exceeded，exit 1）；`--in-place` 下失败/违规回滚。它是**事后检测 + 重验 + 回滚**，不是 OS sandbox。
- **Trust Guard 不可关**；`auto-rewrite` 永远隔离（无 `--in-place`、无 out-of-scope 旗标），单次 agent 超时 600s 且受剩余总预算截断。

## 6. 诚实限制与未做项（必读）

| 项 | 真实状态 |
|---|---|
| **C3 外部 LLM 改写 prompt** | **未实现**。当前没有任何 LLM / 网络模型调用，也没有被 LLM 改写过的 prompt；`auto-prompt` 是纯确定性草稿。待用户提供真实 Gemini CLI 路径/命令后再评估接入（若做：默认关、只本地、人审、可回退）。 |
| **C 阶段 Studio UI** | **未做**。草稿列表、diff、申请审批按钮目前都不在 Studio 中；`auto-prompt` / `auto-rewrite` 只有 CLI。 |
| **B5：`studio/app.js` 抽离** | **未做**。`studio/app.js` 仍是单文件（约 328 KiB / 336,155 字节），证据链/人审逻辑只是文件内的命名空间/分区，未拆成独立模块。 |
| **A2：托管 CI** | **未生效**。`.github/workflows/ci.yml` 只是本地文件（且被本机 `.git/info/exclude` 排除、未推送到 GitHub）；token 缺 `workflow` scope；**没有 GitHub-hosted runner 的真实运行记录**。本地仅 YAML 解析 + 结构断言 + 本地执行等价命令。 |
| **release 与源码同步** | 已刷新：v0.3.0-preview 为 267-test / 995dc91 + bundled UI hotfix；但 C3/C Studio UI/B5 未包含（C CLI 已含）。release 是 Windows x64 preview，**未签名、无自动更新、无 MSI/NSIS / 单实例**；提供 `scripts/install.ps1` 一键安装（User PATH 可选用 `-NoPath` 跳过）。 |
| **真实 coding agent** | **未实测** Claude Code / Codex / Gemini CLI 等；`rewrite` / `auto-rewrite` 的测试由 **Node 假 agent** 驱动。不能据此宣称对真实 LLM 有效；成本/token 未度量。 |
| **MCP** | 仅用原始 stdio JSON-RPC 测了 10 工具；**未在真实 Claude Code / Cursor 等 MCP 客户端实测**；无 auth；无执行任意 agent 的工具。 |
| **Studio UI 覆盖面** | E2E 仅在 Chromium（headless Edge）1280×800 / 1280×1000 视口 + 真实 HTTP 上验证；无其他浏览器/宽度矩阵；无多用户/身份/权限。 |
| **安全 / 分析深度** | **无第三方安全审计**；无强沙箱（Trust Guard 非 OS sandbox）；静态分析是 regex/tokenizer 级 import 提取，不是 LSP/tree-sitter 语义分析；7 语言之外未覆盖，动态 import/宏/反射等可能误判或漏报。 |
| **第三方基准 / 真实仓库** | 无第三方 benchmark / 客户案例；不能从 demo 与本地测试推出「任意真实仓库零误报零漏报」。 |
| **更远的未做** | Auto Scaffold / Auto Host / 团队版、多平台、代码签名、PR 行内评论、GitLab/LSP/VS Code 扩展、token 成本预算等未做；商业化后置。 |
| **其它历史未实现** | `src/core/` 抽象（`audit_service` / `rewrite_service`）未拆；`dimensions` 五态未做；coverage / mutation / 内建 SAST 未做；`moveFile`/`renameModule`/`extractModule` 仍只生成任务与 prompt（`structure.rs`）。 |

## 7. 下一步（plan v3 后续）

1. **A2**：用户补 `workflow` scope → 推送 `.github/workflows/ci.yml` → 观察真实托管 runner，记录 run URL 与结论。
2. **A5 / C3**：待用户提供真实 Gemini CLI 后，验证真实 agent 路径；C3 只做**可选** LLM 改 prompt 草稿（默认关、只本地、人审、`--write` 草稿与 hash 校验不变），LLM 永不参与 verdict。
3. **C Studio UI**：在 Studio 中呈现草稿、差异与人工审批入口（仍必须显式批准；不绕过 CLI 同样的 hash/stale 校验）。
4. **B5**：按证据链、人审、run 对比等边界抽离 `studio/app.js`，补模块级回归。
5. **D**：收集外部 issue / 反馈，修正真实仓库的误报漏报与文档；商业化后置。

## 8. 延伸阅读

- 架构与模块边界：[ARCHITECTURE.md](ARCHITECTURE.md)（含本文结构图）
- 证据链：[EVIDENCE_CHAIN.md](EVIDENCE_CHAIN.md) · 自动提示词与审批：[AUTO_PROMPT.md](AUTO_PROMPT.md) · 自动改写：[AUTO_REWRITE.md](AUTO_REWRITE.md)
- 信任基准数据：[TRUST_BENCHMARKS.md](TRUST_BENCHMARKS.md) · Studio 记录：[studio/README.md](../studio/README.md)
- 接入：[INTEGRATIONS.md](INTEGRATIONS.md) · CI/IDE：[CI_AND_IDE.md](CI_AND_IDE.md) · 守卫：[AI_PR_GUARDIAN.md](AI_PR_GUARDIAN.md) · 总览：[README.md](../README.md)
