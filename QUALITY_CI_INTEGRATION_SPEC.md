# AutoAtlas 质量评估 · CI · IDE / Harness 连接规格 v0.1

> 所属：AutoAtlas v0.3 增量 ｜ 日期：2026-12-31
> 新增模块：**Auto Assess**（完整检查与评估）、**Auto Link**（IDE / Harness 连接）
> 已有模块承接：Auto Gate（门禁执行）、Auto Prompt（自动任务卡 / 修复提示词）

---

## 1. 一句话

**每一次 AI 改动都要有一份「质量护照」：检查了哪些维度、结论是什么、还有什么没测；这份护照在 IDE 里能看到、在 CI 里是合并必须通过的门禁、在任何 coding agent / harness 里都能调用和回写。**

三个原则：

1. **Verdict 优先于 Score**：先说 PASS / WARN / BLOCK，再给可解释的分维度指标；不用一个黑盒分数代替证据。
2. **没测 ≠ 通过**：证据不足标记 `UNKNOWN`，fail closed。
3. **AI 修 → 门禁验 → 失败再变成提示词**：质量结果自动回灌 Auto Prompt，形成闭环。

---

## 2. 质量模型（Auto Assess）

### 2.1 八个维度

| 维度 | 具体检查 | 开源引擎（复用） | 门禁示例 |
|---|---|---|---|
| **A. 构建与正确性** | 编译 / 类型检查、单测、集成、E2E、flaky 重跑 | tsc、pyright、vitest / jest / pytest、Playwright | 构建、类型检查、测试必须全过 |
| **B. 安全** | SAST、密钥、SCA / CVE、IaC、敏感配置 | Semgrep CE、Gitleaks、OSV-Scanner、Trivy、Grype、Checkov / Kubescape（可选） | 新增 critical / high 阻断；密钥 0 容忍 |
| **C. 测试强度** | 新增行覆盖率、覆盖率 delta、变异测试分数、删 / 跳过测试、断言减少 | c8 / istanbul、coverage.py、Stryker（JS）、PIT（Java）、mutmut（Python） | 覆盖率 delta ≥ 0；变更代码变异分数不低于基线；不得悄悄删 / skip 测试 |
| **D. 架构与复杂度** | 循环依赖、架构越界、扇入 / 扇出、复杂度增量、重复度、死代码、未使用导出 / 依赖 | 自研图 + dependency-cruiser、import-linter、ArchUnit、jscpd、knip（TS） | 越界 / 环 0；复杂度增量超阈值只告警或阻断（可配） |
| **E. 依赖与供应链** | 依赖存在性（幻觉包）、仿冒 / slopsquatting、新包年龄与信誉、安装脚本、CVE、许可证、锁文件变化、SBOM、provenance | registry API、OSV、Scorecard、GuardDog、Syft、ScanCode / ORT（可选） | 幻觉包、恶意包、被 deny 的许可证阻断；新包过新 → 警告 / 阻断 |
| **F. AI 专项** | 范围蔓延、测试虚胖（只加断言 / 删断言）、来源溯源（agent / 模型 / prompt 版本）、提示词注入暴露面、许可证污染风险 | 自研 diff 分析 + 图谱 + 可选 LLM 评审 | 范围蔓延告警；测试完整性破坏阻断 |
| **G. 性能与体验**（可选 profile） | bundle 大小 delta、Lighthouse / Web Vitals、关键接口基准 | size-limit、Lighthouse CI、benchmark 脚本 | 超预算告警 / 阻断（按项目） |
| **H. 交付与运行**（可选 profile） | 迁移安全（destructive migration）、配置漂移、部署后错误率 / SLO | 迁移 lint、部署清单、Sentry / OTel（可选） | 破坏性迁移需人工批准 |

> 「完整」不是宣称无所不查，而是**每个维度在报告里都有明确状态**：`passed / failed / not_run / not_applicable / insufficient_evidence`，并列出未覆盖项（unknowns）。**覆盖率矩阵** = 语言 × 检查项 × 是否执行。

### 2.2 Finding 模型（统一、可去重）

所有工具结果归一为 **Atlas Finding**，可导出 SARIF 2.1.0：

