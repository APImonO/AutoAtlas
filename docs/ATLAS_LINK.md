# AutoAtlas Link：`atlas link` 托管块（AGENTS.md / CLAUDE.md / .cursor/rules/autoatlas.mdc）

> 适用：本仓库当前工作树（CLI `atlas` 0.3.0，2026-12-31）。
> 实现：[`src/link.rs`](../src/link.rs)；测试：[`tests/link.rs`](../tests/link.rs)；
> canonical 块：[`examples/harness/AGENTS.atlas.md`](../examples/harness/AGENTS.atlas.md)。
> 旧脚本 [`scripts/atlas-link.ps1`](../scripts/atlas-link.ps1) / [`scripts/atlas-link.sh`](../scripts/atlas-link.sh)
> 保留不动；它们与 CLI 共用同一份块文本（见 §8）。

`atlas link` 把一个 AutoAtlas **托管块**写入（或更新到）仓库根下的三个 harness 指令文件。
行内内容（块外）逐字节保留；重复运行是幂等的；`--check` 可供 CI 判断托管块是否过期。

---

## 1. 三个目标

目标路径相对同一个 root，固定且只有三个（顺序即输出/规划顺序）：

| 相对路径 | 用途 |
|---|---|
| `AGENTS.md` | Codex 等通用 coding agent 的项目指令 |
| `CLAUDE.md` | Claude Code 的项目说明 |
| `.cursor/rules/autoatlas.mdc` | Cursor 项目规则（普通 Markdown 托管块，不写 frontmatter） |

- 缺失的目标会被创建；缺失的父目录（如 `.cursor/rules/`）会一并创建。
- 只动这三个路径。不会扫描子目录、不会修改其它 `AGENTS.md`、`README.md`、CI、hook 或 `.gitignore`。
- root 必须**已经存在**且是目录；不存在的 root 不会被创建（exit 2）。

---

## 2. 用法

```text
atlas link [OPTIONS] [PATH]

Arguments:
  [PATH]  Repository root (default: current directory). The directory must already exist

Options:
      --root <DIR>  Repository root as a named option (same as PATH; mutually exclusive with it)
      --dry-run     Preview would-create / would-append / would-replace; write nothing; exit 0
      --check       CI mode: write nothing; exit 1 if any target would change, 0 when up to date, 2 on error
      --json        Print a JSON array of target results instead of the human-readable lines
  -h, --help        Print help
```

| 参数 | 行为 |
|---|---|
| `PATH` | 位置参数，默认 `"."`（调用时的当前目录）。相对于调用 cwd 解析。 |
| `--root <DIR>` | 与 `PATH` 等价的命名写法（为兼容旧脚本的使用习惯）；与 `PATH` **互斥**，同时给出是 usage error（exit 2）。 |
| `--dry-run` | 只读预览。逐目标打印 `would-create` / `would-append` / `would-replace` / `unchanged`；不创建任何文件或目录；**即使有待写改动也 exit 0**。 |
| `--check` | 只读 CI 检查。全部 `unchanged` → exit 0；任一目标 would change → exit 1；结构/编码/读取等错误 → exit 2。不写任何文件。 |
| `--json` | 把同样结果输出为 JSON 数组（§4）；退出码不变。可与 `--dry-run` / `--check` 组合。 |

`--dry-run` 与 `--check` **互斥**：同时给出由 clap 报 usage error，exit 2，不写任何文件。
flags 放在 `PATH` 前后都可以（`atlas link . --check` 与 `atlas link --check .` 等价）。

示例（Windows 可执行文件是 `target\debug\atlas.exe` 或 `target\release\atlas.exe`；Linux/macOS 是 `atlas`）：

```powershell
# 预览（不写）；显式指定要写入的仓库根
.\target\debug\atlas.exe link D:\path\to\your-repo --dry-run

# 真正写入 / 更新三个托管文件
.\target\debug\atlas.exe link D:\path\to\your-repo

# CI：检查是否已是最新（exit 0 最新；1 过期；2 错误）
.\target\debug\atlas.exe link D:\path\to\your-repo --check

# 命名写法（等价于位置参数；不能同时再给 PATH）
.\target\debug\atlas.exe link --root D:\path\to\your-repo
```

