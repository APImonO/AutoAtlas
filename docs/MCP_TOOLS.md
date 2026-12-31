# AutoAtlas MCP 工具参考（R4c：结构计划 / 策略 / 计划历史 / 改写运行记录）

AutoAtlas 自带一个最小 MCP（Model Context Protocol）stdio server：`atlas mcp [--root <dir>]`。
R4c 在原有 6 个工具之上新增 4 个与结构计划、结构策略、计划历史、改写运行记录相关的工具，
**工具总数 10 个**；原有 6 个工具的名称、参数与行为保持不变（包括 R3b 为质量工具加入的
`runCommands` / `sarifFiles`）。

实现：`src/mcp.rs`。原始 stdio 实测：`tests/mcp_tools.rs`。结构策略与计划归档的底层语义见
[STRUCTURE_POLICY.md](STRUCTURE_POLICY.md) 与 [PLAN_VERSIONING.md](PLAN_VERSIONING.md)。

---

## 1. 启动与协议

```text
atlas mcp [--root <dir>]
```

| 项 | 说明 |
|---|---|
| `--root` | 默认 `.`。**所有**相对路径都以它为准：`sarifFiles`、运行记录、策略/计划文件、`git rev-parse HEAD` 等。服务端进程的当前目录不影响根目录解析。 |
| 传输 | stdin/stdout 上的 **newline-delimited JSON-RPC 2.0**：一行一个 JSON 对象，stdout 一行一个响应。 |
| 方法 | `initialize`、`ping`、`tools/list`、`tools/call`（与 R4c 之前相同）。未知方法返回 JSON-RPC 错误 `-32601`。 |
| 通知 | 没有 `id` 的消息（如 `notifications/initialized`）**不产生响应**。main 进程在 stdin EOF 后退出。 |
| 错误风格 | 工具级失败返回 `{"content":[{"type":"text","text":"Error: ..."}],"isError":true}`，不会杀死 server；后续请求仍会被处理。协议级失败（未知方法）才是 JSON-RPC `error`。 |
| 协议版本 | `initialize` 回显客户端给出的 `protocolVersion`（未给出时用 `2024-11-05`）；`serverInfo.name` 为 `autoatlas`。 |
| 工具结果 | 成功结果：`{"content":[{"type":"text","text":"<文本>"}],"isError":false}`。新工具与多数旧工具在 `text` 中放 pretty-printed JSON。 |

`initialize.instructions` 已更新，列出了新工具、`atlas_compile_structure` 的副作用范围（仅
`.autoatlas/**`，不改源码/不启动 agent）以及质量工具默认静态、`runCommands` / `sarifFiles`
需显式 opt-in 的语义。`tools/list` 的第一项名称清单应为：

```text
atlas_get_project_map, atlas_get_dependency_graph, atlas_get_quality_passport, atlas_run_gate,
atlas_generate_task_prompt, atlas_generate_fix_prompt, atlas_compile_structure,
atlas_get_structure_policy, atlas_list_plans, atlas_list_rewrite_runs
```

> 客户端接入示例（任选其一）：Claude Desktop / Claude Code 的 MCP stdio 配置、或任何能启动
> 子进程并发换 newline-delimited JSON-RPC 的客户端，把 command 设为 `atlas`、args 设为
> `["mcp", "--root", "<项目绝对路径>"]`。**未在真实 Claude Code / Cursor 等客户端中做过端到端
> 实测**，见 §6。

---

## 2. 工具总表

「只读?」一列按**是否写文件/执行命令**判定；原有工具即使名为 `get_*` 也会写 `.autoatlas/**`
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

> 工具 3 / 4 / 6 的 `runCommands=true` 是 R3b 已有的显式 opt-in：它会执行
> `.autoatlas/quality.yaml` 中配置的命令。默认 `false`（静态 only）。R4c **没有**新增任何会执行
> agent、rewrite 或任意命令的工具。

---

## 3. 新工具详解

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
  客户端预留足够消息大小/超时预算（见 §6）。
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
事务：若中途失败，可能留下部分已写产物（与 Studio 编译路径相同，见 §6）。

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
  自定义的非 ISO 字符串，则按字符串比较（见 §6）。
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

