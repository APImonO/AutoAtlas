# AutoAtlas 功能空缺清单与分阶段计划

> 作者：gap-planner（AutoAtlas 团队）｜初检快照：**2026-12-31 19:40 / 19:44 UTC+8**｜**Phase 0 验收补记：20:23 UTC+8；Auto Rewrite 验收补记：20:46 UTC+8（当前有效状态）**｜对象：`D:\Project\repository\AutoAtlas` 工作树
>
> 依据：README、PRODUCT_PLAN、ATLAS_STUDIO_SPEC、QUALITY_CI_INTEGRATION_SPEC、docs/CI_AND_IDE、docs/AUTO_REWRITE、studio/README、desktop/README、CORE_GAP_AND_COMPLETION_PLAN、`src/**`、`tests/**`、团队任务板 task-1…13，以及 lead 的 Phase 0（20:23）与 Auto Rewrite（20:46）验收事实。本文是**计划 + 验收补记**，不是验收报告本身；**19:40→19:44 的「本轮进行中」只作为历史快照保留，Phase 0 已由 lead 验收**（见 §2.4）；**Auto Rewrite 的 AI 执行器部分交付见 §2.5**。⚠ = 尚未在真实环境验证。
>
> **20:46 补记**：核心空缺与完成计划的精炼版在项目根 [CORE_GAP_AND_COMPLETION_PLAN.md](../CORE_GAP_AND_COMPLETION_PLAN.md)（约 330 行）；本文件继续作为完整长期台账。
>
> **状态标记约定**：`【20:23 已关闭】` = 已由 Phase 0 验收事实关闭；`【20:23 部分缓解】` = 有实测改进但缺口未完全消除；无标记 = 仍是长期缺口（§3–§4 保留完整清单）。

---

## 0. 一页结论

> **状态更新（20:23 验收补记，当前有效）**：**Phase 0 已由 lead 验收**——task-6 桌面壳、task-7 文件编辑 / 窗口控制、task-9 文件 API、task-10 菜单 / 边栏 / 浮窗全部 completed（task-6 / 7 / 9 / 10 revision 3）。19:44 的「本轮 in_progress」只作为历史快照说明保留，**不再是当前状态**。验收事实见 §2.4，长期缺口表见 §3–§4。

- **Phase 0 验收事实（lead 实测，20:23）**：`cargo test` **37/37 通过**；main release 0.3.0 已重建；`desktop/target/debug/autoatlas-desktop.exe` 真实启动、`MainWindowTitle=AutoAtlas Studio`，4317 由桌面进程自身提供 Studio server。真实 Tauri WebView CDP：`desktop=true`、`window.__TAURI__=object`、`data-conn=api`、`data-ready=true`、15 模块卡、BLOCKED 可见、6 组菜单（文件 / 编辑 / 视图 / 构建 / 窗口 / 帮助）、`win-controls display=flex`。Tauri 页面内 `GET /api/file` 200（193 bytes）、`POST /api/file` 同内容 200 `{ok:true}`。**真实鼠标拖拽标题栏**：窗口位置 (53,9)→(213,99)、delta=(160,90)、宽高不变；窗口控制在 mock 与真实 Tauri CDP 中验证（studio-ui 16 项、真实 Tauri 16/16）。菜单 / 边栏 / 浮窗（task-10）已落地：边栏可拖宽并 localStorage 记忆，dialog 与快速打开面板标题栏可拖动 / clamp / 双击复位。安全部分缓解：evil Host/Origin → 403、POST 非 `application/json` → 415、请求体 4MB 上限、每连接线程（4 个 idle socket 时 `/api/health` 仍 200 / 56ms）；**仍无 token 鉴权**。
- **20:46 Auto Rewrite 验收（AI 执行器部分交付）**：`atlas rewrite` 的 agent-agnostic 闭环完成——初检 → Fix Prompt → 任意 CLI agent（prompt 走 stdin、cwd=工作区）→ 重新 analyze+assess → 失败用最新 blockers 反馈 → 有限重试；默认隔离 `.autoatlas/runs/<id>/workspace`，`--in-place` 先快照、失败自动恢复。lead 手测：2 文件 JS 循环 fixture → Node 假 agent **一次**修复 → `status=passed`、`attempts=1`、`final=PASS`、`changed=src/b.js`，源项目未变；`cargo test` **51/51 通过**（+`tests/rewrite.rs` 14 项），`cargo build --release` 成功。**仍无真实 agent 实测 / 内置 LLM / git worktree·commit·PR / 成本预算 / 强 sandbox**；agent 改 `quality.yaml` / `baseline.json` 仅 warning；详见 §2.5。
- **Phase 0 之后仍未做（Phase 1+）**：安装包 / 签名 / 自动更新 / 单实例、桌面 release 构建、原生打开文件夹 / 最近项目、token 鉴权 / TLS / 多用户、编辑器查找替换 / 自动保存 / 保存冲突检测 / 自建 undo 栈（现有菜单 undo 是浏览器 `execCommand` 级）、结构操作真实执行、真实 agent / git·PR / 强沙箱等——见 §2.4 遗留、§2.5、§5.2。
- **今天真实能用的（验收后）**：桌面版 + Web Studio（文件读写、手动编辑、菜单 / 边栏 / 浮窗）；`atlas analyze / assess / gate`（6 条内置静态规则 + 可选外部命令 / SARIF 导入）；`prompt / fix-prompt`；**`atlas rewrite`（agent-agnostic CLI 闭环，部分交付）**；`baseline set/status`；`atlas mcp` 原始 stdio 6 工具；7 个语言 family 的 import 依赖图。
- **真实边界（20:46 更新）**：Rust crate `autoatlas` **v0.3.0**；7 个 adapter 全部是 regex / tokenizer 级静态解析；**Auto Rewrite 是 agent-agnostic CLI 闭环（无内置 LLM、无真实 agent 实测）；没有 Auto Scaffold、没有 Auto Host、没有 LSP / IDE 扩展**；CI 模板只在本地做 YAML 校验与命令模拟，**未在 GitHub 托管 runner 实测（⚠）**；MCP 只过原始 JSON-RPC，**未在具体 harness 客户端实测（⚠）**；Studio 结构操作仍只编译、不执行。
- **长期最大缺口（按对价值闭环的阻断度）**：
  1. **编辑与保存可信**：冲突检测 / 备份恢复 / 自建撤销重做 / 搜索、多文件会话恢复（P1，Phase 1）；
  2. **结构闭环未合拢**：画布只编译提示词、不执行不改码；`allowEdge` / `lockContract` 仅 warning（P1，Phase 2）；
  3. **AI 执行器仅部分交付**：`atlas rewrite` CLI 闭环已有（agent-agnostic），但无真实 agent 实测、无 git worktree / commit / PR、无强 sandbox / 成本预算；策略可被 agent 改仅 warning（P1，Core v1.1）；
  4. **质量与连接的可信度**：Verdict 可把未测当通过、`--run-commands/--sarif` 未接入其它入口、CI / MCP 未实测、无 LSP / VS Code（P1，Phase 1/3）；
  5. **规模化能力**：无 Scaffold / Host、无多用户 / 审计、无增量分析（P2，Phase 4）。

---

## 1. 口径与证据

### 1.1 快照与限制

