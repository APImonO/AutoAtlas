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

function Invoke-Installer {
    param([string[]]$Arguments)
    $shell = Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe'
    $previous = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    $code = -999
    $text = ''
    try {
        $lines = @(& $shell -NoProfile -ExecutionPolicy Bypass -File $script:InstallerPath @Arguments 2>&1 | ForEach-Object { $_.ToString() })
        $code = $LASTEXITCODE
        $text = ($lines -join "`n")
    } finally {
        $ErrorActionPreference = $previous
    }
    return [pscustomobject]@{ ExitCode = $code; Output = $text }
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
    Write-Section '11. Final User PATH check'
    Assert-True ((Get-UserPathValue) -eq $userPathBefore) 'User PATH is exactly the same before and after the whole test run'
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
