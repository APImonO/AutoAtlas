# AutoAtlas 爆款化实施计划（详细版）

> 版本：2.0 ｜ 更新：2026-12-31 22:55 (+08:00)
> 前序：v1.0（Phase 0 任务）已于本轮落地并验收。本文件记录**当前真实状态**与**剩余工作的详细设计**。
> 原则：不删功能、不改旧默认行为；所有改动先有测试、后有证据；未实测项标 ⚠。

---

## 0. 当前真实基线（核对结果，非转述）

| 项 | 现状 | 证据 |
|---|---|---|
| 测试 | **181 passed / 0 failed**（21 个测试二进制 + 单测 + doc-tests） | `cargo test`；`docs/TRUST_BENCHMARKS.md` |
| 入口命令 | `atlas audit [PATH] [--json]`、`atlas badge [PATH] [--out] [--from-json]` | `src/audit.rs`、`src/badge.rs`、`src/main.rs` |
| 可分享产物 | badge SVG 1405 B，同输入 SHA-256 稳定 `f8566a3c…` | `docs/TRUST_BENCHMARKS.md` |
| AI-PR Guardian | `examples/workflows/ai-pr-guardian.yml` + `docs/AI_PR_GUARDIAN.md` | ⚠ **未在 GitHub 托管 runner 实测** |
| MCP | 10 工具（原 6 + compile_structure / get_structure_policy / list_plans / list_rewrite_runs） | `src/mcp.rs`、`tests/mcp_tools.rs` |
| 分发 | 源码 `APImonO/AutoAtlas`（GPL-3.0-or-later，tag `v0.3.0-preview`）；二进制 `APImonO/AutoAtlas-releases` | `docs/launch/LAUNCH_PLAN.md` §执行状态 |
| 桌面 | release exe 已构建并实测运行（31.83 MiB，SHA-256 已记录）；**`bundle.active=false`、无安装包/单实例/原生选目录** | `docs/DESKTOP_RELEASE.md` |
| CI | `.github/workflows/ci.yml` 本地已写，**push 被 GitHub 拒绝（缺 `workflow` scope）** | `LAUNCH_PLAN.md` ⚠ 段 |
| 发布物料 | `docs/launch/{LAUNCH_PLAN,POST_EN,POST_ZH,SHORT_POSTS,DEMO_SCRIPT}.md` 已备 | 同上 |
| 未做 | 外部社区发帖、真实 agent 录制 E2E、adapters 置信度分级、桌面打包 | 见 §4 起 |

---

## 1. 目标与不变量

### 1.1 目标（按优先级）

1. **P0**：修掉发布链路里唯一被卡住的硬阻塞（CI workflow 上传、真实 runner 实测）。
2. **P1**：**消除最大口碑风险**——正则抽取导致的真实仓库误报（adapters 置信度分级）。
3. **P2**：桌面从「能跑的 exe」变成「双击即用」（安装包 + 单实例 + 原生选目录）。
4. **P3**：补最后一块诚实缺口（真实 agent 录制 E2E），并完成首轮社区发布。
5. **P4**：团队版/多用户（R5，仅保留设计，不排期）。

### 1.2 硬不变量（任何改动都不得破坏，必须有测试锁住）

```
CLI 子命令：init analyze assess gate rewrite prompt fix-prompt link studio mcp baseline(set/status) version audit badge
退出码契约：0=通过 1=BLOCKED/UNKNOWN 2=用法/执行错误（badge 生成成功即 0，即使 BLOCKED）
JSON 字段：assessment.json 既有 16 个顶层字段；audit --json 字段；project.map.json / dependency.graph.json schemaVersion "0.2"
目录布局：.autoatlas/{quality.yaml, structure-policy.yaml, baseline.json, assessment.json, assessment.sarif,
          passport.md, project.map.json, dependency.graph.json, report.md, prompts/, tasks/, structure-plans/, runs/}
MCP 工具名：atlas_get_project_map / atlas_get_dependency_graph / atlas_get_quality_passport / atlas_run_gate /
            atlas_generate_task_prompt / atlas_generate_fix_prompt / atlas_compile_structure /
            atlas_get_structure_policy / atlas_list_plans / atlas_list_rewrite_runs
gate 默认：cycles=block boundary=block unresolvedImport=block secret=block largeFile=warn moduleWithoutTests=off
验证默认：verification.strict = false（未配置 required 命令时保持旧 verdict 语义）
Trust Guard：policy / baseline / structure-policy 篡改、越界、超预算 → 不得 passed
```

