# Atlas Studio —— 图形化结构重做规格 v0.1

> 所属：AutoAtlas v0.2 核心增量 ｜ 日期：2026-12-31
> **主张：把架构重做从「写代码 / 写提示词」降维成「在图上改结构」。**

---

## 1. 它凭什么超越现有项目

不是把功能列表做长，而是**换掉交互单位**：现有工具的单位是「文件 / 行 / 对话 / diff」，Atlas Studio 的单位是**模块、接口、依赖、层**。

| 现有最强形态 | 代表 | 结构性局限 | Atlas Studio 的改变 |
|---|---|---|---|
| Coding agent | Claude Code、Codex、Cursor、OpenHands | 靠对话和文件级 patch；目标架构留在用户脑子里，一致性靠运气 | 目标架构**显式画出来**，由编译器保证所有任务朝同一目标收敛 |
| AI 代码评审 | PR-Agent、CodeRabbit、Qodo | 事后、逐条、文本反馈 | 事前约束进蓝图 → 事中写进每条提示词 → 事后闸门验收 |
| 依赖图 / 架构图工具 | dependency-cruiser、各类图谱 | 只读可视化 | 图是**可编辑的目标状态**，拖动即生成结构化变更 |
| IDE 重构 | JetBrains、ts-morph | 单步精确但操作碎、跨语言难组合 | 多步结构操作组合成任务 DAG，机械部分用 codemod，语义部分交 AI |
| codemod 工具 | ast-grep、jscodeshift、OpenRewrite | 批量、确定，但要会写规则 | 用户只做手势，系统自己决定何时用 codemod / 何时用 LLM |
| 脚手架 | copier、cookiecutter | 模板一次性生成 | 蓝图驱动 + 已有仓库的结构改造 |

**一句话：别人让 AI 写代码；我们让用户直接编辑架构，把 AI 降级成「编译器后端」。**

**「超越」只在可量化的轴上成立**（否则只是换个说法）：

- 一次结构重做的**人类操作数**：从几十条提示词 / 手改几十个文件 → **≤ 5 次图形手势 + 一次确认**。
- **首轮通过率**：依赖图切片的任务卡 vs 整仓提示词，同一批任务对比。
- **安全性**：所有 PR 必须过类型检查、测试、架构规则；越界改动为 0；可回滚。

真正的护城河不是画布（画布开源组件就能搭），而是下面的 **结构变更 IR + 结构 Diff 编译器 + 提示词编译器 + 每次成功的反馈数据**。

---

## 2. 一句话用户故事

> 「我要把 checkout 里的支付逻辑拿出来，做成独立 payment 模块；order 不许再直接 import Stripe。  
> 我把这两块拖一拖、画一条禁止线，点『编译』——提示词它自己生成，AI 去改，测试和预览告诉我能不能合。」

**三步体验**：

1. **导入即出图**：Auto Analyze 生成现状架构图（模块聚合视图）+ 系统给一份「建议蓝图」。
2. **拖一拖**：拖文件 / 模块改归属、画一条允许或禁止的依赖箭头、锁定接口、重命名。
3. **点「编译」**：系统生成结构变更清单 → 任务 DAG → 每个任务的提示词 → 点「让 AI 改」或导出给 Claude Code / Codex。

---

## 3. 界面（Atlas Studio）

