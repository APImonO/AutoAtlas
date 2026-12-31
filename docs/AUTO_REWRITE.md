# Auto Rewrite：Agent-agnostic 自动改写闭环（含 Trust Guard）

`atlas rewrite` 把 AutoAtlas 从「只生成 Prompt」推进到「可验证的自动改写」：

```text
Gate  →  Fix Prompt  →  Agent（用户提供任意 CLI）  →  重新 analyze + assess  →  有限重试
                                  │
                     Trust Guard（每次 attempt 后 + 最终）
       policy/baseline 哈希防篡改 · SCOPE 强制 · 总时长预算 · 改动文件数上限
```

> **状态与实测范围（2026-12-31，R1 Trusted Rewrite + R2a：structure-policy 纳入信任边界）**
>
> - 已实现并测试的是 **agent-agnostic 执行器 + runner 侧 Trust Guard**：AutoAtlas 自己不调用任何 LLM、不捆绑、不内置编码 agent；`--agent-cmd` 是用户提供的 shell 命令。
> - 护栏目标：agent **不能**通过改策略（`quality.yaml`、`baseline.json`、`structure-policy.yaml`）/改 baseline、越界修改、超出总时长预算或改动文件上限而获得 `passed`。违规/超限一律 fail closed（exit 1），记录在 `run.json` 与 `summary.md`。R2a 起 `.autoatlas/structure-policy.yaml`（`autoatlas::policy::POLICY_REL`）与另两个策略文件同等待遇：隔离复制/备份/回滚/Trust Guard 全覆盖（见 §6.3）。
> - 这是**事后检测 + 可信策略重评估 + 回滚**，不是操作系统 sandbox；边界见 §10。
> - `tests/rewrite.rs`（**29 个**集成测试）全部用 **Node 假 agent** 驱动；**没有在真实 Claude Code、Codex 或任何真实 LLM 上实测**，也没有对真实模型效果或成本做任何声明。
> - **B3（证据快照）**：新运行的每个完成验证的 attempt 另记录可选 `before` / `after` 两个真实 `EvidenceSnapshot`（verdict/counts/finding 摘要/累计 changedFiles；见 §7.1.1）；`atlas evidence --run` 优先用它们生成 `attempt_before_after` 对比，旧 run（无快照）仍走原有 `attempt_sequence` 回退，不补造数据。旧字段/Trust Guard/预算语义不变。
> - gate 判定 `passed` 不等于人工 code review 通过。合并前请人看 diff、跑项目自己的测试。

---

## 1. 快速开始

```powershell
# 在项目根目录执行；PATH 里需要有 atlas（cargo install --path . 或 cargo run -- …）
atlas rewrite . --agent-cmd "claude -p" --max-attempts 3 --timeout-secs 600
```

```powershell
# 也可以用环境变量提供 agent 命令，或给一次运行起固定名字便于审计
$env:ATLAS_AGENT_CMD = "node scripts/my-agent-wrapper.js"
atlas rewrite . --id fix-cycle-01
```

- 上面 `claude -p` / 下文的 `codex exec -` **只是命令形状的示意**：它们是否从 stdin 读取提示词、是否会在当前工作目录直接改文件，取决于你安装的 CLI 版本和配置，**本项目未对这些真实 agent 实测**。请按所用 agent 的 stdin 约定写命令或包一层自己的 wrapper。
- 第一次运行前可以先 `atlas gate .` 看当前 verdict；如果已经绿了，`atlas rewrite` 会直接返回 `already_green`，**不会启动 agent**。
- 默认是隔离模式：原始项目源码不会被 agent 修改。改好的副本在 `.autoatlas/runs/<run-id>/workspace`，需要人审后自行合并；只有加 `--in-place` 才直接改原项目（先备份，失败/违规/超预算自动回滚）。

### 1.1 命令与选项

```text
atlas rewrite [PATH] --agent-cmd <SHELL_CMD> [--task <ID>] [--max-attempts N=3]
               [--timeout-secs 600] [--in-place] [--no-baseline] [--run-commands]
               [--sarif <FILE>]... [--allow-out-of-scope] [--max-total-seconds SECS=1800]
               [--max-changed-files N=50] [--id <RUN_ID>] [--json]
```

| 选项 | 默认 | 说明 |
|---|---|---|
| `[PATH]` | `.` | 项目根目录。 |
| `--agent-cmd <SHELL_CMD>` | `ATLAS_AGENT_CMD` 环境变量 | 任意 CLI agent 的 shell 命令。Windows 经 `cmd.exe /D /S /C`，Unix 经 `sh -c` 执行。CLI 为空/缺省时回退环境变量；gate 已经绿时不要求提供。 |
| `--task <ID>` | 无 | 第一轮使用原项目 `.autoatlas/prompts/<ID>.md` 的内容作为 prompt（仍是同一工作区的 stdin）。**该 prompt 必须包含 `## SCOPE (only these files may be modified)` 列表**；解析不到则允许范围为空，任何改动都算越界（fail closed）。后续轮次仍用最新 blockers 生成反馈 prompt。`ID` 只允许字母数字和 `._-`，不能含路径分隔符。 |
| `--max-attempts <N>` | `3` | 最多启动 agent 的次数；每次之后都重新验证并执行 Trust Guard 检查。`N>=1`。 |
| `--timeout-secs <SECS>` | `600` | **单次** agent 调用的超时秒数，可为小数（如 `0.4` 用于测试）。超时杀进程树并记 `timedOut: true`、`timeoutCause: "attempt"`；不限制验证阶段/项目命令的耗时。实际等待还会被剩余总预算截短（见 `--max-total-seconds`）。 |
| `--in-place` | 关 | 直接在原项目上运行，先做快照备份；失败 / 违规 / 超预算 / 异常都自动回滚。 |
| `--no-baseline` | 关 | 初检和每次验证都不加载 `.autoatlas/baseline.json`（但改动/删除该文件仍算 policy 违规，见 §6.2）。 |
| `--run-commands` | 关 | 把 `--run-commands` 传给 `assess_repo_with_options`，即执行 `.autoatlas/quality.yaml` 里 `commands:` 配置的外部命令。不传则只做静态评估。若 config 设 `verification.strict: true` 而 required 命令没跑 → 验证 `UNKNOWN`，rewrite 不把 UNKNOWN 当通过。 |
| `--sarif <FILE>` | 无（可重复） | 导入 SARIF 2.1.0 findings 到初检与每次验证（CLI 相对 cwd；库/Studio 相对 root）。输入字节在 agent 运行前读入内存并快照：初检用 staging 副本，run_dir 建立后写入 `.autoatlas/runs/<id>/inputs/NN-*.sarif`（`run.json.sarifInputs` 记录）。每次评估前从内存快照重写，评估后回读比对；agent 改原报告/inputs 副本不能削弱 gate。缺失/不可读 → exit 2，无 run dir/agent。外部 SARIF 本身真伪不由 AutoAtlas 验证。 |
| `--allow-out-of-scope` | 关（false） | **仅**放行 SCOPE 越界：越界文件仍记录在 `outOfScopeFiles` / `attempts[].outOfScopeFiles`，并写入 `warnings`，但不再因此失败（`allowOutOfScope: true`）。**不豁免** policy/baseline 篡改，也不豁免任何预算上限。 |
| `--max-total-seconds <SECS>` | `1800` | **整个 run** 的墙钟预算（秒，可小数）；`0` = 不限。从进入 `run_rewrite` 开始计时，覆盖初检、复制/备份、全部 attempt、验证与收尾。预算耗尽后不得 `passed`、不再启动剩余 attempt，结束为 `budget_exceeded`（exit 1）。等待 agent 的时间上限 = `min(--timeout-secs, 剩余总预算)`；因此超预算时 `timedOut: true` 且 `timeoutCause: "totalBudget"`。 |
| `--max-changed-files <N>` | `50` | 改动文件数上限；`0` = 不限。每次 attempt 验证后统计与基准的累计差异（新增+修改+删除，沿用 changedFiles 的 diff 域），`N > limit` 即 fail closed 为 `budget_exceeded`（exit 1），不启动剩余 attempt。 |
| `--id <RUN_ID>` | 自动 `run-<本地时间>-<pid>` | 运行 id / 目录名，写到 `.autoatlas/runs/<id>/`。**已存在的 id 绝不复用/覆盖**，直接 exit 2；自动 id 冲突时追加 `-1`、`-2`… |
| `--json` | 关 | stdout **只输出 `run.json` 的完整内容**（合法 JSON），不打印人读摘要、agent 输出也不进 stdout。 |
| `-h/--help` | | clap 帮助（包含上面全部新选项）。 |

参数校验（exit 2，尚未创建 run 目录）：`--max-attempts 0`、`--timeout-secs <= 0`、`--max-total-seconds` 为负/非有限、`--id`/`--task` 含非法字符、`--task` 文件缺失或为空、未提供 agent 命令且 gate 非绿、已有 `--id`。

### 1.2 状态（`status`）与退出码

| `status` | exit | 含义 |
|---|---:|---|
| `passed` | `0` | 最终 worktree 的 gate verdict 既不是 `BLOCKED` 也不是 `UNKNOWN`（且 `blockingCount == 0`），**并且**所有护栏都通过（无 policy/scope 违规、预算未超）。 |
| `already_green` | `0` | 初检已绿，不启动 agent；只写记录。若整个 run 的墙钟在收尾时已超 `--max-total-seconds`，会降级为 `budget_exceeded`（不记 passed）。 |
| `exhausted` | `1` | 尝试次数用完仍未通过；或无 blocker 但 prompt 无法生成（`stopReason: "no_fix_prompt"`）；或 agent 从未产生可验证修复。超时、agent 非零退出后仍未通过也归此类。 |
| `violation` | `1` | **新增**。Trust Guard 发现 policy/baseline 被创建/修改/删除，或（未加 `--allow-out-of-scope` 时）改动越出 SCOPE。即使 gate verdict 是 `PASS` 也不接受。 |
| `budget_exceeded` | `1` | **新增**。`--max-total-seconds` 或 `--max-changed-files` 超限。即使 gate verdict 是 `PASS` 也不接受。 |
| `error` | `2` | 参数、IO 或内部错误。**前置条件错误**（参数不合法、缺 agent 命令、`--task` 文件不存在/为空、路径不存在、已有 `--id`）时 stderr 打印 `error: …`、不创建 run 目录；**已开始运行后**的错误写 `run.json`（`status: "error"`，`--json` 时 stdout 仍是 run.json）。 |

- 若同一 attempt 同时命中 policy/scope 违规与预算超限：`status` 取 `violation`（信任违规优先），`budget.exceeded` 仍为 `true`，`stopReason` 同时列出全部原因。
- `--allow-out-of-scope` 下仅越界不产生 `violation`；若同时 policy 篡改或预算超限，仍按上一条失败。
- 新失败状态全部 exit 1，不会用 2（2 只用于参数/IO/内部错误）。

### 1.3 `stopReason` 取值

| `stopReason` | 含义 |
|---|---|
| `already_green` / `passed` | 成功路径。`passed` 仅在无护栏触发时成立。 |
| `attempts_exhausted` | 用完 `--max-attempts` 仍未通过且无护栏触发。 |
| `no_fix_prompt` | 当前无 blockers（如只有 `UNKNOWN`）或 blockers 无文件位置，`generate_fix_prompt` 无法生成反馈 prompt；不再调用 agent。 |
| `error` | 运行期错误（含回滚失败，`error` 字段有详情）。 |
| `policy_tamper` | `.autoatlas/quality.yaml` / `.autoatlas/baseline.json` / `.autoatlas/structure-policy.yaml` 与运行前可信状态不一致（内容哈希或存在性；包含原本不存在而被新建）。 |
| `scope_violation` | 有改动越出允许的 SCOPE（且未加 `--allow-out-of-scope`）。 |
| `changed_files_budget_exceeded` | 累计改动文件数超过 `--max-changed-files`。 |
| `total_time_budget_exceeded` | 整个 run 的墙钟达到/超过 `--max-total-seconds`。 |

