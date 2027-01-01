<#
.SYNOPSIS
    Offline end-to-end tests for scripts/install.ps1 (Windows PowerShell 5.1+).

.DESCRIPTION
    Runs the installer against local zip archives using -FromDirectory and always with
    -NoPath. It never writes the User PATH; it only compares the User PATH value before
    and after the runs to prove that -NoPath leaves it untouched.

    The test builds its own fixture folder: it copies the release zips and regenerates
    SHA256SUMS.txt from their actual bytes, so any matching pair of CLI/Studio zips can
    be used (for example the current preview build in the release repository).

    Covered:
      * fresh offline install: bin\atlas.exe, studio\autoatlas-desktop.exe,
        studio\WebView2Loader.dll, install.json, atlas.exe --version
      * every file from each zip is preserved (including a bundled ui\ resource
        folder, when the zip contains one), and the installed `atlas studio` starts
        and serves its bundled UI
      * idempotent re-install over an existing installation
      * -SkipStudio and -SkipCli
      * the -Lite profile: works from a CLI-only source folder (no Studio zip and no
        Studio checksum entry needed), never selects/mentions the Studio zip even when
        it is available, creates only bin\ + install.json (no studio\, no desktop exe,
        no WebView2Loader.dll), records installMode=lite without a studio component,
        serves the browser Studio from bin\ui, is idempotent, rejects tampered CLI
        zips, and removes a previous full install's studio\ when switching to lite
      * -Lite with -SkipCli is a usage error (exit 2)
      * optional auto-update (-AutoUpdate; OFF by default): without the flag a sibling
        decoy update.ps1 is NOT executed and no update.ps1 / update-state.json /
        update.log appears in the install dir (and a solo install.ps1 without any
        update.ps1 still succeeds); with -AutoUpdate the installer runs
        update.ps1 -RegisterAutoUpdate with the passed -TaskName/-TaskTime: the copied
        update.ps1 matches scripts/update.ps1, update-state.json.autoupdate is
        registered, the per-user daily scheduled task exists (schtasks /Query + /XML:
        daily StartBoundary, powershell.exe action with -Quiet -NoPath), and
        update.ps1 -UnregisterAutoUpdate removes it; a failed registration (invalid
        -TaskTime / invalid -TaskName) still exits 0 with a warning and a complete
        install; a failed install never registers a task; Lite + AutoUpdate keeps the
        lite layout; Full + AutoUpdate works too. Scheduled tasks use unique temporary
        names and are always cleaned up (finally: schtasks /Delete); the default task
        name "AutoAtlas Auto Update" is never registered by this test.
      * tampered zip -> failure, existing installation untouched, fresh dir stays clean
      * tampered SHA256SUMS.txt -> failure, nothing installed
      * missing checksum entry / missing zip -> failure, nothing installed
      * post-install verification failure (bad atlas.exe) -> rollback
      * usage errors exit 2
      * User PATH unchanged after every -NoPath run
      * no staging / backup / temp metadata leftovers

    No network access is required or performed.

.PARAMETER FromDirectory
    Directory that contains AutoAtlas-CLI-v*-windows-x64.zip and
    AutoAtlas-Studio-v*-windows-x64.zip. Default: $env:AUTOATLAS_RELEASE_DIR, or
    ..\AutoAtlas-releases\releases\v0.3.0-preview, or
    ..\AutoAtlas-releases\releases\v0.3.0 next to this repository.

.PARAMETER KeepTemp
    Keep the temporary test directory and print its path (for debugging).

.PARAMETER TempRoot
    Create the temporary test directory under this existing directory instead of %TEMP%.

.EXAMPLE
    powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\test-install.ps1 -FromDirectory D:\Project\repository\AutoAtlas-releases\releases\v0.3.0

.NOTES
    Exit code: 0 when every check passes, 1 when a check fails or the harness errors.
    This script never changes the User PATH (every installer call uses -NoPath).
#>
#requires -Version 5.1
[CmdletBinding()]
param(
    [string]$FromDirectory = '',
    [switch]$KeepTemp,
    [string]$TempRoot = ''
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

$script:InstallerPath = Join-Path $PSScriptRoot 'install.ps1'
$script:Checks = 0
$script:Failures = New-Object System.Collections.ArrayList

Add-Type -AssemblyName System.IO.Compression.FileSystem

function Write-Section {
    param([string]$Title)
    Write-Host ''
    Write-Host "--- $Title ---" -ForegroundColor Cyan
}

function Assert-True {
    param([bool]$Condition, [string]$Name, [string]$Detail = '')
    $script:Checks++
    if ($Condition) {
        Write-Host "  [PASS] $Name" -ForegroundColor Green
    } else {
        [void]$script:Failures.Add($Name)
        if ($Detail) { Write-Host "  [FAIL] $Name -- $Detail" -ForegroundColor Red }
        else { Write-Host "  [FAIL] $Name" -ForegroundColor Red }
    }
}

function Get-Sha256 {
    param([string]$Path)
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Get-UserPathValue {
    $p = [Environment]::GetEnvironmentVariable('Path', 'User')
    if ($null -eq $p) { return '' }
    return [string]$p
}

function Get-JsonFile {
    param([string]$Path)
    try {
        if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { return $null }
        return (Get-Content -LiteralPath $Path -Raw -Encoding UTF8 | ConvertFrom-Json)
    } catch {
        return $null
    }
}

function Invoke-ChildPowerShell {
    param([string]$ScriptPath, [string[]]$Arguments)
    $shell = Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe'
    $previous = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    $code = -999
    $text = ''
    try {
        $lines = @(& $shell -NoProfile -ExecutionPolicy Bypass -File $ScriptPath @Arguments 2>&1 | ForEach-Object { $_.ToString() })
        $code = $LASTEXITCODE
        $text = ($lines -join "`n")
    } finally {
        $ErrorActionPreference = $previous
    }
    return [pscustomobject]@{ ExitCode = $code; Output = $text }
}

function Invoke-Installer {
    param([string[]]$Arguments, [string]$ScriptPath = '')
    if ([string]::IsNullOrWhiteSpace($ScriptPath)) { $ScriptPath = $script:InstallerPath }
    return Invoke-ChildPowerShell -ScriptPath $ScriptPath -Arguments $Arguments
}

function Test-ScheduledTask {
    param([string]$Name)
    $previous = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        & (Join-Path $env:SystemRoot 'System32\schtasks.exe') /Query /TN $Name 2>&1 | Out-Null
        return ($LASTEXITCODE -eq 0)
    } finally {
        $ErrorActionPreference = $previous
    }
}

function Get-ScheduledTaskXml {
    param([string]$Name)
    $previous = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        $lines = @(& (Join-Path $env:SystemRoot 'System32\schtasks.exe') /Query /TN $Name /XML 2>&1 | ForEach-Object { $_.ToString() })
        $code = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $previous
    }
    return [pscustomobject]@{ ExitCode = $code; Xml = ($lines -join "`n") }
}

function Remove-TestScheduledTask {
    param([string]$Name)
    $previous = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        & (Join-Path $env:SystemRoot 'System32\schtasks.exe') /Delete /TN $Name /F 2>&1 | Out-Null
    } finally {
        $ErrorActionPreference = $previous
    }
}

function Get-ExeVersion {
    param([string]$ExePath)
    $previous = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    $code = -999
    $text = ''
    try {
        $lines = @(& $ExePath --version 2>&1 | ForEach-Object { $_.ToString() })
        $code = $LASTEXITCODE
        $text = ($lines -join "`n").Trim()
    } finally {
        $ErrorActionPreference = $previous
    }
    return [pscustomobject]@{ ExitCode = $code; Output = $text }
}

function Copy-FixtureFiles {
    param([string]$From, [string]$To)
    New-Item -ItemType Directory -Path $To -Force | Out-Null
    foreach ($f in @(Get-ChildItem -LiteralPath $From -File)) {
        Copy-Item -LiteralPath $f.FullName -Destination (Join-Path $To $f.Name) -Force
    }
}

function Test-NoLeftovers {
    param([string]$Dir)
    if (-not (Test-Path -LiteralPath $Dir -PathType Container)) { return $true }
    $left = @(Get-ChildItem -LiteralPath $Dir -Force -Directory | Where-Object { $_.Name -like '.autoatlas-*' })
    $tmp = @(Get-ChildItem -LiteralPath $Dir -Force -File | Where-Object { $_.Name -like '.install.json.*' })
    return (($left.Count + $tmp.Count) -eq 0)
}

function Get-WorkspaceSummary {
    param([string]$Dir)
    if (-not (Test-Path -LiteralPath $Dir -PathType Container)) { return '' }
    $parts = @()
    foreach ($f in @(Get-ChildItem -LiteralPath $Dir -Recurse -Force -File | Sort-Object FullName)) {
        $parts += ($f.FullName.Substring($Dir.Length) + '=' + (Get-Sha256 -Path $f.FullName))
    }
    return ($parts -join ';')
}

function Get-ShortOutput {
    param([string]$Text, [int]$Max = 700)
    if ($null -eq $Text) { return '' }
    if ($Text.Length -le $Max) { return $Text }
    return $Text.Substring(0, $Max) + ' ...[truncated]'
}