```
┌────────────────────────────────── AutoAtlas Studio ──────────────────────────────────────┐
│ repo: acme/app   branch: main    [现状] [目标] [差异]      ↶ Undo  ↷ Redo    [编译计划]   │
├───────────┬────────────────────────────────────────────────────┬──────────────────────────┤
│ 结构工具   │                架构画布（可拖拽）                      │ Inspector / 提示词        │
│           │                                                    │ 已选: billing            │
│ ＋ 模块    │  ┌──────── apps/web ─────────┐                     │ 待执行结构变更             │
│ ◻ 接口    │  │ pages/   components/      │                     │ 1. 移动 12 个文件 → payment│
│ → 允许边   │  └──────────┬────────────────┘                     │ 2. 禁止 billing → auth.int │
│ ⊘ 禁止边   │             │ 允许                                 │ 3. 抽取 PaymentGateway     │
│ 🔒 锁定    │  ┌──────────▼─────┐    ⚠ billing → auth.internal    │                          │
│           │  │   billing      │◄────────── 点击修复             │ 生成的任务: T01 … T05      │
│           │  └──────┬─────────┘        ┌──────────────┐        │ [查看提示词]   [运行 AI]    │
│           │         │ 允许             │    auth       │        │                          │
│           │  ┌──────▼────────┐         └──────────────┘        │ 影响: 23 文件 · 风险 中     │
│           │  │  contracts    │                                 │ [编译] [只导出提示词]      │
│           │  └───────────────┘                                 │                          │
├───────────┴────────────────────────────────────────────────────┴──────────────────────────┤
│ 待确认操作: 移动 payment adapter → modules/payment  |  禁止 order → stripe   [撤回] [清空]  │
└──────────────────────────────────────────────────────────────────────────────────────────┘
```

**画布设计要点**

- **模块级聚合 + 渐进展开**：默认看到 apps / modules / packages / services；点击展开到文件、符号；避免大仓一上来就是一万条线。
- **三态视图**：现状（实线）／目标（绿 = 新增允许、红虚线 = 待断开、黄 = 违规）／差异。
- **边是聚合的**：A→B 显示为一条边并标注调用数；展开后看到具体 import。
- **所有待办操作可撤销**：右侧显示自然语言的操作列表（不是 YAML 编辑器）。
- **编译前零代码改动**：画布只改「目标模型」；点编译并确认后才进入 AI 执行。
- **提示词可见**：每个任务点开就是自动生成的提示词（上下文 / 约束 / 验收三个页签），用户可加一句补充指令，但默认不需要写任何 prompt。

---

## 4. 手势 → 结构操作（ArchOp IR）

**设计铁律：每一个手势必须编译成一个确定、带类型的结构操作；不能编译成操作的装饰性连线一律不允许。** 这是防止「画图很爽但落地无效」的关键。

| 手势 | 用户操作 | ArchOp | 编译器要派生的动作 |
|---|---|---|---|
| 拖动实体 | 把文件 / 模块 / 符号拖进另一个模块 | `move_entity {from, to}` / `reparent_module` | 移动文件、改归属、修 import / export、路径别名、构建配置、测试映射 |
| 框选 → 提取 | 圈选若干节点 → 「提取为新模块」 | `define_module` + `assign_owner` | 建目录 / 模块、抽公共出口、更新归属、生成规则 |
| 重命名 | F2 或双击标签 | `rename {kind, from, to}` | 类型感知重命名（符号 / 文件 / 目录） |
| 画一条依赖箭头 | 从 A 拖到 B | `allow_edge {from, to}` | 更新允许依赖规则；如已有反向边或循环则标红 |
| 画禁止 / 剪断现有箭头 | 选中边 → 禁止，或拖出禁止标记 | `forbid_edge {from, to}` | 若现状存在边 → 生成「消除该依赖」的任务 |
| 点击违规边 → 修复 | 气泡里选「抽接口 / 下沉契约 / 依赖倒置 / 改事件」 | `remove_dependency {from, to, strategy}` | 生成接口、适配器、改写调用点、依赖注入接线 |
| 锁定 | 点锁图标 | `lock_contract {id}` | 不改代码；往所有任务卡里写不变量 + 闸门检查 |
| 拖入分层 | 模块拖到 layer | `set_layer {module, layer}` | 生成 / 更新架构规则文件 |

**MVP 只做 6 个动作**：拖动归属、框选提取、重命名、画允许/禁止边、点击修复违规边、锁定。合并模块、符号级拖拽、自动布局推荐作为 P1。

### 4.1 ArchOp 示例

