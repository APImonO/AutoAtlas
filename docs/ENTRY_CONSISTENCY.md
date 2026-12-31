# Entry consistency: quality options across CLI, MCP, Studio and rewrite (R3b)

R3a introduced `verification.strict` and `Assessment.verification` coverage in the shared
assessor (`src/config.rs`, `src/model.rs`, `src/assess.rs`; see [QUALITY_GATES.md](QUALITY_GATES.md)).
R3b makes the opt-in quality depth — executing configured command gates and importing SARIF
2.1.0 reports — reach the remaining entry points without changing their default behaviour.

The three knobs are the same everywhere:

| Knob | Meaning | Default |
|---|---|---|
| `runCommands` / `--run-commands` | Execute `commands:` from `.autoatlas/quality.yaml` (`required: true` failures/timeouts block; optional failures are advisory). | **false** (static-only) |
| `sarifFiles` / `--sarif <FILE>` | Import SARIF 2.1.0 results as external findings (repeatable). | **empty** (ignore reports on disk) |
| `verification.strict` (config only) | When true, missing required-command evidence turns an otherwise clean assessment into `UNKNOWN`. | **false** (legacy verdicts) |

`verification.strict` is read from the project config by every entry point; it is not a per-call
flag. `runCommands` and SARIF inputs are opt-in per call. The baseline rules are unchanged:
static and imported-SARIF findings can be baselined; command failures/timeouts are run-local and
are **never** suppressed by the baseline. See QUALITY_GATES.md for the verdict truth table.

## Entry matrix

| Entry point | Command gates | SARIF import | strict from config | Default (no options) |
|---|---|---|---|---|
| `atlas assess .` | `--run-commands` | `--sarif <FILE>` (repeatable) | yes | static, no SARIF |
| `atlas gate .` | `--run-commands` | `--sarif <FILE>` (repeatable) | yes | static, no SARIF; exit 1 for BLOCKED/UNKNOWN |
| `atlas fix-prompt .` | `--run-commands` | `--sarif <FILE>` (repeatable) | yes | static blockers only |
| MCP `atlas_get_quality_passport` | `runCommands: bool` | `sarifFiles: string[]` | yes | static, no SARIF |
| MCP `atlas_run_gate` | `runCommands: bool` | `sarifFiles: string[]` | yes | static, no SARIF |
| MCP `atlas_generate_fix_prompt` | `runCommands: bool` | `sarifFiles: string[]` | yes | static blockers only |
| Studio `GET /api/state` | `?runCommands=1\|true` | repeated `?sarif=<relpath>` (URL-decoded) | yes | `state_value(root)`: static, no SARIF |
| Studio `POST /api/rewrite` | `runCommands: bool` | `sarifFiles: string[]` | yes | empty options: static, no SARIF |
| `atlas rewrite .` | `--run-commands` | `--sarif <FILE>` (repeatable) | yes | static, no SARIF |

All entry points build on `assess_repo_with_options` / `assess_repo` and therefore return the same
`verdict`, `findings`, `executedChecks`, `unknowns` and `verification` coverage for the same repo
and options.

### `atlas fix-prompt`

```
atlas fix-prompt . [--print] [--id <ID>] [--run-commands] [--sarif <FILE>]...
```

- Uses the project baseline (`load_baseline`) and `AssessOptions { run_commands, sarif_files }`.
- `--run-commands` can add `command.<id>` blocking findings from failing/timed-out required
  commands; `--sarif` can add blocking `sarif.<tool>.<rule>` findings. Both may appear in the
  prompt's `BLOCKERS:` list alongside static findings.
- Default remains static-only: without the flags a configured command is not executed and a
  SARIF report sitting in the repo is ignored.
- **Fileless blockers:** a command finding has no file location. If the *only* blockers are
  fileless (e.g. a failing required command with no static/SARIF finding), `generate_fix_prompt`
  cannot derive a SCOPE and exits `2` with `Blocking findings have no file locations; cannot
  build a scoped fix prompt.` It does not invent a scope and writes no prompt. The assessment
  (with the command finding) is still written to `.autoatlas/assessment.json` before the error.
  When a static/SARIF blocker supplies files, the fileless command blocker is still listed in
  the prompt's blocker text while SCOPE comes only from findings that carry files (and cycle /
  boundary fingerprints).
- **strict without evidence:** with `verification.strict: true` and no executed required
  command, a clean tree is `UNKNOWN` with zero blockers. `fix-prompt` exits `2`; its error says
  the verdict is `UNKNOWN` and includes the verification-gap reasons (e.g. `required command
  gates were not executed: lint; pass --run-commands`) instead of claiming the gate is green.
  Running with `--run-commands` (or configuring/executing the required gates) resolves it.