```bash
# Linux / macOS / Git Bash
cargo run --quiet -- link /path/to/your-repo --dry-run
cargo run --quiet -- link /path/to/your-repo
cargo run --quiet -- link /path/to/your-repo --check
```

> 本仓库自身的构建 / 测试 / 安装**不会自动**运行 `atlas link`。只有显式运行该子命令才会写文件；
> 不传 `PATH`/`--root` 时默认是**调用时的当前目录**——如果不确定 cwd，请总是显式传目标仓库。
> 本次交付没有在 AutoAtlas 仓库根运行它（没有在仓库根生成 `AGENTS.md` / `CLAUDE.md` / `.cursor/`）。

---

## 3. 退出码与人读输出

| 退出码 | 含义 |
|---|---|
| `0` | 默认写入成功（即使全部已是最新）；`--dry-run` 的任何正常预览；`--check` 且三个目标全部 `unchanged`。 |
| `1` | **仅** `--check`：至少一个目标 would change（托管块过期 / 目标缺失 / 需要追加）。不是崩溃，也不是结构错误。 |
| `2` | 用法错误（未知参数、互斥参数）、root 不存在/不是目录、目标读取/编码/父路径错误、托管标记结构错误、写入失败。**2 不是通过**。 |

人读模式每个目标一行：`<status>\t<rel>`（`status` 与 `rel` 之间是一个 Tab），最后一行是 `summary: ...`。

- 默认写入模式的状态词：`created`、`appended`、`replaced`、`unchanged`。
- `--dry-run` / `--check` 的预览状态词：`would-create`、`would-append`、`would-replace`、`unchanged`。

默认写入（全新 root）：

```text
created	AGENTS.md
created	CLAUDE.md
created	.cursor/rules/autoatlas.mdc
summary: 3 created, 0 appended, 0 replaced, 0 unchanged
```

`--dry-run`（全新 root，exit 0，root 保持为空）：

```text
would-create	AGENTS.md
would-create	CLAUDE.md
would-create	.cursor/rules/autoatlas.mdc
summary: 3 would change, 0 unchanged (dry run; nothing written)
```

`--check`（全新 root，exit 1，什么都没写）：

```text
would-create	AGENTS.md
would-create	CLAUDE.md
would-create	.cursor/rules/autoatlas.mdc
summary: 3 would change, 0 unchanged (check mode; nothing written; out of date)
```

`--check`（已全部是最新，exit 0）：

```text
unchanged	AGENTS.md
unchanged	CLAUDE.md
unchanged	.cursor/rules/autoatlas.mdc
summary: all 3 targets unchanged (check mode; up to date)
```

结构错误（例如只有 BEGIN、没有 END；exit 2；错误行与 summary 在 **stderr**，stdout 为空）：

```text
error	AGENTS.md: found 1 BEGIN marker(s) without a matching END marker; fix the markers manually
summary: aborted; no files were written (1 target error(s))
```

成功路径的逐目标行、summary 在 stdout；错误路径的 `error` 行、回滚信息、summary 在 stderr。

---

## 4. `--json` 输出

`--json` 时 stdout 只输出一个 pretty-printed 的 JSON 数组（不再打印人读行 / summary）；退出码规则不变。

- 正常规划（写入 / `--dry-run` / `--check`）：三个目标各一项，顺序固定。
- 规划错误：每个出错的目的一项（`status` / `action` 为 `error`，`error` 为消息，`changed: false`）。
- root 级错误（如 root 不存在）：单元素数组，`path` 为 `null`，其余同上。
- 写入失败：单元素错误数组；消息包含失败目标与回滚是否完整（`rollback incomplete: ...`）。

每个成功项字段：