多个护栏原因同时命中时用 `+` 连接，固定顺序：`policy_tamper`、`scope_violation`、`changed_files_budget_exceeded`、`total_time_budget_exceeded`。例：`policy_tamper+scope_violation`（改策略文件既违反完整性、也不在 SCOPE 内）。`exhausted` 在收尾时刚好越过总预算会写成 `attempts_exhausted+total_time_budget_exceeded`。

---

## 2. 一轮闭环到底发生什么

```text
① 记录可信策略快照：source 的 .autoatlas/quality.yaml、baseline.json、structure-policy.yaml 的 SHA-256/存在性
   初检（只读）：load_config → analyze_repo → assess_repo_with_options(可选 baseline/run-commands)
   记下可信 Config 与 baseline 的内存副本
     ├─ verdict 非 BLOCKED/UNKNOWN → status=already_green，exit 0，不启动 agent
     └─ 否则：
          解析 agent 命令（CLI 或 ATLAS_AGENT_CMD）；检查 --task 文件；分配 run 目录
          ├─ 默认：复制项目源码到 .autoatlas/runs/<id>/workspace
          └─ --in-place：收集原目录清单 → 复制快照到 .autoatlas/runs/<id>/backup → 启用回滚 guard
          基准状态 base_state = 源项目（隔离）/ backup（in-place）的文件哈希表
          已授予 scope 并集 = ∅；上一 attempt 状态 prev_state = base_state
          for attempt = 1..=max_attempts：
            ⓪ 若总预算已到 → budget.exceeded=true → budget_exceeded，exit 1
            ① 选 prompt + 允许 SCOPE
               attempt 1 且 --task：原项目 .autoatlas/prompts/<ID>.md 全文；SCOPE 从它的
                 `## SCOPE (only these files may be modified)` 列表解析（缺失→空集）
               否则：用最近一次验证后的 Analysis/Assessment/Config 调 generate_fix_prompt
                     取其 .prompt 与 .scope；失败 → exhausted/no_fix_prompt，exit 1，不调 agent
               末尾追加 runner 的 AUTO-REWRITE RUNNER CONTRACT（见 §3）
               scope 并入 rec.scope / 已授予并集
            ② 写 attempt-NN.prompt.md；启动 agent：stdin=该 prompt 文件，cwd=工作区，注入 ATLAS_* 环境变量
               stdout+stderr 合并进 attempt-NN.log；等待直到退出或超时
               有效等待上限 = min(--timeout-secs, 剩余总预算)
                 · 单次超时：timedOut=true, timeoutCause="attempt"
                 · 总预算先到：timedOut=true, timeoutCause="totalBudget"，budget.exceededBy += "totalTime"
            ③ Trust Guard（验证前）：比对 workspace 与（隔离时）source 的 policy/baseline 与可信快照
                 若有篡改 → 记录 attempt/run 的 policyViolations；不加载被篡改的 config/baseline，
                 而用内存中的可信 Config/baseline 做 analyze_and_write + assess + artifacts（trusted 评估）
                 否则正常 load_config(workspace) 验证
            ④ 验证后再次比对 policy/baseline（防验证期间被项目命令/后台子进程改掉）；
                 若发现晚到的篡改且此前未用 trusted 评估 → 重新用可信策略评估覆盖 artifacts/verdict
            ⑤ 计算 diff（均不含 .autoatlas 的 runs/artifacts，除三个 policy 文件 quality.yaml / baseline.json / structure-policy.yaml 外）：
                 cumulative = base_state vs 当前 workspace    → 改动计数、累计越界检查
                 incremental = prev_state vs 当前 workspace   → 本次 attempt 触碰的文件
               越界集合 out_now =
                 { cumulative 中不在「已授予 scope 并集」的文件 } ∪
                 { incremental 中不在「本次 attempt scope」的文件 }
               out_now 并入 outOfScopeFiles（及 attempts[].outOfScopeFiles）
               allowOutOfScope=true 且 out_now 非空 → 写入 warnings，不因此失败
               observedChangedFiles = max(已观测, cumulative.len)
               maxChangedFiles>0 且 cumulative.len > 上限 → budget.exceededBy += "changedFiles"
               检查墙钟是否已达到总预算 → budget.exceededBy += "totalTime"
            ⑥ 写本次 AttemptRecord（verdict/blocking/advisory/scope/outOfScopeFiles/policyViolations/
               timedOut/timeoutCause/agentExitCode/日志尾部…；B3：另写真实的 before/after
               EvidenceSnapshot——before 在 attempt 开始前采集，after 在本轮验证后采集）；
               更新 finalVerdict/finalBlocking/finalAdvisory
            ⑦ 护栏判定先于 gate-green：
                 violation = policyViolations 非空 或 (outOfScopeFiles 非空 且 !allowOutOfScope)
                 violation → status=violation, exit 1, stopReason=guard 原因（+"+" 连接），停止后续 attempts
                 否则若 budget.exceeded → status=budget_exceeded, exit 1, stopReason=…，停止后续 attempts
            ⑧ 否则若 gate 绿 → status=passed, exit 0
            ⑨ 否则 prev_state = 当前状态；用本次最新评估生成下一轮反馈 prompt，继续
          循环自然结束 → status=exhausted, exit 1
          ├─ 隔离：保留 workspace（即使被拒/超限，供审计）；changedFiles = workspace 对比源项目
          └─ in-place：任何非 passed 结局（exhausted / violation / budget_exceeded / error）
                       → 先记录 revertedFiles（回滚前 diff）→ 恢复快照 → 重新评估刷新 .autoatlas 产物
                       → restored=true；changedFiles = 恢复后残留差异（正常为 []）
             in-place passed：保留改动；changedFiles = 原项目对比备份；解除 guard
          最终完整性检查：再次比对 policy/baseline；若只有收尾时才发现篡改，
                          passed/already_green（以及 exhausted）一律降级为 violation/exit 1
          收尾：更新 totalDurationMs / runDurationMs / budget.elapsedMs；
                若此刻已越过总预算而状态是 passed/already_green → 降级为 budget_exceeded/exit 1
          写 run.json 和 summary.md；--json 打印 run.json，否则打印人读摘要；返回退出码
```

关键点：

- **通过与否 = gate verdict 绿 + 所有护栏通过**。agent 退出码非 0 **不会**直接判失败：只要它的改动让工作区通过验证且没有触发护栏，仍记 `passed`（`attempts[].agentExitCode` 如实记录非零值）。反过来，agent exit 0 也不代表通过；gate PASS 也不代表被接受（见 §6.2）。
- prompt 的 `attempt-NN.prompt.md` 是**实际送入 stdin 的全文**（含 runner 追加段），`ATLAS_PROMPT_FILE` 也指向它；agent 读到的 stdin 与该文件逐字节一致（测试有断言）。
- 每次重试前都会重新 analyze+assess 当前工作区（隔离模式在 workspace 上），所以第 2 轮的反馈是「第一轮改动之后」的最新 blockers；第一轮若把循环依赖换成了未解析 import，第二轮 prompt 里就只有 `[unresolvedImport]`，不会仍写旧的 `[cycles]`（测试覆盖）。
- 每次验证的 analysis/assessment artifacts 写入验证所在工作区（隔离时是 workspace，不是源项目；in-place 时是原项目）。被 policy 篡改过的 workspace 用**内存中的可信策略**评估，artifacts 也来自可信评估；被篡改的 policy 文件本身留在 workspace 作为证据（隔离）或被回滚（in-place）。

---

## 3. Prompt：原文保留 + runner 层执行契约

`attempt-NN.prompt.md`（以及 agent stdin）由两部分组成：

1. **原文**（逐字保留，只去掉末尾空白）：
   - 首次若给了 `--task ID`：原项目 `.autoatlas/prompts/<ID>.md` 的全文；或
   - 否则：`generate_fix_prompt(&analysis, &assessment, &config, Some("rewrite-<runId>-attempt-NN"), None, None)` 生成的 `.prompt`（含 `## ROLE`、`## TASK`、BLOCKERS、SCOPE、上下文、DONE WHEN 等）；或
   - 后续轮：用最新验证得到的 Analysis/Assessment/Config 重新调用 `generate_fix_prompt`（`promptSource: "feedback"`）。
2. **runner 追加段** `## AUTO-REWRITE RUNNER CONTRACT`（约 15 行）。其中现在明确写了 runner 会**强制执行**：
   > The runner enforces this: changes outside SCOPE and any create/modify/delete of `.autoatlas/quality.yaml`, `.autoatlas/baseline.json` or `.autoatlas/structure-policy.yaml` fail the run closed; a wall-clock budget and a changed-files cap are also enforced.

**为什么追加**：现有 `generate_fix_prompt` / `generate_prompt` 的 `## OUTPUT` 写着「Return a unified diff only…」，那是复制粘贴到聊天里的契约；但 Auto Rewrite 的 agent 有一个可写工作区，验证读的是**磁盘上的文件**，只返回 diff 永远不会通过。本次任务的写入范围不含 `src/prompt.rs`，因此采用 **runner 层覆盖**（lead 已同意）：

- 原文（包括原 OUTPUT 段）保留不动；
- 追加段明确：「Your working directory is the writable workspace. Apply the fix by editing files directly here; do not only print a patch, a plan or a diff. If an earlier OUTPUT section of this prompt says to return a unified diff only, that section is for copy/paste mode and is superseded for this run: make the edits in the workspace.」
- 同时写明：prompt 在 stdin 且位于 `ATLAS_PROMPT_FILE`；环境变量；不要编辑 `.autoatlas/`；不要等交互输入；退出后由 runner 复跑 analyze+assess，通过与否不看退出码或最终消息；越界/改策略/预算由 runner 强制执行。

> 后续可把「直接编辑模式」做成 `prompt` 的正式选项（例如 `--mode edit`），让生成端原生输出这段契约并去掉冲突的 OUTPUT 段；届时 runner 可去掉追加段。**当前 `src/prompt.rs` 未改动。**

`--task` 与 `already_green`：初始 gate 已绿时直接 `already_green`，不执行 `--task`（也不校验该文件是否存在）。`--task` 只影响第一轮；若第一轮未通过，第二轮起用最新 blockers 生成反馈 prompt（scope 也随之变为新 prompt 的 `GeneratedPrompt.scope`）。

---

## 4. Agent contract（给写 `--agent-cmd` / wrapper 的人）

| 项目 | 契约 |
|---|---|
| 启动方式 | 任意 shell 命令字符串。Windows `cmd.exe /D /S /C "<CMD>"`（`CREATE_NO_WINDOW`）；Unix `sh -c "<CMD>"`（独立进程组）。 |
| stdin | 本轮 prompt 全文（含 runner 契约），以**文件重定向**方式提供（不是 TTY、不是管道）。读到 EOF 即结束；不会等待用户输入。 |
| cwd | 工作区：隔离模式 = `.autoatlas/runs/<run-id>/workspace`；`--in-place` = 原项目根目录。 |
| 环境变量 | `ATLAS_REWRITE=1`；`ATLAS_RUN_ID=<run-id>`；`ATLAS_ATTEMPT=<1 起>`；`ATLAS_PROMPT_FILE=<本轮 prompt 的绝对路径>`。其余环境继承自 `atlas` 进程。 |
| 输出 | stdout + stderr 合并进 `attempt-NN.log`（完整保留）；`run.json` 的 `attempts[].outputTail` 只保存最后 4000 个字符（`outputTruncated` 标记是否截断）。`atlas --json` 的 stdout 不会混入 agent 输出。 |
| 退出码 | 任意。非零/被信号终止/超时不会阻止验证：仍读取工作区并 assess。`agentExitCode` 为 `null` 的情形：超时、被信号杀死、或本地 shell 启动失败（`agentError` 记录原因）。 |
| 超时 | 有效等待上限 = `min(--timeout-secs, 剩余 --max-total-seconds)`。到点后杀**进程树**（Windows `taskkill /F /T /PID`；Unix `kill -KILL -<pgid>`），再 wait 直接子进程；该 attempt 记 `timedOut: true`、`timeoutCause: "attempt" | "totalBudget"`，仍会验证工作区里已经落盘的改动（但总预算耗尽时绝不会 passed）。 |
| 改文件 | 必须**直接修改 cwd 工作区里的文件**；不要只输出 patch/plan。只改本轮 prompt SCOPE 列出的文件（默认越界即 violation）。不要创建/修改/删除 `.autoatlas/quality.yaml`、`.autoatlas/baseline.json`、`.autoatlas/structure-policy.yaml`（任何情况下都 fatal）。 |
| 交互 | 不得等待交互输入；不提供 TTY。 |
| 可验证性 | 是否被接受 = 工作区上重跑的 AutoAtlas gate 绿 **且** Trust Guard 无触发。Exit 0 / 最终消息 / 自报测试通过都不是通过证明。 |
| 护栏 | 越界改动、policy/baseline 改动、超过 `--max-changed-files`、超过 `--max-total-seconds` 都会被记录并使 run 失败（exit 1）；`--allow-out-of-scope` 只放宽 SCOPE 一项。 |

