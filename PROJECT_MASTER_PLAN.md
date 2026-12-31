# AutoAtlas 全项目完善总计划（Lead 自主执行版）

> 版本：1.0 ｜ 制定：lead ｜ 日期：2026-12-31
> 本文件是 **我自主定下并开始执行的路线**；不等待逐项拍板。配套：[CORE_GAP_AND_COMPLETION_PLAN.md](CORE_GAP_AND_COMPLETION_PLAN.md)（核心 CI 清单/验收口径）、[docs/GAP_ANALYSIS_AND_PLAN.md](docs/GAP_ANALYSIS_AND_PLAN.md)（长期全量台账）、[docs/AUTO_REWRITE.md](docs/AUTO_REWRITE.md)（限制的权威文档）。
> 原则：**只有代码 + 测试 + 文档/证据三者都过，才写「完成」；未真实跑过的不写成已验证。**

> **用户指令（2026-12-31）：优先按根目录 [`plan.md`](plan.md) 执行。** plan.md Phase 0 入口层已完成，当前优先于本计划的深度项：
> - **T0-1** `atlas audit [PATH] [--json]` — 零配置一次输出 verdict/blocking/advisory/cycles/boundary/unresolved/languages；exit 0 pass /1 BLOCKED·UNKNOWN /2 error；会写 `.autoatlas` artifacts（同 gate 静态）。
> - **T0-2** `atlas badge [PATH] [--out <file>] [--from-json <file|->]` — 确定性 shields 风格 SVG（verdict 颜色 + blocking 数；1405 bytes demo；同输入 SHA256 一致；badge 成功即 exit0 非门禁；支持 audit JSON / assessment.json / 最小 JSON、UTF-8(可BOM)/UTF-16 BOM、stdin）。
> - **T0-3** [docs/AI_PR_GUARDIAN.md](docs/AI_PR_GUARDIAN.md) + [examples/workflows/ai-pr-guardian.yml](examples/workflows/ai-pr-guardian.yml)（Bot PR 额外门禁：pull_request、Bot job if、gate、passport 评论、SARIF 上传、最小权限、最终仍 fail；⚠ 未在 GitHub 托管 runner 实测）。
> - **T0-4** README 首屏「5 分钟」重写（audit → badge → Guardian 分层叙事；保留全部旧内容/旧 CLI 表）。
> - **T0-5** `tests/audit.rs` 10 + `tests/badge.rs` 14 + lib 单测 8；兼容护栏：旧 gate/assess 退出码/JSON/key 不变；全量 **226/226 passed**；release 重建 22:34:58。
> - **按 plan.md：桌面安装包/单实例（原 R4b）属于 Phase 2，已暂停**；仅完成 release exe 实测（`desktop/target/release/autoatlas-desktop.exe` 33,378,279 B，22:23:27，窗口/健康/CDP/退出已验证，见 docs/DESKTOP_RELEASE.md；installer/single-instance 未做，bundle.active 仍 false）。plan.md Phase 1（adapter 置信度分级 / INTEGRATIONS / 真实 agent 录制）与 Phase 2 未做。
> - 额外已落地（plan.md 未要求但保留）：MCP 工具 6→10（`atlas_compile_structure` / `atlas_get_structure_policy` / `atlas_list_plans` / `atlas_list_rewrite_runs`；tests/mcp_tools.rs 5；docs/MCP_TOOLS.md；⚠ 未真客户端实测）；Studio 当前文件查找/替换（task-27，60/60 E2E，截图 28）；文件冲突 hash/409/备份/历史/恢复（见 docs/FILE_SAFETY.md）；`atlas link` CLI；strict gate/入口一致/planHash。
>
> **公开发布状态（2026-12-31）：** 用户要求补许可证（先 GPL，后定为 Apache-2.0）、发 GitHub、按 plan.md 宣发。已做：源码/分发许可证改为 **Apache-2.0**（`LICENSE` 两仓 + zip 内 `LICENSE.txt`；Cargo.toml 同步）；公开源码 <https://github.com/APImonO/AutoAtlas>（`main` 含文档与代码；tag `v0.3.0-preview`）；公开分发 <https://github.com/APImonO/AutoAtlas-releases> + prerelease Release（两个 zip 附件 GitHub digest 与本地一致）；repo descriptions/topics；`docs/launch/`（LAUNCH_PLAN/POST_EN/POST_ZH/SHORT_POSTS/DEMO_SCRIPT）与 `docs/TRUST_BENCHMARKS.md`。**未完成/如实限制**：`.github/workflows/ci.yml` 因 gh token 缺 `workflow` scope 未推上 GitHub（本地保留副本，已写 docs/launch/LAUNCH_PLAN.md；源码仓库其余内容已推送）；B 站动态调用被工具拒绝（“写操作暂停到 00:16:30”，未发出，不重试）；Show HN/Reddit/V2EX/知乎/掘金等外部社区帖**未实际提交**（仅准备稿）。托管 runner/MCP 真客户端/真实 agent 未验证的边界不变。

