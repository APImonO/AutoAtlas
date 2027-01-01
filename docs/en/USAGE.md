# AutoAtlas Usage Guide: get started in 3 minutes (Windows x64 preview)

[中文](../USAGE.md) | **English**

> For people who already have `atlas` installed; for install / uninstall / offline, see [INSTALL.md](INSTALL.md).
> Version: **v0.3.0-preview** (source main `f05b15c`, 281 tests; final refresh 2027-01-01). Unless stated otherwise, run commands from **your project root**; `PATH` in `atlas <cmd> [PATH]` defaults to `.`.
> Status: preview, binaries are unsigned; anything unimplemented / untested is explicitly marked below.

## 0. First, make sure it runs

```powershell
atlas --version      # atlas 0.3.0
atlas --help
```

If after the one-click install `atlas` is not recognized: open a **new terminal** (so the User PATH takes effect); or use the full path `& "$env:LOCALAPPDATA\AutoAtlas\bin\atlas.exe" --version`; or substitute your custom `InstallDir` path.

## 1. Most-used commands (zero configuration)

| I want to… | Command | Exit code |
|---|---|---|
| See the quality verdict for the current repo | `atlas audit .` | `0` pass (PASS / PASS_WITH_ADVISORY) · `1` BLOCKED or UNKNOWN (fail closed) · `2` usage/execution error |
| Get machine-readable results | `atlas audit . --json` | Same as above (stdout contains only one JSON object, `kind: "autoatlas.audit"`) |
| See the evidence chain | `atlas evidence . --json` | `0` produced successfully (even if verdict is BLOCKED/UNKNOWN) · `2` missing/broken input |
| Generate a shareable badge | `atlas badge . --out docs/badge.svg` | `0` written successfully (even when BLOCKED) · `2` error; **not a gate** |
| CI gate | `atlas gate .` | `0` / `1` / `2` (same semantics as audit) |
| Open the graphical workbench | `atlas studio .` | Server stays running; `Ctrl+C` to stop |

### 1.1 `atlas audit .` — one command gives the verdict

```powershell
atlas audit .
atlas audit . --json
atlas audit examples/polyglot-demo
```