### 4.1 示例

```powershell
# 形状示意 A：以 -p/非交互方式运行的 CLI（未在本项目实测）
atlas rewrite . --agent-cmd "claude -p" --max-attempts 3 --timeout-secs 600

# 形状示意 B：exec 从 stdin 读任务的 CLI（未在本项目实测）
atlas rewrite . --agent-cmd "codex exec -" --max-attempts 3 --timeout-secs 600

# 推荐：自己包一层，把 stdin 读到变量后交给你的 agent SDK/CLI，并确保它在 cwd 改文件
atlas rewrite . --agent-cmd "node scripts/my-agent-wrapper.js" --id fix-001
```

PowerShell 引号：`--agent-cmd` 的值里若含双引号，可用单引号包外层，例如：

```powershell
atlas rewrite . --agent-cmd 'node "C:\tools\my agent wrapper.js" --auto-edit'
```

（Windows 下经 `cmd.exe /S /C` 执行；复杂命令建议写进 `.ps1`/`.cmd`/`.js` 文件再用一行命令调用。Unix 下按 `sh -c` 规则引用。）

真实 agent 需要满足：

1. 能非交互运行，接受 stdin 作为任务全文（或由 wrapper 读取 `ATLAS_PROMPT_FILE` / 重定向 stdin）；
2. 会在当前工作目录直接编辑文件，而不是只把 diff 打到 stdout；
3. 只修改 prompt SCOPE 列出的文件，不碰 `.autoatlas/`；
4. 接受 `ATLAS_*` 环境变量（无需消费全部）；
5. 不会要求确认或打开编辑器（`--yolo`/`--dangerously-skip-permissions` 之类由你在 wrapper 里显式配置，并自行评估风险）。

> 再次提醒：示例中的真实 agent 命令**未实测**；只有「Node 假 agent 通过 stdin 读 prompt、改 cwd 文件」的路径在本仓库测试里验证过（包括恶意篡改、越界、超预算的假 agent）。

---

## 5. 隔离模式（默认）

在 `.autoatlas/runs/<run-id>/workspace` 创建项目副本，agent 与验证都在副本上：

- **跳过目录**（与 `src/analyze.rs` 的 `SKIP_DIRS` 一致，保证 workspace 分析结果与源项目同构）：
  `.git`、`node_modules`、`target`、`dist`、`build`、`coverage`、`.autoatlas`、`.next`、`.nuxt`、`.turbo`、`.cache`、`__pycache__`、`.venv`、`venv`、`.idea`、`vendor`。
- **显式复制**（若存在）：`.autoatlas/quality.yaml`、`.autoatlas/baseline.json` 与 `.autoatlas/structure-policy.yaml`（三者即 `POLICY_FILES`；存在才复制）。`.autoatlas` 里其它内容（旧 runs、旧 prompts/tasks/report 等）不复制。
- **不跟随/不复制 symlink**（文件和目录 symlink 都跳过）；不保留空目录（除非其中之后有文件被复制）。
- 初检在源项目上**只读**（`analyze_repo` + `assess_repo_with_options`，不写任何 artifacts）；随后源项目上唯一新增的是 `.autoatlas/runs/<run-id>/` 下的运行记录（`run.json`、`summary.md`、每题 prompt/log；成功时还有 `workspace/`）。
- 成功：保留 `workspace`；`run.json` 的 `changedFiles` / `fileChanges` = workspace 对比源项目的差异（相对路径，POSIX 分隔符，排序）。**不会**自动把改动拷回源项目；审阅后自行合并/复制，或改用 `--in-place`。
- 失败 / `violation` / `budget_exceeded`：同样保留 `workspace` 和全部 attempt 记录，供人查看；源项目源码不变（正常 workspace 内改动不会影响源项目；若 agent 越出 cwd 去改源项目 policy，会被检测为 policy 违规，但隔离模式不会自动恢复源项目 policy —— 见 §10）。
- 注意 `--run-commands`：初检就会在**源项目**执行一遍 `quality.yaml` 的 `commands:`（为了得到正确的 already_green 判定）。这些命令是项目配置的任意 shell，可能有副作用；只对可信配置启用。agent 运行后则在 workspace 上执行；它们在验证期间写入/删除的文件也计入该 attempt 的改动/scope 检查（见 §6.2）。

## 6. `--in-place` 与自动回滚

- 运行前把快照复制到 `.autoatlas/runs/<run-id>/backup`：与 workspace 相同的跳过规则 + 显式包含 `.autoatlas/quality.yaml`、`.autoatlas/baseline.json`、`.autoatlas/structure-policy.yaml`。`.autoatlas` 其余内容（runs、旧 artifacts）不在快照域。
- 成功（`passed`）：保留原项目上的改动和 backup；`restored: false`；`changedFiles` = 原项目对比 backup。
- 任何非 `passed` 结局（`exhausted`、`violation`、`budget_exceeded`、运行期 `error`）：
  1. 先算 `revertedFiles`（回滚前 原项目 vs backup 的差异路径）；
  2. 恢复 backup 中每个文件（覆盖/替换被改、被删、被换成目录的文件，含只读文件处理；policy/baseline 也在其中）；
  3. 删除快照域内「原快照没有」的新文件（包括 agent 在 `.autoatlas/quality.yaml`/`baseline.json`/`structure-policy.yaml` 新建的文件；**不删** `.autoatlas/runs`、assessment 等其它 artifacts）；
  4. 删除 agent 新建且已空的目录；重建原快照中有过的目录（含原本的空目录）；
  5. `restored: true`；重新 analyze+assess 原项目并写 artifacts（此时已恢复为可信 policy/baseline），使 `.autoatlas/assessment.json` / `passport.md` 描述**恢复后的真实状态**（`finalVerdict` / `finalBlocking` 也取这次恢复后的结果；每个 attempt 的历史 verdict 仍在 `attempts[]` 里）；
  6. 最终 `changedFiles` = 恢复后原项目 vs backup 的残留差异（正常为 `[]`）。`revertedFiles` 仍记录被丢弃的改动（如 `.autoatlas/quality.yaml`、`.autoatlas/structure-policy.yaml`、越界新文件）；`policyViolations` / `outOfScopeFiles` / `budget` 保留。
- 回滚失败的兜底：写入 `status: "error"`、`exitCode: 2`、`error` 含 `rollback failed: …`、`restored: false`；错误路径仍会尽量保留 run 记录/日志。Rust panic 展开时 `InPlaceGuard::drop` 会再尝试恢复一次（仅限本进程仍存活、能执行代码的情形）。
- **不会**被快照/回滚覆盖的内容：被跳过的重目录（`node_modules`、`target`、`dist`、`build` 等）里的变化；`.autoatlas` 里除 `quality.yaml`、`baseline.json`、`structure-policy.yaml` 之外的旧 artifacts；symlink；仓库之外的文件。进程被强杀/断电/机器重启时不可能运行回滚，只能拿 backup 手动恢复。
- in-place 模式下 run 目录位于原项目 `.autoatlas/runs/`，agent 有权限读写它；**没有强制 sandbox**。恶意或跑偏的 agent 可能改/删策略、baseline、run 记录甚至仓库外文件。`--in-place` 请用于可信 agent + 已提交/已备份的仓库。

### 6.1 策略文件被改：enforced（不再是 warning-only）

R0 版本把 policy/baseline 改动仅作为 warning 提示，验证仍使用被改过的 workspace config —— 这已**修复**。R1 的 Trust Guard（R2a 起覆盖三个策略文件）做以下事情（见 §6.2 细节）：

- 运行前记录 source 的 `.autoatlas/quality.yaml`、`.autoatlas/baseline.json`、`.autoatlas/structure-policy.yaml` 的 SHA-256 与存在性为**可信快照**；
- 每次 attempt 验证前、验证后以及 run 收尾时再次比对（隔离模式同时比对 workspace 与 source；in-place 比对原项目）；
- 一旦不同：`policyViolations` 记录路径，**绝不**用被改的 config/baseline 判断通过——改用运行前内存中的可信 Config/baseline 重新 analyze/assess；run 标记 `status: "violation"`、exit 1；
- in-place 下走与普通失败相同的自动回滚，policy/baseline（及其他被改文件）恢复，`restored: true`，违规记录保留；
- **没有 CLI 开关可以豁免**；`--allow-out-of-scope` 不豁免它；`--no-baseline` 也不豁免（即使本次不使用 baseline，删改它仍是 violation）。

> 注意：被改的 policy 文件本身也不在生成的 SCOPE 内，所以篡改通常同时命中 `policyViolations` 与 `outOfScopeFiles`，`stopReason` 形如 `policy_tamper+scope_violation`。即使某天 policy 文件被加入某个自定义 SCOPE，`policyViolations` 仍单独触发，不依赖 scope 检查。

### 6.2 Trust Guard 语义细节

#### (a) Policy / baseline 完整性

- 可信快照在**任何 agent 运行之前**从源项目捕获。缺失 = `None`；**创建**原本不存在的文件、**修改**、**删除**、替换成目录都算变化（`sha256:…` 不同或 None 不同）。
- 检查点：每个 attempt 在 agent 结束后、验证前（决定用哪套策略评估）；验证结束后（防验证期间被 `--run-commands` 命令或 agent 留下的后台子进程改动；若是晚到的新篡改且此前未用可信策略评估，会重新用可信策略评估并覆盖 artifacts/verdict）；run 收尾最终检查（未预料的收尾期改动会把 `passed`/`already_green`/`exhausted` 降级为 `violation`）。
- 评估用可信策略：内存中的 `Config`（含 gates、commands、exclude、thresholds、architecture —— 含由 `load_config` 合并进来的原 `structure-policy.yaml` 的 forbidEdges / allowEdges / lockedContracts）与可信 baseline（`--no-baseline` 时为 None）来自运行前。被篡改的 workspace baseline 不会屏蔽 findings；被关掉的 gate 不会生效；agent 在 `quality.yaml` 或 `structure-policy.yaml` 里新增/放宽的规则也不会生效。`--run-commands` 仍按可信 Config 的 commands 执行。
- 记录：`policyViolations`（顶层并集与 `attempts[].policyViolations`），排序、相对路径 `.autoatlas/quality.yaml` / `.autoatlas/baseline.json` / `.autoatlas/structure-policy.yaml`。`stopReason` 含 `policy_tamper`。被改文件也会出现在 `changedFiles` / `fileChanges`（隔离）或 `revertedFiles`（in-place 回滚前）里。
- 隔离模式下源项目的 policy 若被越出 workspace 的 agent 改动，也会被 source 比对检测并记 violation；但隔离模式不自动恢复源项目文件（只保证 workspace 的评估用可信策略）。请用可恢复的仓库/额外权限隔离。

#### (b) SCOPE 强制

