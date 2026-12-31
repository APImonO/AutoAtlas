# AutoAtlas 核心功能空缺清单与完成计划（Core v1）

> **R1 Trusted Rewrite 补记（2026-12-31，lead）：** `cargo test` 现为 **59/59**（rewrite 22 = 原 14 + R1 新增 8）；`atlas rewrite` 已加 **Trust Guard**：policy/baseline 篡改 → violation（用可信内存 Config 重评估）；SCOPE 强制（`--allow-out-of-scope` 才降 warning）；`--max-total-seconds` 默认 1800、`--max-changed-files` 默认 50；新 status `violation` / `budget_exceeded`，exit 1，`finalVerdict=PASS` 也不接受。lead 手测篡改路径：`policyViolations=.autoatlas/quality.yaml`、`stopReason=policy_tamper+scope_violation`、exit 1。总执行计划与 R2 下一冲刺见 [PROJECT_MASTER_PLAN.md](PROJECT_MASTER_PLAN.md)、权威限制见 [docs/AUTO_REWRITE.md](docs/AUTO_REWRITE.md)。**本文 §2/§3 中 51 tests、策略篡改仅 warning 等字样为 20:46 快照，以本补记与 AUTO_REWRITE 为准。**

> **R2 结构闭环补记（2026-12-31，lead）：** 当前 `cargo test` **93/93**。R2a：`.autoatlas/structure-policy.yaml`（forbid/allow/lock）+ `src/policy.rs` + assess 执行已落地；Studio compile 落盘 policy 并返回 report；测试 `tests/policy.rs` 15。R2b：Studio Prompt「执行改写」+ `POST /api/rewrite` + 结果面板；真实 release E2E 38/38；`tests/rewrite.rs` 27（Trust Guard 含 structure-policy）。R3 前置：TS `baseUrl` + 单 `*` `paths` 别名解析完成（`tests/tsconfig_alias.rs` 7）。仍缺：S2-05 plan hash/历史/DAG；Gate truth（未测仍可能 PASS）；`moveFile/rename/extract` 只生成任务与 Prompt；锁定模块不能自动改写；Studio 执行同步无取消。详见 [PROJECT_MASTER_PLAN.md](PROJECT_MASTER_PLAN.md) / [docs/STRUCTURE_POLICY.md](docs/STRUCTURE_POLICY.md)。**以下 51/59 tests 等为 20:46 前的历史快照，以补记为准。**

> **R3 Gate truth / 入口一致 / 计划版本补记（2026-12-31，lead）：** 当前 `cargo test` **118/118**（gate_truth 10、entry_consistency 10、plan_version 5 新增；原 93 保持）。R3a：`verification.strict: true` 时 required 命令未配置/未执行 → UNKNOWN（blocking 优先；默认 strict=false 兼容旧行为）；`Assessment.verification` coverage；lead 手测严格 fixture：无 --run-commands → UNKNOWN/exit1，带 → PASS/exit0，加 error SARIF → BLOCKED/exit1。R3b：fix-prompt `--run-commands`/`--sarif`、MCP 三工具 `runCommands/sarifFiles`、Studio `/api/state?runCommands=1&sarif=...` 与 `state_value_with_options`、`/api/rewrite` sarifFiles、`atlas rewrite --sarif`（输入字节快照防篡改）。R2c/S2-05：`planHash`/`baseCommit`/不可变归档 `.autoatlas/structure-plans/<hash>/` + index。**仍缺**：strict 默认仍是 legacy（要显式开）；dimensions 五态未做；仅 command gates 计 evidence；S3-03 quality depth / S3-04 编辑可靠性 / R4/R5。详见 [PROJECT_MASTER_PLAN.md](PROJECT_MASTER_PLAN.md)、[docs/QUALITY_GATES.md](docs/QUALITY_GATES.md)、[docs/ENTRY_CONSISTENCY.md](docs/ENTRY_CONSISTENCY.md)、[docs/PLAN_VERSIONING.md](docs/PLAN_VERSIONING.md)。**以下 51/59/93 tests 等为历史快照，以补记为准。**

> **R3 后续 + R4a 补记（2026-12-31，lead）：** 当前 `cargo test` **144/144**（+file_safety 7、link 19）。S3-04 已落地：GET hash、POST baseHash 乐观锁 409 + currentContent、保存前备份（每文件 20）、history + restore；Studio 409 冲突三分支与历史恢复 E2E 33/33，stub 66/66；docs/FILE_SAFETY.md。R4a：`atlas link` CLI（AGENTS/CLAUDE/.cursor 三目标 managed block；`--dry-run`/`--check`/`--json`；BOM/UTF-16/CRLF 保留；all-or-nothing；19 tests）；lead 手测 dry-run/write/check。**仍缺**：S3-03 quality depth（coverage/mutation/复杂度）、dimensions 五态、strict 默认迁移、自动保存草稿/崩溃恢复/搜索替换、无 watcher/三方合并；R4 安装包/release/单实例/原生文件夹选择、CI/MCP 真实验证、MCP 新工具；R5。**下表 118 等测试数字为历史快照，以本补记与 README 为准。**

> **用户 `plan.md` Phase 0 入口层补记（2026-12-31，lead）：** 用户指定优先按 `plan.md`。T0-1 `atlas audit`、T0-2 `atlas badge`（deterministic SVG、`--from-json`、UTF-16 BOM、stdin）、T0-3 AI-PR Guardian（docs + workflow，⚠ 未托管 runner 实测）、T0-4 README 首屏、T0-5 契约护栏全部落地；`cargo test` **181/181**；release 22:34:58；lead 实跑 audit demo→BLOCKED exit1 / clean→PASS exit0、badge 1405B 两次同 SHA256、SVG role=img。**plan.md** 的 Phase 1（adapter 置信度分级 / INTEGRATIONS / 真实 agent 录制）与 Phase 2（桌面安装包、单实例、旗舰案例）尚未做；desktop 仅 release exe 实测（安装包/单实例暂停，docs/DESKTOP_RELEASE.md）。额外已落地保留：MCP 工具 6→10、Studio 查找/替换（60/60）、file safety、atlas link。**以下较早 tests/缺口条目为历史快照，以本补记与 plan.md 为准。**

