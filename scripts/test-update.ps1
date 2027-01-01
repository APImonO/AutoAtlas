<#
.SYNOPSIS
    Offline end-to-end tests for scripts/update.ps1.

.DESCRIPTION
    Exercises the real scripts/update.ps1 and the real scripts/install.ps1 against
    temporary installations, local feed JSON files and local release directories.
    No network access is required. The real installation under
    %LOCALAPPDATA%\AutoAtlas is never used or modified: every child process gets a
    temporary LOCALAPPDATA and an explicit -InstallDir, and every installer call
    uses -NoPath. The User PATH is only read for a before/after comparison.

    Coverage:
      * up-to-date feed -> exit 0, no install/state changes, update.log only
      * higher feed -> -CheckOnly writes nothing (exact directory snapshot)
      * numeric semver comparison (9.10.0 > 9.9.9, older feed is not a downgrade)
      * real update lite 0.3.0 -> synthetic 9.9.9 dist (stub atlas.exe) and
        full 0.3.0 -> synthetic 9.9.9 full dist; verified via install.json, --version,
        update-state.json, update.log and absence of staging/backup leftovers
      * tampered zip and tampered SHA256SUMS -> installer fails closed, installation
        and update-state.json unchanged, update.log records the failure
      * missing install.json -> exit 2, no files written
      * malformed feed / missing feed / unsupported versions / missing artifact /
        artifact name mismatch -> exit 1, installation unchanged
      * non-https -FeedUrl -> exit 2, installation unchanged
      * -RegisterAutoUpdate with a unique temporary TaskName -> schtasks query XML
        checked (action, schedule, time, interactive logon), task later removed via
        -UnregisterAutoUpdate and never left behind
      * User PATH unchanged; real %LOCALAPPDATA%\AutoAtlas untouched

    The synthetic 9.9.9 / 10.0.0 distributions contain tiny csc.exe-compiled stub
    executables whose only behaviour is printing "AutoAtlas <version>". They exist
    so the real installer can be driven past its asset-name and --version checks
    without network downloads. The 0.3.0 baseline and baseline update source are the
    real release zips found in -ReleaseDir (AutoAtlas-releases checkout).

.PARAMETER ReleaseDir
    Directory containing the real AutoAtlas-CLI-v*-windows-x64.zip,
    AutoAtlas-Studio-v*-windows-x64.zip and SHA256SUMS.txt (e.g.
    ..\AutoAtlas-releases\releases\v0.3.0). Default: $env:AUTOATLAS_RELEASE_DIR,
    then ..\AutoAtlas-releases\releases\v0.3.0 and v0.3.0-preview next to the repo.

.PARAMETER KeepTemp
    Keep the temporary test directory and print its path (for debugging).

.PARAMETER TempRoot
    Create the short temporary test directory under this existing directory
    instead of %TEMP%.

.NOTES
    Exit code 0 when every check passes, 1 on any failure or harness error, 2 on
    setup problems. Tested on Windows PowerShell 5.1. Task Scheduler checks require
    a normal interactive Windows session that allows per-user schtasks /Create.
#>
#requires -Version 5.1
[CmdletBinding()]
param(
    [string]$ReleaseDir = '',
    [switch]$KeepTemp,
    [string]$TempRoot = ''
)

Set-StrictMode -Version 2
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

$script:UpdaterPath = Join-Path $PSScriptRoot 'update.ps1'
$script:InstallerPath = Join-Path $PSScriptRoot 'install.ps1'
$script:RepoRoot = Split-Path -Parent $PSScriptRoot
$script:Checks = 0
$script:Failures = New-Object System.Collections.ArrayList
$script:Utf8NoBom = New-Object System.Text.UTF8Encoding($false)
$script:Ascii = New-Object System.Text.ASCIIEncoding
$script:FakeLocalAppData = ''
$script:TaskName = ''
$script:Temp = ''
$script:KeepTempDir = [bool]$KeepTemp

Add-Type -AssemblyName System.IO.Compression.FileSystem

function Write-Section {
    param([string]$Title)
    Write-Host ''
    Write-Host ('--- ' + $Title + ' ---') -ForegroundColor Cyan
}

function Assert-True {
    param([bool]$Condition, [string]$Name, [string]$Detail = '')
    $script:Checks++
    if ($Condition) {
        Write-Host ('  [PASS] ' + $Name) -ForegroundColor Green
    } else {
        [void]$script:Failures.Add($Name)
        if ($Detail) { Write-Host ('  [FAIL] ' + $Name + ' -- ' + $Detail) -ForegroundColor Red }
        else { Write-Host ('  [FAIL] ' + $Name) -ForegroundColor Red }
    }
}