| 字段 | 类型 | 值 |
|---|---|---|
| `path` | string \| null | 相对目标路径（root 级错误为 `null`） |
| `status` | string | 默认：`created` / `appended` / `replaced` / `unchanged`；预览：`would-create` / `would-append` / `would-replace` / `unchanged`；错误：`error` |
| `action` | string | 操作动词：`create` / `append` / `replace` / `none` / `error`（不随预览改变时态） |
| `changed` | bool | 该目标是否（会）被改动；`unchanged` 与错误为 `false` |
| `error` | string，仅错误项 | 错误消息；成功项没有这个键 |

示例（`atlas link <root> --dry-run --json`，节选一项；实际总是三个元素）：

```json
[
  {
    "path": "AGENTS.md",
    "status": "would-create",
    "action": "create",
    "changed": true
  }
]
```

`--check --json` 在过期时仍是 exit 1，在最新时 exit 0；脚本应以退出码为准（例如 `jq -e 'all(.changed == false)'` 可作为二次断言，但不能替代退出码）。

---

## 5. 托管块与 canonical 文本

canonical 块是 [`examples/harness/AGENTS.atlas.md`](../examples/harness/AGENTS.atlas.md)。
[`src/link.rs`](../src/link.rs) 用 `include_str!("../examples/harness/AGENTS.atlas.md")` 在编译期嵌入它，
模块内**没有第二份块文本**；根测试会断言嵌入内容与磁盘上的快照逐字节相等。

块由两行精确的 HTML 注释包裹（Markdown 中不渲染）：

```html
<!-- BEGIN AutoAtlas managed block -->
... 规则内容 ...
<!-- END AutoAtlas managed block -->
```

当前快照是 23 行 / 2309 字节、LF 结尾（无 BOM、末尾恰有一个 `\n`）。全新目标文件的内容与快照**完全相同**
（不是「再加一层标记」：快照本身已经是完整块，不会重复 BEGIN/END）。

### 5.1 标记规则（严格）

一个文件要被视为「有托管块」，必须同时满足：

1. `<!-- BEGIN AutoAtlas managed block -->` 与 `<!-- END AutoAtlas managed block -->` 各**恰好出现一次**（全文、逐字匹配）；
2. BEGIN 在 END 之前；
3. 每个标记**各占一行**：行首就是 `<`（不能有缩进），标记结束后只能是 LF、CRLF 或 EOF（不能有尾随空格或其它文字）；
4. 行尾仅支持 LF / CRLF。纯 CR（旧 Mac）行尾里出现的标记不算合法标记。

任何一条不满足（重复的完整块、两个 BEGIN、只有 BEGIN / 只有 END、END 在 BEGIN 前、行内标记、缩进、尾随空格等）
都是**结构错误**：该文件不改，整次命令 exit 2；规划阶段就失败，所以其它目标也不会被写（§7）。
帮助信息里的 `found N BEGIN / M END marker(s)` 会给出实际计数。

> 标记文本在整份文件里是保留的。如果普通正文 / 代码围栏里也出现这两个标记字符串（哪怕不是想要托管块），
> 也会被当作 marker 计数并报结构错误——请改写正文里的示例，或手工修复。

### 5.2 块的范围与 EOF 换行

**块范围 = 从 BEGIN 标记的第一个字节，到 END 标记的最后一个字节**（不含两端之外的任何换行）。

- END 之后的那一个行尾（`\n` / `\r\n`），以及其后的空行、正文，都属于块外，替换时逐字节保留。
- 因此：原文件在 END 之后**没有**换行（END 就是 EOF）→ 替换后仍然没有 EOF 换行；原文件 END 后有换行或空行 → 原样保留。
  这与旧脚本的语义一致：不在块外凭空增删换行。
- 新建的目标、以及「向无块文件追加」的结果，都以一个换行结尾（见 §6）。

---

## 6. 状态、追加分隔与换行风格

规划阶段会先解码原文件，再计算「如果不是 unchanged 会写入的字节」。四种状态：

