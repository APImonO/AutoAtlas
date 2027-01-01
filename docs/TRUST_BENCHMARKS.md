# AutoAtlas 信任基准数据（v0.3.0-preview，本地实测）

> 这是**本地可复现的测试/手测证据清单**，不是第三方 benchmark，不是客户案例。每次发布只引用实际跑过的结果；未实测项明确标 ⚠。
> 复现环境：Windows x64 / Rust 1.101 GNU / Git 2.56；源码为 2026-12-31 工作树，已发布到 <https://github.com/APImonO/AutoAtlas>（tag `v0.3.0-preview`），但本轮 T1-1 之后的源码仍是未提交流水（以本次构建快照为准）。Release 产物与哈希见 [AutoAtlas-releases](https://github.com/APImonO/AutoAtlas-releases)。

## 1. 测试规模（本地）

| 套件 | 数量 | 覆盖重点 |
|---|---:|---|
| 全量 `cargo test` | **281 passed / 0 failed** | 27 个 result 行（lib + 集成 + doc-tests）；见下 |
| `tests/import_confidence.rs` + `src/adapters/mask.rs` 单测 | 17 + 28 | T1-1：注释/字符串假 import、High/Medium 置信度、warn/block/off、旧 JSON 兼容、每语言真 import 反向测试 |
| `tests/evidence.rs` + evidence lib 单测 | 14 + 5 | A3+B3：EvidenceBundle root→module→finding、gaps、unknowns、--run attempts/comparisons、真实 before/after snapshot、旧 run 回退、--out/--json、坏 artifacts exit2 |
| `tests/review.rs` (+ review lib 1) | 3 (+1) | B4：reviews.json 持久化/校验、evidence review 合并、不改 verdict、坏 store → reviews_unreadable gap、HTTP /api/review |
| `tests/auto_prompt.rs` | 11 | C1/C2/C4：evidence→确定性草稿/默认只读；write/apply hash/yes/stale；auto-rewrite 审批 hash/active 一致性；fake agent 真跑；旧 rewrite 不变 |
| `tests/proof.rs` | 13 | Change Proof MVP：`atlas proof` 只读生成/确定性 proofHash/旧 run gaps；`atlas proof verify` 自校验/篡改 exit1/不可读 exit2；真实 fake-agent run；自校验非签名 |
| `tests/rewrite.rs` | 29 | Auto Rewrite：隔离/in-place/重试/预算/Trust Guard/SARIF 快照等；B3 before/after EvidenceSnapshot 采集（新 run；旧 run 兼容） |
| `tests/gate_truth.rs` | 10 | strict 真值表、evidence coverage、entry parity 兼容 |
| `tests/entry_consistency.rs` | 10 | CLI/MCP/Studio/rewrite 的 runCommands/SARIF 一致性 |
| `tests/quality.rs` + `tests/policy.rs` | 13 + 15 | 静态规则、命令 gates、SARIF、structure policy |
| `tests/studio.rs` + `studio_file.rs` + `file_safety.rs` + `studio_evidence.rs` | 5 + 4 + 7 + 6 | Studio state/compile/file hash/409/备份/history/restore；B1 `/api/evidence` 只读投影与 400 错误 |
| `tests/plan_version.rs` | 5 | planHash/baseCommit/归档/index/失败 |
| `tests/link.rs` | 19 | `atlas link` managed block/编码/幂等/--check |
| `tests/audit.rs` + `tests/badge.rs` + lib（audit/badge） | 10 + 14 + 8 | `audit` 摘要/退出码/兼容；`badge` 颜色/determinism/XML/from-json |
| `tests/mcp_tools.rs` | 5 | raw stdio 10 工具、compile_structure/policy/plans/runs |
| `tests/tsconfig_alias.rs` / `adapters_extra.rs` / 其它 | 7 / 7 / … | TS paths/baseUrl；Go/Rust/C# fixtures；loops/structure/pipeline |

**构成**：`cargo test` 全量 281（lib 46 + 各集成测试；T1-1 新增 45 = mask 单测 28 + `tests/import_confidence.rs` 17；A3 evidence 新增 17 = 12 集成 + 5 单测；B 阶段新增 13 = `tests/studio_evidence.rs` 5 + rewrite before/after 2 + evidence snapshot 2 + B4 review 3 + review lib 1；C 阶段新增 11 = `tests/auto_prompt.rs`；C UI 后端 +1 = `studio_evidence`（共 6）；Change Proof +13 = `tests/proof.rs`）。该数字是本地测试数，不代表覆盖了真实仓库的所有边角，也不代表第三方安全审计。

## 2. 可复现的手测（lead 实跑）

### `atlas audit`
```powershell
.\target\release\atlas.exe audit examples/polyglot-demo
# AutoAtlas Audit — polyglot-demo / Verdict: BLOCKED / blocking: 8 advisory: 1 cycles: 4 boundary: 4 unresolved: 0 languages: 4
# exit 1
```
- clean 临时仓库（单 JS 文件）：`--json` → `verdict:"PASS", blocking:0, advisory:0, cycles:0, boundaryViolations:0, unresolvedImports:0, languages:1`，exit 0。
- 与旧 `gate` 退出码/JSON 字段/文本 headline 的兼容护栏由 `tests/audit.rs` 断言（旧 `assess --json` 原 16 字段、经典 6 gates、`assess` BLOCKED 仍 exit 0 等）。

