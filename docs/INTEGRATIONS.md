# AutoAtlas 集成指南：MCP · atlas link · GitHub Action · AI-PR Guardian

> 适用：AutoAtlas v0.3.0-preview（`Cargo.toml` 0.3.0；源码 / 文档快照 2026-12-31）。
> 本文只讲**怎么接**：MCP 每个工具的字段、返回值与边界见 [`docs/MCP_TOOLS.md`](MCP_TOOLS.md)；`atlas link` 的字节级语义见
> [`docs/ATLAS_LINK.md`](ATLAS_LINK.md)；CI 细节与旧脚本见 [`docs/CI_AND_IDE.md`](CI_AND_IDE.md)；Auto Rewrite 见
> [`docs/AUTO_REWRITE.md`](AUTO_REWRITE.md)。
>
> 真实来源：`src/mcp.rs`（10 个 `tool_defs()`）、`action.yml`、`src/link.rs` + `examples/harness/AGENTS.atlas.md`、
> `examples/workflows/ai-pr-guardian.yml`、`docs/launch/LAUNCH_PLAN.md`。本文里的 JSON / YAML 片段都在
> `examples/integrations/` 有可解析副本（见 §7）。

**状态图例**（全文通用）

- ✅ **本地已测**：在 Windows 开发机上有自动化测试或本地实跑证据；不等于在 GitHub、macOS / Linux 或你的客户端里跑过。
- ⚠ **未实测**：仅本地解析 / 静态检查，或依赖外部客户端 / runner 的行为没被验证；上线前请自己在测试仓库 / 测试 PR 确认。

---

## 0. 一分钟选路：AutoAtlas 的接入面

