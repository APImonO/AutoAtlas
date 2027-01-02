[中文](../ARCHITECTURE.md) | **English**

# AutoAtlas Architecture and Module Boundaries (v0.3.0-preview)

![AutoAtlas system architecture and data flow](../assets/autoatlas-architecture.svg)

> Diagram: AutoAtlas system architecture and data flow (drawn from the actual modules in `src/*.rs` / `studio/`; PNG preview [autoatlas-architecture.png](../assets/autoatlas-architecture.png)).

> Related: [TRUST_BENCHMARKS.md](../TRUST_BENCHMARKS.md) (Chinese; verification data and reproduction) · [GAP_LIST.md](GAP_LIST.md) (known gaps and limitations) · [CI_AND_IDE.md](../CI_AND_IDE.md) (Chinese; CI and IDE integration) · [EVIDENCE_CHAIN.md](../EVIDENCE_CHAIN.md) (Chinese) · [AUTO_PROMPT.md](../AUTO_PROMPT.md) (Chinese) · [CHANGE_PROOF.md](CHANGE_PROOF.md).
> This document describes the module layers, data flow, sources of truth, and security boundaries of the current code; capabilities that are not implemented or not verified are marked explicitly in each section.

## 1. Architecture in one sentence

```
[source repository]
   │  analyze (adapter / graph / policy)
   ▼
ProjectMap + DependencyGraph ──┐
                               ├─► assess / quality / gate ─► Assessment ─┐
[quality.yaml / baseline / SARIF / commands] ─────────────────────────────┤
                                                                          ├─► evidence projection ─► Studio / evidence JSON / CI
[rewrite run] ─► prompt → external agent → verify → run.json ────────────┘
```

- **Deterministic verification**: `analyze → assess/gate`; CI runs only this layer (optional `--run-commands`).
- **Local repair**: `prompt/fix-prompt → rewrite` (external agent); no built-in LLM; Trust Guard lives inside rewrite. `review` human input is recorded only; `auto-prompt → human apply → auto-rewrite --approve` is available on the CLI and in the Studio C panel; external LLM prompt rewriting is not implemented.
- **Evidence layer**: projects Assessment, executedChecks, verification, findings, run.json attempts, prompt, etc. into a unified `EvidenceBundle` (`atlas evidence`) for the Studio canvas and auto prompts; `review` is merged via evidence, and `evidence --run` reads the before/after snapshots of attempts.
- **Change Proof (MVP)**: `atlas proof` read-only projects run.json + evidence → `autoatlas.change_proof`; `atlas proof verify` only checks structure / internal consistency / `proofHash` (sha256 self-check; not a signature, not re-verification, does not access the repository).
- **Studio / MCP / link** are **consumers**; they do not each copy a set of decision logic.

## 2. Module layers

### 2.1 Domain / core (pure logic; reusable by CLI / Studio / MCP)

