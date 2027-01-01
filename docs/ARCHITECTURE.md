# AutoAtlas 架构与模块边界（plan v3.0 / v0.3.0-preview）

![AutoAtlas 系统结构与数据流](assets/autoatlas-architecture.svg)

> 图：AutoAtlas 系统结构与数据流（按 `src/*.rs` / `studio/` 实际模块绘制；PNG 预览 [assets/autoatlas-architecture.png](assets/autoatlas-architecture.png)）。

> 状态：2026-12-31 初稿，2027-01-01 按 main `70374d3` + C Studio UI / Change Proof 提交小改。**A3 证据层、B1–B4 Studio 证据画布/人审、C1/C2/C4（CLI + Studio C 面板）、Change Proof MVP 已落地**；`src/review.rs`、`src/auto_prompt.rs`、`src/proof.rs` 已落地；**C3（外部 LLM 改 prompt）、B5、托管 CI 未做**；`src/core/`（`audit_service` 等）仍未拆。未实现的标「目标 / 后续」。
> 目标：让「图、证据、门禁、修复」四件事的归属清楚，避免继续把逻辑堆进 `main.rs` / `studio/app.js`。
> 当前状态速览、实测数字与诚实限制：[RESULTS_SUMMARY.md](RESULTS_SUMMARY.md)。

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
- **本地修复**：`prompt/fix-prompt → rewrite`（外部 agent）；不内置 LLM；Trust Guard 在 rewrite 内。已加 `review` 人审（只记录）与 `auto-prompt → 人工 apply → auto-rewrite --approve`（C1/C2/C4，CLI + Studio C 面板）；C3 外部 LLM 未做。
- **证据层（A3 已落地）**：把 Assessment、executedChecks、verification、findings、run.json attempts、prompt 等投影成统一 `EvidenceBundle`（`atlas evidence`），供 Studio 画布与自动提示词使用；`review` 经 evidence 合并，`evidence --run` 读 attempts 的 before/after 快照。
- **Change Proof（MVP 已落地）**：`atlas proof` 只读投影 run.json + evidence → `autoatlas.change_proof`；`atlas proof verify` 只校验结构 / 内部一致性 / `proofHash`（sha256 自校验；不是签名、不重新验证、不访问仓库）。
- **Studio / MCP / link** 是**消费面**，不各自复制一套判定逻辑。

## 2. 模块分层（当前代码）

### 2.1 领域/核心（纯逻辑，可被 CLI / Studio / MCP 复用）

| 文件 | 职责 | 稳定契约 |
|---|---|---|
| `src/model.rs` | `ProjectMap` / `DependencyGraph` / `Finding` / `Assessment` / `ImportConfidence` / `VerificationCoverage` | JSON schemaVersion `"0.2"`；`assessment.json` 既有顶层字段保留；新增字段 `serde(default)` |
| `src/config.rs` | 读 `.autoatlas/quality.yaml`；gate modes、commands、verification.strict、`gates.unresolvedImportConfidence`、architecture policy 合并 | 旧 YAML 缺字段可读；默认值保持旧行为 |
| `src/adapters/*` | 7 语言 regex/tokenizer import 抽取；`mask.rs` 词法掩码给置信度 | `ImportRef.confidence` 缺省 High；注释/字符串假 import 丢弃；Medium 默认 advisory |
| `src/analyze.rs` | 扫描文件 → ProjectMap + Graph；写 `.autoatlas` artifacts；shell 占位/etc 分类 | 输出确定性（generatedAt 除外）；跳过 target/node_modules 等 |
| `src/graph.rs` | 边聚合、循环、边界等图计算 | 与 adapter 的 `ImportKind` 约定 |
| `src/assess.rs` | findings、gates、命令执行、SARIF 导入、verification coverage、verdict、passport/SARIF artifacts | **唯一** verdict 判定实现；`strict` 语义见 docs/QUALITY_GATES.md |
| `src/quality.rs` | 外部命令执行 & SARIF 解析（供 assess 调用） | 命令失败/超时 → command.* finding；SARIF 只按提供文件读 |
| `src/policy.rs` | `.autoatlas/structure-policy.yaml` load/save/apply；forbid/allow/lock | Studio ops 与 Gate 共用 |
| `src/prompt.rs` | 任务卡/修复提示词生成、artifacts | 不执行 agent |
| `src/rewrite.rs` | 隔离/in-place 闭环、Trust Guard、预算、run.json、SARIF 快照 | 只通过 `RewriteOptions` 调用；Trust Guard 不可关；旧 run.json 可读 |
| `src/structure.rs` | StudioOp → StructurePlan（tasks/planHash/baseCommit/DAG） | planHash 材料固定；旧 plan 可读 |
| **`src/evidence.rs`（A3 已落地）** | Assessment/run.json → 统一 `EvidenceBundle` 投影；`atlas evidence` 核心 | 只读；缺数据 `gaps`/`recorded:false`；不伪造 before/after；确定性 |
| **`src/review.rs`（B4 已落地）** | 人审 store `.autoatlas/reviews.json`（approved/rejected/needs_work/unreviewed + note）；evidence 投影只合并 `review` | 只记录，不改 verdict/findings；坏 store → `reviews_unreadable` gap |
| **`src/auto_prompt.rs`（C1/C2/C4 已落地，CLI + Studio）** | 证据 → 确定性草稿（hash / evidenceHash）；`--write` / `--apply --expect-hash --yes` → active prompt；`auto-rewrite --approve ID:HASH` 调既有 `run_rewrite`；Studio `/api/auto/draft`、`/api/auto/rewrite` | 默认只读；无 LLM；apply/approve 需人工显式确认；stale 拒绝；always isolated、有上限；CI 不应调用 |
| **`src/proof.rs`（Change Proof MVP 已落地）** | `atlas proof [--run <ID>] [--json] [--out <FILE>]`：只读投影 run.json + evidence + prompt/applied/artifact hashes → `autoatlas.change_proof` v1；`atlas proof verify <FILE> [--json]` 自校验 | `proofHash = sha256(canonical-json(body without proofHash))`；`verified` 仅由 run 记录的 5 个门控字段派生（缺字段 false + reason）；旧 run 缺快照 → null + gap；**自校验非签名/非重验**；exit 0/1/2 |
| `src/util.rs` | hash/time/atomic write 等 | — |
| `src/audit.rs` / `src/badge.rs` | `audit` 紧凑摘要 / `badge` SVG 渲染 | 兼容契约见 tests/audit.rs / tests/badge.rs |

