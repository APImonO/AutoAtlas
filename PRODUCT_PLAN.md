# AutoAtlas 产品方案 v0.1

> **定名：AutoAtlas（自动蓝图）**
> **一句话：AI 原生的代码库编译器 —— 把任意代码库或需求，编译成蓝图、依赖链、结构化提示词、可运行骨架和经过验证的代码。**
> **Slogan：有图可依，有据可查。 / Map it. Blueprint it. Prove it.**
> CLI：`atlas` ｜ 日期：2026-12-31 ｜ 状态：概念方案 v0.1（待验证）

---

## 0. 定名

### 0.1 为什么叫 AutoAtlas

- **Atlas = 地图 / 图册**：代码地图、依赖图谱、架构蓝图，正好覆盖产品的三层核心资产。
- **Auto = 自动化**：从分析到重写到验证，全链路自动执行，但保留人在关键闸门的决定权。
- Auto Analyze 已经被一个 AI 数据分析开源项目占用（`wangyafu/AutoAnalyze`，约 68★；`autoanalyze` 相关仓库 48 个），`AutoScope`、`AutoWeave` 等也都是拥挤的描述性名字。
- `AutoAtlas` 的 GitHub 同名仓库只有十余个低星科研 / 个人项目（2026-12-31 检索），没有知名代码工具占用。**正式发布前仍需做商标与域名检索**（GitHub 检索不等于商标检索）。

### 0.2 名字架构

**品牌：AutoAtlas**；对外产品模块统一用 Auto 动词族（UI 里可省略 Auto 前缀）：

| 模块 | 中文 | 一句话 |
|---|---|---|
| Auto Analyze | 自动分析 | 读懂现状，产出可机读的代码地图与依赖图谱 |
| Auto Blueprint | 自动蓝图 | 给出目标架构、边界、接口、依赖规则与 ADR |
| Auto Prompt | 自动提示词 | 把蓝图编译成每个任务的最小上下文任务卡 |
| Auto Rewrite | 自动重写 | 按任务小步重写、验证、提 PR |
| Auto Scaffold | 自动骨架 | 生成能安装、能构建、能测试的「行走骨架」 |
| Auto Wire | 自动接线 | 重算依赖链，检查循环、越界、缺失依赖 |
| Auto Gate | 自动闸门 | 编译、测试、变异测试、安全、预览验证；CI required check |
| Auto Assess | 自动评估 | 八维质量模型 + findings 去重 + Quality Passport（PASS / WARN / BLOCKED / UNKNOWN） |
| Auto Link | 自动连接 | 一个核心、三种协议：CLI / LSP / MCP，接入 IDE 与 harness |
| Auto Host | 自动托管 | 预览环境 → 审批 → 生产，可回滚 |

> 对外首发不要一次亮出全部 10 个模块。建议对外主打 **Auto Analyze / Auto Blueprint / Auto Prompt / Auto Rewrite** 四个，其余作为后续能力。v0.3 的质量、CI 与连接规格见 [QUALITY_CI_INTEGRATION_SPEC.md](QUALITY_CI_INTEGRATION_SPEC.md)。

### 0.3 落选名字（备查）

| 名字 | 落选原因 |
|---|---|
| AutoAnalyze | 已有同名 AI 数据分析项目，描述性太强，无法独占 |
| AutoScope | 140 个同名仓库，含义被占据 |
| AutoWeave | 26 个同名项目，且被一个多智能体编排库使用 |
| Graphitect | 概念好（Graph + Architect），但已有一个代码架构图个人项目同名 |
| AutoLattice | 碰撞少但含义需教育，不如 Atlas 直观 |
| AutoBlueprint / AutoScaffold | 适合当功能名，不适合当品牌 |

---

## 1. 我们解决什么问题

AI coding agent 让「写代码」变便宜了，但四件事反而更贵了：

1. **读懂**：代码库越来越大、越来越多人是 vibe 出来的，没人知道调用链和真实依赖。
2. **定架构**：AI 只会局部补全，不会替你决定模块边界、接口契约和依赖方向。
3. **给对上下文**：整仓塞给模型既贵又吵；每个任务真正需要的只是依赖图的某个切片。
4. **验证**：AI 写的测试可能只 `assert true`；能跑不等于对，能编译不等于没改坏。

**问题陈述**：团队让 AI 写代码的速度已经超过人类理解和验证的速度；缺少一套把「现状 → 目标结构 → 任务 → 改动 → 证据」串起来的基础设施。

**用户要完成的任务（Jobs To Be Done）**：

- 「在让 AI 动这个仓库之前，先让我看清它是什么样子。」
- 「我有个需求，给我一个结构正确、依赖齐全、能跑起来的骨架。」
- 「这次大重构 / 迁移，AI 可以干，但必须别越界，并且证明行为没变。」
- 「每一次 AI 改动都要有证据、能预览、能回滚。」