```json
{
  "id": "F-8f2a1c",
  "fingerprint": "semgrep:js.lang.security.audit.xss:src/views/comment.tsx:42",
  "source": "semgrep",
  "ruleId": "js.lang.security.audit.xss",
  "dimension": "security",
  "severity": "high",          // critical | high | medium | low | info
  "confidence": "high",        // high | medium | low
  "blocking": true,            // 由质量策略决定，不是工具决定
  "freshness": "new",          // new | recurring | existing | fixed
  "file": "src/views/comment.tsx",
  "line": 42,
  "message": "…",
  "evidence": { "snippet": "…", "tool": "semgrep 1.x" },
  "remediation": "…",
  "autofixable": false
}
```

- **freshness**：以 merge-base 为基线，`new` / `recurring` 才可能阻断；历史债标 `existing`，不制造噪音。
- **跨工具去重**：按 fingerprint 聚类（同文件同规则合并）；例如 Sonar 与 Semgrep 报同一问题只展示一次，保留各自来源。
- **blocking 由策略决定**：同一发现，在「严格库」阻断、在「legacy 仓库」只告警。

### 2.3 Verdict 与 Quality Passport

| Verdict | 条件 |
|---|---|
| `PASS` | 所有 required gate 通过，无 blocking finding，所有 required 检查有测量结果 |
| `PASS_WITH_ADVISORY` | 必需项通过，但有 warning 或 advisory finding |
| `BLOCKED` | 任一 required gate 失败，或存在 blocking finding |
| `UNKNOWN` | 必需证据缺失（工具崩溃、未配置、超时）→ **默认不允许合并**，策略可显式豁免 |

**Quality Passport（质量护照）** = 某 commit / PR 的评估报告：

- commit、配置与策略版本（可复现）
- 各 gate 状态（含耗时、工具版本）
- 分维度指标：覆盖率、覆盖率 delta、变异分数、复杂度增量、依赖新增、许可证、架构违规……
- findings 列表（含 new / existing 区分）
- **unknowns + unmeasured**（明确写出没测什么）
- provenance：agent / 模型 / prompt 版本 / 是否由 Auto Rewrite 产生
- 结论：`verdict` + 是否可合并 + 需要谁批准

**示例（PR #123，被阻断）**

```
AutoAtlas Quality Passport · PR #123 · commit 9f2c1e7
Verdict: BLOCKED · 2 blockers · 3 advisories
────────────────────────────────────────────────
✓ build / typecheck
✓ tests 214/214 · coverage 81.2% (+2.1%) · changed-line 86%
✗ dependencies: new package "stripe-pay" not found in npm registry
✓ secrets 0 · SAST 0 new high (2 existing) · license ok
✓ architecture 0 violations · cycles 0
! complexity +14 (advisory) · 18% diff has no test (advisory)
! scope creep: 6 files outside blueprint scope (advisory)
? E2E payment flow not configured → unmeasured
Provenance: claude-code · prompt p-17 · model …
```

**关于「总分」**：可以给趋势用的数字（下文 §2.5），但**不得作为唯一门禁依据**；门禁永远基于逐项证据。

### 2.4 基线、棘轮与债务预算

- **Baseline**：`atlas baseline set` 把当前存量问题冻结为基线；之后只看新增与回归。
- **Ratchet（棘轮）**：质量指标只允许变好或在预算内波动；PR 把基线压低后不能回弹。
- **Debt budget**：允许团队显式接受技术债（如「本迭代最多 3 个 medium」），写进配置，每次评估可追踪。

### 2.5 可解释的 Quality Index（可选，仅做趋势）

五维向量，不做黑盒总分：`Security | Test Strength | Architecture | Maintainability | Supply Chain`。
每个维度给出 0–100 的**可解释分数 + 贡献项 + 未测项**；总分由策略权重计算，仅用于仪表盘趋势和团队对比，**不用于单个 PR 阻断**。每个分数必须能展开到 findings / metrics，不得造假。

### 2.6 质量策略配置 `.autoatlas/quality.yaml`