| 状态（默认 / 预览） | 何时 | 结果 |
|---|---|---|
| `created` / `would-create` | 目标不存在 | 创建父目录；写 `canonical 块 + \n`：UTF-8 **无 BOM**、LF，内容与示例快照逐字节相同。 |
| `appended` / `would-append` | 目标存在，但全文没有任何 BEGIN/END 标记文本 | 保留原内容（编码与 BOM 不变），在末尾追加块；块使用该文件的换行风格（见下），结果以换行结尾。**已存在的空文件也算 appended**（不是 created），字节结果与新建相同（但保留它原有的 BOM，如果有）。 |
| `replaced` / `would-replace` | 目标存在，且恰有一个合法块，但块内字节/块换行与 canonical 规划结果不同 | 只把 `[BEGIN 首字节, END 末字节]` 这一段换成 canonical 块（块内 LF 转成该文件的换行风格）；块外原样。 |
| `unchanged` / `unchanged` | 规划后的完整文本（再按原编码写回）与原文件字节完全相同 | **不写文件**（不重写、不更新 mtime）。第二次运行应全部 unchanged。 |

### 6.1 追加时恰好留一个空行

`existing` 为原文本（按解码后字符计），`nl` 为该文件使用的换行（见 §6.2）：

| `existing` 结尾 | 追加结果 |
|---|---|
| 空文件（0 字节 / 仅 BOM） | `块 + nl`（与新建文件同字节结果，保留原 BOM） |
| 已经以空行结尾（`\n\n` 或 `\r\n\r\n`） | `existing + 块 + nl`（不再多加空行） |
| 单个行尾 `\n`（或 `\r\n`） | `existing + nl + 块 + nl` |
| 没有结尾换行 | `existing + nl + nl + 块 + nl`（两个换行 = 一个空行） |

原内容永远是结果的前缀，逐字节不动；块内的行使用 `nl`。追加后文件以换行结尾。

### 6.2 换行风格

- 文件中（解码后）**出现任意 `\r\n`** → 托管块使用 CRLF；否则使用 LF。该规则与旧 PowerShell 脚本一致。
- 只转换**写入的托管块**；块外文本完全不改。混用行尾的文件：块外保留原样（可能仍是混用），块本身按上述规则选择。
- 替换时即使原块是 LF、其余文本含 CRLF，也会把块规范为 CRLF（`replaced`）；第二次运行即 unchanged。
- 新文件固定 LF；追加到无换行文件/空文件时固定 LF。

### 6.3 幂等

- 同一 root 连续运行两次：第二次三个目标全部 `unchanged`，字节不变。
- 测试里在首次写入后把三个文件设为只读再运行默认写入：仍然 exit 0 且全部 `unchanged`——证明 unchanged 路径确实没有尝试写文件。
- 替换后再运行：块外字节保留，第二次必为 `unchanged`（含 BOM + CRLF、UTF-16 LE/BE 情形）。

---

## 7. 编码、保留与全有或全无

### 7.1 支持的编码（已有文件）

| 输入 | 读取 | 写回 |
|---|---|---|
| UTF-8 无 BOM | 严格 UTF-8 解码；不允许 NUL 字节 | UTF-8 无 BOM；块外文本不修改 |
| UTF-8 **带 BOM**（`EF BB BF`） | 去 BOM 后严格解码；不允许 NUL | 原样保留**一个** UTF-8 BOM，再写正文 |
| UTF-16 LE **带 BOM**（`FF FE`） | 按 UTF-16LE 严格解码（含代理对） | 写回 `FF FE` + UTF-16LE；BOM 不丢、不重复 |
| UTF-16 BE **带 BOM**（`FE FF`） | 按 UTF-16BE 严格解码 | 写回 `FE FF` + UTF-16BE |