| File | Responsibility | Stable contract |
|---|---|---|
| `src/model.rs` | `ProjectMap` / `DependencyGraph` / `Finding` / `Assessment` / `ImportConfidence` / `VerificationCoverage` | JSON schemaVersion `"0.2"`; existing top-level fields of `assessment.json` preserved; new fields `serde(default)` |
| `src/config.rs` | reads `.autoatlas/quality.yaml`; gate modes, commands, verification.strict, `gates.unresolvedImportConfidence`, architecture policy merge | existing YAML with missing fields still readable; defaults preserve compatible behavior |
| `src/adapters/*` | 7-language regex/tokenizer import extraction; `mask.rs` lexical mask feeds confidence | `ImportRef.confidence` defaults to High; fake imports in comments/strings dropped; Medium is advisory by default |
| `src/analyze.rs` | scan files → ProjectMap + Graph; write `.autoatlas` artifacts; classify shell placeholders/etc. | deterministic output (except generatedAt); skips target/node_modules etc. |
| `src/graph.rs` | edge aggregation, cycles, boundary and other graph computations | contract with the adapter `ImportKind` |
| `src/assess.rs` | findings, gates, command execution, SARIF import, verification coverage, verdict, passport/SARIF artifacts | **the only** verdict implementation; `strict` semantics: see docs/QUALITY_GATES.md |
| `src/quality.rs` | external command execution & SARIF parsing (called by assess) | command failure/timeout → command.* finding; SARIF read only from provided files |
| `src/policy.rs` | `.autoatlas/structure-policy.yaml` load/save/apply; forbid/allow/lock | shared by Studio ops and Gate |
| `src/prompt.rs` | task cards / fix prompt generation, artifacts | does not execute an agent |
| `src/rewrite.rs` | isolated/in-place loop, Trust Guard, budgets, run.json, SARIF snapshots | called only through `RewriteOptions`; Trust Guard cannot be disabled; existing run.json with missing fields is readable |
| `src/structure.rs` | StudioOp → StructurePlan (tasks/planHash/baseCommit/DAG) | planHash inputs fixed; existing plans readable |
| **`src/evidence.rs`** | Assessment/run.json → unified `EvidenceBundle` projection; the core of `atlas evidence` | read-only; missing data → `gaps`/`recorded:false`; never fabricates before/after; deterministic |
| **`src/review.rs`** | human review store `.autoatlas/reviews.json` (approved/rejected/needs_work/unreviewed + note); the evidence projection only merges `review` | recorded only, never changes verdict/findings; broken store → `reviews_unreadable` gap |
| **`src/auto_prompt.rs`** | evidence → deterministic draft (hash / evidenceHash); `--write` / `--apply --expect-hash --yes` → active prompt; `auto-rewrite --approve ID:HASH` calls the existing `run_rewrite`; Studio `/api/auto/draft`, `/api/auto/rewrite` | read-only by default; no LLM; apply/approve require explicit human confirmation; stale rejected; always isolated, bounded; CI must not call it |
| **`src/proof.rs`** | `atlas proof [--run <ID>] [--json] [--out <FILE>]`: read-only projection of run.json + evidence + prompt/applied/artifact hashes → `autoatlas.change_proof` v1; `atlas proof verify <FILE> [--json]` self-check | `proofHash = sha256(canonical-json(body without proofHash))`; `verified` is derived only from the 5 gate fields recorded in the run (missing field → false + reason); missing before/after snapshots → null + gap; **self-integrity, not a signature / not re-verification**; exit 0/1/2 |
| `src/util.rs` | hash/time/atomic write etc. | — |
| `src/audit.rs` / `src/badge.rs` | `audit` compact summary / `badge` SVG rendering | compatibility contracts: tests/audit.rs / tests/badge.rs |

### 2.2 Interaction surfaces (thin entry points; must not become a second verdict implementation)

| File | Responsibility | Boundary |
|---|---|---|
| `src/main.rs` | clap subcommands; calls the domain layer; exit codes | keep business logic pushed down; provides `evidence` / `proof` / `auto-prompt` / `auto-rewrite` etc.; existing commands compatible |
| `src/studio.rs` | local std-only HTTP server; state/compile/rewrite/file APIs; static assets | not exposed publicly; file writes use baseHash/409/backup; provides `/api/evidence[?run=]`, `/api/runs`, `/api/review`, `/api/auto/draft`, `/api/auto/rewrite` |
| `studio/app.js` / `index.html` / `style.css` | Studio frontend | a large single file (not split into modules); includes the evidence canvas / run comparison / human review and the C `#auto-section` (read-only preview/save/apply/approved run); does not copy the Rust verdict logic |
| `src/mcp.rs` | stdio MCP 10 tools | read-only / controlled writes; no tool that executes an arbitrary agent |
| `src/link.rs` | managed block writes to AGENTS/CLAUDE/Cursor | never touches content outside the block; all-or-nothing |
| the CLI wrapper around `src/rewrite.rs` | `atlas rewrite` | same core rewrite; the Studio rewrite API also calls it |

## 3. Data flow and source of truth (single source of truth)

