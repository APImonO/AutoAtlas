# Harness 接入片段

这里是可以复制到消费仓库 / 编辑器里的最小接入片段。完整说明、限制与验证记录见
[`docs/CI_AND_IDE.md`](../../docs/CI_AND_IDE.md)。

| 文件 | 用途 |
|---|---|
| [`AGENTS.atlas.md`](AGENTS.atlas.md) | 托管块快照（与 `scripts/atlas-link.ps1` / `scripts/atlas-link.sh` 生成的内容一致）。可整段粘贴到 `AGENTS.md`、`CLAUDE.md` 或 `.cursor/rules/autoatlas.mdc`。 |
| [`tasks.json`](tasks.json) | VS Code 任务示例：复制为消费仓库的 `.vscode/tasks.json`。 |
| [`../../scripts/atlas-link.ps1`](../../scripts/atlas-link.ps1) | Windows PowerShell 5.1+：幂等写入 / 更新上述三个规则文件里的托管块（`-Root`、`-WhatIf`）。 |
| [`../../scripts/atlas-link.sh`](../../scripts/atlas-link.sh) | bash 版（Linux / macOS / Git Bash）。 |
| [`../../scripts/pre-commit`](../../scripts/pre-commit) | Git pre-commit hook 示例：运行 `atlas gate . --quiet`。 |
| [`../mcp-config.json`](../mcp-config.json) | MCP 客户端配置示例（stdio：`atlas mcp --root <repo>`）。 |

## 用法速记

```powershell
# 在 AutoAtlas 仓库里执行；把托管块写入另一个仓库（先预览再写入）
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/atlas-link.ps1 -Root D:\path\to\your-repo -WhatIf
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/atlas-link.ps1 -Root D:\path\to\your-repo
```

```bash
# Linux / macOS / Git Bash
scripts/atlas-link.sh --root /path/to/your-repo --what-if
scripts/atlas-link.sh --root /path/to/your-repo
```

```powershell
# VS Code：先构建 CLI，再复制任务到消费仓库
cargo build --release
Copy-Item examples\harness\tasks.json D:\path\to\your-repo\.vscode\tasks.json
```

```bash
# pre-commit hook（二选一）
cp scripts/pre-commit .git/hooks/pre-commit && chmod +x .git/hooks/pre-commit
git config core.hooksPath scripts
```

`tasks.json` 里的命令假定消费仓库根目录有 `target/release/atlas(.exe)`；如果 `atlas` 已在
`PATH` 上，把 `command` 改成 `atlas` 即可。它是纯任务运行器，不提供语言服务器、行内诊断或
IDE 扩展。

## 注意

- v0.2.1 的 CLI **没有** `atlas link`、`atlas hook install`、`atlas ci` 或 `atlas hook`
  子命令；规则写入与 hook 都是本目录 / `scripts/` 提供的脚本模板。
- `scripts/pre-commit` 执行的是 `atlas gate . --quiet`（当前工作树全量扫描）；没有
  `--staged` / `--fast` / diff-only 模式。
- `atlas mcp` 已用原始 stdio JSON-RPC 验证（6 个工具），但**未在具体 harness 客户端**里实测。