---

## 0. 我做出的范围决定

**「整个项目」的交付物分两层：**

- **v1.0（本地、单用户、可信闭环）**：一个开发者能在本机安装/启动 AutoAtlas，把代码库变成地图与质量护照，用图形操作生成结构计划，驱动真实 coding agent 做小步改写，经可信 Gate 验证后由人确认交付；并有 CI / IDE / Harness 接入。
- **v2 平台层（v1.0 之后）**：Auto Scaffold、Auto Host、多用户/SSO/审计、团队托管与规模化。**不阻塞 v1.0**；本轮只做能复用的基础（如 run 记录、policy）。

**默认决定（已定，不再问用户）：**

1. 技术栈不变：Rust 主 crate + Studio 静态前端 + Tauri 2 桌面壳；不迁 Electron。
2. 本地优先、单用户优先；**只有本地 127.0.0.1，无鉴权前不声称安全**；后续加 token。
3. 先 trust（可信）后 feature：不能为了「自动修好」而绕过 Gate、改策略或改 baseline。
4. **自动合并关闭（L1）**：任何 AI 改动必须人审后进 commit/PR。
5. 适配器仍可轻量；但要**显式声明覆盖/遗漏**，TS alias 必须补上，不能静默当 `Package`。
6. Auto Host / 多用户 / 全语言语义级不是 v1.0 的阻塞项。

---

## 1. 当前基线（2026-12-31，T1-1 后 226 tests）