1. **Analysis**: `analyze` → `.autoatlas/project.map.json`, `dependency.graph.json`, `report.md`.
2. **Assessment**: `assess`/`gate` (or `audit`, reusing static assessment) → `assessment.json`, `assessment.sarif`, `passport.md`; `executedChecks` appears only with `--run-commands`; `verification` describes required evidence coverage.
3. **Repair**: `prompt/fix-prompt` → `.autoatlas/prompts|tasks`; `rewrite` → `.autoatlas/runs/<id>/run.json` (attempts, changedFiles, finalVerdict, trust/budget, prompt/log files); SARIF input snapshots go to `runs/<id>/inputs/`.
4. **Structure**: Studio `compile` → `.autoatlas/structure-plan.json`, `structure-policy.yaml`, `structure-plans/<hash>/...`.
5. **Evidence projection**: `atlas evidence` reads the existing artifacts above → `EvidenceBundle` (optionally writes `.autoatlas/evidence.json`, rebuildable; **on-disk artifacts remain the source of truth**).
6. **Change Proof**: `atlas proof [--run <ID>]` reads run.json + evidence (plus prompt/applied records, artifact sha256) → `autoatlas.change_proof` (`--out` is the only write); `atlas proof verify <FILE>` reads only that file and checks structure / internal consistency / `proofHash` self-integrity (does not access the repository, does not re-verify).
7. **Consumption**: the Studio canvas/inspector reads evidence (including the C `#auto-section` read-only draft preview/run); CI can use `atlas evidence --json` as a read-only summary; MCP provides 10 read-only/controlled tools (no evidence / proof-specific tool).

**Precedence of truth**: on-disk artifacts (assessment/run.json/execution records) > projection cache (evidence.json) > local UI review annotations. When the projection conflicts with artifacts, artifacts win and a gap is recorded. UI review (approved/rejected/needs_work) is human input and **does not change the gate verdict**.

## 4. Call boundaries

- The code does not split into workspace crates; there is no `src/core/` directory; domain modules sit at the top level of `src/` (`evidence.rs`, `review.rs`, `auto_prompt.rs`, `proof.rs`, etc.).
- `evidence::build_evidence` is the unified projection entry, shared by `atlas evidence`, `atlas auto-prompt`, `atlas proof`, Studio `GET /api/evidence`, and the review projection (`src/main.rs`, `src/auto_prompt.rs`, `src/proof.rs`, `src/studio.rs`, `src/review.rs` all call the same function).
- **Principles**: the domain layer contains no HTTP/CLI parsing; it does not duplicate `assess` / `rewrite` decisions; it only coordinates/projects.
- **Compatibility**: public APIs of existing modules are not removed; CLI output/exit codes are preserved; new JSON fields are additive + `serde(default)`.
- **Anti-patterns (forbidden)**:
  - the Studio frontend recomputing blocking/verdict from assessment itself;
  - MCP implementing yet another set of finding rules;
  - evidence filling missing data in as pass / fabricating before.

## 5. CLI surface (compatibility first)

| Group | Commands | Who uses it | Notes |
|---|---|---|---|
| Verification (CI first choice) | `audit`, `gate`, `badge` | CI / local | audit snapshot; gate exit 0/1/2; badge only renders (0/2) |
| Diagnostics (local) | `analyze`, `assess`, `evidence`, `prompt`, `fix-prompt`, `baseline` | local / CI read-only | `evidence` read-only projection; runs no agent/commands |
| Proof (local / offline) | `proof [--run <ID>] [--json] [--out <FILE>]`, `proof verify <FILE> [--json]` | local / offline review | read-only projection of run.json + evidence → `autoatlas.change_proof`; `verify` only checks structure/internal consistency/sha256 self-integrity (not a signature, not re-verification); exit 0/1/2 |
| Repair (local) | `rewrite`, `auto-prompt`, `auto-rewrite --approve` (the latter two via CLI + Studio C panel) | local / Studio calls | external agent; isolated by default; Trust Guard; `--in-place` risk (not available to `auto-rewrite`); the automatic path requires explicit human approval and hash checks; external LLM prompt rewriting is not implemented |
| Integration / workbench | `init`, `studio`, `mcp`, `link`, `version` | local / IDE | link writes three managed files; mcp stdio; studio local HTTP |

- **Layering rule**: CI calls only the "Verification" group; the "Repair" group never enters the CI workflow (auto rewrite is local only, off by default, needs approval).
- **Compatibility policy**: existing command names are not broken without reason; if renamed, the old name stays as an alias + one release of deprecation warning before removal; every alias has a test.
- Test baseline (single source of numbers: [TRUST_BENCHMARKS.md](../TRUST_BENCHMARKS.md) (Chinese)): Windows local `cargo test` **291 passed / 0 failed** (27 `test result` lines); GitHub-hosted `ubuntu-latest` `build-test` **290 passed / 0 failed** (27 lines); `windows-smoke` (`windows-latest`) **291 passed / 0 failed**.

