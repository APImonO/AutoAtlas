# 结构策略（Structure Policy）：画布规则落盘并在 assess / gate 中生效

R2a 把 Atlas Studio 画布上的三类「策略类」结构操作真正落成仓库内的策略文件，并让
`atlas assess` / `atlas gate` 经 `load_config` 自动执行它们：

| StudioOp | 落盘位置 | assess 里的作用 |
|---|---|---|
| `forbidEdge { from, to, note? }` | `forbidEdges[]` | 模块 `from` 的 Internal 依赖解析到模块 `to` → `boundary` finding（标题 `Forbidden edge violation`） |
| `allowEdge { from, to }` | `allowEdges[]` | 模块对 `(from, to)` 的**例外**：同时放行 glob `boundaries` 和 `forbidEdges` |
| `lockContract { module, note? }` | `lockedContracts[]`（逐文件 sha256） | 被锁文件内容变化 / 缺失 / 不可读 → `boundary` finding（标题 `Locked contract changed`） |
| `moveFile` / `renameModule` / `extractModule` | 不写入策略 | 仍由 `compile_structure` 生成重构任务，与策略无关 |

策略文件：**`.autoatlas/structure-policy.yaml`**（常量 `autoatlas::policy::POLICY_REL`）。
`quality.yaml` 的 `architecture.boundaries`（glob 规则）保持原样，两者由 `load_config` 合并后一起生效。

---

## 1. 文件格式

```yaml
schemaVersion: '0.2'
forbidEdges:
  - id: forbid:ts/billing->ts/orders
    from: ts/billing
    to: ts/orders
    note: billing must not depend on orders
allowEdges:
  - from: ts/orders
    to: ts/billing
    note: orders may call billing
lockedContracts:
  - module: ts/auth
    note: auth surface frozen
    files:
      ts/auth/session.ts: 0a1b2c…（64 位小写十六进制 sha256）…
    lockedAt: '2026-12-31T12:00:00Z'
```

（上面为了可读性缩进了列表项；`serde_yaml` 实际写出的 block-style YAML 不缩进 `- `，两者等价。
`note` / `lockedAt` 缺省时不写该键，读取时缺失即 `None`。序列为空时写 `forbidEdges: []`。）

### 1.1 Rust 结构与 serde

全部 pub，位于 `autoatlas::policy`（并在 `autoatlas::config` 重新导出三个规则类型）：

| 类型 | 字段（Rust → YAML） | 说明 |
|---|---|---|
| `StructurePolicy` | `schema_version` → `schemaVersion`；`forbid_edges` → `forbidEdges`；`allow_edges` → `allowEdges`；`locked_contracts` → `lockedContracts` | 整个文件；`Default` 为 `schemaVersion: "0.2"` + 三个空列表 |
| `ForbiddenEdgeRule` | `id`, `from`, `to`, `note: Option<String>` | 一条模块→模块禁止规则；`id` 是稳定标识（Studio 生成 `forbid:<from>-><to>`） |
| `AllowedEdgeRule` | `from`, `to`, `note: Option<String>` | 一条模块对例外（模块名已归一化，不带 `mod:` / `/`） |
| `LockedContractRule` | `module`, `note: Option<String>`, `files: BTreeMap<String,String>`, `locked_at: Option<String>` → `lockedAt` | `files` 为「仓库相对 POSIX 路径 → sha256 hex」；`lockedAt` 为 UTC RFC3339（秒精度） |

所有结构都带 `#[serde(rename_all = "camelCase", default)]`：缺字段容错（`note`、`lockedAt`、
`schemaVersion` 都可以不写），未知字段忽略。`Config::architecture`（`autoatlas::config::Architecture`）
新增三个同类型字段：

```rust
pub struct Architecture {
    pub boundaries: Vec<BoundaryRule>,
    pub forbid_edges: Vec<ForbiddenEdgeRule>,
    pub allow_edges: Vec<AllowedEdgeRule>,
    pub locked_contracts: Vec<LockedContractRule>,
}
```

因此 `quality.yaml` 里也可以**直接**写 `architecture.forbidEdges / allowEdges / lockedContracts`
（字段名 camelCase，缺省 `[]`）；与策略文件走同一套执行逻辑。

