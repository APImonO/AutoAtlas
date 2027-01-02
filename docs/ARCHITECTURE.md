# AutoAtlas 架构与模块边界（v0.3.0-preview）

![AutoAtlas 系统结构与数据流](assets/autoatlas-architecture.svg)

> 图：AutoAtlas 系统结构与数据流（按 `src/*.rs` / `studio/` 实际模块绘制；PNG 预览 [assets/autoatlas-architecture.png](assets/autoatlas-architecture.png)）。

> 相关：[TRUST_BENCHMARKS.md](TRUST_BENCHMARKS.md)（验证数据与复现方法）· [GAP_LIST.md](GAP_LIST.md)（已知缺口与限制）· [CI_AND_IDE.md](CI_AND_IDE.md)（CI 与 IDE 接入）· [EVIDENCE_CHAIN.md](EVIDENCE_CHAIN.md) · [AUTO_PROMPT.md](AUTO_PROMPT.md) · [CHANGE_PROOF.md](CHANGE_PROOF.md)。
> 本文描述当前代码的模块分层、数据流、事实来源与安全边界；未实现或未验证的能力在各节明确标注。

## 1. 一句话架构

```
[源码仓库]
   │  analyze (adapter / graph / policy)
   ▼
ProjectMap + DependencyGraph ──┐
                               ├─► assess / quality / gate ─► Assessment ─┐
[quality.yaml / baseline / SARIF / commands] ─────────────────────────────┤
                                                                          ├─► evidence projection ─► Studio / evidence JSON / CI
[rewrite run] ─► prompt → external agent → verify → run.json ────────────┘
```

- **确定性验证**：`analyze → assess/gate`；CI 只跑这一层（可选 `--run-commands`）。
- **本地修复**：`prompt/fix-prompt → rewrite`（外部 agent）；不内置 LLM；Trust Guard 在 rewrite 内。`review` 人审只记录；`auto-prompt → 人工 apply → auto-rewrite --approve` 在 CLI 与 Studio C 面板可用；外部 LLM 改写 prompt 未实现。
- **证据层**：把 Assessment、executedChecks、verification、findings、run.json attempts、prompt 等投影成统一 `EvidenceBundle`（`atlas evidence`），供 Studio 画布与自动提示词使用；`review` 经 evidence 合并，`evidence --run` 读 attempts 的 before/after 快照。
- **Change Proof（MVP）**：`atlas proof` 只读投影 run.json + evidence → `autoatlas.change_proof`；`atlas proof verify` 只校验结构 / 内部一致性 / `proofHash`（sha256 自校验；不是签名、不重新验证、不访问仓库）。
- **Studio / MCP / link** 是**消费面**，不各自复制一套判定逻辑。

## 2. 模块分层

### 2.1 领域/核心（纯逻辑，可被 CLI / Studio / MCP 复用）