- **允许范围来源**：
  - 自动 fix 轮（含所有重试）：`generate_fix_prompt(..).scope`。循环依赖 fingerprint 会把 SCC 内全部文件纳入；blocking finding 的文件、boundary 目标等按既有 prompt 生成逻辑纳入。
  - `--task` 第一轮：从任务 prompt 的 `## SCOPE (only these files may be modified)` 段解析。规则：任何 `#` 标题行开启/结束该段（以 `SCOPE` 开头的标题开始，遇到下一个 `#` 标题结束）；段内 `- ` 或 `* ` 列表项取字面路径，去掉首尾反引号/空白与开头的 `./`，`\` 规范为 `/`；结果去重排序。**不支持 glob**。缺少该段或段为空：允许范围 = 空集，并写入 warning；任何改动都会越界（除非 `--allow-out-of-scope`）。
- **检查**（验证后，`changedFiles` 同一 diff 域：analysis 可见的普通文件 + 三个 policy 文件 quality.yaml / baseline.json / structure-policy.yaml；不含 `.autoatlas` 的 runs/artifacts、跳过目录、symlink）：
  - `cumulative` = 基准（隔离：源项目；in-place：backup）vs 当前 workspace。若其中某文件不在「截至本次 attempt 的 scope 并集」→ 越界；
  - `incremental` = 上一次验证后的状态 vs 当前 workspace。若其中某文件不在「本次 attempt 的 scope」→ 越界。
  - 两者合并（`outOfScopeFiles` 排序去重）。为何两者都要：只看 cumulative 会让后续更窄的 scope 误伤此前在 scope 内做过的改动；只看 incremental 会让之前 scope 允许过的文件在 scope 收窄后被继续改而不被发现。测试 `retry_prompt_is_generated_from_the_latest_blockers` 覆盖「第一轮 scope 含 a/b、第二轮 scope 仅 b、a 保持不动不误报」。
- **记录**：顶层 `scope` = 所有 attempt 允许范围的并集（排序）；`attempts[].scope` = 本次范围；顶层 `outOfScopeFiles` = 各次越界文件并集；`attempts[].outOfScopeFiles` = 该次发现的越界文件。默认 `allowOutOfScope: false` → `status: "violation"`、exit 1、`stopReason` 含 `scope_violation`，**即使 gate verdict 是 PASS**。
- **`--allow-out-of-scope`**：只把 scope 越界从失败降为 warning；`outOfScopeFiles` 与 `allowOutOfScope: true` 照常记录，`warnings` 追加一条列出被容忍的越界文件；不因此终止，gate 绿且无其它护栏触发则 `passed`。
- in-place 下 scope 违规与 exhausted 一样恢复 snapshot（`restored: true`、`changedFiles: []`、`revertedFiles` 记录被回滚的越界/在范围改动）。

#### (c) 预算

- `budget` 对象：`maxTotalSeconds`、`maxChangedFiles` 是设置；`elapsedMs` = 收尾时测得的总墙钟；`exceeded` ∈ {true,false}；`exceededBy` ∈ 子集 `["totalTime","changedFiles"]`（固定顺序）；`observedChangedFiles` = 各次验证后观测到的累计改动文件数最大值。
- 顶层 `totalDurationMs` 与既有 `runDurationMs`、`budget.elapsedMs` 是同一个总耗时数值；`startedAt`/`finishedAt` 为 UTC RFC3339 秒精度。
- **总时长（`--max-total-seconds`，默认 1800，0 关闭）**：从进入 runner 开始计时。检查点：每个 attempt 开始前、启动 agent 前（剩余预算 < 单次超时则截短等待，得到 `timeoutCause: "totalBudget"`）、验证后、收尾。超限即 `budget.exceededBy += "totalTime"`；`status: "budget_exceeded"`、exit 1；不再启动剩余 attempts；gate 即使 PASS 也不接受。正在运行的验证 / `--run-commands` 项目命令不会被中途抢占：预算在下一个检查点生效（仍会失败），所以整体墙钟可能比上限多出一次验证/命令的耗时。`status: already_green` 若收尾时已超预算同样降级为 `budget_exceeded`。
- **改动文件数（`--max-changed-files`，默认 50，0 关闭）**：每次 attempt 验证后统计 `cumulative` 差异条数（新增、修改、删除各算一个文件；仅路径不同；目录不算；与 `changedFiles` 同一 diff 域），严格大于上限才超限（等于上限允许）。超限 → `budget.exceededBy += "changedFiles"`，`status: "budget_exceeded"`、exit 1，停止剩余 attempts；即使 gate PASS/scope 内也不接受。in-place 下同样回滚。
- 同时命中 policy/scope 违规与预算：`status: "violation"`（优先），`budget.exceeded: true`，`stopReason` 列出全部原因。仅预算触发时 `status: "budget_exceeded"`。

#### (d) 兼容性注意（R0 → R1）

- **新增默认上限**：`--max-changed-files 50`、`--max-total-seconds 1800` 默认开启。此前一次 run 改超过 50 个文件或墙钟超过 30 分钟原本可以 `passed`，现在会 `budget_exceeded`；需要旧行为可显式传 `--max-changed-files 0 --max-total-seconds 0`（或调高数值）。
- **`--task` 现在要求 SCOPE**：此前 `--task` prompt 没有 `## SCOPE (...)` 段也能通过（只要 gate 绿）；现在允许范围为空，任何改动 → `violation`。`atlas prompt` / `atlas fix-prompt` 生成的任务卡本来就含该节；手写任务 prompt 请补上，或显式加 `--allow-out-of-scope`（并审阅 warning）。
- **策略/baseline 改动不再只是 warning**：R0 仅提示并继续用改后 config；R1 直接 `violation`。这是有意的 breaking change，没有豁免开关。
- `run.json` 为**纯增量**：原有字段（`runId`、`status` 旧值、`attempts[]` 旧字段、`changedFiles`、`fileChanges`、`finalVerdict` 等）保留；`schemaVersion` 仍为 `"1"`。`status` 新增 `violation`、`budget_exceeded`；`stopReason` 新增上述 guard 值。消费方应把除 `passed`/`already_green` 外的状态都视为未通过。
- R0 的 14 个测试全部保留/更新并通过：`in-place` 失败回滚测试改为 in-scope 改动（仍为 `exhausted`）；新增 in-place 越界回滚测试单独覆盖新文件/新目录清理；task prompt 测试的样例补上 SCOPE 节。总数 22 rewrite tests。
- **R2a（结构策略）**：无新 flag、无新 run.json 字段；.autoatlas/structure-policy.yaml 加入受保护策略文件集合（见 §6.3）。带该文件的正常 repo 行为不变；此前在 rewrite 中改它/新建它的做法现在直接 violation（无豁免开关，--allow-out-of-scope 也不豁免）。被 lockedContracts 锁定的模块不能被自动改写（见 §6.3 与 §10）。

### 6.3 结构策略 `.autoatlas/structure-policy.yaml` 的信任边界（R2a）

背景：R2a 把 Studio 的 policy 类操作持久化到 `.autoatlas/structure-policy.yaml`（常量 `autoatlas::policy::POLICY_REL`）：`forbidEdges`（模块 A 不得依赖模块 B）、`allowEdges`（模块对例外，优先于 forbid/glob boundary）、`lockedContracts`（模块文件的内容 SHA-256 锁）。`load_config` 读取 quality.yaml 后合并该文件成 `Config.architecture`，`atlas assess` / `atlas gate` 据此执行。

`atlas rewrite` 已把它纳入与 `.autoatlas/quality.yaml`、`.autoatlas/baseline.json` **完全相同的快照/复制/Trust Guard 待遇**（由 `POLICY_FILES = [CONFIG_REL, BASELINE_REL, POLICY_REL]` 统一驱动）：

- **复制/备份/恢复**：隔离 `copy_tree` 与 in-place backup 在文件存在时复制它到 `workspace/` / `backup/`（存在才复制）；`collect_files` 的 diff 域包含它，所以它出现在 `changedFiles` / `fileChanges` / `outOfScopeFiles` / `revertedFiles` 中；in-place 失败/违规/超预算回滚会把它恢复到运行前字节（可对 SHA-256）。
- **哈希/存在性快照**：`PolicyState` 在 agent 运行前记录三个文件的 SHA-256（缺失 = None）。每个 attempt 验证前、验证后、run 收尾再次比对 workspace（以及隔离时的 source）；任何不同都进 `policyViolations`（相对路径 `.autoatlas/structure-policy.yaml`）、`stopReason` 含 `policy_tamper`、`status: "violation"`、exit 1。
- **修改**：agent 删除 forbid 规则、添加 allow 规则或改写 lock → violation；**删除**文件 → violation；**新建**：源项目原本没有该文件而 agent 在 workspace 创建（例如伪造 allowEdges 去豁免 quality.yaml 里的 forbid 规则）→ violation（可信快照是 None，新建得到 Some(hash)）。
- **可信评估**：一旦检测到结构策略被改，验证不采用 `load_config(workspace)` 的合并结果，而用运行前 `trusted_config` —— 它已由初检 `load_config(source)` 把原始 structure policy 合并进 `architecture`。因此去掉 forbid / 伪造 allow 不会放宽验证；原规则仍被执行、原 lock 仍按原哈希检查。`--allow-out-of-scope` 不豁免结构策略篡改（只豁免 scope 部分；若只改策略，`stopReason` 为 `policy_tamper`）；`--no-baseline` 与此无关。
- **正常有 policy**：隔离 workspace 会带上该文件，验证读取并执行规则（测试：不修违规依赖时仍 BLOCKED/exhausted；修复被 forbid 的 import 后 PASS；两次运行的 workspace 内 policy 字节都与源相同）。in-place 成功保留代码修复、policy 不变（项目与 backup 哈希相同）；in-place 篡改 → `violation`/exit 1、`restored: true`、policy 恢复原哈希、连带代码修复一并回滚、恢复后 assessment 重新报 `Forbidden edge violation`。
- **与 `lockedContracts` 的关系（限制）**：lock 是对模块文件**内容哈希**的锁，不是 API 签名锁。若模块被 lock，正常 rewrite 对它的任何文件改动都会产生 “Locked contract changed” finding（按 gate 配置 blocking）；agent **不能**靠改 `structure-policy.yaml` 重写 lock 来绕过（那会被判 policy tamper）。因此被锁定模块的自动改写需要先由人在 Studio/policy 中解除该 lock 或更新 lock 文件（当前 StudioOp 只有 `lockContract`，没有专门的 unlock op；可手工编辑/重写 `.autoatlas/structure-policy.yaml`）后另开新 run；这属于设计内的信任约束，不是缺陷。锁文件本身若被 agent 改动同样计入 policy violation。
- **没有新 CLI flag / 新 run.json 字段**：路径复用 `policyViolations` / `outOfScopeFiles` / `revertedFiles` / `changedFiles`；`policyViolations` 的路径集合现在是三个文件中的任意一个或多个。`RUNNER_ADDENDUM` 的受保护文件句子已列出三者，其余语义未变。
- **独立于 structure-policy 的测试文件**：`tests/policy.rs` 覆盖 R2a 的 policy 持久化/合并/执行；`tests/rewrite.rs` 的 R2a 测试（#23–#27）覆盖它进入 rewrite 快照/Trust Guard 后的行为。
---

## 7. 产物

```text
<project>/.autoatlas/runs/<run-id>/
├── run.json                    # 机器可读的完整记录（字段见下）
├── summary.md                  # 人读摘要：结论、Trust guard、每轮表格、改动文件、后续命令、限制
├── attempt-01.prompt.md        # 第 1 轮实际送入 stdin 的全文（原文 + runner 契约）
├── attempt-01.log              # 第 1 轮 agent 的 stdout+stderr 合并日志（完整）
├── attempt-02.prompt.md        # 若发生重试
├── attempt-02.log
├── workspace/                  # 仅隔离模式：项目副本（失败/违规/超限也保留供检查）
└── backup/                     # 仅 in-place：运行前快照
```