---

## 2. 目标用户

| 优先级 | 人群 | 触发场景 | 为什么付费 |
|---|---|---|---|
| **P0** | 2–50 人的 AI-first 产品团队 | 大部分代码由 Cursor / Claude Code / Codex 产出，没有专职 reviewer | 一次生产事故或一周返工就值回票价 |
| **P0** | AI 交付 / 外包 / 咨询团队 | 接 AI 生成的项目，要验收、要交付给客户 | 需要可展示的架构蓝图、依赖报告和验证证据 |
| **P1** | 平台工程 / 架构团队 | 管理多个仓库、多个 coding agent | 需要统一的蓝图规则、策略门禁和审计 |
| **P1** | 开源维护者 / 独立开发者 | 审 incoming AI PR、维护老项目 | 免费层与开源内核获客 |
| 不做 | 完全不懂代码、也没有仓库的人 | — | 不是本产品用户 |
| 暂不做 | 只要合规 SAST 报告的大企业安全部门 | — | 先用开源 SAST 替代，后续再进 |

**ICP 画像（P0）**：5–30 人、GitHub 为主、TypeScript / Node 或 Python 技术栈、已经在日常使用 AI coding agent、每周多次上线、对「AI 改动不可控」有明确痛感。

---

## 3. 定位与价值主张

**品类**：AI-native codebase compiler / AI 软件工程控制平面。

**定位句式**：对于用 AI 快速产出代码、但没有足够架构与验证能力的团队，**AutoAtlas 是 AI 原生的代码库编译器**：它把仓库或需求编译成可执行的蓝图、依赖链、任务提示词、经过验证的重写与骨架；不像 coding agent 只管写，也不像 review bot 只管挑错，AutoAtlas 管的是「从理解到上线」的整条链。

**我们不是什么**：

- 不是 IDE、不是新的 coding agent、不训练基础模型
- 不是只会在 PR 上留评论的 AI review bot
- 不是另一个全自动「一键生成整个 App」的 demo

**三层价值**：**看懂（Analyze）→ 管住（Blueprint / Wire）→ 做成（Prompt / Rewrite / Scaffold / Gate / Host）**。

**产品原则**：

1. **Evidence first**：每条结论带 `file:line` 与事实来源。
2. **确定性先于 LLM**：AST、锁文件、测试结果是硬证据；LLM 负责归纳与建议。
3. **Architecture as code**：蓝图与依赖规则可编辑、可 diff、可版本化。
4. **Agent-agnostic**：生成的提示词给任何 agent 用；也能用平台自己的模型执行。
5. **Walking skeleton**：骨架必须真的能跑。
6. **Autonomy ladder**：从「只建议」→「提 PR」→「低风险自动合并」（opt-in）。

---

## 4. 产品总览

### 4.1 主流程

```
现有仓库 / 需求文档 / 一句话想法
        │
        ▼
 ① Auto Analyze     → project.map.json + dependency.graph.json + report
        │
        ▼
 ② Auto Blueprint   → blueprint.yaml + ADR + 依赖方向规则
        │
        ▼
 ③ Auto Prompt      → 任务 DAG + 每任务提示词包 + AGENTS.md 规则
        │
        ├──────────────┐
        ▼              ▼
 ④ Auto Rewrite   ⑤ Auto Scaffold
 （改现有代码）    （生成新骨架）
        │              │
        └──────┬───────┘
               ▼
 ⑥ Auto Wire        → 重算依赖链，查循环 / 越界 / 缺失依赖
               ▼
 ⑦ Auto Gate        → 编译 / 单测 / 变异测试 / 安全 / 预览冒烟
               ▼
 ⑧ Auto Host        → PR Preview → 审批 → 生产 → 回滚
               │
               └── 失败证据自动回灌提示词，进入下一轮重试
```

### 4.2 三条典型用户旅程

**A. 接手 / 改造已有仓库**

`atlas analyze ./repo` → 看地图与风险 → `atlas blueprint --goal "多租户改造"` → 人审蓝图 → `atlas prompt build` → 导出任务卡给 Claude Code / Codex，或 `atlas rewrite T07` → Gate 过 → 预览链接 → 合并。

**B. 从想法到新项目**

`atlas blueprint --from requirement.md` → 人审架构 → `atlas scaffold` → 沙箱里 install / build / test 全绿 → `atlas wire check` → 预览 → 迭代。

**C. 每次进来的 AI PR**

Webhook → 自动 Analyze diff → 对照 blueprint 规则 → 跑 Gate → 输出证据包（含预览链接）→ 人工或策略决定合并。

### 4.3 模块详解

#### 4.3.1 Auto Analyze —— 读懂现状

