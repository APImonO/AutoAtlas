# AutoAtlas Change Proof（`atlas proof`）— MVP

> 状态：**MVP 已实现**（`src/proof.rs`、`atlas proof` / `atlas proof verify`、`tests/proof.rs`、本文档）。
> 方向来自 `advice.md` 的 «Proof-Carrying AI Changes»（最高优先方向）第一步：把一次 `atlas rewrite` **已经记录**的事实
> 组成一份独立、可复核、确定性的 Change Proof 文件，再用 `atlas proof verify` 检查文件自身的完整性。
> 本文档描述**当前代码实际输出**的 `autoatlas.change_proof` schema v1；没有实现的能力明确标为「未做 / 后续」。
>
> **先读这一句**：`verify` 只证明「这个 JSON 文件没有在生成后被无意改动」（self-integrity / tamper-evident），
> **不是**密码学签名、**不是**来源/身份证明、**不是**重新验证、也**不证明**记录的事实为真。
> 生成 proof 不运行 agent、不执行任何 command、不重新分析/评估源码、不修改任何 artifacts。

相关：[`docs/EVIDENCE_CHAIN.md`](EVIDENCE_CHAIN.md)（证据链与 `EvidenceSnapshot`）、
[`docs/AUTO_REWRITE.md`](AUTO_REWRITE.md)（`run.json` 与 before/after 快照）、[`src/proof.rs`](../src/proof.rs)、
[`tests/proof.rs`](../tests/proof.rs)。

---

## 1. 一句话

`atlas proof` 是**只读投影器**：读取一次 rewrite run 的 `.autoatlas/runs/<id>/run.json`、当前
`.autoatlas/assessment.json` / `project.map.json`（经 `evidence::build_evidence(root, Some(run))` 投影），
以及相邻的 prompt / applied 记录（只算 sha256/bytes），输出一份确定性的 `autoatlas.change_proof` v1 JSON：

- `outcome.verified` 只由 run.json 里**已记录的五个门控字段**按固定规则派生，并给出确定的 `reason` 与 `basis`；
- `changes` 里是 run 真实记录的变更、范围、预算与 attempts（含真实 before/after `EvidenceSnapshot` 摘要，缺失写 `null`）；
- `validation` 里是真实 `command_check` 事件（仅实际执行过的）与所有 `gaps`（证据缺口 + proof 自己发现的缺口）；
- `proofHash = sha256(canonical-json(body without proofHash))`，`atlas proof verify` 重算并检查结构/内部一致性；
- 没有运行任何东西，也没有编造任何未记录的字段。

它不是：新的验证器、新的 verdict 来源、签名工具、认证机构、补丁/源码存储、独立事实来源。

---

## 2. 命令与退出码

### 2.1 生成：`atlas proof`

```text
atlas proof [PATH] [--run <ID>] [--json] [--out <FILE>]
```

| 参数 | 含义 |
|---|---|
| `PATH` | 仓库根目录，默认 `.`（与 `audit` / `assess` 一致） |
| `--run <ID>` | 选择 `.autoatlas/runs/<ID>/run.json`；不传时取 **`startedAt` 最新**的 run（见 §6.4）。`<ID>` 必须是 `runs/` 下单个目录名（不允许 `/`、`\`、`:`、`..`、控制字符） |
| `--json` | 把完整的 `ChangeProof` 以 pretty JSON 打到 stdout（单个合法 JSON 文档 + 末尾换行） |
| `--out <FILE>` | 把同一份 pretty JSON 写到文件（**自动创建父目录**；以换行结尾；原子写入：同目录临时文件 + rename）。相对路径按调用时 cwd 解析。**这是本命令唯一的写操作** |

输出组合（与 `atlas evidence` 相同）：

| 调用 | stdout | `--out` 文件 |
|---|---|---|
| `atlas proof PATH` | 人读摘要 | 无 |
| `atlas proof PATH --json` | pretty JSON | 无 |
| `atlas proof PATH --out f` | 人读摘要 | `f` = pretty JSON |
| `atlas proof PATH --json --out f` | pretty JSON | `f`，与 stdout **逐字节相同** |

退出码：

| 码 | 条件 |
|---|---|
| `0` | 成功产出 proof。**无论 `outcome.verified` 是 true 还是 false** 都是 0（报告器，不是门禁；`verified=false` 不是错误） |
| `2` | 输入/IO/参数错误：`.autoatlas/assessment.json` 或 `project.map.json` 缺失/非法（提示先 `atlas audit .` / `atlas assess .`）；`--run` 指定的 `run.json` 缺失/非法/字段类型不对；`--run` id 非法；没有任何可读的 run；`--out` 写失败；序列化失败（实际不会发生） |

失败时 stdout 不输出半截 JSON；`--out` 只在 proof 完整构建、序列化成功之后才写（原子写入），失败**不会**创建/写半份目标文件。
生成 proof 只读 `.autoatlas/` 与相关 prompt 文件：**不写** `assessment.json` / `project.map.json` / `run.json`，也不会自动写
`.autoatlas/evidence.json`；不会自动 audit，不会执行 `quality.yaml` 的 commands，不会启动 agent。

### 2.2 验证：`atlas proof verify`

```text
atlas proof verify <FILE> [--json]
```

- 读文件 → 解析 JSON（容忍 UTF-8 BOM）→ 重算 `proofHash` → 检查 schema / 必需字段 / 内部一致性 → 输出结论。
- **只读**：除读该文件外不触碰任何路径；不看仓库、不重跑、不读 artifacts。

| 码 | 条件 |
|---|---|
| `0` | proof 合法：结构通过、内部一致、`proofHash` 与 canonical body 的 sha256 匹配 |
| `1` | 文件**可读**但内容不是合法 proof：篡改（hash 不匹配）、非法 JSON、不是 JSON 对象、`kind`/`schemaVersion` 不对、缺字段/类型错、`proofHash` 不是 64 位小写 hex、内部一致性不通过（例如有人改了 `verified` 并重算了 hash） |
| `2` | 文件**不可读**（不存在 / 权限 / IO 错误），或 CLI 用法错误（缺 `FILE`、未知参数） |

> 即：**合法 0 / 篡改或无效 1 / 不可读或用法 2**。不可读时错误在 stderr（`error: ...`），stdout 不输出报告。

`--json` 时 stdout 是一个报告对象；否则是人类可读的 `Proof OK - <file>` / `Proof INVALID - <file>` + 错误列表：

```json
{
  "valid": true,
  "errors": [],
  "proofHash": "<stored>",
  "computedProofHash": "<recomputed over canonical body>",
  "hashMatches": true,
  "note": "self-integrity only: verify checks the proof structure, internal consistency, and sha256 over the canonical proof body (proofHash removed). It is NOT a signature, not proof of origin, and not a re-verification of the recorded facts."
}
```

- `valid` 为 `errors.is_empty()`；篡改时 `hashMatches=false` 且 `errors` 会含 `proofHash mismatch: stored …, recomputed …`。
- 读文件失败 → exit 2，不走 JSON 报告（stderr 报错）。
- **格式重排（空白/键顺序变化）不影响合法性**：hash 覆盖的是 canonical body，不是文件原始字节；改任何**值**都会 hash 不匹配。

### 2.3 示例

```console
$ atlas rewrite . --agent-cmd "<fake agent>" --id proof-pass --max-attempts 1 --json   # 真实 run，写 run.json（含 before/after 快照）
$ atlas assess .                                                                        # 写 assessment.json / project.map.json（只读投影需要它们）
$ atlas proof . --run proof-pass --out change-proof.json
AutoAtlas Change Proof - my-repo
  run: proof-pass (.autoatlas/runs/proof-pass)
  status: passed | mode: isolated
  proofHash: d9b308cb…5396be
  ...
  verified: true (recorded_pass)
  reason: recorded pass: run.status=passed; finalVerdict=PASS; policyViolations=0; outOfScopeFiles=0; budget.exceeded=false
  ...