| 模块 | 状态 |
|---|---|
| Analyze | 7 语言 imports 级；依赖图 / 循环 / 边界违规；TS 最近 `tsconfig/jsconfig` 的 `baseUrl` + 单 `*` `paths` 别名已解析；其余 regex/tokenizer，非 LSP |
| Assess / Gate | 6 条静态规则 + structure-policy（forbid/allow/lock）+ 可选 `--run-commands`/`--sarif`；**`verification.strict: true` 时 required 未测/未配置 → UNKNOWN**（blocking 优先）；默认 strict=false 兼容旧 verdict；`Assessment.verification` coverage；**dimensions 五态未做**；仅 commands 计 evidence |
| Prompt / Fix Prompt | 上下文切片 + 任务卡 + blockers；预算字节；`fix-prompt` 现支持 `--run-commands`/`--sarif`；command-only 无 file 仍不能生成 scope（exit2 不伪造） |
| **Auto Rewrite** | **R1/R2 已交付**：隔离副本 / in-place 快照回滚 / 有限重试 / run.json+summary；agent-agnostic；**Trust Guard**：quality + baseline + structure-policy 防篡改、SCOPE 强制、总时长/改动文件预算；`--sarif` 输入字节快照（agent 不可篡改 gate）；无真实 LLM/agent 实测、无强沙箱 |
| Atlas Studio | Tauri 桌面 + 文件读写/编辑 + 6 菜单 + 可调边栏 + 浮窗拖动；**compile 落盘结构策略 + planHash/baseCommit/不可变归档；Prompt tab「执行改写」→ `/api/rewrite` → 结果面板**；`moveFile/rename/extract` 仍仅生成任务与 Prompt |
| Quality / entry parity | R3b：CLI assess/gate/fix-prompt、MCP 三工具、Studio `/api/state` query + `/api/rewrite`、rewrite CLI 均支持 opt-in runCommands/sarif；默认静态；Studio UI 仅 rewrite dialog 有 runCommands 勾选（state 级无 UI 开关） |
| CI / IDE / Harness | **`atlas link` CLI 已交付**（`--dry-run`/`--check`/`--json`，三目标 managed block，编码/换行保留，all-or-nothing；19 tests）；workflow/action/scripts 仍在；**未在真实 runner/MCP 客户端验证**；无 LSP/VS Code |
| 桌面分发 | debug exe 可跑（需重建包含最新 server）；`bundle.active=false`；无安装包/签名/更新/单实例/原生文件夹选择 |
| 文件保存 | `GET /api/file` 带 hash；保存 `baseHash` 乐观锁 → 409 + currentContent；冲突 dialog 取消/重载/覆盖；写前备份（每文件 20）；history + restore；**无自动保存草稿/崩溃恢复/watcher/搜索替换**；E2E 33/33 |
| 测试 / 文档 | **144 tests 全过**（+file_safety 7、link 19）；原 118 全绿；docs/FILE_SAFETY.md、docs/ATLAS_LINK.md 落地；README/计划更新 |

---

## 2. 我定的完成阶梯（顺序固定，前一层验收后才上一层）

### R1 — Trusted Rewrite（✅ 已完成 2026-12-31；59 tests）

**目标**：Auto Rewrite 结果可以信：agent 无法通过改策略/改 baseline/越界修改/超预算来获得 `passed`。

- S1-01 **策略与 baseline 防篡改**：每个 attempt 后比对 source 的 `.autoatlas/quality.yaml`、`.autoatlas/baseline.json` 哈希；任一改动 → 该轮及 run 不得 `passed`；run.json 记录 `policyViolations` / tamper 检测；fail closed。
- S1-02 **Scope 强制**：从本轮 prompt 的 SCOPE（或 `--task` prompt）解析允许文件；对 changedFiles 检查越界；默认越界 → 不 passed；提供显式 `--allow-out-of-scope` 逃生口（记录 used）。
- S1-03 **总预算**：`--max-total-seconds`（默认有上限，可用 0 关闭）、可选 `--max-changed-files`；超限终止并记录 `budgetExceeded`；`--timeout-secs` 仅单次。
- S1-04 **记录与文档**：run.json 增 fields（trust/budget/scope 等），summary 显示；更新 `docs/AUTO_REWRITE.md`、README/测试数字。
- S1-05 **测试**：新增 tamper / out-of-scope / budget / allow-out-of-scope 回归；全量 `cargo test` 通过。
- **不包含**：真实 LLM/agent 实测（无 CLI/密钥），完全沙箱（需要 OS/容器，另列为风险），PR/commit，token 成本（无 provider）。

**验收**：`cargo test` 全绿；至少 1 个假 agent 的恶意篡改/越界/超预算用例不得 passed；正常路径无回归；run.json+summary 能审计。

**R1 完成记录（lead，2026-12-31）**：`cargo test` **59/59**（rewrite 22 = 原 14 + R1 新增 8）；release 构建成功；lead 手测「agent 修好循环但关掉 cycles gate」→ `status=violation`、`policyViolations=.autoatlas/quality.yaml`、`stopReason=policy_tamper+scope_violation`、exit 1、原项目 policy 未变、summary NOT ACCEPTED。新 CLI：`--allow-out-of-scope`、`--max-total-seconds`（默认 1800/0 关）、`--max-changed-files`（默认 50/0 关）；新 status `violation` / `budget_exceeded`；`finalVerdict` 可能是 PASS 但不被接受，以 status/exit 为准。遗留：真实 LLM/agent 未测、无 OS 沙箱、无 token 成本、仅事后检测。**下一冲刺：R2 Structure loop。**