```yaml
profile: web-app            # web-app | library | service | iac（后续可自定义）
baseline: main
gates:
  build: { required: true }
  typecheck: { required: true }
  tests: { required: true, min_pass_rate: 1.0 }
  coverage: { changed_lines_min: 70, delta_min: 0, required: true }
  mutation: { enabled: false, changed_files: true, min_delta: -2 }   # 慢，后续
  sast: { engine: semgrep, block_new: [critical, high] }
  secrets: { block: true }
  dependencies:
    block_on: [malicious, not_found, new_critical]
    license_deny: [AGPL-3.0, SSPL-1.0]
    min_age_days: 30            # 新包过新 → 警告或阻断
  architecture: { rules: .autoatlas/rules/architecture.json, block: true }
  test_integrity: { block_deleted_or_skipped: true }
  scope_creep: { mode: advisory, max_changed_files: 40 }
  complexity: { max_delta: 10, mode: advisory }
```

策略文件纳入版本控制；支持 `profile` 预设、逐仓库覆盖、`baseline`、`exemptions`（带过期时间与理由）。

---

## 3. CI 集成（Auto Gate）

### 3.1 分阶段执行

| 阶段 | 何时 | 查什么 | 目标耗时 |
|---|---|---|---|
| **L1 快速** | pre-commit / 实时 | 改动文件的 lint、类型检查（增量）、密钥、可疑新依赖存在性 | 秒级 |
| **L2 PR 门禁** | push → PR | 全量 typecheck + 单测 + 覆盖率 + 安全 + 依赖 + 架构规则；diff-only 判定 | 分钟级 |
| **L3 夜间全量** | 定时 | 全仓 SAST / SCA、变异测试、E2E、性能、许可证全景、趋势报告 | 小时级 |
| **L4 发布** | merge / release | 重新确认证据与 commit 一致、SBOM、签名、发布护照 | — |

### 3.2 CI 平台

| 平台 | 接入方式 | 输出 |
|---|---|---|
| **GitHub**（首发） | GitHub App / Action：`autoatlas/gate-action`（规划）；Checks API 必须检查；required status check；merge queue | Inline annotations、PR 摘要评论、SARIF 上传、`atlas gate` 退出码 |
| **GitLab**（P1） | CI component / template；MR widget | Code Quality 报告、SAST 报告、注释 |
| **Gitea / Forgejo**（P1） | Actions via Docker 镜像 | Commit status、PR 评论 |
| **Jenkins / Buildkite / CircleCI**（P2） | 通用 CLI `atlas ci` + JUnit / SARIF 工件 | 任意流水线消费 |
| 本地 | pre-commit / pre-push hook、`atlas gate --staged` | 同套 checker，最快反馈 |

**通用入口**：`atlas ci --scope diff --base origin/main --format json --output assessment.json`，退出码：`0` = 通过（含警告）、`1` = 策略阻断、`2` = 执行错误（**fail closed，不能当成通过**）。

### 3.3 GitHub 上的一次 PR 体验（目标）

```yaml
# .github/workflows/autoatlas.yml（目标形态）
name: AutoAtlas Gate
on: [pull_request]
jobs:
  gate:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
        with: { fetch-depth: 0 }
      - uses: autoatlas/gate-action@v1     # 规划中的官方 Action
        with:
          config: .autoatlas/quality.yaml
```

- PR 上一条汇总评论：Verdict、各 gate、未知项、提示词修复建议；行内 annotation 精确到 file:line。
- 检查名 **AutoAtlas Gate** 设为 required；证据过期或缺失 → 不允许合并（除非有人显式豁免）。
- 评论只写增量（new findings），历史债务不刷屏。
- 所有结果绑定 `commit + policy hash`，**过期的证据不能替新 commit 放行**。

### 3.4 运行位置与安全

- **默认在客户 CI runner 里执行**：代码和密钥不出客户环境，只上报归一化结果（可选脱敏 / 私有部署）。
- 或使用 AutoAtlas 托管沙箱（隔离容器、默认禁外网、无生产密钥）。
- 仅申请最小权限：`checks: write`、`pull_requests: read`、`contents: read`（写回需要时单独授权）。
- 缓存与增量：按 commit + 文件 hash 缓存；大仓 diff-only；超时可降级但标 `UNKNOWN`。

---

## 4. IDE 集成（Auto Link）

### 4.1 通用底座：一个 LSP 服务器 + 一个 MCP 服务器 + CLI

```
             ┌───────────────── AutoAtlas Core ─────────────────┐
CLI (atlas) ─┤ analyze · blueprint · prompt · assess · gate      │
LSP server ──┤ diagnostics / code actions / code lens            │
MCP server ──┤ tools / resources / prompts                       │
             └───────────────────────────────────────────────────┘
                 ↕                ↕                 ↕
        VS Code 系扩展      JetBrains 插件     agent / harness
      (Cursor/Windsurf)     (P1/P2)          (MCP + rules + hooks)
```