$ atlas proof verify change-proof.json
Proof OK - change-proof.json
  proofHash: d9b308cb…5396be
  self-integrity only: verify checks …
$ echo $?
0
```

> 上面摘要来自一次本地真实 fixture（两文件 JS import cycle，fake agent 修复，`atlas rewrite` 真跑）的输出；hash 值示意，换仓库/时间会不同。

---

## 3. `proofHash` 规范

`hashAlgorithm` 字段固定为：

```text
sha256(canonical-json(body without proofHash))
```

### 3.1 canonical JSON

`canonical_json(value)`（`src/proof.rs` 中公开函数，可独立实现复算）的规则：

1. **object**：按 key 的 Unicode 码点排序（Rust `&str` 字典序，等价 UTF-8 字节序），紧凑分隔符，**无空白**，形如 `{"a":1,"b":[true,null]}`；
2. **array**：保持记录顺序，不排序；
3. **string**：`serde_json` 的 JSON 字符串转义（含引号、反斜杠、控制字符）；
4. **number**：`serde_json::Number` 的十进制文本（proof 里除 `budget.maxTotalSeconds` 是 f64 最短往返表示如 `1800.0` 外，其余都是整数）；
5. `true` / `false` / `null` 字面量。

`proofHash` 是 64 位**小写**十六进制 sha256。

### 3.2 计算

```text
body = 顶层 proof 对象，删除 "proofHash" 这个 key（其余字段全部保留，包括 schemaVersion/kind/hashAlgorithm/subject/outcome/changes/validation/evidenceRefs/artifacts/limitations）
proofHash = hex( sha256( canonical_json(body).as_bytes() ) )
```

- 计算对象是**解析后的 JSON Value**（`serde_json::to_value` 之后），不是 pretty 文本、不是文件字节、不是带缩进的输出。
- 公式里没有任何 `now()` / 随机数 / HashMap 顺序：同一组 artifacts 两次生成**逐字节相同**（测试 2 验证）。
- `atlas proof verify` 对**读入的原始 Value**重算（不会先反序列化再序列化，避免归一化掩盖改值），同时用强类型 schema 反序列化做结构校验。

### 3.3 verify 实际检查什么

1. 顶层是 JSON object；`proofHash` 存在、是 64 位小写 hex；重算值 == 存储值（否则 `proofHash mismatch`）；
2. 强类型 schema 必需字段存在且类型正确（缺失 section 会报 `schema: missing field …`）；
3. `kind == "autoatlas.change_proof"`、`schemaVersion == "1"`、`hashAlgorithm` 是上面的固定串；
4. 内部一致性（在 hash 匹配之外再查一遍语义，用于发现「连 hash 一起重算」的粗改）：
   - `outcome.status == subject.status`；`subject.attemptCount == changes.attempts.len()`；
   - `outcome.basis` 必须是固定顺序的 5 条门控检查，`ok` 由 `recorded` 重新推导；`outcome.verified` / `verifiedKind` / `reason` 必须与由 `recorded` 重新推导的结果一致；
   - basis 的 `policyViolations`/`outOfScopeFiles` 计数与 `changes` 的数组长度一致；basis 的 `budget.exceeded` 与 `changes.budget.exceeded` 一致；
   - `outcome.verdict` / `verdictSource` 与 `finalVerdict` / 最后一个 `after` 快照的 verdict 一致；
   - `beforeAfterAvailable` / `snapshotsRecorded` / `legacySnapshot` 与 attempts 的 `beforeAfterAvailable` 计数一致；每条 attempt 的 `snapshotStatus` 与 `before`/`after` 一致；
   - `validation.checksExecuted` / `checksPassed/Failed/TimedOut/UnknownStatus` 与 `commands` 实际计数一致；`evidenceGapsCount + proofGapsCount == gaps.len()`；`verificationComplete` 与最后一个 attempt 的 `after.verificationComplete` 一致；
   - `evidenceRefs.evidenceHash` 是 sha256 hex；`evidenceIds` 非空；prompt/approval 引用的 path 为安全相对路径、hash 为 64 位 hex；`approval.activePromptHashMatches` 与记录的两个 hash 一致（若存在）；
   - `artifacts[]` 非空；每个 `path` 是安全的 repo-relative POSIX 路径、`sha256` 是 64 位 hex、`role` 非空；`limitations` 非空数组且每项非空。

### 3.4 verify **不**检查什么

- 不验证任何 hash 与磁盘文件/仓库是否仍然一致（`verify` 只拿着 proof 文件，不访问仓库）；
- 不重跑 agent / 命令 / 评估；不证明 `verified` 的事实为真；不验证 prompt/approval 的来源或签名；
- 不能阻止**同时改写 body 并重新计算 `proofHash`** 的人：没有密钥/签名，任何人可重算（所以 `verify` 只是 tamper-evident，不是 tamper-proof）。
  内部一致性检查只能拦住「改值但忘了同步相关字段」的粗改，拦不住有意构造一致假数据的人。

---

## 4. `outcome.verified` 的记录规则

`verified` 是**对 run.json 已记录结果的确定性重述**，判断依据全部在 `outcome.basis` 中（固定 5 条，顺序固定）：

| `id` | `recorded` 来源 | `ok == true` 当且仅当 |
|---|---|---|
| `runStatusPassed` | `run.status` | `recorded == "passed"` |
| `finalVerdictPassOrAdvisory` | `run.finalVerdict` | `recorded` 为 `"PASS"` 或 `"PASS_WITH_ADVISORY"`（**仅** finalVerdict；不看 attempt verdict / after verdict） |
| `noPolicyViolations` | `run.policyViolations.len()` | `recorded == 0` |
| `noOutOfScopeFiles` | `run.outOfScopeFiles.len()` | `recorded == 0` |
| `budgetNotExceeded` | `run.budget.exceeded` | `recorded == false` |

- `verified = true` **当且仅当五条 `ok` 全为 true**；`verifiedKind = "recorded_pass"`；否则 `false` + `verifiedKind = "not_verified"`。
- **缺失字段绝不通过**：`recorded` 为 `null` 时该条 `ok=false`，`reason` 里写 `… is not recorded`（例如 `run.status is not recorded`、
  `finalVerdict is not recorded`、`policyViolations is not recorded`、`budget.exceeded is not recorded`）。不把缺字段默认成 `0`/`false`。
- `reason` 由 `recorded` 确定性生成，`verify` 会按同一规则重算并比对：
  - 全通过：`recorded pass: run.status=passed; finalVerdict=PASS; policyViolations=0; outOfScopeFiles=0; budget.exceeded=false`
  - 失败：`not verified: ` + 所有失败项的说明（`run.status is "exhausted" (not "passed")`、`finalVerdict is "BLOCKED" (not PASS or PASS_WITH_ADVISORY)`、
    `outOfScopeFiles recorded 1 file(s)`、`policyViolations recorded 1 file(s)`、`budget.exceeded is true` 等）。
- **`verified=true` 不代表证据完整，也不代表正确/安全**：它是「记录的结果满足 recorded-pass 规则」。
  例如一个旧 run 没有 before/after 快照，只要五个记录字段满足规则，`verified` 仍可为 `true`，但
  `changes.beforeAfterAvailable=false`、`changes.legacySnapshot=true`、gaps 有 `before_after_missing`、
  `validation.verificationComplete=null` —— 证据缺口由这些字段表达，而不是靠把 `verified` 当质量分。
  反过来，`verified=false` 的 proof（如 exhausted/BLOCKED 的 run）也可以完全自洽并通过 `verify`。
- `outcome.verdict` 是展示用 verdict：`finalVerdict` 原样；只有它缺失时才回退到最后一个 attempt 的 `after.verdict`，并在
  `verdictSource` 标 `"finalVerdict"` / `"lastAttemptAfter"` / `"notRecorded"`。回退值**不**参与 `verified` 规则。
- `outcome.blocking` / `advisory`：`run.finalBlocking` / `run.finalAdvisory`；缺失时回退到最后一个 `after` 快照的 `blocking`/`advisory`；都没有则 `null`。
- 例（真实 exhausted run）：`status=exhausted`、`finalVerdict=BLOCKED` → `verified=false`，
  `reason="not verified: run.status is \"exhausted\" (not \"passed\"); finalVerdict is \"BLOCKED\" (not PASS or PASS_WITH_ADVISORY)"`。

---

## 5. Schema：`autoatlas.change_proof` v1

`serde` 输出 camelCase；`null` 表示「未记录 / 不适用」，**绝不**表示 false 通过。字段顺序即 JSON 输出顺序
（hash 本身按 canonical JSON 计算，key 排序与这里无关）。

顶层：

| 字段 | 含义 |
|---|---|
| `schemaVersion` | 固定 `"1"` |
| `kind` | 固定 `"autoatlas.change_proof"` |
| `hashAlgorithm` | 固定 `"sha256(canonical-json(body without proofHash))"` |
| `proofHash` | 见 §3 |
| `subject` | 这次 run 的身份与基本记录（§5.1） |
| `outcome` | verdict / blocking / advisory / `verified` 与 `basis`（§5.2） |
| `changes` | 变更、范围、预算、attempts 与快照（§5.3） |
| `validation` | 真实 command 记录 + gaps + verificationComplete（§5.4） |
| `evidenceRefs` | evidence bundle 的 hash / 被引用事件 id / prompt / approval（§5.5） |
| `artifacts` | 生成 proof 时读到的输入文件 `{path, sha256, bytes, role}`（§5.6） |
| `limitations` | 固定的 10 条限制说明（§7 的机器可读版本） |

> 没有 `generatedAt` / 时间戳：proof 是确定性投影，同一组 artifacts 必须逐字节可重放；时间信息只来自 run.json 的 `startedAt` / `finishedAt`。

### 5.1 `subject`

| 字段 | 来源（run.json 或 evidence） |
|---|---|
| `repoName` | `evidence.repo.name`（= assessment.repoName） |
| `commit` | `evidence.repo.commit`（assessment 记录）或 `null` |
| `runId` | run.json `runId`；缺失/空则用目录名 |
| `runDir` | `.autoatlas/runs/<selected>`（相对路径） |
| `status` | `run.status`（`passed` / `exhausted` / `already_green` / `error` / `violation` / `budget_exceeded`）或 `null` |
| `mode` | `run.mode`（`isolated` / `in-place`）或 `null` |
| `task` | `run.task` 或 `null`（决定 active prompt / applied 记录的查找） |
| `startedAt` / `finishedAt` | run.json 记录或 `null` |
| `runDurationMs` | `run.runDurationMs` 或 `null` |
| `attemptCount` | `changes.attempts.len()` |
| `maxAttempts` / `allowOutOfScope` / `runCommands` / `baselineUsed` / `restored` | 对应 run 字段或 `null` |
| `stopReason` | `run.stopReason` 或 `null`（词表见 `docs/AUTO_REWRITE.md`） |
| `runSchemaVersion` | run.json 的 `schemaVersion` 或 `null` |

不复制 `projectRoot` / `workspaceDir` / `agentCmd` 等可能含绝对机器路径或命令行的字段。

### 5.2 `outcome`

| 字段 | 含义 |
|---|---|
| `status` | 同 `subject.status` |
| `finalVerdict` | `run.finalVerdict` 原样或 `null`（`verified` 规则唯一 verdict 输入） |
| `verdict` | 展示 verdict：`finalVerdict`，或缺失时最后一个 after 快照的 verdict，或 `null` |
| `verdictSource` | `"finalVerdict"` / `"lastAttemptAfter"` / `"notRecorded"` |
| `blocking` / `advisory` | `run.finalBlocking`/`finalAdvisory`，缺失回退最后 after 快照，否则 `null` |
| `verified` | bool，规则见 §4 |
| `verifiedKind` | `"recorded_pass"` 或 `"not_verified"` |
| `reason` | 由 basis 确定性生成的说明（见 §4） |
| `basis` | 5 条 `{id, ok, recorded}`，见 §4 表 |

### 5.3 `changes`

| 字段 | 含义 |
|---|---|
| `changedFiles` | `run.fileChanges` 原样的 `{path, status}` 数组；未记录则 `[]`（**不是**由 `changedFiles` 路径猜测的 status） |
| `changedPaths` | `run.changedFiles` 原样的路径列表；未记录则 `[]` |
| `scope` | `run.scope` 或 `[]` |
| `outOfScopeFiles` | `run.outOfScopeFiles` 或 `[]` |
| `policyViolations` | `run.policyViolations` 或 `[]` |
| `revertedFiles` | `run.revertedFiles` 或 `[]`（in-place 回滚的变更） |
| `budget` | `{maxTotalSeconds, maxChangedFiles, elapsedMs, exceeded, exceededBy, observedChangedFiles}` 原样；未记录则 `null` |
| `attempts` | 每条见下 |
| `beforeAfterAvailable` | 至少一条 attempt 有**完整可用**的 before+after 快照 pair 时为 true |
| `legacySnapshot` | 有 attempts 但没有任何完整 pair 时为 true（旧 run / snapshot-less 回退）；无 attempts 时为 false |
| `snapshotsRecorded` | 有完整 pair 的 attempt 数 |

`attempts[i]`：

| 字段 | 含义 |
|---|---|
| `attempt` | 记录序号（`attempts[].attempt`，缺失时用 1-based 位置） |
| `verdict` / `blocking` / `advisory` | attempt 自己记录的值或 `null`（注意 evidence 的 attempt 事件里 `blocking`/`advisory` 是**计数**） |
| `agentExitCode` / `durationMs` / `timedOut` | attempt 记录值或 `null` |
| `promptFile` | run 记录的 attempt prompt 文件名（仅当是安全相对路径）或 `null` |
| `before` / `after` | 记录的 `EvidenceSnapshot` 原样对象；未记录/非对象 → `null`。**只含快照本身的摘要**（verdict/counts/findings 摘要/changedFiles/verificationComplete），不含 message、patch、源码、日志 |
| `beforeAfterAvailable` | `before` 与 `after` 都是完整可用快照时为 true |
| `snapshotStatus` | `"recorded"`（成对且可用）/ `"missing"`（两者都无）/ `"incomplete"`（有记录但不完整、不配对、或 `verificationComplete=false`） |

快照「可用」的判定：对象；`verdict` 为字符串；`blocking`/`advisory` 为非负整数；`findings`、`changedFiles` 为数组；
`verificationComplete` 缺省或为 true（为 false 视为不完整）。不满足时原始对象仍展示（对象前提下），但不算 available、不用于 `verificationComplete`。

### 5.4 `validation`

| 字段 | 含义 |
|---|---|
| `commands` | 来自 evidence `command_check` 事件（= 当前 `.autoatlas/assessment.json` 的 `executedChecks`）的数组：`{evidenceId, id, command, status, exitCode, durationMs, required}`；**只有真实执行过的检查才有事件** |
| `checksExecuted` | `commands.len()` |
| `checksPassed` / `checksFailed` / `checksTimedOut` / `checksUnknownStatus` | 按 `status == "pass"/"fail"/"timeout"` 计数；其它状态计入 unknown（不当作 pass） |
| `gaps` | evidence `gaps`（`id`/`kind`/`message`/可选 `nodeId` 原样）+ proof 自己发现的 gaps（见 §6.2），按 `id` 排序 |
| `verificationComplete` | **最后一个 attempt** 的 `after.verificationComplete`（bool）或 `null`；`null` 表示未记录/无 after 快照 |
| `verificationCompleteSource` | `"lastAttemptAfter.verificationComplete"` 或 `"notRecorded"` |
| `evidenceGapsCount` / `proofGapsCount` | 两来源各自的 gaps 数（`gaps.len() == 两者之和`） |
| `commandsSource` | 固定说明串：`.autoatlas/assessment.json executedChecks -> evidence command_check events` |

**重要**：`validation.commands` 是 proof 生成时**当前 assessment artifacts** 的 `executedChecks` 投影（与 `atlas evidence` 一致），
**不是**每个 attempt 的运行时命令日志；没有执行过的配置命令不会出现（`checksExecuted=0`），缺少覆盖会体现为
`verification_incomplete` gap，而不是 pass。`verificationComplete=true` 只是复制 after 快照里记录的标志，
不等于「命令/测试真的执行过」（这两件事在 proof 里由不同字段分别表达，别混读）。

### 5.5 `evidenceRefs`

| 字段 | 含义 |
|---|---|
| `evidenceKind` / `evidenceSchemaVersion` | evidence bundle 的 `kind` / `schemaVersion` |
| `evidenceHash` | `sha256(canonical_json(EvidenceBundle as JSON))`，EvidenceBundle = `evidence::build_evidence(root, Some(run))` 的结果（含 reviews 注解、unknowns、gaps） |
| `evidenceIds` | proof 依赖的事件 id（排序去重）：`gate_verdict`、所有 `command_check`、所有 `attempt` 事件。（当前 assessment 的 finding / sarif 事件**不**在 proof 引用范围——它们不属于这次 run 的变更证明） |
| `prompt.task` | `run.task` 或 `null` |
| `prompt.activePrompt` | 若 `.autoatlas/prompts/<task>.md` 存在：`{path, sha256, bytes}`；否则 `null` |
| `prompt.attemptPrompts[]` | 每个 attempt 的 prompt 文件（若存在）：`{attempt, path, sha256, bytes}`，`path` 形如 `.autoatlas/runs/<id>/attempt-01.prompt.md` |
| `approval` | 若 `.autoatlas/auto/prompts/<task>.applied.json` 存在且可解析：`{path, activePromptHash, appliedAt, appliedBy, evidenceHash, activePromptSha256, activePromptHashMatches, note}`；否则 `null` |

- `prompt` / `approval` 只记录 **sha256、bytes、记录元数据**，不复制 prompt 正文、draft、日志。
- `approval.activePromptHash` 是 applied 记录里的 `hash` 字段（**记录值**）；`activePromptSha256` 是生成 proof 时对
  `.autoatlas/prompts/<task>.md` 现算的 sha256；`activePromptHashMatches` 是两者比较（大小写不敏感相等）或 `null`（缺一不可比）。
  两者不一致时加 `approval_prompt_hash_mismatch` gap。`note` 固定写明「记录元数据，不是签名/身份证明」。
- `.applied.json` 不存在 → `approval=null`，不产生 gap；存在但不可读/非 JSON → `approval_record_unreadable` gap。

### 5.6 `artifacts`

数组，按 `path` 排序；每项 `{path, sha256, bytes, role}`。`path` 一律 repo-relative POSIX（无绝对路径、无 `..`）：

| `role` | 文件（若存在/可读） |
|---|---|
| `runRecord` | `.autoatlas/runs/<id>/run.json` |
| `assessment` | `.autoatlas/assessment.json` |
| `projectMap` | `.autoatlas/project.map.json` |
| `reviews` | `.autoatlas/reviews.json`（存在才记录；也参与 evidenceHash） |
| `activePrompt` | `.autoatlas/prompts/<task>.md`（存在才记录） |
| `attemptPrompt` | `.autoatlas/runs/<id>/<attempts[].promptFile>`（存在才记录） |
| `appliedPromptRecord` | `.autoatlas/auto/prompts/<task>.applied.json`（存在且可读才记录） |

`sha256` / `bytes` 是**生成 proof 时读到的字节**；它们不证明这些字节在 run 发生时就是如此（见 §7）。

### 5.7 真实示例（节选）

下面是本地一次真实 fixture（两文件 JS import cycle → fake agent 修复 → `atlas rewrite` passed → `atlas assess .` → `atlas proof`）的
输出节选；为便于排版，省略了若干字段并把长 hash/消息缩写成 `…`（不是逐字原文，完整值以实际 JSON 输出为准），仅作形状参考：

```json
{
  "schemaVersion": "1",
  "kind": "autoatlas.change_proof",
  "hashAlgorithm": "sha256(canonical-json(body without proofHash))",
  "proofHash": "d9b308cb43833942c22860820db4e968beb0d7cbfcf5b4864a13c900549396be",
  "subject": {
    "repoName": "repo", "commit": null, "runId": "proof-smoke", "runDir": ".autoatlas/runs/proof-smoke",
    "status": "passed", "mode": "isolated", "task": null,
    "startedAt": "2027-01-01T02:21:23Z", "finishedAt": "2027-01-01T02:21:23Z",
    "attemptCount": 1, "maxAttempts": 1, "runCommands": false, "stopReason": "passed", "runSchemaVersion": "1"
  },
  "outcome": {
    "status": "passed", "finalVerdict": "PASS", "verdict": "PASS", "verdictSource": "finalVerdict",
    "blocking": 0, "advisory": 0, "verified": true, "verifiedKind": "recorded_pass",
    "reason": "recorded pass: run.status=passed; finalVerdict=PASS; policyViolations=0; outOfScopeFiles=0; budget.exceeded=false",
    "basis": [
      {"id": "runStatusPassed", "ok": true, "recorded": "passed"},
      {"id": "finalVerdictPassOrAdvisory", "ok": true, "recorded": "PASS"},
      {"id": "noPolicyViolations", "ok": true, "recorded": 0},
      {"id": "noOutOfScopeFiles", "ok": true, "recorded": 0},
      {"id": "budgetNotExceeded", "ok": true, "recorded": false}
    ]
  },
  "changes": {
    "changedFiles": [{"path": "src/b.js", "status": "modified"}],
    "changedPaths": ["src/b.js"],
    "scope": ["src/a.js", "src/b.js"],
    "outOfScopeFiles": [], "policyViolations": [], "revertedFiles": [],
    "budget": {"maxTotalSeconds": 1800.0, "maxChangedFiles": 50, "elapsedMs": 188, "exceeded": false, "exceededBy": [], "observedChangedFiles": 1},
    "attempts": [{
      "attempt": 1, "verdict": "PASS", "blocking": 0, "advisory": 0, "promptFile": "attempt-01.prompt.md",
      "before": {"verdict": "BLOCKED", "blocking": 1, "advisory": 0, "findings": [{"fingerprint": "cycle:src/a.js|src/b.js", "ruleId": "cycles", "severity": "high", "blocking": true, "file": "src/a.js"}], "changedFiles": [], "verificationComplete": true},
      "after": {"verdict": "PASS", "blocking": 0, "advisory": 0, "findings": [], "changedFiles": ["src/b.js"], "verificationComplete": true},
      "beforeAfterAvailable": true, "snapshotStatus": "recorded"
    }],
    "beforeAfterAvailable": true, "legacySnapshot": false, "snapshotsRecorded": 1
  },
  "validation": {
    "commands": [], "checksExecuted": 0, "checksPassed": 0, "checksFailed": 0, "checksTimedOut": 0, "checksUnknownStatus": 0,
    "gaps": [{"id": "gap:verification-incomplete", "kind": "verification_incomplete", "message": "Verification evidence is incomplete (strict=false): …"}],
    "verificationComplete": true, "verificationCompleteSource": "lastAttemptAfter.verificationComplete",
    "evidenceGapsCount": 1, "proofGapsCount": 0,
    "commandsSource": ".autoatlas/assessment.json executedChecks -> evidence command_check events"
  },
  "evidenceRefs": {
    "evidenceKind": "autoatlas.evidence", "evidenceSchemaVersion": "1",
    "evidenceHash": "c4c7b4d13b7197fc7433dcb1765a43fcff70c074c7473a01b5c766ec8e8e7de2",
    "evidenceIds": ["attempt:proof-smoke:1:record", "gate:verdict"],
    "prompt": {"task": null, "activePrompt": null, "attemptPrompts": [{"attempt": 1, "path": ".autoatlas/runs/proof-smoke/attempt-01.prompt.md", "sha256": "afa5c939…", "bytes": 3017}]},
    "approval": null
  },
  "artifacts": [
    {"path": ".autoatlas/assessment.json", "sha256": "34722e46…", "bytes": 4403, "role": "assessment"},
    {"path": ".autoatlas/project.map.json", "sha256": "a38c967a…", "bytes": 2421, "role": "projectMap"},
    {"path": ".autoatlas/runs/proof-smoke/attempt-01.prompt.md", "sha256": "afa5c939…", "bytes": 3017, "role": "attemptPrompt"},
    {"path": ".autoatlas/runs/proof-smoke/run.json", "sha256": "bd228be1…", "bytes": 2432, "role": "runRecord"}
  ],
  "limitations": ["…10 条固定说明，全文见 src/proof.rs 的 LIMITATIONS / 实际 JSON…"]
}
```

（上面为便于阅读省略了若干字段与长串中间值，完整字段以实际 JSON 为准。）

---

## 6. 旧 run、缺失字段与 gaps

### 6.1 容忍与失实边界

- 读 `run.json` 用的是本地容错视图（`RunView` / `AttemptView` / `BudgetView`，全部字段可选、`#[serde(default)]`）：
  **旧 run 缺任何字段都仍可投影**，对应输出为 `null`/`[]`，不补默认值、不推断。
