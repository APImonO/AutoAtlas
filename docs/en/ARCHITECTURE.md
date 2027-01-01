[中文](../ARCHITECTURE.md) | **English**

# AutoAtlas Architecture and Module Boundaries (plan v3.0 / v0.3.0-preview)

![AutoAtlas system architecture and data flow](../assets/autoatlas-architecture.svg)

> Diagram: AutoAtlas system architecture and data flow (drawn from the actual modules in `src/*.rs` / `studio/`; PNG preview [autoatlas-architecture.png](../assets/autoatlas-architecture.png)).

> Status: first draft 2026-12-31; lightly revised 2027-01-01 against main `70374d3` + the C Studio UI / Change Proof commits. **The A3 evidence layer, B1–B4 Studio evidence canvas/human review, C1/C2/C4 (CLI + Studio C panel), and Change Proof MVP are delivered**; `src/review.rs`, `src/auto_prompt.rs`, and `src/proof.rs` are delivered; **C3 (external LLM prompt rewriting), B5, and hosted CI are not done**; `src/core/` (`audit_service`, etc.) is still not split out. Unimplemented items are marked "target / follow-up".
> Goal: make ownership of "graph, evidence, gates, repair" clear, and stop piling logic into `main.rs` / `studio/app.js`.
> Snapshot of current status, measured numbers, and honest limitations: [RESULTS_SUMMARY.md](RESULTS_SUMMARY.md).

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
- **Local repair**: `prompt/fix-prompt → rewrite` (external agent); no built-in LLM; Trust Guard lives inside rewrite. `review` human input (recorded only) and `auto-prompt → human apply → auto-rewrite --approve` (C1/C2/C4, CLI + Studio C panel) have been added; C3 external LLM is not done.
- **Evidence layer (A3 delivered)**: projects Assessment, executedChecks, verification, findings, run.json attempts, prompt, etc. into a unified `EvidenceBundle` (`atlas evidence`) for the Studio canvas and auto prompts; `review` is merged via evidence, and `evidence --run` reads the before/after snapshots of attempts.
- **Change Proof (MVP delivered)**: `atlas proof` read-only projects run.json + evidence → `autoatlas.change_proof`; `atlas proof verify` only checks structure / internal consistency / `proofHash` (sha256 self-check; not a signature, not re-verification, does not access the repository).
- **Studio / MCP / link** are **consumers**; they do not each copy a set of decision logic.

## 2. Module layers (current code)

### 2.1 Domain / core (pure logic; reusable by CLI / Studio / MCP)

| File | Responsibility | Stable contract |
|---|---|---|
| `src/model.rs` | `ProjectMap` / `DependencyGraph` / `Finding` / `Assessment` / `ImportConfidence` / `VerificationCoverage` | JSON schemaVersion `"0.2"`; existing top-level fields of `assessment.json` preserved; new fields `serde(default)` |
| `src/config.rs` | reads `.autoatlas/quality.yaml`; gate modes, commands, verification.strict, `gates.unresolvedImportConfidence`, architecture policy merge | old YAML missing fields still readable; defaults preserve old behavior |
| `src/adapters/*` | 7-language regex/tokenizer import extraction; `mask.rs` lexical mask feeds confidence | `ImportRef.confidence` defaults to High; fake imports in comments/strings dropped; Medium is advisory by default |
| `src/analyze.rs` | scan files → ProjectMap + Graph; write `.autoatlas` artifacts; classify shell placeholders/etc. | deterministic output (except generatedAt); skips target/node_modules etc. |
| `src/graph.rs` | edge aggregation, cycles, boundary and other graph computations | contract with the adapter `ImportKind` |
| `src/assess.rs` | findings, gates, command execution, SARIF import, verification coverage, verdict, passport/SARIF artifacts | **the only** verdict implementation; `strict` semantics: see docs/QUALITY_GATES.md |
| `src/quality.rs` | external command execution & SARIF parsing (called by assess) | command failure/timeout → command.* finding; SARIF read only from provided files |
| `src/policy.rs` | `.autoatlas/structure-policy.yaml` load/save/apply; forbid/allow/lock | shared by Studio ops and Gate |
| `src/prompt.rs` | task cards / fix prompt generation, artifacts | does not execute an agent |
| `src/rewrite.rs` | isolated/in-place loop, Trust Guard, budgets, run.json, SARIF snapshots | called only through `RewriteOptions`; Trust Guard cannot be disabled; old run.json readable |
| `src/structure.rs` | StudioOp → StructurePlan (tasks/planHash/baseCommit/DAG) | planHash inputs fixed; old plans readable |
| **`src/evidence.rs` (A3 delivered)** | Assessment/run.json → unified `EvidenceBundle` projection; the core of `atlas evidence` | read-only; missing data → `gaps`/`recorded:false`; never fabricates before/after; deterministic |
| **`src/review.rs` (B4 delivered)** | human review store `.autoatlas/reviews.json` (approved/rejected/needs_work/unreviewed + note); the evidence projection only merges `review` | recorded only, never changes verdict/findings; broken store → `reviews_unreadable` gap |
| **`src/auto_prompt.rs` (C1/C2/C4 delivered, CLI + Studio)** | evidence → deterministic draft (hash / evidenceHash); `--write` / `--apply --expect-hash --yes` → active prompt; `auto-rewrite --approve ID:HASH` calls the existing `run_rewrite`; Studio `/api/auto/draft`, `/api/auto/rewrite` | read-only by default; no LLM; apply/approve require explicit human confirmation; stale rejected; always isolated, bounded; CI must not call it |
| **`src/proof.rs` (Change Proof MVP delivered)** | `atlas proof [--run <ID>] [--json] [--out <FILE>]`: read-only projection of run.json + evidence + prompt/applied/artifact hashes → `autoatlas.change_proof` v1; `atlas proof verify <FILE> [--json]` self-check | `proofHash = sha256(canonical-json(body without proofHash))`; `verified` is derived only from the 5 gate fields recorded in the run (missing field → false + reason); old run without snapshots → null + gap; **self-integrity, not a signature / not re-verification**; exit 0/1/2 |
| `src/util.rs` | hash/time/atomic write etc. | — |
| `src/audit.rs` / `src/badge.rs` | `audit` compact summary / `badge` SVG rendering | compatibility contracts: tests/audit.rs / tests/badge.rs |