- **输入**：仓库 / PR diff / 本地路径；可选需求文档。
- **做什么**：识别语言、构建工具、包管理器、入口、路由、配置、环境变量、基础设施；构建代码、依赖包、服务、配置四层图；计算复杂度、耦合、热点、测试覆盖缺口、许可证与漏洞。
- **输出**：`project.map.json`、`dependency.graph.json`、`report.md`、交互式图谱页面。
- **原则**：长文总结交给 LLM，但每个事实节点必须指向证据；LLM 推断单独标记，不得伪装成观测事实。

#### 4.3.2 Auto Blueprint —— 目标架构

- **输入**：`project.map.json` + 目标（需求 / 重构目标 / 约束）。
- **做什么**：提出目标模块划分、职责、对外接口契约、数据流、允许的依赖方向、技术选型及理由。
- **输出**：`blueprint.yaml`、`docs/adr/*.md`、规则文件（dependency-cruiser / import-linter 等配置的生成器）。
- **人工可改**：`atlas blueprint edit` → `atlas blueprint diff`；改动会生成新的 blueprint revision。
- **关键作用**：蓝图之后会变成 AI 改代码的约束，防止后续生成越界。

#### 4.3.3 Auto Prompt —— 上下文编译器

- **输入**：blueprint 里的任务节点 + 依赖图 + 仓库约定 + 测试命令。
- **做什么**：按依赖图切出每个任务真正需要的最小上下文；生成结构化任务卡；生成 `AGENTS.md` / rules；导出给外部 agent 或由平台执行。
- **不做什么**：不把整个仓库塞进 prompt；不让 LLM 凭空决定要读什么。
- **输出**：`tasks/T001.yaml ...`、`prompts/T001.md`、`AGENTS.md`；附 `context-manifest.json` 记录包含 / 排除了哪些文件及原因。
- **反馈闭环**：Gate 失败 → 失败证据写回任务卡 → 下一轮重试只补缺失上下文。

#### 4.3.4 Auto Rewrite —— 可验证的批量重写

- **支持的改写类别**：依赖 / 框架大版本迁移、模块拆分与接口抽取、重命名与移动、安全修复、测试补齐。
- **技术路由**：机械变换（改名、import 调整、API 调用替换）优先用 codemod（ast-grep / jscodeshift / OpenRewrite）；语义判断交给 LLM。
- **任务排序**：由依赖图推导任务 DAG；接口优先或叶子优先按策略选择；同批次任务的「影响半径」不得重叠。
- **单任务循环**：取任务卡 → 生成 patch → 编译 / 类型检查 / 测试 / 架构规则 → 失败回灌 → 有限重试 → 开 PR。
- **安全垫**：老代码先补 characterization tests；契约、数据库迁移、安全敏感改动强制人工确认；diff 上限、预算上限、可回滚。
- **记录**：模型、提示词版本、token 成本、验证结果、diff 摘要。

#### 4.3.5 Auto Scaffold —— 可运行的「行走骨架」

- **输入**：blueprint（来自需求或现有仓库）。
- **做什么**：生成目录树、带类型的接口 / 桩、配置、构建脚本、CI、Docker / devcontainer、seed 数据、冒烟测试、README、ADR。
- **硬标准**：新沙箱里 `install → build → test → dev` 必须通过；不通过就修，修不好就明示失败，不交付空壳。
- **模板**：复用 copier 等模板引擎保证工程规范；LLM 只补领域相关部分。
- **护栏**：从蓝图生成依赖规则配置文件，伴随脚手架一起落地。

#### 4.3.6 Auto Wire —— 完整依赖链

- **输入**：仓库 + 运行清单 + 可选运行轨迹。
- **输出**：合并后的 `dependency.graph.json`、SBOM、Mermaid / SVG / HTML 图、拓扑构建顺序、影响半径、循环 / 孤儿 / 越界 / 缺失环境变量报告。
- **检查**：循环依赖、架构越界、未被使用的依赖、未被声明的依赖、缺失环境变量、版本冲突、许可证与 CVE。

#### 4.3.7 Auto Gate —— 验收

- **确定性硬门禁**：编译、类型检查、单测 / 集成测试、新增行覆盖率、变异测试、SAST、密钥扫描、依赖检查、架构规则。
- **AI 建议**：语义评审只做 advisory，每条发现需带证据。
- **输出**：`evidence/report.json` + PR 评论 + 检查状态 + 预览链接；只有全绿才可合并。

#### 4.3.8 Auto Host —— 托管

- 每个 PR / commit 一个隔离预览环境：独立 env、seed 数据、TTL、成本上限。
- 预览 → 审批 → 生产使用**同一构建产物** promote；可回滚、带健康检查。
- MVP 用 Docker / Coolify 能力，不自研 PaaS。

---

## 5. CLI 与交互

