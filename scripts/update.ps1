<#
.SYNOPSIS
    Checks the AutoAtlas release feed and, when a newer version exists, updates the
    current-user installation by calling scripts/install.ps1 (SHA256 verification,
    staging, rollback and version check stay in the installer).

.DESCRIPTION
    Windows x64 preview, Windows PowerShell 5.1 or PowerShell 7. No administrator
    rights and no external tools (gh, git, curl.exe) are required.

    Update flow:
      1. Read <InstallDir>\install.json (the installed version and install mode).
      2. Read the release feed: -FeedFile (local, used by tests/offline checks) or
         -FeedUrl (https only, default is the AutoAtlas-releases latest.json).
      3. Compare numeric major.minor.patch versions. Only a strictly newer feed
         version updates; an equal or older feed is a no-op ("already up to date").
         Pre-release/build suffixes are not supported by this updater and are
         rejected instead of being compared incorrectly.
      4. Select the install mode: installMode in install.json, or (for older
         installations without that field) full when studio\autoatlas-desktop.exe
         exists, otherwise lite.
      5. With -CheckOnly: print the result and exit 0 without writing anything.
      6. Otherwise invoke scripts/install.ps1 in a child PowerShell process with
         -Tag <feed tag> -InstallDir <dir> -NoPath, plus -Lite for lite mode and
         -FromDirectory <dir> when given. The installer itself verifies every zip
         against SHA256SUMS.txt, stages, swaps and rolls back, and checks
         `atlas.exe --version`. This script does not skip or duplicate those checks.
      7. Only after installer exit 0 AND a post-update consistency check of
         install.json (version, tag, mode, artifact sha256) does it write
         <InstallDir>\update-state.json and report success. A failure never writes
         a success state; the log records result=failed.

    Auto-update registration (explicit opt-in):
      -RegisterAutoUpdate copies this script to <InstallDir>\update.ps1 and creates
      a per-user daily Scheduled Task with schtasks.exe:
          powershell.exe -NoProfile -ExecutionPolicy Bypass -File "<InstallDir>\update.ps1" -InstallDir "<InstallDir>" -Quiet -NoPath
      The task runs only while the user is logged on and does NOT run an update at
      registration time. -UnregisterAutoUpdate removes that task (an already absent
      task is not an error). /F replaces a task with the same name.
      Registration records autoupdate taskName/taskTime/schedule in update-state.json.

    Security model:
      - Only https feed URLs are accepted (local -FeedFile is the explicit offline
        exception). Checksums come from the same release (SHA256SUMS.txt) as the
        zips: this is integrity against corruption/mismatched bytes, NOT a signature
        and NOT protection against a compromised feed or GitHub account.
      - No downgrade, no reinstall of the same version, no -Force, PATH is never
        modified by this script and -NoPath is always passed to the installer.
      - Nothing is run as administrator; no service or background daemon is installed.

    Exit codes:
      0  up to date, check completed, update installed and verified, or
         registration/unregistration succeeded
      1  feed/download/invalid feed/installer/post-check failure (see messages/log)
      2  usage error, invalid install metadata, or install.json not found

.PARAMETER InstallDir
    Installation directory. Default: $env:LOCALAPPDATA\AutoAtlas.

.PARAMETER FeedUrl
    Release feed URL. Must be https. Default: the AutoAtlas-releases latest.json
    on raw.githubusercontent.com. Ignored when -FeedFile is given.

.PARAMETER FeedFile
    Local feed JSON file. Takes precedence over -FeedUrl. Used for offline checks
    and tests; no network access is performed for the feed.

.PARAMETER FromDirectory
    Passed to install.ps1 as -FromDirectory for an offline/local update from
    release zips + SHA256SUMS.txt. The installer still verifies SHA256.

.PARAMETER InstallerPath
    Local install.ps1 to invoke. Default: download the current install.ps1 from
    the AutoAtlas main branch on raw.githubusercontent.com into a temp directory.

.PARAMETER CheckOnly
    Read the installation metadata and feed, print current/latest/updateAvailable/
    tag/channel/notes/mode and what would run, then exit 0. Writes no file at all
    (no update.log, no update-state.json, no install changes, no temp file).

.PARAMETER Quiet
    Suppress informational console output. Errors still go to stderr. update.log
    under -InstallDir is still appended for real (non -CheckOnly) runs.

.PARAMETER NoPath
    Accepted for explicitness and for the scheduled task command line. The updater
    never edits PATH and always passes -NoPath to install.ps1, even without this
    switch.

.PARAMETER RegisterAutoUpdate
    Copy update.ps1 into -InstallDir and register the daily current-user task named
    by -TaskName at -TaskTime. Does not fetch the feed or update now. Requires an
    existing install.json. Cannot be combined with -UnregisterAutoUpdate or
    -CheckOnly.

.PARAMETER UnregisterAutoUpdate
    Delete the Scheduled Task named by -TaskName (absent task is fine) and record
    registered=false in update-state.json when that file exists. Does not require
    install.json.

.PARAMETER TaskName
    Scheduled Task name. Default: "AutoAtlas Auto Update". Use a unique name in
    tests and unregister it afterwards.

.PARAMETER TaskTime
    Daily local start time HH:mm (24h). Default: 09:00.

.EXAMPLE
    powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\update.ps1 -CheckOnly

.EXAMPLE
    powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\update.ps1

.EXAMPLE
    powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\update.ps1 -InstallDir C:\Tools\AutoAtlas -FeedFile .\feed.json -FromDirectory .\dist\releases\v0.3.0 -InstallerPath .\scripts\install.ps1 -CheckOnly

.EXAMPLE
    powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\update.ps1 -RegisterAutoUpdate -TaskTime 09:00

.EXAMPLE
    powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\update.ps1 -UnregisterAutoUpdate

.NOTES
    The update trust root is the same source that serves the feed and the checksums:
    HTTPS and the GitHub repository. There is no signed manifest, no independent
    signing key, no delta update, no staged rollout and no macOS/Linux updater.
    See docs/UPDATES.md for the full model, limitations and troubleshooting.