### 1.2 读取与保存

```rust
pub fn load_policy(root: &Path) -> anyhow::Result<StructurePolicy>;
pub fn save_policy(root: &Path, policy: &StructurePolicy) -> anyhow::Result<PathBuf>;
pub fn canonicalize_policy(policy: StructurePolicy) -> StructurePolicy;
pub fn normalize_module_ref(value: &str) -> String;
```

- `load_policy`：文件**不存在**或只有空白 → 空策略（`StructurePolicy::default()`）；YAML 解析失败 → `Err`
  （不会静默忽略坏规则）。读到后先 `canonicalize_policy`（归一化模块名、排序、按对去重）。
- `save_policy`：先规范化，再 `serde_yaml::to_string`（block style、非 JSON 流式），**原子写**
  （同目录临时文件 + rename，`util::atomic_write`），返回写入路径。排序规则：
  `forbidEdges` 按 `(from, to)`（同对再按 `id`）；`allowEdges` 按 `(from, to)`；`lockedContracts` 按 `module`。
  `files` 是 `BTreeMap`，路径天然有序。
- 模块名归一化 `normalize_module_ref`：去掉首尾空白、去掉首尾 `/`、去掉前导 `mod:`（可重复）。
  例：`mod:ts/billing` → `ts/billing`；`/ts/auth/` → `ts/auth`。策略文件里只存归一化后的名字。
- 规范化时同对重复的 forbid/allow 只保留稳定排序后的第一条；forbid 的 `id` 为空时补成
  `forbid:<from>-><to>`。`schemaVersion` 为空时补 `"0.2"`。当前只写不校验版本号。

---

## 2. `apply_studio_ops`：StudioOp → 持久化策略

```rust
pub fn apply_studio_ops(root: &Path, project: &ProjectMap, ops: &[StudioOp])
    -> anyhow::Result<PolicyApplyReport>;
```

按 `ops` 的顺序原地应用，**只处理 policy 类 op**（`forbidEdge` / `allowEdge` / `lockContract`），
其余三个 op 直接忽略、不计 warning。「模块存在」以 `project.modules[].path`（归一化后）为准，
文件以 `project.files[].module` 为准。所有 warning 都是非致命、不阻止其它 op 生效。

### 2.1 `forbidEdge { from, to, note }`

1. 归一化 `from` / `to`。`from == to` → **自环**，warning 并跳过。任一模块不在 `project.modules`
   → warning（含 `unknown module`）并跳过。
2. 移除同对 `(from, to)` 的所有 `allowEdges`（显式禁止压过早先的允许）。
3. 同对已有 forbid 规则：保留原 `id`；**op 提供 `note` 时才替换 note**（`None` 表示不指定，保留旧 note）。
4. 没有同对规则：新增 `{ id: "forbid:<from>-><to>", from, to, note }`。
5. **即使当前没有任何依赖命中，也照常落规则**（先立法、后违规则由 assess 报出）；不报错、不产生
   「no existing dependency」warning（那是 `compile_structure` 生成任务时的提示，两者独立）。

### 2.2 `allowEdge { from, to }`

1. 归一化；自环 / 未知模块 → warning 并跳过。`StudioOp::AllowEdge` 本身没有 `note` 字段，
   所以新 allow 的 `note` 为 `None`；已有同对 allow 的 note 保持不动。
2. 移除同对 `(from, to)` 的所有 `forbidEdges`（允许是显式例外）。
3. 同对 allow 已存在则不重复添加（no-op）。

### 2.3 `lockContract { module, note }`

1. 归一化 `module`；不在 `project.modules` → warning 并跳过（不落盘、不改已有锁）。
2. 取 `project.files` 中 `module` 相同的**全部文件**（含测试文件，如 `ts/billing/invoice.test.ts`），
   逐个 `fs::read(root.join(path))` 并记录 `sha256` 十六进制（`util::sha256_hex`）。
   - 一个文件都找不到 → warning（`no files found`）并跳过。
   - 任一文件读取失败 → warning（`cannot read <path>`）并**整体跳过本次锁操作**，已有锁原样保留
     （不会写入残缺的锁）。