- **但**：`run.json` 不是合法 JSON、顶层不是对象、或字段类型明显错误（如 `attempts` 不是数组、`status` 不是字符串）→ `atlas proof` 以 **exit 2** 失败（带 `parse run record …` 错误），不输出 half-proof。
- `--run` 缺失/非法/不存在的 run → exit 2；缺失 `assessment.json` / `project.map.json` → exit 2 并提示先 `atlas audit .` / `atlas assess .`。
- 旧 run 无 `before`/`after`：attempt 的 `before`/`after` 为 `null`、`beforeAfterAvailable=false`、`snapshotStatus="missing"`，
  每条这样的 attempt 加一个 `before_after_missing` gap；不会从 attempt 的 verdict 反推/补造快照，不会生成 comparison/diff。
- 快照存在但不完整（缺字段、`verificationComplete=false`、只留下 before 或 after）：`snapshotStatus="incomplete"` + `before_after_incomplete` gap，
  原始对象尽量原样展示，但 `beforeAfterAvailable=false`、不参与 `verificationComplete`。
- `attempts[].verdict` 只是该 attempt 的记录值，可用于展示；**不**参与 `verified`（只有 `run.finalVerdict` 参与）。

### 6.2 gaps

`validation.gaps` = evidence 原样 gaps + proof 自己加的 gap（按 id 排序）：

