# 结构计划版本化：planHash、baseCommit 与不可变归档（S2-05 / R2c）

本文说明 Atlas Studio「编译计划」产物的版本标识与落盘约定。实现位于
`src/structure.rs`（`StructurePlan`、hash 计算、`baseCommit`、DAG）与
`src/studio.rs` 的 `compile_value`（归档 / latest / 索引）；回归测试在
`tests/plan_version.rs`。

## 1. 字段（`StructurePlan`，serde camelCase）

| 字段 | Rust 类型 | JSON | 说明 |
| --- | --- | --- | --- |
| `planHash` | `plan_hash: String` | 总是输出 | 64 位小写十六进制 SHA-256，见 §2；`compile_structure*` 返回前一定填好 |
| `baseCommit` | `base_commit: Option<String>` | 有值才输出；无 git 时整个键省略 | 本次编译所绑定的仓库提交，见 §3 |

- `schemaVersion` 仍为 `"0.2"`：这是**加法式**变更（新增两个带默认值的字段），旧结构不变。
- 两个新字段都有 `#[serde(default)]`：S2-05 之前写出的、没有这两个键的
  `structure-plan.json` 仍可反序列化（`planHash` 得到空串，`baseCommit` 为 `None`）。
- 旧 plan / 旧索引条目不会因为缺字段而解析失败。未知字段照常被 serde 忽略。
- 响应形状保持 `{plan, prompts, policy}`；`plan` 里带上 `planHash`（以及有 commit 时的
  `baseCommit`），`prompts` 仍是 `[{id,title,prompt,scope}]`，`policy` 未改。
- 辅助方法：`plan.content_hash()` 按内容字段重算；`plan.hash_is_valid()` 校验已存的
  `planHash` 与内容一致（空 hash 视为无效）。

## 2. planHash 算法

```
planHash = lowercase_hex( SHA-256( DOMAIN || canonical_json ) )
DOMAIN   = b"autoatlas.structure-plan/v1\n"
```

`canonical_json` 是下面这个对象经 `serde_json::to_vec` 得到的**紧凑 UTF-8 JSON**，键序固定为
结构体声明顺序（`camelCase`）：

```json
{
  "schemaVersion": "0.2",
  "ops": [ ... ],
  "tasks": [ ... ],
  "warnings": [ ... ],
  "summary": "...",
  "baseCommit": "<full-or-short-commit>" | null
}
```

- `ops`：传入的 ops 原样（含顺序与 `note`）。**ops 顺序是 hash 材料的一部分**：同一组 ops
  只是重排，即使编译出的 tasks 相同（`compile_is_deterministic_across_op_order` 保证），
  `planHash` 也会不同。这符合「同 ops + 同仓库状态 → 同 hash」；若未来希望按语义集合归一，
  可在 hash 前对 ops 做规范排序（当前**未**做）。
- `tasks`：编译后的任务列表，含 `id/title/goal/scope/dependsOn/kind`；`dependsOn` 已排序去重。
- `warnings` / `summary`：编译结果里的警告（已排序去重）与汇总句。
- `baseCommit`：`Some(..)` 输出字符串，`None` 输出 `null`（即「无 git」也进入材料）。
- **不进入 hash 的内容**：`ProjectMap.generatedAt`、分析时间、任何墙钟时间、绝对路径、
  环境变量、prompt 正文（其中含生成时间戳）、`index.json` 的 `compiledAt`。
  同一棵树在不同时间分析两次，hash 相同（测试 1 用 2001 与 2031 两个 `generatedAt` 验证）。
- 因为 `baseCommit` 进入材料：同一组 ops 在同一仓库存档后**换一个 commit（即使代码相同）**
  就会得到新的 hash，旧计划仍留在归档里。
- 公开函数 `compute_plan_hash(schema_version, ops, tasks, warnings, summary, base_commit)`
  可直接复算；`StructurePlan::content_hash()` 是它的方法封装。

