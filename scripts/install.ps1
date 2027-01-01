<#
.SYNOPSIS
    Installs AutoAtlas CLI and (by default) the Atlas Studio desktop shell for the
    current user on Windows x64 (preview). Use -Lite for the CLI + browser Studio only.

.DESCRIPTION
    Downloads the AutoAtlas CLI zip, optionally the Atlas Studio desktop zip, and
    SHA256SUMS.txt from the GitHub release identified by -Tag, verifies every selected
    zip against SHA256SUMS.txt and only then extracts and installs it. No administrator
    rights are required and no external tools (gh, git, curl.exe) are used.

    Two install profiles (recorded as "installMode" in install.json):

      full   (default) CLI + Atlas Studio desktop shell. Downloads the CLI zip
                       (~3.5 MB) and the Studio zip (~15.3 MB).
      lite   (-Lite)   CLI only: atlas.exe plus the bundled ui\ web assets for the
                       browser Studio (`atlas studio . --open`). Downloads the CLI zip
                       only (~3.5 MB): no Studio zip, no WebView2, no studio\ directory.
                       If a previous full install exists in -InstallDir, its studio\
                       directory is removed once the lite CLI has passed verification
                       (close the desktop app first).

    Install layout under -InstallDir (all files from each selected zip are kept):
        bin\atlas.exe                    AutoAtlas CLI (+ LICENSE.txt, README.txt, ui\ UI assets)
        studio\autoatlas-desktop.exe     full mode only: Atlas Studio desktop shell
                                         (+ WebView2Loader.dll, LICENSE.txt, README.txt, ui\)
        install.json                     installation metadata written by this script
                                         (includes installMode: "full" or "lite")

    By default the bin directory is appended to the *User* PATH when it is not already
    present (case-insensitive, no duplicates). Use -NoPath to leave PATH completely
    untouched. A new terminal is needed to pick up the change.

    Verification happens before anything is extracted. Extraction goes to a staging
    folder inside -InstallDir; each component directory is then swapped into place.
    If anything fails during the swap or the post-install `atlas.exe --version` check,
    the previous directories are restored. A failed download or checksum check never
    touches the existing installation.

    Auto update is OFF by default. With -AutoUpdate, only after the installation has
    succeeded and install.json has been written, the installer registers a daily
    Task Scheduler task for the current user by running:
        update.ps1 -RegisterAutoUpdate -InstallDir <dir> -TaskName <name> -TaskTime <HH:mm>
    (default task name "AutoAtlas Auto Update", default time 09:00; override with
    -TaskName / -TaskTime). Registration never fetches a feed and never updates now.
    Registration failures are a warning only: the installed product stays in place and
    the installer still exits 0. Without -AutoUpdate no update script is looked up,
    downloaded or executed and no scheduled task or update-state file is created.
    update.ps1 is taken from the same folder as this script when present, otherwise it
    is downloaded from the AutoAtlas main branch to a temporary file. See
    docs/UPDATES.md for the updater, its limits and how to unregister.

    Exit codes:
        0  installed (or installed again) and verified (auto-update registration
           failure does NOT change this; it is only a warning)
        1  download, checksum, extraction, install or verification failure
        2  invalid arguments / usage error

.PARAMETER Tag
    GitHub release tag to download from. Default: v0.3.0-preview.
    Ignored when -FromDirectory is used (the tag is still recorded in install.json).

.PARAMETER InstallDir
    Target directory. Default: $env:LOCALAPPDATA\AutoAtlas. Only its bin and studio
    subdirectories are replaced; other files in the directory are left alone.

.PARAMETER NoPath
    Do not read or modify the User PATH at all. Commands are printed with full paths.

.PARAMETER FromDirectory
    Offline / local install: read the zip archives and SHA256SUMS.txt from this
    directory and never touch the network. SHA256 checksums are still enforced.

.PARAMETER Lite
    Lightweight install: download and install only the CLI zip (atlas.exe + bundled
    ui\ assets). The Studio desktop zip is not downloaded, extracted or installed;
    no WebView2 is needed and no studio\ directory is created. Equivalent to also
    passing -SkipStudio. Cannot be combined with -SkipCli (usage error, exit 2).
    If -InstallDir already contains a full install, the old studio\ directory is
    removed after the new CLI has passed verification.

.PARAMETER SkipStudio
    Do not install the Atlas Studio desktop component. For the CLI-only profile use
    -Lite instead: it also removes a previously installed studio\ directory.

.PARAMETER SkipCli
    Do not install the atlas CLI. No PATH change and no `atlas.exe --version` check.
    Cannot be combined with -Lite or -SkipStudio.