### MCP tools

`atlas_get_quality_passport`, `atlas_run_gate` and `atlas_generate_fix_prompt` accept two new
optional arguments, validated by their advertised `inputSchema`:

```json
{
  "runCommands": {"type": "boolean"},
  "sarifFiles": {"type": "array", "items": {"type": "string"}}
}
```

- `atlas_get_quality_passport` and `atlas_run_gate` accept only these quality options (plus no
  other fields; `additionalProperties: false` stays). `atlas_generate_fix_prompt` keeps its
  optional `id` and adds the same two fields.
- `atlas_get_quality_passport` returns the full `Assessment` JSON: `executedChecks`,
  `provenance.sarifSources`, `verification` and `unknowns` are all visible.
- `atlas_run_gate` keeps its existing fields (`verdict`, `blockingCount`, `advisoryCount`,
  `baselineUsed`, `blocking[]`) and now also returns:
  - `unknowns`: the assessment's unknowns list (includes strict missing-evidence reasons), and
  - `verification`: the `VerificationCoverage` object (`strict`, `requiredCommands`,
    `executedRequired`, `missingRequired`, `evidenceComplete`, `reasons`).
- `atlas_generate_fix_prompt` runs the assessment with the supplied options before generating
  the prompt, so command/SARIF blockers are included. A fileless-only blocker set produces a
  tool error (`isError: true`, message about no file locations) — no scope is fabricated.
- `runCommands` defaults to `false`; `sarifFiles` defaults to `[]`. `sarifFiles` entries are
  resolved against the MCP server's `--root` (absolute paths are kept as given) and the resolved
  absolute paths appear in `provenance.sarifSources` and `run.json`-like artifacts.
- Protocol compatibility: `initialize`, `tools/list`, notifications, `tools/call` and the
  existing response envelope are unchanged. Older clients that send `{}` / only `id` keep the
  old static behaviour (strict config still applies, so strict + no evidence is `UNKNOWN`).

Example `tools/call`:

```json
{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{
  "name":"atlas_run_gate",
  "arguments":{"runCommands":true,"sarifFiles":["reports/demo.sarif"]}
}}
```

### Studio `GET /api/state`

- Historical `state_value(root)` keeps its signature and remains the default static state
  (no mandatory command execution, no SARIF).
- New `pub fn state_value_with_options(root, &AssessOptions)` is the single implementation
  behind `state_value`; relative `sarif_files` passed directly to the helper are resolved
  against `root` (absolute paths kept). It runs `assess_repo_with_options` with the project
  baseline and writes the same artifacts as before.
- `GET /api/state` accepts optional query parameters:
  - `runCommands=1` or `runCommands=true` (case-insensitive; any other value = false) →
    `AssessOptions.run_commands`;
  - repeated `sarif=<path>` values, URL-decoded (`%2F` etc.), each relative to the **repo
    root** and resolved to an absolute path before assessment (absolute values are kept).
    Unknown query parameters and empty `sarif` values are ignored.
- No query → `state_value(root)` equivalent: static-only. `verification.strict` in config still
  applies, so a strict clean tree without executed required commands is `UNKNOWN` here too.
- Errors (e.g. missing/unreadable SARIF) make the route return HTTP 500 with an `error` body.

Examples:

```
GET /api/state
GET /api/state?runCommands=1
GET /api/state?runCommands=true&sarif=reports%2Fdemo.sarif&sarif=reports%2Fsecond.sarif
```

### Studio `POST /api/rewrite`

- `RewriteRequest` gains optional `sarifFiles: Vec<String>` (camelCase JSON `sarifFiles`).
  Omitted or `[]` → empty, matching the previous static-only Studio rewrite default.
- Relative entries resolve against the repo root (absolute entries are kept); empty strings
  are ignored. The resolved list is passed to `RewriteOptions.sarif_files`.
- `runCommands` was already a request field and is passed through unchanged. Both sets of
  options apply to the preflight and every verification inside `run_rewrite`.
- The Studio front-end is intentionally not changed in R3b: it does not send a `/api/state`
  query and does not send `sarifFiles`, so the UI keeps its old default. These are opt-in API
  capabilities (and testable through `state_value_with_options` / the HTTP routes).
- When a rewrite finishes, `run.json` records `sarifInputs` (see below) and `runCommands`.

### `atlas rewrite`

```
atlas rewrite . [--run-commands] [--sarif <FILE>]... [--agent-cmd ...] ...
```

- `RewriteOptions` gains `sarif_files: Vec<PathBuf>`. `--sarif` is repeatable on the CLI.
- **Path resolution:** CLI `--sarif` paths are relative to the process's invocation cwd (the
  main binary resolves them to absolute paths before constructing options). Studio request
  `sarifFiles` are relative to the repo root. For direct library callers, relative
  `RewriteOptions.sarif_files` resolve against `root`; absolute paths are always kept.