### 4.4 旧工具兼容示例（不变）

```json
{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"atlas_run_gate","arguments":{}}}
{"jsonrpc":"2.0","id":8,"method":"tools/call","params":{"name":"atlas_run_gate","arguments":{"runCommands":true,"sarifFiles":["reports/report.sarif"]}}}
{"jsonrpc":"2.0","id":9,"method":"tools/call","params":{"name":"atlas_get_quality_passport","arguments":{"runCommands":true,"sarifFiles":["reports/report.sarif"]}}}
```

`runCommands` / `sarifFiles` 的语义、baseline 行为、`atlas_run_gate` 的摘要字段与
`atlas_generate_fix_prompt` 的 blocker/scope 规则均与 R3b 相同；`sarifFiles` 相对路径仍按
server 的 `--root` 解析为绝对路径。

---

## 5. 兼容性

- **原 6 个工具**：名称、`inputSchema` 的关键字段、参数缺省值、返回值形状不变
  （`atlas_get_quality_passport` / `atlas_run_gate` / `atlas_generate_fix_prompt` 的
  `runCommands` 与 `sarifFiles` 保留；`additionalProperties: false` 保留）。
- **工具数**：6 → **10**；`tools/list` 每项恰好出现一次，每项 `description` 非空、
  `inputSchema.type == "object"`。
- **新工具 schema**：4 个新工具均为 `additionalProperties: false`；
  `atlas_compile_structure` 的 `ops.items` 也封闭（列出 6 种 `type` 及全部 camelCase 字段，
  `required: ["type"]`）；`atlas_list_rewrite_runs` 的 `limit` 声明
  `integer` / `minimum: 1` / `maximum: 50` / `default: 10`；两个无参工具的空 `properties` 也是封闭的。
- **`initialize.instructions`**：已更新（提到新工具、compile 的 `.autoatlas/**` 副作用范围、只读
  结构工具、质量工具 opt-in 语义）。依赖旧 instructions 文案的客户端不保证逐字兼容。
- **测试保障**：`tests/mcp_tools.rs` 会检查旧 6 个工具仍在 `tools/list` 中并逐一通过 raw stdio
  调用（demo fixture 上 gate 仍为 `BLOCKED` / `blockingCount == 8`），同时覆盖 R3b 质量参数
  schema。

---

## 6. 安全说明与信任边界

- **无身份认证**：MCP 工具没有 auth / token / 权限分级 / 审计身份。stdio 本地客户端只要能把
  请求写到 server 的 stdin，就能调用全部工具（包括 `runCommands=true` 与
  `atlas_compile_structure`）。仅应在受信任的本地客户端/会话中启动；**不要把 stdin/stdout
  暴露到网络或不受信任的代理后面**。
- **根目录就是权限边界（约定层面）**：`--root` 指向的项目是工具读取/写入的根；服务端进程以
  启动用户的权限运行，没有 OS 沙箱。不要把 `--root` 指向包含不可信内容的目录后再让
  `runCommands=true` 执行其中的 `quality.yaml`。
- **既有命令执行语义**：`atlas_get_quality_passport`、`atlas_run_gate`、
  `atlas_generate_fix_prompt` 在显式 `runCommands=true` 时执行 `.autoatlas/quality.yaml`
  配置的命令（默认 `false`）；这是 R3b 已有行为，不是 R4c 新增。R4c **没有**新增执行
  agent / rewrite / 命令的工具；`atlas_list_rewrite_runs` 只读 `run.json`。
- **`atlas_compile_structure` 的副作用范围**：只写 `.autoatlas/**`（策略、prompt、任务卡、
  计划归档/索引）；不修改源码、`quality.yaml`、`baseline.json`；不调用 agent/rewrite。
  `forbidEdge`/`allowEdge`/`lockContract` 会持久化策略，**可能改变后续 assess/gate 的结果**；
  重复同 ops 的 policy 写入是幂等的。`compile_value` 会重新分析仓库（在有 git 时运行只读的
  `git rev-parse HEAD`）。
- **输出即数据**：prompt、计划、策略、run 摘要可能包含仓库路径、源码片段、任务文本等来自项目
  的内容；调用方应把它们当作数据处理，不要把其中的文本当成指令执行。
