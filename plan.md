# AutoAtlas 协作重规划（v3.0）：可信度证据链 + 真实修复闭环

> 版本：3.0 ｜ 日期：2026-12-31 ｜ 依据：用户与 lead 的两轮问答（`ask_user_question`）与当前仓库实况
> 取代：v2.0 的优先顺序与范围假设（v2.0 的“先修 CI → adapter 置信度 → 集成文档 → 桌面打包”已完成/调整，见 §2）
> 原则：**可靠性与信任 > 功能数量；未实测标 ⚠；不伪造证据、不伪造发布。**
>
> **执行进度（2026-12-31 深夜 / 2027-01-01 凌晨）**：A1（T1-1/T1-2、Apache-2.0、226 tests、release 刷新）已交付；A3 `atlas evidence`（`src/evidence.rs`、`tests/evidence.rs` 14、单测 5、`docs/EVIDENCE_CHAIN.md`）已交付；A4 `docs/ARCHITECTURE.md` 已写、core 抽象为后续增量；**B1/B2/B3/B4 已交付（含 UI）**：`GET /api/evidence[?run=]`、Studio 模块审计徽标 + 可折叠证据链检查器（E2E 36/36，截图 29/30）、rewrite 新 run 的 before/after EvidenceSnapshot（`attempts[].before/after`）、`atlas evidence --run` 的 `attempt_before_after` comparisons（旧 run 回退 attempt_sequence）、`GET /api/runs` run 列表 + Studio run 选择器 + 真实 before/after 对比展示（E2E runs-flow 17/17，截图 31）；**B4 人审**：`POST /api/review` + `.autoatlas/reviews.json` + evidence `review` 合并 + Studio 人审控件（approved/rejected/needs_work/unreviewed + note；只记录、不改 verdict；真实 E2E review-flow 28/28、run 探针 6/6、stub 18/18，截图 32）；**C1/C2/C4 CLI 已交付**：`atlas auto-prompt`（证据→确定性草稿，默认只读；`--write` 仅 `.autoatlas/auto/prompts/`；`--apply --expect-hash --yes` 人工确认后才写 active prompt；stale 拒绝）；`atlas auto-rewrite --approve ID:HASH`（draft hash + evidenceHash + active prompt hash 全一致才调用既有隔离 rewrite；always isolated、无 in-place/out-of-scope；max-attempts 1..5 默认2、总时长 ≤3600 默认900、改文件 ≤200 默认20；`--run-commands` 仅显式；失败/无批准 exit2 不启 agent；CI 不应调用）；全量 **281 tests**，新增 `tests/auto_prompt.rs` 11、`docs/AUTO_PROMPT.md`；**release 已刷新（2027-01-01 01:49）**：`v0.3.0-preview` 的 CLI/Studio zip 已重建并上传（当时 267 tests / 995dc91 + bundled `ui/` hotfix；SHA256SUMS/manifest/RELEASE_NOTES 共 5 附件）；随后已再刷新为 281-test / f05b15c（C Studio UI + proof；CLI zip 3,502,342 B / Studio 15,940,115 B；5 附件已更新），新增 `scripts/install.ps1`（离线 90 checks；在线实测）、`docs/INSTALL.md`、`docs/USAGE.md`、`docs/RESULTS_SUMMARY.md` 与结构图 `docs/assets/autoatlas-architecture.svg`；A2 CI 仍卡 **workflow scope 实际未生效**；A5 待用户提供 Gemini CLI 路径/命令。**已补（2027-01-01 上午）**：C Studio UI（`#auto-section`：只读草稿预览→显式保存→apply→勾选批准→auto-rewrite；真实 E2E auto-flow 22/22，截图 33/34）、Change Proof MVP（`atlas proof` 只读生成 + `atlas proof verify` 自校验 hash；tests/proof.rs 13；`docs/CHANGE_PROOF.md`；非签名）；全量 **281 tests**；**未做**：C3 外部 LLM 改写 prompt（无真实 CLI，无网络调用）；B5 app.js 抽离；release 已刷新到 281-test / f05b15c（CLI 3,502,342 B / Studio 15,940,115 B，5 附件）。