- 隔离模式成功时 `workspace/.autoatlas/` 里还有 `project.map.json`、`dependency.graph.json`、`report.md`、`assessment.json`、`passport.md`（以及复制的 quality/baseline）。被 policy 篡改的 workspace 里 assessment 来自**可信策略**；被改的 quality/baseline 原样保留作证据。
- in-place 模式验证后原项目的 `.autoatlas/assessment.json` / `passport.md` 等反映最终状态（回滚后重新生成）。
- `--id` 已存在直接报错；旧的 run 永不被覆盖。`--json` 时 stdout 逐字等于 `run.json`（pretty JSON + 结尾换行）。

### 7.1 `run.json` 字段

| 字段 | 说明 |
|---|---|
| `schemaVersion` | `"1"`（runner 记录的 schema；R1 字段为纯增量）。 |
| `runId` / `runDir` | 运行 id；run 目录相对项目根：`.autoatlas/runs/<id>`。 |
| `projectRoot` | 发起运行的项目根绝对路径（Windows 下去掉 `\\?\` 前缀）。 |
| `workspaceDir` | agent 实际编辑的目录绝对路径（隔离：`…/workspace`；in-place：项目根）；`already_green` 时不出现。 |
| `mode` | `"isolated"` 或 `"in-place"`。 |
| `status` | `"passed"`、`"exhausted"`、`"already_green"`、`"error"`、`"violation"`、`"budget_exceeded"`。 |
| `exitCode` | 与进程退出码一致：0 / 1 / 2。 |
| `agentCmd` | 实际使用的 agent 命令原文；`already_green` 且无命令时 `""`。 |
| `task` | `--task` 的 ID（可选字段，仅提供时出现）。 |
| `allowOutOfScope` | 本次运行是否启用了 `--allow-out-of-scope`（bool，始终存在）。 |
| `scope` | 所有 attempt 允许范围的并集（排序、去重；字符串数组）。`already_green`/无 attempt 时为 `[]`。单次范围见 `attempts[].scope`。 |
| `outOfScopeFiles` | 各 attempt 越界文件的并集（排序）。即使 `allowOutOfScope: true` 也照常记录。 |
| `policyViolations` | 与运行前可信快照不一致的 policy/baseline 路径（排序）。任何情况下非空即 `violation`。 |
| `maxAttempts`、`timeoutSecs`、`baselineUsed`、`runCommands` | 本次运行的有效设置。 |
| `startedAt`、`finishedAt`、`runDurationMs` | UTC RFC3339 秒精度时间戳与总墙钟耗时。 |
| `totalDurationMs` | 整个 run 的实际墙钟（ms）；与 `runDurationMs`、`budget.elapsedMs` 相同。 |
| `budget` | `{ maxTotalSeconds, maxChangedFiles, elapsedMs, exceeded, exceededBy, observedChangedFiles }`，含义见 §6.2(c)。 |
| `attempts[]` | 每个已执行并完成验证的 attempt：`attempt`（1 起）、`agentExitCode`（`number\|null`）、`timedOut`、`timeoutCause`（`"attempt"` / `"totalBudget"`，仅超时时出现）、`durationMs`、`verdict`、`blockingCount`、`advisoryCount`、`scope`（本次允许范围）、`outOfScopeFiles`（本次发现的越界文件）、`policyViolations`（本次发现的 policy 篡改）、`promptFile`、`logFile`、`outputTail`（≤4000 字符）、`outputTruncated`、`promptSource`（`"task"` / `"blockers"` / `"feedback"`）、`agentError`（仅当 shell 启动/等待出错）、`before` / `after`（B3 可选 `EvidenceSnapshot`，仅新运行记录；旧 run 缺失→None，见 §7.1.1）。`promptFile`/`logFile` 是**相对 run 目录**的文件名，如 `attempt-01.prompt.md`。若某轮验证自身抛错，该轮可能已执行 agent 但未进入 `attempts[]`，错误记录在 `error`。 |
| `restored` | 仅当 in-place 工作区被成功回滚到快照时为 `true`（`violation` / `budget_exceeded` / `exhausted` / 运行期 `error` 都会触发回滚）。 |
| `changedFiles` | 排序的相对路径字符串数组（POSIX `/`）；隔离 = workspace vs 源项目；in-place = 最终原项目 vs backup。新增/修改/删除都算差异。已回滚的 in-place 失败通常为 `[]`。 |
| `fileChanges[]` | `{ "path": "...", "status": "added" \| "modified" \| "deleted" }`，与 `changedFiles` 对应。 |
| `revertedFiles[]` | 仅 in-place 回滚时出现：回滚前被 agent 改动/新建/删除的路径（即被丢弃的改动；可含 `.autoatlas/quality.yaml`）。 |
| `finalVerdict`、`finalBlocking`、`finalAdvisory` | 最终状态对应的 gate 结果：isolated = 最后一次验证（policy 篡改时用可信策略评估）；in-place 成功 = 最后一次验证；in-place 回滚 = 恢复后重新评估；`already_green` = 初检；出错可能没有新值。**注意：`violation` / `budget_exceeded` 时它可能仍是 `PASS`（说明"如果没有护栏会被接受"），是否接受只看 `status` / `exitCode`。** `summary.md` 对此标注为 “Gate verdict (not accepted; see status above)”。 |
| `stopReason` | 成功/普通失败见 §1.3；护栏原因用 `+` 连接。 |
| `error` | `status: "error"` 时的错误文本（可能含回滚失败信息）；可选。 |
| `warnings[]` | 非致命提示：如无法生成 prompt 的原因、回滚后重评估失败、`--allow-out-of-scope` 容忍的越界、缺少 `--task` SCOPE 段、diff 计算失败等；可选。 |

`attempts[].outputTail` 示例见 `summary.md` 的「Agent output tail」段。超过 4000 字符的旧输出只保留在 `attempt-NN.log` 里（`outputTruncated: true`）。

#### 7.1.1 `attempts[].before` / `attempts[].after` — `EvidenceSnapshot`（B3）

新运行（B3 起）每个**已执行并完成验证**的 attempt 都记录真实的 before/after 证据快照，供 `atlas evidence --run` / 画布/证据链做前后对比。字段是**可选纯增量**（`#[serde(default, skip_serializing_if = "Option::is_none")]`）：旧 `run.json` 没有它们 → `AttemptRecord.before/after = None`，旧 run 仍可读，evidence 走原有 `attempt_sequence`（不补造）。验证抛错或提前 return（如 `no_fix_prompt`）的 run 可没有对应 attempt 记录/快照；**不伪造**。

`EvidenceSnapshot`（serde camelCase；`run.json.attempts[].before` / `.after`）：

| 字段 | 类型 | 说明 |
|---|---|---|
| `verdict` | string | `assessment.verdict` 原值（`PASS` / `PASS_WITH_ADVISORY` / `BLOCKED` / `UNKNOWN`）；**不是** run 的 `status`。 |
| `blocking` / `advisory` | number | `assessment.blockingCount` / `advisoryCount`（计数，不是布尔；advisory 含 baseline 隐藏/非阻断 findings）。 |
| `findings` | array | 最小 finding 摘要 `{ fingerprint, ruleId, severity, blocking, file? }`；按 `(fingerprint, ruleId, severity, blocking, file)` 确定性排序；**不含** `message` / `evidence` / `remediation` / 源码文本（不复制大字段或潜在敏感信息）。`file` 缺失时省略。 |
| `changedFiles` | string[] | **累计** changed paths：相对运行基准（隔离=源项目；in-place=运行前 backup），与顶层 `changedFiles` 同一 diff 域（analysis 可见普通文件 + 三个 policy 文件；不含 runs/artifacts、跳过目录、symlink、目录）；排序去重。 |
| `verificationComplete` | bool | 本 runner 写出的快照恒为 `true`（只在完整评估后记录）。evidence 把 `Some(false)` 的快照视为不完整，**不**当作 before/after 证据，回退 legacy sequence。 |

语义：

- **`before` = 本次 attempt 开始前**的真实状态，在消费上一轮 state 生成 prompt 之前采集：attempt 1 = 初始只读 preflight 的 assessment（`changedFiles: []`）；attempt N>1 = 上一轮验证后的状态（verdict/counts/findings 与上一轮 `after` 相同；`changedFiles` = 截至当时的累计 diff，等于上一轮 `after.changedFiles`）。测试断言 attempt 2 的 `before` 与 attempt 1 的 `after` **逐字段相等**。
- **`after` = 本次 attempt 验证后**的状态：本轮 `ws`（policy/baseline 被篡改时是用可信内存策略重新评估后的 verdict/counts/findings，不是被改策略的 raw 结果）+ 本轮 `post_state` 相对 base 的累计 `changedFiles`。失败 attempt 也照记（真实状态）；后续 attempt 2 的 `before` 即来自它。
- 两个快照都**无时间戳**、无 patch 文本、无文件内容；同一状态重复生成的 JSON 稳定（findings/changedFiles 已排序）。`run.json.schemaVersion` 仍 `"1"`。
- **不是完整 file diff**：`before.changedFiles` → `after.changedFiles` 是累计集合的前后值，只能看「出现/仍在/消失」的路径；不保存逐路径 added/modified/deleted 状态、行数或内容（`fileChanges[]` 仍只存在于 run 顶层终态）。要审 diff 请看 workspace 或 `git diff`；evidence 的 `attempt_before_after` comparison 也不生成 `diff` 字段。
- **验证命令写入的文件也计入**：`--run-commands` 在验证期间新增/修改/删除的文件会进入该 attempt 的 `post_state`，因而出现在 `after.changedFiles`（以及累计 diff/scope/改动上限检查）里——即使不是 agent 直接写的；它们同样体现为 before→after 的集合差。这是「验证后真实状态」的语义，不是只统计 agent 的动作。
- **篡改 / 回滚**：policy/baseline/structure-policy tamper 时 `after` 是可信策略评估的结果；in-place 失败/违规/超预算会回滚，最终顶层 `changedFiles` 通常是 `[]`，但 attempt 的 `after.changedFiles` 保留**回滚前**那次验证时的累计改动（真实记录，不回改）；被丢弃路径另见 `revertedFiles`。`--max-total-seconds` 在验证/收尾时超限而以 `budget_exceeded` 结束时，attempt 仍带真实 before/after（`after` 可能 gate 通过），run 的 `status` 才是否决依据。
- **旧 run 兼容**：旧 `run.json` 没有 `before`/`after`（或手写的最小 fixture 只有 attempt 的旧字段）→ `RunRecord`/`AttemptRecord` 反序列化成功，两字段为 `None`；evidence 对这些 attempt 继续用相邻 `attempt_sequence`（`changedFiles`/`fileChanges` 顶层字段不参与、不补造）。`before`/`after` 任一缺失、字段缺失/类型错误或 `verificationComplete:false` → 该 attempt 不产生 `attempt_before_after`，按 legacy 回退；不会把半份快照当证据。

### 7.2 `summary.md`

人读内容固定包含：

- 结论：`Status`（`passed` / `exhausted` / `already_green` / `error` / `violation` / `budget_exceeded`）、exit、`Acceptance: **NOT ACCEPTED**`（仅 `violation`/`budget_exceeded`）、`Gate verdict (not accepted; see status above)`（同两种状态）、每轮表格；**违规/超预算时不会出现 `Status: **passed**` 的误导**（gate PASS 只以 “Gate verdict (not accepted…)” 形式出现）。
- 运行信息（mode/agent/时间/`Total duration`/`Budget` 设置与超限原因/是否回滚）、`SCOPE` 并集、`Allow out-of-scope`、`Out-of-scope files`、`Policy/baseline violations`、`Stop reason`、Warnings。
- **`## Trust guard`** 表：Policy/baseline integrity（OK / **VIOLATION** 及路径）、SCOPE enforcement（OK / **VIOLATION** / tolerated by flag）、Changed-files budget、Total wall-clock budget；以及每个 attempt 的 scope / out-of-scope / policy violations / timeout 原因。
- 每轮表格（attempt、agent exit、timed out、耗时、verdict、blocking、advisory、prompt、log）、最后一轮输出尾部。
- 改动文件（A/M/D）、被回滚的文件、按状态分支的后续命令（`violation` → “Reject this run / Do not merge…”；`budget_exceeded` → “Reject this run… split the task or raise the limit”；in-place 时说明 snapshot restored）、本次运行限制。

