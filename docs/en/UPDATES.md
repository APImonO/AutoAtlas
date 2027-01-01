# AutoAtlas auto-update (Windows x64 preview)

> [中文](../UPDATES.md) | **English**
> Related: [Install and upgrade](INSTALL.md) · [Usage guide](USAGE.md) · [Update script](../../scripts/update.ps1) · [Updater tests](../../scripts/test-update.ps1) · [Installer](../../scripts/install.ps1)

AutoAtlas updates have two layers:

- **Installer `scripts/install.ps1`**: actually downloads/extracts/replaces files. It verifies zips against `SHA256SUMS.txt`, extracts to staging, swaps directories, rolls back on failure, and runs the `atlas.exe --version` check.
- **Updater `scripts/update.ps1`** (this page): only does "read install metadata → read the release feed → numeric version comparison → if a newer version exists, invoke the installer as a child process → after a successful install, re-verify and record state". It does not implement a second extraction/verification path and never bypasses the installer's checks.

**Auto-update is off by default**: the installer does not register a scheduled task by default, and `update.ps1` never installs a task on its own. Only an explicit installer `-AutoUpdate` (after a successful install the installer calls `update.ps1 -RegisterAutoUpdate`) or an explicit `update.ps1 -RegisterAutoUpdate` registers the current user's daily Task Scheduler task. You can also use `update.ps1` only for manual checks / manual updates.

## What it is and is not

| Is | Is not |
| --- | --- |
| A manual check/update script a current user can run | Not an administrator/system-level update service |
| An explicit opt-in Windows scheduled task (`update.ps1 -RegisterAutoUpdate` or installer `-AutoUpdate`): once a day, while logged in, as the current user | Not a background daemon, tray app or wake-up service |
| Calls the existing `install.ps1` only when a newer version exists, reusing its SHA256 verification, staging, rollback and version check | Not a second installer; does not skip, weaken or rewrite verification |
| Numeric `major.minor.patch` comparison; equal/older feed does nothing, never downgrades | Not string comparison; does not compare prerelease precedence and does not support `-beta.1`/`+build` versions |
| Writes `update-state.json` after a successful install; real failures go to `update.log` without a success state | Not "report success when the installer fails"; never invents `lastUpdatedAt` on failure |
| Full-zip updates (lite downloads only the CLI zip; full downloads CLI + Studio zip) | Not delta patches, canary releases, rollback or side-by-side versions |
| Windows x64 preview only | No macOS/Linux auto-update; no MSI/MSIX/store updater |
| Trust comes from HTTPS + GitHub + same-origin `SHA256SUMS.txt` | **Not signature verification**; no independent signing root, public key, TUF/threshold signatures or rollback counters |

## Scope and prerequisites

- Windows x64 preview; uses only built-in Windows facilities (`Invoke-WebRequest`, `schtasks.exe`, .NET classes, built-in cmdlets) — no `gh`, `git`, `curl.exe`, and no extra tools are downloaded.
- No administrator required. The script never requests elevation and the scheduled task runs as the current user, only while logged on (`InteractiveToken`).
- You must have installed with the official `scripts/install.ps1` first (the directory has `install.json`). Without `install.json` the updater exits 2 and tells you to install first; it does not guess an install directory or "update" an empty directory.
- The script uses Windows PowerShell 5.1-compatible syntax (`#requires -Version 5.1`) and avoids PowerShell 7-only features; it has only been run on Windows PowerShell 5.1 — PowerShell 7 is untested.
- Default install directory: `$env:LOCALAPPDATA\AutoAtlas`; override with `-InstallDir`.
- Default feed: `https://raw.githubusercontent.com/APImonO/AutoAtlas-releases/main/releases/latest.json`
- Default installer (when `-InstallerPath` is not given): `https://raw.githubusercontent.com/APImonO/AutoAtlas/main/scripts/install.ps1`, downloaded to a temporary directory for this run.

### Feed structure (fields of the real release feed)

```json
{
  "schemaVersion": "1",
  "product": "AutoAtlas",
  "version": "0.3.0",
  "tag": "v0.3.0-preview",
  "channel": "preview",
  "notes": "releases/v0.3.0/RELEASE_NOTES.md",
  "artifacts": [
    { "id": "cli",    "file": "releases/v0.3.0/AutoAtlas-CLI-v0.3.0-windows-x64.zip",    "sha256": "…64 hex…", "bytes": 3502342 },
    { "id": "studio", "file": "releases/v0.3.0/AutoAtlas-Studio-v0.3.0-windows-x64.zip", "sha256": "…64 hex…", "bytes": 15940115 }
  ]
}
```

The updater validates the feed (invalid → failure, install untouched):

