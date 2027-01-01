[中文](../UPDATES.md) | **English**

# AutoAtlas Auto-Update (Windows x64 preview)

> Related: [Install and upgrade](INSTALL.md) · [Usage guide](USAGE.md) · [Update script](../../scripts/update.ps1) · [Update tests](../../scripts/test-update.ps1) · [Installer](../../scripts/install.ps1)

AutoAtlas updating has two layers:

- **Installer `scripts/install.ps1`**: the component that actually downloads/extracts/replaces files. It verifies the zip against `SHA256SUMS.txt`, stages, swaps directories, rolls back on failure, and runs `atlas.exe --version` to verify.
- **Updater `scripts/update.ps1`** (this page): it only does "read install metadata → read the release feed → numeric version comparison → if a higher version exists, invoke the installer as a child process → after a successful install, re-check consistency and record state". It does not implement a second extraction/verification path and does not bypass the installer's checks.

**Auto-update is off by default**: the installer does not register a scheduled task by default, and `update.ps1` does not silently install a task on its own. Only the installer's explicit `-AutoUpdate` (after a successful install the installer calls `update.ps1 -RegisterAutoUpdate`) or an explicit `update.ps1 -RegisterAutoUpdate` registers a daily scheduled task for the current user; you can also use `update.ps1` purely for manual checks/manual updates.

## What it is and what it is not

| Is | Is not |
| --- | --- |
| A manual check / manual update script runnable by the current user | Not an administrator/system-level update service |
| An explicit opt-in Windows scheduled task (`update.ps1 -RegisterAutoUpdate` or installer `-AutoUpdate`): once a day, runs as the current user at logon | Not a resident background process, tray app, or auto-waking daemon |
| Only calls the existing `install.ps1` when there is an update, reusing its SHA256 checks, staging, rollback, and version verification | Not a second installer; does not skip, weaken, or rewrite verification |
| Numeric `major.minor.patch` comparison; the same or an older feed does nothing; no downgrade | Not string comparison; does not compare prerelease precedence; does not support versions with `-beta.1`/`+build` |
| After a successful install writes `update-state.json`; a real failure writes `update.log` and no success state | Not "reports success even when the installer says it failed"; does not fabricate `lastUpdatedAt` on failure |
| Full-zip updates (lite downloads only the CLI zip; full downloads CLI + Studio zips) | Not delta/incremental patches, not staged rollout, not version rollback/multi-version coexistence |
| Windows x64 preview only | No macOS/Linux auto-update; no MSI/MSIX/app-store updater |
| The trust source is HTTPS + GitHub + same-origin `SHA256SUMS.txt` | **Not signature verification**; no independent signing root, public key, TUF/threshold signatures, or anti-rollback counter |

## Scope and prerequisites

- Windows x64 preview; uses only built-in Windows capabilities (`Invoke-WebRequest`, `schtasks.exe`, .NET classes, built-in cmdlets); does not call `gh`, `git`, or `curl.exe`, and downloads no extra tools.
- No administrator required. The scripts do not request elevation, and the scheduled task runs as the current user, only at logon (`InteractiveToken`).
- Requires an existing installation made with the official `scripts/install.ps1` (there is an `install.json` in the directory). If `install.json` is missing, the updater exits with code 2 and asks to install first; it will not guess an install directory, nor "update" an empty directory.
- The scripts are written in Windows PowerShell 5.1-compatible syntax (`#requires -Version 5.1`) and avoid PowerShell 7-only syntax; **testing was done only on Windows PowerShell 5.1; PowerShell 7 is not installed and was not tested** (see "Tests and evidence").
- Default install directory: `$env:LOCALAPPDATA\AutoAtlas`; use `-InstallDir` for a custom directory.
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
    { "id": "cli",    "file": "releases/v0.3.0/AutoAtlas-CLI-v0.3.0-windows-x64.zip",    "sha256": "…64 hex…", "bytes": 3461188 },
    { "id": "studio", "file": "releases/v0.3.0/AutoAtlas-Studio-v0.3.0-windows-x64.zip", "sha256": "…64 hex…", "bytes": 15303114 }
  ]
}
```

The updater validates the feed (an invalid feed means failure; the installation is not changed):

- `product == "AutoAtlas"`; `version` is purely numeric `X.Y.Z` (no leading zeros, no prerelease/build suffix); `tag` follows the same safe-tag rule as the installer (`[A-Za-z0-9][A-Za-z0-9._-]{0,63}`, no `..`).
- `artifacts` is non-empty; every entry has non-empty `id`, `file`, and 64-hex `sha256`; if `bytes` is present it must be a positive integer.
- Artifacts required by the current mode: **lite must have `cli`; full must have `cli` and `studio`**; the same id cannot appear twice.
- Artifact filenames must match the version: `AutoAtlas-CLI-v<version>-windows-x64.zip` (`studio` is `AutoAtlas-Studio-v<version>-windows-x64.zip`).
- `channel`, `notes`, `bytes`, `publishedAt` are only for display/recording; `channel` does not participate in version selection (this updater does not switch channels).

> What `install.ps1` actually verifies is `SHA256SUMS.txt` and the zip under the release tag directory; the `sha256` in the feed is compared and re-checked by `update.ps1` after installation. Both should be generated by the same release pipeline; see "Security model and boundaries".

## Quick start (manual)

From the repository root (or after downloading the scripts to your machine), use `powershell.exe`:

```powershell
# 1) Check only; writes no files at all (including logs and state)
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\update.ps1 -CheckOnly

# 2) Check against a custom install directory
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\update.ps1 -CheckOnly -InstallDir C:\Tools\AutoAtlas

# 3) Manual update (only calls install.ps1 when there is an update; does not modify PATH afterwards)
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\update.ps1

# 4) Scheduled-task / unattended use: quiet mode; still writes <InstallDir>\update.log
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\update.ps1 -Quiet
```

Example output of `-CheckOnly` (actual values change with the feed):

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

Offline/local source (usable for tests or internal mirrors; the installer still enforces SHA256):

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\update.ps1 `
  -InstallDir C:\Temp\AutoAtlas `
  -FeedFile .\feed.json `
  -FromDirectory .\dist\releases\v0.4.0 `
  -InstallerPath .\scripts\install.ps1 `
  -CheckOnly