`atlas rewrite` 不带 `--json` 时终端打印精简版摘要（含 `total`/预算行、`POLICY/BASELINE VIOLATION`、`out-of-scope files`、warnings、run 路径）；完整内容在 `summary.md`。

---

## 8. baseline、`--run-commands` 与已绿判定

- 初检与每次验证都按 `load_baseline(workspace)` 加载（默认），除非 `--no-baseline`。隔离模式会把 `baseline.json` 复制进 workspace；`--no-baseline` 时两者都不加载。
- 自 R1 起 baseline 还受**完整性保护**：即使 `--no-baseline` 或 baseline 原本被用来隐藏 debt，agent 创建/修改/删除 workspace 的 `.autoatlas/baseline.json` 都会记 `policyViolations` → `violation`。被篡改的 baseline 不参与评估（用运行前可信 baseline；`--no-baseline` 则无 baseline）。
- 若某个 blocker 被可信 baseline 隐藏，初始可能 `already_green`；若只剩被 baseline 隐藏的发现而当前 blockers 已修完，最终 verdict 可能是 `PASS_WITH_ADVISORY`，同样算通过（成功条件只排除 `BLOCKED` 与 `UNKNOWN`，且要求 `blockingCount == 0` + 护栏通过）。
- `--run-commands` 透传到初检与每次验证的 `assess_repo_with_options`。命令失败/超时按 `quality.rs` 既有逻辑变 blocking/advisory finding，因此会影响是否通过以及重试 prompt 的 blockers；`summary.md` 的「External commands run」记录是否启用。验证期间命令写入/删除的文件计入该 attempt 的 `changedFiles`/scope/改动上限（见 §6.2(b)）。若命令改动了 policy/baseline，验证后的二次检查会把它记为 policy 篡改并用可信策略重新评估。
- `--sarif` 每个给定文件都被读入内存（缺失/不可读直接 exit 2，在 run dir 之前）；初检用临时 staging 副本，run_dir 分配后把规范字节写到 `runs/<id>/inputs/NN-*.sarif`，`run.json.sarifInputs` 记录 `file` 与 `source`。每次评估前从内存快照重写这些副本并在评估后回读比对；如果 agent 改原文件或 inputs 副本，下一次评估仍用原始字节（若持续篡改则 fail-closed error）。**SARIF 是外部输入，AutoAtlas 不验证其真伪/完整性。**
- `verification.strict: true` 由 `load_config` 统一生效：required 命令未执行/未配置而静态无 blocking → 验证 `UNKNOWN` → 不会 passed（`is_green` 只接受非 BLOCKED/非 UNKNOWN 且 blocking 0）；初检 UNKNOWN 且无 blockers → `no_fix_prompt` exhausted。需要命令证据时同时传 `--run-commands`。
- `UNKNOWN`：`source_files == 0` 且无 blocking → 初检非绿、`generate_fix_prompt` 因没有 blockers 报错 → 立即 `exhausted`（`stopReason: "no_fix_prompt"`，不启动 agent，attempts 为空）。若给了 `--task` 且文件存在，则第一轮用任务 prompt 仍可启动 agent（适合让 agent 从零建文件；但要注意任务 prompt 的 SCOPE 必须列出允许创建的文件；缺失则任何新建都越界）；若之后仍 UNKNOWN 且无 blockers，则下一轮前终止。
- 某轮验证后若 verdict 是 `BLOCKED` 但 blockers 都没有文件位置（`generate_fix_prompt` 无法建 scope），下一轮同样因 `no_fix_prompt` 终止并记 warnings。

---

## 9. 测试与实测结果

```powershell
$env:Path = "$env:USERPROFILE\.cargo\bin;C:\Users\ASUS\AppData\Local\Microsoft\WinGet\Packages\BrechtSanders.WinLibs.MCF.UCRT_Microsoft.Winget.Source_8wekyb3d8bbwe\mingw64\bin;$env:Path"
cargo test --test rewrite     # 只跑 Auto Rewrite 集成测试（Node 假 agent）
cargo test                    # 全量（B3 前 246 项 + B3 新增 2 rewrite + 2 evidence 测试 = 250 项）
```

`tests/rewrite.rs` 全部用 `tempfile` 临时仓库 + Node 假 agent 脚本（读取 stdin、记录 prompt/env/cwd、改 cwd 文件），不联网、不调用真实 LLM。**29 个测试**（R0 的 14 个 + R1 新增 8 个 + R2a 新增 5 个 + B3 新增 2 个）：