---
> **本轮收尾（2027-01-01 中午）**：交互/轻便发行/自动更新/双语全部落地——`atlas studio . --open`（Windows 已实测）、C 面板渐进 3 步向导（auto-flow 30/30，截图 35/36）、安装器 `-Lite`（轻量 CLI+Web Studio，约 3.5MB；152 checks）、可选 `-AutoUpdate` 每日自动更新（updater 133 / installer 218 checks；默认关闭、SHA256 校验复用 installer）、完整双语 Studio UI（zh/English，英文真实 E2E 25/25、UI CJK 残留 0，截图 37/38）、English Edition 文档（`README.en` + `docs/en/{INSTALL,USAGE,RESULTS_SUMMARY,ARCHITECTURE,CHANGE_PROOF,GAP_LIST,UPDATES}`）、[GAP_LIST.md](docs/GAP_LIST.md) 31 条。Rust tests 281；release 已重建（见 docs/RESULTS_SUMMARY）。**随后 GitHub-hosted CI 首次全绿**：run 53087828484，`ubuntu-latest`，commit db317dc，1m31s，280/280 Linux 适用 tests + release build + demo 合约 + artifact；3 次失败修复 3 个 Linux-only 测试问题。A2 已完成（ubuntu）；Windows/macOS hosted runner 仍未跑。

## 0. 我们共同确认的方向（决策记录）

| 维度 | 用户选择 |
|---|---|
| 首要目标 | **把可靠性和信任做到可托付** + **把技术做深（语义/agent 闭环）**；custom：把画布升级为**节点审计和代码可信度证据链**（前后对比、折叠、可选自动化提示词修改），完善 CI/CLI 分工、梳理项目结构 |
| 首要用户 | 开源维护者、使用 coding agent 的个人开发者、中小团队架构/平台工程师 |
| 第一楔子 | **Auto Rewrite 自动修复闭环**（用“证据链 + 有护栏的修复”讲差异化） |
| 成功信号 | **GitHub 社区**；3 个月量化：**50+ stars、5+ 外部 issue、1 个外部贡献/PR** |
| 画布形态 | **升级现有 Studio 架构画布**：模块节点显示审计状态；展开是可折叠证据链；节点有前后对比 |
| 节点粒度 | 分层：**模块/文件 → finding → 证据事件**；同时容纳 rewrite 尝试/任务、测试/命令/SARIF、人工审阅 |
| 前后对比 | 改动文件/diff、gate/findings 变化、依赖图/边界变化、agent 轮次/提示词迭代、人工审阅/可信度分级变化 |
| 自动提示词/rewrite | 要，但**默认关闭、人工确认、仅本地；CI 永不自动修**；可做证据草稿/模板生成 + 可选 LLM 改 prompt + 有审批的自动触发（具体护栏见 §3.4） |
| CI / CLI 分工 | **CI 只做确定性 audit/gate 验证**；本地 CLI/Studio 做诊断→prompt→rewrite→验证；CI 可选 `gate --run-commands` |
| 结构改造深度 | **中等**：新增 core 抽象层，CLI/Studio/MCP 逐步改为调用它；**先不拆 workspace crates** |
| 结构痛点 | 拆 crates/模块边界；CLI 子命令/参数太杂；证据模型/schema 不统一；Studio `app.js` 太大（280KB+） |
| CLI 兼容 | 用户允许自由重构/弃用旧命令；**lead 仍采用保守落地**：本周期不无故破坏旧命令；必要弃用先留 alias/一个版本 warning（见 §3.5） |
| 证据存储 / 自动化护栏 | 用户委托 lead 决定 → 见 §3.3 / §3.4 |
| 项目形态 | **开源核心 + 商业服务/托管/企业版**；商业是后手：**现在先不投入商业化**，先 GitHub 社区与可靠性 |
| 时间预算 | 长期持续，**5–10 小时/周**；本路线图按 4 周冲刺设计，超时可顺延但不跳验收 |
| 可用资源 | 可补 GitHub workflow scope（待实际生效）；可提供 **Gemini CLI**（路径/命令待用户提供，本机 PATH 暂未找到）；有 B 站 + X 渠道（B 站由 lead 到点试工具；X 用户自己发）；暂无预算项 |
| 冻结 | **Auto Scaffold / Auto Host / 团队版**；不冻结 Studio/桌面、Auto Rewrite、MCP、语言 adapter（但不在本 4 周关键路径上强推） |
| 许可证 | **Apache-2.0**（用户将 GPL 改为 Apache-2.0；源码、分发、zip/Release 同步） |