#>
#requires -Version 5.1
[CmdletBinding()]
param(
    [string]$InstallDir = '',
    [string]$FeedUrl = 'https://raw.githubusercontent.com/APImonO/AutoAtlas-releases/main/releases/latest.json',
    [string]$FeedFile = '',
    [string]$FromDirectory = '',
    [string]$InstallerPath = '',
    [switch]$CheckOnly,
    [switch]$Quiet,
    [switch]$NoPath,
    [switch]$RegisterAutoUpdate,
    [switch]$UnregisterAutoUpdate,
    [string]$TaskName = 'AutoAtlas Auto Update',
    [string]$TaskTime = '09:00'
)

Set-StrictMode -Version 2
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

$script:DefaultFeedUrl = 'https://raw.githubusercontent.com/APImonO/AutoAtlas-releases/main/releases/latest.json'
$script:DefaultInstallerUrl = 'https://raw.githubusercontent.com/APImonO/AutoAtlas/main/scripts/install.ps1'
$script:DefaultUpdateScriptUrl = 'https://raw.githubusercontent.com/APImonO/AutoAtlas/main/scripts/update.ps1'
$script:SemverPattern = '^(0|[1-9][0-9]{0,8})\.(0|[1-9][0-9]{0,8})\.(0|[1-9][0-9]{0,8})$'
$script:SafeTagPattern = '^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$'
$script:MaxFeedBytes = 1048576
$script:Utf8NoBom = New-Object System.Text.UTF8Encoding($false)
$script:Quiet = [bool]$Quiet
$script:LogPath = $null
$script:SchtasksExe = Join-Path $env:SystemRoot 'System32\schtasks.exe'

# ---------------------------------------------------------------------------
# Small helpers
# ---------------------------------------------------------------------------
function Protect-Text {
    param([string]$Text)
    if ($null -eq $Text) { return '' }
    $s = [string]$Text
    $s = [regex]::Replace($s, '(?i)(https?://[^\s?#"'']+)[?#][^\s"'']*', '$1?<redacted>')
    $s = [regex]::Replace($s, '(?i)(https?://)[^/\s"'']+@', '$1<redacted>@')
    $s = $s -replace '[\r\n]+', ' '
    return $s
}

function Write-Fail {
    param([string]$Message)
    [Console]::Error.WriteLine('update.ps1: ' + $Message)
}

function Write-Say {
    param([string]$Message, [string]$Color = 'Gray')
    if (-not $script:Quiet) { Write-Host $Message -ForegroundColor $Color }
}

function Add-Log {
    param([string]$Level, [string]$Message)
    if ([string]::IsNullOrWhiteSpace($script:LogPath)) { return }
    if ([string]::IsNullOrWhiteSpace($Message)) { return }
    $ts = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
    $clean = Protect-Text $Message
    $line = $ts + ' [' + $Level + '] ' + $clean
    try {
        [System.IO.File]::AppendAllText($script:LogPath, $line + "`r`n", $script:Utf8NoBom)
    } catch {
        if (-not $script:Quiet) {
            Write-Host ('warning: could not append update.log: ' + $_.Exception.Message) -ForegroundColor Yellow
        }
    }
}

function Get-UtcNow {
    return (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
}

function Resolve-FullPath {
    param([string]$Path)
    $p = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Path)
    $full = [System.IO.Path]::GetFullPath($p)
    $root = [System.IO.Path]::GetPathRoot($full)
    if ($full.Length -gt $root.Length) {
        $full = $full.TrimEnd([char[]]@([char]92, [char]47))
    }
    return $full
}

function Get-JsonValue {
    param($Object, [string]$Name)
    if ($null -eq $Object) { return $null }
    if ($Object -is [System.Collections.IDictionary]) {
        if ($Object.Contains($Name)) { return $Object[$Name] }
        return $null
    }
    $prop = $Object.PSObject.Properties[$Name]
    if ($null -eq $prop) { return $null }
    return $prop.Value
}

function New-WorkDirectory {
    $dir = Join-Path ([System.IO.Path]::GetTempPath()) ('autoatlas-update-' + [guid]::NewGuid().ToString('N').Substring(0, 12))
    New-Item -ItemType Directory -Path $dir -Force | Out-Null
    return $dir
}

function Remove-WorkDirectory {
    param([string]$Path)
    if ([string]::IsNullOrWhiteSpace($Path)) { return }
    try {
        $tempRoot = [System.IO.Path]::GetTempPath()
        $fullPath = [System.IO.Path]::GetFullPath($Path)
        $fullRoot = [System.IO.Path]::GetFullPath($tempRoot)
        if ($fullPath.StartsWith($fullRoot, [System.StringComparison]::OrdinalIgnoreCase) -and [System.IO.Directory]::Exists($fullPath)) {
            [System.IO.Directory]::Delete($fullPath, $true)
        }
    } catch { }
}

# ---------------------------------------------------------------------------
# Download helpers (feed, installer, optional update.ps1 copy)
# ---------------------------------------------------------------------------
function Enable-Tls12 {
    try {
        [System.Net.ServicePointManager]::SecurityProtocol = [System.Net.ServicePointManager]::SecurityProtocol -bor [System.Net.SecurityProtocolType]::Tls12
    } catch { }
}

function Invoke-WebDownload {
    param([string]$Uri, [string]$Destination, [int]$TimeoutSec = 60)
    Enable-Tls12
    try {
        Invoke-WebRequest -Uri $Uri -OutFile $Destination -UseBasicParsing -TimeoutSec $TimeoutSec -ErrorAction Stop
    } catch {
        throw 'download failed: ' + (Protect-Text $_.Exception.Message)
    }
    if (-not (Test-Path -LiteralPath $Destination -PathType Leaf)) { throw 'download produced no file' }
    if ((Get-Item -LiteralPath $Destination).Length -le 0) { throw 'download produced an empty file' }
}

function Invoke-WebContent {
    param([string]$Uri, [int]$TimeoutSec = 30)
    Enable-Tls12
    try {
        $resp = Invoke-WebRequest -Uri $Uri -UseBasicParsing -TimeoutSec $TimeoutSec -ErrorAction Stop
    } catch {
        throw 'download failed: ' + (Protect-Text $_.Exception.Message)
    }
    $content = $resp.Content
    if ($content -is [byte[]]) { return [System.Text.Encoding]::UTF8.GetString($content) }
    return [string]$content
}