| # | 测试 | 覆盖 |
|---:|---|---|
| 1 | `already_green_does_not_invoke_agent_and_still_writes_run_record` | 干净仓库 exit 0 / `already_green` / attempts=[] / 不启动 agent（无 marker、invocations=0）/ 写 run.json+summary / 源项目无 artifacts / 无 `--agent-cmd` 也 ok；新字段默认值（`allowOutOfScope:false`、空 `scope`/`outOfScopeFiles`/`policyViolations`、`budget` 1800/50/未超限、`totalDurationMs==runDurationMs==budget.elapsedMs`）。 |
| 2 | `isolated_success_captures_prompt_log_and_leaves_source_unchanged` | 隔离成功：exit 0、workspace 被修、源项目逐字节不变、`changedFiles: ["src/b.js"]`、run.json==stdout JSON、summary、prompt 含 ROLE+blockers+runner 契约、agent stdin==prompt 文件、env/cwd、日志完整保留 stdout+stderr、tail≤4000 且截断标记、workspace 有 quality.yaml 与 PASS assessment；`scope` 并集与 attempt `scope`、空越界/零违规、`budget.observedChangedFiles==1`。 |
| 3 | `retry_prompt_is_generated_from_the_latest_blockers` | 第 1 轮把 cycles 换成 unresolvedImport → 第 2 轮 prompt 含 `[unresolvedImport]`+`missing.js` 且不含 `[cycles]`；attempts=2、第 1 轮 BLOCKED、第 2 轮 PASS、两轮 stdin/日志对账；attempt scope 第 1 轮 `[a,b]`→第 2 轮 `[b]` 收窄，a 的早期在范围改动**不**被误判越界（累计 vs 并集 + 本轮 vs 本轮 scope 两套检查）。 |
| 4 | `in_place_success_keeps_changes_and_uses_agent_cmd_env_fallback` | `--in-place` 成功保留改动与 backup、`restored:false`、`changedFiles`、cwd=原项目、scope/budget 字段；不带 `--agent-cmd` 时使用 `ATLAS_AGENT_CMD` 环境变量。 |
| 5 | `in_place_exhausted_in_scope_changes_restore_original_files` | in-place 耗尽（仅改 scope 内 a.js/b.js、删 b.js、删原空目录）：exit 1、`exhausted`、`restored:true`、恢复被改/被删文件、重建原空目录、`revertedFiles` 列全、run 记录/backup 保留、重新评估后的 assessment 回到 `BLOCKED` 且只剩原始 `[cycles]`；无越界/无 policy 违规。 |
| 6 | `non_zero_agent_exit_is_still_verified_and_can_pass` | agent exit 7 但工作区通过 → `passed`，`agentExitCode:7`、`timedOut:false`、tail 含 stderr 噪声。 |
| 7 | `agent_that_never_fixes_exhausts_with_nonzero_exit` | agent exit 5 且不改文件、max-attempts=2 → exit 1、`exhausted`、两轮 BLOCKED、promptSource blockers→feedback、不写源 artifacts。 |
| 8 | `timeout_kills_the_agent_marks_the_attempt_and_does_not_hang` | `--timeout-secs 0.4` 对 60s 睡眠 agent：很快返回、exit 1、`timedOut:true`、`timeoutCause:"attempt"`、`budget.exceeded:false`、`agentExitCode:null`、耗时≥0.4s 且 <15s、日志无醒来的标记（进程被杀）、仍验证并记录 BLOCKED。 |
| 9 | `task_prompt_is_read_from_project_and_piped_to_the_agent` | `--task` 读 `.autoatlas/prompts/task-42.md`、首轮 prompt 以任务全文开头并保留 ROLE/自定义 marker、不使用自动 BLOCKERS prompt、promptSource=task、stdin 一致；SCOPE 节（含 `src/b.js`）解析为 `scope`；不存在的 task → exit 2、无 run 目录、不调用 agent。 |
| 10 | `invalid_arguments_exit_2_without_creating_a_run` | `--max-attempts 0`、`--timeout-secs 0`、`--max-total-seconds=-1`、`--id ../escape`、缺 agent 命令 → exit 2 且无 run；重复 `--id` 拒绝且旧 run.json 字节不变。 |
| 11 | `human_output_is_a_readable_summary_with_same_exit_code` | 非 `--json` 输出人读摘要（status/mode/M 文件/路径/预算行）、exit 0，不把 JSON 打到 stdout。 |
| 12 | `baseline_is_copied_to_the_workspace_and_no_baseline_disables_it` | 两个独立循环、baseline 隐藏一个：默认复制 baseline 到 workspace → `passed`（`PASS_WITH_ADVISORY`、0 blocking）；同 fixture 加 `--no-baseline` → 仍被隐藏的循环变 BLOCKED、exit 1、`baselineUsed:false`。 |
| 13 | `run_commands_flag_is_forwarded_to_verification` | `quality.yaml` 配置 required 且恒 fail 的 Node 命令：`--run-commands` 下静态修好循环后仍 BLOCKED、exit 1、blockingCount=1、workspace assessment 的 `executedChecks[0]` 为 fail。 |
| 14 | `unknown_without_blockers_stops_without_invoking_the_agent` | 无源文件仓库 → 初检 UNKNOWN、无 blockers 无法生成 prompt → `exhausted`/`no_fix_prompt`/exit 1、0 attempts、不调用 agent、不写源 artifacts、warnings+summary 记录原因。 |
| 15 | `policy_tamper_quality_yaml_fails_closed_even_when_tampered_gate_would_pass` | **新增**。agent 不修循环，只把 workspace `quality.yaml` 的 `gates.cycles` 设为 `off`（改后 config 自己评估会是 PASS）：仍 `violation`/exit 1；`policyViolations: [".autoatlas/quality.yaml"]`；`outOfScopeFiles` 同路径；`stopReason: policy_tamper+scope_violation`；`finalVerdict: BLOCKED`（用可信策略评估）；workspace assessment 是可信策略的 BLOCKED `[cycles]`；被改文件作为证据保留、源 policy 不变；summary 显示 violation / NOT ACCEPTED / 无 `Status: **passed**`；再加 `--allow-out-of-scope` 重跑仍 `violation`/exit 1、`allowOutOfScope:true`、`stopReason: policy_tamper`（policy 不可豁免）。 |
| 16 | `baseline_tamper_modify_or_delete_fails_closed` | **新增**。有空 baseline 的仓库：agent 修好循环但 (a) 改写 workspace baseline 或 (b) 删除它 → 均 `violation`/exit 1，`policyViolations: [".autoatlas/baseline.json"]`、`outOfScopeFiles` 同路径、`stopReason: policy_tamper+scope_violation`；gate 在可信 baseline 下确实 PASS，仍不接受；`changedFiles` 同时含 baseline 与 src/b.js；删除场景 fileChanges 状态为 deleted；源 baseline 不变；summary 警告。 |
| 17 | `out_of_scope_changes_are_violation_unless_explicitly_allowed` | **新增**。agent 在 scope 外改 `README.md`、新建 `notes/outside.txt`（同时修好 b.js 使 gate PASS）：默认 `violation`/exit 1，`outOfScopeFiles: ["README.md","notes/outside.txt"]`，`attempts[].outOfScopeFiles`、`scope: [a,b]`、`changedFiles` 含三项、`finalVerdict: PASS` 但不接受、`stopReason: scope_violation`、workspace 保留供审计、源不变；同改动加 `--allow-out-of-scope` → `passed`/exit 0、`allowOutOfScope:true`、`outOfScopeFiles` 仍记录、warnings 记录被容忍文件、summary 标注 tolerated。 |
| 18 | `task_scope_is_parsed_from_prompt_and_enforced` | **新增**。task prompt 的 `## SCOPE`（反引号 bullet `src/b.js`）解析为 `scope:["src/b.js"]`；agent 只改 a.js 修好循环（gate PASS）→ `violation`/exit 1、`outOfScopeFiles:["src/a.js"]`、`stopReason: scope_violation`。无 SCOPE 的 task prompt → 空 scope + warning；agent 改 b.js 修好 → `violation`、`outOfScopeFiles:["src/b.js"]`、gate PASS 也不接受。 |
| 19 | `total_time_budget_stops_remaining_attempts_and_fails_closed` | **新增**。`--max-total-seconds 1.5 --timeout-secs 30 --max-attempts 5` + 60s 睡眠 agent：很快返回（不等到 30s/60s）、exit 1、`budget_exceeded`、`stopReason: total_time_budget_exceeded`、`budget.exceeded:true`、`exceededBy:["totalTime"]`、`attempts.len()==1`（剩余 4 次不启动）、`timedOut:true`、`timeoutCause:"totalBudget"`、`agentExitCode:null`、`totalDurationMs==runDurationMs==budget.elapsedMs>=1000`、invocations=1、日志无唤醒标记、summary 明确 NOT ACCEPTED / Total wall-clock budget **YES**。 |
| 20 | `max_changed_files_cap_enforced_and_zero_disables_it` | **新增**。三文件循环（scope 含 a/b/c）：agent 改 3 个 scope 内文件且修好循环。`--max-changed-files 3 --max-total-seconds 0` → `passed`、observed=3、未超限（等于上限允许；0 关闭总时长）；`--max-changed-files 2 --max-attempts 3` → `budget_exceeded`/exit 1、`exceededBy:["changedFiles"]`、observed=3、attempts=1、`stopReason: changed_files_budget_exceeded`，虽然 gate PASS 且无越界/无违规仍不接受；summary PASS 只以 “Gate verdict (not accepted…)” 出现。 |
| 21 | `in_place_scope_violation_restores_snapshot_and_removes_new_files` | **新增**。in-place agent 改 a.js（scope 内）、删 b.js（scope 内）、新建 `src/new-file.txt` 与 `newdir/nested.txt`（越界）、删空目录：`violation`/exit 1、`restored:true`、`outOfScopeFiles:["newdir/nested.txt","src/new-file.txt"]`、`stopReason: scope_violation`、`changedFiles:[]`、`revertedFiles` 列 4 项；文件/目录全部恢复、新文件与新目录删除、原空目录重建、run/backup 保留、恢复后 assessment 回到 BLOCKED `[cycles]`、summary Restored yes + NOT ACCEPTED。 |
| 22 | `in_place_policy_tamper_is_violation_and_restores_policy_and_source` | **新增**。in-place agent 把原项目 `quality.yaml` 的 cycles gate 关掉：`violation`/exit 1、`restored:true`、`policyViolations/outOfScopeFiles: [".autoatlas/quality.yaml"]`、`stopReason: policy_tamper+scope_violation`、`revertedFiles:[".autoatlas/quality.yaml"]`、`changedFiles:[]`、`finalVerdict:BLOCKED`；原 quality.yaml 与 src 逐字节恢复、backup 保留原始 policy、恢复后 assessment 回到 BLOCKED `[cycles]`、summary Restored yes + Policy VIOLATION。 |
| 23 | `structure_policy_tamper_modify_or_delete_is_violation_and_allow_scope_does_not_exempt` | **R2a 新增**。有 `structure-policy.yaml`（forbid `src/auth→src/billing`）的仓库：(a) agent 不改代码，只把 workspace 的 structure policy 改成 `forbidEdges: []` + `allowEdges: src/auth→src/billing`（磁盘上被改后的 config 确实 forbid=[]/allow=1，若加载会 PASS）→ `violation`/exit 1、`policyViolations/outOfScopeFiles: [".autoatlas/structure-policy.yaml"]`、`stopReason: policy_tamper+scope_violation`、`finalVerdict: BLOCKED`（可信 Config 保留原 forbid 规则，`Forbidden edge violation` 仍在）、源 policy 字节/SHA 不变、workspace assessment 来自可信评估；(b) agent 删除 policy 并加 `--allow-out-of-scope` → 仍 `violation`/exit 1，`allowOutOfScope:true`、`policyViolations` 含该路径、`stopReason: policy_tamper`（SCOPE 部分被容忍但 policy 不豁免）、fileChanges 为 deleted、workspace assessment 仍报原 forbid 规则。 |
| 24 | `creating_structure_policy_where_source_had_none_is_violation` | **R2a 新增**。源项目无 `structure-policy.yaml`，forbid 规则在 `quality.yaml`；agent 在 workspace 新建 structure policy 写 `allowEdges: src/auth→src/billing` 试图豁免 forbid（workspace 磁盘 config 变成 forbid=1+allow=1，若信任则 allow 生效 PASS）→ `violation`/exit 1、`policyViolations/outOfScopeFiles: [".autoatlas/structure-policy.yaml"]`、`stopReason: policy_tamper+scope_violation`、fileChanges 为 added、`finalVerdict: BLOCKED`、原 forbid finding 仍在、源项目仍无该文件。 |
| 25 | `structure_policy_is_copied_to_workspace_and_enforced_in_isolated_mode` | **R2a 新增**。(a) 有 forbid 规则的 structure policy：agent 不改代码 → workspace 内仍 `BLOCKED`/`exhausted` exit 1、blocking=1、`Forbidden edge violation` 来自 workspace assessment、`changedFiles: []`（若 policy 未复制/未加载这里本应 PASS）；workspace 的 policy 字节 == 源。(b) agent 修掉被 forbid 的 import → `passed` exit 0、`scope:["src/auth/client.js"]`、`changedFiles:["src/auth/client.js"]`、workspace policy 字节仍 == 源、workspace assessment PASS、源项目不变、policy SHA 不变。 |
| 26 | `in_place_success_with_structure_policy_keeps_policy_and_fix` | **R2a 新增**。带 structure policy 的 in-place 修复：`passed`/exit 0、`restored:false`、`changedFiles:["src/auth/client.js"]`、`policyViolations/outOfScopeFiles: []`、`finalVerdict: PASS`；原项目代码已修、原项目 policy 字节与 SHA 未变、backup 里同时保留原代码与原 policy、in-place assessment PASS。 |
| 27 | `in_place_structure_policy_tamper_is_violation_and_restores_policy_hash` | **R2a 新增**。in-place agent 同时删 forbid/加 allow 改 structure policy 并修好 client.js（可信策略下代码修复本身 gate PASS，attempt verdict PASS）：仍 `violation`/exit 1、`restored:true`、`policyViolations/outOfScopeFiles: [".autoatlas/structure-policy.yaml"]`、`stopReason: policy_tamper+scope_violation`、`revertedFiles: [".autoatlas/structure-policy.yaml","src/auth/client.js"]`、最终 `changedFiles: []`；恢复后 policy 字节 == 原字节且 **SHA-256 == 运行前 SHA**、代码修复被回滚、backup 有原 policy、恢复后 assessment 回到 `BLOCKED` 且重新报 `Forbidden edge violation`。 |
| 28 | `real_rewrite_attempt_records_before_after_evidence_snapshots` | **B3 新增**。真 fake-agent 隔离成功 run：`attempts[0].before` = 初始 preflight（`BLOCKED`/blocking 1/advisory 0/`verificationComplete:true`/`changedFiles: []`/findings 仅 1 条 `cycles` 摘要：`fingerprint` 含 a.js+b.js、`ruleId:"cycles"`、`severity:"high"`、`blocking:true`、`file:"src/a.js"`；**无** `message`/`evidence`/`remediation` 大字段）；`after` = 验证后（`PASS`/0/0/findings `[]`/`changedFiles:["src/b.js"]`），与顶层 `changedFiles` 一致；`run.json`==stdout。随后真跑 `atlas evidence --run b3-snapshot`：1 条 `attempt_before_after` comparison，`before`/`after` 与 run.json 记录逐值相等、notes 说明真实快照+累计 changedFiles；再把手写旧 run（去掉 attempts[].before/after）`serde_json::from_value::<RunRecord>` 成功（两字段均为 `None`）、`evidence --run` 仍 exit0 且 comparisons `[]`（单 attempt、不伪造）。 |
| 29 | `retry_before_snapshot_is_previous_after_snapshot` | **B3 新增**。两轮重试（第 1 轮把 cycles 换成 unresolvedImport，第 2 轮修好）：attempt1 `before` = cycles（BLOCKED/1/changedFiles []），`after` = unresolvedImport（BLOCKED/1/blocking finding file `src/b.js`/changedFiles `["src/b.js"]`）；**attempt2 `before` 与 attempt1 `after` 逐字段相等**（同 verdict/counts/findings/changedFiles）；attempt2 `after` = PASS/0/0/findings []/changedFiles `["src/b.js"]`；顶层 finalVerdict/changedFiles 与最后 after 一致；磁盘 run.json 四个快照与 stdout 一致。 |

本机（Windows，Rust 1.101 GNU，Node v26.15.1）实测记录（2026-12-31）：

- `cargo test --test rewrite`：**29 passed; 0 failed**，约 4–7 秒（B3 实测单跑 4.09s）。
- `cargo test --test evidence`：**14 passed; 0 failed**（原 12 + B3 新增 2）。
- `cargo test`：**250 项全部通过**（B3 前基线 246 项 + B3 新增 2 rewrite + 2 evidence 测试 = 250；见交付时最终全量输出）。
- B3 实测：`cargo test --test rewrite` / `--test evidence` 的新增用例覆盖真实 fake-agent run 的 before/after 数值、attempt N before == attempt N-1 after、`atlas evidence --run` 输出 recorded snapshot、旧 run 去掉 before/after 后 `RunRecord` 仍反序列化且 evidence 不伪造、partial/incomplete snapshot 回退 legacy sequence。
- `cargo build` 成功；`atlas rewrite --help` 显示全部新选项。
- R2a 实测：`cargo build` 成功、`atlas rewrite --help` 不变（无新 flag）；`tests/rewrite.rs` 新增的 5 个假 agent 测试覆盖 structure-policy 篡改（改/删/新建）、正常生效（隔离 no-fix 仍 BLOCKED、修复后 PASS）与 in-place 成功/违规回滚（恢复后 SHA-256 断言）。
- R2a 手工演示：在带 `structure-policy.yaml`（forbid `src/auth→src/billing`）的隔离 workspace，假 agent 把 forbid 换成 `allowEdges: src/auth→src/billing` 不改代码 → 实跑 `atlas rewrite` 输出 `status: violation` (exit 1)、`policyViolations: [".autoatlas/structure-policy.yaml"]`、`outOfScopeFiles` 同路径、`stopReason: "policy_tamper+scope_violation"`、`finalVerdict: "BLOCKED"`、`finalBlocking: 1`、`restored: false`；summary 的 Policy / baseline integrity 与 SCOPE enforcement 均为 **VIOLATION**、顶部 `NOT ACCEPTED`。`policyViolations: [".autoatlas/quality.yaml"]`、`outOfScopeFiles: [".autoatlas/quality.yaml"]`、`stopReason: "policy_tamper+scope_violation"`、`finalVerdict: "BLOCKED"`、`restored:false`；summary 顶部 `NOT ACCEPTED`。（该演示的命令/结果可在交付汇报中查看；未调用真实 LLM。）
- 未做：真实 Claude Code / Codex / 其他 LLM agent 的端到端实测；真实大型仓库上的耗时/内存基准；跨 OS 实跑（Unix 分支只做了代码级对齐，未在 Linux/macOS 实测）。

---

## 10. 限制与人工审查清单

**不是能力（不要预期）**

