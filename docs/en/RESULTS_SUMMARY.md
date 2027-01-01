[中文](../RESULTS_SUMMARY.md) | **English**

# AutoAtlas Results Summary (main `70374d3` + C Studio UI / Change Proof commits · plan v3.0 / v0.3.0-preview)

> An executive summary for users and new contributors. Source: `main` `70374d3` + the C Studio UI / Change Proof commits (after the lead's closing commit, the new `main` is authoritative) · Updated: morning of 2027-01-01 (Asia/Shanghai)
> **Midday 2027-01-01 increment**: adds `-Lite` lightweight install (~3.5 MB browser Studio, no desktop/WebView2), `atlas studio . --open`, the progressive 3-step C-panel guide, a fully bilingual Studio UI (中文/English switch; real English E2E 25/25, zero UI CJK leftovers), optional `-AutoUpdate` daily auto-update (installer 218 checks / updater 133 checks), the English Edition (`README.en.md` + `docs/en/*`), and [GAP_LIST.md](GAP_LIST.md) (31 entries). Rust tests remain **281**. Midday 2027-01-01: GitHub-hosted CI is green for the first time (run 53087828484, `ubuntu-latest`, commit db317dc; 280/280 Linux-applicable tests + release build + demo contract + artifact; local 281 includes 1 `#[cfg(windows)]` test); three earlier failures fixed three Linux-only issues (evidence test fixture, link NotADirectory message, Studio test stdout SIGPIPE).
> This document covers only what is **actually delivered and backed by tests or local measurement records**; unimplemented and unverified items are collected in §6. Sources for the numbers: [TRUST_BENCHMARKS.md](../TRUST_BENCHMARKS.md) (Chinese), [studio/README.md](../../studio/README.md) (Chinese), [CHANGE_PROOF.md](CHANGE_PROOF.md), and local re-runs (see §3).
> System diagram: [`autoatlas-architecture.svg`](../assets/autoatlas-architecture.svg) (PNG preview: [`autoatlas-architecture.png`](../assets/autoatlas-architecture.png)).

![AutoAtlas system architecture and data flow](../assets/autoatlas-architecture.svg)

## 1. One-line positioning

AutoAtlas is a **language-agnostic codebase compiler / evidence chain / quality gate + agent-agnostic repair loop**: it compiles a codebase into `ProjectMap` + `DependencyGraph`, applies configurable rules to produce an `Assessment` / findings / gates / passport / SARIF with a **single verdict**, then projects "module → finding → evidence event" into a unified `EvidenceBundle` that Studio / CLI / CI / MCP consume read-only. Repair is a **local, external-command-driven** loop: verification → fix prompt → external coding agent → re-verification → Trust Guard → bounded retries → `run.json` before/after snapshots. The recorded facts of a run can also be projected into an `atlas proof` Change Proof and self-checked offline with `atlas proof verify`.

- **No built-in LLM, no bundled coding agent**: `--agent-cmd` / `ATLAS_AGENT_CMD` are supplied by the user; the C Studio UI prompt drafts are deterministic templates as well.
- **CI only does deterministic verification** (`audit` / `gate` / read-only `evidence`); it starts no agent and never auto-fixes.
- **Local auto-rewrite is off by default** and requires explicit human approval: on the CLI that is `--apply --expect-hash … --yes` → `auto-rewrite --approve ID:HASH`; in the Studio C panel it is read-only preview → explicit save → explicit apply → explicit approval checkbox → run (no step executes automatically).
- **Change Proof (MVP)**: `atlas proof` read-only projects run.json + evidence → `atlas proof verify` only checks structure / internal consistency / `proofHash` (sha256 self-check; **not a signature, not proof of origin, not re-verification**).
- License **Apache-2.0**; delivery form **Windows x64 preview** (CLI `atlas` + Studio Web/Tauri desktop; unsigned; auto-update is off by default (optional `-AutoUpdate` daily task)).
- Version: `v0.3.0-preview` (`Cargo.toml` / `atlas --version` = `0.3.0`).

## 2. Delivered modules (by layer)

| Layer | Modules / entry points | Delivered content (real boundaries) | Docs |
|---|---|---|---|
| Deterministic analysis | `src/adapters/*`, `src/analyze.rs`, `src/graph.rs` | **7 language families**: TS/JS, Python, Java/Kotlin, C/C++, Go, Rust, C#. A lexical mask (`mask.rs`) filters fake imports in comments/strings; `ImportRef.confidence` is graded High / Medium / Low; scan → `ProjectMap` + `DependencyGraph` (`.autoatlas/project.map.json`, `dependency.graph.json`). Lightweight static extraction, not tree-sitter/LSP. | [IMPORT_CONFIDENCE.md](../IMPORT_CONFIDENCE.md) (Chinese) |
| Assessment / gates | `src/assess.rs` (**the single verdict implementation**), `src/quality.rs`, `src/policy.rs`, `src/config.rs` | Static rules, command gates, SARIF import, `baseline`, `strict` + verification coverage (required command evidence); structure-policy (forbid / allow / lock) and `SCOPE`; outputs `assessment.json`, `assessment.sarif`, `passport.md`. `atlas audit` (compact summary / `--json`), `gate` (exit 0/1/2), `badge` (renders SVG only; not a gate). | [QUALITY_GATES.md](../QUALITY_GATES.md) (Chinese), [STRUCTURE_POLICY.md](../STRUCTURE_POLICY.md) (Chinese) |
| Evidence chain v1 | `src/evidence.rs`, `atlas evidence` | Read-only, deterministic `autoatlas.evidence` **schema v1**: root → module → finding → evidence events; `nodes` / `evidence` / `comparisons` / `gaps` / `unknowns`. Missing data is recorded as a gap; before/after is never fabricated. `--run <id>` produces `attempt_before_after` for new runs with real `attempts[].before/after`, and falls back to `attempt_sequence` for old runs. Only `--out` writes `evidence.json` (rebuildable; on-disk artifacts remain the source of truth). | [EVIDENCE_CHAIN.md](../EVIDENCE_CHAIN.md) (Chinese) |
| Studio evidence canvas (B1–B4 + C UI) | `src/studio.rs` + `studio/app.js` (Web / Tauri) | `GET /api/evidence[?run=]`, `GET /api/runs`, `POST /api/review`: per-module audit badges (blocked / advisory / pass / unknown / not_run + finding count, a11y text/aria); collapsible inspector "module → finding → evidence event", gaps, error retry / offline degradation; run selector + real before/after comparison; **human review** (approved / rejected / needs_work / unreviewed + note) writes `.autoatlas/reviews.json`; the evidence projection only **merges** the `review` field and **never changes verdict/findings**; a broken store → `reviews_unreadable` gap. **C UI (task-41)**: after evidence loads, an automatic read-only preview `POST /api/auto/draft {write:false}` → explicit save draft → explicit apply → explicit approval checkbox + agent command/limits → `POST /api/auto/rewrite {approve:id:hash,…}`; nothing executes by default (screenshots 33/34). | [studio/README.md](../../studio/README.md) (Chinese) |
| Local repair loop | `src/rewrite.rs`, `atlas rewrite` | Agent-agnostic: `--agent-cmd` / `ATLAS_AGENT_CMD` invokes an external command; **isolated copy by default** (`--in-place` is required to touch the original project; it backs up first and rolls back on failure/violation); **Trust Guard cannot be disabled**: quality.yaml / baseline / structure-policy tamper protection, enforced SCOPE, attempts / wall-clock / changed-file budgets, bounded retries; `run.json` + summary; new runs record `attempts[].before/after` EvidenceSnapshot; original SARIF input snapshots. | [AUTO_REWRITE.md](../AUTO_REWRITE.md) (Chinese) |
| Phase C approval-driven automation (CLI + Studio UI) | `src/auto_prompt.rs`, `atlas auto-prompt` / `auto-rewrite`; Studio `#auto-section` | **C1/C2**: generate a **deterministic draft** from evidence (read-only by default, no LLM); CLI `--write` writes only `.autoatlas/auto/prompts/<id>.md` + `<id>.json` (with hash / evidenceHash); `--apply <ID> --expect-hash <HASH> --yes` writes the active prompt `.autoatlas/prompts/<id>.md` only on an exact match and when evidence is not stale; stale/hash mismatch → exit 2. **C4**: `auto-rewrite --approve ID:HASH` requires draft hash = active prompt hash = the approved value and a non-stale evidenceHash before calling the existing isolated rewrite; always isolated, no in-place / out-of-scope; `--max-attempts` 1..5 default 2, total time ≤3600 default 900, changed files ≤200 default 20; `--run-commands` explicit only; no approval / failure → exit 2 without starting an agent. **Studio (task-41)**: under the same backend constraints, automatic read-only preview on evidence load/refresh → explicit save → explicit apply → explicit approval checkbox plus agent command/limits → `POST /api/auto/rewrite`; apart from the read-only preview it never writes, applies or runs automatically. | [AUTO_PROMPT.md](../AUTO_PROMPT.md) (Chinese) |
| Change Proof MVP | `src/proof.rs`, `atlas proof` / `atlas proof verify` | Read-only projection of one rewrite's `run.json` + evidence (via `build_evidence(root, Some(run))`) + prompt/applied records and artifact sha256 into `autoatlas.change_proof` **schema v1**; `proofHash = sha256(canonical-json(body without proofHash))`; `outcome.verified` is true only when `run.status=passed`, `finalVerdict ∈ {PASS, PASS_WITH_ADVISORY}`, `policyViolations` / `outOfScopeFiles` are empty, and `budget.exceeded=false` (missing fields → false + reason; old runs without before/after → `null` + gap, never fabricated); `atlas proof verify <FILE>`: valid exit 0 / tampered or invalid exit 1 / unreadable or usage error exit 2. **Self-integrity only (tamper-evident); not a signature, certification, proof of origin, or re-verification.** | [CHANGE_PROOF.md](CHANGE_PROOF.md) |
| MCP / integrations | `src/mcp.rs`, `src/link.rs`, `desktop/` | stdio MCP **10 tools** (read-only / controlled writes; no tool that runs an arbitrary agent); `atlas link` writes managed blocks into AGENTS.md / CLAUDE.md / Cursor rules (content outside the block is untouched); Tauri desktop shell (`desktop/`, WebView2). | [MCP_TOOLS.md](../MCP_TOOLS.md) (Chinese), [ATLAS_LINK.md](../ATLAS_LINK.md) (Chinese), [DESKTOP_RELEASE.md](../DESKTOP_RELEASE.md) (Chinese) |
| CI / integration templates | `.github/workflows/ci.yml`, `action.yml`, `docs/AI_PR_GUARDIAN.md` | This repository's CI workflow is uploaded and passed on a real GitHub-hosted `ubuntu-latest` runner: run **53087828484** (2027-01-01, commit db317dc, 1m31s; `cargo test` 280/280 Linux-applicable + release build + analyze/assess/gate contract + artifact `autoatlas-assessment`). The composite action, AI-PR Guardian example and integration docs are also provided; **the `action.yml` consumer example / AI-PR Guardian have not been tested on a real PR**. | [CI_AND_IDE.md](../CI_AND_IDE.md) (Chinese), [AI_PR_GUARDIAN.md](../AI_PR_GUARDIAN.md) (Chinese), [INTEGRATIONS.md](../INTEGRATIONS.md) (Chinese) |

### Plan item snapshot (plan v3)

| Plan item | Status |
|---|---|
| A1 (import confidence T1-1, integration docs T1-2, Apache-2.0) | ✅ Delivered |
| A2 (real GitHub-hosted CI) | ✅ In effect: GitHub-hosted `ubuntu-latest` run **53087828484** is green (2027-01-01, db317dc, 1m31s; 280/280 Linux-applicable tests, release build, demo analyze/assess/gate, artifact). Three earlier failed runs exposed and fixed three Linux-only issues. Windows/macOS hosted runners not run |
| A3 (evidence projection) | ✅ Delivered |
| A4 (ARCHITECTURE doc) | ✅ Doc written; the `src/core/` abstraction (`audit_service`, etc.) is **not done**; today `src/evidence.rs` and others still provide it directly |
| A5 (real agent / user-provided Gemini CLI) | ❌ Waiting on the user; no real agent tested |
| B1/B2/B3/B4 (evidence canvas, run comparison, human review) | ✅ Delivered (see §2, §3.3) |
| B5 (split `studio/app.js`) | ❌ Not done |
| C1/C2/C4 (auto-prompt / auto-rewrite) | ✅ Delivered (**CLI + Studio C panel**) |
| C3 (external LLM prompt rewriting) | ❌ Not done: no LLM calls at all (Studio C drafts are deterministic templates too) |
| C Studio UI (`#auto-section`) | ✅ Delivered (task-41): read-only preview → explicit save → explicit apply → explicit approval checkbox → run; auto-flow 22/22, demo probe 4/4, stub 38/38; screenshots 33/34 |
| Change Proof MVP (`atlas proof` / `verify`) | ✅ Delivered: `tests/proof.rs` 13; `docs/CHANGE_PROOF.md`; self-checking hash, not a signature; signing / independent verifier not done |
| D Release / feedback | Release **refreshed to 281-test / f05b15c** (`v0.3.0-preview`; CLI zip 3,502,342 B / `2a351490…0734f1d`, Studio zip 15,940,115 B / `497e01a4…26c41c9`; both include bundled `ui/`; 5 assets: SHA256SUMS / manifest / notes); one-command installer `scripts/install.ps1`; external feedback / commercialization deferred |

## 3. Measured numbers (local, re-run/verified on the morning of 2027-01-01)

### 3.1 Test scale: **281 passed / 0 failed · 27 `test result` lines**

Before writing this document I re-ran `cargo test` locally on Windows x64 (cargo 1.101.0 / GNU):

```text
cargo_test_exit=0
result_lines=27
passed=281 failed=0 ignored=0
```

- Composition: **lib 46** + **24 integration test files** (`tests/adapters_extra.rs` 7, `tests/audit.rs` 10, `tests/auto_prompt.rs` 11, `tests/badge.rs` 14, `tests/entry_consistency.rs` 10, `tests/evidence.rs` 14, `tests/file_safety.rs` 7, `tests/gate_truth.rs` 10, `tests/import_confidence.rs` 17, `tests/link.rs` 19, `tests/loops.rs` 3, `tests/mcp_tools.rs` 5, `tests/pipeline.rs` 4, `tests/plan_version.rs` 5, `tests/policy.rs` 15, `tests/proof.rs` 13, `tests/quality.rs` 13, `tests/review.rs` 3, `tests/rewrite.rs` 29, `tests/structure.rs` 4, `tests/studio.rs` 5, `tests/studio_evidence.rs` 6, `tests/studio_file.rs` 4, `tests/tsconfig_alias.rs` 7) + 2 targets with 0 tests (`src/main.rs` bin unit tests and doc-tests). This round added `tests/proof.rs` 13 and `tests/studio_evidence.rs` 5→6 (`/api/auto/*` routes), for **281** total.
- Note: these are **local test counts**; they are not a third-party benchmark, and they do not cover every corner of real repositories or amount to a security audit. Breakdown and history: [TRUST_BENCHMARKS.md](../TRUST_BENCHMARKS.md) (Chinese) §1.

### 3.2 Demo measurements (`examples/polyglot-demo`; re-run after the C UI/proof changes, values unchanged)

```text
atlas audit examples/polyglot-demo
→ Verdict: BLOCKED
→ blocking: 8  advisory: 1  cycles: 4  boundary: 4  unresolved: 0  languages: 4   (exit 1)

atlas evidence examples/polyglot-demo --json
→ nodes 25 / evidence 10 / gaps 1 / unknowns 5                                     (exit 0)
```

Reproduce (PowerShell):

```powershell
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
cargo test
cargo run -- audit examples/polyglot-demo
cargo run -- evidence examples/polyglot-demo --json
```

### 3.3 Studio end-to-end: results from local temporary scripts (**not cargo tests**)

| Flow | Result | Coverage (from [studio/README.md](../../studio/README.md) (Chinese)) |
|---|---:|---|
| `evidence-flow` (real E2E) | **36/36** | `/api/evidence` over real HTTP; badges on 15 module cards (4 blocked etc.); module → finding → evidence event expansion; gaps; error/retry; coverage-fixture edges (in-page memory injection only) |
| `runs-flow` (real E2E) | **17/17** | `/api/runs` + run selector; before/after comparison from a real `b3-fixture` run; legacy fallback; 400/race/back to current audit |
| `review-flow` (real E2E) | **28/28** | four review states + note; explicit save; full-page reload persistence; real `.autoatlas/reviews.json` on disk; gate still BLOCKED; bad state 400 |
| `review-run-probe` (real E2E) | **6/6** | comparison under the run selector + the same review; clear under a run → unreviewed while the comparison stays |
| `review-stub-flow` (stub) | **18/18** | human-review error/degradation paths (500 / 400 / malformed / `reviews_unreadable` gap) |
| `runs-stub-flow` (stub) | **27/27** | run-selector edges (no run / legacy run / slow-response race / 400) |
| **`auto-flow` (real E2E, task-41)** | **22/22** | C Studio UI: fresh 2-file cycle temporary fixture + Node fake agent (not an LLM); automatic read-only preview writes nothing → explicit save draft → explicit apply → explicit approval checkbox + agent command/limits → run; exit 0, new run and before/after comparison appear automatically; root source files byte-identical (isolated) |
| **`auto-demo-probe` (real probe, task-41)** | **4/4** | polyglot-demo: 8 blockers / 5 scope / advisory 1 / gaps 1 / unknowns 5; read-only preview → save → apply with zero `/api/auto/rewrite`, zero runs, no agent |
| **`auto-stub-flow` (stub, task-41)** | **38/38** | preview 400, save 500, apply hash mismatch, approval/limits gating, runCommands false/true, exit 0/1, 400/409/network errors, stale, race, no evidence, offline |

- Real E2E runs use local release builds + real HTTP + temporary fixtures (demo copy / `b3-fixture` / `c-e2e`) on headless Edge (Chromium) at 1280×800 / 1280×1000 / 1280×1860 (C panel, screenshots 33/34). Regressions after task-41: real `evidence-flow` 36/36, `runs-flow` 17/17, `review-flow` 28/28, `find-flow` 60/60, `file-flow` 97/97, `polish-flow` 147/147, `final-reg` 22/22, `file-offline` 16/16; stub `runs-stub-flow` 27/27, `flow` 165/165, `rewrite-flow` 80/80, `reliability-flow` 66/66. The earlier `rewrite-e2e` 38/38 and `reliability-e2e` 33/33 were **not re-run** in the last round.
- ⚠ **These scripts are local one-off CDP drivers** (`%TEMP%/autoatlas-studio-tools`); they are **not part of the delivered repository and not part of `cargo test`**. `studio/` contains no test dependencies or build outputs. There is no one-command E2E test to re-run inside the repository.
- **There is no third-party benchmark and no real LLM / real coding-agent E2E** (the `auto-flow` agent is likewise a Node fake agent; the C panel makes no LLM calls).

## 4. Version and release

- **Source**: GitHub `APImonO/AutoAtlas`, `main` = `70374d3` + the C Studio UI / Change Proof commits (after the lead's closing commit, the new `main` is authoritative); license Apache-2.0 (`LICENSE` + `Cargo.toml`).
- **Distribution**: `APImonO/AutoAtlas-releases`. Current delivery form **Windows x64 preview** (CLI + Studio desktop zips; both include bundled `ui/`): **unsigned; auto-update is off by default (optional `-AutoUpdate` daily task), no MSI/NSIS installer**; provides a **one-command installer `scripts/install.ps1`** (SHA-256 verification, staging/rollback, optional User PATH; unsigned preview).
- **Release asset status**: refreshed to the current **281-test** source `f05b15c` (including C Studio UI and Change Proof MVP): `v0.3.0-preview` CLI zip 3,502,342 B / sha256 `2a351490…0734f1d`, Studio zip 15,940,115 B / sha256 `497e01a4…26c41c9`, both with bundled `ui/`; all 5 GitHub Release assets were updated (two zips + SHA256SUMS / manifest / RELEASE_NOTES). **In the end, the current GitHub Release assets and `manifest.json` / `SHA256SUMS.txt` are authoritative**; this document does not hard-code hashes or old test counts likely to go stale. After downloading, verify the checksums first, then confirm it runs with `atlas.exe --version` / `atlas audit`.
- Install/verification/desktop usage: [README.en.md](../../README.en.md), [INSTALL.md](INSTALL.md), [USAGE.md](USAGE.md), [INTEGRATIONS.md](../INTEGRATIONS.md) (Chinese), [DESKTOP_RELEASE.md](../DESKTOP_RELEASE.md) (Chinese).

## 5. Security posture (real constraints in the current code, not marketing)

- **Single verdict source**: `assess` is the only verdict implementation; Studio / MCP / the evidence projection / CI only consume it and never recompute it (`evidence` does not return non-zero for BLOCKED/UNKNOWN; exit 2 only means missing/bad input or a failed output write).
- **Source of truth**: on-disk artifacts (`assessment.json`, `run.json`, reviews, …) > projection cache (`evidence.json`) > local UI drafts. `reviews.json` is independent of gate artifacts; human review is recorded only and never changes the verdict.
- **CI read-only boundary**: CI / AI-PR Guardian runs only deterministic `audit` / `gate` / read-only `evidence`; no agent is started and nothing is auto-fixed. `auto-prompt` / `auto-rewrite` / `rewrite` should never enter CI.
- **Human gates**: `--apply` requires `--expect-hash` + `--yes`; `--approve ID:HASH` requires draft = active = approved value and a non-stale evidenceHash; any rejection happens before an agent is started (exit 2, no run created, no command run). The Studio C panel goes through the same backend checks: when evidence is loaded/refreshed it only sends a read-only `POST /api/auto/draft {write:false}` automatically; saving a draft, apply, ticking the approval box, and clicking "approve and run" must all be triggered explicitly by a human (ticking approval alone does not run anything); approval is only a local confirmation + backend hash/stale check, **not login / identity / a signature / a one-time token**.
- **Trust Guard**: if policy files (quality.yaml / baseline.json / structure-policy.yaml) are modified, SCOPE is exceeded, or changed-file / total-time budgets are exceeded → fail closed (violation / budget_exceeded, exit 1); under `--in-place`, failure/violation rolls back. It is **post-hoc detection + re-verification + rollback**, not an OS sandbox.
- **Trust Guard cannot be disabled**; `auto-rewrite` (including Studio `/api/auto/rewrite`) is always isolated (no `--in-place`, no out-of-scope flag); a single agent call times out at 600s and is bounded by the remaining total budget; results are not written back to the source project automatically and are not committed/pushed.
- **Real boundaries of Change Proof**: `atlas proof` is a read-only projection of run.json + evidence (it runs no agent / command, does not re-run analyze/assess, and modifies no artifacts); `proofHash = sha256(canonical-json(body without proofHash))` is a **keyless self-check sum**; `verify` reads only the proof file itself and does not access the repository, compare artifacts with disk state, or re-verify; there is no signature / public-key identity / transparency log. `outcome.verified=true` only means the 5 gate fields recorded in the run (`status=passed`, `finalVerdict ∈ {PASS, PASS_WITH_ADVISORY}`, no policyViolations, no outOfScopeFiles, `budget.exceeded=false`) all hold; **it does not mean the evidence is complete or the code is correct** (an old run without snapshots can still be `verified=true`; gaps/flags express the missing evidence).

## 6. Honest limitations and what is not done (must-read)

| Item | Real status |
|---|---|
| **C3 external LLM prompt rewriting** | **Not implemented.** There are no LLM / network-model calls and no prompt rewritten by an LLM; the drafts from `auto-prompt` and the Studio C panel are pure deterministic templates. Once the user provides a real Gemini CLI path/command, integration can be evaluated (if built: off by default, local only, human review, revertible). |
| **C Studio UI limits (task-41)** | Only read-only preview → explicit save → explicit apply → explicit approval checkbox → run; no LLM, no automatic diff generation. The C panel is very tall (about 1.5–1.9k px; 1280×800 needs scrolling; screenshots 33/34 use 1280×1860); real E2E covers only the success path (auto-flow 22/22 + demo probe 4/4), while preview 400 / save 500 / apply hash mismatch / 409 / network errors / exit 1 / stale / race are covered by stub 38/38. Running is a long synchronous POST (no progress stream/SSE/cancel/timeout); a full-page reload does not restore existing saved/applied/result state (one must save → apply → approve again); saving/applying the same id overwrites old files with no version history; approval is not a one-time token; an isolated run's after PASS only appears in the new run / comparison and is **not written back to the source project** — it must be applied manually. Staleness only looks at backend evidence artifacts: modifying source files without re-running audit/assess does not invalidate an old evidenceHash. |
| **Change Proof MVP limits** | **Only file self-integrity (tamper-evident); not a signature / identity / proof of origin / re-verification**: `proofHash` is a keyless sha256 that anyone who can edit the file can recompute; `verify` reads only that proof file and does not access the repository, compare artifacts with disk state, or re-run agent/commands/assess. `verified=true` does not mean the evidence is complete, correct or safe (an old run without snapshots can still be `verified=true`; gaps/flags express the gap). Snapshots are summaries only (verdict / counts / finding summary / changedFiles / verificationComplete), with no patch / source / prompt body / agent logs; `commands` comes from the current assessment's `executedChecks`, not per-attempt runtime logs; CLI + JSON only, no Studio panel / PDF / badge / PR comments; no external independent verifier / signature / transparency log. |
| **B5: extracting `studio/app.js`** | **Not done.** `studio/app.js` is still a single file (about 363 KiB / 372,087 bytes); evidence chain / human review / C panel logic only exists as namespaces and sections inside that file, not separate modules. |
| **A2: hosted CI** | **Not in effect.** `.github/workflows/ci.yml` is only a local file (excluded by this machine's `.git/info/exclude`, not pushed to GitHub); the token lacks the `workflow` scope; **there is no real GitHub-hosted runner run record**. Locally there are only YAML parsing + structural assertions + equivalent commands run locally. |
| **Release vs. source sync** | Synced to 281-test / f05b15c (including C Studio UI and Change Proof MVP); GitHub Release / manifest is authoritative. The release is a Windows x64 preview: **unsigned; auto-update is off by default (optional `-AutoUpdate` daily task), no MSI/NSIS / single-instance**; provides `scripts/install.ps1` one-command install (User PATH can be skipped with `-NoPath`). |
| **Real coding agents** | **Not tested** with Claude Code / Codex / Gemini CLI etc.; the tests for `rewrite` / `auto-rewrite` and `auto-flow` are driven by **Node fake agents**. Nothing here claims effectiveness with real LLMs; cost/tokens were not measured. |
| **MCP** | Only tested over raw stdio JSON-RPC for the 10 tools; **never tested in real MCP clients such as Claude Code / Cursor**; no auth; no tool that runs an arbitrary agent. |
| **Studio UI coverage** | E2E is verified only on Chromium (headless Edge) at 1280×800 / 1280×1000 (B1–B4) / 1280×1860 (C panel) viewports + real HTTP; no other browsers / width matrix; no multi-user / identity / permissions. |
| **Security / analysis depth** | **No third-party security audit**; no strong sandbox (Trust Guard is not an OS sandbox); static analysis is regex/tokenizer-level import extraction, not LSP/tree-sitter semantic analysis; languages beyond the 7 are not covered; dynamic imports / macros / reflection may be misjudged or missed. |
| **Third-party benchmarks / real repositories** | No third-party benchmark / customer cases; one cannot infer "zero false positives and zero false negatives on any real repository" from the demo and local tests. |
| **Further not-done items** | Change Proof signing / public-key identity / external independent verifier / Merkle transparency log / replay verification; Auto Scaffold / Auto Host / team edition, multi-platform, code signing, inline PR comments, GitLab/LSP/VS Code extension, token cost budget, etc. are not done; commercialization deferred. |
| **Other historic unimplemented items** | The `src/core/` abstraction (`audit_service` / `rewrite_service`) is not split out; the five-state `dimensions` model is not done; coverage / mutation / built-in SAST are not done; `moveFile` / `renameModule` / `extractModule` still only generate tasks and prompts (`structure.rs`). |

## 7. Next steps (following plan v3)

1. **A2**: the user adds the `workflow` scope → push `.github/workflows/ci.yml` → watch a real hosted runner and record the run URL and result.
2. **Change Proof follow-ups (beyond the MVP)**: signing / public-key identity (Sigstore, cosign, Ed25519, etc.); an external independent verifier (recompute artifact hashes against current files, detect drift); stronger origin binding (Merkle tree / transparency log); full diff / content addressing; per-attempt command evidence; UI and export integrations such as a Studio panel / PDF / badge / PR comments; isolated replay verification.
3. **A5 / C3**: once the user provides a real Gemini CLI, validate the real-agent path; C3 remains an **optional** LLM rewrite of prompt drafts only (off by default, local only, human review, `--write` draft and hash checks unchanged); the LLM never takes part in the verdict. The C Studio UI (read-only preview → save → apply → explicit approval → run) is delivered and no longer on the todo list.
4. **B5**: split `studio/app.js` (currently a single file of about 363 KiB) along the boundaries of the evidence chain, human review, run comparison, and the C panel (`#auto-section`), with module-level regressions.
5. **D**: collect external issues / feedback, fix false positives/negatives and docs for real repositories; commercialization deferred.

## 8. Further reading

- Architecture and module boundaries: [ARCHITECTURE.md](ARCHITECTURE.md) (includes the system diagram above)
- Evidence chain: [EVIDENCE_CHAIN.md](../EVIDENCE_CHAIN.md) (Chinese) · Auto prompt and approval: [AUTO_PROMPT.md](../AUTO_PROMPT.md) (Chinese) · Auto rewrite: [AUTO_REWRITE.md](../AUTO_REWRITE.md) (Chinese) · Change Proof: [CHANGE_PROOF.md](CHANGE_PROOF.md)
- Trust benchmark data: [TRUST_BENCHMARKS.md](../TRUST_BENCHMARKS.md) (Chinese) · Studio notes: [studio/README.md](../../studio/README.md) (Chinese)
- Integrations: [INTEGRATIONS.md](../INTEGRATIONS.md) (Chinese) · CI/IDE: [CI_AND_IDE.md](../CI_AND_IDE.md) (Chinese) · Guardian: [AI_PR_GUARDIAN.md](../AI_PR_GUARDIAN.md) (Chinese) · Install: [INSTALL.md](INSTALL.md) · Usage: [USAGE.md](USAGE.md) · Overview: [README.en.md](../../README.en.md)