function Get-FeedText {
    param([string]$LocalFeedFile, [string]$RemoteFeedUrl, [string]$WorkDir, [bool]$InMemory)
    if (-not [string]::IsNullOrWhiteSpace($LocalFeedFile)) {
        if (-not (Test-Path -LiteralPath $LocalFeedFile -PathType Leaf)) { throw ('feed file not found: ' + $LocalFeedFile) }
        $len = (Get-Item -LiteralPath $LocalFeedFile).Length
        if ($len -gt $script:MaxFeedBytes) { throw ('feed file is too large (max ' + $script:MaxFeedBytes + ' bytes): ' + $LocalFeedFile) }
        return [System.IO.File]::ReadAllText($LocalFeedFile, [System.Text.Encoding]::UTF8)
    }
    $text = $null
    if ($InMemory) {
        $text = Invoke-WebContent -Uri $RemoteFeedUrl -TimeoutSec 30
    } else {
        if ([string]::IsNullOrWhiteSpace($WorkDir)) { throw 'internal error: no temp directory for the feed' }
        $dest = Join-Path $WorkDir 'latest.json'
        Invoke-WebDownload -Uri $RemoteFeedUrl -Destination $dest -TimeoutSec 30
        if ((Get-Item -LiteralPath $dest).Length -gt $script:MaxFeedBytes) { throw ('feed is too large (max ' + $script:MaxFeedBytes + ' bytes)') }
        $text = [System.IO.File]::ReadAllText($dest, [System.Text.Encoding]::UTF8)
    }
    if ($null -eq $text) { $text = '' }
    if ($text.Length -gt $script:MaxFeedBytes) { throw ('feed is too large (max ' + $script:MaxFeedBytes + ' bytes)') }
    return [string]$text
}

# ---------------------------------------------------------------------------
# Versions and feed validation
# ---------------------------------------------------------------------------
function ConvertTo-Semver {
    param($Text, [string]$What)
    $s = [string]$Text
    if ([string]::IsNullOrWhiteSpace($s)) { throw ($What + ' is missing') }
    $s = $s.Trim()
    $m = [regex]::Match($s, $script:SemverPattern)
    if (-not $m.Success) {
        throw ($What + " '" + $s + "' is not a plain numeric major.minor.patch version; prerelease/build suffixes and other formats are not supported by this updater")
    }
    return [pscustomobject]@{
        Text  = $m.Value
        Major = [int64]$m.Groups[1].Value
        Minor = [int64]$m.Groups[2].Value
        Patch = [int64]$m.Groups[3].Value
    }
}

function Compare-Semver {
    param($Left, $Right)
    foreach ($name in @('Major', 'Minor', 'Patch')) {
        $a = [int64]$Left.$name
        $b = [int64]$Right.$name
        if ($a -lt $b) { return -1 }
        if ($a -gt $b) { return 1 }
    }
    return 0
}

function Read-ValidatedFeed {
    param([string]$LocalFeedFile, [string]$RemoteFeedUrl, [string]$WorkDir, [bool]$InMemory)
    $text = Get-FeedText -LocalFeedFile $LocalFeedFile -RemoteFeedUrl $RemoteFeedUrl -WorkDir $WorkDir -InMemory $InMemory
    if ([string]::IsNullOrWhiteSpace($text)) { throw 'feed is empty' }
    $text = $text.TrimStart([char]0xFEFF)
    $doc = $null
    try { $doc = $text | ConvertFrom-Json -ErrorAction Stop } catch { throw ('feed is not valid JSON: ' + $_.Exception.Message) }
    if ($null -eq $doc) { throw 'feed is not valid JSON (null)' }

    $product = [string](Get-JsonValue $doc 'product')
    if ($product -ne 'AutoAtlas') { throw ("feed product is '" + $product + "', expected 'AutoAtlas'") }

    $versionText = Get-JsonValue $doc 'version'
    if ($null -eq $versionText) { throw 'feed version is missing' }
    $version = ConvertTo-Semver -Text ([string]$versionText) -What 'feed version'

    $tag = [string](Get-JsonValue $doc 'tag')
    if ([string]::IsNullOrWhiteSpace($tag)) { throw 'feed tag is missing' }
    if ($tag -notmatch $script:SafeTagPattern -or $tag.Contains('..')) { throw ("feed tag is not a valid release tag: '" + $tag + "'") }

    $channel = [string](Get-JsonValue $doc 'channel')
    $notes = [string](Get-JsonValue $doc 'notes')
    $rawArtifacts = @(Get-JsonValue $doc 'artifacts')
    if ($rawArtifacts.Count -eq 0) { throw 'feed does not list any artifacts' }
    $artifacts = New-Object System.Collections.ArrayList
    foreach ($a in $rawArtifacts) {
        if ($null -eq $a) { throw 'feed artifacts contains a null entry' }
        $id = [string](Get-JsonValue $a 'id')
        $file = [string](Get-JsonValue $a 'file')
        $sha = [string](Get-JsonValue $a 'sha256')
        if ([string]::IsNullOrWhiteSpace($id)) { throw 'feed artifact is missing id' }
        if ([string]::IsNullOrWhiteSpace($file)) { throw ("feed artifact '" + $id + "' is missing file") }
        if ($sha -notmatch '^[0-9a-fA-F]{64}$') { throw ("feed artifact '" + $id + "' has an invalid sha256 (expected 64 hex characters)") }
        $bytesVal = Get-JsonValue $a 'bytes'
        $bytes = [int64]0
        if ($null -ne $bytesVal) {
            $ok = [int64]::TryParse([string]$bytesVal, [ref]$bytes)
            if (-not $ok -or $bytes -le 0) { throw ("feed artifact '" + $id + "' has an invalid bytes value") }
        }
        [void]$artifacts.Add([pscustomobject]@{
            Id     = $id
            File   = $file
            Sha256 = $sha.ToLowerInvariant()
            Bytes  = $bytes
        })
    }
    return [pscustomobject]@{
        Product   = $product
        Version   = $version
        Tag       = $tag
        Channel   = $channel
        Notes     = $notes
        Artifacts = @($artifacts)
    }
}

