# AutoAtlas 证据链（Evidence Chain）— `atlas evidence`

> 状态：plan v3.0 / A3 已实现（`src/evidence.rs`、`atlas evidence`、`tests/evidence.rs`）；**B3 已接入真实 rewrite before/after 证据快照**（新 run）：`atlas evidence --run` 对有完整 `attempts[].before/after` 的 attempt 生成 `attempt_before_after` comparison，旧 run 仍走原有 `attempt_sequence` 回退。
> 本文档描述**当前代码实际输出**的 `autoatlas.evidence` schema v1；未实现的能力明确标为「未做 / 后续」。
> 相关：`plan.md` §3.2 / §4 A3、`docs/ARCHITECTURE.md`、`docs/AUTO_REWRITE.md` §7.1.1（`EvidenceSnapshot` 字段与采集语义）。

## 1. 一句话

`atlas evidence` 是**只读投影器 / 汇报器**：把已经存在的
`.autoatlas/assessment.json`、`.autoatlas/project.map.json`（以及可选的一次
`.autoatlas/runs/<id>/run.json`）投影成一份确定性的
`EvidenceBundle`，把「模块 → finding → 证据事件」和「一次 rewrite 的 attempt
记录」串成可审计的链条。B3 起，新 run 的完成 attempt 可携真实 `before`/`after`
`EvidenceSnapshot`，comparisons 直接使用记录值（旧 run 无快照则回退 adjacent attempt fields，不补造）。

- **不运行 agent，不执行 `quality.yaml` 里的 commands，不重新分析源码，不重新计算 verdict。**
- **不写 `assessment.json` / `project.map.json` / `run.json`，也不会自动写
  `.autoatlas/evidence.json`**。唯一的写操作是用户显式给出的 `--out <file>`。
- **不因 `BLOCKED` / `UNKNOWN` 返回非零**：只要成功产出 bundle 就 exit 0；缺输入 /
  坏输入 / 写输出失败才是 exit 2（`main` 统一打印 `error: ...` 到 stderr）。
- 不是新的事实来源：删掉投影随时可由旧 artifacts 重新生成；旧 artifacts 仍然是唯一事实来源。

## 2. 命令与退出码

```text
atlas evidence [PATH] [--json] [--out <file>] [--run <id>]
```

| 参数 | 含义 |
|---|---|
| `PATH` | 项目根目录，默认 `.`（与 `audit` / `assess` 一致） |
| `--json` | 把 `EvidenceBundle` 以 pretty JSON 打到 stdout（单个合法 JSON 文档 + 末尾换行） |
| `--out <file>` | 把同一份 pretty JSON 写到文件（自动创建父目录；文件以换行结尾）。**唯一写操作**。相对路径按调用时 cwd 解析 |
| `--run <id>` | 额外读取 `.autoatlas/runs/<id>/run.json`，投影该 run 的 attempts 与 comparisons：有完整 `before`/`after` 快照的 attempt → `attempt_before_after`（真实记录值）；旧 run / 无完整快照 → 相邻 attempt 字段的 `attempt_sequence` 回退。`<id>` 必须是 `runs/` 下的单个目录名（不允许 `/`、`\`、`:`、`..`） |

输出组合：

| 调用 | stdout | 文件 |
|---|---|---|
| `atlas evidence PATH` | 人读摘要（`Verdict:` / `Modules:` / `Findings:` / `Evidence:` / `Gaps:` 等计数 + 缺口与模块列表） | 无 |
| `atlas evidence PATH --json` | pretty JSON | 无 |
| `atlas evidence PATH --out f` | 人读摘要 | `f` = pretty JSON |
| `atlas evidence PATH --json --out f` | pretty JSON | `f`，与 stdout **逐字节相同** |

退出码：

| 码 | 条件 |
|---|---|
| `0` | 成功产出证据。**无论 `verdict` 是 `BLOCKED` / `UNKNOWN`**，都是 0（汇报器，不是门禁） |
| `2` | `.autoatlas/assessment.json` 缺失或非法/不兼容；`project.map.json` 缺失或非法/不兼容；`--run` 指定的 `run.json` 缺失或非法；`--run` id 非法；`--out` 写失败；序列化失败（实际不会发生） |

出错时 stdout 不输出半截 JSON（bundle 先构建、`--out` 先写成功，之后才写 stdout）。

### 示例

下面的时间是示意值：`generatedAt` 始终复制当时 `assessment.generatedAt`，重跑 `audit` 会刷新它，
但只重跑 `evidence` 不会。

```console
$ atlas audit examples/polyglot-demo --json     # 先有 artifacts；退出码 1（BLOCKED），但已写入 .autoatlas
$ atlas evidence examples/polyglot-demo --json  # 退出码 0
{
  "schemaVersion": "1",
  "kind": "autoatlas.evidence",
  "generatedAt": "2026-12-31T15:51:59Z",
  "repo": { "name": "polyglot-demo" },
  "subject": { "kind": "audit", "path": "." },
  "verdict": "BLOCKED",
  "nodes": [
    { "id": "root", "kind": "audit", "label": "polyglot-demo", "status": "blocked",
      "childIds": ["mod:cpp/include/auth", "..."], "evidenceIds": ["gate:verdict"] },
    { "id": "mod:cpp/include/auth", "kind": "module", "label": "cpp/include/auth",
      "path": "cpp/include/auth", "status": "pass", "childIds": [], "evidenceIds": [] },
    "..." 
  ],
  "evidence": ["..."],
  "comparisons": [],
  "gaps": ["..."],
  "unknowns": ["..."]
}
```

人读摘要（demo，`--run` 之前）：

```text
AutoAtlas Evidence - polyglot-demo
  Verdict: BLOCKED
  Subject: audit
  Modules: 15 (blocked 4, advisory 1, pass 10, unknown 0, not_run 0)
  Findings: 9 (blocked 8, advisory 1)
  Evidence: 10 event(s) (gate_verdict 1, static_finding 9)
  Comparisons: 0
  Gaps: 1
  Generated at: 2026-12-31T15:51:59Z
