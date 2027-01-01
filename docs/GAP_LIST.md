# AutoAtlas 空缺清单（Gap Ledger）

> **截止时间**：2027-01-01 上午（Asia/Shanghai）｜**基线**：`main` 附近 `d4f8f62` + 本轮未提交改动｜**本文件是唯一写入文件**
> **口径**：本清单只写**尚未完成 / 有限制 / 未证实**的真实缺口，不是功能清单；以当前仓库代码、测试、文档与本机可核对的事实为准。**外部渠道未发或未测 ≠ 坏了**；未实测统一标 ⚠。优先级是建议，不是承诺；估算/成本仅作排序参考。
> **收口补记（2027-01-01 中午）**：本稿为 11:03 快照；随后已交付并验收：`atlas studio --open`、task-45 C 面板 3 步向导（auto-flow 30/30）、task-46 安装器 `-Lite`（152 checks）、task-48/53 可选 `-AutoUpdate` 自动更新（updater 133 / installer 218 checks）、task-49/50/52/54 English Edition 文档、完整双语 Studio UI（英文 E2E 25/25）。这些不再属于「进行中」，但 G-07…G-21 中提到的更长期缺口（真实进度/取消、签名更新根、C3、B5 等）仍成立。
> **关联文档**：[RESULTS_SUMMARY.md](RESULTS_SUMMARY.md) · [TRUST_BENCHMARKS.md](TRUST_BENCHMARKS.md) · [ARCHITECTURE.md](ARCHITECTURE.md) · [CHANGE_PROOF.md](CHANGE_PROOF.md) · [AUTO_PROMPT.md](AUTO_PROMPT.md) · [AUTO_REWRITE.md](AUTO_REWRITE.md) · [MCP_TOOLS.md](MCP_TOOLS.md) · [INSTALL.md](INSTALL.md) · [plan.md](../plan.md) · [advice.md](../advice.md)（外部评估报告，未跟踪，**非用户确认路线**）。

---

## 0. 一句话总判断 + 最高优先的 5 个缺口

**产品已经有一套本地可运行、可复现的「确定性验证 + 证据链 + 人工审批式自动改写 + 自校验 Change Proof」预览版**：281 tests 本地通过，demo/Studio/CLI 有实测记录，C1/C2/C4、B1–B4、C Studio UI、`atlas proof` MVP、安装脚本都已交付。**但它还没有被外部环境证实的交付信任**：没有 hosted CI 的真实 run、没有真实 agent 的 E2E、Change Proof 只是无密钥自校验、C3 / MCP 真客户端 / 跨平台分发 / 强安全边界 / 分析深度仍未完成。**下一阶段应优先补齐「可验证的信任证据」，而不是继续加新功能。**

| 排名 | 缺口 | ID | 为什么在最前 |
|---:|---|---|---|
| 1 | **A2：GitHub 托管 CI 未跑**（workflow 文件是本地文件，gh token 缺 `workflow` scope） | G-01 | 最快、成本最低的外部可信证据；Phase A 的硬性退出项 |
| 2 | **真实 agent 的 E2E 未做**（仅 Node 假 agent；本机无 gemini / claude / codex / opencode） | G-02 | 核心「修复闭环」对真实 CLI / 模型的有效性未证 |
| 3 | **Change Proof 成熟度**（只自校验 hash；无签名 / 身份 / 外部验证器 / 来源绑定） | G-03 | 「可信证明」目前是 tamper-evident，不是 tamper-proof；最易被误读 |
| 4 | **C3 外部 LLM 改写 prompt 未实现**（无真实 CLI；LLM 永不参与 verdict 的边界未定） | G-04 | 计划 C3 未做；需先定安全边界与真实 CLI |
| 5 | **MCP 仅 raw stdio 验证 + 工具面缺 evidence / proof / auto-prompt** | G-05 / G-06 | 外部 harness 接入未证；已有 10 工具但没有这些消费面工具 |

---

## 1. 优先级与字段口径

| 优先级 | 含义 | 处理节奏 |
|---|---|---|
| **P0** | **阻断主线**：不解决就无法按 plan v3 退出 Phase A，或无法对外宣称完成了「真实修复闭环」 | 立即 |
| **P1** | **近期重要**：影响可信度、可用性或下一阶段对外证据；建议近期处理 | 本阶段内 |
| **P2** | **中期**：工程质量、深度、兼容、增长；不阻断预览使用 | 下阶段 |
| **P3** | **方向**：外部报告建议或长期愿景；**不是当前承诺** | 需先拍板 |

**证据类型**：`文件/测试` = 本轮直接读到或 `git` / `gh` / `Get-Command` 实测；`文档` = 项目文档的实测记录（本次未复跑）；`未实测 / ⚠` = 只有说明或没有真实环境记录。**优先级 ≠ 工期**；带 `advice` 标记的行是外部评估报告建议，不是用户确认的 roadmap。

---

## 2. 主表：缺口台账（G-01 … G-31，共 31 条）

> 排序：按优先级（P0 → P1 → P2 → P3）；同优先级内大致按「主线 → 依赖」排列。每行 8 列：ID、领域、缺口、当前状态 / 证据、影响、优先级、下一步 + 验收标准、阻塞条件。

### 2.1 P0 —— 阻断主线（2 条）

| ID | 领域 | 缺口 | 当前状态 / 事实证据 | 影响 | 优先级 | 建议下一步 + 验收标准 | 阻塞条件 |
|---|---|---|---|---|---|---|---|
| **G-01** | 托管 CI / 发布证据 | **A2：GitHub-hosted runner 没有真实运行记录** | `gh auth status`：token scopes = `gist, read:org, repo`（**无 `workflow`**）；`.github/workflows/ci.yml` 本地存在，但被 `.git/info/exclude` 排除，`git ls-files .github` 为空；只有本地 YAML 解析/等价命令；无 run URL。见 [CI_AND_IDE.md](CI_AND_IDE.md)、[TRUST_BENCHMARKS.md](TRUST_BENCHMARKS.md) | Phase A「CI 真实跑通」未过；外部无法以 hosted run 相信 281 tests 在干净 runner 成立；PR 无强制门禁 | **P0** | 用户执行 `gh auth refresh -h github.com -s workflow` 并完成浏览器授权 → 推 workflow → 触发/修复 → 把 run URL、runner、结论写入 `CI_AND_IDE.md` / `TRUST_BENCHMARKS.md`；同时确认 `action.yml` 在无本地路径依赖下可用。**验收**：一次真实 hosted run 全绿、`cargo test` ≥281、run 链接入档；失败也如实记录 | **workflow scope 未生效（需用户授权）**；GitHub 网络/账号 |
| **G-02** | 真实 agent 集成（A5） | **真实 Claude Code / Codex / Gemini CLI 未实测；只有 Node 假 agent** | `Get-Command gemini,claude,codex,opencode` 为空；`tests/rewrite.rs` 29、`tests/auto_prompt.rs` 11、`tests/proof.rs` 13 与 Studio `auto-flow` / rewrite E2E 全用 Node 假 agent；`AUTO_REWRITE.md`、`RESULTS_SUMMARY.md` 多处 ⚠ | 无法证明 `--agent-cmd` 的 stdin / cwd / 退出语义对真实 CLI 有效；真实模型效果/成本无任何证据；核心差异仍只有「假 agent 闭环」 | **P0** | 用户提供真实 CLI 的绝对路径与非交互命令（Gemini CLI / 其他）→ 在临时 fixture 上实跑 `atlas rewrite --agent-cmd …`（必要时写 wrapper 适配 stdin→cwd 改文件）→ 记录 CLI 版本、命令、run.json、attempt 日志、结果/失败样本。**验收**：≥1 条可复现真实 agent run（成功或失败均入档）；不宣称通过率/成本 | **无真实 CLI / 凭据 / 网络；需用户提供命令** |