---

## 1. 定位与承诺

**一句话**：AutoAtlas 是 **AI 改代码的信任层** —— 把一次修复变成**可审计的证据链**，再用有护栏的 Auto Rewrite 让它真正闭环。

- 面向：用 coding agent 的个人开发者、开源维护者、小团队架构/平台工程师。
- 三个承诺：
  1. **有图可依、有据可查**：模块节点 → finding → 证据事件；缺证据就标 `not_recorded` / `unknown`，不补假故事。
  2. **修前/修后可对比**：改动、gate、依赖/边界、命令/SARIF 覆盖、agent 轮次、人工审阅，逐项对照。
  3. **本地修复、CI 验证**：CI 只做确定性 gate；本地 CLI/Studio 才做 prompt/rewrite，自动触发必须审批且有预算。
- 不是：另一个 LLM、不是强 sandbox、不是 Sonar/Semgrep 替代品、不是代码签名/合规认证。

**不做什么（本 4 周）**：Auto Scaffold / Auto Host / 团队版 / 付费墙 / 自动更新签名 / 多平台；商业化只做后手访谈，不写商业代码。

---

## 2. 当前实况（进入本计划时）

| 项 | 状态 |
|---|---|
| 测试 | **281 passed / 0 failed**（T1-1 置信度分级后；原 181 + 45 新增；lead 复核 exit 0） |
| 已发布 | 源码 `APImonO/AutoAtlas`、分发 `APImonO/AutoAtlas-releases`、preview Release `v0.3.0-preview`；**许可证正在改为 Apache-2.0**（源码/分发/zip/Release 同步） |
| T1-1 | ✅ adapters 置信度：`code_mask` 词法掩码、`ImportConfidence{High,Medium,Low}`、`ImportRef.confidence`、Medium/Low unresolved 默认 advisory、`gates.unresolvedImportConfidence: warn|block|off`；demo audit 数值不变（8 blocking / 4 cycles / 4 boundary / 0 unresolved / 4 languages）；限制见 `docs/IMPORT_CONFIDENCE.md` |
| T1-2 | ✅ `docs/INTEGRATIONS.md` + `examples/integrations/{mcp.json,mcp.windows.json,github-action.yml,quality.strict.yaml}` |
| CI | `.github/workflows/ci.yml` 仍只在本地：**最近一次复核 token 仍是 `gist, read:org, repo`，无 workflow scope**；待用户真正完成 `gh auth refresh -h github.com -s workflow` 后补推并看 runner |
| 真实 agent | 本机 PATH 目前没有 gemini/opencode/claude/codex；用户将提供 Gemini CLI 的安装路径/调用命令；在拿到前真实 E2E 保持 ⚠ |
| 发布/宣发 | 文档与 Release 已发；B 站 `bili_post` 被拒至 00:16:30（未发）；X 用户自己发；外部其他社区未发 |
| WIP 处置 | 用户授权 lead 自行处理 → **保留 T1-1/T1-2 与 Apache 变更作为新基线**；不丢弃已通过 281 tests 的工作 |
| 未做 | 证据链模型/画布、自动提示词、真实 runner 实测、真实 agent E2E、桌面安装包/单实例/原生选目录（不在本 4 周关键路径，后续可做） |

---

## 3. 关键设计（lead 按用户授权在“你决定”处定案）

### 3.1 core 抽象层（不拆 workspace，先收口调用边界）

新增内部 `src/core/`（或等价 `src/core_*.rs`，实现时定；见 ADR）：

- `core/evidence`: 统一证据模型、聚合/投影、稳定 JSON；
- `core/audit_service`: 供 CLI `audit`/`evidence`、MCP、Studio 共用；
- `core/rewrite_service`: 供 CLI `rewrite`、Studio 共用；
- 既有模块（`assess`, `analyze`, `rewrite`, `structure`…）仍是实现；core 是**协调/视图层**，不复制逻辑、不改旧默认。
- 迁移顺序：`evidence` → `audit_service`（CLI/MCP 先接）→ `rewrite_service`（CLI/Studio 接）。每一步保持旧 API/CLI 行为。
- `studio/app.js` 不在本阶段整体重写；画布新功能以独立小模块/命名空间加入（后续再抽离），控制风险。

