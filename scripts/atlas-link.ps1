#requires -Version 5.1
<#
.SYNOPSIS
    Install or update the AutoAtlas managed block in AGENTS.md, CLAUDE.md and
    .cursor/rules/autoatlas.mdc without touching any other content.

.DESCRIPTION
    AutoAtlas v0.2.1 has no `atlas link` subcommand. This repository script is
    the Auto Link helper: it writes one managed block (between the
    "BEGIN AutoAtlas managed block" / "END AutoAtlas managed block" HTML
    comments) to each target file.

    Behaviour per target file, under -Root only:
      * missing file            -> created (parent directories included)
      * file without the block  -> block appended at the end
      * file with the block     -> block replaced in place
      * file already up to date -> not rewritten

    Everything outside the markers is preserved. Existing files keep their
    encoding (UTF-8 with or without BOM, UTF-16 LE/BE with BOM) and newline
    style. Incomplete, duplicated or malformed markers abort that file without
    writing it. New files are written as UTF-8 (no BOM) with LF line endings.

    This script only ever touches the three target files under -Root. It never
    edits the AutoAtlas repository unless you point -Root at it yourself.

.PARAMETER Root
    Repository root whose AGENTS.md / CLAUDE.md / .cursor/rules/autoatlas.mdc
    should receive the managed block. Defaults to the current directory.
    The directory must already exist.

.EXAMPLE
    powershell -NoProfile -ExecutionPolicy Bypass -File scripts/atlas-link.ps1 -Root .

.EXAMPLE
    # Preview what would change; writes nothing.
    powershell -NoProfile -ExecutionPolicy Bypass -File scripts/atlas-link.ps1 -Root . -WhatIf

.NOTES
    Status: verified locally by scripts/test-atlas-link.ps1 in temporary
    directories (Windows PowerShell 5.1). Not run against this repository's
    own AGENTS.md / CLAUDE.md / .cursor files.