### 2.2 P1 —— 近期重要（13 条）

| ID | 领域 | 缺口 | 当前状态 / 事实证据 | 影响 | 优先级 | 建议下一步 + 验收标准 | 阻塞条件 |
|---|---|---|---|---|---|---|---|
| **G-03** | Change Proof / 信任 | **Change Proof 只是无密钥自校验，不是可信证明** | [CHANGE_PROOF.md](CHANGE_PROOF.md) §3.4/§7/§9：`proofHash` = sha256 自校验、任何人可重算；**无签名 / 公钥身份 / 证书 / 时间戳 / 透明日志**；`verify` 只读 proof 文件，不访问仓库、不核对 artifacts 对当前文件、不重跑 agent/命令/assess；快照仅摘要（无 patch/源码/完整 diff/prompt/agent log）；`commands` 来自当前 `assessment.executedChecks`（非逐 attempt 命令日志）；**无 Studio 面板 / PDF / PR 附件 / 外部验证器**（本次 grep `studio/` 无 proof 集成）。已有：`tests/proof.rs` 13、`atlas proof` / `verify` CLI（MVP） | `verified=true` 只表示「已记录的 5 个门控字段满足」，不证明来源、为真或仓库仍一致；核心「可信证明」在对外叙事中最易被误解为已签名 / 已重验 | **P1**（Top 3 候选） | 先定最小可信升级方案：① 独立离线 verifier 规范/工具（重算 hash + 对 artifacts 与仓库重新 hash 检测 drift）；② 发布者密钥签名与公钥身份（Ed25519 / Sigstore 等，含 key 管理）；③ 完整文件内容哈希 / diff 引用 + 逐 attempt 命令证据；④ proof UI / 导出 / PR 附件。**验收**：独立进程可复算并报 drift；无密钥者篡改被拒；`verified` 与证据完整分开；文档写明仍非正确性/安全证明 | 需设计决策（签名方案、key 管理、身份模型）；⚠ 目前无第三方验证者 |
| **G-04** | AI / C3 | **C3 外部 LLM 改写 prompt 未实现** | `src/auto_prompt.rs` 顶部注释：C3 intentionally NOT implemented；源码无 LLM / 网络调用；[AUTO_PROMPT.md](AUTO_PROMPT.md) §7；本机 PATH 无 `gemini/claude/codex/opencode`；C 草稿全为确定性模板（C1/C2/C4 已完成，C3 不在其中） | 计划中的 C3（should）未做；无 LLM 优化 prompt 的能力；也没有可依据的真实 CLI 验证；若仓促接入会触碰「LLM 永不参与 verdict」红线 | **P1** | 先写边界：**默认关、只本地、只改 prompt 草稿、显示 diff、人审、可回退、LLM 永不参与 verdict、不进 CI**；用户提供真实 CLI 后实现可选适配（调用失败不影响旧路径）；加单测。**验收**：默认零调用/零网络；未配置时行为完全不变；开启后只写 `.autoatlas/auto/prompts/` 草稿，仍须 `--write` / `--apply --expect-hash --yes`；README/AUTO_PROMPT 更新并有真实 CLI 证据 | 需要用户提供真实 CLI/凭据；需要先拍板默认边界与安全评审 |
| **G-05** | MCP / 接入 | **MCP 未在真实客户端验证** | `tests/mcp_tools.rs`（5 项）全部用 raw stdio 子进程 `atlas mcp --root`；[MCP_TOOLS.md](MCP_TOOLS.md) §7.1 明说**未在 Claude Code / Claude Desktop / Cursor / VS Code MCP 客户端**做握手、工具发现、渲染、超时 E2E；[TRUST_BENCHMARKS.md](TRUST_BENCHMARKS.md) ⚠ | 真实客户端的 framing、大响应、超时、工具 schema、错误显示兼容性未知；外部 agent / harness 采用路径未证 | **P1** | 在 ≥2 个真实 MCP 客户端配置 `atlas mcp --root`；执行 initialize / `tools/list` 与核心只读/受控工具（`atlas_run_gate`、`atlas_get_quality_passport`、`atlas_list_rewrite_runs` 等）；记录客户端/版本/输出/失败并修 schema。**验收**：≥2 个真实客户端可见 10 工具并成功调用 ≥3 个；错误可控；文档贴证据 | 需安装/登录真实客户端（Claude / Cursor 等，可能需用户账号）；无 auth，仅在可信本机 |
| **G-06** | MCP 工具面 | **evidence / proof / auto-prompt 未暴露为 MCP 工具；缺分页/进度** | `src/mcp.rs` / [MCP_TOOLS.md](MCP_TOOLS.md) §2 的工具总表：10 个 = `atlas_get_project_map`、`atlas_get_dependency_graph`、`atlas_get_quality_passport`、`atlas_run_gate`、`atlas_generate_task_prompt`、`atlas_generate_fix_prompt`、`atlas_compile_structure`、`atlas_get_structure_policy`、`atlas_list_plans`、`atlas_list_rewrite_runs`；**无 `atlas evidence` / `atlas proof` / `atlas auto-prompt`**（**没有执行任意 agent 的工具是设计，不是缺口**）；无分页 / 流式 / 进度；`compile_structure` 响应可能达数万字符；一个损坏 `run.json` 使整个列表 tool error（fail-closed，§7.7） | 外部 agent 不能经 MCP 消费证据 / Change Proof / 只读草稿预览；工具响应过大可能撞客户端限额；列表/长任务体验受限 | **P1** | 按需新增只读工具（如 `atlas_get_evidence`、`atlas_get_change_proof`、只读 `atlas_preview_auto_prompt`），补 cursor / limit / total / 截断说明；`compile_structure` 可加摘要模式。**验收**：新工具 raw stdio 测试 + 真实客户端调用；无副作用；schema / 文档同步；不新增执行 agent 工具 | 排在 G-05 之后；需排期与客户端可用 |
| **G-07** | 安全 / 本地服务 | **Studio 本地 HTTP 无 token / 角色 / 多租户** | 现状只靠 loopback + Host/Origin/JSON/4MB + 每连接线程（Phase 0 验收）；无 token、无登录、无角色/权限分级、无审计身份；[RESULTS_SUMMARY.md](RESULTS_SUMMARY.md) §5、[studio/README.md](../studio/README.md) 安全段；单用户 preview | 本机其它进程 / 回环页面 / 同机其他用户可调用 API（写文件、review、auto 草稿/apply/运行）；不能直接对外或团队使用；不满足企业权限 | **P1** | 设计本地认证（每进程随机 token / 会话凭证 / OS 用户级）；收窄 `remote.urls`、CSP；文档明确禁止暴露公网；若要团队/多租户再单独设计账号/RBAC。**验收**：无 token 的写请求被拒（401/403）；跨源仍拒；默认单用户无感；有安全测试与说明 | 需决策（本地认证 UX、密钥存储）；无企业身份体系；本轮不承诺多租户 |
| **G-08** | 安全 / 信任边界 | **审批/人审无身份与签名；Trust Guard 是事后检测非 OS sandbox；stale 盲区；批准可重放** | [AUTO_PROMPT.md](AUTO_PROMPT.md) §7：批准机制不验证操作者身份（无签名/登录）；批准不是一次性 nonce（同 id/hash/evidence 可重复运行）；**stale 只比 evidence artifacts**（源文件改了未重新 audit 不检测）；TOCTOU / 无文件锁；[RESULTS_SUMMARY.md](RESULTS_SUMMARY.md) §5：Trust Guard = 事后检测 + 重验 + 回滚，**不是 OS sandbox**；auto-rewrite 永远隔离、不自动合并/commit；[review.rs](../src/review.rs) 只记录不改 verdict | 无法证明谁批准；agent 以用户权限运行、可触达工作区外；旧 evidence 可能被误用；同一批准可多次开 run（每次新 run） | **P1** | 审批记录加入身份/时间/会话签名（或明确仅单用户本地）；stale 增强为 source hash / mtime 或强制 reassess；可选一次性 nonce；审批/人审审计日志（谁何时批了啥）；评估容器/低权账号；持续声明非 sandbox。**验收**：审批带可验证身份（或明确范围）；源改动使批准/草稿过期；重复批准可识别；安全评审 | 先要身份/密钥模型（依赖 G-03）；无强 sandbox 计划；本地单用户 preview 阶段 |
| **G-09** | UX / 运行可观测性 | **改写同步长 POST：无进度流、无取消/超时；reload 丢 UI 结果；无全局 run 工具栏** | [studio/README.md](../studio/README.md) §7：POST 同步阻塞数分钟；无 SSE / 进度 / 取消 / AbortController；关闭或刷新**不会停止服务端运行**，只丢等待与结果；C 面板路径「服务端是否继续」未测；同一服务端同一时刻只允许一个 Studio rewrite（409）；C 结果面板无运行历史列表 / 重跑按钮（另有 `GET /api/runs` run 选择器用于对比）；无逐 attempt 实时输出；无全局 run 工具栏/导航 | 用户不知道是否卡死；刷新后丢结果、重试可能吃 409；长任务体验差；结果只能靠看 run 目录或现有 run 选择器 | **P1** | 后端加 run 状态/事件（SSE 或轮询 `GET /api/runs` 详情）+ 进度 / attempt 状态 + 协作式 cancel；前端超时/恢复、完成后刷新；全局运行入口/状态栏；保留兼容同步 API。**验收**：长任务可见进度与当前 attempt；cancel 生效且 `run.json` 状态正确；reload 可恢复运行卡片；新增 E2E | 需要后端 run 状态机/取消设计；与 task-45 的 studio 改动协调 |
| **G-10** | UX / C 面板 | **C 面板信息密度 / 状态恢复 / 控件边界；task-45「渐进 3 步」进行中、未验收** | [RESULTS_SUMMARY.md](RESULTS_SUMMARY.md) §6：C 面板约 1.5–1.9k px 长（1280×800 需滚动）；真实 E2E 只跑成功路径，400/500/hash mismatch/409/网络/exit 1/stale/race 主要靠 stub；**整页 reload 不恢复 saved / applied / 结果 / 批准**（须重新保存→apply→批准）；同 id 覆盖旧草稿/active，无版本历史；`timeoutSecs` / `maxTotalSeconds` / `maxChangedFiles` / `noBaseline` / `allowOutOfScope` / `runId` 不可在 UI 设；结果只列前 40 changedFiles、summary 纯文本、不显示 outputTail / attempts 明细、无打开 run 目录/复制 summary；无最近运行 / 重跑。task-45 本轮 in_progress | 首屏噪声大、流程长；刷新/重开需重来；真实错误路径 UX 未证；能力边界易被误解为缺失 | **P1** | 完成 task-45（3 步 CTA、首屏摘要、details 折叠）并验收其 selectors/新旧 E2E；补 reload 恢复（后端只读重建状态或明确提示）；补真实 400/409/stale E2E；表单边界说明/可设项；结果展开 attempts/outputTail。**验收**：新向导真实成功 + 错误路径；reload 状态一致；不削弱默认只读 / 显式批准 | **task-45 尚在 in_progress（未验收）**；部分需后端 API |
| **G-11** | 前端工程 / B5 | **B5 未做：`studio/app.js` 单文件约 372–384 KB** | `studio/app.js` 当前工作树 383,680 B（交付基线约 372,087 B）；`studio/` 仅 index.html / app.js / style.css / demo-state.js；证据链、人审、run 对比、C 面板、Auto Rewrite、桌面逻辑都在同一文件；[RESULTS_SUMMARY.md](RESULTS_SUMMARY.md) §6 B5；[ARCHITECTURE.md](ARCHITECTURE.md) §4 目标未落地 | 维护、评审、回归范围大；并行改动冲突风险高；新贡献者难以上手 | **P1** | 按边界抽离（如 `studio/evidence.js`、`review.js`、`auto.js`、`desktop.js` 等命名空间/模块），不改行为；`node --check` + 既有 E2E 回归；补模块级回归；更新 README。**验收**：app.js 体积/行数明显下降；既有 E2E 全绿；无新构建依赖（或明确引入） | 需避开 task-45 当前改动；E2E 脚本在 %TEMP%，先入库（G-18） |
| **G-12** | 安装 / 平台 / 分发 | **仅 Windows x64 preview：未签名、无 MSI/NSIS/卸载器/自动更新/单实例/arm64；无 macOS/Linux 发布** | [INSTALL.md](INSTALL.md) §11：Windows x64 preview；未签名（SmartScreen 可能拦截）；无自动更新 / MSI / NSIS / 系统级安装 / 单实例 / 卸载程序；仅 Win PS 5.1 实测；[DESKTOP_RELEASE.md](DESKTOP_RELEASE.md)：release exe 已构建/运行（22:23），但 `bundle.active=false`、无安装包、无单实例；第一次启动约 30s 后进程消失原因未查明；任务 `-Lite`（task-46）、自动更新 `scripts/update.ps1`（task-48）与 `--open` 本轮 in_progress 未验收；PATH 默认追加分支未在真实用户环境实跑（仅 `-NoPath` / 代码审阅）；raw→在线单条未因网络抖动连续跑通（分别成功）；online installer 依赖同一 release 的 `SHA256SUMS`（无独立信任根） | 只能 Windows x64 手动安装；SmartScreen 拦截；不能自动升级/单实例管理；非 Windows 用户不可用；安装信任链单一 | **P1** | 先完成并验收 `-Lite` / `--open`；再做 Windows release 打包（MSI/NSIS 或明确仅 zip）+ 卸载说明、单实例、代码签名（Authenticode）+ 自动更新（可后置）；评估 macOS/Linux（源码可构建但未测发布）；真实用户 PATH 分支试跑。**验收**：干净 Windows 机安装/升级/卸载/残留；有/无签名声明；单实例双开验证；`-Lite` 只装 CLI+Web、无 WebView2、体积/路径通过；真实 PATH 场景通过 | 签名证书/费用/账号；Tauri NSIS/WiX 工具链下载未验证；无 mac/Linux 环境；**task-25/46/48 尚在 in_progress** |
| **G-13** | 发布工程 | **发布手工化：上传 / 资产同步靠人工；附件可能滞后；同源信任根** | [RESULTS_SUMMARY.md](RESULTS_SUMMARY.md) §4/§6、[INSTALL.md](INSTALL.md) §11：Release 附件可能滞后于分发仓库（曾出现在旧 226/267-test 包）；5 个附件手工更新；**没有 release CI 自动发布**；online installer 信任同一 release 的 `SHA256SUMS.txt`（账号/发布被攻破则无独立信任根）；releases README / manifest 手工同步；已有 `scripts/verify-release.ps1` 本地校验 | 用户可能拿到旧包/不一致资产；发布易遗漏；供应链信任集中在单一 GitHub 账号/发布 | **P1** | 用 GitHub Actions tag → build → test →（签名）→ 上传 → 自动生成 `SHA256SUMS.txt` / `manifest.json` / notes；把 `verify-release.ps1` 放进发布流水线；评估发布证明 / 独立校验渠道；版本号单一来源。**验收**：tag 触发自动 release；资产与 manifest 自动一致；从 release 安装校验通过；重跑幂等 | 依赖 G-01 的 workflow scope；发布仓库权限/token；需定签名方案 |
| **G-14** | 结构操作 / Studio | **moveFile / renameModule / extractModule 仍只生成任务与 Prompt，不能自动执行** | [README.md](../README.md)「当前未实现 / 诚实边界」：**`forbidEdge` / `allowEdge` / `lockContract` 已落 `.autoatlas/structure-policy.yaml` 并在 `assess/gate` 生效**（此前「只 warning」已过时，见 §5 核对）；但 `moveFile / renameModule / extractModule` 仍只生成任务与 Prompt；[STRUCTURE_POLICY.md](STRUCTURE_POLICY.md)；Studio 的 `POST /api/rewrite` 可跑外部 agent，但不保证真的完成迁移 | 结构重做中「重命名 / 搬家 / 提取」依赖外部 agent 执行；无确定性 codemod；「拖一拖即重构」仍未闭环 | **P1** | 决定路线：做确定性 codemod（move/rename/extract + import 重写 + 测试映射），或明确宣告只走 rewrite 并在 UI 强提示「仅计划」；至少给这些 op 生成可验证 scope/preflight。**验收**：一个 move/rename/extract 配方真实执行后 import / 测试 / gate 全绿；或产品明确不做并调整文案/预期 | 需要 AST/codemod 能力（当前 regex/tokenizer 无符号级）；范围与排期待定 |
| **G-15** | 分析深度 | **仍是 import 级轻量静态：非 tree-sitter/LSP；无类型/符号/调用/SAST/SCA/CVE/许可证/包存在性/运行时拓扑；secret 仅模式；无 coverage/mutation** | [RESULTS_SUMMARY.md](RESULTS_SUMMARY.md) §2/§6、[README.md](../README.md) L446-456：7 语言 regex/tokenizer + `mask.rs` 置信度；TS 仅支持 `baseUrl` + 单 `*` `paths`，**不解析 `extends` / project references / package exports，多 `*` 跳过**（`tests/tsconfig_alias.rs` 7）；无 Ruby/PHP/Swift；`exports` / 复杂度 / package graph 未实现；secret 仅模式；coverage/mutation/内建 SAST 未实现 | 复杂真实仓库误报/漏报不可知；动态 import / 宏 / 反射可能漏；不能提供类型安全 / 供应链 / 安全证明；结构操作与影响分析缺底座 | **P1** | 分阶段：① 补 TS/JS 语义（extends/refs/exports/多 `*`）；② tree-sitter/LSP 试点；③ 复用外部 SAST / SCA / 许可证工具（经 commands/SARIF，不重造）；④ 真实仓库样本测误报/漏报。**验收**：每项有 golden fixtures + 真实仓库前后数据；公开误报/漏报报告；不夸大覆盖 | 工作量大；外部工具许可；真实仓库样本获取 |