- `product == "AutoAtlas"`; `version` is a purely numeric `X.Y.Z` (no leading zeros, no prerelease/build suffix); `tag` follows the installer's safe tag rule (`[A-Za-z0-9][A-Za-z0-9._-]{0,63}`, no `..`).
- `artifacts` is non-empty; each entry has a non-empty `id`, `file`, a 64-hex `sha256`; if `bytes` is present it must be a positive integer.
- Artifacts required by the current mode: **lite must have `cli`; full must have `cli` and `studio`**; no duplicate ids.
- Artifact file names must match the version: `AutoAtlas-CLI-v<version>-windows-x64.zip` (`studio`: `AutoAtlas-Studio-v<version>-windows-x64.zip`).
- `channel`, `notes`, `bytes`, `publishedAt` are display/record only; `channel` does not select a version (the updater does not switch channels).

> `install.ps1` actually verifies the release tag's `SHA256SUMS.txt` and the zips; the feed's `sha256` is compared by `update.ps1` after installation. Both should come from the same release pipeline; see "Security model and boundaries".

## Quick start (manual)

In the repository root (or after downloading the script locally), use `powershell.exe`:

```powershell
# 1) Check only; writes no file (no log, no state)
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\update.ps1 -CheckOnly

# 2) Check a custom install directory
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\update.ps1 -CheckOnly -InstallDir C:\Tools\AutoAtlas

# 3) Manual update (calls install.ps1 only if newer; does not touch PATH)
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\update.ps1

# 4) Scheduled/unattended usage: quiet mode, still writes <InstallDir>\update.log
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\update.ps1 -Quiet
```

`-CheckOnly` output example (values are illustrative; actual values depend on the feed):

```text
AutoAtlas update check (read-only)
  currentVersion  : 0.3.0
  latestVersion   : 0.4.0
  updateAvailable : true
  tag             : v0.4.0-preview
  channel         : preview
  mode            : lite
  notes           : releases/v0.4.0/RELEASE_NOTES.md
  action          : would run install.ps1 -Tag v0.4.0-preview -InstallDir "C:\Users\me\AppData\Local\AutoAtlas" -NoPath -Lite
  No files were written (check-only).
```

Offline/local source (for tests or an internal mirror; the installer still enforces SHA256):

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\update.ps1 `
  -InstallDir C:\Temp\AutoAtlas `
  -FeedFile .\feed.json `
  -FromDirectory .\dist\releases\v0.4.0 `
  -InstallerPath .\scripts\install.ps1 `
  -CheckOnly
```

Drop `-CheckOnly` to run the local-source update. The `-FromDirectory` directory must contain that version's CLI/Studio zip(s) and `SHA256SUMS.txt` (same requirements as `install.ps1 -FromDirectory`); `-InstallerPath` is useful for tests or to pin this repository's installer; by default the current `install.ps1` is downloaded from main.

Running the same command again after an update reports "already up to date" and does not reinstall; if the feed is older than the installed version it also does nothing and says no downgrade. To repair/reinstall the same version, run `install.ps1` manually again (the updater has no `-Force`).

## Parameters

| Parameter | Default | Notes |
| --- | --- | --- |
| `-InstallDir <dir>` | `$env:LOCALAPPDATA\AutoAtlas` | Installed directory; reads its `install.json` and writes logs/state there. The same directory is passed to the installer on update. |
| `-FeedUrl <url>` | raw URL of `releases/latest.json` in AutoAtlas-releases | Must be `https://` with no `userinfo`; non-https is rejected with exit 2 before any network access. Overridden by `-FeedFile`. |
| `-FeedFile <path>` | none | Local feed JSON; takes precedence over `-FeedUrl`, for offline/tests; only use a local source you trust. |
| `-FromDirectory <dir>` | none | Passed to `install.ps1 -FromDirectory`: read zips and `SHA256SUMS.txt` from a local release directory, no artifact downloads. |
| `-InstallerPath <path>` | download main's `scripts/install.ps1` to a temp dir | Use a local `install.ps1` (tests use this repository's script). |
| `-CheckOnly` | off | Read-only check: prints the result and exits 0; **writes nothing** (no log/state/install files, no temp files; the remote feed is read into memory). Cannot be combined with register/unregister. |
| `-Quiet` | off | Suppresses informational console output; errors still go to stderr. A real run (not CheckOnly) still appends `update.log`, even when up to date. |
| `-NoPath` | off | Kept to make intent explicit / for the scheduled task command line. **The updater always passes `-NoPath` to the installer and never changes PATH itself**; PATH is untouched even without this switch. |
| `-RegisterAutoUpdate` | off | Explicitly register daily auto-update: copy `update.ps1` into the install directory and create a scheduled task; **does not fetch the feed or update now**; requires an existing `install.json`. The installer's `-AutoUpdate` registers through this same path (see "Register at install time"). |
| `-UnregisterAutoUpdate` | off | Deletes the scheduled task named by `-TaskName` (missing is fine); if the state file exists, sets `autoupdate.registered` to `false`; does not require `install.json`. |
| `-TaskName <name>` | `AutoAtlas Auto Update` | Task Scheduler name (used for register/unregister); must not contain double quotes, `< > ? *` or control characters; at most 200 chars. An existing same-named task is overwritten with `/F`; tests should use unique names and clean up. |
| `-TaskTime <HH:mm>` | `09:00` | Local daily time (24-hour; `9:05` normalises to `09:05`). Used for registration only; invalid values exit 2. |