```

Removing `-CheckOnly` performs an update from the local source. The `-FromDirectory` directory must contain that version's CLI/Studio zips and `SHA256SUMS.txt` (same requirements as `install.ps1 -FromDirectory`); `-InstallerPath` is for testing or pinning this repository's installer; by default the current `install.ps1` is downloaded from the main branch.

Running the same command again after a successful update reports "already up to date" and does not reinstall; if the feed is older than the installed version, it likewise does nothing and notes that it does not downgrade. To repair/reinstall the same version, run `install.ps1` manually again (this updater has no `-Force`).

## Parameters

| Parameter | Default | Description |
| --- | --- | --- |
| `-InstallDir <dir>` | `$env:LOCALAPPDATA\AutoAtlas` | Installed directory; reads its `install.json` and writes logs/state there. Passed to the installer as the same directory when updating. |
| `-FeedUrl <url>` | The AutoAtlas-releases `releases/latest.json` raw URL | Must be `https://` and must not carry `userinfo`; a non-https URL is rejected with exit 2 before any network access. Overridden by `-FeedFile`. |
| `-FeedFile <path>` | none | Local feed JSON; takes precedence over `-FeedUrl`, for offline/testing; use a local feed only if you trust that file. |
| `-FromDirectory <dir>` | none | Forwarded to `install.ps1 -FromDirectory`: read zips and `SHA256SUMS.txt` from a local release directory without downloading artifacts. |
| `-InstallerPath <path>` | download main-branch `scripts/install.ps1` to a temp dir | Specify a local `install.ps1` (tests use the current repo's script). |
| `-CheckOnly` | off | Read-only check: print the result and exit 0; **writes no files at all** (no log/state/install files, no temp files; the remote feed is read into memory). Cannot be combined with register/unregister. |
| `-Quiet` | off | Suppresses informational console output; errors still go to stderr. Real runs (non-CheckOnly) still append `update.log`, even when the result is up-to-date. |
| `-NoPath` | off | Kept for explicitness / automatic-task command lines. **The updater always passes `-NoPath` to the installer and never changes PATH itself**; even without this switch the updater does not touch PATH. |
| `-RegisterAutoUpdate` | off | Explicitly registers daily auto-update: copies `update.ps1` to the install directory and creates a scheduled task; **does not fetch the feed or update immediately**; requires an existing `install.json`. The installer's `-AutoUpdate` also registers through this path (see "Register at install time"). |
| `-UnregisterAutoUpdate` | off | Deletes the scheduled task named by `-TaskName` (not existing is not an error); if a state file exists, sets `autoupdate.registered` to `false`; does not require `install.json`. |
| `-TaskName <name>` | `AutoAtlas Auto Update` | Scheduled-task name (used by register/unregister); must not contain `" < > \| ? *` or control characters; at most 200 characters. Tests must use a unique name and clean it up. |
| `-TaskTime <HH:mm>` | `09:00` | Daily local time (24-hour clock; e.g. `9:05` is normalized to `09:05`). Used only when registering; an invalid value exits 2. |

`-RegisterAutoUpdate` and `-UnregisterAutoUpdate` are mutually exclusive, and neither can be combined with `-CheckOnly` (exit 2).

### Exit codes

| Exit code | Meaning |
| --- | --- |
| `0` | Already up to date (feed ≤ installed version); `-CheckOnly` succeeded (with or without an update); the update succeeded and passed post-install verification; register/unregister succeeded (including when the task was already absent). |
| `1` | Feed download/read failure, feed JSON/structure validation failure, installer exited non-zero, post-install consistency re-check failure, state file write failure (after the installer had completed), `schtasks` register/delete failure, etc. Inspect stderr and `update.log`. |
| `2` | Usage/argument error (mutually exclusive switches, invalid TaskTime/TaskName, non-https FeedUrl, missing `-FromDirectory`/`-InstallerPath`), `install.json` missing or unparseable, invalid `installMode`. |

## State machine and update flow

```text
argument/path validation (error -> exit 2, no writes)
        │
        ├─ -RegisterAutoUpdate ──> copy update.ps1 -> schtasks /Create -> /Query verify
        │                             └─ success: merge-write update-state.autoupdate -> exit 0
        │                             └─ failure: try to delete the just-created task -> log register-failed -> exit 1
        ├─ -UnregisterAutoUpdate ─> /Query -> if present /Delete /F -> /Query verify again
        │                             └─ state exists: registered=false, unregisteredAt -> exit 0/1
        └─ check/update flow
             read install.json (missing/invalid -> exit 2; no log write)
             read feed + validate + select artifacts for the mode (failure -> exit 1; install unchanged)
             numeric compare feed.version vs install.version
                ├─ feed.version <= install.version
                │      └─ "already up to date" (or notes no downgrade)
                │         only append update.log; no install change, no update-state write -> exit 0
                ├─ feed.version > install.version and -CheckOnly
                │      └─ print current/latest/tag/channel/notes/mode/action -> exit 0 (zero writes)
                └─ feed.version > install.version and not CheckOnly
                       run install.ps1 as a child process:
                         -Tag <feed.tag> -InstallDir <dir> -NoPath
                         [add -Lite for lite] [add -FromDirectory <dir> if given]
                         ├─ installer exit != 0
                         │     └─ installer staging/rollback protects the install
                         │         update.ps1 records installer-exit/result=failed -> exit 1
                         │         update-state.json gets no success write (kept as-is/absent)
                         └─ installer exit == 0
                               └─ re-check install.json: version, tag, installMode, selected component sha256,
                                  and that bin\atlas.exe (plus studio\autoatlas-desktop.exe for full) exists
                                    ├─ mismatch -> record failed -> exit 1 (no success state; see limits)
                                    └─ match -> atomically write update-state.json -> record result=updated -> exit 0
```

Mode resolution:

1. `install.json` has `installMode` and it is `full`/`lite` → use it directly;
2. no such field (old install) → `full` if `studio\autoatlas-desktop.exe` exists, otherwise `lite`;
3. `installMode` has another value → exit 2 (no guessing).
4. Updates never switch mode: `lite` adds `-Lite` to the installer; `full` does not. `full` fails at feed validation if the `studio` artifact is missing; `lite` only requires the `cli` artifact. To switch full→lite, run `install.ps1 -Lite` manually; after that `update.ps1` works from the new `install.json`.

Arguments passed to the installer (the child process uses the system `WindowsPowerShell\v1.0\powershell.exe -NoProfile -ExecutionPolicy Bypass -File ...` so an `exit` cannot end the updater itself and skip state writing):

```text
-Tag <feed.tag> -InstallDir "<InstallDir>" -NoPath [-Lite] [-FromDirectory "<FromDirectory>"]
```

The installer itself: reads `SHA256SUMS.txt` for that tag (online) or the sums in `-FromDirectory` → downloads/copies the selected zip → byte-by-byte SHA256 verification → safe zip-entry checks → extracts to `InstallDir\.autoatlas-staging-*` → backs up and swaps `bin\` (and `studio\` for full) → runs `atlas.exe --version` to confirm that version appears → cleans up old backups on success; if swap/verification fails it restores the old directory and exits 1; `update.ps1` just observes its exit code.

Version comparison rules:

- Only `major.minor.patch` of three non-negative integers is accepted (each up to 9 digits, no leading zeros); comparison is per segment as integers, e.g. `9.10.0 > 9.9.9`, `10.0.0 > 9.9.9`.
- Prerelease/build metadata (e.g. `0.4.0-beta.1`, `0.4.0+abc`) is not supported: if present in the feed it exits 1 with an explanation rather than truncating and mis-comparing. The current release feed uses a purely numeric `version`; only the tag is in `v0.3.0-preview` form.
- Only a feed strictly greater than the installed version triggers an update; equal/older does not write any install files or state (only a log append). There is no `-Force`, and the same version is not reinstalled.

## Files, state, and logs

| File | When | Content / notes |
| --- | --- | --- |
| `<InstallDir>\install.json` | read-only | Metadata written by the installer: `version`, `tag`, `installMode`, `components.{cli,studio}.sha256`, etc. The updater reads it both before and after installation. |
| `<InstallDir>\update-state.json` | update success, register, unregister | See the example below; on successful update written atomically (temp file in the same dir, then replace). up-to-date **does not rewrite** it; failure writes no success state; if no state ever existed, unregistering the task alone does not create it. |
| `<InstallDir>\update.log` | every non-`-CheckOnly` run with a valid `install.json` | UTF-8 append; each line is `UTC time [INFO|ERROR] key=value…`. Records run, feed/up-to-date, installer-exit, result=updated/failed, register/unregister results, errors. `-Quiet` also writes it. No feed query parameters/credentials; local paths are recorded. If the log cannot be written, only a warning; the update is not blocked. |
| `<InstallDir>\update.ps1` | `-RegisterAutoUpdate` only (run directly, or invoked by the installer's explicit `-AutoUpdate`) | Copied from the currently running script (or downloaded as a fallback from the main-branch raw URL) for the scheduled task; temp file first, then replace. When the installer is not passed `-AutoUpdate`, it does not look up, download, or execute any update script, nor create this file. |
| `%TEMP%\autoatlas-update-*` | during non-CheckOnly runs/registration | Temp feed/installer downloads, schtasks output redirection; cleaned up in `finally`. `-CheckOnly` creates none. |

`update-state.json` example (values illustrative only):

```json
{
  "schemaVersion": 1,
  "lastCheckedAt": "2027-01-01T03:04:05Z",
  "lastUpdatedAt": "2027-01-01T03:04:05Z",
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
    "registeredAt": "2027-01-01T03:10:00Z"
  }
}
```

- On update success: `result=updated`, `lastCheckedAt`/`lastUpdatedAt` (real UTC), `fromVersion`, `toVersion`, `tag`, `installerExit=0`, `installMode`, `source` (`directory` or `github-release`) are written; any existing `autoupdate` is preserved.
- Register: keep previous update fields; only add/replace `autoupdate` (`registered=true`, `taskName`, `taskTime`, `schedule=DAILY`, `logon`, `script`, `action`, `registeredAt`).
- Unregister: if state exists and has `autoupdate`, set `registered=false` and add `unregisteredAt`; other fields are preserved.
- Failure: existing `update-state.json` is not overwritten (still absent if it was absent); only `update.log` gets `result=failed` and `stage` (e.g. `feed`/`feed-validation`/`installer`/`post-update-verification`/`state-write`). On installer failure the log also includes `installer-exit installerExit=<code>` and a tail summary of the actual output (at most 3 lines, for diagnosis).
- `-CheckOnly` writes none of these files at all. up-to-date changes no file except the log (a per-file snapshot of the install directory gains only `update.log`).

## Daily auto-update (explicit opt-in)

### Register at install time: installer `-AutoUpdate` (explicit, off by default)

The installer `scripts/install.ps1` now supports `-AutoUpdate`. It does not register by default; when passed explicitly, it calls `update.ps1 -RegisterAutoUpdate` to register the current user's daily task only after the install has succeeded and `install.json` has been written.

```powershell
# Install (lite or default full) and register daily auto-update after a successful install
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\install.ps1 -Lite -AutoUpdate
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\install.ps1 -AutoUpdate -TaskName "AutoAtlas Auto Update" -TaskTime 09:00 -NoPath