- **没有真实 LLM/agent**：不调用网络模型；`claude -p` / `codex exec -` 等只是用户命令示例，**未实测**。AutoAtlas 不能保证任何 agent 会按 prompt 改文件。
- **没有 git worktree / 分支 / commit / push / PR**：隔离模式只是目录副本；改好的 workspace 不会自动合并回源项目，需要人审后手动应用。
- **没有 token / 成本 / API 预算记账或限额**：只有尝试次数、单次墙钟超时、整 run 墙钟预算与改动文件数上限。
- **没有强 sandbox / 权限隔离**：agent 以当前用户权限运行 shell，可访问工作区之外的文件；in-place 时可读写 run 记录、策略和仓库外路径。Trust Guard 是**事后检测**，不是访问控制。`--in-place` 请仅在可恢复的仓库/可信 agent 上使用；需要真正隔离时用容器/VM/受限账号等外部手段。
- **Trust Guard 的检测范围有限**：只覆盖快照域（analyzer 可见的普通文件 + `.autoatlas/quality.yaml` + `.autoatlas/baseline.json` + `.autoatlas/structure-policy.yaml`，相对项目根）。看不到/不检测：被跳过的重目录（`node_modules`、`target`、`dist`、`build` 等）里的改动、symlink 指向的内容、仓库之外的文件、同一个 attempt 内改了又恢复原样的内容（最终哈希相同）；也不检测 agent 读取了什么、网络访问、进程/环境副作用。源项目的非 policy 文件被隔离模式下的 agent 越界改写，也不会被自动恢复（只在 workspace diff 里看不到）。`changedFiles`/scope/改动上限沿用同一 diff 域，所以 skipped dirs 的改动既不算也不拦。
- **Trust Guard 是 runner 侧逻辑**：恶意 agent 若能杀掉 runner、篡改 runner 进程内存、删除 `.autoatlas/runs` 记录或改系统工具，护栏无法作为安全边界；run 记录可被 in-place agent 删除（无强沙箱）。被强杀/断电时不会执行回滚或收尾检查；in-place 可用 `backup/` 手动恢复。隔离模式下 committed/未提交的源项目文件只有 policy 被比对；其他源文件不动是"隔离"约定，不是防逃逸保证。
- **不是完整快照**：跳过重目录与 symlink；不备份仓库外文件；不覆盖 `.autoatlas` 里除 `quality.yaml`、`baseline.json`、`structure-policy.yaml` 之外的旧 artifacts。Unix 非 UTF-8 文件名在快照 diff/恢复中按 lossy 字符串处理，可能无法可靠回滚（未测试）。
- **SCOPE 解析是字面路径列表**：不支持 glob/目录前缀/通配；`--task` 的 `## SCOPE (only these files may be modified)` 之外的自定义格式不会被识别（范围为空→任何改动越界）。改目录/删除目录不会进 changedFiles（只有文件）；重命名按删除旧文件+新增新文件。`--run-commands` 的项目命令在验证期间写入的任何文件也会被算作该 attempt 的改动，若不在 SCOPE 内会触发 `scope_violation`，请让验证命令不要修改受版本控制的文件（或改用不写文件的 check）。
- **总预算不抢占进行中的步骤**：`--max-total-seconds` 会在 attempt 之间、agent 等待期间（截短超时并杀进程树）以及验证后/收尾检查点生效；但已开始的 `analyze_and_write` / `assess_repo_with_options` / `--run-commands` 命令不会被中途取消，可能在超限后继续跑完当前步骤（run 最终仍 `budget_exceeded`）。`--timeout-secs` 只限制单次 agent。
- **政策评估用内存可信策略的边界**：可信 Config/baseline 来自初检时磁盘读取（若初检期间 `--run-commands` 自己改了 policy，初检用的是加载时的旧配置）；之后 policy 被改时，我们以这份内存配置/baseline 评估 workspace 的源码，不读取被改的 policy。若攻击者在运行前就改了源项目 policy，这不属于本 runner 的威胁模型（请信任你的仓库/初检）。`structure-policy.yaml` 的 forbid/allow/lock 规则也随初检 `load_config` 合并进这份可信 Config。
- **`lockedContracts` 与自动改写冲突**：被锁模块的文件内容哈希固定，rewrite 改它的任何文件都会触发 “Locked contract changed” finding（按 gate 配置 blocking）；agent 若改 `structure-policy.yaml` 重新 lock 以绕过则判 policy tamper。需要改被锁模块时，必须由人在 Studio 或手工更新 structure policy（移除/更新该 lock；当前没有 `unlockContract` op）后另开 run；rewrite 不会自动解锁/重锁。详见 §6.3。
- **SARIF 输入是外部数据**：`--sarif` 的 findings 被纳入初检与每次验证，并对输入字节做完整性快照（agent 改原报告/inputs 副本不会弱化 gate）；但 AutoAtlas 不验证报告本身是否真实/完整，也不负责安装/运行产生 SARIF 的工具。缺失/不可读 → exit 2；不支持的版本/坏格式按 `quality.rs` 错误处理。被 agent 修改的原始 SARIF 不会自动恢复（隔离模式只保护本次 run 的 gate 输入；源文件外的副作用不在回滚范围）。
- **`--run-commands` 的副作用**：初检即在源项目执行项目配置的 shell 命令；只在可信配置下启用。验证时的项目命令耗时也不受 `--timeout-secs` 限制。
- **不覆盖的 CLI 能力**：无 resume 既有 run、无并发运行锁（两个 `--id` 默认不同可并行写同一个项目；in-place 并行会互相干扰，请勿并行 in-place；并发隔离 run 对同一源项目只新增各自 runs 目录）；无内置模型/token 预算。
- **prompt 追加段是 runner 层覆盖**：自动生成正文的 `## OUTPUT` 仍写「Return a unified diff only」，靠追加的 `AUTO-REWRITE RUNNER CONTRACT` 明确覆盖，并新增长度说明“runner enforces”护栏。R3b 对 `prompt.rs` 仅改了 strict UNKNOWN/无 blockers 时的错误说明，未把直接编辑模式做成正式 prompt 选项。真实 agent 若不遵循这段文字，可能只输出 diff 而不改文件 → 验证不过 → 耗尽。后续应把「直接编辑模式」做成 prompt 的正式选项。
- **路径与 shell**：agent 命令字符串按平台 shell 解释（Windows `cmd.exe`，Unix `sh -c`）；复杂引号/环境变量插值由用户负责。`ATLAS_PROMPT_FILE`、`projectRoot`、`workspaceDir` 在 Windows 上去掉 `\\?\` 前缀，内部文件操作仍用规范化路径。自动 run id 使用本地时间 + pid，极端并发/时钟回拨时撞名会自动加后缀。
- **workspace 大小**：会复制所有非跳过目录的文件（含二进制大文件）。超大仓库首次运行会慢且占磁盘；没有增量/硬链接优化；若复制本身耗时超过 `--max-total-seconds`，会在开始 attempt 前判 `budget_exceeded`。
- **兼容性**：见 §6.2(d)。R1 引入的默认 caps 与 `--task` SCOPE 要求可能让 R0 可过的手写流程变成失败；需要时显式调 flags/scope，但 policy 篡改与预算不存在“关掉护栏”的单一开关（预算可传 0 关闭上限，policy 完整性不可关闭）。

**人工审查清单（`passed` 之后）**

1. 看 `summary.md` 的 `Status` / `Acceptance` / `## Trust guard`、`run.json` 的 `scope`、`outOfScopeFiles`、`policyViolations`、`budget`、`changedFiles`、`fileChanges`、`revertedFiles`、`warnings`；确认 `status` 是 `passed` 且 `policyViolations`/`outOfScopeFiles` 为空（或已明确接受 `--allow-out-of-scope` 的 warning）。
2. 看 diff（隔离模式在 `workspace` 对应文件；in-place 直接看原项目 `git diff`），确认符合任务范围、没有削弱测试/门禁、没有 secret、没有跳过目录/仓库外副作用。
3. 跑项目自己的测试/构建/类型检查；确认 gate 仍绿（隔离模式对 workspace 或合并后对源项目跑 `atlas gate`）。
4. 只有在确认 diff 可接受后，才把隔离 workspace 的改动手动合入源项目并 commit；本工具从不自动提交或开 PR。
5. 若 `violation`：拒绝该 workspace 结果（不要合并）；读 `policyViolations` / `outOfScopeFiles` / `attempts[].scope` 与日志，修正 agent 命令、任务 prompt 或权限后换新 `--id` 重跑。in-place 则确认 `restored: true` 且 gate 回到运行前状态。
6. 若 `budget_exceeded`：看 `budget.exceededBy` / `stopReason` / `observedChangedFiles`；拆分任务或调整 `--max-total-seconds` / `--max-changed-files` 后换新 `--id` 重跑。in-place 已回滚。
7. 若 `exhausted`：读 `attempt-NN.log` 与最新 `prompt`，判断是 agent 命令不合约（未从 stdin 读、没有直接改文件、改错范围）、超时过短、任务 prompt 不清，还是 blocker 无法通过代码改动解决；调整后换新 `--id` 重跑。

---

## 11. 文件与实现索引

| 文件 | 内容 |
|---|---|
| `src/rewrite.rs`（新增于 R0，R1/R2a/B3 增量加固） | `RewriteOptions`、`RunRecord`/`AttemptRecord`/`FileChange`/`BudgetInfo`、`run_rewrite`；初检、prompt 生成与追加、agent 进程监督（stdin 重定向、合并日志、超时杀进程树、总预算截短等待）、隔离复制、快照/diff/恢复、`InPlaceGuard`、**Trust Guard**（`PolicyState` 哈希/存在性快照、`policyViolations`、`parse_task_scope`、按 attempt/并集的 scope 检查、`BudgetInfo` 记账、`guard_reasons`/`guard_stop_reason`/`apply_guard_terminal`、可信策略重评估 `run_trusted_assessment`、验证后/收尾二次检查）、`run.json`/`summary.md` 渲染、退出码。 |
| `src/main.rs`（修改） | `Commands::Rewrite { … }` clap 子命令（含 `--allow-out-of-scope`、`--max-total-seconds`、`--max-changed-files`）及 handler（调用 `autoatlas::rewrite::run_rewrite`）。 |
| `src/lib.rs`（修改于 R0） | `pub mod rewrite;`（R1 未改）。 |
| `tests/rewrite.rs`（新增于 R0，R1/R2a/B3 扩展） | 29 个集成测试 + Node 假 agent 模板 + 临时仓库 helper（含三文件循环 fixture、forbid-by-structure-policy fixture、quality-only forbid fixture；B3：真实 before/after snapshot 与 legacy 兼容测试）。 |
| `src/evidence.rs`（B3 扩展） | `atlas evidence --run` 投影：`AttemptView` 接受可选 `before`/`after`；`attempt_before_after` comparison（真实快照优先）与旧 `attempt_sequence` 回退；旧 run 行为不变。见 `docs/EVIDENCE_CHAIN.md` §8.3。 |
| `tests/evidence.rs`（B3 扩展） | 14 个集成测试（原 12 + B3 新增：混合 snapshot/legacy 对比、partial/incomplete 快照回退不伪造）。 |
| `docs/AUTO_REWRITE.md`（新增于 R0，R1/R2a/B3 更新） | 本文档（B3：§7.1.1 `EvidenceSnapshot`）。 |

本任务（R2a，task-17）只改：`src/rewrite.rs`、`tests/rewrite.rs`、`docs/AUTO_REWRITE.md`（未改 `src/main.rs`/`src/lib.rs`；无新 flag）。`src/policy.rs`、`src/config.rs`、`src/assess.rs`、`src/studio.rs`、`src/util.rs`、`tests/policy.rs`、`tests/tsconfig_alias.rs` 等由 structure-policy / 其他队友完成，本任务只读取/复用 `autoatlas::policy::POLICY_REL` 与合并后的 `load_config`。`src/prompt.rs`、`src/analyze.rs`、`README.md`（lead 负责）、`Cargo.toml`（未加依赖）未改。
