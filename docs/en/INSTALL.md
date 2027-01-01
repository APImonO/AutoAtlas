# Install AutoAtlas (Windows x64 preview)

[中文](../INSTALL.md) | **English**

> Applies to: **v0.3.0-preview** (281 tests; final round 2027-01-01). **Recommended: the Lite install `-Lite`**: about 3.5 MB, CLI + built-in browser Studio, no desktop shell / WebView2 required.
> `atlas studio . --open` (automatically opens the default browser) has been added to the source and will take effect with the CLI build in the next refreshed release; for an older snapshot use `atlas studio .` and manually open the printed URL (see §2).
> Related: [README](../../README.en.md) · [USAGE.md](USAGE.md) (3-minute guide) · [RESULTS_SUMMARY.md](RESULTS_SUMMARY.md) · [Architecture diagram](../assets/autoatlas-architecture.svg) · [AutoAtlas-releases](https://github.com/APImonO/AutoAtlas-releases)

## 1. Supported scope and prerequisites

| Item | Details |
|---|---|
| Platform | Windows 10/11 **x64** (preview; no prebuilt packages for other platforms/architectures yet) |
| PowerShell | Windows PowerShell **5.1** or PowerShell **7**; the script uses only built-in cmdlets, no third-party modules |
| Permissions | A standard user is enough — **no administrator required** (default install path `%LOCALAPPDATA%\AutoAtlas`) |
| Network (one-click install) | Ability to reach GitHub (`github.com` / release asset downloads); for offline install use `-FromDirectory`, see §7 |
| External tools | The install script **does not depend on** `gh` / `git` / `curl.exe`; it uses only built-in capabilities such as `Invoke-WebRequest` / `Get-FileHash` / `Expand-Archive` |
| Install modes | **Lite (recommended, `-Lite`)**: downloads only the CLI zip, about 3.5 MB (includes the browser Studio's `ui\`); **Full (default, without `-Lite`)**: CLI + Studio desktop shell, about 19.4 MB |
| Studio | Lite: a modern browser + `atlas studio . --open`, **no WebView2 required**; the Full desktop shell needs Microsoft Edge **WebView2 Runtime** (usually present on Windows 11; on Windows 10 it can be installed from Microsoft) |
| Status | **preview, not code-signed**; **auto-update is off by default** (optional `-AutoUpdate` registers a daily task, see §2.6); no MSI/NSIS installer |

> The install script only does "extract after the same release's `SHA256SUMS.txt` verification passes". A SHA-256 checksum is not code signing and does not constitute a security audit.

## 2. Recommended: Lite install `-Lite` (about 3.5 MB, browser Studio; no WebView2)

Download the script to a file before running it — **do not pipe the remote script directly into `iex`**:

```powershell
Invoke-WebRequest -Uri "https://raw.githubusercontent.com/APImonO/AutoAtlas/main/scripts/install.ps1" -OutFile "$env:TEMP\install-autoatlas.ps1"
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -Lite
```

What `-Lite` does:

1. From GitHub Release `v0.3.0-preview`, **only downloads** `SHA256SUMS.txt` and the **CLI zip** (currently `AutoAtlas-CLI-v0.3.0-windows-x64.zip`, 3,502,342 B ≈ 3.50 MB; contains `atlas.exe`, LICENSE, README, and the `ui\` web assets, 4 files).
2. Verifies the CLI zip's SHA-256 against `SHA256SUMS.txt`; extracts only if it matches. **It does not select / download / extract the Studio zip** (even if that zip exists in the same release or the `-FromDirectory` directory) and does not require its checksum entry.
3. Extracts into staging → swaps in `%LOCALAPPDATA%\AutoAtlas\bin\` → runs `atlas.exe --version` and requires it to include `0.3.0`; automatically rolls back on failure.
4. Appends `...\bin` to the **User PATH** (no duplicate if already present; never changes the system PATH; `-NoPath` leaves PATH completely untouched).
5. Writes `install.json`: `installMode: "lite"`, `components` contains only `cli` (including the `ui/...` file list) — **no** `studio` component / `studio\` directory / desktop exe / WebView2Loader.dll.
6. If `-InstallDir` previously held a full install: after the new CLI verifies, the old `studio\` is removed so the directory converges to the Lite layout (if an old desktop program holds the files, a warning is printed; close it and delete the folder manually).

After installation, open a **new terminal** (so the User PATH takes effect):

```powershell
atlas --version        # atlas 0.3.0
atlas audit .          # run in the repo you want to check; exit 0 pass / 1 blocking / 2 error
atlas studio . --open  # start browser Studio and open the default browser at http://127.0.0.1:4317/
```

- **`--open`**: on Windows it opens the system default browser (internally `cmd /C start "" <url>`); if auto-open fails it prints `warning: could not open the default browser ...; open <url> manually` — open the URL printed in the terminal manually. **`--open` is a flag added in this source refresh and requires the next release's CLI build; if the currently published older snapshot lacks it, use `atlas studio .` and open the printed URL manually.** macOS uses `open`, Linux uses `xdg-open` (implemented per platform in code, not tested in this preview).
- `--port` changes the port: `atlas studio . --open --port 4320`; without `--open` it only starts the server and prints `Atlas Studio — http://127.0.0.1:<port>/`.
- With a Lite install, `atlas studio .` uses the web assets bundled in `bin\ui\`; **no source repository, desktop shell, or WebView2 is needed**.
- `-Lite` together with `-SkipStudio` is allowed (same result: CLI only); `-Lite` together with `-SkipCli` → usage error exit 2.
- On PowerShell 7 replace `powershell` with `pwsh`. It is recommended to run `Get-Content "$env:TEMP\install-autoatlas.ps1"` once before executing; the script is [scripts/install.ps1](../../scripts/install.ps1) in the repository.
- The raw URL is already live from `main`: the downloaded script matched `scripts/install.ps1` byte-for-byte in testing; if `Invoke-WebRequest` fails temporarily due to network issues, retry, or follow §6 (manual zip) or clone the repository and run `scripts\install.ps1` directly.

### 2.1 Lite vs Full comparison

| | **Lite (recommended, `-Lite`)** | **Full (default, without `-Lite`)** |
|---|---|---|
| Download size | about **3.5 MB**: CLI zip only (currently 3,502,342 B) | about **19.4 MB**: CLI zip 3.50 MB + Studio zip 15.9 MB (currently 15,940,115 B) |
| Installed content | `bin\atlas.exe`, `bin\ui\`, LICENSE/README, `install.json` (`installMode:"lite"`) | the CLI above + `studio\autoatlas-desktop.exe`, `WebView2Loader.dll`, `studio\ui\` (`installMode:"full"`) |
| Studio | **Browser edition**: `atlas studio . --open` (modern browser; `--port` changes the port; same C panel / human review / evidence chain / auto draft section) | Browser edition **or** **native desktop window** (`autoatlas-desktop.exe <project>`; offline, no address bar) |
| Extra dependencies | None (no WebView2 / desktop shell) | Microsoft Edge WebView2 Runtime |
| Best for | Most users who only want `audit` / `evidence` / `badge` / browser Studio | A full install with an independent desktop window |

> Lite already includes the full feature set of the browser Studio (bundled `ui\` plus the CLI's `--open`); what Full adds is the **optional desktop shell** and `studio\` components.

### 2.2 Full install (default Full, without `-Lite`)

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1"
```

- Downloads `SHA256SUMS.txt` + **two zips**: `AutoAtlas-CLI-v0.3.0-windows-x64.zip` and `AutoAtlas-Studio-v0.3.0-windows-x64.zip` (about 19.4 MB); both must each have a checksum entry and all must pass before extraction.
- Extract into staging → swap in `bin\` and `studio\` as a whole → verify `atlas.exe --version` (rollback on failure) → add to User PATH → write `install.json` (`installMode: "full"`, `components.cli` + `components.studio`).
- After completion:

  ```powershell
  atlas --version
  atlas audit .
  atlas studio .          # browser edition: open http://127.0.0.1:4317/
  # or the desktop shell (needs WebView2 Runtime; pass the project path):
  & "$env:LOCALAPPDATA\AutoAtlas\studio\autoatlas-desktop.exe" D:\path\to\your\project
  ```

- Want to add the desktop shell after installing Lite: rerun without `-Lite` (it downloads the Studio zip and restores `studio\` / `installMode:"full"`).

### 2.3 Parameters

| Parameter | Default | Description |
|---|---|---|
| `-Lite` | off | **Lite install (recommended)**: download/install only the CLI zip (`atlas.exe` + bundled `ui\`); do not download/extract/create Studio desktop components; no WebView2 needed; `installMode:"lite"`; an existing full install's old `studio\` is removed after the new CLI verifies. Cannot be combined with `-SkipCli` (exit 2). |
| `-Tag <tag>` | `v0.3.0-preview` | GitHub Release tag to install. Asset names are fixed: `AutoAtlas-CLI-v0.3.0-windows-x64.zip` / `AutoAtlas-Studio-v0.3.0-windows-x64.zip` (the version in the file name need not equal the tag). Only `[A-Za-z0-9._-]` allowed. |
| `-InstallDir <dir>` | `%LOCALAPPDATA%\AutoAtlas` | Install root. Only replaces `bin\` under it (and `studio\` for full); other files in that directory are untouched. |
| `-NoPath` | off | **Never reads or writes** the User PATH; printed commands use full paths instead. |
| `-FromDirectory <dir>` | none | Offline/local install: read zips and `SHA256SUMS.txt` from that directory, **no network**; SHA-256 still enforced. With `-Lite`, only the CLI zip and CLI checksum entry are needed. |
| `-SkipStudio` | off | Install CLI only (do not create / modify `studio\`). Equivalent to skipping the Studio component; unlike `-Lite`, it does not remove an existing old `studio\`, and `installMode` is still recorded as `full`. |
| `-SkipCli` | off | Install Studio only (do not create / modify `bin\`, do not change PATH, do not run the `--version` check). Cannot be combined with `-Lite` or `-SkipStudio`. |
| `-AutoUpdate` | off | **Explicitly enable auto-update** (off by default): after installation succeeds and `install.json` is written, runs `update.ps1 -RegisterAutoUpdate` to register the current user's daily scheduled task (default 09:00, task name `AutoAtlas Auto Update`); it does not fetch the feed or update immediately. **Registration failure only warns (install still succeeds, exit 0, no rollback)**; skipped with a warning when `-SkipCli`. Without this option it does not look up/download/execute `update.ps1` and creates no task. See §2.6. |
| `-TaskName <name>` | `AutoAtlas Auto Update` | Only used with `-AutoUpdate`: scheduled task name (passed through to `update.ps1`; must not contain quotes, `< > ? *`, or control characters; at most 200 characters). Ignored without `-AutoUpdate`. |
| `-TaskTime <HH:mm>` | `09:00` | Only used with `-AutoUpdate`: daily local time (24-hour clock, e.g. `9:05` is normalized to `09:05`; passed through to `update.ps1`). Invalid values make registration fail (warning only; install still exits 0). Ignored without `-AutoUpdate`. |

`-SkipCli -SkipStudio` or `-Lite -SkipCli` → usage error exit 2. Use `-?` or `Get-Help .\scripts\install.ps1 -Detailed` for built-in help (the file-header comments are the full `.DESCRIPTION` / `.PARAMETER` / `.EXAMPLE`).

### 2.4 Examples

```powershell
# Recommended: Lite install (about 3.5 MB; CLI + browser Studio only)
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -Lite

# Lite install + optional registration of daily auto-update (off by default; no registration without -AutoUpdate)
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -Lite -AutoUpdate

# Custom auto-update task name/time (only effective with -AutoUpdate; default "AutoAtlas Auto Update" / 09:00)
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -Lite -AutoUpdate -TaskName "AutoAtlas Auto Update" -TaskTime 09:00

# Full install (default; CLI + desktop shell, about 19.4 MB)
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1"

# Lite + custom directory + do not touch PATH
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -Lite -InstallDir "D:\Tools\AutoAtlas" -NoPath

# Specify a tag
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -Lite -Tag v0.3.0-preview

# Offline: install from a locally downloaded directory (Lite needs only the CLI zip + its SHA entry)
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -Lite -FromDirectory .\release-assets

# Desktop shell only / CLI only (advanced component filters)
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -SkipCli
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -SkipStudio
```

### 2.5 Exit codes

| Code | Meaning |
|---|---|
| `0` | Install succeeded and passed `atlas.exe --version` verification (not run with `-SkipCli`) |
| `1` | Download / verification / extraction / layout / install / verification failed (an existing install was rolled back, or was never touched) |
| `2` | Parameter or usage error (returned before any network access or file write), e.g. `-Lite -SkipCli` |

On failure the script prints `Install failed: ...` and exits non-zero. Normal output (`==> ...` steps, `OK  <zip>  (<bytes> bytes)`, `atlas 0.3.0`, `Studio : not installed (lite: ...)`, `Mode : lite|full`) goes straight to the console; parameter usage errors are shown in red.

### 2.6 Optional: auto-update (`-AutoUpdate`; off by default)

Auto-update is **not enabled by default**. Without `-AutoUpdate`, the installer does not look up, download, or execute `update.ps1`, creates no scheduled task, and writes no `update-state.json` / `update.log` (behavior is exactly as before). With explicit `-AutoUpdate`:

```powershell
# Recommended: Lite install + register daily auto-update
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -Lite -AutoUpdate

# Custom task name/time (only effective with -AutoUpdate)
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -Lite -AutoUpdate -TaskName "AutoAtlas Auto Update" -TaskTime 09:00
```

Flow (only **after installation succeeded + `install.json` written + summary printed**, before `exit 0`):

1. Obtain `update.ps1`: prefer an `update.ps1` in the same directory as `install.ps1`; if absent, download it from `https://raw.githubusercontent.com/APImonO/AutoAtlas/main/scripts/update.ps1` to a temp file (deleted after use).
2. Run a child process: `powershell.exe -NoProfile -ExecutionPolicy Bypass -File <update.ps1> -RegisterAutoUpdate -InstallDir <InstallDir> -TaskName <TaskName> -TaskTime <TaskTime>` (`update.ps1` creates and re-checks the task itself and writes state; on failure it cleans up the task it just created and exits 1/2).
3. On success: `update.ps1` is copied to `<InstallDir>\update.ps1`, `<InstallDir>\update-state.json` is written (`autoupdate.registered=true`, `taskName`, `taskTime`, `schedule=DAILY`, `script`, `action`, `registeredAt`) along with `update.log`, and the current user's daily scheduled task is created; the installer prints the task name, time, script, cancel command, and [docs/UPDATES.md](UPDATES.md) ([English](UPDATES.md)).
4. **Failure only warns**: `warning: installation succeeded, but auto-update was NOT registered: ...` + a manual retry command (`update.ps1 -RegisterAutoUpdate ...`); **it does not roll back installed files or change exit 0** — auto-update is an enhancement, not a requirement for installation. Failed/rolled-back installs do not register (exit 1).
5. With `-SkipCli` (no CLI to update) it is skipped with a warning; if writing `install.json` fails it is also skipped.

The registered daily task (actual `update.ps1` behavior):

- Name defaults to `AutoAtlas Auto Update` (change with `-TaskName`), time defaults to **09:00 local time** (change with `-TaskTime HH:mm`); runs once a day, **as the current user, with normal privileges, only while that user is signed in** (InteractiveToken); no password stored, no administrator needed.
- Action: `powershell.exe -NoProfile -ExecutionPolicy Bypass -File "<InstallDir>\update.ps1" -InstallDir "<InstallDir>" -Quiet -NoPath`. When triggered it only reads the release feed and **invokes `install.ps1` to update only when a higher version exists**; it keeps Lite / Full per `install.json.installMode`; it does not change PATH during updates.
- Registration **does not fetch the feed or update immediately**; see `<InstallDir>\update-state.json` and `update.log` for results/state.
- Cancel (deletes the task; keeps installed files and `update.ps1`):

  ```powershell
  powershell -NoProfile -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\AutoAtlas\update.ps1" -UnregisterAutoUpdate
  # with a custom task name: also add -TaskName "<name>" -InstallDir "<InstallDir>"
  ```

  Success deletes the task and sets `update-state.json.autoupdate.registered` to `false`; a task that does not exist also counts as success (idempotent). Manually running `schtasks /Delete` also works, but then `autoupdate.registered` will not be updated.
- Manual check / manual update (does not affect the registered task):
  ```powershell
  powershell -NoProfile -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\AutoAtlas\update.ps1" -CheckOnly   # read-only, writes no files
  powershell -NoProfile -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\AutoAtlas\update.ps1"              # updates only when a newer version exists
  ```
- Limitations (authoritative/complete: [docs/UPDATES.md](UPDATES.md) · [English](UPDATES.md)): runs only while signed in; missed times are not guaranteed to catch up; no tray/notifications/progress UI/background service; the updater depends on the same-origin GitHub feed + SHA-256 (**not a signature**; see its security model); updates may fail if files are in use (close Studio/desktop and retry); `schtasks /TR` has a command-line length limit, so **an excessively long `-InstallDir` may make registration fail** (the installer only warns; use a shorter path or register manually); on this machine only registration/unregistration were tested locally on Windows PowerShell 5.1; the fallback branch "`update.ps1` not next to the installer → download from main" is untested; the scheduled trigger firing on time was not verified (only real registration, task XML, and deletion were verified).

## 3. Layout after installation

**Lite (recommended, `-Lite`)** — only `bin\` and `install.json`:

```
%LOCALAPPDATA%\AutoAtlas\
├─ bin\
│  ├─ atlas.exe            # AutoAtlas CLI (includes the browser Studio entry point `atlas studio . --open`)
│  ├─ LICENSE.txt
│  ├─ README.txt
│  └─ ui\                  # Studio web static assets shipped with the CLI zip (index.html / style.css / app.js / demo-state.js)
└─ install.json            # installMode: "lite"; components has only cli (UTF-8, no BOM)
```

**Full (default, without `-Lite`)** — plus a `studio\`:

```
%LOCALAPPDATA%\AutoAtlas\
├─ bin\ ...                # same as above
├─ studio\
│  ├─ autoatlas-desktop.exe
│  ├─ WebView2Loader.dll
│  ├─ LICENSE.txt
│  ├─ README.txt
│  └─ ui\                  # the same static assets shipped with the Studio zip
└─ install.json            # installMode: "full"; components has cli and studio
```

- `bin\` is the complete contents of the CLI zip; `studio\` is the complete contents of the Studio zip (full only). Both zips put program files at the zip root (with a `ui\` subdirectory), so `ui\` ends up at `bin\ui\` (CLI package) and `studio\ui\` (Studio package).
- **Lite does not create `studio\`**, and has no `autoatlas-desktop.exe` / `WebView2Loader.dll`; it does not depend on WebView2. `-Lite` selects only the CLI zip; even if the Studio zip and its checksum entry exist, they are not downloaded/extracted/mentioned.
- Search order for web assets used by `atlas studio .` and the desktop shell: `$env:AUTOATLAS_STUDIO_DIR` → `<project>\studio` → the executable's own directory `ui\` / `studio\` → parent directory `ui\` / `studio\ui` (then source paths and cwd fallbacks). So Lite uses `bin\ui\` and Full uses `studio\ui\` (or the CLI's `bin\ui\`); once installed, **no source repository is needed** to run offline.
- If a Lite directory used to be Full: after reinstalling with `-Lite`, the old `studio\` is removed and only `bin\` + `install.json` remain; `-SkipStudio` (without `-Lite`) does not modify an existing `studio\`.
- **Only after `-AutoUpdate` registration succeeds** do these additionally appear: `<InstallDir>\update.ps1` (the copied updater), `update-state.json` (`autoupdate` state), `update.log`. When not enabled by default (or registration failed) these files do not exist; they are uninstalled with the install directory; to stop only the daily task see §2.6 / §9.

`install.json` fields (real values, nothing fabricated):

| Field | Example | Meaning |
|---|---|---|
| `schemaVersion` | `1` | Metadata format version |
| `product` / `version` / `tag` / `channel` | `AutoAtlas` / `0.3.0` / `v0.3.0-preview` / `preview` | Product, version in the zip name, requested tag, channel |
| `installMode` | `lite` or `full` | Requested install mode: `-Lite` → `lite`; otherwise `full` (`-SkipCli` / `-SkipStudio` are advanced component filters and do not change this value; what was actually installed is determined by `components`) |
| `installedAt` | `2027-01-01T17:43:58Z` | UTC time this install completed |
| `installDir` | `C:\...\AutoAtlas` | Install root (absolute path) |
| `source` | `github-release` or `directory` | Online download / `-FromDirectory` |
| `path.state` | `added` / `already-present` / `skipped` / `error` | What this run did to the User PATH |
| `path.binDir` | `C:\...\AutoAtlas\bin` | Directory added to PATH (`null` for `-SkipCli`) |
| `versionOutput` | `atlas 0.3.0` | Actual output of `atlas.exe --version` (`null` for `-SkipCli`) |
| `components.cli` | `{asset, sha256, bytes, files[]}` | CLI zip file name, checksum, byte count, installed files (including `ui/...`). Lite has only this entry |
| `components.studio` | same as above | **Full only**; absent (`null`) under Lite |

## 4. PATH strategy

- By default only the **User** PATH is changed: it reads `[Environment]::GetEnvironmentVariable('Path','User')`; if `$InstallDir\bin` is not already present (case-insensitive comparison after ignoring a trailing `\`, quotes, and expanding `%VARS%`), it appends it to the end and writes it back with `[Environment]::SetEnvironmentVariable('Path', ..., 'User')`. If present, nothing is rewritten.
- The system (Machine) PATH is never modified; no administrator is needed. Both Lite and Full add `bin` to the User PATH (unless `-NoPath`).
- **`-NoPath` never reads or writes the User PATH**; `-SkipCli` also skips PATH handling.
- Already-open terminals/processes do not refresh PATH automatically: open a **new terminal**, or temporarily set `$env:Path = "$env:LOCALAPPDATA\AutoAtlas\bin;$env:Path"` in the current session.
- If writing PATH fails (for example due to policy), the script prints a warning and the install still completes (exit 0); follow the hint to add `bin` to the User PATH manually, or use full paths.
- If `-InstallDir` contains characters that cannot go into PATH such as `;` or `"` and `-NoPath` is not set, the script refuses with exit 2 — choose another directory or add `-NoPath`.

## 5. Post-install self-check

```powershell
atlas --version                                          # atlas 0.3.0
& "$env:LOCALAPPDATA\AutoAtlas\bin\atlas.exe" audit .    # a form that does not rely on PATH
Get-Content "$env:LOCALAPPDATA\AutoAtlas\install.json" -Raw | ConvertFrom-Json | Select-Object installMode
Get-ChildItem "$env:LOCALAPPDATA\AutoAtlas\bin\ui" -Name  # index.html / style.css / app.js / demo-state.js
atlas studio . --open                                    # new CLI build: starts the server and opens the default browser; prints the URL on failure
# only if you installed with -AutoUpdate:
schtasks /Query /TN "AutoAtlas Auto Update" /FO LIST /V  # should show the current user's daily task
Get-Content "$env:LOCALAPPDATA\AutoAtlas\update-state.json" -Raw | ConvertFrom-Json   # autoupdate.registered / taskName / taskTime
```

- `atlas.exe --version` should print `atlas 0.3.0`, exit 0.
- `install.json.installMode` is `lite` or `full`; `components.*.sha256` should match the release's `SHA256SUMS.txt` / `manifest.json`; `versionOutput` is the actual output.
- Lite: only `bin\ui\index.html` (no `studio\`, no `studio\ui`); Full: both `bin\ui\index.html` and `studio\ui\index.html` exist.
- If `atlas studio . --open` reports `unexpected argument '--open'`: your CLI is an old snapshot from before the refresh; use `atlas studio .` and open the URL it prints manually, or reinstall the latest release.
- Without `-AutoUpdate`, `update.ps1` / `update-state.json` / `update.log` should not appear, and there should be no new task named `AutoAtlas Auto Update` (unless you registered it manually earlier).

## 6. Manual zip install (without the script)

1. From [Releases](https://github.com/APImonO/AutoAtlas-releases/releases/tag/v0.3.0-preview), download `SHA256SUMS.txt` and the zip(s) into the same directory:
   - **Lite (recommended)**: only `AutoAtlas-CLI-v0.3.0-windows-x64.zip` (about 3.50 MB).
   - Full: additionally `AutoAtlas-Studio-v0.3.0-windows-x64.zip` (about 15.9 MB).
   If the GitHub assets lag behind, use `releases/v0.3.0/SHA256SUMS.txt` in the distribution repository as the reference.
2. Verify (compare with the corresponding line in `SHA256SUMS.txt`; hex is case-insensitive):
   ```powershell
   cd $env:USERPROFILE\Downloads
   Get-Content .\SHA256SUMS.txt
   Get-FileHash .\AutoAtlas-CLI-v0.3.0-windows-x64.zip -Algorithm SHA256
   # for Full also verify: Get-FileHash .\AutoAtlas-Studio-v0.3.0-windows-x64.zip -Algorithm SHA256
   # alternative: certutil -hashfile .\AutoAtlas-CLI-v0.3.0-windows-x64.zip SHA256
   ```
   **If it does not match, do not extract.**
3. Extract into the recommended layout (zip root holds the program files, plus a `ui\` subdirectory):
   ```powershell
   $dest = "$env:LOCALAPPDATA\AutoAtlas"
   Expand-Archive .\AutoAtlas-CLI-v0.3.0-windows-x64.zip -DestinationPath "$dest\bin" -Force
   # only for a Full install, also:
   # Expand-Archive .\AutoAtlas-Studio-v0.3.0-windows-x64.zip -DestinationPath "$dest\studio" -Force
   & "$dest\bin\atlas.exe" --version
   ```
   Manual extraction does not create `install.json` (the script writes it). For a manual Lite install, **do not** extract the Studio zip, and WebView2 is not needed.
4. Add to PATH (choose one): System Properties → Environment Variables → User variable `Path`, add `%LOCALAPPDATA%\AutoAtlas\bin`, then open a new terminal; or leave PATH unchanged and use the full path each time: `& "$env:LOCALAPPDATA\AutoAtlas\bin\atlas.exe" audit .`.
5. If you want the script's verification/rollback/`install.json` while staying fully offline: see §7 `-FromDirectory` (`-Lite` only needs the CLI zip).

## 7. Offline install and verification details

- `-FromDirectory <dir>` requires `SHA256SUMS.txt` and the needed zip(s) in that directory; the script **copies the files to a temp directory before verifying/extracting**; it never accesses the network.
  - `-Lite`: only `AutoAtlas-CLI-...zip` and its checksum entry are needed (Studio zip / Studio checksum entry may be absent).
  - Default Full: both the CLI zip and Studio zip entries are required.
- `SHA256SUMS.txt` format: each line `<64-hex SHA-256><whitespace><filename>` (optional `*` prefix, compatible with `sha256sum` output); file names may only be plain names (no `/`, `\`, `..`).
- The script selects from `SHA256SUMS.txt` by name pattern (each selected kind must have **exactly one** entry):
  - CLI: `AutoAtlas-CLI-v<major>.<minor>.<patch>-windows-x64.zip`
  - Studio: `AutoAtlas-Studio-v<major>.<minor>.<patch>-windows-x64.zip` (**Full only**)
  Missing → failure; more than one entry / conflicting checksums for the same name / malformed line → failure. Lite does not require a Studio entry.
- Extraction only starts after all zips to be installed in this run pass verification; before extracting, zips containing `..` or absolute-path entries are also rejected. Any mismatch → exit 1, **the install directory is not created or modified**.
- Checksums come from the same release's `SHA256SUMS.txt`: they detect download corruption/replacement, but are not a signature and cannot defend against the release account itself being compromised; preview exes are unsigned and SmartScreen may warn.
- Layout (self-test script; currently `ALL PASS: 218 checks passed`):
  ```powershell
  powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\test-install.ps1 -FromDirectory D:\Project\repository\AutoAtlas-releases\releases\v0.3.0
  ```
  That script uses **`-FromDirectory` + `-NoPath` everywhere**, never touches the network, and never changes the User PATH (it only compares the User PATH value before and after). Coverage: fresh Full install, every file in the zip (including `ui\` static assets) preserved, `bin\ui` / `studio\ui` layout, `install.json` (`installMode`), idempotent reinstall, tampered zip, tampered/missing checksum, missing zip, `-SkipCli` / `-SkipStudio`, usage error exit 2, post-install verification failure rollback, and the installed `bin\atlas.exe studio` can start and serve its bundled UI (`/api/health` → `ok:true`, `assets:` points to `<InstallDir>\bin\ui`); **Lite**: installs even from a CLI-only source directory (no Studio zip/checksum entry needed), does not select or even mention the Studio zip when the full source directory contains it, `-Lite -SkipCli` → exit 2, install directory contains only `bin\` + `install.json` (no `studio\`, no desktop exe / WebView2Loader.dll), `installMode:"lite"` with no `components.studio`, serving from `bin\ui` (`/api/health` 200, `/app.js` bytes equal `bin\ui\app.js`, `assets:` → `<InstallDir>\bin\ui`), Lite idempotent reinstall and tamper rejection, Full→Lite switch removing the old `studio\`; **`-AutoUpdate` (off by default)**: without the flag, a decoy `update.ps1` in the same directory is **not executed**, the install directory has no `update.ps1`/`update-state.json`/`update.log`, and the default task name does not exist; `-Lite -AutoUpdate -TaskName <unique test name> -TaskTime 09:07` really registers the current user's daily task (`schtasks /Query` exists + `/XML` contains `<DaysInterval>1</DaysInterval>`, `T09:07:00`, `<Command>powershell.exe</Command>`, `-Quiet -NoPath`, `InteractiveToken`), `update.ps1` is copied to `<InstallDir>` and is byte-identical to `scripts/update.ps1`, `update-state.json.autoupdate` records `registered=true/taskName/taskTime/DAILY/script/action`, the installer prints the task name + `-UnregisterAutoUpdate` + `docs/UPDATES.md`; after `update.ps1 -UnregisterAutoUpdate` the task disappears, `registered=false`, installed files remain; with an invalid `-TaskTime` / invalid `-TaskName`, installation still **exits 0**, the warning contains "installation succeeded, but auto-update was NOT registered" + a manual retry command, installed files are complete, and there is no task/state; a failed install (tampered zip) → exit 1 and no registration; Full + `-AutoUpdate` also succeeds (`installMode=full`, `21:43` in the XML, cleaned up after cancel); plus User PATH unchanged and no staging/backup leftovers. The expected last line is `ALL PASS: 218 checks passed` (measured on Windows PowerShell 5.1 + the 281-test zip, about 34s).
  Note: the tests do **not** assert `--open` (the final `f05b15c` preview build includes `--open`; it was verified online on Windows — the tests themselves do not assert it); the `-AutoUpdate` tests use a **short temporary directory + a unique temporary task name** (Task Scheduler's `/TR` has a length limit), each case cleans up in `finally` with `schtasks /Delete` as a fallback, and they **do not register the default task name** (the existence of `AutoAtlas Auto Update` before and after should remain unchanged).

## 8. Build from source

Prerequisites: Rust toolchain (`cargo`; the Windows GNU target also needs MinGW's dlltool/gcc, see README). From the repository root:

```powershell
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
cargo build --release                                    # → target\release\atlas.exe
cargo test                                               # current main: 281 tests (use the local actual run as the reference)
cargo build --release --manifest-path desktop/Cargo.toml # → desktop\target\release\autoatlas-desktop.exe (+ WebView2Loader.dll)
```

- When running from source, `atlas studio` uses the `studio\` assets in the repository; for running/developing from source see [README "Run from source / 5-minute quick start"](../../README.en.md), [desktop/README.md](../../desktop/README.md) (Chinese), [studio/README.md](../../studio/README.md) (Chinese).
- The `--open` source is in `src/main.rs` / `src/studio.rs` (Windows uses `cmd /C start "" <url>`; macOS `open`; Linux `xdg-open`), and is included in the final `f05b15c` preview build. Windows auto-open was verified (default-browser process count 15→17); macOS `open` / Linux `xdg-open` remain untested.
- Toolchain and build-time notes: [docs/DESKTOP_RELEASE.md](../DESKTOP_RELEASE.md) (Chinese).

## 9. Upgrade and uninstall

**Upgrade**: rerun the same install command (or change the tag with `-Tag`). The script verifies the new package → extracts to staging → swaps in the selected components as a whole → verifies `atlas --version`; the old directory is deleted after the new version verifies. Failure automatically rolls back the old directory. Close any running Atlas Studio / desktop app first; if old files are in use and cannot be deleted, the script keeps `.autoatlas-backup-*` and prints a warning — delete that directory manually after closing the app.
> Auto-update is **off by default**; when no task is registered, you upgrade only by rerunning the install script (the installer itself does not check versions or download automatically). Every successful install updates `install.json`.

**Auto-update (optional, off by default)**:
- Register at install time: `install.ps1 -AutoUpdate` (can configure `-TaskName` / `-TaskTime`; see §2.6). Once registered, every day at local `TaskTime` (default 09:00) it runs `update.ps1 -Quiet -NoPath`: reads the release feed, and only when a higher version exists invokes `install.ps1` to update according to `install.json.installMode` (Lite / Full), writing results to `update-state.json` / `update.log`; runs only while the user is signed in.
- Register after installation: `powershell -NoProfile -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\AutoAtlas\update.ps1" -RegisterAutoUpdate` (can add `-TaskName` / `-TaskTime`; you can also run the repository's `scripts\update.ps1`, or rerun `install.ps1 -AutoUpdate`). Manual check: `...\update.ps1 -CheckOnly` (read-only, writes no files); manual update: run `...\update.ps1` directly (updates only when a newer version exists).
- Cancel the daily task (does not uninstall the product or delete `update.ps1`):
  ```powershell
  powershell -NoProfile -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\AutoAtlas\update.ps1" -UnregisterAutoUpdate
  # with a custom task name: also add -TaskName "<name>" -InstallDir "<InstallDir>"
  ```
  On success the task is deleted and `update-state.json.autoupdate.registered` is set to `false`; a missing task also counts as success.
- The task is preserved during upgrades (the task name is unchanged; each registration overwrites `<InstallDir>\update.ps1` with the current version). After a Lite ↔ Full switch, the updater works according to the new `install.json.installMode`.
- Full mechanism/parameters/security boundary: [docs/en/UPDATES.md](UPDATES.md) ([Chinese](../UPDATES.md)).

**Lite ↔ Full switching**:
- Full → Lite: rerun the command with `-Lite`. Only the CLI zip is downloaded; after the new CLI verifies, the old `studio\` is removed and `install.json` is rewritten to `installMode:"lite"` with no `studio` component.
- Lite → Full: rerun the command without `-Lite` (about 19.4 MB); it installs `studio\` and writes back `installMode:"full"`.
- Want to skip installing the desktop for now while keeping an existing `studio\`: use `-SkipStudio` (does not change `installMode` / does not delete the old directory) — generally not recommended unless you know what you are doing.

**Uninstall** (the script has no uninstall command):
1. If auto-update was registered: **first cancel the daily task** (`update.ps1 -UnregisterAutoUpdate`, see above); deleting only the directory while leaving the task would make the scheduled task point to a nonexistent script every day. Then close your Atlas Studio browser service / `autoatlas-desktop.exe`;
2. Delete `%LOCALAPPDATA%\AutoAtlas` (or your custom `-InstallDir`). Lite only has `bin\` and `install.json` (plus `update.ps1` / `update-state.json` / `update.log` when auto-update was enabled);
3. Remove `...\AutoAtlas\bin` from the **User PATH** — GUI: System Properties → Environment Variables → User variable `Path`; or PowerShell:
   ```powershell
   $bin = (Join-Path $env:LOCALAPPDATA 'AutoAtlas\bin').TrimEnd('\')
   $old = [Environment]::GetEnvironmentVariable('Path', 'User')
   $new = (@($old -split ';' | Where-Object { $_ -and ($_.Trim().Trim('"').TrimEnd('\') -ne $bin) })) -join ';'
   if ($new -ne $old) { [Environment]::SetEnvironmentVariable('Path', $new, 'User') }
   ```
   Then reopen terminals. The script never wrote registry uninstall entries, Start menu shortcuts, or the system PATH.

## 10. Troubleshooting

| Symptom | Resolution |
|---|---|
| Running the `.ps1` is blocked by ExecutionPolicy | Use `powershell -NoProfile -ExecutionPolicy Bypass -File ...` from this document (applies only to that process); or `Set-ExecutionPolicy -Scope Process Bypass`. Do not lower the machine-wide policy for this. |
| SmartScreen / "Windows protected your PC" | The preview binary is **unsigned**. Verify the download source and SHA-256 before choosing "More info → Run anyway"; if you do not trust it, do not run it. |
| `atlas` is not recognized in a new terminal | Make sure it is a **new** terminal; `[Environment]::GetEnvironmentVariable('Path','User')` should contain `%LOCALAPPDATA%\AutoAtlas\bin`; or first use the full path `& "$env:LOCALAPPDATA\AutoAtlas\bin\atlas.exe" --version`. If you installed with `-NoPath`, PATH was never changed. |
| `atlas studio . --open` reports `unexpected argument '--open'` | Your CLI is a build from before `--open` was added (old release snapshot / old `-FromDirectory` directory). Use `atlas studio .` and open the printed `http://127.0.0.1:4317/` manually, or reinstall the CLI refreshed by the next release (`-Lite` needs only about 3.5 MB). |
| `--open` did not open a browser / you see `warning: could not open the default browser ...` | Open the URL printed in the terminal manually (default `http://127.0.0.1:4317/`); use `--port 4320` to change the port. Auto-open is implemented on Windows (from the next refreshed build); macOS/Linux `open` / `xdg-open` are not tested. |
| After `-Lite`, `studio\autoatlas-desktop.exe` is missing / there is no desktop window | **Expected**: Lite does not include the desktop shell (nor WebView2). Use browser Studio: `atlas studio . --open`; for a native window / offline desktop app rerun the Full install without `-Lite` (about 19.4 MB). |
| After `-Lite`, the old `studio\` is still there | This only happens if an old desktop program held the files and removal failed (the script prints a warning). Close `autoatlas-desktop.exe` and delete `%LOCALAPPDATA%\AutoAtlas\studio`; or close the desktop app before running `-Lite`. |
| `atlas studio .` / the desktop app reports `Atlas Studio assets not found` | Make sure the bundled `bin\ui\index.html` exists (Lite has only this copy; Full also has `studio\ui\index.html`). If manual extraction missed `ui\`, re-extract the whole zip; or explicitly point `$env:AUTOATLAS_STUDIO_DIR = "<dir containing index.html>"` at it. |
| The Studio desktop window will not open / is blank | Only Full installs the desktop shell. Make sure Microsoft Edge **WebView2 Runtime** is installed; `autoatlas-desktop.exe` and `WebView2Loader.dll` must be in the same directory; compare with Lite's browser edition `atlas studio . --open`. |
| The desktop app checks something other than my project after starting | The first argument is the project root: `autoatlas-desktop.exe D:\path\to\project`, or set `AUTOATLAS_PROJECT_ROOT`; without either it defaults to the build machine's example repo (usually nonexistent). |
| Port 4317 is in use | `atlas studio . --open --port 4320` (or another free port), then open the corresponding URL. |
| Download fails / cannot reach GitHub | Change networks or go offline: for Lite, just manually download `AutoAtlas-CLI-...zip` + `SHA256SUMS.txt` into the same directory, then `install.ps1 -Lite -FromDirectory <dir>`; for Full also add the Studio zip. |
| After install there is no `bin\ui` / `studio\ui`, or commands such as `auto-prompt` / `auto-rewrite` / `evidence` / `proof` are missing, or Studio has no auto-draft section (`#auto-section`) | GitHub Release assets may lag behind the distribution repository (you may have an old snapshot, e.g. a 226/267-test package). Get the latest `SHA256SUMS.txt` + zip from the distribution repository and install with `-FromDirectory` (Lite only needs the CLI zip); or wait for the maintainer to update the release assets. Do not bypass SHA-256 verification. |
| `SHA256 mismatch` / `does not list ...` / `missing release asset` | The assets are incomplete or not from the same batch: download `SHA256SUMS.txt` and the needed zip(s) again from the same release (Lite only needs the CLI entry; if the SHA file has no CLI entry it also reports `does not list an AutoAtlas-CLI`). Do not bypass verification. |
| Old exe is in use during reinstall | Close the running `atlas studio` / `autoatlas-desktop.exe` and retry. A failed install rolls back; leftover `.autoatlas-backup-*` directories can be deleted after closing the program. |
| Verification passes but `--version` is not as expected / verification fails | The script exits 1 and rolls back; check that `-Tag` and the assets match and inspect `install.json.versionOutput`; report the full output to the maintainers. |
| `-AutoUpdate` prints `warning: installation succeeded, but auto-update was NOT registered: ...` | **The installation succeeded** (files intact, exit 0); only the daily task was not registered. Retry with the `Manual retry: ... update.ps1 -RegisterAutoUpdate -InstallDir ... -TaskName ... -TaskTime ...` shown in the warning; check that `-TaskTime` is `HH:mm` 24-hour and `-TaskName` contains no quotes/`< > ? *`. You can also rerun `install.ps1 ... -AutoUpdate`, or manually run `scripts\update.ps1 -RegisterAutoUpdate`. |
| Used `-AutoUpdate` but no update at the scheduled time / task not found | The task runs only **while the current user is signed in** (InteractiveToken); missed times are not guaranteed to catch up. Check the task with `schtasks /Query /TN "AutoAtlas Auto Update" /FO LIST /V`; see `update-state.json` / `update.log` (in `<InstallDir>`) for results; manually run `update.ps1 -CheckOnly` to check whether the feed is reachable (requires access to GitHub raw). No tray/notifications/progress UI. |
| Want to turn off auto-update (without uninstalling) | `powershell -NoProfile -ExecutionPolicy Bypass -File "<InstallDir>\update.ps1" -UnregisterAutoUpdate` (with a custom task name also add `-TaskName "<name>" -InstallDir "<InstallDir>"`). Deletes the scheduled task, `autoupdate.registered=false`; keeps installed files and `update.ps1` (manual updates still work). If the directory was already deleted: use the repository's `scripts\update.ps1 -UnregisterAutoUpdate -TaskName "AutoAtlas Auto Update"`, or delete the task in Task Scheduler. |
| `-AutoUpdate` registration fails; warning mentions `schtasks` / command-line length errors | `schtasks /TR` has a length limit: a very long `-InstallDir` may cause failure. Use a shorter install path (default `%LOCALAPPDATA%\AutoAtlas`), rerun `-AutoUpdate`, or manually run `update.ps1 -RegisterAutoUpdate`; the installation itself is unaffected. |
| Did not add `-AutoUpdate` but see `update.ps1` / `update-state.json` | This can only come from a previous explicit `-AutoUpdate` or manual registration (the installer does not automatically delete existing update files/tasks; ordinary installs do not create them either). To disable: `update.ps1 -UnregisterAutoUpdate`; delete `update.log` / `update-state.json` if not needed. |

## 11. Limitations (honest disclosure)

- Windows x64 **preview**: only this platform has prebuilt packages; behavior and CLI contracts may change.
- **Unsigned**: no Authenticode signature; SmartScreen may block it; `SHA256SUMS.txt` is not a signature.
- **No MSI/NSIS installer / no system-wide install / no single-instance / no uninstaller** (see §9 for uninstalling). **Auto-update is off by default**: only an explicit `-AutoUpdate` (or manually running `scripts/update.ps1 -RegisterAutoUpdate`) registers a daily task for the current user; there is no update enabled by default and no resident service/tray/notifications/progress UI; the task runs only while the user is signed in and does not catch up on missed times; same-origin HTTPS feed + SHA-256 is an integrity check, **not a signature** (see [docs/UPDATES.md](UPDATES.md)).
- **`--open` is in the final `f05b15c` preview build**: the installed CLI (`atlas studio --help`) lists it; on Windows an installed Lite copy started with `atlas studio . --open --port 4397` returned `/api/health` 200 with no warning and the default browser was launched (browser process count 15→17); all 5 `ui/` files (including `i18n.js`) were served with matching hashes. macOS `open` / Linux `xdg-open` are not tested. Old snapshots may report `unexpected argument --open`; use `atlas studio .` and open the printed URL manually.
- **Lite verification scope**: the `-Lite` offline path has been tested (`ALL PASS: 218 checks passed` includes the Lite coverage: a CLI-only source, not selecting the Studio zip, no desktop component, serving from `bin\ui`, tamper rejection, idempotence, Full→Lite switch, User PATH unchanged); **the online `-Lite` path has also been tested (final `f05b15c` package)**: exit 0 in about 4s, the log had only the single line `Downloading AutoAtlas-CLI-v0.3.0-windows-x64.zip` (no Studio zip requested), checksum of 3,502,342 B passed, after install `installMode:"lite"`, no `studio\`, `bin\ui` complete, `atlas --version` → `atlas 0.3.0`.
- **Auto-update integration (`-AutoUpdate`) verification scope**: `ALL PASS: 218 checks passed` adds 66 checks: without the flag a decoy `update.ps1` is not executed and no update files/default task are produced; `-Lite -AutoUpdate` really registers (unique temporary task name + short temporary directory, because `schtasks /TR` has a length limit) → the task exists in `/Query` and `/XML` checks verify the daily trigger time, `powershell.exe`, `-Quiet -NoPath`, `InteractiveToken`; `update.ps1` is copied and byte-identical to `scripts/update.ps1`; `update-state.json.autoupdate` records `registered=true/taskName/taskTime/DAILY/script/action`; the installer prints the task name, `-UnregisterAutoUpdate`, `docs/UPDATES.md`; after `update.ps1 -UnregisterAutoUpdate` the task disappears, `registered=false`, installed files remain; invalid `-TaskTime` / invalid `-TaskName` → update.ps1 exits non-zero → installer only warns, **exit 0**, installed files intact, no task/state; failed install (tampered zip) → exit 1 and no registration; Full + `-AutoUpdate` also succeeds. Each case cleans up in `finally` with `schtasks /Delete`; after tests no test task remains and the default `AutoAtlas Auto Update` was not created; everything is offline with `-NoPath`, `-FromDirectory`.
- **Not verified / not covered (auto-update integration)**: the path where real task creation fails because Task Scheduler is blocked by policy or `schtasks.exe` is missing → installer warning/exit 0 was not tested separately (`-AutoUpdate`'s failure branch was tested via `update.ps1` parameter validation exit 2; a creation failure in `update.ps1` goes through the same warning branch); the fallback branch where `update.ps1` is not in the same directory as `install.ps1` and is downloaded from main raw is untested; the scheduled task firing on time / a real online feed update were not waited for and verified (only real registration, XML and cancellation were verified); PS7 was not tested; for `update.ps1`'s own behavior/limitations see [docs/UPDATES.md](UPDATES.md).
- The default online download path has been tested (Full, final 281-test package): from GitHub Release `v0.3.0-preview`, download `SHA256SUMS.txt` + both zips → verify → extract → install → `atlas --version` succeeded (final `f05b15c` package, 2027-01-01, about 9s; CLI sha256 `2a351490…34f1d` / Studio `497e01a4…6c41c9`; Lite online install also succeeded in about 4s, downloading only the CLI zip). **Use the actual GitHub Release assets as the source of truth**: if the release page assets lag behind the distribution repository (e.g. missing `ui\`, `atlas proof`, Studio's auto-draft section, or `--open`, or still an old 226/267-test snapshot), you get an old package; get the latest `SHA256SUMS.txt` + zip from the distribution repository and install with `-FromDirectory`, or wait for the maintainer to update the assets. If `SHA256SUMS.txt` has already been updated mid-upload while the zip is not fully uploaded, the script will, as expected, exit 1 with `SHA256 mismatch`, not extract, and leave no install directory (observed once in testing).
- Only tested locally on Windows PowerShell 5.1.26100; the script avoids PowerShell 7-only syntax, but there was no pwsh 7 on this machine to run it.
- The raw install-script URL is live: `Invoke-WebRequest` download succeeded in testing (byte-identical to the repository script), and online and offline installs were tested separately and succeeded; the build machine's network jitters occasionally, and "raw download → online install" was not run end-to-end as a single consecutive command.
- For preview limitations at the usage level (real LLM C3 not implemented, auto-rewrite needs a local agent, etc.) see [USAGE.md](USAGE.md); for Studio's full feature set and boundaries see [studio/README.md](../../studio/README.md) (Chinese), [desktop/README.md](../../desktop/README.md) (Chinese).

## 12. Related links

- [README](../../README.en.md) · [USAGE.md](USAGE.md) · [RESULTS_SUMMARY.md](RESULTS_SUMMARY.md) · [Architecture diagram](../assets/autoatlas-architecture.svg)
- [GitHub Release v0.3.0-preview](https://github.com/APImonO/AutoAtlas-releases/releases/tag/v0.3.0-preview) · [AutoAtlas-releases](https://github.com/APImonO/AutoAtlas-releases)
- [docs/en/UPDATES.md](UPDATES.md) (auto-update: mechanism/registration/cancellation/security boundary; [Chinese](../UPDATES.md))
- [docs/DESKTOP_RELEASE.md](../DESKTOP_RELEASE.md) (Chinese) · [docs/AUTO_PROMPT.md](../AUTO_PROMPT.md) (Chinese) · [docs/AUTO_REWRITE.md](../AUTO_REWRITE.md) (Chinese) · [docs/ATLAS_LINK.md](../ATLAS_LINK.md) (Chinese) · [docs/MCP_TOOLS.md](../MCP_TOOLS.md) (Chinese) · [docs/EVIDENCE_CHAIN.md](../EVIDENCE_CHAIN.md) (Chinese) · [docs/en/CHANGE_PROOF.md](CHANGE_PROOF.md)

