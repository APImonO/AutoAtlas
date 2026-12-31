# Quality gates and verification truth (R3a)

AutoAtlas separates two questions that used to be conflated:

1. **Did the static checks find anything?** (`findings`, `blockingCount`, `advisoryCount`)
2. **Was the evidence needed to trust a clean verdict actually produced?** (`verification` coverage)

By default (`verification.strict: false`) the verdict rules are the historical ones, so existing
repositories, configs, CI jobs and tests keep their exact behaviour. Setting
`verification.strict: true` turns on evidence-aware, fail-closed verdicts: a clean static scan with
no executed required command is `UNKNOWN`, not `PASS`.

## Configuration

`.autoatlas/quality.yaml`:

```yaml
schemaVersion: "0.2"
verification:
  strict: true            # default false = legacy verdicts

commands:
  - id: lint
    command: "npm run lint"
    timeoutSecs: 120
    required: true        # default true; only required commands count as evidence
    dimension: correctness
  - id: unit-tests
    command: "npm test"
    timeoutSecs: 300
    required: true
    dimension: test-strength
  - id: optional-audit
    command: "npm audit --audit-level=high"
    timeoutSecs: 120
    required: false       # optional commands are advisory only, never required evidence
    dimension: security
```

`atlas init` writes a commented `verification:` block (`strict: false`) via `config_template()`.
Missing `verification` in an older YAML deserializes to `VerificationPolicy { strict: false }`.
`load_config` is the single source of truth; policy merging does not touch `verification`.

Run the evidence-producing commands explicitly:

```bash
atlas assess . --run-commands --json
atlas gate . --quiet --run-commands      # exit 0 only for PASS / PASS_WITH_ADVISORY
```

`atlas gate` already exits `1` for both `BLOCKED` and `UNKNOWN`; no CLI change was needed for
strict mode.

## What counts as required evidence

- **Required command ids** (`verification.requiredCommands`) are the `id`s of entries in
  `commands:` whose `required` is `true` (the default), in config order.
- **Executed required ids** (`verification.executedRequired`) are required commands that actually
  appear in `executedChecks` for this assessment. `executedChecks` contains every command run when
  `--run-commands` / `options.run_commands = true` is passed. A `fail` or `timeout` outcome is still
  an executed/measured check; its blocking effect is handled separately by the finding.
- **Missing required ids** (`verification.missingRequired`) are required ids with no executed check.
  Typical cause: `commands:` configured but `--run-commands` not passed.
- **`evidenceComplete`** is `true` **iff** at least one required command is configured and
  `missingRequired` is empty. Optional-only configs are therefore never "complete".
- **`reasons`** explains an incomplete coverage:
  - no required gate configured: `verification.strict=true but no required command gate is configured`
    (strict) or an equivalent legacy wording when `strict=false`;
  - required gates not executed: `required command gates were not executed: <ids>; pass --run-commands`.
- `Assessment.verification` has `serde(default)` so older `assessment.json` documents without the
  field still deserialize (strict=false, empty lists, evidenceComplete=false).
- Command failures are never baseline-suppressible. Baseline state does not alter coverage: a
  baselined command finding cannot arise because command findings are always `freshness: "new"`.

## Verdict truth table

Precedence, top to bottom.

### Legacy: `verification.strict == false` (default, backwards compatible)

| blocking findings | `sourceFiles == 0` | other findings | Verdict |
|---|---|---|---|
| > 0 | any | any | `BLOCKED` |
| 0 | yes | any (advisory only) | `UNKNOWN` |
| 0 | no | none | `PASS` |
| 0 | no | only advisory | `PASS_WITH_ADVISORY` |

Coverage is still populated truthfully (`strict=false`, `evidenceComplete` may be `false`, reasons
recorded in `verification.reasons`), but it does **not** change the verdict and is not appended to
`unknowns`. Existing unknown messages for unexecuted commands remain as before.

### Strict: `verification.strict == true`

| blocking findings | `sourceFiles == 0` | `evidenceComplete` | other findings | Verdict |
|---|---|---|---|---|
| > 0 | any | any | any | `BLOCKED` |
| 0 | yes | any | any | `UNKNOWN` |
| 0 | no | false | any (incl. advisory/none) | `UNKNOWN` |
| 0 | no | true | none | `PASS` |
| 0 | no | true | only advisory | `PASS_WITH_ADVISORY` |

Strict-mode examples:

| Scenario (`strict: true`) | requiredCommands | executedRequired | missingRequired | evidenceComplete | Verdict |
|---|---|---|---|---|---|
| no `commands` at all | `[]` | `[]` | `[]` | false | `UNKNOWN` |
| only optional commands, executed and passing | `[]` | `[]` | `[]` | false | `UNKNOWN` |
| required `lint` configured, `--run-commands` not passed | `[lint]` | `[]` | `[lint]` | false | `UNKNOWN` |
| required `lint` passes with `--run-commands` | `[lint]` | `[lint]` | `[]` | true | `PASS` |
| required `lint` passes + static largeFile advisory | `[lint]` | `[lint]` | `[]` | true | `PASS_WITH_ADVISORY` |
| required `lint` fails with `--run-commands` (blocking finding) | `[lint]` | `[lint]` | `[]` | true | `BLOCKED` |
| required `lint` times out (blocking finding) | `[lint]` | `[lint]` | `[]` | true | `BLOCKED` |
| static cycle blocker, no commands | `[]` | `[]` | `[]` | false | `BLOCKED` |

Key points:

- `BLOCKED` always wins, including over both `UNKNOWN` reasons.
- `sourceFiles == 0` is still `UNKNOWN` even if required commands passed (nothing static to assess).
- Under strict, `evidenceComplete == false` forces `UNKNOWN` regardless of whether the static scan
  was clean or had advisory findings.
- A failed/timed-out required command is executed evidence, so `evidenceComplete` is `true` while
  the verdict is `BLOCKED`; do not read `evidenceComplete` as "all checks passed".

## Unknowns and passport

- Under `strict: true` and incomplete coverage, each verification reason is appended to
  `Assessment.unknowns` (deduplicated), so `assessment.json` and the passport's
  `## Unknowns / not measured` list show why a clean scan is `UNKNOWN`.
- `render_passport` always emits a `## Verification` section (strict and legacy) with:
  `strict` (legacy is rendered as `strict: false (legacy)`), `requiredCommands`,
  `executedRequired`, `missingRequired`, `evidenceComplete`, and `reasons`.
- Existing passport sections (`Gates`, `Checks`, `Metrics`, `Blocking findings`,
  `Advisory findings`, `Unknowns / not measured`, `Dimensions`, `Reproduce`) are kept.
- In strict mode with configured required commands, the reproduce hint includes `--run-commands`
  even when no check ran, so the suggested command would actually produce the missing evidence.

Example strict passport excerpt after a clean scan without running required commands:

```markdown
## Verification

- strict: true
- requiredCommands: `lint`
- executedRequired: (none)
- missingRequired: `lint`
- evidenceComplete: false
- reasons:
  - required command gates were not executed: lint; pass --run-commands
```

## Entry points and fail-closed behaviour（R3b 更新，2026-12-31）

`load_config` feeds the same `verification` policy to every caller. R3b 已把 `runCommands` / `sarif` opt-in 接到所有分析入口（详见 [ENTRY_CONSISTENCY.md](ENTRY_CONSISTENCY.md) 的入口矩阵）：