> 说明：hash 绑定的是「ops + 编译产物 + commit」。未提交的工作区改动不会单独进材料，
> 只有当它改变了 tasks/warnings/summary（或换成了新 commit）时 hash 才会变。

## 3. baseCommit 的来源

| 入口 | baseCommit |
| --- | --- |
| `studio::compile_value`（Studio `POST /api/compile` 实际路径） | 调 `compile_structure_at(..., root)`：在 `root` 下执行 `git rev-parse HEAD`，取**完整** 40/64 位 lowercase hex；失败时退回 `ProjectMap.commit`，再不行 `None` |
| `structure::compile_structure(project, config, ops)`（旧签名，测试/库调用继续可用） | 没有 repo root 参数，只能绑定 `ProjectMap.commit`，即 `analyze` 记录的**短** HEAD（`git rev-parse --short HEAD`）；无 git 则 `None` |
| `structure::compile_structure_at(project, config, ops, root)` | 完整 `git rev-parse HEAD`（同上回退链） |
| `structure::compile_structure_with_base(project, config, ops, Some(..))` | 调用方显式给出，用于测试/自定义来源 |
| `structure::git_base_commit(root)` | 纯查询 helper：返回完整 `HEAD` 或 `None` |

注意：

- 完整 HEAD 与短 HEAD 是**不同的 hash 材料字符串**，所以同一个 git 仓库里
  `compile_structure` 与 Studio 的 `compile_value` 得到的 hash **不同**。归档永远只由
  Studio 的 `compile_value`（完整 HEAD 路径）写入；需要与归档一致的库调用请用
  `compile_structure_at`。`baseCommit` 的语义是「编译时的仓库基准提交」，`planHash` 只对
  实际写入它的那份材料负责。
- 无 git（fixture 不在 work tree、PATH 没有 git、`git rev-parse` 非零、输出不是十六进制）
  → `baseCommit: None`，JSON 中省略该键；hash 材料里是 `"baseCommit":null`。
- 只执行只读的 `git rev-parse`，不写仓库、不改任何 git 配置。仓库若嵌在更大的 git work
  tree 里，解析到的是那个包含它的仓库 HEAD。
- dirty worktree 不会让 hash 多一个「dirty 标记」；commit 相同且编译产物相同就是同一个 hash。

## 4. Studio 编译的落盘布局

```
<repo>/.autoatlas/
├── structure-plan.json                     # latest 指针（每次成功编译覆盖；本次 plan 全文）
├── prompts/Txx.md                          # latest prompt（每次编译覆盖，含新的 Generated: 时间）
├── prompts/Txx.context.json                # latest 上下文清单（同上）
├── tasks/Txx.yaml                          # latest task card（每次编译覆盖）
├── structure-policy.yaml                   # 策略操作持久化（原有行为，不在本次变更范围）
└── structure-plans/
    ├── index.json                          # 版本索引（数组，最新在前）
    ├── <planHash>.json                     # 该 hash 的完整 plan 归档（不可变）
    └── <planHash>/
        ├── prompts/Txx.md                  # 该 hash 首次编译时的 prompt（不可变）
        └── tasks/Txx.yaml                  # 该 hash 首次编译时的 task card（不可变）
```

一次成功编译的顺序（`compile_value`）：

1. `analyze` → 持久化策略 → 重载 config → `compile_structure_at`（算 hash）；
2. 逐 task 生成 prompt：照旧写 latest `.autoatlas/prompts/Txx.md`、`Txx.context.json`、
   `tasks/Txx.yaml`（**写入失败现在会返回 `Err`**，不再被忽略）；
3. 若该 hash 是首次出现：先写 `<hash>/prompts/Txx.md`、`<hash>/tasks/Txx.yaml`，
   最后写 `<hash>.json`（它同时是「归档已完成」的标记）；
4. 写 latest `.autoatlas/structure-plan.json`（与归档 plan 同样的 pretty JSON + 换行）；
5. 若 index 中还没有该 hash：插到数组**最前面**，写回 `index.json`（pretty + 换行）。