- **BOM 保留**：已有文件原来有 BOM 就保留同一个 BOM；原来没有就不添加。新文件永远是 UTF-8 无 BOM。
- 块外是原文本的不可变切片；对合法编码的文本，重新编码是无损的。测试对 UTF-8、UTF-8 BOM、UTF-16 LE/BE 的
  追加/替换后字节做了逐字节断言。
- UTF-16 仅支持**带 BOM** 的文件。BOM-less UTF-16 通常按无效 UTF-8 或「UTF-8 文本里含 NUL」被拒绝；
  请先转为 UTF-8 再重试。

### 7.2 被拒绝的输入（exit 2，任何文件都不写）

- 非法 UTF-8 且无 UTF-16 BOM（包括 GBK 等其它编码、损坏的 UTF-8）。
- UTF-32 LE (`FF FE 00 00`) / UTF-32 BE (`00 00 FE FF`) BOM。
- UTF-16 数据在 BOM 后有奇数个字节，或含未配对代理项（无效 UTF-16）。
- UTF-8 解码结果含 NUL 字节（很可能是无 BOM 的 UTF-16 或二进制）。
- 目标本身是目录、目标不可读、父路径被同名文件占住（例如 `.cursor` 是文件）等。
- root 不存在或不是目录。

错误行形如 `error\t<rel>: <message>`（stderr）。同一轮里如果多个目标各自出错，会全部列出；**任何一个错误都使整次运行不写任何目标**。

### 7.3 全有或全无（规划 → 应用）

`atlas link` 分两阶段：

1. **先规划全部三个目标**：读取、解码、校验标记、检查父路径可创建性、算出每个目标的新字节。期间**绝不写盘**。
2. 只有三个目标都规划成功，才进入应用阶段；只写状态为 `created` / `appended` / `replaced` 的目标。

因此：

- 例如 `AGENTS.md` 结构损坏、而 `CLAUDE.md` 有一个可替换的旧块、`.cursor/rules/autoatlas.mdc` 缺失：
  结果是 exit 2，`AGENTS.md` 不变、`CLAUDE.md` 不被替换、`.cursor` 不被创建。
- 反过来 `CLAUDE.md`（靠后的目标）出错时，靠前缺失的 `AGENTS.md` 也不会被提前创建。
- root 检查先于规划；root 不存在时直接 exit 2，不创建目录。

**应用阶段写失败**（例如权限不足 / 只读 / 磁盘问题）：

- 对本次已尝试写的目标按逆序做**尽力回滚**：原来存在的写回规划时读到的原始字节；原来缺失的删除文件。
- 回滚失败会逐条打印 `rollback-error\t<rel>: <error>`，summary 说明回滚不完整；无论回滚是否完全成功，退出码都是 2。
- 已创建的空目录（如 `.cursor/rules/`）**不会**在回滚时删除；回滚不是崩溃安全的事务，也不防并发写者。

> 没有跨文件锁、没有并发修改检测：规划后到写入前若别的进程改了目标，本次写入可能覆盖它。
> 没有文件系统级事务 / fsync 保证；该工具面向本地开发流程，不面向并发写入或断电安全。

---

## 8. 在 CI 里用 `--check`

`--check` 是只读的过期检查，适合作为 CI 的一步（不是自动修复）：

```yaml
# 示例：已经能调用 atlas 的 job（例如先在仓库内 cargo build 或安装 release 二进制）
- name: Check AutoAtlas managed blocks
  run: atlas link . --check
```

在没有全局 `atlas` 的仓库里，也可以直接用 cargo 运行（会编译）：

```yaml
- name: Check AutoAtlas managed blocks
  run: cargo run --quiet -- link . --check
```

- exit 0 = 三个托管块都是当前 canonical 版本，通过。
- exit 1 = 至少一个目标缺失 / 需追加 / 需替换（输出 `would-*`）——CI **失败**。修复：在本地运行 `atlas link .`（或 `atlas link <root>`），审阅 diff 后提交。
- exit 2 = 用法 / root / 编码 / 标记结构 / 读取错误——也**失败**；先按 stderr 修复问题（特别是损坏的标记或编码）。