#>
[CmdletBinding(SupportsShouldProcess = $true)]
param(
    [Parameter(Position = 0)]
    [string]$Root = (Get-Location).Path
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$script:BeginMarker = '<!-- BEGIN AutoAtlas managed block -->'
$script:EndMarker = '<!-- END AutoAtlas managed block -->'
# One complete block, tolerating harmless whitespace inside the marker comments.
$script:MarkersPattern = '<!--\s*BEGIN AutoAtlas managed block\s*-->[\s\S]*?<!--\s*END AutoAtlas managed block\s*-->'
$script:Targets = @('AGENTS.md', 'CLAUDE.md', '.cursor/rules/autoatlas.mdc')

function Get-ManagedBlockText {
    param([string]$Newline)

    $raw = @'
<!-- BEGIN AutoAtlas managed block -->
## AutoAtlas：改码前先看图，改完必须过门禁

> 本段由 `scripts/atlas-link.ps1` / `scripts/atlas-link.sh` 生成与更新，请勿手工编辑块内内容；块外内容不受影响。

### 改码前（先看图，再改码）
- 先运行 `atlas analyze .`，读 `.autoatlas/project.map.json`、`.autoatlas/dependency.graph.json`、`.autoatlas/report.md`，确认模块边界与依赖方向。
- 用 `atlas prompt . --goal "<目标>" --module <模块>`（或 `--scope <glob>`）生成任务卡（`.autoatlas/tasks/`、`.autoatlas/prompts/`），按其中的 SCOPE / READ / INVARIANTS / DONE WHEN 约束修改。

### 改码后（用门禁验收）
- 运行 `atlas assess .` 更新质量护照（`.autoatlas/assessment.json`、`passport.md`、`assessment.sarif`）。
- 运行 `atlas gate . --quiet`：退出码 `0` 通过（可含 advisory），`1` 为 BLOCKED 或 UNKNOWN，`2` 为用法 / 执行错误。`2` 与 `UNKNOWN` 都不是通过。
- gate 失败时运行 `atlas fix-prompt . --print`，把 blocking findings 转成修复提示词，逐项修复后重跑 gate。
- 不要为了让门禁变绿而删除 / 跳过测试、放宽 `.autoatlas/quality.yaml`，或把新引入的问题直接 `atlas baseline set` 冻结掉；baseline 只用于经评审的存量债务。

### MCP（支持 MCP 的客户端）
- 启动：`atlas mcp --root <repo>`（stdio，newline-delimited JSON-RPC 2.0）。客户端配置示例：`examples/mcp-config.json`（按本机修改 command / args）。
- 可用工具：`atlas_get_project_map`、`atlas_get_dependency_graph`、`atlas_get_quality_passport`、`atlas_run_gate`、`atlas_generate_task_prompt`（必填 `goal`，可选 `modules` / `scopes` / `id`）、`atlas_generate_fix_prompt`（可选 `id`）。
- 这些工具会读取仓库，并写 `.autoatlas/` 下的报告 / 提示词产物；它们不修改源码，也不是 AI 执行器，不能代替实际修改与验证。

### 边界
- 默认情况下 AutoAtlas 只运行内置静态规则（循环依赖、架构边界、未解析导入、大文件、密钥等）；是否运行构建 / 测试等外部检查取决于当前版本与 `.autoatlas/quality.yaml` 的显式配置。`unknowns` 中的未测项不代表通过。
<!-- END AutoAtlas managed block -->
'@

    $lines = @($raw.TrimEnd("`r", "`n") -split "`r?`n")
    return ($lines -join $Newline)
}

function Read-TextFileInfo {
    param([string]$Path)

    $bytes = [System.IO.File]::ReadAllBytes($Path)

    if ($bytes.Length -ge 4 -and $bytes[0] -eq 0xFF -and $bytes[1] -eq 0xFE -and $bytes[2] -eq 0x00 -and $bytes[3] -eq 0x00) {
        throw 'UTF-32 LE is not supported; convert the file to UTF-8 first'
    }
    if ($bytes.Length -ge 4 -and $bytes[0] -eq 0x00 -and $bytes[1] -eq 0x00 -and $bytes[2] -eq 0xFE -and $bytes[3] -eq 0xFF) {
        throw 'UTF-32 BE is not supported; convert the file to UTF-8 first'
    }

    if ($bytes.Length -ge 3 -and $bytes[0] -eq 0xEF -and $bytes[1] -eq 0xBB -and $bytes[2] -eq 0xBF) {
        $strict = New-Object System.Text.UTF8Encoding($false, $true)
        $text = $strict.GetString($bytes, 3, $bytes.Length - 3)
        $writeEnc = New-Object System.Text.UTF8Encoding($true)
        return @{ Text = $text; WriteEncoding = $writeEnc }
    }
    if ($bytes.Length -ge 2 -and $bytes[0] -eq 0xFF -and $bytes[1] -eq 0xFE) {
        $strict = New-Object System.Text.UnicodeEncoding($false, $false, $true)
        $text = $strict.GetString($bytes, 2, $bytes.Length - 2)
        $writeEnc = New-Object System.Text.UnicodeEncoding($false, $true, $false)
        return @{ Text = $text; WriteEncoding = $writeEnc }
    }
    if ($bytes.Length -ge 2 -and $bytes[0] -eq 0xFE -and $bytes[1] -eq 0xFF) {
        $strict = New-Object System.Text.UnicodeEncoding($true, $false, $true)
        $text = $strict.GetString($bytes, 2, $bytes.Length - 2)
        $writeEnc = New-Object System.Text.UnicodeEncoding($true, $true, $false)
        return @{ Text = $text; WriteEncoding = $writeEnc }
    }

    $strict = New-Object System.Text.UTF8Encoding($false, $true)
    try {
        $text = $strict.GetString($bytes)
    } catch {
        throw 'file is not valid UTF-8 and has no UTF-16 BOM; convert it to UTF-8 first (file left untouched)'
    }
    return @{ Text = $text; WriteEncoding = (New-Object System.Text.UTF8Encoding($false)) }
}

$rootFull = [System.IO.Path]::GetFullPath($Root)
if (-not [System.IO.Directory]::Exists($rootFull)) {
    throw ("Root directory does not exist: {0}" -f $rootFull)
}

$failed = 0
foreach ($rel in $script:Targets) {
    $nativeRel = $rel -replace '/', [System.IO.Path]::DirectorySeparatorChar
    $full = [System.IO.Path]::Combine($rootFull, $nativeRel)

    try {
        if ([System.IO.Directory]::Exists($full)) {
            throw 'target is a directory, not a file'
        }

        $exists = [System.IO.File]::Exists($full)
        if ($exists) {
            $info = Read-TextFileInfo -Path $full
            $text = $info.Text
            $writeEnc = $info.WriteEncoding

            # Keep the existing file's newline style for the managed block.
            $nl = "`n"
            if ($text.Contains("`r`n")) {
                $nl = "`r`n"
            }
            $block = Get-ManagedBlockText -Newline $nl

            $found = [regex]::Matches($text, $script:MarkersPattern)
            if ($found.Count -gt 1) {
                throw ("found {0} AutoAtlas managed blocks; remove the extra blocks manually (file left untouched)" -f $found.Count)
            }

            if ($found.Count -eq 1) {
                $m = $found[0]
                $newText = $text.Substring(0, $m.Index) + $block + $text.Substring($m.Index + $m.Length)
                $action = 'update'
                if ($newText -ceq $text) {
                    $action = 'unchanged'
                }
            } else {
                if ($text.Contains($script:BeginMarker) -or $text.Contains($script:EndMarker)) {
                    throw 'found an incomplete or malformed AutoAtlas managed block; fix the markers manually (file left untouched)'
                }
                if ($text.Length -eq 0) {
                    $newText = $block + $nl
                } elseif ($text.EndsWith("`r`n`r`n") -or $text.EndsWith("`n`n")) {
                    # Already ends with a blank line: append the block directly.
                    $newText = $text + $block + $nl
                } elseif ($text.EndsWith("`n")) {
                    $newText = $text + $nl + $block + $nl
                } else {
                    $newText = $text + $nl + $nl + $block + $nl
                }
                $action = 'update'
            }
        } else {
            $writeEnc = New-Object System.Text.UTF8Encoding($false)
            $newText = (Get-ManagedBlockText -Newline "`n") + "`n"
            $action = 'create'
        }

        if ($action -eq 'unchanged') {
            Write-Host ("unchanged  {0}" -f $rel)
            continue
        }

        if ($PSCmdlet.ShouldProcess($rel, ("{0} AutoAtlas managed block" -f $action))) {
            $parent = [System.IO.Path]::GetDirectoryName($full)
            if ($parent -and -not [System.IO.Directory]::Exists($parent)) {
                [void][System.IO.Directory]::CreateDirectory($parent)
            }
            [System.IO.File]::WriteAllText($full, $newText, $writeEnc)
            Write-Host ("{0}  {1}" -f $action, $rel)
        }
    } catch {
        $failed++
        Write-Host ("error  {0}: {1}" -f $rel, $_.Exception.Message) -ForegroundColor Red
    }
}

if ($failed -gt 0) {
    throw ("atlas-link finished with {0} failed target(s); those targets were left untouched." -f $failed)
}
