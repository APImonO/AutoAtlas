# AutoAtlas 爆款化实施计划：保留全部功能，先做「入口层」

## 1. 问题与思路

**现状**：功能闭环完整（`analyze → assess/gate → prompt → rewrite → studio → mcp → link`），代码质量高，但对外是平铺的功能清单；陌生人 5 分钟门槛高（要 `cargo build` + CLI 参数 + 桌面 `bundle.active=false`），且没有「可传播产物」（徽章/PR 评论/一张可转发的图）。

**思路**：不删任何功能、不改任何旧默认行为。新增一个薄薄的**入口层**，用三条轻量武器把陌生人拉进来并制造分享点；护城河层（trust guard / 语言无关 IR）做**兼容式**精度升级；深度层（Studio / 自动改写）功能全留但后置。

- 入口层（首发主推）：`atlas audit` 零配置命令、`atlas badge` 可分享徽章、AI-PR Guardian（bot PR 门禁）
- 护城河层（差异化，兼容升级）：adapters 置信度分级、真实 agent E2E 录制
- 深度层（留存/变现，后置）：Studio 安装包、团队版

## 2. 原则（硬约束）

- **兼容冻结**：现有 CLI 子命令/旗标、退出码契约（0/1/2）、JSON schema、`.autoatlas/` 目录布局、MCP 工具全部保持不变；只做**新增**（`serde(default)` / 新 opt-in 旗标），不修改旧默认判定（`verification.strict` 仍 opt-in）。
- **不删功能**，不弱化任何现有 gate/trust 语义。
- **测试优先**：每项改动带测试；现有 118 个测试必须保持全绿。
- **诚实标注**：未在真实 runner / 真实 agent 验证的项标 ⚠，不计入完成。

## 3. 分层：谁进首屏

| 层 | 现有功能 | 对爆款的角色 | 首发首屏 |
|---|---|---|---|
| 入口层 | `gate`/`assess`、`action.yml`、`link`、`mcp` + **新增 `audit`/`badge`/PR Guardian** | 被看到、被转发、被接入 | ✅ |
| 护城河层 | trust guard、语言无关 IR、policy、`verification.strict`、SARIF | 让人相信「别家没有」 | ✅ 叙事核心，不必堆满首屏 |
| 深度层 | Studio 画布、Auto Rewrite 闭环、plan 版本归档、策略编辑 | 专业用户留存 / 团队付费 | ❌ 进阶/后续 |

## 4. Phase 0 任务（可立即执行，核心）

### T0-1 `atlas audit` 一条命令（零配置）
- 文件：`src/main.rs`（新增 `Audit` 子命令，复用 `do_assess` / `assess_repo_with_options`）、`tests/audit.rs`
- 行为：一次运行打出紧凑护照摘要（Verdict、blocking/advisory、cycles、boundary、unresolved、languages）；退出码复用 gate 契约（0 通过 / 1 BLOCKED·UNKNOWN / 2 错误）；`--json` 输出合法 JSON。
- 验收：`atlas audit examples/polyglot-demo` 输出 BLOCKED 且退出码 1；干净仓库退出 0；不新增依赖。

### T0-2 `atlas badge` SVG 徽章（可分享产物）
- 文件：新增 `src/badge.rs`（在 `src/lib.rs` 导出）、`tests/badge.rs`、`src/main.rs`（`Badge` 子命令）
- 行为：输入 `Assessment` → 确定性 shields 风格 SVG（verdict 颜色 + blocking 数）；输出 stdout 或 `--out <file>`；无网络、无新依赖；可接 `atlas audit --json`。
- 验收：同输入 SVG 字节稳定；verdict→颜色映射有单测；可写入 README。

### T0-3 AI-PR Guardian 示例（bot PR 门禁）
- 文件：`action.yml`（保持现有输入；如需加 `comment` 输入则向后兼容）、新增 `docs/AI_PR_GUARDIAN.md`、示例 workflow 片段、`docs/CI_AND_IDE.md` 补充
- 行为：文档给出用 `github.event.pull_request.user.type == 'Bot'` 判定 AI 来源 PR + 跑 `atlas gate` + `gh pr comment` 贴摘要 + 上传 SARIF 的做法；不改动既有 action 默认行为。
- 验收：示例 YAML 本地可解析；文档明确标 ⚠ 未在 GitHub 托管 runner 实测。

### T0-4 README 首屏「5 分钟」+ 分层叙事
- 文件：`README.md`
- 行为：首屏一句话定位「AI 改代码的信任层」+ 一条命令快速开始（`atlas audit .`）+ badge 用法 + 指向本计划与现有文档；保留原有 CLI 表与功能说明不删。
- 验收：陌生人 5 分钟内能跑出第一份结果；链接有效。

### T0-5 兼容性护栏测试
- 文件：`tests/audit.rs`、`tests/entry_consistency.rs`
- 行为：新增 audit/badge 契约测试；断言现有 gate 退出码/assess verdict 无回归。
- 验收：`cargo test` 全绿（原 118 + 新增）。

## 5. 后续路线

### Phase 1 — 护城河精度 & 生态触手（兼容升级）
- T1-1 adapters **置信度/未解析分级**：`src/model.rs`（`ImportRef` 加 `confidence`，`serde(default)`）+ `src/adapters/*` + `src/assess.rs`（仅新 opt-in 严格模式才阻断）。默认判定不变；把含糊导入从阻断降为提示，降低真实仓库误报。验收：原 118 全绿 + 新严格模式测试。
- T1-2 集成指南：`docs/INTEGRATIONS.md`（MCP 上架 / Cursor / Claude Code / `atlas link` 用法），核对 `src/mcp.rs` 现有 schema，不改行为。
- T1-3 真实 agent 录制 E2E（需用户提供 CLI/密钥）：补 `docs/AUTO_REWRITE.md` 录制；本地测试继续用 fake agent；标 ⚠。

### Phase 2 — 深度层产品化（后置主推）
- T2-1 桌面安装包/单实例/原生选目录：`desktop/tauri.conf.json`（开启 `bundle`）、`desktop/src/main.rs`。
- T2-2 旗舰对抗案例 + 信任基准数据：`docs/` 产出，用于集中发布。

## 6. 假设（按标准判断，不阻塞）

- 首发不做桌面安装包（放 Phase 2），先 CLI + GitHub Action。
- 不要求真实 LLM key；真实 agent E2E 待用户提供 CLI。
- 「爆款」可控部分 = 入口摩擦 + 可分享产物 + 叙事；本计划以**代码改动**为主，GTM 文章/基准作为文档产出。

## 7. Phase 0 完成定义

- `cargo test` 全绿（含新增测试）。
- `atlas audit examples/polyglot-demo` → BLOCKED、退出码 1；干净仓库 → 0。
- `atlas badge` 生成确定性 SVG（verdict + blocking 数）。
- README 首屏含「5 分钟快速开始」与 badge 用法。
- 既有 gate/assess/rewrite 契约无回归。
