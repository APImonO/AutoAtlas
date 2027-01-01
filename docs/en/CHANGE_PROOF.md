[中文](../CHANGE_PROOF.md) | **English**

# AutoAtlas Change Proof (`atlas proof`) — MVP

> Status: **MVP implemented** (`src/proof.rs`, `atlas proof` / `atlas proof verify`, `tests/proof.rs`, this document).
> The direction comes from the first step of «Proof-Carrying AI Changes» (the highest-priority direction) in `advice.md`: take the facts that one `atlas rewrite` has **already recorded**, assemble them into a standalone, reviewable, deterministic Change Proof file, then use `atlas proof verify` to check the file's own integrity.
> This document describes the `autoatlas.change_proof` schema v1 that **the current code actually outputs**; capabilities that are not implemented are explicitly marked "not done / follow-up".
>
> **Read this sentence first**: `verify` only proves that "this JSON file was not accidentally altered after it was generated" (self-integrity / tamper-evident).
> It is **not** a cryptographic signature, **not** proof of origin or identity, **not** re-verification, and it **does not prove** that the recorded facts are true.
> Generating a proof runs no agent, executes no command, does not re-analyze/re-assess source code, and modifies no artifacts.

Related: [`docs/EVIDENCE_CHAIN.md`](../EVIDENCE_CHAIN.md) (Chinese; evidence chain and `EvidenceSnapshot`),
[`docs/AUTO_REWRITE.md`](../AUTO_REWRITE.md) (Chinese; `run.json` and before/after snapshots), [`src/proof.rs`](../../src/proof.rs),
[`tests/proof.rs`](../../tests/proof.rs).

---

## 1. In one sentence

`atlas proof` is a **read-only projector**: it reads one rewrite run's `.autoatlas/runs/<id>/run.json`, the current
`.autoatlas/assessment.json` / `project.map.json` (projected through `evidence::build_evidence(root, Some(run))`),
and the adjacent prompt / applied records (hashing sha256/bytes only), and outputs a deterministic `autoatlas.change_proof` v1 JSON:

- `outcome.verified` is derived only from the **five gate fields already recorded** in run.json, by a fixed rule, and comes with deterministic `reason` and `basis`;
- `changes` holds the changes, scope, budget and attempts actually recorded by the run (including real before/after `EvidenceSnapshot` summaries; missing ones are written as `null`);
- `validation` holds the real `command_check` events (only those actually executed) and all `gaps` (evidence gaps + gaps found by proof itself);
- `proofHash = sha256(canonical-json(body without proofHash))`; `atlas proof verify` recomputes it and checks structure/internal consistency;
- nothing was run, and no unrecorded field was invented.

It is not: a new verifier, a new verdict source, a signing tool, a certificate authority, a patch/source store, or an independent source of truth.

---

## 2. Commands and exit codes

### 2.1 Generate: `atlas proof`

```text
atlas proof [PATH] [--run <ID>] [--json] [--out <FILE>]
```