### 3.2 证据模型（EvidenceChain / NodeAudit）

统一 JSON（camelCase；schemaVersion `"1"`；新增字段均默认/可选）：

```
EvidenceBundle {
  schemaVersion, generatedAt, subject {kind:"audit"|"rewrite"|"node", path?},
  repo {name, commit?}, nodes[], evidence[], comparisons[], gaps[]
}
NodeAudit {
  id, kind:"module"|"file"|"finding"|"attempt"|"review",
  label, path?, module?, status:"pass"|"advisory"|"blocked"|"unknown"|"not_run",
  confidence?:"high"|"medium"|"low", findings[], evidenceIds[], childIds[],
  before?, after?, review? {state:"unreviewed"|"approved"|"rejected"|"needs_work", note?, at?}
}
EvidenceEvent {
  id, kind:"static_finding"|"gate_verdict"|"command_check"|"sarif"|"test"|"diff"|"attempt"|"prompt"|"human_review",
  status, summary, sourcePath?, ruleId?, commandId?, fingerprint?, hash?,
  provenance:"local"|"ci"|"agent"|"human", recorded:bool, timestamp?
}
```

- **层级**：模块/文件 → finding → 证据事件；rewrite attempt / prompt 关联到模块或 finding；人工审阅挂在节点或证据上。
- **来源（先投影，不造假）**：`assessment.json`（findings/verdict/metrics/gates/executedChecks/verification）、`assessment.sarif`、`run.json`（attempts/verdicts/changedFiles/stopReason/trust）、`prompt`/`run` 的 prompt 文本/hash、`structure-plan.json` + policy、`.autoatlas/evidence.json`（若已有）。
- **缺失**：标 `recorded:false` / `gaps[]`（"not recorded by this run"）；不猜行号、不虚构前后状态。
- **落盘（lead 决定）**：旧 artifacts 仍是事实来源；新增**可重建的投影缓存** `.autoatlas/evidence.json`（`atlas evidence` 或 Studio 读取时生成；删除可重建，不作为唯一事实源）。旧 `.autoatlas` 布局不变。
- **新 CLI**：`atlas evidence [PATH] [--json] [--out <file>] [--run <id>]`（只读/写投影；不运行 agent、不执行 commands）。
- **节点状态**：直接取/归纳已有 verdict（PASS/PASS_WITH_ADVISORY/BLOCKED/UNKNOWN）与 `verification.evidenceComplete`；无数据为 `unknown` / `not_run`，不得把缺数据说成 pass。

### 3.3 画布（改现有 Studio 架构画布）

- 模块节点：显示审计状态 badge（pass/advisory/blocked/unknown/not_run）、finding 数、证据缺口提示；不改变原有图操作。
- 点击/选中节点 → 检查器面板（可折叠）：
  - 概览：状态、confidence、最后验证；
  - **审计链**：模块 → finding → 证据事件（默认折叠到 finding；点开看 command/SARIF/verification 证据）；
  - **前后对比**：切换 before/after；展示 findings/verdict 差、边界/依赖 diff、file diff 摘要、agent 轮次与 prompt 变化、审阅状态（有快照才显示，缺则 `not_recorded`）；
  - **人审**：unreviewed/approved/rejected/needs_work + note（本地 `.autoatlas/evidence.json` 或 `.autoatlas/reviews.json`；只存用户输入，不自动判通过）。
- 折叠：层级可折叠（模块→finding→证据），状态可记忆（localStorage 按项目/节点）；只把折叠作为展示，不隐藏 blocking。
- 快照采集：为支持真实的前后对比，在 rewrite 尝试边界**新增**记录 before/after 摘要（verdict/blocking、findings fingerprints、changedFiles、边界/依赖摘要、prompt hash/attempt）；旧 run 无快照则老实标 `not_recorded`，UI 不画假 diff。审计前后对比可用用户提供的旧 evidence/assessment（`--before` / 导入快照）扩展，不在第一版强做。

### 3.4 自动提示词 & 自动 rewrite 的护栏（lead 决定）

**默认全关；仅本地；CI 永不自动修。**