### 4.2 LSP 能力（任何支持 LSP 的编辑器都能用）

- `textDocument/publishDiagnostics`：行内展示当前文件的新增 findings（blocking 红色，warning 黄色）。
- Code Action：`生成修复提示词`、`将问题加入本次任务范围`、`解释这条发现`、`在画布中查看依赖路径`。
- Code Lens：文件 / 函数上方显示质量状态与覆盖情况。
- 自定义命令：`atlas.analyzeFile`、`atlas.showDependencyPath`、`atlas.generatePrompt`、`atlas.runGate`、`atlas.openPromptCard`。
- 只读、可关闭；不替用户自动改代码。

### 4.3 VS Code 系列（VS Code / Cursor / Windsurf）扩展

- 侧边栏：**质量护照**（Verdict / gates / unknowns）、**任务卡列表**、**提示词预览**。
- 状态栏：当前文件 / 分支的门禁状态。
- 命令面板：Analyze、Generate Prompt、Run Gate、Open Blueprint Canvas（跳转 Web Studio）。
- 通过 LSP 提供诊断；通过 MCP 暴露给编辑器里的 Agent。
- 设置向导：`atlas link vscode` 写入推荐配置（不覆盖已有配置）。

### 4.4 其他 IDE

| IDE | 接入方式 | 说明 |
|---|---|---|
| JetBrains（IntelliJ / WebStorm / PyCharm） | LSP API 插件（P1/P2）；MVP 用 CLI + 文件监听 | 诊断、生成提示词、运行 Gate |
| Neovim / Zed | LSP 配置片段 + CLI | 复用同一 LSP server |
| 任意编辑器 | `atlas prompt --file src/x.ts:42 --copy` → 剪贴板任务卡 | 零插件兜底 |
| 终端 / Git | pre-commit、pre-push hooks | `atlas hook install` |

---

## 5. Harness / Agent 集成（Auto Link）

### 5.1 MCP 服务器 `atlas mcp`（核心连接协议）

一个 MCP server 接入所有支持 MCP 的 harness。规划的工具：

| MCP Tool | 作用 | 读 / 写 |
|---|---|---|
| `atlas_get_project_map` | 项目地图摘要 / 查询 | 读 |
| `atlas_get_dependency_graph` | 依赖图查询（方向、跳数、影响半径） | 读 |
| `atlas_get_quality_passport` | 当前 commit / 分支的质量护照 | 读 |
| `atlas_get_findings` | 按文件 / 严重度取 findings | 读 |
| `atlas_generate_task_prompt` | 为指定模块 / 操作生成任务卡提示词 | 读（生成文本） |
| `atlas_generate_fix_prompt` | 把一次 Gate 失败转成修复提示词 | 读（生成文本） |
| `atlas_compile_structure_change` | 编译画布 / 结构操作 → 任务 DAG | 写 worktree（需确认） |
| `atlas_run_gate` | 运行 fast / diff / full 检查 | 读 / 执行 |
| `atlas_explain_finding` | 解释发现、证据、修复建议 | 读 |

- **Resources**：`atlas://repo/project-map`、`atlas://repo/blueprint`、`atlas://repo/quality-passport`。
- **Prompts**：`/autoatlas:fix-gate`、`/autoatlas:refactor-module`、`/autoatlas:review-change`。
- **写操作安全**：只在 worktree / 沙箱里执行；必须经过 Gate；MCP 调用不能绕开 required check。
- **返回给 Agent 的标准结构**：`verdict`、`blockers[]`、`hints[]`、`fixPrompt`，让 agent 能自我修正后重跑。
- 本地传输 stdio；远程走可配置的 HTTP（自托管 / 团队共享）。

### 5.2 规则文件 + Hooks