### 2.3 P2 —— 中期（10 条）

| ID | 领域 | 缺口 | 当前状态 / 事实证据 | 影响 | 优先级 | 建议下一步 + 验收标准 | 阻塞条件 |
|---|---|---|---|---|---|---|---|
| **G-16** | 安全 / 供应链 | **无依赖漏洞 / 许可证扫描、无 SBOM、无第三方安全审计** | 本次检查：根目录无 `deny.toml` / `cargo-audit` 配置；无 SBOM 生成；[RESULTS_SUMMARY.md](RESULTS_SUMMARY.md) §6、[TRUST_BENCHMARKS.md](TRUST_BENCHMARKS.md) §3 明说**未做第三方安全审计**；无 `cargo audit` 记录；许可证已改 Apache-2.0（LICENSE/Cargo.toml） | 供应链 / 许可风险未量化；企业采用缺证据；签名/合规前提缺 | **P2** | `cargo audit` / `cargo deny` 纳入 CI；生成依赖许可清单 / third-party notices；SBOM（如 cargo-cyclonedx）随 release；预算允许时做外部安全评审。**验收**：CI 中 audit/deny 通过且告警有处理；release 附 SBOM；第三方报告或明示未做 | 预算 / 外部审计；依赖 G-01 workflow |
| **G-17** | 架构 / A4 | **`src/core/`（audit_service / rewrite_service）未拆；无 workspace crates** | `Test-Path src/core` = False；[ARCHITECTURE.md](ARCHITECTURE.md) §4 目标 core 抽象未落地；CLI / Studio / MCP 仍直接调用 assess / evidence / auto_prompt 等；plan §0 明确「先不拆 workspace crates」 | 调用边界靠约定，可能复制判定逻辑/漂移；新入口接入成本高；模块单测/依赖耦合难 | **P2** | 按 plan §3.1 先收口 service 边界（audit/evidence/rewrite 等）；CLI / Studio / MCP 改调 core；保持旧 CLI 兼容；不拆 workspace crates。**验收**：至少一个调用方切到 core（如 evidence/audit 单一入口）；入口一致性测试；ARCHITECTURE 更新；无循环依赖 | 改动面大、非主线；需排期 |
| **G-18** | 测试 / 工程 | **无覆盖率门槛 / 变异 / 性能基准 / fuzz；E2E 脚本不在仓库（%TEMP% 一次性）** | `tests/` 24 文件、281 tests 本地通过；[RESULTS_SUMMARY.md](RESULTS_SUMMARY.md) §3.3 明说 Studio E2E 是 `%TEMP%/autoatlas-studio-tools` 的本地一次性 CDP 驱动，**不在仓库、无 cargo 一键重跑**；本次检查无 `benches/`、`fuzz/`、coverage 目录；无托管 CI 门禁（G-01） | 回归难复现/交接；质量门槛只看测试数；性能 / 稳定性无量化；真实浏览器路径不可重复 | **P2** | 把关键 E2E 脚本 / fixtures 收入仓库并给一键命令；加 coverage 报告（先观察不硬卡）、至少 1 个基准（analyze / rewrite）、fuzz / 属性测试（parser、path、sandbox 优先）；nightly 变异可选。**验收**：新 checkout 可一键跑核心 E2E；coverage / 基准数字入档并跟踪；有阈值 | 时间 / 工具链（llvm-cov、cargo-fuzz）；E2E 脚本需清理/去敏 |
| **G-19** | 质量语义 | **strict 仍 opt-in；dimensions 仍是旧 `checked/partial/not_run`；只有 required commands 计入 evidence** | [README.md](../README.md) L451：`verification.strict: true` 时 required 未测/未配置 → UNKNOWN，**默认 `strict:false` 仍是旧行为**；仅 `commands` 的 required 条目计入 evidence（`true` 命令也能满足，见 TRUST_BENCHMARKS）；dimensions 五态未做；coverage/mutation/内建 SAST 未实现 | 默认配置仍可能「未测当通过」的旧语义；质量维度展示旧模型；evidence 覆盖依赖命令存在而非质量 | **P2** | 新项目推荐默认 strict（或 UI 明示 strict 开关）；dimensions 五态模型与 UI 展示；required 覆盖扩展到 SARIF/运行时证据；保留旧兼容开关。**验收**：strict 真值表扩展测试；默认策略文档明确；UI 展示 gaps/unknowns；旧行为兼容说明 | 需产品决策（兼容 vs 默认收紧）；不在本 4 周关键路径 |
| **G-20** | 编辑器 / 文件 | **文件编辑仍限已存在 UTF-8 ≤2MB；无 watcher；冲突只在保存时发现；无 diff/三方合并；保存后不自动重评、plan 不过期** | [studio/README.md](../studio/README.md) §7：只能编辑仓库内已存在 UTF-8 文本；单文件 / 单次 ≤2MB；不能新建/删除/重命名磁盘文件；无 watcher → 外部修改只有编辑后保存才 409；无 diff / 三方合并；保存/恢复后不自动 re-analyze，手改代码也不会让 plan/prompt 自动过期；无自动保存；history 最多 20 份备份；旧 stub/无 hash 环境无冲突保护。**已有**：hash 校验、409 三分支、写前备份、history/restore、查找替换（find-flow 60/60） | 轻量编辑日常够用但非 IDE；并发协作 / 大文件 / 新文件流程缺；plan 可能对不上手改后的代码 | **P2** | source-change / plan-stale 后端检查；watcher 或 focus 时 hash 提醒；允许新建 / 重命名 / 删除（带确认）；可选合并视图；上限配置化。**验收**：E2E 外部改动可被发现；保存后 plan 过期；测试覆盖 | 工作量大；单用户本地优先、非主线 |
| **G-21** | UX / 可访问性 / 本地化 | **仅 Chromium 实测；无 Firefox/Safari/真实屏幕阅读器/窄屏/触屏/IME 实测；中文单语；无新手 onboarding；偏好未完全持久化** | [studio/README.md](../studio/README.md)：只在 Chromium Edge（headless）实测；未测 Firefox / Safari / 真实屏幕阅读器 / 触屏 / IME / 缩放；未做高对比 / 完整 ARIA 审计；操作指南 / 快捷键帮助已有（不是缺口）；界面中文单语（English Edition 文档 task-49/50 本轮 in_progress，未验收）；无首次使用 tour；浮窗位置仅当前页面会话；偏好仅部分 localStorage；C 面板长（task-45 处理中） | 可访问性 / 国际化 / 新用户上手未保证；非 Chromium 用户未知 | **P2** | 选 1 个非 Chromium 浏览器做核心回归；a11y 走查（真实屏幕阅读器、键盘-only、对比度）；i18n 框架 / 英文摘要（可后置）；首次使用引导；偏好持久化。**验收**：浏览器矩阵报告；a11y 问题清单关闭；中英 README 说明 | 时间 / 人力；需真机 / 辅助技术测试者 |
| **G-22** | 增长 / 社区 | **发布贴未发；90 天社区指标未测量/未达成；无反馈 / issue triage / telemetry** | [docs/launch/LAUNCH_PLAN.md](launch/LAUNCH_PLAN.md)：B 站动态未发（工具拒绝）；Show HN / Reddit / Lobsters / V2EX / 掘金 / 知乎 / 公众号 / X 均**未实际提交**（帖稿已备：POST_EN / POST_ZH / SHORT_POSTS）；无 `docs/launch/METRICS.md`；plan §5 目标 **50+ stars / 5+ 外部 issue / 1 个外部贡献或 PR**；未做 telemetry / issue 模板 / triage 流程 | 外部用户证据与反馈闭环缺位；无法按真实仓库修误报/漏报；增长目标不可评估；纯本地自测容易高估 | **P2** | 按已备稿在授权渠道发布（B 站先按可用性重试 / 用户发 X）；建立 `METRICS.md` 记录真实 star / issue / PR / 周；加 issue 模板与 triage；邀 5–10 位目标用户访谈（只记真实）。**验收**：≥1 渠道实际发布（链接入档）；METRICS 有首次数据；≥1 条真实外部反馈 / issue | 用户账号 / 授权；B 站写操作受限；社区规则 |
| **G-23** | 版本 / 稳定性 | **仍为 v0.3.0-preview；未定 1.0；无 SLO / 长时稳定验证；desktop 首次启动曾 30s 后消失原因未明** | Cargo.toml / `atlas --version` = 0.3.0；release tag `v0.3.0-preview`；[RESULTS_SUMMARY.md](RESULTS_SUMMARY.md) §4；[DESKTOP_RELEASE.md](DESKTOP_RELEASE.md) §2 遗留：第一次启动约 30s 后进程消失、无 WER 记录、原因未查明；第二次稳定 33s 后主动关闭；无 SLO / 长驻 / 大仓稳定性数据 | 用户不知稳定性边界；不能承诺 SLA；preview 语义变化风险 | **P2** | 定 1.0 准入清单（P0/P1 关闭、CI、真实 agent、签名/验证器）；长时驻留 / 大仓测试；基本 SLO / 崩溃率监测（可选 opt-in）；版本与兼容政策。**验收**：1.0 判定会议 + 检查表；稳定性报告（≥24h 或明确限制）；变更日志 | 产品决定 1.0 标准；需更多外部使用 |
| **G-24** | 真实仓库 / 外部基准 | **无真实仓库误报/漏报数据、无客户案例、无第三方 benchmark** | [TRUST_BENCHMARKS.md](TRUST_BENCHMARKS.md) §3：不能推出任意真实仓库零误报/零漏报；无第三方 benchmark / 客户案例；[RESULTS_SUMMARY.md](RESULTS_SUMMARY.md) §6；`examples/polyglot-demo` 是合成 demo | 7 语言能力与规则在真实项目上的价值未知；对外只能引用本地测试，不能宣称通用质量 | **P2** | 选 3–5 个真实开源仓库（TS / Python / Go 等）跑 audit；记录 findings、误报、漏报与配置；形成公开报告（含局限）；按类修规则。**验收**：样本报告可复现；每条误报/漏报有 issue / 修复；不夸大 | 需用户许可 / 时间；私有仓库不可公开 |
| **G-25** | 文档 / 口径 | **文档间口径局部滞后（本次核对发现）** | ① [RESULTS_SUMMARY.md](RESULTS_SUMMARY.md) 头写「main `70374d3` + C 提交」，当前 HEAD 已是 `d4f8f62`；② [README.md](../README.md) 仍写「桌面 release 未单独构建（debug 已实测）」，但 [DESKTOP_RELEASE.md](DESKTOP_RELEASE.md) 记录 release exe 已构建/运行（22:23，`desktop/target/release/autoatlas-desktop.exe` 本机 10:42 仍存在）；③ [AUTO_PROMPT.md](AUTO_PROMPT.md) §7 仍写「未做：Studio UI 按钮/面板」，而 Studio C 面板已交付（task-41 / RESULTS §2）；④ 281 / release 状态在多文档手工同步。**本轮 README/INSTALL 正在被 install-ux 改写（`-Lite`/`--open`），写作时仍在变** | 新读者 / 贡献者可能被旧口径误导；测试数字与发布状态多源手工维护 | **P2** | 以 `TRUST_BENCHMARKS.md` 为测试数字唯一来源；在 CI/发布脚本中校验数字与 HEAD 标签；修正上述三处；本轮文档由 lead 收口时统一（本文不改它们）。**验收**：grep 无上述旧表述；发布检查表执行；数字由脚本或 CI 校验 | lead 收口时更新；本轮多条文档并行编辑中 |