1. **确定性生成（无 LLM）**：从证据生成/更新 fix prompt 草稿（模板+规则）；人可预览后应用（`--apply-prompt` 或 Studio 按钮）。
2. **证据变化 → 自动更新 prompt 草稿**：只在本地/Studio，写草稿（不执行 agent），显示 diff，需人点确认。
3. **可选 LLM 改 prompt**：默认关闭；需显式配置 provider/命令（如外部 Gemini CLI 或用户脚本）；输出 prompt diff，人确认。
4. **自动触发 rewrite 闭环**：默认关闭；需本地显式开启（配置 + 本次批准），限定：max attempts、max total seconds、max changed files、SCOPE、不允许改 policy/baseline；每次尝试写证据/审计日志；违规/超预算即停；不进入 CI。
5. **可审计**：每次自动草稿/LLM 改写/触发都记录 who/what/when/hash/审批；`run.json` 与 evidence 关联（加法字段；旧格式可读）。

### 3.5 CI 与 CLI 分工 + CLI 收敛

| 层 | 负责 | 不负责 |
|---|---|---|
| **CI / Action** | `audit`、`gate`（可选 `--run-commands`）、SARIF 上传、gate 退出码；可选 `atlas evidence --json` 出证据摘要 | 不运行 LLM、不改 prompt、不 auto-rewrite、不写源码 |
| **本地 CLI** | `analyze`、`evidence`、`assess`、`prompt`、`fix-prompt`、`rewrite`（外部 agent）、`studio`、`link`、`mcp` | — |
| **Studio（本地桌面）** | 画布节点审计/证据链/前后对比/人审；prompt 草稿与审批；可选自动 rewrite（人工开启） | 不接受远程写操作；无 token 鉴权不暴露公网 |
| **MCP** | 供 agent 只读/受控调用（现有 10 工具）；不新增执行任意 agent 的工具 | 不在 MCP 里自动修 |

CLI 入口整理（兼容策略：先加 alias/help 分组，不直接删旧名）：
- 验证面：`audit`, `gate`, `badge`；
- 诊断面：`analyze`, `assess`, `evidence`（新）, `prompt`, `fix-prompt`, `baseline`；
- 修复面：`rewrite`；
- 工作台/接入：`studio`, `mcp`, `link`, `init`, `version`。
- `--help` 按组展示；文档以「验证用 CI / 诊断与修复用 CLI」为主轴。若最后要弃用旧命令，至少保留 alias + one-version warning；本期不主动破坏。

### 3.6 项目结构梳理（中等，4 周内）

- 新增 `docs/ARCHITECTURE.md`（模块边界、依赖方向、core 抽象、证据流 data flow、哪些是稳定契约）。
- 新增 `src/core/`（§3.1）；CLI/MCP/Studio 先接 evidence，再接 rewrite。
- `studio/app.js`：新增证据链 UI 以独立命名空间/模块（如 `studio/evidence.js` 若构建欢迎；否则分块 + 明确边界）；本期不做全量拆包但**禁止继续把逻辑堆进一个大函数**；目标先把 app.js 的证据逻辑抽成独立文件（若 build/serve 可自动加载；否则至少明确 section）。
- 测试：新证据 schema 单测 + 渲染/兼容测试；旧 281 tests 保持全绿。

---

## 4. 4 周路线图（5–10 h/周；A→B→C→D 顺序；验收不过不宣称完成）

### Phase A / Week 1 — 地基：CI 真实跑通、证据模型、结构边界、真实 agent 证据（must）