提示：

- 不要用 `--dry-run` 当作门禁：它按设计永远 exit 0（包括有待写改动时）。门禁请用 `--check`。
- `atlas link .` 会写文件（本地修复用）；`--check` / `--dry-run` 不写。不要在 CI 里把两者串起来在同一 job 自动修复并提交——由人审阅 diff。
- `--json` 可与 `--check` 同用，把三个目标的状态作为数组输出；最终判断仍以退出码为准（1 vs 0 vs 2）。
- 本次交付**没有**把它加入本仓库的 `.github/workflows/ci.yml`，也没有安装 pre-commit / Git hook；以上只是使用示例。
  是否在某个 CI 加这一步由该仓库自行决定。本次也未改动 `scripts/pre-commit`。

---

## 9. 与 `scripts/atlas-link.*` 的关系

- **旧脚本保留不动**：[`scripts/atlas-link.ps1`](../scripts/atlas-link.ps1)（PowerShell 5.1+）与
  [`scripts/atlas-link.sh`](../scripts/atlas-link.sh)（bash）仍是可用入口；本次没有修改它们，也没有修改它们的测试脚本。
- **新入口**：`atlas link` 是核心 CLI 的正式子命令（[`src/main.rs`](../src/main.rs) → [`src/link.rs`](../src/link.rs)），
  使用同一份 canonical 块快照 [`examples/harness/AGENTS.atlas.md`](../examples/harness/AGENTS.atlas.md)、同一对标记、同样三个目标。
- 旧 PowerShell 回归脚本 `scripts/test-atlas-link.ps1` 仍通过：**58 assertions / 10 scenarios**。它断言 PowerShell 脚本生成的字节等于快照；
  `tests/link.rs` 同时断言 CLI 新建的文件字节等于同一快照。
- canonical 块正文里有一行写着「由 `scripts/atlas-link.ps1` / `scripts/atlas-link.sh` 生成与更新」——因为快照是共用的且本次不改示例，CLI 原样使用它，没有改写这句。两个入口的写入能力彼此独立。

行为差异（选择哪个由你决定）：

| 方面 | 旧脚本（PowerShell / bash） | `atlas link` CLI |
|---|---|---|
| 调用 | `-Root` / `--root`；`-WhatIf` / `--what-if` | `PATH` 或 `--root`；`--dry-run`；`--check`；`--json` |
| 状态词 | `create` / `update` / `unchanged` | `created` / `appended` / `replaced` / `unchanged`（预览 `would-*`） |
| 失败模型 | 逐目标独立：某目标失败不阻止其它目标继续，最后以非零退出 | **先规划全部**：任何目标的规划错误都使整次不写（all-or-nothing）；写失败尽力回滚 |
| 过期检查 | 无 `--check`（`-WhatIf` 只看预览，不提供 gate 退出码） | 有 `--check`（0 / 1 / 2）与 `--json` |
| 编码支持 | PowerShell：UTF-8 ±BOM、UTF-16 LE/BE BOM；bash：保留行尾 CR，按 UTF-8 处理 | UTF-8 ±BOM、UTF-16 LE/BE BOM；UTF-32/无 BOM UTF-16 明确拒绝 |
| 依赖 | PowerShell 5.1 或 bash + 文本工具 | 已构建的 `atlas` 二进制（Rust std，无额外运行时） |

如果以后要修改托管块正文：规范快照在 `examples/harness/AGENTS.atlas.md`（本次不改）。两个脚本各自内嵌了一份相同文本；
PowerShell 脚本有入库的回归测试（`scripts/test-atlas-link.ps1` 校验其生成字节等于快照），bash 脚本目前没有入库的自动测试
（此前只在临时目录人工验证，见 `docs/CI_AND_IDE.md` §7.3）。需要同时更新快照、两个脚本的文本与相关测试，然后重新构建 `atlas`
使 `include_str!` 重新嵌入。仅修改快照而不更新脚本会让二者分叉；仅修改脚本而不更新快照也会导致 CLI 与快照/脚本不一致。