### 2.2 Interaction surfaces (thin entry points; must not become a second verdict implementation)

| File | Responsibility | Boundary |
|---|---|---|
| `src/main.rs` | clap subcommands; calls the domain layer; exit codes | keep business logic pushed down; now includes `evidence` / `proof` / `auto-prompt` / `auto-rewrite` etc.; old commands compatible |
| `src/studio.rs` | local std-only HTTP server; state/compile/rewrite/file APIs; static assets | not exposed publicly; file writes use baseHash/409/backup; added `/api/evidence[?run=]`, `/api/runs`, `/api/review`, `/api/auto/draft`, `/api/auto/rewrite` |
| `studio/app.js` / `index.html` / `style.css` | Studio frontend | still a large single file (B5 extraction not done); B1–B4 evidence canvas/run comparison/human review + C `#auto-section` (read-only preview/save/apply/approved run) delivered; does not copy the Rust verdict logic |
| `src/mcp.rs` | stdio MCP 10 tools | read-only / controlled writes; no tool that executes an arbitrary agent |
| `src/link.rs` | managed block writes to AGENTS/CLAUDE/Cursor | never touches content outside the block; all-or-nothing |
| the CLI wrapper around `src/rewrite.rs` | `atlas rewrite` | same core rewrite; the Studio rewrite API also calls it |

## 3. Data flow and source of truth (single source of truth)

1. **Analysis**: `analyze` → `.autoatlas/project.map.json`, `dependency.graph.json`, `report.md`.
2. **Assessment**: `assess`/`gate` (or `audit`, reusing static assessment) → `assessment.json`, `assessment.sarif`, `passport.md`; `executedChecks` appears only with `--run-commands`; `verification` describes required evidence coverage.
3. **Repair**: `prompt/fix-prompt` → `.autoatlas/prompts|tasks`; `rewrite` → `.autoatlas/runs/<id>/run.json` (attempts, changedFiles, finalVerdict, trust/budget, prompt/log files); SARIF input snapshots go to `runs/<id>/inputs/`.
4. **Structure**: Studio `compile` → `.autoatlas/structure-plan.json`, `structure-policy.yaml`, `structure-plans/<hash>/...`.
5. **Evidence projection** (A3): `atlas evidence` reads the existing artifacts above → `EvidenceBundle` (optionally writes `.autoatlas/evidence.json`, rebuildable; **on-disk artifacts remain the source of truth**).
6. **Change Proof** (MVP): `atlas proof [--run <ID>]` reads run.json + evidence (plus prompt/applied records, artifact sha256) → `autoatlas.change_proof` (`--out` is the only write); `atlas proof verify <FILE>` reads only that file and checks structure / internal consistency / `proofHash` self-integrity (does not access the repository, does not re-verify).
7. **Consumption**: the Studio canvas/inspector reads evidence (including the C `#auto-section` read-only draft preview/run); CI can use `atlas evidence --json` as a read-only summary; MCP may add read-only evidence tools later (not an A3 hard requirement).