### 2.4 P3 —— 方向（外部建议，6 条；**不是当前承诺**）

> [advice.md](../advice.md) 是用户放入的**外部评估报告**（`git status` 显示为 `?? advice.md`，尚未跟踪），**不是产品输入或用户确认的路线**。该报告把方向分为「最高：Proof-Carrying Changes、Blast Radius Prediction；高：Independent Agent Judge、Architecture Constitution；中：Agent Accountability；长期：Continuous Architecture Simulation」，并提出 90 天路线（先 Change Proof → 影响分析 → 独立验证）。下面各行仅作**方向候选**登记，当前未排期、未实现；完整 Change Proof 与 G-03 同题（已并入 G-03，advice 将其列为最高优先）。

| ID | 领域 | 缺口 / 方向 | 当前状态 / 事实证据 | 影响（若要做） | 优先级 | 建议下一步 + 验收标准 | 阻塞条件 |
|---|---|---|---|---|---|---|---|
| **G-26** | 方向：影响分析（advice） | **Blast Radius Prediction / 修改影响预测未做** | 当前只有 import 级依赖图与 evidence；无符号级影响分析 / 修改前影响预测 / 测试影响映射；advice 列「最高」优先级（价值最高、难度很高）；**非 plan v3 承诺** | 用户改前不知道会波及哪些文件 / 测试 / API；这是外部报告认为最有价值的方向之一 | **P3** | 先做符号级依赖 + 测试映射，再在 Studio 展示影响半径 / 风险；验收：示例仓库影响集对照人工审查；不夸大召回 | 依赖分析深度（G-15）；需用户决定是否立项 |
| **G-27** | 方向：独立验证（advice） | **Independent Agent Judge / 多 agent 独立验证未做** | 当前只有单 agent-agnostic 路径 + 确定性 gate；无多 agent 交叉审查 / 独立评审环节；advice 列「高」；非当前承诺 | 单一 agent 可能自证；多 agent 交叉验证可提升可信度，但成本/复杂度高 | **P3** | 可选第二 agent 只读 review + 结果对照/审计（不替代 gate）；验收：同一 bug 两 agent 的证据对比 demo | 依赖真实 agent（G-02）与成本；产品决策 |
| **G-28** | 方向：架构治理（advice） | **Architecture Constitution 深化未做** | 已有 structure-policy（forbid / allow / lock）与边界规则，并在 `assess/gate` 生效（不是缺口）；但无完整「可执行宪法」：缺 ADR / 策略版本演进 / 跨层规则 / 规则解释 / 合规审计；advice 列「高」 | 架构规则可执行性只覆盖一部分；难以形成组织级治理资产 | **P3** | 扩规则 DSL / 版本 / 变更审批 + 规则解释；验收：规则从 policy 到 gate 的可追溯矩阵与解释输出 | 产品范围 / 复杂度；不是当前主线 |
| **G-29** | 方向：责任追踪（advice） | **Agent Accountability（身份 / 责任链）未做** | `run.json` 记录 agentCmd、attempts、时间与结果，但无 agent 身份、审批人身份、签名责任链；advice 列「中」；非当前承诺 | 无法对外证明「谁（人或 agent）在何时批准/修改了什么」；与企业审计需求相关 | **P3** | run / proof 绑定 agent 身份、版本、审批人签名；验收：外部可追溯谁批准、哪个 agent、哪次 run | 依赖 G-03 签名 / G-08 身份 |
| **G-30** | 方向：持续架构模拟（advice） | **Continuous Architecture Simulation 未做** | 当前仅点时刻评估（audit / evidence）；无持续模拟 / 架构趋势；advice 列「长期」 | 无法看架构指标随 commit 的长期演化；属远期愿景 | **P3** | 架构指标随 commit 趋势 + 仿真；验收：demo 仓库趋势报告 | 长期、缺数据与投入 |
| **G-31** | 文档治理 / advice 并入 | **`advice.md` 是未跟踪的外部报告；其「完整 Change Proof（签名/外部验证器）」建议与 G-03 同题** | `git status`：`?? advice.md`；文件 85 KB 外部评估报告（含 6 个创新方向与 90 天路线）；[plan.md](../plan.md) 未引用它；非用户确认路线。advice 把 Proof-Carrying Changes 列为**最高**；完整 Change Proof 的缺口/下一步见 **G-03** | 外部建议与已确认计划混用会造成「承诺错觉」；报告散落也不利于后续检索 | **P3** | 把报告归档/索引并标注「外部评估、非承诺」；对外只引用已确认的 plan；完整 Change Proof 走 G-03。**验收**：文档出处清楚；不把 advice 当验收依据；G-03 修订引用其来源 | 无（治理项）；需 lead / 用户决定是否采纳建议 |