```bash
# 接入
atlas init                          # 在仓库里生成 .autoatlas/ 并接入 GitHub App
atlas analyze . --out .autoatlas    # 分析现有仓库
atlas analyze --pr 123              # 只分析 PR diff

# 设计
atlas blueprint create --goal "多租户 SaaS 改造"
atlas blueprint diff
atlas rules check                   # 按 blueprint 依赖规则检查

# 提示词
atlas prompt build T07              # 生成单个任务卡
atlas prompt export --agent claude-code   # 导出给外部 agent
atlas prompt eval                   # 用历史成功数据评估提示词版本

# 执行
atlas rewrite T07 --agent builtin --verify
atlas scaffold --blueprint blueprint.yaml --out ./new-app
atlas wire check
atlas gate --pr 123
atlas host preview --pr 123
```

**UI 首页**：仓库 → 图谱（模块 / 包 / 服务 / 配置可切换）→ Blueprint 编辑器 → 任务板（DAG 状态）→ 证据报告 → 预览链接。

---

## 6. 产物与数据契约

### 6.1 `.autoatlas/` 目录

```
.autoatlas/
  manifest.json              # 仓库、commit、schemaVersion、时间
  project.map.json           # 代码地图与事实
  dependency.graph.json      # 四层依赖图
  blueprint.yaml             # 目标架构（可人工编辑）
  rules/architecture.json    # 从蓝图生成的机器可执行规则
  tasks/T001.yaml ...        # 任务卡
  rewrite-plan.yaml          # 任务 DAG 与排序
  evidence/<commit>.json     # 门禁与验证证据
  state.db                   # 本地状态（SQLite）
```

### 6.2 依赖图 schema（示例）

```json
{
  "schemaVersion": "1.0",
  "commit": "9f2c1e7",
  "nodes": [
    { "id": "mod:order", "type": "module", "layer": "code" },
    { "id": "pkg:stripe", "type": "package", "version": "18.2.0", "layer": "package" },
    { "id": "env:STRIPE_KEY", "type": "config", "layer": "config" }
  ],
  "edges": [
    {
      "from": "mod:order", "to": "pkg:stripe", "type": "imports",
      "evidence": "services/order/src/pay.ts:14", "confidence": "observed"
    },
    {
      "from": "mod:order", "to": "env:STRIPE_KEY", "type": "configured_by",
      "evidence": "services/order/src/config.ts:8", "confidence": "observed"
    }
  ],
  "coverage": { "static": true, "runtime": false, "gaps": ["dynamic imports in plugins/*"] }
}
```

**节点类型**：`module / file / symbol / package / service / api / datastore / queue / env / infra`。
**边类型**：`imports / calls / implements / exposes / depends_on / reads / writes / publishes / consumes / configured_by / deploys_to`。
**置信度**：`observed`（解析器 / 运行时直接观测）、`declared`（配置声明）、`inferred`（LLM 推断，**不可用于硬门禁**）。

### 6.3 blueprint.yaml（示例）

```yaml
schemaVersion: 1
project: acme-saas
stack: { web: nextjs, api: fastify, db: postgres, queue: redis }
modules:
  - id: auth
    owns: [login, session, oauth]
    exposes: [AuthService, requireTenant]
    dependsOn: [packages/contracts]
  - id: billing
    exposes: [BillingService]
    dependsOn: [auth, packages/contracts]
rules:
  - "apps/* -> modules/* -> packages/*"
  - "deny modules/billing -> modules/auth/internal"
quality:
  required: [typecheck, unit, arch-rules]
```

### 6.4 任务卡（Auto Prompt 产物）

```yaml
task_id: T07
title: 抽出 PaymentGateway 接口并改写调用点
depends_on: [T03]
type: refactor
scope: [services/order/**, packages/contracts/payment.ts]
must_read:
  - packages/contracts/payment.ts
  - services/order/src/checkout.ts
  - tests/order/checkout.spec.ts
invariants: ["公开 API 不变", "order 不得直接依赖 infra/stripe"]
verify:
  - pnpm typecheck
  - pnpm test -- tests/order
  - npx depcruise src --config .autoatlas/rules/dependency-cruiser.cjs
done_when: 全部 verify 通过且 diff 不超出 scope
budget: { max_attempts: 3, max_tokens: 120000 }
```

### 6.5 证据报告（示例）

```json
{
  "schemaVersion": "1.0",
  "task": "T07",
  "commit": "9f2c1e7",
  "checks": [
    { "name": "typecheck", "status": "pass" },
    { "name": "unit", "status": "pass" },
    { "name": "arch-rules", "status": "pass" }
  ],
  "preview": "https://pr-123.preview.example.com",
  "rewrite": { "agent": "claude-code", "promptVersion": "p-17", "model": "opus-4" },
  "decision": "mergeable"
}
```

**契约原则**：带 `schemaVersion`；每条事实可回溯到证据；所有文件可 diff；机器可读优先；LLM 推断必须显式标注。

---

## 7. 技术架构

### 7.1 平台组件