### R2 — Structure loop（✅ R2a/R2b/R2c 已验收 2026-12-31；118 tests 基线）

- S2-01 `StudioOp` policy 持久化：`forbidEdge` → 生成/写入 `.autoatlas/architecture.yaml`（或 quality 的 architecture 扩展）；有现存依赖时同时保留任务；无现存依赖也落规则。
- S2-02 `allowEdge` 成为受约束的例外并参与 boundary 规则（从 deny 列表移除/记录例外）；`lockContract` 至少成为契约锁（scope 锁定/只读不变量）并进入不变量检查。
- S2-03 Gate 读取 policy；`atlas assess/gate` 能看到由 Studio 操作生成的规则；去重、确定性、不重复输出。
- S2-04 Studio「执行改写」入口：把当前 task prompt 交给 `atlas rewrite`（先 CLI 包装 / 后端 job 状态），展示 run 状态/报告；失败保留旧结果。
- S2-05 计划/产物版本：plan hash、绑定 commit（若 git 可用）、不覆盖旧 run；DAG 依赖真实 scope。
- **验收**：一个例子从画布 forbidden edge → 保存 policy → agent 修复 → gate 验证通过；重启后 policy 仍在；allow/lock 真实生效。

**R2a 完成记录（lead，2026-12-31）**：新增 `src/policy.rs` + `tests/policy.rs` 15 项 + `docs/STRUCTURE_POLICY.md`；策略文件 `.autoatlas/structure-policy.yaml`（`forbidEdges` / `allowEdges` / `lockedContracts` 内容 SHA-256）。`load_config` 合并 quality boundaries + policy；`assess/gate` 执行：forbid→`boundary` finding（`Forbidden edge violation`）、allow 作为模块对全局例外（放行 glob boundary 与 forbid）、lock→`Locked contract changed`（变更/缺失）。Studio `compile_value` 落盘并返回 `policy` report；`load_config` 在 quality.yaml 缺失时也读 policy。lead 手测：Studio compile 3 ops → policy 1/1/1、state config 合并、BLOCKED 8 blocking 4 boundary，出现 `Forbidden edge violation`；allow 放行 ts/billing→ts/auth，同时 forbid 新增，计数一致。语义取舍：lock 是**文件内容锁**（非 API 符号签名锁）；无 unlock op（手删/重 lock 刷新）；`rename/move/extract` 不迁移规则；allow 是全局优先例外。**局限：锁定模块不能被 rewrite 自动改（会被 boundary 拦下）。**

**R2 收尾（rewrite，2026-12-31）**：`structure-policy.yaml` 纳入 Auto Rewrite 的隔离复制、in-place snapshot/restore、Trust Guard；篡改/新建 policy → `violation` + `policyViolations`；`--allow-out-of-scope` 不豁免；新增 5 个 rewrite 测试（22→27）。隔离/原位有 forbid policy 时规则均生效；in-place 篡改恢复后 policy SHA 与原文一致。

**R2b 完成记录（lead，2026-12-31）**：`POST /api/rewrite` 后端（同步等待、Host/Origin 保护、busy 409、参数校验）由 lead 加；Studio UI：Prompt 头「执行改写」+ Build 菜单 + 可拖动 dialog（agent 命令 localStorage、隔离/原位、maxAttempts、runCommands）→ 结果面板（status/exitCode/attempts/finalVerdict/changedFiles/policyViolations/outOfScope/budget/summary/runDir）；原位需先处理 dirty 文件并确认警示；完成后自动重载。真实 release E2E 38/38：isolated passed、isolated violation、inPlace dirty 阻止、inPlace fake-tamper violation→restored=true→磁盘恢复；stub 80/80（400/409/500/slow spinner）。**限制：同步阻塞无流式/取消；不内置/不验证 agent；agentCmd 明文 shell；原位只检测 Studio 内 dirty；隔离成功不自动合入；passed 不回滚。** 截图 `studio/screenshots/19-rewrite-passed.png`…`23`。

