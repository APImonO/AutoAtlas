# AutoAtlas MCP 工具参考

AutoAtlas 自带一个最小 MCP（Model Context Protocol）stdio server：`atlas mcp [--root <dir>]`，
提供 **13 个 `atlas_*` 工具**：

- **6 个原有项目 / 质量 / 提示词工具**（质量工具支持 `runCommands` / `sarifFiles` 显式 opt-in）；
- **4 个结构 / 历史工具**（R4c）：`atlas_compile_structure`、`atlas_get_structure_policy`、
  `atlas_list_plans`、`atlas_list_rewrite_runs`；
- **3 个只读消费工具**（G-06）：`atlas_get_evidence`、`atlas_get_change_proof`、
  `atlas_draft_auto_prompt`——分别复用 `atlas evidence`、`atlas proof`、`atlas auto-prompt`
  预览的只读核心投影，不写盘、不执行 agent / rewrite、不重跑 audit。

实现：`src/mcp.rs`。原始 stdio 测试：`tests/mcp_tools.rs`。结构策略与计划归档的底层语义见
[STRUCTURE_POLICY.md](STRUCTURE_POLICY.md) 与 [PLAN_VERSIONING.md](PLAN_VERSIONING.md)；
证据链、Change Proof 与自动 prompt 草稿的语义见
[EVIDENCE_CHAIN.md](EVIDENCE_CHAIN.md)、[CHANGE_PROOF.md](CHANGE_PROOF.md)、
[AUTO_PROMPT.md](AUTO_PROMPT.md)。

---

## 1. 启动与协议

```text
atlas mcp [--root <dir>]
```

| 项 | 说明 |
|---|---|
| `--root` | 默认 `.`。**所有**相对路径都以它为准：`sarifFiles`、运行记录、策略/计划文件、`git rev-parse HEAD` 等。服务端进程的当前目录不影响根目录解析。 |
| 传输 | stdin/stdout 上的 **newline-delimited JSON-RPC 2.0**：一行一个 JSON 对象，stdout 一行一个响应。 |
| 方法 | `initialize`、`ping`、`tools/list`、`tools/call`。未知方法返回 JSON-RPC 错误 `-32601`。 |
| 通知 | 没有 `id` 的消息（如 `notifications/initialized`）**不产生响应**。main 进程在 stdin EOF 后退出。 |
| 错误风格 | 工具级失败返回 `{"content":[{"type":"text","text":"Error: ..."}],"isError":true}`，不会杀死 server；后续请求仍会被处理。协议级失败（未知方法）才是 JSON-RPC `error`。 |
| 协议版本 | `initialize` 回显客户端给出的 `protocolVersion`（未给出时用 `2024-11-05`）；`serverInfo.name` 为 `autoatlas`。 |
| 工具结果 | 成功结果：`{"content":[{"type":"text","text":"<文本>"}],"isError":false}`。多数工具在 `text` 中放 pretty-printed JSON。 |

`initialize.instructions` 列出了 13 个工具、`atlas_compile_structure` 的副作用范围（仅
`.autoatlas/**`，不改源码/不启动 agent）、3 个只读消费工具（不写文件、不跑 agent/rewrite、
不重跑 audit），以及质量工具默认静态、`runCommands` / `sarifFiles` 需显式 opt-in 的语义。
`tools/list` 的 13 个工具名称清单应为（按 `tool_defs` 顺序）：

```text
atlas_get_project_map, atlas_get_dependency_graph, atlas_get_quality_passport, atlas_run_gate,
atlas_generate_task_prompt, atlas_generate_fix_prompt, atlas_compile_structure,
atlas_get_structure_policy, atlas_list_plans, atlas_list_rewrite_runs,
atlas_get_evidence, atlas_get_change_proof, atlas_draft_auto_prompt
```

**只读注解**：`tools/list` 中严格只读的 6 个工具——3 个结构/历史只读工具
（`atlas_get_structure_policy` / `atlas_list_plans` / `atlas_list_rewrite_runs`）与 3 个
G-06 消费工具（`atlas_get_evidence` / `atlas_get_change_proof` / `atlas_draft_auto_prompt`）——
带 MCP 标准 `annotations`：

```json
{"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false}
```

其余会写 `.autoatlas/**` 或可能执行 `quality.yaml` 命令的工具**不带** `readOnlyHint: true`。
注解只是给客户端的提示，不是权限控制；只读保证来自这些工具的实现（只调用读文件/读目录的
builder）。

> 客户端接入示例（任选其一）：Claude Desktop / Claude Code 的 MCP stdio 配置、或任何能启动
> 子进程并发换 newline-delimited JSON-RPC 的客户端，把 command 设为 `atlas`、args 设为
> `["mcp", "--root", "<项目绝对路径>"]`。**未在真实 Claude Code / Cursor 等客户端中做过端到端
> 实测**，见 §7。

---

## 2. 工具总表

「只读?」一列按**是否写文件/执行命令**判定；部分工具即使名为 `get_*` 也会写 `.autoatlas/**`
派生文件，因此并不严格只读，这里如实标注。