# Unregister (needs the same task name/install dir as when registered; defaults below)
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\AutoAtlas\update.ps1" -UnregisterAutoUpdate
```

- `-AutoUpdate` is **off by default**; without this switch it does not look up, download, or execute any `update.ps1`, does not create `update.ps1`, `update-state.json`, or `update.log`, and does not create or change a scheduled task (even if an update script is present in the same directory, it is not executed).
- Only after the install verification succeeds and `install.json` has been written does the installer invoke `update.ps1 -RegisterAutoUpdate -InstallDir <InstallDir> -TaskName <TaskName> -TaskTime <TaskTime>` as a Windows PowerShell child process. Default task name `AutoAtlas Auto Update`, default time `09:00`; `-TaskName`/`-TaskTime` may be passed (ignored without `-AutoUpdate`; invalid values only make registration fail, and the install still succeeds).
- It only registers the task: it does not fetch the feed and does not update immediately; registration is still done by `update.ps1`, and the same `update-state.json.autoupdate` and `update.ps1` copy rules apply.
- **Registration failure is only a warning**: on an invalid task name/time, insufficient schtasks permissions, script download failure, etc., the installer prints `installation succeeded, but auto-update was NOT registered: ...` plus a manual retry command; **it does not roll back installed files, and the installer still exits 0**.
- With `-SkipCli` (CLI not installed) or when `install.json` could not be written, passing `-AutoUpdate` only warns and skips registration; the installation itself still succeeds.
- `-Lite -AutoUpdate` is supported (keeps the lite layout, CLI only); default full + `-AutoUpdate` is supported as well.
- `update.ps1` prefers the script in the same directory as `install.ps1`; if it does not exist (e.g. running from a temporarily downloaded `install-autoatlas.ps1`), it downloads `scripts/update.ps1` from the main-branch raw URL to a temp file, invokes it, and cleans the temp file up afterwards.
- The integration tests belong to the installer suite: `scripts/test-install.ps1` (install-ux: **152→218 checks**) covers no-flag not touching update files (including a decoy update.ps1 not being executed), `-Lite -AutoUpdate`, full + `-AutoUpdate`, `-TaskName`/`-TaskTime` pass-through, registration failure warning still exit 0, no registration when the install fails, unique temporary task-name cleanup, etc. The **133 checks** of `scripts/test-update.ps1` test only the updater itself and do not include this installer integration path.

### Manual registration: `update.ps1 -RegisterAutoUpdate`

```powershell
# default install dir, default task name "AutoAtlas Auto Update", default daily 09:00
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\update.ps1 -RegisterAutoUpdate