function Get-ZipFileEntries {
    param([string]$ZipPath)
    $zip = [System.IO.Compression.ZipFile]::OpenRead($ZipPath)
    try {
        $entries = @()
        foreach ($e in $zip.Entries) {
            if ([string]::IsNullOrEmpty($e.FullName)) { continue }
            if ($e.FullName.EndsWith('/') -or $e.FullName.EndsWith('\')) { continue }
            $entries += $e.FullName.Replace('\', '/')
        }
        return $entries
    } finally {
        $zip.Dispose()
    }
}

function Get-FreeTcpPort {
    $listener = New-Object System.Net.Sockets.TcpListener ([System.Net.IPAddress]::Loopback), 0
    $listener.Start()
    try {
        return ([System.Net.IPEndPoint]$listener.LocalEndpoint).Port
    } finally {
        $listener.Stop()
    }
}

# ---------------------------------------------------------------------------
# Setup
# ---------------------------------------------------------------------------
if (-not (Test-Path -LiteralPath $script:InstallerPath -PathType Leaf)) {
    Write-Host "ERROR: installer not found next to this test: $($script:InstallerPath)" -ForegroundColor Red
    exit 2
}

if ([string]::IsNullOrWhiteSpace($FromDirectory)) {
    $candidates = @()
    if (-not [string]::IsNullOrWhiteSpace($env:AUTOATLAS_RELEASE_DIR)) { $candidates += $env:AUTOATLAS_RELEASE_DIR }
    $repoRoot = Split-Path -Parent $PSScriptRoot
    $candidates += (Join-Path $repoRoot '..\AutoAtlas-releases\releases\v0.3.0-preview')
    $candidates += (Join-Path $repoRoot '..\AutoAtlas-releases\releases\v0.3.0')
    foreach ($candidate in $candidates) {
        if ([string]::IsNullOrWhiteSpace($candidate)) { continue }
        if (-not (Test-Path -LiteralPath $candidate -PathType Container)) { continue }
        $hasCli = @(Get-ChildItem -LiteralPath $candidate -File -Filter 'AutoAtlas-CLI-v*-windows-x64.zip').Count -gt 0
        $hasStudio = @(Get-ChildItem -LiteralPath $candidate -File -Filter 'AutoAtlas-Studio-v*-windows-x64.zip').Count -gt 0
        if ($hasCli -and $hasStudio) { $FromDirectory = $candidate; break }
    }
    if ([string]::IsNullOrWhiteSpace($FromDirectory)) {
        Write-Host 'ERROR: could not find a directory with AutoAtlas CLI + Studio zips. Pass -FromDirectory <dir>.' -ForegroundColor Red
        exit 2
    }
}

if (-not (Test-Path -LiteralPath $FromDirectory -PathType Container)) {
    Write-Host "ERROR: -FromDirectory not found: $FromDirectory" -ForegroundColor Red
    exit 2
}
$FromDirectory = (Resolve-Path -LiteralPath $FromDirectory).ProviderPath
$cliFiles = @(Get-ChildItem -LiteralPath $FromDirectory -File -Filter 'AutoAtlas-CLI-v*-windows-x64.zip' | Sort-Object Name)
$studioFiles = @(Get-ChildItem -LiteralPath $FromDirectory -File -Filter 'AutoAtlas-Studio-v*-windows-x64.zip' | Sort-Object Name)
if ($cliFiles.Count -ne 1 -or $studioFiles.Count -ne 1) {
    Write-Host "ERROR: expected exactly one CLI zip and one Studio zip in $FromDirectory (found $($cliFiles.Count) and $($studioFiles.Count))." -ForegroundColor Red
    exit 2
}
$cliZip = $cliFiles[0]
$studioZip = $studioFiles[0]
$cliName = $cliZip.Name
$studioName = $studioZip.Name
$vm = [regex]::Match($cliName, '-v([0-9]+\.[0-9]+\.[0-9]+)-windows-x64\.zip$')
if (-not $vm.Success) {
    Write-Host "ERROR: unexpected CLI zip name: $cliName" -ForegroundColor Red
    exit 2
}
$expectedVersion = $vm.Groups[1].Value

$baseTemp = $TempRoot
if ([string]::IsNullOrWhiteSpace($baseTemp)) { $baseTemp = [System.IO.Path]::GetTempPath() }
if (-not (Test-Path -LiteralPath $baseTemp -PathType Container)) { New-Item -ItemType Directory -Path $baseTemp -Force | Out-Null }
$baseTemp = (Resolve-Path -LiteralPath $baseTemp).ProviderPath
$temp = Join-Path $baseTemp ('autoatlas-installer-test-' + [guid]::NewGuid().ToString('N').Substring(0, 10))
New-Item -ItemType Directory -Path $temp -Force | Out-Null

Write-Host "AutoAtlas installer tests"
Write-Host "  PowerShell  : $($PSVersionTable.PSVersion)"
Write-Host "  Repo        : $(Split-Path -Parent $PSScriptRoot)"
Write-Host "  Installer   : $($script:InstallerPath)"
Write-Host "  Source dir  : $FromDirectory"
Write-Host "  CLI zip     : $cliName"
Write-Host "  Studio zip  : $studioName"
Write-Host "  Temp dir    : $temp"
Write-Host '  User PATH is only read for comparison; every installer call uses -NoPath.'
Write-Host "  No network access is performed (the installer runs with -FromDirectory)."

$fatal = $null
try {
    $userPathBefore = Get-UserPathValue
    # Baseline for the default auto-update task name: this test never registers it, so
    # its existence must be unchanged at the end (it may or may not pre-exist).
    $defaultTaskName = 'AutoAtlas Auto Update'
    $defaultTaskBefore = Test-ScheduledTask -Name $defaultTaskName

    # Build the trusted fixture: zips copied to an isolated folder, checksums regenerated
    # from the copied bytes, so any consistent CLI/Studio zip pair can be exercised.
    $fixtureDir = Join-Path $temp 'fixture dir'
    New-Item -ItemType Directory -Path $fixtureDir -Force | Out-Null
    Copy-Item -LiteralPath $cliZip.FullName -Destination (Join-Path $fixtureDir $cliName)
    Copy-Item -LiteralPath $studioZip.FullName -Destination (Join-Path $fixtureDir $studioName)
    $cliHash = Get-Sha256 -Path (Join-Path $fixtureDir $cliName)
    $studioHash = Get-Sha256 -Path (Join-Path $fixtureDir $studioName)
    $ascii = New-Object System.Text.ASCIIEncoding
    $sumsText = "$cliHash  $cliName`n$studioHash  $studioName`n"
    [System.IO.File]::WriteAllText((Join-Path $fixtureDir 'SHA256SUMS.txt'), $sumsText, $ascii)

    Write-Host ''
    Write-Host "  Fixture CLI sha256    : $cliHash"
    Write-Host "  Fixture Studio sha256 : $studioHash"

    # -----------------------------------------------------------------------
    Write-Section '1. Fresh offline install (-FromDirectory, -NoPath)'
    $install1 = Join-Path $temp 'install one'
    $r1 = Invoke-Installer -Arguments @('-FromDirectory', $fixtureDir, '-InstallDir', $install1, '-NoPath')
    Assert-True ($r1.ExitCode -eq 0) 'fresh install exits 0' ("exit=$($r1.ExitCode); " + (Get-ShortOutput $r1.Output))

    $atlas1 = Join-Path $install1 'bin\atlas.exe'
    $desk1 = Join-Path $install1 'studio\autoatlas-desktop.exe'
    $dll1 = Join-Path $install1 'studio\WebView2Loader.dll'
    Assert-True (Test-Path -LiteralPath $atlas1 -PathType Leaf) 'bin\atlas.exe installed at the documented path'
    Assert-True (Test-Path -LiteralPath $desk1 -PathType Leaf) 'studio\autoatlas-desktop.exe installed at the documented path'
    Assert-True (Test-Path -LiteralPath $dll1 -PathType Leaf) 'studio\WebView2Loader.dll installed at the documented path'
    Assert-True (Test-Path -LiteralPath (Join-Path $install1 'bin\LICENSE.txt') -PathType Leaf) 'LICENSE.txt from the CLI zip is kept'
    Assert-True (Test-Path -LiteralPath (Join-Path $install1 'studio\README.txt') -PathType Leaf) 'README.txt from the Studio zip is kept'

    $cliEntries = @(Get-ZipFileEntries -ZipPath (Join-Path $fixtureDir $cliName))
    $studioEntries = @(Get-ZipFileEntries -ZipPath (Join-Path $fixtureDir $studioName))
    $cliHasUi = @($cliEntries | Where-Object { $_ -eq 'ui/index.html' }).Count -gt 0
    $studioHasUi = @($studioEntries | Where-Object { $_ -eq 'ui/index.html' }).Count -gt 0
    $missingCli = @($cliEntries | Where-Object { -not (Test-Path -LiteralPath (Join-Path $install1 ('bin\' + ($_ -replace '/', '\'))) -PathType Leaf) })
    $missingStudio = @($studioEntries | Where-Object { -not (Test-Path -LiteralPath (Join-Path $install1 ('studio\' + ($_ -replace '/', '\'))) -PathType Leaf) })
    Assert-True ($missingCli.Count -eq 0) 'every file from the CLI zip is installed under bin\' ("missing: $($missingCli -join ', ')")
    Assert-True ($missingStudio.Count -eq 0) 'every file from the Studio zip is installed under studio\' ("missing: $($missingStudio -join ', ')")
    if ($cliHasUi) {
        Assert-True (Test-Path -LiteralPath (Join-Path $install1 'bin\ui\index.html') -PathType Leaf) 'bundled CLI ui\index.html is installed at bin\ui\index.html'
        Assert-True (Test-Path -LiteralPath (Join-Path $install1 'bin\ui\app.js') -PathType Leaf) 'bundled CLI ui\app.js is installed at bin\ui\app.js'
    } else {
        Write-Host '  [INFO] this CLI zip does not bundle ui\; skipping the bin\ui assertions (older zips are supported too)'
    }
    if ($studioHasUi) {
        Assert-True (Test-Path -LiteralPath (Join-Path $install1 'studio\ui\index.html') -PathType Leaf) 'bundled Studio ui\index.html is installed at studio\ui\index.html'
    } else {
        Write-Host '  [INFO] this Studio zip does not bundle ui\; skipping the studio\ui assertions'
    }

    $atlasHash1 = $null
    $deskHash1 = $null
    if (Test-Path -LiteralPath $atlas1 -PathType Leaf) { $atlasHash1 = Get-Sha256 -Path $atlas1 }
    if (Test-Path -LiteralPath $desk1 -PathType Leaf) { $deskHash1 = Get-Sha256 -Path $desk1 }

    $v1 = Get-ExeVersion -ExePath $atlas1
    Assert-True ($v1.ExitCode -eq 0 -and $v1.Output -match [regex]::Escape($expectedVersion)) "installed atlas.exe --version reports $expectedVersion" ("exit=$($v1.ExitCode); output=$($v1.Output)")

    $meta1 = Get-JsonFile -Path (Join-Path $install1 'install.json')
    Assert-True ($null -ne $meta1) 'install.json exists and parses as JSON'
    if ($null -ne $meta1) {
        Assert-True ($meta1.product -eq 'AutoAtlas' -and $meta1.version -eq $expectedVersion) 'install.json records product=AutoAtlas and the zip version'
        Assert-True ($meta1.tag -eq 'v0.3.0-preview' -and $meta1.channel -eq 'preview') 'install.json records the default tag v0.3.0-preview and channel preview'
        Assert-True ($meta1.installMode -eq 'full') 'install.json records installMode=full for the default (CLI + Studio) install'
        Assert-True ($meta1.source -eq 'directory') 'install.json records source=directory for -FromDirectory'
        Assert-True ($meta1.components.cli.sha256 -eq $cliHash -and $meta1.components.cli.asset -eq $cliName) 'install.json records the CLI asset name and sha256'
        Assert-True ($meta1.components.studio.sha256 -eq $studioHash -and $meta1.components.studio.asset -eq $studioName) 'install.json records the Studio asset name and sha256'
        Assert-True ($meta1.path.state -eq 'skipped') 'install.json records path.state=skipped for -NoPath'
        Assert-True ($meta1.path.binDir -eq (Join-Path $install1 'bin')) 'install.json records the bin directory'
        Assert-True ([string]$meta1.installedAt -match '^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}Z$') 'install.json installedAt is an ISO-8601 UTC timestamp'
        Assert-True ([string]$meta1.versionOutput -match [regex]::Escape($expectedVersion)) 'install.json records the real --version output'
        if ($cliHasUi -and $studioHasUi) {
            $cliFilesList = @($meta1.components.cli.files)
            $studioFilesList = @($meta1.components.studio.files)
            Assert-True (($cliFilesList -contains 'ui/index.html') -and ($cliFilesList -contains 'ui/app.js')) 'install.json components.cli.files[] lists the bundled bin\ui assets'
            Assert-True (($studioFilesList -contains 'ui/index.html') -and ($studioFilesList -contains 'ui/style.css')) 'install.json components.studio.files[] lists the bundled studio\ui assets'
        }
    }
    Assert-True (Test-NoLeftovers -Dir $install1) 'no .autoatlas-staging / .autoatlas-backup / temp metadata leftovers'
    Assert-True ((Get-UserPathValue) -eq $userPathBefore) '-NoPath left the User PATH unchanged'

    # -----------------------------------------------------------------------
    Write-Section '2. Idempotent re-install over the existing installation'
    $r2 = Invoke-Installer -Arguments @('-FromDirectory', $fixtureDir, '-InstallDir', $install1, '-NoPath')
    Assert-True ($r2.ExitCode -eq 0) 'second install over the same directory exits 0' ("exit=$($r2.ExitCode); " + (Get-ShortOutput $r2.Output))
    Assert-True ((Test-Path -LiteralPath $atlas1 -PathType Leaf) -and ((Get-Sha256 -Path $atlas1) -eq $atlasHash1)) 'atlas.exe is byte-identical after the idempotent re-install'
    Assert-True ((Test-Path -LiteralPath $desk1 -PathType Leaf) -and ((Get-Sha256 -Path $desk1) -eq $deskHash1)) 'autoatlas-desktop.exe is byte-identical after the idempotent re-install'
    $v2 = Get-ExeVersion -ExePath $atlas1
    Assert-True ($v2.ExitCode -eq 0 -and $v2.Output -match [regex]::Escape($expectedVersion)) 'atlas.exe still reports the expected version after re-install'
    $meta2 = Get-JsonFile -Path (Join-Path $install1 'install.json')
    Assert-True ($null -ne $meta2 -and $meta2.components.cli.sha256 -eq $cliHash) 'install.json is valid again after re-install'
    Assert-True (Test-NoLeftovers -Dir $install1) 'no leftovers after the idempotent re-install'
    Assert-True ((Get-UserPathValue) -eq $userPathBefore) '-NoPath left the User PATH unchanged (re-install)'

    # -----------------------------------------------------------------------
    Write-Section '3. Tampered CLI zip is rejected (fresh dir + existing install)'
    $tamperedDir = Join-Path $temp 'fixture tampered'
    Copy-FixtureFiles -From $fixtureDir -To $tamperedDir
    $tamperedZip = Join-Path $tamperedDir $cliName
    $fs = [System.IO.File]::Open($tamperedZip, [System.IO.FileMode]::Append, [System.IO.FileAccess]::Write)
    try { $fs.WriteByte([byte]0) } finally { $fs.Close() }

    $before3 = Get-WorkspaceSummary -Dir $install1
    $r3 = Invoke-Installer -Arguments @('-FromDirectory', $tamperedDir, '-InstallDir', $install1, '-NoPath')
    Assert-True ($r3.ExitCode -eq 1) 'tampered CLI zip over an existing install exits 1' ("exit=$($r3.ExitCode); " + (Get-ShortOutput $r3.Output))
    Assert-True ($r3.Output -match 'SHA256 mismatch') 'the failure names the SHA256 mismatch'
    Assert-True ((Get-WorkspaceSummary -Dir $install1) -eq $before3) 'existing installation is byte-for-byte unchanged after the rejected tampered zip'

    $freshBad = Join-Path $temp 'install bad'
    $r3b = Invoke-Installer -Arguments @('-FromDirectory', $tamperedDir, '-InstallDir', $freshBad, '-NoPath')
    Assert-True ($r3b.ExitCode -eq 1) 'tampered CLI zip for a fresh directory exits 1'
    Assert-True (-not (Test-Path -LiteralPath (Join-Path $freshBad 'bin\atlas.exe'))) 'fresh directory received no atlas.exe from the tampered zip'
    Assert-True (-not (Test-Path -LiteralPath (Join-Path $freshBad 'studio\autoatlas-desktop.exe'))) 'fresh directory received no studio exe when the CLI zip is bad'
    Assert-True (-not (Test-Path -LiteralPath (Join-Path $freshBad 'install.json'))) 'fresh directory received no install.json when the CLI zip is bad'
    Assert-True (Test-NoLeftovers -Dir $freshBad) 'fresh directory has no staging/backup leftovers after rejection'
    Assert-True ((Get-UserPathValue) -eq $userPathBefore) '-NoPath left the User PATH unchanged (tampered zip)'

    # -----------------------------------------------------------------------
    Write-Section '4. SHA256SUMS.txt with a wrong hash is rejected'
    $badSumsDir = Join-Path $temp 'fixture badsums'
    Copy-FixtureFiles -From $fixtureDir -To $badSumsDir
    $sumsPath = Join-Path $badSumsDir 'SHA256SUMS.txt'
    $sums = [System.IO.File]::ReadAllText($sumsPath)
    $firstChar = $cliHash.Substring(0, 1)
    $newFirst = 'f'
    if ($firstChar -eq 'f') { $newFirst = 'e' }
    $wrongCliHash = $newFirst + $cliHash.Substring(1)
    $sums = $sums.Replace($cliHash, $wrongCliHash)
    [System.IO.File]::WriteAllText($sumsPath, $sums, $ascii)

    $badSumsInstall = Join-Path $temp 'install badsums'
    $r4 = Invoke-Installer -Arguments @('-FromDirectory', $badSumsDir, '-InstallDir', $badSumsInstall, '-NoPath')
    Assert-True ($r4.ExitCode -eq 1) 'wrong checksum entry exits 1' ("exit=$($r4.ExitCode); " + (Get-ShortOutput $r4.Output))
    Assert-True ($r4.Output -match ('SHA256 mismatch for ' + [regex]::Escape($cliName))) 'the failure names the asset whose checksum differs'
    Assert-True (-not (Test-Path -LiteralPath (Join-Path $badSumsInstall 'bin\atlas.exe'))) 'no atlas.exe installed when the checksum differs'
    Assert-True (-not (Test-Path -LiteralPath (Join-Path $badSumsInstall 'studio\autoatlas-desktop.exe'))) 'no studio exe installed when a checksum differs'
    Assert-True (Test-NoLeftovers -Dir $badSumsInstall) 'no leftover staging after checksum failure'

    # -----------------------------------------------------------------------
    Write-Section '5. SHA256SUMS.txt without a CLI entry is rejected'
    $missingEntryDir = Join-Path $temp 'fixture missing entry'
    Copy-FixtureFiles -From $fixtureDir -To $missingEntryDir
    $missingSumsPath = Join-Path $missingEntryDir 'SHA256SUMS.txt'
    $keptLines = @([System.IO.File]::ReadAllLines($missingSumsPath) | Where-Object { $_ -notmatch [regex]::Escape($cliName) })
    [System.IO.File]::WriteAllLines($missingSumsPath, [string[]]$keptLines, $ascii)

    $missingEntryInstall = Join-Path $temp 'install missing entry'
    $r5 = Invoke-Installer -Arguments @('-FromDirectory', $missingEntryDir, '-InstallDir', $missingEntryInstall, '-NoPath')
    Assert-True ($r5.ExitCode -eq 1) 'missing CLI checksum entry exits 1' ("exit=$($r5.ExitCode); " + (Get-ShortOutput $r5.Output))
    Assert-True ($r5.Output -match 'does not list an AutoAtlas-CLI') 'the failure says the CLI asset is not listed'
    Assert-True (-not (Test-Path -LiteralPath (Join-Path $missingEntryInstall 'bin\atlas.exe'))) 'no atlas.exe installed when its checksum entry is missing'

    # -----------------------------------------------------------------------
    Write-Section '6. A zip listed in SHA256SUMS.txt but missing from the directory is rejected'
    $missingZipDir = Join-Path $temp 'fixture missing zip'
    Copy-FixtureFiles -From $fixtureDir -To $missingZipDir
    [System.IO.File]::Delete((Join-Path $missingZipDir $cliName))

    $missingZipInstall = Join-Path $temp 'install missing zip'
    $r6 = Invoke-Installer -Arguments @('-FromDirectory', $missingZipDir, '-InstallDir', $missingZipInstall, '-NoPath')
    Assert-True ($r6.ExitCode -eq 1) 'missing CLI zip file exits 1' ("exit=$($r6.ExitCode); " + (Get-ShortOutput $r6.Output))
    Assert-True ($r6.Output -match 'missing release asset') 'the failure says the release asset is missing'
    Assert-True (-not (Test-Path -LiteralPath (Join-Path $missingZipInstall 'bin\atlas.exe'))) 'no atlas.exe installed when the zip is missing'

    # -----------------------------------------------------------------------
    Write-Section '7. Usage errors exit 2 and create nothing'
    $usageA = Join-Path $temp 'install usage a'
    $r7a = Invoke-Installer -Arguments @('-FromDirectory', $fixtureDir, '-InstallDir', $usageA, '-NoPath', '-SkipCli', '-SkipStudio')
    Assert-True ($r7a.ExitCode -eq 2) '-SkipCli -SkipStudio exits 2' ("exit=$($r7a.ExitCode); " + (Get-ShortOutput $r7a.Output))
    Assert-True ($r7a.Output -match 'nothing to install') 'the usage message explains the conflict'
    Assert-True (-not (Test-Path -LiteralPath $usageA)) 'the usage error created no install directory'
    $usageB = Join-Path $temp 'install usage b'
    $r7b = Invoke-Installer -Arguments @('-FromDirectory', $fixtureDir, '-InstallDir', $usageB, '-NoPath', '-Tag', 'bad tag')
    Assert-True ($r7b.ExitCode -eq 2) 'an invalid -Tag exits 2' ("exit=$($r7b.ExitCode); " + (Get-ShortOutput $r7b.Output))
    Assert-True ($r7b.Output -match 'not a valid release tag') 'the invalid tag message is printed'
    Assert-True (-not (Test-Path -LiteralPath $usageB)) 'invalid -Tag created no install directory'

    # -----------------------------------------------------------------------
    Write-Section '8. -SkipStudio and -SkipCli install only the requested component'
    $cliOnly = Join-Path $temp 'install cli only'
    $r8 = Invoke-Installer -Arguments @('-FromDirectory', $fixtureDir, '-InstallDir', $cliOnly, '-NoPath', '-SkipStudio')
    Assert-True ($r8.ExitCode -eq 0) '-SkipStudio installs the CLI only (exit 0)' ("exit=$($r8.ExitCode); " + (Get-ShortOutput $r8.Output))
    Assert-True (Test-Path -LiteralPath (Join-Path $cliOnly 'bin\atlas.exe') -PathType Leaf) '-SkipStudio created bin\atlas.exe'
    Assert-True (-not (Test-Path -LiteralPath (Join-Path $cliOnly 'studio'))) '-SkipStudio did not create studio\'
    $meta8 = Get-JsonFile -Path (Join-Path $cliOnly 'install.json')
    Assert-True ($null -ne $meta8 -and $meta8.components.cli.sha256 -eq $cliHash -and $null -eq $meta8.components.studio) '-SkipStudio install.json lists only the CLI component'
    Assert-True ($null -ne $meta8 -and $meta8.installMode -eq 'full') '-SkipStudio keeps installMode=full (it is a component filter, not the -Lite profile)'
    Assert-True (Test-NoLeftovers -Dir $cliOnly) 'no leftovers after -SkipStudio'

    $studioOnly = Join-Path $temp 'install studio only'
    $r9 = Invoke-Installer -Arguments @('-FromDirectory', $fixtureDir, '-InstallDir', $studioOnly, '-NoPath', '-SkipCli')
    Assert-True ($r9.ExitCode -eq 0) '-SkipCli installs Studio only (exit 0)' ("exit=$($r9.ExitCode); " + (Get-ShortOutput $r9.Output))
    Assert-True (Test-Path -LiteralPath (Join-Path $studioOnly 'studio\autoatlas-desktop.exe') -PathType Leaf) '-SkipCli created studio\autoatlas-desktop.exe'
    Assert-True (Test-Path -LiteralPath (Join-Path $studioOnly 'studio\WebView2Loader.dll') -PathType Leaf) '-SkipCli created studio\WebView2Loader.dll'
    Assert-True (-not (Test-Path -LiteralPath (Join-Path $studioOnly 'bin'))) '-SkipCli did not create bin\'
    $meta9 = Get-JsonFile -Path (Join-Path $studioOnly 'install.json')
    Assert-True ($null -ne $meta9 -and $meta9.components.studio.sha256 -eq $studioHash -and $null -eq $meta9.components.cli) '-SkipCli install.json lists only the Studio component'
    Assert-True ($null -ne $meta9 -and $meta9.path.state -eq 'skipped' -and $null -eq $meta9.path.binDir) '-SkipCli records that PATH was skipped and binDir is null'
    Assert-True ($null -ne $meta9 -and $meta9.installMode -eq 'full') '-SkipCli keeps installMode=full (only -Lite records the lite profile)'
    Assert-True (Test-NoLeftovers -Dir $studioOnly) 'no leftovers after -SkipCli'
    Assert-True ((Get-UserPathValue) -eq $userPathBefore) '-NoPath left the User PATH unchanged (component flags)'

    # -----------------------------------------------------------------------
    Write-Section '9. Post-install verification failure rolls the swap back'
    # Build a synthetic CLI zip whose atlas.exe is a real executable (where.exe) that
    # does not behave like atlas: `atlas.exe --version` exits 1, so the installer must
    # roll both components back.
    $fakeSrc = Join-Path $temp 'fake cli payload'
    New-Item -ItemType Directory -Path $fakeSrc -Force | Out-Null
    Copy-Item -LiteralPath (Join-Path $env:SystemRoot 'System32\where.exe') -Destination (Join-Path $fakeSrc 'atlas.exe')
    [System.IO.File]::WriteAllText((Join-Path $fakeSrc 'README.txt'), "synthetic payload for the rollback test`n", $ascii)
    $badExeDir = Join-Path $temp 'fixture bad exe'
    New-Item -ItemType Directory -Path $badExeDir -Force | Out-Null
    $badExeZip = Join-Path $badExeDir $cliName
    [System.IO.Compression.ZipFile]::CreateFromDirectory($fakeSrc, $badExeZip)
    Copy-Item -LiteralPath (Join-Path $fixtureDir $studioName) -Destination (Join-Path $badExeDir $studioName)
    $badCliHash = Get-Sha256 -Path $badExeZip
    [System.IO.File]::WriteAllText((Join-Path $badExeDir 'SHA256SUMS.txt'), "$badCliHash  $cliName`n$studioHash  $studioName`n", $ascii)

    $rollbackDir = Join-Path $temp 'install rollback'
    $r10 = Invoke-Installer -Arguments @('-FromDirectory', $badExeDir, '-InstallDir', $rollbackDir, '-NoPath')
    Assert-True ($r10.ExitCode -eq 1) 'post-install --version failure exits 1' ("exit=$($r10.ExitCode); " + (Get-ShortOutput $r10.Output))
    Assert-True ($r10.Output -match 'rolled back') 'the failure message says the changes were rolled back'
    Assert-True (-not (Test-Path -LiteralPath (Join-Path $rollbackDir 'bin\atlas.exe'))) 'rollback removed the bad bin\atlas.exe'
    Assert-True (-not (Test-Path -LiteralPath (Join-Path $rollbackDir 'studio\autoatlas-desktop.exe'))) 'rollback also undid the studio component that had already been swapped in'
    Assert-True (-not (Test-Path -LiteralPath (Join-Path $rollbackDir 'install.json'))) 'rollback wrote no install.json'
    Assert-True (Test-NoLeftovers -Dir $rollbackDir) 'no staging/backup leftovers after rollback'

    $beforeRollbackExisting = Get-WorkspaceSummary -Dir $install1
    $r11 = Invoke-Installer -Arguments @('-FromDirectory', $badExeDir, '-InstallDir', $install1, '-NoPath')
    Assert-True ($r11.ExitCode -eq 1) 'a failing payload over an existing installation exits 1' ("exit=$($r11.ExitCode); " + (Get-ShortOutput $r11.Output))
    Assert-True ($r11.Output -match 'rolled back') 'the rollback message is printed for the existing installation'
    Assert-True ((Get-WorkspaceSummary -Dir $install1) -eq $beforeRollbackExisting) 'the existing installation is byte-for-byte restored after the failed verification'
    $v11 = Get-ExeVersion -ExePath $atlas1
    Assert-True ($v11.ExitCode -eq 0 -and $v11.Output -match [regex]::Escape($expectedVersion)) 'the restored atlas.exe still reports the expected version'
    Assert-True (Test-NoLeftovers -Dir $install1) 'no leftovers after the rollback over the existing installation'
    Assert-True ((Get-UserPathValue) -eq $userPathBefore) '-NoPath left the User PATH unchanged (rollback section)'

    # -----------------------------------------------------------------------
    Write-Section '10. Installed Studio starts and serves its bundled UI assets'
    $demoSrc = Join-Path (Split-Path -Parent $PSScriptRoot) 'examples\polyglot-demo'
    if (-not (Test-Path -LiteralPath $demoSrc -PathType Container) -or -not (Test-Path -LiteralPath $atlas1 -PathType Leaf)) {
        Write-Host '  [SKIP] examples\polyglot-demo or the installed atlas.exe is not available'
    } else {
        $proj = Join-Path $temp 'studio-project'
        Copy-Item -LiteralPath $demoSrc -Destination $proj -Recurse -Force
        $port = Get-FreeTcpPort
        $studioOut = Join-Path $temp 'studio-out.txt'
        $studioErr = Join-Path $temp 'studio-err.txt'
        # Start-Process joins the array with spaces, so quote the path argument explicitly.
        $proc = Start-Process -FilePath $atlas1 -ArgumentList @('studio', ('"' + $proj + '"'), '--port', [string]$port) -PassThru -WindowStyle Hidden -RedirectStandardOutput $studioOut -RedirectStandardError $studioErr -WorkingDirectory $temp
        $health = ''
        $ready = $false
        for ($i = 0; $i -lt 60; $i++) {
            Start-Sleep -Milliseconds 200
            try {
                $resp = Invoke-WebRequest -Uri "http://127.0.0.1:$port/api/health" -UseBasicParsing -TimeoutSec 2 -ErrorAction Stop
                if ($resp.StatusCode -eq 200) { $ready = $true; $health = [string]$resp.Content; break }
            } catch { }
            if ($proc.HasExited) { break }
        }
        $indexHtml = ''
        if ($ready) {
            try {
                $idx = Invoke-WebRequest -Uri "http://127.0.0.1:$port/" -UseBasicParsing -TimeoutSec 5 -ErrorAction Stop
                if ($idx.StatusCode -eq 200) { $indexHtml = [string]$idx.Content }
            } catch { }
        }
        $alive = -not $proc.HasExited
        if ($alive) { try { $proc.Kill() } catch { } }
        try { [void]$proc.WaitForExit(5000) } catch { }
        $studioText = ''
        try { if (Test-Path -LiteralPath $studioOut) { $studioText = [System.IO.File]::ReadAllText($studioOut) } } catch { }
        $studioErrText = ''
        try { if (Test-Path -LiteralPath $studioErr) { $studioErrText = [System.IO.File]::ReadAllText($studioErr) } } catch { }
        Assert-True $ready 'installed bin\atlas.exe studio starts and GET /api/health returns 200' ("port=$port; stdout=" + (Get-ShortOutput $studioText 300) + '; stderr=' + (Get-ShortOutput $studioErrText 300))
        Assert-True ($health -match '"ok"\s*:\s*true') '/api/health reports ok:true'
        Assert-True ($indexHtml -match 'AutoAtlas') 'GET / returns the Studio index.html'
        if ($cliHasUi) {
            $assetLine = @($studioText -split "`r?`n" | Where-Object { $_ -match 'assets:' } | Select-Object -First 1)
            $assetOk = $false
            if ($assetLine.Count -gt 0) {
                $assetOk = $assetLine[0].IndexOf((Join-Path $install1 'bin\ui'), [System.StringComparison]::OrdinalIgnoreCase) -ge 0
            }
            Assert-True $assetOk 'installed atlas studio reports assets from its own bin\ui (not from a source checkout)' ("assets line: $($assetLine -join ' ')")
        }
        Assert-True (Test-NoLeftovers -Dir $install1) 'no leftovers after starting the installed Studio'
    }

    # -----------------------------------------------------------------------
    Write-Section '11. Lite profile (-Lite): CLI zip + bundled ui only, no Studio desktop component'

    # A lite-only source folder: just the CLI zip and a SHA256SUMS.txt with only the CLI
    # entry. Success proves that -Lite neither needs nor selects the Studio zip/sum.
    $liteFixtureDir = Join-Path $temp 'fixture lite only'
    New-Item -ItemType Directory -Path $liteFixtureDir -Force | Out-Null
    Copy-Item -LiteralPath (Join-Path $fixtureDir $cliName) -Destination (Join-Path $liteFixtureDir $cliName)
    [System.IO.File]::WriteAllText((Join-Path $liteFixtureDir 'SHA256SUMS.txt'), "$cliHash  $cliName`n", $ascii)

    $liteDir = Join-Path $temp 'install lite'
    $rl1 = Invoke-Installer -Arguments @('-Lite', '-FromDirectory', $liteFixtureDir, '-InstallDir', $liteDir, '-NoPath')
    Assert-True ($rl1.ExitCode -eq 0) '-Lite installs from a CLI-only source folder (no Studio zip / no Studio checksum entry needed)' ("exit=$($rl1.ExitCode); " + (Get-ShortOutput $rl1.Output))
    Assert-True ($rl1.Output -match 'OK\s+AutoAtlas-CLI-') 'lite: the CLI checksum is verified and reported'
    Assert-True ($rl1.Output -notmatch 'AutoAtlas-Studio') 'lite: the run never mentions the Studio zip (never selected/downloaded/extracted)'
    Assert-True ($rl1.Output -match 'Mode\s*:\s*lite') 'lite: the summary prints Mode: lite'
    Assert-True ($rl1.Output -match 'not installed \(lite') 'lite: the summary says the desktop Studio is not installed'
    Assert-True ($rl1.Output -match 'studio \. --open') 'lite: next steps recommend `atlas studio . --open`'

    $liteAtlas = Join-Path $liteDir 'bin\atlas.exe'
    Assert-True (Test-Path -LiteralPath $liteAtlas -PathType Leaf) 'lite: bin\atlas.exe is installed'
    Assert-True (Test-Path -LiteralPath (Join-Path $liteDir 'bin\ui\index.html') -PathType Leaf) 'lite: bin\ui\index.html is installed'
    Assert-True (Test-Path -LiteralPath (Join-Path $liteDir 'bin\ui\app.js') -PathType Leaf) 'lite: bin\ui\app.js is installed'
    Assert-True (Test-Path -LiteralPath (Join-Path $liteDir 'bin\LICENSE.txt') -PathType Leaf) 'lite: LICENSE.txt is kept'
    Assert-True (Test-Path -LiteralPath (Join-Path $liteDir 'bin\README.txt') -PathType Leaf) 'lite: README.txt is kept'
    $vl1 = Get-ExeVersion -ExePath $liteAtlas
    Assert-True ($vl1.ExitCode -eq 0 -and $vl1.Output -match [regex]::Escape($expectedVersion)) 'lite: installed atlas.exe --version reports the expected version' ("exit=$($vl1.ExitCode); output=$($vl1.Output)")

    $liteMeta1 = Get-JsonFile -Path (Join-Path $liteDir 'install.json')
    Assert-True ($null -ne $liteMeta1) 'lite: install.json exists and parses as JSON'
    if ($null -ne $liteMeta1) {
        Assert-True ($liteMeta1.installMode -eq 'lite') 'lite: install.json records installMode=lite'
        Assert-True ($null -eq $liteMeta1.components.studio) 'lite: install.json has no studio component'
        Assert-True ($liteMeta1.components.cli.sha256 -eq $cliHash -and $liteMeta1.components.cli.asset -eq $cliName) 'lite: install.json records the CLI asset and sha256'
        Assert-True (@($liteMeta1.components.cli.files) -contains 'ui/index.html') 'lite: install.json lists the bundled ui files'
        Assert-True ($liteMeta1.path.state -eq 'skipped' -and $liteMeta1.path.binDir -eq (Join-Path $liteDir 'bin')) 'lite: install.json records the skipped PATH and binDir'
        Assert-True ([string]$liteMeta1.versionOutput -match [regex]::Escape($expectedVersion)) 'lite: install.json records the real --version output'
        Assert-True ($liteMeta1.source -eq 'directory' -and $liteMeta1.tag -eq 'v0.3.0-preview' -and $liteMeta1.channel -eq 'preview') 'lite: install.json keeps tag/channel/source fields'
    }
    $liteTop = @(Get-ChildItem -LiteralPath $liteDir -Force | Sort-Object Name | ForEach-Object { $_.Name })
    Assert-True (($liteTop -join ',') -eq 'bin,install.json') 'lite: install dir contains only bin\ and install.json' ("found: $($liteTop -join ', ')")
    Assert-True (-not (Test-Path -LiteralPath (Join-Path $liteDir 'studio'))) 'lite: no studio\ directory is created'
    $liteDesktopHits = @(Get-ChildItem -LiteralPath $liteDir -Recurse -Force -File | Where-Object { $_.Name -eq 'autoatlas-desktop.exe' -or $_.Name -eq 'WebView2Loader.dll' })
    Assert-True ($liteDesktopHits.Count -eq 0) 'lite: no desktop exe or WebView2Loader.dll anywhere under the install dir'
    Assert-True (Test-NoLeftovers -Dir $liteDir) 'lite: no staging/backup/temp metadata leftovers'
    Assert-True ((Get-UserPathValue) -eq $userPathBefore) '-NoPath left the User PATH unchanged (lite install)'

    # Same flag against the full fixture (CLI + Studio zip + both checksum entries):
    # the Studio zip must still not be selected.
    $liteDir2 = Join-Path $temp 'install lite from full fixture'
    $rl2 = Invoke-Installer -Arguments @('-Lite', '-FromDirectory', $fixtureDir, '-InstallDir', $liteDir2, '-NoPath')
    Assert-True ($rl2.ExitCode -eq 0) '-Lite also succeeds with the full fixture (CLI + Studio zip both available)'
    Assert-True ($rl2.Output -notmatch 'AutoAtlas-Studio') '-Lite with the full fixture still never mentions/selects the Studio zip'
    Assert-True (-not (Test-Path -LiteralPath (Join-Path $liteDir2 'studio'))) '-Lite with the full fixture still creates no studio\ directory'
    $liteMeta2 = Get-JsonFile -Path (Join-Path $liteDir2 'install.json')
    Assert-True ($null -ne $liteMeta2 -and $liteMeta2.installMode -eq 'lite' -and $null -eq $liteMeta2.components.studio) '-Lite with the full fixture records installMode=lite and no studio component'

    # -Lite together with -SkipStudio is accepted (same CLI-only result).
    $liteDir3 = Join-Path $temp 'install lite skipstudio'
    $rl3 = Invoke-Installer -Arguments @('-Lite', '-SkipStudio', '-FromDirectory', $liteFixtureDir, '-InstallDir', $liteDir3, '-NoPath')
    Assert-True ($rl3.ExitCode -eq 0) '-Lite -SkipStudio is accepted (exit 0)'
    Assert-True ((Test-Path -LiteralPath (Join-Path $liteDir3 'bin\atlas.exe') -PathType Leaf) -and (-not (Test-Path -LiteralPath (Join-Path $liteDir3 'studio')))) '-Lite -SkipStudio installs the CLI only'

    # -Lite with -SkipCli: usage error, nothing created.
    $liteUsage = Join-Path $temp 'install lite usage'
    $rl4 = Invoke-Installer -Arguments @('-Lite', '-SkipCli', '-FromDirectory', $liteFixtureDir, '-InstallDir', $liteUsage, '-NoPath')
    Assert-True ($rl4.ExitCode -eq 2) '-Lite -SkipCli is a usage error (exit 2)' ("exit=$($rl4.ExitCode); " + (Get-ShortOutput $rl4.Output))
    Assert-True ($rl4.Output -match 'nothing to install') '-Lite -SkipCli explains the conflict'
    Assert-True (-not (Test-Path -LiteralPath $liteUsage)) '-Lite -SkipCli creates no install directory'

    # Idempotent lite re-install.
    $liteAtlasHash = Get-Sha256 -Path $liteAtlas
    $rl5 = Invoke-Installer -Arguments @('-Lite', '-FromDirectory', $liteFixtureDir, '-InstallDir', $liteDir, '-NoPath')
    Assert-True ($rl5.ExitCode -eq 0) 'second -Lite install over the same directory exits 0'
    Assert-True ((Get-Sha256 -Path $liteAtlas) -eq $liteAtlasHash) 'lite: atlas.exe is byte-identical after the idempotent re-install'
    Assert-True ((-not (Test-Path -LiteralPath (Join-Path $liteDir 'studio'))) -and (Test-NoLeftovers -Dir $liteDir)) 'lite: still no studio\ and no leftovers after re-install'
    $liteMeta3 = Get-JsonFile -Path (Join-Path $liteDir 'install.json')
    Assert-True ($null -ne $liteMeta3 -and $liteMeta3.installMode -eq 'lite') 'lite: install.json stays installMode=lite after re-install'

    # Tampered CLI zip is still rejected in lite mode (fresh dir + existing lite install).
    $liteTamperedDir = Join-Path $temp 'fixture lite tampered'
    Copy-FixtureFiles -From $liteFixtureDir -To $liteTamperedDir
    $ltz = Join-Path $liteTamperedDir $cliName
    $fsL = [System.IO.File]::Open($ltz, [System.IO.FileMode]::Append, [System.IO.FileAccess]::Write)
    try { $fsL.WriteByte([byte]0) } finally { $fsL.Close() }
    $liteBad = Join-Path $temp 'install lite bad'
    $rl6 = Invoke-Installer -Arguments @('-Lite', '-FromDirectory', $liteTamperedDir, '-InstallDir', $liteBad, '-NoPath')
    Assert-True ($rl6.ExitCode -eq 1) '-Lite rejects a tampered CLI zip (exit 1)' ("exit=$($rl6.ExitCode); " + (Get-ShortOutput $rl6.Output))
    Assert-True ($rl6.Output -match 'SHA256 mismatch') '-Lite tamper rejection names the SHA256 mismatch'
    Assert-True ((-not (Test-Path -LiteralPath (Join-Path $liteBad 'bin\atlas.exe'))) -and (-not (Test-Path -LiteralPath (Join-Path $liteBad 'install.json')))) '-Lite tamper rejection leaves no atlas.exe and no install.json'
    Assert-True (Test-NoLeftovers -Dir $liteBad) 'lite: no leftovers after the rejected tampered zip'

    $liteBeforeTamper = Get-WorkspaceSummary -Dir $liteDir
    $rl7 = Invoke-Installer -Arguments @('-Lite', '-FromDirectory', $liteTamperedDir, '-InstallDir', $liteDir, '-NoPath')
    Assert-True ($rl7.ExitCode -eq 1 -and $rl7.Output -match 'SHA256 mismatch') '-Lite rejects a tampered CLI zip over an existing lite install'
    Assert-True ((Get-WorkspaceSummary -Dir $liteDir) -eq $liteBeforeTamper) 'the existing lite install is byte-for-byte unchanged after the rejected update'

    # Browser Studio from the lite install: bin\atlas.exe + bin\ui, no desktop shell.
    if ((Test-Path -LiteralPath $demoSrc -PathType Container) -and (Test-Path -LiteralPath $liteAtlas -PathType Leaf)) {
        $liteProj = Join-Path $temp 'studio-project-lite'
        Copy-Item -LiteralPath $demoSrc -Destination $liteProj -Recurse -Force
        $litePort = Get-FreeTcpPort
        $liteOut = Join-Path $temp 'lite-studio-out.txt'
        $liteErr = Join-Path $temp 'lite-studio-err.txt'
        $liteProc = Start-Process -FilePath $liteAtlas -ArgumentList @('studio', ('"' + $liteProj + '"'), '--port', [string]$litePort) -PassThru -WindowStyle Hidden -RedirectStandardOutput $liteOut -RedirectStandardError $liteErr -WorkingDirectory $temp
        $liteReady = $false
        $liteHealth = ''
        for ($lj = 0; $lj -lt 60; $lj++) {
            Start-Sleep -Milliseconds 200
            try {
                $lr = Invoke-WebRequest -Uri "http://127.0.0.1:$litePort/api/health" -UseBasicParsing -TimeoutSec 2 -ErrorAction Stop
                if ($lr.StatusCode -eq 200) { $liteReady = $true; $liteHealth = [string]$lr.Content; break }
            } catch { }
            if ($liteProc.HasExited) { break }
        }
        $liteIndex = ''
        $liteAppOk = $false
        if ($liteReady) {
            try {
                $li = Invoke-WebRequest -Uri "http://127.0.0.1:$litePort/" -UseBasicParsing -TimeoutSec 5 -ErrorAction Stop
                if ($li.StatusCode -eq 200) { $liteIndex = [string]$li.Content }
            } catch { }
            try {
                $la = Invoke-WebRequest -Uri "http://127.0.0.1:$litePort/app.js" -UseBasicParsing -TimeoutSec 5 -ErrorAction Stop
                if ($la.StatusCode -eq 200) {
                    $laBytes = $la.Content
                    if (-not ($laBytes -is [byte[]])) { $laBytes = [System.Text.Encoding]::UTF8.GetBytes([string]$la.Content) }
                    $laSha = [System.Security.Cryptography.SHA256]::Create()
                    $servedAppHash = [BitConverter]::ToString($laSha.ComputeHash($laBytes)).Replace('-', '').ToLowerInvariant()
                    $liteAppOk = ($servedAppHash -eq (Get-Sha256 -Path (Join-Path $liteDir 'bin\ui\app.js')))
                }
            } catch { }
        }
        if (-not $liteProc.HasExited) { try { $liteProc.Kill() } catch { } }
        try { [void]$liteProc.WaitForExit(5000) } catch { }
        $liteOutText = ''
        try { if (Test-Path -LiteralPath $liteOut) { $liteOutText = [System.IO.File]::ReadAllText($liteOut) } } catch { }
        $liteErrText = ''
        try { if (Test-Path -LiteralPath $liteErr) { $liteErrText = [System.IO.File]::ReadAllText($liteErr) } } catch { }
        Assert-True $liteReady 'lite: installed bin\atlas.exe studio starts and GET /api/health returns 200' ("port=$litePort; stdout=" + (Get-ShortOutput $liteOutText 300) + '; stderr=' + (Get-ShortOutput $liteErrText 300))
        Assert-True ($liteHealth -match '"ok"\s*:\s*true') 'lite: /api/health reports ok:true'
        Assert-True ($liteIndex -match 'AutoAtlas') 'lite: GET / returns the Studio index.html'
        Assert-True $liteAppOk 'lite: GET /app.js returns the bundled bin\ui\app.js bytes'
        $liteAssetLine = @($liteOutText -split "`r?`n" | Where-Object { $_ -match 'assets:' } | Select-Object -First 1)
        $liteAssetOk = $false
        if ($liteAssetLine.Count -gt 0) { $liteAssetOk = $liteAssetLine[0].IndexOf((Join-Path $liteDir 'bin\ui'), [System.StringComparison]::OrdinalIgnoreCase) -ge 0 }
        Assert-True $liteAssetOk 'lite: the browser Studio serves assets from the lite install bin\ui' ("assets line: $($liteAssetLine -join ' ')")
        Assert-True (Test-NoLeftovers -Dir $liteDir) 'lite: no leftovers after starting the lite Studio'
    } else {
        Write-Host '  [SKIP] examples\polyglot-demo or the lite atlas.exe is not available'
    }

    # Switching an existing full installation to -Lite converges to the lite layout:
    # the previous studio\ directory is removed after the new CLI passes verification.
    Assert-True (Test-Path -LiteralPath (Join-Path $install1 'studio\autoatlas-desktop.exe') -PathType Leaf) 'precondition: the earlier full install has a studio\ desktop component'
    $rl8 = Invoke-Installer -Arguments @('-Lite', '-FromDirectory', $fixtureDir, '-InstallDir', $install1, '-NoPath')
    Assert-True ($rl8.ExitCode -eq 0) '-Lite over an existing full installation exits 0' ("exit=$($rl8.ExitCode); " + (Get-ShortOutput $rl8.Output))
    Assert-True (-not (Test-Path -LiteralPath (Join-Path $install1 'studio'))) '-Lite over a full installation removes the previous studio\ directory'
    Assert-True ($rl8.Output -notmatch 'AutoAtlas-Studio') '-Lite over a full installation does not select/mention the Studio zip'
    $metaAfterLite = Get-JsonFile -Path (Join-Path $install1 'install.json')
    Assert-True ($null -ne $metaAfterLite -and $metaAfterLite.installMode -eq 'lite' -and $null -eq $metaAfterLite.components.studio) '-Lite over a full installation rewrites install.json as lite with no studio component'
    $convTop = @(Get-ChildItem -LiteralPath $install1 -Force | Sort-Object Name | ForEach-Object { $_.Name })
    Assert-True (($convTop -join ',') -eq 'bin,install.json') '-Lite over a full installation leaves only bin\ and install.json' ("found: $($convTop -join ', ')")
    $vconv = Get-ExeVersion -ExePath $atlas1
    Assert-True ($vconv.ExitCode -eq 0 -and $vconv.Output -match [regex]::Escape($expectedVersion)) 'lite: atlas.exe still runs after the full-to-lite switch'
    Assert-True (Test-NoLeftovers -Dir $install1) 'lite: no leftovers after the full-to-lite switch'
    Assert-True ((Get-UserPathValue) -eq $userPathBefore) '-NoPath left the User PATH unchanged (lite sections)'

    # -----------------------------------------------------------------------
    Write-Section '12. Optional auto-update (-AutoUpdate; OFF by default, daily task registration)'

    # Task Scheduler's action command line is length-limited (schtasks /TR, ~261 chars),
    # so the AutoUpdate installs use a deliberately short temporary root (a<8hex>)
    # instead of the long $temp path used by the other checks. Removed in the main finally.
    $auShortRoot = Join-Path ([System.IO.Path]::GetTempPath()) ('a' + [guid]::NewGuid().ToString('N').Substring(0, 8))
    New-Item -ItemType Directory -Path $auShortRoot -Force | Out-Null

    # --- No flag: nothing update-related is executed or created. ---
    Assert-True ((Test-ScheduledTask -Name $defaultTaskName) -eq $defaultTaskBefore) 'runs without -AutoUpdate did not create/remove the default auto-update task'
    $noUpdateFiles = $true
    foreach ($d in @($install1, $liteDir, $liteDir2)) {
        foreach ($f in @('update.ps1', 'update-state.json', 'update.log')) {
            if (Test-Path -LiteralPath (Join-Path $d $f)) { $noUpdateFiles = $false }
        }
    }
    Assert-True $noUpdateFiles 'earlier installs made without -AutoUpdate contain no update.ps1 / update-state.json / update.log'

    # A decoy sibling update.ps1: if the installer executed it without -AutoUpdate, it
    # would write a marker file. It must NOT be called (run install.ps1 from a copy
    # that sits next to this decoy).
    $sentinelDir = Join-Path $temp 'solo installer with decoy update'
    New-Item -ItemType Directory -Path $sentinelDir -Force | Out-Null
    Copy-Item -LiteralPath $script:InstallerPath -Destination (Join-Path $sentinelDir 'install.ps1')
    $sentinelMarker = Join-Path $temp 'update-sentinel-called.txt'
    $sentinelLines = @(
        ('$marker = ' + "'" + $sentinelMarker + "'"),
        'if (-not (Test-Path -LiteralPath $marker)) { [System.IO.File]::WriteAllText($marker, ''called'') }',
        'exit 0'
    )
    [System.IO.File]::WriteAllText((Join-Path $sentinelDir 'update.ps1'), (($sentinelLines -join "`r`n") + "`r`n"), $ascii)
    $soloDir = Join-Path $temp 'install no flag solo'
    $rs1 = Invoke-Installer -ScriptPath (Join-Path $sentinelDir 'install.ps1') -Arguments @('-Lite', '-FromDirectory', $liteFixtureDir, '-InstallDir', $soloDir, '-NoPath')
    Assert-True ($rs1.ExitCode -eq 0) 'install without -AutoUpdate still succeeds next to a sibling update.ps1' ("exit=$($rs1.ExitCode); " + (Get-ShortOutput $rs1.Output))
    Assert-True (-not (Test-Path -LiteralPath $sentinelMarker)) 'without -AutoUpdate the sibling update.ps1 is NOT executed (decoy marker absent)'
    Assert-True ((-not (Test-Path -LiteralPath (Join-Path $soloDir 'update.ps1'))) -and (-not (Test-Path -LiteralPath (Join-Path $soloDir 'update-state.json'))) -and (-not (Test-Path -LiteralPath (Join-Path $soloDir 'update.log')))) 'without -AutoUpdate no update.ps1 / update-state.json / update.log is created in the install dir'
    Assert-True ((Test-Path -LiteralPath (Join-Path $soloDir 'bin\atlas.exe') -PathType Leaf) -and (Test-Path -LiteralPath (Join-Path $soloDir 'bin\ui\index.html') -PathType Leaf)) 'the no-flag install is complete (CLI + bundled ui)'
    Assert-True ((Test-ScheduledTask -Name $defaultTaskName) -eq $defaultTaskBefore) 'a no-flag run did not change the default auto-update task state'

    # --- Lite + -AutoUpdate: real scheduled task registration (unique temporary name). ---
    $auTaskName = 'AutoAtlas Installer Test ' + [guid]::NewGuid().ToString('N').Substring(0, 8)
    $auTaskTime = '09:07'
    $auDir = Join-Path $auShortRoot 'l'
    $auRepoUpdate = Join-Path $PSScriptRoot 'update.ps1'
    $auRegistered = $false
    try {
        $ra1 = Invoke-Installer -Arguments @('-Lite', '-AutoUpdate', '-TaskName', $auTaskName, '-TaskTime', $auTaskTime, '-FromDirectory', $fixtureDir, '-InstallDir', $auDir, '-NoPath')
        $auRegistered = Test-ScheduledTask -Name $auTaskName
        Assert-True ($ra1.ExitCode -eq 0) '-Lite -AutoUpdate exits 0' ("exit=$($ra1.ExitCode); " + (Get-ShortOutput $ra1.Output))
        Assert-True ($ra1.Output -match 'Auto-update: daily task registered') 'installer output reports that the daily auto-update task was registered'
        Assert-True ($ra1.Output -match [regex]::Escape($auTaskName)) 'installer output names the registered task'
        Assert-True ($ra1.Output -match '-UnregisterAutoUpdate') 'installer output shows how to undo (-UnregisterAutoUpdate)'
        Assert-True ($ra1.Output -match 'docs/UPDATES\.md') 'installer output points to docs/UPDATES.md'
        Assert-True ($ra1.Output -notmatch 'AutoAtlas-Studio') 'Lite + AutoUpdate still never mentions/selects the Studio zip'
        Assert-True ((Test-Path -LiteralPath (Join-Path $auDir 'bin\atlas.exe') -PathType Leaf) -and (Test-Path -LiteralPath (Join-Path $auDir 'bin\ui\app.js') -PathType Leaf)) 'auto-update lite: CLI + bundled ui installed'
        Assert-True (-not (Test-Path -LiteralPath (Join-Path $auDir 'studio'))) 'auto-update lite: no studio\ desktop component'
        $auMeta = Get-JsonFile -Path (Join-Path $auDir 'install.json')
        Assert-True ($null -ne $auMeta -and $auMeta.installMode -eq 'lite' -and $null -eq $auMeta.components.studio) 'auto-update lite: install.json is installMode=lite without a studio component'
        Assert-True (Test-Path -LiteralPath (Join-Path $auDir 'update.ps1') -PathType Leaf) 'update.ps1 was copied into the install dir'
        Assert-True ((Get-Sha256 -Path (Join-Path $auDir 'update.ps1')) -eq (Get-Sha256 -Path $auRepoUpdate)) 'the copied update.ps1 matches scripts/update.ps1 byte-for-byte'
        $auState = Get-JsonFile -Path (Join-Path $auDir 'update-state.json')
        Assert-True ($null -ne $auState) 'update-state.json was written and parses as JSON'
        if ($null -ne $auState) {
            Assert-True ($auState.autoupdate.registered -eq $true) 'update-state.json records autoupdate.registered=true'
            Assert-True ($auState.autoupdate.taskName -eq $auTaskName -and $auState.autoupdate.taskTime -eq $auTaskTime) 'update-state.json records the passed task name and time'
            Assert-True ($auState.autoupdate.schedule -eq 'DAILY') 'update-state.json records schedule=DAILY'
            Assert-True ([string]$auState.autoupdate.script -eq (Join-Path $auDir 'update.ps1')) 'update-state.json points the task at <InstallDir>\update.ps1'
            Assert-True (([string]$auState.autoupdate.action -match '-Quiet') -and ([string]$auState.autoupdate.action -match '-NoPath')) 'the scheduled action runs update.ps1 -Quiet -NoPath'
        }
        Assert-True $auRegistered 'the Windows scheduled task exists (schtasks /Query exit 0)'
        $auXml = Get-ScheduledTaskXml -Name $auTaskName
        Assert-True ($auXml.ExitCode -eq 0 -and $auXml.Xml -match '<DaysInterval>1</DaysInterval>' -and $auXml.Xml -match ('T' + $auTaskTime + ':00')) 'the task XML is a daily trigger at the passed -TaskTime'
        Assert-True ($auXml.Xml -match '<Command>powershell\.exe</Command>' -and $auXml.Xml -match '-Quiet' -and $auXml.Xml -match '-NoPath' -and $auXml.Xml -match [regex]::Escape((Join-Path $auDir 'update.ps1'))) 'the task XML action runs the installed update.ps1 with -Quiet -NoPath'
        Assert-True ($auXml.Xml -match 'InteractiveToken') 'the task XML runs as the current user, interactive logon only'
        Assert-True ((Test-ScheduledTask -Name $defaultTaskName) -eq $defaultTaskBefore) 'registering a custom-named task did not create the default task name'
        Assert-True ((Get-UserPathValue) -eq $userPathBefore) '-NoPath left the User PATH unchanged (auto-update lite)'

        # The documented undo path: the copied update.ps1 -UnregisterAutoUpdate.
        $auUnreg = Invoke-ChildPowerShell -ScriptPath (Join-Path $auDir 'update.ps1') -Arguments @('-UnregisterAutoUpdate', '-InstallDir', $auDir, '-TaskName', $auTaskName)
        Assert-True ($auUnreg.ExitCode -eq 0) 'update.ps1 -UnregisterAutoUpdate exits 0' ("exit=$($auUnreg.ExitCode); " + (Get-ShortOutput $auUnreg.Output))
        $auTaskAfterUnreg = Test-ScheduledTask -Name $auTaskName
        if (-not $auTaskAfterUnreg) { $auRegistered = $false }
        Assert-True (-not $auTaskAfterUnreg) 'the scheduled task is gone after -UnregisterAutoUpdate (schtasks /Query non-zero)'
        $auStateAfter = Get-JsonFile -Path (Join-Path $auDir 'update-state.json')
        Assert-True ($null -ne $auStateAfter -and $auStateAfter.autoupdate.registered -eq $false) 'update-state.json records autoupdate.registered=false after unregister'
        Assert-True ((Test-Path -LiteralPath (Join-Path $auDir 'bin\atlas.exe') -PathType Leaf) -and (Test-Path -LiteralPath (Join-Path $auDir 'update.ps1') -PathType Leaf)) 'unregistering the task keeps the installed files and update.ps1'
    } finally {
        if (Test-ScheduledTask -Name $auTaskName) { Remove-TestScheduledTask -Name $auTaskName }
    }

    # --- Registration failure: invalid -TaskTime. The install must still succeed. ---
    $auBadTimeName = 'AutoAtlas Installer Test badtime ' + [guid]::NewGuid().ToString('N').Substring(0, 6)
    $auFailDir = Join-Path $auShortRoot 'b'
    try {
        $ra2 = Invoke-Installer -Arguments @('-Lite', '-AutoUpdate', '-TaskName', $auBadTimeName, '-TaskTime', 'not-a-time', '-FromDirectory', $liteFixtureDir, '-InstallDir', $auFailDir, '-NoPath')
        Assert-True ($ra2.ExitCode -eq 0) 'a failed auto-update registration still exits 0 (invalid -TaskTime)' ("exit=$($ra2.ExitCode); " + (Get-ShortOutput $ra2.Output 400))
        Assert-True ($ra2.Output -match 'installation succeeded, but auto-update was NOT registered') 'the warning says the installation succeeded but auto-update was NOT registered'
        Assert-True ($ra2.Output -match 'Manual retry') 'the warning includes a manual retry command'
        Assert-True (-not (Test-ScheduledTask -Name $auBadTimeName)) 'no scheduled task was created for the failed registration'
        Assert-True ((Test-Path -LiteralPath (Join-Path $auFailDir 'bin\atlas.exe') -PathType Leaf) -and (Test-Path -LiteralPath (Join-Path $auFailDir 'bin\ui\index.html') -PathType Leaf)) 'the installed files are complete after the failed registration'
        $auFailMeta = Get-JsonFile -Path (Join-Path $auFailDir 'install.json')
        Assert-True ($null -ne $auFailMeta -and $auFailMeta.installMode -eq 'lite') 'install.json is valid after the failed registration'
        Assert-True (-not (Test-Path -LiteralPath (Join-Path $auFailDir 'update-state.json'))) 'no update-state.json is written for the failed registration'
        $auFailV = Get-ExeVersion -ExePath (Join-Path $auFailDir 'bin\atlas.exe')
        Assert-True ($auFailV.ExitCode -eq 0 -and $auFailV.Output -match [regex]::Escape($expectedVersion)) 'the installed atlas.exe still runs after the failed registration'
        Assert-True (Test-NoLeftovers -Dir $auFailDir) 'no staging leftovers after the failed registration'
        Assert-True ((Get-UserPathValue) -eq $userPathBefore) '-NoPath left the User PATH unchanged (failed registration)'
    } finally {
        if (Test-ScheduledTask -Name $auBadTimeName) { Remove-TestScheduledTask -Name $auBadTimeName }
    }

    # --- Registration failure: invalid -TaskName. Same contract: warning, exit 0. ---
    $auBadNameDir = Join-Path $auShortRoot 'n'
    $ra2b = Invoke-Installer -Arguments @('-Lite', '-AutoUpdate', '-TaskName', ('AutoAtlas Bad|Name ' + [guid]::NewGuid().ToString('N').Substring(0, 6)), '-FromDirectory', $liteFixtureDir, '-InstallDir', $auBadNameDir, '-NoPath')
    Assert-True ($ra2b.ExitCode -eq 0) 'a failed auto-update registration still exits 0 (invalid -TaskName)'
    Assert-True ($ra2b.Output -match 'installation succeeded, but auto-update was NOT registered') 'invalid -TaskName warns that auto-update was NOT registered'
    Assert-True ((Test-Path -LiteralPath (Join-Path $auBadNameDir 'bin\atlas.exe') -PathType Leaf) -and (Test-Path -LiteralPath (Join-Path $auBadNameDir 'bin\ui\index.html') -PathType Leaf)) 'the install is complete after the invalid -TaskName registration failure'
    Assert-True (-not (Test-Path -LiteralPath (Join-Path $auBadNameDir 'update-state.json'))) 'no update-state.json after the invalid -TaskName registration'

    # --- A failed install never reaches registration. ---
    $auFailInstallName = 'AutoAtlas Installer Test failinstall ' + [guid]::NewGuid().ToString('N').Substring(0, 6)
    $auFailInstallDir = Join-Path $auShortRoot 'i'
    try {
        $ra3 = Invoke-Installer -Arguments @('-Lite', '-AutoUpdate', '-TaskName', $auFailInstallName, '-FromDirectory', $liteTamperedDir, '-InstallDir', $auFailInstallDir, '-NoPath')
        Assert-True ($ra3.ExitCode -eq 1) 'a failed install with -AutoUpdate still exits 1 (tampered CLI zip)' ("exit=$($ra3.ExitCode); " + (Get-ShortOutput $ra3.Output 400))
        Assert-True ($ra3.Output -match 'SHA256 mismatch') 'the failed install reports the checksum mismatch'
        Assert-True ($ra3.Output -notmatch 'Auto-update: daily task registered') 'no auto-update success is reported for a failed install'
        Assert-True (-not (Test-ScheduledTask -Name $auFailInstallName)) 'no scheduled task exists after a failed install with -AutoUpdate'
        Assert-True (-not (Test-Path -LiteralPath (Join-Path $auFailInstallDir 'bin\atlas.exe'))) 'the failed install left no atlas.exe'
        Assert-True (-not (Test-Path -LiteralPath (Join-Path $auFailInstallDir 'install.json'))) 'the failed install left no install.json'
    } finally {
        if (Test-ScheduledTask -Name $auFailInstallName) { Remove-TestScheduledTask -Name $auFailInstallName }
    }

    # --- Full (default) install + -AutoUpdate: same registration, full layout. ---
    $auFullTask = 'AutoAtlas Installer Test full ' + [guid]::NewGuid().ToString('N').Substring(0, 8)
    $auFullDir = Join-Path $auShortRoot 'f'
    $auFullRegistered = $false
    try {
        $ra4 = Invoke-Installer -Arguments @('-AutoUpdate', '-TaskName', $auFullTask, '-TaskTime', '21:43', '-FromDirectory', $fixtureDir, '-InstallDir', $auFullDir, '-NoPath')
        $auFullRegistered = Test-ScheduledTask -Name $auFullTask
        Assert-True ($ra4.ExitCode -eq 0) 'full install + -AutoUpdate exits 0' ("exit=$($ra4.ExitCode); " + (Get-ShortOutput $ra4.Output 400))
        Assert-True ($ra4.Output -match 'Auto-update: daily task registered') 'full install + -AutoUpdate reports the registration'
        $auFullMeta = Get-JsonFile -Path (Join-Path $auFullDir 'install.json')
        Assert-True ($null -ne $auFullMeta -and $auFullMeta.installMode -eq 'full' -and $null -ne $auFullMeta.components.studio) 'full + AutoUpdate keeps installMode=full with the studio component'
        Assert-True ((Test-Path -LiteralPath (Join-Path $auFullDir 'studio\autoatlas-desktop.exe') -PathType Leaf) -and (Test-Path -LiteralPath (Join-Path $auFullDir 'update.ps1') -PathType Leaf)) 'full + AutoUpdate installs the desktop component and copies update.ps1'
        $auFullState = Get-JsonFile -Path (Join-Path $auFullDir 'update-state.json')
        Assert-True ($null -ne $auFullState -and $auFullState.autoupdate.registered -eq $true -and $auFullState.autoupdate.taskName -eq $auFullTask -and $auFullState.autoupdate.taskTime -eq '21:43') 'full + AutoUpdate writes update-state.json for the task/time'
        Assert-True $auFullRegistered 'full + AutoUpdate: the scheduled task exists'
        $auFullXml = Get-ScheduledTaskXml -Name $auFullTask
        Assert-True ($auFullXml.ExitCode -eq 0 -and $auFullXml.Xml -match 'T21:43:00') 'full + AutoUpdate: task XML uses the passed daily time'
        $auFullUnreg = Invoke-ChildPowerShell -ScriptPath (Join-Path $auFullDir 'update.ps1') -Arguments @('-UnregisterAutoUpdate', '-InstallDir', $auFullDir, '-TaskName', $auFullTask)
        if ($auFullUnreg.ExitCode -eq 0) { $auFullRegistered = Test-ScheduledTask -Name $auFullTask }
        Assert-True ($auFullUnreg.ExitCode -eq 0 -and (-not $auFullRegistered)) 'full + AutoUpdate: -UnregisterAutoUpdate removes the task'
        Assert-True ((Get-UserPathValue) -eq $userPathBefore) '-NoPath left the User PATH unchanged (auto-update full)'
    } finally {
        if (Test-ScheduledTask -Name $auFullTask) { Remove-TestScheduledTask -Name $auFullTask }
    }

    # -----------------------------------------------------------------------
    Write-Section '13. Final checks (User PATH + auto-update task cleanup)'
    Assert-True ((Get-UserPathValue) -eq $userPathBefore) 'User PATH is exactly the same before and after the whole test run'
    Assert-True ((Test-ScheduledTask -Name $defaultTaskName) -eq $defaultTaskBefore) 'the default AutoAtlas Auto Update task was never created/removed by the tests'
    Assert-True (-not (Test-ScheduledTask -Name $auTaskName)) 'cleanup: the lite test task does not exist at the end'
    Assert-True (-not (Test-ScheduledTask -Name $auFullTask)) 'cleanup: the full test task does not exist at the end'
} catch {
    $fatal = $_.Exception.Message
} finally {
    if ($KeepTemp) {
        Write-Host ''
        Write-Host "Kept temp directory: $temp"
    } else {
        try {
            if ([System.IO.Directory]::Exists($temp) -and $temp.StartsWith($baseTemp, [System.StringComparison]::OrdinalIgnoreCase)) {
                [System.IO.Directory]::Delete($temp, $true)
            }
        } catch {
            Write-Host "warning: could not remove the temp directory ${temp}: $($_.Exception.Message)" -ForegroundColor Yellow
        }
    }
    # Short temporary root used by the AutoUpdate installs (see section 12).
    if ($auShortRoot -and [System.IO.Directory]::Exists($auShortRoot)) {
        if ($KeepTemp) {
            Write-Host "Kept auto-update temp directory: $auShortRoot"
        } else {
            try { [System.IO.Directory]::Delete($auShortRoot, $true) } catch { Write-Host "warning: could not remove the auto-update temp directory ${auShortRoot}: $($_.Exception.Message)" -ForegroundColor Yellow }
        }
    }
}

Write-Host ''
if ($fatal) {
    Write-Host "TEST HARNESS ERROR: $fatal" -ForegroundColor Red
    exit 1
}
if ($script:Failures.Count -eq 0) {
    Write-Host "ALL PASS: $($script:Checks) checks passed" -ForegroundColor Green
    exit 0
}
Write-Host "FAILED: $($script:Failures.Count) of $($script:Checks) checks failed:" -ForegroundColor Red
foreach ($name in $script:Failures) { Write-Host "  - $name" -ForegroundColor Red }
exit 1
