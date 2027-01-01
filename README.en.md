# AutoAtlas

[中文](README.md) | **English**

> **The trust layer for AI-written code · A language-agnostic codebase compiler.**
>
> Compiles a codebase in any language into a dependency graph, a Quality Passport, and an executable gate; whether AI or a human changed the code, **there is a map to follow and evidence to prove it**.
>
> Slogan: **A map to follow, evidence to prove it.** / Map it. Blueprint it. Prove it.

**Current version: v0.3.0 (Rust core · 7 language adapters · Atlas Studio desktop canvas · quality depth · Auto Rewrite loop · SARIF / MCP / CI templates)**

[![License: Apache 2.0](https://img.shields.io/badge/License-Apache_2.0-blue.svg)](LICENSE)
[![Tests](https://img.shields.io/badge/tests-281%20passed-brightgreen)](#testing)
[![CI](https://github.com/APImonO/AutoAtlas/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/APImonO/AutoAtlas/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/APImonO/AutoAtlas-releases?include_prereleases&label=release)](https://github.com/APImonO/AutoAtlas-releases/releases)

> **Download the Windows preview**: [AutoAtlas-releases](https://github.com/APImonO/AutoAtlas-releases) (CLI + Studio desktop zip, SHA-256 checks)
> Source homepage: <https://github.com/APImonO/AutoAtlas> · Distribution repo: <https://github.com/APImonO/AutoAtlas-releases>
> Launch/outreach: [docs/launch/LAUNCH_PLAN.md](docs/launch/LAUNCH_PLAN.md) (Chinese) · Trust benchmarks: [docs/TRUST_BENCHMARKS.md](docs/TRUST_BENCHMARKS.md) (Chinese) · Evidence chain: [docs/EVIDENCE_CHAIN.md](docs/EVIDENCE_CHAIN.md) (Chinese) · Integrations: [docs/INTEGRATIONS.md](docs/INTEGRATIONS.md) (Chinese) · Architecture: [docs/en/ARCHITECTURE.md](docs/en/ARCHITECTURE.md) · Updates: [docs/en/UPDATES.md](docs/en/UPDATES.md) · Gap ledger: [docs/en/GAP_LIST.md](docs/en/GAP_LIST.md) · License: [Apache-2.0](LICENSE)

- 7 language families integrated: **TypeScript / JavaScript, Python, Java / Kotlin, C / C++, Go, Rust, C#**
- The earlier TypeScript v0.1 prototype is archived under `prototype/ts-v0.1/`, for reference only; it is no longer the main line.

## Install (Windows x64 preview)

**Recommended: Lite install (about 3.5 MB download, installs only the CLI + bundled browser Studio; no desktop shell, no WebView2).** Windows PowerShell 5.1 / PowerShell 7, no administrator required: download → verify SHA-256 against the release's `SHA256SUMS.txt` → extract only after verification passes; installed to `%LOCALAPPDATA%\AutoAtlas`, with `bin` appended to the **User PATH**. **Do not pipe a remote script into `iex`**; save it to a file and run it:

```powershell
Invoke-WebRequest -Uri "https://raw.githubusercontent.com/APImonO/AutoAtlas/main/scripts/install.ps1" -OutFile "$env:TEMP\install-autoatlas.ps1"
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -Lite
```

After installation, open a **new terminal** (so the User PATH takes effect):

```powershell
atlas --version        # atlas 0.3.0
atlas audit .          # current repo → quality verdict (exit 0 pass / 1 blocking / 2 error)
atlas studio . --open  # automatically open the default browser at http://127.0.0.1:4317/ (prints the URL on failure)
```

- `atlas studio . --open`: starts the browser edition of Atlas Studio using the CLI's bundled `ui\` assets and automatically opens the default browser (the current `f05b15c` build includes `--open`). If auto-open fails, the terminal prints a warning and the URL so you can open it manually; an old build reports `unexpected argument '--open'` — run `atlas studio .` and open the printed address manually. Change the port: `atlas studio . --open --port 4320`; without `--open` it still only starts the server and prints the address.
- **The desktop shell is an optional full install**: only without `-Lite` (default full) does it also download and install the CLI + Studio desktop shell (`%LOCALAPPDATA%\AutoAtlas\studio\autoatlas-desktop.exe <project>`, requires the WebView2 Runtime).
- **Auto-update is off by default (optional opt-in)**: add `-AutoUpdate` at the end of the install command (e.g. `... -Lite -AutoUpdate`); only after installation succeeds and `install.json` is written does it register a daily scheduled task for the **current user** (default **09:00** every day, task name `AutoAtlas Auto Update`; `-TaskName` / `-TaskTime` can change these). Registration failure only produces a warning and the install still succeeds (exit 0); registering does not fetch the feed or update immediately. Cancel with: `powershell -NoProfile -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\AutoAtlas\update.ps1" -UnregisterAutoUpdate`. **After `-AutoUpdate` is enabled** that `update.ps1` is copied into the install directory and can be run manually with `-CheckOnly` / `-RegisterAutoUpdate`; without it there is no `update.ps1` in the install directory — run `scripts/update.ps1 -RegisterAutoUpdate` / `-CheckOnly` from the source/release scripts instead. Authoritative details (mechanism, task, limitations, security boundary): [docs/UPDATES.md](docs/UPDATES.md) ([English](docs/en/UPDATES.md)).

> All paths below are relative to the install root `%LOCALAPPDATA%\AutoAtlas` (change it with `-InstallDir`).

| | **Lite (recommended, `-Lite`)** | **Full (default, without `-Lite`)** |
|---|---|---|
| Download size | about **3.5 MB** (CLI zip only, 3.50 MB; contains `atlas.exe` + 5 `ui\` web asset files) | about **19.4 MB** (CLI zip 3.50 MB + Studio zip 15.9 MB) |
| Installed content | `bin\atlas.exe`, `bin\LICENSE.txt`, `bin\README.txt`, `bin\ui\` (5 files: `index.html`, `style.css`, `app.js`, `demo-state.js`, `i18n.js`), `install.json` (`installMode:"lite"`); **no** `studio\` desktop components | everything in Lite + `studio\autoatlas-desktop.exe`, `studio\WebView2Loader.dll`, `studio\LICENSE.txt`, `studio\README.txt`, `studio\ui\` (the same 5 files); `install.json` has `installMode:"full"` |
| Studio | Browser edition: `atlas studio . --open` (modern browser; `--port` changes the port) | Browser edition **or** native desktop window (offline, no address bar) |
| Extra dependencies | None (no WebView2 / desktop shell needed) | Microsoft Edge WebView2 Runtime |
| Best for | Most users who only want audit / evidence / badge / browser Studio | A full install with a standalone desktop window |

- Script parameters: `-Lite`, `-Tag`, `-InstallDir`, `-NoPath`, `-FromDirectory` (offline, still enforces SHA-256), `-SkipCli` / `-SkipStudio` (`-Lite` and `-SkipCli` are mutually exclusive). `install.json`'s `installMode` records `lite` / `full`.
- Want to switch a full install to Lite: rerun the command with `-Lite` — only the CLI zip is fetched and its `ui\` kept; after the new CLI passes verification, the old `studio\` desktop components are removed and `install.json` is rewritten to `"lite"`.
- Install / manual zip / build from source / upgrade & uninstall / troubleshooting: [docs/en/INSTALL.md](docs/en/INSTALL.md)
- 3-minute task-oriented guide (audit → evidence → badge, Studio, AI fix approval flow, `proof`, `link`, MCP, CI): [docs/en/USAGE.md](docs/en/USAGE.md)
- Results and verification summary: [docs/en/RESULTS_SUMMARY.md](docs/en/RESULTS_SUMMARY.md) ｜ Architecture diagram: [docs/assets/autoatlas-architecture.svg](docs/assets/autoatlas-architecture.svg)
- Limitations: Windows x64 **preview**; binaries are unsigned (SmartScreen may warn). **Auto-update is off by default**: only an explicit `-AutoUpdate` (or manually running `scripts/update.ps1 -RegisterAutoUpdate`) registers a daily task for the current user (default 09:00, task name `AutoAtlas Auto Update`; runs only while the user is signed in; no background service/tray, no system-level install, unsigned); registration failure only warns and does not roll back the install. The updater only checks SHA-256 from the same origin — that is not a signature. See [docs/UPDATES.md](docs/UPDATES.md) ([English](docs/en/UPDATES.md)). The install script trusts only the same release's `SHA256SUMS.txt`; if verification fails it will not extract and will not touch an existing install. Automatic browser opening with `--open` is implemented on Windows (the Windows default browser; macOS/Linux use `open` / `xdg-open`, not tested in this preview); if it fails, open the printed URL manually.

---

## Run from source / 5-minute quick start: get your first Quality Passport

> **Entry layer (start here)**: one command `atlas audit .` → `atlas badge` generates a shareable badge → [AI-PR Guardian](docs/AI_PR_GUARDIAN.md) (Chinese) adds an extra gate for Bot-authored PRs.
> After the first build, you can get your first result within 5 minutes; zero configuration, no network. **Old commands, exit codes, and all existing features remain unchanged.**

### 1. Build once (skip if you already have `atlas`)

The first `cargo build --release` may take a few minutes depending on your machine; we keep the Windows PowerShell syntax below (on Linux / macOS replace `.\target\release\atlas.exe` with `./target/release/atlas`).

```powershell
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
cargo build --release
```

### 2. One command: `atlas audit .`

```powershell
.\target\release\atlas.exe audit .
# if atlas is already on PATH you can shorten this to: atlas audit .
```

`audit [PATH] [--json]` reuses the Gate's static assessment (by default it does not run `commands`, does not import external SARIF, and respects an existing baseline); a single run prints a compact summary and writes `.autoatlas/` artifacts.

```text
# Output shape (illustrative; actual numbers depend on the run)
AutoAtlas Audit — <repo>
Verdict: BLOCKED
blocking: N  advisory: N  cycles: N  boundary: N  unresolved: N  languages: N
```

| Exit code | Meaning |
|---|---|
| `0` | `PASS` or `PASS_WITH_ADVISORY` (passing; advisories allowed) |
| `1` | `BLOCKED` or `UNKNOWN` (blocked / fail closed; CI should treat this as failure) |
| `2` | Usage / execution error (details on stderr) |

The example repository deliberately contains circular dependencies and boundary violations: `.\target\release\atlas.exe audit examples/polyglot-demo` is expected to report `BLOCKED` with exit code `1`; a clean repository with no blocking findings exits `0`. In PowerShell, use `$LASTEXITCODE` to inspect the exit code of the previous native command. For machine-readable output add `--json`: stdout is a single compact JSON object (`kind: "autoatlas.audit"`), and the exit code still follows the verdict (`BLOCKED` → `1`).

### 3. Generate a shareable badge

```powershell
.\target\release\atlas.exe badge . --out docs/badge.svg
```

- Deterministic shields-style SVG: left segment `AutoAtlas`, right segment `<VERDICT> · <N> blocking`, colored by verdict (PASS green / PASS_WITH_ADVISORY amber / BLOCKED red / UNKNOWN grey); rendered locally, no network, no timestamps or random ids — identical input produces byte-stable output.
- Without `--out` the SVG goes to stdout; with `--out` parent directories are created automatically and stdout stays empty. **`badge` is a renderer: a successful write exits `0` (even when the verdict is BLOCKED), usage / execution errors exit `2` — for gating, look at the exit codes of `audit` / `gate`, not `badge`.**
- To re-render from an existing summary: `atlas audit . --json | atlas badge --from-json - --out docs/badge.svg`; `--from-json` also accepts a `.autoatlas/assessment.json` file, and detects **UTF-8 (with or without BOM) or BOM-marked UTF-16LE/BE** from the input bytes (it never guesses; no BOM means UTF-8). Windows PowerShell 5.1's `>` writes a UTF-16LE BOM, so `atlas audit . --json > audit.json; atlas badge --from-json audit.json --out docs/badge.svg` also works directly (`audit` exiting 1 on BLOCKED is expected).
- Commit the generated file to your repository and reference it in your README: `![AutoAtlas quality](docs/badge.svg)`. **This repository does not currently commit `docs/badge.svg`, and there is no online badge service**; the above is only a usage example.

### 4. What to read first: entry layer / trust layer / depth layer

| Layer | What it is | Where to start |
|---|---|---|
| **Entry layer** (start here) | `atlas audit` / `atlas badge`, AI-PR Guardian, `action.yml` | This section; [docs/AI_PR_GUARDIAN.md](docs/AI_PR_GUARDIAN.md) (Chinese); [docs/CI_AND_IDE.md](docs/CI_AND_IDE.md) (Chinese) |
| **Trust layer** (why it is trustworthy) | Language-agnostic IR and 7 adapters, Gate exit codes 0/1/2, Quality Passport, baseline, SARIF, structure policy, Trust Guard, `verification.strict` | The [CLI](#cli) table and "Quality rules" below; [docs/QUALITY_GATES.md](docs/QUALITY_GATES.md) (Chinese); [docs/STRUCTURE_POLICY.md](docs/STRUCTURE_POLICY.md) (Chinese) |
| **Depth layer** (as needed) | Atlas Studio canvas, Auto Rewrite loop, task cards / prompts, MCP, `atlas link`, Tauri desktop app | [docs/AUTO_REWRITE.md](docs/AUTO_REWRITE.md) (Chinese); [studio/README.md](studio/README.md) (Chinese); [desktop/README.md](desktop/README.md) (Chinese); [docs/MCP_TOOLS.md](docs/MCP_TOOLS.md) (Chinese); [docs/ATLAS_LINK.md](docs/ATLAS_LINK.md) (Chinese) |

**Plans and roadmap**: [plan.md](plan.md) (Chinese) (entry-layer T0 implementation plan) · [PROJECT_MASTER_PLAN.md](PROJECT_MASTER_PLAN.md) (Chinese) (overall project plan) · [docs/GAP_ANALYSIS_AND_PLAN.md](docs/GAP_ANALYSIS_AND_PLAN.md) (Chinese) (long-term gap ledger) · [CORE_GAP_AND_COMPLETION_PLAN.md](CORE_GAP_AND_COMPLETION_PLAN.md) (Chinese) (core gap list).

> **Verification status (honest disclosure)**: `audit` / `badge` are new entry points added in this round (implementation in `src/audit.rs` / `src/badge.rs`, tests in `tests/audit.rs` / `tests/badge.rs`). At the time of writing they were exercised with an isolated debug build of the current source: `audit examples/polyglot-demo` → `BLOCKED` / exit 1; a clean temporary repository → `PASS` / exit 0; two `badge --out` runs produced the same SHA-256; `--from-json` worked (including the stdin pipeline and a UTF-16LE BOM file written by PowerShell 5.1 `>`); `cargo test --test audit --test badge` passed 24 tests (10 + 14). For the full `cargo test`, rely on the current actual run (the 144 in the "Tests" section below is a historical record from older text and was not changed in this round). The usage on this page reflects the CLI contract and the runs above; **this round was not tested on a GitHub-hosted runner**. AI-PR Guardian is only an example workflow, locally checked with YAML parsing and structural assertions only (⚠ see [docs/AI_PR_GUARDIAN.md](docs/AI_PR_GUARDIAN.md) §8 (Chinese)); you need to generate the badge yourself — no SVG is committed to this repository yet.

---

## Quick start (Windows PowerShell)

```powershell
cd D:\Project\repository\AutoAtlas

# Rust toolchain lives in %USERPROFILE%\.cargo\bin; the Windows GNU target also needs MinGW's dlltool/gcc (WinLibs was installed via winget on this machine)
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
cargo build --release

.\target\release\atlas.exe --help
```

## Desktop (Tauri v2) — recommended entry point

```powershell
# build the desktop shell first (separate crate, reuses the same Studio server)
cargo build --manifest-path desktop/Cargo.toml
cargo run --manifest-path desktop/Cargo.toml -- examples/polyglot-demo
# or run directly: desktop\target\debug\autoatlas-desktop.exe [projectRoot]
```

- Native borderless window (1600×1000, minimum 1280×760, WebView2 runtime): **drag the window by an empty area of the top bar**, double-click to maximize; self-drawn minimize / maximize / close buttons at top right. Window controls only show in desktop mode; the browser edition still works.
- **File open and manual editing**: click a file name in the Project tree / a file chip / `Ctrl+P` quick open → editable code tab in the center (line numbers, dirty dot, `Ctrl+S` save, confirm when closing unsaved changes). Backend `GET /api/file?path=…` / `POST /api/file` (read-only UTF-8 text, ≤2 MiB, only existing files under the project root; rejects `..` / absolute paths / `.git` / `node_modules`); **saving uses `baseHash` optimistic locking: if the file on disk changed externally → 409 conflict dialog (cancel / reload disk version / overwrite with mine); the previous version is backed up before every overwrite (20 per file), and historical versions can be restored**.
- **Menu bar**: File / Edit / View / Build / Window (desktop only) / Help, including Ctrl+P, Ctrl+S, Alt+1/2/3, edit undo/redo, panel toggles, window controls, About v0.3.0.
- **Left/right sidebars**: drag the splitter to resize (remembered in localStorage, double-click to reset, keyboard fine-tuning); Project tree with refresh / expand all and active/open highlighting; vertical rail icons for active/collapse; collapsible Problems.
- **Draggable floating dialogs**: all dialogs (rename / extract / help / unsaved / about) and the quick-open panel can be dragged by their header, clamped within the viewport, and double-clicked to reset, without hijacking inputs or buttons.
- Desktop details: [desktop/README.md](desktop/README.md) (Chinese) ｜ UI operations / shortcuts / API: [studio/README.md](studio/README.md) (Chinese) ｜ **Overall project improvement plan: [PROJECT_MASTER_PLAN.md](PROJECT_MASTER_PLAN.md)** (Chinese) ｜ Core gap list: [CORE_GAP_AND_COMPLETION_PLAN.md](CORE_GAP_AND_COMPLETION_PLAN.md) (Chinese) ｜ Long-term gap ledger: [docs/GAP_ANALYSIS_AND_PLAN.md](docs/GAP_ANALYSIS_AND_PLAN.md) (Chinese).

**Current desktop/editor boundaries**: no MSI/NSIS installer / code signing / auto-update enabled by default / single-instance yet; auto-update is an **optional** per-user daily scheduled task (`install.ps1 -AutoUpdate` or `scripts/update.ps1 -RegisterAutoUpdate`, off by default, see [docs/UPDATES.md](docs/UPDATES.md)), not a built-in Tauri updater in the desktop app; the desktop release has not been built separately (debug has been tested); no native "open folder / recent projects" dialog (at startup pass a CLI argument or set `AUTOATLAS_PROJECT_ROOT`); the editor is a lightweight textarea (no syntax highlighting / multi-cursor / find-and-replace; save conflicts use a hash + 409 dialog, but there is no watcher / auto-reload / draft autosave / crash recovery / three-way merge); floating-window positions persist only for the current session; the local API has Host/Origin/JSON/4MB-body guards, but no token authentication yet.

Demo repository (TS, Python, Java/Kotlin, and C++ in one repository):

```powershell
.\target\release\atlas.exe analyze examples/polyglot-demo
.\target\release\atlas.exe assess  examples/polyglot-demo
.\target\release\atlas.exe gate    examples/polyglot-demo --quiet    # exit 1 → BLOCKED

.\target\release\atlas.exe prompt examples/polyglot-demo `
  --module python/app/billing --id T-demo `
  --goal "Break the billing/auth boundary and the invoice/order cycle without changing public APIs"
```

Assessment result of the demo repository (measured on v0.2.0):

```
Verdict: BLOCKED · 8 blocking · 1 advisory
✗ cycles   ts/billing/invoice.ts ↔ ts/orders/order.ts
✗ cycles   python/app/billing/invoice.py ↔ python/app/orders/order.py
✗ cycles   java/src/main/java/com/acme/billing/Invoice.java ↔ .../orders/Order.java
✗ cycles   cpp/src/billing/invoice.hpp ↔ cpp/src/orders/order.hpp
✗ boundary billing → auth in each of the 4 languages (one boundary rule, language-agnostic)
! largeFile python/app/legacy/giant.py 411 lines (limit 400)
unresolvedImport = pass
```

---

## CLI

| Command | Purpose |
|---|---|
| `atlas init [path] [--force]` | Generate `.autoatlas/quality.yaml` |
| `atlas analyze [path] [--json]` | Scan the repository → `project.map.json`, `dependency.graph.json`, `report.md` |
| `atlas assess [path] [--no-baseline] [--json] [--run-commands] [--sarif <file>]...` | Quality Passport → `assessment.json`, `passport.md`, `assessment.sarif` |
| `atlas gate [path] [--no-baseline] [--quiet] [--run-commands] [--sarif <file>]...` | CI gate: `0` pass (advisories allowed) / `1` BLOCKED or UNKNOWN / `2` execution error |
| `atlas audit [path] [--json]` | **Zero-config entry point**: one static assessment gives a compact summary (Verdict, blocking / advisory, cycles, boundary, unresolved, languages); `--json` emits a single `autoatlas.audit` JSON object; exit codes match gate (`0` pass / `1` BLOCKED·UNKNOWN / `2` error) |
| `atlas badge [path] [--out <file>] [--from-json <file>]` | **Shareable badge**: deterministic shields-style SVG (verdict color + blocking count); stdout by default, `--out` writes a file, `--from-json` accepts `audit --json` / `assessment.json` (`-` reads stdin; UTF-8 with optional BOM, or BOM-marked UTF-16LE/BE); successful render exits `0` (not a gate), errors exit `2` |
| `atlas evidence [path] [--json] [--out <file>] [--run <id>]` | **Evidence-chain projection (A3, read-only)**: reads existing `.autoatlas/assessment.json` + `project.map.json` (+ optional `runs/<id>/run.json`) and produces `autoatlas.evidence` v1: module → finding → evidence event; missing data goes into `gaps`; never runs agents/commands and never writes the assessment; successful output exits `0` (even when BLOCKED), missing/broken artifacts exit `2`; see [docs/EVIDENCE_CHAIN.md](docs/EVIDENCE_CHAIN.md) (Chinese) |
| `atlas prompt [path] --goal "..." --module <module>` | Auto-generate a task card + prompt; also supports `--scope <glob>`, `--id`, `--max-context-chars`, `--print` |
| `atlas fix-prompt [path] [--id <id>] [--print] [--run-commands] [--sarif <file>]...` | Turn current blocking findings into a fix prompt with a BLOCKERS list (can opt in to command/SARIF blockers; command-only blockers with no file still cannot produce a scope) |
| `atlas rewrite [path] --agent-cmd <cmd> [--task <id>] [--max-attempts 3] [--timeout-secs 600] [--in-place] [--run-commands] [--sarif <file>]... [--allow-out-of-scope] [--max-total-seconds 1800] [--max-changed-files 50] [--id <id>] [--json]` | **Auto Rewrite loop**: Gate → Fix Prompt → Agent (stdin) → re-verify → feedback retry; isolated working copy by default, `--in-place` snapshots + rolls back on failure; **Trust Guard**: policy/baseline tamper protection, SCOPE enforcement, wall-clock/file-count budgets; `--sarif` inputs are snapshotted so the agent cannot weaken the gate |
| `atlas auto-prompt [path] [--id <id>] [--json] [--write]` / `--apply <id> --expect-hash <hash> --yes` | **C1/C2 evidence-driven prompt draft**: generates a deterministic fix prompt from read-only evidence (no LLM, no agent run); prints only by default; `--write` writes only `.autoatlas/auto/prompts/<id>.{md,json}`; only `--apply --expect-hash --yes` copies it to the active `.autoatlas/prompts/<id>.md` (evidence change → stale, refused) |
| `atlas auto-rewrite [path] --approve <id>:<hash> --agent-cmd <cmd> ...` | **C4 approval-gated auto-rewrite**: requires an explicit `--approve ID:HASH` that matches the current draft and the applied active prompt; always isolated, no in-place / out-of-scope, max-attempts 1..5 (default 2), total wall time ≤3600s (default 900), changed files ≤200 (default 20); only `--run-commands` runs commands; failure / missing approval exits 2 without starting an agent; CI must not call it |
| `atlas proof [path] [--run <id>] [--json] [--out <file>]` | **Change Proof MVP**: read-only projection of the recorded facts of one rewrite run into `autoatlas.change_proof` (run status/verdict/before-after snapshots/changed files/SCOPE/budget/commands/evidence gaps/prompt and artifact sha256/limitations); deterministic `proofHash = sha256(canonical-json(body without proofHash))`; `verified` is true only if all five recorded gates pass (missing → false + reason, never inferred); `--out` writes atomically; a report is not a gate (false still exits 0); never alters artifacts or re-runs verification |
| `atlas proof verify <file> [--json]` | Offline **self-verification** of a proof's structure / internal consistency / proofHash: valid exits 0 / tampered or invalid exits 1 / unreadable or usage error exits 2; **self-integrity only (guards against accidental modification) — not a signature, not provenance, and not a re-execution of verification** |
| `atlas mcp [--root <path>]` | stdio MCP server: project map / dependency graph / Quality Passport / run gate / generate task and fix prompts |
| `atlas studio [path] [--port 4317]` | Start local Atlas Studio: JetBrains-style graphical UI (http://127.0.0.1:4317/) |
| `atlas link [path] [--dry-run] [--check] [--root DIR] [--json]` | **Auto Link CLI**: write/update the managed block in `AGENTS.md` / `CLAUDE.md` / `.cursor/rules/autoatlas.mdc` (bytes outside the block preserved, BOM/UTF-16/CRLF preserved, idempotent, all-or-nothing; `--check` exits 1 when a change is needed; `--dry-run` writes nothing) |
| `atlas baseline set [path]` | Freeze the fingerprints of the current findings as the baseline |
| `atlas baseline status [path]` | Show the baseline count |
| `atlas version` | Version |

> Exit codes (gate-type commands `audit` / `gate`): `0` = pass (advisories allowed); `1` = policy blocking or `UNKNOWN` (fail closed); `2` = usage / execution error. `badge` is a renderer: a successful write exits `0` (even when BLOCKED), errors exit `2` — do not use it as a gate; `atlas link --check` exits `1` when a change is needed (see the table above).

---

## Atlas Studio (graphical structure refactoring, JetBrains New UI style)

```powershell
.\target\release\atlas.exe studio examples/polyglot-demo --port 4317
# open http://127.0.0.1:4317/ in a browser
```

- UI: JetBrains New UI dark IDE style — top menu/toolbar, left and right tool window rails, Project tool window, editor tabs, central architecture canvas, right-side Inspector / Atlas assistant panel, bottom status bar and Problems.
- Perform graphical operations on the canvas → produce StudioOps → click "Compile Plan" → `POST /api/compile` → returns a StructurePlan (tasks / warnings) + a Prompt for each task; you can preview the full prompt and copy it.
- Supported StudioOps:
  - `forbidEdge` / `allowEdge` (select a module then click the target module; **at compile time `.autoatlas/structure-policy.yaml` is persisted and takes effect in the Gate**)
  - `moveFile` (expand a module and drag a file chip onto another module card → task)
  - `renameModule` (rename a module → task)
  - `extractModule` (multi-select files → extract into a new module → task)
  - `lockContract` (**locks the current content SHA-256 of a module's files**; changed/missing files → `boundary` finding)
- Backend API: `GET /api/state` (projectMap + assessment + config), `POST /api/compile` (ops → plan+prompts+policy report), `POST /api/rewrite` (execute rewrite from Studio), `GET/POST /api/file`, `GET /api/health`; static assets come from `studio/`.
- Compile previews write `.autoatlas/structure-plan.json`, `.autoatlas/prompts/Txx.md`, `.autoatlas/tasks/Txx.yaml`, and for policy operations `.autoatlas/structure-policy.yaml`.
- **The Studio canvas itself does not edit code directly**; "Execute Rewrite" can invoke `atlas rewrite` to drive an external agent (and re-verify through the Gate).
- **R2a structure policy** (authoritative doc: [docs/STRUCTURE_POLICY.md](docs/STRUCTURE_POLICY.md) (Chinese)):
  - `forbidEdge(from,to)`: any Internal import from module `from` to module `to` → `ruleId=boundary`, `Forbidden edge violation`; the rule is persisted even without existing dependencies, for future use.
  - `allowEdge(from,to)`: module-pair-level global exception; can allow `quality.yaml` glob boundaries and policy forbids (but does not exempt cycles / lock).
  - `lockContract(module)`: records the SHA-256 of every source file in the module (a content lock, not an API symbol lock); afterwards any file hash change/missing file → `ruleId=boundary`, `Locked contract changed`. Running `lockContract` again refreshes the lock; there is no unlock op (delete the yaml entry by hand).
  - `load_config` merges `quality.yaml` boundaries + structure policy; `assess`/`gate` enforce them uniformly; `compile_value` returns a `policy` report (changed / counts / warnings).
  - Limitations: a lock prevents `atlas rewrite` from automatically editing that module; `rename/move/extract` do not migrate existing rules; an allowed module pair takes precedence over global rules; see the docs.

---

## v0.2 actual implementation (language-agnostic core)

### Core IR (not tied to any language)

- `ImportKind`: `internal / package / builtin / system / unresolved`
- `SourceFile`, `ModuleInfo`, `ProjectMap`, `DependencyGraph`
- `Finding` (fingerprint / evidence / freshness / blocking), `GateSummary`, `DimensionSummary`
- `Assessment` (Verdict, metrics, findings, unknowns, provenance)
- `LanguageCoverage`: each language's adapter, file count, capability matrix, checks done / not done

JSON output uses camelCase fields (Schema v0.2).

### Multi-language adapters (`src/adapters/`)

The `LanguageAdapter` trait is deliberately small:

```rust
trait LanguageAdapter {
    fn id(&self) -> &'static str;
    fn display_name(&self) -> &'static str;
    fn extensions(&self) -> &'static [&'static str];
    fn capabilities(&self) -> Capabilities;
    fn analyze(&self, path: &str, text: &str) -> ParsedFile;
    fn resolve(&self, from: &str, raw: &RawImport, view: &ProjectView) -> ResolvedSpec;
}
```

Adding a language only requires registering an adapter; the core graph, cycle detection, boundaries, Finding, Passport, and Prompt do not change.

| Adapter | Languages | Imports currently parsed | Parsing approach |
|---|---|---|---|
| `typescript` | TS / TSX / JS / JSX / MJS / CJS | `import ... from`, `export ... from`, `require()`, dynamic `import()` | Lightweight static extraction + relative path and extension resolution |
| `python` | `.py` / `.pyi` | `import x, y`, `from a.b import c`, relative import `from .x import y` | Dotted module index built from source paths; common stdlib classified as builtin |
| `jvm` | `.java` / `.kt` / `.kts` | `import a.b.C`, `import static`, `package` declarations | Approximate FQN index (`package + file name → class`); Java/Kotlin stdlib classified as builtin |
| `clike` | `.c` `.h` `.cc` `.cpp` `.cxx` `.hpp` `.hh` `.hxx` | `#include "..."`, `#include <...>` | Relative path / repository suffix matching; unresolved angle-bracket headers treated as system |
| `go` | `.go` | `import "x"`, aliased / dot / blank imports, grouped `import (...)` | go.mod module prefix → directory package files; first segment without a dot → stdlib; with a dot → external package |
| `rust` | `.rs` | `use crate/self/super::...`, grouped use-trees, glob, `mod foo;` | Cargo `src/foo.rs` / `src/foo/mod.rs` layout mapping; std/core/alloc → builtin |
| `csharp` | `.cs` | `using`, `using static`, `global using`, aliases; `namespace` | namespace → .cs mapping; `System.*` → builtin |
| Not yet included | Ruby, PHP, Swift ... | — | The language-agnostic core is ready; adapters are not implemented yet |

**Current capability matrix for all adapters**: `imports = true`; `exports = false`, `complexity = false`, `package_graph = false` (declared honestly in `languageCoverage` of `project.map.json`).

**TypeScript aliases (R3 prerequisite)**: the `typescript` adapter reads the nearest `tsconfig.json` / `jsconfig.json` for each source file and resolves `compilerOptions.baseUrl` + `paths` (single `*` wildcard, exact, multiple candidates, JSONC comments/trailing commas); a match whose target is missing → `Unresolved` instead of silently treating it as `Package`. It does not parse `extends` / project references / package exports; when `baseUrl` misses, the original rules still apply. Tests: `tests/tsconfig_alias.rs` 7 items + demo `examples/tsconfig-alias-demo/`.

### Quality rules (enforced uniformly for all integrated languages)

| ruleId | Dimension | Default gate | What it checks |
|---|---|---|---|
| `cycles` | architecture | block | File-level circular dependencies (Tarjan SCC) |
| `boundary` | architecture | block | Internal imports in any language violating `architecture.boundaries` (glob → target glob) |
| `unresolvedImport` | correctness | block | Imports the adapter classifies as unresolved |
| `largeFile` | architecture | warn | File line count above the threshold |
| `secret` | security | block | Hard-coded secret patterns (output never contains plaintext) |
| `moduleWithoutTests` | test-strength | off | Module has no test files (can be enabled manually) |

- **Verdict**: `PASS` / `PASS_WITH_ADVISORY` / `BLOCKED` / `UNKNOWN`.
- **Baseline**: after `atlas baseline set`, existing findings are marked `existing` and do not block; `--no-baseline` makes them blocking again.
- **Assessment**: the eight `dimensions` honestly report `checked / partial / not_run`; `unknowns` states what was not tested.
- **Determinism**: re-running on the same repo / config produces stable fingerprints and verdicts (covered by tests).
- Config example: `examples/polyglot-demo/.autoatlas/quality.yaml` (one `**/billing/** → **/auth/**` rule hits 4 languages at once).

### Auto Prompt

- Select targets with `--module <path|unique short name>` or `--scope <glob>`.
- Context order: **scope target files → direct internal dependencies → related tests → importers**; line-numbered; bounded by the `--max-context-chars` total budget.
- Auto-injected: general invariants + all boundary rules from config + verify commands generated from `package.json` scripts + `atlas gate .`.
- Artifacts: `.autoatlas/tasks/<id>.yaml`, `.autoatlas/prompts/<id>.md`, `.autoatlas/prompts/<id>.context.json`.
- Prompt skeleton: `ROLE / TASK / SCOPE / READ / INVARIANTS / DONE WHEN / FORBIDDEN / OUTPUT`.

---

## v0.2.1 additions: closing the loop and connecting things

### Gate → Fix Prompt

- `atlas fix-prompt` reads the **blocking findings** of the current assessment and auto-generates a fix prompt with a `BLOCKERS:` list: scope covers the finding files, all files of a cycle, and the target files of a boundary; context is still sliced by the dependency graph.
- If the gate is already green or findings are frozen by the baseline → generation is refused (`No blocking findings — nothing to fix.`).
- Demo: `atlas fix-prompt examples/polyglot-demo --id T-fix-demo` (8 blockers → 13 scope files).

### SARIF 2.1.0

- Every `assess` / `gate` writes `.autoatlas/assessment.sarif`.
- Mapping: blocking → `error`; advisory with critical/high → `warning`; the rest → `note`.
- Each result carries `ruleId`, `locations`, `partialFingerprints["autoatlas/v1"]`, `properties.evidence` / `remediation`.
- Any CI / IDE that supports SARIF can consume it; GitHub Code Scanning upload is not wired up yet.

### MCP stdio server

- `atlas mcp --root <repo>`: newline-delimited JSON-RPC 2.0, supporting `initialize` / `ping` / `tools/list` / `tools/call`.
- 6 tools: `atlas_get_project_map`, `atlas_get_dependency_graph`, `atlas_get_quality_passport`, `atlas_run_gate`, `atlas_generate_task_prompt`, `atlas_generate_fix_prompt`.
- Generic client configuration example: `examples/mcp-config.json` (change command/args to your paths).
- Integration-tested over raw stdio JSON-RPC; **not yet tested in a specific harness client**.

---

## Auto Rewrite: Gate → Fix Prompt → Agent → re-verify → retry (the core loop)

```powershell
# 1) isolated by default: runs in a copy at .autoatlas/runs/<id>/workspace; the original project is untouched
.\target\release\atlas.exe rewrite . --id fix-demo `
  --agent-cmd "<your coding-agent CLI: reads the prompt from stdin and edits files in cwd>" --max-attempts 3

# 2) write verified changes directly into the original project; snapshots first, restores automatically on failure/exception
.\target\release\atlas.exe rewrite . --agent-cmd "<...>" --in-place

# 3) execute a task generated by Studio / prompt (the first prompt reads .autoatlas/prompts/<ID>.md)
.\target\release\atlas.exe rewrite . --task T01 --agent-cmd "<...>"
```

- **Loop**: initial check (analyze + assess) → generate/read Prompt → write the full prompt to agent stdin, cwd=workspace (injecting `ATLAS_RUN_ID` / `ATLAS_ATTEMPT` / `ATLAS_PROMPT_FILE` / `ATLAS_REWRITE=1`) → capture stdout/stderr → re-run analyze + assess → success requires `verdict` not BLOCKED/UNKNOWN and `blockingCount==0`; otherwise regenerate the Fix Prompt from the **latest blockers** and retry (3 attempts by default).
- **Isolation and rollback**: by default copies to `.autoatlas/runs/<run-id>/workspace` (skipping target/.git/node_modules etc.), keeps the workspace on success and reports changed files; `--in-place` first snapshots to `runs/<id>/backup`, keeps changes and backup on success, and on failure/exception restores changed/deleted/new files and re-verifies, `restored:true`. Reusing an `--id` is refused.
- **Trust Guard (R1 + R2)**: each round compares hashes of `.autoatlas/quality.yaml` / `.autoatlas/baseline.json` / **`.autoatlas/structure-policy.yaml`**; if the agent tampers with, deletes, or creates one of them → **violation**, and the in-memory trusted Config/baseline is used for re-assessment; isolated copies and in-place snapshots/restores also cover the structure policy; prompt `SCOPE` is enforced (out-of-scope is a violation by default; `--allow-out-of-scope` downgrades it to a warning); total budgets `--max-total-seconds` (default 1800, 0 disables) and `--max-changed-files` (default 50, 0 disables). On `status: violation | budget_exceeded` it exits 1 — **even if `finalVerdict` is PASS it is not accepted** (consumers must rely on status/exitCode).
- **Artifacts**: `attempt-NN.prompt.md` (the exact stdin text), `attempt-NN.log`, `run.json` (status/mode/attempts/finalVerdict/changedFiles/restored; R1 added `scope` / `outOfScopeFiles` / `policyViolations` / `allowOutOfScope` / `budget` / `stopReason` / `totalDurationMs`), `summary.md` (violations show NOT ACCEPTED); `--json` prints run.json.
- **Exit codes**: `0` passed or already_green; `1` exhausted / violation / budget_exceeded; `2` argument / IO / internal error. An already-green repo does not invoke the agent.
- **Agent contract**: any CLI agent works; the runner appends an `AUTO-REWRITE RUNNER CONTRACT` to the prompt telling it to edit files in cwd directly (overriding the diff-only output request of the original Fix Prompt); the original text is preserved in the prompt file.
- **Real LLM / real agents (Claude Code / Codex etc.) have not been tested yet**; the loop is tested with a Node fake agent (27 items). There is no built-in model call, no git worktree/commit/PR, no token/model cost budget, and no strong sandbox; `--timeout-secs` limits only a single agent run (there is a separate `--max-total-seconds` total budget, but it does not preempt an in-flight verification); a successful isolated copy needs manual review before applying; `--in-place` changes in skipped heavy directories / symlinks are not backed up, and hard kills / power loss cannot be rolled back automatically; Trust Guard is post-hoc detection, not an OS sandbox (it cannot see changes in skipped directories or outside the repo). See [docs/AUTO_REWRITE.md](docs/AUTO_REWRITE.md) (Chinese).
- **R1 manual test (lead, 2026-12-31)**: a fake agent fixed the cycle but disabled the `cycles` gate → `status=violation`, `policyViolations=.autoatlas/quality.yaml`, `stopReason=policy_tamper+scope_violation`, exit 1, original project policy unchanged; summary NOT ACCEPTED.
- **R2b Studio "Execute Rewrite"**: click **Execute Rewrite** in the prompt tab header (or Build menu → "Execute Rewrite…") → draggable dialog: enter the agent command, choose "isolated (default)" or "rewrite the original project directly (in-place)", maxAttempts (1–20), optionally run `quality.yaml` external commands at the same time → `POST /api/rewrite` waits synchronously → the result panel shows the status badge, exitCode, attempts, finalVerdict/finalBlocking, changedFiles, policyViolations/outOfScopeFiles, budget/stopReason, runDir and summary. In-place mode requires saving/closing dirty files first and confirming a warning; state reloads automatically when done; a successful isolated run is not merged into the source project automatically. While running, the dialog cannot be cancelled or closed; 409 = a run already exists. Limitations: synchronous blocking with no streaming, no cancellation, only some options exposed, agent command is a plain-text shell (no built-in/validated agent).

---

## R3: Gate truth + entry-point consistency + plan versioning + file-save reliability (2026-12-31; currently 281 tests in total)

### Gate tells the truth: `verification.strict`

`.autoatlas/quality.yaml` can contain:

```yaml
verification:
  strict: true            # default false = legacy verdict compatibility
commands:
  - id: unit-tests
    command: "npm test"
    required: true        # only required commands count as required evidence
    timeoutSecs: 300
```

- **Default `strict: false`**: the old verdict / exit codes are completely unchanged (compatible).
- **`strict: true`** truth table (priority top to bottom): `blocking>0 → BLOCKED`; `sourceFiles==0 → UNKNOWN`; **required evidence incomplete → UNKNOWN**; otherwise findings → `PASS_WITH_ADVISORY`, else `PASS`.
- required evidence = ids of `commands` with `required: true`; `evidenceComplete` is true only when required is non-empty and all required ids appear in `executedChecks`; a required failure/timeout still counts as "tested", but its finding makes the verdict BLOCKED; only optional commands or no commands → `evidenceComplete=false` → UNKNOWN under strict.
- New `Assessment.verification` fields: `strict / requiredCommands / executedRequired / missingRequired / evidenceComplete / reasons`; under strict, missing evidence also puts reasons into `unknowns`; `passport.md` has a `## Verification` section; the existing `atlas gate` UNKNOWN→exit 1 applies automatically.
- Example: strict, required=unit; without `--run-commands` → `UNKNOWN`/exit 1; with `--run-commands` → `PASS`/exit 0 (lead tested).
- **Limitations**: only command gates count as required evidence; dimensions are still the old checked/partial/not_run (the five-state model is not implemented); SARIF/coverage/mutation do not count toward coverage; a `true` command also satisfies evidence — the config is trusted. Docs: [docs/QUALITY_GATES.md](docs/QUALITY_GATES.md) (Chinese).

### Entry-point consistency (runCommands / sarif / strict)

| Entry point | runCommands | sarif | Notes |
|---|---|---|---|
| `atlas assess` / `gate` | `--run-commands` | `--sarif` ×N | relative to cwd |
| `atlas fix-prompt` | new `--run-commands` | new `--sarif` ×N | blockers may include command/SARIF; command-only with no file → still exits 2, scope is not invented; strict UNKNOWN reports the gap |
| MCP `get_quality_passport` / `run_gate` / `generate_fix_prompt` | `runCommands` bool | `sarifFiles` string[] | resolved relative to root → absolute; gate additionally returns `verification`, `unknowns` |
| Studio `GET /api/state` | `?runCommands=1` | `?sarif=<rel>` ×N | static by default; `state_value(root)` remains the default; new `state_value_with_options` |
| Studio `POST /api/rewrite` | `runCommands` | `sarifFiles` | `sarifFiles` relative to root; the UI sends only fields it already has |
| `atlas rewrite` | `--run-commands` | **new `--sarif` ×N** | relative to cwd; input bytes are read into memory before the agent and snapshotted to `runs/<id>/inputs/`; the agent changing the original reports/inputs cannot weaken the gate; missing files exit 2 up front |

- Details, path resolution, limitations: [docs/ENTRY_CONSISTENCY.md](docs/ENTRY_CONSISTENCY.md) (Chinese). **The Studio UI has no state-level runCommands switch yet** (API/helper is opt-in); under strict, a clean tree without that option is UNKNOWN by design.

### Plan versioning (S2-05)

- `StructurePlan` gains **`planHash`** (64 hex SHA-256; material = schemaVersion + ops + tasks + warnings + summary + baseCommit; no timestamps/prompts) and **`baseCommit`** (full HEAD when git is available; omitted without git).
- Studio compile archives: `.autoatlas/structure-plans/<hash>.json` + `<hash>/prompts/Txx.md` + `<hash>/tasks/Txx.yaml` (immutable; old hashes are never overwritten); the latest `.autoatlas/structure-plan.json` / `.autoatlas/prompts` are still kept for compatibility (old latest is overwritten by new compiles); `.autoatlas/structure-plans/index.json` is a deduplicated index.
- Compiling the same ops again gives the same hash with no duplicate archives or index entries; different ops or a new commit → new hash, old archive kept. `dependsOn` is now explicitly sorted and deduplicated; DAG semantics are still only scope intersection (no module-level dependencies yet).
- **Limitations**: no `--plan` selector / old archived tasks cannot be replayed with one command (rewrite still reads the latest prompt); without git there is no commit binding; op order is part of the hash; no GC/signing/concurrency lock. See [docs/PLAN_VERSIONING.md](docs/PLAN_VERSIONING.md) (Chinese).

### File-save reliability (S3-04, 2026-12-31)

- `GET /api/file` returns `hash` (SHA-256 of the file bytes); `POST /api/file` accepts `baseHash`: if the on-disk hash does not match → **HTTP 409** `{code:"conflict", currentHash, currentContent, bytes, error}`, no write and no backup; success returns `{hash, backup, unchanged}`.
- Studio saves automatically include baseHash; on 409 a draggable conflict dialog offers: **Cancel** (keep the local dirty buffer) / **Reload disk version** / **Overwrite with mine** (retries with currentHash; a second 409 does not auto-loop); success updates savedHash and shows a toast that the previous version was backed up.
- Before writing, the previous version is backed up to `.autoatlas/backups/files/<rel>/<timestamp>-<ns>-<NN>.bak` (the latest 20 per file are kept); editor toolbar "Version history" → list → restore an old version (the current version is backed up first, so restoring is reversible; confirm when dirty); API: `GET /api/file/history?path=`, `POST /api/file/restore {path, backup}`.
- Tests: `tests/file_safety.rs` 7 (hash / save with correct baseHash + backup / stale 409 returns full disk state / identical content no-op / legacy save without baseHash / reversible history+restore / path checks / 20-version cap); lead HTTP manual tests: stale → 409 conflict/hash len 64/disk unchanged; good save 200 + backup; history 1; restore 200 restoredFrom; `atlas link` dry-run/check/write tested separately.
- Real UI E2E 33/33 (real 409 + cancel/reload/overwrite + history restore + dirty confirm); stub 66/66; old regression flow 165, file-flow 97, final-reg 22, polish 147, tauri 21, rewrite-flow 80, rewrite-e2e 38, offline 16 all passed. Screenshots `studio/screenshots/24-conflict-dialog.png`…`27-history-restored.png`.
- **Limitations**: detection happens only on save (no watcher / auto-reload); no draft autosave / crash recovery / search-and-replace; no diff / three-way merge; overwrite has no second confirmation; backups are only 20, unencrypted, and not a git replacement; deleted files are not in history; URL/HTTP paths still have no token authentication (loopback Host/Origin guards are in effect). Docs: [docs/FILE_SAFETY.md](docs/FILE_SAFETY.md) (Chinese).

### R4a: `atlas link` CLI (Auto Link)

- `atlas link [PATH] [--dry-run | --check] [--root DIR] [--json]`: writes/updates the managed block in `AGENTS.md`, `CLAUDE.md`, `.cursor/rules/autoatlas.mdc` (`<!-- BEGIN AutoAtlas managed block -->` / END).
- States `created / appended / replaced / unchanged` (preview `would-*`); bytes outside the block preserved; preserves UTF-8 BOM, UTF-16 LE/BE BOM, CRLF/LF; new files are UTF-8 without BOM + LF; idempotent; all-or-nothing (duplicate/half markers or encoding errors in any target → exit 2 and nothing is written); `--check` exits 1 when a change would be made; `--dry-run` exits 0; `--json` prints an array.
- The canonical block = `examples/harness/AGENTS.atlas.md` (the same `include_str!` content); old `scripts/atlas-link.ps1/.sh` are kept; `docs/CI_AND_IDE.md` (Chinese) already points to the new CLI.
- Tests `tests/link.rs` 19; 281 tests in total currently; lead manual tests: dry-run 3 would-create / no files; write creates 3; check exits 0; second run all unchanged. Docs: [docs/ATLAS_LINK.md](docs/ATLAS_LINK.md) (Chinese).
- **Limitations**: only the three fixed files; no pure CR / UTF-32 / BOM-less UTF-16 / GBK; no lock / concurrent-modification detection; does not install pre-commit, change workflows, or touch example blocks; not run on real Linux/macOS machines.

---

## v0.3.0 additions: quality depth + more languages

### External command gates (`--run-commands`)

Add to `.autoatlas/quality.yaml`:

```yaml
commands:
  - id: tests
    command: "npm test"        # Windows cmd /C; Unix-like sh -c
    timeoutSecs: 120           # default 120; fractions allowed
    required: true             # default true
    dimension: correctness     # default correctness
```

- Only `atlas assess --run-commands` / `atlas gate --run-commands` execute them; **by default no command is run at all**.
- Captures exit code, duration, and the tail of stdout/stderr (up to 4000 chars, with a truncation marker); on timeout the whole process tree is killed.
- Written into `assessment.executedChecks[]` (id / command / status / exitCode / durationMs / outputTail / outputTruncated / required / dimension).
- Failures produce a `command.<id>` finding: required failure → blocking (verdict BLOCKED); optional failure → advisory. `render_passport` has a `## Checks` table and failed-output blocks.
- Command failures **do not use the baseline** (run-local semantics); `baseline set` does not run commands. Only assess/gate support commands — MCP, Studio, and fix-prompt remain purely static assessments.

### SARIF import (`--sarif <file>`, repeatable)

- Supports SARIF 2.1.x: linter / SAST results in any language can enter the unified Assessment as external findings.
- `error` → high + blocking (verdict may become BLOCKED); `warning` → medium advisory; `note` → low advisory; `kind: pass/notApplicable` is skipped.
- ruleId becomes `sarif.<tool>.<ruleId>`; file/line come from `physicalLocation`; stable fingerprint = `sarif:<tool>:<rule>:<file>:<line>:hash(message)`, deduplicated by fingerprint; `baseline set --sarif` can freeze external findings.
- `invocations[].executionSuccessful=false` produces a blocking `sarif.<tool>.invocation`, so a crashed analyzer is not treated as a pass.
- Invalid JSON / version not 2.1.x / missing runs / missing file → CLI exit 2; never silently passes.
- Example: `atlas gate . --run-commands --sarif reports/eslint.sarif --sarif reports/codeql.sarif`

### Language adapters expand to 7 families

- Added **Go, Rust, C#** (`src/adapters/go.rs` / `rustlang.rs` / `csharp.rs`); `registry()` now has 7 adapters.
- `tests/adapters_extra.rs` 7 items + `examples/adapter-fixtures/{go,rust,csharp}`: Go's go.mod prefix mapping, Rust's Cargo layout / use-tree, C#'s namespace mapping.
- All are still lightweight static extraction (tokenizer / lexer level, not tree-sitter / LSP); capability matrix `imports=true`, the rest false; see `languageCoverage.checksNotApplied`.

---

## Currently unimplemented / honest boundaries

- **Auto Rewrite provides an agent-agnostic `atlas rewrite` loop** (isolated copy / `--in-place` backup and rollback / re-verification / bounded retries / `run.json` / summary / Trust Guard: quality + baseline + structure-policy tamper protection, SCOPE enforcement, wall-clock and changed-file budgets), and **Studio already has an "Execute Rewrite" entry point** (`POST /api/rewrite`, requires a user-provided agent command). But there is no built-in LLM provider, no real-agent testing, no git worktree / commit / PR, no token/model cost budget, and no strong sandbox; synchronous calls have no cancellation/streaming progress; **Auto Scaffold / Auto Host are still unimplemented**.
- Graphical **Atlas Studio canvas + StudioOp → StructurePlan** is implemented (`studio/` + `src/structure.rs`); `forbidEdge` / `allowEdge` / `lockContract` now persist `.autoatlas/structure-policy.yaml` and take effect in `assess/gate` (see [docs/STRUCTURE_POLICY.md](docs/STRUCTURE_POLICY.md) (Chinese)); `moveFile` / `renameModule` / `extractModule` still only generate tasks and Prompts.
- GitHub Action templates / CI workflows / Auto Link scripts and docs are provided (see [docs/CI_AND_IDE.md](docs/CI_AND_IDE.md) (Chinese)), ; this repository's CI workflow has passed on a real GitHub-hosted `ubuntu-latest` runner (run 53087828484, 2027-01-01: 280 Linux-applicable tests + release build + demo analyze/assess/gate contract + artifact). **The `action.yml` consumer example / AI-PR Guardian and Windows/macOS hosted runners are still untested**; no PR inline comments / GitLab integration / LSP / VS Code extension; the MCP server has only been tested over raw stdio JSON-RPC, not yet in a specific harness client.
- Quality semantics: with `verification.strict: true`, required commands not tested/configured → `UNKNOWN` (blocking takes precedence); **the default `strict: false` is still the compatible old behavior**. Only required entries in `commands` count as evidence; dimensions are still the old checked/partial/not_run (five-state model not implemented); coverage / mutation / built-in SAST are not implemented. `--run-commands` / `--sarif` are opt-in and wired into CLI assess/gate/fix-prompt, the three MCP tools, Studio state query/rewrite API, and the rewrite CLI (Studio UI only has the runCommands checkbox in the rewrite dialog; no state-level UI switch). A `command.*` blocker without a file location cannot produce a scoped fix prompt.
- Adapters are the **v0.3.0 lightweight static version** (regex / tokenizer level), not tree-sitter / LSP semantic level: dynamic imports, macro expansion, reflection, Kotlin top-level functions / aliases etc. may be missed or misclassified. TS supports `baseUrl` + single-`*` `paths` aliases from the nearest config; it still does not parse `extends` / project references / package exports, and multi-`*` patterns are skipped.
- Complexity, exports, and package graph are not implemented; `languageCoverage.checksNotApplied` says so explicitly.
- A module = the directory containing its source files (heuristic), not modules hand-drawn by an architect.
- 7 language families are integrated (TS/JS, Python, Java/Kotlin, C/C++, Go, Rust, C#); Ruby / PHP / Swift etc. are not yet integrated.

---

## Testing

```powershell
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
cargo test
```

`cargo test` passes all **281 tests** (lib 46 + `tests/adapters_extra.rs` 7 + `tests/audit.rs` 10 + `tests/auto_prompt.rs` 11 + `tests/badge.rs` 14 + `tests/entry_consistency.rs` 10 + `tests/evidence.rs` 14 + `tests/file_safety.rs` 7 + `tests/gate_truth.rs` 10 + `tests/import_confidence.rs` 17 + `tests/link.rs` 19 + `tests/loops.rs` 3 + `tests/mcp_tools.rs` 5 + `tests/pipeline.rs` 4 + `tests/plan_version.rs` 5 + `tests/proof.rs` 13 + `tests/policy.rs` 15 + `tests/quality.rs` 13 + `tests/review.rs` 3 + `tests/rewrite.rs` 29 + `tests/structure.rs` 4 + `tests/studio.rs` 5 + `tests/studio_evidence.rs` 6 + `tests/studio_file.rs` 4 + `tests/tsconfig_alias.rs` 7):

- **Evidence-chain projection (A3, 2026-12-31)**: `atlas evidence` read-only generates an EvidenceBundle (`schemaVersion:"1"`, `kind:"autoatlas.evidence"`; root → module → finding; `evidence[]`/`gaps[]`/`unknowns[]`); demo → 25 nodes / 10 evidence / 1 gap; `--run <id>` supports attempt nodes and adjacent-attempt sequence comparison (old runs without before snapshots → no fabricated diff); `--out`/`--json`/human output; success exits 0, broken artifacts exit 2; does not modify artifacts. New `tests/evidence.rs` 14 + lib 5; 281 total.
- **Evidence-chain canvas (B1/B2 + B3 backend, late night 2026-12-31)**: `GET /api/evidence[?run=]` (same `autoatlas.evidence` v1; Studio loads it read-only) + `GET /api/runs` (latest run list for the selector); module-node audit badges (blocked/advisory/pass/unknown/not_run + finding count; a11y text/aria); inspector **module → finding → evidence event** native button collapse/expand, expand all/collapse all, gaps, empty state/error retry, explicit "not recorded" hint for comparisons; new rewrite runs record real EvidenceSnapshots in `attempts[].before/after` (verdict/blocking/advisory/findings summary/cumulative changedFiles/verificationComplete; old runs default to None); `atlas evidence --run` uses real before/after → `attempt_before_after` comparison, falling back to attempt_sequence for old runs; no patch text stored, no fabricated diff. **B3 UI**: `GET /api/runs` → Studio run selector (current audit / each run) → real before/after verdict/blocking/findings/changedFiles comparison (still "not recorded" without snapshots); real E2E runs-flow 17/17. New `tests/review.rs` 3 + `tests/rewrite.rs` 29, `tests/evidence.rs` 14, `tests/studio_evidence.rs` 6; **281** total. Screenshots `studio/screenshots/29-node-audit.png`, `30-evidence-chain.png`, `31-run-before-after.png`.
  **B4 human review**: `POST /api/review` + `.autoatlas/reviews.json` (approved/rejected/needs_work/unreviewed + note; independent of gate artifacts); evidence nodes merge `review`; module-level human-review controls (draft/save/clear/error retry/hidden offline); **records only, never changes verdict/findings**; broken reviews.json → `reviews_unreadable` gap; real E2E review-flow 28/28, run probe 6/6, stub 18/18; screenshot 32; new tests/review.rs 3 + lib 1 + studio_evidence +1 → **281 tests**. Limitations: the UI currently has no run selector / no real comparison display branch E2E; B3 snapshots are summaries only, no patch/diff.
- **C1/C2/C4 evidence-driven prompts and approval-gated rewrite (late night 2026-12-31 / 2027-01-01)**: `atlas auto-prompt` (read-only preview by default; `--write` drafts only; `--apply --expect-hash --yes` activates after human confirmation); `atlas auto-rewrite --approve ID:HASH` (draft hash + active hash + evidence must all agree; stale/hash mismatch/not applied → exit 2 without starting an agent; isolated, no in-place/out-of-scope, bounded attempts/time/changed files; `--run-commands` only when explicit; disabled for CI); deterministic draft includes SCOPE/blockers/evidence/gaps; `tests/auto_prompt.rs` 11; C3 external-LLM prompt rewriting is not done; see [docs/AUTO_PROMPT.md](docs/AUTO_PROMPT.md) (Chinese).
- **C Studio UI + Change Proof MVP (morning 2027-01-01)**: Studio Inspector gains `#auto-section` (after evidence loads, read-only preview `POST /api/auto/draft {write:false}` → explicit save draft → explicit apply → explicit approval checkbox + agent command/limits → `POST /api/auto/rewrite {approve:id:hash,...}`); real E2E auto-flow 22/22 (2-file cycle + fake agent, exit 0, new run/before-after comparison appears automatically), demo probe 4/4, stub 38/38; screenshots 33/34; `atlas proof` + `atlas proof verify`: run.json + evidence → `autoatlas.change_proof` (13 proof tests among the 281 tests); **self-verification is not a signature**; [docs/en/CHANGE_PROOF.md](docs/en/CHANGE_PROOF.md).

- **Import confidence (T1-1, 2026-12-31)**: `src/adapters/mask.rs` lexical masks (fake imports in comments/strings no longer produce dependencies; TS dynamic import/require is Medium; code regions are High); `ImportConfidence` serde default High; `gates.unresolvedImportConfidence: warn|block|off` (default warn; only High unresolved imports follow the original block logic); old 181 tests all green, demo audit numbers unchanged; limitations in [docs/IMPORT_CONFIDENCE.md](docs/IMPORT_CONFIDENCE.md) (Chinese). New `tests/import_confidence.rs` 17 + 28 mask unit tests (lib 40).

- Import parsing / internal resolution / edge aggregation / capability matrix for 4 language families
- Multi-language `BLOCKED` (8 blocking + 1 advisory), determinism, baseline idempotence
- Language-agnostic prompt (Python module scope + dependency/test context + boundary invariant)
- CLI end-to-end: `analyze → gate(1) → prompt → baseline set → gate(0) → gate --no-baseline(1)`
- `fix-prompt`: generates 13 scope files from 8 blockers; refuses generation after baseline
- SARIF 2.1: all findings mapped one-to-one, artifact written
- MCP stdio: initialize / tools/list / atlas_run_gate / atlas_generate_task_prompt / atlas_get_project_map
- Structure compiler: 6 StudioOps (camelCase JSON) → ordered tasks + warnings + dependsOn; deterministic regardless of op order
- Studio API: `state_value` (four-language state) and `compile_value` (plan + prompts + written artifacts)
- New adapters (Go / Rust / C#): module / crate / namespace → internal file resolution, builtin/package classification, cycle findings
- External command gates: pass / fail / timeout / optional, truncation, process-tree killing, executedChecks, verdict recomputation, passport Checks table, invalid config and CLI exit codes
- SARIF import: level mapping, ruleIndex, kind filtering, deduplication, verdict, baseline, invocation failure, invalid SARIF and CLI
- Studio file API: UTF-8 reads, atomic writes, path sandbox (traversal / absolute paths / .git / node_modules / binary / >2MiB rejected)
- **Auto Rewrite (`tests/rewrite.rs`, 27 items)**: already_green does not invoke the agent; isolated success/original project unchanged; feedback retry based on latest blockers; `--task` first prompt; in-place success kept; in-place exhaustion automatically restores and deletes newly created files; timeout kills the tree and records timedOut; agent non-zero exit still verified; baseline/`--no-baseline`/`--run-commands`; duplicate run id; `--json` matches run.json; R1 adds policy tamper / baseline tamper / scope violation / `--allow-out-of-scope` / task SCOPE parsing / total-time budget / max changed files / in-place violation rollback; R2 adds structure-policy tamper/creation, isolated copy takes effect, in-place success/tamper recovery and SHA verification
- **Structure policy (`tests/policy.rs` 15)**: apply idempotence/ordering/unknown-module warning; forbid→boundary finding; allow permits glob boundary and forbid; lock change/missing/refresh; assessment unchanged without policy; load_config merge; Studio compile writes to disk and returns the policy report
- **TS aliases (`tests/tsconfig_alias.rs` 7 + lib unit 3)**: paths wildcard/exact/multiple candidates, baseUrl bare imports, nearest tsconfig first, JSONC, missing→Unresolved, miss still Package, relative-import regression
- **Gate truth (`tests/gate_truth.rs` 10)**: strict=false legacy behavior; strict=true with no commands / required not run → UNKNOWN (CLI exit 1); required pass + `--run-commands` → PASS (exit 0); only optional → UNKNOWN; required fail/timeout → BLOCKED with executedRequired containing the id; static blocking takes precedence; advisory + required pass → PASS_WITH_ADVISORY; verification coverage/passport/old JSON compatibility/template
- **Entry-point consistency (`tests/entry_consistency.rs` 10)**: fix-prompt's `--run-commands`/`--sarif`; three MCP tool schemas + runCommands/sarifFiles + verification/unknowns; Studio `state_value_with_options` and real `/api/state?runCommands=1&sarif=...`; `/api/rewrite` sarifFiles; rewrite `--sarif` blocked/missing exit 2/agent tampering with inputs has no effect
- **Plan versioning (`tests/plan_version.rs` 5)**: planHash determinism/time-independence/baseCommit; same ops archive and index deduplicated; old archives kept for different ops; latest points to the new hash; write failure returns Err; baseCommit binding in a temporary git repo
- **Studio execute-rewrite E2E (studio-ui, real release)**: 38/38 — real isolated passed (run.json read/disk verification), real isolated violation, inPlace + dirty blocked, inPlace + fake-tamper violation → restored=true → disk restored → state reloaded; 0 console errors; plus stub 80/80 covering 200/400/409/500/slow spinner. Screenshots `studio/screenshots/19-rewrite-passed.png` etc.
- **R3 lead manual tests**: strict+required command fixture: without `--run-commands` → `UNKNOWN`/exit 1 (evidenceComplete=false, missing=unit); with it → `PASS`/exit 0; adding an error SARIF → `BLOCKED` 1 blocking `sarif.DemoLint.X1`/exit 1; MCP tools/list's `atlas_run_gate` schema includes `runCommands,sarifFiles` (6 tools)
- **File-save reliability (`tests/file_safety.rs` 7)**: GET hash; save with matching baseHash + backup old bytes; stale → Conflict with current disk state, no write/no backup; identical content no-op; legacy unchecked write; history newest-first + reversible restore; path traversal/unknown backup rejected; backups ≤20; lead HTTP manual tests 409/200/history/restore + `atlas link` dry-run/check/write
- **Auto Link (`tests/link.rs` 19)**: create/append/replace/idempotence/byte-exact preservation outside the block/UTF-8 BOM/UTF-16 LE·BE/CRLF/LF/duplicate and half markers not written/`--dry-run`/`--check` exit codes/`--json`/canonical block identical
- **Studio file-reliability E2E (studio-ui, real release)**: 33/33 (real 409 three branches, overwrite success, backup content, history restore, dirty confirm); stub 66/66; old regression flow 165, file-flow 97, final-reg 22, polish 147, tauri 21, rewrite-flow 80, rewrite-e2e 38, offline 16 all rerun and passed
- **Auto Rewrite manual test (lead)**: 2-file JS cycle fixture → fake agent fixes in one attempt → `status=passed`, `attempts=1`, `final=PASS`, `changed=src/b.js`; source project unchanged, workspace fixed; attempt prompt/log, run.json, summary.md all present; R1 tamper manual tests above (violation / exit 1 / NOT ACCEPTED); R2 policy manual tests: Studio compile + forbid/allow/lock → `structure-policy.yaml` generated, state config merged 1/1/1, `Forbidden edge violation` in findings; `/api/rewrite` 400/409/200 tested

**Desktop / editor / menu & sidebar manual tests (Playwright + real Tauri WebView CDP + Win32)**:
- Real `autoatlas-desktop.exe`: MainWindowTitle=AutoAtlas Studio, `window.__TAURI__` available, `is-desktop=true`, `data-conn=api`, 15 module cards, BLOCKED visible, 6 menu groups; Tauri page `GET /api/file` 200 / `POST /api/file` same content 200; `win-controls` shown.
- Real mouse drag on the title bar: window coordinates `(53,9) → (213,99)`, delta=(160,90), width/height unchanged.
- studio-ui self-tests: file open/edit/Ctrl+S/dirty confirm/Ctrl+P 96 items + 22 regressions, menu/sidebar/dialogs 147/147, Tauri window 16/16, old regression 165/165, offline 16/16. 6 menu groups; sidebar resize persistence, dialog drag/clamp/reset all verified.
- Local API safety: evil Host/Origin → 403; `text/plain` POST → 415; `/api/health` still 200 with 4 idle sockets (56 ms, thread per connection).

**UI manual tests (Playwright + headless Edge, default 1600×1000)**:
After loading `/api/state`, the canvas shows 15 module cards; select `ts/billing` → forbid dependency → click `ts/auth` generates a pending op → compile yields T01 boundary → clicking the task shows the real Prompt with `ROLE/SCOPE` (0 console errors); dragging a file chip to `ts/orders` generates `moveFile`, multi-select extract dialog and undo all pass.

---

## Project structure

```
AutoAtlas/
  Cargo.toml
  src/
    main.rs             # atlas CLI (clap)
    lib.rs
    model.rs            # language-agnostic IR / Findings / Assessment
    config.rs           # .autoatlas/quality.yaml
    util.rs
    analyze.rs          # scanning, adapter calls, module aggregation, graph, report
    graph.rs            # Tarjan SCC cycle detection
    assess.rs           # Finding / Verdict / Passport / baseline / SARIF 2.1 export
    quality.rs          # --run-commands external command gates + --sarif external result import
    rewrite.rs          # Auto Rewrite: isolation/rollback, agent supervision, Gate→Fix Prompt→re-verify→retry loop, run.json
    prompt.rs           # task cards + prompt compiler + fix prompt
    mcp.rs              # MCP stdio server (6 tools)
    structure.rs        # Atlas Studio graphical ops → StructurePlan (tasks/warnings/dependsOn)
    studio.rs           # local Studio HTTP server (/api/state, /api/compile, /api/file, static assets, Host/Origin/body guards)
    adapters/
      mod.rs            # LanguageAdapter trait + registry (7)
      typescript.rs, python.rs, jvm.rs, clike.rs, go.rs, rustlang.rs, csharp.rs
  studio/                   # JetBrains-style Atlas Studio frontend (index.html/app.js/style.css/demo-state.js + README + screenshots)
  desktop/                  # Tauri v2 desktop shell (borderless window, window permissions/drag, embedded Studio server, README, icons)
  docs/screenshots/         # Playwright-tested screenshots; docs/CI_AND_IDE.md = CI / MCP / hooks integration docs
  PROJECT_MASTER_PLAN.md           # Lead's overall project improvement plan (R1–R5 ladder + Sprint tasks)
  CORE_GAP_AND_COMPLETION_PLAN.md  # Core feature gap list + Core v1.0 completion plan (330 lines, repo root)
  docs/GAP_ANALYSIS_AND_PLAN.md    # Full long-term ledger (including per-round acceptance notes)
  .github/workflows/ci.yml, action.yml, scripts/atlas-link.*, pre-commit, examples/harness/
  tests/pipeline.rs, loops.rs, structure.rs, studio.rs, studio_file.rs, quality.rs, rewrite.rs, adapters_extra.rs,
        policy.rs, gate_truth.rs, entry_consistency.rs, plan_version.rs, tsconfig_alias.rs, file_safety.rs, link.rs
  docs/AUTO_REWRITE.md      # Auto Rewrite CLI / agent contract / artifacts / rollback / limitations
  docs/STRUCTURE_POLICY.md  # structure policy forbid/allow/lock semantics and limitations
  docs/QUALITY_GATES.md     # verification.strict truth table / coverage / limitations
  docs/ENTRY_CONSISTENCY.md # runCommands/sarif support matrix per entry point, path resolution
  docs/PLAN_VERSIONING.md   # planHash / baseCommit / immutable archives
  docs/FILE_SAFETY.md       # save hash/baseHash/409/backup/history/restore
  docs/ATLAS_LINK.md        # atlas link CLI / managed block / --check
  src/link.rs               # Auto Link CLI (managed-block writing / encoding preservation)
  examples/polyglot-demo/   # 4-language demo repository (with deliberately planted issues)
  examples/adapter-fixtures/ # Go / Rust / C# adapter fixtures
  examples/mcp-config.json  # MCP client configuration example
  prototype/ts-v0.1/        # archived TypeScript prototype (for reference only)
  PRODUCT_PLAN.md
  ATLAS_STUDIO_SPEC.md
  QUALITY_CI_INTEGRATION_SPEC.md
  LANGUAGE_EVALUATION.md
  README.md
```

---

## Next steps (in dependency order)

0. **Desktop hardening**: installer / code signing / built-in desktop update (Tauri updater; currently only the optional script-level daily task, see [docs/UPDATES.md](docs/UPDATES.md)) / single-instance; native open-folder / recent projects; local API token authentication; editor search-and-replace / highlighting / multi-cursor.
1. **CI / harness real-world testing**: run the GitHub Action template on a real repository; PR inline comments / required check / GitLab; verify `atlas mcp` in specific harness clients and add LSP / VS Code extension.
2. **Quality built in**: coverage / mutation, Semgrep / Gitleaks / OSV adapters (external command gates + importing external SARIF are supported today).
3. **Semantic upgrade**: LSP / tree-sitter, tsconfig paths, Kotlin symbols, more adapters such as Ruby/PHP/Swift.
4. **Auto Rewrite strengthening**: real agents / built-in model adapters, git worktree, commit/PR, token and cost budgets, strong sandbox, Studio "Execute Rewrite" button; then Auto Scaffold / Auto Host.
5. **Atlas Studio deepening**: real AI execution, zoom/minimap/redo/persistence, more ArchOps.

---

## License

**Apache License, Version 2.0 (Apache-2.0)**. Full terms in [LICENSE](LICENSE).

AutoAtlas uses a permissive open-source license: you may redistribute, modify, and use it commercially, provided you comply with Apache-2.0 (keep copyright and license notices, state changes in modified files, and preserve any NOTICE file the project provides, etc.). The license includes an express patent grant, and the software is provided "AS IS", without warranties. Third-party dependencies retain their own licenses; Windows build packages in the distribution repository include the same `LICENSE.txt`.