---

## 3. 建议的下一批 Top 3（非承诺；按投入产出与依赖排序）

| 顺位 | 做什么 | 对应 | 依赖 / 工作量（估算） | 为什么是它 | 怎么算完成 |
|---:|---|---|---|---|---|
| **①** | **拿 workflow scope → 推 CI → 跑一次真实 hosted run（A2）** | G-01 | 用户 `gh auth refresh -h github.com -s workflow`；lead 推送 + 触发 + 失败修复。工作量最小（数小时级，不含用户授权等待） | 最快、最便宜的外部可信证据；Phase A 硬性退出项；后续 PR 门禁、发布自动化（G-13）都靠它 | hosted run 绿、`cargo test` ≥281、run URL 写入 [CI_AND_IDE.md](CI_AND_IDE.md) / [TRUST_BENCHMARKS.md](TRUST_BENCHMARKS.md) |
| **②** | **用 1 个真实外部 agent CLI 做 auto-rewrite / rewrite 的 E2E（A5）** | G-02 | 用户提供 Gemini CLI（或 Claude Code / Codex）路径、命令、凭据；必要 wrapper；约 0.5–1 天 + 调试 | 只有它能把「agent-agnostic 修复闭环」从 fake agent 变成真实证据；也决定 C3 是否有真实 CLI | 记录 CLI 版本 / 命令 / run.json / attempts / 结果（成功或失败）；入档；不夸大 / 不编造 |
| **③** | **Change Proof 最小可信升级：独立离线 verifier 规范 + 签名/公钥身份（或先 proof 导出 / UI 入口）** | G-03 | 设计 + 实现 + 测试：先定 key / 身份模型；预计数天到 1–2 周（建议先做可验证的最小切片） | 把 tamper-evident 推向 tamper-proof；否则「trust layer / Change Proof」的叙事超过实现；与 G-08/G-29 同向 | 独立进程/第三方可复算并检测 drift；无密钥者改 proof 被拒；文档更新；UI/导出可查看 |

