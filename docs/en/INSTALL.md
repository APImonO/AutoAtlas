# Install AutoAtlas (Windows x64 preview)

> [中文](../INSTALL.md) | **English**
> Applies to: **v0.3.0-preview**. **Recommended: Lite install `-Lite`** — about 3.5 MB, the CLI plus the bundled browser Studio; no desktop shell and no WebView2 needed.
> Related: [README](../../README.en.md) · [USAGE.md](USAGE.md) (3-minute guide) · [UPDATES.md](UPDATES.md) (auto-update) · [Architecture diagram](../assets/autoatlas-architecture.svg) · [AutoAtlas-releases](https://github.com/APImonO/AutoAtlas-releases)

## 1. Supported scope and prerequisites

| Item | Notes |
|---|---|
| Platform | Windows 10/11 **x64** (preview; no prebuilt packages for other platforms/architectures) |
| PowerShell | Windows PowerShell **5.1** or PowerShell **7**; the script uses only built-in cmdlets, no third-party modules |
| Privileges | A normal user is enough; **no administrator** needed (default location `%LOCALAPPDATA%\AutoAtlas`) |
| Network (one-command install) | Must be able to reach GitHub (`github.com` / release asset downloads); for offline use `-FromDirectory`, see §7 |
| External tools | The installer **does not need** `gh` / `git` / `curl.exe`; only built-in facilities such as `Invoke-WebRequest` / `Get-FileHash` / `Expand-Archive` |
| Install mode | **Lite (recommended, `-Lite`)**: CLI zip only, about 3.5 MB (includes the browser Studio's `ui\`); **Full (default, without `-Lite`)**: CLI + Studio desktop shell, about 19.4 MB |
| Studio | Lite: any modern browser + `atlas studio . --open`, **no WebView2 needed**; Full's desktop shell needs the Microsoft Edge **WebView2 Runtime** (usually present on Windows 11; on Windows 10 install it from Microsoft) |
| Status | **preview, not code-signed**; **auto-update is off by default** (opt in with `-AutoUpdate` to register a daily task, see §2.6); no MSI/NSIS installer |

> The installer only does "verify against the same release's `SHA256SUMS.txt`, then extract". A SHA-256 checksum is not a code signature and is not a security audit.

## 2. Recommended: Lite install `-Lite` (about 3.5 MB, browser Studio; no WebView2)

Download the script to a file and run it — **do not pipe a remote script into `iex`**:

```powershell
Invoke-WebRequest -Uri "https://raw.githubusercontent.com/APImonO/AutoAtlas/main/scripts/install.ps1" -OutFile "$env:TEMP\install-autoatlas.ps1"
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -Lite
```

What `-Lite` does:

1. From GitHub Release `v0.3.0-preview`, **downloads only** `SHA256SUMS.txt` and the **CLI zip** (`AutoAtlas-CLI-v0.3.0-windows-x64.zip`, 3,502,342 B ≈ 3.50 MB; contains `atlas.exe`, LICENSE, README and 5 `ui\` web assets: index.html / style.css / app.js / demo-state.js / i18n.js).
2. Verifies the CLI zip's SHA-256 against `SHA256SUMS.txt`; extracts only if it passes. It **does not select, download or extract the Studio zip** (even if it exists in the same release or `-FromDirectory` folder) and does not require a checksum entry for it.
3. Extracts to staging → swaps into `%LOCALAPPDATA%\AutoAtlas\bin\` → runs `atlas.exe --version` and requires it to contain `0.3.0`; rolls back on failure.
4. Appends `...\bin` to the **User PATH** (no duplicates, never the system PATH; `-NoPath` leaves PATH completely untouched).
5. Writes `install.json`: `installMode: "lite"`, `components` has only `cli` (with the `ui/...` file list) — **no** `studio` component, no `studio\` directory, no desktop exe / WebView2Loader.dll.
6. If `-InstallDir` held a full install before: after the new CLI passes verification, the old `studio\` is removed so the directory becomes Lite (if the old desktop app holds files, a warning is printed — close it and delete the folder manually).

After installation, open a **new terminal** (so the User PATH takes effect):

```powershell
atlas --version        # atlas 0.3.0
atlas audit .          # run in the repository you want to check; exit 0 pass / 1 blocked / 2 error
atlas studio . --open  # start the browser Studio and open http://127.0.0.1:4317/ in the default browser
```

- **`--open`**: opens the system default browser on Windows (internally `cmd /C start "" <url>`; verified on Windows: the server starts and the default browser is opened). If opening fails it prints `warning: could not open the default browser ...; open <url> manually` — just open the printed URL yourself (default `http://127.0.0.1:4317/`). macOS uses `open`, Linux uses `xdg-open` (implemented per platform; not tested in this preview). If you get `unexpected argument '--open'`, your binary is an older version: use `atlas studio .` and open the printed URL yourself, or reinstall the current release.
- `--port` changes the port: `atlas studio . --open --port 4320`; without `--open` the command only starts the server and prints `Atlas Studio — http://127.0.0.1:<port>/`.
- The Lite `atlas studio .` uses the bundled `bin\ui\` assets: **no source repository and no desktop shell / WebView2 needed**.
- `-Lite` together with `-SkipStudio` is allowed (same result: CLI only); `-Lite` with `-SkipCli` → usage error exit 2.
- On PowerShell 7, replace `powershell` with `pwsh`. It is recommended to run `Get-Content "$env:TEMP\install-autoatlas.ps1"` once before executing; the script is [scripts/install.ps1](../../scripts/install.ps1) in the repository.
- If `Invoke-WebRequest` fails temporarily because of the network, retry; or use the manual zip in §6 / clone the repository and run `scripts\install.ps1` directly.

### 2.1 Lite vs Full comparison

| | **Lite (recommended, `-Lite`)** | **Full (default, without `-Lite`)** |
|---|---|---|
| Download | about **3.5 MB**: CLI zip only (3,502,342 B) | about **19.4 MB**: CLI zip 3.50 MB + Studio zip 15.9 MB (Studio 15,940,115 B) |
| Installed | `bin\atlas.exe`, `bin\ui\`, LICENSE/README, `install.json` (`installMode:"lite"`) | the CLI above + `studio\autoatlas-desktop.exe`, `WebView2Loader.dll`, `studio\ui\` (`installMode:"full"`) |
| Studio | **browser version**: `atlas studio . --open` (modern browser; `--port` available; same panels) | browser version **or** **native desktop window** (`autoatlas-desktop.exe <project>`; offline, no address bar) |
| Extra dependency | none (no WebView2 / desktop shell) | Microsoft Edge WebView2 Runtime |
| Best for | most users who just want `audit` / `evidence` / `badge` / browser Studio | users who want a standalone desktop window |

> Lite already includes the full browser Studio (bundled `ui\` plus the CLI's `--open`); Full only adds the **optional desktop shell** and the `studio\` component.

### 2.2 Full install (default Full, without `-Lite`)

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1"
```

- Downloads `SHA256SUMS.txt` + **both zips**: `AutoAtlas-CLI-v0.3.0-windows-x64.zip` and `AutoAtlas-Studio-v0.3.0-windows-x64.zip` (about 19.4 MB); each must have exactly one checksum entry and all must pass before anything is extracted.
- Extracts to staging → swaps in `bin\` and `studio\` together → verifies `atlas.exe --version` (rollback on failure) → adds the User PATH → writes `install.json` (`installMode: "full"`, `components.cli` + `components.studio`).
- Afterwards:

  ```powershell
  atlas --version
  atlas audit .
  atlas studio .          # browser version: open http://127.0.0.1:4317/
  # or the desktop shell (needs WebView2 Runtime; pass a project path):
  & "$env:LOCALAPPDATA\AutoAtlas\studio\autoatlas-desktop.exe" D:\path\to\your\project
  ```

- To add the desktop shell to an existing Lite install: re-run without `-Lite` (downloads the Studio zip and restores `studio\` / `installMode:"full"`).

### 2.3 Parameters

| Parameter | Default | Notes |
|---|---|---|
| `-Lite` | off | **Lite install (recommended)**: download/install only the CLI zip (`atlas.exe` + bundled `ui\`); no Studio desktop component is downloaded, extracted or created, no WebView2 needed; `installMode:"lite"`; an existing full install's old `studio\` is removed after the new CLI passes verification. Cannot be combined with `-SkipCli` (exit 2). |
| `-Tag <tag>` | `v0.3.0-preview` | GitHub Release tag to install. Asset names are fixed as `AutoAtlas-CLI-v0.3.0-windows-x64.zip` / `AutoAtlas-Studio-v0.3.0-windows-x64.zip` (the version in the file name need not equal the tag). Only `[A-Za-z0-9._-]` allowed. |
| `-InstallDir <dir>` | `%LOCALAPPDATA%\AutoAtlas` | Install root. Only replaces `bin\` below it (and `studio\` for full); other files in the directory are left alone. |
| `-NoPath` | off | **Does not read or write** the User PATH at all; printed commands use full paths. |
| `-FromDirectory <dir>` | none | Offline/local install: read zips and `SHA256SUMS.txt` from this directory, **no network**; SHA-256 still enforced. With `-Lite`, only the CLI zip and its checksum entry are needed. |
| `-SkipStudio` | off | CLI only (does not create or change `studio\`). Equivalent to skipping the Studio component; unlike `-Lite` it does not remove an existing old `studio\`, and `installMode` is still `full`. |
| `-SkipCli` | off | Studio only (does not create or change `bin\`, no PATH change, no `--version` check). Cannot be combined with `-Lite` or `-SkipStudio`. |
| `-AutoUpdate` | off | **Explicit opt-in to auto-update** (off by default): after a successful install with `install.json` written, runs `update.ps1 -RegisterAutoUpdate` to register a daily Task Scheduler task for the current user (default 09:00, task name `AutoAtlas Auto Update`); does not fetch the feed or update now. **Registration failure is a warning only (install still succeeds, exit 0, no rollback)**; skipped with a warning when `-SkipCli`. Without this switch, `update.ps1` is not looked up, downloaded or executed and no task is created. See §2.6. |
| `-TaskName <name>` | `AutoAtlas Auto Update` | Only with `-AutoUpdate`: Task Scheduler task name (passed to `update.ps1`; must not contain quotes, `< > ? *` or control characters; at most 200 chars). Ignored without `-AutoUpdate`. |
| `-TaskTime <HH:mm>` | `09:00` | Only with `-AutoUpdate`: local daily time (24-hour, e.g. `9:05` becomes `09:05`; passed to `update.ps1`). An invalid value makes registration fail (warning only; the install still exits 0). Ignored without `-AutoUpdate`. |

`-SkipCli -SkipStudio` or `-Lite -SkipCli` → usage error exit 2. Use `-?` or `Get-Help .\scripts\install.ps1 -Detailed` for built-in help (the header comment is the full `.DESCRIPTION` / `.PARAMETER` / `.EXAMPLE`).

### 2.4 Examples

```powershell
# Recommended: Lite install (about 3.5 MB; CLI + browser Studio only)
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -Lite

# Lite install + optional daily auto-update registration (off by default; no -AutoUpdate = no registration)
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -Lite -AutoUpdate

# Custom auto-update task name/time (only effective with -AutoUpdate; default "AutoAtlas Auto Update" / 09:00)
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -Lite -AutoUpdate -TaskName "AutoAtlas Auto Update" -TaskTime 09:00

# Full install (default; CLI + desktop shell, about 19.4 MB)
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1"

# Lite + custom directory + no PATH change
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -Lite -InstallDir "D:\Tools\AutoAtlas" -NoPath

# Specific tag
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -Lite -Tag v0.3.0-preview

# Offline: install from a local folder (Lite only needs the CLI zip + its SHA entry)
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -Lite -FromDirectory .\release-assets

# Desktop shell only / CLI only (advanced filters)
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -SkipCli
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -SkipStudio
```

### 2.5 Exit codes

| Code | Meaning |
|---|---|
| `0` | installed and verified with `atlas.exe --version` (that check is skipped with `-SkipCli`) |
| `1` | download / checksum / extraction / layout / install / verification failure (the previous install was rolled back, or was never touched) |
| `2` | argument or usage error (returned before network access or file writes), e.g. `-Lite -SkipCli` |

On failure the script prints `Install failed: ...` and exits non-zero. Normal output (`==> ...` steps, `OK  <zip>  (<bytes> bytes)`, `atlas 0.3.0`, `Studio : not installed (lite: ...)`, `Mode : lite|full`) goes to the console; usage errors are printed in red.

### 2.6 Optional: auto-update (`-AutoUpdate`; off by default)

Auto-update is **off by default**. Without `-AutoUpdate` the installer does not look up, download or execute `update.ps1`, creates no scheduled task, and writes no `update-state.json` / `update.log`. With `-AutoUpdate`:

```powershell
# Recommended: Lite install + daily auto-update registration
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -Lite -AutoUpdate

# Custom task name/time (only effective with -AutoUpdate)
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -Lite -AutoUpdate -TaskName "AutoAtlas Auto Update" -TaskTime 09:00
```

Flow (only **after a successful install + `install.json` written + the summary printed**, before `exit 0`):

1. Locate `update.ps1`: first use the `update.ps1` next to `install.ps1`; if absent, download it from `https://raw.githubusercontent.com/APImonO/AutoAtlas/main/scripts/update.ps1` to a temporary file (deleted afterwards).
2. Run a child process: `powershell.exe -NoProfile -ExecutionPolicy Bypass -File <update.ps1> -RegisterAutoUpdate -InstallDir <InstallDir> -TaskName <TaskName> -TaskTime <TaskTime>` (`update.ps1` creates and verifies the task and writes the state; on failure it removes the task it just created and exits 1/2).
3. On success: `update.ps1` is copied to `<InstallDir>\update.ps1`; `<InstallDir>\update-state.json` is written (`autoupdate.registered=true`, `taskName`, `taskTime`, `schedule=DAILY`, `script`, `action`, `registeredAt`) along with `update.log`; a daily Task Scheduler task for the current user is created. The installer prints the task name, time, script, the undo command and [UPDATES.md](UPDATES.md).
4. **Failure is a warning only**: `warning: installation succeeded, but auto-update was NOT registered: ...` plus a manual retry command (`update.ps1 -RegisterAutoUpdate ...`); **installed files are not rolled back and the exit code stays 0** — auto-update is an enhancement, not a prerequisite. A failed/rolled-back install never registers (exit 1).
5. With `-SkipCli` (no CLI to update) registration is skipped with a warning; also skipped if `install.json` could not be written.

The daily task (behaviour of `update.ps1`):

- Default name `AutoAtlas Auto Update` (`-TaskName`), default time **local 09:00** (`-TaskTime HH:mm`); once a day, **current user, normal privileges, only while that user is logged on** (InteractiveToken); no saved password, no administrator.
- Action: `powershell.exe -NoProfile -ExecutionPolicy Bypass -File "<InstallDir>\update.ps1" -InstallDir "<InstallDir>" -Quiet -NoPath`. When it fires it reads the release feed (read-only) and **only calls `install.ps1` when a higher version exists**, keeping Lite / Full according to `install.json.installMode`; it never changes PATH.
- Registration **does not fetch the feed and does not update now**; results/state live in `<InstallDir>\update-state.json` and `update.log`.
- Cancel (deletes the task; keeps installed files and `update.ps1`):

  ```powershell
  powershell -NoProfile -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\AutoAtlas\update.ps1" -UnregisterAutoUpdate
  # with a custom task name add: -TaskName "<name>" -InstallDir "<InstallDir>"
  ```

  Removes the task and sets `update-state.json.autoupdate.registered` to `false`; a missing task also counts as success (idempotent). A manual `schtasks /Delete` removes the task too but does not update `autoupdate.registered`.
- Manual check / manual update (does not affect a registered task):
  ```powershell
  powershell -NoProfile -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\AutoAtlas\update.ps1" -CheckOnly   # read-only, writes nothing
  powershell -NoProfile -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\AutoAtlas\update.ps1"              # updates only if newer
  ```
- Limitations (full detail: [UPDATES.md](UPDATES.md) · [Chinese](../UPDATES.md)): runs only while logged on; missed times are not guaranteed to catch up; no tray/notification/progress UI or background service; the updater relies on the same-origin GitHub feed + SHA-256 (**not a signature**); an update can fail on locked files (close Studio/desktop and retry); `schtasks /TR` has a length limit, so **a very long `-InstallDir` can make registration fail** (warning only; use a short path or register manually); Windows only; PS7 untested; the fallback download of `update.ps1` when it is not next to the installer is untested; the scheduled trigger firing was not waited for.

## 3. Installed layout

**Lite (recommended, `-Lite`)** — only `bin\` and `install.json`:

```
%LOCALAPPDATA%\AutoAtlas\
├─ bin\
│  ├─ atlas.exe            # AutoAtlas CLI (browser Studio entry: `atlas studio . --open`)
│  ├─ LICENSE.txt
│  ├─ README.txt
│  └─ ui\                  # Studio web assets bundled with the CLI zip (index.html / style.css / app.js / demo-state.js / i18n.js)
└─ install.json            # installMode: "lite"; components has only cli (UTF-8, no BOM)
```

**Full (default, without `-Lite`)** — additionally `studio\`:

```
%LOCALAPPDATA%\AutoAtlas\
├─ bin\ ...                # as above
├─ studio\
│  ├─ autoatlas-desktop.exe
│  ├─ WebView2Loader.dll
│  ├─ LICENSE.txt
│  ├─ README.txt
│  └─ ui\                  # the same web assets bundled with the Studio zip
└─ install.json            # installMode: "full"; components has cli and studio
```

- `bin\` is the full content of the CLI zip; `studio\` is the full content of the Studio zip (full only). Both zips keep program files at the zip root (plus a `ui\` subdirectory), so `ui\` lands at `bin\ui\` (CLI zip) and `studio\ui\` (Studio zip).
- **Lite creates no `studio\`**, has no `autoatlas-desktop.exe` / `WebView2Loader.dll`, and does not need WebView2. `-Lite` selects only the CLI zip — the Studio zip and its checksum entry are neither downloaded/extracted nor mentioned.
- Asset lookup order for `atlas studio .` and the desktop shell: `$env:AUTOATLAS_STUDIO_DIR` → `<project>\studio` → `ui\` / `studio\` next to the executable → parent `ui\` / `studio\ui` (then source paths and cwd fallbacks). So Lite uses `bin\ui\`, Full uses `studio\ui\` (or the CLI's `bin\ui\`); after installation **no source repository is needed** to run offline.
- Reinstalling Lite removes an old `studio\`; `-SkipStudio` (without `-Lite`) leaves an existing `studio\` untouched.
- **Only after successful `-AutoUpdate` registration** do these extra files appear: `<InstallDir>\update.ps1` (copied updater), `update-state.json` (`autoupdate` state), `update.log`. When auto-update is off (or registration failed) they do not exist; they are removed with the install directory. To stop only the daily task see §2.6 / §9.

`install.json` fields:

| Field | Example | Meaning |
|---|---|---|
| `schemaVersion` | `1` | metadata format version |
| `product` / `version` / `tag` / `channel` | `AutoAtlas` / `0.3.0` / `v0.3.0-preview` / `preview` | product, version from the zip name, requested tag, channel |
| `installMode` | `lite` or `full` | requested install mode: `-Lite` → `lite`; otherwise `full` (`-SkipCli` / `-SkipStudio` are advanced component filters and do not change this value; what was actually installed is in `components`) |
| `installedAt` | `2026-06-01T12:00:00Z` | UTC time the install finished (example value) |
| `installDir` | `C:\...\AutoAtlas` | install root (absolute path) |
| `source` | `github-release` or `directory` | online download / `-FromDirectory` |
| `path.state` | `added` / `already-present` / `skipped` / `error` | what this run did to the User PATH |
| `path.binDir` | `C:\...\AutoAtlas\bin` | directory added to PATH (`null` with `-SkipCli`) |
| `versionOutput` | `atlas 0.3.0` | actual `atlas.exe --version` output (`null` with `-SkipCli`) |
| `components.cli` | `{asset, sha256, bytes, files[]}` | CLI zip file name, checksum, byte count, installed files (including `ui/...`). The only component in Lite |
| `components.studio` | same shape | **Full only**; absent (`null`) in Lite |

## 4. PATH policy

- By default only the **User** PATH is changed: read `[Environment]::GetEnvironmentVariable('Path','User')`; if `$InstallDir\bin` is not already present (case-insensitive, ignoring a trailing `\`, quotes and `%VARS%` after expansion), append it and write back with `[Environment]::SetEnvironmentVariable('Path', ..., 'User')`. If present, nothing is written.
- The Machine PATH is never changed; no administrator needed. Both Lite and Full add `bin` to the User PATH (unless `-NoPath`).
- **`-NoPath` does not read or write the User PATH at all**; `-SkipCli` also skips PATH.
- Already-open terminals/processes do not see the new PATH: **open a new terminal**; or temporarily `$env:Path = "$env:LOCALAPPDATA\AutoAtlas\bin;$env:Path"` in the current session.
- If writing PATH fails (e.g. restricted by policy), the script prints a warning and the install still succeeds (exit 0); add `bin` to the User PATH manually, or use full paths.
- If `-InstallDir` contains characters that cannot go into PATH such as `;` or `"`, the script refuses with exit 2 unless `-NoPath` is given — choose another directory or add `-NoPath`.

## 5. Post-install self-check

```powershell
atlas --version                                          # atlas 0.3.0
& "$env:LOCALAPPDATA\AutoAtlas\bin\atlas.exe" audit .    # without relying on PATH
Get-Content "$env:LOCALAPPDATA\AutoAtlas\install.json" -Raw | ConvertFrom-Json | Select-Object installMode
Get-ChildItem "$env:LOCALAPPDATA\AutoAtlas\bin\ui" -Name  # index.html / style.css / app.js / demo-state.js / i18n.js
atlas studio . --open                                    # start the server and open the default browser; prints the URL on failure
# only when installed with -AutoUpdate:
schtasks /Query /TN "AutoAtlas Auto Update" /FO LIST /V  # should show the current user's daily task
Get-Content "$env:LOCALAPPDATA\AutoAtlas\update-state.json" -Raw | ConvertFrom-Json   # autoupdate.registered / taskName / taskTime
```

- `atlas.exe --version` should print `atlas 0.3.0`, exit 0.
- `install.json.installMode` is `lite` or `full`; `components.*.sha256` should match the release's `SHA256SUMS.txt` / `manifest.json`; `versionOutput` is the real output.
- Lite: only `bin\ui\index.html` (no `studio\`, no `studio\ui`); Full: both `bin\ui\index.html` and `studio\ui\index.html`.
- If `atlas studio . --open` reports `unexpected argument '--open'`: your CLI is an older version; use `atlas studio .` and open the printed URL yourself, or reinstall the current release.
- Without `-AutoUpdate` there should be no `update.ps1` / `update-state.json` / `update.log` and no new task named `AutoAtlas Auto Update` (unless you registered one manually earlier).

## 6. Manual zip install (without the script)

1. From [Releases](https://github.com/APImonO/AutoAtlas-releases/releases/tag/v0.3.0-preview) download `SHA256SUMS.txt` and the zip(s) into the same directory:
   - **Lite (recommended)**: only `AutoAtlas-CLI-v0.3.0-windows-x64.zip` (about 3.50 MB).
   - Full: also `AutoAtlas-Studio-v0.3.0-windows-x64.zip` (about 15.9 MB).
   If the release assets are inconsistent, use the distribution repository's `releases/v0.3.0/SHA256SUMS.txt` and the zips in that directory.
2. Verify (compare with the matching line in `SHA256SUMS.txt`; hex is case-insensitive):
   ```powershell
   cd $env:USERPROFILE\Downloads
   Get-Content .\SHA256SUMS.txt
   Get-FileHash .\AutoAtlas-CLI-v0.3.0-windows-x64.zip -Algorithm SHA256
   # for Full also verify: Get-FileHash .\AutoAtlas-Studio-v0.3.0-windows-x64.zip -Algorithm SHA256
   # alternative: certutil -hashfile .\AutoAtlas-CLI-v0.3.0-windows-x64.zip SHA256
   ```
   **Do not extract on a mismatch.**
3. Extract into the recommended layout (zip root = program files, plus a `ui\` subdirectory):
   ```powershell
   $dest = "$env:LOCALAPPDATA\AutoAtlas"
   Expand-Archive .\AutoAtlas-CLI-v0.3.0-windows-x64.zip -DestinationPath "$dest\bin" -Force
   # Full only, additionally:
   # Expand-Archive .\AutoAtlas-Studio-v0.3.0-windows-x64.zip -DestinationPath "$dest\studio" -Force
   & "$dest\bin\atlas.exe" --version
   ```
   Manual extraction does not create `install.json` (the script writes it). A manual Lite install must **not** extract the Studio zip and needs no WebView2.
4. Add to PATH (choose one): System Properties → Environment Variables → User variable `Path` → add `%LOCALAPPDATA%\AutoAtlas\bin`, then open a new terminal; or leave PATH unchanged and always use the full path `& "$env:LOCALAPPDATA\AutoAtlas\bin\atlas.exe" audit .`.
5. To keep the script's verification/rollback/`install.json` while staying fully offline: see §7 `-FromDirectory` (`-Lite` needs only the CLI zip).

## 7. Offline install and verification notes

- `-FromDirectory <dir>` requires `SHA256SUMS.txt` and the needed zip(s) in that directory; the script **copies the files to a temporary directory before verifying/extracting**; it never touches the network.
  - `-Lite`: only `AutoAtlas-CLI-...zip` and its checksum entry are needed (the Studio zip and its checksum entry may be absent).
  - Default Full: both the CLI and Studio zip and both entries are required.
- `SHA256SUMS.txt` format: one per line `<64 hex SHA-256><whitespace><file name>` (optional `*` prefix, compatible with `sha256sum` output); only plain file names are accepted (no `/`, `\`, `..`).
- The script selects entries from `SHA256SUMS.txt` by name pattern (each selected kind must appear **exactly once**):
  - CLI: `AutoAtlas-CLI-v<major>.<minor>.<patch>-windows-x64.zip`
  - Studio: `AutoAtlas-Studio-v<major>.<minor>.<patch>-windows-x64.zip` (**Full only**)
  Missing → failure; more than one / conflicting checksum for the same name / bad line → failure. Lite never requires a Studio entry.
- Extraction starts only after every zip to be installed has passed verification; before extracting, archive entries containing `..` or absolute paths are rejected. Any mismatch → exit 1, **no install directory is created or changed**.
- Checksums come from the same release's `SHA256SUMS.txt`: they detect download corruption/replacement but are not a signature and cannot defend against the release account itself being compromised; preview exes are unsigned and SmartScreen may warn.
- Installer self-test (offline, `-FromDirectory` + `-NoPath`, never changes the User PATH, leaves no tasks):

  ```powershell
  powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\test-install.ps1 -FromDirectory D:\Project\repository\AutoAtlas-releases\releases\v0.3.0
  ```

  It prints `ALL PASS: 218 checks passed` at the end (Windows PowerShell 5.1, about 35 s). Coverage: Full / Lite fresh install and idempotent re-install, `installMode`, layout and all zip files, `ui\` assets and `bin\atlas.exe studio` serving (`/api/health`, `/app.js` byte-identical, `assets:` pointing at `<InstallDir>\bin\ui`), tampered zip / missing checksum rejection, `-SkipCli` / `-SkipStudio`, usage error exit 2, rollback after a verification failure, Full→Lite switch; and **`-AutoUpdate`**: no flag touches no update file (including a decoy `update.ps1` in the same directory not being executed), real registration for Lite / Full (unique temporary task name + short temp directory; `schtasks /Query` + `/XML` daily time, `powershell.exe`, `-Quiet -NoPath`, `InteractiveToken`), `update.ps1` copy and hash, `update-state.json.autoupdate`, `-UnregisterAutoUpdate`, invalid `-TaskName` / `-TaskTime` warning only with install exit 0, failed install registers nothing, temporary task cleanup.
- The tests use unique temporary task names and a `finally` `schtasks /Delete` safety net; the default task name `AutoAtlas Auto Update` is never registered. `-AutoUpdate` cases use a short temp directory (`schtasks /TR` has a length limit); `--open` is covered by a manual check (the automated tests only use `atlas studio .` to verify serving).

## 8. Build from source

Prerequisites: Rust toolchain (`cargo`; for the Windows GNU target also MinGW dlltool/gcc, see README). In the repository root:

```powershell
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
cargo build --release                                    # → target\release\atlas.exe
cargo test                                               # local Windows: 291 tests pass
cargo build --release --manifest-path desktop/Cargo.toml # → desktop\target\release\autoatlas-desktop.exe (+ WebView2Loader.dll)
```

- When running from source, `atlas studio` uses the `studio\` assets in the repository; for running/developing from source see [README "Run from source / 5-minute quick start"](../../README.en.md), [desktop/README.md](../../desktop/README.md) (Chinese), [studio/README.md](../../studio/README.md) (Chinese).
- The `--open` source is in `src/main.rs` / `src/studio.rs` (Windows uses `cmd /C start "" <url>`; macOS `open`; Linux `xdg-open`).
- Toolchain and build-time notes: [docs/DESKTOP_RELEASE.md](../DESKTOP_RELEASE.md) (Chinese).

## 9. Upgrade and uninstall

**Upgrade**: re-run the same install command (or `-Tag` to switch tags). The script verifies the new package → extracts to staging → swaps in the selected components → verifies `atlas --version`; the old directories are removed after the new version passes verification. A failure rolls back to the old directories. Close any running Atlas Studio / desktop shell first; if old files are locked and cannot be deleted, the script keeps `.autoatlas-backup-*` and prints a warning — delete that directory after closing the app.
> Auto-update is **off by default**; without a registered task, only re-running the installer upgrades you (the installer itself does no version check or automatic download). Every successful install updates `install.json`.

**Auto-update (optional, off by default)**:
- Register at install time: `install.ps1 -AutoUpdate` (with optional `-TaskName` / `-TaskTime`; see §2.6). Once registered, `update.ps1 -Quiet -NoPath` runs daily at the local `TaskTime` (default 09:00): reads the release feed, and only if a higher version exists calls `install.ps1` according to `install.json.installMode` (Lite / Full), writing results to `update-state.json` / `update.log`. It runs only while the user is logged on.
- Register after installation: `powershell -NoProfile -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\AutoAtlas\update.ps1" -RegisterAutoUpdate` (optional `-TaskName` / `-TaskTime`; the repository `scripts\update.ps1` also works, or re-run `install.ps1 -AutoUpdate`). Manual check: `...\update.ps1 -CheckOnly` (read-only, writes nothing); manual update: run `...\update.ps1` directly (updates only if newer).
- Cancel the daily task (does not uninstall the product or delete `update.ps1`):
  ```powershell
  powershell -NoProfile -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\AutoAtlas\update.ps1" -UnregisterAutoUpdate
  # custom task name: also pass -TaskName "<name>" -InstallDir "<InstallDir>"
  ```
  On success the task is deleted and `update-state.json.autoupdate.registered` is set to `false`; a missing task also counts as success.
- Upgrades keep the task (same task name; each registration overwrites `<InstallDir>\update.ps1` with the current version). After a Lite ↔ Full switch, the updater follows the new `install.json.installMode`.
- Full mechanism/parameters/security boundary: [UPDATES.md](UPDATES.md) ([Chinese](../UPDATES.md)).

**Lite ↔ Full switch**:
- Full → Lite: re-run with `-Lite`. Only the CLI zip is downloaded; after the new CLI passes verification the old `studio\` is removed and `install.json` becomes `installMode:"lite"` with no `studio` component.
- Lite → Full: re-run without `-Lite` (about 19.4 MB); installs `studio\` and writes `installMode:"full"`.
- To skip the desktop for now while keeping an old `studio\`: use `-SkipStudio` (does not change `installMode` or delete the old directory) — generally not recommended unless you know what you are doing.

**Uninstall** (the script provides no uninstall command):
1. If auto-update was registered: **cancel the daily task first** (`update.ps1 -UnregisterAutoUpdate`, see above); deleting only the directory would leave a scheduled task pointing at a missing script every day. Then close the Atlas Studio browser server / `autoatlas-desktop.exe`;
2. Delete `%LOCALAPPDATA%\AutoAtlas` (or your custom `-InstallDir`). Lite has only `bin\` and `install.json` (plus `update.ps1` / `update-state.json` / `update.log` if auto-update was enabled);
3. Remove `...\AutoAtlas\bin` from the **User PATH** — GUI: System Properties → Environment Variables → User variable `Path`; or PowerShell:
   ```powershell
   $bin = (Join-Path $env:LOCALAPPDATA 'AutoAtlas\bin').TrimEnd('\')
   $old = [Environment]::GetEnvironmentVariable('Path', 'User')
   $new = (@($old -split ';' | Where-Object { $_ -and ($_.Trim().Trim('"').TrimEnd('\') -ne $bin) })) -join ';'
   if ($new -ne $old) { [Environment]::SetEnvironmentVariable('Path', $new, 'User') }
   ```
   Then reopen the terminal. The script never writes registry uninstall entries, Start Menu shortcuts or the system PATH.

## 10. Troubleshooting

| Symptom | What to do |
|---|---|
| Running `.ps1` is blocked by ExecutionPolicy | Use `powershell -NoProfile -ExecutionPolicy Bypass -File ...` as shown here (process-scoped only); or `Set-ExecutionPolicy -Scope Process Bypass`. Do not lower the machine-wide policy for this. |
| SmartScreen / "Windows protected your PC" | Preview binaries are **unsigned**. Confirm the download source and SHA-256, then choose "More info → Run anyway"; if you do not trust it, do not run it. |
| `atlas` is not recognized in a new terminal | Make sure it is a **new** terminal; `[Environment]::GetEnvironmentVariable('Path','User')` should contain `%LOCALAPPDATA%\AutoAtlas\bin`; or first use the full path `& "$env:LOCALAPPDATA\AutoAtlas\bin\atlas.exe" --version`. If installed with `-NoPath`, PATH is intentionally unchanged. |
| `atlas studio . --open` reports `unexpected argument '--open'` | Your CLI is an older version. Use `atlas studio .` and open the printed `http://127.0.0.1:4317/` yourself, or reinstall the current release (`-Lite` is only about 3.5 MB). |
| `--open` did not open a browser / you see `warning: could not open the default browser ...` | Open the URL printed in the terminal (default `http://127.0.0.1:4317/`); use `--port 4320` to change the port. On Windows `--open` is verified to open the default browser; macOS/Linux `open` / `xdg-open` are untested. |
| After `-Lite`, `studio\autoatlas-desktop.exe` is missing / no desktop window | **Expected**: Lite has no desktop shell (and needs no WebView2). Use the browser Studio: `atlas studio . --open`; for a native window/offline desktop app re-run the full install without `-Lite` (about 19.4 MB). |
| After `-Lite`, the old `studio\` is still there | Only when the old desktop app held files and removal failed (the script warns). Close `autoatlas-desktop.exe` and delete `%LOCALAPPDATA%\AutoAtlas\studio`; or close the desktop app before running `-Lite`. |
| `atlas studio .` / the desktop app reports `Atlas Studio assets not found` | Check that the bundled `bin\ui\index.html` exists (Lite has only this one; Full also has `studio\ui\index.html`). If manual extraction missed `ui\`, re-extract the whole zip; or point `$env:AUTOATLAS_STUDIO_DIR` at a directory containing `index.html`. |
| The Studio desktop window does not open / is blank | Only Full installs the desktop shell. Make sure the Microsoft Edge **WebView2 Runtime** is installed; `autoatlas-desktop.exe` and `WebView2Loader.dll` must be in the same directory; compare with the Lite browser version `atlas studio . --open`. |
| The desktop app checks the wrong project | The first argument is the project root: `autoatlas-desktop.exe D:\path\to\project`, or set `AUTOATLAS_PROJECT_ROOT`; without it the default is the build machine's example repository (usually missing). |
| Port 4317 is in use | `atlas studio . --open --port 4320` (or another free port) and open that URL. |
| Download fails / cannot reach GitHub | Change network or go offline: for Lite download `AutoAtlas-CLI-...zip` + `SHA256SUMS.txt` into one directory, then `install.ps1 -Lite -FromDirectory <dir>`; for Full add the Studio zip. |
| After install there is no `bin\ui` / `studio\ui`, commands such as `auto-prompt` / `auto-rewrite` / `evidence` / `proof` are missing, or Studio lacks the auto draft section (`#auto-section`) | You may have installed an older version lacking these features, or the release assets are incomplete. Reinstall from the current `v0.3.0-preview` `SHA256SUMS.txt` + zips (`-FromDirectory` works offline; Lite needs only the CLI zip). Do not bypass SHA-256 verification. |
| `SHA256 mismatch` / `does not list ...` / `missing release asset` | Assets are incomplete or not from the same batch: re-download `SHA256SUMS.txt` and the needed zip(s) from the same release (Lite needs only the CLI entry; a SHA file without a CLI entry also reports `does not list an AutoAtlas-CLI`). Do not bypass verification. |
| Old exe is locked during reinstall | Close the running `atlas studio` / `autoatlas-desktop.exe` and retry. A failed install rolls back; leftover `.autoatlas-backup-*` can be deleted after closing. |
| Checksum passes but `--version` is unexpected / verification fails | The script exits 1 and rolls back; check `-Tag` matches the assets and `install.json.versionOutput`, and report the full output to the maintainer. |
| `-AutoUpdate` prints `warning: installation succeeded, but auto-update was NOT registered: ...` | **The install succeeded** (files intact, exit 0); only the daily task was not registered. Retry with the warning's `Manual retry: ... update.ps1 -RegisterAutoUpdate -InstallDir ... -TaskName ... -TaskTime ...`; check `-TaskTime` is `HH:mm` 24-hour and `-TaskName` has no quotes/`< > ? *`. Or re-run `install.ps1 ... -AutoUpdate`, or manually run `scripts\update.ps1 -RegisterAutoUpdate`. |
| `-AutoUpdate` registered, but no update at the scheduled time / task not found | The task only runs while **the current user is logged on** (InteractiveToken), and missed times are not guaranteed to catch up. Check `schtasks /Query /TN "AutoAtlas Auto Update" /FO LIST /V`; see `update-state.json` / `update.log` in `<InstallDir>`; run `update.ps1 -CheckOnly` manually to check feed reachability (GitHub raw must be reachable). No tray/notification/progress UI. |
| Turn auto-update off (without uninstalling) | `powershell -NoProfile -ExecutionPolicy Bypass -File "<InstallDir>\update.ps1" -UnregisterAutoUpdate` (with a custom name also `-TaskName "<name>" -InstallDir "<InstallDir>"`). Deletes the scheduled task and sets `autoupdate.registered=false`; installed files and `update.ps1` stay (manual update still works). If the directory is already gone: use the repository's `scripts\update.ps1 -UnregisterAutoUpdate -TaskName "AutoAtlas Auto Update"`, or delete the task in Task Scheduler. |
| `-AutoUpdate` registration fails with a `schtasks` / command-line length error | `schtasks /TR` has a length limit: a very long `-InstallDir` can fail registration. Re-run `-AutoUpdate` or `update.ps1 -RegisterAutoUpdate` with a shorter install path (default `%LOCALAPPDATA%\AutoAtlas`); the install itself is unaffected. |
| `update.ps1` / `update-state.json` appear although `-AutoUpdate` was not passed | Only possible from an earlier explicit `-AutoUpdate` or manual registration (the installer does not delete existing update files/tasks; a normal install never creates them). Stop it with `update.ps1 -UnregisterAutoUpdate`; delete `update.log` / `update-state.json` if not needed. |

## 11. Limitations

- Windows x64 **preview**: prebuilt packages exist only for this platform/architecture; behaviour and CLI contracts may change. The scripts target PowerShell 5.1 syntax and were run on Windows PowerShell 5.1; PowerShell 7 is untested.
- **Unsigned**: no Authenticode signature, SmartScreen may block; `SHA256SUMS.txt` is only same-release integrity verification, not a signature.
- **No MSI/NSIS installer / no system-wide install / no single-instance / no uninstaller** (uninstall: §9). **Auto-update is off by default**: only an explicit `-AutoUpdate` (or manual `scripts/update.ps1 -RegisterAutoUpdate`) registers a daily task for the current user; no background service/tray/notifications/progress UI; the task runs only while the user is logged on and missed times are not caught up; same-origin HTTPS feed + SHA-256 is not a signature ([UPDATES.md](UPDATES.md)). With `-SkipCli` or if `install.json` cannot be written, registration is skipped with a warning.
- **`--open`**: verified on Windows (server starts and opens the default browser); macOS `open` / Linux `xdg-open` untested. If an older version does not recognise `--open`, use `atlas studio .` and open the printed URL manually. The automated install tests do not rely on `--open` (they only use `atlas studio .` to verify serving).
- **Verification status (current)**: `scripts/test-install.ps1` → **218 checks** (Windows PowerShell 5.1, offline `-FromDirectory` + `-NoPath`; includes real `-AutoUpdate` registration/query/XML/unregistration, failure warning only, cleanup); `scripts/test-update.ps1` → **133 checks** (updater, offline); `cargo test` → **291 tests** locally on Windows. GitHub-hosted CI (run **53309284153**, commit `a886f34`) — all three jobs green: `build-test` (`ubuntu-latest`, 1m28s / 27 suites) **290 tests**; `windows-smoke` (`windows-latest`, 2m46s / 27 suites) **291 tests** + the demo analyze/assess/gate contract; `docs-check` (`ubuntu-latest`, 5s) **PASS 5/5**. `action.yml` as a consumer action is untested in a real PR; macOS hosted runner, fork PRs and SARIF upload / code scanning remain untested. Online installs (Lite / Full) and `--open` were verified on Windows.
- **Not covered / untested**: real task creation failure when Task Scheduler is blocked by policy or `schtasks.exe` is missing (the failure branch was exercised via an invalid `-TaskTime` / `-TaskName` making `update.ps1` exit 2; creation failure takes the same warning path); the fallback download of `update.ps1` from main when it is not next to the installer; the scheduled task firing / a real online feed update; locked files during update; proxy/enterprise TLS interception, SmartScreen/antivirus, disk full, power loss; PowerShell 7; macOS / Linux.
- Usage-level preview limitations: [USAGE.md](USAGE.md); Studio features and boundaries: [studio/README.md](../../studio/README.md) (Chinese), [desktop/README.md](../../desktop/README.md) (Chinese).

## 12. Related links

- [README](../../README.en.md) · [USAGE.md](USAGE.md) · [UPDATES.md](UPDATES.md) · [GAP_LIST.md](GAP_LIST.md) · [TRUST_BENCHMARKS.md](../TRUST_BENCHMARKS.md) (Chinese) · [Architecture diagram](../assets/autoatlas-architecture.svg)
- [GitHub Release v0.3.0-preview](https://github.com/APImonO/AutoAtlas-releases/releases/tag/v0.3.0-preview) · [AutoAtlas-releases](https://github.com/APImonO/AutoAtlas-releases)
- [UPDATES.md](UPDATES.md) (auto-update: mechanism/registration/cancellation/security boundary; [Chinese](../UPDATES.md))
- [DESKTOP_RELEASE.md](../DESKTOP_RELEASE.md) (Chinese) · [AUTO_PROMPT.md](../AUTO_PROMPT.md) (Chinese) · [AUTO_REWRITE.md](../AUTO_REWRITE.md) (Chinese) · [ATLAS_LINK.md](../ATLAS_LINK.md) (Chinese) · [MCP_TOOLS.md](../MCP_TOOLS.md) (Chinese) · [EVIDENCE_CHAIN.md](../EVIDENCE_CHAIN.md) (Chinese) · [CHANGE_PROOF.md](CHANGE_PROOF.md)
