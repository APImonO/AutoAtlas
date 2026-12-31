# AutoAtlas

> **AI 原生的代码库编译器** —— 把代码库或需求，编译成蓝图、依赖链、结构化提示词和经过验证的代码。
>
> Slogan：**有图可依，有据可查。** / Map it. Blueprint it. Prove it.

本仓库是 AutoAtlas 的第一个可运行地基（**v0.1 MVP**）：一个 `atlas` CLI，已实现
**Auto Analyze（分析）**、**Auto Assess（质量评估）**、**Auto Prompt（任务卡 / 提示词生成）**、
**baseline + gate（幂等门禁）**。Atlas Studio 画布、AI 自动重写执行、GitHub Action、MCP / LSP 接入
属于下一阶段，设计文档已就绪（见文末）。

---

## 快速开始

```powershell
cd D:\Project\repository\AutoAtlas
npm install
npm run build

# 看一下 CLI
node dist/cli.js help

# 可选：把 atlas 命令链接到 PATH
npm link
```

**跑演示仓库**（`examples/demo-repo` 故意埋了 3 个 blocker + 2 个 advisory）：

```powershell
node dist/cli.js analyze examples/demo-repo
node dist/cli.js assess  examples/demo-repo
node dist/cli.js gate    examples/demo-repo --quiet   # exit 1 → BLOCKED

node dist/cli.js prompt examples/demo-repo --module billing --id T-demo `
  --goal "Remove billing's dependency on auth internals; depend on an AuthService interface instead."

# 冻结当前 findings 为 baseline（存量债不再阻断后续 PR）
Push-Location examples/demo-repo
node ../../dist/cli.js baseline set .
node ../../dist/cli.js gate .                       # exit 0 → PASS_WITH_ADVISORY
Pop-Location
```

`assess` 的演示输出（节选）：

```
AutoAtlas Assess — demo-saas
Verdict: BLOCKED · 3 blocking · 2 advisory · 0 baseline
  ✗ [undeclaredDependency] Package "ai-magic-review" is imported 1 time(s) but is not declared in package.json.
  ✗ [boundary] src/billing/invoice.ts imports src/auth/internal/session.ts ... boundary "billing-no-auth-internal"
  ✗ [cycles] Circular dependency detected: src/billing/invoice.ts ↔ src/orders/order.ts
gates: cycles=fail · boundary=fail · missingInternalImport=pass · undeclaredDependency=fail ·
       largeFile=warn · highComplexity=warn · secret=pass · unusedDependency=pass · moduleWithoutTests=off