| 文件 | 职责 | 稳定契约 |
|---|---|---|
| `src/model.rs` | `ProjectMap` / `DependencyGraph` / `Finding` / `Assessment` / `ImportConfidence` / `VerificationCoverage` | JSON schemaVersion `"0.2"`；`assessment.json` 既有顶层字段保留；新字段 `serde(default)` |
| `src/config.rs` | 读 `.autoatlas/quality.yaml`；gate modes、commands、verification.strict、`gates.unresolvedImportConfidence`、architecture policy 合并 | 缺字段的既有 YAML 可读；默认值保持兼容行为 |
| `src/adapters/*` | 7 语言 regex/tokenizer import 抽取；`mask.rs` 词法掩码给置信度 | `ImportRef.confidence` 缺省 High；注释/字符串假 import 丢弃；Medium 默认 advisory |
| `src/analyze.rs` | 扫描文件 → ProjectMap + Graph；写 `.autoatlas` artifacts；shell 占位/etc 分类 | 输出确定性（generatedAt 除外）；跳过 target/node_modules 等 |
| `src/graph.rs` | 边聚合、循环、边界等图计算 | 与 adapter 的 `ImportKind` 约定 |
| `src/assess.rs` | findings、gates、命令执行、SARIF 导入、verification coverage、verdict、passport/SARIF artifacts | **唯一** verdict 判定实现；`strict` 语义见 docs/QUALITY_GATES.md |
| `src/quality.rs` | 外部命令执行 & SARIF 解析（供 assess 调用） | 命令失败/超时 → command.* finding；SARIF 只按提供文件读 |
| `src/policy.rs` | `.autoatlas/structure-policy.yaml` load/save/apply；forbid/allow/lock | Studio ops 与 Gate 共用 |
| `src/prompt.rs` | 任务卡/修复提示词生成、artifacts | 不执行 agent |
| `src/rewrite.rs` | 隔离/in-place 闭环、Trust Guard、预算、run.json、SARIF 快照 | 只通过 `RewriteOptions` 调用；Trust Guard 不可关；缺字段的既有 run.json 可读 |
| `src/structure.rs` | StudioOp → StructurePlan（tasks/planHash/baseCommit/DAG） | planHash 材料固定；既有 plan 可读 |
| **`src/evidence.rs`** | Assessment/run.json → 统一 `EvidenceBundle` 投影；`atlas evidence` 核心 | 只读；缺数据 `gaps`/`recorded:false`；不伪造 before/after；确定性 |
| **`src/review.rs`** | 人审 store `.autoatlas/reviews.json`（approved/rejected/needs_work/unreviewed + note）；evidence 投影只合并 `review` | 只记录，不改 verdict/findings；坏 store → `reviews_unreadable` gap |
| **`src/auto_prompt.rs`** | 证据 → 确定性草稿（hash / evidenceHash）；`--write` / `--apply --expect-hash --yes` → active prompt；`auto-rewrite --approve ID:HASH` 调既有 `run_rewrite`；Studio `/api/auto/draft`、`/api/auto/rewrite` | 默认只读；无 LLM；apply/approve 需人工显式确认；stale 拒绝；always isolated、有上限；CI 不应调用 |
| **`src/proof.rs`** | `atlas proof [--run <ID>] [--json] [--out <FILE>]`：只读投影 run.json + evidence + prompt/applied/artifact hashes → `autoatlas.change_proof` v1；`atlas proof verify <FILE> [--json]` 自校验 | `proofHash = sha256(canonical-json(body without proofHash))`；`verified` 仅由 run 记录的 5 个门控字段派生（缺字段 false + reason）；缺 before/after 快照 → null + gap；**自校验非签名/非重验**；exit 0/1/2 |
| `src/util.rs` | hash/time/atomic write 等 | — |
| `src/audit.rs` / `src/badge.rs` | `audit` 紧凑摘要 / `badge` SVG 渲染 | 兼容契约见 tests/audit.rs / tests/badge.rs |

### 2.2 交互面（薄入口；不得成为第二套判定逻辑）

| 文件 | 职责 | 边界 |
|---|---|---|
| `src/main.rs` | clap 子命令；调用领域层；exit code | 业务逻辑尽量下沉；提供 `evidence` / `proof` / `auto-prompt` / `auto-rewrite` 等子命令；既有命令兼容 |
| `src/studio.rs` | 本地 std-only HTTP server；state/compile/rewrite/file APIs；静态资源 | 不暴露公网；文件写入 baseHash/409/备份；提供 `/api/evidence[?run=]`、`/api/runs`、`/api/review`、`/api/auto/draft`、`/api/auto/rewrite` |
| `studio/app.js` / `index.html` / `style.css` | Studio 前端 | 单文件较大（未按模块拆出）；含证据画布 / run 对比 / 人审与 C `#auto-section`（只读预览/保存/apply/批准运行）；不复制 Rust 判定 |
| `src/mcp.rs` | stdio MCP 10 工具 | 只读/受控写；没有执行任意 agent 的工具 |
| `src/link.rs` | managed block 写入 AGENTS/CLAUDE/Cursor | 不动块外内容；all-or-nothing |
| `src/rewrite.rs` 的 CLI 包装 | `atlas rewrite` | 同核心 rewrite；Studio rewrite API 也调用它 |

## 3. 数据流与事实来源（single source of truth）