**新增一律用「加字段 + 默认值」**：`#[serde(default)]` / `skip_serializing_if`；新行为尽量 opt-in（新旗标或新配置键），默认不变。

---

## 2. 分层与「谁进首屏」（已落地，供后续物料复用）

| 层 | 内容 | 首发首屏 | 状态 |
|---|---|---|---|
| 入口层 | `audit` / `badge` / `gate` / `action.yml` / `link` / `mcp` + AI-PR Guardian | ✅ | 已落地（Guardian ⚠ 未实测） |
| 护城河层 | Trust Guard、语言无关 IR、`verification.strict`、policy、planHash、SARIF 快照 | ✅ 叙事 | 已落地 |
| 深度层 | Studio 画布、Auto Rewrite 闭环、桌面、策略可视化编辑 | ❌ 后置 | 部分（exe 可跑，未打包） |

---

## 3. 发布链路：先解掉硬阻塞（P0）

### T2-0 让 CI 真正跑起来
- **根因**：`gh` token 缺 `workflow` scope，`git push` 推 `.github/workflows/ci.yml` 被拒 → 托管 runner 从未跑过一次 CI。
- **动作**：
  1. 用户侧授权：`gh auth refresh -h github.com -s workflow`（需人工一次）。
  2. 补推 `.github/workflows/ci.yml`（内容保持现文件，本地已审）。
  3. 确认 `APImonO/AutoAtlas` 的 Actions 已启用并首次运行成功（build → test → polyglot demo 断言 exit 1）。
  4. 把 `docs/CI_AND_IDE.md` 的 ⚠ 改为**真实 runner 证据**（run URL + 结论）。
- **验收**：GitHub Actions 上 `CI` workflow 绿；`cargo test` 在 runner 上 181×；`docs/TRUST_BENCHMARKS.md` 增加「托管 runner 实测」一行。
- **回滚**：删掉 workflow 文件即可，无代码影响。

### T2-0b 首次真实合规校验（可选并行）
- 用 `action.yml` 在一个**测试消费仓库**里跑一次（`uses: APImonO/AutoAtlas@v0.3.0-preview`），确认 composite action 的 build / 参数 / 退出码在真实 GitHub 环境成立。
- **验收**：测试仓库的 run URL + 实际 exit code 入档；`docs/AI_PR_GUARDIAN.md` 的「⚠ 未实测」按结果升级或如实写差异。

---

## 4. 护城河精度：adapters 置信度分级（P1，最大口碑风险）

### 4.1 问题
7 个 adapter 都是 **regex 抽 import**：
- 注释里的 `import x from 'y'`、字符串里的 `require('z')`、多行模板字符串 → 伪 import。
- 真实仓库里会造出**假环 / 假边界 / 假 unresolved**，而 gate 默认 block → 一次误 block 就毁信任。

### 4.2 设计（不动默认语义，只加「置信度」）

**Step 1：共享词法掩码（新增，不依赖新 crate）**
- 新增 `src/adapters/mask.rs`（在 `src/adapters/mod.rs` 声明）。
- API：`pub fn code_mask(lang: LangMask, text: &str) -> Vec<u8>`，长度 = 原文字节数；**原位替换注释/字符串内容为空格、保持换行符不变**（保证行号与字节偏移一一对应）。
- 每种语言的注释/字符串规则：
  - TS/JS：`//`、`/* */`、`'...'`、`"..."`、模板字符串（嵌套 `${}` 只做一层近似，标 ambiguity）
  - Python：`#`、`'''...'''`、`"""..."""`
  - C / C++ / Java / Kotlin / Go / C# / Rust：`//`、`/* */`（Rust 支持嵌套块注释；C# 支持 `@"..."` 与 `"""..."""`）