| ID | 任务 | 验收 |
|---|---|---|
| A1 | 收口 T1-1/T1-2 + Apache-2.0 全链路 + 重建 281-test 发布包 | 281 tests 绿；audit demo 数值不变；源码/分发/Release 的 LICENSE 都是 Apache-2.0；资产 hash 更新、下载校验一致 |
| A2 | **CI 真实 runner**：用户完成 workflow 授权 → 推 `.github/workflows/ci.yml` → 看 run；失败就修并重跑 | `CI` workflow 绿；run URL + 结论写入 `docs/CI_AND_IDE.md` / `docs/TRUST_BENCHMARKS.md`；`cargo test` 在 runner 上全绿（≥281） | ✅ **2027-01-01 达成（ubuntu-latest）**：run 53087828484 success，commit db317dc，1m31s；280/280 Linux 适用 tests + release build + demo analyze/assess/gate 合约 + artifact；3 次失败修复 3 个 Linux-only 测试问题。Windows/macOS hosted runner、`action.yml` 消费方 / AI-PR Guardian 真实 PR 仍未跑。
| A3 | 证据模型 + `atlas evidence`（只读投影）：`src/core/evidence*`、稳定 JSON、缺数据 gaps；demo 与一个 run 的 fixture | `atlas evidence examples/polyglot-demo --json` 合法稳定；节点=finding/模块、证据引用存在；旧 artifacts 不变；新单测 |
| A4 | 结构：`docs/ARCHITECTURE.md`、CLI 入口分组文档、`src/core` 先接 `audit`/`evidence`；一个调用方改用 core（另加兼容测试） | 架构图 + 实际代码调用链一致；旧 CLI 输出不变；无循环依赖 |
| A5 | 真实 agent E2E（需用户 Gemini CLI 路径/命令）：demo 副本一次真实 rewrite 录制 | 文档记录时间/版本/命令/run.json 摘要；真实结果（成功或失败都如实写）；没有则保持 ⚠ 并说明阻塞 |

**A 阶段退出线**：A1/A3/A4 必须完成；A2/A5 若外部条件未到，文档标 ⚠ 且明确「未验证」，不阻塞 B，但不伪装。
**产出**：`docs/EVIDENCE_CHAIN.md`（schema/来源/缺省）、`docs/ARCHITECTURE.md`、`atlas evidence`、CI run 证据（或仍阻塞）。

### Phase B / Week 2 — 画布：节点审计 + 可折叠证据链 + 前后对比（must）

| ID | 任务 | 验收 |
|---|---|---|
| B1 | Studio state/API 增加 evidence bundle（`GET /api/evidence` 或 state 内聚合）；模块节点徽标 | demo 上节点状态/finding 数与 evidence 一致；UI 旧功能不回归 |
| B2 | 节点检查器：模块 → finding → 证据事件，默认折叠、可展开；显示 confidence/缺口 | E2E：点节点 → 看到 finding → 展开证据 → 折叠回去；aria/键盘可用 |
| B3 | 前后对比：once a run 有 before/after 快照（新 run 记录；旧 run 缺则 not_recorded）显示 verdict/findings/边界/file diff 摘要/attempt 轮次/prompt 变化 | 真实/受控 fixture E2E；缺快照显示 not_recorded 不伪造 |
| B4 | 人工审阅控件（approved/rejected/needs_work + note，本地保存） | 审阅状态影响节点 review 展示；刷新后保留；不改 gate verdict |
| B5 | 抽离 `studio/evidence` 逻辑（独立文件/命名空间），截图 | `node --check`；E2E 通过；截图 29+；`studio/README` 更新 |

**B 阶段退出线**：B1–B3 必须；B4/B5 可并入下周但不跳；旧 281 tests + Studio 回归（flow/reliability）保持。

### Phase C / Week 3 — 可选自动提示词 + 审批式自动 rewrite（should，带护栏）

| ID | 任务 | 验收 |
|---|---|---|
| C1 | 证据 → 确定性 fix prompt 草稿/更新（无 LLM）；人确认后应用；记录 hash | 默认不自动执行；草稿 diff 可见；测试 |
| C2 | 证据变化 → 更新 prompt 草稿（仅本地/Studio，不调用 agent） | 触发条件与节流；未确认只写草稿；日志 |
| C3 | 可选 LLM 改 prompt（默认关闭；用用户 Gemini CLI 或外部命令；显示 diff，人确认） | 未配置时不影响任何旧行为；配置后只改 prompt 草稿；失败可回退 |
| C4 | 自动触发 rewrite 闭环（默认关闭；本地显式开启；attempt/time/changedFiles/SCOPE 上限；违规即停；记录证据；CI 不可用） | tests：默认关、需批准、预算/Scope/Policy 违反停止、run.json 可审计；E2E 或受控 fixture |

**C 阶段退出线**：C1 必须；C2–C4 视周容量；任何自动化都不能绕过 Trust Guard / 人工确认。未完成保持默认关闭。

### Phase D / Week 4 — 发布、反馈、90 天目标（should；可与 B/C 并行小步）