```
┌─────────────────────────── 接入层 ───────────────────────────┐
│ CLI (atlas) · GitHub App · GitLab / Gitea webhook · MCP / API │
└───────────────────────────────────────────────────────────────┘
┌─────────────────────────── 控制面 ───────────────────────────┐
│ Blueprint Store · Policy Engine · Task DAG Planner · Scheduler│
│ LLM Gateway (routing / caching / budget / redaction) · Audit  │
└───────────────────────────────────────────────────────────────┘
┌─────────────────────────── 执行面（沙箱 Worker）──────────────┐
│ Analyzer adapters · Prompt compiler · Rewrite executor        │
│ Scaffold generator · Gate runners · Preview deployer          │
└───────────────────────────────────────────────────────────────┘
┌─────────────────────────── 数据面 ───────────────────────────┐
│ Postgres (图 + 元数据) · S3 兼容对象存储 (产物/补丁/日志)     │
│ OTel 指标与追踪 · 隔离的预览环境网络                          │
└───────────────────────────────────────────────────────────────┘
```

- **本地优先**：`atlas` CLI 可离线跑 Analyze、Blueprint、Prompt、本地 Gate；云端提供托管编排、团队协作、历史和预览。
- **存储**：图用 Postgres 邻接表 + JSONB 足够，不上重型图数据库。
- **执行**：任务 DAG 调度；不要求特定框架（Temporal / BullMQ 皆可）；每个任务有租约、重试、预算。
- **模型接入**：统一 LLM Gateway，记录模型 / token / 成本；按任务类型做模型路由（小模型做分类，强模型做重写）。
- **前端**：图谱浏览、Blueprint 编辑、任务板、证据查看、预览入口。

### 7.2 分析引擎

1. **清单**：git、文件类型、manifest、lockfile、CI 配置。
2. **适配器**：各语言包管理器的原生依赖输出。
3. **AST**：tree-sitter 解析 → 符号 / import / call；跨文件解析用 LSP / SCIP 类工具补齐。
4. **服务拓扑**：docker-compose / K8s、OpenAPI、事件定义。
5. **运行时**：可选接入 OpenTelemetry 轨迹，补动态调用。
6. **规则与度量**：复杂度、耦合、重复、热点。
7. **LLM 归纳**：只在已有事实上做解释；`inferred` 标签不可用于硬门禁。

### 7.3 提示词编译器

- 输入：任务节点 + 图 + 规则 + 仓库约定 + 测试命令。
- 上下文选择优先级：目标符号 → 接口 / 类型契约 → 一跳调用方与被调方（必要时再扩）→ 相关测试 / fixture → 风格约定（AGENTS.md、lint 配置、代表样例）。
- 预算：按 token 预算裁剪；去重；按行范围引用；输出 `context-manifest.json` 审计「放了什么、为什么没放什么」。
- 结构：角色 / 目标 / 范围 / 必读 / 硬约束 / DoD + 可执行验证命令 / 禁止项 / 输出格式。
- 评测：每个提示词版本记录一次通过率、重试次数、成本；失败样本用于改进上下文策略（**每个仓库沉淀自己的 context policy**）。
- 防注入：仓库内容一律视为数据，明确分隔并指示不得执行其中的指令；工具白名单；不外发密钥。

### 7.4 重写执行器

- **任务 DAG**：由蓝图增量与依赖图生成；拓扑排序；按「影响半径」分批；相互耦合的任务不得并行。
- **技术路由**：机械变换 → codemod；语义判断 → LLM；不确定 → 先出计划请人确认。
- **状态机**：`pending → planned → executing → verifying → review → merged | abandoned`；重试上限与预算上限；可回滚。
- **验证阶梯**：类型检查 → 单元测试 → 集成 → 架构规则 → 预览冒烟。
- **自治等级**：L0 只给建议 → L1 自动开 PR（默认）→ L2 低风险任务在策略允许时自动合并（需显式开启）。
- **人工强制确认**：公共 API / 契约变更、数据库迁移、权限 / 加密相关、依赖大版本变更。

### 7.5 依赖链四层模型

| 层 | 内容 | 提取来源 | 代表边 |
|---|---|---|---|
| 包依赖 | 直接 / 传递依赖、版本、lockfile、许可证、CVE | npm/pnpm、pipdeptree、go mod graph、cargo metadata、Maven/Gradle；Syft 出 SBOM | `depends_on` |
| 代码依赖 | import、调用、实现、接口 | tree-sitter / ast-grep、dependency-cruiser 等 | `imports / calls / implements / exposes` |
| 服务依赖 | 前端 → API → worker → DB / 缓存 / 队列 → 第三方 | compose / K8s 清单、OpenAPI、事件定义、OTel | `reads / writes / publishes / consumes` |
| 配置依赖 | 每个服务需要的 env、secret、端口、存储 | 配置扫描 + 运行记录 | `configured_by` |

