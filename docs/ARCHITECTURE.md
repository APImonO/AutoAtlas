# AutoAtlas 架构与模块边界（plan v3.0 / A4）

> 状态：2026-12-31，plan v3.0 的 A 阶段地基文档。描述**当前代码**与正在落地的证据层边界；未实现的标「目标 / 后续」。
> 目标：让「图、证据、门禁、修复」四件事的归属清楚，避免继续把逻辑堆进 `main.rs` / `studio/app.js`。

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
- **本地修复**：`prompt/fix-prompt → rewrite`（外部 agent）；不内置 LLM；Trust Guard 在 rewrite 内。
- **证据层（A3）**：把 Assessment、executedChecks、verification、findings、run.json attempts、prompt 等投影成统一 `EvidenceBundle`（`atlas evidence`），供 Studio 画布与后续自动提示词使用。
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
| **`src/evidence.rs`（A3 新增）** | Assessment/run.json → 统一 `EvidenceBundle` 投影；`atlas evidence` 核心 | 只读；缺数据 `gaps`/`recorded:false`；不伪造 before/after；确定性 |
| `src/util.rs` | hash/time/atomic write 等 | — |
| `src/audit.rs` / `src/badge.rs` | `audit` 紧凑摘要 / `badge` SVG 渲染 | 兼容契约见 tests/audit.rs / tests/badge.rs |

### 2.2 交互面（薄入口；不得成为第二套判定逻辑）

| 文件 | 职责 | 边界 |
|---|---|---|
| `src/main.rs` | clap 子命令；调用领域层；exit code | 业务逻辑尽量下沉；新增 `evidence` 子命令；旧命令兼容 |
| `src/studio.rs` | 本地 std-only HTTP server；state/compile/rewrite/file APIs；静态资源 | 不暴露公网；文件写入 baseHash/409/备份；后续增加 evidence API |
| `studio/app.js` / `index.html` / `style.css` | Studio 前端 | 当前单文件较大；A/B 逐步抽离 evidence UI 模块；不复制 Rust 判定 |
| `src/mcp.rs` | stdio MCP 10 工具 | 只读/受控写；不新增执行任意 agent 的工具 |
| `src/link.rs` | managed block 写入 AGENTS/CLAUDE/Cursor | 不动块外内容；all-or-nothing |
| `src/rewrite.rs` 的 CLI 包装 | `atlas rewrite` | 同核心 rewrite；Studio rewrite API 也调用它 |

## 3. 数据流与事实来源（single source of truth）

1. **分析**：`analyze` → `.autoatlas/project.map.json`、`dependency.graph.json`、`report.md`。
2. **评估**：`assess`/`gate`（或 `audit` 复用静态评估）→ `assessment.json`、`assessment.sarif`、`passport.md`；`executedChecks` 只在 `--run-commands` 时出现；`verification` 描述 required 证据覆盖。
3. **修复**：`prompt/fix-prompt` → `.autoatlas/prompts|tasks`；`rewrite` → `.autoatlas/runs/<id>/run.json`（attempts、changedFiles、finalVerdict、trust/budget、prompt/log 文件）；SARIF 输入快照在 `runs/<id>/inputs/`。
4. **结构**：Studio `compile` → `.autoatlas/structure-plan.json`、`structure-policy.yaml`、`structure-plans/<hash>/...`。
5. **证据投影**（A3）：`atlas evidence` 读取上述已有 artifacts → `EvidenceBundle`（可选写 `.autoatlas/evidence.json`，可重建；**旧 artifacts 仍是事实来源**）。
6. **消费**：Studio 画布/检查器读取 evidence；CI 可 `atlas evidence --json` 只读摘要；MCP 后续可加只读 evidence 工具（不在 A3 硬要求）。

**真相优先级**：磁盘 artifacts（assessment/run.json/执行记录）> 投影缓存（evidence.json）> UI 本地审阅标注。投影与 artifacts 冲突时以 artifacts 为准并记录 gap。UI 审阅（approved/rejected/needs_work）是人的输入，**不改变 gate verdict**。

## 4. 目标 core 抽象（A4，中等改造；不拆 workspace）

目标结构（实现逐步推进，不推倒重来）：