- 更新 README / TRUST_BENCHMARKS / launch posts：281+ tests、CI run URL、真实 agent 证据（如有）、证据链截图；明确未验证项。
- 用户发 X；B 站到 00:16 后先试 bili 工具（若仍被拒就用户自己发）；V2EX/掘金/知乎等按用户后续授权。
- 私聊 5–10 个真实目标用户（agent 用户/维护者/小团队），要 1 条最烦误报/最缺证据；开 issue 追踪。
- 90 天指标：**50+ stars、5+ 外部 issue、1 个外部贡献/PR**；记录到 `docs/launch/METRICS.md`（只写真实数据，不刷）。
- 商业化后手：只记录访谈里的付费意向/服务需求，不写商业代码、不建付费墙。

---

## 5. 验收与指标

| 维度 | 当期标准 |
|---|---|
| 正确性 | `cargo test` 全绿且总数 ≥ 281 + 新增；`cargo build --release` exit 0；demo audit 数值不变 |
| 证据诚实 | 缺数据标 `unknown/not_recorded/gaps`；所有未验证项 ⚠ |
| 画布 | 节点审计状态、分层可折叠、前后对比、review 状态 E2E；旧 Studio 回归通过 |
| CI | 一旦授权：workflow 真跑绿；run URL 入档；不再让用户猜 |
| 真实 agent | 用户提供 Gemini CLI 后：一次真实 run 的版本/命令/结果入档；没有就保持 ⚠ |
| 社区（90 天） | 50+ stars、5+ 外部 issue、1 个外部贡献/PR；不买量、不伪造 |
| 每周节奏 | 5–10 h：每周一个可验收增量；超时顺延，不跳验收 |

**DAG**：A1/A2 解 CI → A3 → A4 → B1 → B2 → B3 →（B4/B5）；A5 可并行；C 依赖 A3/B；D 持续。桌面打包/单实例/自动更新**不在本 4 周关键路径**（用户冻结清单未列它们，但时间有限，排后）。

---

## 6. 仍然缺/需要用户配合

1. **GitHub workflow scope 仍没生效**：lead 最近一次 `gh auth status` 与 API header 仍是 `gist, read:org, repo`。请重新运行 `gh auth refresh -h github.com -s workflow` 并在浏览器**完成 Authorize**；完成后告诉我，我马上推 CI。也可在 GitHub 网页手动添加（我可给步骤）。
2. **Gemini CLI**：本机 PATH 没有 `gemini`/`opencode`/`claude`/`codex`；请给安装路径或完整非交互命令（示例：`gemini -p "..."` / 具体版本、是否需要 key）。
3. **B 站/X**：B 站工具被拒至 00:16:30（到点可再试一次；若仍拒则由你发）；X 由你自己发（给最终稿即可）。其他社区待你授权账号。
4. **商业**：暂不投入；等 90 天社区数据/访谈后再讨论收费边界（SaaS 看板/企业治理/咨询/桌面赞助）。

---

## 7. 对旧 `plan.md` v2.0 的处置

- v2.0 的 T1-1（adapter 置信度）已完成 → §2 基线；T1-2（INTEGRATIONS）已完成。
- v2.0 的 P0（CI）仍是本计划 A2，但**不再把“没 workflow scope”写成用户已授权**；以实际 scope/run URL 为准。
- v2.0 的 P2（安装包/单实例/原生选目录）不冻结、但移到本 4 周之后；不与证据链画布抢带宽。
- v2.0 的 P3（真实 agent、首轮发布）并入 A5/D。
- 许可证随后改成 Apache-2.0（取代 v2.0 写作时 GPL-3.0-or-later 的记录）；launch/release 文案同步更新。

---

## 8. 立即开始（本文件写完后 48h 内）

- **用户**：重跑并完成 workflow 授权；给 Gemini CLI 路径/命令；决定 X/B 站发帖时机（稿已备）。
- **lead**：提交 T1-1/T1-2/Apache 变更并重建发布包；推 CI（授权生效即做）；实现 `core/evidence` + `atlas evidence`（A3）与 `docs/ARCHITECTURE.md`（A4）；准备画布 B1/B2。
- **每周同步**：做完即更新本文 §2/§4 状态与 `docs/TRUST_BENCHMARKS.md`，只写实测。