.PARAMETER AutoUpdate
    OFF by default. Opt in to daily auto-update for the current user: after the
    installation has succeeded and install.json has been written, run
    `update.ps1 -RegisterAutoUpdate` (via Windows PowerShell) to register a daily
    Task Scheduler task. This does not fetch a feed and does not update now. If
    registration fails the installer prints a warning with a manual retry command
    and still exits 0 (the installed files are NOT rolled back). Skipped with a
    warning when no CLI was installed (-SkipCli). Without this switch nothing
    related to update.ps1 runs.

.PARAMETER TaskName
    Task Scheduler task name used with -AutoUpdate. Default: AutoAtlas Auto Update.
    Ignored without -AutoUpdate. Passed through to update.ps1 (which validates it).

.PARAMETER TaskTime
    Local daily time (HH:mm, 24-hour) used with -AutoUpdate. Default: 09:00.
    Ignored without -AutoUpdate. Passed through to update.ps1 (invalid values make
    registration fail with a warning; the installation itself still succeeds).

.EXAMPLE
    powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\install.ps1 -Lite

    Recommended lightweight install: CLI + bundled browser Studio UI only (about
    3.5 MB download, no desktop shell, no WebView2). Afterwards run:
        atlas studio . --open

.EXAMPLE
    powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\install.ps1 -Lite -AutoUpdate

    Lightweight install that also registers the daily auto-update task (default
    09:00, current user). Undo with:
        powershell -NoProfile -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\AutoAtlas\update.ps1" -UnregisterAutoUpdate

.EXAMPLE
    powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\install.ps1 -Lite -AutoUpdate -TaskName "AutoAtlas Auto Update" -TaskTime 09:00

    Same, with an explicit task name and local daily time. A bad task name/time only
    makes the registration fail (warning); the installation still succeeds.
    powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\install.ps1

    Full install (default): CLI + Atlas Studio desktop shell. Installs into
    %LOCALAPPDATA%\AutoAtlas and adds its bin folder to the User PATH.

.EXAMPLE
    powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\install.ps1 -Tag v0.3.0-preview

.EXAMPLE
    powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\install.ps1 -FromDirectory .\release-assets -InstallDir C:\Tools\AutoAtlas -NoPath

    Offline install from a local folder (zips + SHA256SUMS.txt), no PATH changes.

.NOTES
    Windows x64 preview. The binaries are unsigned. Auto-update is OFF by default;
    pass -AutoUpdate to register a daily task (see docs/UPDATES.md).
    Requires Windows PowerShell 5.1 or PowerShell 7.
    `atlas studio . --open` is provided by the refreshed CLI build; older builds
    still serve the browser Studio with plain `atlas studio .` (open the printed URL).
#>
#requires -Version 5.1
[CmdletBinding()]
param(
    [string]$Tag = 'v0.3.0-preview',
    [string]$InstallDir = '',
    [switch]$NoPath,
    [string]$FromDirectory = '',
    [switch]$Lite,
    [switch]$SkipStudio,
    [switch]$SkipCli,
    [switch]$AutoUpdate,
    [string]$TaskName = 'AutoAtlas Auto Update',
    [string]$TaskTime = '09:00'
)

Set-StrictMode -Version 2
$ErrorActionPreference = 'Stop'

$script:ReleaseBaseUrl = 'https://github.com/APImonO/AutoAtlas-releases/releases/download'
$script:SumsFileName = 'SHA256SUMS.txt'
$script:SafeTagPattern = '^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$'
$script:AssetNamePattern = '^AutoAtlas-(CLI|Studio)-v([0-9]+\.[0-9]+\.[0-9]+)-windows-x64\.zip$'

function Write-Step {
    param([string]$Message)
    Write-Host "==> $Message" -ForegroundColor Cyan
}

function Write-Warn {
    param([string]$Message)
    Write-Host "warning: $Message" -ForegroundColor Yellow
}

function Fail-Usage {
    param([string]$Message)
    Write-Host "install.ps1: $Message" -ForegroundColor Red
    Write-Host 'Run with -? or Get-Help .\scripts\install.ps1 -Detailed for usage.' -ForegroundColor Red
    exit 2
}

function Get-NormalizedFullPath {
    param([string]$Path)
    $full = [System.IO.Path]::GetFullPath($Path)
    $root = [System.IO.Path]::GetPathRoot($full)
    if ($full.Length -gt $root.Length) {
        $full = $full.TrimEnd([char[]]@([char]92, [char]47))
    }
    return $full
}