`-RegisterAutoUpdate` and `-UnregisterAutoUpdate` are mutually exclusive, and neither can be combined with `-CheckOnly` (exit 2).

### Exit codes

| Code | Meaning |
| --- | --- |
| `0` | Up to date (feed ≤ installed version); `-CheckOnly` success (regardless of availability); update succeeded and passed post-install verification; register or unregister succeeded (including when the task did not exist). |
| `1` | Feed download/read failure, feed JSON/structure validation failure, installer non-zero exit, post-update consistency verification failure, state-write failure (after the installer completed), `schtasks` register/delete failure, etc. Check stderr and `update.log`. |
| `2` | Usage/parameter error (mutually exclusive switches, invalid TaskTime/TaskName, non-https FeedUrl, missing `-FromDirectory`/`-InstallerPath`), missing/unparseable `install.json`, invalid `installMode`. |

## State machine and update flow

```text
Argument/path validation (error -> exit 2, no writes)
        │
        ├─ -RegisterAutoUpdate ──> copy update.ps1 -> schtasks /Create -> /Query verify
        │                             └─ success: merge-write update-state.autoupdate -> exit 0
        │                             └─ failure: try to delete the task just created -> log register-failed -> exit 1
        ├─ -UnregisterAutoUpdate ─> /Query -> if present /Delete /F -> /Query verify again
        │                             └─ state exists: registered=false, unregisteredAt -> exit 0/1
        └─ check/update flow
             read install.json (missing/invalid -> exit 2; no log written)
             read feed + validate + select artifacts for the mode (failure -> exit 1; install unchanged)
             numeric compare feed.version with install.version
                ├─ feed.version <= install.version
                │      └─ "already up to date" (or a no-downgrade notice)
                │         only appends update.log; install unchanged, update-state not written → exit 0
                ├─ feed.version > install.version and -CheckOnly
                │      └─ print current/latest/tag/channel/notes/mode/action → exit 0 (zero writes)
                └─ feed.version > install.version and not CheckOnly
                       child process runs install.ps1:
                         -Tag <feed.tag> -InstallDir <dir> -NoPath
                         [add -Lite for lite] [add -FromDirectory <dir> when given]
                         ├─ installer exit != 0
                         │     └─ the installer's staging/rollback protects the install
                         │         update.ps1 logs installer-exit/result=failed → exit 1
                         │         update-state.json success state not written (left as-is / absent)
                         └─ installer exit == 0
                               └─ re-check install.json: version, tag, installMode, selected component sha256
                                  and that bin\atlas.exe (plus studio\autoatlas-desktop.exe for full) exist
                                    ├─ mismatch → log failed → exit 1 (no success state; see limitations)
                                    └─ match → atomically write update-state.json → log result=updated → exit 0
```

Mode resolution:

1. `install.json` has `installMode` equal to `full`/`lite` → use it;
2. no such field (older install) → `studio\autoatlas-desktop.exe` exists → `full`, else `lite`;
3. any other `installMode` → exit 2 (no guessing).
4. An update never switches modes: `lite` passes `-Lite` to the installer, `full` does not. A `full` install missing the `studio` artifact fails feed validation; `lite` requires only `cli`. To switch full→lite, run `install.ps1 -Lite` manually; afterwards `update.ps1` follows the new `install.json`.

Installer arguments (the child uses the system `WindowsPowerShell\v1.0\powershell.exe -NoProfile -ExecutionPolicy Bypass -File ...` so that `exit` does not terminate the updater and skip recording state):

```text
-Tag <feed.tag> -InstallDir "<InstallDir>" -NoPath [-Lite] [-FromDirectory "<FromDirectory>"]
```

The installer itself: reads that tag's `SHA256SUMS.txt` (online) or the sums in `-FromDirectory` → downloads/copies the selected zips → byte-for-byte SHA256 verification → archive entry safety checks → extracts to `InstallDir\.autoatlas-staging-*` → backs up and swaps `bin\` (and `studio\` for full) → runs `atlas.exe --version` and expects the version number → cleans up old backups on success; a swap/verification failure restores the old directories and exits 1; `update.ps1` only observes its exit code.

Version comparison rules:

- Only `major.minor.patch` of three non-negative integers is accepted (up to 9 digits each, no leading zeros); comparison is per-segment numeric, e.g. `9.10.0 > 9.9.9`, `10.0.0 > 9.9.9`.
- Prerelease/build metadata (such as `0.4.0-beta.1`, `0.4.0+abc`) is unsupported: a feed containing it exits 1 with an explanation rather than truncating and mis-comparing. The current release feed uses a purely numeric `version`; `v0.3.0-preview` is the `tag` form.
- Only a feed strictly greater than the installed version triggers an update; equal/older never writes install files or state (only a log append). There is no `-Force` and no same-version reinstall.

## Files, state and logs

