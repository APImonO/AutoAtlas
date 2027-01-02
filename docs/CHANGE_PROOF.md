# AutoAtlas Change Proof（`atlas proof`）— MVP

> 范围：**Change Proof MVP + 可选 Ed25519 签名**（`src/proof.rs`、`atlas proof` / `atlas proof verify`、`atlas proof keygen|sign`、`tests/proof.rs`、本文档）。
> 它把一次 `atlas rewrite` **已经记录**的事实组成一份独立、可复核、确定性的 Change Proof 文件，再用 `atlas proof verify` 检查文件自身的完整性。
> 本文档描述 `autoatlas.change_proof` schema v1 的实际输出；未实现的能力明确列为限制。
>
> **先读这一句**：不带签名参数时，`verify` 只证明「这个 JSON 文件没有在生成后被无意改动」（self-integrity / tamper-evident）。
> 带 `--signature` 与 `--public-key` 时，它额外用**调用方显式提供的公钥**验证一个可选的 Ed25519 签名（§9）：
> 这证明「持有对应私钥的人对这份 proof 的 `proofHash` 签过名」，但**不是**身份/时间/来源证明、**不是**重新验证、也**不证明**记录的事实为真。
> 生成/签名 proof 不运行 agent、不执行任何 command、不重新分析/评估源码、不修改任何 artifacts（`keygen` / `sign` 只写它们自己的输出文件）。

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
- 可选 Ed25519 签名（`atlas proof keygen` / `sign` / `verify --signature --public-key`，§9）：只覆盖 `proofHash`，用显式公钥验证；
- 没有运行任何东西，也没有编造任何未记录的字段。

它不是：新的验证器、新的 verdict 来源、认证机构、补丁/源码存储、独立事实来源。签名只是对 `proofHash` 的可选签名，不是身份/时间/真实性的证明。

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
- **只读**：除读该文件（以及显式给出的签名/公钥文件）外不触碰任何路径；不看仓库、不重跑、不读 artifacts。

> 可选签名：`atlas proof verify <PROOF.json> --signature <sig.json> --public-key <pub.json|64hex> [--json]` —— 先做上面的自检，再用**显式提供的公钥**验证 Ed25519 签名（§9）。两个签名参数必须同时给出，只给其一 → 用法错误 **exit 2**；无签名参数时输出/退出码完全不变（JSON 报告里**不会**出现 `signature` 字段）。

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
  proofHash: 39a9ee9d…920578
  ...
  verified: true (recorded_pass)
  reason: recorded pass: run.status=passed; finalVerdict=PASS; policyViolations=0; outOfScopeFiles=0; budget.exceeded=false
  ...