- `atlas assess .` / `atlas gate .`: pass `--run-commands` to execute commands; `--sarif` repeatable. In strict mode, omitting `--run-commands` yields `UNKNOWN` (or `BLOCKED` if blocking findings); `gate` exits `1`.
- `atlas fix-prompt`: now accepts `--run-commands` and repeatable `--sarif <FILE>` (cwd-relative) before collecting blockers. Command-only blockers without a file location still cannot produce a scope (exit 2; no fake scope). Under strict + UNKNOWN with no blockers the error explains the verification gap.
- MCP `atlas_get_quality_passport` / `atlas_run_gate` / `atlas_generate_fix_prompt`: accept optional `runCommands` (boolean) and `sarifFiles` (string array; relative to the server's `--root`). `atlas_run_gate` additionally returns `verification` and `unknowns`. Defaults stay static.
- Studio `GET /api/state`: accepts opt-in `runCommands=1|true` and repeatable `sarif=<relpath>` query params (relative to repo root); `state_value(root)` remains the static default. `POST /api/rewrite` accepts `runCommands` and optional `sarifFiles` (root-relative). The Studio UI currently sends only its rewrite-dialog `runCommands` checkbox; it has no state-level query toggle.
- `atlas rewrite`: `--run-commands` and repeatable `--sarif <FILE>` (cwd-relative) are forwarded to preflight + every verification. SARIF input bytes are read into memory before the agent runs, staged for preflight, then written/verified under `.autoatlas/runs/<id>/inputs/`; agent edits to original or run-dir copies cannot weaken the gate. Missing/unreadable → exit 2 before any run dir/agent.
- Without opt-in and with `verification.strict: true`, clean static trees are `UNKNOWN` (blocking findings still take precedence → `BLOCKED` so remediation prompts can be generated).
- Path resolution + current limits: [ENTRY_CONSISTENCY.md](ENTRY_CONSISTENCY.md).

## Compatibility

- Default `strict: false`: all legacy verdicts, unknowns and exit codes are unchanged.
- `Assessment` gains a `verification` object; consumers that ignore unknown JSON fields are
  unaffected. It is always serialized (not skipped) so artifacts show coverage even in legacy mode.
- `Assessment` literals inside this crate are constructed in `src/assess.rs`; external test helpers
  build assessments through `assess_repo*`, so no other source changes were required.
- `AssessOptions`, `assess_repo` and `assess_repo_with_options` signatures are unchanged.
- A config with no `commands:` and no `verification:` behaves exactly as before.
- Invalid command configs (duplicate ids, non-positive timeouts, empty commands) are still only
  rejected when commands are actually run; strict mode never runs commands implicitly.

## Known limitations (R3a / R3b)

- **Only command gates count as required evidence.** Static checks, imported SARIF results and
  other analysis do not contribute to `evidenceComplete`. SARIF import is not counted as a
  required command and does not replace executing project checks.
- **Five-state per-dimension semantics are not implemented.** Dimensions still use the older
  status strings (`checked` / `partial` / `fail` / `not_run`); strict mode changes only the
  overall verdict and adds coverage records. It does not turn each dimension into a five-state
  gate, and it does not make `partial`/`not_run` dimensions blocking by themselves.
- **No SARIF emission of verification gaps, no coverage threshold, no mutation testing.** Coverage
  and mutation scores are still not measured; `evidenceComplete` means "required commands ran",
  not "the project is well tested".
- **Evidence quality depends on the configured command.** A trivial required command such as
  `true` would satisfy coverage; AutoAtlas trusts the configuration. A command that is executed
  but only partially checks the repo is a policy-authoring concern, not something the gate can
  infer.
- **No persistent evidence cache / provenance attestation.** Coverage reflects this run's
  `executedChecks` only; results are not signed, cached or reused across runs.
- **Entry-point parity is opt-in, not automatic.** R3b lets Studio state, MCP tools, fix-prompt and rewrite accept `runCommands` / SARIF, and strict applies everywhere through `load_config`; but a caller that omits the options still gets a static result (strict + clean → `UNKNOWN`). The Studio UI has no toggle for state-level command execution yet (rewrite dialog's `runCommands` checkbox is wired). `command.*` blockers without a file cannot yield a scoped fix prompt. See [ENTRY_CONSISTENCY.md](ENTRY_CONSISTENCY.md).
- **Process-level limits unchanged.** Commands still run from the repository root through
  `cmd /C` / `sh -c` with `timeoutSecs`; output tails are bounded in `executedChecks`, and
  environment isolation/sandboxing of those commands is not provided by this change.

## Tests

`tests/gate_truth.rs` (10 tests, `a`–`j` in the names) covers:

| Test | Scenario |
|---|---|
| `a_*` | strict=false, no commands, clean -> `PASS`, coverage recorded, `evidenceComplete=false` |
| `b_*` | strict=true, no commands -> `UNKNOWN`, reasons/unknowns present, `atlas gate` exit 1, JSON envelope |
| `c_*` | strict + required pass + `--run-commands` -> `PASS`, required/executed/missing/evidenceComplete exact; gate exit 0 |
| `d_*` | same without the flag -> `UNKNOWN`, missing `[lint-pass]`, reason/unknown, gate exit 1 |
| `e_*` | strict + optional-only (even executed passing) -> `UNKNOWN`, optional excluded from required evidence |
| `f_*` | strict + required fail -> `BLOCKED`, failed id in `executedRequired`; timeout also `BLOCKED` and counts as executed |
| `g_*` | strict + static blocking cycle, no commands -> `BLOCKED` precedence, coverage still incomplete |
| `h_*` | strict + static advisory (largeFile) + required pass -> `PASS_WITH_ADVISORY`, evidence complete |
| `i_*` | passport `## Verification` for strict complete / strict missing / legacy; old JSON without `verification` deserializes |
| `j_*` | template contains `verification:`/`strict: false` and parses; flipped strict parses; written file round-trips; old YAML defaults false |

Run all suites from the repository root (Cargo on PATH):

```bash
cargo test
```