| # | 工具 | 参数 | 行为与副作用 | 只读? |
|---|---|---|---|---|
| 1 | `atlas_get_project_map` | 无 | 重新 analyze → 返回项目地图（模块、文件、导入、语言覆盖）。写 `.autoatlas/project.map.json` 等分析产物。 | 否（写 `.autoatlas` 派生文件） |
| 2 | `atlas_get_dependency_graph` | 无 | 重新 analyze → 返回模块级依赖图（节点、边、覆盖）。同样写分析产物。 | 否（写 `.autoatlas` 派生文件） |
| 3 | `atlas_get_quality_passport` | `runCommands?: boolean=false`；`sarifFiles?: string[]` | 运行 analyze + assess，返回完整 Quality Passport JSON。写评估产物（`assessment.json` / `assessment.sarif` / `passport.md` 等）。`runCommands=true` 会执行 `.autoatlas/quality.yaml` 配置的命令。 | 否（写评估产物；可选执行命令） |
| 4 | `atlas_run_gate` | 同上 | 运行 gate，返回 `verdict`、`blockingCount`、`blocking[]`、`unknowns`、`verification` 等摘要 JSON。默认静态、尊重 baseline；`runCommands` / `sarifFiles` 语义不变。写评估产物。 | 否（写评估产物；可选执行命令） |
| 5 | `atlas_generate_task_prompt` | `goal`（必填）；`modules?: string[]`；`scopes?: string[]`；`id?: string` | analyze 后生成受约束任务卡，写 `.autoatlas/prompts/<id>.md` / `.context.json` 与 `.autoatlas/tasks/<id>.yaml`；返回纯文本 prompt + `ARTIFACTS:` 行。 | 否（写 prompt 产物） |
| 6 | `atlas_generate_fix_prompt` | `id?: string`；`runCommands?: boolean=false`；`sarifFiles?: string[]` | 从当前 blocking gate findings 生成修复 prompt，写 prompt 产物；返回纯文本 prompt + `ARTIFACTS:`。无文件位置的 blocker（例如纯命令 blocker）无法定义 SCOPE 时返回 tool error，不虚构 scope、不写 prompt。 | 否（写 prompt 产物；可选执行命令） |
| 7 | **`atlas_compile_structure`** | `ops: StudioOp[]`（必填） | **有副作用**：走 `autoatlas::studio::compile_value`，重新分析并把策略 / prompt / 任务卡 / 计划归档 / 索引写入 `.autoatlas/**`；**不修改源码**，不执行 agent / rewrite / shell 命令。返回完整 `{plan, prompts, policy}` JSON（pretty）。 | 否（只写 `.autoatlas/**`） |
| 8 | **`atlas_get_structure_policy`** | 无 | 读 `.autoatlas/structure-policy.yaml` 并返回规范化策略 JSON；缺失或空白文件返回默认空策略；YAML 损坏 → tool error。 | **是** |
| 9 | **`atlas_list_plans`** | 无 | 读 `.autoatlas/structure-plans/index.json` 并原样返回数组；缺失 → `[]`；JSON/形状损坏 → tool error。 | **是** |
| 10 | **`atlas_list_rewrite_runs`** | `limit?: integer`（1..50，默认 10） | 扫描 `.autoatlas/runs/*/run.json`，返回按时间倒序的摘要数组；缺失 runs 目录 → `[]`；损坏的 run 记录 → tool error；`limit` 非法 → tool error（不 clamp）。**不会启动或恢复 rewrite**。 | **是** |
| 11 | **`atlas_get_evidence`** | `run?: string` | 只读返回证据链投影（`autoatlas.evidence` v1，与 `atlas evidence --json` 结构一致），只读现有 `.autoatlas/assessment.json` / `project.map.json`（可选 `run` 时再读 `.autoatlas/runs/<run>/run.json`）；不写盘、不重跑 audit/assess、不执行命令。缺 artifacts / run 不存在 / run id 不安全 → tool error。 | **是** |
| 12 | **`atlas_get_change_proof`** | `run?: string` | 只读构建 Change Proof（`autoatlas.change_proof` v1，与 `atlas proof --json` 相同），复用 `proof::generate_proof`；不写文件、不改 `run.json`/evidence、不跑 agent/命令、不重新 assess。`run` 省略时选最新 run（按 `startedAt`）；无 before/after 等缺口进 `gaps`/`limitations`，不伪造；`proofHash` 只是自完整性校验、**不是签名**。 | **是** |
| 13 | **`atlas_draft_auto_prompt`** | `id?: string`；`write?: boolean` | 只读预览 auto-prompt 草稿（`autoatlas.auto_prompt_draft` v1，与 `atlas auto-prompt . --json` 预览相同）；不写 `.autoatlas/auto/prompts`、不写 active prompts、不跑 agent/rewrite。`write:true`（及非布尔 `write`）→ tool error；clean/advisory-only 或无文件位置 blocker → tool error；缺证据 artifacts → tool error。 | **是** |

> 工具 3 / 4 / 6 的 `runCommands=true` 是显式 opt-in：它会执行
> `.autoatlas/quality.yaml` 中配置的命令。默认 `false`（静态 only）。没有会执行
> agent、rewrite 或任意命令的工具。
>
> 工具 7（`atlas_compile_structure`）是唯一新增的写盘型工具（只写 `.autoatlas/**`，不改源码）；
> 工具 11–13 是只读消费面：MCP **不提供**写草稿、批准草稿、启动 rewrite、写 proof 文件、
> 或执行 agent 的工具。`atlas_draft_auto_prompt` 的 `write:true` 会被明确拒绝（见 §3.7）。

---

## 3. 结构 / 历史工具详解

### 3.1 `atlas_compile_structure`（**有副作用**）

把 Studio 的结构操作（ArchOps）编译成确定性的结构计划、逐任务 prompt、任务卡与策略报告。
等价于 Studio 的「编译计划」后端 `studio::compile_value(root, &ops)`。

**参数**（`additionalProperties: false`，`required: ["ops"]`）

```json
{
  "ops": [
    {"type": "forbidEdge", "from": "ts/billing", "to": "ts/auth"}
  ]
}
```

`ops` 必须是对象数组；`type` 为判别字段，字段名遵循 Studio 契约的 camelCase：

| `type` | 必填字段 | 可选字段 | 作用 |
|---|---|---|---|
| `forbidEdge` | `from`, `to` | `note` | 禁止模块 `from` 依赖 `to`（模块引用可带 `mod:` 前缀/斜杠，会被规范化）。属于 policy op：写入策略；若有现存违规依赖则同时生成 boundary 任务。 |
| `allowEdge` | `from`, `to` | — | 允许的模块对例外（policy op：写策略，并移除同对 forbid）。不生成代码任务。 |
| `lockContract` | `module` | `note` | 锁定模块当前所有文件的内容哈希（policy op）。不生成代码任务。 |
| `renameModule` | `from`, `to` | — | 生成重命名模块任务（不改源码）。 |
| `extractModule` | `module`, `files`（string[]） | — | 生成抽取模块任务（不改源码）。 |
| `moveFile` | `file`, `toModule` | — | 生成移动文件任务（不改源码）。 |

未知/缺失字段、未知 `type`、`ops` 缺失或不是数组 → tool error（`isError: true`，文本以
`Error:` 开头）。语义上不成立但结构合法的 op（未知模块、无现存依赖等）不会报错，而是体现在
`plan.warnings` / `policy.warnings` 中（与 Studio 一致）。

**返回值**：`result.content[0].text` 是完整 `compile_value` 结果的 pretty JSON，形状：

```json
{
  "plan": {
    "schemaVersion": "0.2",
    "ops": [{"type": "forbidEdge", "from": "ts/billing", "to": "ts/auth"}],
    "tasks": [
      {
        "id": "T01",
        "title": "Remove forbidden dependency: ts/billing → ts/auth",
        "goal": "...",
        "scope": ["ts/billing/invoice.ts", "ts/auth/session.ts"],
        "dependsOn": [],
        "kind": "boundary"
      }
    ],
    "warnings": [],
    "summary": "1 task(s) from 1 op(s), 0 warning(s)",
    "planHash": "<64 位小写十六进制 SHA-256>",
    "baseCommit": "<可选：有 git 时为 HEAD 完整 hash>"
  },
  "prompts": [
    {"id": "T01", "title": "...", "prompt": "## ROLE ... 完整 prompt 文本 ...", "scope": ["..."]}
  ],
  "policy": {
    "changed": true,
    "forbidEdges": [{"id": "forbid:ts/billing->ts/auth", "from": "ts/billing", "to": "ts/auth"}],
    "allowEdges": [],
    "lockedContracts": [],
    "warnings": [],
    "policyFile": ".autoatlas/structure-policy.yaml"
  }
}
```