### `atlas badge`
- `atlas badge examples/polyglot-demo --out <temp>` 两次独立运行：**1405 bytes**、SHA-256 `f8566a3c87bbdd1ef2814b83387c22f0ce947d07d68b5087680d5c5ecf590639`（同一 demo 输入）；SVG `role=img`、包含 verdict 颜色与 blocking 数；`XML` 解析通过。
- `--from-json` 支持 audit JSON / `assessment.json` / 最小 `{verdict,blocking}`、stdin、UTF-8(可BOM) / UTF-16LE/BE BOM；与直接评估得到的 SVG 字节相同（PCS 5.1 重定向 UTF-16 实测）。
- badge 是渲染器：成功生成即 exit 0（即使 BLOCKED）；错误 exit 2。

### strict gate 真值（lead 手测 + tests/gate_truth.rs）
| 场景（strict=true，required `unit` = `node -e "process.exit(0)"`） | verdict | exit |
|---|---|---:|
| 不带 `--run-commands`，静态干净 | UNKNOWN（`evidenceComplete=false`, missing=`unit`） | 1 |
| 带 `--run-commands` | PASS | 0 |
| 带 `--run-commands` + 一份 error SARIF | BLOCKED（`blocking=1`, `sarif.DemoLint.X1`） | 1 |
| required 命令 fail/timeout | BLOCKED，executedRequired 含 id | 1 |
| 仅 optional 命令 / 无 commands | UNKNOWN | 1 |
| 默认 strict=false 旧行为 | 与旧版一致（兼容） | — |

> 限制：只有 commands 的 required 项算 evidence；`true` 命令也会满足 evidence；dimensions 五态等未做。

### Auto Rewrite / Trust Guard（tests/rewrite.rs + entry_consistency.rs）
- 真实 release 的 Studio `/api/rewrite` E2E 38/38（早期）与文件保存/冲突 E2E 33/33、查找替换 60/60（见 `studio/README.md`）。
- 反例/护栏（测试覆盖，均在本地 Node 假 agent 下）：
  - agent 改 `.autoatlas/quality.yaml`（关掉 gate）→ `status=violation`、`policyViolations` 记录、exit 1；即使 final verdict 计算为 PASS，也不接受为 passed。
  - agent 越出 SCOPE / 超改动文件数 / 超总时长 → `violation` 或 `budget_exceeded`，不接受。
  - agent 改原始 `--sarif` 文件或 `runs/<id>/inputs/*.sarif` → 重验仍用启动前内存快照的原始字节，attempt 仍 BLOCKED；持续篡改则 fail-closed error；缺失/坏 SARIF 在 run dir/agent 之前 exit 2。
  - `--in-place` 失败/违规 → 回滚；已成功保留。
- **⚠ 未验证**：真实 Claude Code / Codex 等 agent、真实 LLM、成本/token、强沙箱、真实 git PR。

### 文件保存可靠性（tests/file_safety.rs + Studio E2E）
- GET 带 64 hex hash；stale baseHash → 409 `conflict` + `currentContent/currentHash`，磁盘不变不备份；正确 baseHash → 保存 + 写前备份；同内容 no-op；每文件最多 20 备份；history newest-first；restore 可逆（当前版本先备份）。
- Studio E2E 33/33（真实 release + 临时副本）：真实 409 三分支、覆盖、备份内容、历史恢复、dirty confirm；旧回归重跑。

### 计划版本化（tests/plan_version.rs）
- 同 ops + 同分析 + 同 baseCommit → 同 planHash；不含时间/prompt/绝对路径；不同 ops 或新 commit → 新 hash 并保留旧归档；同 hash 重复编译不重复追加 index；无 git 时 baseCommit 省略。

### 入口一致性（tests/entry_consistency.rs）
- `fix-prompt --run-commands/--sarif`；MCP 三工具 `runCommands/sarifFiles`；Studio `/api/state?runCommands=1&sarif=…`；`/api/rewrite` sarifFiles；`rewrite --sarif` 快照；默认静态兼容。

### MCP（tests/mcp_tools.rs，raw stdio）
- 10 工具（旧 6 + 新 4）；compile_structure 写 policy/prompts/plan archive；list plans/runs 排序/limit/空；旧 gate 仍可调用。**⚠ 未在真实 Claude Code / Cursor 等 MCP 客户端实测**；无 auth。

### 发布包（本 release 再次核对）
- 解包后哈希与源 release 构建一致；解包后的 `atlas.exe --version` → `atlas 0.3.0`；`atlas audit` 可运行。
- `scripts/verify-release.ps1 -Release v0.3.0` → ALL OK（zip + manifest）。实际 zip SHA-256 见仓库 `SHA256SUMS.txt` / `manifest.json`。
- 桌面 release exe 实跑窗口/健康/首页/退出（22:40 构建验证）；无安装器、无单实例、无签名。

## 3. 不能从这些数字推出的结论

- 不能推出“在任意真实仓库零误报/零漏报”；import 级分析不等于完整语义/LSP；7 语言之外未覆盖。
- 不能推出“对真实 LLM agent 有效”；只测了确定性假 agent。
- 不能推出“GitHub Actions 工作流可直接运行成功”在**所有** runner/消费仓库成立：本仓库 CI 已在 GitHub-hosted `ubuntu-latest` 实测通过（run 53087828484，2027-01-01；280/280 Linux 适用 tests + release build + demo 合约 + artifact）；但 `action.yml` 消费方 Action、AI-PR Guardian 示例、Windows/macOS hosted runner、fork PR 策略仍未实测。
- 不能推出“MCP 兼容所有客户端”；仅原始 stdio 协议测试。
- 不能推出“安全认证/签名/合规”；未签名、无认证、无强沙箱，无第三方 security audit。
- 不构成第三方 benchmark/排名；数字为本地测试快照，复现环境与命令见本页。