function Get-Sha256 {
    param([string]$Path)
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Get-JsonValue {
    param($Object, [string]$Name)
    if ($null -eq $Object) { return $null }
    $prop = $Object.PSObject.Properties[$Name]
    if ($null -eq $prop) { return $null }
    return $prop.Value
}

function Read-JsonFile {
    param([string]$Path)
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { return $null }
    $text = [System.IO.File]::ReadAllText($Path, [System.Text.Encoding]::UTF8)
    $text = $text.TrimStart([char]0xFEFF)
    return ($text | ConvertFrom-Json)
}

function Get-UserPathValue {
    $p = [Environment]::GetEnvironmentVariable('Path', 'User')
    if ($null -eq $p) { return '' }
    return [string]$p
}

function Get-DirSnapshot {
    param([string]$Dir)
    $map = @{}
    if (Test-Path -LiteralPath $Dir -PathType Container) {
        $root = (Resolve-Path -LiteralPath $Dir).ProviderPath.TrimEnd('\')
        foreach ($f in @(Get-ChildItem -LiteralPath $Dir -Recurse -Force -File | Sort-Object FullName)) {
            $rel = $f.FullName.Substring($root.Length).TrimStart('\')
            $map[$rel] = Get-Sha256 -Path $f.FullName
        }
    }
    return $map
}

function Get-SnapshotDiff {
    param($Before, $After)
    $keys = @(@($Before.Keys) + @($After.Keys) | Sort-Object -Unique)
    $parts = New-Object System.Collections.ArrayList
    foreach ($k in $keys) {
        if (-not $Before.ContainsKey($k)) { [void]$parts.Add('+' + $k) }
        elseif (-not $After.ContainsKey($k)) { [void]$parts.Add('-' + $k) }
        elseif ($Before[$k] -ne $After[$k]) { [void]$parts.Add('~' + $k) }
    }
    return (@($parts) -join ', ')
}

function Invoke-PowerShellScript {
    param([string]$Path, [string[]]$Arguments)
    $shell = Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe'
    $previousEap = $ErrorActionPreference
    $previousLocal = $env:LOCALAPPDATA
    $ErrorActionPreference = 'Continue'
    $lines = @()
    $code = -999
    try {
        $env:LOCALAPPDATA = $script:FakeLocalAppData
        $lines = @(& $shell -NoProfile -ExecutionPolicy Bypass -File $Path @Arguments 2>&1 | ForEach-Object { $_.ToString() })
        $code = $LASTEXITCODE
    } finally {
        $env:LOCALAPPDATA = $previousLocal
        $ErrorActionPreference = $previousEap
    }
    return [pscustomobject]@{ ExitCode = [int]$code; Output = ($lines -join "`n"); Lines = $lines }
}

function Invoke-SchTasks {
    param([string[]]$Arguments)
    $exe = Join-Path $env:SystemRoot 'System32\schtasks.exe'
    $previous = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    $lines = @()
    $code = -999
    try {
        $lines = @(& $exe @Arguments 2>&1 | ForEach-Object { $_.ToString() })
        $code = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $previous
    }
    return [pscustomobject]@{ ExitCode = [int]$code; Output = ($lines -join "`n"); Lines = $lines }
}

function Get-AtlasVersionOutput {
    param([string]$InstallDir)
    $exe = Join-Path $InstallDir 'bin\atlas.exe'
    $previous = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    $lines = @()
    $code = -999
    try {
        $lines = @(& $exe --version 2>&1 | ForEach-Object { $_.ToString() })
        $code = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $previous
    }
    return [pscustomobject]@{ ExitCode = [int]$code; Output = ($lines -join "`n").Trim() }
}

function Get-LeftoverDirs {
    param([string]$InstallDir)
    if (-not (Test-Path -LiteralPath $InstallDir -PathType Container)) { return @() }
    return @(Get-ChildItem -LiteralPath $InstallDir -Force -Directory | Where-Object { $_.Name -like '.autoatlas-*' -or $_.Name -like '.update-*' -or $_.Name -like '.install-*' })
}

function Get-LeftoverFiles {
    param([string]$InstallDir)
    if (-not (Test-Path -LiteralPath $InstallDir -PathType Container)) { return @() }
    return @(Get-ChildItem -LiteralPath $InstallDir -Force -File | Where-Object { $_.Name -like '.*.tmp' })
}

function Get-LogTail {
    param([string]$InstallDir, [int]$Count = 12)
    $log = Join-Path $InstallDir 'update.log'
    if (-not (Test-Path -LiteralPath $log -PathType Leaf)) { return '' }
    return (@(Get-Content -LiteralPath $log -Tail $Count) -join "`n")
}

function Get-CscPath {
    $candidates = @(
        (Join-Path $env:SystemRoot 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'),
        (Join-Path $env:SystemRoot 'Microsoft.NET\Framework\v4.0.30319\csc.exe')
    )
    foreach ($c in $candidates) { if (Test-Path -LiteralPath $c -PathType Leaf) { return $c } }
    return ''
}

function New-StubExe {
    param([string]$Path, [string]$Version)
    $csc = Get-CscPath
    if ([string]::IsNullOrWhiteSpace($csc)) { throw 'csc.exe (.NET Framework compiler) was not found; it is needed to build the synthetic test stub' }
    $dir = Split-Path -Parent $Path
    if (-not (Test-Path -LiteralPath $dir)) { New-Item -ItemType Directory -Path $dir -Force | Out-Null }
    $cs = Join-Path $dir ('stub-' + [guid]::NewGuid().ToString('N').Substring(0, 8) + '.cs')
    $printLine = '        Console.WriteLine("AutoAtlas {0}");' -f $Version
    $source = @(
        'using System;',
        'public static class Program {',
        '    public static int Main(string[] args) {',
        $printLine,
        '        return 0;',
        '    }',
        '}'
    ) -join "`r`n"
    [System.IO.File]::WriteAllText($cs, [string]$source, $script:Ascii)
    $previous = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    $lines = @()
    $code = -999
    try {
        $lines = @(& $csc /nologo /target:exe /optimize+ ('/out:' + $Path) $cs 2>&1 | ForEach-Object { $_.ToString() })
        $code = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $previous
    }
    try { Remove-Item -LiteralPath $cs -Force -ErrorAction SilentlyContinue } catch { }
    if ($code -ne 0 -or -not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        throw ('could not compile synthetic stub exe (csc exit ' + $code + '): ' + ($lines -join ' '))
    }
}

function New-SyntheticRelease {
    param([string]$Version, [string]$Dir, [string]$BuildRoot)
    if (-not (Test-Path -LiteralPath $Dir)) { New-Item -ItemType Directory -Path $Dir -Force | Out-Null }
    $build = Join-Path $BuildRoot ('build-' + $Version)
    $cliStage = Join-Path $build 'cli'
    $studioStage = Join-Path $build 'studio'
    New-Item -ItemType Directory -Path $cliStage -Force | Out-Null
    New-Item -ItemType Directory -Path (Join-Path $cliStage 'ui') -Force | Out-Null
    New-Item -ItemType Directory -Path $studioStage -Force | Out-Null
    New-StubExe -Path (Join-Path $cliStage 'atlas.exe') -Version $Version
    [System.IO.File]::WriteAllText((Join-Path $cliStage 'LICENSE.txt'), "synthetic test fixture $Version`r`n", $script:Ascii)
    [System.IO.File]::WriteAllText((Join-Path $cliStage 'README.txt'), "synthetic test fixture $Version`r`n", $script:Ascii)
    [System.IO.File]::WriteAllText((Join-Path $cliStage 'ui\index.html'), "<!doctype html><title>synthetic $Version</title>`r`n", $script:Ascii)
    Copy-Item -LiteralPath (Join-Path $cliStage 'atlas.exe') -Destination (Join-Path $studioStage 'autoatlas-desktop.exe') -Force
    [System.IO.File]::WriteAllText((Join-Path $studioStage 'WebView2Loader.dll'), "synthetic placeholder $Version`r`n", $script:Ascii)
    [System.IO.File]::WriteAllText((Join-Path $studioStage 'README.txt'), "synthetic studio fixture $Version`r`n", $script:Ascii)

    $cliName = 'AutoAtlas-CLI-v' + $Version + '-windows-x64.zip'
    $studioName = 'AutoAtlas-Studio-v' + $Version + '-windows-x64.zip'
    $cliZip = Join-Path $Dir $cliName
    $studioZip = Join-Path $Dir $studioName
    [System.IO.Compression.ZipFile]::CreateFromDirectory($cliStage, $cliZip)
    [System.IO.Compression.ZipFile]::CreateFromDirectory($studioStage, $studioZip)
    $cliHash = Get-Sha256 -Path $cliZip
    $studioHash = Get-Sha256 -Path $studioZip
    $sums = ($cliHash + '  ' + $cliName + "`n" + $studioHash + '  ' + $studioName + "`n")
    [System.IO.File]::WriteAllText((Join-Path $Dir 'SHA256SUMS.txt'), $sums, $script:Ascii)
    return [pscustomobject]@{
        Version = $Version
        Dir = $Dir
        CliName = $cliName
        CliSha = $cliHash
        CliBytes = [int64](Get-Item -LiteralPath $cliZip).Length
        StudioName = $studioName
        StudioSha = $studioHash
        StudioBytes = [int64](Get-Item -LiteralPath $studioZip).Length
    }
}

function New-FeedFile {
    param(
        [string]$Path,
        [string]$Version,
        [string]$Tag,
        [string]$CliSha = '',
        [int64]$CliBytes = 1,
        [string]$StudioSha = '',
        [int64]$StudioBytes = 1,
        [string]$Notes = ''
    )
    $artifacts = New-Object System.Collections.ArrayList
    if (-not [string]::IsNullOrWhiteSpace($CliSha)) {
        [void]$artifacts.Add([ordered]@{
            id = 'cli'
            file = 'releases/v' + $Version + '/AutoAtlas-CLI-v' + $Version + '-windows-x64.zip'
            sha256 = $CliSha
            bytes = $CliBytes
        })
    }
    if (-not [string]::IsNullOrWhiteSpace($StudioSha)) {
        [void]$artifacts.Add([ordered]@{
            id = 'studio'
            file = 'releases/v' + $Version + '/AutoAtlas-Studio-v' + $Version + '-windows-x64.zip'
            sha256 = $StudioSha
            bytes = $StudioBytes
        })
    }
    $feed = [ordered]@{
        schemaVersion = '1'
        product = 'AutoAtlas'
        version = $Version
        tag = $Tag
        channel = 'preview'
        publishedAt = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
        notes = $Notes
        artifacts = @($artifacts)
    }
    $json = ($feed | ConvertTo-Json -Depth 6)
    [System.IO.File]::WriteAllText($Path, $json + "`n", $script:Utf8NoBom)
    return $Path
}

function Get-CheckField {
    param([string]$Output, [string]$Field)
    $m = [regex]::Match($Output, '(?m)^\s*' + [regex]::Escape($Field) + '\s*:\s*(.*?)\s*$')
    if ($m.Success) { return $m.Groups[1].Value }
    return $null
}

function Copy-ReleaseDirectory {
    param([string]$Source, [string]$Destination)
    New-Item -ItemType Directory -Path $Destination -Force | Out-Null
    foreach ($f in @(Get-ChildItem -LiteralPath $Source -File -Force)) {
        Copy-Item -LiteralPath $f.FullName -Destination (Join-Path $Destination $f.Name) -Force
    }
}

# ---------------------------------------------------------------------------
# Setup and fixture discovery
# ---------------------------------------------------------------------------
if (-not (Test-Path -LiteralPath $script:UpdaterPath -PathType Leaf)) { Write-Host ('ERROR: updater not found: ' + $script:UpdaterPath) -ForegroundColor Red; exit 2 }
if (-not (Test-Path -LiteralPath $script:InstallerPath -PathType Leaf)) { Write-Host ('ERROR: installer not found: ' + $script:InstallerPath) -ForegroundColor Red; exit 2 }

if ([string]::IsNullOrWhiteSpace($ReleaseDir)) {
    $candidates = @()
    if (-not [string]::IsNullOrWhiteSpace($env:AUTOATLAS_RELEASE_DIR)) { $candidates += $env:AUTOATLAS_RELEASE_DIR }
    $candidates += (Join-Path $script:RepoRoot '..\AutoAtlas-releases\releases\v0.3.0')
    $candidates += (Join-Path $script:RepoRoot '..\AutoAtlas-releases\releases\v0.3.0-preview')
    $candidates += (Join-Path $script:RepoRoot 'dist\releases\v0.3.0')
    foreach ($candidate in $candidates) {
        if ([string]::IsNullOrWhiteSpace($candidate)) { continue }
        if (-not (Test-Path -LiteralPath $candidate -PathType Container)) { continue }
        $hasCli = @(Get-ChildItem -LiteralPath $candidate -File -Filter 'AutoAtlas-CLI-v*-windows-x64.zip').Count -gt 0
        $hasStudio = @(Get-ChildItem -LiteralPath $candidate -File -Filter 'AutoAtlas-Studio-v*-windows-x64.zip').Count -gt 0
        if ($hasCli -and $hasStudio -and (Test-Path -LiteralPath (Join-Path $candidate 'SHA256SUMS.txt') -PathType Leaf)) { $ReleaseDir = $candidate; break }
    }
}
if ([string]::IsNullOrWhiteSpace($ReleaseDir) -or -not (Test-Path -LiteralPath $ReleaseDir -PathType Container)) {
    Write-Host 'ERROR: could not find a real release directory with CLI + Studio zips and SHA256SUMS.txt. Pass -ReleaseDir <dir>.' -ForegroundColor Red
    exit 2
}
$ReleaseDir = (Resolve-Path -LiteralPath $ReleaseDir).ProviderPath
$baseCliZips = @(Get-ChildItem -LiteralPath $ReleaseDir -File -Filter 'AutoAtlas-CLI-v*-windows-x64.zip' | Sort-Object Name)
$baseStudioZips = @(Get-ChildItem -LiteralPath $ReleaseDir -File -Filter 'AutoAtlas-Studio-v*-windows-x64.zip' | Sort-Object Name)
if ($baseCliZips.Count -ne 1 -or $baseStudioZips.Count -ne 1) { Write-Host 'ERROR: -ReleaseDir must contain exactly one CLI zip and one Studio zip.' -ForegroundColor Red; exit 2 }
$baseCliZip = $baseCliZips[0]
$baseStudioZip = $baseStudioZips[0]
$vm = [regex]::Match($baseCliZip.Name, '^AutoAtlas-CLI-v([0-9]+\.[0-9]+\.[0-9]+)-windows-x64\.zip$')
if (-not $vm.Success) { Write-Host ('ERROR: unexpected baseline CLI zip name: ' + $baseCliZip.Name) -ForegroundColor Red; exit 2 }
$baseVersion = $vm.Groups[1].Value
$baseTag = 'v' + $baseVersion + '-preview'
$baseNotes = 'releases/v' + $baseVersion + '/RELEASE_NOTES.md'
$siblingLatest = Join-Path $script:RepoRoot '..\AutoAtlas-releases\releases\latest.json'
if (Test-Path -LiteralPath $siblingLatest -PathType Leaf) {
    try {
        $latestDoc = Read-JsonFile -Path $siblingLatest
        $latestVer = [string](Get-JsonValue $latestDoc 'version')
        $latestTag = [string](Get-JsonValue $latestDoc 'tag')
        if ($latestVer -eq $baseVersion -and -not [string]::IsNullOrWhiteSpace($latestTag)) {
            $baseTag = $latestTag
            $n = [string](Get-JsonValue $latestDoc 'notes')
            if (-not [string]::IsNullOrWhiteSpace($n)) { $baseNotes = $n }
        }
    } catch { }
}
$baseCliSha = Get-Sha256 -Path $baseCliZip.FullName
$baseStudioSha = Get-Sha256 -Path $baseStudioZip.FullName
$baseCliBytes = [int64]$baseCliZip.Length
$baseStudioBytes = [int64]$baseStudioZip.Length

$baseTemp = $TempRoot
if ([string]::IsNullOrWhiteSpace($baseTemp)) { $baseTemp = [System.IO.Path]::GetTempPath() }
if (-not (Test-Path -LiteralPath $baseTemp -PathType Container)) { New-Item -ItemType Directory -Path $baseTemp -Force | Out-Null }
$baseTemp = (Resolve-Path -LiteralPath $baseTemp).ProviderPath
# Short directory name: keeps the schtasks /TR command line comfortably short.
$script:Temp = Join-Path $baseTemp ('auu-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
New-Item -ItemType Directory -Path $script:Temp -Force | Out-Null
$script:FakeLocalAppData = Join-Path $script:Temp 'lad'
New-Item -ItemType Directory -Path $script:FakeLocalAppData -Force | Out-Null
$temp = $script:Temp

$realInstallDir = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'AutoAtlas'
$realExistedBefore = Test-Path -LiteralPath $realInstallDir
$realInstallHashBefore = ''
if (Test-Path -LiteralPath (Join-Path $realInstallDir 'install.json') -PathType Leaf) { $realInstallHashBefore = Get-Sha256 -Path (Join-Path $realInstallDir 'install.json') }

$userPathBefore = Get-UserPathValue

Write-Host 'AutoAtlas updater tests'
Write-Host ('  PowerShell  : ' + $PSVersionTable.PSVersion)
Write-Host ('  Repo        : ' + $script:RepoRoot)
Write-Host ('  Updater     : ' + $script:UpdaterPath)
Write-Host ('  Installer   : ' + $script:InstallerPath)
Write-Host ('  Base release: ' + $ReleaseDir)
Write-Host ('  Base version: ' + $baseVersion + ' (' + $baseTag + ')')
Write-Host ('  Temp dir    : ' + $temp)
Write-Host '  Offline only: local feeds + local dist directories; no network access is expected.'
Write-Host '  Real %LOCALAPPDATA%\AutoAtlas is not used; child processes get a temporary LOCALAPPDATA.'

$fatal = $null
$liteDir = Join-Path $temp 'i-lite'
$fullDir = Join-Path $temp 'i-full'
$emptyDir = Join-Path $temp 'empty'
$d999 = Join-Path $temp 'd999'
$d1000 = Join-Path $temp 'd1000'
try {
    # -----------------------------------------------------------------------
    Write-Section '0. Build local fixtures (real base metadata + synthetic higher releases)'
    # -----------------------------------------------------------------------
    $feedSame = New-FeedFile -Path (Join-Path $temp 'f-same.json') -Version $baseVersion -Tag $baseTag -CliSha $baseCliSha -CliBytes $baseCliBytes -StudioSha $baseStudioSha -StudioBytes $baseStudioBytes -Notes $baseNotes
    $syn999 = New-SyntheticRelease -Version '9.9.9' -Dir $d999 -BuildRoot $temp
    $syn1000 = New-SyntheticRelease -Version '10.0.0' -Dir $d1000 -BuildRoot $temp
    $feed999 = New-FeedFile -Path (Join-Path $temp 'f-999.json') -Version '9.9.9' -Tag 'v9.9.9-preview' -CliSha $syn999.CliSha -CliBytes $syn999.CliBytes -StudioSha $syn999.StudioSha -StudioBytes $syn999.StudioBytes -Notes 'releases/v9.9.9/RELEASE_NOTES.md'
    $feed1000 = New-FeedFile -Path (Join-Path $temp 'f-1000.json') -Version '10.0.0' -Tag 'v10.0.0-preview' -CliSha $syn1000.CliSha -CliBytes $syn1000.CliBytes -StudioSha $syn1000.StudioSha -StudioBytes $syn1000.StudioBytes

    Assert-True (Test-Path -LiteralPath (Join-Path $d999 'SHA256SUMS.txt') -PathType Leaf) 'synthetic 9.9.9 dist created (CLI + Studio zips + SHA256SUMS.txt)'
    Assert-True ($syn999.CliSha -ne $syn1000.CliSha) 'synthetic 9.9.9 and 10.0.0 CLI zips are different fixtures'
    Assert-True (Test-Path -LiteralPath (Join-Path $d1000 'AutoAtlas-CLI-v10.0.0-windows-x64.zip') -PathType Leaf) 'synthetic 10.0.0 dist created'
    # The synthetic stub is exercised for real by install.ps1's `atlas.exe --version` check in section 4.

    # -----------------------------------------------------------------------
    Write-Section '1. Install real baseline: lite (0.3.0) and full into temp dirs'
    # -----------------------------------------------------------------------
    $r = Invoke-PowerShellScript -Path $script:InstallerPath -Arguments @('-FromDirectory', $ReleaseDir, '-InstallDir', $liteDir, '-NoPath', '-Lite')
    Assert-True ($r.ExitCode -eq 0) 'baseline lite install exits 0' ("exit=$($r.ExitCode); tail=" + (($r.Lines | Select-Object -Last 4) -join ' | '))
    $liteMeta = Read-JsonFile -Path (Join-Path $liteDir 'install.json')
    Assert-True ([string](Get-JsonValue $liteMeta 'version') -eq $baseVersion) 'baseline lite install.json has base version' ('got ' + [string](Get-JsonValue $liteMeta 'version'))
    Assert-True ([string](Get-JsonValue $liteMeta 'installMode') -eq 'lite') 'baseline lite installMode=lite'
    Assert-True (-not (Test-Path -LiteralPath (Join-Path $liteDir 'studio'))) 'baseline lite install has no studio directory'

    $r = Invoke-PowerShellScript -Path $script:InstallerPath -Arguments @('-FromDirectory', $ReleaseDir, '-InstallDir', $fullDir, '-NoPath')
    Assert-True ($r.ExitCode -eq 0) 'baseline full install exits 0' ("exit=$($r.ExitCode); tail=" + (($r.Lines | Select-Object -Last 4) -join ' | '))
    $fullMeta = Read-JsonFile -Path (Join-Path $fullDir 'install.json')
    Assert-True ([string](Get-JsonValue $fullMeta 'version') -eq $baseVersion) 'baseline full install.json has base version'
    Assert-True ([string](Get-JsonValue $fullMeta 'installMode') -eq 'full') 'baseline full installMode=full'
    Assert-True (Test-Path -LiteralPath (Join-Path $fullDir 'studio\autoatlas-desktop.exe') -PathType Leaf) 'baseline full install has studio executables'

    # -----------------------------------------------------------------------
    Write-Section '1b. Legacy install.json without installMode: infer mode from studio layout'
    # -----------------------------------------------------------------------
    $legacyLiteDir = Join-Path $temp 'lgs-lite'
    $legacyFullDir = Join-Path $temp 'lgs-full'
    Copy-Item -LiteralPath $liteDir -Destination $legacyLiteDir -Recurse -Force
    Copy-Item -LiteralPath $fullDir -Destination $legacyFullDir -Recurse -Force
    foreach ($ld in @($legacyLiteDir, $legacyFullDir)) {
        $mp = Join-Path $ld 'install.json'
        $doc = Read-JsonFile -Path $mp
        $doc.PSObject.Properties.Remove('installMode')
        [System.IO.File]::WriteAllText($mp, (($doc | ConvertTo-Json -Depth 6) + "`n"), $script:Utf8NoBom)
    }
    $legacyLiteMeta = Read-JsonFile -Path (Join-Path $legacyLiteDir 'install.json')
    Assert-True (@($legacyLiteMeta.PSObject.Properties.Name) -notcontains 'installMode') 'legacy fixtures: installMode field removed from copied install.json'
    $legacyLiteSnap = Get-DirSnapshot -Dir $legacyLiteDir
    $r = Invoke-PowerShellScript -Path $script:UpdaterPath -Arguments @('-InstallDir', $legacyLiteDir, '-FeedFile', $feed999, '-FromDirectory', $d999, '-InstallerPath', $script:InstallerPath, '-CheckOnly')
    Assert-True ($r.ExitCode -eq 0 -and (Get-CheckField -Output $r.Output -Field 'mode') -eq 'lite' -and (Get-CheckField -Output $r.Output -Field 'updateAvailable') -eq 'true') 'legacy lite (no installMode, no studio exe): inferred mode lite' ('out=' + $r.Output)
    Assert-True ([string]::IsNullOrEmpty((Get-SnapshotDiff -Before $legacyLiteSnap -After (Get-DirSnapshot -Dir $legacyLiteDir)))) 'legacy lite CheckOnly wrote nothing'
    $r = Invoke-PowerShellScript -Path $script:UpdaterPath -Arguments @('-InstallDir', $legacyFullDir, '-FeedFile', $feed999, '-FromDirectory', $d999, '-InstallerPath', $script:InstallerPath, '-CheckOnly')
    $legacyFullAction = [string](Get-CheckField -Output $r.Output -Field 'action')
    Assert-True ($r.ExitCode -eq 0 -and (Get-CheckField -Output $r.Output -Field 'mode') -eq 'full' -and $legacyFullAction -notmatch '-Lite') 'legacy full (no installMode, studio exe present): inferred mode full, no -Lite' ('out=' + $r.Output)
    $r = Invoke-PowerShellScript -Path $script:UpdaterPath -Arguments @('-InstallDir', $legacyLiteDir, '-FeedFile', $feed999, '-FromDirectory', $d999, '-InstallerPath', $script:InstallerPath, '-NoPath', '-Quiet')
    $legacyUpdatedMeta = Read-JsonFile -Path (Join-Path $legacyLiteDir 'install.json')
    Assert-True ($r.ExitCode -eq 0 -and [string](Get-JsonValue $legacyUpdatedMeta 'version') -eq '9.9.9' -and [string](Get-JsonValue $legacyUpdatedMeta 'installMode') -eq 'lite' -and -not (Test-Path -LiteralPath (Join-Path $legacyLiteDir 'studio'))) 'legacy lite real update succeeds as lite (9.9.9, installMode=lite, no studio dir)' ('exit=' + $r.ExitCode + ' out=' + $r.Output)
    $legacyState = Read-JsonFile -Path (Join-Path $legacyLiteDir 'update-state.json')
    Assert-True ([string](Get-JsonValue $legacyState 'result') -eq 'updated' -and [string](Get-JsonValue $legacyState 'installMode') -eq 'lite' -and [string](Get-JsonValue $legacyState 'fromVersion') -eq $baseVersion) 'legacy lite update-state records updated/lite/from base version'

    # -----------------------------------------------------------------------
    Write-Section '2. Up-to-date feed is a quiet no-op (only update.log is appended)'
    # -----------------------------------------------------------------------
    $metaHash0 = Get-Sha256 -Path (Join-Path $liteDir 'install.json')
    $atlasHash0 = Get-Sha256 -Path (Join-Path $liteDir 'bin\atlas.exe')
    $snapBefore = Get-DirSnapshot -Dir $liteDir
    $r = Invoke-PowerShellScript -Path $script:UpdaterPath -Arguments @('-InstallDir', $liteDir, '-FeedFile', $feedSame, '-InstallerPath', $script:InstallerPath, '-FromDirectory', $ReleaseDir, '-NoPath', '-Quiet')
    Assert-True ($r.ExitCode -eq 0) 'up-to-date update exits 0' ("exit=$($r.ExitCode); output=$($r.Output)")
    Assert-True ([string]::IsNullOrWhiteSpace($r.Output)) 'up-to-date with -Quiet prints nothing' ('output=' + $r.Output)
    Assert-True ((Get-Sha256 -Path (Join-Path $liteDir 'install.json')) -eq $metaHash0) 'up-to-date: install.json hash unchanged'
    Assert-True ((Get-Sha256 -Path (Join-Path $liteDir 'bin\atlas.exe')) -eq $atlasHash0) 'up-to-date: bin\atlas.exe hash unchanged'
    Assert-True (-not (Test-Path -LiteralPath (Join-Path $liteDir 'update-state.json'))) 'up-to-date: no update-state.json written'
    Assert-True (-not (Test-Path -LiteralPath (Join-Path $liteDir 'update.ps1'))) 'up-to-date: update.ps1 not copied'
    $snapAfter = Get-DirSnapshot -Dir $liteDir
    $snapAfterCheck = @{}
    foreach ($k in $snapAfter.Keys) { if ($k -ne 'update.log') { $snapAfterCheck[$k] = $snapAfter[$k] } }
    $diffNoLog = Get-SnapshotDiff -Before $snapBefore -After $snapAfterCheck
    Assert-True ([string]::IsNullOrEmpty($diffNoLog) -and $snapAfter.ContainsKey('update.log')) 'up-to-date: only update.log added; no other file changed' $diffNoLog
    $logText = [System.IO.File]::ReadAllText((Join-Path $liteDir 'update.log'))
    Assert-True ($logText -match 'result=up-to-date' -and $logText -match ('currentVersion=' + [regex]::Escape($baseVersion))) 'up-to-date: -Quiet still logs result=up-to-date/currentVersion'
    Assert-True ($logText -match '^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ \[INFO\] ') 'update.log lines carry UTC timestamp and level'
    Assert-True (@(Get-LeftoverDirs -InstallDir $liteDir).Count -eq 0 -and @(Get-LeftoverFiles -InstallDir $liteDir).Count -eq 0) 'up-to-date: no temp/staging leftovers'

    # -----------------------------------------------------------------------
    Write-Section '3. -CheckOnly with newer feed: reports, writes nothing'
    # -----------------------------------------------------------------------
    $checkSnapBefore = Get-DirSnapshot -Dir $liteDir
    $r = Invoke-PowerShellScript -Path $script:UpdaterPath -Arguments @('-InstallDir', $liteDir, '-FeedFile', $feed999, '-FromDirectory', $d999, '-InstallerPath', $script:InstallerPath, '-NoPath', '-CheckOnly')
    Assert-True ($r.ExitCode -eq 0) 'CheckOnly with update available exits 0' ("exit=$($r.ExitCode); output=$($r.Output)")
    Assert-True ((Get-CheckField -Output $r.Output -Field 'currentVersion') -eq $baseVersion) 'CheckOnly prints currentVersion' ('output=' + $r.Output)
    Assert-True ((Get-CheckField -Output $r.Output -Field 'latestVersion') -eq '9.9.9') 'CheckOnly prints latestVersion 9.9.9'
    Assert-True ((Get-CheckField -Output $r.Output -Field 'updateAvailable') -eq 'true') 'CheckOnly prints updateAvailable true'
    Assert-True ((Get-CheckField -Output $r.Output -Field 'tag') -eq 'v9.9.9-preview') 'CheckOnly prints feed tag'
    Assert-True ((Get-CheckField -Output $r.Output -Field 'mode') -eq 'lite') 'CheckOnly prints mode lite'
    $actionLine = [string](Get-CheckField -Output $r.Output -Field 'action')
    Assert-True ($actionLine -match 'install\.ps1' -and $actionLine -match '-Tag v9\.9\.9-preview' -and $actionLine -match '-Lite' -and $actionLine -match '-NoPath' -and $actionLine -match '-FromDirectory') ('CheckOnly action includes installer/-Tag/-Lite/-NoPath/-FromDirectory: ' + $actionLine)
    $checkSnapAfter = Get-DirSnapshot -Dir $liteDir
    $checkDiff = Get-SnapshotDiff -Before $checkSnapBefore -After $checkSnapAfter
    Assert-True ([string]::IsNullOrEmpty($checkDiff)) 'CheckOnly wrote no file at all (exact snapshot incl. update.log)' $checkDiff
    Assert-True (-not (Test-Path -LiteralPath (Join-Path $liteDir 'update-state.json'))) 'CheckOnly: no update-state.json'

    # -----------------------------------------------------------------------
    Write-Section '4. Real update lite 0.3.0 -> 9.9.9 through install.ps1'
    # -----------------------------------------------------------------------
    $r = Invoke-PowerShellScript -Path $script:UpdaterPath -Arguments @('-InstallDir', $liteDir, '-FeedFile', $feed999, '-FromDirectory', $d999, '-InstallerPath', $script:InstallerPath, '-NoPath')
    Assert-True ($r.ExitCode -eq 0) 'lite update exits 0' ("exit=$($r.ExitCode); tail=" + (($r.Lines | Select-Object -Last 8) -join ' | '))
    Assert-True ($r.Output -match 'Verifying SHA256 checksums' -and $r.Output -match 'Updated AutoAtlas') 'lite update ran the real installer verification and reported success'
    $liteMeta = Read-JsonFile -Path (Join-Path $liteDir 'install.json')
    Assert-True ([string](Get-JsonValue $liteMeta 'version') -eq '9.9.9') 'lite update: install.json version=9.9.9'
    Assert-True ([string](Get-JsonValue $liteMeta 'tag') -eq 'v9.9.9-preview') 'lite update: install.json tag=v9.9.9-preview'
    Assert-True ([string](Get-JsonValue $liteMeta 'installMode') -eq 'lite') 'lite update: installMode stays lite'
    $liteCliComp = Get-JsonValue (Get-JsonValue $liteMeta 'components') 'cli'
    Assert-True ([string](Get-JsonValue $liteCliComp 'sha256') -eq $syn999.CliSha) 'lite update: components.cli.sha256 matches synthetic CLI zip'
    Assert-True (-not (Test-Path -LiteralPath (Join-Path $liteDir 'studio'))) 'lite update: studio directory not installed (installer got -Lite)'
    $vv = Get-AtlasVersionOutput -InstallDir $liteDir
    Assert-True ($vv.ExitCode -eq 0 -and $vv.Output -match 'AutoAtlas 9\.9\.9') ('lite update: installed bin\atlas.exe --version prints 9.9.9 (got: ' + $vv.Output + ')')
    $statePathLite = Join-Path $liteDir 'update-state.json'
    Assert-True (Test-Path -LiteralPath $statePathLite -PathType Leaf) 'lite update: update-state.json written'
    $state = Read-JsonFile -Path $statePathLite
    Assert-True ([string](Get-JsonValue $state 'result') -eq 'updated') 'state.result=updated'
    Assert-True ([string](Get-JsonValue $state 'fromVersion') -eq $baseVersion -and [string](Get-JsonValue $state 'toVersion') -eq '9.9.9') 'state fromVersion/toVersion correct'
    Assert-True ([string](Get-JsonValue $state 'tag') -eq 'v9.9.9-preview') 'state.tag correct'
    Assert-True ([string](Get-JsonValue $state 'installerExit') -eq '0') 'state.installerExit=0'
    Assert-True ([string](Get-JsonValue $state 'installMode') -eq 'lite') 'state.installMode=lite'
    Assert-True ([string](Get-JsonValue $state 'lastUpdatedAt') -match '^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ$') 'state.lastUpdatedAt is a real UTC timestamp'
    Assert-True ([string](Get-JsonValue $state 'lastCheckedAt') -match '^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ$') 'state.lastCheckedAt is a real UTC timestamp'
    $logText = [System.IO.File]::ReadAllText((Join-Path $liteDir 'update.log'))
    Assert-True ($logText -match 'result=updated' -and $logText -match 'fromVersion=' + [regex]::Escape($baseVersion) -and $logText -match 'toVersion=9\.9\.9' -and $logText -match 'installerExit=0') 'update.log records result=updated with versions and installerExit=0'
    Assert-True (@(Get-LeftoverDirs -InstallDir $liteDir).Count -eq 0 -and @(Get-LeftoverFiles -InstallDir $liteDir).Count -eq 0) 'lite update: no staging/backup/tmp leftovers'

    # -----------------------------------------------------------------------
    Write-Section '5. After a successful update: quiet second run is up-to-date, state untouched'
    # -----------------------------------------------------------------------
    $metaHash1 = Get-Sha256 -Path (Join-Path $liteDir 'install.json')
    $stateHash1 = Get-Sha256 -Path $statePathLite
    $r = Invoke-PowerShellScript -Path $script:UpdaterPath -Arguments @('-InstallDir', $liteDir, '-FeedFile', $feed999, '-FromDirectory', $d999, '-InstallerPath', $script:InstallerPath, '-NoPath', '-Quiet')
    Assert-True ($r.ExitCode -eq 0) 'second run with same feed exits 0'
    Assert-True ([string]::IsNullOrWhiteSpace($r.Output)) 'second run -Quiet prints nothing'
    Assert-True ((Get-Sha256 -Path (Join-Path $liteDir 'install.json')) -eq $metaHash1) 'second run: install.json hash unchanged'
    Assert-True ((Get-Sha256 -Path $statePathLite) -eq $stateHash1) 'second run: update-state.json hash unchanged (not rewritten)'
    $logText = [System.IO.File]::ReadAllText((Join-Path $liteDir 'update.log'))
    Assert-True ($logText -match 'result=up-to-date currentVersion=9\.9\.9 latestVersion=9\.9\.9') 'second run logged result=up-to-date for 9.9.9'

    # -----------------------------------------------------------------------
    Write-Section '6. Numeric semver comparison (not string comparison, no downgrade)'
    # -----------------------------------------------------------------------
    $feed910 = New-FeedFile -Path (Join-Path $temp 'f-910.json') -Version '9.10.0' -Tag 'v9.10.0-preview' -CliSha ('a' * 64) -CliBytes 1 -Notes 'not downloaded'
    $r = Invoke-PowerShellScript -Path $script:UpdaterPath -Arguments @('-InstallDir', $liteDir, '-FeedFile', $feed910, '-InstallerPath', $script:InstallerPath, '-CheckOnly')
    Assert-True ($r.ExitCode -eq 0 -and (Get-CheckField -Output $r.Output -Field 'updateAvailable') -eq 'true') '9.10.0 > 9.9.9 numerically (updateAvailable true)' ('output=' + $r.Output)
    $feed998 = New-FeedFile -Path (Join-Path $temp 'f-998.json') -Version '9.9.8' -Tag 'v9.9.8-preview' -CliSha ('b' * 64) -CliBytes 1
    $r = Invoke-PowerShellScript -Path $script:UpdaterPath -Arguments @('-InstallDir', $liteDir, '-FeedFile', $feed998, '-InstallerPath', $script:InstallerPath, '-CheckOnly')
    Assert-True ($r.ExitCode -eq 0 -and (Get-CheckField -Output $r.Output -Field 'updateAvailable') -eq 'false' -and (Get-CheckField -Output $r.Output -Field 'action') -eq 'none') 'older feed 9.9.8 -> updateAvailable false, action none' ('output=' + $r.Output)
    $r = Invoke-PowerShellScript -Path $script:UpdaterPath -Arguments @('-InstallDir', $liteDir, '-FeedFile', $feed998, '-FromDirectory', $d999, '-InstallerPath', $script:InstallerPath, '-NoPath')
    Assert-True ($r.ExitCode -eq 0 -and $r.Output -match 'already up to date' -and $r.Output -match 'Downgrades are not performed') 'older feed on real run exits 0, says no downgrade' ('exit=' + $r.ExitCode + ' out=' + $r.Output)
    Assert-True ((Get-Sha256 -Path (Join-Path $liteDir 'install.json')) -eq $metaHash1 -and (Get-Sha256 -Path $statePathLite) -eq $stateHash1) 'older feed did not change installation or state'

    # -----------------------------------------------------------------------
    Write-Section '7. Bad feeds and bad invocations fail closed, installation unchanged'
    # -----------------------------------------------------------------------
    $badJson = Join-Path $temp 'f-bad-json.json'
    [System.IO.File]::WriteAllText($badJson, '{ "product": "AutoAtlas", "version": "9.9.10", ', $script:Utf8NoBom)
    $badShort = New-FeedFile -Path (Join-Path $temp 'f-bad-short.json') -Version '9.9' -Tag 'v9.9-preview' -CliSha ('c' * 64)
    $badPre = New-FeedFile -Path (Join-Path $temp 'f-bad-pre.json') -Version '9.9.10-beta.1' -Tag 'v9.9.10-beta.1' -CliSha ('d' * 64)
    $badNoCli = New-FeedFile -Path (Join-Path $temp 'f-bad-nocli.json') -Version '9.9.10' -Tag 'v9.9.10-preview' -StudioSha ('e' * 64)
    $badName = New-FeedFile -Path (Join-Path $temp 'f-bad-name.json') -Version '9.9.10' -Tag 'v9.9.10-preview' -CliSha ('f' * 64)
    # Rewrite the last one so its artifact file name advertises 9.9.9 while the feed version says 9.9.10.
    $badNameObj = Read-JsonFile -Path $badName
    $artList = @(Get-JsonValue $badNameObj 'artifacts')
    $artList[0].file = 'releases/v9.9.9/AutoAtlas-CLI-v9.9.9-windows-x64.zip'
    $badNameObj.artifacts = $artList
    [System.IO.File]::WriteAllText($badName, (($badNameObj | ConvertTo-Json -Depth 6) + "`n"), $script:Utf8NoBom)

    $badCases = @(
        @{ Name = 'malformed JSON'; File = $badJson; Pattern = 'not valid JSON' },
        @{ Name = 'unsupported short version 9.9'; File = $badShort; Pattern = 'major\.minor\.patch' },
        @{ Name = 'unsupported prerelease 9.9.10-beta.1'; File = $badPre; Pattern = 'major\.minor\.patch' },
        @{ Name = 'missing cli artifact'; File = $badNoCli; Pattern = "does not list a 'cli' artifact" },
        @{ Name = 'artifact name/version mismatch'; File = $badName; Pattern = 'does not match expected' },
        @{ Name = 'missing feed file'; File = (Join-Path $temp 'f-does-not-exist.json'); Pattern = 'feed file not found' }
    )
    $baseMetaHash = Get-Sha256 -Path (Join-Path $liteDir 'install.json')
    $baseAtlasHash = Get-Sha256 -Path (Join-Path $liteDir 'bin\atlas.exe')
    $baseStateHash = Get-Sha256 -Path $statePathLite
    foreach ($case in $badCases) {
        $r = Invoke-PowerShellScript -Path $script:UpdaterPath -Arguments @('-InstallDir', $liteDir, '-FeedFile', $case.File, '-FromDirectory', $d999, '-InstallerPath', $script:InstallerPath, '-NoPath')
        $ok = ($r.ExitCode -eq 1) -and ($r.Output -match $case.Pattern)
        Assert-True $ok ('bad feed (' + $case.Name + ') exits 1 with clear error') ('exit=' + $r.ExitCode + ' output=' + $r.Output)
    }
    Assert-True ((Get-Sha256 -Path (Join-Path $liteDir 'install.json')) -eq $baseMetaHash -and (Get-Sha256 -Path (Join-Path $liteDir 'bin\atlas.exe')) -eq $baseAtlasHash) 'bad feeds: install.json and atlas.exe unchanged'
    Assert-True ((Get-Sha256 -Path $statePathLite) -eq $baseStateHash) 'bad feeds: update-state.json unchanged'
    $logText = [System.IO.File]::ReadAllText((Join-Path $liteDir 'update.log'))
    Assert-True ($logText -match 'result=failed stage=feed') 'bad feeds: update.log records result=failed stage=feed'
    Assert-True (@(Get-LeftoverDirs -InstallDir $liteDir).Count -eq 0 -and @(Get-LeftoverFiles -InstallDir $liteDir).Count -eq 0) 'bad feeds: no staging/tmp leftovers'

    # CheckOnly + bad feed must not write either.
    $snapBeforeBadCheck = Get-DirSnapshot -Dir $liteDir
    $r = Invoke-PowerShellScript -Path $script:UpdaterPath -Arguments @('-InstallDir', $liteDir, '-FeedFile', $badJson, '-InstallerPath', $script:InstallerPath, '-CheckOnly')
    Assert-True ($r.ExitCode -eq 1 -and $r.Output -match 'not valid JSON') 'CheckOnly with bad feed exits 1 with clear error'
    $diffBadCheck = Get-SnapshotDiff -Before $snapBeforeBadCheck -After (Get-DirSnapshot -Dir $liteDir)
    Assert-True ([string]::IsNullOrEmpty($diffBadCheck)) 'CheckOnly with bad feed wrote nothing' $diffBadCheck

    # Non-https feed URLs are rejected before any network or write.
    $snapBeforeHttp = Get-DirSnapshot -Dir $liteDir
    $r = Invoke-PowerShellScript -Path $script:UpdaterPath -Arguments @('-InstallDir', $liteDir, '-FeedUrl', 'http://127.0.0.1:9/releases/latest.json', '-FromDirectory', $d999, '-InstallerPath', $script:InstallerPath)
    Assert-True ($r.ExitCode -eq 2 -and $r.Output -match 'must use https') 'http:// -FeedUrl is rejected with exit 2 (https only)' ('exit=' + $r.ExitCode + ' output=' + $r.Output)
    $diffHttp = Get-SnapshotDiff -Before $snapBeforeHttp -After (Get-DirSnapshot -Dir $liteDir)
    Assert-True ([string]::IsNullOrEmpty($diffHttp)) 'rejected http feed: no files written' $diffHttp

    # Missing install.json (and a non-existent install dir) -> exit 2, no files/directories created.
    New-Item -ItemType Directory -Path $emptyDir -Force | Out-Null
    $r = Invoke-PowerShellScript -Path $script:UpdaterPath -Arguments @('-InstallDir', $emptyDir, '-FeedFile', $feed999, '-FromDirectory', $d999, '-InstallerPath', $script:InstallerPath, '-NoPath')
    Assert-True ($r.ExitCode -eq 2 -and $r.Output -match 'install\.json not found' -and $r.Output -match 'install\.ps1') 'missing install.json exits 2 and points to official install.ps1' ('exit=' + $r.ExitCode + ' output=' + $r.Output)
    Assert-True (@(Get-ChildItem -LiteralPath $emptyDir -Force).Count -eq 0) 'missing install.json: empty install dir untouched (no log/state)'
    $ghostDir = Join-Path $temp 'ghost'
    $r = Invoke-PowerShellScript -Path $script:UpdaterPath -Arguments @('-InstallDir', $ghostDir, '-FeedFile', $feed999, '-InstallerPath', $script:InstallerPath, '-NoPath')
    Assert-True ($r.ExitCode -eq 2 -and -not (Test-Path -LiteralPath $ghostDir)) 'non-existent install dir exits 2 and is not created' ('exit=' + $r.ExitCode + ' output=' + $r.Output)

    # -----------------------------------------------------------------------
    Write-Section '8. Tampered release: real installer rejects; installation/state stay on 9.9.9'
    # -----------------------------------------------------------------------
    $tamperDirZip = Join-Path $temp 'd1000z'
    Copy-ReleaseDirectory -Source $d1000 -Destination $tamperDirZip
    $tz = Join-Path $tamperDirZip $syn1000.CliName
    $bytes = [System.IO.File]::ReadAllBytes($tz)
    $bytes[$bytes.Length - 1] = [byte]($bytes[$bytes.Length - 1] -bxor 0xFF)
    [System.IO.File]::WriteAllBytes($tz, $bytes)
    $metaHashBeforeTamper = Get-Sha256 -Path (Join-Path $liteDir 'install.json')
    $atlasHashBeforeTamper = Get-Sha256 -Path (Join-Path $liteDir 'bin\atlas.exe')
    $stateHashBeforeTamper = Get-Sha256 -Path $statePathLite
    $r = Invoke-PowerShellScript -Path $script:UpdaterPath -Arguments @('-InstallDir', $liteDir, '-FeedFile', $feed1000, '-FromDirectory', $tamperDirZip, '-InstallerPath', $script:InstallerPath, '-NoPath')
    Assert-True ($r.ExitCode -eq 1) 'tampered zip: update exits 1' ('exit=' + $r.ExitCode + ' out=' + $r.Output)
    Assert-True ($r.Output -match 'SHA256 mismatch' -and $r.Output -match 'installer failed with exit code') 'tampered zip: installer SHA256 mismatch surfaced (not swallowed)'
    Assert-True ((Get-Sha256 -Path (Join-Path $liteDir 'install.json')) -eq $metaHashBeforeTamper -and (Get-Sha256 -Path (Join-Path $liteDir 'bin\atlas.exe')) -eq $atlasHashBeforeTamper) 'tampered zip: install.json and atlas.exe byte-identical to pre-update 9.9.9'
    Assert-True ((Get-Sha256 -Path $statePathLite) -eq $stateHashBeforeTamper) 'tampered zip: update-state.json unchanged (no false success)'
    $logText = [System.IO.File]::ReadAllText((Join-Path $liteDir 'update.log'))
    Assert-True ($logText -match 'result=failed stage=installer' -and $logText -match 'installerExit=1') 'tampered zip: update.log records failed installer exit 1'
    Assert-True (@(Get-LeftoverDirs -InstallDir $liteDir).Count -eq 0 -and @(Get-LeftoverFiles -InstallDir $liteDir).Count -eq 0) 'tampered zip: no staging/backup/tmp leftovers'
    $vv = Get-AtlasVersionOutput -InstallDir $liteDir
    Assert-True ($vv.ExitCode -eq 0 -and $vv.Output -match 'AutoAtlas 9\.9\.9') 'tampered zip: installed atlas still runs and reports 9.9.9'

    $tamperDirSums = Join-Path $temp 'd1000s'
    Copy-ReleaseDirectory -Source $d1000 -Destination $tamperDirSums
    $sumsPath = Join-Path $tamperDirSums 'SHA256SUMS.txt'
    $sumsText = [System.IO.File]::ReadAllText($sumsPath)
    $sumsText = [regex]::Replace($sumsText, '(?m)^[0-9a-fA-F]{64}', ('0' * 64))
    [System.IO.File]::WriteAllText($sumsPath, $sumsText, $script:Ascii)
    $r = Invoke-PowerShellScript -Path $script:UpdaterPath -Arguments @('-InstallDir', $liteDir, '-FeedFile', $feed1000, '-FromDirectory', $tamperDirSums, '-InstallerPath', $script:InstallerPath, '-NoPath', '-Quiet')
    Assert-True ($r.ExitCode -eq 1 -and $r.Output -match 'SHA256 mismatch') 'tampered SHA256SUMS: quiet update exits 1 with error on stderr, SHA256 mismatch' ('exit=' + $r.ExitCode + ' out=' + $r.Output)
    Assert-True ((Get-Sha256 -Path (Join-Path $liteDir 'install.json')) -eq $metaHashBeforeTamper -and (Get-Sha256 -Path (Join-Path $liteDir 'bin\atlas.exe')) -eq $atlasHashBeforeTamper -and (Get-Sha256 -Path $statePathLite) -eq $stateHashBeforeTamper) 'tampered SHA256SUMS: install and state byte-identical to before'
    Assert-True (@(Get-LeftoverDirs -InstallDir $liteDir).Count -eq 0 -and @(Get-LeftoverFiles -InstallDir $liteDir).Count -eq 0) 'tampered SHA256SUMS: no leftovers'

    # -----------------------------------------------------------------------
    Write-Section '9. Full mode: CheckOnly shows full; quiet update 0.3.0 -> 9.9.9 full; up-to-date'
    # -----------------------------------------------------------------------
    $fullSnapBefore = Get-DirSnapshot -Dir $fullDir
    $r = Invoke-PowerShellScript -Path $script:UpdaterPath -Arguments @('-InstallDir', $fullDir, '-FeedFile', $feed999, '-FromDirectory', $d999, '-InstallerPath', $script:InstallerPath, '-CheckOnly')
    $fullAction = [string](Get-CheckField -Output $r.Output -Field 'action')
    Assert-True ($r.ExitCode -eq 0 -and (Get-CheckField -Output $r.Output -Field 'mode') -eq 'full' -and (Get-CheckField -Output $r.Output -Field 'updateAvailable') -eq 'true') 'full CheckOnly: mode full, updateAvailable true'
    Assert-True (($fullAction -notmatch '-Lite') -and $fullAction -match '-Tag v9\.9\.9-preview' -and $fullAction -match '-NoPath') ('full CheckOnly action has no -Lite: ' + $fullAction)
    Assert-True ([string]::IsNullOrEmpty((Get-SnapshotDiff -Before $fullSnapBefore -After (Get-DirSnapshot -Dir $fullDir)))) 'full CheckOnly wrote nothing'

    # Deliberately omit -NoPath here: the updater must pass -NoPath to install.ps1 anyway
    # (the global "User PATH is unchanged" check below proves it).
    $r = Invoke-PowerShellScript -Path $script:UpdaterPath -Arguments @('-InstallDir', $fullDir, '-FeedFile', $feed999, '-FromDirectory', $d999, '-InstallerPath', $script:InstallerPath, '-Quiet')
    Assert-True ($r.ExitCode -eq 0 -and [string]::IsNullOrWhiteSpace($r.Output)) 'full quiet update exits 0 and prints nothing even without -NoPath (PATH stays untouched)' ('exit=' + $r.ExitCode + ' out=' + $r.Output)
    $fullMeta = Read-JsonFile -Path (Join-Path $fullDir 'install.json')
    Assert-True ([string](Get-JsonValue $fullMeta 'version') -eq '9.9.9' -and [string](Get-JsonValue $fullMeta 'installMode') -eq 'full') 'full update: install.json version 9.9.9, installMode full'
    $fullStudioComp = Get-JsonValue (Get-JsonValue $fullMeta 'components') 'studio'
    $fullCliComp = Get-JsonValue (Get-JsonValue $fullMeta 'components') 'cli'
    Assert-True ([string](Get-JsonValue $fullStudioComp 'sha256') -eq $syn999.StudioSha) 'full update: components.studio.sha256 matches synthetic Studio zip'
    Assert-True ([string](Get-JsonValue $fullCliComp 'sha256') -eq $syn999.CliSha) 'full update: components.cli.sha256 matches synthetic CLI zip'
    Assert-True (Test-Path -LiteralPath (Join-Path $fullDir 'studio\autoatlas-desktop.exe') -PathType Leaf) 'full update: studio desktop exe present'
    $fullState = Read-JsonFile -Path (Join-Path $fullDir 'update-state.json')
    Assert-True ([string](Get-JsonValue $fullState 'result') -eq 'updated' -and [string](Get-JsonValue $fullState 'installMode') -eq 'full' -and [string](Get-JsonValue $fullState 'toVersion') -eq '9.9.9') 'full update: state updated/full/9.9.9'
    $fullLog = [System.IO.File]::ReadAllText((Join-Path $fullDir 'update.log'))
    Assert-True ($fullLog -match 'result=updated' -and $fullLog -match 'mode=full') 'full quiet update logged result=updated mode=full'
    Assert-True (@(Get-LeftoverDirs -InstallDir $fullDir).Count -eq 0 -and @(Get-LeftoverFiles -InstallDir $fullDir).Count -eq 0) 'full update: no leftovers'
    $fullStateHash = Get-Sha256 -Path (Join-Path $fullDir 'update-state.json')
    $fullMetaHash = Get-Sha256 -Path (Join-Path $fullDir 'install.json')
    $r = Invoke-PowerShellScript -Path $script:UpdaterPath -Arguments @('-InstallDir', $fullDir, '-FeedFile', $feed999, '-FromDirectory', $d999, '-InstallerPath', $script:InstallerPath, '-NoPath', '-Quiet')
    Assert-True ($r.ExitCode -eq 0 -and [string]::IsNullOrWhiteSpace($r.Output) -and (Get-Sha256 -Path (Join-Path $fullDir 'install.json')) -eq $fullMetaHash -and (Get-Sha256 -Path (Join-Path $fullDir 'update-state.json')) -eq $fullStateHash) 'full second run: up-to-date, output empty, install/state unchanged'

    # -----------------------------------------------------------------------
    Write-Section '10. Auto-update Scheduled Task registration / unregistration (unique temp name, cleaned up)'
    # -----------------------------------------------------------------------
    $guidPart = [guid]::NewGuid().ToString('N').Substring(0, 8)
    $script:TaskName = 'AutoAtlas Update Test ' + $guidPart
    $fullStateBeforeReg = Read-JsonFile -Path (Join-Path $fullDir 'update-state.json')
    $regLastUpdatedBefore = [string](Get-JsonValue $fullStateBeforeReg 'lastUpdatedAt')
    $regToVersionBefore = [string](Get-JsonValue $fullStateBeforeReg 'toVersion')
    $logLinesBeforeReg = @(Get-Content -LiteralPath (Join-Path $fullDir 'update.log')).Count
    $fullAtlasHashBeforeReg = Get-Sha256 -Path (Join-Path $fullDir 'bin\atlas.exe')
    $fullStudioHashBeforeReg = Get-Sha256 -Path (Join-Path $fullDir 'studio\autoatlas-desktop.exe')
    $r = Invoke-PowerShellScript -Path $script:UpdaterPath -Arguments @('-RegisterAutoUpdate', '-InstallDir', $fullDir, '-TaskName', $script:TaskName, '-TaskTime', '09:37', '-Quiet')
    Assert-True ($r.ExitCode -eq 0) ('register auto-update exits 0 (exit=' + $r.ExitCode + '; out=' + $r.Output + ')')
    Assert-True ([string]::IsNullOrWhiteSpace($r.Output)) 'register with -Quiet prints nothing'
    $q = Invoke-SchTasks -Arguments @('/Query', '/TN', $script:TaskName, '/XML')
    Assert-True ($q.ExitCode -eq 0) 'schtasks /Query finds the registered task' ('exit=' + $q.ExitCode)
    $taskXml = $null
    try { $taskXml = [xml]($q.Output) } catch { $taskXml = $null }
    Assert-True ($null -ne $taskXml) 'registered task XML is parseable'
    if ($null -ne $taskXml) {
        $cmd = [string]$taskXml.Task.Actions.Exec.Command
        $argsRaw = [string]$taskXml.Task.Actions.Exec.Arguments
        $start = [string]$taskXml.Task.Triggers.CalendarTrigger.StartBoundary
        $days = [string]$taskXml.Task.Triggers.CalendarTrigger.ScheduleByDay.DaysInterval
        $logon = [string]$taskXml.Task.Principals.Principal.LogonType
        $expectedScript = Join-Path $fullDir 'update.ps1'
        Assert-True ($cmd -ieq 'powershell.exe') 'task command is powershell.exe' ('got ' + $cmd)
        Assert-True ($argsRaw -match '-NoProfile' -and $argsRaw -match '-ExecutionPolicy Bypass' -and $argsRaw -match ('-File "' + [regex]::Escape($expectedScript) + '"')) 'task arguments: -NoProfile -ExecutionPolicy Bypass -File "<InstallDir>\update.ps1"' ('got ' + $argsRaw)
        Assert-True ($argsRaw -match ('-InstallDir "' + [regex]::Escape($fullDir) + '"') -and $argsRaw -match '-Quiet' -and $argsRaw -match '-NoPath') 'task arguments carry -InstallDir, -Quiet, -NoPath' ('got ' + $argsRaw)
        Assert-True ($start -match 'T09:37:00' -and $days -eq '1') 'task is daily at 09:37 (StartBoundary 09:37:00, DaysInterval 1)' ('start=' + $start + ' days=' + $days)
        Assert-True ($logon -eq 'InteractiveToken') 'task logon type is current-user interactive (no stored admin credential)' ('got ' + $logon)
    } else {
        Assert-True $false 'task XML checks executed'
        Assert-True $false 'task arguments checked'
        Assert-True $false 'task schedule checked'
        Assert-True $false 'task logon checked'
    }
    $copiedUpdater = Join-Path $fullDir 'update.ps1'
    Assert-True ((Test-Path -LiteralPath $copiedUpdater -PathType Leaf) -and (Get-Sha256 -Path $copiedUpdater) -eq (Get-Sha256 -Path $script:UpdaterPath)) 'update.ps1 copied into InstallDir (same hash as source)'
    $fullStateAfterReg = Read-JsonFile -Path (Join-Path $fullDir 'update-state.json')
    $au = Get-JsonValue $fullStateAfterReg 'autoupdate'
    Assert-True ([string](Get-JsonValue $au 'registered') -eq 'True' -and [string](Get-JsonValue $au 'taskName') -eq $script:TaskName -and [string](Get-JsonValue $au 'taskTime') -eq '09:37' -and [string](Get-JsonValue $au 'schedule') -eq 'DAILY') 'update-state.json records autoupdate registered/taskName/taskTime/schedule'
    Assert-True ([string](Get-JsonValue $fullStateAfterReg 'lastUpdatedAt') -eq $regLastUpdatedBefore -and [string](Get-JsonValue $fullStateAfterReg 'toVersion') -eq $regToVersionBefore -and [string](Get-JsonValue $fullStateAfterReg 'result') -eq 'updated') 'registration preserved previous update state (no update triggered)'
    Assert-True ((Get-Sha256 -Path (Join-Path $fullDir 'bin\atlas.exe')) -eq $fullAtlasHashBeforeReg -and (Get-Sha256 -Path (Join-Path $fullDir 'studio\autoatlas-desktop.exe')) -eq $fullStudioHashBeforeReg) 'registration left installed atlas.exe and studio exe byte-identical'
    $logAfterReg = @(Get-Content -LiteralPath (Join-Path $fullDir 'update.log'))
    Assert-True ($logAfterReg.Count -gt $logLinesBeforeReg -and (($logAfterReg | Select-Object -Last 1) -match 'result=registered')) 'registration logged result=registered'
    Assert-True (($logAfterReg | Select-Object -Last 1) -notmatch 'result=updated') 'registration log line is registered, not updated'

    # Invalid time is rejected before creating anything.
    $badTaskName = 'AutoAtlas Update Bad ' + $guidPart
    $r = Invoke-PowerShellScript -Path $script:UpdaterPath -Arguments @('-RegisterAutoUpdate', '-InstallDir', $fullDir, '-TaskName', $badTaskName, '-TaskTime', '25:99')
    Assert-True ($r.ExitCode -eq 2 -and $r.Output -match 'TaskTime must be HH:mm') 'invalid -TaskTime exits 2'
    Assert-True ((Invoke-SchTasks -Arguments @('/Query', '/TN', $badTaskName)).ExitCode -ne 0) 'invalid -TaskTime created no task'

    # Registration must not run an update: core install files stayed identical.
    Assert-True ((Get-Sha256 -Path (Join-Path $fullDir 'install.json')) -eq $fullMetaHash) 'registration left install.json byte-identical'

    # Simulate the scheduled run: an update while registration exists must keep the
    # autoupdate block in update-state.json and leave the Scheduled Task in place.
    $r = Invoke-PowerShellScript -Path $script:UpdaterPath -Arguments @('-InstallDir', $fullDir, '-FeedFile', $feed1000, '-FromDirectory', $d1000, '-InstallerPath', $script:InstallerPath, '-Quiet', '-NoPath')
    $fullMeta10 = Read-JsonFile -Path (Join-Path $fullDir 'install.json')
    Assert-True ($r.ExitCode -eq 0 -and [string](Get-JsonValue $fullMeta10 'version') -eq '10.0.0') 'update while registered: 9.9.9 -> 10.0.0 succeeds' ('exit=' + $r.ExitCode + ' out=' + $r.Output)
    $stateAfterScheduled = Read-JsonFile -Path (Join-Path $fullDir 'update-state.json')
    $au3 = Get-JsonValue $stateAfterScheduled 'autoupdate'
    Assert-True ([string](Get-JsonValue $stateAfterScheduled 'result') -eq 'updated' -and [string](Get-JsonValue $stateAfterScheduled 'fromVersion') -eq '9.9.9' -and [string](Get-JsonValue $stateAfterScheduled 'toVersion') -eq '10.0.0') 'update while registered recorded updated 9.9.9 -> 10.0.0'
    Assert-True ([string](Get-JsonValue $au3 'registered') -eq 'True' -and [string](Get-JsonValue $au3 'taskName') -eq $script:TaskName -and [string](Get-JsonValue $au3 'taskTime') -eq '09:37') 'update preserved autoupdate registration fields in update-state.json'
    Assert-True ((Invoke-SchTasks -Arguments @('/Query', '/TN', $script:TaskName)).ExitCode -eq 0) 'scheduled task still registered after the update'
    $preUnregLastUpdated = [string](Get-JsonValue $stateAfterScheduled 'lastUpdatedAt')

    # Unregister via the updater.
    $r = Invoke-PowerShellScript -Path $script:UpdaterPath -Arguments @('-UnregisterAutoUpdate', '-InstallDir', $fullDir, '-TaskName', $script:TaskName)
    Assert-True ($r.ExitCode -eq 0 -and $r.Output -match 'was removed') 'unregister exits 0 and reports the task was removed' ('exit=' + $r.ExitCode + ' out=' + $r.Output)
    Assert-True ((Invoke-SchTasks -Arguments @('/Query', '/TN', $script:TaskName)).ExitCode -ne 0) 'schtasks /Query no longer finds the task after unregister'
    $fullStateAfterUnreg = Read-JsonFile -Path (Join-Path $fullDir 'update-state.json')
    $au2 = Get-JsonValue $fullStateAfterUnreg 'autoupdate'
    Assert-True ([string](Get-JsonValue $au2 'registered') -eq 'False' -and -not [string]::IsNullOrWhiteSpace([string](Get-JsonValue $au2 'unregisteredAt'))) 'unregister marked autoupdate.registered=false with unregisteredAt'
    Assert-True ([string](Get-JsonValue $fullStateAfterUnreg 'lastUpdatedAt') -eq $preUnregLastUpdated -and [string](Get-JsonValue $fullStateAfterUnreg 'toVersion') -eq '10.0.0') 'unregister preserved previous update result fields'
    $r = Invoke-PowerShellScript -Path $script:UpdaterPath -Arguments @('-UnregisterAutoUpdate', '-InstallDir', $fullDir, '-TaskName', $script:TaskName)
    Assert-True ($r.ExitCode -eq 0 -and $r.Output -match 'not registered') 'unregister again is idempotent (exit 0, not registered)' ('exit=' + $r.ExitCode + ' out=' + $r.Output)
    $logText = [System.IO.File]::ReadAllText((Join-Path $fullDir 'update.log'))
    Assert-True ($logText -match 'result=unregistered') 'update.log records result=unregistered'

    # -----------------------------------------------------------------------
    Write-Section '11. Global invariants'
    # -----------------------------------------------------------------------
    Assert-True ((Get-UserPathValue) -eq $userPathBefore) 'User PATH is unchanged by all updater/installer runs'
    $realNowExists = Test-Path -LiteralPath $realInstallDir
    $realHashNow = ''
    if (Test-Path -LiteralPath (Join-Path $realInstallDir 'install.json') -PathType Leaf) { $realHashNow = Get-Sha256 -Path (Join-Path $realInstallDir 'install.json') }
    Assert-True (($realNowExists -eq $realExistedBefore) -and ($realHashNow -eq $realInstallHashBefore)) 'real %LOCALAPPDATA%\AutoAtlas was not created/modified'
    Assert-True ((Invoke-SchTasks -Arguments @('/Query', '/TN', $script:TaskName)).ExitCode -ne 0) 'no test Scheduled Task left registered'
} catch {
    $fatal = $_.Exception.Message
    Write-Host ''
    Write-Host ('HARNESS ERROR: ' + $fatal) -ForegroundColor Red
    Write-Host ($_.ScriptStackTrace) -ForegroundColor DarkGray
} finally {
    # Safety net: remove the unique test task no matter what happened above.
    if (-not [string]::IsNullOrWhiteSpace($script:TaskName)) {
        try {
            $q = Invoke-SchTasks -Arguments @('/Query', '/TN', $script:TaskName)
            if ($q.ExitCode -eq 0) { [void](Invoke-SchTasks -Arguments @('/Delete', '/TN', $script:TaskName, '/F')) }
        } catch { }
    }
    if ($fatal) {
        foreach ($d in @($liteDir, $fullDir)) {
            if (Test-Path -LiteralPath $d -PathType Container) {
                Write-Host ''
                Write-Host ('update.log tail (' + $d + '):') -ForegroundColor Yellow
                Write-Host (Get-LogTail -InstallDir $d -Count 15)
            }
        }
    }
    if ($script:KeepTempDir) {
        Write-Host ''
        Write-Host ('Temp dir kept: ' + $script:Temp)
    } else {
        try { if (Test-Path -LiteralPath $script:Temp) { Remove-Item -LiteralPath $script:Temp -Recurse -Force -ErrorAction Stop } } catch { Write-Host ('WARNING: could not remove temp dir: ' + $script:Temp + ' -- ' + $_.Exception.Message) -ForegroundColor Yellow }
    }
}

Write-Host ''
if ($fatal) { [void]$script:Failures.Add('HARNESS ERROR: ' + $fatal) }
$total = [Math]::Max($script:Checks, $script:Failures.Count)
$failed = $script:Failures.Count
$passed = $total - $failed
Write-Host '============================================================'
Write-Host ('AutoAtlas updater tests: total=' + $total + ' passed=' + $passed + ' failed=' + $failed)
if ($failed -gt 0) {
    Write-Host 'Failed checks:' -ForegroundColor Red
    foreach ($f in $script:Failures) { Write-Host ('  - ' + $f) -ForegroundColor Red }
}
Write-Host ('Task Scheduler exercised: ' + $(if (-not [string]::IsNullOrWhiteSpace($script:TaskName)) { 'yes (unique name, removed)' } else { 'no' }))
Write-Host '============================================================'
if ($failed -gt 0) { exit 1 }
exit 0