$ atlas proof verify change-proof.json
Proof OK - change-proof.json
  proofHash: 39a9ee9d…920578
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
- 无签名参数时，不能阻止**同时改写 body 并重新计算 `proofHash`** 的人：没有密钥，任何人可重算（所以 self-integrity 只是 tamper-evident，不是 tamper-proof）。内部一致性检查只能拦住「改值但忘了同步相关字段」的粗改，拦不住有意构造一致假数据的人；
- 带 `--signature --public-key` 时（§9），被改写且保留旧签名的 proof 会验签失败；但持有对应私钥的人可以为任意新 `proofHash` 重签，签名也**不**证明签名者身份、签名时间或记录事实为真；公钥信任/分发、撤销、透明日志、时间戳均未实现。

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
| `task` | `run.task` 或 `null`（用于 active prompt / applied 记录的查找） |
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
  "proofHash": "39a9ee9d3554c33e926403b7f4afcfca70223cfc03b76014013fea0146920578",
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
2. **可选 Ed25519 签名（不是身份/时间证明）**：`proofHash` 本身只是无密钥的自校验和；`atlas proof keygen/sign` 提供**可选** Ed25519 签名，`verify --signature --public-key` 用显式公钥验签（§9）。**没有**公钥分发/信任、身份绑定、撤销、证书、可信时间戳、透明日志或区块链锚；无签名参数时能改文件并重算 hash 的人仍可冒充（tamper-evident only），签名也不证明记录事实为真。
3. **不证明来源**：proof 文件本身不证明是谁/哪个版本的工具生成、也不证明其记录的事实为真。
4. **快照是摘要**：`before`/`after` 是 `EvidenceSnapshot` 的 bounded 摘要（verdict/counts/finding 摘要/changedFiles/verificationComplete）；**没有** patch、源文件内容、完整 diff、prompt 正文、agent 日志。别把它当代码审查的全量证据。
5. **文件当前状态 ≠ run 时状态**：`artifacts[].sha256` 是生成 proof 那一刻的字节；`assessment.json` / `project.map.json` 可能在 run 之后被重新生成/覆盖；proof 不保证 run 时字节相同，也不保证工作区随后没变。`verify` 不重新 hash 仓库。
6. **commands 来自当前 assessment**：`validation.commands` 是当前 `.autoatlas/assessment.json` 的 `executedChecks` 投影，不是每个 attempt 的运行时命令日志；旧 run 或事后重跑 assess 可能使这个列表与 run 当时的执行不一致（proof 如实反映的是「生成时 evidence 中记录了什么」）。`verificationComplete` 只是复制最后 after 快照的布尔值。
7. **evidenceHash 是生成时 bundle 的哈希**：`reviews.json` 等也会影响它；它不单独认证任何东西。
8. **approval 是元数据**：applied 记录里的 hash/appliedAt/appliedBy 是**记录值**（`activePromptHashMatches` 只比较当前文件 hash），不是认证过的批准或签名。
9. **`verified=true` 不是正确性/安全保证**：五个 recorded 字段只是 runner 的已有门控结果；静态规则 scope 有限，命令是否有意义取决于配置，`verified` 不代表代码正确、测试充分或可合并。
10. **只读与写范围**：`atlas proof` 生成只读 artifacts 与可选 `--out` 原子写；`verify` 只读目标文件（以及显式给出的签名/公钥文件）；`keygen` 只写两个 key 文件，`sign` 只写签名文件。都不修改 proof 文件或 `.autoatlas/**`、不自动 audit、不写 `.autoatlas/evidence.json`。
11. **路径安全**：proof 不写绝对路径；`--run` / `task` 做单段名校验；promptFile / artifacts 只接受安全 repo-relative 路径（不读 `..`、绝对路径、盘符）。`--out` 是用户显式给出的路径（按调用 cwd 解析），写权限与普通文件写相同。

机器可读的同一组限制在 `proof.limitations`（10 条英文固定字符串，参与 hash）。

---

## 8. 测试

`tests/proof.rs` 有 **19 个**集成测试（13 个原始 self-integrity 测试保持原样 + 6 个新增 Ed25519 签名测试；全部真跑 `atlas` 二进制 + 临时 fixture + fake Node agent，不联网）：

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
| 14 | `ed25519_keygen_sign_verify_roundtrip` | keygen 出密钥（`--json` 不打印 seed）；sign 默认 `<proof>.sig.json`、`--json` == 文件；签名用测试侧独立 `ed25519_dalek::verify_strict` 复验；message = domain\0 + raw32(proofHash) 且 domain 分离有效；sign 不改 proof/`.autoatlas`、拒绝 `--out` 覆盖 proof；verify 用 pub.json 与 64hex 均通过且报告 `signature.{present,verified,algorithm,keyId,publicKey,proofHash,matchesProofHash,publicKeyMatches,errors}`；human 明确打印 verified |
| 15 | `keygen_refuses_overwrite_and_defaults_public_out` | 默认公钥路径 `<private>.pub.json`；已存在拒绝覆盖 exit 2 且文件不变、无半写；`--force` 覆盖；两次 keygen 得到不同 key（OS RNG）；human 输出不泄露 seed |
| 16 | `sign_rejects_invalid_proof_and_bad_keys_without_writing_signature` | 篡改 proof → sign exit 1 不写签名；7 种坏私钥（坏 hex/schema/算法/公钥不匹配/short seed/keyId 不符/缺 publicKey）、坏 JSON → exit 1 不写；缺 proof/key 文件 → exit 2；human 错误在 stderr |
| 17 | `signed_verify_rejects_proof_and_signature_tampering` | 改 proof 值（self fail + `signature.verified=false`）；改 proof 值并重算 proofHash（self hash 匹配但 `signature.proofHash` 绑定失败）；改 signature 字节（Ed25519 失败）；改 signature.proofHash/message/keyId；坏签名 JSON → 全部 exit 1 且报告明确 |
| 18 | `signed_verify_rejects_wrong_or_tampered_public_keys` | 错公钥文件/错 64hex → exit 1，signature 块报告的是**显式公钥**的 keyId；签名文件改携他人公钥（用 A、B 公钥验都失败）；公钥 JSON keyId 被改 → exit 1；把私钥 JSON 当 `--public-key` → 拒绝；非法公钥 bytes → exit 1；原组合仍通过 |
| 19 | `verify_signature_flags_usage_and_unsigned_backward_compat` | 只给 `--signature` 或只给 `--public-key` → clap 用法错误 exit 2；无签名 flags 时 `--json` 报告字段/`note`/human 输出/退出码与旧版完全一致（无 signature 块）；签名后无 flags 仍只做 self-integrity；缺 sig/pub 文件 → exit 2；`keygen/sign/verify --help` 列出新选项 |