**同一 hash 再次编译**（同 ops、同仓库状态）：

- `<hash>.json` 已存在 → 整个 `<hash>` 目录与 `<hash>.json` **不重写**；plan 字节不变。
- `index.json` 不追加、不移动、不刷新 `compiledAt`，**文件字节完全不变**。
- latest `structure-plan.json` 被重写，但内容与上次逐字节相同（plan 内无时间字段）。
- latest prompts/tasks 仍按原有逻辑重新生成：prompt 的 `Generated:` 行（以及 context 清单的
  `createdAt`）会变成新时间，所以 latest prompt 字节通常会变；**归档里保留首次编译的
  prompt/task 字节**。即「hash 相同 → 归档不变；latest 保持兼容路径的旧行为」。

**不同 hash**：新归档与新 index 条目加在最前；旧 `<hash>.json`、旧 `<hash>/` 目录、旧 index
条目一律保留，不清理、不覆盖。重新编译一个旧 ops 组合只会复用旧 hash：旧归档不变、index
不重复，只有 latest 被重新指向它。

**index.json**：JSON 数组，最新在前；每项：

```json
{
  "planHash": "<64 hex>",
  "baseCommit": "<commit>",     // 仅 Some 时出现；无 git 时省略
  "taskCount": 2,
  "summary": "2 task(s) from 2 op(s), 0 warning(s)",
  "compiledAt": "2026-12-31T13:45:00Z"
}
```

- 同一 hash 最多一项；`compiledAt` 是该 hash **首次**归档时的 UTC 时间
  （`util::now_iso`，秒精度 RFC3339），重编不会更新。它是整个机制里唯一的时间非确定性来源
  且只在新增条目时写入。
- 条目全量保留，不设上限、不做淘汰/GC。数组顺序即「首次归档时间倒序」。
- 已有 index 若无法解析：返回 `Err`，不会悄悄重置为空数组覆盖历史。

**失败语义**：JSON 文件（`<hash>.json`、latest `structure-plan.json`、`index.json`）走
`util::atomic_write`（同目录临时文件 + rename）；任一写盘失败都会让 `compile_value` 返回
`Err`（HTTP 500）。prompt/task 文件是直接 `fs::write`（各自带路径的 error context）。
失败可能留下部分产物：例如 latest prompts 已更新、但归档尚未写成；由于 `<hash>.json` 是最后
写入的完成标记，下次同 hash 重试会补齐归档，不会把半成品当成已完成；latest/index 也可能
落后于归档，重试会收敛。

**prompt 生成失败**（`generate_prompt` 返回 `Err`，原有降级行为）：latest 仍不写该任务的
文件；响应里是原有占位文案 `AutoAtlas could not generate a prompt for this task: ...`；新归档
会把同样的占位文案写进 `<hash>/prompts/Txx.md`，但**没有**对应 `tasks/Txx.yaml`（因为根本没有
生成出 task card）。这是唯一允许「task 存在但归档无 yaml」的情形。

## 5. latest 与 archive：谁在用哪一份

- **执行路径仍读 latest**：Studio 的 `POST /api/rewrite` 与 CLI `atlas rewrite --task Txx`
  都只读 `.autoatlas/prompts/Txx.md`（以及 latest tasks），不认归档路径。这是为了不破坏
  现有执行/`--task` 契约；`.autoatlas/prompts`、`.autoatlas/tasks` 的路径与形状未变。
- **归档是只读记录**：`structure-plans/<hash>/...` 目前不会被执行入口读取；没有
  `--plan <hash>` 之类的选择参数。切换 ops 重新编译后，同名 `T01` 的 latest prompt 可能已是
  另一个任务的内容，而旧 hash 目录里的 `T01.md` 仍是旧任务。
- 因而「旧版可查、可比对、可取证」，但**尚不能一键按旧计划执行**。当前若要用旧 prompt，
  只能由人查看归档并手动操作（例如把归档 prompt 内容交给人/agent）；这不在 CLI 的受支持
  契约内。后续可加 `--plan <hash>` / Studio 选择器让 rewrite 解析到归档目录（未实现）。