```json
{
  "id": "op-07",
  "type": "remove_dependency",
  "from": "module:services/order",
  "to": "module:services/payment/internal",
  "strategy": "extract_interface",
  "contract": "PaymentGateway",
  "home": "packages/contracts/payment.ts",
  "lock": true,
  "origin": { "gesture": "cut_edge", "actor": "user" }
}
```

```json
{
  "id": "op-03",
  "type": "move_entity",
  "entity": "file:src/checkout/stripe-adapter.ts",
  "from": "module:services/order",
  "to": "module:services/payment"
}
```

---

## 5. 一次完整演示（购物车支付模块拆分）

**画布上的 4 个动作**

1. 框选 `src/checkout/stripe-*` 三个文件 → 「提取为 payment 模块」。
2. 点击现有违规边 `order → stripe` → 「抽 PaymentGateway 接口」。
3. 从 payment 画一条允许边到 `packages/contracts`；给 `PaymentGateway` 点锁。
4. 点「编译计划」。

**编译器自动产出（不靠人写）**

| 任务 | 内容 | 顺序约束 |
|---|---|---|
| T01 | 在 `packages/contracts/payment.ts` 定义 `PaymentGateway` 接口 | 必须最先 |
| T02 | 建 payment 模块，移动实现文件，生成 stripe 适配器实现接口 | 依赖 T01 |
| T03 | 把 order 的调用点改为经由接口 | 依赖 T01、T02 |
| T04 | 接线依赖注入、更新 tsconfig 路径、清理旧 import | 依赖 T03 |
| T05 | 写入 dependency-cruiser 禁止规则并运行门禁 | 最后 |

每个任务自动生成提示词。T03 的提示词（示意，实际生成时带真实行号与代码片段）：

```
ROLE: AutoAtlas 受约束代码重写执行器
TASK T03: 将 order 对 payment 的调用改为通过 PaymentGateway 接口
REPO: acme/app @ 9f2c1e7   SCOPE: services/order/src/checkout.ts, services/order/src/order.service.ts
READ: packages/contracts/src/payment.ts:1-42
      services/order/src/checkout.ts:18-77
      services/payment/src/stripe-adapter.ts:1-60
INVARIANTS: 不引入新依赖；公共 API 不变；不得 import payment/internal/**
DONE WHEN: pnpm typecheck && pnpm test -- services/order 通过；npx depcruise 规则通过
OUTPUT: unified diff only；不得修改 SCOPE 外的文件
```

点「运行 AI」后：每个任务在隔离 worktree 里执行 → 验证 → 失败信息写回提示词重试（最多 3 次）→ 全绿开 PR → 生成预览链接。

---

## 6. 结构 Diff 编译器（核心）

**职责**：`现状图（facts）+ 用户的图形操作（target edits） → 可执行的任务 DAG 与提示词`

```
current.graph.json ┐
blueprint.yaml     ├─→ validate → normalize → ArchOp[] → 推导低层变更
user gestures      ┘                            │
                                                ▼
                                  依赖感知任务 DAG → 每个任务的 Prompt Card
                                                │
                                                ▼
                                 Atlas Rewrite / Scaffold → Wire → Gate → Host
```

**步骤**

1. **校验**：同一实体被分到两个模块？移动被锁定的实体？规则产生环？冲突立刻在画布上标红并阻止编译。
2. **归一化**：把用户的高层手势展开成完整的 target 状态（归属表、允许边、锁、层）。
3. **Diff 与推导**：对比 facts 与 target → ArchOp → 低层工作（移文件 / 改 import / 建接口 / 生成适配器 / 注入依赖 / 删旧路径 / 改配置）。
4. **建 DAG**：接口先于实现，实现先于调用点，调用点先于删除旧代码，规则与测试最后；无耦合的任务可并行。
5. **风险评分**：影响半径（反向依赖闭包）× 是否改公共契约 × 测试覆盖 × 改动类型（机械 / 语义）。高风险任务默认只出计划，需人确认。
6. **生成 Prompt Card**：每条任务一个提示词 + 上下文清单 + 验收命令 + 预算（见第 7 节）。
7. **快照与失效**：编译结果绑定 `blueprint revision + commit`；之后再改画布自动标记「计划已过期，请重新编译」，不允许执行过期计划。

