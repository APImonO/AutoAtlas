#requires -Version 5.1
<#
.SYNOPSIS
    Temporary-directory regression test for scripts/atlas-link.ps1.

.DESCRIPTION
    Creates throw-away roots under the system temp directory and checks:
      * fresh root  -> all three files created with exactly one managed block
      * existing content (LF and CRLF files) is preserved; repeated runs are
        byte-for-byte idempotent and report "unchanged"
      * a stale block is replaced in place, preserving text before/after it
      * a file without a trailing newline still gets a clean block separation
      * -WhatIf writes nothing
      * duplicated blocks and non-UTF-8 files are refused and left untouched
      * a UTF-8 BOM is preserved
      * a relative -Root works and a missing -Root fails without creating it

    Nothing outside the generated temp directories is touched.

.EXAMPLE
    powershell -NoProfile -ExecutionPolicy Bypass -File scripts/test-atlas-link.ps1
#>
Set-StrictMode -Version Latest

$script:LinkScript = Join-Path $PSScriptRoot 'atlas-link.ps1'
$script:Checks = 0
$script:Scenarios = 0
$utf8NoBom = New-Object System.Text.UTF8Encoding($false)

function Assert-True {
    param([bool]$Condition, [string]$Message)
    $script:Checks++
    if (-not $Condition) { throw ("ASSERT FAILED: " + $Message) }
}

function Invoke-Link {
    param([string]$Root, [switch]$WhatIf)
    $linkArgs = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $script:LinkScript, '-Root', $Root)
    if ($WhatIf) { $linkArgs += '-WhatIf' }
    $lines = @(& powershell.exe @linkArgs 2>&1 | ForEach-Object { $_.ToString() })
    $code = $LASTEXITCODE
    return [pscustomobject]@{ Code = $code; Output = ($lines -join "`n") }
}

function Get-Sha256 {
    param([string]$Path)
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash
}

function Get-Text {
    param([string]$Path)
    return [System.IO.File]::ReadAllText($Path, $utf8NoBom)
}

function Get-BlockCount {
    param([string]$Text, [string]$Marker)
    return ([regex]::Matches($Text, [regex]::Escape($Marker))).Count
}

function New-Root {
    param([string]$Base, [string]$Name)
    $p = Join-Path $Base $Name
    [void][System.IO.Directory]::CreateDirectory($p)
    return $p
}

# Canonical block snapshot: examples/harness/AGENTS.atlas.md (LF, no BOM).
$ExpectedPath = Join-Path (Split-Path -Parent $PSScriptRoot) 'examples\harness\AGENTS.atlas.md'
$ExpectedBlock = (Get-Text $ExpectedPath) -replace "`r`n", "`n"
$ExpectedBlock = $ExpectedBlock.TrimEnd("`n")
$Begin = '<!-- BEGIN AutoAtlas managed block -->'
$End = '<!-- END AutoAtlas managed block -->'

$Base = Join-Path ([System.IO.Path]::GetTempPath()) ('autoatlas-link-test-' + [guid]::NewGuid().ToString('N'))
[void][System.IO.Directory]::CreateDirectory($Base)
$failed = $false