**Precedence of truth**: on-disk artifacts (assessment/run.json/execution records) > projection cache (evidence.json) > local UI review annotations. When the projection conflicts with artifacts, artifacts win and a gap is recorded. UI review (approved/rejected/needs_work) is human input and **does not change the gate verdict**.

## 4. Target core abstraction (A4 target; **not yet implemented**; no workspace split)

> Current state: the `src/core/` directory does not exist yet. `src/evidence.rs`, `src/review.rs`, and `src/auto_prompt.rs` are delivered as top-level modules; extracting `audit_service` / `rewrite_service` remains a follow-up goal.

Target structure (incremental implementation; no rewrite from scratch):

```
src/core/
  mod.rs        // exports
  evidence.rs   // EvidenceBundle / NodeAudit / EvidenceEvent / Comparison / Gap + build functions
  audit_service.rs   // stable calls for CLI audit/evidence, MCP, Studio (target; evidence/audit first)
  rewrite_service.rs // call coordination for CLI rewrite, Studio (target; follow-up)
```

- **Steps**: the `evidence` module (A3) is delivered; CLI `evidence`/`audit`, Studio `/api/evidence`, and `auto-prompt` now all call the same `build_evidence` builder; formally extracting `audit_service` / `rewrite_service` and migrating MCP/rewrite remain follow-ups.
- **Principles**: core contains no HTTP/CLI parsing; does not duplicate assess/rewrite decisions; it only coordinates/projects.
- **Compatibility**: public APIs of old modules are not removed; CLI output/exit codes do not change; new JSON fields are additive + serde default.
- **Anti-patterns (forbidden)**:
  - the Studio frontend recomputing blocking/verdict from assessment itself;
  - MCP implementing yet another set of finding rules;
  - evidence filling missing data in as pass / fabricating before.
- **When to split workspace crates**: re-evaluate once the core boundary is stable and at least 2 consumers (CLI + Studio) call only through core; not splitting in these 4 weeks (the user chose "medium").

## 5. CLI surface (A4 doc; compatibility first)

| Group | Commands | Who uses it | Notes |
|---|---|---|---|
| Verification (CI first choice) | `audit`, `gate`, `badge` | CI / local | audit snapshot; gate exit 0/1/2; badge only renders (0/2) |
| Diagnostics (local) | `analyze`, `assess`, `evidence`, `prompt`, `fix-prompt`, `baseline` | local / CI read-only | `evidence` read-only projection; runs no agent/commands |
| Proof (local / offline) | `proof [--run <ID>] [--json] [--out <FILE>]`, `proof verify <FILE> [--json]` | local / offline review | read-only projection of run.json + evidence → `autoatlas.change_proof`; `verify` only checks structure/internal consistency/sha256 self-integrity (not a signature, not re-verification); exit 0/1/2 |
| Repair (local) | `rewrite`, `auto-prompt`, `auto-rewrite --approve` (the latter two via CLI + Studio C panel) | local / Studio calls | external agent; isolated by default; Trust Guard; `--in-place` risk (not available to `auto-rewrite`); the automatic path requires explicit human approval and hash checks; C3 not done |
| Integration / workbench | `init`, `studio`, `mcp`, `link`, `version` | local / IDE | link writes three managed files; mcp stdio; studio local HTTP |