说明：

- `plan.planHash` 是 64 位小写十六进制 SHA-256（`structure::compute_plan_hash`，含固定 domain 标签；
  不含时间/绝对路径/prompt 文本）；`tasks[].id` 为 `T01`、`T02`…。
- `prompts[]` 与 `tasks[]` 一一对应、同序；`prompt` 是完整 prompt 文本，通常每个任务数 KB。
- `policy` 是 `PolicyApplyReport`：`changed` 仅在持久化规则集实际变化时为 `true`；
  `lockedContracts` 只给 `{module, files(数量), lockedAt?}` 摘要；`policyFile` 恒为
  `.autoatlas/structure-policy.yaml`。
- **响应可能很大**：服务端返回**完整** JSON 文本，不截断、不省略 prompt。仓库大或任务多时请给
  客户端预留足够消息大小/超时预算（见 §7）。
- `compile_value` 会重新 analyze 仓库；在有 git 的工作树中还会运行只读的
  `git rev-parse HEAD` 以记录 `baseCommit`（非用户配置命令）。

**写入的文件（全部在 `.autoatlas/**` 下，源码零修改）**

| 路径 | 说明 |
|---|---|
| `.autoatlas/structure-policy.yaml` | 仅 policy ops（`forbidEdge` / `allowEdge` / `lockContract`）且规则集确有变化时写/更新；重复同 ops 为字节级 no-op。 |
| `.autoatlas/structure-plan.json` | 「最新」计划，每次成功编译覆盖。 |
| `.autoatlas/prompts/Txx.md`、`Txx.context.json`、`.autoatlas/tasks/Txx.yaml` | 「最新」prompt / 上下文清单 / 任务卡，每次成功编译覆盖。 |
| `.autoatlas/structure-plans/<planHash>.json` | 不可变计划归档；该文件同时是「归档完整」标记。 |
| `.autoatlas/structure-plans/<planHash>/prompts/Txx.md`、`/tasks/Txx.yaml` | 首次编译该 hash 时写入的归档 prompt / 任务卡。 |
| `.autoatlas/structure-plans/index.json` | 计划历史索引：每个 hash 一条（`planHash`、`baseCommit?`、`taskCount`、`summary`、`compiledAt`），新→旧；同 hash 重编译不重复、不移动、不刷新 `compiledAt`。 |

不会写 `.autoatlas/runs/**`（不产生 rewrite 运行记录），不会改动 `quality.yaml` /
`baseline.json` / 源码文件。

错误情形：`ops` 缺失/非数组/非法 StudioOp（tool error）；`compile_value` 自身的 I/O 或解析错误
（例如既有 `index.json` 已损坏——不会被默默覆盖）也作为 tool error 返回。多文件写入不是跨文件
事务：若中途失败，可能留下部分已写产物（与 Studio 编译路径相同，见 §7）。

### 3.2 `atlas_get_structure_policy`（只读）

- 参数：无（`{}`；schema `additionalProperties: false`）。
- 读取 `autoatlas::policy::load_policy(root)` 并返回规范化后的策略 JSON：

```json
{
  "schemaVersion": "0.2",
  "forbidEdges": [{"id": "forbid:ts/billing->ts/auth", "from": "ts/billing", "to": "ts/auth"}],
  "allowEdges": [{"from": "ts/orders", "to": "ts/auth"}],
  "lockedContracts": [
    {"module": "ts/auth", "files": {"ts/auth/session.ts": "<sha256>"}, "lockedAt": "2026-..."}
  ]
}
```

- 文件缺失（或仅空白）→ 返回默认空策略：
  `{"schemaVersion":"0.2","forbidEdges":[],"allowEdges":[],"lockedContracts":[]}`，**不是错误**。
- 文件存在但 YAML 非法 → tool error（文本包含 `structure-policy.yaml`），不会当作空策略。
- 返回的是经 `canonicalize_policy` 规范化的视图（去重、按 from/to/module 排序）；不写任何文件。

### 3.3 `atlas_list_plans`（只读）

- 参数：无（`{}`；schema `additionalProperties: false`）。
- 直接读取并校验 `.autoatlas/structure-plans/index.json`：必须是 JSON 数组，返回其 pretty 文本，
  条目**原样**透传（不重排、不截断、无分页/无 limit）。索引由 `compile_value` 维护为新→旧。

```json
[
  {
    "planHash": "<64 hex>",
    "baseCommit": "<可选>",
    "taskCount": 1,
    "summary": "1 task(s) from 1 op(s), 0 warning(s)",
    "compiledAt": "2026-12-31T14:20:00Z"
  }
]
```

- 索引文件不存在 → `[]`（尚未编译过计划，不是错误）。
- JSON 非法、或顶层不是数组 → tool error（文本包含 `index.json` 与原因）。
- 只读索引，不验证索引条目对应的归档文件是否仍存在、也不校验 planHash 内容；可用
  `atlas_get_structure_policy` / 文件系统进一步核对。

### 3.4 `atlas_list_rewrite_runs`（只读）

读取已完成 rewrite 运行留下的 `.autoatlas/runs/<run-id>/run.json`，返回**摘要**数组。
**本工具不会启动、继续或修改任何 rewrite 运行**；AutoAtlas MCP 不暴露执行 rewrite 的工具。

**参数**

| 字段 | 类型 | 默认 | 约束 |
|---|---|---|---|
| `limit` | integer | `10` | 必须为整数且 `1 <= limit <= 50`。非法类型（字符串、小数、`null`、布尔）、`0`、负数、`>50` 一律 **tool error**（不 clamp、不静默改值）；错误文本为 `Error: argument "limit" must be an integer between 1 and 50...`。 |

**扫描与排序**

- 只扫描 `.autoatlas/runs/` 的**直接子目录**中存在的 `run.json`；非目录项（如散落文件）跳过。
- 没有 `run.json` 的子目录（例如仍在运行、只写了日志的 run）跳过；`.autoatlas/runs` 整体不存在
  → 返回 `[]`。
- 读取顺序先按目录名排序，保证行为确定。
- 排序：`startedAt` **字符串降序**；若记录缺少 `startedAt`（或为空），用 `finishedAt` 作为排序
  键；同一时间键时按 `runId` **升序**；排序完成后才应用 `limit`。
- 现有 `run.json` 的 `startedAt` / `finishedAt` 为 ISO-8601 UTC 字符串，字典序即时间序；若是
  自定义的非 ISO 字符串，则按字符串比较（见 §7）。
- 某个 `run.json` 不可读、JSON 非法或不是 JSON 对象 → **tool error**，错误文本包含该
  `run.json` 路径。宁可整体报错也不默默跳过损坏记录（避免把损坏历史显示成“更少”）。
- 每行摘要字段：