**来自 evidence（原样透传）**：如 `verification_incomplete`（当前 assessment 的命令覆盖不完整 / `evidenceComplete=false`）、
`unassigned_finding`、`attempt_verdict_missing`、`attempt_verdict_unrecognized`、`reviews_unreadable` 等（详见 `docs/EVIDENCE_CHAIN.md`）。
注意：`strict=false` 且没有配置 required command 时，assessment 的 `evidenceComplete` 也是 false → 通常会出现 `verification_incomplete` gap；
它**不**影响 `outcome.verified`（`verified` 只看那 5 个 recorded 字段），但会出现在 `gaps` / `evidenceGapsCount` 里。

**proof 自己产生的（`proofGapsCount` 计数）**：

| `kind` | 触发条件 |
|---|---|
| `before_after_missing` | 某 attempt 完全没有 before/after 快照（旧 run） |
| `before_after_incomplete` | 某 attempt 的 before/after 不成对或不完整/`verificationComplete=false` |
| `prompt_file_missing` | attempt 记录了 `promptFile` 但 `.autoatlas/runs/<id>/<promptFile>` 不存在/不可读（不记录该文件 hash） |
| `prompt_file_unsafe` | `promptFile` 不是安全的相对路径（不读、不写入 proof 的 `promptFile` 字段） |
| `active_prompt_missing` | run 记录了 `task`，但 `.autoatlas/prompts/<task>.md` 不存在/不可读 |
| `approval_record_unreadable` | applied 记录文件存在但不可读或不是合法 JSON |
| `approval_prompt_hash_mismatch` | applied 记录 `hash` 与当前 active prompt 的 sha256 不一致 |
| `unsafe_task_id` | run 记录的 `task` 不是安全单段名（跳过 active prompt / applied 查找） |