- 因为 latest prompt 含生成时间戳，**同一 hash 第二次编译后 latest prompt 与归档 prompt 不再
  逐字节相等**是预期行为；判断「同一计划」请用 `planHash`，不要用 prompt 文本相等。

## 6. DAG（`dependsOn`）现状

- 任务排序是编译器的规范顺序：`bucket` 0 = `extractModule`，1 = `renameModule`，
  2 = `moveFile`，3 = `forbidEdge`；同 bucket 再按 `title` 升序；按规范顺序编号 `T01..`。
  **不是**用户 ops 的输入顺序（重排 ops 不改变 tasks，已有测试保证）。
- 依赖规则（本次未改变语义，只把实现写显式）：规范顺序中，**后面的任务依赖每一个与它
  scope 有至少一个文件路径交集的较早任务**。`dependsOn` 用 `BTreeSet<String>` 生成，因此
  天然**升序排序且去重**；没有交集的 task 之间没有边，也不从 module 名、ops 先后或
  `toModule` 目标推断任何额外边。`allowEdge` / `lockContract` 不产生任务，只进 warnings。
- 本次没有新增「同一 module 即依赖」的语义边：任务结构里只带 scope 文件，不携带
  module/目标字段；强行加会改变已有 DAG（如 `tests/structure.rs` 对依赖的断言）并超出
  scope 交叠的现行契约。后续若要更细的模块级依赖，应在 `StructureTask` 增字段时一起设计。
- `tests/plan_version.rs::depends_on_is_sorted_deduplicated_and_scope_based` 断言：
  `T02.dependsOn == [T01]`、`T03.dependsOn == [T01, T02]`；对每个任务验证
  「升序去重」、依赖只指向更早的规范任务、且「有 scope 交集 ⇔ 存在依赖边」。

## 7. 测试

新增 `tests/plan_version.rs`（5 个测试，全部通过）：

| 测试 | 覆盖 |
| --- | --- |
| `plan_hash_is_deterministic_content_addressed_and_commit_bound` | 同 ops 不同分析时间（2001 vs 2031）→ 同 64 位小写 hex；不同 ops → 不同 hash；不同 `baseCommit` → 不同 hash、相同 commit → 同 hash；无 git 时 `baseCommit` 省略且 hash 有效；旧 JSON（缺两字段）可反序列化 |
| `compile_value_archives_each_hash_immutably_and_keeps_latest_compatible` | 首次编译写 `<hash>.json` + `<hash>/prompts|tasks` + index + latest；响应 prompt 仍为四键；同 ops 二次编译（sleep 1.1s）→ 同 hash、归档字节不变、index 字节不变（`compiledAt` 不更新 / 不重复）、latest plan 相同、latest prompt 被重新生成；换 ops → 新 hash、旧归档与旧 prompt 仍含旧目标（`ts/ledger`）、新归档/新 latest 为 `ts/payments`、index 最新在前且旧 `compiledAt` 不变；再编旧 ops → 仍两项且旧字节不变 |
| `compile_value_returns_err_when_archive_cannot_be_written` | 用文件堵住 `.autoatlas/structure-plans` → `compile_value` 返回 `Err`，不谎报成功 |
| `base_commit_binds_git_head_when_git_is_available` | 临时 fixture `git init` + 本地临时身份提交（`GIT_CONFIG_NOSYSTEM=1`、`GIT_CONFIG_GLOBAL=NUL`、`--no-verify`，不读系统配置）；`baseCommit == git rev-parse HEAD` 完整值；同 HEAD 重编同 hash、index 不变；再 commit 同 ops → 新 hash + 新 `baseCommit`，旧归档仍在、index 两项；`compile_structure_at` 同 hash；裸 `compile_structure` 只绑定 analyze 记录的短 commit。若环境无 git 或 init 失败则打印 skip 并返回（本机 git 2.56.0 下实际执行通过） |
| `depends_on_is_sorted_deduplicated_and_scope_based` | 见 §6 |