# custom install dir / time / task name
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\update.ps1 -RegisterAutoUpdate `
  -InstallDir C:\Tools\AutoAtlas -TaskName "AutoAtlas Auto Update" -TaskTime 09:00
```

- Requires an existing `install.json`; without it, exit 2, no task created, no script downloaded.
- Does not check the feed or perform an update when registering; it only registers "run the updater at this time every day".
- Copies the current `update.ps1` to `<InstallDir>\update.ps1` (does not copy again if the current script is already that file; if run from a temp script with no local source file, it may fall back to downloading `scripts/update.ps1` from the main-branch raw URL and then copy). Each registration overwrites the target `update.ps1` with the current version.
- Uses `schtasks.exe /Create /SC DAILY /ST <HH:mm> /F` to create a daily task for **the current user**; a same-named task is overwritten by `/F`. No `/RU`/`/RP` is passed, no password stored, no administrator requested, no highest privileges set.
- After registration, runs `/Query` to confirm; prints success after the state is written; any failing step tries to delete the just-created task and exits 1 (to avoid an unaccounted orphan task). Note: if a same-named old task was overwritten by `/F` and then cleaned up in the failure branch, the old task is not restored.
- On success `update-state.json.autoupdate` records the task name, time, schedule, script path, and actual action.

The task actually created (verified by the tests via `schtasks /Query /XML`):

```text
Task name : <TaskName> (default AutoAtlas Auto Update)
Program   : powershell.exe
Arguments : -NoProfile -ExecutionPolicy Bypass -File "<InstallDir>\update.ps1" -InstallDir "<InstallDir>" -Quiet -NoPath
Trigger   : daily local <TaskTime> (StartBoundary carries today's date, DaysInterval=1)
Account   : current user; LogonType = InteractiveToken (runs only while that user is logged on)
```

- The scheduled task runs the updater with `-Quiet -NoPath`: **read-only check, and if there is an update installs it automatically** — that is "auto-update" itself, not just a reminder. Output is suppressed; see `update.log` / `update-state.json` for the result.
- It does not run at shutdown/when logged out; no wake-up or catch-up is set, so missed scheduled times are not guaranteed to run automatically (you can run it manually in Task Scheduler, or run `update.ps1` again). No tray prompt / system notification / update popup.
- When paths contain spaces, `/TR` uses quotes (tested with a temp root containing spaces); an overly long `InstallDir` may exceed the `schtasks` command-line limit and fail registration — the script shows the schtasks error and cleans up; use a shorter install path or run the updater manually.
- The task runs by default with the current user's normal privileges; the install directory is under the user directory (default `%LOCALAPPDATA%`), so no administrator is needed.

Inspect / confirm:

```powershell
schtasks /Query /TN "AutoAtlas Auto Update" /FO LIST /V
schtasks /Query /TN "AutoAtlas Auto Update" /XML
Get-Content "$env:LOCALAPPDATA\AutoAtlas\update.log" -Tail 20
Get-Content "$env:LOCALAPPDATA\AutoAtlas\update-state.json" -Raw
```