### 2.2 交互面（薄入口；不得成为第二套判定逻辑）

| 文件 | 职责 | 边界 |
|---|---|---|
| `src/main.rs` | clap 子命令；调用领域层；exit code | 业务逻辑尽量下沉；已含 `evidence` / `proof` / `auto-prompt` / `auto-rewrite` 等子命令；旧命令兼容 |
| `src/studio.rs` | 本地 std-only HTTP server；state/compile/rewrite/file APIs；静态资源 | 不暴露公网；文件写入 baseHash/409/备份；已增 `/api/evidence[?run=]`、`/api/runs`、`/api/review`、`/api/auto/draft`、`/api/auto/rewrite` |
| `studio/app.js` / `index.html` / `style.css` | Studio 前端 | 仍单文件较大（B5 抽离未做）；B1–B4 证据画布/run 对比/人审 + C `#auto-section`（只读预览/保存/apply/批准运行）已落地；不复制 Rust 判定 |
| `src/mcp.rs` | stdio MCP 10 工具 | 只读/受控写；不新增执行任意 agent 的工具 |
| `src/link.rs` | managed block 写入 AGENTS/CLAUDE/Cursor | 不动块外内容；all-or-nothing |
| `src/rewrite.rs` 的 CLI 包装 | `atlas rewrite` | 同核心 rewrite；Studio rewrite API 也调用它 |

## 3. 数据流与事实来源（single source of truth）

1. **分析**：`analyze` → `.autoatlas/project.map.json`、`dependency.graph.json`、`report.md`。
2. **评估**：`assess`/`gate`（或 `audit` 复用静态评估）→ `assessment.json`、`assessment.sarif`、`passport.md`；`executedChecks` 只在 `--run-commands` 时出现；`verification` 描述 required 证据覆盖。
3. **修复**：`prompt/fix-prompt` → `.autoatlas/prompts|tasks`；`rewrite` → `.autoatlas/runs/<id>/run.json`（attempts、changedFiles、finalVerdict、trust/budget、prompt/log 文件）；SARIF 输入快照在 `runs/<id>/inputs/`。
4. **结构**：Studio `compile` → `.autoatlas/structure-plan.json`、`structure-policy.yaml`、`structure-plans/<hash>/...`。
5. **证据投影**（A3）：`atlas evidence` 读取上述已有 artifacts → `EvidenceBundle`（可选写 `.autoatlas/evidence.json`，可重建；**旧 artifacts 仍是事实来源**）。
6. **Change Proof**（MVP）：`atlas proof [--run <ID>]` 读 run.json + evidence（及 prompt/applied 记录、artifact sha256）→ `autoatlas.change_proof`（`--out` 是唯一写操作）；`atlas proof verify <FILE>` 只读该文件做结构/内部一致性/`proofHash` 自校验（不访问仓库、不重验）。
7. **消费**：Studio 画布/检查器读取 evidence（含 C `#auto-section` 的只读草稿预览/运行）；CI 可 `atlas evidence --json` 只读摘要；MCP 后续可加只读 evidence 工具（不在 A3 硬要求）。