---

## 10. 库接口（供仓库内调用）

[`src/link.rs`](../src/link.rs) 公开的最小接口（CLI 之外也可以在 Rust 内调用）：

```rust
pub use autoatlas::link::{run_link, LinkOptions, TARGETS, BEGIN_MARKER, END_MARKER, CANONICAL_BLOCK};

let code = run_link(
    std::path::Path::new("D:/path/to/repo"),
    &LinkOptions { dry_run: false, check: false, json: false },
);
// code: 0 / 1 / 2，语义与 CLI 退出码相同；报告已经打印到 stdout/stderr。
```

- `run_link(root: &Path, options: &LinkOptions) -> i32`；`root` 必须已存在且是目录，不会被创建。
- `LinkOptions { dry_run, check, json }`；`dry_run && check` 同时为 true 时，`run_link` 内部按预览 + `--check` 退出码处理
  （互斥是 CLI 参数层用 clap 强制的；库调用者请自行只设其一）。
- 常量：`TARGETS`（三目标，顺序固定）、`BEGIN_MARKER`、`END_MARKER`、`CANONICAL_BLOCK`（含末尾换行的快照文本）、
  `EXIT_OK` (0)、`EXIT_OUT_OF_DATE` (1)、`EXIT_ERROR` (2)。
- 其余规划/编码函数是模块私有实现细节，不属于稳定 API。

---

## 11. 限制

- **只有三个固定目标**（§1）。不读配置、不支持自定义目标路径、不递归查找其它指令文件、不生成 Cursor frontmatter，也不修改其它文件。
- **块文本编译期固化**：`include_str!` 把快照嵌进二进制；改 `examples/harness/AGENTS.atlas.md` 后需要重新 `cargo build`（且按 §9 同步脚本），
  二进制不会在运行时去找快照。
- **只支持一个托管块 / 文件**：不支持多个分段托管块；标记文本是保留的，正文中出现也会被计数并报错。
- **标记严格**：必须逐字匹配、各占一行、不能缩进/尾随空格；仅 LF / CRLF 行尾（纯 CR 不支持）。旧 PowerShell 对注释内部空白的容忍度不同，不能混用为容错依据。
- **编码范围**：UTF-8、UTF-8 BOM、带 BOM 的 UTF-16 LE/BE。不支持 UTF-32、无 BOM 的 UTF-16、GBK 等其它编码；
  这些会 exit 2 且不写任何目标（错误消息提示先转 UTF-8）。整文件读入内存，没有流式超大文件支持。
- **混用换行**：块外从不改写；块按「只要含 CRLF 就用 CRLF，否则 LF」选择，可能把本来 LF 的旧块规范成 CRLF（相对旧块是 replaced，随后 unchanged）。
  EOF 是否换行属于块外状态（§5.2）：在 END 就结束且无换行的文件里替换后也不会自动补 EOF 换行；新建/追加的结果一定有末尾换行。
- **失败回滚是尽力而为**：不是跨文件事务；不抗进程崩溃/断电；不删除已创建的空目录；回滚失败会报 `rollback-error`。写失败/回滚路径未做故障注入自动化测试（仅成功路径、规划错误、只读 unchanged 等有测试覆盖）。
- **无锁、无并发修改检测**：不防两个进程同时写同一 root，最后一次写生效；不处理符号链接、硬链接、ACL/只读属性等特殊情况（只读目标导致的写失败走 exit 2）。
- **不自动执行、不安装 hook**：构建/测试/安装不会触发写入；未安装 pre-commit / Git hook；未修改本仓库 CI workflow。
  不 `git add` / 不提交 / 不生成 PR。
- **验证平台**：本次只在 Windows 上实际运行（Rust 1.101 GNU 工具链）；代码只用 `std` 文件 API，预期 Linux/macOS 可用，但**未在 Linux/macOS 真机实测**。
  Cursor 是否自动加载 `.mdc` 里的普通 Markdown 托管块未验证（与旧脚本一样只写纯 Markdown 块）。