### Unregister

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\update.ps1 -UnregisterAutoUpdate
# a custom name/dir is also accepted: -TaskName ... -InstallDir ...
```

- If the task exists, `schtasks /Delete /F` removes it and `/Query` confirms again; if it does not exist, it still exits 0 (idempotent).
- If the state file exists, only `autoupdate.registered` is set to `false` and `unregisteredAt` recorded; logs and update records are not deleted.
- Unregistering does not uninstall AutoAtlas and does not delete `update.ps1`; it can still be run manually afterwards to check/update.

> **Installer `-AutoUpdate` is implemented (explicit, off by default)**: after a successful install the installer uses `update.ps1 -RegisterAutoUpdate -InstallDir <dir> -TaskName <name> -TaskTime <HH:mm>` to register the current user's daily task (`-TaskName`/`-TaskTime` may be passed; defaults `AutoAtlas Auto Update` / `09:00`); a registration failure is only a warning, there is no rollback, and the installer still exits 0; without `-AutoUpdate` it does not touch update files at all; `-Lite -AutoUpdate` is supported. You can also skip the installer switch and run `update.ps1 -RegisterAutoUpdate` directly as above. See "Register at install time" above and "Installer `-AutoUpdate` implemented" at the end of this document.

## Security model and boundaries

### Trust root: same-origin verification, not a signature

- The updater reads the feed from HTTPS GitHub raw; the installer downloads `SHA256SUMS.txt` and the zip from HTTPS GitHub Releases; the default `install.ps1` also comes from HTTPS GitHub raw main. All of this comes from the GitHub repository/release — **the same trust source**.
- `SHA256SUMS.txt` only proves "the zip bytes match the hash listed in the same release"; it can detect download corruption, a wrong mirror, or a zip replaced without updating the sums. **It is not a digital signature**: no independent key, no public key embedded in the scripts, no minisign/Ed25519 verification, no TUF root rotation or threshold.
- Therefore: if the GitHub account/organization, the published `AutoAtlas-releases` content, or the `AutoAtlas` main branch is compromised, an attacker can replace the feed, sums, zip (and the default-downloaded `install.ps1` itself) together — this updater cannot detect it. HTTPS only protects the transport link; local proxies/enterprise intermediate certificates still depend on the system trust store.
- Likewise, the binaries are unsigned (covered in the installer docs); SmartScreen/antivirus behavior was not tested. Do not treat this as code signing or supply-chain integrity verification.

### Feed and release consistency

- The updater takes `version`/`tag` from the feed and requires the feed's artifact names to match the version; the installer downloads `SHA256SUMS.txt` and the zips by tag from GitHub and verifies SHA256. After a successful install, the updater reads the new `install.json` again and checks `version == feed.version`, `tag == feed.tag`, `installMode`, `components.{cli,studio}.sha256 == feed.artifacts…sha256`, and that the required exes exist.
- **Limitation**: if the feed declaration and the release's `SHA256SUMS.txt` disagree, the installer is only responsible for sums (it checks the version via zip name and `--version`). After the installer exits 0, the updater's re-check finds the feed sha mismatch and reports failure without writing success state; but by then the install directory may already have been swapped by the installer to "another zip that passed sums verification", and the updater **does not automatically roll back to the old version**. The release pipeline must keep the feed and sums in sync; if this happens, inspect `update.log` and re-run `install.ps1` from a trusted release.
- Similarly: if the post-install `install.json` re-check fails (version/tag/mode/component sha unexpected) or the state write fails after the installer succeeded, the exit code is 1, but the installation may already be the new files; the updater can only report the error honestly and not write success state. Rollback capability is limited to the installer's own rollback during the swap/verification stage.
- No anti-rollback counter / minimum version / timestamp freshness check: it only asks "is the feed version greater than the currently installed version". An attacker controlling the feed (under the unsigned model) can publish any higher version; they can also make the feed temporarily return an old version to block updates (no automatic downgrade install happens). The feed's `publishedAt` is not used for security decisions.

### Runtime boundaries

- No downgrade, no same-version reinstall, no `-Force`. To repair an install, run `install.ps1` manually.
- The updater itself does not modify PATH and always passes `-NoPath` to the installer whether or not `-NoPath` was passed to it. So updating does not add/repair PATH; if `bin` was not added to PATH at install time, keep using the full path or add `bin` to PATH manually.
- No administrator, no service/background daemon, no auto-start at boot; only an explicitly registered current-user daily task, `InteractiveToken`, runs while the user is logged on. No auto-wake, no guaranteed catch-up after a miss, no notification UI.
- The updater **does not terminate any process**. If `atlas.exe`/Studio/other processes using the install directory are still running during an update, the installer's directory swap or backup cleanup may fail: the installer is designed to catch swap/version-verification failures and try to roll back; old-backup cleanup failures only warn and may leave `.autoatlas-backup-*` directories. Close AutoAtlas Studio/CLI before updating. **This test round did not test the "running exe locked" scenario**; this limitation is based on the installer's existing implementation and docs.
- No cross-process mutex/update lock: do not run a manual update and the scheduled task at the same time, or two updaters at once; the installer has no global lock either. Concurrency may cause unpredictable directory-swap conflicts.
- Windows x64 only; no macOS/Linux updater. No delta, no resumable downloads, no staged rollout/percentage/channel-based selection, no multi-version coexistence or rollback version selection (`fromVersion`/`toVersion` are just bookkeeping). Old-version zips are cleaned up by the installer after success; the updater keeps no old-version backup.
- Local `-FeedFile`, `-FromDirectory`, `-InstallerPath` are explicitly trusted local inputs (tests/offline/self-made mirrors); do not point them at untrusted directories/feeds/scripts. `-FeedFile` can drive tag selection (feed.tag is passed to the installer); a local feed is still subject to the tag/artifact-name/sha structural checks and post-install re-check, but the local feed itself is not proof of a trusted source.
- A same-named `-TaskName` task is overwritten by `/F`; tests must use a unique name and clean up in `finally`. State/logs/install dir are not tamper-proof storage; any process that can write the install directory as the current user can modify them. The updater is not a permission boundary.

## Troubleshooting

| Symptom | Possible cause and handling |
| --- | --- |
| `install.json not found ...`, exit 2 | `-InstallDir` is not a directory installed by the official installer (or the default directory has no install yet). Install first with `scripts/install.ps1`, or pass the correct `-InstallDir`. No log/state is created in an empty directory. |
| exit 1, `download failed: ...` / `feed is not valid JSON` | Network unavailable, proxy/certificate issue, wrong feed URL, or a non-JSON response (e.g. a GitHub error page). Check `-FeedUrl`/network, or use a trusted local `-FeedFile`. The installation is unchanged. |
| exit 1, `feed artifact ... does not match expected` / `feed does not list a 'cli' artifact` | The feed's `version` does not match the artifact filename/item, or `studio` is missing for full. Fix the feed/release; do not bypass. |
| exit 1, installer outputs `SHA256 mismatch for ...` | Zip bytes do not match `SHA256SUMS.txt` (corrupted download/tampered/mismatch). The installer aborts before extracting; the installation is unchanged. Re-fetch a trusted release or check `-FromDirectory`; do not edit sums by hand to "make it pass". |
| exit 1, `installation failed; changes were rolled back: ...` | Installer swap/verification failed and rollback was attempted — commonly because `atlas.exe`/the desktop app is still running, files are locked, or permissions are insufficient. Close all AutoAtlas processes and rerun; if `.autoatlas-backup-*` remains, manually clean it after closing processes. |
| exit 1, `post-update verification failed: ...` | The installer exited 0 but `install.json`'s version/tag/mode/component sha differ from the feed. The installation may already have changed; check `update.log`, compare the feed with the release's `SHA256SUMS.txt`/`install.json`, and reinstall with a trusted installer if needed. |
| Update seems to succeed but `update-state.json` did not change | Check the exit code/log. State is written only when the installer exits 0 and the post-install re-check passes; `-CheckOnly` and up-to-date do not write state. If the state write fails, the updater exits 1 and says so in the log (the installer may have completed). |
| `-Quiet` shows no output | By design quiet mode only writes `update.log`; check `<InstallDir>\update.log` (UTC timestamps) and `update-state.json`. Errors should still appear on stderr. |
| Registration fails | Check stderr's `schtasks /Create failed ...`. Confirm `schtasks.exe` is available, the task name is valid, the session is not restricted, and `InstallDir` is not too long. On failure the script cleans up the just-created new task and logs `result=register-failed`. |
| Scheduled task does not run | The task runs only while the current user is logged on (`InteractiveToken`), and no catch-up/wake-up is set; check `schtasks /Query /TN ... /FO LIST /V` status/last result and `update.log`. Run `update.ps1 -Quiet` manually or use Task Scheduler "Run". |
| An old install is detected with the wrong mode | When `install.json` has no `installMode`, it is inferred from whether `studio\autoatlas-desktop.exe` exists. If manual deleting/leaving of the `studio` directory made them inconsistent, reinstall with `install.ps1` in the correct mode (`-Lite` or full) to write `installMode`; the updater only reads, never modifies that field. |
| Invalid `installMode` causes exit 2 | `install.json` was corrupted; reinstall with the installer, or fix it to `full`/`lite`. |

Debugging tips:

```powershell
# See the full console output (do not use -Quiet)
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\update.ps1 -CheckOnly
# See recent log
Get-Content "$env:LOCALAPPDATA\AutoAtlas\update.log" -Tail 30
# Check install metadata and state
Get-Content "$env:LOCALAPPDATA\AutoAtlas\install.json" -Raw
Get-Content "$env:LOCALAPPDATA\AutoAtlas\update-state.json" -Raw -ErrorAction SilentlyContinue
```

## Tests and evidence

### How to run

```powershell
# By default takes the real baseline zips from ..\AutoAtlas-releases\releases\v0.3.0 (or -ReleaseDir / AUTOATLAS_RELEASE_DIR)
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\test-update.ps1