| 字段 | 来源 / 语义 |
|---|---|
| `runId` | 记录 `runId`；缺失/空 → 目录名 |
| `runDir` | 记录 `runDir`；缺失/空 → `.autoatlas/runs/<目录名>` |
| `status` | 记录 `status`（`passed` / `exhausted` / `already_green` / `error` / `violation` / `budget_exceeded`；缺失 → `null`） |
| `exitCode` | 记录 `exitCode`（缺失 → `null`） |
| `mode` | 记录 `mode`（`isolated` / `in-place`；缺失 → `null`） |
| `task` | 记录 `task`（缺失 → `null`） |
| `stopReason` | 记录 `stopReason`（缺失 → `null`） |
| `finalVerdict` | 记录 `finalVerdict`（缺失 → `null`） |
| `finalBlocking` | 记录 `finalBlocking`（缺失 → `null`） |
| `changedFiles` | 记录 `changedFiles` 数组**原样拷贝**（缺失/非数组 → `[]`） |
| `changedFileCount` | `changedFiles` 的条数 |
| `outOfScopeCount` | `outOfScopeFiles` 数组长度（缺失 → `0`） |
| `policyViolationCount` | `policyViolations` 数组长度（缺失 → `0`） |
| `restored` | 记录 `restored`（缺失 → `false`） |
| `startedAt` | 记录 `startedAt`；缺失 → `""` |
| `finishedAt` | 记录 `finishedAt`；缺失 → `""` |

不返回：`attempts`、`attempts[].scope`、日志/错误正文、`agentCmd`、`budget`、`scope`、
`fileChanges`、`provenance`、`warnings` 等完整记录内容。仅返回上表 16 个字段；其中
`changedFiles` 是唯一透传的数组（便于判断改动面），其余集合只给计数。

**示例响应**（单条摘要；实际返回按排序取前 `limit` 条）

```json
[
  {
    "runId": "run-2026-01-03-a",
    "runDir": ".autoatlas/runs/run-2026-01-03-a",
    "status": "violation",
    "exitCode": 1,
    "mode": "in-place",
    "task": "T01",
    "stopReason": "policy_tamper",
    "finalVerdict": "BLOCKED",
    "finalBlocking": 2,
    "changedFileCount": 0,
    "changedFiles": [],
    "outOfScopeCount": 3,
    "policyViolationCount": 1,
    "restored": true,
    "startedAt": "2026-01-03T00:00:00Z",
    "finishedAt": "2026-01-03T00:05:00Z"
  }
]
```

### 3.5 `atlas_get_evidence`（只读）

读取 AutoAtlas 证据链的只读投影：只读**已经存在**的 `.autoatlas/assessment.json` 与
`.autoatlas/project.map.json`（可选再读一个 run），不写任何文件、不触发 audit/assess/analyze、
不执行命令或 agent。输出是 `autoatlas.evidence` schema v1，与 `atlas evidence . --json` 结构相同
（解析后的 JSON 值一致；pretty 文本的键顺序/空白不保证逐字节相同）。

**参数**（`additionalProperties: false`）