3. 该模块没有旧锁：新增 `{ module, note, files, lockedAt: now_iso() }`（`now_iso` 为 UTC 秒精度）。
4. 已有旧锁：
   - `files` 完全相同 → **no-op**：`lockedAt` 不变、不写盘（同 ops 重跑文件字节不变）；
   - `files` 不同（内容变了，或新增/删除了模块文件）→ 用新 `files` 覆盖并把 `lockedAt` 刷成
     `now_iso()`；op 带 `note` 则同时替换 note；
   - 只有 op 的 `note` 变、`files` 相同 → 更新 note，`lockedAt` **不**变；
   - `lockedAt` 缺失（手写锁）而 `files` 相同 → 补上当前时间。
5. 锁是**文件内容哈希锁**：只锁「此刻 `project.files` 里属于该模块的每个文件的内容」，不锁
   API 签名/导出名；之后模块新增的文件不会自动纳入已有锁，需要再次 `lockContract`。
   内容变了（包括只是格式化/注释）就要重新 `lockContract` 刷新；不提供解绑/删除锁的 op。

### 2.4 写盘与返回值

- 应用完后再 `canonicalize_policy`，与读入时的规范化快照比较；`changed = 结果 != 快照`。
  **只有 `changed == true` 才 `save_policy` 写盘**（包括只有 warning、只有非 policy op、同 ops 重跑
  等情况都不写）。因此重复同样的 ops：`changed=false`、文件字节逐一相同、规则不重复。
- 若写盘失败（权限、磁盘等）返回 `Err`；Studio 的 `/api/compile` 会回 HTTP 500。

`PolicyApplyReport`（`Serialize`，camelCase）：

```json
{
  "changed": true,
  "forbidEdges": [ { "id": "forbid:ts/billing->ts/orders", "from": "ts/billing", "to": "ts/orders", "note": "…" } ],
  "allowEdges": [ { "from": "ts/orders", "to": "ts/billing", "note": "…" } ],
  "lockedContracts": [ { "module": "ts/auth", "files": 1, "lockedAt": "2026-12-31T12:00:00Z" } ],
  "warnings": [],
  "policyFile": ".autoatlas/structure-policy.yaml"
}
```

- `forbidEdges` / `allowEdges` 是应用后的**全部**规则（排序后）；`lockedContracts` 是应用后所有锁的
  摘要（`module`、`files` 文件数、`lockedAt`），不是完整哈希表。
- `warnings` 按 op 处理顺序追加，不排序去重（确定性来自 ops 顺序）；`policyFile` 恒为 `POLICY_REL`。
- 返回的 report 只反映**本次写入的策略文件**（不含 `quality.yaml` 里的显式规则）；合并视图看 `load_config`。

---

## 3. `load_config` 合并规则

`load_config(root)`（`src/config.rs`）现在**总是**同时读取 `quality.yaml` 与策略文件：

1. `quality.yaml` 存在就解析（坏 YAML → `Err`）；**不存在也不再提前 `return Config::default()`**，而是用
   `Config::default()` 继续读策略（因此只有 `structure-policy.yaml`、没有 `quality.yaml` 时规则照样生效）。
2. `load_policy(root)?` 后调用 `merge_policy_into_config(&mut cfg, &policy)`：
   - **forbidEdges**：保留 `quality.yaml` 的规则在前；策略文件的规则按对追加。若同一 `(from, to)`
     已在 `quality.yaml` 出现，则**不追加**（`quality.yaml` 版优先：保留它的 `id` / `note`）。
   - **allowEdges**：同上，按 `(from, to)` 去重，`quality.yaml` 版优先。
   - **lockedContracts**：`quality.yaml` 中与策略文件**同 module** 的锁被策略文件的锁**替换**
     （策略文件由 Studio 刷新，哈希更新）；不同 module 的两边都保留。同 module 重复项后者覆盖前者。
   - 合并时所有 `from` / `to` / `module` 也做归一化；空 `id` 的 forbid 补成 `forbid:<from>-><to>`；
     最终三个列表重新排序（forbid 按 `from,to,id`；allow 按 `from,to`；locks 按 `module`），
     使 `config` 的输出确定。
3. 结果通过 `atlas assess` / `atlas gate` / `atlas rewrite` / Studio `state_value` / MCP 等所有
   `load_config` 调用点自动生效。