### 6.3 未知 / 不推断

- 缺失字段 → `null`（不是 false、不是 0、不是空字符串）。`outcome.verified` 的 basis 中 `recorded: null` 的项 `ok=false`。
- `verificationComplete` 无 after 快照 → `null` + source `notRecorded`；不把没有快照当成完成。
- `validation.commands=[]` 表示「当前 assessment 没有已执行命令记录」，**不**表示没有配置命令，也不表示通过。
- `changes.changedFiles=[]` 可能表示没有文件变化，也可能是旧 run 没记录 `fileChanges`（看 `changedPaths` / `attempts[].after.changedFiles` / 原 run）。只有在 `changedPaths` 等也无记录时才是 `[]`。

### 6.4 不传 `--run` 时怎么选

- 枚举 `.autoatlas/runs/` 下的直接子目录（跳过非目录、非安全名字、缺 `run.json`、非法 JSON 或非对象记录的目录）；
- 读每个 `run.json` 的 `startedAt` 字符串（缺省按 `""` 处理）；按 `(startedAt, runId)` 升序排序后取**最后一个**；
  即：`startedAt` 最新者胜；并列（或都缺 `startedAt`）时 run 目录名（字符串）最大者胜。**无 `now()` / 随机数 / 文件 mtime**，所以结果确定可重放。