| 字段 | 类型 | 说明 |
|---|---|---|
| `run`（可选） | string | 可选 rewrite run id，对应 `.autoatlas/runs/<runId>/run.json`。必须是一个安全的单目录名（不含 `/`、`\`、`:`、`..` 或控制字符；`evidence::validate_run_id` 校验）。省略或 `null` → 只投影当前仓库证据（不读任何 run）；字符串首尾空白会被 trim，空串/非字符串 → tool error。 |

**返回字段**：`schemaVersion`（`"1"`）、`kind`（`"autoatlas.evidence"`）、`generatedAt`、`repo`、
`subject`、`verdict`、`nodes`、`evidence`、`comparisons`、`gaps`、`unknowns`。
带 `run` 时追加该 run 的 `attempt` 节点/事件（有完整 before/after 快照时还会出现 comparisons）。

**只读边界**：只调用 `autoatlas::studio::evidence_value(root, run)` → `evidence::build_evidence`
（只 `fs::read` 现有 artifacts）；不创建/修改任何文件，不重跑分析或评估，不执行配置命令。

**错误**（均为 `isError: true` 的 tool error，server 继续服务）：

- 缺 `.autoatlas/assessment.json` 或 `.autoatlas/project.map.json` → 文本点名缺失 artifact，并提示
  先运行 `atlas audit .` 或 `atlas assess .`（MCP 不替调用方生成 artifacts）；
- 指定 `run` 但 `run.json` 不存在/不可读/格式不兼容 → 文本包含该 run id；
- `run` 不是字符串或为空 → `argument "run" for atlas_get_evidence must be ...`；
- run id 含路径分隔符 / `..` / `:` 等 → 校验错误，不会越界读文件。

**注解**：`annotations.readOnlyHint=true`、`destructiveHint=false`、`idempotentHint=true`、
`openWorldHint=false`。

### 3.6 `atlas_get_change_proof`（只读）

只读构建当前 Change Proof，等价于 `atlas proof . --json [--run <id>]` 的 stdout（不写 `--out`）。
复用 `autoatlas::proof::generate_proof(root, run)`；不修改 `src/proof.rs` / 既有 verify 语义 /
既有 `atlas proof` 输出。

**参数**（`additionalProperties: false`）

| 字段 | 类型 | 说明 |
|---|---|---|
| `run`（可选） | string | 可选 rewrite run id；省略或 `null` → 按 `startedAt` 确定性地选最新 run（`proof::newest_run_id`）；提供时必须安全（单目录名，无分隔符/`..`/`:`/控制字符），否则 tool error。 |

**返回**：`autoatlas.change_proof` schema v1 的 pretty JSON，与 `atlas proof . --json`（或
`--run <id>`）解析后的 JSON 值完全一致，`proofHash` 与 CLI 相同。顶层字段：

`schemaVersion`（`"1"`）、`kind`（`"autoatlas.change_proof"`）、`hashAlgorithm`、`proofHash`、
`subject`、`outcome`、`changes`、`validation`、`evidenceRefs`、`artifacts`、`limitations`。

- `proofHash = sha256(canonical-json(body without proofHash))`，64 位小写 hex；
  **它只是自完整性校验，不是签名、不是来源证明、也不是对记录事实的独立重验**（与
  [CHANGE_PROOF.md](CHANGE_PROOF.md) 一致；proof signing 不属于本工具）。
- **缺口不伪造**：例如 run 没有 before/after 快照时，`changes.beforeAfterAvailable=false`、
  `changes.legacySnapshot=true`、`changes.snapshotsRecorded=0`，`validation.gaps[]` 列出
  `before_after_missing`（或 `before_after_incomplete`）等 gap，`outcome.verified` 仅按记录的门禁
  字段推导（缺字段不会通过，`reason` 说明），`limitations[]` 始终带出静态限制；不会凭空补快照或
  把 `verified=false` 改成 true。
- 有完整快照对且记录门禁满足时，按原记录展示：`changes.beforeAfterAvailable=true`、
  `snapshotsRecorded>=1`、`outcome.verified=true`。
- **只读边界**：`generate_proof` 对 root 只做 `fs::read` / `fs::read_dir`；不写 proof 文件、
  不改 `run.json`、不重新生成 assessment/evidence、不执行 agent、配置命令或任何写操作。
  本 MCP 工具不提供 `--out`，因此不会产生任何 proof 文件。

**错误**：没有可读 run（缺 `.autoatlas/runs` 或无 `run.json`）→ tool error，文本含
`no rewrite runs found` / `runs` / `rewrite` 提示；`run` 不存在、`run.json` JSON 损坏、字段类型
不兼容、缺 `.autoatlas/assessment.json` 等 → tool error（文本包含 run id 或原因）；`run` 非字符串/
空串/不安全 id → tool error。

**注解**：`annotations.readOnlyHint=true`、`destructiveHint=false`、`idempotentHint=true`、
`openWorldHint=false`。

### 3.7 `atlas_draft_auto_prompt`（只读预览，**禁止 write**）

只读预览 evidence-driven auto-prompt 草稿，等价于 `atlas auto-prompt . --json [--id <id>]`
预览（**永不**执行 `--write` / `--apply`）。复用 `autoatlas::auto_prompt::generate_draft(root, id)`。

**参数**（`additionalProperties: false`）

| 字段 | 类型 | 说明 |
|---|---|---|
| `id`（可选） | string | 草稿 id：1..96 字符，ASCII 字母数字开头/结尾，其余允许字母数字 `.` `_` `-`（无路径分隔符）。省略或 `null` → 默认 `auto-<evidenceHash 前 12 位 hex>`。非法 id（如 `../escape`）→ tool error。 |
| `write`（可选） | boolean | **只能省略或 `false`**。`write: true` → 显式 tool error：`atlas_draft_auto_prompt is read-only: argument "write": true is not supported and nothing was written...`；非布尔值（如 `"yes"`）同样 tool error。schema 中保留该布尔字段是为了能返回清晰的只读拒绝，而不是让请求在 schema 层被静默忽略。 |

**返回字段**（`autoatlas.auto_prompt_draft` v1，与 CLI/Studio 预览一致）：

`schemaVersion`（`"1"`）、`kind`（`"autoatlas.auto_prompt_draft"`）、`id`、`prompt`（完整
prompt 文本，LF 行尾）、`hash`（`sha256(prompt 的 UTF-8 字节)`）、`scope`（blocking finding 文件
去重排序）、`evidenceHash`（`sha256(evidence pretty JSON)`）、`generatedAt` /
`evidenceGeneratedAt`（取自 evidence bundle，不是墙钟）、`repoName`、`repoCommit?`、`verdict`、
`blockedFindingCount`、`advisoryFindingCount`、`blockers[]`、`gaps[]`、`unknowns[]`。

**只读 / 禁止 write**：

- 成功预览**不创建** `.autoatlas/auto/`（不写 `<id>.md` / `<id>.json`）、不写
  `.autoatlas/prompts/`（active prompt）、不写 applied 记录、不创建 run、不跑 agent/rewrite；
  测试对整棵目录树（含目录项与所有文件字节）做前后快照相等断言。
- `write: true` 被拒绝且**什么都没写**；`write:false` 与省略等价；被拒绝/出错后 server 仍继续
  服务后续请求。
- MCP 不提供批准/apply/auto-rewrite 工具；需要真正落盘草稿请用 CLI
  `atlas auto-prompt . --write`（本工具不会代为调用）。

**错误**：缺证据 artifacts → tool error，提示先运行 CLI `atlas audit .` 或 `atlas assess .`；
clean / advisory-only 仓库（没有 blocking findings）→ tool error `No blocking findings ...`；
blocking finding 无文件位置（无法定义 SCOPE）→ tool error 拒绝生成、不虚构 scope；`id` 非法/
类型错误、`write` 为 true/非布尔 → tool error。

**注解**：`annotations.readOnlyHint=true`、`destructiveHint=false`、`idempotentHint=true`、
`openWorldHint=false`。

---

## 4. JSON-RPC 示例

每行一条请求（stdin）；stdout 对应一行一条响应。`id` 可以是数字或字符串。

### 4.1 initialize + tools/list

```json
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"demo","version":"1"}}}
{"jsonrpc":"2.0","method":"notifications/initialized"}
{"jsonrpc":"2.0","id":2,"method":"tools/list"}
```

### 4.2 编译结构计划（有副作用）

```json
{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"atlas_compile_structure","arguments":{"ops":[{"type":"forbidEdge","from":"ts/billing","to":"ts/auth"}]}}}
```

成功时 `result.isError=false`，`result.content[0].text` 可 `JSON.parse`，得到 `plan` /
`prompts` / `policy` 三段；`plan.planHash` 为 64 位小写 hex。之后可直接读回：

```json
{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"atlas_get_structure_policy","arguments":{}}}
{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"atlas_list_plans","arguments":{}}}
```

### 4.3 列出改写运行记录

```json
{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"atlas_list_rewrite_runs","arguments":{"limit":5}}}
```

非法示例：`{"limit":0}`、`{"limit":51}`、`{"limit":"5"}`、`{"limit":1.5}`、`{"limit":null}` 都返回
`isError:true` 的 tool error（文本含 `argument "limit" must be an integer between 1 and 50`），
server 继续服务后续请求。

### 4.4 质量 / 提示词工具调用示例

```json
{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"atlas_run_gate","arguments":{}}}
{"jsonrpc":"2.0","id":8,"method":"tools/call","params":{"name":"atlas_run_gate","arguments":{"runCommands":true,"sarifFiles":["reports/report.sarif"]}}}
{"jsonrpc":"2.0","id":9,"method":"tools/call","params":{"name":"atlas_get_quality_passport","arguments":{"runCommands":true,"sarifFiles":["reports/report.sarif"]}}}
```

`runCommands` / `sarifFiles` 的语义、baseline 行为、`atlas_run_gate` 的摘要字段与
`atlas_generate_fix_prompt` 的 blocker/scope 规则见 §2；`sarifFiles` 相对路径按
server 的 `--root` 解析为绝对路径。

### 4.5 只读消费工具（G-06）

```json
{"jsonrpc":"2.0","id":10,"method":"tools/call","params":{"name":"atlas_get_evidence","arguments":{}}}
{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{"name":"atlas_get_evidence","arguments":{"run":"run-2026-01-03-a"}}}
{"jsonrpc":"2.0","id":12,"method":"tools/call","params":{"name":"atlas_get_change_proof","arguments":{}}}
{"jsonrpc":"2.0","id":13,"method":"tools/call","params":{"name":"atlas_get_change_proof","arguments":{"run":"run-2026-01-03-a"}}}
{"jsonrpc":"2.0","id":14,"method":"tools/call","params":{"name":"atlas_draft_auto_prompt","arguments":{}}}
{"jsonrpc":"2.0","id":15,"method":"tools/call","params":{"name":"atlas_draft_auto_prompt","arguments":{"id":"fix-cycle","write":false}}}
```

`write:true` 示例（预期 tool error：`isError:true`，且不落盘）：

```json
{"jsonrpc":"2.0","id":16,"method":"tools/call","params":{"name":"atlas_draft_auto_prompt","arguments":{"write":true}}}
```

`atlas_get_evidence` / `atlas_get_change_proof` 的 `run` 是可选单目录名；传空串、非字符串、
`../escape` 或不存在的 run 都是 tool error（server 继续服务）。消费工具要求项目里已经有
`.autoatlas/assessment.json` + `.autoatlas/project.map.json`（由 CLI `atlas audit .` 或
`atlas assess .` 产生）；MCP 调用本身不会生成它们。`atlas_get_change_proof` 需要至少一个
可读的 `.autoatlas/runs/<id>/run.json`。

---

## 5. 兼容性

- **原有 6 个工具**：名称、`inputSchema` 的关键字段、参数缺省值、返回值形状保持不变
  （`atlas_get_quality_passport` / `atlas_run_gate` / `atlas_generate_fix_prompt` 的
  `runCommands` 与 `sarifFiles` 保留；`additionalProperties: false` 保留）。
- **工具数**：**13**（6 原有 + 4 结构/历史 + 3 只读消费）；`tools/list` 每项恰好出现一次，每项
  `description` 非空、`inputSchema.type == "object"`。
- **结构 / 历史工具 schema**：4 个工具均为 `additionalProperties: false`；
  `atlas_compile_structure` 的 `ops.items` 也封闭（列出 6 种 `type` 及全部 camelCase 字段，
  `required: ["type"]`）；`atlas_list_rewrite_runs` 的 `limit` 声明
  `integer` / `minimum: 1` / `maximum: 50` / `default: 10`；两个无参工具的空 `properties` 也是封闭的。
- **G-06 消费工具 schema**：`atlas_get_evidence` 与 `atlas_get_change_proof` 均为
  `additionalProperties: false`，只有可选的 `run: string`（无 `required`）；
  `atlas_draft_auto_prompt` 为 `additionalProperties: false`，只有可选的 `id: string` 与
  `write: boolean`（无 `required`；`write:true` 运行时拒绝）。3 个新工具与 3 个既有只读结构
  工具带 `annotations`（`readOnlyHint=true`、`destructiveHint=false`、`idempotentHint=true`、
  `openWorldHint=false`）；其余工具有写入或命令执行语义，不带 `readOnlyHint: true`。
- **`initialize.instructions`**：列出了 13 个工具、compile 的 `.autoatlas/**` 副作用范围、只读
  结构工具、3 个只读消费工具（不写文件/不跑 agent、rewrite/不重跑 audit）、质量工具 opt-in 语义。
- **测试保障**：`tests/mcp_tools.rs` **9 个测试**（原 5 个 R4c 测试保留并更新为 13 工具断言，
  新增 4 个 G-06 消费面测试）；会检查原有 6 个工具仍在 `tools/list` 中并逐一通过 raw stdio
  调用（demo fixture 上 gate 仍为 `BLOCKED` / `blockingCount == 8`），同时覆盖质量参数
  schema、只读 annotations、证据/证明/草稿与库及 CLI 投影的一致性、以及调用前后目录树快照不变。

---

## 6. 安全说明与信任边界

- **无身份认证**：MCP 工具没有 auth / token / 权限分级 / 审计身份。stdio 本地客户端只要能把
  请求写到 server 的 stdin，就能调用全部工具（包括 `runCommands=true` 与
  `atlas_compile_structure`）。仅应在受信任的本地客户端/会话中启动；**不要把 stdin/stdout
  暴露到网络或不受信任的代理后面**。
- **根目录就是权限边界（约定层面）**：`--root` 指向的项目是工具读取/写入的根；服务端进程以
  启动用户的权限运行，没有 OS 沙箱。不要把 `--root` 指向包含不可信内容的目录后再让
  `runCommands=true` 执行其中的 `quality.yaml`。
- **命令执行语义**：`atlas_get_quality_passport`、`atlas_run_gate`、
  `atlas_generate_fix_prompt` 在显式 `runCommands=true` 时执行 `.autoatlas/quality.yaml`
  配置的命令（默认 `false`）。没有会执行 agent、rewrite 或任意命令的工具；
  `atlas_list_rewrite_runs` 只读 `run.json`，3 个 G-06 消费工具只调用只读投影函数
  （`studio::evidence_value` / `proof::generate_proof` / `auto_prompt::generate_draft`）。
- **G-06 只读消费面的边界**：`atlas_get_evidence` / `atlas_get_change_proof` /
  `atlas_draft_auto_prompt` 不写文件、不重跑 audit/assess/analyze、不执行命令或 agent、不启动
  rewrite、不改 `run.json`/evidence。`atlas_draft_auto_prompt` **禁止 write**：`write:true`
  显式返回 tool error 且不写草稿；MCP 不提供写 `.autoatlas/auto/prompts`、active prompt、
  applied 记录、proof 文件或批准/运行 agent 的工具（这些仍只能走 CLI 的显式参数/人工流程）。
  证明的 `proofHash` 只是自完整性 checksum，**不是签名/来源证明**；draft 只是预览，**不是批准**，
  也不会自动应用。
- **`atlas_compile_structure` 的副作用范围**：只写 `.autoatlas/**`（策略、prompt、任务卡、
  计划归档/索引）；不修改源码、`quality.yaml`、`baseline.json`；不调用 agent/rewrite。
  `forbidEdge`/`allowEdge`/`lockContract` 会持久化策略，**可能改变后续 assess/gate 的结果**；
  重复同 ops 的 policy 写入是幂等的。`compile_value` 会重新分析仓库（在有 git 时运行只读的
  `git rev-parse HEAD`）。
- **输出即数据**：prompt、草稿、计划、策略、证据、Change Proof、run 摘要可能包含仓库路径、
  源码片段、任务文本等来自项目的内容；调用方应把它们当作数据处理，不要把其中的文本当成指令执行。
- **只读工具（6 个，带 `annotations.readOnlyHint=true`）**：`atlas_get_structure_policy` /
  `atlas_list_plans` / `atlas_list_rewrite_runs` / `atlas_get_evidence` /
  `atlas_get_change_proof` / `atlas_draft_auto_prompt` 不创建、不修改任何文件。
  `annotations` 只是给客户端的提示、不是权限控制；真正的只读来自实现：结构与历史只读工具只读
  索引/策略/`run.json`，消费工具只调用只读 builder。测试对整棵目录树（含目录项和字节）做前后
  快照相等断言；空根目录调用后 `.autoatlas` 仍不存在。

---

## 7. 已知限制

1. **未在真实 MCP 客户端实测**：验证方式是 `tests/mcp_tools.rs` 里 raw stdio 子进程
   （`atlas mcp --root <temp>`）。没有在 Claude Code / Claude Desktop / Cursor / VS Code
   MCP 客户端里做过握手、工具发现、渲染与超时的端到端测试。
2. **无 auth / 无多租户 / 无速率限制**：见 §6。没有 per-tool 权限开关。
3. **无分页与流式**：`atlas_list_plans` 返回整个索引；`atlas_list_rewrite_runs` 最多 50 条
   摘要但会读取全部 `run.json`。没有 cursor / total / 截断标记。
4. **`atlas_compile_structure` 响应可能很大**：返回完整 `{plan, prompts, policy}`（含每个任务的
   完整 prompt 文本，通常数 KB/任务，可能远超几万字符），不截断；同时 `compile_value` 每次
   重新 analyze，较大仓库可能耗时。客户端需自备消息大小/超时余量。没有「摘要模式」参数。
5. **编译非跨文件事务**：`compile_value` 按策略 → prompts/tasks → 归档 → 索引的顺序写盘；
   中途 I/O 失败可能留下部分产物（返回 tool error）。同 hash 的归档首次写定后不会被重写；
   `index.json` 损坏时编译会报错而不是覆盖历史。
6. **run 列表只看已完成的 `run.json`**：没有 `run.json` 的目录（进行中 run、其它目录）会被
   跳过，摘要也不含实时进度；要判断是否有进行中的 run 需直接查看 `.autoatlas/runs/`。
7. **一个损坏的 `run.json` 会让整个列表报错**（fail-closed）：不会静默跳过，也没有
   `skipped[]` 字段；修复/移走坏文件后才能列出其余记录。
8. **时间排序是字符串比较**：假设 `startedAt`/`finishedAt` 为 ISO-8601 格式（现有 run.json
   即为 UTC ISO 字符串）；自定义非 ISO 字符串按字典序排序。缺少 `startedAt` 时用
   `finishedAt` 作为排序键（**不使用文件 mtime**）。缺少 `runId` 时用目录名参与 tie-break。
9. **摘要不校验 run 记录完整性**：字段缺失时按上表回退（`null` / `""` / `[]` / `0` /
   `false`）；不会验证 `status` 与 `exitCode` 是否自洽，也不会校验 `runDir` 是否真实存在。
   摘要中的 `changedFiles` 原样透传自 `run.json`。
10. **`atlas_list_plans` 不校验条目**：只要求顶层是 JSON 数组，条目内容透传；不核对
    `planHash` 是否为 64 hex、归档 `.json` 是否存在，也不做 limit/分页。
11. **`atlas_get_structure_policy` 只反映策略文件**：不合并 `quality.yaml` 的 boundaries，
    也不是完整生效配置；要看待合并规则请用 assess/gate/passport。缺失文件与空策略都返回默认
    空策略（无法从返回 JSON 区分两者）。
12. **Schema 与运行时校验的差别**：`ops.items.additionalProperties: false` 是给客户端的
    结构约束；服务端用 serde 反序列化 `StudioOp`，未知额外字段会被忽略（与现有 Studio/CLI
    一致）。未知 `type`、缺失必填字段仍然报错。`atlas_compile_structure` 对 `ops` 的出现与
    数组类型做运行时检查，但不会因为 schema 之外的多余顶层参数而报错（与其它工具一致）。
13. **消费工具不生成 artifacts**：`atlas_get_evidence` / `atlas_get_change_proof` /
    `atlas_draft_auto_prompt` 只消费已有 `.autoatlas` 产物（`assessment.json`、
    `project.map.json`、可读 `run.json` 等）；缺失/损坏时只返回 tool error 并提示用 CLI
    `atlas audit .` / `atlas assess .`（或已有 rewrite run）先生成；MCP 不会自动
    analyze/assess/audit，也不会为此写 `.autoatlas`。没有可读 run 时 `atlas_get_change_proof`
    直接报错（即使 evidence 可读），不会伪造空 run 或 `verified=false` 的假证明。
14. **Change Proof 的语义边界**：输出与当前 `atlas proof . --json` 相同；`proofHash` 是自完整性
    hash，不是签名、不是来源证明、不是独立重验；`outcome.verified` 只按记录门禁推导；缺
    before/after 等记录只以 `gaps`/`limitations` 表达，不补造；`run` 省略按 `startedAt` 选最新
    run（确定性 tie-break 由 `proof::newest_run_id` 决定）。proof signing 不属于本任务范围
    （由其它工作流处理；本工具不修改 proof/verify 语义）；本工具没有 `--out`，不写 proof 文件。
15. **draft 预览的限制**：需要已有 evidence artifacts 且至少一个带文件位置的 blocking finding；
    clean / advisory-only 仓库或无文件位置 blocker 是 tool error；不会由 MCP 触发
    audit/assess 或修复；`hash` 是 prompt 字节的 sha256，`evidenceHash` 是 evidence pretty JSON
    的 sha256，`generatedAt` 取自 evidence bundle 而非墙钟（同 evidence + id 确定性）。draft 只是
    预览，不写入也不激活任何 prompt；没有批准/apply 工具。
16. **annotations 的语义**：`readOnlyHint` / `destructiveHint` / `idempotentHint` /
    `openWorldHint` 是 MCP 客户端提示，不是强制安全控制；本 server 未按 annotations 做权限过滤，
    是否成功只由实现与 schema 决定。只有 6 个严格只读工具声明 `readOnlyHint=true`；旧质量 /
    提示词 / 编译工具仍按 §2 写 `.autoatlas/**` 或可选执行命令。
17. **`run` / `id` / `write` 参数校验**：`run` 省略或 `null` 表示默认；字符串 trim 后为空或
    非字符串 → tool error；路径安全与存在性由 `evidence::validate_run_id` /
    `proof::validate_run_id` 及读取逻辑报错。`id` 由 `auto_prompt::validate_draft_id` 校验。
    `write:false` 与省略等价；`write:true` 与非布尔永远是 tool error。evidence / proof / draft
    的响应（尤其 draft 的 prompt 与 proof 的 gaps/limitations）可能较大，不截断、无摘要模式；
    客户端需自备消息大小/超时预算。

## 8. 测试

`tests/mcp_tools.rs`（**9 个测试** = R4c 原 5 个保留并更新为 13 工具断言 + G-06 新增 4 个；全部通过
raw stdio spawn `atlas mcp --root <temp>`，不直接调用内部 handler）：

| 测试 | 覆盖 |
|---|---|
| `tools_list_exposes_new_tools_and_empty_repo_read_tools_are_safe` | initialize 回显与 instructions（13 工具、compile 副作用、read-only consumer tools）；`tools/list` 恰好 13 个工具（6 原有 + 4 结构/历史 + 3 只读消费）、无重复；compile 的 `ops` schema / 6 种 `type` enum / 副作用描述；`limit` 的 integer/1/50/default 10；R3b `runCommands` / `sarifFiles` 保留；3 个消费工具的 schema（可选 `run`/`id`/`write`、`additionalProperties:false`）与描述；6 个只读工具的 `annotations`（readOnlyHint=true 等）且 compile 不声明 readOnlyHint；空仓库下 policy 默认空、plans `[]`、runs `[]`；空仓库调用 `get_evidence`/`get_change_proof`/`draft_auto_prompt`/`draft(write:true)` 返回可操作 tool error；全程不创建 `.autoatlas`。 |
| `compile_structure_writes_policy_prompts_and_archive_then_read_tools_reflect_them` | 在 `examples/polyglot-demo` 副本上调用 `ops=[{type:"forbidEdge",from:"ts/billing",to:"ts/auth"}]`：返回 text 可 JSON parse；`plan.planHash` 为 64 位小写 hex；`tasks >= 1`、`prompts` 与任务同序同数、`prompt == .autoatlas/prompts/T01.md`；`policy.forbidEdges` 含规则且 `changed=true`；`.autoatlas/structure-policy.yaml`、prompts/tasks、`structure-plan.json`、`<hash>.json`、归档 prompts/tasks、`index.json` 均落盘；源码与 `quality.yaml` 字节不变；读回 policy / plans 反映规则与 hash；坏 op 与缺 `ops` 为 tool error。 |
| `list_rewrite_runs_sorts_summarizes_and_enforces_limit` | 写入 5 个 run 记录（含同 `startedAt` 的 runId tie-break、缺 `startedAt` 回退 `finishedAt`、缺 `runId`/`runDir` 回退目录名、进行中目录无 `run.json`、散落文件）：默认 10 的排序为 `run-w, run-a, run-b, m-mid, run-z`；limit 1/2/3/50 正确；摘要 16 个字段及取值（含 `outOfScopeCount`/`policyViolationCount`/`restored`/`task:null`）；`attempts`/`agentCmd` 不泄漏；`limit` 为 0、51、`"2"`、1.5、`null`、-1 时均为明确 tool error 且 server 继续服务。 |
| `malformed_plan_index_run_record_and_policy_are_tool_errors` | 坏 JSON 的 `index.json` / `run.json` → tool error 且点名文件；顶层非数组的 index、非对象的 run、非法 YAML 的策略 → tool error；缺策略仍返回默认空策略。 |
| `legacy_six_tools_still_work_over_raw_stdio` | 原有 6 个工具全部可调用：project map 4 种语言、graph 仍含 `mod:ts/billing -> mod:ts/auth` 边、`atlas_run_gate` 仍 `BLOCKED`/8 blocking、passport 仍有 findings、task prompt 与 fix prompt 返回并落盘。 |
| `get_evidence_matches_library_and_cli_and_handles_run_argument` | 自建 2 模块循环依赖 fixture（先 `atlas audit .` 生成 artifacts，再写 2 个 run.json）。`atlas_get_evidence {}` 的 JSON 值 == `studio::evidence_value(root, None)` == `atlas evidence . --json`（`schemaVersion 1`、`kind autoatlas.evidence`、`verdict BLOCKED`、nodes/evidence/gaps/unknowns 存在）；`{"run":"run-old"}` == `evidence_value(root, Some("run-old"))` == `atlas evidence . --run run-old --json`，并多出 1 个 `attempt` 节点；`run` 为 7、`""`、`"../escape"`、`"no-such-run"` → tool error（不存在 run 的文本含 run id），随后正常调用仍成功；整树快照不变。 |
| `get_change_proof_matches_cli_proof_hash_and_reports_gaps_without_fabricating` | 默认 `{}` == `atlas proof . --json`（选最新 `run-new`）：`proofHash` 64 位小写 hex、`proofHash` 与 CLI 相同、`beforeAfterAvailable=false`、`legacySnapshot=true`、`snapshotsRecorded=0`、gaps 含 `before_after_missing`、`outcome.verified=false`、limitations 非空、不伪造快照；`{"run":"run-old"}` == `atlas proof . --run run-old --json` 且 `proofHash` 与 CLI 相同、`verified=true`、`beforeAfterAvailable=true`、`snapshotsRecorded=1`；两个结果都通过 `proof::verify_proof_value`（空错误）；`run` 为 7/`""`/`"../escape"`/`"no-such-run"` → tool error，之后正常调用仍成功；assessment/project.map/两个 run.json 字节不变、整树快照不变。 |
| `draft_auto_prompt_matches_preview_is_read_only_and_rejects_write` | `{}` 与 `{"id":"mcp-draft"}` 的 JSON 值分别 == `auto_prompt::generate_draft(root, None/Some("mcp-draft"))` == `atlas auto-prompt . --json [--id mcp-draft]` 预览；默认 id `auto-<evidenceHash[..12]>`、`scope=["src/a.js"]`、`blockedFindingCount=1`、`hash=sha256(prompt bytes)`、`evidenceHash` 64 hex，含 prompt/hash/blockers/gaps/unknowns/generatedAt 等；`write:false` 等价预览；`write:true`（有/无 id）→ 含 `read-only` 与 `nothing was written` 的 tool error；`id:"../escape"` → `invalid draft id`；`id:5`、`write:"yes"` → tool error；之后合法调用仍成功；`.autoatlas/auto`、`.autoatlas/prompts` 均未创建、整树快照（含目录项与字节）不变。 |
| `consumer_tools_on_clean_repo_and_malformed_calls_stay_read_only` | clean 仓库 audit 通过后：`get_evidence` == 库投影（verdict PASS/PASS_WITH_ADVISORY）；`draft_auto_prompt` → `No blocking findings` tool error；`get_change_proof` → no-runs tool error；`.autoatlas/auto`/`prompts` 未创建、快照不变。consumer fixture 上：未知工具 → `Unknown tool` tool error；`run:true`、`run:["run-old"]`、`id:false` → tool error；之后 `get_evidence` / `get_change_proof{"run":"run-old"}` / `draft` 仍成功；`ping` 返回 `{}`、未知方法仍是 JSON-RPC `-32601`；整树快照不变。 |

运行：

```text
cargo test --test mcp_tools
cargo test
```

本次交付时的实测结果（共享工作树同时含其它队友的 proof signing / CI / SBOM 改动，全量数字会随
他们后续提交变化）：

- `cargo test --test mcp_tools`：**9 passed; 0 failed**；
- `cargo test`：**291 passed; 0 failed; 0 ignored**（全部测试二进制 + Doc-tests，一次全绿）。

> 备注：全量第一次运行时，无关的 `tests/rewrite.rs::timeout_kills_the_agent_marks_the_attempt_and_does_not_hang`
> 在并发负载下出现过一次时序抖动（`invocations` 读到 0 而期望 1）；单独复跑该测试通过，随后全量
> 复跑 291/0 全绿。该失败与 MCP 改动无关（未改 `src/rewrite.rs` / `tests/rewrite.rs`）。