**真相优先级**：磁盘 artifacts（assessment/run.json/执行记录）> 投影缓存（evidence.json）> UI 本地审阅标注。投影与 artifacts 冲突时以 artifacts 为准并记录 gap。UI 审阅（approved/rejected/needs_work）是人的输入，**不改变 gate verdict**。

## 4. 目标 core 抽象（A4 目标；**尚未落地**；不拆 workspace）

> 当前状态：`src/core/` 目录尚不存在。`src/evidence.rs`、`src/review.rs`、`src/auto_prompt.rs` 已作为顶层模块落地；`audit_service` / `rewrite_service` 的抽取仍是后续目标。

目标结构（实现逐步推进，不推倒重来）：

```
src/core/
  mod.rs        // 导出
  evidence.rs   // EvidenceBundle / NodeAudit / EvidenceEvent / Comparison / Gap + build functions
  audit_service.rs   // 给 CLI audit/evidence、MCP、Studio 的稳定调用（目标；先只做 evidence/audit）
  rewrite_service.rs // 给 CLI rewrite、Studio 的调用协调（目标；后续）
```

- **步骤**：`evidence` 模块（A3）已落地；CLI `evidence`/`audit`、Studio `/api/evidence` 与 `auto-prompt` 现都调用同一 `build_evidence` builder；`audit_service` / `rewrite_service` 的正式抽取、MCP/rewrite 迁移仍为后续。
- **原则**：core 不包含 HTTP/CLI 解析；不复制 assess/rewrite 判定；只是协调/投影。
- **兼容**：旧模块公开 API 不删除；CLI 输出/退出码不改；新 JSON 字段 additive + serde default。
- **反模式（禁止）**：
  - Studio 前端自行从 assessment 里重算 blocking/verdict；
  - MCP 再实现一套 findings 规则；
  - evidence 把缺失数据补成 pass/伪造 before。
- **何时拆 workspace crates**：等 core 边界稳定、至少 2 个消费面（CLI + Studio）都只经 core 调用后，再评估；本 4 周不拆（用户选「中等」）。

## 5. CLI 表面（A4 文档；兼容优先）

| 组 | 命令 | 谁用 | 说明 |
|---|---|---|---|
| 验证（CI 首选） | `audit`, `gate`, `badge` | CI / 本地 | audit 快照；gate exit 0/1/2；badge 只渲染（0/2） |
| 诊断（本地） | `analyze`, `assess`, `evidence`, `prompt`, `fix-prompt`, `baseline` | 本地 / CI 只读 | `evidence` 只读投影；不跑 agent/commands |
| 证明（本地 / 离线） | `proof [--run <ID>] [--json] [--out <FILE>]`, `proof verify <FILE> [--json]` | 本地 / 离线审阅 | 只读投影 run.json + evidence → `autoatlas.change_proof`；`verify` 只做结构/内部一致性/sha256 自校验（非签名、非重验）；exit 0/1/2 |
| 修复（本地） | `rewrite`, `auto-prompt`, `auto-rewrite --approve`（后两者 CLI + Studio C 面板） | 本地/Studio 调用 | 外部 agent；默认隔离；Trust Guard；`--in-place` 风险（`auto-rewrite` 无 in-place）；自动路径需人工显式批准与 hash 校验；C3 未做 |
| 接入/工作台 | `init`, `studio`, `mcp`, `link`, `version` | 本地/IDE | link 写三个托管文件；mcp stdio；studio 本地 HTTP |

- **分层规则**：CI 只调用「验证」组；「修复」组永不进 CI workflow（自动 rewrite 也仅在本地、默认关闭、需审批）。
- **兼容策略（lead 决定）**：用户允许自由重构/弃用旧命令，但本周期先**不无故破坏旧名**；未来若改名：旧名留 alias + 一个版本的 deprecation warning，再移除；每个 alias 有测试。
- 新增 `evidence` / `auto-prompt` / `auto-rewrite` / `proof` / `proof verify` 等命令必须保持全量测试全绿（当前 **281 passed / 0 failed**，27 个 `test result` 行，见 §8）。

## 6. Studio 画布与证据链（B1–B4 + C UI 已落地；B5 抽离未做）