**R2c / S2-05 完成记录（plan-version，2026-12-31）**：`tests/plan_version.rs` 5 项。`StructurePlan` 增 `planHash`（64 hex SHA-256；材料=schemaVersion+ops+tasks+warnings+summary+baseCommit；不含时间/prompt/绝对路径）+ `baseCommit`（有 git 时 full HEAD；无 git 省略）。Studio compile：不可变归档 `.autoatlas/structure-plans/<hash>.json` + `<hash>/prompts|tasks`；latest 兼容路径仍写；index 去重；同 ops 重复编译字节/索引不抖动；旧归档保留；临时 git repo 验证新 commit→新 hash。DAG：`dependsOn` 显式排序去重，语义仍仅「scope 交集」（module 级/ops 次序未加）。**仍缺**：无 `--plan` 选择器（旧归档可查不可一键重放；rewrite 仍读 latest prompt）；ops 顺序入 hash；无 GC/签名/并发锁。

**R3 前置已完成**：TS 最近 `tsconfig/jsconfig` `baseUrl` + 单 `*` `paths` 解析（`tests/tsconfig_alias.rs` 7 + lib 3；缺失→Unresolved；JSONC；不支持 extends/references/多 `*`）。

### R3 — Gate truth + quality depth + semantics（🟡 R3a/R3b/S3-04 已验收；quality depth/dimensions 五态/编辑器剩余待做）

- S3-01 **Gate 说真话**：required gates 未配置/未执行时 verdict 不能是 PASS；区分 `static-only` 与 config 缺失；`--run-commands` 语义在 Studio/MCP/fix-prompt/rewrite 一致或显式声明。
- S3-02 TS 语义：**基础已完成**（最近 tsconfig/jsconfig 的 baseUrl + 单 `*` paths；缺失→Unresolved）；扩展项（extends、references、package exports、多 `*`）待做。
- S3-03 质量深度：coverage 等外部命令通过 commands 已可；补 complexity 基础指标或明确只做外部工具；baseline 棘轮/diff-only（至少设计+最小实现）。
- S3-04 编辑可靠性：保存冲突检测（mtime/hash）、搜索/替换；会话恢复/最近项目（可与 R4 合并）。
- S3-05 测试：语义/ Gate 状态/property fixtures；不破坏现有 118+。

**R3a 完成记录（gate-truth，2026-12-31）**：`verification.strict`（默认 false 兼容）；strict=true 时 blocking>0→BLOCKED，sourceFiles==0→UNKNOWN，required 证据不完整→UNKNOWN，否则旧规则。`Assessment.verification` coverage（strict/requiredCommands/executedRequired/missingRequired/evidenceComplete/reasons）；strict reasons 进 unknowns；passport `## Verification`；`docs/QUALITY_GATES.md`；`tests/gate_truth.rs` 10。lead 手测：strict+required unit，无 `--run-commands`→UNKNOWN/exit1；带→PASS/exit0；再加 error SARIF → BLOCKED/exit1。**限制**：仅 commands required 计 evidence；`true` 命令可满足 coverage；dimensions 仍旧三态/四态（五态未做）；默认 legacy 仍可将未测当 PASS（要 strict:true 才收紧）。