- **Zero configuration**: no `atlas init` required first; by default it performs a static assessment only, **does not execute** `commands:` in `.autoatlas/quality.yaml`, and does not use the network; it respects an existing baseline.
- It writes `.autoatlas/` artifacts (`assessment.json`, `project.map.json`, `assessment.sarif`, `passport.md`, `report.md`, `dependency.graph.json`, `structure-plan.json`, etc.) — these are the inputs for later `evidence`, `badge --from-json`, and `auto-prompt`.
- Actual output shape (the repo's `examples/polyglot-demo`, which deliberately contains circular dependencies and boundary violations):

  ```text
  AutoAtlas Audit — polyglot-demo
  Verdict: BLOCKED
  blocking: 8  advisory: 1  cycles: 4  boundary: 4  unresolved: 0  languages: 4
  ```

  Exit code `1` is expected. A clean repository should be `PASS` / exit `0`.
- In PowerShell use `$LASTEXITCODE` to inspect the exit code. With `--json`, stdout contains only one compact JSON object and the exit code still follows the verdict.
- Want to tune rules/thresholds: `atlas init .` generates `.autoatlas/quality.yaml` (`--force` overwrites an existing file). It also runs without any changes to config.

### 1.2 `atlas evidence . --json` — read-only evidence chain

```powershell
atlas evidence . --json
atlas evidence . --out .autoatlas/evidence.json
atlas evidence . --json --run <run-id>
```

- Read-only projection of existing `.autoatlas/assessment.json` + `.autoatlas/project.map.json` into `autoatlas.evidence` v1: module → finding → evidence event, plus `gaps[]` / `unknowns[]`. **No re-analysis, no commands, no verdict change, no assessment writes**; `--out <file>` is the only write.
- Missing input or broken JSON → exit `2` (first run `atlas audit .`, or `atlas assess .` / `atlas analyze .` to generate artifacts).
- Successful output exits `0`, **even when the verdict is BLOCKED / UNKNOWN** — it is a reporter, not a gate.
- `--run <id>` additionally reads `.autoatlas/runs/<id>/run.json` and projects that rewrite run's attempts and real before/after comparisons (old runs without snapshots fall back to the attempt sequence and never fabricate a diff); the run id must be a single directory name.
- Full fields/semantics: [docs/EVIDENCE_CHAIN.md](../EVIDENCE_CHAIN.md) (Chinese).

### 1.3 `atlas badge . --out docs/badge.svg` — shareable badge

```powershell
atlas badge . --out docs/badge.svg
atlas badge --from-json .autoatlas/assessment.json --out docs/badge.svg
atlas audit . --json | atlas badge --from-json - --out docs/badge.svg
```

- Deterministic shields-style SVG: left segment `AutoAtlas`, right segment `<VERDICT> · <N> blocking`, colored by verdict; rendered locally, no network, no timestamps or random ids; identical input produces byte-stable output.
- Without `--out` it prints to stdout; with `--out` parent directories are created automatically.
- Re-render from existing JSON: `--from-json <FILE|->` accepts the compact JSON from `atlas audit --json` or a full `assessment.json`; `-` reads stdin. Input is detected by BOM as **UTF-8 (with or without BOM) or BOM-marked UTF-16LE/BE** (no BOM means UTF-8). PowerShell 5.1's `>` writes a UTF-16LE BOM, which `badge --from-json` can read; for other tools consuming the output, mind the encoding yourself.
- **`badge` is a renderer: a successful write exits `0` (even if verdict=BLOCKED), errors exit `2`. For gating, look at `audit` / `gate`.**
- Reference it in a README with `![AutoAtlas quality](docs/badge.svg)`; this repository provides no online badge service and does not ship a pre-built `docs/badge.svg`.

## 2. Atlas Studio (graphical workbench)

> **Recommended: the browser Studio included with the Lite install (`-Lite`, about 3.5 MB)** — it only needs the `atlas` CLI (the CLI zip contains `ui\` web assets), **no desktop shell and no WebView2**. The Full install (default Full, about 19.4 MB) adds an optional native desktop window.

### 2.1 Lite mode: `atlas studio . --open` (recommended)

In your project directory:

```powershell
atlas studio . --open               # start browser Studio and open http://127.0.0.1:4317/ in the default browser
atlas studio . --open --port 4320   # use another port
atlas studio .                      # do not auto-open a browser: only start the server and print the URL
```

- `--open`: after starting the server, opens the default browser (implemented on Windows; macOS uses `open`, Linux uses `xdg-open`, not tested in this preview). If auto-open fails it prints `warning: could not open the default browser ...; open <url> manually` — **open the URL printed in the terminal manually** (default `http://127.0.0.1:4317/`); `--port` changes the port.
- **`--open` is included in the final `f05b15c` preview CLI build** and was verified on Windows (it launched the default browser; the 5 bundled `ui/` files served correctly). If your binary is an old snapshot (reports `unexpected argument '--open'`), use `atlas studio .` and manually open the `http://127.0.0.1:4317/` URL it prints. macOS/Linux auto-open remain untested.
- The server listens only on loopback `127.0.0.1`; `Ctrl+C` stops it. It uses the `bin\ui\` static assets bundled with the CLI zip: **no source repo, no WebView2**.
- The browser and desktop editions share the same Studio UI (the capabilities below apply to both).

### 2.2 Optional: the Full desktop window

- The Full install (default, without `-Lite`) additionally installs `studio\`: `autoatlas-desktop.exe` + `WebView2Loader.dll` + `ui\`. If you only need browser Studio, use `-Lite` (recommended, about 15 MB less to download); install Full for a standalone native window / offline desktop app.
- Start it (pass the project path):

  ```powershell
  & "$env:LOCALAPPDATA\AutoAtlas\studio\autoatlas-desktop.exe" D:\path\to\your\project
  # or: $env:AUTOATLAS_PROJECT_ROOT = "D:\path\to\your\project"; & "$env:LOCALAPPDATA\AutoAtlas\studio\autoatlas-desktop.exe"
  ```

  Requires Microsoft Edge WebView2 Runtime; `autoatlas-desktop.exe` and `WebView2Loader.dll` must be in the same directory. The desktop shell probes for a free loopback port starting at 4317 and embeds the same Studio service; pass the project path as the first argument or set `AUTOATLAS_PROJECT_ROOT` (unspecified defaults to the build machine's example repo, which usually does not exist).
- **Bundled UI assets**: both the CLI zip and Studio zip include the `ui\` web static assets (installed as `bin\ui\` and `studio\ui\`); `atlas studio .` / the desktop shell use the `ui\` next to the executable (after `$env:AUTOATLAS_STUDIO_DIR` and `<project>\studio`, before source paths), so no source repo and no network are needed. You can also set `$env:AUTOATLAS_STUDIO_DIR` explicitly to a directory containing `index.html`. Lite has only `bin\ui\`, no `studio\`.
- **What you can do** (see [studio/README.md](../../studio/README.md) (Chinese), [desktop/README.md](../../desktop/README.md) (Chinese)):
  - Audit badges on dependency-graph / module cards (blocked / advisory / pass / unknown / not_run + finding count); Inspector module → finding → evidence events, gaps;
  - Run selector and **real** before/after comparisons (only recorded values are shown; without snapshots it says "not recorded" and never fabricates a diff);
  - Human review: approved / rejected / needs_work / unreviewed + note → `.autoatlas/reviews.json`; **records only; never changes gate verdict / findings / badge**;
  - **Evidence-driven draft / Auto Rewrite (`#auto-section`)**: after evidence is loaded and a module selected, the Inspector offers a read-only preview `POST /api/auto/draft {write:false}` (id / hash / evidenceHash / blockers / scope / gaps / unknowns / full prompt; deterministic, no LLM, no disk write, no agent) → explicit "Save draft" (writes only `.autoatlas/auto/prompts/`) → explicit apply (requires the exact hash; only then copies to the active prompt) → **explicit approval checkbox** plus agent command and limits before `POST /api/auto/rewrite` starts an isolated run. Without the checkbox / command, no run starts. See the task-41 notes in the source README and [docs/AUTO_PROMPT.md](../AUTO_PROMPT.md) (Chinese);
  - File tree / `Ctrl+P` to open real source files and edit/save them (`baseHash` 409 conflict dialog, version-history restore, find-and-replace);
  - Structure refactoring (forbid/allow dependencies → extract/rename/lock → compile plan → task DAG / Prompt) and the Auto Rewrite dialog.
- Both the browser edition `atlas studio .` and the desktop edition really read and write your project (Prompt/task artifacts are written to `.autoatlas/`; editor `Ctrl+S` writes back to source files). When unsure, first protect your workspace with git or try a temporary copy.

## 3. Fixing AI-written code: evidence first → draft → human approval before execution

> Goal: give fixes an explicit SCOPE, re-verify before and after, budgets and rollback. AutoAtlas **has no built-in LLM** and does not merge or open PRs for you.

### 3.1 Recommended loop (`auto-prompt` → `auto-rewrite`, C1/C2/C4)

**Prerequisite**: you have already run `atlas audit .` in the project (generating `.autoatlas/assessment.json` and `project.map.json`), and there is **at least one blocking finding with a file**. No blockers, only advisories, or blockers without files → `auto-prompt` exits 2 (generates nothing, never guesses SCOPE).

1. **Preview the draft** (read-only by default: writes no files, runs no agent, runs no verification commands):

   ```powershell
   atlas auto-prompt .
   atlas auto-prompt . --json            # draft JSON to stdout
   ```

   The output gives `id` (default `auto-<first 12 hex of evidenceHash>`), `hash` (prompt sha256), `evidenceHash`, verdict, blocking count, scope, gaps, and prints the activation command.
2. **Write draft files** (writes only `.autoatlas/auto/prompts/<ID>.md` and `<ID>.json`; the active prompt is untouched):

   ```powershell
   atlas auto-prompt . --write
   atlas auto-prompt . --id my-fix --write
   ```

   If the same id already exists, the draft is overwritten with this run's new draft/new hash; `.autoatlas/prompts/` (active) is never touched.
3. **Read the draft yourself → explicitly activate** (`--apply` must be accompanied by `--expect-hash <HASH>` and `--yes`; hash, draft consistency, or stale evidence are all rejected):

   ```powershell
   atlas auto-prompt . --apply <ID> --expect-hash <HASH> --yes
   ```

   On success it prints `AutoAtlas Auto Prompt - applied <ID>`; the active prompt is `.autoatlas/prompts/<ID>.md`, and the applied record is `.autoatlas/auto/prompts/<ID>.applied.json`. **This step also does not run an agent.**
4. **Explicitly approve and run** (local, isolated, bounded budgets; `--approve <ID>:<HASH>` must match both the current draft and the applied active prompt, and the evidence must still be fresh):

   ```powershell
   atlas auto-rewrite . --approve <ID>:<HASH> --agent-cmd "<your local CLI agent command>"
   # example (command shape only; not tested against a real agent):
   # atlas auto-rewrite . --approve auto-1b4996868e66:6e4d…cdcb --agent-cmd "claude -p"
   ```

   - Defaults: at most **2** attempts; total wall time **900s** (hard cap 3600); at most **20** changed files (hard cap 200); only `--run-commands` executes `quality.yaml` commands.
   - **Always isolated**: the agent edits a copy in `.autoatlas/runs/<run-id>/workspace`; the original working tree is untouched; there are **no** `--in-place` / `--allow-out-of-scope` / `--no-baseline` / `--sarif` / `--timeout-secs` / `--id` flags.
   - If `--agent-cmd` is omitted it falls back to the `ATLAS_AGENT_CMD` environment variable; if neither is present → exit 2, **no agent is started** (even if the repo is already green, a command is still required first).
   - Optional: `--max-attempts`, `--max-total-seconds`, `--max-changed-files`, `--run-commands`, `--json` (`--json` passes through `run.json` directly).
   - Exit codes: `0` passed / already_green; `1` exhausted / violation / budget_exceeded etc.; `2` error or preflight refusal (no run created, no agent started).
   - **CI must never call `auto-rewrite`** — it is a local human tool. A gate verdict of `passed` is not a human code review; inspect the diff and run your project tests before merging.

> Remember the order: **`audit` → `auto-prompt` (view/write draft) → `--apply --expect-hash --yes` (activate) → `--approve ID:HASH` (approve execution)**. Skip any step and no agent starts.

#### 3.1.1 Walk the same loop in Studio (C UI, recommended for newcomers)

1. `atlas studio . --open` opens Studio (the browser edition from the Lite install is enough; for older builds use `atlas studio .` and open the printed URL manually). Click a module (e.g. `ts/billing`) → the **AI Auto Fix (C)** panel in the right-hand Inspector turns evidence into a deterministic **read-only preview** (`POST /api/auto/draft {write:false}`; no disk writes, no agent).
2. Inspect **hash / scope / blockers / gaps / full prompt** → click "Save draft" (writes only `.autoatlas/auto/prompts/<id>.*`) → click "Apply this draft" (writes the active prompt; still no agent).
3. Fill in the agent command and limits (defaults maxAttempts=2 / maxTotalSeconds=900 / maxChangedFiles=20; runCommands unchecked by default) → **check "I have reviewed and approve this hash"** → click "Approve and run". Only then does `POST /api/auto/rewrite` fire; the backend again verifies that the approve hash, active prompt hash, and evidenceHash all match exactly; any mismatch/staleness → 400 and no agent is started.
4. On completion a new run appears and is selected automatically → inspect the real **before → after** comparison in the Inspector; the original project is unchanged (isolated copy). **No in-place, no out-of-scope, no auto-merge/PR; never called from CI.**

5. When evidence changes, the draft automatically refreshes to a new read-only preview; old saved/applied/approval state is cleared in the UI and must be saved/applied/approved again (stale). Studio does not read old saved/applied state back from disk (after reload you must save/apply again).

> Studio's C panel only appears after real API evidence has loaded; the offline/demo state does not have it. Real E2E: 2-file cycle + fake agent from preview → save → apply → check approval → run succeeds, new run/before-after comparison appears automatically (auto-flow 22/22); demo probe 4/4 shows 8 blockers / 5 scope; stub 38/38.

### 3.2 Manual / looser loop: `atlas rewrite ...`

```powershell
atlas rewrite . --agent-cmd "claude -p" --max-attempts 3 --timeout-secs 600
```

- **Isolated by default**: the agent edits a copy in `.autoatlas/runs/<run-id>/workspace`; the original project is untouched and you merge after review. Add `--in-place` to edit the original directly (snapshot first; automatic rollback on failure/violation/budget overflow).
- Common flags: `--task <ID>` (use `.autoatlas/prompts/<ID>.md` on the first round), `--max-attempts` (default 3), `--timeout-secs` (default 600, per-agent timeout), `--max-total-seconds` (default 1800, whole-run wall clock), `--max-changed-files` (default 50), `--run-commands`, `--sarif <FILE>` (repeatable), `--allow-out-of-scope`, `--no-baseline`, `--id <RUN_ID>`, `--json`.
- Trust Guard: editing policy/baseline/structure-policy, exceeding SCOPE, or exceeding budgets → fail closed (exit 1), recorded in `run.json` / `summary.md`; it is **post-hoc detection + re-assessment + rollback**, not an OS sandbox.
- `--agent-cmd` is just a shell command to which the prompt is written on stdin (Windows via `cmd.exe /D /S /C`). Real Claude Code / Codex etc. were not tested in this release; make sure your agent reads the prompt from stdin and edits files in the given working directory, or wrap it yourself.
- Other entry points: `atlas fix-prompt .` (turn current blocking findings into a fix prompt with SCOPE; `--print` prints it), `atlas prompt . --goal "..." --module <m>` / `--scope <glob>` (generate task cards + prompts).
- Full rules/Trust Guard/recovery: [docs/AUTO_REWRITE.md](../AUTO_REWRITE.md) (Chinese).

### 3.3 Unimplemented / limitations (honest disclosure)

- **C3 (using an external LLM to rewrite/polish the prompt itself) is not implemented**: `auto-prompt` is a deterministic draft (pure string concatenation; no LLM, no network model, no generative API).
- No built-in model, no auto-merge/PR automation, no token/cost budget, no strong sandbox. Studio has the same pipeline in `#auto-section` (preview→save→apply→check approval→approve and run; real E2E auto-flow 22/22), but it is still a **local approval-based process**: no login/roles/permissions/multi-signature, approval is not an identity signature; after reload you must save/apply again; runs are synchronous long POSTs with no progress/cancel.
- `auto-rewrite` only accepts `--approve` as mandatory approval; do not attempt to call it in CI or unattended scripts.
- The fixing quality of real LLM agents is not evaluated in this release; the tests use a Node fake agent.

### 3.3.1 Produce "evidence proof" for one change: `atlas proof` / `atlas proof verify`

`atlas proof` projects the **recorded facts** of one rewrite run (run status, verdict, attempts before/after snapshots, changed files/scope/budget, executed command_check, gaps, prompt hash and artifact sha256) into an `autoatlas.change_proof` file; `atlas proof verify` recomputes `proofHash` offline and checks internal consistency (guards against accidental modification).

```powershell
atlas proof . --run <RUN_ID> --json --out .autoatlas/change-proof.json
atlas proof . --json            # without --run, takes the newest run by startedAt
atlas proof verify .autoatlas/change-proof.json
# valid exit 0; tampered/invalid exit 1; unreadable/usage error exit 2
```

- **`verified=true` only means "the recorded results satisfy the rules"**: run.status=passed, finalVerdict ∈ {PASS, PASS_WITH_ADVISORY}, policyViolations/outOfScopeFiles empty, budget.exceeded=false; if any item is missing or unrecorded → `false + reason`. It **does not mean the evidence is complete, the tests really ran, or the code is correct**.
- **Not a signature, not provenance, not re-verification**: no identity/public key/timestamp/transparency log; `verify` only proves the proof file is internally consistent and unchanged, and does not re-read the repo or re-run the agent/commands. Old runs missing before/after → `null` + gaps, never fabricated.
- Full schema / proofHash algorithm / limitations: [docs/en/CHANGE_PROOF.md](CHANGE_PROOF.md).

## 4. Make coding agents read AutoAtlas first: `atlas link .`

```powershell
atlas link .                 # write/update the managed block in AGENTS.md, CLAUDE.md, .cursor/rules/autoatlas.mdc
atlas link . --dry-run       # only show would-create / would-append / would-replace; write nothing; exit 0
atlas link . --check         # CI: exit 1 if changes are needed, 0 if up to date, 2 on error; writes nothing
atlas link . --json          # JSON array output
atlas link --root D:\repo    # either this or the positional argument
```

- Only touches the AutoAtlas managed block in these three target files (created if missing; parent directories such as `.cursor\rules\` are created too); bytes outside the block are preserved exactly; repeated runs are idempotent.
- Detailed block content/format/conflict handling: [docs/ATLAS_LINK.md](../ATLAS_LINK.md) (Chinese).

## 5. MCP: connect clients that support MCP

`atlas mcp --root <absolute project path>` runs a **stdio** MCP server (the client starts the process and communicates over stdin/stdout; it is not an HTTP service and does not listen on a port). The client configuration shape varies by application; example:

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

> This release only did local protocol testing for MCP, **not against a real external MCP client**.

## 6. CI: only read-only / gate commands, never auto-rewrite

```powershell
atlas audit . --json        # machine-readable + exit code: 0 pass / 1 BLOCKED·UNKNOWN / 2 error; stdout is a single JSON object
atlas gate .                # same exit codes; --quiet is quieter
atlas gate . --run-commands # only with this explicit flag are quality.yaml commands: executed
atlas evidence . --json     # successful output exits 0 (even when BLOCKED); missing artifacts exit 2
atlas link . --check        # optional: managed block out of date → exit 1; up to date → 0
```

- **`gate` currently has no `--json`**: for machine-readable output use `atlas audit . --json` (`kind: "autoatlas.audit"`) or `atlas evidence . --json`; gate decisions rely on the exit codes of `audit` / `gate`.
- The stdout of `atlas audit . --json` is a single JSON object; do not mix stderr into it. PowerShell 5.1's `>` writes a UTF-16LE BOM, which `badge --from-json` can read; for other consumers use `atlas evidence . --out <file>` (UTF-8) or control the encoding yourself.
- **Do not call `auto-rewrite` / `rewrite` in CI** (they try to start agents). CI can simply run `gate` (optionally `--run-commands` / `--sarif`).
- `atlas proof` / `atlas proof verify` are tools to "record a completed rewrite run as a proof" and to self-verify it offline — **not a new gate and not a signature**; the gate is still `audit` / `gate` (see §3.3.1).
- Integration docs and example workflows: [docs/CI_AND_IDE.md](../CI_AND_IDE.md) (Chinese), [docs/AI_PR_GUARDIAN.md](../AI_PR_GUARDIAN.md) (Chinese), [action.yml](../../action.yml) at the repo root. The example workflows only went through YAML/structural assertions and **have not been tested on a GitHub-hosted runner**.

## 7. FAQ & command cheat sheet

| Question | Answer |
|---|---|
| Does `audit` run my tests / lint? | No. Purely static by default; `commands:` in `quality.yaml` only run when `assess` / `gate` / `rewrite` are given an explicit `--run-commands` (`audit` never runs them). `auto-rewrite` also only runs them with explicit `--run-commands`. |
| Which files does `audit` write? | `.autoatlas\` artifacts: `assessment.json`, `project.map.json`, `passport.md`, `report.md`, `assessment.sarif`, `dependency.graph.json`, `structure-plan.json`, etc. |
| Is exit code 1 a broken command? | No — it is a gate block (BLOCKED) or an undecidable result (UNKNOWN, fail closed). Exit code 2 is a usage/execution error (reason on stderr). |
| Why does `evidence` exit 0 while the verdict is BLOCKED? | It is a reporter: successful projection is 0. For gating, use `audit` / `gate`. |
| Can `badge` be used as a gate? | No. A successful render exits 0. |
| Does `auto-prompt` modify my files / run an agent? | Not by default (prints only); `--write` only writes `.autoatlas/auto/prompts/` drafts; `--apply ... --yes` only copies to the active prompt; **none of them run an agent**. |
| Does `auto-rewrite` modify the original project? | No. It is always isolated in `.autoatlas/runs/<run-id>/workspace`; you review and merge yourself. |
| Why does `auto-prompt` exit 2? | First run `atlas audit .` to generate artifacts; there must be at least one blocking finding with a file; if hash/evidence is stale, regenerate and review again; see stderr for the reason. |
| How do I see a run's result / before-after comparison? | `.autoatlas/runs/<id>/run.json`, `summary.md`; `atlas evidence . --run <id>`; Studio's run selector (shows only real records; otherwise "not recorded"). |
| Can `atlas proof` / `verify` be used as a signature or new verification? | No. `proof` projects a recorded rewrite run into `autoatlas.change_proof` (a reporter: successful output exits 0 even if `outcome.verified=false`); `verify` recomputes `proofHash` to check the file's own consistency (valid 0 / tampered or invalid 1 / unreadable or usage 2). **Self-integrity only: not a cryptographic signature, not provenance/identity proof, and it does not re-verify the recorded facts**; nor is it a new gate (for gating use `audit` / `gate`). See §3.3.1 and [docs/en/CHANGE_PROOF.md](CHANGE_PROOF.md). |
| Can Studio approve auto-rewrite? | Yes, but it must be explicit: `#auto-section` read-only preview → save draft → apply (exact hash required) → check approval + enter agent command/limits → only then run; without checking / entering them no run starts. No login/roles/multi-signature; approval is not an identity signature; synchronous long POST with no progress/cancel. See §3.1.1. |
| How do I freeze/view the baseline? | `atlas baseline set .` freezes the fingerprints of current findings; `atlas baseline status .` shows the count. |
| Where are generated prompts? | Regular tasks: `.autoatlas/prompts/<ID>.md`; auto-prompt drafts: `.autoatlas/auto/prompts/<ID>.md` + `<ID>.json`. |
| How do I choose between `-Lite` and the default `full`? | **Lite** is recommended (`-Lite`, about 3.5 MB download): installs only the CLI + bundled `ui\`, uses browser Studio `atlas studio . --open`, needs no WebView2, and the directory has only `bin\` + `install.json`. For a native desktop window / offline desktop app choose default **Full** (about 19.4 MB, adds `studio\` desktop shell and WebView2). After a Full install, rerunning `-Lite` removes the old `studio\`. See [INSTALL.md §2.1](INSTALL.md). |
| Studio says it cannot find assets? | Confirm `bin\ui\index.html` exists (Lite has only that copy; Full also has `studio\ui\index.html`); when manually extracting do not omit `ui\`; or set `$env:AUTOATLAS_STUDIO_DIR` to a directory containing `index.html`. |
| `atlas studio . --open` reports `unexpected argument '--open'` / does not open a browser? | `--open` is in the final `f05b15c` build; only an old snapshot lacks it. Use `atlas studio .` and manually open the printed `http://127.0.0.1:4317/`; or, if `--open` fails, open the URL printed in the warning manually (`--port` changes the port). |
| How do I enable / disable auto-update? | **Off by default.** At install time add `-AutoUpdate` (e.g. `install.ps1 -Lite -AutoUpdate`; default task `AutoAtlas Auto Update`, daily at 09:00; `-TaskName` / `-TaskTime` can change these); registration failure only warns and the install still succeeds (exit 0). Cancel with `powershell -NoProfile -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\AutoAtlas\update.ps1" -UnregisterAutoUpdate` (does not uninstall files). You can also manually run `scripts/update.ps1 -RegisterAutoUpdate` / `-CheckOnly`. See §8 and [docs/en/UPDATES.md](UPDATES.md). |
| Is auto-update a resident background service / does it show notifications? | No: it is only a daily scheduled task for the **current user, running while signed in** (Windows Task Scheduler). At the scheduled time `update.ps1 -Quiet -NoPath` reads the release feed and, only when a higher version exists, invokes `install.ps1` to update per the original `installMode`; no tray/notifications/progress/resident service; missed times do not catch up; same-origin SHA-256 is not a signature. |
| Where do I read about install / uninstall / offline verification? | [INSTALL.md](INSTALL.md). |

### Command cheat sheet (use `atlas <cmd> --help` as the final reference)

```text
atlas audit [PATH] [--json]
atlas gate [PATH] [--no-baseline] [--quiet] [--run-commands] [--sarif <FILE>]...
atlas evidence [PATH] [--json] [--out <FILE>] [--run <ID>]
atlas proof [PATH] [--run <ID>] [--json] [--out <FILE>]
atlas proof verify <FILE> [--json]
atlas badge [PATH] [--out <FILE>] [--from-json <FILE|->]
atlas studio [PATH] [--port <PORT>] [--open]             # default 4317; final f05b15c build includes --open (old snapshots may lack it)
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

> `atlas --help` / `atlas <cmd> --help` is the final authority. If your binary lacks `auto-prompt` / `auto-rewrite` / `evidence` / `proof` (or Studio has no `#auto-section`), you are running an old snapshot (initial 226-test build / 01:49 267-test package); use the script in [INSTALL.md](INSTALL.md) to reinstall the final refreshed `v0.3.0-preview` assets. Current source main=`f05b15c`, 281 tests. If GitHub Release assets lag behind the distribution repository, use `releases/v0.3.0/SHA256SUMS.txt` in the distribution repository as the reference (install from a local directory with `-FromDirectory`).

## 8. Auto-update (off by default; optional `-AutoUpdate` or `scripts/update.ps1`)

AutoAtlas does **not** update itself by default. To check for and install new versions automatically every day, enable it explicitly:

```powershell
# Way A (recommended): register the current user's daily task at install time (default 09:00, task name AutoAtlas Auto Update)
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -Lite -AutoUpdate

# Custom task name / daily local time (HH:mm, 24-hour clock; only effective with -AutoUpdate)
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -Lite -AutoUpdate -TaskName "AutoAtlas Auto Update" -TaskTime 09:00

# Way B: register manually after installation (using the update.ps1 in the install directory; the repo's scripts\update.ps1 also works)
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\AutoAtlas\update.ps1" -RegisterAutoUpdate -InstallDir "$env:LOCALAPPDATA\AutoAtlas"
```

- `-AutoUpdate` at install time only registers **after installation succeeds and `install.json` has been written** (it does not fetch the feed or update immediately); it copies `update.ps1` to `<InstallDir>\update.ps1`, writes `update-state.json.autoupdate`, and creates the current user's daily task. **Registration failure only warns** (`installation succeeded, but auto-update was NOT registered` + a manual retry command); installed files are not rolled back and the installer still exits 0. Skipped with `-SkipCli`. Without `-AutoUpdate` it does not look up/download/execute `update.ps1` and creates no task.
- At the scheduled time it runs `powershell.exe -NoProfile -ExecutionPolicy Bypass -File "<InstallDir>\update.ps1" -InstallDir "<InstallDir>" -Quiet -NoPath`: reads the release feed → only when a higher version exists invokes `install.ps1` to update (keeps Lite / Full per `install.json.installMode`; does not change PATH) → writes `update-state.json` / `update.log`. Current user only, runs **while signed in** (InteractiveToken), normal privileges, no administrator required; no tray/notifications/progress/resident service; missed times are not guaranteed to catch up.
- Manual check (read-only, writes no files) and manual update:
  ```powershell
  powershell -NoProfile -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\AutoAtlas\update.ps1" -CheckOnly
  powershell -NoProfile -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\AutoAtlas\update.ps1"
  ```
- Cancel the daily task (does not uninstall the product or delete `update.ps1`):
  ```powershell
  powershell -NoProfile -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\AutoAtlas\update.ps1" -UnregisterAutoUpdate
  # with a custom task name: also add -TaskName "<name>" -InstallDir "<InstallDir>"
  ```
  On success the task is deleted and `update-state.json.autoupdate.registered=false`; a missing task also counts as success.
- View state: `Get-Content "$env:LOCALAPPDATA\AutoAtlas\update-state.json" -Raw`, `update.log`, `schtasks /Query /TN "AutoAtlas Auto Update" /FO LIST /V`.

### Limitations and boundaries (honest)

- **Off by default**; only an explicit `-AutoUpdate` or manual `-RegisterAutoUpdate` registers anything. No real signature: the updater depends on the same-origin GitHub feed + SHA-256 (if the same origin is compromised it cannot tell; see the security model in [docs/en/UPDATES.md](UPDATES.md)).
- Windows only, current user, runs while signed in; no system-level service, no tray/notifications; `-AutoUpdate` registration failure does not fail the install; `schtasks /TR` has a length limit — an excessively long `-InstallDir` may make registration fail (use a shorter path or register manually).
- On this machine only real registration/query/cancellation were tested (`test-install.ps1`'s `-AutoUpdate` cases, with unique temporary task names and cleanup in `finally`) and the offline end-to-end of `update.ps1`; **the scheduled trigger firing automatically / a real online feed update were not verified**; the fallback where `update.ps1` is not in the same directory as the installer and is downloaded from main raw is untested; PS7 was not tested.
- Authoritative doc: [docs/en/UPDATES.md](UPDATES.md).

## 9. Keep reading

- Auto-update: [docs/en/UPDATES.md](UPDATES.md)
- Evidence chain: [docs/EVIDENCE_CHAIN.md](../EVIDENCE_CHAIN.md) (Chinese) · Auto Prompt / approval-gated Auto Rewrite: [docs/AUTO_PROMPT.md](../AUTO_PROMPT.md) (Chinese) · Trust Guard: [docs/AUTO_REWRITE.md](../AUTO_REWRITE.md) (Chinese) · Change Proof: [docs/en/CHANGE_PROOF.md](CHANGE_PROOF.md)
- Managed block: [docs/ATLAS_LINK.md](../ATLAS_LINK.md) (Chinese) · MCP: [docs/MCP_TOOLS.md](../MCP_TOOLS.md) (Chinese) · CI/IDE: [docs/CI_AND_IDE.md](../CI_AND_IDE.md) (Chinese)
- Quality rules: [docs/QUALITY_GATES.md](../QUALITY_GATES.md) (Chinese) · Structure policy: [docs/STRUCTURE_POLICY.md](../STRUCTURE_POLICY.md) (Chinese) · Architecture: [docs/en/ARCHITECTURE.md](ARCHITECTURE.md)
- Results summary: [docs/en/RESULTS_SUMMARY.md](RESULTS_SUMMARY.md) · Architecture diagram: [docs/assets/autoatlas-architecture.svg](../assets/autoatlas-architecture.svg) · Install: [INSTALL.md](INSTALL.md)