Gaps:
  - [verification_incomplete] Verification evidence is incomplete (strict=false): reasons=[no required command gate is configured; verification evidence is incomplete]; missingRequired=[]; evidenceComplete=false. Missing coverage is reported, not treated as a pass.
Modules:
  - [pass] cpp/include/auth (0 finding(s))
  ...
```

带 `--run` 时，human 输出额外有 `Attempts: N` 与每行 `- [status] Attempt N`。

> 不要将 `--out` 指向 `assessment.json` / `project.map.json` / `run.json`：
> 它是显式写入目标，本工具不会阻止用户覆盖自己的输入文件。

## 3. 输入 / 来源

| 输入（相对项目根） | 必需性 | 投影成什么 | 说明 |
|---|---|---|---|
| `.autoatlas/assessment.json` | 必需（缺失 → exit 2，提示先 `atlas audit` / `atlas assess`） | `verdict`、`repo`、`generatedAt`、`unknowns`、gate verdict、findings、executedChecks、verification gaps | 用 `model::Assessment` 反序列化；旧 assessment 缺少 `executedChecks` / `verification` 时由既有 `serde(default)` 读成空，不视为坏 JSON |
| `.autoatlas/project.map.json` | 必需（缺失 → exit 2，提示先 `atlas analyze` / `atlas audit`） | module 节点、finding → module 归属 | `modules[]` 生成真实 module 节点；`files[].module`（以及 `modules[].files` 兜底）用于把 finding 归到模块 |
| `.autoatlas/runs/<id>/run.json` | 仅 `--run <id>` 时读取；缺失/坏 → exit 2 | `attempt` 节点、`attempt` 证据事件、comparisons（有完整 before/after 快照→`attempt_before_after`；否则 legacy `attempt_sequence`）、缺失 verdict 的 gaps | 用**宽松的最小视图**读取，只读取下文列出的字段；其它字段忽略。不带 `--run` 时**完全不读** `runs/` |
| `--out <file>` | 可选 | 输出文件 | 唯一写操作 |

不读取 / 不执行：`quality.yaml` 里的命令不会被本命令执行（只投影 assessment 里**已经执行并记录**的
`executedChecks`）；agent 不会被启动；不会读 prompt / log 文件内容（只把 run.json 的
`promptFile` / `logFile` 文件名字符串原样带出）；不会直接解析 `assessment.sarif`（SARIF 结果只有在旧
assessment 中已经是 finding 时才投影）。

路径约定：产物内**不嵌绝对路径**。`subject.path` 恒为 `"."`；`sourcePath` / `path` 使用 artifacts 里
记录的相对路径（POSIX 风格，如 `cpp/src/billing/invoice.cpp`、`.autoatlas/assessment.json`）。

## 4. Schema `autoatlas.evidence` v1

JSON 一律 **camelCase**；`schemaVersion` 为字符串 `"1"`；`kind` 为 `"autoatlas.evidence"`。
可选字段为 `null` 或未记录时**省略**（不输出 guessed 默认值）。所有数组字段始终存在（可为空）。

### 4.1 顶层 `EvidenceBundle`

| 字段 | 类型 | 说明 |
|---|---|---|
| `schemaVersion` | string | 恒 `"1"` |
| `kind` | string | 恒 `"autoatlas.evidence"` |
| `generatedAt` | string | **复制 `assessment.generatedAt`**；不是投影时的 `now()`。因此同一 artifacts 字节 → 同一输出字节 |
| `repo` | `RepoRef` | `{ name, commit? }`；`name` = `assessment.repoName`，`commit` = `assessment.commit`（为空/缺失则省略） |
| `subject` | `SubjectRef` | `{ kind: "audit" \| "rewrite", path?: ".", runId?: "<--run id>" }`；不带 `--run` → `kind:"audit"`、无 `runId`；带 `--run` → `kind:"rewrite"`、`runId` 即 `--run` 参数。`path` 恒 `"."` |
| `verdict` | string | `assessment.verdict` 原样（`PASS` / `PASS_WITH_ADVISORY` / `BLOCKED` / `UNKNOWN`），**不重算**；带 `--run` 时也不被 run 结果替换 |
| `nodes` | `NodeAudit[]` | 层级节点，排序见 §6 |
| `evidence` | `EvidenceEvent[]` | 证据事件，按 `id` 升序 |
| `comparisons` | `Comparison[]` | 按 `id` 升序；无 `--run` 时 `[]`。`--run` 时：snapshot 优先（`attempt_before_after`，每个带完整 before/after 的 attempt 一条）；没有完整快照的 attempt 走 legacy `attempt_sequence`（与上一个 attempt 的已记录字段比较）。0 个 attempt 或 1 个 legacy attempt 时可为 `[]` |
| `gaps` | `Gap[]` | 证据链缺口，按 `id` 升序 |
| `unknowns` | string[] | **原样复制** `assessment.unknowns`（assessment 自己声明的未覆盖项）；保持 assessment 的顺序；不是 finding，也不是 gap |

### 4.2 `NodeAudit`

| 字段 | 类型 | 说明 |
|---|---|---|
| `id` | string | 稳定、确定性的节点 id（规则见 §4.6） |
| `kind` | string | `audit`（唯一根节点）、`module`、`finding`、`attempt` |
| `label` | string | root = repo name；module = `module.path`；finding = `"[ruleId] title"`；attempt = `"Attempt N"` |
| `path?` | string | module = module.path；finding = `finding.file`（若有，相对路径）；root / attempt / synthetic module 省略 |
| `module?` | string | **仅 finding 设置**：所属 module 节点 id（真实 module 或 `module:synthetic:unassigned`） |
| `status` | string | `pass` \| `advisory` \| `blocked` \| `unknown` \| `not_run`（规则见 §5） |
| `confidence?` | string | 预留；v1 不设置（assessment 没有逐 finding 置信度事实可投影） |
| `childIds` | string[] | 直接子节点 id（数组始终存在） |
| `evidenceIds` | string[] | 该节点直接引用的 `evidence[].id`（数组始终存在） |
| `before?` `after?` `review?` | object | 预留；v1 不设置。前后对比在 `comparisons[]`；人工审阅属于后续 B 阶段 |

各 kind 的 `evidenceIds` / `childIds` 约定：

| kind | `childIds` | `evidenceIds` |
|---|---|---|
| `audit`（`id: "root"`） | 所有 module 节点 id（按 id 升序），随后是 attempt 节点 id（按 run.json attempts 顺序） | `gate:verdict` + 所有 `command_check` 事件 id（升序、去重） |
| `module` | 归属该 module 的 finding 节点 id，升序 | `[]`（finding 的证据在 finding 节点上；gate/command 证据挂在 root 上） |
| `finding` | `[]` | 至少一条 `static_finding` 或 `sarif` 事件；若它是 command finding（`ruleId` 以 `command.` 开头）且能找到已执行的同名 `command_check`，再追加这些 `command_check` id（按 command id 顺序） |
| `attempt` | `[]` | `[ "<attempt 节点 id>:record" ]`（一条 `attempt` 事件） |

层级（唯一根，无环）：

```text
root (kind=audit)                         evidence: gate:verdict, command_check:*
 ├─ module (project.map)                  evidenceIds: []
 │   └─ finding (blocked | advisory)      evidenceIds: [static_finding | sarif, (command_check if command finding)]
 │        └─ evidence event: {id, kind, status, ruleId, fingerprint, severity, message, evidence, ...}
 ├─ module:synthetic:unassigned (optional)  ← 仅当有无归属 finding（如 command finding）
 │   └─ finding ...
 └─ attempt (only with --run)             evidenceIds: [attempt event]
