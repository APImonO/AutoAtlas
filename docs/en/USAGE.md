# AutoAtlas usage guide: get started in 3 minutes (Windows x64 preview)

> [中文](../USAGE.md) | **English**
> For people who already have `atlas` installed; for install / uninstall / offline, see [INSTALL.md](INSTALL.md).
> Version: **v0.3.0-preview**. Unless stated otherwise, commands are run in **your project root**; the `PATH` argument of `atlas <cmd> [PATH]` defaults to `.`.
> Status: preview, binaries are unsigned; not-implemented / untested parts are marked explicitly below.

## 0. First check that it runs

```powershell
atlas --version      # atlas 0.3.0
atlas --help
```

If `atlas` is not recognized after the one-command install: open a **new terminal** (so the User PATH takes effect), or use the full path `& "$env:LOCALAPPDATA\AutoAtlas\bin\atlas.exe" --version`; or use your custom path if `InstallDir` was changed.

## 1. Most-used commands (zero configuration)

| I want to… | Command | Exit code |
|---|---|---|
| See the quality verdict of the repo | `atlas audit .` | `0` pass (PASS / PASS_WITH_ADVISORY) · `1` BLOCKED or UNKNOWN (fail closed) · `2` usage/execution error |
| Get machine-readable results | `atlas audit . --json` | same as above (stdout is a single JSON, `kind: "autoatlas.audit"`) |
| See the evidence chain | `atlas evidence . --json` | `0` output produced (even if verdict is BLOCKED/UNKNOWN) · `2` missing/bad input |
| Generate a shareable badge | `atlas badge . --out docs/badge.svg` | `0` written (even if BLOCKED) · `2` error; **not a gate** |
| CI gate | `atlas gate .` | `0` / `1` / `2` (same semantics as audit) |
| Open the graphical workbench | `atlas studio .` | server stays running, `Ctrl+C` to stop |

### 1.1 `atlas audit .` — one command gives the verdict

```powershell
atlas audit .
atlas audit . --json
atlas audit examples/polyglot-demo
```

- **Zero configuration**: no `atlas init` needed; static evaluation only by default — it does **not** execute `commands:` in `.autoatlas/quality.yaml` and does not use the network; respects an existing baseline.
- Writes `.autoatlas/` artifacts (`assessment.json`, `project.map.json`, `assessment.sarif`, `passport.md`, `report.md`, `dependency.graph.json`, `structure-plan.json`, etc.) — these feed `evidence`, `badge --from-json` and `auto-prompt`.
- Output shape (the bundled `examples/polyglot-demo`, which deliberately contains a dependency cycle and boundary violations):

  ```text
  AutoAtlas Audit — polyglot-demo
  Verdict: BLOCKED
  blocking: 8  advisory: 1  cycles: 4  boundary: 4  unresolved: 0  languages: 4
  ```

  Exit code `1` is expected here. A clean repo should be `PASS` / exit `0`.
- In PowerShell use `$LASTEXITCODE` to inspect the result. With `--json`, stdout is a single compact JSON; the exit code still follows the verdict.
- To tune rules/thresholds: `atlas init .` creates `.autoatlas/quality.yaml` (`--force` overwrites an existing file). It works without editing it.

### 1.2 `atlas evidence . --json` — read-only evidence chain

```powershell
atlas evidence . --json
atlas evidence . --out .autoatlas/evidence.json
atlas evidence . --json --run <run-id>
```

- Read-only projection of the existing `.autoatlas/assessment.json` + `.autoatlas/project.map.json` into `autoatlas.evidence` v1: module → finding → evidence events, plus `gaps[]` / `unknowns[]`. **It does not re-analyse, run commands, change the verdict or write assessment**; `--out <file>` is the only write.
- Missing input or bad JSON → exit `2` (run `atlas audit .` first, or `atlas assess .` / `atlas analyze .` to generate artifacts).
- Producing output is exit `0`, **even if the verdict is BLOCKED / UNKNOWN** — it is a reporter, not a gate.
- `--run <id>` additionally reads `.autoatlas/runs/<id>/run.json` and projects that rewrite run's attempts and real before/after comparisons (an old run without snapshots falls back to the attempt sequence; no diff is invented); run id must be a single directory name.
- Full fields/semantics: [docs/EVIDENCE_CHAIN.md](../EVIDENCE_CHAIN.md) (Chinese).

### 1.3 `atlas badge . --out docs/badge.svg` — shareable badge

```powershell
atlas badge . --out docs/badge.svg
atlas badge --from-json .autoatlas/assessment.json --out docs/badge.svg
atlas audit . --json | atlas badge --from-json - --out docs/badge.svg
```