- 没有任何可读 run → exit 2，提示先 `atlas rewrite .` 或 `--run <ID>`。

---

## 7. 真实性边界与安全限制（MVP）

1. **不执行、不重验**：生成/验证 proof 都不运行 agent、不执行 `quality.yaml` 的 commands、不重新 analyze/assess 源码、不重新计算 verdict；`verified` 只是已记录结果的重述。
2. **不是签名**：`proofHash` 是无密钥的自校验和；没有私钥签名、公钥身份、证书、时间戳、透明日志或区块链锚。能改文件的人可重算 hash；`verify` 只能发现无意改动/未同步的粗改。
3. **不证明来源**：proof 文件本身不证明是谁/哪个版本的工具生成、也不证明其记录的事实为真。
4. **快照是摘要**：`before`/`after` 是 `EvidenceSnapshot` 的 bounded 摘要（verdict/counts/finding 摘要/changedFiles/verificationComplete）；**没有** patch、源文件内容、完整 diff、prompt 正文、agent 日志。别把它当代码审查的全量证据。
5. **文件当前状态 ≠ run 时状态**：`artifacts[].sha256` 是生成 proof 那一刻的字节；`assessment.json` / `project.map.json` 可能在 run 之后被重新生成/覆盖；proof 不保证 run 时字节相同，也不保证工作区随后没变。`verify` 不重新 hash 仓库。
6. **commands 来自当前 assessment**：`validation.commands` 是当前 `.autoatlas/assessment.json` 的 `executedChecks` 投影，不是每个 attempt 的运行时命令日志；旧 run 或事后重跑 assess 可能使这个列表与 run 当时的执行不一致（proof 如实反映的是「生成时 evidence 中记录了什么」）。`verificationComplete` 只是复制最后 after 快照的布尔值。
7. **evidenceHash 是生成时 bundle 的哈希**：`reviews.json` 等也会影响它；它不单独认证任何东西。
8. **approval 是元数据**：applied 记录里的 hash/appliedAt/appliedBy 是**记录值**（`activePromptHashMatches` 只比较当前文件 hash），不是认证过的批准或签名。
9. **`verified=true` 不是正确性/安全保证**：五个 recorded 字段只是 runner 的已有门控结果；静态规则 scope 有限，命令是否有意义取决于配置，`verified` 不代表代码正确、测试充分或可合并。
10. **只读与写范围**：生成只读 artifacts 与可选 `--out` 原子写；`verify` 只读目标文件。不修改 `.autoatlas/**`、不自动 audit、不写 `.autoatlas/evidence.json`。
11. **路径安全**：proof 不写绝对路径；`--run` / `task` 做单段名校验；promptFile / artifacts 只接受安全 repo-relative 路径（不读 `..`、绝对路径、盘符）。`--out` 是用户显式给出的路径（按调用 cwd 解析），写权限与普通文件写相同。