- 单测：每种语言至少 4 例（行注释、块注释、字符串、注释里的假 import）。

**Step 2：ImportRef 增加 `confidence`**
```rust
// src/model.rs
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ImportConfidence { High, Medium, Low }   // High=代码区；Medium=动态/模板近似；Low=掩码内
impl Default for ImportConfidence { fn default() -> Self { Self::High } } // 旧 JSON 反序列化为 High

pub struct ImportRef {
    // …既有字段不变…
    #[serde(default)]
    pub confidence: ImportConfidence,
}
```
- 影响面：`src/analyze.rs` 构造 `ImportRef` 时填 `confidence`；测试只在新增字段处加断言，不改旧断言。
- 兼容：旧 `assessment.json` / `project.map.json` 无 `confidence` → 反序列化为 `High`（与旧行为一致）。

**Step 3：adapter 用掩码判定置信度**
- 各 adapter 的 `analyze()` 拿到 `code_mask` 后，对每个 regex 命中检查起始偏移：
  - 命中在 code 区 → `High`
  - 命中在字符串区但语法允许（如 `import(` 动态导入的字符串参数）→ `Medium`
  - 命中在注释区 → 直接丢弃（注释里的 import 不是依赖）
- `typescript.rs` 的 `require_re` / `dynamic_import_re` 用 Medium；`imports_re` / `export_from_re` 用 High。

**Step 4：gate / assess 分层处理（opt-in 才改变阻断）**
- 现状：`unresolvedImport` 默认 block。
- 新：**只对 `High` 置信度的 unresolved 走原逻辑**；`Medium/Low` 的 unresolved 降为 advisory（不阻断）。
  - 属于「减少误报」，不改现有测试预期（现有 fixtures 无注释内 import）。
- 新增配置键（放 `Gates`，`#[serde(default)]`）：
  ```yaml
  gates:
    unresolvedImportConfidence: "warn"   # block | warn | off（对 Medium/Low 的处置；默认 warn）
  ```
- 新 finding 元数据：`evidence: "confidence=medium"`；`ruleId` 保持 `unresolvedImport`（不改规则名，保证兼容）；`severity` 降级。

**Step 5：测试**
- `tests/adapters_extra.rs` 扩展：每语言「注释里假 import 不产生 import」「字符串里 require → medium」「代码区真 import → high」。
- `tests/audit.rs` / `tests/gate_truth.rs`：新增「低置信 unresolved 不阻断」+「默认行为无回归」。
- 全量 `cargo test` ≥ 181 + 新增，全绿。

**验收**：
```powershell
cargo test                                    # 全绿，原 181 无回归
.\target\release\atlas.exe audit examples/polyglot-demo   # 仍 BLOCKED exit 1，数值与现一致
```
- 新增 fixture（含注释假 import）→ 旧版会报、新版不报。

**不做**：不上 tree-sitter（另立 issue）；不改导出/符号级分析。

**风险 / 回滚**：掩码写错会**丢真 import** → 每语言必须有「真 import 不被掩掉」的反向测试；若发现丢真 import，可把 `code_mask` 命中检查改成「只标注不丢弃」的保守分支。

---

## 5. 真实 agent 录制 E2E（P3，需用户提供 CLI）

### 5.1 前置（阻塞项）
- 用户提供一种可用的 coding agent CLI（如 `claude -p`、`codex exec`、或自写脚本），可在本机非交互运行。

### 5.2 设计
- 录制写入 `docs/AUTO_REWRITE.md` 新章节「真实 agent 复现实验」：
  1. 命令原文（含 `--agent-cmd`）与版本；
  2. 输入仓库（`examples/polyglot-demo` 副本）；
  3. 期望：第 1 轮修复 billing↔auth 边界 + invoice↔order 环；run.json 字段摘要（status / attempts / changedFiles / guard）；
  4. 失败路径：让 agent 改 `quality.yaml` → 必须 `violation` + `policyViolations`；
  5. 限制复述：无 OS 沙箱、`--in-place` 风险。