- **Every** rewrite assessment uses the options: the read-only initial preflight, each attempt
  verification, the trusted-policy re-verification after policy tamper/late tamper, and the
  post-restore re-assessment in in-place mode. `--run-commands` is likewise forwarded to all of
  them (existing behaviour, now with SARIF alongside).
- **Missing / unreadable input:** inputs are read before the initial gate and before any run
  directory is allocated. A missing/unreadable `--sarif` file (or malformed SARIF JSON) fails
  the invocation with exit `2`; no `.autoatlas/runs/<id>/` directory is created and no agent is
  started.
- `verification.strict` follows the project config: strict + required gates not executed makes
  the preflight `UNKNOWN` (not green) and every verification `UNKNOWN`, so the loop cannot
  report `passed` without the evidence (it may end `exhausted` / `no_fix_prompt`, as with any
  UNKNOWN without blockers).

#### Trusted SARIF input snapshot

The agent is not allowed to weaken the gate by editing the SARIF report:

1. At the start of `run_rewrite`, every SARIF input is read into memory **once**, before the
   initial gate and before the run directory exists. Missing/unreadable input is a precondition
   error (exit 2, no run dir).
2. The initial preflight assessment imports the SARIF bytes from temporary copies of that
   in-memory snapshot (in the OS temp dir, removed afterwards). The source project is not
   written to. This guarantees the preflight and later verifications see the same bytes.
3. After the run directory is allocated, the canonical bytes are written to
   `.autoatlas/runs/<id>/inputs/NN-<safe-name>.sarif` **before** the agent starts (also for
   already-green runs). `run.json` records this in `sarifInputs[]`:

   ```json
   "sarifInputs": [
     {"file": "inputs/01-report.sarif", "source": "D:\\repo\\reports\\report.sarif"}
   ]
   ```

   The field is omitted when no SARIF was supplied. `file` is relative to the run directory;
   `source` is the resolved input path.
4. Before **every** assessment, the run-dir copies are rewritten from the in-memory snapshot
   (so edits the agent made to the original report, or to the preserved copy, are overwritten).
   The assessment imports those copies, never the original path.
5. After each assessment the copies are read back and compared with the snapshot. If they were
   modified during the assessment (for example by a lingering child of the agent), that
   result is discarded and the assessment is retried from the snapshot; persistent modification
   fails the run closed with an error instead of trusting a weakened gate.

Consequences: in isolated mode the agent may edit the copy of the report inside its workspace
or try to edit the original/run-dir copy; none of those changes can drop a SARIF finding from
verification. In in-place mode the same re-materialization is used before verification, and an
out-of-scope edit of the original report is also visible to the existing Trust Guard / rollback
(if the run fails). The snapshot itself is never read back from a mutable path.

This is tamper resistance for the gate's *inputs*, not an OS sandbox. AutoAtlas cannot stop a
same-user process from writing arbitrary files or interfering with the process itself during an
assessment; the post-assessment byte check plus retry/fail-closed is the guarantee offered here.
A configured `--run-commands` command is trusted configuration: if it deliberately rewrites the
run-dir SARIF copies during its own execution, the post-assessment check detects the change,
retries, and (if it persists) fails the run closed.

## Strict-mode behaviour at each entry point

`verification.strict` is evaluated in `assess_repo_with_options`; entrance points only differ in
whether they execute commands / import SARIF:

| Situation (`verification.strict: true`) | assess | gate | fix-prompt | MCP gate/passport | Studio state | rewrite |
|---|---|---|---|---|---|---|
| clean tree, required command configured, no `runCommands` | `UNKNOWN`, unknowns reason | exit 1 | exit 2, UNKNOWN-gap error, no prompt | `UNKNOWN`, `verification.evidenceComplete=false`, reason in `unknowns` | `UNKNOWN` | preflight not green; if no blockers → `exhausted`/`no_fix_prompt`; never `passed` |
| clean tree, no required command configured | `UNKNOWN` | exit 1 | exit 2, gap error | `UNKNOWN` + reasons | `UNKNOWN` | not green, as above |
| same + `runCommands`/`--run-commands` executed required pass | `PASS` | exit 0 | exit 2 only if there are no blockers (already green) | `PASS`, complete coverage | `PASS` | preflight `already_green` (or verifies pass) |
| blocking static/command/SARIF finding | `BLOCKED` | exit 1 | prompt if a blocker has a file; exit 2 if all blockers are fileless | `BLOCKED`; prompt tool error if no file scope | `BLOCKED` | preflight not green; agent attempts as usual |