机器可读的同一组限制在 `proof.limitations`（10 条英文固定字符串，参与 hash）。

---

## 8. 测试

`tests/proof.rs` 新增 **13 个**集成测试（全部真跑 `atlas` 二进制 + 临时 fixture + fake Node agent，不联网）：

| # | 测试 | 覆盖 |
|---|---|---|
| 1 | `real_passed_run_produces_structured_proof` | 真实 rewrite→assess→proof：schema、subject、basis、verified、真实 changedFiles、真实 before/after 快照、commands=[]、gap、evidenceIds、prompt/artifact hash、无源码/日志/prompt 泄漏、无绝对路径 |
| 2 | `proof_is_deterministic_read_only_and_out_matches_stdout` | 同 artifacts 两次输出逐字节相同；`.autoatlas/**` 生成前后完全不变；`--out` 建父目录、与 stdout 逐字节一致；`--out` 不带 `--json` 仍写同一 JSON |
| 3 | `proof_without_run_selects_newest_started_at_and_errors_when_no_run` | 不传 `--run` 按 `startedAt` 选最新（id 大小不干扰）；显式 `--run` 生效；没有 run → exit 2、无 stdout、不写 `--out` |
| 4 | `legacy_run_without_snapshots_is_projected_without_fabrication` | 删 before/after 的旧 run：exit 0、`null`、flags、`before_after_missing` gap、`verificationComplete=null`、不编造；证明 `verified` 与证据完整性是两件事 |
| 5 | `minimal_legacy_run_without_gating_fields_is_not_verified` | 最小手写 run（只有 attempts）：verified=false、reason 逐项「not recorded」、basis recorded=null、gap（快照 + prompt 缺失） |
| 6 | `missing_or_malformed_run_and_missing_assessment_exit_2` | 缺 run / 非法 run id / 坏 JSON / 字段类型错 / 非对象 → exit 2；`--out` 不写；缺 assessment → exit 2 且提示 `atlas audit`、不自动写 artifacts |
| 7 | `verify_accepts_valid_proof_and_rejects_value_tampering` | 合法 exit 0 + JSON 报告；改 `outcome.verdict` / `changes.changedFiles` / `proofHash` → exit 1 + hash mismatch；人读 OK/INVALID；verify 只读 |
| 8 | `verify_recomputes_hash_independently_and_checks_internal_consistency` | 测试侧独立 canonical 重算 == proofHash；格式化重排仍合法；改 `verified` 并重算 hash → exit 1（内部不一致）；改 basis / 删 limitations / 坏 artifact sha 并重算 hash → exit 1 |
| 9 | `verify_exit_codes_for_unreadable_and_invalid_inputs` | 缺文件 exit 2；坏 JSON / 非对象 / 错 kind / 空对象 / 坏 hash 格式 exit 1；缺 `FILE` / 未知参数 → 用法 exit 2 |
| 10 | `failed_run_produces_proof_with_verified_false_and_reason` | 真实 exhausted run：proof 仍 exit 0，`verified=false`、reason、basis 逐项；真实 before/after 均 BLOCKED；该 proof 仍能通过 `verify`（false ≠ tampered） |
| 11 | `verified_gate_requires_every_recorded_condition` | 9 种单字段破坏（status / verdict / out-of-scope / policy / budget exceeded / budget、policy、outOfScope、finalVerdict 缺失）→ verified=false + 对应 reason，proof 仍自洽；`PASS_WITH_ADVISORY` 允许且原样保留 |
| 12 | `command_checks_come_from_executed_evidence_not_from_configuration` | 配置了命令但未 `--run-commands`：commands=[] + `verification_incomplete`；实际执行后：1 条真实 command_check（字段/计数/evidenceId），gaps 清空 |
| 13 | `prompt_and_approval_hashes_are_recorded_metadata_not_signatures` | activePrompt/attemptPrompt/applied 记录 hash/bytes；approval 元数据与 `not a signature` note；之后改 active prompt → mismatch gap、两个 hash 并存、proofHash 变化；两份 proof 均 verify 通过 |