```

> `module` 节点本身不重复列出其子 finding 的证据；消费方沿 `finding.evidenceIds` 下钻。
> root 是仓库级事实（verdict / command checks）的挂载点，不放在每个 module 上，避免「pass 模块展示 BLOCKED 证据」的误导。

### 4.3 `EvidenceEvent`

公共字段：

| 字段 | 类型 | 说明 |
|---|---|---|
| `id` | string | 稳定唯一 id（§4.6） |
| `kind` | string | 当前只产出：`gate_verdict`、`command_check`、`static_finding`、`sarif`、`attempt`。预留未产出：`prompt`、`human_review`、`diff` 等 |
| `status` | string | 各 kind 取值见下表；只表示已记录结果，不推断未测 |
| `summary` | string | 人类可读一句话摘要 |
| `sourcePath?` | string | finding：`finding.file`（若有）；gate / command_check：`".autoatlas/assessment.json"`；attempt：`".autoatlas/runs/<runId>/run.json"` |
| `ruleId?` | string | finding 的来源 ruleId（如 `boundary`、`cycles`、`sarif.TestLint.E001`、`command.must-fail`） |
| `commandId?` | string | 配置的 command id（command_check；以及 command finding 的 rule 证据） |
| `fingerprint?` | string | finding 指纹（assessment 的 `fingerprint`） |
| `hash?` | string | 预留，v1 **从不设置**（不伪造 hash） |
| `provenance` | string | `local`（assessment 派生的 gate/command/static/sarif）或 `agent`（attempt 事件）。`ci` / `human` 预留，当前不产出 |
| `recorded` | bool | 当前所有产出的事件都为 `true`（只投影 artifacts 里实际记录的事实）。缺失的事实不产生事件，而是 `gaps[]` / 省略字段 / `status:"unknown"` |
| `timestamp?` | string | assessment 派生事件的 `assessment.generatedAt`；attempt 事件的 `run.finishedAt`（见 §8） |

按 kind 的附加字段（其它 kind 不相关的字段省略）：

| kind | 附加字段 |
|---|---|
| `gate_verdict` | `verdict`（原始 verdict 字符串）、`blockingCount`、`advisoryCount`；`status` = 归一化 verdict（`blocked`/`pass`/`advisory`/`unknown`） |
| `static_finding` | `ruleId`、`fingerprint`、`severity`、`message`、`evidence`（assessment 的 excerpt；若 assessment 未记录则为显式占位 `"(no evidence excerpt recorded in assessment.json)"`，不编造）、`line?`、`dimension?`、`commandId?`（仅 command finding）；`status` = `blocked` / `advisory`（按 finding.blocking） |
| `sarif` | 同 `static_finding` 的字段。判定：`fingerprint` 以 `sarif:` 开头 **或** `ruleId` 以 `sarif.` 开头；`provenance` 仍为 `local`（表示经本地 assessment 导入的已记录事实，不断言原始 CI 来源） |
| `command_check` | `commandId`、`command`（配置命令行原文）、`exitCode`（可为 `null`→省略，如 timeout/无法启动）、`durationMs`、`required`；`status` 为已记录的原始 `pass` / `fail` / `timeout`；只来自 `assessment.executedChecks`（真正执行过的） |
| `attempt` | `verdict?`（原样）、`blocking?`（= `blockingCount`，数字计数，仅 attempt 事件使用该字段名）、`advisory?`（= `advisoryCount`）、`agentExitCode?`、`durationMs?`、`promptFile?`、`logFile?`、`timedOut?`、`attempt?`（attempt 编号）；`status` 归一化（§5） |

注意 `blocking` / `advisory` 在 **attempt** 事件里是**计数**；finding 节点/事件用 `status: blocked|advisory`
表达分类，不用这两个字段。

### 4.4 `Comparison`（B3 后两种 kind）

`id` 稳定、按 `id` 升序排序；`before`/`after` 的内容取决于 `kind`。

| 字段 | 类型 | 说明 |
|---|---|---|
| `id` | string | snapshot：`compare:attempt:<runId>:<number>:before-after`；legacy：`compare:attempt:<runId>:<prev>-><cur>`（冲突时 `~N`） |
| `kind` | string | `"attempt_before_after"`（B3 新 run 的真实快照，优先）或 `"attempt_sequence"`（旧 run / 无完整快照的相邻 attempt 回退） |
| `label` | string | snapshot：`"Attempt <N>: before vs after"`；legacy：`"Attempt <cur> vs Attempt <prev>"` |
| `before?` / `after?` | object | snapshot kind：**原样**是 run.json 中该 attempt 的 `before` / `after` `EvidenceSnapshot`（`verdict`、`blocking`、`advisory`、`findings[]`、`changedFiles`、`verificationComplete`；见 `docs/AUTO_REWRITE.md` §7.1.1）。legacy kind：键固定为 `attempt`、`status`、`verdict`、`blocking`、`advisory`；未记录的值为 `null`（不是猜测）。 |
| `notes?` | string | snapshot：说明这是真实记录的 before/after 快照（非推断）、before/after 的时点、changedFiles 是累计相对基准且无 patch 文本/逐文件状态。legacy：只比较两次 attempt 记录中都有的字段；该 attempt/run 未记录完整 before/after 快照，不推断 file diff。 |

- **snapshot 优先**：attempt 的 `before` 与 `after` 都是完整 `EvidenceSnapshot` → 生成一条 `attempt_before_after`，**不再**为该 attempt 生成 `attempt_sequence`。
- **legacy 回退**：旧 run（两字段都缺）或只有半份/不完整快照（缺 before/after、缺必需字段、类型不对、`verificationComplete:false`）→ 该 attempt 仍走原有相邻 attempt 的 `attempt_sequence`，只比较 attempt 字段。缺失的快照不会被补造。
- **可共存**：同一个 run 里，有完整快照的 attempt 出 snapshot comparison；没有的 attempt 仍可与前一个 attempt（无论前一个是否有快照）用已记录的 attempt 字段出 legacy `attempt_sequence`。
- **无 `diff` 字段**：两种 comparison 都不生成 `diff`/patch 文本；顶层 run 级 `changedFiles` / `fileChanges` / `status` / `stopReason` 不参与 projections（见 §8.3）。snapshot 的 `changedFiles` 是每个快照内记录的**累计**列表（不是逐 attempt 增量，也没有文件状态）。
- attempt 节点自身的 `before`/`after` 仍不设置（预留字段）；对比只放在 `comparisons[]`。
### 4.5 `Gap`

| 字段 | 类型 | 说明 |
|---|---|---|
| `id` | string | 稳定 id（见各 gap 说明；冲突时 `~N`） |
| `kind` | string | `verification_incomplete` \| `unassigned_finding` \| `attempt_verdict_missing` \| `attempt_verdict_unrecognized` |
| `message` | string | 人类可读解释，含判定所需事实 |
| `nodeId?` | string | 相关的 finding / attempt 节点 id；`verification_incomplete` 是 bundle 级，不设置 |

### 4.6 稳定 id 规则

| 对象 | id 规则 |
|---|---|
| root | `root` |
| module（来自 project map） | 直接使用 `project.map.json` 的 `module.id`（demo 为 `mod:cpp/src/billing` 这类） |
| synthetic module | `module:synthetic:unassigned`（仅当至少一个 finding 无法归属时出现） |
| finding 节点 | `finding:<assessment finding.id>`（`finding.id` 是 `F-<short hash(fingerprint)>`，assessment 生成时已确定）；若重复则按确定排序依次得到 `~2`、`~3`… 后缀 |
| finding 的 rule 证据 | `<finding 节点 id>:static`（非 SARIF）或 `<finding 节点 id>:sarif`（SARIF） |
| gate verdict | `gate:verdict` |
| command_check | `command:<executedCheck.id>`；同一 id 多次执行（异常输入）时后续为 `command:<id>~2`… |
| attempt 节点 | `attempt:<--run id>:<number>`；`number` 取 attempt 的 `attempt` 字段，缺失则取 `index+1`；重复则 `~2`… |
| attempt 证据 | `<attempt 节点 id>:record` |
| gap | `gap:verification-incomplete`、`gap:unassigned-finding:<finding node id>`、`gap:attempt-verdict-missing:<runId>:<number>`、`gap:attempt-verdict-unrecognized:<runId>:<number>`（重复时 `~N`） |
| comparison（snapshot） | `compare:attempt:<runId>:<number>:before-after`（重复时 `~N`） |
| comparison（legacy） | `compare:attempt:<runId>:<prev>-><cur>`（重复时 `~N`） |

没有任何随机数、时间戳 id 或基于输出顺序（除上面明确的确定性排序）的编号；同一 artifacts 字节重跑 id 稳定。

## 5. 状态规则

| 节点/事件 | `status` 规则 |
|---|---|
| root | `verdict_status(assessment.verdict)`：`BLOCKED`→`blocked`、`PASS`→`pass`、`PASS_WITH_ADVISORY`→`advisory`、`UNKNOWN`→`unknown`；不认识的值 → `unknown`（**绝不 → pass**） |
| module | ① 任一子 finding `blocked` → `blocked`；② 否则任一子 finding `advisory` → `advisory`；③ 否则若 `assessment.verdict == "UNKNOWN"` → `unknown`；④ 否则 `pass` |
| finding | `assessment finding.blocking == true` → `blocked`；否则 → `advisory`（即使 severity 是 high） |
| finding 的 rule 证据 | 与 finding 节点一致（`blocked` / `advisory`） |
| gate_verdict | 同 root 的归一化 verdict |
| command_check | 原始 `executedCheck.status`：`pass` / `fail` / `timeout` |
| attempt | `verdict` 归一化：`BLOCKED`→`blocked`、`PASS`→`pass`、`PASS_WITH_ADVISORY`→`advisory`、`UNKNOWN`→`unknown`；**无 verdict（`null`/缺失）或无法识别的值 → `unknown`**（不写 `pass`；并产生对应 gap）。大小写/首尾空白被容忍（trim + ASCII 大写后匹配） |

重要限定：

- module 的 `pass` / `advisory` 仅是**这个静态投影里没有（或有非阻断）finding**，不等于行为已被测试。
  `PASS` 的 assessment 仍可能在 `verification.strict=false` 下 `evidenceComplete=false`；这类未覆盖通过
  `gaps[]: verification_incomplete` 与 `unknowns[]` 明示。`UNKNOWN` 时无 finding 的 module 是 `unknown`。
- 本版本不产出 `not_run` 状态节点（无 attempt 就没有 attempt 节点；没有 verdict 的 attempt 归 `unknown`）。
- 没有「未测 ⇒ pass」的路径；无法从 artifacts 得出的字段被省略或用 `unknown` + gap 表示。

## 6. 确定性 / 排序

对同一组 artifact 字节，`atlas evidence` 的 stdout（以及 `--out` 文件）逐字节相同：

- `generatedAt` = `assessment.generatedAt`，不用 `now()`；`timestamp` 只取 artifact 里已有时间。
- 无绝对路径；`subject.path` 恒 `"."`。
- 排序：
  - `nodes`：`root` → 所有 module（含 synthetic，按 id 升序）→ 所有 finding（按 `id`，再 `fingerprint`、`file`、`line`、`ruleId`、`message` 升序）→ 所有 attempt（按 `run.json` attempts 数组顺序）。
  - `evidence`：按 `id` 升序（字符串字节序）。
  - `gaps`：按 `id` 升序；`comparisons`：按 `id` 升序。
  - module 的 `childIds`：按 finding 节点 id 升序；root 的 `childIds`：module 升序后接 attempt 顺序；root 的 `evidenceIds`：升序去重。
  - `unknowns`：原样保持 `assessment.unknowns` 顺序。
- `serde_json::to_string_pretty` 固定 2 空格缩进；`--json` 在 pretty JSON 后加一个换行（`println!`），`--out` 文件写入同样的 pretty JSON + `\n`，因此二者逐字节相等。

验收测试 `projection_is_byte_deterministic_and_never_modifies_artifacts` 断言两次运行 stdout 完全一致，
且 `.autoatlas` 整棵文件树的路径与字节在 `evidence` 前后完全不变；`run_projection...` 断言带 `--run` 时也确定。

## 7. `gaps[]` / `unknowns[]` 语义

`gaps[]` 是**证据链的缺口**（不是 finding，不改变 verdict）：

| kind | 产生条件 | `nodeId` | 说明 |
|---|---|---|---|
| `verification_incomplete` | `assessment.verification.evidenceComplete == false` **或** 存在 required command 未执行（`verification.missingRequired` ∪ (`requiredCommands` − `executedRequired`) 非空） | 无 | `message` 含 `strict=…`、`reasons=[…]`（来自 `assessment.verification.reasons`，空则 `(none recorded)`）、`missingRequired=[…]`（上述并集）、`evidenceComplete=…`。`id` 恒 `gap:verification-incomplete`。demo（strict=false、无 required command、`evidenceComplete=false`）因此有且仅有这一条 gap |
| `unassigned_finding` | 某 finding 无法归到 `project.map.json` 的真实 module：`file` 缺失/为空、不在 `files[]`/`modules[].files`、或其 `module` 解析不到 module id | finding 节点 id | 该 finding 不会丢：挂到 synthetic module `module:synthetic:unassigned`，同时每个这样的 finding 一条 gap；`message` 说明是有 file 无归属还是根本没有 file |
| `attempt_verdict_missing` | `--run` 的某 attempt 没有 `verdict`（字段缺失或 `null`） | attempt 节点 id | attempt 仍生成事件/节点（`recorded:true`，`status:"unknown"`），但没有 verdict 事实，不猜；`message` 说明「unknown, not pass」 |
| `attempt_verdict_unrecognized` | 某 attempt 的 `verdict` 是字符串但不属于四个已知值 | attempt 节点 id | 同样 `status:"unknown"` + gap，`message` 带原始值 |

`unknowns[]` 是 **`assessment.unknowns` 的逐字副本**（项目 / adapter 级声明，例如「只做了静态评估，未运行
build/typecheck/tests」「动态 import 可能漏检」）。v1 不把 unknowns 改成 gap，也不把 gaps 混进
unknowns；二者是不同层的披露，消费方都应展示。

证据覆盖要点：

- `gate_verdict` 是 assessment 已记录的 verdict 事实，`recorded:true`；不意味着全部行为被验证。
- `command_check` 只为 `assessment.executedChecks` 中**实际执行过**的检查生成；未执行的 required
  command 没有对应事件（不能编造 exitCode），由 `verification_incomplete` gap 说明。
- 当 assessment 没有 required 命令（demo）时，即使 `verdict` 是 `BLOCKED`，`evidenceComplete` 仍是
  false → 仍报告 `verification_incomplete`（证据不全与结论是否为 BLOCKED 是两回事）。
- 没有 `recorded:false` 的事件：v1 的 `evidence[]` 只投影已记录事实，缺失通过「没有事件 / 省略字段 /
  `status:"unknown"` + gap」表达。未来预占位事件（如未捕获的 prompt/diff）若要出现，必须
  `recorded:false` 或进 gaps，不得写成 pass。
- `hash`、`confidence`、node 的 `before`/`after`/`review` 是 schema 预留字段，v1 不设置。

## 8. `--run <id>`：attempt 投影与限制

### 8.1 读取方式（宽松的最小视图）

`--run <id>` 时读取 `.autoatlas/runs/<id>/run.json`，反序列化到私有 `RunView` / `AttemptView`：

- 顶层只消费：`finishedAt?`、`attempts?`（数组；缺失/`null` → 空数组）。
- 每个 attempt 只消费：`attempt?`、`verdict?`、`blockingCount?`、`advisoryCount?`、`agentExitCode?`、
  `durationMs?`、`promptFile?`、`logFile?`、`timedOut?`，以及 B3 的可选 `before?`、`after?`（原始
  `EvidenceSnapshot` 对象；仅用于验证并原样生成 `attempt_before_after` comparison，见 §8.3）。
- **未知字段全部忽略**（`schemaVersion`、`runId`、`status`、`exitCode`、`changedFiles`、`fileChanges`、
  `stopReason`、`finalVerdict`、`budget` … 都不参与投影）；缺失字段逐个默认（Option 为 None）。
  因此只含 `attempts` 的最小/旧 `run.json` 也能投影；已经绿的 run（`attempts: []` 或缺失）合法，
  只有 root + modules + findings，`comparisons: []`。
- **JSON 非法或字段类型不兼容（如 `attempts` 不是数组、`verdict` 是数字）→ exit 2**，stderr 指明
  `parse run record …` 与文件相对路径。
- `--run` id 只允许单个目录名：空、`.`、`..`、含 `/`、`\`、`:` 或控制字符 → exit 2（`invalid --run id`）。
- 只读 `run.json` 本身；**不读** `attempt-*.prompt.md` / `attempt-*.log` / workspace / 快照文件。`promptFile` /
  `logFile` 只是 run.json 中记录的文件名字符串；不检查对应文件是否存在，也不计算 prompt/log hash。B3 的
  before/after 快照不是独立文件，而是直接写在 `run.json` 的 `attempts[]` 内。

### 8.2 attempt 节点与事件

每个 attempt（按 `run.json` `attempts[]` 数组顺序）：

- 节点：`id: "attempt:<runId>:<number>"`、`kind:"attempt"`、`label:"Attempt <number>"`、`status` 按 §5、
  `childIds: []`、`evidenceIds:[<ev>]`，作为**顶层节点**同时列入 `root.childIds`（不另造 run 节点）。
- 事件：`id:"<node id>:record"`、`kind:"attempt"`、`status` 同上、`summary` 概况（缺失字段写
  `not recorded`）、`sourcePath:".autoatlas/runs/<runId>/run.json"`、`provenance:"agent"`、`recorded:true`、
  `attempt:<number>`，并带上实际存在的：`verdict`、`blocking`（= `blockingCount`，计数）、
  `advisory`（= `advisoryCount`，计数）、`agentExitCode`、`durationMs`、`promptFile`、`logFile`、`timedOut`。
  缺失的 Option 字段**省略**（例如 timed out 且没有 verdict 的 attempt 没有 `verdict` / `blocking`）。
- `timestamp` 取 `run.finishedAt`（若存在）；`AttemptRecord` 本身没有逐 attempt 时间戳，文档不暗示
  这是该 attempt 的精确开始/结束时间，只是包含它的 run 记录的完成时间。
- `--run` 时的 `subject` = `{kind:"rewrite", path:".", runId:"<--run 参数>"}`；`bundle.generatedAt` 仍取
  `assessment.generatedAt`，`bundle.verdict` 仍是 assessment verdict（不会被 run 结果替换）。
  `run.runId` 字段与 `--run` 参数不一致时**不校验**；`subject.runId` 是 `--run` 参数（目录名）。
- `attempt` 编号缺失时用 `index+1`；`attempt` 字段重复时节点 id 加 `~2`…（gap/compare id 同理）。

### 8.3 comparisons（B3：真实 before/after 优先，legacy 回退）

- **B3 新 run（有完整 `attempts[].before/after`）**：每个有完整 `EvidenceSnapshot` 对的 attempt 生成一条
  `attempt_before_after`：
  - `id = "compare:attempt:<runId>:<number>:before-after"`、`kind = "attempt_before_after"`、
    `label = "Attempt <number>: before vs after"`；
  - `before` / `after` = run.json 中该 attempt 的 `before` / `after` 对象**原样**（`verdict`、`blocking`、
    `advisory`、`findings[]`、`changedFiles`、`verificationComplete` …；不是重建的）；
  - `notes` 说明这是真实记录、before/after 的时点、`changedFiles` 是累计相对 run base，并且**不**生成
    `diff`/patch 文本/逐文件状态；
  - attempt 1 的 `before` 是初始 preflight（`changedFiles: []`）；attempt N>1 的 `before` 等于上一轮
    `after`；`after` 是该轮验证后的状态（见 `docs/AUTO_REWRITE.md` §7.1.1）；
  - 一个有完整快照对的 attempt **不再**生成进入它的 `attempt_sequence`；1 个带快照的 attempt 可以有 1 条
    comparison（不再是「attempts < 2 → []」）。
- **旧 run（无 before/after）/ 无完整快照的 attempt**：保持原有 `attempt_sequence` 行为不变：
  - 与**相邻前一个 attempt** 比较（第 2 个对第 1 个，第 3 个对第 2 个……）；`before` = 前一个 attempt 的
    已记录字段快照，`after` = 当前 attempt 的已记录字段快照，键固定
    `{attempt, status, verdict, blocking, advisory}`；缺失值为 `null`；
  - 旧 run 没有快照时，即使 `run.json` 有 run 级 `changedFiles` / `fileChanges`，也不推断、不伪造
    file diff / 改动文件对比；`notes` 明说这一限制（整个 run 都没有完整快照对时文案保持原样）。
- **可共存（混合 run）**：有完整快照对的 attempt 出 `attempt_before_after`；没有完整快照对的 attempt 仍按
  上面的 legacy 规则出 `attempt_sequence`（与上一个 attempt 的已记录字段比较，无论上一个是否出了 snapshot
  comparison）。没有完整快照对且没有前一个 attempt 时不出 comparison（不补造）。
- **完整性判定**（B3 `complete_snapshot`）：snapshot 必须同时有 `verdict`（string）、`blocking`（number）、
  `advisory`（number）、`findings`（array，每项至少有 `fingerprint`/`ruleId`/`severity`/`blocking`）、
  `changedFiles`（string 数组）。`verificationComplete` 可省略（视为完整），但显式 `false` → 不完整。
  `before`/`after` 任一缺失或任一不完整 → 该 attempt 按 legacy 回退；**绝不**补字段、不把半份快照当证据、
  不用不完整快照的文件列表。不完整不是解析错误（只有已知字段类型不兼容才 exit 2）。
- **不补造**：两种 comparison 都没有 `diff` 字段；画布/投影中的文件级 patch、逐路径 added/modified/deleted
  仍不生成（见 §8.4）。
- 0 个 attempt，或只有单个 legacy attempt → `comparisons: []` 是预期行为（human 输出 `Comparisons: 0`）。
### 8.4 未做（属于后续 B/C，不在 A3）

- 画布节点徽标 / 可折叠证据链 / 检查器 UI（B1/B2）；
- B3 **已做**：rewrite 记录真实 before/after `EvidenceSnapshot`（verdict、counts、finding 摘要、累计
  changedFiles），并在 `--run` comparisons 中输出；仍**未做**：逐文件 patch/diff 文本、逐路径
  added/modified/deleted 状态、依赖边界或 prompt hash 的前后对比，以及为旧 run 补画快照（旧 run 永远只能
  显示 legacy `attempt_sequence` / not_recorded，不能补画）；
- 人工审阅状态（`review: unreviewed|approved|rejected|needs_work`）、`.autoatlas/reviews.json`（B4）；
- 自动提示词草稿 / prompt 生成 / apply（C）；
- `prompt` / `human_review` / `diff` / `test` 事件类型目前只有 schema 语义规划，未产出；
- 不把投影缓存写入 `.autoatlas/evidence.json`（本版没有隐式写；调用方需要文件时用 `--out`）；
- 不做哈希校验 / 签名 / 证据真实性证明；只做旧 artifacts 的**忠实重排**。`hash` 字段保留但为空；
- 不直接读 `assessment.sarif` / prompt / log / workspace；不新增任何判定逻辑（verdict、status 由已有
  assessment/run 记录映射而来，聚合状态只是投影规则，不是新的 gate）。

## 9. 测试

`tests/evidence.rs`（14 个集成测试，直接运行编译出的 `atlas` 二进制；临时目录 fixture，不改仓库内 demo）：

| 测试 | 覆盖 |
|---|---|
| `demo_bundle_schema_hierarchy_and_statuses` | schema/kind/generatedAt/subject；15 modules、9 findings（8 blocked + 1 advisory）；module/finding status 规则；所有 `childIds`/`evidenceIds` 可解析；每个 finding 有 ruleId/fingerprint/severity/message/evidence；root 证据；排序；unknowns；无绝对路径 |
| `demo_reports_incomplete_verification_as_gap_not_pass` | demo `verification_incomplete` gap 的 reasons / missingRequired / evidenceComplete 文案；unknowns 独立 |
| `projection_is_byte_deterministic_and_never_modifies_artifacts` | 两次 `--json` 字节一致；`.autoatlas` 整树 byte/snapshot 不变（无隐式 evidence.json）；`audit --json` 输出不变（8 blocking / 1 advisory / 4 cycles / 4 boundary / 0 unresolved / 4 languages） |
| `out_file_equals_stdout_json_and_human_summary_has_counts` | `--out` 建父目录、文件 == stdout JSON；human 含 Verdict/Modules/Findings/Evidence/Gaps/Comparisons；`--out` 单独用时 stdout 仍是 human |
| `default_path_dot_projects_current_directory` | 默认 `PATH="."` |
| `missing_artifacts_exit_2_with_clear_hints` | 缺 assessment.json / project.map.json → exit 2、stdout 空、stderr 指引 `atlas audit`/`assess`/`analyze` |
| `corrupt_or_incompatible_json_exit_2` | 坏 JSON、`{}`、错误类型 map → exit 2、stdout 空、stderr 指明文件；恢复后 OK |
| `run_projection_maps_attempts_and_comparisons_without_fabricating_diffs` | 手写最小 run fixture（5 attempts：4 种 verdict + 无 verdict）→ 状态映射、attempt 事件字段、gaps、4 条相邻 comparisons 的 before/after、不把 changedFiles/fileChanges 变成 diff；带 `--run` 也确定 |
| `run_projection_uses_recorded_before_after_snapshots_with_legacy_fallback` | **B3 新增**。混合 run fixture（attempt1 有真实 before/after、attempt2 无快照、attempt3 有快照）：attempt1/3 各出一条 `attempt_before_after`（id/label 正确，`before`/`after` 与 run.json 记录**逐值相等**，notes 说明真实快照+累计 changedFiles、无 `diff` 字段）；attempt2 仍出 `attempt_sequence` 1→2（固定 5 键、前后 attempt/status/counts 正确、notes 说本 attempt 无完整快照对、no file diff）；无 attempt3 的 2→3 sequence；run 级 `changedFiles`/`fileChanges` 不泄漏进 comparisons；attempt 节点 before/after 仍不设置；重复运行 stdout 字节一致。 |
| `incomplete_snapshot_pairs_fall_back_to_attempt_sequence_without_fabrication` | **B3 新增**。4 attempts：legacy 无快照 / 只有 before / after 的 `verificationComplete:false` / before 缺 `changedFiles` → **零** `attempt_before_after`，3 条 `attempt_sequence`（1→2、2→3、3→4）固定旧键；不完整快照的 changedFiles 不出现在 bundle；notes 保持 legacy 限制。 |
| `run_flag_missing_invalid_and_unsafe_ids_exit_2` | 缺 run.json / 坏 run.json / `../escape` id → exit 2；零 attempt 的 already_green run 合法 |
| `no_run_flag_never_reads_run_directories` | 放坏 run.json 但不带 `--run` → 仍 exit 0 且输出与 baseline 相同、无 attempt/comparison |
| `command_gate_produces_command_check_evidence_and_synthetic_module` | 真跑 `atlas assess --run-commands`（required 命令 exit 3）→ `command_check` 字段（commandId/exitCode/durationMs/required/provenance local）、command finding 链接它、synthetic module + `unassigned_finding` gap、`verification_incomplete` 不误报 |
| `sarif_findings_project_to_sarif_events_and_stay_linked` | `atlas assess --sarif` 导入后 → finding 的 `sarif` 事件（kind/ruleId/fingerprint/provenance）并归属真实 module |

另有 `src/evidence.rs` 内 5 个纯函数单元测试（verdict 归一化绝不把 unknown→pass、module 状态优先级、
`unique_id`、run id 校验、路径规范化）。

本地验证命令：

```console
$env:Path = "$env:USERPROFILE\.cargo\bin;<mingw bin>;$env:Path"
cargo test --test evidence          # 14 passed
cargo test                          # 全量回归
cargo build --release
.\target\release\atlas.exe evidence examples\polyglot-demo --json
```

## 10. 文件 / 后续接入提示

| 文件 | 作用 |
|---|---|
| `src/evidence.rs` | schema 结构 (`EvidenceBundle` / `NodeAudit` / `EvidenceEvent` / `Comparison` / `Gap`)、`build_evidence(root, run_id)`、`to_pretty_json`、`render_text`、5 个单元测试；**B3**：`AttemptView.before/after` 原始快照、`complete_snapshot`/`snapshot_pair` 完整性校验、`attempt_before_after` comparisons 与 legacy `attempt_sequence` 回退/共存 |
| `src/main.rs` | 只新增 `Evidence` 子命令（`--json` / `--out` / `--run`）与其 match 分支；旧命令与旧输出未改 |
| `src/lib.rs` | 只新增 `pub mod evidence;` |
| `tests/evidence.rs` | 14 个 CLI 集成测试（B3 新增 snapshot comparisons + incomplete fallback 2 个） |
| `src/rewrite.rs` | **B3**：`EvidenceSnapshot` / `SnapshotFinding`（pub，serde camelCase）；`AttemptRecord.before/after: Option<EvidenceSnapshot>`（`#[serde(default, skip_serializing_if = "Option::is_none")]`）；每个完成验证的 attempt 真实采集 before/after（见 `docs/AUTO_REWRITE.md` §7.1.1） |
| `docs/EVIDENCE_CHAIN.md` | 本文档 |

后续消费方（B1 画布、Studio API 等）可以直接：
`autoatlas::evidence::build_evidence(root, run.as_deref())` 取强类型 bundle，或读 `--out` 的 JSON。
需要把人工审阅 / 新快照写成事实的，应在 B/C 阶段扩展旧 artifacts 与 schema（新字段默认/可选、修订号），
而不是在投影层伪造 `before` / `after` / `review`。