function Get-Sha256Hex {
    param([string]$Path)
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Read-ChecksumFile {
    param([string]$Path)
    $map = @{}
    $count = 0
    foreach ($raw in @(Get-Content -LiteralPath $Path -ErrorAction Stop)) {
        $line = [string]$raw
        if ($line.Length -gt 0 -and $line[0] -eq [char]0xFEFF) { $line = $line.Substring(1) }
        if ([string]::IsNullOrWhiteSpace($line)) { continue }
        $m = [regex]::Match($line, '^([0-9a-fA-F]{64})[ \t]+\*?(\S[^\r\n]*?)\s*$')
        if (-not $m.Success) { throw "malformed line in $($script:SumsFileName): $line" }
        $hash = $m.Groups[1].Value.ToLowerInvariant()
        $name = $m.Groups[2].Value.Trim()
        if ($name -match '[\\/]' -or $name -eq '.' -or $name -eq '..') { throw "unsafe file name in $($script:SumsFileName): $name" }
        if ($map.ContainsKey($name)) {
            if ($map[$name] -ne $hash) { throw "conflicting checksum entries for $name in $($script:SumsFileName)" }
        } else {
            $map[$name] = $hash
        }
        $count++
    }
    if ($count -eq 0) { throw "$($script:SumsFileName) contains no checksum entries" }
    return $map
}

function Assert-SafeZipEntries {
    param([string]$ZipPath)
    Add-Type -AssemblyName System.IO.Compression.FileSystem -ErrorAction Stop
    $zip = [System.IO.Compression.ZipFile]::OpenRead($ZipPath)
    try {
        foreach ($entry in $zip.Entries) {
            $name = $entry.FullName
            if ([string]::IsNullOrEmpty($name)) { continue }
            $normalized = $name.Replace('\', '/')
            if ($normalized.StartsWith('/') -or $normalized -match '^[A-Za-z]:' -or $normalized -match '(^|/)\.\.(/|$)') {
                throw "archive $([System.IO.Path]::GetFileName($ZipPath)) contains an unsafe entry path: $name"
            }
        }
    } finally {
        $zip.Dispose()
    }
}

function Invoke-DownloadFile {
    param([string]$Uri, [string]$Destination)
    try {
        Invoke-WebRequest -Uri $Uri -OutFile $Destination -UseBasicParsing -TimeoutSec 300 -ErrorAction Stop
    } catch {
        throw "download failed: $Uri -- $($_.Exception.Message)"
    }
    if (-not (Test-Path -LiteralPath $Destination -PathType Leaf)) { throw "download produced no file: $Uri" }
    if ((Get-Item -LiteralPath $Destination).Length -le 0) { throw "download is empty: $Uri" }
}

function Remove-DirectoryTree {
    # Deletes one directory tree, but only when it is strictly inside -AllowedRoot.
    # Uses System.IO so that the scope check is enforced here, whatever the caller passes.
    param([string]$Path, [string]$AllowedRoot)
    if ([string]::IsNullOrWhiteSpace($Path) -or [string]::IsNullOrWhiteSpace($AllowedRoot)) { return }
    $fullPath = Get-NormalizedFullPath -Path $Path
    $fullRoot = Get-NormalizedFullPath -Path $AllowedRoot
    $prefix = $fullRoot.TrimEnd('\') + '\'
    if (-not $fullPath.StartsWith($prefix, [System.StringComparison]::OrdinalIgnoreCase)) { return }
    if ([System.IO.Directory]::Exists($fullPath)) { [System.IO.Directory]::Delete($fullPath, $true) }
}

function Restore-SwappedComponents {
    param($Swaps, [string]$AllowedRoot)
    for ($i = $Swaps.Count - 1; $i -ge 0; $i--) {
        $s = $Swaps[$i]
        if ($s.Moved -and (Test-Path -LiteralPath $s.Target)) {
            try { Remove-DirectoryTree -Path $s.Target -AllowedRoot $AllowedRoot } catch { }
        }
        if ($s.Backup -and (Test-Path -LiteralPath $s.Backup)) {
            Move-Item -LiteralPath $s.Backup -Destination $s.Target -ErrorAction SilentlyContinue
        }
    }
}

# ---------------------------------------------------------------------------
# Argument validation (usage errors exit 2 before any file or network access)
# ---------------------------------------------------------------------------
if ($Lite -and $SkipCli) { Fail-Usage 'nothing to install: -Lite cannot be combined with -SkipCli (the lite profile is CLI only).' }
if ($SkipCli -and $SkipStudio) { Fail-Usage 'nothing to install: -SkipCli and -SkipStudio cannot be combined.' }

# Lite = CLI zip only (atlas.exe + bundled ui\ for the browser Studio). Default = full
# (CLI + Atlas Studio desktop shell). -SkipCli / -SkipStudio are advanced component filters.
$installCli = -not $SkipCli
$installStudio = (-not $SkipStudio) -and (-not $Lite)
$installMode = 'full'
if ($Lite) { $installMode = 'lite' }

if ($Tag -notmatch $script:SafeTagPattern -or $Tag.Contains('..')) { Fail-Usage "-Tag is not a valid release tag: '$Tag'" }

if ([string]::IsNullOrWhiteSpace($InstallDir)) {
    if ([string]::IsNullOrWhiteSpace($env:LOCALAPPDATA)) { Fail-Usage '-InstallDir was not given and %LOCALAPPDATA% is not set.' }
    $InstallDir = Join-Path $env:LOCALAPPDATA 'AutoAtlas'
}
try {
    $InstallDir = Get-NormalizedFullPath -Path ($ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($InstallDir))
} catch {
    Fail-Usage ("invalid -InstallDir: " + $_.Exception.Message)
}
if ($InstallDir.Length -le [System.IO.Path]::GetPathRoot($InstallDir).Length) { Fail-Usage '-InstallDir must not be a drive root.' }
if (Test-Path -LiteralPath $InstallDir -PathType Leaf) { Fail-Usage "-InstallDir points to an existing file: $InstallDir" }
if (-not $NoPath -and $installCli -and ($InstallDir -match '[;"<>|]')) {
    Fail-Usage '-InstallDir contains characters that cannot be added to the User PATH; choose another directory or pass -NoPath.'
}

$offline = -not [string]::IsNullOrWhiteSpace($FromDirectory)
if ($offline) {
    if (-not (Test-Path -LiteralPath $FromDirectory -PathType Container)) { Fail-Usage "-FromDirectory not found: $FromDirectory" }
    $FromDirectory = (Resolve-Path -LiteralPath $FromDirectory).ProviderPath
}

# ---------------------------------------------------------------------------
# Install
# ---------------------------------------------------------------------------
$exitCode = 0
$failureMessage = $null
$workDir = $null
$stageDir = $null
$createdInstallDir = $false
$productVersion = $null

try {
    $assets = @()
    if ($installCli) {
        $assets += @{ Kind = 'CLI'; Dir = 'bin'; Label = 'AutoAtlas CLI'; Pattern = '^AutoAtlas-CLI-v([0-9]+\.[0-9]+\.[0-9]+)-windows-x64\.zip$'; Name = $null; Sha256 = $null; Path = $null; Bytes = [int64]0; Version = $null; Files = @() }
    }
    if ($installStudio) {
        $assets += @{ Kind = 'Studio'; Dir = 'studio'; Label = 'Atlas Studio'; Pattern = '^AutoAtlas-Studio-v([0-9]+\.[0-9]+\.[0-9]+)-windows-x64\.zip$'; Name = $null; Sha256 = $null; Path = $null; Bytes = [int64]0; Version = $null; Files = @() }
    }

    $workDir = Join-Path ([System.IO.Path]::GetTempPath()) ('autoatlas-install-' + [guid]::NewGuid().ToString('N').Substring(0, 12))
    $downloadDir = Join-Path $workDir 'download'
    New-Item -ItemType Directory -Path $downloadDir -Force | Out-Null

    $sumsLocal = Join-Path $downloadDir $script:SumsFileName
    if ($offline) {
        Write-Step "Offline source: $FromDirectory"
        $sumsSource = Join-Path $FromDirectory $script:SumsFileName
        if (-not (Test-Path -LiteralPath $sumsSource -PathType Leaf)) {
            throw "missing $($script:SumsFileName) in -FromDirectory: $FromDirectory"
        }
        Copy-Item -LiteralPath $sumsSource -Destination $sumsLocal -Force
    } else {
        Write-Step "Fetching $($script:SumsFileName) for release $Tag ..."
        try {
            [System.Net.ServicePointManager]::SecurityProtocol = [System.Net.ServicePointManager]::SecurityProtocol -bor [System.Net.SecurityProtocolType]::Tls12
        } catch { }
        Invoke-DownloadFile -Uri "$($script:ReleaseBaseUrl)/$Tag/$($script:SumsFileName)" -Destination $sumsLocal
    }

    $checksums = Read-ChecksumFile -Path $sumsLocal

    $selected = @()
    foreach ($a in $assets) {
        $names = @($checksums.Keys | Where-Object { $_ -match $a.Pattern } | Sort-Object)
        if ($names.Count -eq 0) { throw "$($script:SumsFileName) does not list an AutoAtlas-$($a.Kind) v*-windows-x64.zip asset" }
        if ($names.Count -gt 1) { throw "$($script:SumsFileName) lists more than one AutoAtlas-$($a.Kind) asset: $($names -join ', ')" }
        $name = [string]$names[0]
        $m = [regex]::Match($name, $a.Pattern)
        if (-not $m.Success) { throw "unexpected asset name in $($script:SumsFileName): $name" }
        if ($name -notmatch $script:AssetNamePattern) { throw "unexpected asset name in $($script:SumsFileName): $name" }
        $a.Name = $name
        $a.Sha256 = ([string]$checksums[$name]).ToLowerInvariant()
        $a.Version = $m.Groups[1].Value
        $a.Path = Join-Path $downloadDir $name
        $selected += $a
    }

    $versions = @($selected | ForEach-Object { $_.Version } | Select-Object -Unique)
    if ($versions.Count -gt 1) { throw "release assets have inconsistent versions: $($versions -join ', ')" }
    $productVersion = [string]$versions[0]

    foreach ($item in $selected) {
        if ($offline) {
            $src = Join-Path $FromDirectory $item.Name
            if (-not (Test-Path -LiteralPath $src -PathType Leaf)) { throw "missing release asset in -FromDirectory: $($item.Name)" }
            Copy-Item -LiteralPath $src -Destination $item.Path -Force
        } else {
            Write-Step "Downloading $($item.Name) ..."
            Invoke-DownloadFile -Uri "$($script:ReleaseBaseUrl)/$Tag/$($item.Name)" -Destination $item.Path
        }
        $item.Bytes = [int64](Get-Item -LiteralPath $item.Path).Length
    }

    # Verify every selected archive BEFORE anything is extracted or touched.
    Write-Step 'Verifying SHA256 checksums ...'
    foreach ($item in $selected) {
        $actual = Get-Sha256Hex -Path $item.Path
        if ($actual -ne $item.Sha256) {
            throw "SHA256 mismatch for $($item.Name): expected $($item.Sha256) but got $actual. Nothing was extracted; the existing installation is unchanged."
        }
        Write-Host ("    OK  {0}  ({1} bytes)" -f $item.Name, $item.Bytes)
    }

    if (-not (Test-Path -LiteralPath $InstallDir -PathType Container)) {
        New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null
        $createdInstallDir = $true
    }
    $stageDir = Join-Path $InstallDir ('.autoatlas-staging-' + [guid]::NewGuid().ToString('N').Substring(0, 12))
    New-Item -ItemType Directory -Path $stageDir -Force | Out-Null

    foreach ($item in $selected) {
        Write-Step "Extracting $($item.Name) ..."
        Assert-SafeZipEntries -ZipPath $item.Path
        $componentDir = Join-Path $stageDir $item.Dir
        New-Item -ItemType Directory -Path $componentDir -Force | Out-Null
        Expand-Archive -LiteralPath $item.Path -DestinationPath $componentDir -Force -ErrorAction Stop

        if ($item.Kind -eq 'CLI') {
            $required = @('atlas.exe')
        } else {
            $required = @('autoatlas-desktop.exe', 'WebView2Loader.dll')
        }
        foreach ($req in $required) {
            $rp = Join-Path $componentDir $req
            if (-not (Test-Path -LiteralPath $rp -PathType Leaf)) {
                throw "unexpected archive layout for $($item.Name): $req was not found at the zip root"
            }
            if ((Get-Item -LiteralPath $rp).Length -le 0) { throw "unexpected archive content for $($item.Name): $req is empty" }
        }
        $files = @(Get-ChildItem -LiteralPath $componentDir -Recurse -File | Sort-Object FullName | ForEach-Object { $_.FullName.Substring($componentDir.Length).TrimStart('\').Replace('\', '/') })
        $item.Files = $files
    }

    # Swap the staged component directories into place; keep the old ones until
    # the new installation has passed `atlas.exe --version`.
    $swaps = New-Object System.Collections.ArrayList
    $token = [guid]::NewGuid().ToString('N').Substring(0, 8)
    $versionOutput = $null
    try {
        foreach ($item in $selected) {
            $target = Join-Path $InstallDir $item.Dir
            $staged = Join-Path $stageDir $item.Dir
            $backup = $null
            if (Test-Path -LiteralPath $target) {
                $backup = Join-Path $InstallDir ('.autoatlas-backup-' + $item.Dir + '-' + $token)
                Move-Item -LiteralPath $target -Destination $backup -ErrorAction Stop
            }
            $swap = @{ Dir = $item.Dir; Target = $target; Backup = $backup; Moved = $false }
            [void]$swaps.Add($swap)
            Move-Item -LiteralPath $staged -Destination $target -ErrorAction Stop
            $swap.Moved = $true
        }

        if ($installCli) {
            Write-Step 'Verifying installed atlas.exe --version ...'
            $installedAtlas = Join-Path $InstallDir 'bin\atlas.exe'
            $previousEap = $ErrorActionPreference
            $ErrorActionPreference = 'Continue'
            try {
                $versionOutput = (@(& $installedAtlas --version 2>&1 | ForEach-Object { $_.ToString() }) -join "`n").Trim()
                $versionExit = $LASTEXITCODE
            } finally {
                $ErrorActionPreference = $previousEap
            }
            if ($versionExit -ne 0) { throw "atlas.exe --version failed with exit code $versionExit. Output: $versionOutput" }
            if ($versionOutput -notmatch [regex]::Escape($productVersion)) { throw "unexpected version output '$versionOutput' (expected it to mention $productVersion)" }
            Write-Host "    $versionOutput"
        }
    } catch {
        $reason = $_.Exception.Message
        Restore-SwappedComponents -Swaps $swaps -AllowedRoot $InstallDir
        throw "installation failed; changes were rolled back: $reason"
    }

    # Success: the old directories are no longer needed.
    foreach ($swap in $swaps) {
        if ($swap.Backup -and (Test-Path -LiteralPath $swap.Backup)) {
            try {
                Remove-DirectoryTree -Path $swap.Backup -AllowedRoot $InstallDir
            } catch {
                Write-Warn "the previous '$($swap.Dir)' files are still at $($swap.Backup) (a running program may lock them). Close AutoAtlas and delete that folder later."
            }
        }
    }

    # Lite profile: converge to the CLI-only layout. A previous full install may have
    # left a studio\ directory behind; remove it now that the new CLI has passed
    # verification. (-SkipStudio without -Lite keeps the old directory untouched.)
    if ($Lite -and $installCli) {
        $oldStudio = Join-Path $InstallDir 'studio'
        if (Test-Path -LiteralPath $oldStudio -PathType Container) {
            try {
                Remove-DirectoryTree -Path $oldStudio -AllowedRoot $InstallDir
                if (Test-Path -LiteralPath $oldStudio) { throw 'the directory still exists' }
                Write-Step "Removed the previous desktop component: $oldStudio (lite profile)"
            } catch {
                Write-Warn "the previous desktop component could not be removed: $oldStudio ($($_.Exception.Message)). Close the desktop app and delete that folder for a pure lite layout."
            }
        }
    }

    # User PATH (only when not -NoPath and the CLI was installed).
    $binDir = Join-Path $InstallDir 'bin'
    $pathState = 'skipped'
    if ($NoPath) {
        Write-Step 'User PATH: skipped (-NoPath).'
    } elseif (-not $installCli) {
        Write-Step 'User PATH: skipped (CLI was not installed).'
    } else {
        try {
            $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
            if ($null -eq $userPath) { $userPath = '' }
            $already = $false
            foreach ($rawEntry in ($userPath -split ';')) {
                $entry = ([string]$rawEntry).Trim().Trim('"')
                if ($entry.Length -eq 0) { continue }
                $expanded = [Environment]::ExpandEnvironmentVariables($entry)
                try { $entryFull = Get-NormalizedFullPath -Path $expanded } catch { $entryFull = $expanded.TrimEnd('\') }
                if ([string]::Equals($entryFull, $binDir, [System.StringComparison]::OrdinalIgnoreCase)) { $already = $true; break }
            }
            if ($already) {
                $pathState = 'already-present'
                Write-Step "User PATH already contains $binDir (no change)."
            } else {
                if ($userPath.Trim().Length -eq 0) { $newPath = $binDir }
                else { $newPath = $userPath.TrimEnd(';') + ';' + $binDir }
                [Environment]::SetEnvironmentVariable('Path', $newPath, 'User')
                $pathState = 'added'
                Write-Step "Added to User PATH: $binDir"
            }
        } catch {
            $pathState = 'error'
            Write-Warn "could not update the User PATH: $($_.Exception.Message)"
            Write-Warn "Add '$binDir' to your User PATH manually, or call atlas.exe by its full path."
        }
    }

    # install.json (metadata only; a failure here does not undo the installation).
    $metaPath = Join-Path $InstallDir 'install.json'
    try {
        $meta = [ordered]@{
            schemaVersion = 1
            product = 'AutoAtlas'
            version = $productVersion
            tag = $Tag
            channel = 'preview'
            installedAt = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
            installDir = $InstallDir
            source = $(if ($offline) { 'directory' } else { 'github-release' })
            installMode = $installMode
            path = [ordered]@{ state = $pathState; binDir = $(if ($installCli) { $binDir } else { $null }) }
            versionOutput = $versionOutput
            components = [ordered]@{}
        }
        foreach ($item in $selected) {
            $meta.components[$item.Kind.ToLowerInvariant()] = [ordered]@{
                asset = $item.Name
                sha256 = $item.Sha256
                bytes = [int64]$item.Bytes
                files = @($item.Files)
            }
        }
        $metaJson = $meta | ConvertTo-Json -Depth 6
        $tmpMeta = Join-Path $InstallDir ('.install.json.' + $token + '.tmp')
        $utf8NoBom = New-Object System.Text.UTF8Encoding($false)
        [System.IO.File]::WriteAllText($tmpMeta, $metaJson + "`r`n", $utf8NoBom)
        Move-Item -LiteralPath $tmpMeta -Destination $metaPath -Force
    } catch {
        Write-Warn "could not write install.json: $($_.Exception.Message)"
        $metaPath = $null
    }

    Write-Host ''
    Write-Host "AutoAtlas $productVersion installed to $InstallDir" -ForegroundColor Green
    if ($installCli) { Write-Host "  CLI     : $binDir\atlas.exe" }
    if ($installStudio) {
        Write-Host "  Studio  : $(Join-Path $InstallDir 'studio')\autoatlas-desktop.exe  (desktop shell)"
    } elseif ($Lite) {
        Write-Host '  Studio  : not installed (lite: browser Studio uses the CLI + bundled ui\ assets)'
    } else {
        Write-Host '  Studio  : not installed (-SkipStudio)'
    }
    Write-Host "  Mode    : $installMode"
    if ($metaPath) { Write-Host "  Metadata: $metaPath" }
    Write-Host ''
    Write-Host 'Next steps:'
    if ($installCli) {
        $pathUsable = ($pathState -eq 'added' -or $pathState -eq 'already-present')
        if ($pathUsable) {
            Write-Host '  Open a NEW terminal so it picks up the User PATH, then:'
            Write-Host '    atlas --version'
            Write-Host '    cd <your project>'
            Write-Host '    atlas audit .'
            if ($Lite) {
                Write-Host '    atlas studio . --open   # opens http://127.0.0.1:4317/ in your default browser'
                Write-Host '    # if auto-open fails (or on an older build without --open): run `atlas studio .` and open the printed URL'
            } else {
                Write-Host '    atlas studio .        # then open http://127.0.0.1:4317/'
            }
        } else {
            Write-Host '  Run the installed CLI by full path (the User PATH was not changed):'
            Write-Host "    & `"$binDir\atlas.exe`" --version"
            Write-Host '    cd <your project>'
            Write-Host "    & `"$binDir\atlas.exe`" audit ."
            if ($Lite) {
                Write-Host "    & `"$binDir\atlas.exe`" studio . --open   # opens http://127.0.0.1:4317/ in your default browser"
                Write-Host '    # if auto-open fails (or on an older build without --open): drop --open and open the printed URL'
            } else {
                Write-Host "    & `"$binDir\atlas.exe`" studio ."
            }
        }
    }
    if ($installStudio) {
        Write-Host '  Desktop app (pass your project folder):'
        Write-Host "    & `"$(Join-Path $InstallDir 'studio')\autoatlas-desktop.exe`" <your project>"
    }
    Write-Host '  Docs: docs\INSTALL.md and docs\USAGE.md in the AutoAtlas repository.'
    Write-Host ''
    if ($Lite) {
        Write-Host 'Note: lite profile - no desktop shell and no WebView2 needed. Preview build, unsigned binaries. Auto-update is OFF by default; add -AutoUpdate to register a daily task.'
    } else {
        Write-Host 'Note: preview build, unsigned binaries. Auto-update is OFF by default; add -AutoUpdate to register a daily task. Re-run this script to upgrade.'
    }

    # -----------------------------------------------------------------------
    # Optional auto-update registration (explicit -AutoUpdate only; OFF by default).
    # Reached only after the installation has fully succeeded, install.json has been
    # written and the summary above has been printed. A failure here is a warning
    # only: the installed product stays in place and the exit code stays 0.
    # Without -AutoUpdate this block is skipped entirely: no update.ps1 is looked up,
    # downloaded or executed, and no scheduled task or update-state file is created.
    if ($AutoUpdate) {
        try {
            if (-not $installCli) {
                Write-Warn 'installation succeeded, but auto-update was NOT registered: no CLI was installed (-SkipCli).'
            } elseif (-not $metaPath) {
                Write-Warn 'installation succeeded, but auto-update was NOT registered: install.json could not be written.'
            } else {
                $repoUpdateScript = Join-Path $PSScriptRoot 'update.ps1'
                $manualUpdateScript = $repoUpdateScript
                if (-not (Test-Path -LiteralPath $manualUpdateScript -PathType Leaf)) { $manualUpdateScript = 'scripts\update.ps1' }
                $updateScript = $repoUpdateScript
                $tempUpdate = $null
                try {
                    if (-not (Test-Path -LiteralPath $updateScript -PathType Leaf)) {
                        Write-Step 'update.ps1 was not found next to install.ps1; downloading it from the AutoAtlas main branch ...'
                        $tempUpdate = Join-Path ([System.IO.Path]::GetTempPath()) ('autoatlas-update-register-' + [guid]::NewGuid().ToString('N').Substring(0, 8) + '.ps1')
                        try {
                            [System.Net.ServicePointManager]::SecurityProtocol = [System.Net.ServicePointManager]::SecurityProtocol -bor [System.Net.SecurityProtocolType]::Tls12
                        } catch { }
                        Invoke-DownloadFile -Uri 'https://raw.githubusercontent.com/APImonO/AutoAtlas/main/scripts/update.ps1' -Destination $tempUpdate
                        if ((Get-Item -LiteralPath $tempUpdate).Length -lt 1000) { throw 'the downloaded update.ps1 is unexpectedly small' }
                        $updateScript = $tempUpdate
                    }

                    $regArgs = @('-RegisterAutoUpdate', '-InstallDir', $InstallDir, '-TaskName', $TaskName, '-TaskTime', $TaskTime)
                    $regOut = @()
                    $previousEapAuto = $ErrorActionPreference
                    $ErrorActionPreference = 'Continue'
                    $regExit = -999
                    try {
                        $regOut = @(& (Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe') -NoProfile -ExecutionPolicy Bypass -File $updateScript @regArgs 2>&1 | ForEach-Object { $_.ToString() })
                        $regExit = $LASTEXITCODE
                    } finally {
                        $ErrorActionPreference = $previousEapAuto
                    }
                    if ($regExit -ne 0) {
                        $detail = ((@($regOut) | Select-Object -Last 3) -join ' ').Trim()
                        if ($detail.Length -gt 500) { $detail = $detail.Substring(0, 500) + '...' }
                        throw "update.ps1 -RegisterAutoUpdate exited with code $regExit. $detail"
                    }

                    Write-Host ''
                    Write-Host 'Auto-update: daily task registered (current user).' -ForegroundColor Green
                    Write-Host "  Task name : $TaskName"
                    Write-Host "  Task time : $TaskTime local time, daily (runs while this user is logged on)"
                    Write-Host "  Script    : $(Join-Path $InstallDir 'update.ps1')"
                    Write-Host "  State     : $(Join-Path $InstallDir 'update-state.json')"
                    Write-Host '  To stop it:'
                    Write-Host "    powershell -NoProfile -ExecutionPolicy Bypass -File `"$(Join-Path $InstallDir 'update.ps1')`" -UnregisterAutoUpdate -TaskName `"$TaskName`" -InstallDir `"$InstallDir`""
                    Write-Host '  Docs      : docs/UPDATES.md (registration does not fetch a feed or update now)'
                } catch {
                    Write-Warn ('installation succeeded, but auto-update was NOT registered: ' + $_.Exception.Message)
                    Write-Host "  Manual retry: powershell -NoProfile -ExecutionPolicy Bypass -File `"$manualUpdateScript`" -RegisterAutoUpdate -InstallDir `"$InstallDir`" -TaskName `"$TaskName`" -TaskTime `"$TaskTime`"" -ForegroundColor Yellow
                    Write-Host '  Check -TaskName / -TaskTime (HH:mm, 24-hour) and Task Scheduler permissions; see docs\UPDATES.md.' -ForegroundColor Yellow
                } finally {
                    if ($tempUpdate -and [System.IO.File]::Exists($tempUpdate)) {
                        try { [System.IO.File]::Delete($tempUpdate) } catch { }
                    }
                }
            }
        } catch {
            Write-Warn ('installation succeeded, but auto-update was NOT registered: ' + $_.Exception.Message)
        }
    }
} catch {
    $exitCode = 1
    $failureMessage = $_.Exception.Message
} finally {
    if ($workDir) {
        try { Remove-DirectoryTree -Path $workDir -AllowedRoot ([System.IO.Path]::GetTempPath()) } catch { }
    }
    if ($stageDir -and $InstallDir) {
        try { Remove-DirectoryTree -Path $stageDir -AllowedRoot $InstallDir } catch { }
    }
    if ($exitCode -ne 0 -and $createdInstallDir -and (Test-Path -LiteralPath $InstallDir)) {
        try {
            $left = @(Get-ChildItem -LiteralPath $InstallDir -Force -ErrorAction SilentlyContinue)
            if ($left.Count -eq 0) { [System.IO.Directory]::Delete($InstallDir, $false) }
        } catch { }
    }
}

if ($exitCode -ne 0) {
    Write-Host ''
    Write-Host "Install failed: $failureMessage" -ForegroundColor Red
    exit 1
}
exit 0