- 自动化：保留 fake agent 测试（`tests/rewrite.rs` 27 项）；真实 agent **不进 CI**（无密钥、非确定性）。
- CLI 片段：`atlas rewrite <path> --agent-cmd "…" --task T-fix-demo --max-attempts 2`。

**验收**：文档含可复现命令 + 一次真实运行记录（时间/版本/结果）；未完成则保持 ⚠ 不声称。

---

## 6. 桌面产品化（P2）

当前：`desktop/target/release/autoatlas-desktop.exe` 可跑，但 `bundle.active=false`，只能命令行启动并传项目路径。

### T2-1 安装包（先 NSIS）
- `desktop/tauri.conf.json`：
  - `bundle.active: true`
  - `bundle.targets: ["nsis"]`（先只做 NSIS；MSI 需 WiX 另验）
  - `bundle.icon` 补齐 icon 列表（已有 `icons/icon.ico`、`32x32.png`…）
  - `bundle.windows.webviewInstallMode`：`embedBootstrapper`（离线可靠）或 `downloadBootstrapper`（体积小）二选一，写入文档
  - `identifier` 确认唯一（如 `com.autoatlas.studio`），否则升级会重装
- 构建：`cargo tauri build`（或 `npx @tauri-apps/cli build`），把产物大小 / SHA-256 记入 `docs/DESKTOP_RELEASE.md`。
- **前提**：本机需装 NSIS（Tauri CLI 会自动下载；离线需预置）。
- 验收：干净 Windows 双击安装 → 菜单可见 → 启动出窗口 → `/api/health` 200。

### T2-2 单实例
- 方案 A（推荐）：`tauri-plugin-single-instance = "2"`，在 `desktop/src/main.rs` 注册，第二次启动 → 聚焦已有窗口。需改 `desktop/Cargo.toml` + `desktop/Cargo.lock`。
- 方案 B（零依赖）：Windows 命名互斥体（`CreateMutexW`），已存在则退出并唤起前一个窗口（较绕）。
- 选 A；文档记录新增依赖与许可证。
- 验收：连续启动两次 → 只有一个窗口，第二个进程退出 0。

### T2-3 原生选文件夹 / 最近项目
- `tauri-plugin-dialog`（`open({ directory: true })`）在 Studio 顶部加「打开项目」按钮。
- Studio server 现为「启动时绑定 root」。**两条路线**：
  - 路线 1（推荐，改动小）：桌面端选完目录 → 用新路径**重启自身**，`localStorage` 维护「最近项目」；不改 server。
  - 路线 2（体验更好，改动大）：给 `src/studio.rs` 加 `POST /api/project` 切换 root（`Arc<RwLock<PathBuf>>`），所有 `/api/*` 从该状态读；必须补 `tests/studio.rs` 用例（切换后 state 指向新项目）。
- **决策**：先路线 1，路线 2 留到有用户反馈后；避免动 974 行 studio.rs 的核心状态。
- 验收：桌面里点「打开项目」→ 选目录 → 切到新项目；「最近项目」可回切。

### T2-4 自动更新（opt-in，可延后）
- `tauri-plugin-updater` + 签名密钥（`tauri signer generate`）；私钥**不得入库**；`latest.json` 放 `AutoAtlas-releases`。
- 无签名密钥前**不做**，文档写明。

### 不做（明确出界）
- 代码签名证书（需购买）、MSI（需 WiX，另验）、多平台（仅 Windows x64 已验证）。

---

## 7. 集成与生态（P1/P3 文档，低风险）

### T1-2 `docs/INTEGRATIONS.md`（现缺）
- 内容：MCP 客户端接入（Claude Code / Cursor / Cline 的 mcp.json 片段 + `atlas mcp --root <path>`）、`atlas link` 用法（AGENTS.md / CLAUDE.md / .cursor/rules）、CI（`action.yml`）、AI-PR Guardian。
- 核对 `src/mcp.rs` 10 工具的真实 schema（从代码抄，不臆造）；`docs/MCP_TOOLS.md` 已存在 → 本文件只做「怎么接」。
- 验收：每个片段本地语法检查（JSON / YAML 解析通过）；未在真实客户端实测的项标 ⚠。