- Deterministic shields-style SVG: left segment `AutoAtlas`, right segment `<VERDICT> · <N> blocking`, coloured by verdict; rendered locally, no network, no timestamp or random ids; the same input produces byte-identical output.
- Without `--out` it writes to stdout; with `--out` it creates parent directories.
- Re-render from existing JSON: `--from-json <FILE|->` accepts the compact JSON from `atlas audit --json` or a full `assessment.json`; `-` reads stdin. Input encoding is detected by BOM: **UTF-8 (with or without BOM) or UTF-16LE/BE with BOM** (no BOM → UTF-8). PowerShell 5.1's `>` writes UTF-16LE BOM and `badge --from-json` can read it; other tools should take care of encoding themselves.
- **`badge` is a renderer: successful output is exit `0` (even if verdict=BLOCKED); errors are exit `2`. For gates look at `audit` / `gate`.**
- Reference `docs/badge.svg` from your README with Markdown image syntax (alt text is up to you); this repository provides no online badge service and ships no pre-built badge file.

## 2. Atlas Studio (graphical workbench)

> **Recommended: the browser Studio bundled with the Lite install (`-Lite`, about 3.5 MB)** — only the `atlas` CLI is needed (the CLI zip contains the `ui\` web assets); **no desktop shell and no WebView2**. A Full install (default, about 19.4 MB) additionally provides the optional native desktop window.

### 2.1 Lite mode: `atlas studio . --open` (recommended)

In the project directory:

```powershell
atlas studio . --open               # start the browser Studio and open http://127.0.0.1:4317/ in the default browser
atlas studio . --open --port 4320   # another port
atlas studio .                      # do not open a browser: only start the server and print the URL
```

- `--open`: after the server starts, opens the default browser (verified on Windows: the server starts and the default browser opens; macOS uses `open`, Linux `xdg-open` — untested in this preview). If opening fails it prints `warning: could not open the default browser ...; open <url> manually` — **open the URL printed in the terminal yourself** (default `http://127.0.0.1:4317/`); `--port` changes the port.
- If you get `unexpected argument '--open'`: your binary is an older version; use `atlas studio .` and open the printed `http://127.0.0.1:4317/` yourself, or reinstall the current release.
- The server listens on loopback `127.0.0.1` only; `Ctrl+C` stops it. It uses the bundled `bin\ui\` static assets: **no source repository, no WebView2**.
- The browser version and the desktop version share the same Studio UI (the "what you can do" list below applies to both).

### 2.2 Optional: the Full install's desktop window

- A full install (default, without `-Lite`) additionally installs `studio\`: `autoatlas-desktop.exe` + `WebView2Loader.dll` + `ui\`. If you only need the browser Studio use `-Lite` (recommended; saves about 15 MB of download); install Full for a standalone native window / offline desktop app.
- Start it (pass the project path):

  ```powershell
  & "$env:LOCALAPPDATA\AutoAtlas\studio\autoatlas-desktop.exe" D:\path\to\your\project
  # or: $env:AUTOATLAS_PROJECT_ROOT = "D:\path\to\your\project"; & "$env:LOCALAPPDATA\AutoAtlas\studio\autoatlas-desktop.exe"
  ```

  Microsoft Edge WebView2 Runtime is required; `autoatlas-desktop.exe` and `WebView2Loader.dll` must be in the same directory. The desktop shell probes for a free loopback port from 4317 and embeds the same Studio server; the project path comes from the first argument or `AUTOATLAS_PROJECT_ROOT` (if omitted, it defaults to the build machine's example repository, which usually does not exist).
- **Bundled UI assets**: both the CLI zip and the Studio zip contain the `ui\` web assets (installed as `bin\ui\` and `studio\ui\`); `atlas studio .` / the desktop shell use the `ui\` next to the executable (after `$env:AUTOATLAS_STUDIO_DIR` and `<project>\studio`, and before source paths); no source repository or network is needed. You can also set `$env:AUTOATLAS_STUDIO_DIR` explicitly to a directory containing `index.html`. Lite has only `bin\ui\`, with no `studio\`.
- **What you can do** (see [studio/README.md](../../studio/README.md) (Chinese), [desktop/README.md](../../desktop/README.md) (Chinese)):
  - Audit badges on the dependency graph / module cards (blocked / advisory / pass / unknown / not_run + finding counts); Inspector shows module → finding → evidence events, gaps;
  - Run selector and **real** before/after comparisons (only recorded values; no snapshot → "not recorded"; no invented diffs);
  - Human review: approved / rejected / needs_work / unreviewed + note → `.autoatlas/reviews.json`; **recorded only, does not change the gate verdict / findings / badge**;
  - **Evidence-driven draft / Auto Rewrite (`#auto-section`)**: once evidence is loaded and a module selected, the Inspector offers a read-only preview `POST /api/auto/draft {write:false}` (id / hash / evidenceHash / blockers / scope / gaps / unknowns / full prompt; deterministic, no LLM; writes nothing and runs no agent) → explicit "save draft" (writes only `.autoatlas/auto/prompts/`) → explicit apply (requires the exact hash; copies it to the active prompt) → **explicit approval checkbox** plus an agent command and limits before `POST /api/auto/rewrite` starts an isolated run. Without the checkbox / command nothing is started; see [docs/AUTO_PROMPT.md](../AUTO_PROMPT.md) (Chinese) and [studio/README.md](../../studio/README.md) (Chinese);
  - File tree / `Ctrl+P` opens real source files and saves edits (`baseHash` conflict → 409 dialog, history restore, find/replace);
  - Structure refactoring (forbid/allow dependencies → extract/rename/lock → compile plan → task DAG / prompt) and the Auto Rewrite dialog.
- Both the browser `atlas studio .` and the desktop app read and write your project for real (prompt/task artifacts go to `.autoatlas/`; editor `Ctrl+S` writes source files). When unsure, protect your worktree with git or try a temporary copy.

## 3. Fixing AI-written code: evidence first → draft → human approval before execution

> Goal: fixes with a clear SCOPE, re-verification before/after, budgets and rollback. AutoAtlas **does not bundle an LLM** and does not merge or open PRs for you.

### 3.1 Recommended loop (`auto-prompt` → `auto-rewrite`)

**Prerequisite**: you have run `atlas audit .` in the project (generating `.autoatlas/assessment.json` and `project.map.json`) and there is **at least one blocking finding with files**. No blocker, only advisories, or a blocker without files → `auto-prompt` exits 2 (no generation, no guessed SCOPE).

1. **Preview the draft** (read-only by default: writes no files, runs no agent, runs no verification commands):

   ```powershell
   atlas auto-prompt .
   atlas auto-prompt . --json            # draft JSON to stdout
   ```

   The output gives `id` (default `auto-<first 12 hex of evidenceHash>`), `hash` (prompt sha256), `evidenceHash`, verdict, blocking count, scope, gaps, and prints the activation command.
2. **Write the draft file** (writes only `.autoatlas/auto/prompts/<ID>.md` and `<ID>.json`; the active prompt is untouched):

   ```powershell
   atlas auto-prompt . --write
   atlas auto-prompt . --id my-fix --write
   ```

   An existing id is overwritten with this run's draft/hash; `.autoatlas/prompts/` (active) is never touched.
3. **Human reads the draft → explicit activation** (`--apply` requires both `--expect-hash <HASH>` and `--yes`; a stale hash, draft inconsistency or expired evidence is rejected):

   ```powershell
   atlas auto-prompt . --apply <ID> --expect-hash <HASH> --yes
   ```

   On success it prints `AutoAtlas Auto Prompt - applied <ID>`; the active prompt is `.autoatlas/prompts/<ID>.md` and the applied record is `.autoatlas/auto/prompts/<ID>.applied.json`. **This step also does not run an agent.**
4. **Explicit approval and run** (local, isolated, bounded; `--approve <ID>:<HASH>` must match both the current draft and the applied active prompt, and the evidence must still be fresh):

   ```powershell
   atlas auto-rewrite . --approve <ID>:<HASH> --agent-cmd "<your local CLI agent command>"
   # example (command shape only; not tested against a real agent):
   # atlas auto-rewrite . --approve auto-<12 hex>:<sha256> --agent-cmd "claude -p"
   ```

   - Defaults: at most **2** attempts; total wall clock **900s** (hard limit 3600); at most **20** changed files (hard limit 200); `--run-commands` is required to run `quality.yaml` commands.
   - **Always isolated**: the agent edits a copy in `.autoatlas/runs/<run-id>/workspace`; the original working tree is untouched. There is **no** `--in-place` / `--allow-out-of-scope` / `--no-baseline` / `--sarif` / `--timeout-secs` / `--id` flag here.
   - If `--agent-cmd` is omitted the environment variable `ATLAS_AGENT_CMD` is used; neither → exit 2, **no agent is started** (even if the repo is already green, a command is required first).
   - Optional `--max-attempts`, `--max-total-seconds`, `--max-changed-files`, `--run-commands`, `--json` (`--json` passes `run.json` through).
   - Exit codes: `0` passed / already_green; `1` exhausted / violation / budget_exceeded etc.; `2` error or pre-check rejection (no run created, no agent started).
   - **CI never calls `auto-rewrite`** — it is a local, human-driven tool. A gate verdict of `passed` is not a human code review; look at the diff and run your project tests before merging.

> Remember the order: **`audit` → `auto-prompt` (view/write draft) → `--apply --expect-hash --yes` (activate) → `--approve ID:HASH` (approve and run)**. Missing any step means no agent is started.

#### 3.1.1 The same loop inside Studio (graphical panel; good for newcomers)

1. Run `atlas studio . --open` (the Lite browser Studio is enough; on older versions use `atlas studio .` and open the printed URL). Click a module (e.g. `ts/billing`) → the Inspector's **AI auto-fix** panel turns the evidence into a **read-only preview** of a deterministic draft (`POST /api/auto/draft {write:false}`; writes nothing, runs no agent).
2. Check the **hash / scope / blockers / gaps / full prompt** → "save draft" (writes only `.autoatlas/auto/prompts/<id>.*`) → "apply this draft" (writes the active prompt; still no agent).
3. Enter the agent command and limits (defaults maxAttempts=2 / maxTotalSeconds=900 / maxChangedFiles=20; runCommands unchecked by default) → **tick "I have reviewed and approve this hash"** → "approve and run". Only then does `POST /api/auto/rewrite` happen; the backend verifies approve hash, active prompt hash and evidenceHash all match; any mismatch/staleness → 400 and no agent is started.
4. When done a new run appears and is selected → the Inspector shows the real **before → after** comparison; the original project is unchanged (isolated copy). **No in-place, no out-of-scope, no automatic merge/PR; CI never calls it.**
5. If the evidence changes, the draft refreshes into a new read-only preview; old saved/applied/approval records are cleared in the UI and must be saved/applied/approved again (stale). Studio does not read old saved/applied state from disk (after a reload, save/apply again).

> This panel appears only after real API evidence has loaded; there is no such panel in offline/demo state.

### 3.2 Manual / looser loop: `atlas rewrite ...`

```powershell
atlas rewrite . --agent-cmd "claude -p" --max-attempts 3 --timeout-secs 600
```

- Isolated by default: the agent edits a copy in `.autoatlas/runs/<run-id>/workspace`; the original project is untouched and you merge after review. Add `--in-place` to edit the original project directly (snapshot first; rollback on failure/violation/budget overrun).
- Common flags: `--task <ID>` (use `.autoatlas/prompts/<ID>.md` for the first attempt), `--max-attempts` (default 3), `--timeout-secs` (default 600, per-attempt agent timeout), `--max-total-seconds` (default 1800, whole-run wall clock), `--max-changed-files` (default 50), `--run-commands`, `--sarif <FILE>` (repeatable), `--allow-out-of-scope`, `--no-baseline`, `--id <RUN_ID>`, `--json`.
- Trust Guard: editing policy/baseline/structure-policy, going out of SCOPE, or exceeding a budget → fail closed (exit 1), recorded in `run.json` / `summary.md`. It is **post-hoc detection + re-evaluation + rollback**, not an OS sandbox.
- `--agent-cmd` is just a shell command whose stdin receives the prompt (Windows via `cmd.exe /D /S /C`). Real Claude Code / Codex etc. were not tested in this release; make sure your agent reads the prompt from stdin and edits files in the given working directory, or wrap it in your own wrapper.
- Other entry points: `atlas fix-prompt .` (turns current blocking findings into a fix prompt with SCOPE; `--print`), `atlas prompt . --goal "..." --module <m>` / `--scope <glob>` (task card + prompt).
- Full rules / Trust Guard / recovery: [docs/AUTO_REWRITE.md](../AUTO_REWRITE.md) (Chinese).

### 3.3 Limitations

- **No bundled LLM**: `auto-prompt` is a deterministic draft (plain string assembly; no network model, no generative API). Using an external LLM to rewrite/polish the prompt itself is not part of this version.
- No built-in model, no auto-merge/PR automation, no token/cost budget, no strong sandbox. Studio's `#auto-section` follows the same chain (read-only preview → save → apply → tick approval → approve and run), but it remains a **local request-based** control: no login/roles/permissions/multi-signature; approval is not an identity signature; after reload save/apply again; the run is a long synchronous POST with no progress/cancel.
- `auto-rewrite` only accepts `--approve` for mandatory approval; do not try to call it in CI or unattended scripts.
- The fix quality of a real LLM agent was not evaluated in this release; tests use a Node fake agent.

### 3.3.1 Evidence proof for a change: `atlas proof` / `atlas proof verify`

`atlas proof` projects the **recorded facts** of a rewrite run (run status, verdict, attempt before/after snapshots, changed files/scope/budget, executed command checks, gaps, prompt hash and artifact sha256) into an `autoatlas.change_proof` file; `atlas proof verify` recomputes `proofHash` offline and checks internal consistency (to detect accidental tampering).

```powershell
atlas proof . --run <RUN_ID> --json --out .autoatlas/change-proof.json
atlas proof . --json            # without --run: the newest run by startedAt
atlas proof verify .autoatlas/change-proof.json
# valid exit0; tampered/invalid exit1; unreadable/usage error exit2
```

- **`verified=true` only means "the recorded results satisfy the rules"**: run.status=passed, finalVerdict ∈ {PASS, PASS_WITH_ADVISORY}, policyViolations/outOfScopeFiles empty, budget.exceeded=false; a missing item or an unrecorded one → `false + reason`. It **does not mean the evidence is complete, tests really ran, or the code is correct**.
- **Not a signature, not provenance, not re-verification**: no identity/public key/timestamp/transparency log; `verify` only proves the proof file is internally consistent and unchanged; it does not re-read the repo or re-run the agent/commands. Old runs without before/after → `null` + gaps; nothing is invented.
- Full schema / proofHash algorithm / limitations: [docs/en/CHANGE_PROOF.md](CHANGE_PROOF.md).

## 4. Let coding agents read AutoAtlas first: `atlas link .`

```powershell
atlas link .                 # write/update the managed block in AGENTS.md, CLAUDE.md, .cursor/rules/autoatlas.mdc
atlas link . --dry-run       # only show would-create / would-append / would-replace; writes nothing; exit 0
atlas link . --check         # CI: changes pending exit 1, up to date exit 0, error exit 2; writes nothing
atlas link . --json          # JSON array output
atlas link --root D:\repo    # alternative to the positional path
```

- Touches only the AutoAtlas managed block in those three target files (created if missing; `.cursor\rules\` etc. are created as needed); content outside the block is preserved byte-for-byte; repeated runs are idempotent.
- Detailed block content/format/conflict handling: [docs/ATLAS_LINK.md](../ATLAS_LINK.md) (Chinese).

## 5. MCP: connect a supporting client

`atlas mcp --root <absolute project path>` runs a **stdio** MCP server (the client spawns the process and talks over stdin/stdout; not an HTTP service, no listening port). Client configuration shapes differ; example:

```json
{
  "mcpServers": {
    "autoatlas": {
      "command": "C:\\Users\\<you>\\AppData\\Local\\AutoAtlas\\bin\\atlas.exe",
      "args": ["mcp", "--root", "D:\\path\\to\\your\\project"]
    }
  }
}
```

Registered tools (source of truth: `src/mcp.rs`): `atlas_get_project_map`, `atlas_get_dependency_graph`, `atlas_get_quality_passport`, `atlas_run_gate`, `atlas_generate_task_prompt`, `atlas_generate_fix_prompt`, `atlas_compile_structure`, `atlas_get_structure_policy`, `atlas_list_plans`, `atlas_list_rewrite_runs`. See [docs/MCP_TOOLS.md](../MCP_TOOLS.md) (Chinese).

> This release only tested MCP at the local protocol level; **no real external MCP client was exercised**.

## 6. CI: only read-only / gate commands, never auto-rewrite

```powershell
atlas audit . --json        # machine-readable + exit code: 0 pass / 1 BLOCKED·UNKNOWN / 2 error; single JSON on stdout
atlas gate .                # same exit codes; --quiet for less output
atlas gate . --run-commands # only with this flag are quality.yaml commands: executed
atlas evidence . --json     # output produced exit 0 (even if BLOCKED); missing artifacts exit 2
atlas link . --check        # optional: managed block stale → exit 1, up to date → 0
```

- **`gate` currently has no `--json`**: for machine-readable output use `atlas audit . --json` (`kind: "autoatlas.audit"`) or `atlas evidence . --json`; gate decisions come from the `audit` / `gate` exit codes.
- `atlas audit . --json` writes a single JSON to stdout; do not mix stderr in. PowerShell 5.1's `>` writes UTF-16LE BOM, which `badge --from-json` can read; other consumers should use `atlas evidence . --out <file>` (UTF-8) or manage encoding themselves.
- **Do not call `auto-rewrite` / `rewrite` in CI** (they try to start an agent). CI can also just run `gate` (optionally `--run-commands` / `--sarif`).
- `atlas proof` / `atlas proof verify` record a finished rewrite run as a proof and self-check it offline — **not a new gate and not a signature**; gates are still `audit` / `gate` (see §3.3.1).
- Integration docs and example workflows: [docs/CI_AND_IDE.md](../CI_AND_IDE.md) (Chinese), [docs/AI_PR_GUARDIAN.md](../AI_PR_GUARDIAN.md) (Chinese), [action.yml](../../action.yml) at the repo root.
- Current CI status: this repository's `.github/workflows/ci.yml` is green across all three jobs on GitHub-hosted runners (run **53312817758**, commit `ff2f09b`): `build-test` (`ubuntu-latest`, 1m39s) **290 passed / 0 failed / 27 suites**; `windows-smoke` (`windows-latest`, 3m26s) **291 passed / 0 failed / 27 suites** + the demo analyze/assess/gate contract; `docs-check` (`ubuntu-latest`, 6s) **PASS 5/5**. The macOS hosted runner, fork PRs, `action.yml` as a consumer Action in a real PR, and SARIF upload / code scanning remain untested (see [CI_AND_IDE.md](../CI_AND_IDE.md) (Chinese)).

## 7. FAQ & command cheat sheet

| Question | Answer |
|---|---|
| Does `audit` run my tests / lint? | No. Static by default; `commands:` in `quality.yaml` only run when `assess` / `gate` / `rewrite` is explicitly given `--run-commands` (`audit` never does). `auto-rewrite` also only runs them with `--run-commands`. |
| What files does `audit` write? | `.autoatlas\` artifacts: `assessment.json`, `project.map.json`, `passport.md`, `report.md`, `assessment.sarif`, `dependency.graph.json`, `structure-plan.json`, etc. |
| Is exit code 1 a broken command? | No — it is a blocked gate (BLOCKED) or an undecidable result (UNKNOWN, fail closed). Exit code 2 is a usage/execution error (stderr explains). |
| Why is `evidence` exit 0 when the verdict is BLOCKED? | It is a reporter: successful projection is 0. Gates look at `audit` / `gate`. |
| Can `badge` be used as a gate? | No. Successful rendering is exit 0. |
| Does `auto-prompt` change my files / run an agent? | Not by default (prints only); `--write` only writes `.autoatlas/auto/prompts/` drafts; `--apply ... --yes` only copies to the active prompt; **none of them run an agent**. |
| Did `auto-rewrite` change my original project? | No. Always isolated in `.autoatlas/runs/<run-id>/workspace`; you review and merge yourself. |
| Why does `auto-prompt` exit 2? | Run `atlas audit .` first to generate artifacts; at least one blocking finding with files is required; stale hash/evidence must be regenerated and reviewed again; see stderr for the reason. |
| How do I see a run's result / before-after? | `.autoatlas/runs/<id>/run.json`, `summary.md`; `atlas evidence . --run <id>`; Studio's run selector (shows only recorded values; "not recorded" otherwise). |
| Can `atlas proof` / `verify` be used as a signature or new verification? | No. `proof` projects a recorded rewrite run into `autoatlas.change_proof` (a reporter: success exit 0 even if `outcome.verified=false`); `verify` recomputes `proofHash` to check the file's self-consistency (valid 0 / tampered or invalid 1 / unreadable or usage 2). **Self-integrity only: not a cryptographic signature, not provenance/identity proof, does not re-verify the recorded facts**; not a new gate either (gates: `audit` / `gate`). See §3.3.1 and [docs/en/CHANGE_PROOF.md](CHANGE_PROOF.md). |
| Can Studio approve auto-rewrite? | Yes, but only explicitly: `#auto-section` read-only preview → save draft → apply (exact hash required) → tick approval + enter agent command/limits → run. Without the tick / command nothing runs. No login/roles/multi-signature; approval is not an identity signature; long synchronous POST, no progress/cancel. See §3.1.1. |
| How do I freeze/view a baseline? | `atlas baseline set .` freezes the fingerprints of current findings; `atlas baseline status .` shows the count. |
| Where are generated prompts? | Regular tasks: `.autoatlas/prompts/<ID>.md`; auto-prompt drafts: `.autoatlas/auto/prompts/<ID>.md` + `<ID>.json`. |
| How do I choose between `-Lite` and the default `full`? | **Lite** is recommended (`-Lite`, about 3.5 MB download): installs only the CLI + bundled `ui\`, uses the browser Studio `atlas studio . --open`, needs no WebView2, directory has only `bin\` + `install.json`. For a native desktop window/offline desktop app choose the default **Full** (about 19.4 MB, adds `studio\` desktop shell + WebView2). Re-running `-Lite` after Full removes the old `studio\`. See [INSTALL.md §2.1](INSTALL.md). |
| Studio says it cannot find assets? | Check that `bin\ui\index.html` exists (Lite has only this copy; Full also has `studio\ui\index.html`); do not omit `ui\` in manual extraction; or set `$env:AUTOATLAS_STUDIO_DIR` to a directory containing `index.html`. |
| `atlas studio . --open` says `unexpected argument '--open'` / did not open a browser? | The current build includes `--open`, verified on Windows to open the default browser; if an older version errors, use `atlas studio .` and open the printed `http://127.0.0.1:4317/` yourself; if `--open` fails, open the URL from the warning manually (`--port` changes the port). |
| How do I enable / disable auto-update? | **Off by default.** At install time add `-AutoUpdate` (e.g. `install.ps1 -Lite -AutoUpdate`; default task `AutoAtlas Auto Update`, daily 09:00, `-TaskName` / `-TaskTime` available); registration failure is only a warning and the install still succeeds (exit 0). Disable: `powershell -NoProfile -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\AutoAtlas\update.ps1" -UnregisterAutoUpdate` (does not uninstall files). You can also manually run `scripts/update.ps1 -RegisterAutoUpdate` / `-CheckOnly`. See §8 and [docs/UPDATES.md](../UPDATES.md) (Chinese). |
| Is auto-update a background daemon / does it notify? | No: it is just a daily Task Scheduler task that runs **while the current user is logged on**. At the scheduled time `update.ps1 -Quiet -NoPath` reads the release feed and only calls `install.ps1` if a newer version exists, keeping the original `installMode`; no tray/notifications/progress/daemon, missed runs are not caught up; same-origin SHA-256 is not a signature. |
| Where do I read about install / uninstall / offline verification? | [INSTALL.md](INSTALL.md). |

### Command cheat sheet (`atlas <cmd> --help` is authoritative)

```text
atlas audit [PATH] [--json]
atlas gate [PATH] [--no-baseline] [--quiet] [--run-commands] [--sarif <FILE>]...
atlas evidence [PATH] [--json] [--out <FILE>] [--run <ID>]
atlas proof [PATH] [--run <ID>] [--json] [--out <FILE>]
atlas proof verify <FILE> [--json]
atlas badge [PATH] [--out <FILE>] [--from-json <FILE|->]
atlas studio [PATH] [--port <PORT>] [--open]             # default 4317
atlas auto-prompt [PATH] [--id <ID>] [--json] [--write]
atlas auto-prompt [PATH] --apply <ID> --expect-hash <HASH> --yes [--json]
atlas auto-rewrite [PATH] --approve <ID>:<HASH> [--agent-cmd <SHELL_CMD>] [--max-attempts 2] [--max-total-seconds 900] [--max-changed-files 20] [--run-commands] [--json]
atlas rewrite [PATH] --agent-cmd <SHELL_CMD> [--task <ID>] [--max-attempts 3] [--timeout-secs 600] [--in-place] [--no-baseline] [--run-commands] [--sarif <FILE>]... [--allow-out-of-scope] [--max-total-seconds 1800] [--max-changed-files 50] [--id <RUN_ID>] [--json]
atlas prompt [PATH] --goal "..." [--module <m>]... [--scope <glob>]... [--id <ID>] [--max-context-chars <N>] [--print]
atlas fix-prompt [PATH] [--id <ID>] [--max-context-chars <N>] [--print] [--run-commands] [--sarif <FILE>]...
atlas link [PATH] [--root <DIR>] [--dry-run | --check] [--json]
atlas mcp [--root <DIR>]
atlas baseline set [PATH] [--sarif <FILE>]...   |   atlas baseline status [PATH]
atlas init [PATH] [--force]
atlas version
```

> `atlas --help` / `atlas <cmd> --help` is the final authority. If `auto-prompt` / `auto-rewrite` / `evidence` / `proof` are missing (or Studio lacks `#auto-section`), you have an older version: reinstall the current `v0.3.0-preview` release with the [INSTALL.md](INSTALL.md) script. If the GitHub Release assets are inconsistent, use the distribution repository's `releases/v0.3.0/SHA256SUMS.txt` as the reference (install offline with `-FromDirectory`).

## 8. Auto-update (off by default; opt in with `-AutoUpdate` or `scripts/update.ps1`)

AutoAtlas does **not** update itself by default. To check and install new versions daily, opt in explicitly:

```powershell
# Option A (recommended): register the current user's daily task at install time (default 09:00, task name AutoAtlas Auto Update)
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -Lite -AutoUpdate

# Custom task name / local daily time (HH:mm, 24-hour; only effective with -AutoUpdate)
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -Lite -AutoUpdate -TaskName "AutoAtlas Auto Update" -TaskTime 09:00

# Option B: register manually after installation (the update.ps1 in the install dir; the repo scripts\update.ps1 also works)
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\AutoAtlas\update.ps1" -RegisterAutoUpdate -InstallDir "$env:LOCALAPPDATA\AutoAtlas"
```

- `-AutoUpdate` at install time registers only **after the install succeeded and `install.json` was written** (no feed fetch, no immediate update); it copies `update.ps1` to `<InstallDir>\update.ps1`, writes `update-state.json.autoupdate`, and creates the current user's daily task. **Registration failure is a warning only** (`installation succeeded, but auto-update was NOT registered` plus a manual retry command); installed files are not rolled back and the installer still exits 0. Skipped with a warning with `-SkipCli`. Without `-AutoUpdate` no `update.ps1` is looked up/downloaded/executed and no task is created.
- At the scheduled time it runs `powershell.exe -NoProfile -ExecutionPolicy Bypass -File "<InstallDir>\update.ps1" -InstallDir "<InstallDir>" -Quiet -NoPath`: reads the release feed → only if a higher version exists calls `install.ps1` (keeping Lite / Full per `install.json.installMode`; never changes PATH) → writes `update-state.json` / `update.log`. Current user only, **runs while logged on** (InteractiveToken), normal privileges, no administrator; no tray/notifications/progress/daemon; missed times are not caught up.
- Manual check (read-only, writes nothing) and manual update:
  ```powershell
  powershell -NoProfile -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\AutoAtlas\update.ps1" -CheckOnly
  powershell -NoProfile -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\AutoAtlas\update.ps1"
  ```
- Cancel the daily task (does not uninstall the product or delete `update.ps1`):
  ```powershell
  powershell -NoProfile -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\AutoAtlas\update.ps1" -UnregisterAutoUpdate
  # custom task name: also pass -TaskName "<name>" -InstallDir "<InstallDir>"
  ```
  On success the task is deleted and `update-state.json.autoupdate.registered=false`; a missing task is fine too.
- Inspect state: `Get-Content "$env:LOCALAPPDATA\AutoAtlas\update-state.json" -Raw`, `update.log`, `schtasks /Query /TN "AutoAtlas Auto Update" /FO LIST /V`.

### Limitations and boundaries

- **Off by default**; only an explicit `-AutoUpdate` or manual `-RegisterAutoUpdate` registers anything. No real signature: the updater depends on the same-origin GitHub feed + SHA-256 (a compromised origin cannot be detected — see the security model in [docs/UPDATES.md](../UPDATES.md) (Chinese)).
- Windows only, current user, runs while logged on; no system service, no tray/notifications; an `-AutoUpdate` registration failure does not fail the installation; `schtasks /TR` has a length limit — a very long `-InstallDir` may fail registration (use a shorter path or register manually).
- Verified: real registration/query/XML/cancellation (`test-install.ps1`'s `-AutoUpdate` cases, unique temporary task names cleaned up in `finally`) and the updater's offline end-to-end run (133 checks). **The scheduled trigger firing / a real online feed update were not waited for**; the fallback download when `update.ps1` is not next to the installer is untested; PS7 untested.
- Authoritative doc: [docs/en/UPDATES.md](UPDATES.md) ([Chinese](../UPDATES.md)).

## 9. Further reading

- Auto-update: [docs/en/UPDATES.md](UPDATES.md) ([Chinese](../UPDATES.md))
- Evidence chain: [docs/EVIDENCE_CHAIN.md](../EVIDENCE_CHAIN.md) (Chinese) · Auto Prompt / approval-gated Auto Rewrite: [docs/AUTO_PROMPT.md](../AUTO_PROMPT.md) (Chinese) · Trust Guard: [docs/AUTO_REWRITE.md](../AUTO_REWRITE.md) (Chinese) · Change Proof: [docs/en/CHANGE_PROOF.md](CHANGE_PROOF.md)
- Managed block: [docs/ATLAS_LINK.md](../ATLAS_LINK.md) (Chinese) · MCP: [docs/MCP_TOOLS.md](../MCP_TOOLS.md) (Chinese) · CI/IDE: [docs/CI_AND_IDE.md](../CI_AND_IDE.md) (Chinese)
- Quality rules: [docs/QUALITY_GATES.md](../QUALITY_GATES.md) (Chinese) · Structure policy: [docs/STRUCTURE_POLICY.md](../STRUCTURE_POLICY.md) (Chinese) · Architecture: [docs/en/ARCHITECTURE.md](ARCHITECTURE.md)
- Gaps and trust boundaries: [docs/en/GAP_LIST.md](GAP_LIST.md) · [docs/TRUST_BENCHMARKS.md](../TRUST_BENCHMARKS.md) (Chinese) · Architecture diagram: [docs/assets/autoatlas-architecture.svg](../assets/autoatlas-architecture.svg) · Install: [INSTALL.md](INSTALL.md)