**R3b 完成记录（gate-truth，2026-12-31）**：`fix-prompt` 增 `--run-commands`/`--sarif`；MCP 三工具 schema 增 `runCommands`/`sarifFiles`（root 相对）、gate 返回 verification/unknowns；Studio `/api/state?runCommands=1&sarif=...` + `state_value_with_options`，`/api/rewrite` 增 `sarifFiles`；`rewrite --sarif`（cwd 相对；输入字节读入内存→预检 staging→run inputs，重写并回读比对防 agent 篡改；缺失 exit2 无 run dir/agent；run.json `sarifInputs`）；`tests/entry_consistency.rs` 10；`docs/ENTRY_CONSISTENCY.md`；`tests/rewrite.rs` `/api/rewrite` 字段新增 sarifFiles 不影响旧。**限制**：Studio UI 无 state 级 runCommands 开关；command-only 无 file 不能生成 scope；SARIF 为外部输入不验证真伪；仍无 OS sandbox；`docs/QUALITY_GATES.md` 已由 lead 更新入口矩阵。**全量 118 tests**。R3 剩余：S3-03 quality depth（complexity/coverage/baseline 棘轮）、S3-04 编辑可靠性、dimensions 五态；之后 R4。

**S3-04 完成记录（lead + studio-ui，2026-12-31）**：后端 `src/studio.rs`：`read_file_value` 返回 hash；`write_file_value_checked(baseHash)` 不匹配 → `FileSaveError::Conflict`（HTTP 409 `{code:"conflict",currentHash,currentContent,bytes}`，不写盘不备份）；成功返回 hash/backup/unchanged；写前备份 `.autoatlas/backups/files/<rel>/<YYYYMMDD-HHMMSS>-<ns>-<NN>.bak` 每文件保留 20；`GET /api/file/history` + `POST /api/file/restore`（当前版本先备份，恢复可逆）。`tests/file_safety.rs` 7；lead HTTP 手测 stale→409/磁盘未变、good→200+backup、history 1、restore 200。UI task-23：savedHash 链；409 冲突 dialog（取消保留 dirty / 重载磁盘版 / 用我的内容覆盖用 currentHash 重发；再次 409 不自动循环）；成功提示「上一版已备份」；历史版本列表 + 恢复（dirty confirm）；真实 release E2E 33/33 + stub 66/66；旧回归全过；截图 24–27；docs/FILE_SAFETY.md。**仍缺**：无 watcher/自动重读；无自动保存草稿/崩溃恢复；无 diff/三方合并；无搜索替换；备份仅 20 非加密；仅保存时检测。**全量 144 tests**（+link 19）。

### R4 — Connected & distributable（🟡 进行中）

- S4-01 `atlas link` CLI **已交付**（`src/link.rs` + `tests/link.rs` 19 + docs/ATLAS_LINK.md；三目标 managed block；`--dry-run`/`--check`/`--json`；UTF-8/UTF-16 BOM/CRLF 保留；all-or-nothing；lead 手测 dry-run 3 would-create / write created 3 / check exit0 / 第二遍 unchanged）。**仍缺**：`atlas mcp` 增加 rewrite/quality 等新工具并实测原始 stdio（当前 6 工具只加了 runCommands/sarifFiles 参数）。
- S4-02 CI：GitHub Action 模板；worker/required check；PR 注释为后续（如实说明未在托管 runner 实测时）。
- S4-03 桌面：release 构建；安装包（Tauri bundle: NSIS/MSI 可行则做）、单实例、原生打开文件夹/最近项目；离线校验。
- S4-04 文档/示例：demo 仓库、recorded flows、KNOWN LIMITS。

### R5 — Platform（v1.0 后）

- Auto Scaffold（骨架/CI/ADR）、Auto Wire 四层图、Auto Host（预览环境）、多用户/SSO/审计、多语言语义级（tree-sitter/LSP）、性能缓存。
- 这些在 v1.0 前不承诺时间点；只保留 extension points。

---

## 3. 当前冲刺（Sprint 1）任务书