**紧随其后**（同属 P1，但排在 Top 3 之后）：MCP 真客户端冒烟（G-05）、C 面板运行可观测性 / 取消（G-09）并验收 task-45、B5 拆 `app.js`（G-11）、完成 `-Lite` / `--open` 与安装验收（G-12）、C3 安全边界拍板（G-04，等真实 CLI）。

---

## 4. 已完成、不是空缺（对照；避免把已交付写成缺口）

> 以下都有代码/测试/文档依据（本清单不再当缺口）；细节与数字见 [RESULTS_SUMMARY.md](RESULTS_SUMMARY.md)、[TRUST_BENCHMARKS.md](TRUST_BENCHMARKS.md)。**本轮进行中的 `--open` / task-45 / task-46 / task-25 / task-48 / task-49 / task-50 不在「已完成」之列**，由 lead 收口后更新。

- **测试与发布**：`cargo test` **281 passed / 0 failed**（本地，27 个 result 行；lib 46 + 24 个集成文件；本轮之前 37→51→281 逐步增加）；`cargo build --release` 本机通过；release **v0.3.0-preview** 已刷新到 281-test / `636a704`（C Studio UI + Change Proof MVP；两个 zip、SHA256SUMS、manifest、notes 共 5 附件，按 [RESULTS_SUMMARY.md](RESULTS_SUMMARY.md) §4；以 GitHub Release / manifest 为准）。
- **分析与门禁**：7 语言 import + 置信度（`mask.rs`、Medium/Low、`gates.unresolvedImportConfidence`）；`atlas audit` / `gate` / `badge`；`strict` + verification coverage（`tests/gate_truth.rs` 10）；外部命令 gates、SARIF、baseline；structure-policy（forbid / allow / lock，**已落盘并在 assess/gate 生效**，`tests/policy.rs` 15）；`tests/import_confidence.rs` 17、`tests/tsconfig_alias.rs` 7（baseUrl + 单 `*` paths）。
- **证据链 / 画布**：A3 `atlas evidence`（`src/evidence.rs`，`tests/evidence.rs` 14）；B1–B4 的 `/api/evidence`、`/api/runs`、`/api/review`、模块审计徽标、可折叠证据链、真实 before/after、人审四态（`.autoatlas/reviews.json`，只记录不改 verdict；`tests/review.rs` 3、`tests/studio_evidence.rs` 6、`tests/studio.rs` 5）；旧回归可查 [studio/README.md](../studio/README.md)。
- **自动提示词 / 审批式改写**：C1/C2/C4 已交付——`atlas auto-prompt`（只读草稿 → `--write` → `--apply --expect-hash --yes`）、`atlas auto-rewrite --approve ID:HASH`（hash / evidence / active 三一致，永远隔离、有上限、默认不执行）；`tests/auto_prompt.rs` 11；**Studio C UI（task-41）已交付**（只读预览 → 保存 → apply → 显式批准 → 运行；`auto-flow` 22/22 等）；**不存在「Studio 没有执行入口」的缺口**（`POST /api/rewrite` 与 C 面板已存在；剩余是 G-09/G-10 的可观测性/恢复）。
- **自动改写 / Trust Guard**：`tests/rewrite.rs` 29；隔离副本、`--in-place` 快照 + 失败/违规回滚、重试、墙钟 / 改动文件预算、quality / baseline / structure-policy 防篡改 + SCOPE 强制、原始 SARIF 快照（见 [AUTO_REWRITE.md](AUTO_REWRITE.md)、TRUST §2）；**没有真实 agent E2E 仍是 G-02**。
- **Change Proof MVP**：`atlas proof` / `atlas proof verify`（`tests/proof.rs` 13；自校验 hash、篡改检测）；**它是 MVP，不代表已签名/已重验**——成熟度缺口是 G-03。
- **文件保存可靠性**：`tests/file_safety.rs` 7 —— GET 带 hash、stale → 409（currentHash/currentContent）、写前备份、history / restore、每文件 20 备份；**此前的 last-write-wins 已缓解**，不是当前缺口；剩余限制见 G-20。查找替换 find-flow 60/60、文件流 97/97 等（studio 文档）。
- **计划版本化 / 入口一致性**：`tests/plan_version.rs` 5（planHash / baseCommit / 归档 / index）；`tests/entry_consistency.rs` 10（`--run-commands` / `--sarif` 已接 CLI assess/gate/fix-prompt、MCP 三工具、Studio state/rewrite API、rewrite CLI；**不要再写成未接入**；Studio UI 仅 rewrite dialog 的 runCommands 勾选，state 级无 UI 开关）。
- **MCP / Link**：MCP 10 工具（旧 6 + compile_structure / get_structure_policy / list_plans / list_rewrite_runs）经 raw stdio `tests/mcp_tools.rs` 5 项；`atlas link`（AGENTS.md / CLAUDE.md / Cursor 规则，`tests/link.rs` 19）。
- **桌面 / 安装**：Tauri 桌面壳、真实窗口 / 拖拽 / 文件编辑、菜单 / 边栏 / 浮窗已验收（docs/GAP 的 Phase 0）；desktop release exe 已构建并运行验证（[DESKTOP_RELEASE.md](DESKTOP_RELEASE.md)）；`scripts/install.ps1` 一键安装（SHA-256、staging/回滚、可选 PATH；离线 `-FromDirectory` 90 项、在线安装实测记录在 [INSTALL.md](INSTALL.md) §11）；**不是「没有安装脚本」**——缺的是签名 / 正式安装包 / 单实例 / 自动更新 / 多平台（G-12）。
- **许可 / 发布渠道**：Apache-2.0（LICENSE / Cargo.toml）；源码仓库 `APImonO/AutoAtlas`、分发 `APImonO/AutoAtlas-releases`、Release `v0.3.0-preview`（对外渠道发布状态是 G-22）。