兼容性回归：既有的 `tests/structure.rs`（4）、`tests/studio.rs`（5）、
`tests/studio_file.rs`（4）未改动且全部通过。

本次在本机（Windows / Rust 1.101 GNU / git 2.56.0）全量 `cargo test` 结果：**108 passed,
0 failed**（含队友并行新增的 `tests/gate_truth.rs` 10 项；其中本任务新增 5 项，其余为原有
基线及队友测试）。测试合计 = 4 lib + 7 adapters_extra + 10 gate_truth + 3 loops + 4 pipeline
+ 5 plan_version + 15 policy + 13 quality + 27 rewrite + 4 structure + 5 studio +
4 studio_file + 7 tsconfig_alias；doc tests 0。

复跑命令（PowerShell，Windows）：

```powershell
$env:Path = "$env:USERPROFILE\.cargo\bin;C:\Users\ASUS\AppData\Local\Microsoft\WinGet\Packages\BrechtSanders.WinLibs.MCF.UCRT_Microsoft.Winget.Source_8wekyb3d8bbwe\mingw64\bin;$env:Path"
cd D:\Project\repository\AutoAtlas
cargo test
cargo test --test plan_version
```

## 8. 已知限制 / 后续

1. **无 `--plan` 选择**：rewrite 只读 latest prompt；归档仅供查阅/比对/取证，旧计划不能直接
   重放，需 `--plan <hash>` 或 Studio 选择器（未实现）。
2. **旧 hash 的执行语义不固定**：latest `Txx` 被新计划覆盖后，旧归档里的 `Txx.md` 仍在，
   但 CLI 仍按 latest 解析 `--task Txx`。
3. **prompt 文本不在 hash 内**：prompt 含 `Generated:`/`createdAt` 时间；hash 覆盖的是
   plan 语义内容（ops/tasks/warnings/summary/baseCommit）。同 hash 二次编译的 latest prompt
   与归档 prompt 字节可能不同；归档以首次为准。
4. **无 git 时无提交绑定**：`baseCommit` 缺省；hash 只由 ops + 编译产物决定。git 不可用、
   work tree 外、命令失败都按无 git 处理。
5. **dirty worktree / 未提交改动不单独标记**：只有影响 tasks/warnings/summary 的改动才会
   改变 hash；只改未被任务引用的文件不会产生新版本。
6. **短/全 commit 两套材料**：裸 `compile_structure` 用 `ProjectMap.commit`（短），Studio 路径
   用完整 HEAD；同一仓库两者 hash 不同（见 §3）。归档永远由 Studio 路径产生。
7. **ops 顺序敏感**：重排 ops 即使 tasks 相同也产生不同 hash；若需语义去重可后续规范化排序。
8. **归档不可变是「不主动覆盖」**：对已存在的 `<hash>.json` 不做内容校验/修复；手工删除
   `<hash>.json` 后重编会重新归档（覆盖该 hash 自己的目录）。归档无签名/防篡改审计。
9. **并发未加锁**：两个 `compile_value` 同时跑可能交错写 latest/index（`atomic_write` 只保证
   单文件不出现半截，不提供跨文件事务或互斥）；单进程串行调用是既定使用方式。
10. **index 无上限、无淘汰**；`compiledAt` 是首次归档时间，重编不刷新；index 损坏会报错而
    不会重建（需人工修复/移走）。
11. **归档 prompt/task 文件非原子写**：进程在写 `<hash>/prompts|tasks` 中途崩溃时，下次重试
    会重写自己 hash 目录里的文件（此时 `<hash>.json` 尚不存在，不算已完成归档）；`<hash>.json`
    完成标记之后的字节不再改动。
12. **prompt 生成失败的任务**：归档只有占位 `Txx.md`，没有 `Txx.yaml`（见 §4）。
13. **不改变 DAG 语义**：仍只有 scope 文件交集边，没有 module 级/ops 时序级依赖推断（见 §6）。