# Optional: keep/specify a temp directory
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\test-update.ps1 -KeepTemp -TempRoot D:\Temp\auu-root
```

The test is fully offline (reads only the local feed and dist; makes no network requests) and requires:

- the current repository's `scripts/update.ps1`, `scripts/install.ps1`;
- a real baseline release directory (by default looks for a sibling `AutoAtlas-releases\releases\v0.3.0`, or `v0.3.0-preview`, or `-ReleaseDir`), containing the real `AutoAtlas-CLI-v0.3.0-windows-x64.zip`, `AutoAtlas-Studio-v0.3.0-windows-x64.zip`, `SHA256SUMS.txt`;
- the .NET Framework built-in `csc.exe` (to compile **test-only** small stub exes, see below). Nothing is downloaded.

### Actual results this time

Environment: Windows PowerShell **5.1.26100.10248**, current user `LAPTOP-53GLDQRT\ASUS`, **non-elevated** (`IsInRole(Administrator) = False`), Windows x64 preview.

Command and result (2027-01-01, this machine):

```text
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\test-update.ps1

AutoAtlas updater tests: total=133 passed=133 failed=0
Task Scheduler exercised: yes (unique name, removed)
EXIT=0 elapsed=25.8s
```

Also re-ran the full suite from a **temp root containing spaces** (`%TEMP%\auu root`, the test's `-TempRoot`): likewise `total=133 passed=133 failed=0`, EXIT=0, about 26.1 s; the task `/TR` quoting for paths with spaces passed, no leftovers under that temp root after the test, and the empty root was deleted.

Post-test checks: `%LOCALAPPDATA%\AutoAtlas` does not exist and was not created (during the test the child process's `LOCALAPPDATA` pointed to a temp dir); User PATH length/content identical to before; no `AutoAtlas Update*` tasks in `Get-ScheduledTask`; no `auu-*` leftovers in `%TEMP%`. The dev servers on 4317/4318 do not belong to the test installation and were not touched or terminated (update tests run only on temporary install copies).

> Test-scope note: the **133 checks above are for `scripts/test-update.ps1` (the updater itself)**; they did not change because of the installer `-AutoUpdate` integration. The installer `-AutoUpdate` integration path is covered by install-ux's `scripts/test-install.ps1` (installer tests **152→218 checks**, including no-flag not touching update files, `-Lite -AutoUpdate`, full + `-AutoUpdate`, failure only a warning and still exit 0, temporary task cleanup, etc.); this document sync did not modify code/tests and did not rerun that installer suite; after the sync, rerunning `scripts/test-update.ps1` (with the current installer that has `-AutoUpdate` wired in) is still **133/133**, EXIT 0, about 26.1 s. Every installer call from `test-update.ps1` omits `-AutoUpdate` (off by default), so no installer-side registration is triggered.

### Coverage (133 assertions, all passed)

- **Real baseline install**: install lite (`-Lite`, no `studio`) and full (with `studio`) in a temp dir with the current `install.ps1 -FromDirectory <real v0.3.0 release> -NoPath`, checking `install.json` version/`installMode`. **Old-install compatibility**: after copying the install, delete `installMode` from the `install.json` copy → infer `lite` without studio exe, infer `full` with studio exe (action without `-Lite`); the legacy lite install also actually ran through to 9.9.9 and stayed lite.
- **up-to-date no-op**: feed version = installed 0.3.0 → `-Quiet` exits 0 with no output; `install.json`, `bin\atlas.exe` hashes unchanged; no `update-state.json`; the per-file snapshot of the install dir gains only `update.log`; the log has a UTC timestamp and `result=up-to-date`.
- **`-CheckOnly` with an update writes nothing**: prints current/latest/updateAvailable/tag/channel/mode/notes/action; action includes `install.ps1 -Tag … -InstallDir … -NoPath -Lite -FromDirectory …`; the install dir (including an existing `update.log`) is byte-for-byte snapshot-identical; no state file.
- **Real update success (lite)**: feed 9.9.9 + synthetic dist (CLI/Studio zips containing a stub `atlas.exe` compiled by csc that only prints `AutoAtlas 9.9.9`, so the real installer's `--version` check passes) → the real `install.ps1` verification/extraction/swap/verification succeeds; `install.json` version/tag/mode/component sha updated; no `studio`; `bin\atlas.exe --version` prints `AutoAtlas 9.9.9`; all `update-state.json` fields (real UTC times, from/to, tag, result=updated, installerExit=0, installMode, source); log recorded; no staging/backup/tmp leftovers.
- **Running again after an update**: same feed, `-Quiet` exits 0 with no output, install and `update-state.json` hashes unchanged (state not rewritten), log `result=up-to-date`.
- **Numeric versions**: 9.9.9 installed, feed 9.10.0 → `updateAvailable: true` (proves it is not string comparison); feed 9.9.8 → false/action none, a real run notes no downgrade and the install/state are unchanged.
- **Bad feed fails closed**: malformed JSON, short version `9.9`, prerelease `9.9.10-beta.1`, missing `cli` artifact, artifact filename not matching the version, missing feed file → all exit 1 with distinguishable errors; `install.json`/`atlas.exe`/`update-state.json` hashes unchanged, log `result=failed stage=feed`; CheckOnly + bad feed also writes nothing. `http://` `-FeedUrl` → exit 2, zero writes. Missing `install.json` → exit 2, the empty dir stays empty; a nonexistent InstallDir is not created (exit 2).
- **Tampering rejected**: 9.9.9 installed, feed 10.0.0 + a CLI zip with 1 byte tampered (sums unchanged) → update exits 1, output includes the installer's `SHA256 mismatch` and `installer failed with exit code`; `install.json`, `atlas.exe`, `update-state.json` are byte-identical to before; the old `atlas.exe` still runs and prints 9.9.9; log `result=failed stage=installer`, `installerExit=1`; no staging/backup/tmp leftovers. Also setting `SHA256SUMS.txt` to all zeros → quiet update exits 1, stderr still gives `SHA256 mismatch`, install and state unchanged.
- **full path**: full CheckOnly shows `mode full` and action without `-Lite`; a quiet update without `-NoPath` still succeeds (the updater forces `-NoPath` to the installer; global PATH unchanged); after update `install.json` is 9.9.9/full, CLI and Studio component shas equal the synthetic feed; `studio\autoatlas-desktop.exe` exists; state `updated/full`; second run up-to-date.
- **Scheduled task (real `schtasks`)**: register with a unique temp task name `AutoAtlas Update Test <guid8>`, `-TaskTime 09:37`, `-Quiet` → exit 0; `schtasks /Query /XML` parses; Command=`powershell.exe`; Arguments include `-NoProfile -ExecutionPolicy Bypass -File "<InstallDir>\update.ps1" -InstallDir "<InstallDir>" -Quiet -NoPath`; `StartBoundary` has `T09:37:00`, `DaysInterval=1`; `LogonType=InteractiveToken`. `<InstallDir>\update.ps1` hash equals the source script; `update-state.autoupdate` records `registered=true/taskName/taskTime/schedule`; previous update fields (`lastUpdatedAt`, `toVersion`, `result=updated`) unchanged; `install.json` and both exe hashes unchanged (registration does not trigger an update); last log line `result=registered` not `updated`. Then simulated "a scheduled task run while the registration exists": a full install updates from 9.9.9 to 10.0.0 using feed 10.0.0 + a valid dist, exit 0; `update-state.json` becomes `result=updated / fromVersion=9.9.9 / toVersion=10.0.0`, while `autoupdate.registered=true / taskName / taskTime=09:37` is preserved and the task can still be found by `/Query` (verifies the auto-update registration is not lost after an update).
- **Task cleanup**: `-UnregisterAutoUpdate` exits 0, `was removed`, and the following `/Query` finds nothing; state `registered=false` with `unregisteredAt`, old update fields kept; unregister again → exit 0, `not registered` (idempotent); log `result=unregistered`. Invalid `-TaskTime 25:99` → exit 2, no task created. The test's `finally` also does a fallback delete; at the end `/Query` failing means no leftover, and `Get-ScheduledTask` re-check shows 0 `AutoAtlas Update*`.
- **Global invariants**: User PATH identical to before the test; the real `%LOCALAPPDATA%\AutoAtlas` absent before and still absent after; no leftover test scheduled tasks.