1. **分析**：`analyze` → `.autoatlas/project.map.json`、`dependency.graph.json`、`report.md`。
2. **评估**：`assess`/`gate`（或 `audit` 复用静态评估）→ `assessment.json`、`assessment.sarif`、`passport.md`；`executedChecks` 只在 `--run-commands` 时出现；`verification` 描述 required 证据覆盖。
3. **修复**：`prompt/fix-prompt` → `.autoatlas/prompts|tasks`；`rewrite` → `.autoatlas/runs/<id>/run.json`（attempts、changedFiles、finalVerdict、trust/budget、prompt/log 文件）；SARIF 输入快照在 `runs/<id>/inputs/`。
4. **结构**：Studio `compile` → `.autoatlas/structure-plan.json`、`structure-policy.yaml`、`structure-plans/<hash>/...`。
5. **证据投影**：`atlas evidence` 读取上述已有 artifacts → `EvidenceBundle`（可选写 `.autoatlas/evidence.json`，可重建；**磁盘 artifacts 仍是事实来源**）。
6. **Change Proof**：`atlas proof [--run <ID>]` 读 run.json + evidence（及 prompt/applied 记录、artifact sha256）→ `autoatlas.change_proof`（`--out` 是唯一写操作）；`atlas proof verify <FILE>` 只读该文件做结构/内部一致性/`proofHash` 自校验（不访问仓库、不重验）。
7. **消费**：Studio 画布/检查器读取 evidence（含 C `#auto-section` 的只读草稿预览/运行）；CI 可 `atlas evidence --json` 只读摘要；MCP 提供 10 个只读/受控工具（无 evidence / proof 专用工具）。

**真相优先级**：磁盘 artifacts（assessment/run.json/执行记录）> 投影缓存（evidence.json）> UI 本地审阅标注。投影与 artifacts 冲突时以 artifacts 为准并记录 gap。UI 审阅（approved/rejected/needs_work）是人的输入，**不改变 gate verdict**。

## 4. 调用边界

- 代码不做 workspace 拆分；没有 `src/core/` 目录；领域模块位于 `src/` 顶层（`evidence.rs`、`review.rs`、`auto_prompt.rs`、`proof.rs` 等）。
- `evidence::build_evidence` 是统一投影入口，被 `atlas evidence`、`atlas auto-prompt`、`atlas proof`、Studio `GET /api/evidence` 与人审投影共用（`src/main.rs`、`src/auto_prompt.rs`、`src/proof.rs`、`src/studio.rs`、`src/review.rs` 调用同一函数）。
- **原则**：领域层不包含 HTTP/CLI 解析；不复制 `assess` / `rewrite` 的判定；只做协调/投影。
- **兼容**：既有模块公开 API 不删除；CLI 输出/退出码保持；JSON 新字段 additive + `serde(default)`。
- **反模式（禁止）**：
  - Studio 前端自行从 assessment 里重算 blocking/verdict；
  - MCP 再实现一套 findings 规则；
  - evidence 把缺失数据补成 pass / 伪造 before。

## 5. CLI 表面（兼容优先）

| 组 | 命令 | 谁用 | 说明 |
|---|---|---|---|
| 验证（CI 首选） | `audit`, `gate`, `badge` | CI / 本地 | audit 快照；gate exit 0/1/2；badge 只渲染（0/2） |
| 诊断（本地） | `analyze`, `assess`, `evidence`, `prompt`, `fix-prompt`, `baseline` | 本地 / CI 只读 | `evidence` 只读投影；不跑 agent/commands |
| 证明（本地 / 离线） | `proof [--run <ID>] [--json] [--out <FILE>]`, `proof verify <FILE> [--json]` | 本地 / 离线审阅 | 只读投影 run.json + evidence → `autoatlas.change_proof`；`verify` 只做结构/内部一致性/sha256 自校验（非签名、非重验）；exit 0/1/2 |
| 修复（本地） | `rewrite`, `auto-prompt`, `auto-rewrite --approve`（后两者 CLI + Studio C 面板） | 本地/Studio 调用 | 外部 agent；默认隔离；Trust Guard；`--in-place` 风险（`auto-rewrite` 无 in-place）；自动路径需人工显式批准与 hash 校验；外部 LLM 改写 prompt 未实现 |
| 接入/工作台 | `init`, `studio`, `mcp`, `link`, `version` | 本地/IDE | link 写三个托管文件；mcp stdio；studio 本地 HTTP |

- **分层规则**：CI 只调用「验证」组；「修复」组永不进 CI workflow（自动 rewrite 也仅在本地、默认关闭、需审批）。
- **兼容策略**：不无故破坏既有命令名；若改名，旧名保留 alias + 一个版本的 deprecation warning 再移除；每个 alias 有测试。
- 测试基线（数字唯一来源：[TRUST_BENCHMARKS.md](TRUST_BENCHMARKS.md)）：Windows 本地 `cargo test` **291 passed / 0 failed**（27 个 `test result` 行）；GitHub-hosted `ubuntu-latest` 的 `build-test` **290 passed / 0 failed**（27 行）；`windows-smoke`（`windows-latest`）**291 passed / 0 failed**。