`runCommands`/`sarifFiles` omitted means *no evidence was produced*, not that the tree is
green: that is the intended fail-closed behaviour when strict is enabled.

## Known limitations

- **Studio UI is unchanged.** The Studio front-end does not send the new state query or
  `sarifFiles` yet; only the HTTP API / Rust helpers expose them. UI defaults therefore stay
  static-only (and `UNKNOWN` on a strict config without executed required commands).
- **Command-only blockers cannot produce a scoped fix prompt.** `command.<id>` findings have no
  file; `generate_fix_prompt` exits 2 / returns an MCP tool error rather than inventing a scope.
  Include a static or SARIF finding with a file if you need a prompt that lists command
  blockers.
- **SARIF is external input.** AutoAtlas imports results as reported and does not verify their
  authenticity, completeness, freshness or that the tool actually ran. Passing a report means
  trusting its contents; the snapshot protects those bytes from being silently edited during a
  rewrite, not their truth.
- **Only command gates count as required verification evidence.** SARIF import is not
  `evidenceComplete`; five-state per-dimension semantics, coverage thresholds and mutation
  testing remain out of scope (see QUALITY_GATES.md).
- **Command gates have side effects by design.** `--run-commands` executes shell commands from
  `quality.yaml` in the assessment root (workspace for isolated rewrite verification, source
  root for preflight/in-place). They are trusted configuration, not sandboxed. Required command
  failures are never baseline-suppressed.
- **MCP `sarifFiles` only accepts strings that resolve to readable SARIF files**; relative
  entries are server-root-relative, not client-cwd-relative. Empty entries are ignored.
- **Rewrite `sarifInputs` is descriptive.** It records the preserved file name and source path
  in `run.json`; there is no signature/attestation beyond the in-run byte snapshot and the
  post-assessment integrity check. Old `run.json` documents without `sarifInputs` still load
  (field is `serde(default)` and omitted when empty).
- **The snapshot protects the current run, not future runs or the original on disk.** In
  isolated mode an agent that deliberately writes outside its workspace could corrupt the
  source-side SARIF file; verification in *that* run still uses the in-memory snapshot, but a
  later independent `atlas assess --sarif` would read the corrupted file. Treat external reports
  as untrusted inputs, regenerate them in a trusted step, and do not rely on the original file
  remaining pristine after a rewrite. In-place rollback restores files in the snapshot domain
  (including a source-side report) when the run fails.
- **`runCommands` / SARIF flags do not change `verification.strict`.** Strict is config-only;
  setting options on one call produces evidence for that call but does not persist policy.

## Tests

`tests/entry_consistency.rs` adds 10 hermetic tests (Node `-e` commands and local fake agent
scripts; no network or LLM):

| Test | Coverage |
|---|---|
| `fix_prompt_run_commands_adds_command_blockers_to_the_prompt` | static-only prompt vs `--run-commands` prompt/assessment blockers |
| `fix_prompt_sarif_adds_sarif_blockers` | `fix-prompt --sarif` imports external error into prompt + provenance |
| `fix_prompt_with_only_fileless_command_blocker_fails_closed_without_inventing_scope` | command-only blocker → exit 2, no prompt, assessment recorded |
| `fix_prompt_strict_unknown_without_evidence_explains_the_gap_instead_of_claiming_green` | strict UNKNOWN gap explanation, no prompt |
| `mcp_tools_schema_and_quality_options_reach_gate_passport_and_fix_prompt` | raw MCP stdio: `tools/list` schemas, default UNKNOWN gate, `runCommands`+`sarifFiles` gate/passport/fix-prompt, verification/unknowns, root-relative SARIF absolute resolution |
| `studio_state_value_with_options_supports_run_commands_and_sarif` | `state_value` default static vs helper options (SARIF only / commands+SARIF), relative path resolution |
| `studio_http_state_query_and_rewrite_api_forward_quality_options` | real Studio server: `/api/state?runCommands=1&sarif=...` repeated URL-decoded, `/api/rewrite` `sarifFiles` + `runCommands`, default request stays static/no-SARIF |
| `rewrite_cli_sarif_turns_clean_fixture_blocked_and_missing_sarif_exits_2` | clean fixture already-green without SARIF, exhausted/BLOCKED with SARIF, missing input exit 2 with no run dir/agent |
| `rewrite_cli_resolves_sarif_against_invocation_cwd_not_project_root` | CLI `--sarif` relative to invocation cwd, not repo root |
| `rewrite_agent_tampering_with_sarif_inputs_cannot_weaken_the_gate` | agent rewrites original + run-dir SARIF copies; verification stays BLOCKED, preserved copy re-materialized |

Run everything from the repo root:

```bash
cargo test
```