> 语义取舍：`allowEdges` 是**全局例外集合**，优先级高于同对的 forbid 规则——即使该 forbid 来自
> `quality.yaml`（`allowEdge` op 无法删除 `quality.yaml` 里的 forbid，但 allow 仍会让它不产生 finding）。
> 反过来，若 `quality.yaml` 保留了某对的 allow 而 Studio 对同对做了 `forbidEdge`，策略文件会记下 forbid
> 并移除策略自己的 allow，但 `quality.yaml` 的 allow 仍在合并结果中 → 该对仍被放行，直到从
> `quality.yaml` 删掉对应 allow。需要「禁止压过 allow」时请同时清理 `quality.yaml` 的 allow 条目。

---

## 4. `assess` 的执行语义

实现位于 `src/assess.rs`（`assess_repo` / `assess_repo_with_options` 都生效）。所有新 finding 的
`rule_id` 都是 **`boundary`**（复用 gate 模式、gate 统计与 baseline 机制），`dimension = architecture`，
`severity = high`，`freshness/blocking` 按原有 `push_finding` / baseline 逻辑计算；`metrics.boundary_violations`
（报告里是 `boundaryViolations`）与 `boundary` gate 的 `blocking` 都会计入这些新 finding。

先建立 `file -> module` 映射（来自 `analysis.project_map.files`，注意是**分析结果**里的模块归属）与
`allow_pairs = {(归一化 from, 归一化 to)}`（来自合并后的 `config.architecture.allow_edges`）。

### 4.1 glob `boundaries` 的 allow 例外

原有 glob boundary 循环中，对每个 Internal 且 `resolved` 存在的导入：若目标文件属于某模块，
且 `(f.module, 目标模块)` 命中 `allow_pairs` → 跳过整条该导入的 glob boundary 检查。
只按**模块对**匹配（不是按文件路径/glob），且只影响 `boundaries` 与 `forbidEdges`，不影响
`cycles` / `unresolvedImport` / `largeFile` / `secret` 等其它规则。
（`resolved` 不在 `project_map.files` 中时没有目标模块，不能命中 allow 例外。）

### 4.2 `forbidEdges` → `Forbidden edge violation`

对每条 forbid 规则（归一化 `from` / `to`；空或自环规则直接忽略；空 `id` 用 `forbid:<from>-><to>`）：
遍历 `f.module == from` 的文件，对其中 `kind == Internal` 且 `resolved` 存在的导入，若
`resolved` 所属模块 == `to` 且 `(f.module, to)` **未**命中 allow → 发一条 finding：

| 字段 | 值 |
|---|---|
| `ruleId` | `boundary` |
| `dimension` | `architecture` |
| `severity` | `high` |
| `title` | `Forbidden edge violation` |
| `file` / `line` | 导入方文件路径 / 导入行号 |
| `message` | `Forbidden edge {from} → {to}: {file} imports {resolved}, violating rule "{ruleId}". {note}` |
| `evidence` | `{file}:{line} → {specifier} ({resolved}) [rule {ruleId}]` |
| `fingerprint` | `forbid-edge:{ruleId}:{file}:{resolved}` |
| `remediation` | 移除依赖 / 改用允许的公共 API / 如确属有意，显式记录 allowEdge 例外 |

只针对 **Internal 且已解析、目标文件在 `project_map` 中** 的边（与原有 boundary 检查同一范围；
动态 import、包外依赖、未解析导入不匹配）。每个命中的导入各发一条（同一文件对同一 `resolved` 的
多条导入会共享 fingerprint，这与原有 glob boundary 的指纹粒度一致）。命中 allow 的模块对不报。
`forbid` 不看 `quality.yaml` 的 `boundaries` 是否同时命中：若某边既违反 glob 又被 forbid，会有**两条**
rule_id 同为 `boundary`、fingerprint 不同的 finding（`boundary:<globId>:…` 与 `forbid-edge:<ruleId>:…`）。

### 4.3 `lockedContracts` → `Locked contract changed`

对合并后 `config.architecture.locked_contracts` 的每条锁、`files` 里每个 `(path, expected)`：