**推导规则示例**

| ArchOp | 推导出的低层动作 | 排序 |
|---|---|---|
| `move_entity`（整个文件） | 创建目标目录 → `git mv` → 更新 import 路径 / 别名 → 更新测试映射 | 移动 → 修引用 → 测试 |
| `extract_interface` | 在合同包定义接口 → 旧实现变适配器 → 调用点依赖接口 → DI 接线 | 接口 → 适配器 → 调用点 → 接线 |
| `rename` | ts-morph 类型感知重命名（符号 / 文件） | 单一任务，优先 codemod |
| `forbid_edge` | 检查现状边 → 若存在按策略拆任务 → 最后写入架构规则 | 分析 → 消除 → 规则 |
| `lock_contract` | 不改代码；作为不变量写进所有任务卡，并加入 Gate | 全程 |

**技术落地（TS/JS 优先）**：TypeScript Compiler API + ts-morph 做类型感知的重命名 / 移动；ast-grep / jscodeshift 做机械变换；把 tsconfig path alias、barrel 文件、jest/vitest 的 moduleNameMapper 当作必须处理的适配清单。前端画布可用 React Flow / Cytoscape.js，自动布局用 ELK / dagre。

---

## 7. 提示词编译器：每张任务卡自动生成

**输入**：任务节点 + 依赖图切片 + 锁定的契约 + 仓库约定 + 上一轮失败证据。
**输出**：结构化 `Prompt Card`（prompt.md + context-manifest.json + verify 命令）。

| 区块 | 内容 | 来源 |
|---|---|---|
| ROLE | 「受约束的代码重写执行器」 | 固定模板 |
| TASK | 低层操作与目标，一句话 + 完成定义 | ArchOp 推导 |
| SCOPE | 允许修改的路径白名单 | 任务影响范围 |
| READ | 必读的文件 / 接口 / 调用方 / 测试（带行号片段） | 依赖图切片 |
| INVARIANTS | 不可改 API、依赖方向、锁、禁止新增依赖 | Blueprint 规则 + lock |
| DONE WHEN | 可执行的验证命令与预期 | 构建 / 测试配置 |
| FORBIDDEN | 不改 scope 外、不删测试、不绕过门禁 | 策略 |
| OUTPUT | unified diff 或结构化补丁 | 固定模板 |

**上下文切片优先级**：目标符号 → 接口 / 类型契约 → 一跳调用方 / 被调方（必要时再扩）→ 相关测试 / fixture → 风格样例。按 token 预算裁剪，记录「放了什么、为什么没放什么」。

**其他自动产物**

- `AGENTS.md` / 项目 rules：给外部 agent 的长期约定。
- **Reviewer 提示词**：让一个没参与写代码的新会话审查该改动（检查范围越界、契约、测试是否真有效）。
- **重试提示词**：附上上一次失败的编译 / 测试输出，只补缺失上下文。

**可审计**：prompt 版本 = hash(模板 + 上下文 + 约束 + 模型配置)；每次执行记录版本、成本、结果，供后续评估与改进。

---

## 8. 执行、验收与回滚

- **两条执行路径**：① 平台内置 runner（模型 + 工具在沙箱里改代码）；② 导出给 Claude Code / Codex / Cursor。两者共用同一张任务卡与验收命令。
- **执行环境**：每个任务独立 git worktree + 一次性沙箱容器；默认禁外网、不注入生产密钥。
- **状态机**（画布上直接显示每个任务节点的颜色）：`pending → running → verifying → passed → PR open → merged`，或 `blocked` / `failed`。失败节点会带诊断（哪条验证失败、缺什么上下文）。
- **验证阶梯**：typecheck → 单测 → 集成 → 架构规则 →（后续）变异测试 → 预览冒烟。**全绿才允许 PR。**
- **PR**：一个批次一个 PR，或一个任务一个 commit；PR 描述自动带「结构变更摘要 + 任务列表 + 证据」。
- **回滚**：画布操作可 Undo；代码在分支 / worktree 上，一键丢弃；合并后回滚到上一 commit。
- **不隐藏失败**：修不好就停在 blocked，绝不把「AI 说改好了」当作通过。