try {
    # ---------------------------------------------------------------- scenario 1
    $script:Scenarios++
    $r = New-Root $Base 'fresh'
    $res = Invoke-Link -Root $r
    Assert-True ($res.Code -eq 0) "fresh root: link exit code is $($res.Code)"
    foreach ($rel in @('AGENTS.md', 'CLAUDE.md', '.cursor\rules\autoatlas.mdc')) {
        $f = Join-Path $r $rel
        Assert-True ([System.IO.File]::Exists($f)) "fresh root: $rel was created"
        $t = Get-Text $f
        Assert-True ((Get-BlockCount $t $Begin) -eq 1) "fresh root: $rel has one BEGIN marker"
        Assert-True ((Get-BlockCount $t $End) -eq 1) "fresh root: $rel has one END marker"
        Assert-True ($t -ceq ($ExpectedBlock + "`n")) "fresh root: $rel equals the canonical block snapshot (LF)"
        Assert-True (-not $t.Contains("`r")) "fresh root: $rel uses LF only"
    }
    $res2 = Invoke-Link -Root $r
    Assert-True ($res2.Code -eq 0) 'fresh root: second run exit code is 0'
    Assert-True ($res2.Output.Contains('unchanged')) 'fresh root: second run reports unchanged'
    Assert-True ((Get-BlockCount (Get-Text (Join-Path $r 'AGENTS.md')) $Begin) -eq 1) 'fresh root: second run keeps one BEGIN marker'

    # ---------------------------------------------------------------- scenario 2
    $script:Scenarios++
    $r = New-Root $Base 'existing'
    $origAgents = "# My Agents`n`n- custom rule alpha: keep this exactly`n"
    $origClaude = "# Claude notes`r`n`r`n- custom rule beta: keep CRLF`r`n"
    [System.IO.File]::WriteAllText((Join-Path $r 'AGENTS.md'), $origAgents, $utf8NoBom)
    [System.IO.File]::WriteAllText((Join-Path $r 'CLAUDE.md'), $origClaude, $utf8NoBom)
    $res = Invoke-Link -Root $r
    Assert-True ($res.Code -eq 0) "existing root: link exit code is $($res.Code)"
    $a = Get-Text (Join-Path $r 'AGENTS.md')
    Assert-True ($a.StartsWith($origAgents)) 'existing AGENTS.md: original LF prefix preserved byte-for-byte'
    Assert-True ((Get-BlockCount $a $Begin) -eq 1) 'existing AGENTS.md: exactly one BEGIN after append'
    Assert-True ($a -ceq ($origAgents + "`n" + $ExpectedBlock + "`n")) 'existing AGENTS.md: original + blank line + block'
    $c = Get-Text (Join-Path $r 'CLAUDE.md')
    Assert-True ($c.StartsWith($origClaude)) 'existing CLAUDE.md: original CRLF prefix preserved'
    Assert-True ($c -ceq ($origClaude + "`r`n" + ($ExpectedBlock -replace "`n", "`r`n") + "`r`n")) 'existing CLAUDE.md: CRLF block appended with CRLF'
    Assert-True ([System.IO.File]::Exists((Join-Path $r '.cursor\rules\autoatlas.mdc'))) 'existing root: missing cursor rule created'
    $shaBefore = @{}
    foreach ($rel in @('AGENTS.md', 'CLAUDE.md', '.cursor\rules\autoatlas.mdc')) {
        $shaBefore[$rel] = Get-Sha256 (Join-Path $r $rel)
    }
    $res2 = Invoke-Link -Root $r
    Assert-True ($res2.Code -eq 0) 'existing root: second run exit code is 0'
    Assert-True ((Get-BlockCount $res2.Output 'unchanged') -eq 3) 'existing root: second run reports all three unchanged'
    foreach ($rel in @('AGENTS.md', 'CLAUDE.md', '.cursor\rules\autoatlas.mdc')) {
        Assert-True ((Get-Sha256 (Join-Path $r $rel)) -eq $shaBefore[$rel]) "existing root: $rel is byte-identical after re-run"
    }

    # ---------------------------------------------------------------- scenario 3
    $script:Scenarios++
    $r = New-Root $Base 'stale-block'
    $before = "# Header`n`nText before the block.`n`n"
    $stale = "<!-- BEGIN AutoAtlas managed block -->`nOLD STALE BODY - should disappear`n<!-- END AutoAtlas managed block -->"
    $after = "`n`n## Footer`n`nText after the block.`n"
    [System.IO.File]::WriteAllText((Join-Path $r 'AGENTS.md'), ($before + $stale + $after), $utf8NoBom)
    $res = Invoke-Link -Root $r
    Assert-True ($res.Code -eq 0) "stale block: link exit code is $($res.Code)"
    $t = Get-Text (Join-Path $r 'AGENTS.md')
    Assert-True (-not $t.Contains('OLD STALE BODY')) 'stale block: old body replaced'
    Assert-True ($t.StartsWith($before)) 'stale block: text before preserved'
    Assert-True ($t.EndsWith($after)) 'stale block: text after preserved'
    Assert-True ($t -ceq ($before + $ExpectedBlock + $after)) 'stale block: only the marked span changed'
    Assert-True ((Get-BlockCount $t $Begin) -eq 1) 'stale block: still exactly one block'
    $h1 = Get-Sha256 (Join-Path $r 'AGENTS.md')
    $res2 = Invoke-Link -Root $r
    Assert-True ((Get-Sha256 (Join-Path $r 'AGENTS.md')) -eq $h1) 'stale block: second run changes nothing'
    Assert-True ($res2.Output.Contains('unchanged')) 'stale block: second run reports unchanged'

    # ---------------------------------------------------------------- scenario 4
    $script:Scenarios++
    $r = New-Root $Base 'no-trailing-newline'
    $orig = 'Legacy last line without newline'
    [System.IO.File]::WriteAllText((Join-Path $r 'AGENTS.md'), $orig, $utf8NoBom)
    $res = Invoke-Link -Root $r
    Assert-True ($res.Code -eq 0) "no trailing newline: link exit code is $($res.Code)"
    $t = Get-Text (Join-Path $r 'AGENTS.md')
    Assert-True ($t -ceq ($orig + "`n`n" + $ExpectedBlock + "`n")) 'no trailing newline: two newlines separate original text and block'

    # ---------------------------------------------------------------- scenario 5
    $script:Scenarios++
    $r = New-Root $Base 'whatif'
    $res = Invoke-Link -Root $r -WhatIf
    Assert-True ($res.Code -eq 0) "whatif: exit code is $($res.Code)"
    Assert-True ($res.Output.Contains('What if')) 'whatif: ShouldProcess emitted a What if message'
    Assert-True (@(Get-ChildItem -LiteralPath $r -Force -Recurse).Count -eq 0) 'whatif: nothing was created'
    Assert-True ($res.Output.Contains('create')) 'whatif: output announces the planned create'

    # ---------------------------------------------------------------- scenario 6
    $script:Scenarios++
    $r = New-Root $Base 'duplicate'
    $dup = $ExpectedBlock + "`n`n" + $ExpectedBlock + "`n"
    [System.IO.File]::WriteAllText((Join-Path $r 'AGENTS.md'), $dup, $utf8NoBom)
    $h = Get-Sha256 (Join-Path $r 'AGENTS.md')
    $res = Invoke-Link -Root $r
    Assert-True ($res.Code -ne 0) 'duplicate blocks: exit code is non-zero'
    Assert-True ((Get-Sha256 (Join-Path $r 'AGENTS.md')) -eq $h) 'duplicate blocks: AGENTS.md left byte-identical'
    Assert-True ((Get-BlockCount (Get-Text (Join-Path $r 'AGENTS.md')) $Begin) -eq 2) 'duplicate blocks: duplicates were not silently removed'

    # ---------------------------------------------------------------- scenario 7
    $script:Scenarios++
    $r = New-Root $Base 'invalid-utf8'
    $badBytes = [byte[]]@(0x41, 0xC3, 0x28, 0x0A)
    [System.IO.File]::WriteAllBytes((Join-Path $r 'AGENTS.md'), $badBytes)
    $res = Invoke-Link -Root $r
    Assert-True ($res.Code -ne 0) 'invalid UTF-8: exit code is non-zero'
    $afterBytes = [System.IO.File]::ReadAllBytes((Join-Path $r 'AGENTS.md'))
    Assert-True ($afterBytes.Length -eq 4 -and $afterBytes[0] -eq 0x41 -and $afterBytes[1] -eq 0xC3 -and $afterBytes[2] -eq 0x28 -and $afterBytes[3] -eq 0x0A) 'invalid UTF-8: bytes left untouched'

    # ---------------------------------------------------------------- scenario 8
    $script:Scenarios++
    $r = New-Root $Base 'bom'
    $orig = "# BOM file`n`nkeep me`n"
    $bomBytes = [byte[]]@(0xEF, 0xBB, 0xBF) + $utf8NoBom.GetBytes($orig)
    [System.IO.File]::WriteAllBytes((Join-Path $r 'AGENTS.md'), $bomBytes)
    $res = Invoke-Link -Root $r
    Assert-True ($res.Code -eq 0) "BOM: link exit code is $($res.Code)"
    $bytes = [System.IO.File]::ReadAllBytes((Join-Path $r 'AGENTS.md'))
    Assert-True ($bytes.Length -ge 3 -and $bytes[0] -eq 0xEF -and $bytes[1] -eq 0xBB -and $bytes[2] -eq 0xBF) 'BOM: UTF-8 BOM preserved'
    $t = Get-Text (Join-Path $r 'AGENTS.md')
    Assert-True ($t.StartsWith($orig)) 'BOM: original text preserved'
    Assert-True ($t -ceq ($orig + "`n" + $ExpectedBlock + "`n")) 'BOM: block appended correctly'

    # ---------------------------------------------------------------- scenario 9
    $script:Scenarios++
    Push-Location -LiteralPath $Base
    try {
        [void][System.IO.Directory]::CreateDirectory((Join-Path $Base 'relative-root'))
        $res = Invoke-Link -Root 'relative-root'
        Assert-True ($res.Code -eq 0) "relative root: link exit code is $($res.Code)"
        Assert-True ([System.IO.File]::Exists((Join-Path $Base 'relative-root\AGENTS.md'))) 'relative root: AGENTS.md created'
    } finally {
        Pop-Location
    }

    # --------------------------------------------------------------- scenario 10
    $script:Scenarios++
    $missing = Join-Path $Base 'does-not-exist'
    $res = Invoke-Link -Root $missing
    Assert-True ($res.Code -ne 0) 'missing root: exit code is non-zero'
    Assert-True (-not [System.IO.Directory]::Exists($missing)) 'missing root: directory was not created'
}
catch {
    $failed = $true
    Write-Host ("TEST FAILURE: " + $_.Exception.Message) -ForegroundColor Red
}
finally {
    if ([System.IO.Directory]::Exists($Base) -and $Base.StartsWith([System.IO.Path]::GetTempPath(), [System.StringComparison]::OrdinalIgnoreCase)) {
        Remove-Item -LiteralPath $Base -Recurse -Force -ErrorAction SilentlyContinue
    }
}

if ($failed) {
    Write-Host ("FAILED after {0} assertion(s) in {1} scenario(s)." -f $script:Checks, $script:Scenarios) -ForegroundColor Red
    exit 1
}

Write-Host ("ALL PASS: {0} assertions in {1} scenarios (temporary directories only)." -f $script:Checks, $script:Scenarios) -ForegroundColor Green
exit 0