- `atlas link <harness>` 生成 / 更新 **托管块**（不覆盖用户原有内容）：`AGENTS.md`、`CLAUDE.md`、`.cursor/rules`、`.github/copilot-instructions.md`、`GEMINI.md` 等通用规则。
- 规则内容：如何调用 `atlas` / MCP、何时必须跑 Gate、蓝图依赖规则摘要、任务卡提示词模板。
- **Hooks 模板**：
  - pre-commit → `atlas gate --staged --fast`
  - pre-push → `atlas gate --scope diff`
  - Agent 编辑后（e.g. Claude Code 的 PostToolUse hook）→ `atlas gate --fast`，失败把 `fixPrompt` 回传给 agent
  - PR 创建 → 完整 Gate
- 不支持 hooks 的 harness 退化为：MCP 调用 + 提示词里要求「完成前运行 `atlas gate --fast`」+ CI 强制门禁。

### 5.3 适配矩阵（落地前逐项按最新版验证）

| 入口 | 连接方式 | 用户体验 |
|---|---|---|
| **DeepSeek Harness** | MCP server + CLI + 规则 / skill 文件 | Agent 可直接查图、取质量护照、生提示词、跑 Gate |
| Claude Code | MCP + hooks + CLAUDE.md + slash commands | 编辑后自动快检；失败提示词回灌 |
| Codex CLI | CLI + AGENTS.md；MCP（按客户端版本） | 同上，依托仓库规则 |
| Cursor / Windsurf | VS Code 扩展 + MCP + rules | 编辑器内诊断、侧栏质量护照、Agent 调用工具 |
| VS Code Copilot | Checks 集成（required check）+ MCP（按版本） | PR 门禁 + 编辑器内工具 |
| JetBrains 系列 | LSP 插件（后续）+ CLI | 诊断与提示词 |
| Neovim / Zed | LSP + CLI | 零插件可用 |
| OpenHands / Aider / Continue / Cline | MCP / CLI + AGENTS.md | 通过统一工具与规则接入 |
| CI（GitHub Actions 等） | Action / CLI / webhook | PR 必须门禁 + 注释 + 质量护照 |

> 原则：**一个核心，三种协议（CLI / LSP / MCP）**，不为每个客户端写一套逻辑。

---

## 6. 质量结果 → 自动生成修复提示词

Gate 失败时自动生成 **Fix Prompt**（不是只报错），进入 Auto Rewrite 或返回给当前 agent：

```
AUTOATLAS GATE FAILED · PR #123 · 1 blocker
BLOCKER: dependencies.not_found — "stripe-pay" 不在 npm registry
EVIDENCE: packages/payments/package.json:27 · 新增依赖 · new
CONTEXT: 该依赖被 src/payments/charge.ts:12, :44 引用（影响 2 个文件）
TASK: 用已允许的支付 SDK 替代，或移除该依赖；若确需新增，先从 allowlist 选择并说明理由
CONSTRAINTS: 不改公共支付接口；不引入其他新依赖；保持测试通过
DONE WHEN: atlas gate --scope diff 返回 0；pytest 全部通过
```

- 修复提示词与任务卡共用同一套 `Prompt Card` 结构（SCOPE / READ / INVARIANTS / DONE WHEN / FORBIDDEN）。
- 修完 → 只重跑失败的 checker（+ 受影响测试）→ 更新 Quality Passport；不重复全量。
- 连续 3 次失败 → 停止，标记 `blocked` 交给人。

---

## 7. 技术选型与复用

| 用途 | 选用（优先 MIT / Apache） |
|---|---|
| 结果标准 | SARIF 2.1.0、JUnit XML；自研 `assessment.json` |
| Lint / 类型 | ESLint、Biome、Ruff；tsc、pyright、mypy |
| SAST / secrets | Semgrep CE（LGPL，独立进程调用）、Gitleaks；TruffleHog（AGPL，谨慎） |
| 依赖 / 供应链 | OSV-Scanner、Trivy、Grype、Syft（SBOM）、OpenSSF Scorecard、GuardDog、OpenSSF Package Analysis |
| 测试 / 强度 | c8 / istanbul、coverage.py、Stryker、PIT、mutmut、Playwright |
| 架构 / 质量 | dependency-cruiser、import-linter、ArchUnit；复杂度 / 重复度工具 |
| 许可证 | ScanCode、OSS Review Toolkit（可选） |
| CI / 注释 | GitHub Checks API、Glab / Gitea API、reviewdog（可选） |
| 编辑器 | LSP、VS Code Extension API、JetBrains LSP API；React Flow / Cytoscape（画布） |
| Agent 接入 | MCP（官方 SDK）、CLI、AGENTS.md / rules 文件 |