> Stub note: the tests do not simply rename the real 0.3.0 zip to 9.9.9 (the real `atlas.exe --version` prints 0.3.0 and the installer's version check would correctly reject it). `test-update.ps1` compiles a tiny stub exe with the system `csc.exe` in a temp directory that only prints `AutoAtlas <version>`, puts it into a temp zip, then lets the **unmodified real `install.ps1`** verify/extract/run it; the real 0.3.0 baseline uses the real CLI/Studio zips from `AutoAtlas-releases`. Both stubs and synthetic dist exist only in test temp directories and are deleted at the end; they do not enter the product, repository, or real installation.

### Untested / not covered (do not treat as done)

- **PowerShell 7 not tested**: only `powershell.exe` 5.1 was found on this machine; the scripts avoid PS7-only dependencies and use dual-version-compatible forms (e.g. `Start-Process` with a raw argument string for `/TR` to avoid the native-argument quoting differences between 5.1 and 7), but there is no PS7 run evidence.
- **Default online path not tested**: the automated tests are fully offline. At writing time an HTTPS probe to `raw.githubusercontent.com` failed in this build environment ("The underlying connection was closed: An unexpected error occurred on a send"), so we cannot claim the default feed download, default installer download, or online GitHub Releases install were verified; the `Invoke-WebRequest` branches are covered only via local feed/local installer. On a machine with internet access, run `-CheckOnly` first to validate network/proxy before enabling the automatic task.
- **The scheduled task firing at the scheduled time was not waited for/verified**: only real registration, the task XML (command/arguments/daily time/logon type) and deletion were verified; it was not waited until 09:37 to see it run automatically (also avoiding triggering a real network update). The action is the ordinary `update.ps1 -Quiet -NoPath`, whose manual/quiet paths were tested.
- **Running exe locks / file in use**: not tested; relies on `install.ps1`'s existing rollback logic, see "Security model and boundaries".
- **Account shapes other than non-elevated**: this session confirmed non-administrator, but tests were not run on domain accounts other than a standard user, Task Scheduler restricted by policy, service accounts, non-English system locales, or Windows Server; `schtasks` output text parsing relies mainly on exit codes.
- **Installer's own rollback/cleanup boundaries**: the `update.ps1` tests covered that the install is unchanged on verification failure; `install.ps1`'s rollback was not re-tested for a failure in the middle of archive extraction or backup cleanup being locked (that belongs to `test-install.ps1`, and its baseline must not be changed by this task).
- Not tested: an overly long `InstallDir` near the `schtasks` command-length limit; paths with special shell characters (quotes cannot appear in Windows paths; `&`, parentheses, Chinese, etc. were not tested one by one); proxy/enterprise TLS interception, SmartScreen/antivirus interception, disk full, power loss.
- No concurrency-lock design/testing; multi-user updates to the same directory were not tested.
- **The installer `-AutoUpdate` integration path** is not among the 133 checks of `scripts/test-update.ps1`; that path is covered by install-ux's `scripts/test-install.ps1` (152→218 checks). This round only synced docs and did not rerun the installer test suite.

## Future directions

- **Signing and an independent update root**: sign the feed/manifest with an offline key (e.g. minisign/Ed25519), pin the public key into the script/installer or the Tauri updater; separate the signing root from GitHub release permissions; at least sign the manifest and the hash list too (to prevent same-origin tampering). The current same-origin SHA256 is only an integrity check, not a signature.
- **Anti-downgrade / anti-freeze**: monotonic version/rollback counter, minimum supported version, feed expiry notices, per-platform/architecture/channel tiered authorization.
- **Release engineering**: staged percentages/channels, a revertible previous-version backup and `update --rollback`, delta updates, resumable downloads, post-release online E2E (real newest-release download + verification), PS7 CI, a Windows multi-locale/account matrix.
- **Desktop experience**: Tauri updater/tray prompts/download progress/version and changelog UI; introducing a resident service/background agent would require separate permission, upgrade, and uninstall design.
- **Concurrency and locks**: update lock/restart manager (detect processes holding files, prompt to close and then update) to avoid conflicts with a running CLI/Studio; currently the user must close the app first.
- **Code signing / antivirus compatibility**: sign `atlas.exe` and the Studio installer/script distribution chain and verify SmartScreen.

## Installer `-AutoUpdate` implemented (explicit opt-in)

> Status: `scripts/install.ps1` has `-AutoUpdate` wired in (implemented by install-ux; installer tests 152→218 checks). This section describes the existing behavior, not a to-do change suggestion. This round only synced outdated wording in `docs/UPDATES.md`; it did not modify code, tests, or `docs/en` (other than this translation).

```powershell
# Install (default full; or -Lite for CLI only) and register daily auto-update after a successful install
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\install.ps1 -Lite -AutoUpdate
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\install.ps1 -AutoUpdate -TaskName "AutoAtlas Auto Update" -TaskTime 09:00 -NoPath

# Unregister (default name/dir; for custom ones pass the same -TaskName/-InstallDir)
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\AutoAtlas\update.ps1" -UnregisterAutoUpdate
```

| Behavior | Notes |
| --- | --- |
| Off by default | Only an explicit `-AutoUpdate` registers; `-TaskName`/`-TaskTime` take effect only with `-AutoUpdate` and are ignored otherwise. Default task name `AutoAtlas Auto Update`, default `09:00`. |
| Registers only after a successful install | After install verification passes, `install.json` has been written, and the summary has been printed, the installer runs `update.ps1 -RegisterAutoUpdate -InstallDir <InstallDir> -TaskName <TaskName> -TaskTime <TaskTime>` in a Windows PowerShell child process (current user, no administrator). It does not fetch the feed or update immediately. |
| `update.ps1` not found | Prefers the script in the same directory as `install.ps1`; if absent, downloads `scripts/update.ps1` from the main-branch raw URL to a temp file, invokes it, and cleans the temp file up afterwards. |
| Failure is only a warning | On registration failure (invalid task name/time, schtasks permissions/environment, script download failure, etc.) it prints a warning and a manual retry command; **it does not roll back installed files and the installer exit code is still 0**. With `-SkipCli` or an `install.json` write failure, it likewise warns and skips registration. |
| No flag: does not touch update files | Does not look up, download, or execute an update script; does not create `update.ps1`, `update-state.json`, `update.log`; does not create or change a scheduled task (even if an update script exists in the same directory, it is not executed). |
| lite/full | `-Lite -AutoUpdate` is supported and keeps the lite layout (CLI only); default full + `-AutoUpdate` is supported too. |
| Subsequent updates | What is registered is the same current-user daily task: afterwards each scheduled run is `update.ps1 -Quiet -NoPath`, which calls `install.ps1` only when there is an update (the updater's call carries no `-AutoUpdate`, so it will not register again; the existing task is kept). |
| Integration tests | `scripts/test-install.ps1` (install-ux: **152→218 checks**) covers the installer paths above, no-flag not touching update files, unique temporary task-name cleanup, etc.; the **133 checks** of `scripts/test-update.ps1` cover only the updater itself. This doc sync did not modify code/tests and did not rerun the installer suite; after the sync, rerunning `test-update.ps1` is still 133/133. |

---

*The updater described by this document is `scripts/update.ps1`; the offline end-to-end test is `scripts/test-update.ps1`. The scripts passed 133/133 on Windows PowerShell 5.1.26100.10248 in a non-elevated session; the installer `-AutoUpdate` integration path is covered by `scripts/test-install.ps1` (install-ux: 152→218 checks). For untested items see "Tests and evidence → Untested / not covered".*