---

## 9. MVP 范围与里程碑

假设 2–3 名工程师，TS/JS 优先，GitHub 优先。

| 阶段 | 时长 | 交付 | 演示标准 |
|---|---|---|---|
| **G0 画布 + 操作记录** | 2–3 周 | 可读架构图、拖拽归属 / 提取 / 重命名 / 画规则边 / 锁定、待办列表、影响预览、Undo | 改完目标后能看到「将影响 N 个文件、M 个调用点」，代码未动 |
| **G1 编译 → 提示词** | 2–3 周 | 结构 Diff 编译器、任务 DAG、Prompt Card、导出给外部 agent、提示词预览 | 4 个手势 → 5 张任务卡 + 提示词，导出即可用 |
| **G2 执行 + 验证** | 3–4 周 | 内置 runner、沙箱、失败回灌、Gate、PR、证据报告 | 示例场景端到端跑通：从拖拽到 PR 全绿 |

**MVP 支持的 ArchOp**：`move_entity`、`define_module`、`rename`、`allow_edge`、`forbid_edge`、`remove_dependency(extract_interface)`、`lock_contract`。
**MVP 不做**：合并模块、任意语言、自由画布白板、自动合并、生产托管、所有框架适配。

**验收指标（目标值，需实测）**

- 一次结构重做的图形操作数 ≤ 5；从开始拖拽到看到任务卡 ≤ 5 分钟（小仓库）。
- 任务 DAG 必须无环；每条低层动作都能回溯到某个用户手势或蓝图规则。
- 示例场景首轮提示词通过率 > 整仓提示词基线（同一模型、同一仓库、同一任务）。
- 结构类 PR：类型检查 / 测试 / 架构规则通过率 100% 才创建；越界修改 0。
- 至少 3 个设计合作仓库、5 种结构重做配方（模块提取、依赖倒置、循环解除、重命名搬家、接口抽取）跑通。

---

## 10. 反模式与风险

| 反模式 / 风险 | 对策 |
|---|---|
| **画布变白板**：拖了半天只生成漂亮图，不产生确定变更 | 每个手势必须落成类型化 ArchOp；不能落成操作的边不允许画 |
| 过度自由导致不收敛 | MVP 限制 6 种手势，固定调色板；系统给「建议蓝图」供用户从默认开始改 |
| 大仓图变成毛线球 | 模块级聚合 + 渐进展开 + focus 模式 + 过滤测试 / 生成文件 |
| AI 越界改动 | 路径白名单 + 锁定的契约 + 架构规则硬门禁；scope 外改动直接判失败 |
| 目标架构本身是错的 | 系统不替用户拍板；展示影响与风险；可回退到上一个蓝图 revision |
| 动态依赖漏掉 | 图上有 confidence；推断边不能进入硬门禁；运行时轨迹补充 |
| 编译器推导依赖了 LLM | 归属、移动、规则、排序全部确定性；LLM 只负责「需要语义判断的改写」 |
| 许可证 / 供应链 | 画布组件、codemod 工具优先 MIT / Apache；AGPL 不打包进 SaaS |

---

## 11. 与 Auto 家族的关系

- **Atlas Studio** = Auto Blueprint 的画布前端 + Auto Prompt 的可视化入口。
- 点「编译」→ 调 Auto Wire 重算依赖、Auto Rewrite / Auto Scaffold 执行、Auto Gate 验证、Auto Host 预览。
- 画布操作只产生目标与计划；**任何真实代码变更都要经过 Gate**。
- 既支持「已有仓库改造」，也支持「从蓝图生成新骨架」：同一画布切到「空白起点」即可拖出目标结构，再 `scaffold`。