## 6. Studio canvas and evidence chain

- Structure canvas, compiled plan, file editing/conflict/history, rewrite dialogs.
- **Evidence canvas**: module-node badge (blocked/advisory/pass/unknown/not_run + finding count) + inspector (module → finding → evidence event, collapsible) + gaps/error retry; `GET /api/runs` run selector and before/after comparison (new runs record real snapshots; where none are recorded: not recorded / `attempt_sequence` fallback); `POST /api/review` + `.autoatlas/reviews.json` human review (recorded only, never changes verdict).
- **C panel `#auto-section`**: after evidence loads, automatically previews read-only via `POST /api/auto/draft {write:false}`; explicit save draft → explicit apply → explicit approval checkbox + agent command/limits → `POST /api/auto/rewrite {approve:id:hash,…}`; nothing executes by default; no LLM.
- **Frontend boundary**: evidence rendering logic (including the C panel `#auto-section`) is implemented as namespaces/sections inside `studio/app.js` + `style.css` and is not split into separate modules; it only consumes the same backend schema.
- **Evidence snapshots**: rewrite records real EvidenceSnapshot in `attempts[].before/after` (a summary; no patch/diff); runs without snapshots are not fabricated. For measurement records and limits see [studio/README.md](../../studio/README.md) (Chinese) and [GAP_LIST.md](GAP_LIST.md).

## 7. Security and trust boundaries

- CI does only deterministic verification; no LLM, no auto-fix; `--run-commands` requires trusted configuration.
- Auto prompt / auto rewrite: off by default; explicitly enabled locally + approval + caps (attempts/time/changedFiles/SCOPE); Trust Guard is not bypassed; evidence/logs are recorded. The CLI and the Studio C panel share the same backend constraints; Studio auto-sends only a read-only preview on load/refresh — save/apply/ticking approval/run all require explicit actions; external LLM prompt rewriting is not implemented.
- `--sarif` input snapshots; Trust Guard checks policy/baseline/structure-policy; do not treat Trust Guard as an OS sandbox.
- Change Proof: `atlas proof` is read-only; `atlas proof verify` only performs file structure/internal consistency/proofHash self-integrity (keyless sha256; **not a signature, not proof of origin, not re-verification, does not access the repository**); `verified=true` is only a restatement of the 5 gate fields recorded in the run and does not mean the evidence is complete or the code is correct; it does not change the verdict or modify artifacts.
- Studio local HTTP: Host/Origin/JSON/4MB; no token auth; do not expose publicly.
- Untested ⚠: real MCP clients, real external coding-agent CLIs (Claude Code / Codex / Gemini CLI), and the `action.yml` consumer Action / AI-PR Guardian real PRs (see [CI_AND_IDE.md](../CI_AND_IDE.md) (Chinese)).

## 8. Testing and compatibility guardrails

- Test baseline: Windows local `cargo test` **291 passed / 0 failed**; GitHub-hosted `ubuntu-latest` `build-test` **290 passed / 0 failed** (27 `test result` lines; on Linux 1 `#[cfg(windows)]` badge test is not compiled); `windows-smoke` (`windows-latest`) **291 passed / 0 failed**. Data, composition, and reproduction: [TRUST_BENCHMARKS.md](../TRUST_BENCHMARKS.md) (Chinese).
- Key compatibility tests: `tests/audit.rs`, `tests/entry_consistency.rs`, `tests/gate_truth.rs`, `tests/import_confidence.rs`, `tests/plan_version.rs`, `tests/link.rs`, `tests/file_safety.rs`, `tests/mcp_tools.rs`, `tests/proof.rs`; Studio regressions are recorded in `studio/README.md`.
- JSON schema changes: `#[serde(default)]` / optional; existing artifacts readable; new fields documented.
- Doc drift: test numbers have a single source in [TRUST_BENCHMARKS.md](../TRUST_BENCHMARKS.md) (Chinese); README and other docs reference that page and do not invent other numbers.
- Existing tests are not deleted or weakened; new capabilities come with their own tests.