运行结果（新增签名功能后的本地全量）：

```text
$ cargo test --test proof            # 19 passed; 0 failed
$ cargo test                         # 291 passed; 0 failed   (含 46 个 lib 单测；Windows 本地)
```

CI：GitHub-hosted run [53309284153](https://github.com/APImonO/AutoAtlas/actions/runs/53309284153)（commit a886f34，2027-01-02）三 job 全绿：`ubuntu-latest` 上 `cargo test` **290 passed / 0 failed**，`windows-latest` 上 **291 passed / 0 failed**，`docs-check` **5/5**；签名测试已在两个 runner 上通过。数字与复现方法见 [TRUST_BENCHMARKS.md](TRUST_BENCHMARKS.md)。

已知能力边界见 §7 / §9.4–9.5 与 `proof.limitations` / `verify` 的 `note`：可选 Ed25519 签名已提供；仍未实现公钥分发信任/身份绑定、密钥撤销、透明日志、可信时间戳、第三方审计、外部独立验证器与重新验证。

---

## 9. 可选 Ed25519 签名与独立验证

> 状态：**可选签名已实现**（`atlas proof keygen` / `atlas proof sign` / `atlas proof verify --signature --public-key`）。
> 这不是「G-03 已解决」：公钥分发与信任、身份绑定、撤销、透明日志、可信时间戳、第三方审计都**没有**做。签名只回答一个问题：
> 「持有与 `--public-key` 对应私钥的人，是否对这份 proof 的 `proofHash` 签过名？」——不回答「他是谁」「何时签的」「记录是否真实」。

### 9.1 命令与退出码

```text
atlas proof keygen --out <private.json> [--public-out <public.json>] [--force] [--json]
atlas proof sign <PROOF.json> --key <private.json> [--out <sig.json>] [--json]
atlas proof verify <PROOF.json> --signature <sig.json> --public-key <public.json|64hex> [--json]
```

**`keygen`**
- 用操作系统随机源（`rand_core::OsRng`，getrandom）生成 Ed25519 密钥对。
- `--out` 必填：私钥 JSON；`--public-out` 可选，默认把私钥路径末尾的 `.json` 换成 `.pub.json`（如 `keys/alice.json` → `keys/alice.pub.json`；不以 `.json` 结尾则追加 `.pub.json`）。
- 目标文件已存在时**拒绝覆盖**并以 **exit 2** 退出（错误信息写明文件与 `--force`）；加 `--force` 才覆盖。`--out` 与 `--public-out` 指向同一文件 → exit 2。
- Unix 上写私钥后尽力 `chmod 0600`（best-effort；Windows 依赖用户目录 ACL，未做额外 ACL 加固）。
- 成功 exit 0。`--json` 输出摘要（`generated/algorithm/publicKey/keyId/privateKeyFile/publicKeyFile/privateKeyPrinted:false/note`），**绝不输出私钥 seed**；人类输出同样不打印 seed。

**`sign`**
- 读 `PROOF.json` 与私钥；先做 proof 自检（`verify_proof_value`：结构、内部一致性、`proofHash`）。**无效 → exit 1，不写签名**（`--json` 时 stdout 为 `{"signed": false, "errors": [...]}`；人类模式错误在 stderr：`error: cannot sign: ...`）。
- 私钥文档无效（schema/schemaVersion/算法不对、seed 或公钥格式错、`publicKey` 与 seed 推导不符、`keyId` 不符）→ **exit 1**，不写签名（同样输出 `signed:false` 报告）。
- 读文件失败（proof 或私钥缺失/不可读，IO 错）→ **exit 2**（stderr `error:`；stdout 不输出报告）。
- 成功 exit 0：写签名 JSON；默认输出 `<PROOF.json>.sig.json`（如 `proof.json.sig.json`；`--out` 可改，原子写、自动建父目录）。**不改 proof 文件**；`--out` 指向 proof 文件本身会被拒绝（exit 2）。
- 同一 proof + 同一 key → Ed25519 确定性签名，输出逐字节相同。
- `--json` 成功时 stdout 与写出的签名文件逐字节相同（pretty JSON + 换行）。

**`verify`（带签名参数）**
- 两个参数必须同时给出：`--signature` 缺 `--public-key`、或反之 → clap 用法错误 **exit 2**（不会把签名文件内嵌公钥当作已验证身份）。
- 先做原 self-integrity 检查，再用**调用方显式给出的公钥**验签。公钥参数可以是 keygen 生成的 `.pub.json`，也可以是命令行上的 64 hex 公钥。
- 退出码：**0** = proof 合法且签名验证通过；**1** = proof 无效/被改，或签名文件内容无效、与 proof 不绑定、公钥不匹配、Ed25519 验签失败、公钥文档无效；**2** = proof / 签名 / 公钥文件不可读、缺伴随 flag、IO/用法错误。
- `--json` 报告 = 旧字段（`valid/errors/proofHash/computedProofHash/hashMatches/note`）+ `signature` 块：

```json
"signature": {
  "present": true,
  "verified": true,
  "algorithm": "ed25519",
  "keyId": "sha256:<64 hex of the explicit public key>",
  "publicKey": "<64 hex of the explicit public key>",
  "proofHash": "<signature.proofHash>",
  "matchesProofHash": true,
  "publicKeyMatches": true,
  "errors": [],
  "note": "verified only against the --public-key explicitly supplied by the caller; the publicKey embedded in the signature file is never trusted as identity."
}
```

  - `signature.verified` 只有在 proof 自检通过且所有签名检查通过时才为 true；顶层 `valid` = self 错误为空 && signature 错误为空；签名错误在顶层 `errors` 里以 `signature: …` 前缀追加。
  - `signature.keyId` / `signature.publicKey` 是**显式公钥**的值（不是从签名文件里抄的）；`signature.errors` 是签名侧的具体错误列表。
  - `note` 改为签名版（`SIGNED_VERIFY_NOTE`）：明确「against the EXPLICITLY SUPPLIED public key」+ 不证明身份/时间、不重验。人类输出多一行 `signature: verified (ed25519, keyId sha256:…)` 或 `signature: not verified (ed25519, keyId …)`。
- **无签名参数的 verify 行为、输出字段/`note`、退出码完全不变**（JSON 报告不出现 `signature` 字段）。
- verify 仍不访问仓库、不重算 artifacts、不重跑任何东西；也不会判断公钥是否「可信」。

示例（摘要）：

```console
$ atlas proof keygen --out keys/alice.json --json
{ "generated": true, "algorithm": "ed25519", "publicKey": "…", "keyId": "sha256:…",
  "privateKeyFile": "keys/alice.json", "publicKeyFile": "keys/alice.pub.json", "privateKeyPrinted": false, … }
$ atlas proof sign change-proof.json --key keys/alice.json
Change Proof signed - change-proof.json
  signature file: change-proof.json.sig.json
  algorithm: ed25519
  keyId: sha256:…
  proofHash: …
  …
$ atlas proof verify change-proof.json --signature change-proof.json.sig.json --public-key keys/alice.pub.json
Proof OK - change-proof.json
  proofHash: …
  signature: verified (ed25519, keyId sha256:…)
  self-integrity + optional Ed25519 signature: … EXPLICITLY SUPPLIED public key … does NOT prove the signer's identity …
```

### 9.2 文件格式

**私钥 JSON**（`keygen --out`；`schema: "autoatlas.ed25519_private_key"`，`schemaVersion: "1"`，`algorithm: "ed25519"`）：

```json
{
  "schema": "autoatlas.ed25519_private_key",
  "schemaVersion": "1",
  "algorithm": "ed25519",
  "privateKey": "<64 hex = 32-byte Ed25519 seed>",
  "publicKey": "<64 hex = 32-byte Ed25519 public key>",
  "keyId": "sha256:<sha256 hex of the 32 raw public-key bytes>",
  "note": "PRIVATE KEY MATERIAL: … keep this file secret …"
}
```

**公钥 JSON**（`keygen --public-out`；`schema: "autoatlas.ed25519_public_key"`）：

```json
{ "schema": "autoatlas.ed25519_public_key", "schemaVersion": "1", "algorithm": "ed25519",
  "publicKey": "<64 hex>", "keyId": "sha256:<64 hex>" }
```

`--public-key` 接受：keygen 的公钥 JSON（必须有 `publicKey`；若出现 `algorithm`/`schema`/`keyId` 必须与公钥 bytes 一致；`keyId` 必须等于 sha256(publicKey bytes) 的 `sha256:` 形式）或直接 64 hex；最小 `{ "publicKey": "<64 hex>" }` 也接受。把**私钥 JSON** 当 `--public-key` 传入会被明确拒绝（exit 1）。

**签名 JSON**（`sign` 输出；`schema: "autoatlas.change_proof_signature"`，`schemaVersion: "1"`，`algorithm: "ed25519"`）：

```json
{
  "schema": "autoatlas.change_proof_signature",
  "schemaVersion": "1",
  "algorithm": "ed25519",
  "proofHash": "<proof.proofHash: 64 lowercase hex>",
  "publicKey": "<64 hex>",
  "keyId": "sha256:<64 hex>",
  "signature": "<128 hex = 64-byte Ed25519 signature>",
  "message": "<136 hex = the 68 signed bytes; see 9.3>",
  "note": "Ed25519 signature over the domain-separated proofHash only …"
}
```

读取时 `keyId` / `message` / `note` 可选；`message` 若存在必须等于按 `proofHash` 重算的签名字节；`keyId` 若存在必须与公钥 bytes 的 sha256 一致。生成时 `keyId` / `message` / `note` 总是写入。

### 9.3 签名字节规范（domain separation）与 keyId

- `SIGNATURE_DOMAIN = b"autoatlas.change_proof.signature.v1\0"`：ASCII 35 字节 + 1 个 NUL = **36 字节**（Rust 常量 `autoatlas::proof::SIGNATURE_DOMAIN`）。
- 被签名 message **恰好 68 字节**：`SIGNATURE_DOMAIN || raw32(proofHash)`，其中 `raw32(proofHash)` 是 64 位 hex `proofHash` 解码出的 32 个原始字节（**不是** 64 个 ASCII hex 字符）。可调用 `autoatlas::proof::signature_message(proofHash)` 得到同一字节串。
- 签名算法：`ed25519`（crates.io `ed25519-dalek 2.2.0`，`SigningKey::sign`）；验证用 `VerifyingKey::verify_strict`。
- `keyId = "sha256:" + lowercase_hex( sha256( 32 raw public-key bytes ) )`（**不是**对 hex 字符串的 sha256，也不是对 proof 的哈希）。
- **独立复算**（不需要本工具的 verify 代码）：
  1. `proofHash = proof.proofHash`（应等于按 §3 canonical 重算的值；本工具自检时一起验）；
  2. `msg = b"autoatlas.change_proof.signature.v1\0" + bytes.fromhex(proofHash)`；
  3. 用你信任的公钥（32 字节）对 `(msg, bytes.fromhex(signature.signature))` 做 Ed25519 验证（严格/非允许小阶）；
  4. 检查 `signature.proofHash == proofHash`、`signature.publicKey == 你的公钥 hex`、`signature.keyId == "sha256:" + sha256(pubkey_bytes).hexdigest()`；
  5. `signature.message`（若存在）应等于 `msg.hex()`。

### 9.4 信任模型（必须读）

- **签名证明什么**：持有与所给公钥对应的私钥的人，对这份 proof 的 `proofHash` 签过名（且 proof 自检通过、签名与 proofHash/公钥绑定）。`proofHash` 覆盖整个 proof body，所以任何 body 改动（即使重算 `proofHash`）都会让旧签名失配。
- **不证明什么**：签名者身份、组织归属、签名时间、签名时 proof 是否真的「正确/安全」、记录事实真假。`verified` 仍是 §4 的 recorded-pass 规则。
- **公钥必须带外可信**：`verify` 只信调用方显式给出的 `--public-key`；它不会、也无法判断这把公钥属于谁。若攻击者能同时替换 proof、签名和公钥，验签仍会「通过」——所以必须通过你信任的渠道获得公钥（或指纹）。
- **私钥泄露 = 可任意签名**：任何拿到私钥文件的人都能为任意 `proofHash` 生成有效签名；没有撤销/吊销/多签机制。
- **没有时间戳 / 透明日志**：proofHash、签名文件、key 文件都不含可信时间；不能证明「何时签的」或「曾经公开存在过」。没有透明日志、没有第三方审计、没有身份绑定（无 PKI/DID）。
- **不防同时替换三件套**：验签成功只说明「用你给的那把公钥验过了」，不是「来源已验证」。
- **不重验事实**：与旧行为一致——verify 不访问仓库、不重算 artifacts、不重跑 agent/命令/assess。

### 9.5 仍未实现（G-03 余下缺口）

- 公钥分发与信任 / 身份绑定（key → 人/组织的可信映射）；密钥撤销、轮换、多签、门限签名；
- 透明日志 / 公开可审计的签名记录、第三方独立审计；
- 可信时间戳（如 RFC 3161）或签名时间证明；
- 在线公钥目录 / 证书链 / PKI / DID；
- 签名**不**重新验证 proof 记录的事实，也不读仓库/artifacts 重算；**独立离线验证器已提供**（`scripts/verify_proof.mjs`，Node.js 标准库的第二个实现，见 [`docs/VERIFY_PROOF.md`](VERIFY_PROOF.md)），但它只做 canonical hash + 签名 + 白名单信任，不重验事实；第三方独立审计、托管验证/重放验证仍未实现；
- 因此**不能**把现状写成「G-03 已解决 / 可信证明完成」——目前只是**可选** Ed25519 签名 + 显式公钥自校验 + 独立离线验证器，余下缺口如上。

> **独立离线验证器（Node.js 标准库，第二个实现）**：`scripts/verify_proof.mjs` 用 `node:crypto`（OpenSSL）独立重算 canonical `proofHash`、验证 Ed25519 签名，并按 `--public-key` / `--allowed-keys` 白名单判断信任；`node scripts/test_verify_proof.mjs` 用 [`examples/change-proof-verification/`](../examples/change-proof-verification/README.md) 中由 Rust 真实生成/签名的 fixtures 做交叉自测（281 assertions）。命令、文件格式、信任规则、退出码与和 Rust 验证器的差异见 [`docs/VERIFY_PROOF.md`](VERIFY_PROOF.md)（[English](en/VERIFY_PROOF.md)）。它不重验事实，也不解决公钥分发信任 / 身份 / 撤销 / 透明日志 / 时间戳。