---

## 5. 本次核对记录：发现的过时表述 / 已修正的事实

> 以下是本次读代码 / 文档 / `git` / `gh` 后，与任务说明或旧文档对照得到的结果；**写清单时已按最新事实处理，不把已做项当缺口**。

| 对照项 | 旧说法 / 可能的误解 | 本次核对到的事实 | 处理 |
|---|---|---|---|
| 结构策略 | 「`allowEdge` / `lockContract` 只 warning、不持久化、不参与 Gate」 | [README.md](../README.md)「当前未实现」：`forbidEdge` / `allowEdge` / `lockContract` **已落 `.autoatlas/structure-policy.yaml` 并在 assess/gate 生效**；`tests/policy.rs` 15 | **不当缺口**；仅保留 move/rename/extract 仍只生成任务（G-14） |
| Studio 执行入口 | 「Studio 无执行改写按钮」 | `POST /api/rewrite` 已存在（`src/studio.rs` 路由 L1111 附近）；`#btn-run-rewrite` / 构建菜单「执行改写」已交付（task-18；studio README §2.5）；C 面板 task-41 已交付 | **不当缺口**；改为 G-09 的同步/取消/进度、G-10 的面板/状态恢复 |
| 文件保存 | 「last-write-wins、无冲突检测」 | `tests/file_safety.rs` 7：GET hash、stale baseHash → 409 + currentContent、写前备份、history/restore；Studio E2E 33/33（TRUST §2） | **已缓解**；剩余只在保存时发现/无合并等 → G-20 |
| `--run-commands` / `--sarif` 接线 | 「未接入 MCP / Studio / fix-prompt」 | `tests/entry_consistency.rs` 10：已接 CLI assess/gate/fix-prompt、MCP 三工具、Studio state/rewrite API、rewrite CLI；Studio UI 仅 rewrite dialog 的 runCommands 勾选 | **不当缺口**；UI/入口细节写进 G-10 / G-19 |
| tsconfig 别名 | 「未解析」 | `tests/tsconfig_alias.rs` 7：已支持 `baseUrl` + 单 `*` `paths`；不解析 extends / project references / package exports，多 `*` 跳过 | 改为「已有基础、有限制」（G-15） |
| 桌面 release | 「桌面 release 未单独构建」 | [DESKTOP_RELEASE.md](DESKTOP_RELEASE.md) 记录 release exe 已构建并运行（22:23；本机 `desktop/target/release/autoatlas-desktop.exe` 10:42 仍存在）；README 该句是旧文案 | 改为 G-12（安装包/签名/单实例/多平台）；旧文案列 G-25 |
| 文档口径 | RESULTS 头 `main 70374d3 + C 提交`；AUTO_PROMPT §7「Studio UI 未做」 | 当前 HEAD `d4f8f62`；Studio C 面板已交付（task-41）；AUTO_PROMPT §7 未同步 | 记入 G-25（文档滞后）；不按旧文档判缺口 |
| GitHub 状态 | 「workflow 可能已推 / CI 已跑」 | `gh auth status` 当前 token scopes 仅 `gist, read:org, repo`；`.github/workflows/ci.yml` 被 `.git/info/exclude` 排除，`git ls-files .github` 为空 | G-01 保持 P0；**不要在没有 run URL 前写「CI 已跑」** |
| 真实 agent CLI | 「本机有 / 可用」 | `Get-Command gemini,claude,codex,opencode` 为空（本次 10:59 检查） | G-02 保持 P0；需要用户提供 |
| 结构边界 | 「`src/core` 已拆」 | `Test-Path src/core` = False；ARCHITECTURE §4 目标未落地；`plan` 说不拆 workspace crates | G-17；A4 文档已交付但 core 未落地 |
| 本轮改动状态 | 任务说明里提到「`--open` / task-45 / task-46 未提交」 | 本次 `git status` 看到 `M README.md`、`M scripts/install.ps1`、`M scripts/test-install.ps1`、`M src/main.rs`、`M src/studio.rs`、`M studio/app.js`、`M studio/style.css`、`?? advice.md`；task-25/45/46 团队状态仍 in_progress；`studio/app.js` 当前 383,680 B（基线 372,087 B） | 写作时视为**本轮进行中、未验收**；不算已完成，不写进「已完成」对照 |
| `advice.md` | 可能被当作产品路线 | `git status` 为 `?? advice.md`（未跟踪）；85 KB 外部评估报告；plan 未引用；用户未确认采纳 | 全部标「外部建议，非承诺」→ P3 / G-31 |

