# AutoAtlas

[中文](README.md) | **English**

> **The trust layer for AI-written code · a language-agnostic codebase compiler.**
>
> Compiles a codebase in any language into a dependency graph, a Quality Passport, and an executable gate; whether AI or a human changed the code, **there is a map to follow and evidence to prove it**.
>
> Slogan: **A map to follow, evidence to prove it.** / Map it. Blueprint it. Prove it.

**Current version: v0.3.0-preview** (Windows x64 preview; Rust core · 7 language adapters · Atlas Studio · Evidence Chain / Change Proof · Auto Rewrite)

[![License: Apache 2.0](https://img.shields.io/badge/License-Apache_2.0-blue.svg)](LICENSE)
[![Tests](https://img.shields.io/badge/tests-291%20passed-brightgreen)](#testing)
[![CI](https://github.com/APImonO/AutoAtlas/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/APImonO/AutoAtlas/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/APImonO/AutoAtlas-releases?include_prereleases&label=release)](https://github.com/APImonO/AutoAtlas-releases/releases)
[![Indexed on TensorBlock MCP Index](https://mcp-index.tensorblock.co/v1/servers/github-apimono-autoatlas-4d7c607b/badge.svg)](https://www.tensorblock.co/mcp/servers/github-apimono-autoatlas-4d7c607b)


> **Download the Windows x64 preview**: [AutoAtlas-releases](https://github.com/APImonO/AutoAtlas-releases) (CLI + Studio zips, SHA-256 verification)
> Source: <https://github.com/APImonO/AutoAtlas> · Distribution: <https://github.com/APImonO/AutoAtlas-releases>
> Docs: [Install](docs/en/INSTALL.md) · [3-minute guide](docs/en/USAGE.md) · [Auto-update](docs/en/UPDATES.md) · [Architecture](docs/en/ARCHITECTURE.md) · [Evidence chain](docs/EVIDENCE_CHAIN.md) (Chinese) · [Change Proof](docs/en/CHANGE_PROOF.md) · [Integrations](docs/INTEGRATIONS.md) (Chinese) · [Trust benchmarks](docs/TRUST_BENCHMARKS.md) (Chinese) · [Supply chain](docs/SUPPLY_CHAIN.md) (Chinese) · [Gap ledger](docs/en/GAP_LIST.md) · [中文](README.md)

- 7 language families integrated: **TypeScript / JavaScript, Python, Java / Kotlin, C / C++, Go, Rust, C#**.

## Install (Windows x64 preview)

**Recommended: Lite install (about 3.5 MB download, installs only the CLI + bundled browser Studio; no WebView2 required).** Windows PowerShell 5.1 / PowerShell 7, no administrator required: download → verify SHA-256 against the same release's `SHA256SUMS.txt` → extract only after verification passes → install to `%LOCALAPPDATA%\AutoAtlas` (`-InstallDir` can change it), and append `bin` to the User PATH. **Do not pipe the remote script into `iex`**; save it to a file first:

```powershell
Invoke-WebRequest -Uri "https://raw.githubusercontent.com/APImonO/AutoAtlas/main/scripts/install.ps1" -OutFile "$env:TEMP\install-autoatlas.ps1"
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -Lite
```

After installation, open a **new terminal** (so the User PATH takes effect):

```powershell
atlas --version        # atlas 0.3.0
atlas audit .          # current repo → quality verdict (0 pass / 1 blocking or undecidable / 2 error)
atlas studio . --open  # start browser Studio and open the default browser at http://127.0.0.1:4317/
```

- `atlas studio . --open`: starts the browser edition of Atlas Studio from the CLI's bundled `ui\` assets and automatically opens the default browser; use `atlas studio . --open --port 4320` for another port; without `--open` it only starts the server and prints the URL. If auto-open fails it prints the URL. If an older build reports `unexpected argument '--open'`, use `atlas studio .` and open the printed `http://127.0.0.1:4317/` manually.
- **Full is an optional complete install**: without `-Lite` (the default) it also installs the CLI + Studio desktop shell (native WebView2 window, `%LOCALAPPDATA%\AutoAtlas\studio\autoatlas-desktop.exe <project>`). Choose Full only if you want a standalone desktop window; a browser Studio is enough for Lite.
- **Auto-update is off by default (optional opt-in)**: add `-AutoUpdate` at the end of the install command (e.g. `... -Lite -AutoUpdate`). Only after installation succeeds and `install.json` is written does it register a daily scheduled task for the **current user** (default local **09:00**, task name `AutoAtlas Auto Update`; `-TaskName` / `-TaskTime` can change these); registering does not fetch the feed or update immediately. Registration failure **only warns; the install still succeeds (exit 0, no rollback)**. Cancel with: `powershell -NoProfile -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\AutoAtlas\update.ps1" -UnregisterAutoUpdate`. **`update.ps1` is copied into the install directory only after `-AutoUpdate` is enabled**, and can then be run manually with `-CheckOnly` / `-RegisterAutoUpdate`; when not enabled it is not in the install directory — you can run `scripts/update.ps1 -RegisterAutoUpdate` / `-CheckOnly` from the source / release repository. Authoritative details: [docs/en/UPDATES.md](docs/en/UPDATES.md).

The default install root is `%LOCALAPPDATA%\AutoAtlas` (`-InstallDir` changes it); paths in the table below are relative to that directory:

| | **Lite (recommended, `-Lite`)** | **Full (default, without `-Lite`)** |
|---|---|---|
| Download | about **3.5 MB** (CLI zip 3.50 MB; `atlas.exe` + 5 `ui\` web asset files) | about **19.4 MB** (CLI zip 3.50 MB + Studio zip 15.9 MB) |
| Installed content | `bin\atlas.exe`, `bin\LICENSE.txt`, `bin\README.txt`, `bin\ui\` (5 files: `index.html`, `style.css`, `app.js`, `demo-state.js`, `i18n.js`), `install.json` (`installMode:"lite"`); **no** `studio\` | Everything in Lite + `studio\autoatlas-desktop.exe`, `studio\WebView2Loader.dll`, `studio\LICENSE.txt`, `studio\README.txt`, `studio\ui\` (same 5 files); `install.json` has `installMode` `"full"` |
| Studio | Browser edition: `atlas studio . --open` (modern browser; `--port` changes the port) | Browser edition **or** native desktop window (offline, no address bar) |
| Extra dependencies | None (no WebView2 / desktop shell needed) | Microsoft Edge WebView2 Runtime |
| Best for | Most users who only want audit / evidence / badge / browser Studio | A full install with a standalone desktop window |

- Script parameters: `-Lite`, `-Tag`, `-InstallDir`, `-NoPath`, `-FromDirectory` (offline, still enforces SHA-256), `-SkipCli` / `-SkipStudio` (`-Lite` and `-SkipCli` are mutually exclusive), `-AutoUpdate`, `-TaskName`, `-TaskTime`. `install.json`'s `installMode` records `lite` / `full`.
- Want to switch a Full install to Lite: rerun the command with `-Lite`; after the new CLI verifies, the old `studio\` is removed and `install.json` is rewritten to `"lite"`. Lite → Full: rerun without `-Lite` (about 19.4 MB).
- Manual zip, offline verification, upgrade/uninstall, self-check, full troubleshooting: [docs/en/INSTALL.md](docs/en/INSTALL.md).
- Limitations: **Windows x64 preview, unsigned** (SmartScreen may warn); no MSI/NSIS installer, no system-wide install, no single-instance, no background service/tray. Auto-update is off by default, runs only while the current user is signed in, and missed times are not guaranteed to catch up; same-origin SHA-256 verification **is not a signature**. `--open` opens the default browser on Windows (macOS `open` / Linux `xdg-open` are not tested in this preview). The install script trusts only the same release's `SHA256SUMS.txt`; a failed verification never extracts and never touches an existing install.

## Run from source / 5-minute quick start: get your first Quality Passport

**Build once** (skip if you already have `atlas`; the first `cargo build --release` may take a few minutes depending on your machine):

```powershell
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"   # Rust toolchain; the Windows GNU target also needs MinGW dlltool/gcc
cargo build --release
```

**One command: `atlas audit .`** (the commands below use Windows paths; on Linux / macOS replace `.\target\release\atlas.exe` with `./target/release/atlas`):

```powershell
.\target\release\atlas.exe audit .
# Output shape (illustrative; actual numbers depend on the run)
# AutoAtlas Audit — <repo>
# Verdict: BLOCKED
# blocking: N  advisory: N  cycles: N  boundary: N  unresolved: N  languages: N
```

`audit [PATH] [--json]` is the zero-config static assessment entry point (by default it **does not execute** `commands:` in `quality.yaml`, does not import external SARIF, and respects an existing baseline); a single run writes `.autoatlas/` artifacts and prints a compact summary; `--json` emits a single `autoatlas.audit` JSON object as the only stdout content, and the exit code still follows the verdict.

| Exit code (gate commands `audit` / `gate`) | Meaning |
|---|---|
| `0` | `PASS` or `PASS_WITH_ADVISORY` (pass; advisories allowed) |
| `1` | `BLOCKED` or `UNKNOWN` (blocked / fail closed; CI should treat this as failure) |
| `2` | Usage / execution error (reason on stderr) |

The example repository `examples/polyglot-demo` deliberately contains circular dependencies and boundary violations: `audit examples/polyglot-demo` is expected to be `BLOCKED` with exit `1`; a clean repo should be `PASS` / exit `0`. In PowerShell use `$LASTEXITCODE` to inspect the exit code.

**Generate a shareable badge**:

```powershell
.\target\release\atlas.exe badge . --out docs/badge.svg
```

- Deterministic shields-style SVG: left segment `AutoAtlas`, right segment `<VERDICT> · <N> blocking`, colored by verdict (PASS green / PASS_WITH_ADVISORY amber / BLOCKED red / UNKNOWN grey); rendered locally, no network, no timestamps or random ids — identical input gives byte-stable output.
- Without `--out` it prints to stdout; with `--out` parent directories are created automatically. **`badge` is a renderer: a successful write exits `0` (even when the verdict is BLOCKED), errors exit `2`; for gating, use the exit codes of `audit` / `gate`.**
- `--from-json <file|->` re-renders `audit --json` or `.autoatlas/assessment.json`, and `-` reads stdin; it detects UTF-8 (with optional BOM) or BOM-marked UTF-16LE/BE by BOM.
- This repository does not ship a prebuilt `docs/badge.svg` and offers no online badge service; commit the generated file and reference it in your README.

For more commands, Studio, approval-gated fixes, `proof`, `link`, MCP, and CI, see [docs/en/USAGE.md](docs/en/USAGE.md).

## Current capabilities

### CLI

| Command | Purpose |
|---|---|
| `atlas audit [path] [--json]` | Zero-config static assessment: compact summary + `.autoatlas/` artifacts; exit codes 0 / 1 / 2 as for gate |
| `atlas badge [path] [--out <file>] [--from-json <file>]` | Deterministic shields-style SVG; stdout or file; successful render exits 0 (not a gate), errors exit 2 |
| `atlas gate [path] [--no-baseline] [--quiet] [--run-commands] [--sarif <file>]...` | CI gate: 0 pass (advisories allowed) / 1 BLOCKED or UNKNOWN / 2 usage or execution error; `--quiet` only reduces output |
| `atlas evidence [path] [--json] [--out <file>] [--run <id>]` | **Read-only** evidence-chain projection; successful output exits 0 (even when BLOCKED), missing / broken artifacts exit 2; `--out` is the only write |
| `atlas proof [path] [--run <id>] [--json] [--out <file>]` · `atlas proof keygen --out <private.json> [--public-out <public.json>] [--force] [--json]` · `atlas proof sign <PROOF.json> --key <private.json> [--out <sig.json>] [--json]` · `atlas proof verify <PROOF.json> [--signature <sig.json> --public-key <pub.json or 64hex>] [--json]` | Produce a Change Proof / generate an Ed25519 key pair / sign `proofHash` / offline verification; with no signature flags it is self-integrity only; verify: valid 0, tampered or invalid 1, unreadable or usage error 2 |
| `atlas auto-prompt [path] [--id <id>] [--json] [--write]` · `--apply <id> --expect-hash <hash> --yes` | Deterministic evidence draft; read-only by default; `--write` writes only `.autoatlas/auto/prompts/`; `--apply` needs the exact hash before copying to the active prompt |
| `atlas auto-rewrite [path] --approve <id>:<hash> [--agent-cmd <cmd>] ...` | Approval-gated auto-rewrite; requires an explicit `--approve ID:HASH`, always isolated; without matching approval / hash / evidence it exits 2 without starting an agent; **CI should not call it** |
| `atlas rewrite [path] --agent-cmd <cmd> [--task <id>] [--max-attempts 3] [--in-place] [--run-commands] [--sarif <file>]...` | Manual / looser agent loop; isolated by default, `--in-place` snapshots first and rolls back on failure; Trust Guard |
| `atlas prompt [path] --goal "..." [--module <m>] [--scope <glob>] [--id <id>] [--print]` | Generate a task card + constrained prompt; supports `--max-context-chars` |
| `atlas fix-prompt [path] [--id <id>] [--print] [--run-commands] [--sarif <file>]...` | Turn current blocking findings into a fix prompt with SCOPE / BLOCKERS |
| `atlas link [path] [--dry-run] [--check] [--root DIR] [--json]` | Write / update the managed block in `AGENTS.md`, `CLAUDE.md`, `.cursor/rules/autoatlas.mdc`; `--check` exits 1 when a change is needed; idempotent, bytes outside the block preserved |
| `atlas mcp [--root <path>]` | stdio MCP server (13 `atlas_*` tools; see below) |
| `atlas studio [path] [--port 4317] [--open]` | Start browser Studio; `--open` opens the default browser automatically; `Ctrl+C` stops it |
| `atlas baseline set [path]` · `atlas baseline status [path]` | Freeze the fingerprints of current findings / show the baseline count |
| `atlas init [path] [--force]` · `atlas analyze [path] [--json]` · `atlas assess [path] ...` · `atlas version` | Generate `.autoatlas/quality.yaml` / scan and analyze / assess only (not a gate) / version |

- **`assess`, `badge`, `evidence`, and `proof` are not gates**: they may exit 0 even when `BLOCKED`; for CI conclusions use the exit codes of `audit` / `gate`.
- `atlas link` writes only the three fixed files; `--dry-run` only previews (exit 0), and `--check` lets CI detect stale blocks. See [docs/ATLAS_LINK.md](docs/ATLAS_LINK.md) (Chinese).

### Quality gates and strict evidence

- **Verdicts**: `PASS` / `PASS_WITH_ADVISORY` / `BLOCKED` / `UNKNOWN`. Static-only by default: no `commands:` executed, no network.
- **Static rules** (enforced uniformly across the 7 language families): `cycles` (block), `boundary` (block), `unresolvedImport` (block), `largeFile` (warn), `secret` (block), `moduleWithoutTests` (off). `unresolvedImportConfidence: warn|block|off` defaults to `warn`; lexical masks reduce fake imports inside comments / strings.
- **baseline**: after `atlas baseline set`, existing findings are marked `existing` and no longer block; `gate --no-baseline` makes them block again.
- **External command gates**: only an explicit `--run-commands` runs `commands` from `quality.yaml` at the repository root (Windows `cmd /C`, Unix-like `sh -c`; `timeoutSecs` default 120); a required failure / timeout produces a blocking `command.<id>`, an optional failure is advisory; command failures are not covered by the baseline. `--sarif <file>` (repeatable) imports SARIF 2.1.x: error → blocking, warning / note → advisory.
- **`verification.strict`** (default `false`): when true, required evidence exists only if at least one `required: true` command actually ran in this run. Order: any blocking → `BLOCKED`; `sourceFiles == 0` → `UNKNOWN`; required evidence incomplete → `UNKNOWN`; otherwise findings → `PASS_WITH_ADVISORY`, else `PASS`. A clean repo under strict without `--run-commands` is `UNKNOWN` / exit 1. Only required commands count as evidence; a `true` command also satisfies evidence (config is trusted); SARIF / coverage / mutation do not count. See [docs/QUALITY_GATES.md](docs/QUALITY_GATES.md) (Chinese).

### Evidence chain and Change Proof

- **Evidence Chain**: `atlas evidence . --json` projects existing `.autoatlas/assessment.json` + `project.map.json` (+ optional `runs/<id>/run.json`) into `autoatlas.evidence` v1: module → finding → evidence event, plus `gaps[]` / `unknowns[]`. **No re-analysis, no commands, no verdict change, no assessment writes**; missing / broken input exits 2. `--run <id>` projects the rewrite run's attempts and real before/after snapshots; old runs without snapshots fall back to the attempt sequence and **never fabricate a diff**. See [docs/EVIDENCE_CHAIN.md](docs/EVIDENCE_CHAIN.md) (Chinese).
- **Change Proof (MVP)**: `atlas proof . --run <id> --out .autoatlas/change-proof.json` projects the **recorded facts** of one rewrite run (run status, verdict, attempt snapshots, changed files / scope / budget, executed command_check, gaps, prompt hash, artifact sha256) into `autoatlas.change_proof`, with deterministic `proofHash = sha256(canonical-json(body without proofHash))`.
- `verified=true` only means "the recorded results satisfy the rules": `run.status=passed`, `finalVerdict ∈ {PASS, PASS_WITH_ADVISORY}`, empty `policyViolations` / `outOfScopeFiles`, `budget.exceeded=false`; missing or unrecorded items → `false + reason`. It **does not mean the evidence is complete, the tests really ran, or the code is correct**.
- `atlas proof verify <file> [--json]` recomputes `proofHash` offline and checks the file's internal consistency: valid 0 / tampered or invalid 1 / unreadable or usage 2. **With no signature flags it is self-integrity only**: not a signature, not provenance, not re-verification — it does not re-read the repository or re-run the agent / commands. `proof` is a reporter (it exits 0 even when `verified=false`), not a new gate. See [docs/en/CHANGE_PROOF.md](docs/en/CHANGE_PROOF.md).
- **Optional Ed25519 signing (explicit opt-in, off by default)**: `atlas proof keygen --out <private.json> [--public-out <public.json>] [--force] [--json]` generates a key pair; `atlas proof sign <PROOF.json> --key <private.json> [--out <sig.json>] [--json]` signs only `proofHash` (the proof file is not modified); `atlas proof verify <PROOF.json> --signature <sig.json> --public-key <pub.json or 64hex> [--json]` verifies with an **explicitly supplied** public key (never trusts a key embedded in the signature). Domain separation `autoatlas.change_proof.signature.v1\0` + raw32(proofHash), keyId from sha256. **A signature only proves that the holder of the private key signed `proofHash`**; the public key must be trusted out of band, and identity / trust / revocation / timestamps / transparency logs / re-verification are not implemented. Without signature flags, output and behavior are unchanged. See [docs/en/CHANGE_PROOF.md](docs/en/CHANGE_PROOF.md).
- **Independent offline verifier (Node.js stdlib)**: `node scripts/verify_proof.mjs <PROOF.json> [--signature <sig.json>] [--public-key <pub.json|64hex> | --allowed-keys <keys.json>] [--require-signature] [--json]` recomputes the canonical `proofHash` and verifies Ed25519 with `node:crypto` (zero npm; different language/crypto library from the Rust CLI). `--allowed-keys` is a caller-supplied trusted-public-key allowlist (`autoatlas.trusted_public_keys`); `valid` (self-consistent signature) ≠ `trusted` (matches a trust root); an embedded key is never trusted by itself; without signature flags the result is `integrity-only` (exit 0, not a trust statement). See [docs/en/VERIFY_PROOF.md](docs/en/VERIFY_PROOF.md) for fixtures (really generated/signed by Rust, no private key included) and the dual-implementation cross-check. `--allowed-keys` only means "the caller trusts these keys"; it does not solve key distribution/identity/revocation/transparency logs/timestamps and does not re-verify the facts.

### Auto Rewrite and human approval

- AutoAtlas **has no built-in LLM**; `auto-prompt` is a deterministic string-concatenation draft (no LLM, no network model) that only generates a fix prompt with SCOPE / blockers / evidence / gaps.
- **Recommended order**: `audit` (generates artifacts) → `auto-prompt .` to review the read-only draft → optional `auto-prompt . --write` to save the draft → `--apply <ID> --expect-hash <HASH> --yes` to explicitly activate → `auto-rewrite . --approve <ID>:<HASH> --agent-cmd "<local agent command>"` to start the isolated run. Skip any step and no agent starts; any hash / active prompt / evidence mismatch or staleness is refused (stale).
- `auto-rewrite` defaults to at most **2** attempts (adjustable 1..5), **900s** total wall time (hard cap 3600), and at most **20** changed files (hard cap 200); only explicit `--run-commands` executes commands. `--agent-cmd` may be omitted to fall back to `ATLAS_AGENT_CMD`; if neither exists → exit 2 and no agent starts. It is always **isolated** (edits a copy in `.autoatlas/runs/<run-id>/workspace`, original working tree untouched) and has no `--in-place` / `--allow-out-of-scope` flags. Exit codes: 0 passed / already_green; 1 exhausted / violation / budget_exceeded etc.; 2 error or preflight refusal.
- **Trust Guard**: each round compares hashes of `.autoatlas/quality.yaml`, `.autoatlas/baseline.json`, and `.autoatlas/structure-policy.yaml`; if the agent tampers with / deletes / creates one → violation, and the trusted in-memory Config / baseline is used for re-assessment; prompt `SCOPE` is enforced (out-of-scope is a violation); total-time / changed-file budgets apply; `--sarif` inputs are snapshotted before the agent, so modifying reports cannot weaken the gate. On `status: violation | budget_exceeded` it exits 1 — **even if finalVerdict is PASS it is not accepted**. See [docs/AUTO_REWRITE.md](docs/AUTO_REWRITE.md) (Chinese).
- **Studio C panel (`#auto-section`), three steps**: after evidence is loaded and a module selected → ① preview the deterministic draft read-only and **review it** (id / hash / scope / blockers / gaps / full prompt; `POST /api/auto/draft {write:false}` writes nothing and runs no agent) → ② **save draft / apply this draft** (writes only `.autoatlas/auto/prompts/` / active prompt; apply needs the exact hash, still no agent) → ③ enter the agent command and limits → **check "I have reviewed and approve this hash"** → click "Approve and run" to call `POST /api/auto/rewrite`. Without the checkbox / command, no run starts; when evidence changes, old saved / applied / approval state is cleared and re-save / apply / approval is required. See [docs/AUTO_PROMPT.md](docs/AUTO_PROMPT.md) (Chinese).
- **CI never calls `auto-rewrite` / `rewrite`**: they are local human tools. A gate verdict of `passed` is not a human code review; inspect the diff and run project tests before merging. There is no automatic merge / PR opening.

### Atlas Studio (browser recommended / Tauri desktop optional)

- **Lite browser Studio (recommended)**: `atlas studio . --open` (listens only on `127.0.0.1`, `Ctrl+C` stops); `--port 4320` changes the port; if auto-open fails or a build does not recognize `--open`, use `atlas studio .` and open the printed URL manually. **Full desktop window (optional)**: `%LOCALAPPDATA%\AutoAtlas\studio\autoatlas-desktop.exe <project>` (needs the WebView2 Runtime; `AUTOATLAS_PROJECT_ROOT` can also be set).
- Both editions share the same Studio UI: dependency graph / audit badges on module cards (blocked / advisory / pass / unknown / not_run + finding count); Inspector's module → finding → evidence events and gaps; run selector and **real** before/after comparisons (no snapshots → "not recorded", no fabricated diff); human review `approved / rejected / needs_work / unreviewed + note` → `.autoatlas/reviews.json` (**records only; never changes verdict / findings / badge**); `#auto-section` evidence-driven draft and approval wizard; file tree / `Ctrl+P` to open and edit real source files (`baseHash` conflict → 409 dialog, version history, find-and-replace); structure refactoring (forbid / allow dependencies, move / rename / extract / lock → compile plan → tasks and Prompts).
- **Bilingual UI (zh-CN / en-US)**: language selector in the top bar; defaults from `navigator.language` (`zh*` → Chinese, otherwise → English); `studio/i18n.js` provides a zero-dependency, offline runtime dictionary (1,035 entries + 12 rules). The English UI is a machine-translated draft + terminology overrides, not professional native localization.
- Screenshots: [35-auto-guide.png](studio/screenshots/35-auto-guide.png) (Chinese preview wizard) · [36-auto-guide-run.png](studio/screenshots/36-auto-guide-run.png) (applied, awaiting approval) · [37-english-evidence.png](studio/screenshots/37-english-evidence.png) (English evidence) · [38-english-auto.png](studio/screenshots/38-english-auto.png) (English approval Step 3). More: [studio/README.md](studio/README.md) (Chinese), [desktop/README.md](desktop/README.md) (Chinese).
- Both the browser and desktop editions really read and write your project (Prompt / task artifacts under `.autoatlas/`; editor `Ctrl+S` writes back to source files); when unsure, protect your workspace with git or try a temporary copy first.

### MCP (stdio, 13 tools)

`atlas mcp --root <absolute project path>` runs a stdio MCP server (newline-delimited JSON-RPC 2.0; not an HTTP service, listens on no port). Registered tools (source of truth: `src/mcp.rs`): `atlas_get_project_map`, `atlas_get_dependency_graph`, `atlas_get_quality_passport`, `atlas_run_gate`, `atlas_generate_task_prompt`, `atlas_generate_fix_prompt`, `atlas_compile_structure`, `atlas_get_structure_policy`, `atlas_list_plans`, `atlas_list_rewrite_runs`, `atlas_get_evidence`, `atlas_get_change_proof`, `atlas_draft_auto_prompt`.

- Quality tools are static-only by default; `runCommands: true` executes `quality.yaml` commands; `sarifFiles` are relative to the server's `--root`. `atlas_compile_structure` has side effects (writes only `.autoatlas/**`, never edits source, runs no agent / shell); `get_structure_policy` / `list_plans` / `list_rewrite_runs` are read-only.
- **3 read-only consumer tools**: `atlas_get_evidence` (`run?`) projects the existing Evidence Chain; `atlas_get_change_proof` (`run?`) builds the Change Proof read-only; `atlas_draft_auto_prompt` (`id?`, `write?`) previews the auto-prompt draft read-only and rejects `write: true`. None of them writes files, re-runs audit/assess, or runs commands / an agent / rewrite; the 3 new tools and the 3 existing structure read-only tools carry `readOnlyHint` annotations (client hints only, not access control); MCP provides **no** tool to write drafts, approve, start a rewrite, write proof files, or run an agent.
- No auth; use only from a trusted local session and do not expose stdin/stdout to the network; `--root` is a convention boundary — do not enable `runCommands` on a directory containing untrusted content.
- Client config example: [examples/mcp-config.json](examples/mcp-config.json); fields and examples: [docs/MCP_TOOLS.md](docs/MCP_TOOLS.md) (Chinese); integration notes: [docs/INTEGRATIONS.md](docs/INTEGRATIONS.md) (Chinese).

### CI (the repository's own CI: all 3 jobs pass on hosted runners)

- **Current real hosted result**: all 3 jobs of `.github/workflows/ci.yml` passed on GitHub-hosted runners — run **[53312817758](https://github.com/APImonO/AutoAtlas/actions/runs/53312817758)** (commit `ff2f09b`, 2027-01-02): `build-test` (ubuntu-latest) **290 passed / 0 failed** (27 suites / result lines; 1 `#[cfg(windows)]` badge test is not compiled), 1m39s; `windows-smoke` (windows-latest) **291 passed / 0 failed**, 3m26s, plus release build / demo analyze / assess / gate expected exit 1 / Windows artifact upload; `docs-check` (ubuntu-latest) **PASS 5/5** (Markdown links / archived-doc references / current README·TRUST·GAP_LIST claims), 6s. Both artifacts uploaded; the runners showed only Node.js 20 deprecation warnings (actions/checkout, upload-artifact), with no effect on results.
- **Verified scope**: only the 3 jobs of this repository's `.github/workflows/ci.yml` (ubuntu-latest: `build-test` / `docs-check`; windows-latest: `windows-smoke`). The consumer composite Action [action.yml](action.yml) (`uses: APImonO/AutoAtlas@v0.3.0-preview`, inputs `path` / `args`, default `gate --quiet`), the AI-PR Guardian example on a real PR, macOS hosted runners, fork PR policies, and `github/codeql-action/upload-sarif@v3` / code scanning are **not tested**; the example workflows only have local YAML / structural assertions.
- Consumer repositories can use [action.yml](action.yml) (builds from source each run, no cache); examples: [examples/integrations/github-action.yml](examples/integrations/github-action.yml), [examples/workflows/ai-pr-guardian.yml](examples/workflows/ai-pr-guardian.yml); docs: [docs/CI_AND_IDE.md](docs/CI_AND_IDE.md) (Chinese), [docs/AI_PR_GUARDIAN.md](docs/AI_PR_GUARDIAN.md) (Chinese).

### SBOM and supply chain

- `scripts/sbom.py` (Python stdlib; its only subprocess is `cargo metadata --format-version 1 --locked`) deterministically generates CycloneDX 1.5 [`sbom/autoatlas.cdx.json`](sbom/autoatlas.cdx.json) and [`docs/THIRD_PARTY_NOTICES.md`](docs/THIRD_PARTY_NOTICES.md): currently **114 packages** (root project + 113 third-party), **189 dependency edges**, **109 SPDX + 4 legacy license declarations**, **0 unknown**; repeated generation is byte-stable. Usage: `python3 scripts/sbom.py --write` regenerates; `--check` compares byte-for-byte read-only (identical exit 0, missing / stale exit 1, runtime error exit 2); `--root <DIR>` selects the repository root. See [docs/SUPPLY_CHAIN.md](docs/SUPPLY_CHAIN.md) (Chinese).
- **Limitations**: the SBOM is only a dependency inventory + each crate's `Cargo.toml` `license` metadata declaration (no LICENSE text download, no per-file audit, not legal advice); **no vulnerability scanning** (no cargo audit / RustSec / OSV), no license allow/deny policy, no SBOM signing / attestation, not enforced in CI (run `--check` manually), and no official CycloneDX schema validation; it excludes non-Cargo components such as the Rust toolchain / system libraries / GitHub Actions, and is not binary composition analysis.

## Honest boundaries and limitations

- **Analysis is lightweight static import-level** (regex / tokenizer level), not tree-sitter / LSP / full semantic analysis, and not a SAST replacement: dynamic imports, macro expansion, reflection, Kotlin top-level functions / aliases etc. may be missed or misclassified; only 7 language families are integrated (TS/JS, Python, Java/Kotlin, C/C++, Go, Rust, C#); a module = the directory containing its source files (heuristic); TS parses only the nearest config's `baseUrl` + single-`*` `paths` (no `extends` / project references / package exports).
- **strict evidence boundary**: only required entries in `commands` count as evidence; a `true` command also satisfies evidence (config is trusted); dimensions are still the old checked / partial / not_run; coverage / mutation / built-in SAST are not implemented; SARIF does not count as evidence.
- **Change Proof boundary**: `verified=true` only says the recorded results satisfy the rules; it **does not mean evidence is complete, tests really ran, or the code is correct**. With no signature flags, `proof verify` only does self-integrity; the optional Ed25519 signature (`--signature --public-key`, explicit public key) only proves that the holder of the private key signed `proofHash` — it **does not prove identity, time, or that the records are true**; the independent Node verifier (`scripts/verify_proof.mjs`) and `--allowed-keys` only do hash recomputation + signature verification + a caller-supplied trust allowlist; how a public key is trusted, identity binding, revocation, timestamps, transparency logs and re-verification of the facts remain unimplemented (the verifier does not do full semantic validation and does not read the repository/artifacts). `proof` / `verify` are not new gates.
- **Auto Rewrite boundary**: no built-in model, no token / cost budget, no strong sandbox, no git worktree / commit / PR, no automatic merge / PR automation; **real agents such as Claude Code / Codex are not evaluated** — tests use only a Node fake agent; C3 (using an external LLM to rewrite the prompt itself) is not implemented. Trust Guard is post-hoc detection + re-assessment + rollback, not an OS sandbox; `--in-place` is the looser path of `atlas rewrite`, which rolls back on failure / violation, but hard kills / power loss are not guaranteed.
- **Approval boundary**: Studio approval is a local request-based process: no login / roles / permissions / multi-signature, and approval is not an identity signature; after reload you must save / apply again; runs are synchronous long POSTs with no progress / cancellation; `auto-rewrite` is always isolated, never in-place or out-of-scope.
- **Studio / local API**: local HTTP has Host / Origin / JSON / 4MB-body guards but **no token authentication**; browser and desktop editions write real project files; the English UI is a machine-translated draft + terminology overrides, not professional localization.
- **MCP**: only raw stdio protocol tests, **not tested in real Claude Code / Cursor or other MCP clients**; no auth / multi-tenancy / rate limiting; tool output is data (repository content) — do not treat it as instructions.
- **CI**: the 3 jobs of this repository's `.github/workflows/ci.yml` are verified (ubuntu-latest: `build-test` / `docs-check`; windows-latest: `windows-smoke`); the consumer `action.yml`, AI-PR Guardian on a real PR, macOS hosted runners, fork PRs, and SARIF upload / code scanning remain unverified.
- **Install / auto-update**: Windows x64 preview, unsigned; no MSI/NSIS, no system-wide install, no single-instance, no background service / tray; auto-update is off by default, runs only while the current user is signed in, and missed times are not guaranteed to catch up; the updater only does same-origin GitHub feed + SHA-256 integrity checks, **not a signature**; `--open` behavior on macOS / Linux is not tested in this preview.
- Current real gaps (not marketing promises): [docs/en/GAP_LIST.md](docs/en/GAP_LIST.md). These numbers and tests come from local + GitHub-hosted CI (3 jobs in run 53312817758), not a third-party benchmark / security audit, and do not imply zero false positives on any real repository.

## Testing

```powershell
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
cargo test
```

- **This Windows machine**: `cargo test` **291 passed / 0 failed** (27 suites / result lines; lib + integration tests + doc-tests).
- **GitHub-hosted CI (run [53312817758](https://github.com/APImonO/AutoAtlas/actions/runs/53312817758), commit `ff2f09b`, 2027-01-02)**: `build-test` (ubuntu-latest) `cargo test` **290 passed / 0 failed** (27 suites / result lines; 1 `#[cfg(windows)]` badge test is not compiled, hence 290); `windows-smoke` (windows-latest) **291 passed / 0 failed**; `docs-check` (ubuntu-latest) **PASS 5/5** + independent verifier self-test **281 assertions**.
- In the same run, `build-test` / `windows-smoke` also perform the release build, `analyze` / `assess examples/polyglot-demo`, the `gate` expected exit 1 assertion, and artifact upload (`autoatlas-assessment` / `autoatlas-assessment-windows`, each containing assessment.sarif / passport.md / assessment.json).
- **Studio JS syntax check**: `node --check` passes for `studio/i18n.js`, `studio/app.js`, and `studio/demo-state.js`.
- **Independent verifier self-test**: `node scripts/test_verify_proof.mjs` → **PASS 281 assertions, 0 failed** (no cargo, no network); the fixture in `examples/change-proof-verification/` was generated/signed by the real Rust tools and contains no private key; the same fixture passes Rust `atlas proof verify --signature --public-key` and Node `node scripts/verify_proof.mjs --allowed-keys`. The `docs-check` job runs this self-test.
- These are local + GitHub-hosted ubuntu / windows runner test results, not a third-party security audit, and not a guarantee of accuracy on any repository.

## Project structure

```
AutoAtlas/
  Cargo.toml · Cargo.lock · LICENSE · action.yml
  src/                         # Rust core + CLI
    main.rs / lib.rs / audit.rs / badge.rs / evidence.rs / proof.rs / ...
    adapters/                  # 7 language adapters + mask.rs
  studio/                      # browser Studio frontend (index.html / app.js / style.css / demo-state.js / i18n.js)
    screenshots/               # 35–38: wizard / English evidence and approval UI
    README.md
  desktop/                     # optional Tauri v2 desktop shell
  docs/                        # INSTALL / USAGE / UPDATES / ARCHITECTURE / CHANGE_PROOF / VERIFY_PROOF / EVIDENCE_CHAIN / MCP_TOOLS / SUPPLY_CHAIN / THIRD_PARTY_NOTICES / ...
    en/                        # English core docs (INSTALL / USAGE / UPDATES / ARCHITECTURE / CHANGE_PROOF / GAP_LIST)
    assets/                    # architecture SVG / PNG
  examples/                    # polyglot-demo, adapter-fixtures, integrations/, workflows/, harness/, change-proof-verification/
  scripts/                     # install.ps1, update.ps1, test-install.ps1, test-update.ps1, atlas-link.*, sbom.py, check_docs.py, verify_proof.mjs, test_verify_proof.mjs, pre-commit
  sbom/                        # autoatlas.cdx.json (CycloneDX 1.5; generated by scripts/sbom.py)
  tests/                       # Rust integration tests (24 *.rs files)
  .github/workflows/ci.yml     # build-test / windows-smoke / docs-check
```

- Architecture and module boundaries: [docs/en/ARCHITECTURE.md](docs/en/ARCHITECTURE.md); [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) (Chinese) · Diagram: [docs/assets/autoatlas-architecture.svg](docs/assets/autoatlas-architecture.svg) (PNG preview: [autoatlas-architecture.png](docs/assets/autoatlas-architecture.png)).

## Keep reading

- Install / offline / upgrade & uninstall / self-check: [docs/en/INSTALL.md](docs/en/INSTALL.md); [docs/INSTALL.md](docs/INSTALL.md) (Chinese) · Usage guide: [docs/en/USAGE.md](docs/en/USAGE.md); [docs/USAGE.md](docs/USAGE.md) (Chinese) · Auto-update: [docs/en/UPDATES.md](docs/en/UPDATES.md); [docs/UPDATES.md](docs/UPDATES.md) (Chinese)
- Architecture: [docs/en/ARCHITECTURE.md](docs/en/ARCHITECTURE.md) · Evidence chain: [docs/EVIDENCE_CHAIN.md](docs/EVIDENCE_CHAIN.md) (Chinese) · Change Proof: [docs/en/CHANGE_PROOF.md](docs/en/CHANGE_PROOF.md) · Independent verification: [docs/en/VERIFY_PROOF.md](docs/en/VERIFY_PROOF.md) · Quality gates: [docs/QUALITY_GATES.md](docs/QUALITY_GATES.md) (Chinese) · Structure policy: [docs/STRUCTURE_POLICY.md](docs/STRUCTURE_POLICY.md) (Chinese)
- Auto Rewrite: [docs/AUTO_REWRITE.md](docs/AUTO_REWRITE.md) (Chinese) · Auto Prompt and approval: [docs/AUTO_PROMPT.md](docs/AUTO_PROMPT.md) (Chinese) · Managed block / `atlas link`: [docs/ATLAS_LINK.md](docs/ATLAS_LINK.md) (Chinese) · MCP: [docs/MCP_TOOLS.md](docs/MCP_TOOLS.md) (Chinese)
- Integrations / CI: [docs/INTEGRATIONS.md](docs/INTEGRATIONS.md) (Chinese) · [docs/CI_AND_IDE.md](docs/CI_AND_IDE.md) (Chinese) · [docs/AI_PR_GUARDIAN.md](docs/AI_PR_GUARDIAN.md) (Chinese) · Trust benchmarks: [docs/TRUST_BENCHMARKS.md](docs/TRUST_BENCHMARKS.md) (Chinese) · Current gaps: [docs/en/GAP_LIST.md](docs/en/GAP_LIST.md) · Studio: [studio/README.md](studio/README.md) (Chinese) · Desktop: [desktop/README.md](desktop/README.md) (Chinese)
- Supply chain: [docs/SUPPLY_CHAIN.md](docs/SUPPLY_CHAIN.md) (Chinese) · Third-party notices: [docs/THIRD_PARTY_NOTICES.md](docs/THIRD_PARTY_NOTICES.md) (Chinese) · SBOM: [sbom/autoatlas.cdx.json](sbom/autoatlas.cdx.json)
- Other docs (Chinese): [README](README.md) · [INSTALL](docs/INSTALL.md) · [USAGE](docs/USAGE.md) · [UPDATES](docs/UPDATES.md) · [ARCHITECTURE](docs/ARCHITECTURE.md) · [CHANGE_PROOF](docs/CHANGE_PROOF.md) · [GAP_LIST](docs/GAP_LIST.md)

## License

**Apache License, Version 2.0 (Apache-2.0)**. Full terms in [LICENSE](LICENSE). You may redistribute, modify, and use it commercially under Apache-2.0 (keep copyright and license notices, state changes in modified files, etc.); the license includes an express patent grant and the software is provided "AS IS", without warranties. Third-party dependencies retain their own licenses.