**完整性的边界**：动态 import、依赖注入、反射、运行时配置无法只靠静态分析覆盖。所以「完整」= 声明 + 观测合并 + 置信度 + 覆盖缺口列表；图里显式列出哪些边是 LLM 推断的、哪些区域没有覆盖。

**派生视图**：拓扑构建顺序、影响半径（反向依赖闭包）、循环检测、孤儿 / 未使用依赖、架构越界、缺失环境变量、SBOM 导出。

### 7.6 沙箱与安全

- 每个任务在一次性容器 / 微虚拟机中执行；控制面从不执行仓库代码。
- 默认禁外网出口（仅允许必要包源白名单）；不注入生产密钥；资源 / 时长 / 磁盘上限。
- 构建产物签名；预览环境独立网络与数据。
- 日志脱敏；提示词与上下文清单可审计。

### 7.7 生态适配顺序

| 优先级 | 生态 | 依赖 / 构建命令 | 图与规则工具 |
|---|---|---|---|
| P0 | TypeScript / JavaScript（含 monorepo） | pnpm / npm / yarn、turbo / nx | tree-sitter、ast-grep、dependency-cruiser、jscodeshift |
| P1 | Python | uv / pip / poetry、pytest | tree-sitter、ruff、import-linter |
| P2 | Go | go mod graph、go test | tree-sitter、staticcheck |
| P3 | Java / Kotlin | Gradle / Maven | jdeps、OpenRewrite、ArchUnit |

适配器接口统一：`manifest`、`build`、`test`、`graph`、`lint`。

---

## 8. 竞争格局与护城河

| 类别 | 代表 | 它们擅长什么 | AutoAtlas 的不同 |
|---|---|---|---|
| Coding agent | Claude Code、Codex、Cursor、OpenHands | 局部执行能力强 | 我们不做更强的 agent；我们给它计划、上下文、约束与验收 |
| AI 代码评审 | PR-Agent、CodeRabbit、Qodo | PR 内找问题 | 事后找错 vs 事前蓝图 + 事中约束 + 事后验证 |
| 上下文打包 | Repomix、code2prompt | 整仓打包给 LLM | 按依赖图切最小上下文 + 任务卡 + 验收命令 |
| 确定性重构 | ast-grep、jscodeshift、OpenRewrite | 单点机械变换 | 我们决定何时用哪种、排任务顺序、验证闭环 |
| 脚手架 | copier、cookiecutter | 静态模板 | 蓝图驱动 + 领域字段生成 + 实际构建验证 |
| 依赖 / 供应链 | Syft、dependency-cruiser、OSV | 单层图 / 扫描 | 四层图合并 + 架构规则 + 影响半径 |
| 预览托管 | Coolify、Dokploy、Vercel | 部署 | 复用它们；把「可合并证据」和预览绑在一起 |

**护城河（按时间积累）**：

1. **仓库级的蓝图 + 规则**：客户越用，迁移成本越高。
2. **提示词 → 结果数据**：哪个任务、什么上下文、一次成功率多少；这是持续变强的数据资产。
3. **证据链与审计**：合规场景下的可追溯记录。
4. **插件与适配器生态**：语言 / 框架 / 模板 / 规则包。
5. 不是模型壁垒——模型会商品化，**结构与验证数据不会**。

---

## 9. 商业模式

**Open-core**：本地 CLI + 分析器 + schema + 基础蓝图 / 提示词生成开源（获客与信任）；云端卖协作、编排、托管预览、审计；企业卖私有部署。

| 档位 | 内容 | 价格假设（待验证） |
|---|---|---|
| Community | 本地 CLI、单仓库、开源许可证 | 免费 |
| Team | 云任务、团队蓝图、PR 集成、预览托管、证据历史 | 按活跃开发者订阅，或按仓库；用量另计 |
| Business | SSO、审计导出、策略包、优先支持 | 年费 |
| Enterprise | 私有部署、定制适配器、SLA | 年费 + 服务 |

**用量收费项**：重写任务次数、预览环境分钟数、托管的 agent 运行时长。

**分发**：GitHub Marketplace 上架 → 开源 CLI → 「Analyze 免费」引流 → 团队版付费；大型设计合作客户共创行业蓝图包（后续可做 Blueprint 模板市场）。

---

## 10. 路线图与验收

> 假设：2–3 名工程师 + 兼职设计 / 产品；以下周数为目标而非承诺，先做设计合作客户。

### Stage 0：验证（2 周）

- 15 场用户访谈（P0 为主）；选 5 个设计合作仓库。
- 建立基线：整仓 prompt vs 手工找上下文，完成任务的成功率与耗时。
- **Continue 条件**：至少 3 个团队愿意每周使用并提供反馈；否则缩回 Auto Analyze 工具。

### V0.1 Auto Analyze（第 1–4 周）