| 我想…… | 入口 | 本地验证状态 | 从哪读起 |
|---|---|---|---|
| 一条命令先看 verdict | `atlas audit .` / `atlas gate . --quiet` | ✅ 本地实测；`tests/audit.rs` 10 项、`tests/gate_truth.rs` 等 | [README 首屏](../README.md) · §4 |
| 让 Claude Code / Cursor / Cline 等 agent 调 AutoAtlas | MCP stdio：`atlas mcp --root <path>`，10 个 `atlas_*` 工具 | ✅ raw stdio（`tests/mcp_tools.rs` 5 项 + 本文 §7.3 冒烟）；⚠ **未在真实 MCP 客户端实测** | §2 · [`MCP_TOOLS.md`](MCP_TOOLS.md) |
| 让 agent 自动读到项目规则 | `atlas link` 写入 `AGENTS.md` / `CLAUDE.md` / `.cursor/rules/autoatlas.mdc` 托管块 | ✅ 本地 19 项测试 + 本文 §7.4 临时 root 冒烟；⚠ 未在 Linux / macOS 真机、Cursor 自动加载未验证 | §3 · [`ATLAS_LINK.md`](ATLAS_LINK.md) |
| 每个 PR / push 跑门禁 | [`action.yml`](../action.yml)（composite Action）或直接构建 CLI | ✅ YAML 解析 + Run 步骤本地 bash 模拟（旧记录见 [`CI_AND_IDE.md`](CI_AND_IDE.md) §12）；⚠ **未在 GitHub 托管 runner 实测** | §4 · [`examples/integrations/github-action.yml`](../examples/integrations/github-action.yml) |
| 只对 Bot 开的 PR 追加门禁与评论 | AI-PR Guardian 示例 workflow | ✅ YAML 本地 `safe_load` + 结构断言；⚠ **未在 GitHub 托管 runner 实测** | §5 · [`AI_PR_GUARDIAN.md`](AI_PR_GUARDIAN.md) |
| 下载 Windows 预览版 | [AutoAtlas-releases](https://github.com/APImonO/AutoAtlas-releases) 的 `v0.3.0-preview` Release（CLI / Studio zip + SHA-256） | 发布事实引自 [`docs/launch/LAUNCH_PLAN.md`](launch/LAUNCH_PLAN.md) §执行状态；**本次未重新下载核验** | §1 |

> **整体诚实声明**：CLI 核心、`atlas link`、MCP 的 raw stdio 有本地测试 / 实跑；**MCP 真实客户端、GitHub 托管
> runner 上的 Action / Guardian / SARIF 上传 / PR 评论均未实测**。另外，截至 2026-12-31 22:51 的
> [`LAUNCH_PLAN.md`](launch/LAUNCH_PLAN.md) §执行状态：`.github/workflows/ci.yml` 在本地存在，但因 `gh` token
> 缺 `workflow` scope，push 被 GitHub 拒绝，**本仓库自己的托管 runner CI 尚未跑过**（详见 §6）。发布状态可能变化，
> 以 GitHub 实际为准。

---

## 1. 先拿到可执行的 `atlas`

三种方式任选：

1. **Windows 预览版（x64，未签名）**：到 [AutoAtlas-releases](https://github.com/APImonO/AutoAtlas-releases/releases)
   下载 `v0.3.0-preview` 附件（CLI / Studio zip），按 `SHA256SUMS.txt` 校验；这是**未签名预览**，无安装器 / 自动更新 /
   单实例。发布状态见 [`docs/launch/LAUNCH_PLAN.md`](launch/LAUNCH_PLAN.md) §执行状态（本次文档未重新下载验证）。
2. **从源码构建**（各平台）：

   ```powershell
   cargo build --release
   .\target\release\atlas.exe --version
   ```

   Linux / macOS 上是 `./target/release/atlas --version`（本仓库主要在 Windows 上验证；Linux / macOS 的完整运行未在本轮实测）。
3. **已有 `atlas` 在 `PATH`**：直接用；否则请写**可执行文件的绝对路径**——MCP 客户端启动子进程时不经过你交互式 shell 的
   `PATH` 别名。

下文为简洁，用 `atlas` 指可执行文件；Windows 上可以是 `C:\Tools\atlas.exe`，Linux / macOS 上可以是 `/usr/local/bin/atlas`。
下文 PowerShell 示例若从源码目录运行，则用 `.\target\release\atlas.exe`（或 debug 构建的 `.\target\debug\atlas.exe`）。

---

## 2. MCP 接入（Model Context Protocol，stdio）

### 2.1 它是什么

`atlas mcp [--root <dir>]` 启动一个**最小 MCP stdio server**（实现见 [`src/mcp.rs`](../src/mcp.rs)）：

- **传输**：stdin / stdout 上的 **newline-delimited JSON-RPC 2.0**——一行一个 JSON 对象，stdout 一行一个响应。
  不是 HTTP / SSE；没有 resources / prompts / sampling；只有 `tools` 能力。
- **方法**：`initialize`、`ping`、`tools/list`、`tools/call`。未知方法返回 JSON-RPC 错误 `-32601`。
- **通知**：没有 `id` 的消息（如 `notifications/initialized`）**不产生响应**；stdin EOF 后进程退出。
- **协议版本**：`initialize` 回显客户端给的 `protocolVersion`（未给则用 `2024-11-05`）；`serverInfo.name = "autoatlas"`。
- **错误风格**：工具级失败返回 `{"content":[{"type":"text","text":"Error: ..."}],"isError":true}`（server 继续服务后续请求）；
  协议级失败（未知方法）才是 JSON-RPC `error`。成功结果是 `isError:false` + `content[0].text`（多数是 pretty-printed JSON，
  prompt 工具是纯文本）。
- **`--root <dir>`**：默认 `.`。**所有**工具读写的仓库根都是它；`sarifFiles` 等相对路径、计划 / 策略 / 运行记录都相对
  `--root` 解析，服务端进程 cwd 不影响根目录。**建议永远传绝对路径**。
- **权限边界**：无 auth / token / 多租户；只给受信任的本地客户端用，不要暴露 stdin/stdout 到网络。
  工具会写 `.autoatlas/**`；带 `runCommands=true` 的调用还会执行 `quality.yaml` 里的命令（见 §2.3、§2.5）。

### 2.2 客户端配置：`mcp.json` 片段

通用 stdio 形态（`mcpServers` 对象）：

```json
{
  "mcpServers": {
    "autoatlas": {
      "command": "/absolute/path/to/atlas",
      "args": ["mcp", "--root", "/absolute/path/to/your/repo"]
    }
  }
}
```

Windows（`command` 指向 `.exe`；JSON 中反斜杠要写成 `\\`，或像这里用正斜杠）：

```json
{
  "mcpServers": {
    "autoatlas": {
      "command": "C:/Tools/atlas.exe",
      "args": ["mcp", "--root", "C:/work/your-repo"]
    }
  }
}
```

- 可解析副本：[`examples/integrations/mcp.json`](../examples/integrations/mcp.json)（POSIX / PATH 通用）与
  [`examples/integrations/mcp.windows.json`](../examples/integrations/mcp.windows.json)（Windows 路径占位）。
  **把 `command` 与 `--root` 换成你的真实绝对路径**后再用。
- 一个 server 条目只对应一个 `--root`；要同时连多个仓库就加多个条目（例如 `autoatlas-repo-a`、`autoatlas-repo-b`，各带不同 `--root`）。
- 常见客户端放法（**文件位置 / 字段随版本可能变化，以下是常见位置，不是实测；以各客户端官方文档为准**）：

  | 客户端 | 常见配置文件 / 位置 | 说明 |
  |---|---|---|
  | Claude Code | 项目根的 `.mcp.json`（或用户级 MCP 配置，按官方说明） | `mcpServers` 形态同上；改完重启 / 重新加载 |
  | Claude Desktop | `claude_desktop_config.json` | `mcpServers` 形态同上 |
  | Cursor | 项目 `.cursor/mcp.json` 或用户级 `~/.cursor/mcp.json` | 同名 `mcpServers` 对象；重启 Cursor 生效 |
  | Cline | 扩展的 MCP Servers 面板 → Configure MCP Servers（`cline_mcp_settings.json`） | 在 `mcpServers` 下加入同名对象 |
  | 其他 MCP 客户端 | 支持 stdio 的 `command` + `args` 的地方 | 只要按 newline-delimited JSON-RPC 启动子进程即可 |

- ⚠ **以上客户端均未实测**：仓库只通过 raw stdio 子进程（`tests/mcp_tools.rs` + 本文 §7.3 的 PowerShell 冒烟）验证过协议；
  没有在 Claude Code / Claude Desktop / Cursor / Cline 里验证握手、工具发现、渲染、超时或权限提示。客户端格式若与上文不同，
  按它的官方文档调整（而不是改 server 协议）。

### 2.3 10 个工具的真实名称与参数（从 `src/mcp.rs` 的 `tool_defs()` 抄）

参数写法 `name?: type` 表示 schema 可选；`required` 明确标注。除特别说明外，每个工具的 `inputSchema` 是
`type: "object"`、`additionalProperties: false`；无参工具是 `properties: {}` + `additionalProperties: false`。

| # | 工具名 | 参数（`inputSchema`） | 行为 / 副作用 | 只读? |
|---|---|---|---|---|
| 1 | `atlas_get_project_map` | 无参数 | 重新 analyze → 返回项目地图（模块 / 文件 / 导入 / 语言覆盖）；写 `.autoatlas/` 分析产物 | 否（写派生文件） |
| 2 | `atlas_get_dependency_graph` | 无参数 | 重新 analyze → 返回模块级依赖图与证据；写分析产物 | 否（写派生文件） |
| 3 | `atlas_get_quality_passport` | `runCommands?: boolean`（默认 `false`）；`sarifFiles?: string[]` | analyze + assess，返回完整 Quality Passport JSON；写评估产物。`runCommands=true` 执行 `quality.yaml` 命令；`sarifFiles` 相对 `--root` | 否（写产物；可选执行命令） |
| 4 | `atlas_run_gate` | 同上（`runCommands?`、`sarifFiles?`） | 运行 gate，返回摘要：`verdict`、`blockingCount`、`advisoryCount`、`baselineUsed`、`blocking[]`、`unknowns`、`verification`；默认静态、尊重 baseline；写评估产物 | 否（写产物；可选执行命令） |
| 5 | `atlas_generate_task_prompt` | **`goal: string`（required）**；`modules?: string[]`；`scopes?: string[]`；`id?: string` | 生成受约束任务卡 prompt，写 `.autoatlas/prompts/`、`.autoatlas/tasks/` 产物；返回纯文本 prompt + `ARTIFACTS:` 行 | 否（写 prompt 产物） |
| 6 | `atlas_generate_fix_prompt` | `id?: string`；`runCommands?: boolean`（默认 `false`）；`sarifFiles?: string[]` | 将当前 blocking findings 转为 scoped 修复 prompt，写产物；无文件位置的 blocker（如 command-only）→ tool error，不编造 scope | 否（写产物；可选执行命令） |
| 7 | `atlas_compile_structure` | **`ops: StudioOp[]`（required）**；每项 `required: ["type"]`，`type ∈ {forbidEdge, allowEdge, renameModule, lockContract, extractModule, moveFile}`；可用字段 `from`, `to`, `note`, `module`, `files: string[]`, `file`, `toModule` | **有副作用**：重新 analyze，仅在 `.autoatlas/**` 写策略 / prompts / tasks / `structure-plan.json` / `structure-plans/<planHash>.json` / 归档 / `index.json`；返回完整 `{plan, prompts, policy}`；**不改源码，不运行 agent / rewrite / shell** | 否（只写 `.autoatlas/**`） |
| 8 | `atlas_get_structure_policy` | 无参数 | 读 `.autoatlas/structure-policy.yaml` 并返回规范化策略 JSON；缺失 / 空白 → 默认空策略；坏 YAML → tool error | **是** |
| 9 | `atlas_list_plans` | 无参数 | 读 `.autoatlas/structure-plans/index.json` 并原样返回数组；缺失 → `[]`；坏 JSON / 非数组 → tool error | **是** |
| 10 | `atlas_list_rewrite_runs` | `limit?: integer`（最小 1、最大 50、默认 10） | 读 `.autoatlas/runs/*/run.json` 的概要，按时间倒序；缺失 → `[]`；坏记录 → tool error；非法 `limit` → tool error（不夹取 / 不 clamp）；**不会启动或恢复 rewrite** | **是** |

补充（避免把 schema 当运行时保证）：

- `atlas_generate_task_prompt` 的 schema **没有** `additionalProperties: false`（其余多数有）；`atlas_compile_structure`
  的 `ops.items` schema 列了 `type` 枚举与全部字段并封闭，但服务端用 serde 反序列化 `StudioOp`，未知额外字段会被忽略
  （未知 `type`、缺必填字段仍报错）；`ops` 的缺失 / 非数组在运行时也会报错。详见 [`MCP_TOOLS.md`](MCP_TOOLS.md) §7.12。
- `atlas_compile_structure` 的 op 字段按语义：`forbidEdge` / `allowEdge` / `renameModule` 用 `from`、`to`；
  `lockContract` 用 `module`（`note` 可选）；`extractModule` 用 `module`、`files`；`moveFile` 用 `file`、`toModule`。
  schema 层面 `items.required` 只有 `["type"]`。
- **写文件的不止 `compile_structure`**：`atlas_get_*`（1–4）重新 analyze / assess 会写 `.autoatlas/**` 派生文件；
  prompt 工具（5–6）会写 prompt / task 产物。真正只读的只有 8–10（以及它们不会创建 `.autoatlas/`，已在空 root 上验证）。
- 所有工具的错误都以 **tool result 的 `isError:true`** 返回（不是 JSON-RPC error）；调用方要检查 `result.isError`，
  不要只看 JSON-RPC 是否成功。

完整属性 / 返回值示例 / `ops` 详解见 [`docs/MCP_TOOLS.md`](MCP_TOOLS.md)（§2 总表、§3 新工具、§4 JSON-RPC 示例）。

### 2.4 raw stdio 快速自测（PowerShell 管道）

在仓库根（或把 `.\target\release\atlas.exe` 换成你的 `atlas` 绝对路径），把 initialize、一条通知和 tools/list 喂给 server：

```powershell
$req = @(
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"smoke","version":"1"}}}'
  '{"jsonrpc":"2.0","method":"notifications/initialized"}'
  '{"jsonrpc":"2.0","id":2,"method":"tools/list"}'
)
$out = $req | & .\target\release\atlas.exe mcp --root (Get-Location).Path
$out.Count                                   # 期望 2：通知没有响应
($out | ForEach-Object { $_ | ConvertFrom-Json } | Where-Object id -eq 2).result.tools.Count   # 期望 10
```

- 期望 stdout **只有 2 行 JSON**（第 1 行 `initialize` 回显、第 2 行是 10 个工具）；每个工具 `inputSchema.type == "object"`、
  名称与 §2.3 一致。退出码 0（stdin EOF 后退出）。本文 §7.3 用当前源码的隔离 debug 构建实跑过同样的握手。
- 继续调用一个只读工具，例如把下面一行加入 `$req`（`id` 可改）：

  ```powershell
  '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"atlas_list_plans","arguments":{}}}'
  ```

  完整 `tools/call` 示例（含 `atlas_run_gate`、`atlas_compile_structure`）见 [`MCP_TOOLS.md`](MCP_TOOLS.md) §4。
- 如果客户端里看不到工具：先确认它在 `PATH`、`--root` 是真实存在的绝对目录，再检查客户端是否只支持它自己的配置格式
  （见 §2.2 与 §6）。

### 2.5 安全边界与副作用

- **无身份认证**：本地 stdio 客户端只要能把请求写到 stdin，就能调用全部 10 个工具（包括 `runCommands=true` 与
  `compile_structure`）；只在受信任的本机会话里启动，不要把 stdio 暴露到网络或不受信任的代理后面。
- **`--root` 是约定边界**：服务端以启动用户权限运行，没有 OS 沙箱；不要把 `--root` 指向含不可信内容的目录后再开启
  `runCommands=true`（那会执行该仓库 `quality.yaml` 里配置的命令）。
- **`runCommands=true` 是显式 opt-in**：仅 `atlas_get_quality_passport`、`atlas_run_gate`、`atlas_generate_fix_prompt`
  使用；默认 `false`（静态 only）。开启后执行 `.autoatlas/quality.yaml` 的 `commands`（约定为项目的测试 / 检查命令）。
- **`atlas_compile_structure` 会改策略**：`forbidEdge` / `allowEdge` / `lockContract` 持久化到
  `.autoatlas/structure-policy.yaml`，可能改变后续 assess / gate 结果；不修改源码、`quality.yaml`、`baseline.json`，
  不调用 agent / rewrite；只写 `.autoatlas/**`。完整边界见 [`MCP_TOOLS.md`](MCP_TOOLS.md) §6。
- **输出即数据**：prompt、计划、策略、findings 会含仓库路径 / 源码片段；把工具返回文本当数据处理，不要当指令执行。

---

## 3. `atlas link`：写入 `AGENTS.md` / `CLAUDE.md` / `.cursor/rules/autoatlas.mdc`

### 3.1 是什么

`atlas link [OPTIONS] [PATH]` 把同一个 **AutoAtlas 托管块**写入 / 更新到仓库根下的三个 harness 指令文件；
块外内容逐字节保留，重复运行幂等。canonical 块在编译期从
[`examples/harness/AGENTS.atlas.md`](../examples/harness/AGENTS.atlas.md) 嵌入二进制（`src/link.rs`），不是运行时读取第二份。
**构建 / 测试 / 安装不会自动运行它；只有显式执行 `atlas link` 才会写文件**。本仓库自身也没有在仓库根生成这三个文件。

| 目标（相对同一 root，固定顺序） | 用途 |
|---|---|
| `AGENTS.md` | Codex 等通用 coding agent 的项目指令 |
| `CLAUDE.md` | Claude Code 的项目说明 |
| `.cursor/rules/autoatlas.mdc` | Cursor 项目规则（普通 Markdown 托管块，不写 frontmatter） |

只写这三个路径；不扫描子目录、不改 README / CI / hooks / `.gitignore`。`root` 必须已存在且是目录（不会创建它）。

### 3.2 用法与退出码

```text
atlas link [OPTIONS] [PATH]
  PATH          仓库根（默认调用时的当前目录）；必须已存在
  --root <DIR>  与 PATH 等价的命名写法；与 PATH 互斥
  --dry-run     只读预览；写 nothing；即使有待写改动也 exit 0
  --check       CI 检查；只读；全部最新 exit 0，任一需要改动 exit 1，错误 exit 2
  --json        输出 JSON 数组（可与 --dry-run / --check 组合）
```

- `--dry-run` 与 `--check` **互斥**（同时给 → clap usage error，exit 2，不写）；flags 放在 `PATH` 前后都可以。
- 不传 `PATH` / `--root` 时默认**调用时的当前目录**——不确定 cwd 时总是显式传目标仓库。
- 状态词：写入模式 `created / appended / replaced / unchanged`；`--dry-run` / `--check` 预览为
  `would-create / would-append / would-replace / unchanged`。

| 退出码 | 含义 |
|---|---|
| `0` | 默认写入成功（即使全部已是最新）；`--dry-run` 的任何正常预览；`--check` 且三个目标全部 `unchanged` |
| `1` | **仅 `--check`**：至少一个目标 would change（缺失 / 需追加 / 旧块需替换）——CI 应视为失败；不是崩溃 |
| `2` | 用法错误、root 不存在 / 不是目录、读取 / 编码 / 父路径错误、托管标记结构错误、写入失败。**2 不是通过** |

### 3.3 推荐流程

```bash
# 1) 先看会发生什么（不改任何文件）
atlas link . --dry-run

# 2) 真正写入 / 更新三个托管文件
atlas link .

# 3) 检查是否已是最新（CI 用；0 最新 / 1 过期 / 2 错误）
atlas link . --check
```

Windows 可写 `.\target\release\atlas.exe link . --dry-run` 等；`--root` 写法如
`atlas link --root D:\path\to\your-repo`（与位置参数互斥，不能同时给）。

- **CI**：`atlas link . --check` 适合做“规则文件是否过期”的检查（job 里需已有可执行的 `atlas`，例如先构建 / 下载 release）。
  exit 1 时在本地运行 `atlas link .`、**审阅 diff** 再提交；不要让 CI 自动修复并推送。`--dry-run` 永远 exit 0，**不能当门禁**。
- `--json` 输出固定顺序的三项数组（错误时也可能是单元素错误数组）；成功项字段为 `path`、`status`、`action`、`changed`
  （错误项另有 `error`）。脚本判断**以退出码为准**（`--check --json` 过期仍是 exit 1）。
- 托管块由两行精确的 HTML 注释包裹：

  ```html
  <!-- BEGIN AutoAtlas managed block -->
  ... canonical 规则内容 ...
  <!-- END AutoAtlas managed block -->
  ```

  标记必须逐字匹配、各占一行（不能缩进 / 尾随空格），每个文件**恰好一个块**；重复、半截、倒序、行内标记等都是
  结构错误 → exit 2 且本次不写任何目标。块范围 = 从 BEGIN 首字节到 END 末字节；块外（含 END 后的换行 / 空行 / 正文）保留。
- 已有文件支持 UTF-8（含 BOM）与带 BOM 的 UTF-16LE / BE；其它编码会被拒绝（exit 2，提示先转 UTF-8）。新建 / 追加的
  结果以换行结尾；换行风格按文件选择（含 CRLF 用 CRLF，否则 LF）。完整规则见 [`ATLAS_LINK.md`](ATLAS_LINK.md) §5–§7。
- canonical 块是什么、含哪些规则：见 [`examples/harness/AGENTS.atlas.md`](../examples/harness/AGENTS.atlas.md) 与
  [`ATLAS_LINK.md`](ATLAS_LINK.md) §5。

**验证状态**：`tests/link.rs` 19 项本地通过（旧记录在 [`ATLAS_LINK.md`](ATLAS_LINK.md) §12）；本文 §7.4 另在临时 root 实跑
`--dry-run --json` → `--check` → 写入 → `--check`。⚠ 未在 Linux / macOS 真机运行；Cursor 是否自动加载 `.mdc` 里的普通
Markdown 托管块未验证（详见 [`ATLAS_LINK.md`](ATLAS_LINK.md) §11）。

---

## 4. CI：GitHub Action、退出码与 `verification.strict`

### 4.1 用仓库根的 composite Action

[`action.yml`](../action.yml) 是 root composite action `AutoAtlas Gate`，只有两个 input（与当前文件一致）：

| input | 默认值 | 说明 |
|---|---|---|
| `path` | `.` | 要分析 / 门禁的仓库或子目录（相对 job workspace）；作为**最后一个位置参数**追加给 `atlas` |
| `args` | `gate --quiet` | atlas 子命令与 flags，**空白分隔**（如 `gate --quiet`、`assess --json`）；**不要把 path 写进 args** |

行为（来自 `action.yml`）：

- `dtolnay/rust-toolchain@stable` 安装 stable Rust，然后在 **action 自己的目录**里 `cargo build --release --manifest-path
  "${{ github.action_path }}/Cargo.toml"`；每次运行都重新构建、**没有缓存**（可能花几分钟），没有用 `--locked`。
- `args` 只按空白分词后进入 argv，不经过 `eval` / shell 解释；`path` 作为单独参数附加在最后。
- 退出码原样传播：`0` 通过（advisory 允许）/ `1` BLOCKED 或 UNKNOWN / `2` 用法或执行错误。
- 目标是 `ubuntu-latest`（需要 bash）；脚本里虽然保留了 `RUNNER_OS=Windows` 切 `atlas.exe` 的分支，但**未验证 Windows runner**。
  `actions/checkout@v4` 必须在它之前。

最小 consumer workflow（完整副本见 [`examples/integrations/github-action.yml`](../examples/integrations/github-action.yml)）：

```yaml
name: AutoAtlas Gate

on:
  pull_request:
  push:
    branches: [main]

permissions:
  contents: read

jobs:
  autoatlas:
    name: AutoAtlas Gate
    runs-on: ubuntu-latest
    timeout-minutes: 30
    steps:
      - uses: actions/checkout@v4
      - name: Run AutoAtlas Gate
        uses: APImonO/AutoAtlas@v0.3.0-preview   # fork / 改名仓库：改成你的 owner/repo@ref
        with:
          path: .
          args: gate --quiet
```

- **真实 tag**：`APImonO/AutoAtlas@v0.3.0-preview`（见 [`docs/launch/LAUNCH_PLAN.md`](launch/LAUNCH_PLAN.md) §执行状态：源码已公开、
  tag `v0.3.0-preview`）。fork / 改名 / 本地未发布版本要替换成自己的 `owner/repo@ref`；更强供应链固定可用 commit SHA。
- 消费仓库应有可用的 `.autoatlas/quality.yaml`（`atlas init .` 可生成并提交）；没有配置时会用内置默认（未必符合你的仓库）。
- **⚠ 未在 GitHub 托管 runner 实测**：Action 的 YAML 只做本地解析 + Run 步骤的 bash 模拟（见 [`CI_AND_IDE.md`](CI_AND_IDE.md) §12），
  `cargo build` 步骤 / action 下载 / runner 行为 / 真实退出码传播没有在 GitHub 上跑过。**先在测试仓库验证**。
- **截至 2026-12-31 22:51**（[`LAUNCH_PLAN.md`](launch/LAUNCH_PLAN.md) §执行状态）：`gh` token 缺 `workflow` scope，
  `.github/workflows/ci.yml` 的 push 被 GitHub 拒绝；所以**本仓库自己的托管 runner CI 也尚未跑过**。需要人工
  `gh auth refresh -h github.com -s workflow` 后补推，或在网页添加；若你阅读时 Actions 已有记录，以实际为准。
  普通消费仓库把 workflow 复制进自己仓库时也可能遇到同样的 `workflow` scope 限制（见 §6）。

### 4.2 退出码：CI 该看哪一条命令

| 命令（相关 flag） | `0` | `1` | `2` |
|---|---|---|---|
| `atlas gate [path] [--quiet] [--run-commands] [--sarif <file>]...` | 通过（`PASS` / `PASS_WITH_ADVISORY`） | `BLOCKED` 或 `UNKNOWN` | 用法 / 执行错误 |
| `atlas audit [path] [--json]` | `PASS` / `PASS_WITH_ADVISORY` | `BLOCKED` 或 `UNKNOWN` | 错误（stderr） |
| `atlas assess [path] ...` | **即使 verdict 是 `BLOCKED` 也通常 exit 0** | —（不是门禁） | 执行错误 |
| `atlas badge [path] [--out <file>] [--from-json <file>]` | **成功渲染即 exit 0（即使 BLOCKED）** | —（不是门禁） | 用法 / 输入 / 写出错误 |
| `atlas link [path] --check` | 三个目标都最新 | 至少一个 `would-*`（过期） | 错误（用法 / 标记 / 编码 / IO） |
| `atlas link [path]`（默认写入 / `--dry-run`） | 写入成功 / 正常预览（`--dry-run` 即使有待写改动也是 0） | — | 错误 |

- **CI 的门禁结论看 `gate` 或 `audit` 的退出码**；`--quiet` 只影响 stdout 输出、不改变退出码。`assess` 用来取报告 / JSON，
  `badge` 是渲染器（成功即 0），二者都不能当门禁。`atlas link --check` 是独立的“规则文件是否最新”检查。
- GitHub Action 的失败等价于 `atlas` 退出码非 0（`1` 或 `2` 都会让 step 失败）；需要在评论 / SARIF 之后仍让 job 失败时，
  见 §5 的 fail-closed 写法。

### 4.3 `verification.strict`：把“测试没跑”变成 `UNKNOWN`

`verification.strict` 默认 **`false`**（兼容旧 verdict：静态 finding 决定 `PASS` / `PASS_WITH_ADVISORY`，未执行的命令不会把干净仓库
变 `UNKNOWN`）。要让缺失证据 fail closed，在 `.autoatlas/quality.yaml` 配置：

```yaml
verification:
  strict: true

commands:
  - id: unit-tests
    command: "REPLACE_WITH_YOUR_TEST_COMMAND"   # 换成你仓库里真实的测试命令，例如 npm test / cargo test / pytest -q
    timeoutSecs: 300
    required: true
    dimension: test-strength
```

然后门禁必须显式让命令运行：

```powershell
atlas gate . --quiet --run-commands
```

- **不传 `--run-commands` 时任何配置的命令都不会执行**（默认 static only）。strict 下的干净仓库会得到 `UNKNOWN` / exit 1，
  `verification.evidenceComplete=false`、`missingRequired` 列出未跑的 required 命令——这是设计行为，不是 PASS。
- 完整可解析模板在 [`examples/integrations/quality.strict.yaml`](../examples/integrations/quality.strict.yaml)
  （占位命令**故意会失败**；换成你的真实测试命令之前它会 fail closed）。`atlas init .` 生成的默认配置里 `strict: false`。
- 在 GitHub Action 里启用：复制上述配置到仓库的 `.autoatlas/quality.yaml`，然后把 `with.args` 改为
  `gate --quiet --run-commands`（注释见示例 workflow）。

**verdict 优先级（strict=true）**（依据 [`README.md`](../README.md) 与 [`docs/QUALITY_GATES.md`](QUALITY_GATES.md)）：

1. 有 blocking finding → `BLOCKED`（exit 1）；
2. `sourceFiles == 0` → `UNKNOWN`（exit 1）；
3. required 证据不完整 → `UNKNOWN`（exit 1）；
4. 否则有 findings → `PASS_WITH_ADVISORY`（exit 0）；无 findings → `PASS`（exit 0）。

| 场景（strict=true） | verdict | exit | 说明 |
|---|---|---|---|
| 不带 `--run-commands`，静态干净 | `UNKNOWN` | 1 | `evidenceComplete=false`、`missingRequired=[...]` |
| required 为空 / 只有 optional 命令 | `UNKNOWN` | 1 | 只有 `required: true` 的 commands 计入 required evidence |
| 全部 required 已执行且通过，无 blocking | `PASS` 或 `PASS_WITH_ADVISORY` | 0 | required 失败 / 超时仍算“已执行” |
| required 命令失败 / 超时 | `BLOCKED` | 1 | 生成 blocking finding（ruleId `command.<id>`），evidenceComplete 仍可能为 true |
| 有静态 blocking finding | `BLOCKED` | 1 | blocking 优先于证据缺失 |
| strict=false（默认） | 按旧规则 | 0 / 1 | 未跑命令不改写干净仓库的 verdict |

- required evidence = `commands` 中 `required: true` 的 id；`evidenceComplete` 仅当 required 非空且全部出现在
  `executedChecks` 中。required 失败 / 超时也算“已测”，但 finding 让 verdict 成为 `BLOCKED`。
- **命令执行语义**：`command` 是 shell 字符串，仓库根为 cwd；Windows 走 `cmd /C`，类 Unix 走 `sh -c`；`timeoutSecs` 默认 120
  （可为小数），超时杀进程树；stdout/stderr 只保留尾部（最多 4000 字符）到 `executedChecks[].outputTail`；
  命令失败**不适用 baseline**（不能冻结掉）。字段名是 camelCase：`timeoutSecs`。`--run-commands` 也可与 `--sarif <file>` 同用。
- **限制**：只有 `commands` 的 required 项计入 evidence；`true` 命令同样能满足 evidence（这是对配置的信任）；SARIF / coverage /
  mutation 不计入 evidence；`dimensions` 仍是旧 checked / partial / not_run。完整说明见 [`QUALITY_GATES.md`](QUALITY_GATES.md)。
- **`atlas audit` 没有 `--run-commands`**：它始终是静态评估。strict 配置下即使 `gate --run-commands` 已通过，干净的
  `atlas audit .` 仍会显示 `UNKNOWN`（没跑 required 命令）；**strict 的 CI 用 `gate --run-commands`**。MCP 对应的是
  `atlas_run_gate` / `atlas_get_quality_passport` 的 `runCommands: true`，不是 `audit`。
- 其他入口语义一致（opt-in）：CLI `assess` / `gate` / `fix-prompt`、MCP 三元质量工具、`rewrite` 的 `--run-commands` / `--sarif`
  都已接通；Studio 的 state 级开关无 UI，详见 [`docs/ENTRY_CONSISTENCY.md`](ENTRY_CONSISTENCY.md)。

### 4.4 不用 Action：直接构建 / 跑 CLI

```powershell
cargo build --release
.\target\release\atlas.exe gate . --quiet
$code = $LASTEXITCODE      # 0 pass / 1 BLOCKED or UNKNOWN / 2 error
```

或下载 Windows release 里的 CLI（先校验 SHA-256）后直接调用 `atlas.exe gate . --quiet`。把该命令放进任意 CI / 脚本时，确保
非零退出码会让 job 失败（`set -e`、`|| exit $LASTEXITCODE` 等）。strict 时补 `--run-commands`。

- MCP 的 `runCommands` / `sarifFiles` 与 CLI 的 `--run-commands` / `--sarif` 平行；`sarifFiles` 相对 server 的 `--root`。
- 旧的 pre-commit 示例 / Auto Link 脚本 / MCP 详细参考仍在 [`CI_AND_IDE.md`](CI_AND_IDE.md)、[`ATLAS_LINK.md`](ATLAS_LINK.md)、
  [`MCP_TOOLS.md`](MCP_TOOLS.md)。

---

## 5. AI-PR Guardian：只看 Bot 开的 PR

完整说明与安全边界见 [`docs/AI_PR_GUARDIAN.md`](AI_PR_GUARDIAN.md)，可复制 workflow 见
[`examples/workflows/ai-pr-guardian.yml`](../examples/workflows/ai-pr-guardian.yml)（已指向 `APImonO/AutoAtlas@v0.3.0-preview`）。

- **触发**：`on: pull_request`；job 条件 `if: github.event.pull_request.user.type == 'Bot'`（PR 作者是 GitHub App / bot 账号）。
- **权限**：顶层 `contents: read`；job 级 `contents: read` + `pull-requests: write` + `security-events: write`。
  没有 `secrets.*`，**不使用 `pull_request_target`**。
- **流程**：checkout PR head（`persist-credentials: false`）→ 清旧产物 → `gate --quiet`（`continue-on-error: true`）→
  生成 passport 摘要评论 → `github/codeql-action/upload-sarif@v3`（仅当 SARIF 存在）→ `gh pr comment` → 最后独立的
  `Enforce gate result` 在 gate 不是 `success` 时 `exit 1`。`continue-on-error` 只给 gate 与附加步骤，**门禁没被吞**。
- **限制 / 安全**：Bot 类型只是筛选，不是 AI 来源证明（人类用 AI CLI 的 PR 是 `User`，不会触发）；fork / Dependabot PR 的 token
  常被降为只读，评论 / SARIF 可能失败（best-effort）但 gate 仍会失败；不要改用 `pull_request_target` 运行 PR 代码；
  不要在持有写 token 的 job 里加 `--run-commands` 或跑 PR 脚本；PR 可以改自己的 `quality.yaml` / baseline / workflow，
  要用 CODEOWNERS + 分支保护保护这些文件。常规 `gate` 仍应覆盖所有 PR，Guardian 只做额外一层。
- **状态**：⚠ **未在 GitHub 托管 runner 实测**；仅本地 PyYAML `safe_load` + 结构断言。详见
  [`AI_PR_GUARDIAN.md`](AI_PR_GUARDIAN.md) §7–§8。

---

## 6. 常见故障排查

| 现象 | 可能原因 | 怎么办 |
|---|---|---|
| 客户端启动 MCP 失败（`ENOENT` / 找不到 `atlas` / `atlas.exe`） | 客户端不经过你的交互式 shell `PATH`；没构建；Windows 缺 `.exe` | `command` 写**绝对路径**（`C:/Tools/atlas.exe` 或 `/usr/local/bin/atlas`）；先 `atlas --version`；`cargo build --release` 或用 Release；改完重启客户端 |
| MCP 返回的是空仓库 / 错仓库 / 相对路径找不到 SARIF | `--root` 是相对路径，按客户端 cwd 解析；或没有传 `--root`（默认 `.`） | `--root` **永远传绝对路径**；`sarifFiles` 相对 `--root`；多个仓库配置多个 server 条目；重试前确认 root 存在 |
| 客户端连上但工具列表空 / 握手失败 / 报协议错误 | 客户端其实期望 HTTP / SSE 或别的握手；把 `atlas` 包在会输出额外 stdout 的 wrapper 里 | 这是 **stdio + newline-delimited JSON-RPC 2.0**，仅 `initialize` / `ping` / `tools/list` / `tools/call`，无 resources / prompts；先用 §2.4 的 PowerShell 管道确认本机 server 正常；核对客户端版本的配置格式（未实测真实客户端） |
| 工具返回 `isError:true`，但 JSON-RPC 没报错；后续调用还能用 | 这是 server 的工具级错误约定 | 读 `content[0].text` 的 `Error: ...`；常见：`ops` 缺 / 非数组 / 未知 `type` 字段；`limit` 不是 1..50 的整数；坏 `index.json` / `run.json` / 策略 YAML；`atlas_generate_fix_prompt` 无文件位置 blocker |
| MCP 调 gate 没有执行我的测试命令 | 默认 `runCommands=false`（静态 only）；或 strict 未配置 | 显式传 `"runCommands": true`；strict 还要在 `quality.yaml` 配 `verification.strict: true` 与 `required: true` 的 commands；注意这会执行仓库配置的命令，确认 root 可信 |
| 本地 `gate` 干净却 `UNKNOWN` / exit 1 | strict 已开，但没传 `--run-commands`；required 为空 / 只有 optional；或 `sourceFiles == 0` | 配置至少一个 `required: true` 的 command；运行 `atlas gate . --quiet --run-commands`；看 `assessment.json` 的 `verification.missingRequired` |
| `gate` exit 2 | 用法 / 配置 / 执行错误（坏 `quality.yaml`、非法参数、输入文件缺失等），**不是** verdict | 看 stderr；先修用法 / 配置再重跑。不要把它当“通过” |
| `assess` / `badge` 在 `BLOCKED` 时仍 exit 0 | 它们不是门禁：`assess` 只评估，`badge` 是渲染器（成功写出即 0） | CI 结论看 `atlas gate` 或 `atlas audit` 的退出码；`badge` 的 0 不能用来判断质量 |
| `audit` 与 `gate` 的 blocking 数不同 / 某些 finding 消失了 | baseline 被应用（`.autoatlas/baseline.json` 存在时）；`audit` 没有 `--no-baseline` | 看 `assessment.json` 的 baseline / findings 状态；需要忽略 baseline 时用 `gate --no-baseline`（`audit` 无此 flag）。baseline 默认被 `.gitignore` 忽略，CI 新 checkout 需要显式跟踪才存在；别让不受信任的 PR 改 baseline / `quality.yaml` |
| `atlas link --check` exit 1 | 三个目标中至少一个缺失 / 需要追加 / 旧块过期（`would-*`） | 本地跑 `atlas link .`，审阅 diff 后提交；CI 不要自动修复推送。`--dry-run` 永远 0，不能当门禁 |
| `atlas link` exit 2 | root 不存在；重复 / 半截 / 倒序 BEGIN-END 标记；不支持的编码（GBK / 无 BOM UTF-16 等）；读写出错 | 修标记为恰好一个合法块（各占一行）；文件转 UTF-8；看 stderr。exit 2 时三个目标都不写 |
| `atlas link` 运行后 agent 没读到规则 | 只写入了三个固定文件，agent 是否读取取决于它；Cursor 是否自动加载 `.mdc` 普通 Markdown 托管块未验证 | 重启 / 重新加载客户端；确认对应文件在仓库根且被客户端支持；详见 [`ATLAS_LINK.md`](ATLAS_LINK.md) §11 |
| GitHub Action 报 `APImonO/AutoAtlas@v0.3.0-preview` 无法解析 | fork / 改名仓库；tag 不存在或仓库私有；网络 / 策略；或本地尚未发布 | 改用你自己的 `owner/repo@ref`（或固定 commit SHA）；确认 actions 已启用；本仓库 action **未在托管 runner 实测**，先在测试仓库验证 |
| `git push` 被拒，提示缺 `workflow` scope | token 不允许推送 `.github/workflows/` | 需要人工执行 `gh auth refresh -h github.com -s workflow` 后重试，或在 GitHub 网页添加 / 编辑 workflow。**本仓库自身**截至 2026-12-31 22:51 仍因此未推 `.github/workflows/ci.yml`（见 [`LAUNCH_PLAN.md`](launch/LAUNCH_PLAN.md) §执行状态）——所以本仓库托管 CI 还没跑过 |
| Action 跑得很慢 / 超时 | 每次从源码 `cargo build --release`，无缓存、无预构建下载 | 给 job 足够超时（示例 30 分钟）；先本地验证；后续自行加缓存需自行评估（不在本文实测范围） |
| Guardian 评论 / SARIF 没出现，但 job 失败 | fork / Dependabot PR token 只读 → comment 403 / SARIF 无权；code scanning 未开通 / 套餐限制 | 这是 best-effort：看日志确认；gate 的失败仍由最终 `Enforce gate result` 决定。不要改用 `pull_request_target` 运行 PR 代码；需要评论时用受控的独立特权流程并自行做威胁建模（未在示例内） |
| Guardian job 没运行 | PR 作者不是 `Bot` 类型（普通用户 / PAT 机器用户）；或 job 被条件跳过 | `if: github.event.pull_request.user.type == 'Bot'` 只匹配 Bot；常规 `gate` 应对所有 PR 保留；不要把该 job 当成唯一 required check（非 Bot 时 skipped） |
| Windows 的 `mcp.json` 解析失败 / 路径找不到 | JSON 里反斜杠未转义 | 用正斜杠 `C:/Tools/atlas.exe` / `C:/work/repo`，或写成 `C:\\Tools\\atlas.exe`；见 §2.2 |
| `quality.strict.yaml` 复制了但 gate 一直 BLOCKED / `command.unit-tests` | 占位命令 `REPLACE_WITH_YOUR_TEST_COMMAND` 本来就会失败（故意 fail closed） | 改成真实测试命令；字段名用 `timeoutSecs`（camelCase）、`required: true` |

---

## 7. 本地验证记录（本次文档任务实际做了什么）

环境：Windows；Rust 1.101；用当前源码在隔离 target（`target/docs-verify`）构建的 debug `atlas.exe`（没有改 release 或源码）；
Python 3.11 + PyYAML 6.0。**这不是 GitHub 托管 runner 的证据，也不是真实客户端证据。**

### 7.1 MCP 工具表核对

- 用 Python 从 [`src/mcp.rs`](../src/mcp.rs) 的 `tool_defs()` 数组字面量解析出 10 个工具的真实 schema，并核对本文 §2.3 的 10 个名称、
  参数 key、类型、`required` / `limit` 约束：10 个；顺序与 `tools/list` 一致：
  `atlas_get_project_map, atlas_get_dependency_graph, atlas_get_quality_passport, atlas_run_gate,
  atlas_generate_task_prompt, atlas_generate_fix_prompt, atlas_compile_structure, atlas_get_structure_policy,
  atlas_list_plans, atlas_list_rewrite_runs`。
- 实测到的 schema 摘要：`atlas_generate_task_prompt.required == ["goal"]`；`atlas_compile_structure.required == ["ops"]`；
  `atlas_list_rewrite_runs.limit` 为 `integer` / `minimum: 1` / `maximum: 50` / `default: 10`；
  `atlas_get_quality_passport` / `atlas_run_gate` 有 `runCommands: boolean` 与 `sarifFiles: array<string>`；
  `atlas_generate_fix_prompt` 有 `id: string` + `runCommands` + `sarifFiles`；其余 3 个无参工具为 `properties: {}` +
  `additionalProperties: false`；`atlas_generate_task_prompt` 未设置 `additionalProperties`（已在 §2.3 注明）。

### 7.2 文件解析与链接

- JSON：`examples/integrations/mcp.json`、`examples/integrations/mcp.windows.json` 用 `json.load` 解析通过；含 `mcpServers.autoatlas`
  的 `command` + `args: ["mcp","--root", ...]`。
- YAML：`examples/integrations/github-action.yml`、`examples/integrations/quality.strict.yaml`、`examples/workflows/ai-pr-guardian.yml`
  用 PyYAML 6.0 `safe_load` 解析通过；示例 workflow 的 `permissions.contents: read`、`with.args: gate --quiet`、
  `with.path: .`、`uses: APImonO/AutoAtlas@v0.3.0-preview` 已核对。
- Markdown：本文所有相对链接（含代码外链）用脚本检查目标存在；本仓库其余文档未被本任务修改。

### 7.3 MCP raw stdio 冒烟（debug 构建）

- 用 Python `subprocess` 喂 `initialize` + `notifications/initialized` + `tools/list` + 三个只读调用
  （`atlas_list_plans`、`atlas_list_rewrite_runs(limit=5)`、`atlas_get_structure_policy`）到一个空的临时 root：
  进程 exit 0、stderr 0 字节；**5 行响应**（通知无响应）；`serverInfo = {"name":"autoatlas","version":"0.3.0"}`；
  `tools/list` 返回 **10** 个不重复工具；三个只读调用 `isError=false`，`list_plans`/`list_rewrite_runs` 的 text 为 `[]`，
  `get_structure_policy` 返回默认空策略；之后临时 root 仍为空（只读工具不创建 `.autoatlas`）。
- PowerShell 5.1 管道同样实跑：`$req | & <atlas.exe> mcp --root <temp>` 输出 2 行（initialize + tools/list），
  `ConvertFrom-Json` 得到 `tools.Count == 10`。

### 7.4 `atlas link` 临时 root 冒烟

- 在新建的临时 root 上（不动仓库根）：`atlas link <root> --dry-run --json` → exit 0、root 仍为空、三项
  `would-create`；`atlas link <root> --check` → exit 1；`atlas link <root>` → exit 0、三个目标创建（各 2309 字节、各含 1 个
  BEGIN / 1 个 END 标记）；`atlas link <root> --check --json` → exit 0、三项 `unchanged`；`--dry-run --check` 同给 → exit 2。

### 7.5 strict 模式冒烟（临时仓库，`quality.strict.yaml` 模板）

- 把 `examples/integrations/quality.strict.yaml` 复制为临时仓库的 `.autoatlas/quality.yaml` + 一个干净 `.py` 文件：
  - `atlas gate <root> --quiet`（不带 `--run-commands`）→ exit 1，`assessment.json` 的 verdict `UNKNOWN`、blocking 0、
    `evidenceComplete=false`、`missingRequired=["unit-tests"]`（`atlas audit --json` 同样 `UNKNOWN`/exit 1，因为 audit 不跑 commands）；
  - `atlas gate <root> --quiet --run-commands`（占位命令）→ exit 1，verdict `BLOCKED`、blocking 1、ruleId `command.unit-tests`、
    `evidenceComplete=true`；
  - 把命令临时换成会通过的 `python -c "import sys; sys.exit(0)"`：不带 `--run-commands` 仍 `UNKNOWN`/exit 1；带
    `--run-commands` → exit 0（PASS）；换成 `python -c "import sys; sys.exit(3)"` + `--run-commands` → exit 1（BLOCKED）。
- 结论：strict 模板 fail closed；只有真实执行 required 命令才会通过；**实际使用前必须把占位命令换成你仓库的真实测试命令**。

### 7.6 未实测清单（⚠）

- **真实 MCP 客户端**（Claude Code / Claude Desktop / Cursor / Cline / VS Code / 其他）：没有握手、工具发现、渲染、权限提示或超时实测；
  配置文件位置 / 字段可能随客户端版本变化。
- **GitHub 托管 runner**：`action.yml` 的下载 / `cargo build` / toolchain 安装 / 退出码传播；`github-action.yml` 与
  `ai-pr-guardian.yml` 的实际运行；`actions/checkout@v4`、`upload-sarif@v3`、`gh pr comment` 的实际调用；code scanning 接收；
  fork / Dependabot token 降级；required check / branch protection；concurrency；`workflow` scope 推送。
- **Release**：本次没有重新从 GitHub 下载 zip 或核对 SHA-256；发布事实来自 `docs/launch/LAUNCH_PLAN.md` §执行状态。
- **Linux / macOS**：`atlas link`、完整 CLI、`atlas mcp` 未在 Linux / macOS 真机验证（本文实跑都在 Windows）；Action 目标
  `ubuntu-latest` 也未在托管 runner 验证；`atlas.exe` 的 Windows runner 分支未验证。
- **客户端加载规则**：Cursor 是否自动加载 `.cursor/rules/autoatlas.mdc` 的普通 Markdown 托管块没有验证；`AGENTS.md` / `CLAUDE.md`
  的读取方式由各客户端决定。
- **全量测试**：本文没有重跑全部 `cargo test`；项目文档记录为 **267 passed / 0 failed**（[`docs/TRUST_BENCHMARKS.md`](TRUST_BENCHMARKS.md)、
  [`plan.md`](../plan.md)）。本文只做了上述 §7.3–§7.5 的本地冒烟。
- **真实 agent / Auto Rewrite 端到端**：没有真实 Claude Code / Codex 等 agent 录制（只有 Node 假 agent 测试）；见
  [`AUTO_REWRITE.md`](AUTO_REWRITE.md) 与 [`plan.md`](../plan.md) T1-3。本文不涉及 Auto Rewrite 的 agent 配置。

---

## 8. 相关文件速查

| 文件 | 用途 |
|---|---|
| [`examples/integrations/mcp.json`](../examples/integrations/mcp.json) · [`mcp.windows.json`](../examples/integrations/mcp.windows.json) | MCP `mcpServers` 片段（POSIX / Windows 占位） |
| [`examples/integrations/github-action.yml`](../examples/integrations/github-action.yml) | 消费仓库的 AutoAtlas Gate workflow 示例（⚠ 未托管 runner 实测） |
| [`examples/integrations/quality.strict.yaml`](../examples/integrations/quality.strict.yaml) | strict 证据模式配置模板（占位命令会失败，需替换） |
| [`examples/workflows/ai-pr-guardian.yml`](../examples/workflows/ai-pr-guardian.yml) | AI-PR Guardian Bot PR workflow 示例（⚠ 未托管 runner 实测） |
| [`docs/MCP_TOOLS.md`](MCP_TOOLS.md) | 10 个 MCP 工具完整字段 / 返回 / 边界（实现：`src/mcp.rs`） |
| [`docs/ATLAS_LINK.md`](ATLAS_LINK.md) | `atlas link` 托管块 / 编码 / 字节保留 / `--check`（实现：`src/link.rs`） |
| [`docs/CI_AND_IDE.md`](CI_AND_IDE.md) | CI / Action / SARIF / pre-commit / MCP / IDE 的旧版详细记录 |
| [`docs/AI_PR_GUARDIAN.md`](AI_PR_GUARDIAN.md) | Guardian 场景、权限、安全边界与未验证项 |
| [`docs/QUALITY_GATES.md`](QUALITY_GATES.md) | `verification.strict` 真值表、coverage、限制 |
| [`docs/TRUST_BENCHMARKS.md`](TRUST_BENCHMARKS.md) | 本地测试 / 手测证据（非第三方 benchmark） |
| [`docs/launch/LAUNCH_PLAN.md`](launch/LAUNCH_PLAN.md) | 发布状态（公开仓库、Release、CI workflow 未推的 ⚠ 记录） |
| [`README.md`](../README.md) | 5 分钟快速开始、CLI、Studio、全部功能说明 |