| Argument | Meaning |
|---|---|
| `PATH` | Repository root; defaults to `.` (same as `audit` / `assess`) |
| `--run <ID>` | Select `.autoatlas/runs/<ID>/run.json`; when omitted, take the run with the **newest `startedAt`** (see §6.4). `<ID>` must be a single directory name under `runs/` (no `/`, `\`, `:`, `..`, or control characters) |
| `--json` | Print the full `ChangeProof` as pretty JSON to stdout (a single valid JSON document + trailing newline) |
| `--out <FILE>` | Write the same pretty JSON to a file (**parent directories are created automatically**; ends with a newline; atomic write: temp file in the same directory + rename). Relative paths resolve against the cwd at invocation. **This is the only write operation of this command** |

Output combinations (same as `atlas evidence`):

| Invocation | stdout | `--out` file |
|---|---|---|
| `atlas proof PATH` | human-readable summary | none |
| `atlas proof PATH --json` | pretty JSON | none |
| `atlas proof PATH --out f` | human-readable summary | `f` = pretty JSON |
| `atlas proof PATH --json --out f` | pretty JSON | `f`, **byte-for-byte identical** to stdout |

Exit codes:

| Code | Condition |
|---|---|
| `0` | A proof was produced successfully. **Whether `outcome.verified` is true or false**, the exit code is 0 (it is a reporter, not a gate; `verified=false` is not an error) |
| `2` | Input / IO / argument error: `.autoatlas/assessment.json` or `project.map.json` missing/invalid (prompts to run `atlas audit .` / `atlas assess .` first); the `run.json` named by `--run` is missing/invalid/a field has the wrong type; the `--run` id is invalid; there is no readable run; `--out` write fails; serialization fails (cannot happen in practice) |

On failure stdout emits no half-written JSON; `--out` is written only after the proof is fully built and serialized (atomic write); on failure it **does not** create or write a partial target file.
Generating a proof reads only `.autoatlas/` and related prompt files: it **does not write** `assessment.json` / `project.map.json` / `run.json`, and does not auto-write
`.autoatlas/evidence.json`; it does not auto-audit, does not execute the commands in `quality.yaml`, and does not start an agent.

### 2.2 Verify: `atlas proof verify`

```text
atlas proof verify <FILE> [--json]
```

- Read the file → parse JSON (tolerates a UTF-8 BOM) → recompute `proofHash` → check schema / required fields / internal consistency → print the conclusion.
- **Read-only**: it touches nothing but that file; it does not look at the repository, does not re-run anything, and does not read artifacts.

| Code | Condition |
|---|---|
| `0` | The proof is valid: structure passes, internally consistent, `proofHash` matches the sha256 of the canonical body |
| `1` | The file is **readable** but its content is not a valid proof: tampering (hash mismatch), invalid JSON, not a JSON object, wrong `kind`/`schemaVersion`, missing fields/wrong types, `proofHash` not 64 lowercase hex digits, internal consistency failure (e.g. someone changed `verified` and recomputed the hash) |
| `2` | The file is **unreadable** (does not exist / permissions / IO error), or a CLI usage error (missing `FILE`, unknown argument) |

> In short: **valid 0 / tampered or invalid 1 / unreadable or usage error 2**. When unreadable, the error goes to stderr (`error: ...`) and stdout gets no report.

With `--json`, stdout is a report object; otherwise it is human-readable `Proof OK - <file>` / `Proof INVALID - <file>` plus a list of errors:

```json
{
  "valid": true,
  "errors": [],
  "proofHash": "<stored>",
  "computedProofHash": "<recomputed over canonical body>",
  "hashMatches": true,
  "note": "self-integrity only: verify checks the proof structure, internal consistency, and sha256 over the canonical proof body (proofHash removed). It is NOT a signature, not proof of origin, and not a re-verification of the recorded facts."
}
```

- `valid` is `errors.is_empty()`; when tampered, `hashMatches=false` and `errors` contains `proofHash mismatch: stored …, recomputed …`.
- Failure to read the file → exit 2, no JSON report (error on stderr).
- **Reformatting (whitespace/key order changes) does not affect validity**: the hash covers the canonical body, not the raw file bytes; changing any **value** breaks the hash.

### 2.3 Example

```console
$ atlas rewrite . --agent-cmd "<fake agent>" --id proof-pass --max-attempts 1 --json   # real run; writes run.json (with before/after snapshots)
$ atlas assess .                                                                        # writes assessment.json / project.map.json (the read-only projection needs them)
$ atlas proof . --run proof-pass --out change-proof.json
AutoAtlas Change Proof - my-repo
  run: proof-pass (.autoatlas/runs/proof-pass)
  status: passed | mode: isolated
  proofHash: d9b308cb…5396be
  ...
  verified: true (recorded_pass)
  reason: recorded pass: run.status=passed; finalVerdict=PASS; policyViolations=0; outOfScopeFiles=0; budget.exceeded=false
  ...
$ atlas proof verify change-proof.json
Proof OK - change-proof.json
  proofHash: d9b308cb…5396be
  self-integrity only: verify checks …
$ echo $?
0
```

> The summary above comes from a real local fixture (a two-file JS import cycle fixed by a fake agent; `atlas rewrite` really ran); hash values are illustrative and differ across repositories/times.

---

## 3. `proofHash` specification

The `hashAlgorithm` field is fixed to:

```text
sha256(canonical-json(body without proofHash))
```

### 3.1 Canonical JSON

The rules of `canonical_json(value)` (a public function in `src/proof.rs`; an independent implementation can recompute it):

1. **object**: keys sorted by Unicode code point (Rust `&str` lexicographic order, equivalent to UTF-8 byte order), compact separators, **no whitespace**, e.g. `{"a":1,"b":[true,null]}`;
2. **array**: keep recorded order, no sorting;
3. **string**: `serde_json` JSON string escaping (quotes, backslashes, control characters);
4. **number**: the decimal text of `serde_json::Number` (in a proof every number is an integer, except `budget.maxTotalSeconds` which is an f64 shortest round-trip form such as `1800.0`);
5. `true` / `false` / `null` literals.

`proofHash` is a 64-character **lowercase** hexadecimal sha256.

### 3.2 Computation

```text
body = the top-level proof object with the "proofHash" key removed (all other fields kept: schemaVersion/kind/hashAlgorithm/subject/outcome/changes/validation/evidenceRefs/artifacts/limitations)
proofHash = hex( sha256( canonical_json(body).as_bytes() ) )
```

- The computation input is the **parsed JSON Value** (after `serde_json::to_value`), not pretty text, not the file bytes, not indented output.
- There is no `now()` / random number / HashMap ordering anywhere in the formula: the same artifacts generate **byte-identical** output twice (verified by test 2).
- `atlas proof verify` recomputes over the **raw Value read in** (it does not deserialize-then-reserialize, so normalization cannot hide changed values), while also doing a strongly typed schema deserialization for structural validation.

### 3.3 What `verify` actually checks

1. The top level is a JSON object; `proofHash` exists and is 64 lowercase hex digits; the recomputed value == the stored value (otherwise `proofHash mismatch`);
2. Required fields of the strongly typed schema exist with the right types (a missing section reports `schema: missing field …`);
3. `kind == "autoatlas.change_proof"`, `schemaVersion == "1"`, `hashAlgorithm` is the fixed string above;
4. Internal consistency (semantic checks on top of the hash match, to catch crude edits where the hash was recomputed too):
   - `outcome.status == subject.status`; `subject.attemptCount == changes.attempts.len()`;
   - `outcome.basis` must be the five gate checks in fixed order, with `ok` re-derived from `recorded`; `outcome.verified` / `verifiedKind` / `reason` must agree with the result re-derived from `recorded`;
   - the basis `policyViolations`/`outOfScopeFiles` counts match the array lengths in `changes`; the basis `budget.exceeded` matches `changes.budget.exceeded`;
   - `outcome.verdict` / `verdictSource` agree with `finalVerdict` / the last `after` snapshot's verdict;
   - `beforeAfterAvailable` / `snapshotsRecorded` / `legacySnapshot` match the `beforeAfterAvailable` count over attempts; each attempt's `snapshotStatus` agrees with its `before`/`after`;
   - `validation.checksExecuted` / `checksPassed/Failed/TimedOut/UnknownStatus` match the actual counts over `commands`; `evidenceGapsCount + proofGapsCount == gaps.len()`; `verificationComplete` matches the last attempt's `after.verificationComplete`;
   - `evidenceRefs.evidenceHash` is sha256 hex; `evidenceIds` is non-empty; paths referenced by prompt/approval are safe relative paths and hashes are 64 hex digits; `approval.activePromptHashMatches` agrees with the two recorded hashes (if present);
   - `artifacts[]` is non-empty; every `path` is a safe repo-relative POSIX path, `sha256` is 64 hex digits, `role` is non-empty; `limitations` is a non-empty array and every item is non-empty.

### 3.4 What `verify` does **not** check

- It does not verify that any hash still matches files on disk or the repository (`verify` only has the proof file; it does not access the repository);
- it does not re-run the agent / commands / assessment; it does not prove the facts behind `verified` are true; it does not verify the origin or signature of prompt/approval;
- it cannot stop someone who **rewrites the body and recomputes `proofHash`**: there is no key/signature, so anyone can recompute it (so `verify` is only tamper-evident, not tamper-proof).
  The internal consistency checks only catch crude edits where a value was changed without updating related fields; they cannot stop someone who deliberately constructs consistent fake data.

---

## 4. Recording rules for `outcome.verified`

`verified` is a **deterministic restatement of the results already recorded in run.json**; all inputs are in `outcome.basis` (fixed five entries, fixed order):

| `id` | `recorded` source | `ok == true` iff |
|---|---|---|
| `runStatusPassed` | `run.status` | `recorded == "passed"` |
| `finalVerdictPassOrAdvisory` | `run.finalVerdict` | `recorded` is `"PASS"` or `"PASS_WITH_ADVISORY"` (**only** finalVerdict; attempt verdict / after verdict are not consulted) |
| `noPolicyViolations` | `run.policyViolations.len()` | `recorded == 0` |
| `noOutOfScopeFiles` | `run.outOfScopeFiles.len()` | `recorded == 0` |
| `budgetNotExceeded` | `run.budget.exceeded` | `recorded == false` |

- `verified = true` **iff all five `ok` are true**; `verifiedKind = "recorded_pass"`; otherwise `false` + `verifiedKind = "not_verified"`.
- **Missing fields never pass**: when `recorded` is `null` that entry's `ok=false`, and `reason` says `… is not recorded` (e.g. `run.status is not recorded`,
  `finalVerdict is not recorded`, `policyViolations is not recorded`, `budget.exceeded is not recorded`). Missing fields are never defaulted to `0`/`false`.
- `reason` is generated deterministically from `recorded`; `verify` recomputes it with the same rule and compares:
  - all pass: `recorded pass: run.status=passed; finalVerdict=PASS; policyViolations=0; outOfScopeFiles=0; budget.exceeded=false`
  - failure: `not verified: ` + an explanation for every failed item (`run.status is "exhausted" (not "passed")`, `finalVerdict is "BLOCKED" (not PASS or PASS_WITH_ADVISORY)`,
    `outOfScopeFiles recorded 1 file(s)`, `policyViolations recorded 1 file(s)`, `budget.exceeded is true`, etc.).
- **`verified=true` does not mean the evidence is complete, nor that the code is correct/safe**: it means "the recorded results satisfy the recorded-pass rule".
  For example, an old run without before/after snapshots can still have `verified=true` as long as the five recorded fields satisfy the rule, while
  `changes.beforeAfterAvailable=false`, `changes.legacySnapshot=true`, gaps include `before_after_missing`, and
  `validation.verificationComplete=null` — evidence gaps are expressed by those fields, not by treating `verified` as a quality score.
  Conversely, a proof with `verified=false` (e.g. an exhausted/BLOCKED run) can be fully self-consistent and pass `verify`.
- `outcome.verdict` is a display verdict: `finalVerdict` as-is; only when it is missing does it fall back to the last attempt's `after.verdict`, marking
  `verdictSource` as `"finalVerdict"` / `"lastAttemptAfter"` / `"notRecorded"`. The fallback value does **not** participate in the `verified` rule.
- `outcome.blocking` / `advisory`: `run.finalBlocking` / `run.finalAdvisory`; when missing, fall back to the last `after` snapshot's `blocking`/`advisory`; if neither exists, `null`.
- Example (a real exhausted run): `status=exhausted`, `finalVerdict=BLOCKED` → `verified=false`,
  `reason="not verified: run.status is \"exhausted\" (not \"passed\"); finalVerdict is \"BLOCKED\" (not PASS or PASS_WITH_ADVISORY)"`.

---

## 5. Schema: `autoatlas.change_proof` v1

`serde` outputs camelCase; `null` means "not recorded / not applicable" and **never** means "passed by default". Field order is the JSON output order
(the hash itself is computed over canonical JSON, so key ordering here is irrelevant).

Top level:

| Field | Meaning |
|---|---|
| `schemaVersion` | fixed `"1"` |
| `kind` | fixed `"autoatlas.change_proof"` |
| `hashAlgorithm` | fixed `"sha256(canonical-json(body without proofHash))"` |
| `proofHash` | see §3 |
| `subject` | identity and basic record of this run (§5.1) |
| `outcome` | verdict / blocking / advisory / `verified` and `basis` (§5.2) |
| `changes` | changes, scope, budget, attempts and snapshots (§5.3) |
| `validation` | real command records + gaps + verificationComplete (§5.4) |
| `evidenceRefs` | hash of the evidence bundle / referenced event ids / prompt / approval (§5.5) |
| `artifacts` | input files read while generating the proof: `{path, sha256, bytes, role}` (§5.6) |
| `limitations` | the fixed 10 limitation statements (machine-readable version of §7) |

> There is no `generatedAt` / timestamp: the proof is a deterministic projection; the same artifacts must be byte-for-byte replayable; time information comes only from run.json's `startedAt` / `finishedAt`.

### 5.1 `subject`

| Field | Source (run.json or evidence) |
|---|---|
| `repoName` | `evidence.repo.name` (= assessment.repoName) |
| `commit` | `evidence.repo.commit` (recorded by assessment) or `null` |
| `runId` | run.json `runId`; if missing/empty, the directory name |
| `runDir` | `.autoatlas/runs/<selected>` (relative path) |
| `status` | `run.status` (`passed` / `exhausted` / `already_green` / `error` / `violation` / `budget_exceeded`) or `null` |
| `mode` | `run.mode` (`isolated` / `in-place`) or `null` |
| `task` | `run.task` or `null` (determines where the active prompt / applied record are looked up) |
| `startedAt` / `finishedAt` | as recorded in run.json, or `null` |
| `runDurationMs` | `run.runDurationMs` or `null` |
| `attemptCount` | `changes.attempts.len()` |
| `maxAttempts` / `allowOutOfScope` / `runCommands` / `baselineUsed` / `restored` | the corresponding run field or `null` |
| `stopReason` | `run.stopReason` or `null` (vocabulary in `docs/AUTO_REWRITE.md`) |
| `runSchemaVersion` | run.json's `schemaVersion` or `null` |

Fields such as `projectRoot` / `workspaceDir` / `agentCmd`, which may contain absolute machine paths or command lines, are not copied.

### 5.2 `outcome`

| Field | Meaning |
|---|---|
| `status` | same as `subject.status` |
| `finalVerdict` | `run.finalVerdict` as-is or `null` (the only verdict input to the `verified` rule) |
| `verdict` | display verdict: `finalVerdict`, or the last after snapshot's verdict if missing, or `null` |
| `verdictSource` | `"finalVerdict"` / `"lastAttemptAfter"` / `"notRecorded"` |
| `blocking` / `advisory` | `run.finalBlocking`/`finalAdvisory`; fall back to the last after snapshot, else `null` |
| `verified` | bool; rule in §4 |
| `verifiedKind` | `"recorded_pass"` or `"not_verified"` |
| `reason` | deterministic explanation generated from basis (see §4) |
| `basis` | five `{id, ok, recorded}` entries, see the §4 table |

### 5.3 `changes`

| Field | Meaning |
|---|---|
| `changedFiles` | `run.fileChanges` as-is: array of `{path, status}`; `[]` if not recorded (**not** a status guessed from the `changedFiles` paths) |
| `changedPaths` | `run.changedFiles` as-is: list of paths; `[]` if not recorded |
| `scope` | `run.scope` or `[]` |
| `outOfScopeFiles` | `run.outOfScopeFiles` or `[]` |
| `policyViolations` | `run.policyViolations` or `[]` |
| `revertedFiles` | `run.revertedFiles` or `[]` (changes rolled back for in-place) |
| `budget` | `{maxTotalSeconds, maxChangedFiles, elapsedMs, exceeded, exceededBy, observedChangedFiles}` as-is; `null` if not recorded |
| `attempts` | see below for each entry |
| `beforeAfterAvailable` | true when at least one attempt has a **complete, usable** before+after snapshot pair |
| `legacySnapshot` | true when there are attempts but no complete pair at all (old run / snapshot-less fallback); false when there are no attempts |
| `snapshotsRecorded` | number of attempts with a complete pair |

`attempts[i]`:

| Field | Meaning |
|---|---|
| `attempt` | recorded sequence number (`attempts[].attempt`; falls back to the 1-based position if missing) |
| `verdict` / `blocking` / `advisory` | values recorded by the attempt itself or `null` (note: in evidence attempt events `blocking`/`advisory` are **counts**) |
| `agentExitCode` / `durationMs` / `timedOut` | recorded attempt value or `null` |
| `promptFile` | the attempt prompt filename recorded by the run (only if it is a safe relative path) or `null` |
| `before` / `after` | the recorded `EvidenceSnapshot` object as-is; not recorded / not an object → `null`. **Contains only the snapshot summary itself** (verdict/counts/finding summary/changedFiles/verificationComplete); no message, patch, source, or logs |
| `beforeAfterAvailable` | true when both `before` and `after` are complete usable snapshots |
| `snapshotStatus` | `"recorded"` (paired and usable) / `"missing"` (neither present) / `"incomplete"` (recorded but incomplete, unpaired, or `verificationComplete=false`) |

A snapshot is "usable" when: it is an object; `verdict` is a string; `blocking`/`advisory` are non-negative integers; `findings` and `changedFiles` are arrays;
`verificationComplete` is absent or true (false counts as incomplete). When this is not met, the raw object is still shown (as long as it is an object), but it does not count as available and is not used for `verificationComplete`.

### 5.4 `validation`

| Field | Meaning |
|---|---|
| `commands` | array from evidence `command_check` events (= the current `.autoatlas/assessment.json`'s `executedChecks`): `{evidenceId, id, command, status, exitCode, durationMs, required}`; **only checks that actually ran have events** |
| `checksExecuted` | `commands.len()` |
| `checksPassed` / `checksFailed` / `checksTimedOut` / `checksUnknownStatus` | counted by `status == "pass"/"fail"/"timeout"`; other statuses count as unknown (never as pass) |
| `gaps` | evidence `gaps` (`id`/`kind`/`message`/optional `nodeId` as-is) + gaps discovered by proof itself (see §6.2), sorted by `id` |
| `verificationComplete` | the **last attempt**'s `after.verificationComplete` (bool) or `null`; `null` means not recorded / no after snapshot |
| `verificationCompleteSource` | `"lastAttemptAfter.verificationComplete"` or `"notRecorded"` |
| `evidenceGapsCount` / `proofGapsCount` | the number of gaps from each source (`gaps.len() ==` their sum) |
| `commandsSource` | fixed explanatory string: `.autoatlas/assessment.json executedChecks -> evidence command_check events` |

**Important**: `validation.commands` is the projection of the **current assessment artifacts'** `executedChecks` at proof-generation time (same as `atlas evidence`),
**not** a per-attempt runtime command log; configured commands that never ran do not appear (`checksExecuted=0`), and missing coverage shows up as a
`verification_incomplete` gap rather than a pass. `verificationComplete=true` merely copies the flag recorded in the after snapshot;
it does not mean "the commands/tests really executed" (the proof expresses these two things with separate fields; do not read them as one).

### 5.5 `evidenceRefs`

| Field | Meaning |
|---|---|
| `evidenceKind` / `evidenceSchemaVersion` | the evidence bundle's `kind` / `schemaVersion` |
| `evidenceHash` | `sha256(canonical_json(EvidenceBundle as JSON))`, where EvidenceBundle = the result of `evidence::build_evidence(root, Some(run))` (including review annotations, unknowns, gaps) |
| `evidenceIds` | event ids the proof depends on (sorted, deduplicated): `gate_verdict`, all `command_check`, all `attempt` events. (Finding / SARIF events of the current assessment are **not** in the proof's reference scope — they are not part of this run's change proof) |
| `prompt.task` | `run.task` or `null` |
| `prompt.activePrompt` | if `.autoatlas/prompts/<task>.md` exists: `{path, sha256, bytes}`; otherwise `null` |
| `prompt.attemptPrompts[]` | each attempt's prompt file (if present): `{attempt, path, sha256, bytes}`, with `path` like `.autoatlas/runs/<id>/attempt-01.prompt.md` |
| `approval` | if `.autoatlas/auto/prompts/<task>.applied.json` exists and parses: `{path, activePromptHash, appliedAt, appliedBy, evidenceHash, activePromptSha256, activePromptHashMatches, note}`; otherwise `null` |

- `prompt` / `approval` record only **sha256, bytes, recorded metadata**; they do not copy prompt bodies, drafts, or logs.
- `approval.activePromptHash` is the `hash` field in the applied record (a **recorded value**); `activePromptSha256` is the sha256 computed at proof-generation time over
  `.autoatlas/prompts/<task>.md`; `activePromptHashMatches` compares the two (case-insensitive equality) or is `null` (one is missing, so not comparable).
  When they disagree, an `approval_prompt_hash_mismatch` gap is added. `note` is fixed to say "recorded metadata, not a signature/identity proof".
- `.applied.json` does not exist → `approval=null`, no gap; exists but unreadable / not JSON → `approval_record_unreadable` gap.

### 5.6 `artifacts`

An array sorted by `path`; each item is `{path, sha256, bytes, role}`. `path` is always repo-relative POSIX (no absolute paths, no `..`):

| `role` | File (if present/readable) |
|---|---|
| `runRecord` | `.autoatlas/runs/<id>/run.json` |
| `assessment` | `.autoatlas/assessment.json` |
| `projectMap` | `.autoatlas/project.map.json` |
| `reviews` | `.autoatlas/reviews.json` (recorded only if present; also participates in evidenceHash) |
| `activePrompt` | `.autoatlas/prompts/<task>.md` (recorded only if present) |
| `attemptPrompt` | `.autoatlas/runs/<id>/<attempts[].promptFile>` (recorded only if present) |
| `appliedPromptRecord` | `.autoatlas/auto/prompts/<task>.applied.json` (recorded only if present and readable) |

`sha256` / `bytes` are **the bytes read at proof-generation time**; they do not prove those bytes were the same when the run happened (see §7).

### 5.7 Real example (excerpt)

Below is an excerpt from a real local fixture (two-file JS import cycle → fixed by a fake agent → `atlas rewrite` passed → `atlas assess .` → `atlas proof`).
For readability a few fields are omitted and long hashes/messages are abbreviated with `…` (this is not verbatim; the actual JSON output is authoritative) — shape reference only:

```json
{
  "schemaVersion": "1",
  "kind": "autoatlas.change_proof",
  "hashAlgorithm": "sha256(canonical-json(body without proofHash))",
  "proofHash": "d9b308cb43833942c22860820db4e968beb0d7cbfcf5b4864a13c900549396be",
  "subject": {
    "repoName": "repo", "commit": null, "runId": "proof-smoke", "runDir": ".autoatlas/runs/proof-smoke",
    "status": "passed", "mode": "isolated", "task": null,
    "startedAt": "2027-01-01T02:21:23Z", "finishedAt": "2027-01-01T02:21:23Z",
    "attemptCount": 1, "maxAttempts": 1, "runCommands": false, "stopReason": "passed", "runSchemaVersion": "1"
  },
  "outcome": {
    "status": "passed", "finalVerdict": "PASS", "verdict": "PASS", "verdictSource": "finalVerdict",
    "blocking": 0, "advisory": 0, "verified": true, "verifiedKind": "recorded_pass",
    "reason": "recorded pass: run.status=passed; finalVerdict=PASS; policyViolations=0; outOfScopeFiles=0; budget.exceeded=false",
    "basis": [
      {"id": "runStatusPassed", "ok": true, "recorded": "passed"},
      {"id": "finalVerdictPassOrAdvisory", "ok": true, "recorded": "PASS"},
      {"id": "noPolicyViolations", "ok": true, "recorded": 0},
      {"id": "noOutOfScopeFiles", "ok": true, "recorded": 0},
      {"id": "budgetNotExceeded", "ok": true, "recorded": false}
    ]
  },
  "changes": {
    "changedFiles": [{"path": "src/b.js", "status": "modified"}],
    "changedPaths": ["src/b.js"],
    "scope": ["src/a.js", "src/b.js"],
    "outOfScopeFiles": [], "policyViolations": [], "revertedFiles": [],
    "budget": {"maxTotalSeconds": 1800.0, "maxChangedFiles": 50, "elapsedMs": 188, "exceeded": false, "exceededBy": [], "observedChangedFiles": 1},
    "attempts": [{
      "attempt": 1, "verdict": "PASS", "blocking": 0, "advisory": 0, "promptFile": "attempt-01.prompt.md",
      "before": {"verdict": "BLOCKED", "blocking": 1, "advisory": 0, "findings": [{"fingerprint": "cycle:src/a.js|src/b.js", "ruleId": "cycles", "severity": "high", "blocking": true, "file": "src/a.js"}], "changedFiles": [], "verificationComplete": true},
      "after": {"verdict": "PASS", "blocking": 0, "advisory": 0, "findings": [], "changedFiles": ["src/b.js"], "verificationComplete": true},
      "beforeAfterAvailable": true, "snapshotStatus": "recorded"
    }],
    "beforeAfterAvailable": true, "legacySnapshot": false, "snapshotsRecorded": 1
  },
  "validation": {
    "commands": [], "checksExecuted": 0, "checksPassed": 0, "checksFailed": 0, "checksTimedOut": 0, "checksUnknownStatus": 0,
    "gaps": [{"id": "gap:verification-incomplete", "kind": "verification_incomplete", "message": "Verification evidence is incomplete (strict=false): …"}],
    "verificationComplete": true, "verificationCompleteSource": "lastAttemptAfter.verificationComplete",
    "evidenceGapsCount": 1, "proofGapsCount": 0,
    "commandsSource": ".autoatlas/assessment.json executedChecks -> evidence command_check events"
  },
  "evidenceRefs": {
    "evidenceKind": "autoatlas.evidence", "evidenceSchemaVersion": "1",
    "evidenceHash": "c4c7b4d13b7197fc7433dcb1765a43fcff70c074c7473a01b5c766ec8e8e7de2",
    "evidenceIds": ["attempt:proof-smoke:1:record", "gate:verdict"],
    "prompt": {"task": null, "activePrompt": null, "attemptPrompts": [{"attempt": 1, "path": ".autoatlas/runs/proof-smoke/attempt-01.prompt.md", "sha256": "afa5c939…", "bytes": 3017}]},
    "approval": null
  },
  "artifacts": [
    {"path": ".autoatlas/assessment.json", "sha256": "34722e46…", "bytes": 4403, "role": "assessment"},
    {"path": ".autoatlas/project.map.json", "sha256": "a38c967a…", "bytes": 2421, "role": "projectMap"},
    {"path": ".autoatlas/runs/proof-smoke/attempt-01.prompt.md", "sha256": "afa5c939…", "bytes": 3017, "role": "attemptPrompt"},
    {"path": ".autoatlas/runs/proof-smoke/run.json", "sha256": "bd228be1…", "bytes": 2432, "role": "runRecord"}
  ],
  "limitations": ["…10 fixed statements; full text in LIMITATIONS in src/proof.rs / the actual JSON…"]
}
```

(The excerpt above omits some fields and long values for readability; the actual JSON is authoritative.)

---

## 6. Old runs, missing fields, and gaps

### 6.1 Tolerance and falsity boundaries

- Reading `run.json` uses a lenient local view (`RunView` / `AttemptView` / `BudgetView`; all fields optional, `#[serde(default)]`):
  **old runs missing any field can still be projected**; the corresponding output is `null`/`[]`, with no defaults filled in and no inference.
- **However**: if `run.json` is not valid JSON, its top level is not an object, or a field clearly has the wrong type (e.g. `attempts` is not an array, `status` is not a string) →
  `atlas proof` fails with **exit 2** (with a `parse run record …` error) and emits no half-proof.
- Missing/invalid/nonexistent `--run` → exit 2; missing `assessment.json` / `project.map.json` → exit 2 with a hint to run `atlas audit .` / `atlas assess .` first.
- An old run with no `before`/`after`: each attempt's `before`/`after` is `null`, `beforeAfterAvailable=false`, `snapshotStatus="missing"`;
  one `before_after_missing` gap is added per such attempt; snapshots are never back-filled or inferred from attempt verdicts, and no comparison/diff is generated.
- Snapshot present but incomplete (missing fields, `verificationComplete=false`, only before or only after): `snapshotStatus="incomplete"` + `before_after_incomplete` gap;
  the raw object is shown as far as possible, but `beforeAfterAvailable=false` and it does not participate in `verificationComplete`.
- `attempts[].verdict` is only the attempt's recorded value, usable for display; it does **not** participate in `verified` (only `run.finalVerdict` does).

### 6.2 gaps

`validation.gaps` = evidence gaps as-is + gaps added by proof itself (sorted by id):

**From evidence (passed through as-is)**: such as `verification_incomplete` (current assessment command coverage is incomplete / `evidenceComplete=false`),
`unassigned_finding`, `attempt_verdict_missing`, `attempt_verdict_unrecognized`, `reviews_unreadable`, etc. (see `docs/EVIDENCE_CHAIN.md` for details).
Note: when `strict=false` and no required command is configured, assessment's `evidenceComplete` is also false → a `verification_incomplete` gap usually appears;
it does **not** affect `outcome.verified` (`verified` only looks at the 5 recorded fields), but it appears in `gaps` / `evidenceGapsCount`.

**Produced by proof itself (counted by `proofGapsCount`)**:

| `kind` | Trigger |
|---|---|
| `before_after_missing` | An attempt has no before/after snapshots at all (old run) |
| `before_after_incomplete` | An attempt's before/after is unpaired, incomplete, or `verificationComplete=false` |
| `prompt_file_missing` | An attempt records `promptFile`, but `.autoatlas/runs/<id>/<promptFile>` does not exist / is unreadable (its hash is not recorded) |
| `prompt_file_unsafe` | `promptFile` is not a safe relative path (not read; not written into the proof's `promptFile` field) |
| `active_prompt_missing` | The run records `task`, but `.autoatlas/prompts/<task>.md` does not exist / is unreadable |
| `approval_record_unreadable` | The applied record file exists but is unreadable or not valid JSON |
| `approval_prompt_hash_mismatch` | The applied record's `hash` differs from the sha256 of the current active prompt |
| `unsafe_task_id` | The run's `task` is not a safe single path segment (skip the active prompt / applied lookup) |

### 6.3 Unknowns / no inference

- Missing fields → `null` (not false, not 0, not an empty string). In the `outcome.verified` basis, entries with `recorded: null` have `ok=false`.
- `verificationComplete` with no after snapshot → `null` + source `notRecorded`; absence of a snapshot is not treated as completion.
- `validation.commands=[]` means "the current assessment has no record of executed commands"; it does **not** mean no commands are configured, nor that they passed.
- `changes.changedFiles=[]` may mean no files changed, or that an old run did not record `fileChanges` (check `changedPaths` / `attempts[].after.changedFiles` / the original run). Only when those are also unrecorded is it truly `[]`.

### 6.4 How `--run` picks a run when omitted

- Enumerate the direct subdirectories under `.autoatlas/runs/` (skip non-directories, unsafe names, directories without `run.json`, invalid JSON, or non-object records);
- Read each `run.json`'s `startedAt` string (missing → treated as `""`); sort ascending by `(startedAt, runId)` and take the **last**.
  I.e. the newest `startedAt` wins; on ties (or when both are missing), the lexicographically greatest run directory name wins. **No `now()`, no randomness, no file mtime** — so the result is deterministic and replayable.
- No readable run at all → exit 2, hinting to run `atlas rewrite .` first or pass `--run <ID>`.

---

## 7. Authenticity boundaries and security limitations (MVP)

1. **Does not execute, does not re-verify**: neither generating nor verifying a proof runs an agent, executes commands from `quality.yaml`, re-runs analyze/assess on source, or recomputes the verdict; `verified` is merely a restatement of recorded results.
2. **Not a signature**: `proofHash` is a keyless self-check sum; there is no private-key signature, public-key identity, certificate, timestamp, transparency log, or blockchain anchor. Whoever can edit the file can recompute the hash; `verify` can only detect accidental modifications / unsynchronized crude edits.
3. **Does not prove origin**: the proof file itself does not prove who generated it or with which tool version, nor that the recorded facts are true.
4. **Snapshots are summaries**: `before`/`after` are bounded `EvidenceSnapshot` summaries (verdict/counts/finding summary/changedFiles/verificationComplete); there is **no** patch, source-file content, full diff, prompt body, or agent log. Do not treat this as complete evidence for code review.
5. **Current file state ≠ state at run time**: `artifacts[].sha256` are the bytes at the moment the proof was generated; `assessment.json` / `project.map.json` may have been regenerated/overwritten after the run. The proof does not guarantee the bytes were the same at run time, nor that the workspace has not changed since. `verify` does not re-hash the repository.
6. **Commands come from the current assessment**: `validation.commands` is a projection of the current `.autoatlas/assessment.json`'s `executedChecks`, not a per-attempt runtime command log; an old run or a later re-run of assess may make this list differ from what was executed during the run (what the proof faithfully reflects is "what was recorded in evidence at generation time"). `verificationComplete` just copies the last after snapshot's boolean.
7. **evidenceHash is the hash of the bundle at generation time**: `reviews.json` and others also affect it; it does not authenticate anything by itself.
8. **Approval is metadata**: the hash/appliedAt/appliedBy in the applied record are **recorded values** (`activePromptHashMatches` only compares the current file hash); they are not authenticated approvals or signatures.
9. **`verified=true` is not a correctness/safety guarantee**: the five recorded fields are only the runner's existing gate results; static rules have limited scope, whether commands are meaningful depends on configuration, and `verified` does not mean the code is correct, well-tested, or mergeable.
10. **Read-only and write scope**: generation reads artifacts and optionally atomically writes `--out`; `verify` reads only the target file. It does not modify `.autoatlas/**`, does not auto-audit, and does not write `.autoatlas/evidence.json`.
11. **Path safety**: the proof never writes absolute paths; `--run` / `task` are validated as single path segments; promptFile / artifacts accept only safe repo-relative paths (no `..`, absolute paths, or drive letters). `--out` is a path explicitly given by the user (resolved against the invocation cwd), with the same write permissions as ordinary file writes.

The same set of limits is machine-readable in `proof.limitations` (10 fixed English strings, covered by the hash).

---

## 8. Tests

`tests/proof.rs` adds **13** integration tests (all really run the `atlas` binary + temp fixtures + a fake Node agent; no network):

| # | Test | Coverage |
|---|---|---|
| 1 | `real_passed_run_produces_structured_proof` | real rewrite→assess→proof: schema, subject, basis, verified, real changedFiles, real before/after snapshots, commands=[], gap, evidenceIds, prompt/artifact hash, no source/log/prompt leak, no absolute paths |
| 2 | `proof_is_deterministic_read_only_and_out_matches_stdout` | same artifacts produce byte-identical output twice; `.autoatlas/**` unchanged before/after generation; `--out` creates parent dirs and is byte-identical to stdout; `--out` without `--json` writes the same JSON |
| 3 | `proof_without_run_selects_newest_started_at_and_errors_when_no_run` | without `--run`, selects newest by `startedAt` (id ordering does not interfere); explicit `--run` works; no run → exit 2, no stdout, no `--out` written |
| 4 | `legacy_run_without_snapshots_is_projected_without_fabrication` | old run with before/after deleted: exit 0, `null`, flags, `before_after_missing` gap, `verificationComplete=null`, nothing fabricated; proves `verified` and evidence completeness are two different things |
| 5 | `minimal_legacy_run_without_gating_fields_is_not_verified` | minimal hand-written run (only attempts): verified=false, reason lists each "not recorded", basis recorded=null, gaps (snapshots + prompt missing) |
| 6 | `missing_or_malformed_run_and_missing_assessment_exit_2` | missing run / invalid run id / bad JSON / wrong field type / non-object → exit 2; `--out` not written; missing assessment → exit 2 and hints `atlas audit`, does not write artifacts automatically |
| 7 | `verify_accepts_valid_proof_and_rejects_value_tampering` | valid exit 0 + JSON report; changing `outcome.verdict` / `changes.changedFiles` / `proofHash` → exit 1 + hash mismatch; human-readable OK/INVALID; verify is read-only |
| 8 | `verify_recomputes_hash_independently_and_checks_internal_consistency` | test-side independent canonical recomputation == proofHash; reformatting still valid; changing `verified` and recomputing the hash → exit 1 (internal inconsistency); changing basis / deleting limitations / bad artifact sha and recomputing → exit 1 |
| 9 | `verify_exit_codes_for_unreadable_and_invalid_inputs` | missing file exit 2; bad JSON / non-object / wrong kind / empty object / bad hash format exit 1; missing `FILE` / unknown argument → usage exit 2 |
| 10 | `failed_run_produces_proof_with_verified_false_and_reason` | real exhausted run: proof still exit 0, `verified=false`, reason, basis item by item; real before/after both BLOCKED; the proof still passes `verify` (false ≠ tampered) |
| 11 | `verified_gate_requires_every_recorded_condition` | 9 single-field breaks (status / verdict / out-of-scope / policy / budget exceeded / budget, policy, outOfScope, finalVerdict missing) → verified=false + matching reason, proof still self-consistent; `PASS_WITH_ADVISORY` allowed and preserved as-is |
| 12 | `command_checks_come_from_executed_evidence_not_from_configuration` | commands configured but no `--run-commands`: commands=[] + `verification_incomplete`; after actually executing: 1 real command_check (fields/counts/evidenceId), gaps cleared |
| 13 | `prompt_and_approval_hashes_are_recorded_metadata_not_signatures` | activePrompt/attemptPrompt/applied record hash/bytes; approval metadata and the `not a signature` note; later editing the active prompt → mismatch gap, both hashes coexist, proofHash changes; both proofs pass verify |

Results at implementation time:

```text
$ cargo test --test proof            # 13 passed; 0 failed
$ cargo test                         # 281 passed; 0 failed   (268 baseline + 13 proof tests; incl. 46 lib unit tests)
```

> Note: during one full concurrent run, `tests/studio_evidence.rs::auto_routes_preview_write_apply_and_reject_bad_approval` failed momentarily;
> it passed when re-run alone and on subsequent full runs (unrelated to this change: that file / `studio/**` was being modified in parallel at the time). The proof tests themselves pass reliably.

---

## 9. This is an MVP: next steps (not implemented)

- **Signing / public-key identity**: sign `proofHash` with a publisher key (Sigstore/cosign/Ed25519, etc.) and publish verifier identities; this does not exist today.
- **External independent verifier**: a separate process/service recomputing and comparing against repository artifacts (`artifacts[].sha256` re-hashed against current files to detect drift); today `verify` only checks the proof file itself.
- **Stronger origin binding**: anchor run records, evidence, snapshots, prompts, and approvals with a Merkle tree / transparency log; anti-replay / anti-substitution; today there is only a single-file hash.
- **Full diff / content addressing**: today there are only `changedFiles` paths and `status` and small snapshots; no patch, blob hash, or per-file content hash.
- **Per-attempt command evidence**: today `command_check` comes from the post-hoc assessment's `executedChecks`; there is no per-attempt command-execution record binding yet.
- **UI / export integration**: only CLI and JSON today; no Studio panel, PDF/badge, or PR comment integration.
- **Replay verification**: re-running gate/commands in an isolated environment for independent review is outside this MVP.

None of these directions **has** been claimed or passed off as present by this implementation; `proof.limitations` and `verify`'s `note` state the current capability boundary explicitly.