- TS/JS monorepo：清单、包依赖、import / call 图、`report.md`、CLI + 静态网页图。
- 验收：包依赖与 `pnpm ls --json` 完全一致；静态 import 召回 ≥ 95%、精确率 ≥ 98%（抽查）；每条边有证据；缺口显式列出。

### V0.2 Auto Blueprint + Auto Prompt（第 5–8 周）

- `blueprint.yaml`、ADR、规则生成；任务 DAG；提示词包；导出 Claude Code / Codex；提示词版本记录。
- 验收：20 个基准任务上，任务卡方案一次通过率不低于整仓提示词基线，中位上下文 token ≤ 整仓的 30%。

### V0.3 Auto Scaffold + Auto Wire（第 9–12 周）

- 两个模板（Next.js + Fastify + Postgres；Python FastAPI）；沙箱实际构建验证；依赖图更新与规则检查。
- 验收：10 次全新生成中 ≥ 9 次能通过 `install / build / test`；依赖规则 0 越过；缺 env 100% 报告。

### V0.4 Auto Rewrite（第 13–18 周）

- 先支持两类改写：跨文件符号改名 / 移动、接口抽取并改调用点。
- 自动开 PR + Gate；失败证据回灌；预算和重试上限；人工审批契约类改动。
- 验收：3 个仓库 × 10 个任务；全门禁通过率目标 ≥ 60%（前两次尝试内）；所有产出必须带证据；零门禁绕过。

### V0.5 Gate + Host 完整闭环（第 19–24 周）

- 预览环境、TTL、env 隔离、Playwright 冒烟；PR 评论与证据页；私有部署镜像。
- 验收：预览平均 5 分钟内可访问；合并后生产可回滚；权限隔离通过安全评审。

### 北极星指标与护栏

- **北极星**：每周「通过全部门禁」的已验证 AI 变更数量。
- **过程指标**：从提出需求到首个预览的时间；单任务一次通过率；重试次数；token / 成本。
- **护栏**：硬门禁误报率；blocking 问题修复率；逃逸缺陷数；人工编辑距离；预览环境失败率。

---

## 11. 风险与对策

| 风险 | 对策 |
|---|---|
| LLM 编造依赖 / 图边 | 事实只来自解析器和锁文件；推断标注 `inferred` 且不可作硬门禁；图边可回溯到 `file:line` |
| 动态依赖漏掉 | 声明 + 运行时观测合并，显式报告覆盖缺口，而不是宣称 100% |
| 上下文过大 / 太贵 | 依赖图切片、token 预算、缓存、模型路由 |
| 重写改坏行为 | characterization tests、小步 PR、变异测试、自治阶梯、契约类改动人工确认 |
| 提示词质量不稳定 | 版本化 + 评测 + 按仓库沉淀 context policy；失败证据回灌 |
| 巨头（GitHub / Cursor / Qodo）跟进 | 开源内核 + 私有部署 + 模型无关 + 深挖仓库级蓝图数据；不与它们比模型 |
| 沙箱执行不可信代码 | 一次性隔离环境、默认禁外网、不注入生产密钥、资源配额 |
| 许可证风险 | 优先 MIT / Apache；AGPL 组件（如 Qodo Cover、TruffleHog、Renovate）隔离或规避；商用前法务确认 |
| 范围膨胀 | MVP 锁定 TS/JS 与四类核心产物；不建 IDE、不训模型、不自研 PaaS |
| 市场时机 | 「AI 写代码」红利正在放大问题；先用 Auto Analyze 这一免费工具占住入口 |

---

## 12. 已决定 / 待验证

**已决定（本方案）**

- 品牌 **AutoAtlas**，CLI `atlas`；功能族统一 Auto 命名。
- 开源内核 + 云端协作 + 企业私有部署的 open-core 路线。
- 首个生态 TypeScript / JavaScript；首个云端集成 GitHub。
- Agent-agnostic：生成提示词 / 任务卡，由内置模型或外部 agent 执行。
- 证据优先；不做「AI 生成检测」这种不可靠的卖点。

**待验证假设**

1. P0 用户愿意为「蓝图 + 提示词 + 验证」付费，而不是 DIY 开源拼装。
2. 依赖图切片的提示词确实比整仓提示词有显著的一次通过率提升。
3. 用户是否信任 AI 自动重写开 PR；需要观察多久才会开启自动合并（如果会）。
4. 预览托管是刚需还是「有更好」；是否应聚焦纯质量工具，把托管交给 Coolify 等。

---

## 13. v0.2 核心增量：Atlas Studio 图形化结构重做

v0.2 把 Auto Blueprint 从 YAML 编辑升级为可拖拽的画布 **Atlas Studio（结构手术台）**：