- 已有：结构画布、编译计划、文件编辑/冲突/历史、改写对话框。
- 已落地（B1–B4）：模块节点 badge（blocked/advisory/pass/unknown/not_run + finding 数）+ 检查器（模块 → finding → 证据事件，可折叠）+ gaps/错误重试；`GET /api/runs` run 选择器与真实 before/after 对比（新 run 采集；旧 run 缺则 not recorded / `attempt_sequence` 回退）；`POST /api/review` + `.autoatlas/reviews.json` 人审（只记录、不改 verdict）。
- C UI（task-41 已落地）：`#auto-section` 在证据加载后自动只读预览 `POST /api/auto/draft {write:false}`；显式保存草稿 → 显式 apply → 显式勾选批准 + agent 命令/上限 → `POST /api/auto/rewrite {approve:id:hash,…}`；默认不执行；无 LLM；真实 E2E auto-flow 22/22、demo 探针 4/4、stub 38/38；截图 33/34。
- 前端边界：证据渲染逻辑（含 C 面板 `#auto-section`）以 `studio/app.js` + `style.css` 内的命名空间/分区实现，**尚未抽成独立模块（B5 未做）**；只消费后端同一 schema。
- 证据快照：rewrite 新 run 在 `attempts[].before/after` 采集真实 EvidenceSnapshot（摘要，无 patch/diff）；旧 run 不伪造。真实 E2E 数字与限制见 [RESULTS_SUMMARY.md](RESULTS_SUMMARY.md) §3.3。

## 7. 安全与信任边界（不可越）

- CI 只确定性验证；无 LLM、无自动修；`--run-commands` 需要可信配置。
- 自动提示词/自动 rewrite：默认关闭；本地明确开启 + 审批 + 上限（attempts/time/changedFiles/SCOPE）；Trust Guard 不绕过；记录证据/日志。（C1/C2/C4 已落地：CLI + Studio C 面板，见 `docs/AUTO_PROMPT.md`、`studio/README.md`；Studio 加载/刷新只自动发只读预览，保存/apply/勾选批准/运行均需显式操作；C3 LLM 未做。）
- `--sarif` 输入快照；Trust Guard 检查 policy/baseline/structure-policy；不把 Trust Guard 当 OS 沙箱。
- Change Proof：`atlas proof` 只读；`atlas proof verify` 只做文件结构/内部一致性/proofHash 自校验（sha256 无密钥；**非签名、非来源证明、非重新验证、不访问仓库**）；`verified=true` 只是对 run 记录的 5 个门控字段的重述，不代表证据完整或代码正确；不改 verdict、不修改 artifacts。
- Studio 本地 HTTP：Host/Origin/JSON/4MB；无 token 鉴权，不暴露公网。
- 未实测项 ⚠（托管 runner、真实 MCP 客户端、真实 Claude/Codex、Gemini CLI 待用户提供）。

## 8. 测试与兼容护栏

- 全量 `cargo test` 当前 **281 passed / 0 failed**（27 个 `test result` 行；2027-01-01 上午本机复跑；新增 `tests/proof.rs` 13、`tests/studio_evidence.rs` 6）；新 evidence/画布/自动化/Change Proof 各自新增测试；旧测试不允许删除/弱化。
- 关键兼容测试：`tests/audit.rs`, `tests/entry_consistency.rs`, `tests/gate_truth.rs`, `tests/import_confidence.rs`, `tests/plan_version.rs`, `tests/link.rs`, `tests/file_safety.rs`, `tests/mcp_tools.rs`, Studio 回归（`studio/README.md` 记录）。
- JSON schema 变更：`#[serde(default)]` / optional；旧 artifacts 可读；新字段文档化。
- 文档漂移：`plan.md` 是当前协作路线；`docs/TRUST_BENCHMARKS.md` 是测试数字唯一来源；README 引用不另造数字。

## 9. A4 当时变更范围（历史记录）

- 新增本文件与 `docs/EVIDENCE_CHAIN.md`（A3 产出）。
- 新增 `src/evidence.rs` + `atlas evidence` + `tests/evidence.rs`（A3）。
- 不拆 workspace；不改旧 CLI；不新增依赖。
- 后续 A4 余项：`core/audit_service`、CLI help 分组、README 入口表更新（视本轮容量）。

> 后续更新（2027-01-01 上午，main `70374d3` + C Studio UI / Change Proof 提交）：A3 已推进到 B1–B4、C1/C2/C4（CLI + Studio C 面板）与 Change Proof MVP（`src/review.rs`、`src/auto_prompt.rs`、`src/proof.rs`）；`src/core/` 抽取、C3、B5、托管 CI 仍未做。完整状态见 [RESULTS_SUMMARY.md](RESULTS_SUMMARY.md)。