### T1-2b GitHub App 版 Guardian（后续，非必需）
- 把 `gh pr comment` 的 Action 升级为 App（webhook），提升分发与体验；本轮不做。

---

## 8. 发布与增长（P3，物料已备，缺执行）

按 `docs/launch/LAUNCH_PLAN.md` 执行，本计划只列需要代码/仓库配合的项：
- 修 CI（§3）→ 让 README 的 `tests-181 passed` 徽章可信、可验证。
- 外部发帖（Show HN / Reddit / V2EX / 掘金 / 知乎 / B站）属人工执行，工具没有账号时**不得伪造已发**。
- 每篇物料必须带 `LAUNCH_PLAN.md §5` 的诚实边界清单。

---

## 9. 顺序与依赖（DAG）

```
T2-0 (CI workflow 上传 + runner 实测)  ─┬─> T2-0b (action 真实消费仓库)
                                        └─> 发布物料补「CI 绿」证据

T1-1 (adapters 置信度分级)  ── 独立，可与 T2-0 并行；必须全量测试绿

T2-1 (NSIS 安装包) ──> T2-2 (单实例) ──> T2-3 (原生选目录/最近项目) ──> T2-4 (自动更新，可选)

T1-2 (docs/INTEGRATIONS.md) ── 独立文档

T1-3 (真实 agent 录制 E2E) ── 需用户提供 agent CLI（阻塞）
```

**建议顺序**：T2-0 → T1-1 → T1-2 → T2-1 → T2-2 → T2-3 → T1-3 → T2-4。

---

## 10. 验证矩阵（每次提交前）

| 命令 | 期望 |
|---|---|
| `cargo test` | 全绿（181 + 新增），无 ignored 增长 |
| `cargo build --release` | exit 0 |
| `atlas audit examples/polyglot-demo` | BLOCKED，exit 1，数值与 `TRUST_BENCHMARKS.md` 一致 |
| `atlas audit <clean tmp repo> --json` | verdict PASS，exit 0，JSON 字段齐全 |
| `atlas badge examples/polyglot-demo --out <tmp>` | SVG 字节稳定（同 SHA-256） |
| `atlas gate examples/polyglot-demo --quiet` | exit 1 |
| `atlas assess examples/polyglot-demo --json` | 16 顶层字段不变 |
| `cargo build --release --manifest-path desktop/Cargo.toml` | exit 0 |
| 桌面启动 + `GET /api/health` | 200 `{"ok":true}` |
| `tests/audit.rs` / `tests/entry_consistency.rs` | 兼容断言全过 |

---

## 11. 风险清单（按严重度）

| 风险 | 触发 | 缓解 |
|---|---|---|
| 掩码丢真 import | T1-1 词法实现 bug | 每语言「真 import 不被掩」反向测试；保守回退只标不丢 |
| 改坏 gate 判定 | T1-1 降级逻辑 | 默认语义不变的兼容测试 + 原 181 测试 |
| 安装包构建环境缺失（NSIS / WiX） | T2-1 | 先只 NSIS；记录构建环境；失败回退 exe+zip 分发 |
| 改 studio 状态 | T2-3 路线 2 | 先走「重启自身」路线 1，不动 server |
| 真实 agent 不可用 | T1-3 | 保持 ⚠，不虚构；用 fake agent 测试兜底 |
| CI 仍推不上去 | T2-0 | 用户需 `gh auth refresh -s workflow`；否则网页添加 |
| 文档数字漂移（如测试数） | 每次加测试 | 测试数字以 `TRUST_BENCHMARKS.md` 为唯一来源，README 引用 |

---

## 12. 完成定义

**Phase 1 完成**：T2-0（CI 绿）+ T1-1（置信度分级 + 测试）+ T1-2（集成文档）。
**Phase 2 完成**：T2-1 / T2-2 / T2-3（安装包 + 单实例 + 选目录）。
**Phase 3 完成**：T1-3（真实 agent 录制，或明确仍 ⚠）+ 首轮外部发布执行记录。
**任一阶段**：`cargo test` 全绿；兼容不变量（§1.2）零破坏；未实测项一律标 ⚠。