> 版本：Core v1 规划稿｜日期：2026-12-31｜更新：**20:46（Auto Rewrite 验收后）；R2 补记；R3 补记；S3-04/R4a 补记；plan.md Phase 0 补记 2026-12-31**
> 范围：本地、单仓、单用户的核心闭环 **Analyze → Assess/Gate → Prompt → Rewrite → Verify/Retry → 人审 → 交付**。**本文不是「全项目已完成」的声明**，也不把 Auto Host / 团队 SaaS 算进 Core v1。
> 依据：lead 20:46 验收事实、[docs/AUTO_REWRITE.md](docs/AUTO_REWRITE.md)（限制的权威文档）、[README.md](README.md#L208-L230)、[docs/GAP_ANALYSIS_AND_PLAN.md](docs/GAP_ANALYSIS_AND_PLAN.md)（完整长期台账，含 Phase 0 / Auto Rewrite 验收补记）。
> 状态：`已关闭` = 已验收；`部分` = 部分交付 / 部分缓解，仍有缺口；`未完成` = 尚未实现。优先级：**P0** 阻断可信核心闭环；**P1** Core v1 必须；**P2** Core v1 之后或体验项。优先级 ≠ 执行顺序，顺序见 §4。

---

## 0. 一页结论

- **Auto Rewrite 已把闭环从「只生成 Prompt」推进到「可验证的自动改写（CLI）」**：`atlas rewrite` 走通 **初检 → Fix Prompt → 任意 CLI agent（prompt 写 stdin、cwd=工作区）→ 重新 analyze + assess → 失败后按最新 blockers 反馈 → 有限重试**。默认在 `.autoatlas/runs/<id>/workspace` 隔离副本上执行；`--in-place` 先快照备份、失败自动恢复。
- **lead 手测（20:46，passed）**：2 文件 JS 循环 fixture → Node 假 agent **一次**修复 → `status=passed`、`attempts=1`、`final=PASS`、`changed=src/b.js`；**源项目未变、workspace 已修**；`attempt-01.prompt.md` / `attempt-01.log` / `run.json` / `summary.md` 均生成；exit 0。
- **测试与构建**：`cargo test` **51/51 通过**（新增 [tests/rewrite.rs](tests/rewrite.rs) 14 项；既有 37 项无回归）；`cargo build --release` 成功；`atlas rewrite --help` 正常。
- **哪些不是「已完成」**：没有内置 LLM、没有真实 Claude Code / Codex / 真实模型实测（只用 Node 假 agent）；没有 git worktree / commit / PR；没有 token / 成本预算；没有强 sandbox；agent 可改 `quality.yaml` / `baseline.json`，目前**只有 warning**；Studio 没有「执行改写」按钮，结构操作仍只编译；Gate 仍可能把未测当通过。
- **Core v1 目标**：一个真实 agent 在受控边界内执行 Studio 编译的任务 → Gate 可信地验证 → 有限重试 → 生成可审阅 diff → 人确认后进入 PR / CI。**不包含**多用户、SaaS、Auto Host、全语言深度语义。
- **估算**：Core v1.1 → v1.2 → v1.0 共约 **8–13 周（74–112 人日，2–3 人，±40%）**——估算，不是承诺；先做 §4.1 的 v1.1，再按验收决定后续。

### 0.1 完成度速览

| 环节 | 当前真实状态 | 判定 |
|---|---|---|
| 桌面壳 / 文件编辑 / 菜单边栏 / 拖拽 | Tauri 真实窗口 + 文件 GET/POST + 6 组菜单 / 边栏 / 浮窗，已验收（20:23） | **已关闭**（Phase 0） |
| Analyze（项目地图 / 依赖图） | 7 语言 family，import 级；regex/tokenizer；tsconfig alias 未解析 | **可用但有保留** |
| Assess / Gate | 6 条静态规则 + 可选外部命令 / SARIF；**未测题仍可能 PASS** | **部分** |
| Prompt / Fix Prompt | 任务卡 + 修复提示词；上下文预算按字节 | **可用**（进入 rewrite 由 runner 追加契约） |
| Rewrite 执行器 | `atlas rewrite` agent-agnostic 闭环；隔离 / 回滚 / 重试 / run 记录 | **部分交付**（20:46） |
| 验证 / 重试 | 每轮重新 analyze + assess；最新 blockers 反馈；默认 3 次；单次超时 | **部分**（验证可信度依赖 Gate 语义） |
| 人审 / 交付 | 看 summary / diff 后**手工**合并；无 git commit / PR | **未完成** |
| 结构操作 → 执行 | 画布 6 种 StudioOp → 计划 + 提示词；不执行；allowEdge / lockContract 仅 warning | **未完成** |
| CI / IDE / Harness | CI 模板与 MCP 未真实验证；无 LSP / VS Code / `atlas link` CLI | **未完成** |
| 分发 | 仅 debug 桌面 + `cargo run`；无安装包 / 签名 / 更新 / 单实例 | **未完成** |
| Scaffold / Host / 团队平台 | 未实现 | **非 Core v1**（v1.x 之后） |

---

## 1. 核心功能范围与验收口径

**核心闭环（唯一主线）**：`Analyze → Assess/Gate → Prompt → Rewrite → Verify/Retry → 人审 → 交付`。
**完成定义**：每一环都有真实证据，且上一环的缺陷不被下一环当作「已通过」。

| 环节 | 当前真实状态 | Core v1 验收口径（不得缩水） |
|---|---|---|
| **Analyze** | 7 个 adapter；全部 `imports=true`，exports / complexity / package_graph false；模块=目录；TS 别名被归为 `Package` | 目标 TS/JS 仓库的别名 / workspace 边不静默丢失；每类图给覆盖边界；能力矩阵如实 |
| **Assess / Gate** | 6 条静态规则；`--run-commands` / `--sarif` 仅 CLI opt-in；required 未测不导致 UNKNOWN | **required 未测 → UNKNOWN**；各入口 verdict 一致；同 commit + policy 可复现；unknowns 显式 |
| **Prompt** | 任务卡 / 修复提示词 + 上下文切片；OUTPUT 仍写「unified diff only」（runner 追加段覆盖） | rewrite 实际使用同一 prompt；scope / invariants 可执行；直接编辑模式进入 prompt 正式契约 |
| **Rewrite** | `atlas rewrite` CLI：agent-agnostic；隔离 / in-place 回滚；attempts；run.json | 至少 1 个**真实 agent** 的端到端证据；策略篡改 / 越界 / 超预算均不会被判 `passed` |
| **Verify / Retry** | 每轮重新 analyze + assess；最新 blockers 反馈；`--max-attempts`（默认 3）、`--timeout-secs`（默认 600，单次） | 只把可信 Gate 当通过依据；总时长 / 调用上限可控；失败证据完整；不隐藏失败 |
| **人审 / 交付** | `summary.md` / `run.json` / diff；**人工**把 workspace 改动拷回；无 PR | 人确认后才能进 git commit / 分支 / PR；PR 前 Gate 全绿；不自动合并；可回滚 |

**Core v1 的硬性 Done 条件（建议拍板）**

1. **真实 agent**：至少 1 个真实 agent（Claude Code / Codex / 本地经 wrapper）能重复走通 `atlas rewrite`；失败路径有证据；不宣称未测的通过率。
2. **可信边界**：agent 改策略 / baseline、改 scope 外文件、超总时长，都不会得到 `passed`；run.json 可审计（policy hash / scope / 预算 / 尝试）。
3. **Gate 说真话**：required 未测 → UNKNOWN；`--run-commands` / `--sarif` 在 CLI / Studio / MCP / fix-prompt / rewrite 语义一致（显式 opt-in）。
4. **结构规则生效**：至少 2 个结构配方（如 `forbidEdge` 现存依赖 + `renameModule` / `moveFile` / `extractModule`）从画布 → 规则落盘 → **Studio 执行** → 验证 → 人审 diff 跑通；`allowEdge` / `lockContract` 参与 Gate / invariants。
5. **交付闭环**：git worktree / 分支 / commit / PR（GitHub 优先）真实留证；PR 前 Gate 全绿；不自动合并；CI required check 真正能拦截。
6. **可分发**：Windows release 桌面 + 安装包（签名可后置但需说明）；核心说明、限制、测试数字一致。
7. **回归**：现有 51 项 + 新增测试全绿；`cargo test` 可复现；证据 / 未验证清单随版本发布。

**不在 Core v1 范围**：多用户 / 团队 / SSO / SaaS；Auto Host（preview / promote）；Auto Scaffold / Wire 四层图；全语言语义级（tree-sitter / LSP）覆盖；完整 IDE；自动合并（L2）。

---

## 2. 本轮已完成（20:46 验收补记）

### 2.1 Auto Rewrite：agent-agnostic 执行闭环（部分交付 AI 执行器）

| 项 | 已落地事实 |
|---|---|
| 入口 | `atlas rewrite [PATH] --agent-cmd <CMD> [--task ID] [--max-attempts N=3] [--timeout-secs 600] [--in-place] [--no-baseline] [--run-commands] [--id ID] [--json]`（[src/main.rs](src/main.rs#L67-L99)） |
| 流程 | 初检（只读）→ 已绿则 `already_green` 不调 agent → 生成 / 读取 prompt → prompt 写 agent stdin、cwd=工作区、注入 `ATLAS_RUN_ID` / `ATLAS_ATTEMPT` / `ATLAS_PROMPT_FILE` / `ATLAS_REWRITE=1` → 采集 stdout+stderr → 重新 analyze + assess → `verdict` 非 BLOCKED / UNKNOWN 且 `blocking==0` 为 `passed`；否则用**最新 blockers** 生成反馈 prompt 重试 |
| 默认隔离 | `.autoatlas/runs/<id>/workspace` 副本；**源项目不改**；成功保留 workspace 并报 `changedFiles`；失败也保留全部记录 |
| `--in-place` | 先快照到 `runs/<id>/backup`；成功保留改动与备份；失败 / 异常自动恢复被改 / 删 / 新建的文件并重验；`restored: true`；仍不做跳过重目录 / symlink 的回滚 |
| 退出码 | `0` = passed 或 already_green；`1` = exhausted（含超时 / agent 非零退出后仍失败）；`2` = 参数 / IO / 内部错误 |
| 产物 | `attempt-NN.prompt.md`（实际 stdin 全文）、`attempt-NN.log`、`run.json`（status / mode / attempts / finalVerdict / changedFiles / restored …）、`summary.md`；`--json` 输出 run.json；重复 `--id` 拒绝覆盖 |
| Agent 契约 | 任何 CLI agent / wrapper：stdin=prompt、cwd=工作区、直接改文件；runner 末尾追加 `AUTO-REWRITE RUNNER CONTRACT`（原文保留 + 覆盖旧 diff-only 输出要求） |
| 测试 | [tests/rewrite.rs](tests/rewrite.rs) **14 项**全过：已绿不调 agent、隔离成功源项目不变、最新 blockers 重试、in-place 成功 / 耗尽恢复、非零退出仍验证、超时杀进程树、`--task`、非法参数 exit 2、baseline / `--no-baseline`、`--run-commands`、`UNKNOWN` 无 blockers 停止、`--json` 一致 |
| 权威文档 | [docs/AUTO_REWRITE.md](docs/AUTO_REWRITE.md)（流程 / 契约 / 产物 / 回滚 / 限制）；README 已加 Auto Rewrite 章节（[README.md](README.md#L208-L230)） |

**lead 手测（20:46）**：2 文件 JS 循环 fixture（`src/a.js` ↔ `src/b.js`）→ Node 假 agent 修改 `src/b.js` → 一次修复：`status=passed`、`attempts=1`、`final=PASS`、`changed=src/b.js`；源项目未变、workspace 已修；`attempt-01.prompt.md`、`attempt-01.log`、`run.json`、`summary.md` 均生成；exit 0。

### 2.2 之前已验收的底座（20:23，简述）

- 桌面：Tauri v2 真实启动、`MainWindowTitle=AutoAtlas Studio`、内嵌 4317 Studio server、真实鼠标拖拽标题栏 delta=(160,90)、窗口控制 CDP / mock 验证。
- 文件：`GET/POST /api/file`（已存在 UTF-8、≤2 MiB、原子写、path sandbox）；文件树 / chip / Ctrl+P 打开 → 编辑 tab → dirty / Ctrl+S / 关闭确认；真实 Tauri 页面 GET 200 / POST 200。
- UI：6 组菜单、可调宽边栏 + localStorage 记忆、dialog / 快速打开面板可拖动 / clamp / 双击复位（task-10）。
- 安全（部分缓解）：evil Host / Origin → 403、POST 必须 `application/json` → 415、4MB → 413、每连接线程；**仍无 token 鉴权 / TLS / 多用户**。
- 完整明细与遗留见 [docs/GAP_ANALYSIS_AND_PLAN.md](docs/GAP_ANALYSIS_AND_PLAN.md) §2.4 / §2.5。

### 2.3 明确限制（原文见 [AUTO_REWRITE.md §10](docs/AUTO_REWRITE.md#L307-L331)；不得在发布中省略）

- **没有内置 LLM / 真实 agent 实测**：只有 Node 假 agent；`claude -p` / `codex exec -` 只是命令形状示意。
- **没有 git worktree / 分支 / commit / push / PR**；隔离成功**不会自动合并**回源项目；只能人审后手动拷回。
- **没有 token / 成本 / API 预算**；只有尝试次数与单次墙钟超时；`--timeout-secs` 不限验证 / 项目命令耗时。
- **没有强 sandbox**：agent 以当前用户权限运行，可访问工作区之外；`--in-place` 时可读写 run 记录、策略与仓库外路径。
- **不是完整快照 / 回滚**：跳过 `node_modules` / `target` / `.git` 等与 symlink；强杀 / 断电无法自动回滚；Unix 非 UTF-8 文件名按 lossy 处理。
- **`passed` 不是质量保证**：agent 可改 `quality.yaml` / `baseline.json`（仅产生 warning，验证仍用 workspace 原样）；需人审 diff / 策略 / 自跑测试。
- **无 `--sarif` 透传、无 resume、无并发锁**；`--run-commands` 初检即会在源项目执行配置的 shell 命令；workspace 全量复制，大仓慢。
- **runner 追加段是临时覆盖**：`src/prompt.rs` 未改，自动正文的 OUTPUT 仍要求 unified diff；后续应做正式「直接编辑模式」。

---

## 3. 核心功能空缺清单（Auto Rewrite 后）

> 只列 Core v1 相关缺口；完整台账（含本次已关闭项）在 [docs/GAP_ANALYSIS_AND_PLAN.md](docs/GAP_ANALYSIS_AND_PLAN.md) §4。状态：已关闭 / 部分 / 未完成。
> **本轮已关闭（不再进表）**：DESK-01/02（桌面壳 / 窗口拖拽）、FILE-01（打开→编辑→保存）、STUDIO-11 的离线明示、多文件标签 / Ctrl+P / dirty tab 确认 / 菜单级 undo-redo / 菜单边栏浮窗（task-10）。另：**AI-02 的 agent-agnostic 执行闭环已于 20:46 部分交付**；其剩余缺口（强 sandbox / scope 强制 / 预算等）仍列在表中。

| ID | 领域 | 空缺（最新事实） | 影响 | 优先级 | 建议完成 | 本轮状态 |
|---|---|---|---|---|---|---|
| AI-01 | AI 执行 | 无内置 LLM provider；仅用户自备 `--agent-cmd`；**真实 Claude Code / Codex / 真实模型未实测**（只有 Node 假 agent） | 「自动改写」依赖用户拼 agent；真实可用性 / 质量未知 | **P0** | Core v1.1 | 未完成 |
| AI-02 | AI 执行 | 闭环已有，但**无强 sandbox / 权限隔离**：agent 以当前用户权限运行，可读工作区外文件；`--in-place` 可改策略 / baseline / 仓库外路径；scope 只靠 prompt，无越界 diff 自动拒收 | 越界 / 外泄 / 误改风险；`passed` 的边界不够硬 | **P0** | Core v1.1 | 部分 |
| AI-03 | AI 执行 | agent 可改 `quality.yaml` / `baseline.json` 降低门槛：**只有 warning**，不拒收、不锁定、不在验证前恢复 | `passed` 可能是被削弱的 gate 给出的，不可直接信任 | **P0** | Core v1.1 | 部分 |
| AI-04 | AI 执行 | 无 token / 成本 / API 预算；`--timeout-secs` 只限单次 agent；验证阶段 / 项目命令耗时不受限 | 长任务烧时间 / 费用，无总预算 | P1 | Core v1.1 | 未完成 |
| AI-05 | AI 执行 | 无 git worktree / 分支 / commit / 推送 / PR；隔离成功不自动合并，只能人工拷回；无 PR 证据 / 回滚 | 交付仍需手工；没有 PR 闭环 | P1 | Core v1.0 | 未完成 |
| AI-06 | AI 执行 | 无强制 scope 白名单 / 越界 diff 拒收；无 codemod 路由（机械改仍靠 LLM，ts-morph / ast-grep 未接入） | agent 可能改 scope 外；成本高、机械改不稳定 | P1 | Core v1.1–v1.2 | 未完成 |
| AI-07 | AI 执行 | 无 `--sarif` 透传、resume、并发锁；Unix 分支未跨 OS 实测；workspace 全量复制（含大二进制），无增量 / 硬链接；`--run-commands` 初检在源项目执行 | 大仓慢 / 占磁盘；并发不安全；外部 findings 不进 rewrite gate | P2 | Core v1.2 | 未完成 |
| AI-08 | AI 执行 | runner 追加 `AUTO-REWRITE RUNNER CONTRACT` 覆盖旧 OUTPUT；`src/prompt.rs` 未改；无 reviewer prompt / 首次通过率统计 | 真实 agent 可能只输出 diff 不改文件 → 耗尽；提示词契约不干净 | P2 | Core v1.2 | 部分 |
| STUDIO-01 | 结构 / Studio | Studio 无「执行改写」入口；`compile_structure` 只产 plan + prompt；`atlas rewrite` 只能 CLI 用；结构操作不执行 | 画布到代码仍断一层；结构重做不闭环 | P1 | Core v1.2 | 未完成 |
| STUDIO-02 | 结构 / Studio | `allowEdge`、`lockContract`、无现存依赖的 `forbidEdge` 只 warning：不落盘规则、不注入 invariants、不参与 Gate；无 blueprint / architecture rules 产物 | 画布手势没有真实约束力；不能「先定规则再执行」 | P1 | Core v1.2 | 未完成 |
| STUDIO-05 | 结构 / Studio | 校验弱：无 rename / move / extract 目标冲突校验；DAG 仅 scope 交叠；无影响半径 / 风险评分；`_config` 未用 | 计划顺序 / 范围不可靠，可能生成危险计划 | P1 | Core v1.2 | 未完成 |
| STUDIO-06 | 结构 / Studio | plan 不绑 commit / 源码 hash；重载 / 重启清空待确认 ops；同 `Txx` 覆盖 tasks / prompts / `structure-plan.json`；无 revision / 后端过期校验 | 旧计划对不上源码；历史被覆盖 | P1 | Core v1.2 | 未完成 |
| STUDIO-07 | 结构 / Studio | 无蓝图 / ops 草稿持久化、命名蓝图、导入导出 ops；结构 undo 仅内存、无 redo；无缩放 / 小地图 / 框选 / 多选模块；UI 不展示 gates / dimensions / unknowns | 只能做一次性演示，不是可反复工作的结构工作台 | P2 | Core v1.2 | 未完成 |
| QUAL-01 | 质量 | Verdict 仍可能「未测当通过」：required gates 未配置 / 未运行不导致 UNKNOWN（空仓才 UNKNOWN）；dimensions 用 checked / partial / not_run，不是五态 | rewrite 的 `passed` 只代表当前 gate；可能漏 build / test / SAST | **P0** | Core v1.2 | 未完成 |
| QUAL-03 | 质量 | `--run-commands` / `--sarif` 只在 CLI assess / gate（rewrite 只支持 `--run-commands`）；Studio / MCP / fix-prompt 仍静态；rewrite 不接 `--sarif` | 各入口 verdict 不一致；真实命令门禁被漏掉 | P1 | Core v1.2 | 未完成 |
| QUAL-04 | 质量 | 内建仅 6 条静态规则；无复杂度 / 重复 / 覆盖 / 变异 / SAST / SCA / 许可证 / 包存在性 / test-integrity / scope-creep | 八维多数 partial / not_run；rewrite 的 gate 强度有限 | P1 | Core v1.0 | 未完成 |
| QUAL-05 | 质量 | baseline 仅全量 fingerprint（含 advisory）+ new / existing；无 merge-base / diff-only、recurring / fixed、棘轮、debt budget、带到期豁免；默认被 `.gitignore` 忽略 | 无法做 PR 增量质量；历史债策略缺失 | P1 | Core v1.0 | 未完成 |
| QUAL-06 | 质量 | 无增量 / 快速模式（`--staged` / `--fast` / `--base` / `--diff`）；pre-commit 全量；单次 gate 无缓存 | 反馈慢，无法做 PR 快检 | P2 | Core v1.0 | 未完成 |
| LANG-02 | 语言 | 全部 adapter 是 regex / tokenizer 轻量静态，非 tree-sitter / LSP；capabilities 仅 imports；动态 import / 宏 / 反射可漏判 | 图不完整；复杂度、符号级改名缺底座 | P1 | Core v1.2–v1.0 | 未完成 |
| LANG-03 | 语言 | tsconfig / jsconfig `paths` / `baseUrl`、package `exports/imports`、monorepo workspace 未解析；非相对别名直接归 `Package`（不报 unresolved、不连边） | TS/JS 真实仓库依赖图静默失真；结构执行改错 import | P1 | Core v1.2 | 未完成 |
| LANG-05 | 语言 | 测试识别只按路径 / 文件名：漏 Go `_test.go`、Kotlin `*Test.kt`、Rust 内联 `#[cfg(test)]`；`exports` 恒空、无符号 / 调用图、无包 / 锁文件图；Ruby / PHP / Swift 缺 | moduleWithoutTests 误报 / 漏报；影响半径 / SBOM 无基础 | P2 | Core v1.0–v1.x | 未完成 |
| DATA-03 | 持久化 / 审计 | rewrite 新增 `run.json` / attempt prompt+log / summary / changedFiles / restored；**仍无**跨运行索引 / 对比 / 导出，无 policy hash / prompt hash / token 成本；同 `Txx` 产物仍覆盖 | 单次可追，多次不可比较 / 审计 | P1 | Core v1.1 | 部分 |
| DATA-04 | 持久化 / 回滚 | `--in-place` 有 snapshot + 失败自动恢复（测试覆盖）；但跳过重目录 / symlink 不回滚，强杀 / 断电不能回滚，隔离成功不自动合并；无 git 回滚 | 数据安全仍有边界，必须人审 | P1 | Core v1.1 | 部分 |
| DATA-01 | 持久化 | 当前目录不是 git 仓库（`commit: null`）；rewrite 无 git worktree / commit；无法在本仓 dogfood PR / 回滚 | 证据不绑 commit；PR 闭环缺失 | P1 | Core v1.0 | 未完成 |
| SEC-01 | 安全 | 已有 Host / Origin → 403、POST 须 JSON → 415、4MB 上限、每连接线程；**仍无 token 鉴权 / TLS / 多用户**；`remote.urls` 覆盖所有回环端口；无 CSP 收紧；读写超时 / 全局并发上限未做 | 本机其它进程 / 回环页面可调 API；不能称「已认证安全」 | P1 | Core v1.1 | 部分 |
| CIH-01 | CI / Harness | CI workflow / action 未在 GitHub hosted runner 实测；无 PR 评论 / Checks annotation / required check 自动配置；无 `atlas ci` / diff / staged / fast | 只有本地 gate + 退出码；不能证明合并前拦截 | P1 | Core v1.0 | 未完成 |
| CIH-05 | CI / Harness | MCP 未在真实 Claude Code / Codex / Cursor / DeepSeek Harness 实测；6 工具无 rewrite / compile；无 resources / prompts；未透传 run-commands / sarif | agent 不能经 MCP 调闭环；真实客户端可用性未知 | P1 | Core v1.0 | 未完成 |
| CIH-07 | CI / Harness | 无 `atlas link` / `atlas hook install` CLI（仅 scripts 写三个规则文件，跨 OS / 真实 hook 未测）；无 LSP / VS Code 扩展 | harness 接入靠手工；IDE 无诊断 | P2 | Core v1.0 | 未完成 |
| DESK-04 | 桌面 / 分发 | `bundle.active=false`、desktop release 未建；无 Windows 安装器 / 签名 / 自动更新 / 单实例 / 托盘；仅 Windows GNU debug + 150% DPI 实测 | 不能分发与升级 | P1 | Core v1.0 | 未完成 |
| FILE-06 | 编辑器 | 保存 last-write-wins：无 mtime / hash 冲突检测、无保存前备份；无查找替换 / 自动保存 / 崩溃恢复；仅已存在 UTF-8 ≤2 MiB；无新建 / 重命名 / 删除；无 watcher | 日常编辑仍可能丢改动；不是完整编辑器 | P1 | Core v1.2 | 未完成 |
| DESK-03 | 桌面 | 无原生「打开文件夹 / 最近项目 / 项目切换」；无单实例（多开各自选端口，互不共享） | 每次用 CLI 参数；多开不共享 | P2 | Core v1.2 | 未完成 |
| PERF-01 | 性能 | 每次 analyze 全量 walk + 读文件；Studio state / compile / MCP 重复全量；无增量 / 缓存 / 并行；rewrite workspace 全量复制 | 大仓慢、重复写；体验受限 | P1 | Core v1.2 | 未完成 |
| SCAF-02 | Scaffold / Host | Auto Scaffold / Auto Blueprint / Auto Wire 四层图 / Auto Host（preview / TTL / 审批 / promote / rollback）未实现 | 产品后半段；**不属于 Core v1 承诺** | P2 | Core v1 之后（v1.x / v2） | 未完成 |
| HOST-01 | Scaffold / Host | 无 preview 环境、隔离、审批、同产物 promote、健康检查、回滚 | 同上 | P2 | Core v1 之后（v1.x / v2） | 未完成 |

---

## 4. 完成计划：Core v1.1 → v1.2 → v1.0

> 顺序按 lead 建议：**先真实 agent + 安全 / 工作区 → 再结构规则持久化与 Studio 执行入口 → 再质量语义与语义适配 → 再 CI / PR / 分发**。估算均为**估算**（2–3 人、±40%，含实现 / 测试 / review / 文档，不含等账号与供应商）；1 人日 ≈ 6 有效小时。每个里程碑都以验收证据为出口，不按「写完了」算完成。

| 里程碑 | 目标 | 工期估算（2–3 人） | 出口（一句话） |
|---|---|---|---|
| **Core v1.1** | 可信改写：真实 agent + 策略 / scope / 预算 / sandbox 边界 | 约 2–3 周（19–30 人日） | 真实 agent 跑通；改策略 / 越界 / 超预算不会被判 passed |
| **Core v1.2** | 结构规则真实生效 + Studio 执行入口 + 质量语义 / TS 语义 + 编辑可靠性 | 约 3–4 周（25–38 人日） | 画布规则进 Gate；Studio 可执行改写；Gate 说真话 |
| **Core v1.0** | 可交付：git / PR / CI 真实验证 + 分发 + 质量深度 | 约 4–6 周（30–44 人日） | 真实 PR 被 CI 门禁校验；安装包可装；证据齐全 |
| **合计** | Core v1 | **约 8–13 周（74–112 人日）** | 不包含 Scaffold / Host / 多用户 |

### 4.1 Core v1.1 —— 可信改写（下一步；约 2–3 周，19–30 人日）

| ID | 任务 | 关闭缺口 | 依赖 | 估算（人日） |
|---|---|---|---|---|
| V11-01 | **真实 agent 端到端验证**：选 1 个真实 agent（Claude Code / Codex / 本地 CLI；不兼容就从 stdin 读 prompt 的 wrapper 入手）在临时 fixture 跑 `rewrite`；记录 agent 版本 / 命令 / 结果 / 失败样本；不宣称通过率 | AI-01 | D-1 选型 | 4–6 |
| V11-02 | **Policy / baseline 防篡改**：agent 改 `quality.yaml` / `baseline.json` → 默认**不判 passed**（恢复原策略再验证，或直接拒收）；run.json 记 policy hash 与改动；单测覆盖「关 gate 骗过」场景 | AI-03 | — | 3–5 |
| V11-03 | **Scope 强制**：从 prompt / plan 取 scope，对 `changedFiles` 做白名单校验；越界 → 失败 / 阻塞并列出路径；无 scope 时明确降级策略 | AI-06 | V11-02 | 2–4 |
| V11-04 | **沙箱与 in-place 安全**：写清威胁模型；默认只隔离；`--in-place` 需显式确认 / 不用于无人值守；限制 agent 写 `.autoatlas`；提供容器 / 低权 wrapper 契约（不承诺强 sandbox，除非实测） | AI-02 | — | 3–5 |
| V11-05 | **预算与总时长**：整次运行的总墙钟预算；可选 agent usage 入口（wrapper 上报 token / cost）→ run.json 记录；拿不到就写「unknown」，不写 0；超限即停 | AI-04 | — | 2–3 |
| V11-06 | **审计字段与文档**：run.json 增 policy hash / scope / 预算 / 真实 agent 身份；更新 AUTO_REWRITE 限制与 README（lead）；补测 ≥ 12 项 | DATA-03、AI-07 | V11-01…05 | 3–4 |
| V11-07 | **本地服务 token（并行小项）**：`/api/*` 每进程随机 token + 读写超时；收窄 `remote.urls`（对应长期文档 D-02） | SEC-01 | — | 2–3 |

**验收（Core v1.1 出口）**

- [ ] 1 个真实 agent 在干净 fixture 上可重复跑通 `atlas rewrite`：passed / exhausted 均有完整 attempts / log / run.json；记录 agent 版本与命令；不外推通过率。
- [ ] 「agent 把 quality.yaml 的 gate 关掉 / 改 baseline」→ **不会**得到 passed（先恢复策略再验证或直接拒收）；run.json 有 policy hash 与策略改动记录；单测通过。
- [ ] 改 scope 外文件 → 被拒绝 / 失败并列出越界路径；不会静默 passed。
- [ ] 总时长 / 尝试上限触发后停止并记录；无 token 数据时写 unknown；`--json` / summary 一致。
- [ ] 无 token 的写 API 被拒；Host / Origin / JSON / 4MB 回归仍过。
- [ ] `cargo test` 全绿（51 + 新增，具体数按实跑）；AUTO_REWRITE / README 限制一致；发布措辞仍写「passed = 通过当前 gate，不等于 code review」。

### 4.2 Core v1.2 —— 结构规则 + Studio 执行 + 质量语义 / 语义适配（约 3–4 周，25–38 人日）

| ID | 任务 | 关闭缺口 | 依赖 | 估算（人日） |
|---|---|---|---|---|
| V12-01 | **结构规则落盘 + Gate**：`allowEdge`、无现存依赖的 `forbidEdge` 写入规则产物（如 `.autoatlas/rules/architecture.json` / quality boundaries）并被 Gate 执行；`lockContract` 注入相关任务 invariants 且由 Gate 校验；pass / fail 对偶测试 | STUDIO-02 | — | 4–6 |
| V12-02 | **Studio「执行改写」入口**：plan 选任务 → 调 `atlas rewrite --task Txx`（或内部 API）→ 隔离 workspace → 展示 passed / exhausted / attempts / changedFiles → 人确认后才应用；**不自动合并**；过期 plan 后端拒绝执行 | STUDIO-01、STUDIO-06 | V12-01、V11 完成 | 4–6 |
| V12-03 | **编译器校验 / DAG / 版本**：目标冲突校验；领域 DAG（接口 → 实现 → 调用点 → 清理 → 规则 / 测试）；影响半径 / 风险评分；`note` 入 goal / invariants；plan revision + commit / 源码 hash；不覆盖旧任务 | STUDIO-05/06、STUDIO-07 部分 | — | 4–6 |
| V12-04 | **质量语义与入口一致**：required 未测 → UNKNOWN；dimensions 五态 / 文案；`fix-prompt` 接入 options；MCP / Studio opt-in `runCommands` / `sarif`；rewrite `--sarif` 透传；回归测试 | QUAL-01/03 | — | 4–6 |
| V12-05 | **TS / JS 语义前置**：tsconfig / jsconfig paths / baseUrl、package exports / imports、workspace；别名 → 内部边；测试识别补 Go / Kotlin / Rust 内联；回归 fixtures | LANG-03、LANG-05 部分 | — | 4–6 |
| V12-06 | **编辑可靠性**：保存冲突检测（mtime / size / hash → 409 + 重读 / 覆盖选择）、保存前备份 / 可回滚版本、自动保存草稿 / 重启恢复；查找替换可放 v1.0 | FILE-06、FILE-03/04 剩余 | — | 3–5 |
| V12-07 | **测试 / 文档 / 验收记录** | 全部 | V12-01…06 | 2–3 |

**验收（Core v1.2 出口）**

- [ ] `allowEdge` / `lockContract` / 未来 `forbidEdge` 被写进规则并被 Gate 实际执行（有 fail → pass 对偶测试）；`lockContract` 出现在相关任务 invariants。
- [ ] Studio 中选一个 plan 任务 → 执行改写 → 看到 attempts / changedFiles / passed 或 exhausted；**源项目在人工确认前不变**；过期 plan 被后端拒绝执行。
- [ ] 至少 2 个结构配方（`forbidEdge` 现存依赖 + `renameModule` / `moveFile` / `extractModule` 之一）端到端通过（编译 → 规则 / 计划 → 执行 → 验证 → 人审）。
- [ ] Gate：required 未测 → UNKNOWN；CLI / Studio / MCP / fix-prompt / rewrite 对同一策略的 verdict 一致（均显式 opt-in）；rewrite 可用 `--sarif`。
- [ ] tsconfig 别名 fixture 解析为内部边；不再静默归为 `Package`；测试数字 / 文档同步。
- [ ] 保存冲突 409 + 备份 / 恢复测试通过，不再静默覆盖。

### 4.3 Core v1.0 —— 可交付（约 4–6 周，30–44 人日）

| ID | 任务 | 关闭缺口 | 依赖 | 估算（人日） |
|---|---|---|---|---|
| V10-01 | **git worktree / 分支 / commit / PR**（GitHub 优先）：隔离 worktree；人确认 diff 后创建分支 / commit / PR；PR 描述带 run.json 证据（attempts / verdict / 成本）；不自动合并；可回滚 | AI-05、DATA-01 | V11 / V12 | 5–8 |
| V10-02 | **CI 真实验证**：GitHub hosted runner 实跑 `ci.yml` / `action.yml` 留证；PR 摘要 / Checks annotation / required check；`upload-sarif` 实测；`atlas ci` + `--base` / `--staged` / `--fast`；GitLab 模板可选 | CIH-01/02/03/04、QUAL-06 | GitHub 测试仓库 / token（D-5） | 5–7 |
| V10-03 | **MCP 真实客户端 + Auto Link**：≥2 个真实客户端 `tools/list` + 调用；补 rewrite / compile 工具；`atlas link` / `atlas hook install` CLI；跨 OS；真实 git commit 触发 | CIH-05/07 | — | 4–6 |
| V10-04 | **桌面分发**：desktop release + Windows 安装包（NSIS / MSI）+ 签名方案；单实例；release / 安装态实测 | DESK-04、DESK-03 | D-4 | 5–7 |
| V10-05 | **质量深度与基线**：复杂度、覆盖率导入、至少 1 个外部 SAST（经 commands / SARIF）；baseline diff-only / 棘轮 / 债务预算 / 豁免 | QUAL-04/05、QUAL-07/10 | D-6 | 6–9 |
| V10-06 | **性能基础**：analyze 缓存 / 增量；Studio state 不重复写未变产物；workspace 复制优化或增量；大仓基准 | PERF-01/02/04 | — | 3–4 |
| V10-07 | **Core v1 验收报告**：证据矩阵、未验证清单、限制、复现命令；README / docs 一致 | 全部 | V10-01…06 | 2–3 |

**验收（Core v1.0 出口，建议）**

- [ ] 在真实 GitHub 测试仓库：从 Studio / CLI 发起 rewrite → 人审 → 创建 PR（分支 + commit）；CI 运行；required check 对失败 / 通过都有真实记录；**不自动合并**。
- [ ] GitHub hosted runner 真实 run 留证；PR 上至少一种自动摘要 / annotation；`atlas ci --base` / `--fast` diff-only 生效。
- [ ] ≥2 个真实 MCP 客户端可用；`atlas link` 在 Windows + Linux 幂等；真实 `git commit` 被 pre-commit 按预期拦截 / 放行。
- [ ] Windows 安装包可安装并启动（release + 未签名要明确说明）；单实例；自动更新不在 Core v1（可写后续）。
- [ ] 质量：至少 1 个实际数值维度（复杂度 / 覆盖率 / 外部 SAST 至少两项落地）；baseline diff-only / 棘轮有测试。
- [ ] 大仓基准记录（目标待定）；现有 51 + 新增测试全绿；发布材料只写已验证事实。

### 4.4 本轮状态对照（三档）

| 状态 | 项目 |
|---|---|
| **已关闭** | 桌面壳 / 真实窗口拖拽 / 窗口控制（DESK-01/02）；打开 → 编辑 → 保存 → dirty 闭环（FILE-01）；多文件标签 / Ctrl+P / dirty tab 确认 / 菜单级 undo-redo；菜单 / 边栏 / 浮窗（task-10）；**Auto Rewrite 的 agent-agnostic 闭环（20:46，CLI）** |
| **部分** | AI 执行器（闭环但缺真实 agent / 强 sandbox / git PR / 成本）；安全守卫（Host/Origin/JSON/4MB/线程；无 token）；rewrite 审计（run.json / attempt 记录；无 policy hash / 成本 / 跨运行索引）；in-place 回滚（跳过目录 / symlink 盲区）；离线编辑明示 |
| **未完成** | 真实 agent 实测；policy / scope / 预算防绕过；结构规则落盘与 Gate；Studio 执行入口；plan 版本化；Gate 语义；质量深度与 baseline；TS 语义；编辑器冲突 / 恢复；安装包 / release；CI / PR / MCP 真实验证；Scaffold / Host（非 Core v1） |

---

## 5. 7 天行动清单（Top 5，按优先级）

1. **真实 agent 选型 + 一次实跑（owner：lead + rewrite-engine）**：选 1 个真实 agent（Claude Code / Codex / 本地 wrapper），在 2 文件 JS 循环 fixture 上跑 `atlas rewrite`；记录命令 / 版本 / stdin 约定 / 结果 / 失败样本；若 agent 不读 stdin 或不改 cwd，补 wrapper。**产出：真实 agent 的 run 记录；没有就不写「真实 agent 已验证」。**
2. **先堵住「pass can be gamed」两洞（V11-02 / V11-03）**：agent 改 `quality.yaml` / `baseline.json` → 不判 passed（恢复原策略再验或拒收）；scope 外 diff → 拒收；run.json 记 policy hash 与越界路径；单测覆盖。**任何对外演示前完成。**
3. **Gate 说真话（QUAL-01 + QUAL-03）**：required 未测 → UNKNOWN；dimensions 五态 + 文案；把 `--run-commands` / `--sarif` 接到 fix-prompt / Studio / MCP（opt-in）并给 rewrite 加 `--sarif`；回归测试。**不修，不要宣称 `passed` 可信。**
4. **结构规则落盘 + Studio 执行入口的设计与首个切片（V12-01 / V12-02）**：`allowEdge` / `lockContract` / 未来 `forbidEdge` → 规则文件 → Gate；Studio plan 任务 → 调 rewrite → 展示 attempts / changedFiles → 人确认才应用；一个端到端 fixture。
5. **资源与拍板（lead / 产品，D-1…D-6）**：GitHub 测试仓库 + token / App、真实 MCP 客户端、模型 / agent 账号；确认 Core v1 是否包含 PR + CI + 安装包；把 Auto Scaffold / Host 明确排除出 Core v1；写进下一版 README。

---

## 6. 风险与待确认决策

### 6.1 风险与对策

| 风险 | 后果 | 对策 |
|---|---|---|
| 真实 agent 不遵守 stdin / cwd 约定，只输出 diff | 一直 exhausted，或被误当「工具没做好」 | wrapper 适配；真实 agent 实跑留证；exhausted 保留 log / prompt；不把假 agent 当真实能力 |
| agent 改 `quality.yaml` / baseline 绕过 gate | `passed` 不可信 | V11-02 policy hash + 恢复 / 拒收；人审必须看策略 diff；review checklist |
| scope 只靠 prompt，越界改不被自动拒收 | 误改范围外代码 / 测试 | V11-03 对 `changedFiles` 做 scope 白名单校验；越界判失败并留证 |
| 无强 sandbox：agent 可访问工作区外 / 仓库外 | 数据外泄 / 误删 | 默认隔离；`--in-place` 仅人工确认；容器 / 低权 wrapper；不再宣称「已隔离」 |
| 把 `passed` 当质量保证 | 漏 build / test / SAST；误合并 | 先修 QUAL-01 / 03；把 unknowns 写进 summary；人审清单（[AUTO_REWRITE §10](docs/AUTO_REWRITE.md#L325-L331)） |
| 回滚盲区（跳过目录 / symlink / 强杀断电） | 误以为已恢复 | 文档 + backup 路径；git / 备份；`--in-place` 谨慎；不用 `--in-place` 多开 |
| 范围膨胀：把 Scaffold / Host / 多用户 / 全语言拉进 Core v1 | Core v1 拖延，核心闭环迟迟不可信 | 以 §1 硬性 Done 条件为准；Scaffold / Host / 多用户明确排到 v1.x / v2 |
| 2–3 人并行度有限 / 估算偏乐观 | 里程碑延期 | ±40% 不确定度；每个里程碑只开 1–2 条主线；spike 先行；用实际速度重估 |
| 缺少真实环境资源（GitHub 仓库 / token、MCP 客户端、agent 账号） | CI / PR / MCP 无法验收 | D-5 指定负责人和日期；不把模板当通过；如实标记 ⚠ |
| 文档 / 数字漂移 | 信任受损 | AUTO_REWRITE §10 为限制权威；改行为同步 README / 测试数字；发布前核对 |

### 6.2 待确认决策（需 lead / 产品拍板）

| ID | 决策 | 建议默认 |
|---|---|---|
| D-1 | 首个真实 agent 选谁？Core v1 是否必须内置 LLM provider？ | **先 BYO agent（Claude Code / Codex / 本地 wrapper 三选一）**；内置 provider 留 v1.x；无论选谁都先做真实实跑 |
| D-2 | `passed` 是否改为「策略不可被 agent 改 + scope 越界即失败」才认可？ | **是（Core v1.1 必做）**；policy hash + 原策略恢复验证 / 拒收；scope 白名单校验 |
| D-3 | `--in-place` 是否允许无人值守 / 自动化调用？ | **默认不允许**；仅人工确认；默认隔离、先审 diff 再应用 |
| D-4 | Core v1 是否包含 PR + CI + Windows 安装包？ | **是**（否则只是本地实验工具）；自动更新、代码签名可后置但需写明 |
| D-5 | 谁提供 GitHub 测试仓库 / token（或 App）、MCP 客户端、agent 账号？ | **lead 指定 1 个测试仓库 + token 持有人**（尽快，Core v1.0 前必须）；无资源则对应验收保持 ⚠ |
| D-6 | 质量深度做到哪一层？ | **不自研全套**：复杂度数值 + 覆盖率导入 + 至少 1 个外部 SAST（commands / SARIF）+ baseline diff-only / 棘轮；其余后续 |
| D-7 | 编辑可靠性（冲突检测 / 备份 / 恢复 / 查找替换）哪些进 Core v1？ | **冲突检测 + 备份 / 回滚 + 自动保存 / 崩溃恢复必做（v1.2）**；查找替换可 v1.0；不把它扩成 IDE |
| D-8 | Auto Scaffold / Host / 多用户是否排除出 Core v1？ | **是**；v1.x 之后单列里程碑，先验证需求 |

---

## 7. 证据与复现

### 7.1 本轮 Auto Rewrite 交付物

| 文件 | 内容 |
|---|---|
| [src/rewrite.rs](src/rewrite.rs)（新增，1270 行） | `RewriteOptions`（L76）、`RunRecord`（L140）、`run_rewrite`（L198）、runner 追加段（L64）、policy 改动 warning（L455–L464）；隔离复制 / 快照 / 恢复 / agent 进程监督 |
| [tests/rewrite.rs](tests/rewrite.rs)（新增，928 行） | 14 项集成测试 + Node 假 agent 模板（读取 stdin、改 cwd 文件）；测试清单见 [AUTO_REWRITE.md §9](docs/AUTO_REWRITE.md#L272-L303) |
| [src/main.rs](src/main.rs#L67-L99) | `Commands::Rewrite` 与全部选项 / 默认值（`--max-attempts` 3、`--timeout-secs` 600） |
| [src/lib.rs](src/lib.rs) | `pub mod rewrite;` |
| [docs/AUTO_REWRITE.md](docs/AUTO_REWRITE.md) | 流程 / CLI / agent 契约 / 隔离与回滚 / run.json 字段 / 测试 / **限制（§10，权威）** |
| [README.md](README.md#L208-L230) | Auto Rewrite 章节、限制与链接；CLI 表新增 `rewrite` |

### 7.2 测试拆分（`cargo test` 51 项）

| 测试文件 | 数量 |
|---|---:|
| `tests/adapters_extra.rs` | 7 |
| `tests/loops.rs` | 3 |
| `tests/pipeline.rs` | 4 |
| `tests/quality.rs` | 13 |
| **`tests/rewrite.rs`（本轮新增）** | **14** |
| `tests/structure.rs` | 4 |
| `tests/studio.rs` | 2 |
| `tests/studio_file.rs` | 4 |
| **合计** | **51** |

- lead 实跑：`cargo test` **51/51 通过**；`cargo build --release` 成功；`atlas rewrite --help` 正常。
- 手测：见 §2.1 末（2 文件 JS 循环 fixture、Node 假 agent、一次修复、`attempts=1`、`final=PASS`、`changed=src/b.js`、exit 0）；fixture 为临时目录，未入库，形态可对照 `tests/rewrite.rs` 的隔离成功用例。
- 说明：真实 Claude Code / Codex / 真实模型、Unix 跨 OS 路径、真实大仓库性能**均未实测**（⚠）。

### 7.3 复现命令（PowerShell，仓库根）

```powershell
# 工具链（本机）
$env:Path = "$env:USERPROFILE\.cargo\bin;C:\Users\ASUS\AppData\Local\Microsoft\WinGet\Packages\BrechtSanders.WinLibs.MCF.UCRT_Microsoft.Winget.Source_8wekyb3d8bbwe\mingw64\bin;$env:Path"

cargo test                         # 期望 51 passed
cargo test --test rewrite          # 仅 Auto Rewrite：14 passed
cargo build --release
.\target\release\atlas.exe rewrite --help

# Auto Rewrite 形状（真实 agent 未实测；需 agent 从 stdin 读 prompt 并在 cwd 改文件）
.\target\release\atlas.exe rewrite . --agent-cmd "<你的 coding-agent CLI 或 wrapper>" --max-attempts 3 --timeout-secs 600
.\target\release\atlas.exe rewrite . --agent-cmd "<...>" --in-place    # 先快照；失败自动恢复
.\target\release\atlas.exe rewrite . --task T01 --agent-cmd "<...>"   # 用 Studio / prompt 生成的任务卡首轮 prompt

# 产物：<project>/.autoatlas/runs/<run-id>/{run.json,summary.md,attempt-01.prompt.md,attempt-01.log,workspace/ 或 backup/}
```

### 7.4 相关文档

- 长期完整空缺台账（660+ 行，含 Phase 0 20:23 验收、DOM/文件/Studio/质量/CI 等全部领域）：[docs/GAP_ANALYSIS_AND_PLAN.md](docs/GAP_ANALYSIS_AND_PLAN.md)（本次已最小更新 §2.5 与 AI 执行器状态）。
- Auto Rewrite 权威限制（发布前必读）：[docs/AUTO_REWRITE.md §10](docs/AUTO_REWRITE.md#L307-L331)。
- 桌面 / 编辑器验收：[desktop/README.md](desktop/README.md)；[studio/README.md](studio/README.md)。
- CI / MCP / harness 的未实测边界：[docs/CI_AND_IDE.md](docs/CI_AND_IDE.md)。
