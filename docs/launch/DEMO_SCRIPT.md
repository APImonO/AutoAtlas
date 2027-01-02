# 5 分钟演示脚本（本地可复现）

> 用于录制/直播/截图。命令都在源码仓库根（或把 `atlas` 换成 Release 解包后的 `atlas.exe`）。仅展示已验证能力；未测项不要口播成已验证。

## 0. 准备（画外）
- Windows x64；Rust 1.101 GNU 工具链（源码构建）；Node（本演示里 `badge` 不需要 Node，仅 `--run-commands` 示例需要 Node）。
- 在源码仓库根：`cargo build --release`（首次几分钟）。
- 建议先把 `examples/polyglot-demo` 复制到临时目录，避免演示改写 demo（audit/gate 会更新 `.autoatlas` artifacts）。

```powershell
$atlas = ".\target\release\atlas.exe"
$demo = Join-Path $env:TEMP "atlas-demo-5min"
Copy-Item .\examples\polyglot-demo $demo -Recurse -Force
```

## 1. 零配置入口（30 秒）
```powershell
& $atlas audit $demo
# 预期：Verdict: BLOCKED；blocking: 8 advisory: 1 cycles: 4 boundary: 4 ...；exit 1
"exit=$LASTEXITCODE"
```
口播：不写配置，一条命令就有一份可读 verdict；exit code 和 gate 相同。

## 2. 可分享徽章（30 秒）
```powershell
& $atlas badge $demo --out "$env:TEMP\atlas-demo-badge.svg"
& $atlas audit $demo --json > "$env:TEMP\atlas-audit.json"
& $atlas badge --from-json "$env:TEMP\atlas-audit.json" --out "$env:TEMP\atlas-demo-badge2.svg"
# 两次 SVG 字节相同（SHA256 相等）；badge 成功退出 0（即使 BLOCKED），它不是门禁
```

## 3. Gate 说真话（strict）（1 分钟）
```powershell
# 临时建立一个 clean 项目 + strict 配置
$clean = Join-Path $env:TEMP "atlas-clean-strict"
New-Item -ItemType Directory -Path (Join-Path $clean "src"),(Join-Path $clean ".autoatlas") -Force | Out-Null
Set-Content (Join-Path $clean "src\app.js") "export function add(a,b){return a+b;}`n"
@'
schemaVersion: "0.2"
verification:
  strict: true
commands:
  - id: unit
    command: "node -e \"process.exit(0)\""
    timeoutSecs: 30
    required: true
    dimension: test-strength
'@ | Set-Content (Join-Path $clean ".autoatlas\quality.yaml") -Encoding UTF8

& $atlas gate $clean --quiet; "no-run exit=$LASTEXITCODE"       # 1 (UNKNOWN; evidence missing)
& $atlas assess $clean --json | ConvertFrom-Json | Select-Object verdict,verification
& $atlas gate $clean --run-commands --quiet; "run exit=$LASTEXITCODE"  # 0 (PASS)
```
口播：clean + 没跑 required 证据 → UNKNOWN，不是假 PASS。这是 opt-in（默认 strict=false）。

## 4. Auto Rewrite / Trust Guard（可选，2 分钟；用假 agent 不连模型）
- 用 `tests/rewrite.rs` 的夹具或一个 2 文件循环 fixture；`--agent-cmd` 用 Node 假 agent 按 prompt 改文件。
- 展示一次 `atlas rewrite . --agent-cmd "<node script>" --max-attempts 2 --run-commands --id demo-1`；读 `run.json` 的 `status` / `trust`。
- 反向：让假 agent 改 `.autoatlas/quality.yaml` → `status=violation` / `policyViolations` / exit 1，不是 passed。
- 口播：没有内置 LLM；真实 Claude Code/Codex 未测。用你自己的 agent CLI；信任护栏不是 OS 沙箱。

## 5. Studio 桌面（可选，1 分钟）
```powershell
# 源码 debug：desktop\target\debug\autoatlas-desktop.exe；或 Release 解包后的 autoatlas-desktop.exe
& .\desktop\target\debug\autoatlas-desktop.exe $demo
```
- 展示文件编辑：改一行 → Ctrl+S → dirty 消失；外部改盘再保存 → 409 冲突框；重载/覆盖；历史版本恢复。
- 结构画布：编译计划；`planHash` 归档。
- 截图见 `studio/screenshots/24-conflict-dialog.png`、`26-history-dialog.png`、`28-search-replace.png`。
- 口播：Windows preview，未签名；安装包/单实例未做。

## 6. 收尾（30 秒）
- 链接：源 <https://github.com/APImonO/AutoAtlas> · 下载 <https://github.com/APImonO/AutoAtlas-releases/releases>
- 诚实边界：Windows 本机 291 测试；GitHub-hosted 三 job 通过（ubuntu `build-test` 290、windows `windows-smoke` 291、`docs-check` 5/5）；无真实 LLM E2E；Guardian / 消费方 Action 与 MCP 客户端未实测；Apache-2.0。
- 行动：`atlas audit <你的仓库>`，把最烦的误报/最缺的证据发 issue。