---

## 12. 本次验证记录（本地，2026-12-31）

环境：Windows；Rust 1.101.0 GNU；`cargo test` 使用仓库现有 toolchain。

| 检查 | 结果 |
|---|---|
| `cargo test --test link` | **19 passed; 0 failed; 0 ignored**（19 个集成测试，覆盖下文列点） |
| `cargo test`（全量） | **144 passed; 0 failed**（各测试二进制合计 144；其中 `tests/link.rs` 19 项） |
| 旧 PowerShell 脚本回归 `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/test-atlas-link.ps1` | **ALL PASS: 58 assertions in 10 scenarios**；脚本/快照本轮未改 |
| 对仓库根的运行 | **未运行** `atlas link` 于 AutoAtlas 仓库根；未生成根 `AGENTS.md` / `CLAUDE.md` / `.cursor/` |

测试数字说明：任务开始时的 baseline 是 118 tests；本任务新增 `tests/link.rs` **19** 项，即 118 + 19 应为 137。
全量运行时实际为 **144**，多出的 **7** 项来自本任务期间工作树中新增的 `tests/file_safety.rs`（7 tests，非本任务文件、未修改）；
全量输出其它套件为 125 项。以上均为当时工作树的实测通过数，而非估算。

`tests/link.rs` 覆盖：

- canonical 快照与 `include_str!` 嵌入逐字节一致、单个完整块、LF、单末尾换行；
- 全新 root 创建三目标与 `.cursor/rules` 父目录，内容等于快照、无 BOM、LF、marker 各 1；
- 默认 `PATH="."`（用 cwd 验证）；`--root` 别名；路径带空格与相对路径；`--root`+`PATH` 互斥 exit 2；
- 第二次运行全 unchanged、字节一致；把三文件设为只读后再跑默认写入仍 exit 0（证明 unchanged 不尝试写）；
- 已有内容无块：LF / CRLF / 无结尾换行三种追加结果与原始前缀逐字节保留；末尾本来就空行、空文件、单换行等分隔边界；
- 已有旧块替换：块前后字节逐字节保留、旧块内容消失、marker 不重复、再次运行 unchanged；
- END 在 EOF 无换行时保留无 EOF 换行；块后空行原样；EOF 换行状态不被凭空修改；
- UTF-8 BOM + CRLF（追加与替换；旧块 LF→块规范为 CRLF）；UTF-16 LE 替换 / UTF-16 BE 追加的 BOM+CRLF 往返；新目标仍 UTF-8 无 BOM LF；
- 非法 UTF-8、UTF-32 LE/BE BOM、奇数 UTF-16 字节、无效代理项、NUL 字节：AGENTS 报错 exit 2、其它目标不被替换/创建（含 2 个其它目标状态）；
- 10 种结构错误：重复完整块、只有 BEGIN/END、END 在 BEGIN 前、两个 BEGIN / 两个 END、行内 BEGIN/END、缩进、尾随空格 → exit 2 且三个目标全部不动；
- 靠后目标（CLAUDE.md）损坏时前面的 AGENTS.md 也不被创建；`--check` 遇结构错误是 exit 2 不是 1；
- 目标为目录、`.cursor` 是文件、`.cursor/rules` 是文件、root 缺失、root 是文件 → exit 2 且无副作用 / root 不被创建；
- `--dry-run`：全新 root 全 would-create 且 root 保持为空；混合状态 would-append/would-replace/unchanged，字节与目录项不变；
- `--check`：全新 exit 1 且不写；混合 exit 1 且不写；写入后 exit 0 且字节不变；
- `--dry-run --check` 互斥：exit 2 且不写；
- `--json`：dry-run / apply / check 的 path/status/action/changed 字段、错误项结构与无 error 键的成功项；错误时 stdout 仍为合法 JSON、exit 2 且不写。