```
src/core/
  mod.rs        // 导出
  evidence.rs   // EvidenceBundle / NodeAudit / EvidenceEvent / Comparison / Gap + build functions
  audit_service.rs   // 给 CLI audit/evidence、MCP、Studio 的稳定调用（目标；先只做 evidence/audit）
  rewrite_service.rs // 给 CLI rewrite、Studio 的调用协调（目标；后续）
```

- **步骤**：先 `evidence` 模块（A3 落地），再让 CLI `evidence`/`audit` 调用同一 builder；Studio `/api/evidence` 后续调用同一 builder；MCP/rewrite 再逐步迁。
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
| 诊断（本地） | `analyze`, `assess`, `evidence`(新), `prompt`, `fix-prompt`, `baseline` | 本地 / CI 只读 | `evidence` 只读投影；不跑 agent/commands |
| 修复（本地） | `rewrite` | 本地/Studio 调用 | 外部 agent；默认隔离；Trust Guard；`--in-place` 风险 |
| 接入/工作台 | `init`, `studio`, `mcp`, `link`, `version` | 本地/IDE | link 写三个托管文件；mcp stdio；studio 本地 HTTP |

- **分层规则**：CI 只调用「验证」组；「修复」组永不进 CI workflow（自动 rewrite 也仅在本地、默认关闭、需审批）。
- **兼容策略（lead 决定）**：用户允许自由重构/弃用旧命令，但本周期先**不无故破坏旧名**；未来若改名：旧名留 alias + 一个版本的 deprecation warning，再移除；每个 alias 有测试。
- 新增 `evidence` 命令必须保持旧 226 tests 全绿。

## 6. Studio 画布与证据链（B 阶段目标；当前尚未实现）

- 现有：结构画布、编译计划、文件编辑/冲突/历史、改写对话框。
- 目标：模块节点 badge（pass/advisory/blocked/unknown/not_run）+ 节点检查器（模块 → finding → 证据事件，可折叠）；before/after 对比（新 run 采集；旧 run 缺则 `not_recorded`）；人工审阅。
- 前端边界：evidence 渲染逻辑放独立模块/命名空间（如 `studio/evidence.js` 或同文件清晰 section），不把网络/判定写进画布渲染；只消费 `atlas evidence` 同一 schema。
- 证据快照：rewrite 尝试边界采集 before/after 摘要（A/B 后续）；不伪造旧 run。

## 7. 安全与信任边界（不可越）

- CI 只确定性验证；无 LLM、无自动修；`--run-commands` 需要可信配置。
- 自动提示词/自动 rewrite：默认关闭；本地明确开启 + 审批 + 上限（attempts/time/changedFiles/SCOPE）；Trust Guard 不绕过；记录证据/日志。
- `--sarif` 输入快照；Trust Guard 检查 policy/baseline/structure-policy；不把 Trust Guard 当 OS 沙箱。
- Studio 本地 HTTP：Host/Origin/JSON/4MB；无 token 鉴权，不暴露公网。
- 未实测项 ⚠（托管 runner、真实 MCP 客户端、真实 Claude/Codex、Gemini CLI 待用户提供）。

## 8. 测试与兼容护栏

- 全量 `cargo test` 当前 **226 passed**；新 evidence/画布/自动化各自新增测试；旧测试不允许删除/弱化。
- 关键兼容测试：`tests/audit.rs`, `tests/entry_consistency.rs`, `tests/gate_truth.rs`, `tests/import_confidence.rs`, `tests/plan_version.rs`, `tests/link.rs`, `tests/file_safety.rs`, `tests/mcp_tools.rs`, Studio 回归（`studio/README.md` 记录）。
- JSON schema 变更：`#[serde(default)]` / optional；旧 artifacts 可读；新字段文档化。
- 文档漂移：`plan.md` 是当前协作路线；`docs/TRUST_BENCHMARKS.md` 是测试数字唯一来源；README 引用不另造数字。

## 9. 本轮（A4）变更范围

- 新增本文件与 `docs/EVIDENCE_CHAIN.md`（A3 产出）。
- 新增 `src/evidence.rs` + `atlas evidence` + `tests/evidence.rs`（A3）。
- 不拆 workspace；不改旧 CLI；不新增依赖。
- 后续 A4 余项：`core/audit_service`、CLI help 分组、README 入口表更新（视本轮容量）。