## 6. Studio 画布与证据链

- 结构画布、编译计划、文件编辑/冲突/历史、改写对话框。
- **证据画布**：模块节点 badge（blocked/advisory/pass/unknown/not_run + finding 数）+ 检查器（模块 → finding → 证据事件，可折叠）+ gaps/错误重试；`GET /api/runs` run 选择器与 before/after 对比（新 run 记录真实快照；无记录时 not recorded / `attempt_sequence` 回退）；`POST /api/review` + `.autoatlas/reviews.json` 人审（只记录、不改 verdict）。
- **C 面板 `#auto-section`**：在证据加载后自动只读预览 `POST /api/auto/draft {write:false}`；显式保存草稿 → 显式 apply → 显式勾选批准 + agent 命令/上限 → `POST /api/auto/rewrite {approve:id:hash,…}`；默认不执行；无 LLM。
- **前端边界**：证据渲染逻辑（含 C 面板 `#auto-section`）以 `studio/app.js` + `style.css` 内的命名空间/分区实现，未拆成独立模块；只消费后端同一 schema。
- **证据快照**：rewrite 在 `attempts[].before/after` 采集真实 EvidenceSnapshot（摘要，无 patch/diff）；无快照的 run 不伪造。实测记录与限制见 [studio/README.md](../studio/README.md) 与 [GAP_LIST.md](GAP_LIST.md)。

## 7. 安全与信任边界

- CI 只确定性验证；无 LLM、无自动修；`--run-commands` 需要可信配置。
- 自动提示词/自动 rewrite：默认关闭；本地明确开启 + 审批 + 上限（attempts/time/changedFiles/SCOPE）；Trust Guard 不绕过；记录证据/日志。CLI 与 Studio C 面板共用同一后端约束；Studio 加载/刷新只自动发只读预览，保存/apply/勾选批准/运行均需显式操作；外部 LLM 改写 prompt 未实现。
- `--sarif` 输入快照；Trust Guard 检查 policy/baseline/structure-policy；不把 Trust Guard 当 OS 沙箱。
- Change Proof：`atlas proof` 只读；`atlas proof verify` 只做文件结构/内部一致性/proofHash 自校验（sha256 无密钥；**非签名、非来源证明、非重新验证、不访问仓库**）；`verified=true` 只是对 run 记录的 5 个门控字段的重述，不代表证据完整或代码正确；不改 verdict、不修改 artifacts。
- Studio 本地 HTTP：Host/Origin/JSON/4MB；无 token 鉴权，不暴露公网。
- 未实测项 ⚠：真实 MCP 客户端、真实外部 coding-agent CLI（Claude Code / Codex / Gemini CLI）、`action.yml` 消费方与 AI-PR Guardian 真实 PR（见 [CI_AND_IDE.md](CI_AND_IDE.md)）。

## 8. 测试与兼容护栏

- 测试基线：Windows 本地 `cargo test` **291 passed / 0 failed**；GitHub-hosted `ubuntu-latest` 的 `build-test` **290 passed / 0 failed**（27 个 `test result` 行；Linux 上 1 个 `#[cfg(windows)]` badge 测试不编译）；`windows-smoke`（`windows-latest`）**291 passed / 0 failed**。数据、构成与复现方式见 [TRUST_BENCHMARKS.md](TRUST_BENCHMARKS.md)。
- 关键兼容测试：`tests/audit.rs`、`tests/entry_consistency.rs`、`tests/gate_truth.rs`、`tests/import_confidence.rs`、`tests/plan_version.rs`、`tests/link.rs`、`tests/file_safety.rs`、`tests/mcp_tools.rs`、`tests/proof.rs`；Studio 回归见 `studio/README.md`。
- JSON schema 变更：`#[serde(default)]` / optional；既有 artifacts 可读；新字段文档化。
- 文档漂移：测试数字以 [TRUST_BENCHMARKS.md](TRUST_BENCHMARKS.md) 为唯一来源；README 与其它文档引用本页，不另造数字。
- 既有测试不允许删除/弱化；新增能力要有自己的测试。