- 读 `{analysis.root or root}/{path}` 的字节并算 `sha256_hex`（只读，不修文件）。
- 与 `expected.trim()` 做**大小写不敏感**的十六进制比较；相等则无 finding。
- 不相等（内容变了）或读取失败（缺失/不可读）→ 发一条 finding。**检查以规则里的路径为准，
  不依赖 `project_map.files`**：文件被删除或改名后仍会报（`missing or unreadable`），不会因为
  从分析结果里消失而静默放过。

| 字段 | 值 |
|---|---|
| `ruleId` | `boundary` |
| `dimension` | `architecture` |
| `severity` | `high` |
| `title` | `Locked contract changed` |
| `file` / `line` | 锁定时的 `path` / 无 |
| `message` | 含 `module`、`path`、`expected` 的 sha256 前 12 位、实际 found 摘要（前 12 位或 `missing or unreadable`）、`lockedAt`（若有）以及 `changed` / `missing or unreadable` |
| `evidence` | `module {m} \| path {p} \| expected sha256 {expected} \| found {actual 或 <missing or unreadable>}` |
| `fingerprint` | `locked-contract:{module}:{path}:{expected}` |
| `remediation` | 恢复锁定内容；若变更是有意的，在 Studio 重新 `lockContract` 刷新锁 |

注意 fingerprint 里带的是 **expected**（旧哈希）：所以只要文件偏离锁，fingerprint 保持稳定；
重新 `lockContract` 后 expected 变了，旧 finding 自然消失/换指纹。
allowEdges 不豁免 lockedContracts（例外只针对模块对边界）。

### 4.4 默认情况下输出不变

策略为空时（没有策略文件、或策略文件只有空列表、且 `quality.yaml` 没有显式新增字段）三个循环都不产生
finding；`assess` 的 counts、gates、findings 排序与序列化输出与改动前完全一致（原先的 59 个测试全过，
`tests/policy.rs::missing_policy_file_is_an_empty_policy_and_empty_policy_is_equivalent_to_absence`
用 serialize 后逐值比较验证「无策略 == 空策略」）。新增字段只有在有规则时才会改变计数。

---

## 5. 与 Studio `compile_value` 的关系

`src/studio.rs::compile_value(root, ops)` 的新顺序：

```text
load_config(root)                      // quality.yaml + 旧 policy（用于 analyze 的 exclude 等）
  → analyze_repo(root, &config, None)  // 得到 analysis.project_map
  → apply_studio_ops(root, &analysis.project_map, ops)?   // 落盘 policy（失败 → Err → HTTP 500）
  → load_config(root)?                 // 重新读取：quality.yaml + 新 policy 合并
  → compile_structure(&analysis.project_map, &config, ops)
  → generate_prompt(...) × tasks / write_prompt_artifacts
  → 写 .autoatlas/structure-plan.json（内容/路径不变）
  → 返回 { plan, prompts, policy: <PolicyApplyReport> }
```

- `policy` 是 `compile_value` 返回值新增的 JSON 字段，即 `apply_studio_ops` 的 report。
- `structure-plan.json` 的结构（`schemaVersion` / `ops` / `tasks` / `warnings` / `summary`）不变；
  `compile_structure` 的既有任务生成/排序逻辑不变（`moveFile` / `renameModule` / `extractModule` 与
  旧的 `lockContract`/`allowEdge` warning 行为保持原样）。
- 若 policy 写盘失败，`compile_value` 返回 `Err`，`POST /api/compile` 回 500；此时尚未写 prompt /
  plan（策略先于 plan 生成）。
- 之后任意时刻的 `state_value(root)`（`GET /api/state`）、`atlas assess`、`atlas gate` 都走
  `load_config`，因此会看到 `policy.forbidEdges / allowEdges / lockedContracts` 的效果：
  `state_value(config.architecture.*)` 含规则，`state_value(assessment.findings)` 含对应 finding。
- 旧 `compile_value` 返回的两个字段（`plan`、`prompts`）及既有测试断言不变；新增测试见 §7。

---

## 6. 现状限制与语义取舍（务必知悉）