---

## 6. 本次怎么核对（方法、范围与未做）

- **读到的关键文档**（全文或相关章节）：[RESULTS_SUMMARY.md](RESULTS_SUMMARY.md)、[TRUST_BENCHMARKS.md](TRUST_BENCHMARKS.md)、[ARCHITECTURE.md](ARCHITECTURE.md)、[CHANGE_PROOF.md](CHANGE_PROOF.md)、[AUTO_PROMPT.md](AUTO_PROMPT.md)（尤其 §7）、[MCP_TOOLS.md](MCP_TOOLS.md)（§2/§6/§7）、[INSTALL.md](INSTALL.md)（§9/§11）、[DESKTOP_RELEASE.md](DESKTOP_RELEASE.md)、[plan.md](../plan.md)、[advice.md](../advice.md)（六个方向 / 90 天路线 / 优先级）、[README.md](../README.md)「当前未实现 / 诚实边界」、[studio/README.md](../studio/README.md) 的相关限制、[docs/launch/LAUNCH_PLAN.md](launch/LAUNCH_PLAN.md)。
- **本机核对命令（只读）**：`git status --short` / `git log --oneline -6` / `git ls-files .github` / `git check-ignore -v .github/workflows/ci.yml`；`gh auth status`（scopes）；`Get-Command gemini,claude,codex,opencode`；`Test-Path src/core`；`Test-Path benches/fuzz/coverage`；`docs/launch/METRICS.md` 是否存在；`Select-String` 核对 `src/mcp.rs` 10 个工具名、`src/studio.rs` 的 `/api/rewrite` 与 `/api/auto/*` 路由、`src/auto_prompt.rs` 的 C3 注释；文件大小（`studio/app.js`）。
- **没有做的事（如实声明）**：本次**没有重跑 `cargo test`、没有启动 Studio / 桌面 / 浏览器 E2E、没有访问 GitHub API 抓 run/Release、没有运行真实 agent、没有第三方安全测试**。**281 tests / 本地手测数字来自 lead 与 [RESULTS_SUMMARY.md](RESULTS_SUMMARY.md)、[TRUST_BENCHMARKS.md](TRUST_BENCHMARKS.md) 的实测记录**；测试文件里静态 `#[test]` 计数为 235（另有生成/参数化的用例，实际以 `cargo test` 的 281 为准，未被本次复跑独立证实）。
- **外部渠道 / 未测项**：B 站 / X / ShowHN / Reddit / V2EX 等发布状态来自 [LAUNCH_PLAN.md](launch/LAUNCH_PLAN.md) 与任务说明；没有独立抓取外部指标（stars / issues / PR）。这些是「未测 / 未做」，不等于功能不可用（G-22、G-24）。
- **本文件范围**：仅新增本清单；**未修改任何代码、README、其他 docs，未 commit**。本轮 `--open` / task-45 / task-46 / task-25 完成后的最终状态，由 lead 在收口时更新 [RESULTS_SUMMARY.md](RESULTS_SUMMARY.md) / 本清单或发布说明。