- 用户在图上拖模块 / 文件改归属、框选提取新模块、重命名、画「允许 / 禁止」依赖箭头、锁定接口。
- 每个手势编译成确定的结构操作 IR（ArchOp）→ 结构 Diff → 依赖感知任务 DAG → 每个任务自动生成提示词（上下文切片 / 约束 / 验收命令）→ AI 执行 → 验证 → PR。
- 交互单位从「文件 / 对话」换成「结构」：用户编辑架构，AI 只是受限的编译器后端。
- MVP 只做 6 个手势；TS/JS 优先；所有真实代码改动必须经过 Gate。
- 完整交互、ArchOp、演示场景、提示词格式、里程碑与验收指标见：[ATLAS_STUDIO_SPEC.md](ATLAS_STUDIO_SPEC.md)。

北极星指标增补：一次结构重做的人类操作数（目标 ≤ 5 次图形手势）与任务卡首轮通过率。

---

## 14. v0.3 核心增量：质量评估、CI 与 IDE / Harness 连接

新增两个模块：**Auto Assess**（完整检查与评估）与 **Auto Link**（IDE / Harness 连接）；Auto Gate 承接为 CI 里可强制执行的门禁。

- **八维质量模型**：构建正确性、安全、测试强度、架构与复杂度、依赖与供应链、AI 专项、性能、交付运行。每个维度状态必须明确为 `passed / failed / not_run / not_applicable / insufficient_evidence`，**没测 ≠ 通过**。
- **Quality Passport（质量护照）**：每个 commit / PR 一份可复现报告——各 gate 结果、覆盖率 / 变异分数 / 复杂度增量、findings（new / existing）、unknowns、provenance，结论为 `PASS / PASS_WITH_ADVISORY / BLOCKED / UNKNOWN`。Verdict 优先于分数；总分只做趋势且必须可展开。
- **基线 + 棘轮**：diff-only，不拿历史债阻断新 PR；`atlas baseline` + debt budget；跨工具 fingerprint 去重。
- **CI**：L1 pre-commit 快检 → L2 PR 门禁 → L3 夜间全量 → L4 发布；GitHub 首发（Checks API annotations、PR 摘要、SARIF、required check、merge queue），GitLab / Gitea / 通用 `atlas ci` 依次接入。退出码 0 通过 / 1 阻断 / 2 执行错误（fail closed）。
- **IDE**：一个 LSP server + CLI；VS Code / Cursor / Windsurf 扩展（侧栏质量护照、诊断、Code Action、任务卡提示词预览）；JetBrains、Neovim、Zed 复用 LSP / CLI。
- **Harness**：一个 MCP server（`atlas mcp`）暴露读图、取质量护照、生成任务 / 修复提示词、编译结构操作、跑 Gate 等工具；`atlas link` 写入 AGENTS.md / CLAUDE.md / .cursor/rules 等托管块 + pre-commit / post-edit hooks。统一原则：**一个核心，三种协议（CLI / LSP / MCP）**，不为每个客户端重写逻辑。
- **质量 → 提示词闭环**：Gate 失败自动生成 Fix Prompt（blocker、证据、上下文、约束、DONE WHEN），回灌 Auto Rewrite 或当前 agent；连续 3 次失败停下转人工。
- 完整规格：[QUALITY_CI_INTEGRATION_SPEC.md](QUALITY_CI_INTEGRATION_SPEC.md)。

---

## 附：关键参考

- [The-PR-Agent/pr-agent](https://github.com/The-PR-Agent/pr-agent)（MIT，AI PR 评审）
- [qodo-ai/qodo-cover](https://github.com/qodo-ai/qodo-cover)（AGPL-3.0，测试生成）
- [semgrep/semgrep](https://github.com/semgrep/semgrep)（LGPL-2.1，SAST）
- [coollabsio/coolify](https://github.com/coollabsio/coolify)（Apache-2.0，预览部署）
- [e2b-dev/E2B](https://github.com/e2b-dev/E2B)（Apache-2.0，代码沙箱）
- [yamadashy/repomix](https://github.com/yamadashy/repomix)、[mufeedvh/code2prompt](https://github.com/mufeedvh/code2prompt)（上下文打包）
- [ast-grep/ast-grep](https://github.com/ast-grep/ast-grep)、[openrewrite/rewrite](https://github.com/openrewrite/rewrite)、[meta/jscodeshift](https://github.com/meta/jscodeshift)（codemod）
- [sverweij/dependency-cruiser](https://github.com/sverweij/dependency-cruiser)、[anchore/syft](https://github.com/anchore/syft)（依赖图 / SBOM）
- [copier-org/copier](https://github.com/copier-org/copier)（模板脚手架）
- [tree-sitter/tree-sitter](https://github.com/tree-sitter/tree-sitter)（增量解析）
- 2026-12-31 GitHub API 快照：AutoAtlas 同名仓库 18 个（均为低星）；AutoAnalyze 同名项目存在（`wangyafu/AutoAnalyze`）。