---

## 8. 里程碑与验收

在前一版路线图基础上追加（可并行，取决于团队规模）：

| 阶段 | 时长 | 交付 | 验收 |
|---|---|---|---|
| **H0 质量内核** | 2–3 周 | Finding / Assessment schema；TS 适配器（tsc、ESLint、vitest 覆盖、Semgrep、Gitleaks、OSV、dependency-cruiser）；baseline；`atlas assess` / `atlas gate`；Quality Passport | 试跑 3 个合作仓库：同一 commit + 配置 → verdict 可复现；new finding 判定正确；`UNKNOWN` 不会变成 PASS |
| **H1 CI 集成** | 2–3 周 | GitHub App / Action；Checks API 注释；PR 汇总评论；required check；SARIF；`atlas ci` 通用入口 + 退出码；pre-commit hook | 失败 PR 无法合并；注释定位到 file:line；快检 < 2 分钟（小仓库） |
| **H2 IDE + harness** | 2–3 周 | MCP server（读工具 + `run_gate` + `generate_fix_prompt`）；LSP server；VS Code 系列扩展；`atlas link` 写规则文件；hooks 模板 | VS Code 内看到行内诊断和 Quality Passport；MCP 工具可被 harness 列出并成功调用；`atlas link` 不破坏已有规则文件 |
| **H3 加深** | 后续 | Python / Go 适配器；GitLab / Gitea；JetBrains；变异测试；夜间全量；趋势仪表盘；性能 profile | 覆盖率矩阵与趋势报告可用；更多 IDE / harness 接入 |

**关键验收指标（目标值，待实测）**

- 所有 required gate 有结果才可能 `PASS`；缺少结果为 `UNKNOWN` 且默认阻断。
- 硬门禁误报率（阻断但人工判定为误报）目标 < 5%；每条 blocking finding 有证据与规则可追溯。
- PR 增量判定：不因历史债务阻断新 PR；新增问题 100% 标 `new`。
- 质量护照可复现：同 commit + policy 重复执行 verdict 一致。
- IDE 诊断延迟：打开文件 / 保存后目标 < 2 秒（单文件增量）。
- 一次 Gate 失败到生成 Fix Prompt 的目标 < 1 秒（本地生成，不需再次调模型）。

---

## 9. 反模式与风险

| 风险 / 反模式 | 对策 |
|---|---|
| 「分数很好看，但问题一堆」 | Verdict 优先；分数只做趋势并必须可展开到证据 |
| 工具越多越吵，误报淹没用户 | diff-only + baseline + 跨工具去重 + blocking 由策略决定；AI 评审 only advisory |
| 「没跑」被当成「通过」 | 状态枚举 + `UNKNOWN` fail closed；报告强制列 unknowns |
| 每个 IDE / harness 各写一套，维护爆炸 | 核心只有 CLI / LSP / MCP 三套协议；适配层薄 |
| Agent 绕过门禁直接改代码 | required check 在服务端强制；MCP 写操作仅在 worktree；合并前必须 Gate |
| 在客户环境乱装扫描器 / 泄密 | 默认在客户 CI 运行；最小权限；结果脱敏；自托管选项 |
| 策略太严导致团队绕过 | profile 预设 + advisory 起步 + 豁免带理由与到期时间；渐进收紧 |
| 工具许可（AGPL）污染 | 组件独立进程调用，不打包进 SaaS；商用前法务确认 |
| 变异测试 / E2E 太慢 | 只作为夜间或可选 gate；按变更文件范围执行 |

---

## 10. 与现有模块的关系

- **Auto Assess**：产出完整检查结果与 Quality Passport（静态 / CI / 夜间都用同一套 schema）。
- **Auto Gate**：把 Assess 的结果变成 CI 中可强制执行的 verdict + required check。
- **Auto Link**：把同一能力通过 CLI / LSP / MCP 暴露给 IDE、agent、harness。
- **Auto Prompt**：消费 Gate 失败 → 自动生成 Fix Prompt；与结构重做的任务卡同构。
- **Atlas Studio**：画布上每个 task 节点显示 Gate 状态（passed / failed / blocked），Quality Passport 可一键打开。
- **Auto Host**：预览部署后继续采集运行时质量与 E2E 结果，回填护照（后续）。