| ID | 交付 | Owner | 验收 |
|---|---|---|---|
| S1-A | `src/rewrite.rs` 信任护栏：policy/baseline 哈希、scope 强制、总时长/改动上限 | rewrite-guard | 新测试 + 现有 14 rewrite 测试仍过 |
| S1-B | `docs/AUTO_REWRITE.md` 更新信任模型/CLI/新字段 | rewrite-guard | 文档与代码一致 |
| S1-C | README 更新、全量 cargo test、手工恶意路径演示 | lead | 测试结果 + demo 证据 |
| S1-D | 本总计划落地并链接 README | lead | 文件存在、链接有效 |

**非目标（本轮不做）**：真实 agent 接入、Studio 执行按钮（放 R2）、git/PR、安装包。

---

## 4. 执行与验收协议

每个 sprint 固定流程：

1. 更新本计划：只写「进行中」的当前 sprint；
2. 派工 / 明确 scope，避免并行写冲突；
3. 实现 → `cargo test` 全绿 → `cargo build --release` → 真实手测至少 1 条 happy path + 1 条失败/边界路径；
4. 更新 `README.md` / `docs/...` / run.json 数字；未实测项显式 ⚠；
5. 更新 `CORE_GAP_AND_COMPLETION_PLAN.md` 或 addendum（不覆盖历史）；
6. 只有验收通过才把 sprint 标完成；未过写真实原因与下一步。

**停止/回退规则**：测试变红或数据可能损坏 → 停止该 sprint 改动并修复；不隐藏失败；不把假 agent 测试说成真实 LLM 已验证。

---

## 5. 风险与约束（我接受的）

- 没有真实模型/API key → 无法在本地宣称真实 AI 修复率；R1 只验证执行器信任边界；真实 agent 验证留到用户提供 CLI/密钥。
- 无强沙箱 → `--in-place` 的 agent 仍以用户权限运行，可能触及仓库外文件；文档醒目标注，强隔离（容器/VM）列 R4+。
- 无 git 仓库 → 不能真实 worktree/commit/PR；改为 workspace 副本 + backup；git 集成等 R4。
- 时间/资源：当前 51 tests，每轮增量保持 < 120s 级别；避免测试拉真实网络。
- 未在托管 runner/真实 harness 实测的项永远标 ⚠，不计入完成。

---

## 6. 证据索引（当前）

- [CORE_GAP_AND_COMPLETION_PLAN.md](CORE_GAP_AND_COMPLETION_PLAN.md)（330 行核心计划 + 33 条空缺）
- [docs/AUTO_REWRITE.md](docs/AUTO_REWRITE.md)（Auto Rewrite 契约/限制）
- [docs/GAP_ANALYSIS_AND_PLAN.md](docs/GAP_ANALYSIS_AND_PLAN.md)（全量台账，含 20:46 验收补记）
- [README.md](README.md)（当前入口、CLI、测试数字）
- `cargo test`：51/51（2026-12-31，R0/R1 起点）

---

## 7. 下一步（本次执行顺序）

1. ~~立即做 R1（S1-A/B/C/D）——可信 Auto Rewrite~~ ✅ 已完成（59 tests；见 §2 R1 完成记录）；
2. ~~R2a/R2b/R2c~~ ✅；~~TS 别名~~ ✅；~~R3a/R3b~~ ✅；~~S3-04 文件保存冲突+备份/history/restore~~ ✅；~~R4a `atlas link` CLI~~ ✅；
3. **下一冲刺**：R3 剩余（S3-03 quality depth、dimensions 五态、编辑器搜索/自动保存/草稿恢复、strict 默认迁移评估）+ R4 剩余（**重建桌面 debug exe 含最新 server**、release/安装包、单实例、原生打开文件夹；CI 模板真实验证；MCP 新工具/真客户端；LSP/VS Code 可选）→ R5 规划不阻塞 v1.0。

（本文件随 sprint 完成后更新「当前冲刺」与证据；历史保留。）