1. **没有图形化策略编辑/解绑**：Studio UI 不改；策略文件是唯一持久来源，可以手工编辑 YAML，但
   没有 "删除/解锁" 的 StudioOp。解除 forbid 用同对 `allowEdge`（留下 allow 例外）或手工删 YAML 行；
   解除 lock 需手工删 `lockedContracts` 条目（或删除策略文件）。
2. **allowEdge 无 note / 无法用 op 清空 note**：`StudioOp::AllowEdge` 只有 `from`、`to`；ops 的
   `note: None` 视为「不指定」保留旧 note。手工编辑 YAML 可写 allow 的 note。
3. **lock 是内容哈希锁，不是 API 语义锁**：只比较模块各文件的 sha256 字节；不解析导出签名/接口兼容性，
   也无法区分「无害格式改动」与「破坏性 API 改动」，任何字节变化都报。模块新增文件不会自动纳入
   已有锁；`lockContract` 只在重新执行时刷新（同一 module 覆盖旧锁）。
4. **lock 只覆盖 `project.files` 中该 module 的文件**：分析器按 `dirname` 归模块；被 exclude、
   非源码文件、未识别语言文件不会进锁。读取任一文件失败时整个 lock op 跳过并保留旧锁（避免残缺锁）。
5. **allow 覆盖按模块对**：`allowEdges` 命中 `(f.module, 目标模块)` 时，对该导入**所有** glob
   `boundaries`（不管 glob 的 `id` / `from` 多具体）与同对 `forbidEdges` 都放行；不能按文件、按 glob id
   或按规则来源做更细粒度的例外。
6. **allow 优先于 forbid，且对 `quality.yaml` 的 forbid 同样生效**（见 §3 的取舍）。`allowEdge` op
   只删策略文件里的同对 forbid，不会改 `quality.yaml`。`allowEdge` 对 `cycles`、`unresolvedImport`、
   `largeFile`、`secret`、`lockedContracts` 等其它规则**没有**豁免作用。
7. **规则只看静态 Internal 已解析边**：与原有 glob boundary 一致，动态 import / 反射 / 包依赖 /
   未解析导入不会命中 `forbidEdges`（未解析导入另有 `unresolvedImport` 规则）。被 `exclude` 的文件
   不参与分析，也不会产生 forbid finding。
8. **`renameModule` / `moveFile` / `extractModule` 不会迁移策略**：已有规则里的模块名不会自动跟着改；
   改名后旧规则对不存在的模块自然不命中（不会报 warning——assess 不做模块存在性校验），需要重新
   在画布上对新的模块名 `forbidEdge` / `lockContract`。策略文件里的规则也不会因为模块消失被自动清理。
9. **自环 / 未知模块**：`forbidEdge` 自环与 allow 自环都跳过并 warning；未知模块的 forbid/allow/lock
   都跳过并 warning（不写文件、不改已有规则）。`forbidEdge` 指向当前无依赖的已知模块会照常落规则
   （之后出现依赖即报），这一点与 `compile_structure` 的「无现存依赖只 warning、不生成任务」不同。
10. **策略文件合法性**：`load_policy` 对坏 YAML 返回 `Err`（`load_config` 随之为 `Err`，assess/gate 会
    报错而不是静默忽略）；`schemaVersion` 目前不校验（只写 `"0.2"`）。半残字段如 `from` 为空、
    `to` 为空、自环的 forbid 会在 assess 里被忽略；空 `files` 的锁不产生 finding。
11. **重复规则**：策略文件按「forbid/allow 同一 `(from, to)` 一条」规范化，重复项在保存或加载时只保留
    排序后的第一条；`quality.yaml` 与策略文件之间也按 §3 的 `(from, to)` 去重（quality.yaml 先出现者胜出）。
    也就是说合并后的 forbid/allow 对每个模块对至多一条：同一对写多个不同 `id` 的 forbid 不会产生多条
    finding，只有排在最前的那条生效（`merge_policy_into_config` 对 quality.yaml 内部重复也做同样去重）。
12. **baseline / rewrite**：新 finding 的 fingerprint 规则见 §4，可被 `baseline.json` 按既有机制吸收；
    `assess_repo_with_options` 的 commands / SARIF 逻辑未变。`rewrite` 的 Trust Guard 目前只保护
    `quality.yaml` 与 `baseline.json`，对 `structure-policy.yaml` 的防篡改快照/守卫由 lead 后续 R2 接入
    （本任务只改 `assess` 侧执行与 Studio 落盘，不改 `rewrite.rs`）。