- **只读工具**：`atlas_get_structure_policy` / `atlas_list_plans` / `atlas_list_rewrite_runs`
  不创建、不修改任何文件（空根目录下调用后 `.autoatlas` 仍不存在，测试已断言）。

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
    数组类型做运行时检查，但不会因为 schema 之外的多余顶层参数而报错（与旧工具一致）。

---

## 8. 测试与验证证据

新测试文件 `tests/mcp_tools.rs`（**5 个测试**，全部通过 raw stdio spawn
`atlas mcp --root <temp>`，不直接调用内部 handler）：

| 测试 | 覆盖 |
|---|---|
| `tools_list_exposes_new_tools_and_empty_repo_read_tools_are_safe` | initialize 回显与 instructions；`tools/list` 恰好 10 个工具、旧 6 + 新 4 无重复；compile 的 `ops` schema / 6 种 `type` enum / 副作用描述；`limit` 的 integer/1/50/default 10；R3b `runCommands` / `sarifFiles` 保留；空仓库下 policy 默认空、plans `[]`、runs `[]`，且不创建 `.autoatlas`。 |
| `compile_structure_writes_policy_prompts_and_archive_then_read_tools_reflect_them` | 在 `examples/polyglot-demo` 副本上调用 `ops=[{type:"forbidEdge",from:"ts/billing",to:"ts/auth"}]`：返回 text 可 JSON parse；`plan.planHash` 为 64 位小写 hex；`tasks >= 1`、`prompts` 与任务同序同数、`prompt == .autoatlas/prompts/T01.md`；`policy.forbidEdges` 含规则且 `changed=true`；`.autoatlas/structure-policy.yaml`、prompts/tasks、`structure-plan.json`、`<hash>.json`、归档 prompts/tasks、`index.json` 均落盘；源码与 `quality.yaml` 字节不变；读回 policy / plans 反映规则与 hash；坏 op 与缺 `ops` 为 tool error。 |
| `list_rewrite_runs_sorts_summarizes_and_enforces_limit` | 写入 5 个 run 记录（含同 `startedAt` 的 runId tie-break、缺 `startedAt` 回退 `finishedAt`、缺 `runId`/`runDir` 回退目录名、进行中目录无 `run.json`、散落文件）：默认 10 的排序为 `run-w, run-a, run-b, m-mid, run-z`；limit 1/2/3/50 正确；摘要 16 个字段及取值（含 `outOfScopeCount`/`policyViolationCount`/`restored`/`task:null`）；`attempts`/`agentCmd` 不泄漏；`limit` 为 0、51、`"2"`、1.5、`null`、-1 时均为明确 tool error 且 server 继续服务。 |
| `malformed_plan_index_run_record_and_policy_are_tool_errors` | 坏 JSON 的 `index.json` / `run.json` → tool error 且点名文件；顶层非数组的 index、非对象的 run、非法 YAML 的策略 → tool error；缺策略仍返回默认空策略。 |
| `legacy_six_tools_still_work_over_raw_stdio` | 旧 6 个工具全部可调用：project map 4 种语言、graph 仍含 `mod:ts/billing -> mod:ts/auth` 边、`atlas_run_gate` 仍 `BLOCKED`/8 blocking、passport 仍有 findings、task prompt 与 fix prompt 返回并落盘。 |

本次交付时执行的命令与结果（Windows，Rust 1.101 GNU，项目根目录）：

```text
cargo test --test mcp_tools
  running 5 tests
  test result: ok. 5 passed; 0 failed; 0 ignored

cargo test
  ... 18 个测试二进制 + Doc-tests，全部 ok ...
  tests\mcp_tools.rs: 5 passed
  test result: ok. N passed; 0 failed（各二进制汇总）
  合计：149 passed; 0 failed; 0 ignored
```

- 全量测试合计 **149 passed / 0 failed** = 改动前的 144 个测试 + 本任务新增的 5 个测试；
  原有测试文件未修改、未删除。
- 新增/修改文件仅：`src/mcp.rs`、`tests/mcp_tools.rs`、`docs/MCP_TOOLS.md`。