- **Layering rule**: CI calls only the "Verification" group; the "Repair" group never enters the CI workflow (auto rewrite is local only, off by default, needs approval).
- **Compatibility policy (lead's decision)**: the user allows free refactoring/deprecation of old commands, but this cycle first **does not break old names without reason**; if renamed in the future: keep the old name as an alias + one release of deprecation warning, then remove; every alias has a test.
- New `evidence` / `auto-prompt` / `auto-rewrite` / `proof` / `proof verify` etc. commands must keep the full suite green (currently **281 passed / 0 failed**, 27 `test result` lines, see §8).

## 6. Studio canvas and evidence chain (B1–B4 + C UI delivered; B5 extraction not done)

- Already present: structure canvas, compiled plan, file editing/conflict/history, rewrite dialogs.
- Delivered (B1–B4): module-node badge (blocked/advisory/pass/unknown/not_run + finding count) + inspector (module → finding → evidence event, collapsible) + gaps/error retry; `GET /api/runs` run selector and real before/after comparison (new runs record it; for old runs without it, not recorded / `attempt_sequence` fallback); `POST /api/review` + `.autoatlas/reviews.json` human review (recorded only, never changes verdict).
- C UI (task-41 delivered): after evidence loads, `#auto-section` automatically previews read-only via `POST /api/auto/draft {write:false}`; explicit save draft → explicit apply → explicit approval checkbox + agent command/limits → `POST /api/auto/rewrite {approve:id:hash,…}`; nothing executes by default; no LLM; real E2E auto-flow 22/22, demo probe 4/4, stub 38/38; screenshots 33/34.
- Frontend boundary: evidence rendering logic (including the C panel `#auto-section`) is implemented as namespaces/sections inside `studio/app.js` + `style.css` and **is not yet split into separate modules (B5 not done)**; it only consumes the same backend schema.
- Evidence snapshots: new rewrite runs record real EvidenceSnapshot in `attempts[].before/after` (a summary; no patch/diff); old runs are not fabricated. For real E2E numbers and limits see [RESULTS_SUMMARY.md](RESULTS_SUMMARY.md) §3.3.

## 7. Security and trust boundaries (must not be crossed)

- CI does only deterministic verification; no LLM, no auto-fix; `--run-commands` requires trusted configuration.
- Auto prompt / auto rewrite: off by default; explicitly enabled locally + approval + caps (attempts/time/changedFiles/SCOPE); Trust Guard is not bypassed; evidence/logs are recorded. (C1/C2/C4 delivered: CLI + Studio C panel, see `docs/AUTO_PROMPT.md`, `studio/README.md`; Studio only auto-sends a read-only preview on load/refresh — save/apply/ticking approval/run all require explicit actions; C3 LLM not done.)
- `--sarif` input snapshots; Trust Guard checks policy/baseline/structure-policy; do not treat Trust Guard as an OS sandbox.
- Change Proof: `atlas proof` is read-only; `atlas proof verify` only performs file structure/internal consistency/proofHash self-integrity (keyless sha256; **not a signature, not proof of origin, not re-verification, does not access the repository**); `verified=true` is only a restatement of the 5 gate fields recorded in the run and does not mean the evidence is complete or the code is correct; it does not change the verdict or modify artifacts.
- Studio local HTTP: Host/Origin/JSON/4MB; no token auth; do not expose publicly.
- Untested items ⚠ (hosted runner, real MCP clients, real Claude/Codex, Gemini CLI awaiting the user).

## 8. Testing and compatibility guardrails

- Full `cargo test` currently **281 passed / 0 failed** (27 `test result` lines; local re-run on the morning of 2027-01-01; added `tests/proof.rs` 13, `tests/studio_evidence.rs` 6); new tests were added for evidence/canvas/automation/Change Proof; old tests must not be deleted or weakened.
- Key compatibility tests: `tests/audit.rs`, `tests/entry_consistency.rs`, `tests/gate_truth.rs`, `tests/import_confidence.rs`, `tests/plan_version.rs`, `tests/link.rs`, `tests/file_safety.rs`, `tests/mcp_tools.rs`, Studio regressions (recorded in `studio/README.md`).
- JSON schema changes: `#[serde(default)]` / optional; old artifacts readable; new fields documented.
- Doc drift: `plan.md` is the current collaboration route; `docs/TRUST_BENCHMARKS.md` is the single source for test numbers; README references do not invent other numbers.

## 9. Scope of changes at the time of A4 (historical)

- Added this document and `docs/EVIDENCE_CHAIN.md` (A3 output).
- Added `src/evidence.rs` + `atlas evidence` + `tests/evidence.rs` (A3).
- No workspace split; no old CLI changes; no new dependencies.
- Remaining A4 items: `core/audit_service`, CLI help grouping, README entry-table update (depending on this round's capacity).

> Follow-up (morning of 2027-01-01, main `70374d3` + C Studio UI / Change Proof commits): A3 progressed to B1–B4, C1/C2/C4 (CLI + Studio C panel), and the Change Proof MVP (`src/review.rs`, `src/auto_prompt.rs`, `src/proof.rs`); `src/core/` extraction, C3, B5, and hosted CI are still not done. For the full status see [RESULTS_SUMMARY.md](RESULTS_SUMMARY.md).