13. **命令/工具**：没有新增 CLI 选项；`atlas analyze` 不读策略（只有 `load_config` 的调用方 —
    `assess` / `gate` / `rewrite` / Studio / MCP — 才会带规则）。`atlas assess` / `atlas gate` 无需额外参数。

---

## 7. 公共 API 速查与测试

```rust
// autoatlas::policy
pub const POLICY_REL: &str;               // ".autoatlas/structure-policy.yaml"
pub const POLICY_SCHEMA_VERSION: &str;    // "0.2"
pub struct StructurePolicy { pub schema_version: String, pub forbid_edges: Vec<ForbiddenEdgeRule>,
                             pub allow_edges: Vec<AllowedEdgeRule>, pub locked_contracts: Vec<LockedContractRule> }
pub struct ForbiddenEdgeRule { pub id: String, pub from: String, pub to: String, pub note: Option<String> }
pub struct AllowedEdgeRule { pub from: String, pub to: String, pub note: Option<String> }
pub struct LockedContractRule { pub module: String, pub note: Option<String>, pub files: BTreeMap<String,String>, pub locked_at: Option<String> }
pub struct PolicyApplyReport { pub changed: bool, pub forbid_edges: Vec<ForbiddenEdgeRule>, pub allow_edges: Vec<AllowedEdgeRule>,
                               pub locked_contracts: Vec<LockedContractSummary>, pub warnings: Vec<String>, pub policy_file: String }
pub struct LockedContractSummary { pub module: String, pub files: usize, pub locked_at: Option<String> }
pub fn load_policy(root: &Path) -> Result<StructurePolicy>;
pub fn save_policy(root: &Path, policy: &StructurePolicy) -> Result<PathBuf>;
pub fn apply_studio_ops(root: &Path, project: &ProjectMap, ops: &[StudioOp]) -> Result<PolicyApplyReport>;
pub fn canonicalize_policy(policy: StructurePolicy) -> StructurePolicy;
pub fn normalize_module_ref(value: &str) -> String;
pub fn merge_policy_into_config(cfg: &mut Config, policy: &StructurePolicy);

// autoatlas::config
pub use crate::policy::{AllowedEdgeRule, ForbiddenEdgeRule, LockedContractRule};
pub struct Architecture { /* boundaries + forbid_edges + allow_edges + locked_contracts */ }

// autoatlas::studio
pub fn compile_value(root: &Path, ops: &[StudioOp]) -> Result<Value>; // 返回 plan / prompts / policy

// autoatlas::util
pub fn sha256_hex(bytes: &[u8]) -> String;
pub fn atomic_write(path: &Path, bytes: &[u8]) -> std::io::Result<()>;
```

测试（`cargo test`）：

- `tests/policy.rs`（15 个）：forbid 落盘/幂等/重跑字节不变/assess finding 字段与计数；无现存依赖也落规则 +
  之后出现依赖即报；allow 豁免 glob boundary 且只按模块对；同对 allow↔forbid 互相替换与 allow 优先；
  `quality.yaml` 的 allow 对 forbid 的优先；lock 哈希/变更/缺失/刷新/多文件/只有 note 变；未知模块/自环/
  非 policy op 不写盘；规则排序与 ops 顺序无关；`save_policy` 排序去重 round-trip；无策略==空策略；
  `load_config` 合并去重与同 module 锁替换；缺 `quality.yaml` 仍读 policy；`quality.yaml` 直接写的规则也执行。
- `tests/studio.rs`（原有 2 个 + 新增 3 个）：`compile_value` 的 forbid 落盘 → state/config/assessment 生效
  与重跑幂等；allow 落盘 → glob boundary 从 4 降到 3 且 `blockingCount` 8→7；lock 落盘 → 编辑文件后
  `Locked contract changed` → 重新 compile 刷新后 finding 消失且 policy 字节稳定。
- `src/policy.rs` 内置 1 个单元测试（模块名归一化）。

本机复核命令（PowerShell，先按项目说明把 cargo 与 mingw 加入 PATH）：

```powershell
cargo test --quiet
```