落地时结果：

```text
$ cargo test --test proof            # 13 passed; 0 failed
$ cargo test                         # 281 passed; 0 failed   (268 基线 + 13 个 proof 测试；含 46 个 lib 单测)
```

> 备注：一次全量并发运行中 `tests/studio_evidence.rs::auto_routes_preview_write_apply_and_reject_bad_approval` 曾瞬时失败，
> 单独重跑与随后全量重跑均通过（与本改动无关：该文件/`studio/**` 当时正被并行修改）。proof 测试本身稳定通过。

---

## 9. 这是 MVP：下一步（未实现）

- **签名 / 公钥身份**：用发布者密钥对 `proofHash` 签名（Sigstore/cosign/Ed25519 等）、公开验证者身份；当前没有。
- **外部独立验证器**：独立进程/服务复算并比对仓库 artifacts（`artifacts[].sha256` 对当前文件重新 hash、检测 drift）；当前 `verify` 只做 proof 文件自校验。
- **更强来源绑定**：把 run 记录、evidence、快照、prompt、approval 用 Merkle 树/透明日志锚定；防重放/防替换；当前只有单文件 hash。
- **完整 diff / 内容寻址**：目前只有 `changedFiles` 路径与 `status` 和小快照；没有 patch、blob hash、逐文件内容哈希。
- **逐 attempt 的命令证据**：当前 `command_check` 来自事后 assessment 的 `executedChecks`；尚无 per-attempt 的命令执行记录绑定。
- **UI / 导出集成**：目前仅 CLI 与 JSON；没有 Studio 面板、PDF/徽章、PR 评论集成。
- **重放验证**：在隔离环境重新跑 gate/命令以独立复核，不在本 MVP 范围。

这些方向都**没有**被本次实现声称或伪装成已具备；`proof.limitations` 与 `verify` 的 `note` 会明确说明当前能力边界。