- 本清单在 **2026-12-31 19:40（UTC+8）** 的工作树上初检、**19:44 复查**（当时 `desktop/` 骨架与 `studio/app.js` 的编辑 / 窗口代码刚落地，仍全部 in_progress）；**20:23 按 lead 验收事实补记，Phase 0 已验收、task-6 / 7 / 9 / 10 completed**。本稿的「当前有效状态」为 20:23；20:23 之后的改动不在本次更新内。
- 该目录**不是 git 仓库**：`git status` 返回 `fatal: not a git repository`（无 `.git`），因此 `atlas analyze` 的 `commit` 为 `null`（demo 的 `assessment.json` 也是 `commit: null`）。因此仍不能在这个目录里真实演练 worktree / PR / 回滚。
- **测试口径（20:46 更新）**：README 已更新为 **51 个测试**（`adapters_extra` 7 + `loops` 3 + `pipeline` 4 + `quality` 13 + `rewrite` 14 + `structure` 4 + `studio` 2 + `studio_file` 4）；**lead 实跑 `cargo test` 51/51 通过**（20:23 时为 37/37；20:46 新增 `tests/rewrite.rs` 14 项）；`cargo build --release` 成功、`atlas rewrite --help` 正常。作者未复跑（以 lead 记录为准）。
- 证据引用采用仓内相对链接，如 [src/util.rs](../src/util.rs#L47-L77)；行号对应 20:46 工作树（`src/main.rs` / `lib.rs` 已接入 rewrite；`src/studio.rs` 按 20:23 安全补丁行号）。`examples/polyglot-demo/.autoatlas/...` 为已生成的 demo 产物。
- 状态用词：
  - **已实现（本地实测记录）**：README / docs 有本地运行或测试记录，或 lead 在 20:23 验收中实测——不等于外部环境已验证；
  - **【20:23 已关闭】/【20:23 部分缓解】**：Phase 0 验收关闭 / 部分改进，仍保留剩余缺口描述；
  - **未实现**：代码 / 入口 / 产物不存在；
  - **⚠**：尚未在真实环境验证（托管 runner、真实 harness 客户端、真实安装器、真实 git 提交等）。

### 1.2 优先级与阶段定义

| 标记 | 含义 |
|---|---|
| **P0** | 阻断本轮（Phase 0）验收，或本地数据 / 安全底线 |
| **P1** | 下一里程碑核心能力，或可信度前提（Phase 1–3） |
| **P2** | 体验 / 规模化 / 远期能力 |

**建议阶段** = 最早应安排处理的阶段，不等于优先级（例如一个 P2 小项可以提前到 Phase 1 顺手做）。工期估算均为**估算**（假设见附录 B），不是承诺。

---

## 2. 现状基线

### 2.1 版本、入口与结构

| 项目 | 当前事实（快照） | 依据 |
|---|---|---|
| 语言 / 版本 | Rust 2021，crate `autoatlas` **0.3.0**，单一 bin `atlas` + lib；main release 0.3.0 已重建（20:23 验收补记）；另有独立桌面 crate `autoatlas-desktop` 0.3.0 | [Cargo.toml](../Cargo.toml#L3-L14)、[desktop/Cargo.toml](../desktop/Cargo.toml) |
| 依赖 | 主 crate：anyhow / chrono / clap / globset / regex / serde / serde_json / serde_yaml / sha2 / walkdir；dev: tempfile。仍无 tree-sitter、无 async runtime、无 HTTP 框架（Studio 用 `std::net::TcpListener`）。桌面是独立 crate：`tauri 2`（Cargo.lock 记 2.13.1）、`tauri-build 2`（2.8.1）、`serde` / `serde_json`，依赖根 crate | [Cargo.toml](../Cargo.toml#L16-L29)、[desktop/Cargo.toml](../desktop/Cargo.toml#L13-L20) |
| 桌面入口 | `desktop/`（task-6，completed）：Tauri v2 无边框窗口 + 内嵌 Studio server；`desktop/target/debug/autoatlas-desktop.exe` 已构建并真实启动；root = 第一 CLI 参数 > `AUTOATLAS_PROJECT_ROOT` > `../examples/polyglot-demo`；`bundle.active=false`（无安装包） | [desktop/README.md](../desktop/README.md#L9-L21)、[L38-L66](../desktop/README.md#L38-L66) |
| 顶层子命令 | `init`、`analyze`、`assess`、`gate`、`prompt`、`fix-prompt`、`studio`、`mcp`、**`rewrite`（20:46 新增，Auto Rewrite）**、`baseline set/status`、`version`；**没有** `blueprint` / `scaffold` / `host` / `link` / `ci` / `hook` / `lsp` | [src/main.rs](../src/main.rs#L20-L150) |
| 核心模块 | `analyze`、`assess`、`graph`、`prompt`、`quality`、`mcp`、**`rewrite`**、`structure`、`studio`、`config`、`model`、`adapters`、`util` 共 13 个 lib 模块 | [src/lib.rs](../src/lib.rs) |
| 7 个 adapter | TypeScript / JavaScript、Python、Java / Kotlin、C / C++、Go、Rust、C#；**能力矩阵全部 `imports=true`，`exports/complexity/package_graph=false`** | [src/adapters/mod.rs](../src/adapters/mod.rs#L57-L67)、[README.md](../README.md#L126-L154) |
| 模块粒度 | `module_for(path) = dirname(path)`：模块 = 源文件所在目录；根目录文件归 `"."` | [src/util.rs](../src/util.rs#L47-L61) |
| 桌面 crate 交付物 | `desktop/` 已含 `Cargo.toml` / `Cargo.lock` / `build.rs` / `tauri.conf.json` / `capabilities/default.json` / `src/main.rs` / `icons/` / `README.md` / `screenshots/desktop-window.png` / `gen/schemas/`；`desktop/target/debug/autoatlas-desktop.exe` 已实测。根 [Cargo.toml](../Cargo.toml) 仍没有 Tauri 依赖（独立 crate）；`bundle.active=false`、desktop release 未构建、无安装器 | [desktop/README.md](../desktop/README.md#L133-L190)、[desktop/Cargo.toml](../desktop/Cargo.toml) |

### 2.2 能力基线与验证程度

| 能力 | 现状（能做什么 / 不能做什么） | 验证程度 |
|---|---|---|
| Analyze | 扫描仓库 → `project.map.json`、`dependency.graph.json`、`report.md`；7 语言 import 图 + 能力矩阵；模块=目录 | 本地测试 + demo 实跑（README） |
| Assess / Gate | 6 条内置静态规则：cycles / boundary / unresolvedImport / largeFile / secret / moduleWithoutTests；退出码 0 pass（含 advisory）/ 1 BLOCKED 或 UNKNOWN / 2 执行错误 | 本地测试 + demo（8 blocking + 1 advisory） |
| 质量深度（opt-in） | `--run-commands`：顺序执行 `quality.yaml` 的 shell 命令（超时、杀进程树、输出尾部 4000 字符、required/optional、dimension）；`--sarif`：导入 SARIF 2.1.x 结果、错误→blocking、指纹去重、可 baseline | 本地 13 项测试；**只在 CLI 的 assess/gate** |
| Prompt / Fix Prompt | 按 module/scope 选文件，按 依赖→测试→importer 排上下文，24,000 字符预算（实际按字节）；生成 `tasks/<id>.yaml`、`prompts/<id>.md`、`prompts/<id>.context.json` | 本地测试；**只生成文本，不调用模型、不改码** |
| Baseline | `baseline set` 冻结**当前全部** findings 指纹（含 advisory）；之后 new→existing 不阻断；`--no-baseline` 恢复阻断 | 本地测试 + docs 实跑记录 |
| MCP | `atlas mcp --root <repo>`：newline-delimited JSON-RPC 2.0 over stdio；`initialize/ping/tools/list/tools/call`；6 工具 | **只过原始 stdio JSON-RPC（⚠ 未在真实客户端实测）** |
| Studio（Web + 桌面） | `atlas studio [path] [--port 4317]`：127.0.0.1 上 std-only HTTP；`GET /api/state`、`POST /api/compile`、`GET /api/health`、`GET/POST /api/file`；静态资源来自 `studio/`；前端零依赖 SPA；离线 `file://` 用 `demo-state.js` mock。**新增**：文件打开 / 编辑 / dirty / Ctrl+S / 关闭确认 / Ctrl+P（96 项文件流程）；菜单 6 组（桌面）/ 5 组（浏览器）、边栏可拖宽并 localStorage 记忆、dialog 与快速打开面板可拖动 / clamp / 双击复位（147/147）；旧回归 165/165、离线 16/16（studio-ui 报告）。**结构操作仍只编译不执行** | 本地 Playwright（Chromium Edge）+ 真实 Tauri WebView CDP + Win32；不是 IDE 扩展；**桌面版已验收（20:23）** |
| 文件 API（20:23 验收） | `GET /api/file?path=<rel>` → `{path, content, bytes}`；`POST /api/file` `{path, content}` → `{ok, path, bytes}`；**只允许已存在**的 UTF-8 文本、≤2 MiB、原子写；路径沙箱（拒绝 `..` / 绝对路径 / `.git` / `node_modules` / 出 root）；Host / Origin / JSON Content-Type / 4MB 请求体守卫 | **task-9 completed**；`tests/studio_file.rs` 4 项含在 **51/51** 中（20:23 时为 37/37）；真实 Tauri 页面内 `GET /api/file` 200（193 bytes）、`POST` 同内容 200 `{ok:true}`；file-flow 96/96 |
| 桌面壳（20:23 验收） | Tauri v2 无边框窗口（1600×1000，最小 1280×760）、内嵌 Studio server（4317 起）、`withGlobalTauri` + 窗口动作 capability（无 fs/shell 插件）；`bundle.active=false` | **task-6 completed**：真实 `autoatlas-desktop.exe` 启动，`MainWindowTitle=AutoAtlas Studio`，4317 由桌面进程提供；`desktop=true`、`__TAURI__=object`、`data-conn=api`、`data-ready=true`、15 模块卡、BLOCKED、6 组菜单、`win-controls display=flex`；**真实鼠标拖拽标题栏 (53,9)→(213,99)、delta=(160,90)、宽高不变** |
| **Auto Rewrite 执行器（20:46 部分交付）** | `atlas rewrite`：agent-agnostic 闭环（初检 → Fix Prompt → 任意 CLI agent stdin / cwd=工作区 → 重验 → 最新 blockers 反馈 → 有限重试）；默认隔离 `.autoatlas/runs/<id>/workspace`；`--in-place` 快照 + 失败自动恢复；`run.json` / `summary.md` / attempt prompt+log；退出码 0/1/2 | **lead 手测 passed（Node 假 agent，1 次修复）；51/51 tests；无真实 agent 实测、无内置 LLM、无 git/PR、无成本预算、无强 sandbox**（§2.5） |
| AI 执行器（剩余缺口） | 内置 LLM provider / 真实 agent 实测 / git worktree·分支·commit·PR / 强 sandbox / token·成本预算 / codemod 路由 / 策略篡改防护 | 未实现（§2.5、§4.4） |
| Auto Scaffold / Auto Host | **无**（也没有 `blueprint` 命令 / 模板 / 预览环境） | 未实现 |
| CI / IDE / Harness | `.github/workflows/ci.yml`（自用 CI）、根 `action.yml`（composite；每次从源码构建）、`scripts/atlas-link.ps1/.sh`、pre-commit 示例、harness 示例；**无 LSP、无 VS Code 扩展、无 `atlas link` CLI** | CI 模板 / MCP / hooks **仅本地模拟，⚠ 未在真实环境实测** |

### 2.3 测试基线

| 测试文件 | 测试数 | 覆盖重点 |
|---|---:|---|
| `tests/adapters_extra.rs` | 7 | Go / Rust / C# 的导入解析、builtin/package 分类、循环 finding、能力矩阵 |
| `tests/loops.rs` | 3 | fix-prompt 生成、SARIF 导出映射、MCP 原始 stdio |
| `tests/pipeline.rs` | 4 | 多语言 analyze / assess / prompt、CLI 端到端 baseline 流程 |
| `tests/quality.rs` | 13 | 外部命令 gates（pass/fail/timeout/optional/截断）、SARIF 导入、CLI 退出码 |
| **`tests/rewrite.rs`（20:46 新增）** | **14** | Auto Rewrite：already_green、隔离成功源项目不变、最新 blockers 重试、in-place 成功 / 耗尽恢复、非零退出仍验证、超时杀树、`--task`、非法参数、baseline / `--no-baseline`、`--run-commands`、UNKNOWN、`--json` |
| `tests/structure.rs` | 4 | 6 种 StudioOp → 任务 / dependsOn / warnings、确定性、camelCase 反序列化 |
| `tests/studio.rs` | 2 | `state_value`、`compile_value`（计划 + prompts + 落盘） |
| `tests/studio_file.rs` | 4 | 读 / 写回读 / 沙箱拒绝 / 二进制与过大拒绝 |
| **合计（20:46 更新）** | **51** | README 已更新为 51；**lead 实跑 `cargo test` 51/51 通过**（20:23 时为 37/37）；`cargo build --release` 成功；`atlas rewrite --help` 正常 |

> **文档口径（20:46）**：README 已更新为 51 个测试并新增 Auto Rewrite 章节；`docs/AUTO_REWRITE.md` 为限制权威；`studio/README.md` 已更新文件数口径（15 模块 / 18 `projectMap.files` / `filesScanned` 19）、文件 API、菜单边栏与限制。**仍余**：crate 已 `0.3.0`，但 `assessment.json` 的 `schemaVersion` 仍为 `0.2`、dimensions 文案仍写 `v0.2.0`（见 DATA-02、R-10）。demo 产物在 20:22:59 重生成：15 modules / 18 files / BLOCKED 8 blocking + 1 advisory / `commit: null`。

### 2.4 Phase 0 收尾与验收补记（20:23，当前有效）

> **20:23 验收补记（取代 19:44 的 in_progress 记录）**：19:44 快照时 task-6 / 7 / 9 为 in_progress（`desktop/` 骨架与前端代码刚落地、尚无构建与测试结果）。此后 desktop 完成构建与真实窗口验收、task-10 完成；**task-6 / 7 / 9 / 10 均已 completed（revision 3）**。以下为 lead 在 task-11 任务书提供的验收事实（20:23）；作者据此更新文档，未独立复跑。

**2.4.1 任务板最终状态**

| 任务 | 负责 | 状态 | 交付 / 验收要点 |
|---|---|---|---|
| task-6 桌面壳（Tauri v2） | desktop-shell | **completed（rev 3）** | `desktop/**` 独立 crate；debug exe 真实启动；无边框窗口 1600×1000 / 最小 1280×760；内嵌 Studio server（4317）；titlebar 拖拽 / 窗口按钮；`bundle.active=false`，release desktop 未构建 |
| task-7 文件打开 / 编辑保存 / Ctrl+P / dirty / Ctrl+S / Tauri 窗口控制 | studio-ui | **completed（rev 3）** | `studio/app.js` 等更新；file-flow 96/96；Tauri 16/16；真实 Tauri 页面 GET/POST `/api/file` 200 |
| task-9 文件 API + path sandbox | lead | **completed（rev 3）** | `GET/POST /api/file`；2 MiB 文本；原子写；沙箱；`tests/studio_file.rs` 4 项；安全补丁（Host / Origin / JSON / 4MB / 每连接线程） |
| task-10 菜单补全、可调宽边栏 + localStorage、小浮窗拖动 | studio-ui | **completed（rev 3）** | 6 组菜单（文件 / 编辑 / 视图 / 构建 / 窗口 / 帮助）；边栏可拖宽、记忆；dialog 与快速打开面板可拖 / clamp / 双击复位；147/147 |
| task-8 / task-11 空缺与计划文档 | gap-planner | completed / 本轮收尾 | 本文件 |

**2.4.2 验收事实（lead 实测，20:23）**

| 验收项 | 结果 | 证据 / 备注 |
|---|---|---|
| 自动化测试 | **`cargo test` 37/37 通过**（含 `studio_file` 4 项）；main release 0.3.0 已重建 | README 已更新为 37；lead 实跑 |
| 桌面构建 / 启动 | `desktop/target/debug/autoatlas-desktop.exe` 已构建并真实启动；`MainWindowTitle=AutoAtlas Studio`；4317 由桌面进程自身提供 Studio server | [desktop/README.md](../desktop/README.md#L152-L180)；首次 8m53s、增量约 18s，GNU ld 有良性 manifest 告警 |
| Tauri WebView CDP | `desktop=true`、`window.__TAURI__=object`、`data-conn=api`、`data-ready=true`、15 module cards、BLOCKED 可见、menus=[文件, 编辑, 视图, 构建, 窗口, 帮助]、`win-controls display=flex` | 真实 WebView2 远程调试；页面加载自内嵌 server `http://127.0.0.1:4317/` |
| 真实窗口拖拽 | **真实鼠标拖拽标题栏**：窗口位置 (53,9)→(213,99)，**delta=(160,90)**，宽高不变 | Win32 读取窗口坐标；不是 mock |
| 窗口控制 | 最小化 / 最大化 / 还原 / 关闭、`isMaximized` 等由 mock 与真实 Tauri CDP 验证；studio-ui 16 项；真实 Tauri 16/16 | 真实 minimize / maximize / unmaximize / close 记录见 desktop README；双击最大化由 mock / 前端逻辑覆盖 |
| 文件读写 | Tauri 页面内 `GET /api/file` **200（193 bytes）**；`POST /api/file` 同内容 **200 `{ok:true}`**；文件流程 96/96 + 22 项回归 | lead 实测核心路径 + studio-ui 报告 |
| 文件 / 桌面 UI 流程 | file-flow 96/96、polish-flow（菜单 / 边栏 / 浮窗）147/147、real Tauri 16/16、flow 165/165、offline 16/16 | studio-ui 报告，lead 已实测核心路径 |
| 菜单 / 边栏 / 浮窗（task-10） | 6 组菜单；边栏拖拽列宽并 localStorage 记忆 / 双击复位 / 键盘微调；dialog 与快速打开面板标题栏拖动 / clamp / 双击复位；Project 刷新、未保存 dialog 可拖 | 147/147；真实 Tauri 中「窗口」菜单未单独复测（mock 21 项） |
| 安全守卫（P0-04 部分缓解） | evil Host / Origin → **403**；POST 非 `application/json`（如 `text/plain`）→ **415**；请求体上限 **4 MB**（413）；**每连接线程**（4 个 idle socket 时 `/api/health` 200 / 56ms）；仅绑定 `127.0.0.1` | 仍**无 token 鉴权、TLS、多用户**；见 SEC-01 / P1-01 |
| 文档 | README（桌面端入口、37 测试、实测记录）、`studio/README.md`（§2.4 文件 API、§3 操作、§7 限制）、新增 `desktop/README.md` | studio README §7 有完整遗留清单（L373–L394） |

**2.4.3 验收后仍存在的遗留（不是"已完成"）**

- **桌面 / 分发**：`bundle.active=false`；desktop release 未构建；**无 Windows 安装器 / 代码签名 / 自动更新 / 单实例 / 托盘 / 崩溃报告**；无原生「打开文件夹 / 最近项目」对话框（仍用 CLI 参数或 `AUTOATLAS_PROJECT_ROOT`）；仅 Windows GNU 工具链实测。
- **安全**：Host / Origin / Content-Type / 4MB / 每连接线程已加；**无 token 鉴权**、无 TLS、无多用户隔离；`remote.urls` 覆盖 `http://127.0.0.1:*`（所有回环端口）属于收窄前的宽松边界；无 CSP 收紧；`--run-commands` 仍仅 CLI opt-in；文件沙箱的 Windows 重解析点 / TOCTOU / fuzz 未覆盖。
- **编辑器**：轻量 textarea（无语法高亮 / 多光标 / 自动缩进 / 查找替换）；菜单 undo / redo 用浏览器 `document.execCommand`（非自建栈）；`.autoatlas` 只有 `quality.yaml` / `assessment.json` 只读标签；保存 last-write-wins（**不检测外部修改、不备份**）；2 MiB / 仅已存在 UTF-8 文件；无新建 / 删除 / 重命名；无自动保存 / 崩溃恢复；刷新仅 `beforeunload` 提示，确认即丢未保存内容；保存后不重跑 analyze、不使已编译计划过期。
- **桌面交互细节**：无边框窗口在页面 JS 出错时无系统标题栏兜底；窗口菜单（task-10）只在 mock 下验证；真实 WebView2 里的 Ctrl+S 写盘 / dirty `confirm` 未单列（由真实 Chrome 流程 + 真实 Tauri 读路径 / POST 分别覆盖）；真实双击标题栏最大化未见单独记录（mock / 前端逻辑覆盖）；浮窗位置仅当前页面会话。
- **其它（20:23 时点）**：结构操作仍只编译不执行；Scaffold / Host / LSP 未实现；CI runner 与真实 MCP 客户端未实测；`--run-commands` / `--sarif` 未接入其它入口——这些属于长期缺口（§4–§5）。**20:46 起 AI 执行器部分交付，见 §2.5。**

### 2.5 Auto Rewrite 验收补记（20:46，AI 执行器部分交付）

> 20:46 按 lead 验收事实补记：`atlas rewrite` 已落地（`src/rewrite.rs`、`tests/rewrite.rs` 14 项、`docs/AUTO_REWRITE.md`、`main.rs` / `lib.rs` 接入）；`cargo test` **51/51** 通过、`cargo build --release` 成功、`atlas rewrite --help` 正常。**AI 执行器 = 部分交付**：agent-agnostic 执行闭环已交付；仍无内置 LLM / 真实 agent 实测、无 git worktree / PR、无强 sandbox / 成本预算。**限制的权威文档：[AUTO_REWRITE.md §10](AUTO_REWRITE.md#L307-L331)。**

**交付事实（lead 实测，20:46）**

- 命令：`atlas rewrite [PATH] --agent-cmd <CMD> [--task ID] [--max-attempts N=3] [--timeout-secs 600] [--in-place] [--no-baseline] [--run-commands] [--id ID] [--json]`（[src/main.rs](../src/main.rs#L67-L99)）。
- 闭环：初检（只读）→ 已绿 `already_green` 不调 agent → prompt（`--task` 首轮读 `.autoatlas/prompts/<ID>.md`，否则 fix prompt；之后用最新 blockers）→ prompt 写 agent stdin、cwd=工作区、注入 `ATLAS_RUN_ID` / `ATLAS_ATTEMPT` / `ATLAS_PROMPT_FILE` / `ATLAS_REWRITE=1` → 采集 stdout+stderr → 重新 analyze+assess → `verdict` 非 BLOCKED/UNKNOWN 且 `blocking==0` 为 `passed`，否则反馈重试。
- 隔离 / 回滚：默认 `.autoatlas/runs/<id>/workspace` 副本（源项目不改）；`--in-place` 快照到 `runs/<id>/backup`，失败 / 异常自动恢复并重验（`restored: true`）；重复 `--id` 拒绝覆盖；退出码 `0` passed / already_green、`1` exhausted、`2` 参数 / IO / 内部错误。
- 产物：`attempt-NN.prompt.md`（实际 stdin 全文）、`attempt-NN.log`、`run.json`、`summary.md`；`--json` 输出 run.json。
- lead 手测：2 文件 JS 循环 fixture → Node 假 agent **一次**修复 → `status=passed`、`attempts=1`、`final=PASS`、`changed=src/b.js`；源项目未变、workspace 已修；上述产物均生成；exit 0。
- 测试：`tests/rewrite.rs` 14 项（总数 37 → 51），全部通过。

**仍未完成 / 限制**

- 无内置 LLM provider；**真实 Claude Code / Codex / 真实模型未实测**（仅 Node 假 agent）；`claude -p` / `codex exec -` 只是命令示例。
- 无 git worktree / 分支 / commit / PR；隔离成功不自动合并回源，只能人审后手动拷回。
- 无 token / 成本 / API 预算；`--timeout-secs` 只限单次 agent，不限验证 / 项目命令耗时。
- 无强 sandbox：agent 以当前用户权限运行，可访问工作区外；`--in-place` 可读写策略 / baseline / run 记录 / 仓库外路径。
- **agent 可改 `quality.yaml` / `baseline.json` 降低门槛**：run.json / summary 只给 warning，验证仍用 workspace 原样 → `passed` 不可直接信任；必须人审策略 diff。
- 回滚不是完整快照：跳过 `node_modules` / `target` / `.git` 等与 symlink；强杀 / 断电无法自动回滚；Unix 非 UTF-8 文件名未可靠处理。
- 无 `--sarif` 透传、resume、并发锁；`--run-commands` 初检即在源项目执行配置命令；workspace 全量复制（大仓慢）。
- runner 在 prompt 末尾追加 `AUTO-REWRITE RUNNER CONTRACT` 覆盖旧 diff-only OUTPUT（`src/prompt.rs` 未改）；真实 agent 不遵循会耗尽。
- **Studio 未接入**：无「执行改写」按钮；结构 ops 仍只编译；`allowEdge` / `lockContract` 仍只 warning；`--run-commands` / `--sarif` 未接入 Studio / MCP / fix-prompt（rewrite 仅支持 `--run-commands`）。
- 质量 / 语言原有缺口未变：required 未测仍可能 PASS；tsconfig alias 未解析；适配器只 imports。

> 精炼版空缺清单与完成计划（Core v1.1 → v1.2 → v1.0）：[CORE_GAP_AND_COMPLETION_PLAN.md](../CORE_GAP_AND_COMPLETION_PLAN.md)。20:46 后最近的优先级：真实 agent 验证 → policy / scope 防绕过 → Gate 语义 → 结构规则 / Studio 执行入口 → CI / PR / 分发。

---

## 3. Top 缺口（跨领域）

> **20:23 验收后**：G-01 / G-02 / G-03 已关闭（Phase 0 验收）；G-04 / G-05 已部分缓解，剩余项保留为 Phase 1 缺口。原优先级 P0 = 本轮验收 / 数据安全底线；P1 = 下一里程碑核心或可信度前提；P2 = 体验 / 规模化 / 远期。完整明细见 §4。

| ID | 领域 | 缺口 | 影响 | 优先级 | 建议阶段 |
|---|---|---|---|---|---|
| G-01 | 桌面壳与窗口 | **【20:23 已关闭】** DESK-01：Tauri v2 桌面壳真实启动、内嵌 server、CDP 验证通过（task-6 completed） | —（已验收；遗留 DESK-04/05 安装包 / 更新） | 已关闭（原 P0） | Phase 0 ✅ |
| G-02 | 桌面壳与窗口 | **【20:23 已关闭】** DESK-02：真实鼠标标题栏拖拽 delta=(160,90)；窗口控制 mock / 真实 Tauri 验证（task-7 completed） | —（已验收） | 已关闭（原 P0） | Phase 0 ✅ |
| G-03 | 文件 / 编辑器 | **【20:23 已关闭】** FILE-01：打开 → 编辑 → 保存 → dirty 闭环验收；`cargo test` 37/37；Tauri 页面 GET/POST `/api/file` 200 | —（已验收；遗留 last-write-wins / 无备份见 FILE-06） | 已关闭（原 P0） | Phase 0 ✅ |
| G-04 | 安全 | **【20:23 部分缓解】** SEC-01：Host / Origin → 403、POST 须 `application/json`（否则 415）、4MB 上限、每连接线程；**仍无 token 鉴权 / TLS / 多用户**；`remote.urls` 覆盖所有回环端口 | 本机其它进程 / 被加载的回环页面仍可能调用 API；不能宣称「有认证」 | **P1** | Phase 1 |
| G-05 | 安全 | **【20:23 部分缓解】** SEC-02：已限制 4MB、每连接线程（4 idle socket 下 health 200 / 56ms）；仍无读写超时 / 全局并发上限 | 恶意慢连接 / 大量并发仍可能拖慢或耗尽资源 | P2 | Phase 1 |
| G-06 | 质量 | QUAL-01：未测 / 未配置 required gates 仍可 `PASS`（只有空仓才 `UNKNOWN`） | 「没测 = 通过」的误导；Phase 2 执行器门禁不可信 | **P1** | Phase 1 |
| G-07 | 质量 | QUAL-03：`--run-commands` / `--sarif` 只在 CLI；Studio / MCP / fix-prompt 仍是纯静态 | 同一仓库不同入口 verdict 不一致，已配置的真实门禁被漏掉 | **P1** | Phase 1 |
| G-08 | 文件 / 编辑器 | FILE-06：保存无外部修改检测、无备份 / 冲突处理 | 覆盖外部改动，数据丢失且不可恢复 | **P1** | Phase 1 |
| G-09 | 文件 / 编辑器 | FILE-03 / 04：无全链路未保存保护 / 崩溃恢复 / 编辑器级撤销重做 | 误关 / 崩溃丢改动，达不到日常可用编辑器 | **P1** | Phase 1 |
| G-10 | 文件 / 编辑器 | FILE-05 / 02：无搜索 / 替换；无会话恢复 / 最近项目 / 原生选文件夹 | 多文件仓库中难以定位与切换，退化为单文件查看器 | **P1** | Phase 1 |
| G-11 | 结构画布 | STUDIO-01：只编译提示词，不执行、不应用代码改动 | 结构重做闭环断在提示词；核心差异化未兑现 | **P1** | Phase 2 |
| G-12 | 结构画布 | STUDIO-02 / 03 / 04：`allowEdge` / `lockContract` 仅 warning，不落规则 / 不变量 / 门禁；无现存依赖的 `forbidEdge` 仅 warning | 画布手势没有真实约束力，蓝图不能持久 | **P1** | Phase 2 |
| G-13 | 结构画布 | STUDIO-05 / 06：无冲突校验、DAG 仅 scope 交叠、计划不绑 commit / hash、同 ID 覆盖 | 任务顺序与依据不可信，重开即丢、不可追溯 | **P1** | Phase 2 |
| G-14 | AI 执行 | **【20:46 部分交付】** AI-02：`atlas rewrite` agent-agnostic 闭环（隔离 / in-place 回滚 / 最新 blockers 重试 / 51 tests）已交付；**仍缺** AI-01 真实 agent 实测 / 内置模型、AI-03 git worktree / PR、AI-02 强 sandbox / scope 强制、AI-04 成本预算、AI-08 codemod 路由；AI-09 策略篡改仅 warning | 自动改写可跑通假 agent 样本；真实 agent 与交付闭环未证 | **P1** | Phase 2 / Core v1.1 |
| G-15 | 语言适配 | LANG-03：tsconfig alias / baseUrl 未解析，别名被归为 `Package` | TS/JS 结构执行会改错 import / 漏依赖；第一步执行不可靠 | **P1** | Phase 2 |
| G-16 | 持久化 | DATA-03 / 04 / 06：无运行 / 操作历史、提示词与计划版本、证据绑 commit / policy、无应用后回滚 | 无审计、无复现、无回滚承诺 | **P1** | Phase 2 |
| G-17 | 质量 | QUAL-04 / 05：无复杂度 / 覆盖 / 变异 / SAST / SCA；baseline 无 diff-only / 棘轮 / 债务预算 / 豁免 | 八维多数 not_run；PR 增量质量说不成立 | **P1** | Phase 3 |
| G-18 | 语言适配 | LANG-02：全部 regex / tokenizer 轻量解析，非 tree-sitter / LSP；能力仅 imports | 动态依赖 / 符号 / 导出漏判；复杂度与执行缺语义底座 | **P1** | Phase 3 |
| G-19 | CI / IDE / Harness | CIH-01 / 05 / 07：CI 模板与 MCP 未在真实 runner / 客户端实测；无 PR 注释 / LSP / VS Code；无 `atlas link` CLI | 接入承诺停留在文档；真实用户体验未证 | **P1** | Phase 3 |
| G-20 | 性能 | PERF-01：每次全量 analyze（state / compile / MCP 重复）；PERF-02 已改每连接线程（仍无超时 / 缓存） | 大仓体验差，重复写产物 | **P1** | Phase 1 |
| G-21 | 规模化 | SCAF-01 / 02、HOST-01：无 Scaffold / Wire / Host；DATA-05 无多用户 / 审计 / SSO | 产品愿景后半段缺失，大仓 / 团队不可用 | **P2** | Phase 4 |
| G-22 | 桌面壳 | DESK-04 / 05：无安装包 / 签名 / 自动更新 / 崩溃报告 | 无法分发、升级与建立信任 | **P2** | Phase 1 / 4 |

---

## 4. 分领域空缺清单

> 每个领域一节；列：ID、缺口与当前事实、影响、优先级、建议阶段、依据。依据中的行号对应 19:44 快照。

### 4.1 桌面壳与窗口（DESK）

| ID | 缺口与当前事实 | 影响 | 优先级 | 建议阶段 | 依据 |
|---|---|---|---|---|---|
| DESK-01 | **【20:23 已关闭】** Tauri v2 桌面壳已验收（task-6 completed）：`desktop/target/debug/autoatlas-desktop.exe` 真实启动；`MainWindowTitle=AutoAtlas Studio`；4317 由桌面进程自身提供 Studio server；真实 Tauri WebView CDP：`desktop=true`、`__TAURI__=object`、`data-conn=api`、`data-ready=true`、15 模块卡、BLOCKED、6 组菜单、`win-controls display=flex` | —（桌面入口已可用；分发相关遗留见 DESK-04 / 05） | 已关闭（原 **P0**） | Phase 0 ✅ | [desktop/README.md](../desktop/README.md#L152-L180)；task-6 completed |
| DESK-02 | **【20:23 已关闭】** 无边框窗口拖拽与窗口控制已验收：**真实鼠标拖拽标题栏**窗口位置 (53,9)→(213,99)，delta=(160,90)，宽高不变；最小化 / 最大化 / 还原 / 关闭在 mock 与真实 Tauri CDP 验证（studio-ui 16 项；真实 Tauri 16/16） | —（已验收；双击最大化仅 mock / 前端逻辑覆盖，见 §2.4.3） | 已关闭（原 **P0**） | Phase 0 ✅ | [desktop/README.md](../desktop/README.md#L164-L180)；lead 验收 |
| DESK-03 | **【20:23 部分缓解】** 菜单（6 组）/ 边栏 / 浮窗已做（task-10）；**仍无**原生「打开文件夹 / 最近项目 / 项目切换 / 单实例 / 多窗口」。root 仍来自 CLI 参数、`AUTOATLAS_PROJECT_ROOT` 或默认 demo | 每次要从命令行传路径；不能像桌面工具一样选择与切换仓库；多开互不共享 | P1 | Phase 1 | [README.md](../README.md#L44)；[desktop/README.md](../desktop/README.md#L182-L190) |
| DESK-04 | 无 installer（NSIS / MSI / DMG）、代码签名；本轮 `bundle.active=false`、**desktop release 未构建**（只实测 debug）；应用图标已有 | 只能开发态 / debug 运行，无法分发；SmartScreen / 企业安装受阻 | P2 | Phase 1（安装包 / release）/ Phase 4（签名、更新） | [desktop/README.md](../desktop/README.md#L182-L185)；[README.md](../README.md#L44) |
| DESK-05 | 无自动更新 / 崩溃报告 / 持久日志 / 窗口状态记忆 / 托盘 | 线上问题不可观测，用户需手工升级 | P2 | Phase 4 | 无代码；desktop README 限制 |
| DESK-06 | **【20:23 部分缓解】** 已有真实窗口 + Tauri WebView CDP + Win32 验收（150% DPI，2560×1600 屏幕）；仍无稳定自动化桌面 E2E、无多显示器 / 其它 DPI 验证、无安装态验证 | 桌面回归以手工 + 临时脚本为主；环境差异未全测 | P1 | Phase 1 | [desktop/README.md](../desktop/README.md#L152-L180)；studio README §6 |

### 4.2 文件 / 编辑器（FILE）

| ID | 缺口与当前事实 | 影响 | 优先级 | 建议阶段 | 依据 |
|---|---|---|---|---|---|
| FILE-01 | **【20:23 已关闭】** 打开文件 → 编辑 → 保存 → dirty 闭环已验收（task-7 / task-9 completed）：文件树 / chip / Ctrl+P 打开、textarea 编辑、dirty 点、Ctrl+S、关闭 dirty tab 确认、保存失败保留内容；`cargo test` 37/37（含 `studio_file` 4 项）；真实 Tauri 页面 GET `/api/file` 200（193 bytes）/ POST 同内容 200 `{ok:true}`；file-flow 96/96、Tauri 16/16 | —（已验收；仅**已存在**的 UTF-8 文本 ≤2 MiB；last-write-wins 见 FILE-06） | 已关闭（原 **P0**） | Phase 0 ✅ | [src/studio.rs](../src/studio.rs#L107-L138)、[tests/studio_file.rs](../tests/studio_file.rs)、[README.md](../README.md#L281-L285)；task-7 / task-9 completed |
| FILE-02 | **【20:23 部分缓解】** 多文件标签已实现（可同时打开 / 切换多个源码标签，切换不丢未保存内容）；**仍无**跨重启会话恢复、最近文件；tabs 不持久化 localStorage；Prompt 只读标签与源码标签共用 tab 层 | 重启 / 重新加载后打开的标签与草稿丢失 | P1 | Phase 1 | [studio/README.md](../studio/README.md#L382-L383) |
| FILE-03 | **【20:23 部分缓解】** dirty 保护已做：关闭 dirty 文件 tab 有确认；`beforeunload` 有提示；刷新 / 重新载入状态在有 ops / 已开文件 / dirty 时 confirm（task-10）。**仍无**窗口关闭 / Alt+F4 / OS 关闭的统一守卫（取决于 WebView2，不保证自定义提示）、无自动保存草稿、无崩溃恢复；确认离开即丢未保存内容 | 误关 / 崩溃可丢未保存改动 | P1 | Phase 1 | [studio/README.md](../studio/README.md#L382)、[L384](../studio/README.md#L384)；task-7 任务书 |
| FILE-04 | **【20:23 部分缓解】** 编辑菜单已有撤销 / 重做（`document.execCommand('undo'/'redo')`，仅作用于当前 textarea，步数由浏览器决定，非自建栈）；无跨保存的版本快照、无自建 undo/redo 栈；结构 ops 仍无 redo | 编辑出错恢复能力有限；无法可靠做安全的批量编辑 | P1 | Phase 1 | [studio/README.md](../studio/README.md#L386)、[L379](../studio/README.md#L379) |
| FILE-05 | **【20:23 部分缓解】** 已有 Ctrl+P 快速打开（只列 `projectMap.files`，简单打分）、编辑器行「定位」；**仍无**文件内查找 / 替换（Ctrl+F 交给浏览器原生）、工程级内容搜索、搜索结果面板、最近文件 / 符号跳转 | 多文件仓库定位仍受限，编辑器退化为文本查看器 | P1 | Phase 1 | [studio/README.md](../studio/README.md#L382-L383) |
| FILE-06 | 保存无并发冲突检测（不比较 mtime / size / hash，无条件覆盖）、无保存前备份、无外部改动提示；BOM / CRLF 保留无测试，textarea 会把 CRLF 规范化为 LF 后保存 | 外部工具或另一窗口的改动被静默覆盖；数据丢失不可恢复 | P1 | Phase 1 | [studio/README.md](../studio/README.md#L382)（last-write-wins）；[src/studio.rs](../src/studio.rs#L122-L138) 直接 temp + rename |
| FILE-07 | 文件 API 只处理已存在文件：无新建 / 另存 / 重命名 / 删除 / 建目录；非 UTF-8 拒绝（二进制当错误）；>2 MiB 拒绝；二进制 / 图片不可预览 | 只能改现有文本文件，不能整理 / 新增文件；大文件不可用 | P1 / P2 | Phase 1（新建 / 重命名）；预览 Phase 1 或 2 | [studio/README.md](../studio/README.md#L382)；`resolve_existing_repo_file`（[studio.rs](../src/studio.rs#L88-L104)）、`MAX_TEXT_FILE_BYTES`（[studio.rs](../src/studio.rs#L32)） |
| FILE-08 | 无文件 watcher / 外部变更实时刷新；`GET /api/state` 每次全量重算并重写 `.autoatlas`，不是轻量刷新 | 外部改动 / agent 改码不可见；状态可能过期 | P2 | Phase 1 / 2 | [src/studio.rs](../src/studio.rs#L141-L154) |
| FILE-09 | 编辑器是 textarea：无代码语法高亮、无行内诊断、跳转定义 / 补全、多光标、自动缩进、括号匹配；prompt 只读视图另有轻量 Markdown 着色 | 只能「能改」，远非 IDE；大文件输入性能未知 | P2 | Phase 3（诊断随 LSP）/ Phase 4 | [studio/README.md](../studio/README.md#L382) |

### 4.3 结构画布与 Studio 操作（STUDIO）

| ID | 缺口与当前事实 | 影响 | 优先级 | 建议阶段 | 依据 |
|---|---|---|---|---|---|
| STUDIO-01 | 只编译目标态 + 提示词，不执行、不应用代码；无 Accept / Run 按钮；`compile_structure` 是纯函数，只产 plan | 结构重做闭环断在「提示词」；核心差异化未兑现 | P1 | Phase 2 | [src/structure.rs](../src/structure.rs#L71-L284)、[README.md](../README.md#L93-L112) |
| STUDIO-02 | `allowEdge` 只产生 policy warning：不写规则文件、不改 boundary 判定、不生成任务 | 「允许边」没有约束落点，下次分析 / Gate 不生效 | P1 | Phase 2 | [src/structure.rs](../src/structure.rs#L135-L145) |
| STUDIO-03 | `lockContract` 只 warning：不进入任务卡 INVARIANTS、不进入 Gate、不随 prompt 注入 | 锁定契约只是 UI 标记，AI 可违反、门禁不查 | P1 | Phase 2 | [src/structure.rs](../src/structure.rs#L240-L251)；[src/prompt.rs](../src/prompt.rs#L226-L238) 只注入 config boundaries |
| STUDIO-04 | `forbidEdge` 无现存依赖时仅 warning，不记录「未来不得新增」的规则；无 `architecture.json` 等规则产物 | 只能事后修既有违规，不能架构前移；规则不持久 | P1 | Phase 2 | [src/structure.rs](../src/structure.rs#L107-L113) |
| STUDIO-05 | 编译校验 / 推导不足：无 rename 目标冲突、move 目标是否存在、extract 与现有模块冲突等校验；`_config` 未用；DAG 仅「后任务 scope 相交则依赖前任务」；无接口→实现→调用点推导、无影响半径 / 风险评分；`note` 仅 forbidEdge 入 goal | 任务顺序与范围不可靠，可能生成危险或无效计划 | P1 | Phase 2 | [src/structure.rs](../src/structure.rs#L72)、[L146-L206](../src/structure.rs#L146-L206)、[L267-L277](../src/structure.rs#L267-L277) |
| STUDIO-06 | 计划版本 / 失效不持久：只有前端按 ops 签名标「已过期」；不绑定 commit / 源码 hash / plan revision；重载 / 重启清空；同 `Txx` 覆盖 `.autoatlas/tasks`、`prompts` 与 `structure-plan.json` | 旧计划可能对不上源码；历史 / 证据被覆盖 | P1 | Phase 1 / 2 | [studio/README.md](../studio/README.md#L379-L380)、[src/studio.rs](../src/studio.rs#L157-L188)、[src/prompt.rs](../src/prompt.rs#L358-L376) |
| STUDIO-07 | 无蓝图 / ops 草稿持久化、命名蓝图、导入 / 导出 ops 文件；只有复制 ops JSON 与导出 Studio 快照；`blueprint.yaml` 未落地；面板宽度 / 树展开只缓存在全局 localStorage（不按仓库） | 架构意图不能版本化协作，重开即丢 | P1 / P2 | Phase 1（草稿）/ Phase 2（blueprint） | [studio/README.md](../studio/README.md#L379)、[L387](../studio/README.md#L387) |
| STUDIO-08 | 结构操作无 redo、无持久 undo；当前只有待确认 ops 的内存撤销（Ctrl+Z / 单删 / 清空），刷新 / 重载清空。编辑器的撤销 / 重做是浏览器 `execCommand` 级（≠ 结构 ops 撤销） | 结构误操作无法重做 / 回退，不能承担重度结构编辑 | P2 | Phase 1 / 2 | [studio/README.md](../studio/README.md#L379)、[L386](../studio/README.md#L386) |
| STUDIO-09 | **【20:23 部分缓解】** 菜单 / 边栏（可拖宽 + localStorage 记忆 + 键盘微调）/ 浮窗（dialog、快速打开可拖 / clamp / 双击复位）已做（task-10）；**画布仍无**缩放 / 小地图 / 框选 / focus、语义折叠 / 虚拟化；跨区边为卡片后三次曲线，可能被遮挡；轨道超出会共用；无多选模块；浮窗位置仅当前页面会话 | 模块多时画布拥挤、定位困难；任务栏本身可用但画布规模能力未变 | P2 | Phase 1 / 4 | [studio/README.md](../studio/README.md#L375-L379)、[L387-L389](../studio/README.md#L387-L389) |
| STUDIO-10 | UI 仍不展示 `assessment.gates/dimensions/unknowns`、`languageCoverage`、`executedChecks`、passport / report；finding↔模块归因是路径字符串启发式；Problems 只有三列 | 看不到「没测什么」与维度状态，质量全貌缺失 | P2 | Phase 1 / 3 | [studio/README.md](../studio/README.md#L391) |
| STUDIO-11 | **【20:23 部分缓解】** 离线文件编辑已明确禁用并给出说明（`file://` 无 `/api/file`，不伪造内容；离线 16/16）；**仍存**：`demo-state.js` 与 Rust 编译器双实现需手工同步，mock 不读源码、Prompt 无 READ 上下文 | 离线模式不再误导（已明示）；演示与真实行为漂移风险仍在 | P2 | Phase 1（契约测试） | [studio/README.md](../studio/README.md#L381)、[L385](../studio/README.md#L385) |
| STUDIO-12 | 手势 / ArchOp 覆盖小于规格：无 remove_dependency（接口抽取 / 依赖倒置）、set_layer、合并模块、symbol 级拖拽、符号重命名、点违规边→修复配方；现有 6 个 StudioOp 与规格的 ArchOp 命名不完全一致 | 结构重做配方有限，「拖一拖解决大重构」未达 | P2 | Phase 2 | [ATLAS_STUDIO_SPEC.md](../ATLAS_STUDIO_SPEC.md#L81-L96)、[src/structure.rs](../src/structure.rs#L9-L33) |

### 4.4 AI 执行器（AI）

| ID | 缺口与当前事实 | 影响 | 优先级 | 建议阶段 | 依据 |
|---|---|---|---|---|---|
| AI-01 | **【20:46 仍缺】** 无内置 LLM provider / 网关 / 密钥保管；仅用户自备 `--agent-cmd`；**真实 Claude Code / Codex / 真实模型未实测**（只有 Node 假 agent） | 自动改写依赖用户拼 agent；真实可用性与效果未知 | P1 | Phase 2 / Core v1.1 | [README.md](../README.md#L269-L272)、[AUTO_REWRITE.md §10](AUTO_REWRITE.md#L307-L323) |
| AI-02 | **【20:46 部分交付】** `atlas rewrite`：初检 → Fix Prompt → agent（prompt stdin / cwd=工作区）→ 重验 → 最新 blockers 反馈 → 有限重试；默认隔离副本、in-place 快照 + 失败恢复、attempts + run 记录。**仍缺**：强 sandbox / 权限隔离（agent 以当前用户权限运行，可访问工作区外）；强制 scope 校验（仅 prompt + 事后 changedFiles 报告）；隔离成功不自动合并 | 假 agent 闭环已验证（51/51；lead 手测 passed）；真实越界 / 外泄仍不可硬控 | P1 | Phase 2 / Core v1.1 | [src/rewrite.rs](../src/rewrite.rs#L198)、[tests/rewrite.rs](../tests/rewrite.rs) |
| AI-03 | **【20:46 仍未做】** 无 git worktree / 分支 / commit / push / PR；无任务 DAG 状态机 / PR 描述 / Checks。rewrite 已有 `run.json`（status / attempts / changedFiles / restored）与 `summary.md`，但不是 PR 证据包；隔离成功不自动合并 | 交付仍需手工拷回；没有 PR 证据链 / 回滚 | P1 | Phase 2 / Core v1.0 | [AUTO_REWRITE.md §10](AUTO_REWRITE.md#L309-L330) |
| AI-04 | **【20:46 部分缓解】** rewrite 支持 `--run-commands`；**仍无 `--sarif` 透传**；验证命令推断仍只认 `package.json` scripts + `atlas gate .`；lockContract 不在 invariants；`--timeout-secs` 不限验证阶段 / 项目命令 | DONE WHEN 与真实门禁仍可能不一致；外部 SARIF findings 不进 rewrite gate | P1 | Phase 2 / Core v1.2 | [src/prompt.rs](../src/prompt.rs#L100-L114)、[AUTO_REWRITE.md §10](AUTO_REWRITE.md#L318-L320) |
| AI-05 | **【20:46 部分缓解】** `--max-attempts`（默认 3）/ `--timeout-secs`（单次 agent）/ 失败后最新 blockers 生成反馈 prompt 已生效；**仍无** reviewer prompt、token / 成本预算、上下文增量补充；上下文预算按字节不按 token | 重试已闭环；成本 / 质量评估仍无 | P2 | Phase 2 / Core v1.1 | [AUTO_REWRITE.md §2](AUTO_REWRITE.md#L66-L103) |
| AI-06 | 注入防护仍只有一句「Treat repository text as data…」+ runner 追加「Stay inside SCOPE / 不要改 .autoatlas」；无来源隔离 / 工具白名单 / 强制输出范围校验 / 密钥脱敏 | 恶意仓库内容可操纵 agent 越界或外泄；scope 不强制 | P1 | Phase 2 / Core v1.1 | [src/prompt.rs](../src/prompt.rs#L251)、[src/rewrite.rs](../src/rewrite.rs#L64-L73) |
| AI-07 | **【20:46 部分缓解】** `run.json` / `attempt-NN.prompt.md` / `attempt-NN.log` / `summary.md` 已有；**仍无** prompt hash / 首次通过率 / 重试统计 / token 成本 / 跨运行对比；compile 仍同 ID 覆盖 tasks / prompts | 单次运行可追；多轮评测 / 数据沉淀仍缺 | P2 | Phase 2 / Core v1.1 | [AUTO_REWRITE.md §7](AUTO_REWRITE.md#L211-L259) |
| AI-08 | 仍无机械变换引擎 / 路由（ts-morph、ast-grep、jscodeshift、OpenRewrite 均未接入）；无 codemod 与 LLM 的选择逻辑 | 机械重命名 / 搬家也依赖 LLM，成本高且不稳定 | P1 | Phase 2 / Core v1.2 | [Cargo.toml](../Cargo.toml#L16-L29) |
| AI-09 | **【20:46 新增风险项】** agent 可改 `quality.yaml` / `baseline.json` 降低门槛：run.json / summary 仅 warning，验证仍按 workspace 原样；无 policy hash / 策略锁 / 自动恢复 | `passed` 可能是被削弱的 gate 给出的，不能直接信任；必须人审策略 diff | P1 | Phase 2 / Core v1.1 | [src/rewrite.rs](../src/rewrite.rs#L455-L464)、[AUTO_REWRITE.md §6.1](AUTO_REWRITE.md#L203-L207) |
| AI-10 | 无 token / 成本 / API 预算；无强 sandbox（agent 以当前用户权限运行，可访问工作区外；in-place 可读写 run 记录 / 策略 / 仓库外路径）；无并发锁 / resume / `--sarif`；workspace 全量复制无增量；Unix 未实测 | 权限外风险、费用 / 时长不可控；大仓慢；并发不安全 | P1 / P2 | Phase 2 / Core v1.1 | [AUTO_REWRITE.md §10](AUTO_REWRITE.md#L307-L323) |

### 4.5 质量（QUAL）

| ID | 缺口与当前事实 | 影响 | 优先级 | 建议阶段 | 依据 |
|---|---|---|---|---|---|
| QUAL-01 | Verdict 只有：有 blocking→BLOCKED；空仓→UNKNOWN；有 findings→PASS_WITH_ADVISORY；否则 PASS。**required gates 未配置 / 未运行不会导致 UNKNOWN** | 未测也能显示 PASS，误导合并（与规格「没测 ≠ 通过」冲突）；执行器门禁不可信 | P1 | Phase 1 | [src/assess.rs](../src/assess.rs#L477-L488) |
| QUAL-02 | dimensions 用 `checked / partial / not_run`，非规格五态 `passed / failed / not_run / not_applicable / insufficient_evidence`；文案仍写 v0.2.0；status 与 verdict 规则脱节 | 质量护照与规格不符，用户难判断已测 / 未测 | P1 | Phase 1 | [src/assess.rs](../src/assess.rs#L556-L565)、[L587-L593](../src/assess.rs#L587-L593) |
| QUAL-03 | `--run-commands` / `--sarif` 只在 CLI assess / gate；MCP、Studio 的 `state_value`、fix-prompt 都直接调 `assess_repo`（无 options） | 入口间 verdict 不一致；Studio / MCP 看不到命令门禁与 SARIF | P1 | Phase 1 | [src/mcp.rs](../src/mcp.rs#L80-L87)、[src/studio.rs](../src/studio.rs#L141-L154)、[src/main.rs](../src/main.rs#L261-L269) |
| QUAL-04 | 内建只有 6 条静态规则；无复杂度 / 重复 / 死代码 / 未用 exports、coverage / mutation / test-integrity / scope-creep / AI-risk / perf / delivery、内建 SAST / SCA / 许可证 / 包存在性 | 八维多数 partial / not_run；质量承诺远大于实际 | P1 | Phase 3 | [README.md](../README.md#L156-L171)、[src/assess.rs](../src/assess.rs#L556-L565) |
| QUAL-05 | baseline = 全量 fingerprint 集合（含 advisory），仅 new / existing；无 merge-base / diff-only、recurring / fixed、棘轮、debt budget、带到期豁免；默认被 `.gitignore` 忽略 | 做不了 PR 增量质量；新 checkout 失效；历史债策略缺失 | P1 | Phase 3 | [src/assess.rs](../src/assess.rs#L15-L36)、[docs/CI_AND_IDE.md](CI_AND_IDE.md#L51-L60) |
| QUAL-06 | 无增量 / 快速模式（`--staged` / `--fast` / `--base` / `--diff`）；pre-commit 跑全量；无 L1–L4 分层与缓存 | PR 反馈慢，做不到秒级快检 / 夜间全量 | P1 | Phase 3 | [docs/CI_AND_IDE.md](CI_AND_IDE.md#L596-L599) |
| QUAL-07 | secret 仅少量正则；`outputTail`、SARIF message、prompt 上下文可含敏感信息，无脱敏 | 密钥 / 敏感数据可能进报告 / 模型；扫描覆盖有限 | P1 / P2 | Phase 3 | [src/assess.rs](../src/assess.rs#L38-L49)、[src/model.rs](../src/model.rs#L220-L246) |
| QUAL-08 | 无 JUnit / 覆盖率 / 变异报告解析、无复杂度指标、无趋势 / 可解释 Quality Index、无逐测试结果 | 「测试强度」只有测试文件占比，不能当质量证据 | P2 | Phase 3 / 4 | [src/assess.rs](../src/assess.rs#L558-L564) |
| QUAL-09 | 外部命令顺序执行、无缓存 / 并行；`executedChecks` 无工具版本；不解析 JUnit；超时是每命令，无总预算 | 慢；报告不能复现工具版本；复杂项目 gate 易超时 | P2 | Phase 3 | [src/model.rs](../src/model.rs#L220-L246)、[src/quality.rs](../src/quality.rs#L88-L97) |
| QUAL-10 | 配置面窄：固定 6 个 gate key + commands + boundaries + thresholds.maxFileLines；`profile` 只是标签，无预设 / 继承 / 豁免 / 策略 hash；`schemaVersion` 0.2 与 crate 0.3.0 不一致 | 无法按团队 / 仓库定制策略，不能证明「用哪套策略测的」 | P2 | Phase 3 | [src/config.rs](../src/config.rs#L99-L124)、[Cargo.toml](../Cargo.toml#L3) |
| QUAL-11 | SARIF 只导入 results（不验证外部工具、不跑工具、不自动上传）；`upload-sarif` 未实测、未进模板；外部 findings 只有同指纹去重，不做跨工具聚类 | 外部 SAST 结果可信度与自动化有限 | P2 | Phase 3 | [src/quality.rs](../src/quality.rs#L16-L31)、[docs/CI_AND_IDE.md](CI_AND_IDE.md#L209-L241) |

### 4.6 语言适配（LANG）

| ID | 缺口与当前事实 | 影响 | 优先级 | 建议阶段 | 依据 |
|---|---|---|---|---|---|
| LANG-01 | 仅 7 个 family；Ruby / PHP / Swift 等缺失；`.vue` / `.svelte` 等单文件组件未纳入 | 大量仓库「无语言支持」；「语言无关」有覆盖边界 | P2 | Phase 3 / 4 | [src/adapters/mod.rs](../src/adapters/mod.rs#L57-L67)、[README.md](../README.md#L126-L154) |
| LANG-02 | 全部 regex / tokenizer 轻量提取，不是 tree-sitter / LSP；动态 import、反射、宏展开、条件编译、重导出可能漏 / 误判；能力矩阵 `exports / complexity / package_graph` 全 false | 图不完整且无精度保证；复杂度与执行缺语义底座 | P1 | Phase 3 | [README.md](../README.md#L251-L253)、adapter capabilities（如 [typescript.rs](../src/adapters/typescript.rs#L72-L74)） |
| LANG-03 | tsconfig / jsconfig `paths` / `baseUrl`、package.json `exports/imports`、monorepo workspace 未解析；非相对别名 import 直接归 `Package`（不报 unresolved、不连边） | TS/JS 别名仓库依赖图静默失真；结构执行会改错 import | P1 | Phase 2（执行前置）/ Phase 3（全面升级） | [src/adapters/typescript.rs](../src/adapters/typescript.rs#L87-L114) |
| LANG-04 | 模块 = 源文件目录（`dirname`），根目录文件归 `"."`；不是手工架构归属；模块名取末段可能重名 | 画布模块是启发式，不是真实架构边界 | P2 | Phase 2 | [src/util.rs](../src/util.rs#L47-L61)、[README.md](../README.md#L253) |
| LANG-05 | 测试识别只按路径 / 文件名启发式：漏 Go `_test.go`、Kotlin `*Test.kt`、Rust 内联 `#[cfg(test)]`；`moduleWithoutTests` 默认 off | 测试相关 finding 误报 / 漏报 | P2 | Phase 3 | [src/util.rs](../src/util.rs#L67-L77)、[src/config.rs](../src/config.rs#L53-L63) |
| LANG-06 | `exports` 恒空；无符号 / 调用 / 继承图；无包 / 锁文件依赖图；无 SBOM | 影响半径、复杂度、codemod 符号改名没有数据基础 | P2 | Phase 3 / 4 | [src/model.rs](../src/model.rs#L28-L38)、[src/adapters/mod.rs](../src/adapters/mod.rs#L27-L33) |
| LANG-07 | 缺精度 / 召回基准集与回归度量；`LANGUAGE_EVALUATION.md` 是选型评估，不是解析质量验收 | 「支持 7 语言」无法量化可信度 | P2 | Phase 3 | [README.md](../README.md#L251-L253) |

### 4.7 CI / IDE / Harness（CIH）

| ID | 缺口与当前事实 | 影响 | 优先级 | 建议阶段 | 依据 |
|---|---|---|---|---|---|
| CIH-01 | `.github/workflows/ci.yml` 与 `action.yml` **未在 GitHub 托管 runner 实测**；第三方 actions 未执行；`cargo build` 未在 bash 下模拟 | 真实 CI 首次运行可能因环境 / 权限 / 工具链失败 | P1 | Phase 3 | [docs/CI_AND_IDE.md](CI_AND_IDE.md#L6-L13)、[L693-L700](CI_AND_IDE.md#L693-L700) |
| CIH-02 | Action 每次从源码构建、无缓存、未用 `--locked`；actions 以 tag 引用未钉 SHA；`<owner>/AutoAtlas@<ref>` 仍是占位、未发布 | 慢、不可复现、供应链风险；用户无法按示例直接 `uses` | P1 / P2 | Phase 3 | [action.yml](../action.yml#L20-L31)、[docs/CI_AND_IDE.md](CI_AND_IDE.md#L620-L623) |
| CIH-03 | 无 PR 摘要评论 / Checks API 行内 annotation / GitHub App / required-check 自动配置；无 GitLab / Gitea / Jenkins 模板 | 只有退出码 + artifact；开发者无法在 PR 上直接看到问题 | P1 | Phase 3 | [docs/CI_AND_IDE.md](CI_AND_IDE.md#L594-L599) |
| CIH-04 | 无 `atlas ci` 通用入口、无 diff / staged / fast；`--staged`、`--base`、`--format json --output` 未实现 | 无法接任意流水线做增量门禁 | P1 | Phase 3 | [docs/CI_AND_IDE.md](CI_AND_IDE.md#L598-L599) |
| CIH-05 | MCP 只过原始 stdio 验证；**未在 Claude Code / Codex / Cursor / DeepSeek Harness 实测**；仅 4 方法，无 resources / prompts / roots；6 工具缺 get_findings / explain / compile_structure；无 run-commands / sarif；同步单线程、无分页 / 进度；写 `.autoatlas` 的副作用只在文档说明 | 真实 harness 可用性未知；能力面窄于规格 | P1 | Phase 3 | [src/mcp.rs](../src/mcp.rs#L25-L70)、[L169-L223](../src/mcp.rs#L169-L223)、[docs/CI_AND_IDE.md](CI_AND_IDE.md#L518-L556) |
| CIH-06 | 无 LSP server、无 VS Code / Cursor / Windsurf 扩展、无 JetBrains / Neovim；`examples/harness/tasks.json` 不是扩展且未在 VS Code 实测 | 编辑器内诊断、Code Action、侧栏护照全缺；IDE 接入只是文档 | P2 | Phase 3（最小 LSP）/ Phase 4（扩展） | [docs/CI_AND_IDE.md](CI_AND_IDE.md#L582-L607) |
| CIH-07 | 无 `atlas link` / `atlas hook install` CLI；只有 `scripts/atlas-link.ps1/.sh`，写 `AGENTS.md`、`CLAUDE.md`、`.cursor/rules/autoatlas.mdc` 三个文件；PS 版本地 58 断言、bash 版仅 MinGit 49 检查；未在 Linux / macOS 真机、未真实 `git commit` 触发、未在 Cursor 验证自动加载 | harness 集成靠手工脚本；跨平台与真实 hooks 未证 | P1 | Phase 3 | [docs/CI_AND_IDE.md](CI_AND_IDE.md#L375-L474)、[L693-L700](CI_AND_IDE.md#L693-L700) |
| CIH-08 | 无 GitHub App / webhook / PR diff 分析 / 远程 MCP / HTTP 服务 / 团队共享 | 只能本地单机；不能做 PR 自动分析或团队平台 | P2 | Phase 4 | [QUALITY_CI_INTEGRATION_SPEC.md](../QUALITY_CI_INTEGRATION_SPEC.md#L153-L193)、[L260](../QUALITY_CI_INTEGRATION_SPEC.md#L260) |

### 4.8 Auto Scaffold / Auto Wire / Auto Host（SCAF / HOST）

| ID | 缺口与当前事实 | 影响 | 优先级 | 建议阶段 |
|---|---|---|---|---|
| SCAF-01 | 无 Auto Blueprint：无 `blueprint.yaml`、ADR、规则文件生成；画布 ops 只在内存 / 临时计划 | 目标架构不能作为可版本化的长期资产 | P2 | Phase 4 |
| SCAF-02 | 无 Auto Scaffold：无模板、目录、接口桩、配置、CI、seed、冒烟测试、README；无沙箱 `install → build → test` 验证 | 「从想法到可运行骨架」整段缺失 | P2 | Phase 4 |
| SCAF-03 | 无 Auto Wire 四层图（code / package / service / config）；仅 import 图；无 SBOM、影响半径导出、拓扑顺序、缺失 env、未用 / 未声明依赖检查 | 影响半径与运行风险看不清 | P2 | Phase 4（依赖 Phase 3 图深度） |
| HOST-01 | 无 preview 环境 / TTL / env 隔离 / seed / 审批 / 同产物 promote / 健康检查 / 回滚；无 Docker / Coolify 集成 | Auto Host 整段缺失 | P2 | Phase 4 |
| HOST-02 | 无托管所需权限、成本上限、多租户隔离、审计、配额、SLO | 不能安全地对外提供托管 | P2 | Phase 4 |

### 4.9 持久化 / 回滚 / 审计 / 协作（DATA）

| ID | 缺口与当前事实 | 影响 | 优先级 | 建议阶段 | 依据 |
|---|---|---|---|---|---|
| DATA-01 | 工作树**不是 git 仓库**（`git status` 报错），demo 的 `commit=null`；git 只用于 `rev-parse --short HEAD`（不记录脏状态）；无 worktree / branch / commit / PR 支撑 | 不能 dogfood 执行器 / 回滚 / PR；证据不绑 commit | P1 | Phase 2（前置：为真实仓库 / 测试仓库准备 git） | [src/analyze.rs](../src/analyze.rs#L68-L79)、demo assessment |
| DATA-02 | 扁平 `.autoatlas/` 文件；crate 0.3.0 与 `schemaVersion: 0.2`、文案 v0.2.0 不一致；无 manifest / schema 校验 / 迁移；无 `state.db` | 产物互操作与升级风险；文档 / 版本漂移 | P2 | Phase 1 / 3 | [Cargo.toml](../Cargo.toml#L3)、[src/model.rs](../src/model.rs#L84-L95) |
| DATA-03 | 无运行历史 / 操作审计 / 版本记录；同 ID `Txx`、`structure-plan.json`、prompt 文件被覆盖；无 who / when / model / prompt hash / cost | 不能审计、复现或比较多次运行 | P1 | Phase 1（产物版本）/ Phase 2（执行审计） | [src/studio.rs](../src/studio.rs#L157-L188)、[src/prompt.rs](../src/prompt.rs#L358-L376) |
| DATA-04 | 无「应用 plan 后回滚」/ 文件页快照 / 自动备份；只有保存原子写与画布内存撤销；无 redo / 持久 undo | 自动化改码后无一键恢复，用户不敢用 | P1 | Phase 2（文件备份 Phase 1 可先做） | 无代码 |
| DATA-05 | 无多项目 / 多用户 / RBAC / SSO / 团队共享 / 配额；无数据库 / 队列 / 任务状态机 | 不能成为团队控制面 / SaaS | P2 | Phase 4 | 无代码 |
| DATA-06 | provenance 只有 tool / version / profile / baselineUsed / analysisGeneratedAt / sarifSources；无 policy hash、工具版本、commit 脏状态、模型 / prompt 版本、环境 / 运行时长 | 质量护照 / 证据不可复现，不能作为验收依据 | P1 | Phase 1 / 3 | [src/model.rs](../src/model.rs#L207-L218) |
| DATA-07 | 无持久任务状态机 / 重试 / 租约（pending → running → verifying → passed / failed / blocked → PR → merged） | 执行器无法可靠调度 / 恢复 | P2 | Phase 2 / 4 | 无代码 |

### 4.10 安全（SEC）

| ID | 缺口与当前事实 | 影响 | 优先级 | 建议阶段 | 依据 |
|---|---|---|---|---|---|
| SEC-01 | **【20:23 部分缓解】** 已加 Host / Origin 校验（非回环 Host、跨源 Origin → 403）、POST `/api/*` 必须 `application/json`（否则 415）、4MB 请求体上限（413）、仅 `127.0.0.1` 绑定、每连接线程。**仍无 token 鉴权 / TLS / 多用户**；`remote.urls: http://127.0.0.1:*` 允许任意回环端口页面使用窗口权限；无 CSP 收紧 | 本机其它进程 / 被加载进窗口的回环页面仍可调用 API（无认证）；不能宣称「已认证安全」；CSRF 面已收窄 | P1 | Phase 1（token / 超时 / 收紧 origin） | [src/studio.rs](../src/studio.rs#L313-L334)、[L379-L412](../src/studio.rs#L379-L412)；[desktop/README.md](../desktop/README.md#L127-L131) |
| SEC-02 | **【20:23 部分缓解】** 已加 4MB 请求体上限（413）、每连接线程（4 个 idle socket 时 health 200 / 56ms）；**仍无**读 / 写超时、全局连接 / 并发上限；连接线程无超时退出 | 恶意慢连接 / 大量并发仍可能拖慢或耗尽资源 | P2 | Phase 1 | [src/studio.rs](../src/studio.rs#L33)、[L325-L331](../src/studio.rs#L325-L331)、[L391-L410](../src/studio.rs#L391-L410) |
| SEC-03 | **【20:23 基础沙箱已验收】** task-9 completed：拒绝空 / 绝对 / 含盘符 / `..` / `.git` / `node_modules`，canonicalize 后必须位于 root，文件须存在、≤2 MiB、UTF-8；4 项测试通过。**剩余加固**：Windows 大小写 / ADS / UNC / junction / symlink、TOCTOU（canonicalize 到 rename 之间）、只读 / 重解析点；无 fuzz / 性质测试 | 基础写沙箱已可用；边角场景未证，不宜宣称安全完备 | P1（残余） | Phase 1 | [src/studio.rs](../src/studio.rs#L65-L104)、[tests/studio_file.rs](../tests/studio_file.rs#L62-L98) |
| SEC-04 | `--run-commands` 在仓库根执行 `quality.yaml` 的任意 shell 字符串；仅 CLI opt-in；接入 Studio / MCP / 执行器后需确认、信任边界、环境变量清洗 / 隔离 / 资源限额 | 打开恶意仓库即执行任意命令（若自动触发） | P1 | Phase 3 | [src/quality.rs](../src/quality.rs#L1-L14)、[src/config.rs](../src/config.rs#L66-L97) |
| SEC-05 | **【20:23 部分缓解】** capability 已最小化到 `core:default` + 窗口动作（无 fs / shell / http 插件）；`remote.urls` 覆盖全部回环端口（`http://127.0.0.1:*`），CSP 为 null；未来 dialog / fs / shell / updater 权限与更新签名未定义 | 权限过宽（任意回环端口页面可用窗口控制）会放大本地攻击面 | P2 | Phase 1（收窄 remote.urls / CSP）/ Phase 4（更新签名） | [desktop/README.md](../desktop/README.md#L102-L131) |
| SEC-06 | prompt injection：仓库内容直接进入 SCOPE / READ 文本，只有一句防御；无来源标注 / 分隔 / 转义 / 长度隔离、工具白名单、scope 外输出校验、密钥脱敏 | 恶意仓库可操纵外部 / 内置 agent 越界或外泄 | P1 | Phase 2 | [src/prompt.rs](../src/prompt.rs#L251)、[L271](../src/prompt.rs#L271) |
| SEC-07 | secret 扫描仅少量正则；`outputTail`、SARIF message、prompt 上下文无脱敏；外部 SARIF messages 原样入报告 | 报告 / 提示词可能泄密 | P2 | Phase 3 | [src/assess.rs](../src/assess.rs#L38-L49) |
| SEC-08 | 供应链：actions 用 tag 未钉 SHA；cargo 不带 `--locked`；无 cargo-audit / SBOM / 签名；Tauri crates 未审计 | 构建不可复现 / 供应链攻击面 | P2 | Phase 3 / 4 | [action.yml](../action.yml#L52-L64) |
| SEC-09 | 单用户模型下编辑器可改 `.autoatlas/**`、`baseline.json`、`quality.yaml`、任务 / 提示词；无审批 / 审计 / 只读保护 | 团队场景可被用来弱化门禁、篡改证据 | P2 | Phase 1（只读 / 警告）/ Phase 4（权限） | [src/studio.rs](../src/studio.rs#L64-L85) 仅拦 `.git` / `node_modules` |

### 4.11 性能（PERF）

| ID | 缺口与当前事实 | 影响 | 优先级 | 建议阶段 | 依据 |
|---|---|---|---|---|---|
| PERF-01 | 每次 `analyze` 全量 walk + 读文件，无缓存 / 增量 / 并行；Studio `GET /api/state` 触发 analyze + 写产物 + assess；`/api/compile` 再 analyze；MCP 每个工具重新 analyze | 大仓慢、重复写；状态刷新卡顿 | P1 | Phase 1 / 3 | [src/studio.rs](../src/studio.rs#L141-L188)、[src/mcp.rs](../src/mcp.rs#L80-L104)、[src/analyze.rs](../src/analyze.rs#L92-L115) |
| PERF-02 | **【20:23 部分缓解】** 已改每连接线程（4 个 idle socket 时 `/api/health` 200 / 56ms），不再单线程阻塞；**仍无**请求超时 / keep-alive / 全局并发上限；handler 内仍同步 analyze / 写盘 | 长请求并发仍可能吃资源；无超时保护 | P2 | Phase 1 | [src/studio.rs](../src/studio.rs#L391-L410) |
| PERF-03 | 前端全量重建卡片 / SVG 路由，无虚拟化、无缩放 / 小地图、无 Worker | 大仓画布卡顿 / 不可用 | P2 | Phase 1 / 4 | [studio/README.md](../studio/README.md#L375-L376) |
| PERF-04 | analyze 读入整个文件，无单文件 / 文件数上限与超时（编辑器 2 MiB 限制不适用于分析）；只有 `SKIP_DIRS` + `exclude` | 巨型文件 / 生成物拖慢或 OOM | P1 | Phase 1 / 3 | [src/analyze.rs](../src/analyze.rs#L14-L17)、[L102-L115](../src/analyze.rs#L102-L115) |
| PERF-05 | prompt 预算用 `block.len()` 字节计入、参数名 `max-context-chars` 实为字节；importer / test 候选按全文件线性扫描；无 token 计数 | 中文 / 多字节上下文预算不准，成本不可估 | P2 | Phase 2 | [src/prompt.rs](../src/prompt.rs#L202-L223) |
| PERF-06 | 无 benchmark / 大仓基准 / SLO（如小仓 <2 s、大仓阈值）；无增量回归 | 性能目标无法验收 | P2 | Phase 3 / 4 | 无代码 |

---

## 5. 分阶段路线图

### 5.0 总览

| 阶段 | 主题 | 工期（估算） | 进入依赖 | 退出 / 验收重心 |
|---|---|---|---|---|
| **Phase 0（本轮）✅ 已验收** | 桌面化 + 文件打开 + 手动编辑 + 拖拽（+ task-10 菜单 / 边栏 / 浮窗） | **已完成（20:23）**；原估约 1–1.5 周；实际在本轮内完成（复盘见 §5.1） | 已满足（task-6 / 7 / 9 / 10 completed） | **已达成**：真实窗口可启动 / 可拖 / 可关；打开→编辑→保存闭环；沙箱 + 部分安全缓解（**无 token**）；`cargo test` 37/37；README / studio README / desktop README 更新。遗留见 §2.4.3 |
| **Phase 1** | 编辑 / 桌面稳定化 + 搜索、多文件、撤销、恢复；质量可信化前置 | **约 3–4 周**（29–44 人日，估算） | Phase 0 验收；决策 D-02/04/05/07 | 日常编辑可信（冲突 / 恢复 / 搜索 / 会话）；产物版本化；Gate verdict 语义可信；性能基础 |
| **Phase 2** | Studio 结构操作真实执行 + AI executor | **约 5–7 周**（55–80 人日，估算；先做 3–5 人日技术 spike） | Phase 1；真实 git 测试仓库；D-08/09/10/11 | 3 个结构配方 → 隔离 worktree 执行 → 验证 / 重试 → PR-ready diff；规则 / 锁契约真正生效；可回滚、有证据 |
| **Phase 3** | 质量 / CI / IDE / harness 真实验证与深度 | **约 3–4 周**（26–41 人日，估算；含最小 LSP 另加 6–10 人日 → 4–5 周） | Phase 1；GitHub 测试仓库 / token（D-15）；外部工具与客户端可用 | GitHub runner 真跑并留证；PR 门禁可阻断；MCP 真客户端可用；`atlas link` 跨平台；质量维度有数值；diff-only + 棘轮 |
| **Phase 4** | Auto Scaffold / Wire / Host 与团队 / 规模化 | **约 7–13 周**（70–128+ 人日，分 4A–4D；估算） | Phase 2 / 3 完成；D-14 商业验证通过 | scaffold ≥9/10 通过 install/build/test；preview / promote / rollback；RBAC / 审计；大仓基准达标 |

> **人员假设（全部为估算）**：2–3 名工程师（按 2.5 FTE 计），1 人日 = 6 个有效小时；包含实现、单元测试、review、文档，不含等决策、等账号 / 供应商、学习与采购时间；±40% 不确定度。Phase 2 / 3 可部分并行，但 2–3 人团队下建议先完成 Phase 1 与 Phase 2A 的 Gate 语义修正，再让执行器上线。详见附录 B。

### 5.1 Phase 0（本轮，**20:23 已验收完成**）—— 桌面化 + 文件打开 + 手动编辑 + 拖拽 + 菜单 / 边栏 / 浮窗

> **20:23 验收补记**：Phase 0 已由 lead 验收（task-6 / 7 / 9 / 10 completed）。下面保留原任务表以便复盘，并把「快照状态」更新为验收结果；**未完成项已明示**（token 鉴权等）。验收事实详见 §2.4。

**目标（已达成）**：把 localhost Web Studio 装进可启动的 Tauri v2 桌面窗口；能从仓库打开文本文件、编辑并保存；无边框窗口可拖、可最小化 / 最大化 / 关闭；后端路径沙箱与基础测试到位。**不在已验证范围**：安装包 / 签名 / 自动更新、原生选文件夹 / 最近项目、查找替换 / 冲突检测 / 自动保存 / 崩溃恢复等（Phase 1+）。

| 任务 | 内容 | 对应缺口 | 依赖 | 估算（人日） | 20:23 状态 |
|---|---|---|---|---|---|
| **P0-01 桌面壳**（task-6） | `desktop/**`：Tauri v2 crate；root = 第一个 CLI 参数 > `AUTOATLAS_PROJECT_ROOT` > `../examples/polyglot-demo`；后台线程 `studio::serve`（4317 起探测空端口）；无边框 1600×1000（最小 1280×760）；`withGlobalTauri` + capabilities 允许 remote URL 与窗口动作；`cargo build --manifest-path desktop/Cargo.toml` 成功并启动窗口 | DESK-01/02、SEC-05 | 无 | 3–5 | **已完成**：`desktop/target/debug/autoatlas-desktop.exe` 真实启动、`MainWindowTitle=AutoAtlas Studio`、4317 由桌面进程提供；Tauri CDP 通过（`__TAURI__=object`、`data-conn=api`、`data-ready=true`、15 卡、BLOCKED、6 菜单、`win-controls flex`） |
| **P0-02 文件 API**（task-9） | `GET /api/file?path=`、`POST /api/file`；相对路径沙箱；2 MiB；UTF-8；原子写；4xx JSON error；`tests/studio_file.rs` 4 项 | FILE-01、SEC-03 | 无 | 1–2 | **已完成**：task-9 completed；4 项测试含在 37/37；真实 Tauri 页面 GET 200（193 bytes）/ POST 200 `{ok:true}` |
| **P0-03 编辑器与桌面交互**（task-7） | 文件树 / chip / Ctrl+P 打开 → 编辑 tab（textarea、dirty 点、保存 / Ctrl+S）；关闭 dirty tab 确认；`__TAURI__` 检测；titlebar 窗口按钮、拖拽、双击最大化；浏览器模式隐藏按钮；离线模式不得伪造文件 | FILE-01/02、DESK-02、STUDIO-11 | P0-01（窗口 API）、P0-02（文件 API） | 3–5 | **已完成**：task-7 completed；file-flow 96/96、Tauri 16/16；**真实鼠标拖拽标题栏 delta=(160,90)**，宽高不变 |
| **P0-04 安全收尾**（建议本轮必须补；任务板 task-6/7/9 未列） | 实际落地：Host / Origin 校验（evil → 403）、POST `/api/*` 须 `application/json`（否则 415）、4MB 请求体上限（413）、每连接线程、仅 127.0.0.1 绑定 | SEC-01、SEC-02 | P0-01/02 | 2–3 | **部分完成**：上述已实测；**token 鉴权 / TLS / 多用户 / 读写超时 / 全局并发上限未做** → 归入 P1-01（Phase 1） |
| **P0-05 集成验收与回归** | `cargo test` 全绿、Web Studio 回归、真实窗口手工清单、编辑器 / 保存 / 拖拽验证、README / studio README / 测试数字同步 | DESK-06、DATA-02、STUDIO-11 | P0-01…04 | 1–2 | **已完成**：`cargo test` 37/37；真实窗口 + CDP + 拖拽 + file 读写验收；README 37 / studio README / desktop README 更新 |
| **P0-06 菜单 / 边栏 / 浮窗**（task-10，追加） | 6 组菜单（文件 / 编辑 / 视图 / 构建 / 窗口 / 帮助）；边栏可拖宽 + localStorage 记忆 + 键盘微调；dialog 与快速打开面板标题栏拖动 / clamp / 双击复位 | STUDIO-09（部分）、DESK-03（部分） | P0-03 | 未单列（studio-ui 已完成） | **已完成**：147/147；截图 15–18；窗口菜单在真实 Tauri 中未单独复测（mock 21 项） |

**验收标准（20:23 结果：已验收，备注见 §2.4）**

- [x] `cargo test` 全绿：**37/37**（含 `tests/studio_file.rs` 4 项；原有 33 项无回归）；README 已更新为 37 个测试。
- [x] `desktop` debug 构建成功并真实启动：`autoatlas-desktop.exe`，`MainWindowTitle=AutoAtlas Studio`；4317 由桌面进程自身提供 Studio server；`cargo run --manifest-path desktop/Cargo.toml -- <repo>` 为文档入口（**desktop release 未构建**）。
- [x] 真实窗口：**真实鼠标拖拽标题栏** (53,9)→(213,99)、delta=(160,90)、宽高不变；最小化 / 最大化 / 还原 / 关闭在 mock 与真实 Tauri CDP 验证（16/16）；浏览器模式隐藏按钮；窗口最小尺寸约束按 `WM_GETMINMAXINFO` 正确（desktop README）。双击最大化仅 mock / 前端逻辑覆盖（真实双击未见单独记录）。
- [x] 文件闭环：打开 / 编辑 / dirty / Ctrl+S / 关闭 dirty tab 确认 / 保存失败保留内容——file-flow 96/96；真实 Tauri 页面内 GET `/api/file` 200（193 bytes）、POST 同内容 200 `{ok:true}`；离线 16/16 明示不可用。**真实 WebView2 中 Ctrl+S 写盘 / dirty confirm 未单列**（由真实 Chrome 流程 + 真实 Tauri 读路径 / POST 分别覆盖）。
- [x] `/api/file`：路径穿越、绝对路径、`.git`、`node_modules`、不存在文件、非 UTF-8、>2 MiB 拒绝且不写盘；无 `.atlas-save-*.tmp` 残留（`studio_file` 测试 4 项，含在 37/37）。
- [x] 安全（**部分达成**）：evil Host/Origin → 403；POST 非 `application/json` → 415；请求体 4MB 上限（413）；每连接线程（4 个 idle socket 时 `/api/health` 200 / 56ms）；仅 127.0.0.1 绑定。**未达成**：token 鉴权 / TLS / 多用户 / 读写超时（列入 P1-01）；不得宣称「已认证安全」。
- [x] 离线 `file://`：编辑器不可用时有明确说明（离线 16/16），不伪造内容 / 保存成功。
- [x] 文档：README（桌面端入口、37 测试、实测记录）、`studio/README.md`（文件 API / 菜单 / 边栏 / 浮窗 / 限制）、新增 `desktop/README.md`；不出现「AI 执行 / 自动改码」不实表述。
- [x] 附加（task-10）：菜单 6 组、边栏拖宽 + localStorage 记忆、dialog / 快速打开面板可拖 / clamp / 双击复位；147/147。

**工期（复盘，估算口径不变）**：原估剩余 5–9 人日（2–3 人 → 2–4 个工作日）；**实际在本轮内完成并验收**（另有 task-10 追加与安全补丁）。从 v0.3.0 起算 Phase 0 约 1–1.5 周的估算保留为参考，不据事后结果修改估算口径。Tauri 首次构建 8m53s、增量约 17.79s；GNU ld 有良性 manifest 告警；release 桌面未建。

**本轮不做（Phase 1+；其中部分已提前完成）**
- 仍在 Phase 1+：安装包 / 签名 / 自动更新 / 单实例、原生选文件夹 / 最近项目、查找 / 替换、自动保存 / 崩溃恢复 / 会话恢复、新建 / 重命名 / 删除文件、外部修改冲突检测 / 保存备份、watcher、token 鉴权 / TLS / 多用户、AI 执行、结构规则落盘、质量深度、CI 真实验证、MCP 真客户端、LSP、Scaffold / Host。
- 已在 Phase 0 提前完成：多文件标签、Ctrl+P 快速打开、关闭 dirty tab 确认 / beforeunload 提示、菜单级 undo/redo（浏览器 execCommand，非自建栈）、菜单 / 边栏 / 浮窗（task-10）。

**主要风险（已发生的复盘）**：Tauri 构建环境 / WebView2（R-01：已成功构建，首次 8m53s、GNU ld 告警；release 未建）；并行集成契约不一致（R-02：已通过真实 Tauri CDP + file-flow 96/96 验证核心路径）；文件写入无鉴权 / 丢数据（R-03 / R-04：Host / Origin / JSON / 4MB / 线程已缓解，**token 与冲突检测仍缺**）。

### 5.2 Phase 1 —— 编辑 / 桌面稳定化 + 质量可信化前置

**目标**：本地桌面工作台达到「日常可用、可信」：写入不丢数据、可搜索 / 恢复 / 撤销、可切换项目；同时把 Phase 2 依赖的 Gate 语义与产物版本地基打牢（不是功能全开）。

| 任务 | 内容 | 对应缺口 | 依赖 | 估算（人日） |
|---|---|---|---|---|
| **P1-01 本地服务安全加固（剩余）** | **剩余**：每进程 token 覆盖全部 `/api/*`；读写超时、全局连接 / 并发上限；收窄 `remote.urls` / CSP；Windows 多用户场景说明。Host / Origin / JSON / 4MB / 每连接线程已在 Phase 0 完成（P0-04 部分） | SEC-01/02 | P0-04（部分完成） | 2–3 |
| **P1-02 文件写健壮性** | 保存前比较 mtime / size / hash，外部已变 → 409 + 「重读 / 强制覆盖」选择；保存前备份 / 快照（保留 N 份，存应用数据或 `.autoatlas/backups/`）；BOM / CRLF 检测与保留；新建 / 重命名 / 删除（确认 + 引用检查）；编码错明确提示 | FILE-06/07、SEC-03 | P0-02 | 4–6 |
| **P1-03 未保存保护与恢复（剩余）** | tab 关闭 confirm / `beforeunload` / 重载 confirm 已在 Phase 0；**剩余**：窗口关闭 / OS 关闭统一守卫、自动保存草稿到应用数据目录（不写仓库）、崩溃 / 重启恢复对话框、「全部保存 / 全部放弃」 | FILE-03 | P0-03 | 3–4 |
| **P1-04 项目与多文件工作集（剩余）** | 多文件标签已有；**剩余**：原生文件夹选择（Tauri dialog 插件，最小权限）、最近项目、重开恢复 tabs / 光标位置、单实例、多窗口策略、切换项目前 dirty 守卫 | DESK-03、FILE-02 | P0-01 | 3–4 |
| **P1-05 编辑器基础增强（剩余）** | 每 tab 独立 undo / redo 栈（替换 / 补充现有 execCommand 菜单级）；文件内查找替换；工程级搜索（文件名 + 内容，上限 / 超时 / 忽略目录 / 分页）；符号跳转；关闭全部 / 其它 tab 已有 | FILE-04/05/09 | P1-03 | 3–5 |
| **P1-06 产物版本化与计划绑定** | plan id / revision + ops hash + 源码 hash / commit；历史写入 `.autoatlas/revisions/<id>/`，不覆盖；manifest + schemaVersion 对齐；过期校验由后端提供 | STUDIO-06、DATA-02/03 | 可与 P1-07 并行 | 3–4 |
| **P1-07 质量可信化前置（Phase 2 依赖）** | Verdict 按 required 未测 → UNKNOWN（显式配置）；dimensions 五态 / 文案更新；`fix-prompt` 接入 options；MCP / Studio 的 opt-in `runCommands` / `sarif`（或明确只静态并提示）；回归测试 | QUAL-01/02/03 | 决策 D-05 / D-07 | 4–6 |
| **P1-08 性能基础** | 分析缓存（按 mtime / size / hash 增量）；GET state 不对未变产物重复写；避免 compile 二次全量；每连接线程已有，补请求超时 / 全局并发上限；大文件上限 / 跳过策略；记录基准 | PERF-01/02/04 | — | 3–5 |
| **P1-09 桌面稳定与自动回归** | 窗口状态记忆、DPI / 缩放；把本地临时 Playwright 脚本纳入仓库 / CI；真实窗口 smoke 清单；错误边界 / toast；日志 | DESK-06 | P0-05 | 2–4 |
| **P1-10 文档与契约测试** | API 契约（state / compile / file / errors）；README / studio README / CI docs 同步；离线 mock 与 Rust 的契约测试（防漂移） | STUDIO-11、DATA-02 | 持续 | 1–2 |

**估算（Phase 1 剩余）**：合计约 **28–43 人日**（已扣除 Phase 0 提前完成的部分）；2–3 人 → **约 3–4 周**（估算，含约 10–15% 验收 / 返工缓冲）。P1-07 是 Phase 2 的硬前置；P1-08 可与 P1-02…05 穿插。原估算 29–44 人日作为基线保留。

**验收标准（Phase 1 剩余项）**

- [ ] 加 token 后：无 token 的写请求被拒；无 token 的跨源 / evil Host / Origin 仍被拒；补读写超时与全局并发上限；单请求 > 4MB 被拒（已有）。
- [ ] 保存时若磁盘已被外部修改：不静默覆盖，给出「重读 / 强制覆盖」；每次保存都有可回滚的上一个版本；BOM / CRLF 样例往返一致。
- [ ] 关闭窗口 / 关闭 tab / 切换项目遇到 dirty 必有守卫（取消 / 保存 / 放弃）；杀进程重启能恢复未保存草稿（tab 级 confirm / beforeunload / 重载 confirm 已有）。
- [ ] 能通过原生对话框打开任意仓库并记住最近项目；重开应用恢复上次 tabs 与草稿（只恢复路径 / 草稿，不伪造内容）。
- [ ] 编辑器自建 undo / redo 跨保存可用（现有 execCommand 菜单级为 Phase 0）；文件内查找替换可用；工程搜索在 demo 仓 < 1 s、有上限与忽略规则（实测阈值可调）。
- [ ] 相同输入重复 `analyze` 不重复写未变产物（内容 hash / mtime 比对）；大仓只读不 OOM；有基准记录。
- [ ] `atlas assess --run-commands`、Studio、MCP 对同一策略给出一致 verdict（均显式 opt-in）；未测 required → UNKNOWN；文档 / 测试数字同步。
- [ ] 无开放 P0 项；README / studio README 与实际一致。

**进入条件**：Phase 0 已验收（20:23）；仍需拍板 D-02 / D-04 / D-05 / D-07（见 §6）。

**主要风险**：范围膨胀（R-06）、写路径数据丢失（R-03）、Gate 语义改动破坏既有测试（R-05）。

### 5.3 Phase 2 —— Studio 结构操作真实执行 + AI executor

**目标**：让画布手势真正落地——编译 → 校验 → 在隔离 worktree 执行（先机械变换，再 LLM）→ 验证 → 失败回灌 / 重试 → 产出可审阅的 PR（**L1：只开 PR，不自动合并**）。先做 **3–5 人日技术 spike**（一个 provider + 一张任务卡 + 一个 fixture 的端到端 POC）再全面投入。

> **20:46 补记（AI 执行器部分交付）**：2C 的「agent-agnostic 执行闭环」已在 CLI 交付并验收（`atlas rewrite`：隔离 / in-place 回滚 / 最新 blockers 重试 / run 记录；51/51 tests；lead 手测 Node 假 agent passed）——见 §2.5。**仍未交付**：内置模型 provider（P2-08 的 provider 网关）、真实 agent 实测、git worktree / PR（P2-10）、强 sandbox / scope 强制 / 成本预算、Studio 执行入口；2A / 2B 仍基本未做。**本节以下任务表与估算保留为剩余工作参考**（原 Phase 2 目标中的「AI 在 3 个配方上产出可审阅 PR」**未达成**）。

**2A 结构编译器可信化（约 1.5–2 周，15–22 人日）**

| 任务 | 内容 | 对应缺口 |
|---|---|---|
| P2-01 计划校验与推导 | 冲突校验（rename 目标已存在、move 目标存在 / 新建、extract 冲突、同文件重复归属）；`note` 入 goal / invariants；领域 DAG：接口 → 实现 → 调用点 → 清理 → 规则 / 测试；影响半径（反向依赖闭包）+ 风险评分；使用 `_config` | STUDIO-05 |
| P2-02 规则与契约落盘 | `allowEdge` / 无现存依赖的 `forbidEdge` → 写规则产物（如 `.autoatlas/rules/architecture.json` 或 quality.yaml boundaries）并让 Gate 真正检查；`lockContract` 注入相关任务 INVARIANTS 并由 Gate 校验；有 pass / fail 对偶测试 | STUDIO-02/03/04、AI-04 |
| P2-03 蓝图 / 草稿持久化 | `blueprint.yaml` 或 ops 文件落盘 + revision；草稿恢复；undo / redo 持久化；计划绑定 commit + ops hash（承接 P1-06） | STUDIO-06/07/08、DATA-03 |
| P2-04 TS/JS 解析补齐（执行前置） | tsconfig / jsconfig `paths` / `baseUrl`、package.json `exports/imports`、workspace；别名 → 内部边；回归 fixtures | LANG-03 |

**2B 机械执行（约 1.5–2 周，15–25 人日）**

| 任务 | 内容 | 对应缺口 |
|---|---|---|
| P2-05 worktree 运行器 | git 仓库前置检查；隔离 worktree；任务状态机（pending / running / verifying / passed / failed / blocked / PR open）；diff / 文件变更采集；scope 白名单 diff 校验；cleanup | AI-02/03、DATA-01/07 |
| P2-06 机械 codemod | `moveFile` / `renameModule` / `extractModule` 的 TS/JS 实现（ts-morph 或等效）＋ import / 导出更新、测试映射、路径别名；无法安全机械化 → 降级给 AI 或人工 | AI-08、STUDIO-01、STUDIO-12 |
| P2-07 验证与回滚 | 统一 verify（build / typecheck / tests / 架构 Gate，含 run-commands）；结果入库（证据报告）；失败留证；discard / rollback；主工作树在接受前不被改动 | AI-03、DATA-04/06 |

**2C AI 执行器（约 2–3 周，25–33 人日）**

| 任务 | 内容 | 对应缺口 |
|---|---|---|
| P2-08 provider 网关 | 统一模型接口（建议 OpenAI-compatible，先 BYOK）；密钥存环境变量 / OS keychain（不落仓库）；超时、预算上限、模型 / 提示词 hash、调用日志、成本账本 | AI-01、AI-07 |
| P2-09 AI 执行循环 | 上下文打包（复用 prompt 编译器）；diff / patch 解析；scope 外改动直接拒绝；verify 失败证据回灌 → 重试（≤3 次）→ 仍失败标 blocked 转人工；prompt injection 栅栏；密钥脱敏 | AI-02/04/05/06 |
| P2-10 PR 输出 | GitHub（首）分支 / commit / PR；PR 描述含结构变更摘要、任务列表、证据、成本；**PR 前 gate 必须全绿**；不自动合并；用户确认后才创建 PR；关闭 / 失败可回滚 | AI-03、DATA-06 |
| P2-11 审计与版本 | 运行记录：plan rev、prompt hash、模型、成本、attempts、结果、diff 摘要；不覆盖历史；可导出 | DATA-03/06、AI-07 |

**验收标准**（真实 git 测试仓库，TS/JS fixture；真实模型调用或明确记录其缺失）

- [ ] 3 个配方（`extractModule`、`moveFile` 或 `renameModule`、`forbidEdge` 现存依赖）：画布编译 → 校验 → 执行 → 验证；机械配方 0 次 LLM 完成；AI 配方 ≤3 次尝试内结束或 blocked。
- [ ] 进入 PR 的变更 **100% 通过**完整 Gate（typecheck / tests / 架构规则，按配置），否则停 blocked 并附失败证据；scope 外改动 0；违反 lockContract 0；删 / 跳过测试 0。
- [ ] 每次结果有可复现的运行记录（plan rev / commit / policy hash / prompt hash / 模型 / attempts / 成本 / 结果）；主工作树在用户接受或 PR 前保持不变；discard 后 `git status` 干净。
- [ ] AI 花费与 token 有账本并受上限约束；日志 / 仓库无密钥；仓库内注入用例（「ignore previous instructions…」）不导致越界（按用例记录，不声称 100% 防住）。
- [ ] 失败路径：模型 5xx / 超时 / 测试失败 / Gate 超时都落状态、可重试；连续 3 次失败 → blocked 并给人工；用户可一键放弃并回滚。
- [ ] 2A 的 `allowEdge` / `lockContract` 真实改变 Gate 行为（有 fail → pass 对偶测试）；`forbidEdge` 无现存依赖时规则在后续 Gate 生效（新增违规会阻断）。
- [ ] 回归：既有 37 + 新增测试全绿；Studio Web 版与桌面版都可用（不回归 Phase 0/1 能力）。

**依赖**：Phase 1 完成（尤其 P1-02、P1-06、P1-07）；为测试仓库准备 git（当前 AutoAtlas 目录不是 git 仓库）；模型 provider / key / 网络（D-09）；GitHub 测试仓库 / token（D-15）；沙箱方案（D-10）；TS/JS 执行范围（D-08）。

**工期估算**：**55–80 人日**；2–3 人 → **约 5–7 周**（含 3–5 人日 spike，不含等 provider / 账号）。**不在范围**：非 TS/JS 执行、自动合并（L2）、任意框架、大规模并发、云端 worker。

**主要风险**：AI 质量 / 成本未知（先 spike、上限、先机械后 LLM：R-07）、越界改动（scope 白名单 + Gate）、提示注入（R-08）、测试仓库缺 git（R-13）。

### 5.4 Phase 3 —— 质量 / CI / IDE / Harness 真实验证与深度

**目标**：把质量与连接从「本地有代码」推进到「真实 runner / 真实客户端 / 真实 IDE 可验证」；补齐可信质量深度与基线语义。

| 任务 | 内容 | 对应缺口 | 估算（人日） |
|---|---|---|---|
| **P3-01 质量深度** | 复杂度（函数级，tree-sitter 或外部工具）、重复度、覆盖率导入（lcov / cobertura）、JUnit 逐测试结果；Semgrep / Gitleaks / OSV / Trivy / Syft 等经 commands / SARIF 适配；test-integrity / scope-creep（diff 分析）；明确许可边界（独立进程调用） | QUAL-04/07/08/09、LANG-02/06 | 8–12 |
| **P3-02 基线与策略** | merge-base / diff-only；new / recurring / existing / fixed；棘轮、debt budget、带理由与到期日的 exemptions；policy hash；profile 预设；baseline 入库指引 | QUAL-05/10、DATA-06 | 5–7 |
| **P3-03 CI 真实验证与强化** | 在 GitHub 托管 runner 实跑 `ci.yml` / `action.yml` 并留 run 记录；缓存、`--locked`、actions 钉 SHA；PR 摘要 / Checks annotations / required check（App 或脚本 + token）；`upload-sarif` 实测；GitLab / Gitea 至少一个模板；`atlas ci` + `--base` / `--staged` / `--fast` | CIH-01/02/03/04、QUAL-06/11 | 6–10 |
| **P3-04 MCP 真实客户端验证** | Claude Code / Codex / Cursor / DeepSeek Harness 至少 2 个实测；协议健壮性；补 `atlas_get_findings` / explain / compile 工具、`run_gate` options、结构化错误、分页；resources / prompts（可选）；工具副作用说明 | CIH-05、QUAL-03 | 3–5 |
| **P3-05 Auto Link CLI / harness** | `atlas link`、`atlas hook install`；规则文件扩展到 copilot-instructions / GEMINI（按需）；跨 OS 测试（Windows PowerShell + Linux）；真实 `git commit` 触发；Cursor 规则加载验证 | CIH-07 | 3–5 |
| **P3-06 最小 LSP + VS Code 扩展（可选 / 可延后）** | diagnostics / Code Action / Code Lens；侧栏质量护照、状态栏；或先只做只读诊断；按 D-13 决定 | CIH-06 | 6–10 |
| **P3-07 验证记录与文档** | 验证矩阵（本地 / 真实 runner / 真实 client / 真实 IDE）；更新 docs 声明与状态；移除错误 / 过时表述 | 全部 | 1–2 |

**验收标准**

- [ ] **GitHub 托管 runner 真实 run**：`ci.yml` 绿、demo 断言 exit 1、artifact 可下载；在测试仓库用 `uses:` 调 action 成功执行 gate，并在一次真实 PR 上由 required check 阻断（记录 run URL / commit）。⚠ 不再是「未实测」。
- [ ] `atlas gate --base origin/main`（或等价）diff-only 生效；干净 checkout + 跟踪的 baseline 可复现；同 commit + policy hash 的 verdict 可复现；required 未测 → UNKNOWN。
- [ ] 真实 MCP 客户端 **至少 2 个**：`tools/list` 后成功调用 `atlas_get_project_map` / `atlas_run_gate` / `atlas_generate_fix_prompt`，错误不崩溃、结果与 CLI 一致（含 opt-in 语义）。
- [ ] `atlas link` 在两个 OS 幂等且不破坏已有内容；真实 `git commit` 被 pre-commit 门禁按预期拦截 / 放行。
- [ ] 质量报告给出具体维度数值（复杂度 / 覆盖 / 依赖等），不再只有 `partial`；unknowns 与实跑一致；内建 / 外部工具来源可辨。
- [ ] baseline 的 new / recurring / existing / fixed、豁免到期、债务预算有测试；PR 不因历史债阻断、新增问题 100% 标 new。
- [ ] 若做 LSP：VS Code 打开文件可见诊断，Code Action 可生成提示词（延迟目标实测后写入）。

**依赖**：Phase 1 的质量语义；GitHub 测试仓库 + token + 权限（D-15）；外部工具安装 / 许可评估（D-06）；真实 harness 客户端可用；可联网。

**工期估算**：**26–41 人日**（不含最小 LSP；任务合计 26–41）；2–3 人 → **约 3–4 周**；含最小 LSP 另加 6–10 人日 → **约 4–5 周**（估算）。可与 Phase 2 的后段部分并行，但 2–3 人下不建议同时开三条线。

### 5.5 Phase 4 —— Auto Scaffold / Wire / Host 与团队 / 规模化

**目标**：从单机开发者工具扩展到可托管、可协作、可规模化的产品线；**先验证商业需求再投入**（D-14）。以下为里程碑级估算，不是承诺。

| 里程碑 | 内容 | 对应缺口 | 估算（人日） |
|---|---|---|---|
| **4A Auto Scaffold / Blueprint** | `atlas blueprint create / edit / diff`、`blueprint.yaml`、ADR、规则生成；模板（Next.js + Fastify + Postgres；FastAPI 等 2 个）；Copier 等模板机制；sandbox `install → build → test → dev` 必须通过；9/10 目标 | SCAF-01/02、AI-08 | 15–25 |
| **4B Auto Wire / 深图** | 包依赖（lockfile 解析）、服务 / 配置层、SBOM、影响半径导出、拓扑顺序、缺失 env、未用 / 未声明依赖；图置信度与覆盖缺口 | SCAF-03、LANG-06 | 10–18 |
| **4C Auto Host** | 每个 PR / commit 隔离 preview；TTL、env / seed 隔离、成本上限；预览 → 人工审批 → 同一构建产物 promote 生产；健康检查、回滚；复用 Docker / Coolify，不自研 PaaS | HOST-01/02 | 20–35 |
| **4D 团队 / 规模化** | 账户 / 项目 / RBAC / SSO；审计导出；配额；Postgres / S3 / 队列 / 调度 / 并发 worker；增量索引与大仓基准；自动更新 / 代码签名；GitLab / Gitea、远程 MCP；多平台支持决策 | DATA-05/07、PERF-03/06、DESK-04/05、CIH-08、LANG-01 | 25–50 |

**验收标准（目标值，全部需真实测量）**

- Scaffold：10 次全新生成 ≥ 9 次通过 `install / build / test`（PRODUCT_PLAN 目标）；模板与许可清单可复现。
- Wire：抽样仓库的包依赖与 lockfile / 原生包管理输出一致（目标值需定，如与 `pnpm ls --json` 对齐）；缺失 env 100% 报告（PRODUCT_PLAN 目标）。
- Host：预览平均 5 分钟内可访问；同产物 promote；回滚演练通过；环境隔离、TTL、成本上限生效。
- 团队 / 规模：无权限者不能写 / 执行；审计覆盖写入、执行、审批；配额生效；大仓基准达标（阈值待定）；升级 / 回滚演练通过。

**工期估算**：4A 约 2–3 周、4B 约 1–2 周、4C 约 2–4 周、4D 约 3–5 周；合计 **70–128+ 人日**，2–3 人 → **约 7–13 周**（部分并行；估算）。进入条件：D-14 决策；Phase 2 / 3 验收；可能的融资 / 客户验证。

### 5.6 阶段依赖、并行与里程碑

```
Phase 0（本轮）─► Phase 1 ─► Phase 2A ─► Phase 2B ─► Phase 2C ─┐
                              │                                 ├─► Phase 4（4A/4B ─► 4C/4D）
                              └─► Phase 3（可与 2B/2C 部分并行）─┘
```

- **硬依赖**：Phase 1 的 P1-07（Gate 语义）与 P1-06（产物版本）先于 Phase 2C；2A 的规则 / 锁契约先于 2B/2C 的「全绿」判定；Phase 3 的 CI runner 实测需要 GitHub 测试仓库 / token；Phase 4 的 Host 需要 Phase 2 的执行器与 Phase 3 的证据链。
- **可并行**：P1-08 性能与 P1-02…05；Phase 3 的 P3-04（MCP 真客户端）与 P3-03（CI 真跑）；4D 的团队基础与 4C。
- **建议的关键里程碑**：
  - **M0（本轮结束）✅ 20:23 已达成**：真实窗口可启动 / 可拖 / 可关（真实拖拽 delta=(160,90)）；打开→编辑→保存闭环（Tauri GET/POST 200）；部分安全缓解（Host/Origin/JSON/4MB/线程，无 token）；`cargo test` 37/37；README / studio README / desktop README 更新。**未达的附加项**：token 鉴权、安装包、release 桌面 → 留 Phase 1+（§2.4.3）。
  - **M1（Phase 1 结束）**：编辑不丢数据（冲突 / 恢复 / 撤销 / 搜索 / 会话）；产物版本化；Gate 语义可信。
  - **M2（Phase 2 2A/2B 结束）**：3 个机械配方在隔离 worktree 中执行并通过 Gate，可回滚、有证据（无 LLM 也可）。
  - **M3（Phase 2C 结束）**：AI 在 3 个配方上 ≤3 次尝试内产出可审阅 PR；scope 外 0、门禁 100%、成本可见。**（20:46 部分：agent-agnostic CLI 闭环已交付并通过假 agent 手测；真实 agent / PR / 成本 / 强边界未证）**
  - **M4（Phase 3 结束）**：真实 GitHub runner / 真实 MCP 客户端 / 真实 git hook 有留证；质量维度有数值 + diff-only + 棘轮。
  - **M5（Phase 4）**：Scaffold 9/10、preview / promote / rollback、团队 RBAC / 审计、大仓基准。

---

## 6. 待确认决策

> 「建议默认」是我根据仓库事实给出的推荐，不代表已拍板；**需 lead / 产品确认**。带 ⚠ 的必须先验证再定。

| ID | 决策点 | 现状 / 选项 | 建议默认 | 何时 / 谁 |
|---|---|---|---|---|
| **D-01** | 桌面壳技术路线 | **已定并验收：Tauri v2**（task-6 completed；真实窗口 + CDP + 拖拽通过）；未用 Electron fallback | **保持 Tauri v2，无 fallback 必要**；后续如需收紧能力边界按 §6 D-02 / SEC-05 处理 | **已关闭**（Phase 0） |
| **D-02** | 本地服务信任边界与鉴权 | 已加 Host / Origin（403）、POST 必须 JSON（415）、4MB 上限、每连接线程；**仍无 token / TLS / 多用户**；仅 127.0.0.1 绑定；`remote.urls` 为 `http://127.0.0.1:*` | **Phase 1 P1-01：加每进程随机 token（Tauri 注入或 URL fragment 换取）+ 读写超时 + 全局并发上限；考虑收窄 `remote.urls` 到固定端口；不开放 LAN** | lead，Phase 1 初 |
| **D-03** | 打开项目的方式 | 仍为 root = CLI 参数 / env / 默认 demo；`desktop` 无原生选文件夹 / 最近项目；多开各自选择端口、互不共享 | **Phase 1 加原生选文件夹 + 最近项目 + 单实例（P1-04）**；不阻塞已验收的 Phase 0 | 产品，Phase 1 |
| **D-04** | 哪些仓库文件可编辑 | file API 可写仓库内任意存在文件，包括 `.autoatlas/**`、`quality.yaml`、`baseline.json` | **quality.yaml 可编辑；baseline.json / 生成产物建议只读或 UI 明示风险；团队场景再上权限 / 审计** | 产品 + lead，Phase 1 前 |
| **D-05** | verdict 是否按「required 未测 → UNKNOWN」收紧 | 现状：空仓才 UNKNOWN，未测可 PASS；收紧会改变现有行为 / 测试 | **是。新配置显式声明 required gates；补迁移说明与测试**；作为 Phase 2 前置 | 产品 + lead，Phase 1 初 |
| **D-06** | 质量深度：自研 vs 复用外部引擎 | 规格列了 Semgrep / Gitleaks / OSV / Stryker 等；有 LGPL / AGPL 许可差异 | **复用外部工具 + 归一为 findings（经 commands / SARIF），不自研 SAST / 变异；独立进程、许可评审** | 产品 + 工程，Phase 3 前 |
| **D-07** | GUI / MCP 是否自动运行仓库命令 | `--run-commands` 是任意 shell；目前仅 CLI opt-in；Studio / MCP 默认静态 | **默认关闭；每次运行需用户显式确认 / 开关；不因打开仓库自动执行；记录是谁授权的** | lead，Phase 1 前 |
| **D-08** | 首个可执行语言与操作范围 | 规格写 TS/JS 优先；现有没有执行能力 | **Phase 2 只做 TS/JS + 3 个机械配方 + `forbidEdge` 配方；其它语言只读** | 产品 + 工程，Phase 2 前 |
| **D-09** | AI provider、密钥与代码出网 | **20:46：rewrite 已以「用户自备 `--agent-cmd`」落地（无内置 provider）**；是否内置 provider / 选型 / 数据边界仍未定；仓库代码将交给用户的 agent | **先 BYO agent 作为 Core v1（不内置 LLM）；若做内置 provider，统一 OpenAI-compatible + BYOK（env / OS keychain）+ 出网同意 + 成本上限**；具体供应商需 ⚠ 实测 | lead + 产品，Core v1.1 前 |
| **D-10** | 自治等级与执行沙箱 | 规格：L0 建议 / L1 PR（默认）/ L2 自动合并（opt-in）。**20:46：rewrite 已按「默认隔离、in-place 快照 + 失败恢复、重试上限 3、单次超时、不自动合并」落地**；仍无强 sandbox / 总预算 / PR | **Core v1 只做 L1：人工确认后才开 PR，不自动合并；默认隔离，in-place 人工确认；补强 sandbox / scope / 成本后再谈自动化；L2 不在 Core v1** | 产品 + lead，Core v1.1 前 |
| **D-11** | 计划 / 产物 / 审计的持久形态 | 现在扁平 `.autoatlas/`、同名覆盖；没有 state.db | **Phase 1–2 用文件式 `.autoatlas/revisions/<id>/` + manifest（可 diff、可跟踪）；Phase 4 再上 SQLite / Postgres** | 工程，Phase 1 前 |
| **D-12** | 支持平台与分发节奏 | Windows GNU 工具链实测；debug 桌面已验收，release 未构建；`bundle.active=false`；跨平台未测 | **Phase 1 先出 Windows release + 安装包（NSIS/MSI）+ 签名方案；自动更新放 Phase 4；macOS / Linux 另定（需 CI 矩阵）** | 产品，Phase 1 |
| **D-13** | 是否做 IDE / LSP 与产品边界 | 原则「不是 IDE」；但已有编辑器 + 用户期望 IDE 体验 | **保持轻量编辑器 + 外部 LSP（Phase 3 最小诊断，可延后）；不做完整 IDE / 不追赶 Cursor** | 产品，Phase 3 前 |
| **D-14** | Scaffold / Host 的优先级与商业模式 | 规划有 Auto Scaffold / Auto Host；是否 SaaS / 自托管未定 | **先 Scaffold 后 Host；Host 复用 Docker / Coolify 不自研 PaaS；先验证付费需求（访谈 / 设计伙伴）再投入 4C/4D** | 产品 / 创始人，Phase 3 末 |
| **D-15** | 真实环境验证资源 | 仍需 GitHub 测试仓库 + token / App、runner、真实 MCP 客户端、模型 key、外部扫描工具（Phase 0 未涉及） | **Phase 1 结束前指定一个测试仓库与 token 持有人；Phase 2 / 3 开始前确认模型 key 与客户端安装**；否则相应验收无法进行 | lead，Phase 1 内 |
| **D-16** | 版本 / schema / 文档口径 | README 已更新 37、studio README 文件数口径已修正、desktop/README 新增；**仍余**：crate 0.3.0 vs schemaVersion 0.2、dimensions 文案 v0.2.0、workspace 无 `.git` | **下一版本统一 bump（如 0.4.0 时 schemaVersion 0.3）；建立「改行为必须同步测试数 / 文案 / 文档」检查项；跟踪剩余 schema / 文案漂移** | lead，Phase 1 初 |

---

## 7. 风险与对策

| ID | 风险 | 触发信号 / 后果 | 对策 |
|---|---|---|---|
| R-01 | Tauri 首次构建环境失败（WebView2、WinLibs、crate 下载、权限 / 编译时长） | task-6 编译不过或窗口起不来；本轮延期 | **已发生并已解决（复盘）**：首次 8m53s、409 个锁定依赖；GNU ld `.rsrc merge failure` 为良性告警；debug exe 实测启动。**仍余**：release 桌面未构建、安装器 / 签名未做；后续先在目标工具链验证 release |
| R-02 | 并行改同一工作树的契约不一致（lead 改 `studio.rs`、studio-ui 改 `studio/**`、desktop-shell 改 `desktop/**`） | API 字段 / 路由 / 权限 / 端口不一致，集成失败 | **已缓解（复盘）**：`/api/file` 契约 `{path, content, bytes}` / `{ok, path, bytes}` / `{error}` 经 4 项 Rust 测试 + 96 项文件流 + 真实 Tauri GET/POST 验证；继续守住 write scope 与 lead 统一跑测 |
| R-03 | 文件写入丢数据 / 覆盖外部改动 / 保存一半崩溃 | 用户改错 / 外部改动被覆盖；数据丢失 | 本轮：原子写 + 拒绝非法路径 + 测试已做；**仍余**：last-write-wins、无备份、无草稿恢复（Phase 1：mtime / hash 冲突检测 409、保存前备份、草稿恢复、往返编码测试） |
| R-04 | 本地 HTTP 被恶意页面利用（CSRF、DNS rebinding、任意 localhost 进程） | 恶意站点 / 网页触发写文件或写产物 | **已部分缓解**：Host / Origin → 403、POST 须 JSON → 415、4MB 上限、每连接线程；**仍缺 token**、超时、`remote.urls` 覆盖全部回环端口；不开放 LAN；文档说明信任边界；不要加载不可信回环页面 |
| R-05 | 「PASS」误导：未测 / 未配置被当成通过 | 团队据此合并 / 执行器据此放行，质量事故 | P1-07 先修 verdict 语义（required 未测→UNKNOWN）；UI 显示 unknowns；不把没有数值的维度当已通过 |
| R-06 | 范围膨胀：把轻量编辑器做成 IDE / 把画布做成自由白板 | 本轮的桌面 / 文件闭环被拖慢；Phase 2 迟迟不能开始 | 以阶段验收为准绳；D-13 / D-14 明确边界；LSP / Host 可延后；「每个手势必须能编译为操作」继续执行 |
| R-07 | AI 执行不可控：越界改、删测试、幻觉 API、重试烧钱、低通过率、改策略骗过 gate | 门禁被绕过（若放宽）、成本失控、用户不信任 | **20:46 复盘**：已有 agent-agnostic 闭环 + 隔离副本 + in-place 备份回滚 + 最新 blockers 重试 + attempts 上限；**仍缺**真实 agent 实测、强 sandbox、scope 强制、成本预算与策略篡改防护（AI-09）；后续：policy 锁 / 恢复、scope 白名单、Gate 全绿才 PR、预算上限、失败转人工；不宣称未测的通过率 |
| R-08 | 提示注入 / 代码或密钥外泄 | 仓库内恶意指令让 agent 越界 / 外发；上下文含密钥 | 按数据隔离来源、scope 校验、工具白名单、密钥脱敏、出网同意；模型侧数据政策确认；注入用例纳入测试（不声称 100% 防住） |
| R-09 | 大仓性能 / 内存：全量读、全量渲染、无缓存 | 打开稍大仓库即卡顿 / OOM；桌面体验崩 | 本轮：编辑器 2 MiB 限制 + 每连接线程；**仍无缓存 / 增量 / 超时**；Phase 1：缓存 / 增量 / 超时 / 大文件上限 / 基准；长期：索引、虚拟化 |
| R-10 | 文档与实现漂移 | 用户 / 验收被误导，信任受损 | **已部分处理（20:23）**：README 37、studio README 文件数 / 限制、desktop README 已更新；**仍余**：schema 0.2 vs crate 0.3.0、v0.2.0 文案；继续「改行为同步文档 / 测试数字」检查（D-16） |
| R-11 | `demo-state.js` 离线 mock 与 Rust 编译器双实现漂移 | 离线演示与真实后端不一致，误导演示 | 契约测试 / 由同一 fixtures 驱动两边；mock 保持明示「离线模拟」（离线 16/16 已验禁用编辑文案）；条件允许时用 WASM 共享逻辑（仅评估，不在计划承诺） |
| R-12 | 工期估算偏乐观 / 2–3 人并行度有限 / 外部等待 | 里程碑延期 | 估算有 ±40% 不确定度；Phase 0 已在本轮完成（含追加 task-10 与安全补丁）；用实际速度重估 Phase 1；先做薄切片 / spike；不要同时开三条线；列出「不做」清单 |
| R-13 | 当前目录不是 git 仓库，无法 dogfood worktree / PR / 回滚 | Phase 2 没有可演练的 git 历史 / 测试仓库 | 为测试仓库建立 git；考虑把 AutoAtlas 自身纳入 git（lead 决定）；DATA-01 |
| R-14 | 外部环境未验证：GitHub runner、真实 MCP 客户端、真实 git commit、外部工具 / 许可 | 文档已写但真跑失败 / 不可用 | Phase 3 前真实跑并留证；不可用时如实降级 / 报告，不把模板当通过；D-15 资源先到位 |
| R-15 | 供应链 / 许可风险：actions 未钉 SHA、cargo 未 `--locked`、LGPL / AGPL 外部工具、Tauri 依赖 | 构建不可复现、许可污染、审计问询 | 钉 SHA、`--locked`、Cargo audit / SBOM 进 Phase 3；外部工具独立进程、许可清单 / 法务确认（D-06）；不自研重型引擎 |

---

## 8. 本轮边界与验收后状态

### 8.1 Phase 0 最终状态（20:23 已验收；task-6 / 7 / 9 / 10 completed）

| 任务 | 负责 | 验收结果 | 关键证据 | 仍未覆盖 / 注意 |
|---|---|---|---|---|
| task-6 桌面壳 | desktop-shell | **completed（rev 3）** | `desktop/target/debug/autoatlas-desktop.exe` 真实启动；`MainWindowTitle=AutoAtlas Studio`；4317 由桌面进程提供；Tauri CDP 通过 | `bundle.active=false`；release 未构建；无安装器 / 签名 / 更新 / 单实例；`remote.urls` 覆盖全部回环端口；CSP null |
| task-7 文件打开 / 编辑保存 / 窗口控制 | studio-ui | **completed（rev 3）** | file-flow 96/96；Tauri 16/16；真实 Tauri 页面 GET/POST `/api/file` 200；**真实鼠标拖拽标题栏 delta=(160,90)** | 真实 WebView2 内 Ctrl+S / dirty confirm 未单列；双击最大化仅 mock；浮窗位置仅当前会话；无查找替换 / 冲突检测 / 自动保存 |
| task-9 文件 API | lead | **completed（rev 3）** | GET/POST `/api/file`、2 MiB、沙箱、原子写；`tests/studio_file.rs` 4 项；`cargo test` 37/37 | 仅已存在 UTF-8 文件；last-write-wins；Windows 重解析点 / TOCTOU 未覆盖；无 token |
| task-10 菜单 / 边栏 / 浮窗 | studio-ui | **completed（rev 3）** | 6 组菜单；边栏调宽 + localStorage 记忆 + 键盘微调；dialog / 快速打开可拖 / clamp / 双击复位；147/147 | 真实 Tauri 中「窗口」菜单未单独复测（mock 21 项）；画布无缩放 / 小地图 / 多选模块；结构 ops 无 redo |

> 结论（20:23）：**Phase 0 已验收**。可写：桌面版已真实启动并验收；标题栏拖拽 / 窗口控制实测；文件 GET/POST 在真实 Tauri 页面 200；`cargo test` 37/37。**不可写**：有 token 鉴权 / 已安全加固完毕、有安装包 / release、有自动保存 / 冲突检测 / 查找替换、AI 可自动改码。详见 §2.4.3 与 §8.3。

### 8.2 本轮未做（仍在 Phase 1+）

安装包 / 签名 / 自动更新 / 单实例 / 托盘 / 崩溃报告 / 桌面 release；原生选文件夹 / 最近项目 / 项目切换；token 鉴权 / TLS / 多用户 / 读写超时 / 全局并发上限；查找 / 替换、工程级内容搜索；自建编辑器 undo/redo 栈与版本快照；自动保存 / 崩溃恢复 / 会话恢复；新建 / 重命名 / 删除文件；外部修改冲突检测 / 保存备份；文件 watcher；画布缩放 / 小地图 / 框选 / 多选模块 / 结构 ops redo 与持久化；AI 执行器剩余（内置模型 / 真实 agent 实测 / 强 sandbox / scope 强制 / 成本预算 / git PR）；结构规则落盘（allowEdge / lockContract / 未来 forbidEdge）；质量深度 / baseline 棘轮；`atlas link` / `atlas ci`；CI 真实验证；MCP 真客户端；LSP / VS Code；Scaffold / Wire / Host；多用户 / 云端；增量索引与大仓性能。

> **20:46 补记**：Auto Rewrite 的 agent-agnostic CLI 闭环已交付（§2.5），不再列为「未做」；真实 agent / git PR / 强 sandbox / 成本预算等仍未做（§5.3）。

> 已在 Phase 0 提前完成（不再算「未做」）：多文件标签、Ctrl+P 快速打开、关闭 dirty tab 确认 / `beforeunload` 提示 / 重载 confirm、菜单级 undo/redo（execCommand，非自建栈）、菜单 / 边栏 / 浮窗（task-10）、离线编辑器禁用明示。

### 8.3 ⚠ 未验证项清单（20:23 更新）

**已由 lead 在 20:23 验收（不再是 ⚠）**

- ✅ Tauri v2 编译 / 启动真实窗口、内嵌 4317 server、`MainWindowTitle=AutoAtlas Studio`、CDP（`desktop=true`、`__TAURI__=object`、`data-conn=api`、`data-ready=true`、15 卡、BLOCKED、6 菜单、`win-controls flex`）。
- ✅ 真实鼠标拖拽标题栏 delta=(160,90)、宽高不变；窗口控制 mock + 真实 Tauri CDP（16 项 / 16 项）。
- ✅ `cargo test` **37/37**；`studio_file` 4 项；Tauri 页面 GET `/api/file` 200（193 bytes）、POST 200 `{ok:true}`；file-flow 96/96；polish 147/147；flow 165/165；offline 16/16（studio-ui 报告，lead 实测核心路径）。
- ✅ 安全缓解：evil Host / Origin → 403；`text/plain` POST → 415；4MB 上限；每连接线程（4 个 idle socket → health 200 / 56ms）。

**仍未验证 / 仍缺（⚠）**

- ⚠ **无 token 鉴权 / TLS / 多用户**；无读写超时 / 全局并发上限；`remote.urls` 覆盖 `http://127.0.0.1:*`、CSP 为 null；沙箱的 Windows 大小写 / ADS / UNC / junction / symlink、TOCTOU、fuzz 未覆盖。
- ⚠ **真实 WebView2 内 Ctrl+S 写盘与 dirty `confirm` 未单列**（由真实 Chrome 流程 + 真实 Tauri 读路径 / POST 分别覆盖）；真实双击标题栏最大化未单列（mock / 前端逻辑）；真实 Tauri 中「窗口」菜单未单独复测（mock 21 项）；真实窗口边界拖拽缩至最小尺寸未由自动化验证（desktop README 留给真实鼠标复核）。
- ⚠ **desktop release 未构建**；Windows 安装器 / 签名 / 自动更新 / 单实例未做；仅 Windows GNU 工具链 + 150% DPI 实测；多显示器 / 其它 DPI / 安装态未验；无桌面自动化 E2E（临时脚本未入库）。
- ⚠ 真实大仓性能 / 内存 / 并发（没有 benchmark）；前端只在 Chromium Edge 实测（Firefox / Safari 未验）；未做屏幕阅读器 / 高对比主题 / 完整 ARIA 审计。
- ⚠ `upload-sarif` 与 GitHub code scanning 实际接收；required check 在分支保护中的实际拦截；真实 PR 评论 / annotations 不存在（未实现）。
- ⚠ `atlas mcp` 未在 Claude Code / Codex / Cursor / DeepSeek Harness 等具体客户端实测（仅原始 stdio JSON-RPC）；无 resources / prompts；仅 6 工具。
- ⚠ Linux / macOS 上的 `scripts/atlas-link.sh`（只在 MinGit bash 5.3 测过 49 项）；未在真实 `git commit` 触发 pre-commit；未在 VS Code 内运行 `examples/harness/tasks.json`；Cursor 规则自动加载未验证。
- ⚠ `.github/workflows/ci.yml`、`action.yml` 未在 GitHub 托管 runner 实际运行；第三方 actions 未执行；`cargo build` 步骤未在 bash 下模拟；`uses: <owner>/AutoAtlas@<ref>` 占位、未发布。
- ⚠ `--run-commands` / `--sarif` 未纳入 CI 模板、未在真实外部工具链上跑过（测试使用构造的 SARIF fixtures）；未接入 MCP / Studio / fix-prompt（本身是缺口）。
- ⚠ **Auto Rewrite（20:46）**：真实 Claude Code / Codex / 真实模型未实测（仅 Node 假 agent）；Unix 跨 OS 路径 / 真实大仓库性能未测；`passed` 只代表当前 gate（可被 agent 改 `quality.yaml` / `baseline.json` 绕过，仅 warning）；无强 sandbox / 成本预算 / git PR。
- 不属于「未验证」而是**未实现**：AI 执行器的剩余部分（内置 LLM provider、真实 agent 实测、git worktree / PR、强 sandbox / 成本预算）、Auto Scaffold、Auto Wire 四层图、Auto Host、LSP / VS Code 扩展、`atlas link` / `atlas ci` / `atlas hook` / `blueprint` / `scaffold` / `host` 命令、多用户 / 云端（`rewrite` CLI 与 agent-agnostic 闭环已交付，见 §2.5）。

---

## 9. 下一步（20:46 更新：Phase 0 已验收；Auto Rewrite 已 CLI 部分交付，进入 Core v1.1）

> **20:46 后的最高优先**：真实 agent 验证 → policy / scope 防绕过 → Gate 语义 → 结构规则 / Studio 执行入口 → CI / PR / 分发；精炼计划见 [CORE_GAP_AND_COMPLETION_PLAN.md](../CORE_GAP_AND_COMPLETION_PLAN.md) §4–§5。以下 20:23 列的步骤仍有效；与最新状态冲突处，以本节首句与 §2.5 为准。**新增第 0 步：按 Core v1.1 先做「真实 agent 实跑 + policy / scope 防绕过 + 成本预算」。**

1. **收尾归档（lead）**：把 20:23 验收事实作为 Phase 0 基线冻结（§2.4）；确认 task-6 / 7 / 9 / 10 completed 记录；保留 `desktop/target/debug` 产物与截图 / CDP 记录备查；不改写历史估算。
2. **拍板进入 Phase 1 的决策**：D-02（token / 超时 / `remote.urls` 收窄）、D-05（verdict 收紧）、D-07（GUI / MCP 是否 / 如何运行仓库命令）、D-12（release 桌面 + 安装包节奏）；D-08 / D-09 / D-15 可在 Phase 2 前完成，但先指定 GitHub 测试仓库 / token 持有人。
3. **Phase 1 第一批（建议 lead + desktop-shell）**：P1-01 token 鉴权 + 读写超时 / 并发上限 + 收窄 `remote.urls` / CSP；P1-02 保存冲突检测（mtime / size / hash → 409）+ 保存前备份；P1-07 Gate 语义最小修复（required 未测 → UNKNOWN）。
4. **Phase 1 第二批（studio-ui）**：P1-03 窗口级 dirty 守卫 + 自动保存草稿 / 崩溃恢复；P1-04 原生选文件夹 + 最近项目 + 会话恢复 + 单实例；P1-05 自建 undo/redo 栈 + 查找替换 + 工程搜索；把本地临时 Playwright 脚本纳入仓库 / CI。
5. **补桌面验收空白**：在真实 WebView2 窗口里单独跑一次 Ctrl+S 写盘 / dirty confirm 与双击最大化 / 窗口菜单；真实鼠标复核窗口最小尺寸；把结果记入 desktop / studio README。
6. **Phase 2 / 3 前置**：为测试仓库准备 git；确认模型 provider / key（D-09）；提前真实跑一次 GitHub runner 与一个 MCP 客户端（不等到最后）。
7. **保持诚实口径**：发布说明只写 20:23 已验证事实；保留 §8.3 ⚠ 未验证项；不得写「已认证安全」「有安装包」「AI 可自动改码」等未验证 / 未实现表述。

---

## 附录 A：关键事实与证据索引

| 事实 | 位置 |
|---|---|
| 版本 0.3.0、主 crate 依赖（仍无 Tauri / tree-sitter / HTTP 框架）；桌面为独立 crate（tauri 2 / tauri-build 2） | [Cargo.toml](../Cargo.toml#L3-L29)、[desktop/Cargo.toml](../desktop/Cargo.toml#L13-L20) |
| CLI 子命令（含 20:46 新增 `rewrite`；仍无 link / ci / blueprint / scaffold / host / lsp） | [src/main.rs](../src/main.rs#L20-L150) |
| 7 个 adapter 注册；能力仅 imports | [src/adapters/mod.rs](../src/adapters/mod.rs#L57-L67)、[src/adapters/typescript.rs](../src/adapters/typescript.rs#L72-L74) |
| TS 非相对 import → `Package`（别名静默失真） | [src/adapters/typescript.rs](../src/adapters/typescript.rs#L87-L114) |
| 模块=目录；测试识别启发式 | [src/util.rs](../src/util.rs#L47-L77) |
| `allowEdge` 仅 warning；`lockContract` 仅 warning；无现存依赖 `forbidEdge` 仅 warning | [src/structure.rs](../src/structure.rs#L135-L145)、[L240-L251](../src/structure.rs#L240-L251)、[L107-L113](../src/structure.rs#L107-L113) |
| DAG = 后任务与前任务 scope 相交；`_config` 未用 | [src/structure.rs](../src/structure.rs#L267-L277)、[L72](../src/structure.rs#L72) |
| compile 写 `structure-plan.json` + prompts / tasks；同 ID 覆盖 | [src/studio.rs](../src/studio.rs#L157-L188) |
| **Auto Rewrite（20:46）**：`atlas rewrite` 闭环；`RewriteOptions` / `run_rewrite`；14 项测试；51/51 通过 | [src/rewrite.rs](../src/rewrite.rs#L76)、[L140](../src/rewrite.rs#L140)、[L198](../src/rewrite.rs#L198)、[tests/rewrite.rs](../tests/rewrite.rs)、[src/main.rs](../src/main.rs#L67-L99)、[docs/AUTO_REWRITE.md](AUTO_REWRITE.md) |
| Auto Rewrite 限制权威：无真实 agent / git PR / 强 sandbox / 成本预算；agent 改 policy 仅 warning；回滚盲区 | [AUTO_REWRITE.md §10](AUTO_REWRITE.md#L307-L331)、[§6.1](AUTO_REWRITE.md#L203-L207) |
| `/api/file` 读 / 写、2 MiB、canonicalize 沙箱；文件路由 | [src/studio.rs](../src/studio.rs#L32-L33)、[L65-L138](../src/studio.rs#L65-L138)、[L354-L371](../src/studio.rs#L354-L371) |
| HTTP 安全：Host / Origin → 403、POST 须 JSON → 415、4MB → 413、每连接线程；**仍无 token / 超时**；仅 127.0.0.1 绑定 | [src/studio.rs](../src/studio.rs#L313-L334)、[L391-L410](../src/studio.rs#L391-L410)、[L382-L383](../src/studio.rs#L382-L383) |
| `GET /api/state` 触发 analyze + 写产物 + assess | [src/studio.rs](../src/studio.rs#L141-L154) |
| MCP：6 工具、`run_assessment` 用 `assess_repo`（无 options）、4 方法 | [src/mcp.rs](../src/mcp.rs#L25-L70)、[L80-L87](../src/mcp.rs#L80-L87)、[L169-L223](../src/mcp.rs#L169-L223) |
| Verdict 规则（未测不导致 UNKNOWN） | [src/assess.rs](../src/assess.rs#L477-L488) |
| dimensions 状态 / v0.2.0 文案 / unknowns | [src/assess.rs](../src/assess.rs#L556-L565)、[L620-L648](../src/assess.rs#L620-L648) |
| prompt 的 verify 命令与唯一注入防御；预算按字节 | [src/prompt.rs](../src/prompt.rs#L100-L114)、[L251](../src/prompt.rs#L251)、[L202-L223](../src/prompt.rs#L202-L223) |
| baseline 实现（全量指纹；默认被 gitignore） | [src/assess.rs](../src/assess.rs#L15-L36)、[docs/CI_AND_IDE.md](CI_AND_IDE.md#L51-L60) |
| README：桌面端入口 / Auto Rewrite / 当前边界 / 51 测试 | [README.md](../README.md#L28-L44)、[Auto Rewrite 段](../README.md#L208-L230)、[L269-L280](../README.md#L269-L280)、[L282-L316](../README.md#L282-L316) |
| 桌面实测记录（真实窗口 / CDP / 拖拽 / 窗口控制）；安全边界；已知限制 | [desktop/README.md](../desktop/README.md#L152-L180)、[L127-L131](../desktop/README.md#L127-L131)、[L182-L190](../desktop/README.md#L182-L190) |
| Studio 已知限制（文件编辑器 / 快速打开 / 桌面 / 菜单 / 边栏 / 浮窗 / 画布） | [studio/README.md](../studio/README.md#L373-L394) |
| CI / MCP 未实测声明与本地验证记录 | [docs/CI_AND_IDE.md](CI_AND_IDE.md#L6-L13)、[L42-L45](CI_AND_IDE.md#L42-L45)、[L582-L607](CI_AND_IDE.md#L582-L607)、[L693-L700](CI_AND_IDE.md#L693-L700) |
| Action 每次从源码构建；CI workflow 步骤 | [action.yml](../action.yml#L20-L31)、[L52-L64](../action.yml#L52-L64)、[.github/workflows/ci.yml](../.github/workflows/ci.yml#L21-L78) |
| 规格：八维 / 五态、baseline / 棘轮、LSP / MCP、Auto Link | [QUALITY_CI_INTEGRATION_SPEC.md](../QUALITY_CI_INTEGRATION_SPEC.md#L21-L36)、[L104-L138](../QUALITY_CI_INTEGRATION_SPEC.md#L104-L138)、[L196-L260](../QUALITY_CI_INTEGRATION_SPEC.md#L196-L260) |
| 规格：ArchOp / DAG / 锁定 / 回滚 | [ATLAS_STUDIO_SPEC.md](../ATLAS_STUDIO_SPEC.md#L81-L96)、[L163-L198](../ATLAS_STUDIO_SPEC.md#L163-L198)、[L230-L238](../ATLAS_STUDIO_SPEC.md#L230-L238) |
| demo 事实（20:22:59 重生成）：15 modules / 18 files / filesScanned 19 / 4 languages / BLOCKED 8+1 / commit null | [examples/polyglot-demo/.autoatlas/project.map.json](../examples/polyglot-demo/.autoatlas/project.map.json)、[assessment.json](../examples/polyglot-demo/.autoatlas/assessment.json) |
| 测试数：**51**（7+3+4+13+**14**+4+2+4；含 `rewrite` 14、`studio_file` 4）；lead 实跑 **51/51**（20:23 时为 37/37） | [README.md](../README.md#L282-L316)、`tests/*.rs`、[tests/rewrite.rs](../tests/rewrite.rs) |
| Auto Rewrite 验收补记（20:46）：lead 手测 Node 假 agent 一次修复 → passed / attempts=1 / final=PASS / changed=src/b.js；限制见 §2.5 | 本文件 §2.5；[CORE_GAP_AND_COMPLETION_PLAN.md](../CORE_GAP_AND_COMPLETION_PLAN.md) |
| Phase 0 验收事实（20:23，lead）：真实窗口 / CDP / 拖拽 / 文件 200 / 37 测试 / 安全缓解 | 本文件 §2.4；lead task-11 验收记录 |
| 本目录不是 git 仓库（无 `.git`；`git status` 失败，`commit: null`） | 20:23 复查；`assessment.json` 中 `commit: null` |

## 附录 B：估算假设

- **人员**：2–3 名工程师（按 2.5 FTE 计）；不含产品 / 设计 / 法务 / 运维的额外投入。
- **人日**：1 人日 ≈ 6 个有效小时；已包含实现、单元测试、code review、必要文档；**不含**等决策、等账号 / 供应商 / 客户、学习新工具、采购 / 法务评估、节假日。
- **不确定度**：±40%（P50 估计）；Phase 0 的实际速度出来后，用实际值重估 Phase 1–4。2 人团队取区间上限并乘约 1.3–1.5 的日历系数；3 人取偏下限。
- **日历换算**：5 个工作日 / 周；一个阶段内的任务尽量按依赖并行；2–3 人下不建议同时开多于两条工作流。
- **Phase 0 已收尾（20:23）**：原「本轮剩余 5–9 人日」为 19:44 估算；实际在本轮内完成（含追加 task-10 与安全补丁），估算口径保留复盘；Phase 1 起的估算为剩余工作（已扣除 Phase 0 提前完成的多文件标签 / Ctrl+P / dirty tab 确认 / 菜单 undo-redo 等）。
- **范围假设**：Phase 2 只做 TS/JS + 3 个机械配方 + 1 个边界配方 + 1 个 provider；Phase 3 不含完整 LSP / 扩展（单列可选）；Phase 4 先验证需求，再按 4A → 4C → 4D 推进。
- **所有数字是估算而非承诺**；凡是依赖外部验证的验收项，只有真实跑过并留下证据才可视为通过。