```

---

## CLI 命令

| 命令 | 作用 |
|---|---|
| `atlas init [path] [--force]` | 生成 `.autoatlas/quality.yaml` 质量策略模板 |
| `atlas analyze [path] [--json]` | 扫描仓库 → `project.map.json`、`dependency.graph.json`、`report.md` |
| `atlas assess [path] [--no-baseline] [--json]` | 质量检查与评估 → `assessment.json`、`passport.md` |
| `atlas gate [path] [--no-baseline] [--quiet]` | CI 式门禁：`0` 通过 / `1` BLOCKED 或 UNKNOWN / `2` 执行错误 |
| `atlas prompt [path] --goal "..." [--module <name>]... [--scope <glob>]...` | 自动生成任务卡 + 提示词（`--print` 直接打印，`--id` 指定任务号，`--max-context-chars` 控制预算） |
| `atlas baseline set [path]` | 把当前 findings 的 fingerprint 冻结为 baseline |
| `atlas baseline status [path]` | 查看 baseline 大小 |
| `atlas version` / `atlas help` | 版本 / 帮助 |

> 退出码约定：`0` = 通过（含 advisory）；`1` = 策略阻断或 `UNKNOWN`（fail closed）；`2` = 用法 / 执行错误。

---

## v0.1 实际实现的能力

### Auto Analyze

- 扫描仓库（尊重默认排除 + `quality.yaml` 的 `exclude`）。
- TypeScript Compiler API 解析 TS/JS：`import` / `export ... from` / 字面量动态 `import()` / `require()` / 导出名。
- 解析相对导入 + **tsconfig `paths` 别名**（演示仓库用了 `@/*`）。
- 以「所在目录」为模块（v0.1 启发式），聚合模块 → 模块、模块 → npm 包的观测边。
- 计算每个函数的 McCabe 圈复杂度、文件 LOC、模块 fan-in / fan-out、语言统计。
- 输出 `project.map.json`、`dependency.graph.json`、`report.md`。

### Auto Assess（Quality Passport）

统一 Finding 模型：`fingerprint`（跨 PR 稳定标识）、`evidence`、`severity`、`blocking`、`freshness`（new / existing）。
支持规则与默认 gate 模式：

| ruleId | 维度 | 默认 | 查什么 |
|---|---|---|---|
| `cycles` | architecture | block | 文件级循环依赖（Tarjan SCC） |
| `boundary` | architecture | block | 文件 import 违反 `architecture.boundaries` 的 glob 规则 |
| `missingInternalImport` | correctness | block | 相对 / 别名导入解析不到文件 |
| `undeclaredDependency` | dependencies | block | import 的 npm 包没有写进 `package.json` |
| `largeFile` | architecture | warn | 文件 LOC 超过阈值 |
| `highComplexity` | architecture | warn | 函数圈复杂度超过阈值 |
| `secret` | security | block | 明显的硬编码密钥模式（输出不含明文） |
| `unusedDependency` | dependencies | warn | `dependencies` 里声明但源码从未 import |
| `moduleWithoutTests` | test-strength | off | 模块没有测试文件（可手动打开） |

- **Verdict**：`PASS` / `PASS_WITH_ADVISORY` / `BLOCKED` / `UNKNOWN`；无源码时是 `UNKNOWN` 而不是 PASS。
- **八维质量模型**在 `assessment.dimensions` 里逐项给出 `checked / partial / not_run` 与摘要；未测项目写入 `unknowns`。
- **Baseline**：`atlas baseline set` 后，存量 findings 标为 `existing` 且不再阻断；`--no-baseline` 可忽略 baseline 重新阻塞。
- 输出 `assessment.json`（可机读）与 `passport.md`（人读）；`gate` 使用同一份结果，保证 assess 与 CI 一致。

### Auto Prompt

- `--module billing`（模块路径 / 唯一短名 / 后缀）或 `--scope "src/orders/**"` 选择生成目标。
- 自动收集上下文：**scope 目标文件 → 直接内部依赖 → 相关测试 → 直接 importer**；行号化；受 `--max-context-chars` 总预算约束，超预算会截断或记入 `omitted`。
- 从配置生成 **INVARIANTS**（边界规则 + 通用约束）、从 `package.json` scripts 生成 **DONE WHEN**（`npm run typecheck` / `npm test` / `npx tsc --noEmit` / `atlas gate .`）。
- 产物：`.autoatlas/tasks/<id>.yaml`、`.autoatlas/prompts/<id>.md`、`.autoatlas/prompts/<id>.context.json`（上下文清单，可审计）。
- 生成的提示词是约束式任务卡：`ROLE / TASK / SCOPE / READ / INVARIANTS / DONE WHEN / FORBIDDEN / OUTPUT`，可直接粘贴到 Claude Code、Codex、Cursor 等 agent。

---

## 还没有做的（v0.1 的诚实边界）

这些在 `assessment.unknowns` 里也会标出来，**不会伪装成"通过"**：

- **不会调用模型改代码**：`prompt` 只生成提示词，需要你贴给外部 agent；内置 AI 执行器尚未实现。
- **没有 Atlas Studio 画布**：图形化结构重做（拖拽 → ArchOp → 任务 DAG）还只是设计规格。
- **没有 GitHub Action / PR 集成 / SARIF**：目前 `atlas gate` 可在任意 CI 里作为 CLI 调用（退出码已就绪）。
- **没有真正执行 build / typecheck / tests / coverage / mutation / SAST / SCA / license 扫描**；当前只做静态检查，这些项目被标记为未测量。
- 依赖检查只覆盖声明 / 未声明 / 未使用；**没有在线 registry 存在性、CVE、许可证、仿冒包检查**。
- 只有 TypeScript / JavaScript；**没有**服务层 / 运行时 / 配置依赖图，没有 Python / Go 适配。
- **没有 MCP / LSP / VS Code 扩展 / GitHub App** 接入。
- 没有 Atlas Studio 里描述的固定手势与 ArchOp 编译器；`Auto Rewrite` / `Auto Scaffold` / `Auto Host` 尚未实现。

---

## 产物与环境

```
<repo>/.autoatlas/
  quality.yaml              # 你提交的策略（init 生成，可手改）
  project.map.json          # Auto Analyze 事实地图
  dependency.graph.json     # 模块 + 包两层依赖图（边带 file:line 证据）
  report.md                 # 人读分析报告
  assessment.json           # Quality Passport（机读）
  passport.md               # Quality Passport（人读）
  baseline.json             # baseline fingerprint 集合（若执行过 baseline set）
  tasks/<id>.yaml           # 结构化任务卡
  prompts/<id>.md           # 可直接投喂 agent 的提示词
  prompts/<id>.context.json # 上下文清单（包含/省略及字符数）
```

阈值、边界规则与 gate 模式写到 `.autoatlas/quality.yaml`；格式见 `examples/demo-repo/.autoatlas/quality.yaml`。

---

## 演示仓库里故意埋的问题

| 位置 | 问题 | 期望 |
|---|---|---|
| `src/billing/invoice.ts` → `src/auth/internal/session.ts` | 直接依赖 auth 内部实现，违反 boundary | `boundary` blocker |
| `src/billing/invoice.ts` ↔ `src/orders/order.ts` | 类型反向引用 + `createInvoice` 调用形成循环 | `cycles` blocker |
| `src/ai/review.ts` import `ai-magic-review` | 包不在 `package.json`（类似 AI 幻觉依赖） | `undeclaredDependency` blocker |
| `src/billing/complexity.ts` `classifyInvoice` | 圈复杂度 41（阈值 15） | `highComplexity` advisory |
| `src/legacy/giant.ts` | 414 行（阈值 400） | `largeFile` advisory |

`src/orders/order.ts` 使用 `@/shared/result` 验证 tsconfig `paths` 别名解析。

---

## 测试与验证

```powershell
npm test
```

当前 11 个测试通过（Node test runner + tsx）：

- `test/analyze.test.ts`：模块 / 相对导入 / tsconfig 别名 / 包边聚合。
- `test/assess.test.ts`：3 blocker + 2 advisory 的确定结果；baseline 幂等；指纹确定性；密钥检测不泄露明文；空仓库为 `UNKNOWN`。
- `test/prompt.test.ts`：任务卡章节、依赖上下文、测试文件、INVARIANTS、token 预算、拒绝缺 goal/scope。
- `test/cli.test.ts`：`init → analyze → assess → gate(block) → prompt → baseline set → gate(pass)` 端到端 + 未知命令退出码。

---

## 工程结构

```
AutoAtlas/
  src/
    cli.ts                 # atlas CLI（init / analyze / assess / gate / prompt / baseline）
    types.ts               # 共享数据契约
    version.ts
    core/
      util.ts              # 文件遍历、路径、hash、语言识别
      config.ts            # quality.yaml 加载 / 默认值 / 模板
      tsgraph.ts           # TS Compiler API：imports/exports/complexity + 解析器
      analyze.ts           # Auto Analyze
      graph.ts             # Tarjan SCC 循环检测、反向可达
      assess.ts            # Auto Assess + Quality Passport + baseline
      prompt.ts            # Auto Prompt 任务卡 / 提示词编译器
  test/                    # Node test 套件
  examples/demo-repo/      # 故意含缺陷的演示仓库
  PRODUCT_PLAN.md          # 产品总方案（含 v0.2 Atlas Studio、v0.3 质量/CI/连接）
  ATLAS_STUDIO_SPEC.md     # 图形化结构重做规格
  QUALITY_CI_INTEGRATION_SPEC.md  # 质量模型 / CI / IDE / Harness 连接规格
  README.md
```

---

## 下一步（按依赖顺序）

1. **Gate → Fix Prompt**：失败时自动生成修复提示词，回灌 Auto Rewrite。
2. **CI 形态**：把 `atlas gate` 包成 GitHub Action（Checks API 注释、PR 摘要、SARIF、required check）。
3. **Auto Link**：`atlas mcp`（MCP server：取图 / 取护照 / 生提示词 / 跑 gate）、LSP、VS Code 扩展。
4. **真实执行器**：接模型在隔离 worktree 里改代码 + 验证 + 重试；Atlas Studio 的 ArchOp → DAG → Prompt 编译。
5. **完整检查**：执行 build / typecheck / tests / coverage / mutation；接入 Semgrep CE、Gitleaks、OSV-Scanner、Trivy、Syft 等；在线包存在性检查。
6. **Atlas Studio 画布**：模块拖拽、依赖规则边、锁定接口、编译计划。