function Select-FeedArtifacts {
    param($Feed, [string]$Mode)
    $wanted = @('cli')
    if ($Mode -eq 'full') { $wanted += 'studio' }
    $map = [ordered]@{}
    foreach ($id in $wanted) {
        $matches = @($Feed.Artifacts | Where-Object { $_.Id -ieq $id })
        if ($matches.Count -eq 0) { throw ("feed does not list a '" + $id + "' artifact required for " + $Mode + " mode") }
        if ($matches.Count -gt 1) { throw ("feed lists more than one '" + $id + "' artifact") }
        $artifact = $matches[0]
        $normalized = $artifact.File.Replace('\', '/')
        $base = $normalized.Substring($normalized.LastIndexOf('/') + 1)
        if ($id -eq 'cli') { $expectedName = 'AutoAtlas-CLI-v' + $Feed.Version.Text + '-windows-x64.zip' }
        else { $expectedName = 'AutoAtlas-Studio-v' + $Feed.Version.Text + '-windows-x64.zip' }
        if ($base -cne $expectedName) {
            throw ("feed artifact '" + $id + "' file name '" + $base + "' does not match expected '" + $expectedName + "' for version " + $Feed.Version.Text)
        }
        $map[$id] = [pscustomobject]@{ Id = $id; File = $artifact.File; Name = $base; Sha256 = $artifact.Sha256; Bytes = $artifact.Bytes }
    }
    return $map
}

# ---------------------------------------------------------------------------
# install metadata / mode
# ---------------------------------------------------------------------------
function Read-InstallMetadata {
    param([string]$Path)
    $text = [System.IO.File]::ReadAllText($Path, [System.Text.Encoding]::UTF8)
    $text = $text.TrimStart([char]0xFEFF)
    $doc = $null
    try { $doc = $text | ConvertFrom-Json -ErrorAction Stop } catch { throw ('install.json is not valid JSON: ' + $_.Exception.Message) }
    if ($null -eq $doc) { throw 'install.json is empty' }
    $version = ConvertTo-Semver -Text ([string](Get-JsonValue $doc 'version')) -What 'install.json version'
    $tag = [string](Get-JsonValue $doc 'tag')
    $installMode = [string](Get-JsonValue $doc 'installMode')
    return [pscustomobject]@{ Version = $version; Tag = $tag; InstallMode = $installMode; Raw = $doc }
}

function Resolve-InstallMode {
    param($Install, [string]$Dir)
    $m = [string]$Install.InstallMode
    if (-not [string]::IsNullOrWhiteSpace($m)) {
        $ml = $m.ToLowerInvariant()
        if ($ml -ne 'full' -and $ml -ne 'lite') { throw ("install.json has an unsupported installMode '" + $m + "' (expected 'full' or 'lite')") }
        return $ml
    }
    # Older install.json written before installMode existed: infer from the layout.
    $studioExe = Join-Path $Dir 'studio\autoatlas-desktop.exe'
    if (Test-Path -LiteralPath $studioExe -PathType Leaf) { return 'full' }
    return 'lite'
}

function Assert-PostUpdate {
    param([string]$Dir, $Feed, [string]$Mode, $Artifacts)
    $metaPath = Join-Path $Dir 'install.json'
    if (-not (Test-Path -LiteralPath $metaPath -PathType Leaf)) { throw 'post-update verification failed: install.json is missing after the installer reported success' }
    $m = $null
    try { $m = Read-InstallMetadata -Path $metaPath } catch { throw ('post-update verification failed: ' + $_.Exception.Message) }
    if ($m.Version.Text -ne $Feed.Version.Text) { throw ("post-update verification failed: install.json version '" + $m.Version.Text + "' does not match feed version '" + $Feed.Version.Text + "'") }
    if ($m.Tag -cne $Feed.Tag) { throw ("post-update verification failed: install.json tag '" + $m.Tag + "' does not match feed tag '" + $Feed.Tag + "'") }
    if ($m.InstallMode -ine $Mode) { throw ("post-update verification failed: install.json installMode '" + $m.InstallMode + "' does not match expected '" + $Mode + "'") }
    $components = Get-JsonValue $m.Raw 'components'
    foreach ($id in $Artifacts.Keys) {
        $comp = Get-JsonValue $components $id
        $sha = [string](Get-JsonValue $comp 'sha256')
        if ($sha.ToLowerInvariant() -ne $Artifacts[$id].Sha256) {
            throw ("post-update verification failed: installed '" + $id + "' sha256 '" + $sha + "' does not match feed sha256 '" + $Artifacts[$id].Sha256 + "'")
        }
    }
    $atlas = Join-Path $Dir 'bin\atlas.exe'
    if (-not (Test-Path -LiteralPath $atlas -PathType Leaf) -or (Get-Item -LiteralPath $atlas).Length -le 0) { throw 'post-update verification failed: bin\atlas.exe is missing or empty' }
    if ($Mode -eq 'full') {
        $desk = Join-Path $Dir 'studio\autoatlas-desktop.exe'
        if (-not (Test-Path -LiteralPath $desk -PathType Leaf) -or (Get-Item -LiteralPath $desk).Length -le 0) { throw 'post-update verification failed: studio\autoatlas-desktop.exe is missing or empty' }
    }
}

# ---------------------------------------------------------------------------
# update-state.json
# ---------------------------------------------------------------------------
function Read-StateHashtable {
    param([string]$Path)
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { return $null }
    try {
        $text = [System.IO.File]::ReadAllText($Path, [System.Text.Encoding]::UTF8)
        $text = $text.TrimStart([char]0xFEFF)
        $obj = $text | ConvertFrom-Json -ErrorAction Stop
        if ($null -eq $obj) { return $null }
        $h = [ordered]@{}
        foreach ($p in $obj.PSObject.Properties) { $h[$p.Name] = $p.Value }
        return $h
    } catch { return $null }
}

function Write-StateHashtable {
    param($State, [string]$Path)
    $dir = Split-Path -Parent $Path
    $json = ($State | ConvertTo-Json -Depth 8)
    $tmp = Join-Path $dir ('.update-state.json.' + [guid]::NewGuid().ToString('N').Substring(0, 8) + '.tmp')
    try {
        [System.IO.File]::WriteAllText($tmp, $json + "`r`n", $script:Utf8NoBom)
        Move-Item -LiteralPath $tmp -Destination $Path -Force -ErrorAction Stop
    } finally {
        if (Test-Path -LiteralPath $tmp) { Remove-Item -LiteralPath $tmp -Force -ErrorAction SilentlyContinue }
    }
}

# ---------------------------------------------------------------------------
# Native process wrappers
# ---------------------------------------------------------------------------
function Invoke-InstallerChild {
    param([string]$Installer, [string[]]$Arguments)
    $shell = Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe'
    if (-not (Test-Path -LiteralPath $shell -PathType Leaf)) { $shell = 'powershell.exe' }
    $previous = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    $lines = @()
    $code = -999
    try {
        $lines = @(& $shell -NoProfile -ExecutionPolicy Bypass -File $Installer @Arguments 2>&1 | ForEach-Object { $_.ToString() })
        $code = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $previous
    }
    return [pscustomobject]@{ ExitCode = [int]$code; Lines = $lines; Output = ($lines -join "`n") }
}

function Invoke-SchtasksSimple {
    param([string[]]$Arguments)
    $previous = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    $lines = @()
    $code = -999
    try {
        $lines = @(& $script:SchtasksExe @Arguments 2>&1 | ForEach-Object { $_.ToString() })
        $code = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $previous
    }
    return [pscustomobject]@{ ExitCode = [int]$code; Output = ($lines -join "`n") }
}

function Read-NativeOutputFile {
    # schtasks writes redirected output in the active OEM code page; decode it so
    # error messages stay readable in the console/log on non-English Windows.
    param([string]$Path)
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { return '' }
    $bytes = [System.IO.File]::ReadAllBytes($Path)
    if ($bytes.Length -eq 0) { return '' }
    try {
        $cp = [int][System.Globalization.CultureInfo]::CurrentCulture.TextInfo.OEMCodePage
        return [System.Text.Encoding]::GetEncoding($cp).GetString($bytes)
    } catch {
        return [System.IO.File]::ReadAllText($Path)
    }
}

function Invoke-SchtasksCreate {
    # Build one raw command line and pass it through Start-Process so embedded quotes
    # in /TR survive identically on Windows PowerShell 5.1 and PowerShell 7.
    param([string]$Name, [string]$Action, [string]$Time)
    if (-not (Test-Path -LiteralPath $script:SchtasksExe -PathType Leaf)) { throw 'schtasks.exe was not found' }
    $tr = $Action.Replace('"', '\"')
    $argLine = '/Create /TN "' + $Name + '" /TR "' + $tr + '" /SC DAILY /ST ' + $Time + ' /F'
    $tmp = Join-Path ([System.IO.Path]::GetTempPath()) ('autoatlas-update-schtasks-' + [guid]::NewGuid().ToString('N').Substring(0, 10))
    New-Item -ItemType Directory -Path $tmp -Force | Out-Null
    $outFile = Join-Path $tmp 'stdout.txt'
    $errFile = Join-Path $tmp 'stderr.txt'
    try {
        $proc = Start-Process -FilePath $script:SchtasksExe -ArgumentList $argLine -PassThru -Wait -WindowStyle Hidden -RedirectStandardOutput $outFile -RedirectStandardError $errFile -ErrorAction Stop
        $out = ''
        $out += (Read-NativeOutputFile -Path $outFile)
        $errText = (Read-NativeOutputFile -Path $errFile)
        if (-not [string]::IsNullOrWhiteSpace($errText)) { $out += "`n" + $errText }
        return [pscustomobject]@{ ExitCode = [int]$proc.ExitCode; Output = $out.Trim() }
    } finally {
        Remove-WorkDirectory -Path $tmp
        if (Test-Path -LiteralPath $tmp) { try { [System.IO.Directory]::Delete($tmp, $true) } catch { } }
    }
}

# ---------------------------------------------------------------------------
# Auto-update registration / unregistration
# ---------------------------------------------------------------------------
function Invoke-RegisterAutoUpdate {
    param([string]$Dir, [string]$Name, [string]$Time, [string]$SourceScript)
    $script:LogPath = Join-Path $Dir 'update.log'
    $statePath = Join-Path $Dir 'update-state.json'
    $dest = Join-Path $Dir 'update.ps1'
    $work = $null
    $created = $false
    try {
        if (-not (Test-Path -LiteralPath $script:SchtasksExe -PathType Leaf)) { throw 'schtasks.exe was not found' }
        $src = $SourceScript
        if ([string]::IsNullOrWhiteSpace($src) -or -not (Test-Path -LiteralPath $src -PathType Leaf)) {
            $work = New-WorkDirectory
            $dl = Join-Path $work 'update.ps1'
            Invoke-WebDownload -Uri $script:DefaultUpdateScriptUrl -Destination $dl -TimeoutSec 60
            $src = $dl
        }
        $srcFull = [System.IO.Path]::GetFullPath($src)
        $destFull = [System.IO.Path]::GetFullPath($dest)
        if (-not [string]::Equals($srcFull, $destFull, [System.StringComparison]::OrdinalIgnoreCase)) {
            $tmpDest = Join-Path $Dir ('.update.ps1.' + [guid]::NewGuid().ToString('N').Substring(0, 8) + '.tmp')
            try {
                Copy-Item -LiteralPath $src -Destination $tmpDest -Force -ErrorAction Stop
                Move-Item -LiteralPath $tmpDest -Destination $dest -Force -ErrorAction Stop
            } finally {
                if (Test-Path -LiteralPath $tmpDest) { Remove-Item -LiteralPath $tmpDest -Force -ErrorAction SilentlyContinue }
            }
        }
        $action = 'powershell.exe -NoProfile -ExecutionPolicy Bypass -File "' + $dest + '" -InstallDir "' + $Dir + '" -Quiet -NoPath'
        Write-Say ('Registering daily auto-update task "' + $Name + '" at ' + $Time + ' (current user, no administrator rights)...')
        $r = Invoke-SchtasksCreate -Name $Name -Action $action -Time $Time
        if ($r.ExitCode -ne 0) {
            throw ('schtasks /Create failed with exit code ' + $r.ExitCode + ': ' + (Protect-Text $r.Output))
        }
        $created = $true
        $q = Invoke-SchtasksSimple -Arguments @('/Query', '/TN', $Name)
        if ($q.ExitCode -ne 0) { throw ('the scheduled task was created but could not be queried (exit ' + $q.ExitCode + ')') }

        $now = Get-UtcNow
        $state = Read-StateHashtable -Path $statePath
        if ($null -eq $state) { $state = [ordered]@{ schemaVersion = 1 } }
        $state['schemaVersion'] = 1
        $state['autoupdate'] = [ordered]@{
            registered   = $true
            taskName     = $Name
            taskTime     = $Time
            schedule     = 'DAILY'
            logon        = 'current user, interactive only'
            script       = $dest
            action       = $action
            registeredAt = $now
        }
        try {
            Write-StateHashtable -State $state -Path $statePath
        } catch {
            throw ('the scheduled task was created but update-state.json could not be written: ' + $_.Exception.Message)
        }
        Add-Log 'INFO' ('result=registered taskName=' + $Name + ' taskTime=' + $Time + ' schedule=DAILY')
        Write-Say ('Auto-update registered: task "' + $Name + '" runs daily at ' + $Time + ' for the current user (while logged on).') 'Green'
        Write-Say ('  script    : ' + $dest)
        Write-Say ('  action    : ' + $action)
        Write-Say ('  state     : ' + $statePath)
        Write-Say '  No update was started by registration; the task runs at the scheduled time.'
        return 0
    } catch {
        $msg = Protect-Text $_.Exception.Message
        if ($created) {
            try { [void](Invoke-SchtasksSimple -Arguments @('/Delete', '/TN', $Name, '/F')) } catch { }
        }
        Add-Log 'ERROR' ('result=register-failed error=' + $msg)
        Write-Fail ('could not register auto-update: ' + $msg)
        return 1
    } finally {
        if ($work) { Remove-WorkDirectory -Path $work }
    }
}

function Invoke-UnregisterAutoUpdate {
    param([string]$Dir, [string]$Name)
    $dirExists = Test-Path -LiteralPath $Dir -PathType Container
    if ($dirExists) { $script:LogPath = Join-Path $Dir 'update.log' }
    $statePath = Join-Path $Dir 'update-state.json'
    try {
        if (-not (Test-Path -LiteralPath $script:SchtasksExe -PathType Leaf)) { throw 'schtasks.exe was not found' }
        $q = Invoke-SchtasksSimple -Arguments @('/Query', '/TN', $Name)
        $word = 'absent'
        if ($q.ExitCode -eq 0) {
            $d = Invoke-SchtasksSimple -Arguments @('/Delete', '/TN', $Name, '/F')
            if ($d.ExitCode -ne 0) { throw ('schtasks /Delete failed with exit code ' + $d.ExitCode + ': ' + (Protect-Text $d.Output)) }
            $q2 = Invoke-SchtasksSimple -Arguments @('/Query', '/TN', $Name)
            if ($q2.ExitCode -eq 0) { throw 'the scheduled task still exists after schtasks /Delete reported success' }
            $word = 'removed'
        }

        if ($dirExists -and (Test-Path -LiteralPath $statePath -PathType Leaf)) {
            $state = Read-StateHashtable -Path $statePath
            if ($null -ne $state -and $state.Contains('autoupdate')) {
                $au = $state['autoupdate']
                if ($null -ne $au) {
                    $auHash = [ordered]@{}
                    foreach ($p in $au.PSObject.Properties) { $auHash[$p.Name] = $p.Value }
                    if ($auHash.Contains('registered')) { $auHash['registered'] = $false }
                    $auHash['unregisteredAt'] = Get-UtcNow
                    $state['autoupdate'] = $auHash
                    try {
                        Write-StateHashtable -State $state -Path $statePath
                    } catch {
                        throw ('the scheduled task is ' + $word + ' but update-state.json could not be updated: ' + $_.Exception.Message)
                    }
                }
            }
        }

        Add-Log 'INFO' ('result=unregistered taskName=' + $Name + ' task=' + $word)
        if ($word -eq 'removed') {
            Write-Say ('Auto-update unregistered: task "' + $Name + '" was removed.') 'Green'
        } else {
            Write-Say ('Auto-update task "' + $Name + '" is not registered (nothing to remove).') 'Green'
        }
        return 0
    } catch {
        $msg = Protect-Text $_.Exception.Message
        Add-Log 'ERROR' ('result=unregister-failed error=' + $msg)
        Write-Fail ('could not unregister auto-update: ' + $msg)
        return 1
    }
}

# ---------------------------------------------------------------------------
# Argument validation (usage errors exit 2 before network/temp/files)
# ---------------------------------------------------------------------------
$usageError = $null
if ($RegisterAutoUpdate -and $UnregisterAutoUpdate) { $usageError = '-RegisterAutoUpdate and -UnregisterAutoUpdate cannot be combined.' }
elseif (($RegisterAutoUpdate -or $UnregisterAutoUpdate) -and $CheckOnly) { $usageError = '-CheckOnly cannot be combined with -RegisterAutoUpdate or -UnregisterAutoUpdate.' }
if ($usageError) { Write-Fail $usageError; exit 2 }

$TaskName = ([string]$TaskName).Trim()
if (($RegisterAutoUpdate -or $UnregisterAutoUpdate)) {
    if ($TaskName.Length -eq 0 -or $TaskName.Length -gt 200 -or $TaskName -match '["<>|?*\x00-\x1f]') {
        Write-Fail ('-TaskName is not valid: ' + $TaskName)
        exit 2
    }
}
if ($RegisterAutoUpdate) {
    $tm = [regex]::Match(([string]$TaskTime).Trim(), '^([01]?[0-9]|2[0-3]):([0-5][0-9])$')
    if (-not $tm.Success) { Write-Fail ("-TaskTime must be HH:mm (24-hour), got '" + $TaskTime + "'"); exit 2 }
    $TaskTime = ('{0:00}:{1:00}' -f [int]$tm.Groups[1].Value, [int]$tm.Groups[2].Value)
}

if ([string]::IsNullOrWhiteSpace($InstallDir)) {
    if ([string]::IsNullOrWhiteSpace($env:LOCALAPPDATA)) { Write-Fail '-InstallDir was not given and %LOCALAPPDATA% is not set.'; exit 2 }
    $InstallDir = Join-Path $env:LOCALAPPDATA 'AutoAtlas'
}
try { $InstallDir = Resolve-FullPath -Path $InstallDir } catch { Write-Fail ('invalid -InstallDir: ' + $_.Exception.Message); exit 2 }
if ($InstallDir.Length -le [System.IO.Path]::GetPathRoot($InstallDir).Length) { Write-Fail '-InstallDir must not be a drive root.'; exit 2 }
if (Test-Path -LiteralPath $InstallDir -PathType Leaf) { Write-Fail ('-InstallDir points to an existing file: ' + $InstallDir); exit 2 }

# ---------------------------------------------------------------------------
# Registration branches (never fetch the feed, never start an update)
# ---------------------------------------------------------------------------
if ($RegisterAutoUpdate -or $UnregisterAutoUpdate) {
    $regMeta = Join-Path $InstallDir 'install.json'
    if ($RegisterAutoUpdate) {
        if (-not (Test-Path -LiteralPath $regMeta -PathType Leaf)) {
            Write-Fail ('install.json not found at ' + $regMeta + '. Install AutoAtlas first with the official scripts/install.ps1, or pass -InstallDir pointing at an existing installation.')
            exit 2
        }
        try { [void](Read-InstallMetadata -Path $regMeta) } catch { Write-Fail $_.Exception.Message; exit 2 }
        $sourceScript = $PSCommandPath
        if ([string]::IsNullOrWhiteSpace($sourceScript)) { $sourceScript = $MyInvocation.MyCommand.Path }
        exit (Invoke-RegisterAutoUpdate -Dir $InstallDir -Name $TaskName -Time $TaskTime -SourceScript $sourceScript)
    }
    exit (Invoke-UnregisterAutoUpdate -Dir $InstallDir -Name $TaskName)
}

# ---------------------------------------------------------------------------
# Update / check flow: validate local arguments
# ---------------------------------------------------------------------------
if ([string]::IsNullOrWhiteSpace($FeedFile)) {
    $feedUri = $null
    if (-not [uri]::TryCreate($FeedUrl, [System.UriKind]::Absolute, [ref]$feedUri)) { Write-Fail ('-FeedUrl is not an absolute URL: ' + $FeedUrl); exit 2 }
    if ($feedUri.Scheme -ne 'https') { Write-Fail ('-FeedUrl must use https (local tests use -FeedFile): ' + $FeedUrl); exit 2 }
    if ($feedUri.UserInfo) { Write-Fail '-FeedUrl must not contain userinfo credentials.'; exit 2 }
} else {
    $FeedFile = Resolve-FullPath -Path $FeedFile
}
if (-not [string]::IsNullOrWhiteSpace($FromDirectory)) {
    if (-not (Test-Path -LiteralPath $FromDirectory -PathType Container)) { Write-Fail ('-FromDirectory not found: ' + $FromDirectory); exit 2 }
    $FromDirectory = (Resolve-Path -LiteralPath $FromDirectory).ProviderPath
}
$installerExplicit = $false
if (-not [string]::IsNullOrWhiteSpace($InstallerPath)) {
    if (-not (Test-Path -LiteralPath $InstallerPath -PathType Leaf)) { Write-Fail ('-InstallerPath not found: ' + $InstallerPath); exit 2 }
    $InstallerPath = (Resolve-Path -LiteralPath $InstallerPath).ProviderPath
    $installerExplicit = $true
}

$installJsonPath = Join-Path $InstallDir 'install.json'
if (-not (Test-Path -LiteralPath $installJsonPath -PathType Leaf)) {
    Write-Fail ('install.json not found at ' + $installJsonPath + '. Install AutoAtlas first with the official scripts/install.ps1, or pass -InstallDir pointing at an existing installation.')
    exit 2
}
try {
    $install = Read-InstallMetadata -Path $installJsonPath
    $mode = Resolve-InstallMode -Install $install -Dir $InstallDir
} catch {
    Write-Fail $_.Exception.Message
    exit 2
}

if (-not $CheckOnly) {
    $script:LogPath = Join-Path $InstallDir 'update.log'
    Add-Log 'INFO' ('run: action=update currentVersion=' + $install.Version.Text + ' mode=' + $mode + ' checkOnly=false quiet=' + $script:Quiet)
}

$exitCode = 0
$workDir = $null
$failureMessage = $null
$stage = 'feed'

try {
    if (-not $CheckOnly) { $workDir = New-WorkDirectory }

    $feed = Read-ValidatedFeed -LocalFeedFile $FeedFile -RemoteFeedUrl $FeedUrl -WorkDir $(if ($workDir) { $workDir } else { '' }) -InMemory ([bool]$CheckOnly)
    $stage = 'feed-validation'
    $selectedArtifacts = Select-FeedArtifacts -Feed $feed -Mode $mode

    $cmp = Compare-Semver -Left $feed.Version -Right $install.Version
    $updateAvailable = ($cmp -gt 0)

    if ($CheckOnly) {
        $actionText = 'none'
        if ($updateAvailable) {
            $label = 'install.ps1'
            if ($installerExplicit) { $label = Split-Path -Leaf $InstallerPath }
            $actionText = 'would run ' + $label + ' -Tag ' + $feed.Tag + ' -InstallDir "' + $InstallDir + '" -NoPath'
            if ($mode -eq 'lite') { $actionText += ' -Lite' }
            if (-not [string]::IsNullOrWhiteSpace($FromDirectory)) { $actionText += ' -FromDirectory "' + $FromDirectory + '"' }
        }
        Write-Say 'AutoAtlas update check (read-only)' 'Cyan'
        Write-Say ('  currentVersion  : ' + $install.Version.Text)
        Write-Say ('  latestVersion   : ' + $feed.Version.Text)
        Write-Say ('  updateAvailable : ' + $(if ($updateAvailable) { 'true' } else { 'false' }))
        Write-Say ('  tag             : ' + $feed.Tag)
        Write-Say ('  channel         : ' + $(if ([string]::IsNullOrWhiteSpace($feed.Channel)) { '(not set)' } else { $feed.Channel }))
        Write-Say ('  mode            : ' + $mode)
        Write-Say ('  notes           : ' + $(if ([string]::IsNullOrWhiteSpace($feed.Notes)) { '(none)' } else { $feed.Notes }))
        Write-Say ('  action          : ' + $actionText)
        Write-Say '  No files were written (check-only).'
        $exitCode = 0
    } elseif (-not $updateAvailable) {
        if ($cmp -lt 0) {
            $msgText = 'AutoAtlas is already up to date (or newer): installed ' + $install.Version.Text + ', feed latest ' + $feed.Version.Text + '. Downgrades are not performed; no changes made.'
        } else {
            $msgText = 'AutoAtlas is already up to date: installed ' + $install.Version.Text + ', feed latest ' + $feed.Version.Text + ' (' + $feed.Tag + '). No changes made.'
        }
        Write-Say $msgText 'Green'
        Add-Log 'INFO' ('result=up-to-date currentVersion=' + $install.Version.Text + ' latestVersion=' + $feed.Version.Text + ' tag=' + $feed.Tag + ' mode=' + $mode)
        $exitCode = 0
    } else {
        Write-Say ('Update available: ' + $install.Version.Text + ' -> ' + $feed.Version.Text + ' (' + $feed.Tag + ', mode ' + $mode + ')') 'Cyan'
        Add-Log 'INFO' ('result=update-available fromVersion=' + $install.Version.Text + ' toVersion=' + $feed.Version.Text + ' tag=' + $feed.Tag + ' mode=' + $mode)

        $stage = 'installer'
        $installer = $InstallerPath
        if (-not $installerExplicit) {
            if (-not $workDir) { $workDir = New-WorkDirectory }
            $installer = Join-Path $workDir 'install.ps1'
            Write-Say 'Downloading the current install.ps1 from the AutoAtlas main branch...'
            Invoke-WebDownload -Uri $script:DefaultInstallerUrl -Destination $installer -TimeoutSec 60
        }
        if (-not (Test-Path -LiteralPath $installer -PathType Leaf)) { throw ('installer script not found: ' + $installer) }

        $installerArgs = New-Object System.Collections.ArrayList
        [void]$installerArgs.Add('-Tag'); [void]$installerArgs.Add($feed.Tag)
        [void]$installerArgs.Add('-InstallDir'); [void]$installerArgs.Add($InstallDir)
        [void]$installerArgs.Add('-NoPath')
        if ($mode -eq 'lite') { [void]$installerArgs.Add('-Lite') }
        if (-not [string]::IsNullOrWhiteSpace($FromDirectory)) { [void]$installerArgs.Add('-FromDirectory'); [void]$installerArgs.Add($FromDirectory) }
        $installerArgArray = @($installerArgs)

        if ([string]::IsNullOrWhiteSpace($FromDirectory)) { $sourceLabel = 'github-release' } else { $sourceLabel = 'directory' }
        Write-Say ('Invoking installer: install.ps1 -Tag ' + $feed.Tag + ' -InstallDir "' + $InstallDir + '" -NoPath' + $(if ($mode -eq 'lite') { ' -Lite' } else { '' }) + $(if ($sourceLabel -eq 'directory') { ' -FromDirectory "' + $FromDirectory + '"' } else { '' }))
        $installResult = Invoke-InstallerChild -Installer $installer -Arguments $installerArgArray
        if (-not $script:Quiet) {
            foreach ($line in $installResult.Lines) { Write-Host ([string]$line) }
        }
        Add-Log 'INFO' ('installer-exit installerExit=' + $installResult.ExitCode + ' fromVersion=' + $install.Version.Text + ' toVersion=' + $feed.Version.Text + ' tag=' + $feed.Tag + ' mode=' + $mode)
        if ($installResult.ExitCode -ne 0) {
            $tailLines = @($installResult.Lines | Where-Object { -not [string]::IsNullOrWhiteSpace([string]$_) })
            $tail = ''
            if ($tailLines.Count -gt 0) {
                $take = [Math]::Min(3, $tailLines.Count)
                $start = $tailLines.Count - $take
                $tail = (($tailLines[$start..($tailLines.Count - 1)] | ForEach-Object { ([string]$_).Trim() }) -join ' | ')
                if ($tail.Length -gt 600) { $tail = $tail.Substring($tail.Length - 600) }
            }
            $failText = 'installer failed with exit code ' + $installResult.ExitCode + '; the installer performs its own staging/rollback, and update-state.json was not updated as a success'
            if ($tail) { $failText += '. Installer output tail: ' + $tail }
            throw $failText
        }

        $stage = 'post-update-verification'
        Assert-PostUpdate -Dir $InstallDir -Feed $feed -Mode $mode -Artifacts $selectedArtifacts

        $stage = 'state-write'
        $now = Get-UtcNow
        $statePath = Join-Path $InstallDir 'update-state.json'
        $state = Read-StateHashtable -Path $statePath
        if ($null -eq $state) { $state = [ordered]@{ schemaVersion = 1 } }
        $state['schemaVersion'] = 1
        $state['lastCheckedAt'] = $now
        $state['lastUpdatedAt'] = $now
        $state['fromVersion'] = $install.Version.Text
        $state['toVersion'] = $feed.Version.Text
        $state['tag'] = $feed.Tag
        $state['result'] = 'updated'
        $state['installerExit'] = 0
        $state['installMode'] = $mode
        $state['source'] = $sourceLabel
        try {
            Write-StateHashtable -State $state -Path $statePath
        } catch {
            throw ('the installer completed and post-update verification passed, but update-state.json could not be written: ' + $_.Exception.Message)
        }

        Add-Log 'INFO' ('result=updated fromVersion=' + $install.Version.Text + ' toVersion=' + $feed.Version.Text + ' tag=' + $feed.Tag + ' mode=' + $mode + ' installerExit=0 source=' + $sourceLabel)
        Write-Say ('Updated AutoAtlas: ' + $install.Version.Text + ' -> ' + $feed.Version.Text + ' (tag ' + $feed.Tag + ', mode ' + $mode + ').') 'Green'
        Write-Say ('  installDir   : ' + $InstallDir)
        Write-Say ('  update-state : ' + $statePath)
        Write-Say ('  update log   : ' + $script:LogPath)
        $exitCode = 0
    }
} catch {
    $failureMessage = Protect-Text $_.Exception.Message
    if (-not $CheckOnly) {
        Add-Log 'ERROR' ('result=failed stage=' + $stage + ' error=' + $failureMessage)
    }
    Write-Fail $failureMessage
    $exitCode = 1
} finally {
    if ($workDir) { Remove-WorkDirectory -Path $workDir }
}

exit $exitCode