| File | When | Content/notes |
| --- | --- | --- |
| `<InstallDir>\install.json` | read-only | Installer metadata: `version`, `tag`, `installMode`, `components.{cli,studio}.sha256`, etc. The updater reads it before and after installing. |
| `<InstallDir>\update-state.json` | on successful update, register, unregister | See example below; written atomically on update success (temp file in the same directory, then replace). up-to-date does **not** rewrite it; failures never write a success state; if no state ever existed, a standalone unregister does not create it. |
| `<InstallDir>\update.log` | every non-`-CheckOnly` run with a valid `install.json` | UTF-8 append; each line `UTC time [INFO/ERROR] key=value…`. Records run, feed/up-to-date, installer-exit, result=updated/failed, register/unregister results, errors. `-Quiet` still writes it. No feed query params/credentials; local paths are recorded. If the log cannot be written, only a warning (does not block the update). |
| `<InstallDir>\update.ps1` | only `-RegisterAutoUpdate` (directly, or via the installer's explicit `-AutoUpdate`) | Copied from the currently running script (or downloaded from the main raw URL as fallback) so the scheduled task can run it; written via a temp file then replaced. Without the installer's `-AutoUpdate`, no update script is looked up/downloaded/executed and this file is not created. |
| `%TEMP%\autoatlas-update-*` | during non-CheckOnly runs / registration | Temporary feed/installer downloads and schtasks output redirection; cleaned in `finally`. `-CheckOnly` creates nothing. |

`update-state.json` example (illustrative values only):

```json
{
  "schemaVersion": 1,
  "lastCheckedAt": "2026-06-01T03:04:05Z",
  "lastUpdatedAt": "2026-06-01T03:04:05Z",
  "fromVersion": "0.3.0",
  "toVersion": "0.4.0",
  "tag": "v0.4.0-preview",
  "result": "updated",
  "installerExit": 0,
  "installMode": "lite",
  "source": "github-release",
  "autoupdate": {
    "registered": true,
    "taskName": "AutoAtlas Auto Update",
    "taskTime": "09:00",
    "schedule": "DAILY",
    "logon": "current user, interactive only",
    "script": "C:\\Users\\me\\AppData\\Local\\AutoAtlas\\update.ps1",
    "action": "powershell.exe -NoProfile -ExecutionPolicy Bypass -File \"C:\\Users\\me\\AppData\\Local\\AutoAtlas\\update.ps1\" -InstallDir \"C:\\Users\\me\\AppData\\Local\\AutoAtlas\" -Quiet -NoPath",
    "registeredAt": "2026-06-01T03:10:00Z"
  }
}
```

- On update success: `result=updated`, `lastCheckedAt`/`lastUpdatedAt` (real UTC), `fromVersion`, `toVersion`, `tag`, `installerExit=0`, `installMode`, `source` (`directory` or `github-release`) are written; any existing `autoupdate` is preserved.
- Register: previous update fields are preserved; only `autoupdate` is added/replaced (`registered=true`, `taskName`, `taskTime`, `schedule=DAILY`, `logon`, `script`, `action`, `registeredAt`).
- Unregister: if the state exists and has `autoupdate`, set `registered=false` and add `unregisteredAt`; other fields stay.
- Failure: `update-state.json` is not rewritten (still absent if there was none); only `update.log` gets `result=failed` plus `stage` (e.g. `feed`/`feed-validation`/`installer`/`post-update-verification`/`state-write`). Installer failures also log `installer-exit installerExit=<code>` and the last lines of its output (at most 3 lines, for diagnosis).
- `-CheckOnly` writes none of these files. An up-to-date run changes nothing but appends `update.log`.

## Daily auto-update (explicit opt-in)

### Register at install time: installer `-AutoUpdate` (explicit, off by default)

Installer `scripts/install.ps1` supports `-AutoUpdate`. Nothing is registered by default; with the switch, only after the installation succeeded and `install.json` was written does the installer call `update.ps1 -RegisterAutoUpdate` to register the current user's daily task.

```powershell
# Install (lite or default full) and register daily auto-update after a successful install
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\install.ps1 -Lite -AutoUpdate
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\install.ps1 -AutoUpdate -TaskName "AutoAtlas Auto Update" -TaskTime 09:00 -NoPath

# Unregister (needs the same task name / install directory used when registering; defaults below)
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\AutoAtlas\update.ps1" -UnregisterAutoUpdate
```

- `-AutoUpdate` is **off by default**; without it no `update.ps1` is looked up, downloaded or executed, no `update.ps1`, `update-state.json` or `update.log` is created, and no scheduled task is created or changed (a sibling update script is not executed either).
- Only after installation verification succeeds and `install.json` has been written does the installer call, as a Windows PowerShell child process, `update.ps1 -RegisterAutoUpdate -InstallDir <InstallDir> -TaskName <TaskName> -TaskTime <TaskTime>`. Default task name `AutoAtlas Auto Update`, default time `09:00`; `-TaskName`/`-TaskTime` are passed through (ignored without `-AutoUpdate`; invalid values only make registration fail, the install still succeeds).
- Registration only registers the task: it does not fetch the feed or update now; registration is still performed by `update.ps1`, with the same `update-state.json.autoupdate` and `update.ps1` copy rules.
- **Registration failure is a warning only**: invalid task name/time, schtasks permission problems, script download failure, etc. print `installation succeeded, but auto-update was NOT registered: ...` plus a manual retry command; **installed files are not rolled back and the installer still exits 0**.
- With `-SkipCli` (no CLI installed) or if `install.json` could not be written, `-AutoUpdate` only warns and skips registration; the installation itself still succeeds.
- `-Lite -AutoUpdate` is supported (keeps the lite layout, CLI only); default full + `-AutoUpdate` is supported too.
- `update.ps1` prefers the script next to `install.ps1`; if it is not there (e.g. running a temporarily downloaded `install-autoatlas.ps1`), it downloads `scripts/update.ps1` from the main raw URL to a temporary file, calls it, and deletes the temporary file afterwards.
- Installer tests `scripts/test-install.ps1` (**218 checks**) cover: no flag touches no update files (including a sibling decoy `update.ps1` not being executed), `-Lite -AutoUpdate` and full + `-AutoUpdate`, `-TaskName`/`-TaskTime` pass-through, real register/query/XML/unregister (unique temporary task name, `finally` cleanup), registration failure warning only with exit 0, and no registration for a failed install. `scripts/test-update.ps1` (**133 checks**) tests only the updater itself and does not include this installer integration path.

### Manual registration: `update.ps1 -RegisterAutoUpdate`

```powershell
# Default install directory, default task name "AutoAtlas Auto Update", default daily 09:00
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\update.ps1 -RegisterAutoUpdate

# Custom install directory/time/task name
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\update.ps1 -RegisterAutoUpdate `
  -InstallDir C:\Tools\AutoAtlas -TaskName "AutoAtlas Auto Update" -TaskTime 09:00
```

- An existing `install.json` is required; without it, exit 2, no task is created and no script downloaded.
- Registration does not check the feed or update; it only registers "run the updater at this time every day".
- Copies the current `update.ps1` to `<InstallDir>\update.ps1` (not copied again if the running script is already that file; when running from a temporary script with no local source it can fall back to downloading `scripts/update.ps1` from main raw, then copy it). Each registration overwrites the target `update.ps1` with the current version.
- Creates a **current user** daily task with `schtasks.exe /Create /SC DAILY /ST <HH:mm> /F`; a same-named task is overwritten by `/F`. No `/RU`/`/RP`, no saved password, no administrator, no highest privileges.
- After creating it runs `/Query` to verify; success is printed after state is written; any failure tries to delete the task it just created and exits 1 (avoiding an orphan task that is not recorded). Note: if an old same-named task was overwritten by `/F` and then cleaned up in the failure path, the old task is not restored.
- On success `update-state.json.autoupdate` records the task name, time, schedule, script path and actual action.

The task actually created (checked with `schtasks /Query /XML`):

```text
Task name : <TaskName> (default AutoAtlas Auto Update)
Program   : powershell.exe
Arguments : -NoProfile -ExecutionPolicy Bypass -File "<InstallDir>\update.ps1" -InstallDir "<InstallDir>" -Quiet -NoPath
Trigger   : daily at local <TaskTime> (StartBoundary carries today's date, DaysInterval=1)
Account   : current user; LogonType = InteractiveToken (runs only while that user is logged on)
```

- The scheduled task runs the updater with `-Quiet -NoPath`: it **checks read-only and installs automatically when a newer version exists** — that is the "auto update" itself, not just a reminder. Console output is suppressed; results are in `update.log` / `update-state.json`.
- It does not run when powered off/logged off; no wake-up or catch-up is set, so missed times are not guaranteed to run (run it manually from Task Scheduler or run `update.ps1` again). There are no tray hints, system notifications or update pop-ups.
- When the path contains spaces `/TR` is quoted; a very long `InstallDir` may exceed the `schtasks` command-line limit and fail registration — the script shows the schtasks error and cleans up; use a shorter install path or run the updater manually.
- The task runs with the current user's normal privileges; because the install directory is under the user's profile (default `%LOCALAPPDATA%`) no administrator is required.

Inspect/confirm:

```powershell
schtasks /Query /TN "AutoAtlas Auto Update" /FO LIST /V
schtasks /Query /TN "AutoAtlas Auto Update" /XML
Get-Content "$env:LOCALAPPDATA\AutoAtlas\update.log" -Tail 20
Get-Content "$env:LOCALAPPDATA\AutoAtlas\update-state.json" -Raw
```

### Cancel

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\update.ps1 -UnregisterAutoUpdate
# custom name/dir also accepted: -TaskName ... -InstallDir ...
```

- If the task exists it is deleted with `schtasks /Delete /F` and verified again with `/Query`; if it does not exist the command still exits 0 (idempotent).
- If the state file exists, only `autoupdate.registered` is set to `false` and `unregisteredAt` recorded; logs and update records are kept.
- Unregistering does not uninstall AutoAtlas and does not delete `update.ps1`; you can still run it manually to check/update.
- A manual `schtasks /Delete` also removes the task, but does not update `update-state.json.autoupdate.registered`.

## Security model and boundaries

### Trust root: same-origin verification, not a signature

- The updater reads the feed from HTTPS GitHub raw; the installer downloads `SHA256SUMS.txt` and zips from HTTPS GitHub Releases; the default `install.ps1` is also fetched from HTTPS GitHub raw main. All of this comes from the GitHub repository/releases — the **same trust root**.
- `SHA256SUMS.txt` only proves "the zip bytes match the hashes listed in the same release"; it detects download corruption, wrong mirrors, or a zip replaced without updating the sums. **It is not a digital signature**: no independent key, no public key embedded in scripts, no minisign/Ed25519 verification, no TUF root rotation or threshold.
- Therefore: if the GitHub account/organisation, the `AutoAtlas-releases` content, or the `AutoAtlas` main branch is compromised, an attacker can replace feed, sums, zips (and the default `install.ps1` itself) together, and the updater cannot tell. HTTPS only protects transport; local proxies/enterprise interception still depend on the system trust store.
- Binaries are also unsigned; SmartScreen/antivirus behaviour is untested. Do not treat this as code signing or supply-chain verification.

### Feed and release consistency

- The updater takes `version`/`tag` from the feed and requires feed artifact names to match the version; the installer downloads `SHA256SUMS.txt` and the zips for that tag and verifies SHA256. After installation the updater reads the new `install.json` and checks `version == feed.version`, `tag == feed.tag`, `installMode`, `components.{cli,studio}.sha256 == feed.artifacts…sha256`, and that the required executables exist.
- **Limitation**: if the feed declaration differs from the release's `SHA256SUMS.txt`, the installer only trusts the sums (it checks version through the zip name and `--version`). When the installer exits 0, the updater's re-check notices the feed sha mismatch and reports failure without writing a success state; however the install directory may already have been swapped to "another zip that passed the sums" and the updater **does not roll back to the previous version**. The release pipeline must keep feed and sums in sync; if this happens, read `update.log` and re-run `install.ps1` from a trusted release.
- Similarly, if the post-install `install.json` re-check fails (unexpected version/tag/mode/component sha) or writing state fails, the exit code is 1 but the installed files may already be the new ones; the updater can only report honestly and not write a success state. Rollback capability is limited to the installer's own rollback during the swap/verify phase.
- No rollback counter / minimum version / timestamp freshness check: only "is it greater than the currently installed version". An attacker who controls the feed (in the unsigned model) can publish any higher version; they can also serve an older feed to block updates (no automatic downgrade). The feed's `publishedAt` is not used for security decisions.

### Runtime boundaries

- No downgrade, no same-version reinstall, no `-Force`. To repair an install run `install.ps1` manually.
- The updater itself never changes PATH and always passes `-NoPath` to the installer, whether or not `-NoPath` is given. So updates never add/repair PATH; if `bin` was not added at install time, keep using full paths or add `bin` manually.
- No administrator, no service/daemon, no run-at-startup; only the explicitly registered current-user daily task, `InteractiveToken`, runs while the user is logged on. No automatic wake-up, no guaranteed catch-up, no notification UI.
- The updater **never terminates any process**. If `atlas.exe`/Studio/a process using the install directory is running during an update, the installer's directory swap or backup cleanup may fail: the installer is designed to catch swap/version-verification failures and attempt rollback; a failed old-backup cleanup only warns and may leave a `.autoatlas-backup-*` directory. Close AutoAtlas Studio/CLI before updating. Locked running exe / file-in-use was not tested.
- There is no cross-process mutex/update lock: do not run a manual update at the same time as the scheduled task or two updaters at once; the installer has no global lock either. Concurrency can cause unpredictable directory swap conflicts.
- Windows x64 only; no macOS/Linux updater. No delta patches, no resumable downloads, no canary/percentage/channel selection, no side-by-side versions or rollback selection (`fromVersion`/`toVersion` are bookkeeping only). Old-version zips are cleaned by the installer on success; the updater keeps no old-version backup.
- Local `-FeedFile`, `-FromDirectory`, `-InstallerPath` are explicitly trusted local inputs (tests/offline/self-made mirror); do not point them at untrusted directories/feeds/scripts. `-FeedFile` can drive tag selection (feed.tag is passed to the installer); a local feed is still subject to tag/artifact name/sha structure validation and post-install re-check, but the local feed itself is not a trust proof.
- `-TaskName` an existing same-named task is overwritten with `/F`; tests should use unique names and clean up in finally. State/logs/install directory are not tamper-proof storage; any process that can write the install directory as the current user can change them. The updater is not a privilege boundary.

## Troubleshooting

| Symptom | Likely cause and fix |
| --- | --- |
| `install.json not found ...`, exit 2 | `-InstallDir` is not a directory installed by the official installer (or the default has no install yet). Install with `scripts/install.ps1` first, or pass the correct `-InstallDir`. No log/state is created in an empty directory. |
| exit 1, `download failed: ...` / `feed is not valid JSON` | Network unavailable, proxy/certificate problem, wrong feed URL, or non-JSON response (e.g. a GitHub error page). Check `-FeedUrl`/network, or use a trusted local `-FeedFile`. The install is unchanged. |
| exit 1, `feed artifact ... does not match expected` / `feed does not list a 'cli' artifact` | The feed's `version` does not match artifact file names/missing items, or full is missing `studio`. Fix the feed/release; do not bypass. |
| exit 1, installer prints `SHA256 mismatch for ...` | zip bytes differ from `SHA256SUMS.txt` (corrupted download / tampered / mismatched). The installer aborts before extraction; the install is unchanged. Re-fetch a trusted release or check `-FromDirectory`; do not edit the sums to "make it pass". |
| exit 1, `installation failed; changes were rolled back: ...` | Installer swap/verification failed and rollback was attempted, usually because `atlas.exe`/the desktop app is still running, files are locked or permissions are insufficient. Close all AutoAtlas processes and retry; if `.autoatlas-backup-*` remains, delete it after closing the processes. |
| exit 1, `post-update verification failed: ...` | The installer exited 0 but `install.json` version/tag/mode/component sha disagree with the feed. The install may already have changed; check `update.log`, compare the feed with the release's `SHA256SUMS.txt`/`install.json`, and if needed reinstall with a trusted installer. |
| Update seemed to succeed but `update-state.json` did not change | Check the exit code/log. State is written only when the installer exits 0 and post-install verification passes; `-CheckOnly` and up-to-date do not write state. If writing state failed, the updater exits 1 and says so in the log (the installer may have completed). |
| `-Quiet` shows no output | Quiet mode writes only `update.log` by design; check `<InstallDir>\update.log` (UTC times) and `update-state.json`. Errors should still appear on stderr. |
| Registration failed | Check stderr for `schtasks /Create failed ...`. Make sure `schtasks.exe` is available, the task name is valid, the session is not restricted, and `InstallDir` is not too long. The script cleans up the same-named task it just created and logs `result=register-failed`. |
| The scheduled task does not run | The task runs only while the current user is logged on (`InteractiveToken`) and has no catch-up/wake-up; check the status/last result of `schtasks /Query /TN ... /FO LIST /V` and `update.log`. Run `update.ps1 -Quiet` manually or "Run" the task in Task Scheduler. |
| An old install is detected as the wrong mode | Without `installMode`, the updater infers from whether `studio\autoatlas-desktop.exe` exists. If manual deletion/retention of the `studio` directory made this inconsistent, reinstall with `install.ps1` in the correct mode (`-Lite` or full) to write `installMode`; the updater only reads it. |
| Invalid `installMode` → exit 2 | `install.json` was corrupted; reinstall with the installer or fix it to `full`/`lite`. |
| I need to turn auto-update off without uninstalling | `powershell -NoProfile -ExecutionPolicy Bypass -File "<InstallDir>\update.ps1" -UnregisterAutoUpdate` (with a custom name also `-TaskName "<name>" -InstallDir "<InstallDir>"`). Deletes the scheduled task and sets `autoupdate.registered=false`; installed files and `update.ps1` stay. If the directory is gone, use `scripts\update.ps1 -UnregisterAutoUpdate -TaskName "AutoAtlas Auto Update"` from the repository, or delete the task in Task Scheduler. |

Debugging tips:

```powershell
# Full console output (do not use -Quiet)
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\update.ps1 -CheckOnly
# Recent log
Get-Content "$env:LOCALAPPDATA\AutoAtlas\update.log" -Tail 30
# Check install metadata and state
Get-Content "$env:LOCALAPPDATA\AutoAtlas\install.json" -Raw
Get-Content "$env:LOCALAPPDATA\AutoAtlas\update-state.json" -Raw -ErrorAction SilentlyContinue
```

## Tests

### How to run

```powershell
# By default takes real baseline zips from ..\AutoAtlas-releases\releases\v0.3.0 (or -ReleaseDir / AUTOATLAS_RELEASE_DIR)
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\test-update.ps1

# Optional: keep/specify a temp directory
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\test-update.ps1 -KeepTemp -TempRoot D:\Temp\auu-root
```

The tests are fully offline (only read the local feed and dist; no network) and need:

- this repository's current `scripts/update.ps1`, `scripts/install.ps1`;
- a real baseline release directory (by default the sibling `AutoAtlas-releases\releases\v0.3.0`, or `v0.3.0-preview`, or `-ReleaseDir`) containing the real `AutoAtlas-CLI-v0.3.0-windows-x64.zip`, `AutoAtlas-Studio-v0.3.0-windows-x64.zip`, `SHA256SUMS.txt`;
- the .NET Framework `csc.exe` (to compile a small **test-only** stub exe). Nothing is downloaded.

Current result: Windows PowerShell 5.1, **`total=133 passed=133 failed=0`** (about 25 s; `EXIT=0`). Tests use unique temporary task names and clean up in `finally`; afterwards there are no `AutoAtlas Update*` tasks, the User PATH is unchanged, and the real `%LOCALAPPDATA%\AutoAtlas` was not created or modified.

### Coverage (133 assertions)

- **Real baseline install**: install lite (`-Lite`, no `studio`) and full (with `studio`) into temporary directories using the current `install.ps1 -FromDirectory <real v0.3.0 release> -NoPath`; verify `install.json` version/`installMode`; an old install without `installMode` is inferred from the studio exe.
- **up-to-date no-op**: feed version = installed 0.3.0 → `-Quiet` exit 0 with no output; `install.json` and `bin\atlas.exe` hashes unchanged; `update-state.json` not written; nothing but the log changes.
- **`-CheckOnly` writes nothing when an update exists**: prints current/latest/updateAvailable/tag/channel/mode/notes/action; the install directory snapshot is unchanged and no state file appears.
- **Real update success (lite and full)**: feed `9.9.9` + synthetic dist (stub `atlas.exe` compiled by `csc.exe`, printing only `AutoAtlas 9.9.9`) → the real `install.ps1` verifies/extracts/swaps/runs it successfully; `install.json` version/tag/mode/component sha updated; `update-state.json` all fields (UTC times, from/to, tag, result=updated, installerExit=0, installMode, source) and the log written; a second run is up to date and does not rewrite state.
- **Numeric versions**: installed 9.9.9 with feed 9.10.0 → `updateAvailable: true`; 9.9.8 → no downgrade, install and state unchanged.
- **Bad feed fails closed**: malformed JSON, short version, prerelease, missing `cli`, artifact name/version mismatch, missing feed → exit 1 with install/state unchanged; `http://` FeedUrl → exit 2, zero writes; missing `install.json` → exit 2, no directory created.
- **Tampering rejected**: feed 10.0.0 + a CLI zip with 1 byte changed → update exits 1 and the output includes the installer's `SHA256 mismatch`; install/state are byte-identical to before, the old `atlas.exe` still runs; no staging/backup/tmp leftovers.
- **full path**: `mode full`, action without `-Lite`; a quiet update without `-NoPath` still does not touch PATH; after update `install.json` is full, the Studio component and `studio\autoatlas-desktop.exe` exist.
- **Scheduled task (real `schtasks`)**: register with a unique temporary task name at `-TaskTime 09:37` → exit 0; `/Query /XML` verifies `Command=powershell.exe`, arguments containing `-File "<InstallDir>\update.ps1" -InstallDir "<InstallDir>" -Quiet -NoPath`, `T09:37:00`, `DaysInterval=1`, `LogonType=InteractiveToken`; `<InstallDir>\update.ps1` hash equals the source script; `update-state.autoupdate` records registered/taskName/taskTime/schedule while earlier update fields are kept; registration does not trigger an update (`install.json` and exe hashes unchanged). With the registered task present, another update keeps `autoupdate`; `-UnregisterAutoUpdate` removes the task, sets `registered=false` + `unregisteredAt`, and repeating it is idempotent; invalid `-TaskTime 25:99` → exit 2 and no task; test `finally` cleans up, nothing remains.
- **Global invariants**: the User PATH is exactly the same as before the tests; the real `%LOCALAPPDATA%\AutoAtlas` does not exist before or after; no test scheduled tasks remain.

> The stub exists only in the test temp directory and is deleted at the end; it never enters the product, repository or a real install. The real 0.3.0 baseline uses the real CLI/Studio zips from `AutoAtlas-releases`.

### Untested / not covered

- **PowerShell 7 untested**: the script avoids PS7-only dependencies and uses dual-version-safe techniques (e.g. `Start-Process` raw argument strings for `/TR` to dodge 5.1 vs 7 native quoting differences), but has only run on PS 5.1.
- **The updater's default online feed path is untested**: automated tests are fully offline (local `-FeedFile` / `-FromDirectory`). On a networked machine, run `update.ps1 -CheckOnly` first to verify network/proxy before enabling the scheduled task. Installer online downloads are covered separately in [INSTALL.md](INSTALL.md).
- **The scheduled trigger firing was not waited for**: only real registration, the task XML (command/arguments/daily time/logon type) and deletion were verified; the action is the ordinary `update.ps1 -Quiet -NoPath`, whose manual/quiet path is tested.
- **Locked running exe / files in use were not tested**: relies on the installer's existing rollback logic, see "Runtime boundaries".
- Not tested: domain accounts, policy-restricted Task Scheduler, non-English system locale, Windows Server; very long `InstallDir` near the `schtasks` command-line limit; paths with special shell characters; proxy/enterprise TLS interception; SmartScreen/antivirus; disk full; power loss.
- No concurrency-lock design/tests; multi-user updates of the same directory were not tested.
- The **installer `-AutoUpdate` integration path** is not part of `scripts/test-update.ps1`'s 133 checks; it is covered by `scripts/test-install.ps1` (**218 checks**), see [INSTALL.md](INSTALL.md) §2.6 / §7.

---

*Updater: `scripts/update.ps1`; offline end-to-end tests: `scripts/test-update.ps1` (133 checks, Windows PowerShell 5.1). Installer `-AutoUpdate` integration is covered by `scripts/test-install.ps1` (218 checks).*
