[中文](../CHANGE_PROOF.md) | **English**

# AutoAtlas Change Proof (`atlas proof`) — MVP

> Scope: **Change Proof MVP + optional Ed25519 signatures** (`src/proof.rs`, `atlas proof` / `atlas proof verify`, `atlas proof keygen|sign`, `tests/proof.rs`, this document).
> It assembles the facts that one `atlas rewrite` has **already recorded** into a standalone, reviewable, deterministic Change Proof file, then checks the file's own integrity with `atlas proof verify`.
> This document describes the actual output of `autoatlas.change_proof` schema v1; capabilities that are not implemented are listed explicitly as limitations.
>
> **Read this sentence first**: without signature flags, `verify` only proves that "this JSON file was not accidentally altered after it was generated" (self-integrity / tamper-evident).
> With `--signature` and `--public-key`, it additionally verifies an optional Ed25519 signature against the **public key explicitly supplied by the caller** (§9):
> that proves "the holder of the matching private key signed this proof's `proofHash`", but it is **not** proof of identity, time or origin, **not** re-verification, and it **does not prove** that the recorded facts are true.
> Generating/signing a proof runs no agent, executes no command, does not re-analyze/re-assess source code, and modifies no artifacts (`keygen` / `sign` only write their own output files).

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
- optional Ed25519 signatures (`atlas proof keygen` / `sign` / `verify --signature --public-key`, §9): they cover `proofHash` only and are verified with an explicit public key;
- nothing was run, and no unrecorded field was invented.

It is not: a new verifier, a new verdict source, a certificate authority, a patch/source store, or an independent source of truth. A signature is only an optional signature over `proofHash`; it is not proof of identity, time or truth.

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
- **Read-only**: it touches nothing but that file (plus explicitly supplied signature/public-key files); it does not look at the repository, does not re-run anything, and does not read artifacts.

> Optional signature: `atlas proof verify <PROOF.json> --signature <sig.json> --public-key <pub.json|64hex> [--json]` — first perform the self-check above, then verify the Ed25519 signature with the **explicitly supplied public key** (§9). The two signature flags must be given together; either one alone is a usage error (**exit 2**). Without signature flags the output and exit codes are exactly unchanged (the JSON report has **no** `signature` field).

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
  proofHash: 39a9ee9d…920578
  ...
  verified: true (recorded_pass)
  reason: recorded pass: run.status=passed; finalVerdict=PASS; policyViolations=0; outOfScopeFiles=0; budget.exceeded=false
  ...
$ atlas proof verify change-proof.json
Proof OK - change-proof.json
  proofHash: 39a9ee9d…920578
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
- without signature flags, it cannot stop someone who **rewrites the body and recomputes `proofHash`**: there is no key, so anyone can recompute it (self-integrity is only tamper-evident, not tamper-proof). The internal consistency checks only catch crude edits where a value was changed without updating related fields; they cannot stop someone who deliberately constructs consistent fake data;
- with `--signature --public-key` (§9), a rewritten proof that keeps the old signature fails verification; but anyone holding the matching private key can re-sign any new `proofHash`, and a signature does **not** prove the signer's identity, signing time, or that the recorded facts are true. Public-key trust/distribution, revocation, transparency logs and timestamps are not implemented.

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
| `task` | `run.task` or `null` (used for locating the active prompt / applied record) |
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
  "proofHash": "39a9ee9d3554c33e926403b7f4afcfca70223cfc03b76014013fea0146920578",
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
2. **Optional Ed25519 signature (not proof of identity/time)**: `proofHash` itself is only a keyless self-check sum; `atlas proof keygen/sign` provide an **optional** Ed25519 signature, and `verify --signature --public-key` verifies it with an explicit public key (§9). There is **no** public-key distribution/trust, identity binding, revocation, certificate, trusted timestamp, transparency log, or blockchain anchor; without signature flags, anyone who can edit the file and recompute the hash can still impersonate it (tamper-evident only), and a signature does not prove the recorded facts are true.
3. **Does not prove origin**: the proof file itself does not prove who generated it or with which tool version, nor that the recorded facts are true.
4. **Snapshots are summaries**: `before`/`after` are bounded `EvidenceSnapshot` summaries (verdict/counts/finding summary/changedFiles/verificationComplete); there is **no** patch, source-file content, full diff, prompt body, or agent log. Do not treat this as complete evidence for code review.
5. **Current file state ≠ state at run time**: `artifacts[].sha256` are the bytes at the moment the proof was generated; `assessment.json` / `project.map.json` may have been regenerated/overwritten after the run. The proof does not guarantee the bytes were the same at run time, nor that the workspace has not changed since. `verify` does not re-hash the repository.
6. **Commands come from the current assessment**: `validation.commands` is a projection of the current `.autoatlas/assessment.json`'s `executedChecks`, not a per-attempt runtime command log; an old run or a later re-run of assess may make this list differ from what was executed during the run (what the proof faithfully reflects is "what was recorded in evidence at generation time"). `verificationComplete` just copies the last after snapshot's boolean.
7. **evidenceHash is the hash of the bundle at generation time**: `reviews.json` and others also affect it; it does not authenticate anything by itself.
8. **Approval is metadata**: the hash/appliedAt/appliedBy in the applied record are **recorded values** (`activePromptHashMatches` only compares the current file hash); they are not authenticated approvals or signatures.
9. **`verified=true` is not a correctness/safety guarantee**: the five recorded fields are only the runner's existing gate results; static rules have limited scope, whether commands are meaningful depends on configuration, and `verified` does not mean the code is correct, well-tested, or mergeable.
10. **Read-only and write scope**: `atlas proof` generation reads artifacts and optionally atomically writes `--out`; `verify` reads only the target file (plus explicitly supplied signature/public-key files); `keygen` writes only the two key files, `sign` writes only the signature file. None of them modify the proof file or `.autoatlas/**`, auto-audit, or write `.autoatlas/evidence.json`.
11. **Path safety**: the proof never writes absolute paths; `--run` / `task` are validated as single path segments; promptFile / artifacts accept only safe repo-relative paths (no `..`, absolute paths, or drive letters). `--out` is a path explicitly given by the user (resolved against the invocation cwd), with the same write permissions as ordinary file writes.

The same set of limits is machine-readable in `proof.limitations` (10 fixed English strings, covered by the hash).

---

## 8. Tests

`tests/proof.rs` has **19** integration tests (the original 13 self-integrity tests are unchanged + 6 new Ed25519 signature tests; all really run the `atlas` binary + temp fixtures + a fake Node agent; no network):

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
| 14 | `ed25519_keygen_sign_verify_roundtrip` | keygen produces keys (`--json` never prints the seed); sign defaults to `<proof>.sig.json` and `--json` == the file; the signature is re-verified independently with `ed25519_dalek::verify_strict`; message = domain\0 + raw32(proofHash) and domain separation matters; sign does not modify proof/`.autoatlas` and refuses `--out` over the proof; verify accepts pub.json and 64hex and reports `signature.{present,verified,algorithm,keyId,publicKey,proofHash,matchesProofHash,publicKeyMatches,errors}`; human output says verified |
| 15 | `keygen_refuses_overwrite_and_defaults_public_out` | default public path `<private>.pub.json`; existing files are never overwritten without `--force` (exit 2, unchanged, no partial write); `--force` overwrites; two keygen runs yield different keys (OS RNG); human output never leaks the seed |
| 16 | `sign_rejects_invalid_proof_and_bad_keys_without_writing_signature` | tampered proof → sign exits 1 with no signature; 7 bad private keys (bad hex/schema/algorithm/public-key mismatch/short seed/keyId mismatch/missing publicKey) and bad JSON → exit 1, no signature; missing proof/key file → exit 2; human errors go to stderr |
| 17 | `signed_verify_rejects_proof_and_signature_tampering` | changed proof value (self fails + `signature.verified=false`); changed proof value with recomputed proofHash (self hash matches but `signature.proofHash` binding fails); changed signature bytes (Ed25519 fails); changed signature.proofHash/message/keyId; malformed signature JSON → all exit 1 with an explicit report |
| 18 | `signed_verify_rejects_wrong_or_tampered_public_keys` | wrong public-key file / wrong 64hex → exit 1 and the signature block reports the **explicit** key's keyId; signature file rewritten to carry another key (fails with both A and B); public-key JSON with a tampered keyId → exit 1; private-key JSON passed as `--public-key` is rejected; invalid public-key bytes → exit 1; the original combination still passes |
| 19 | `verify_signature_flags_usage_and_unsigned_backward_compat` | only `--signature` or only `--public-key` → clap usage error exit 2; without signature flags the `--json` report fields/`note`/human output/exit codes are exactly the old ones (no signature block); after signing, verify without flags still only checks self-integrity; missing sig/pub file → exit 2; `keygen/sign/verify --help` list the new options |

Run results (local full run after adding signatures):

```text
$ cargo test --test proof            # 19 passed; 0 failed
$ cargo test                         # 291 passed; 0 failed   (incl. 46 lib unit tests; Windows local; 291)
```

CI: GitHub-hosted run [53309284153](https://github.com/APImonO/AutoAtlas/actions/runs/53309284153) (commit a886f34, 2027-01-02) — all three jobs green: `cargo test` **290 passed / 0 failed** on `ubuntu-latest`, **291 passed / 0 failed** on `windows-latest`, and `docs-check` **5/5**; the signature tests passed on both runners. See [TRUST_BENCHMARKS.md](../TRUST_BENCHMARKS.md) (Chinese) for numbers and reproduction.

Known capability limits are in §7 / §9.4–9.5 and in `proof.limitations` / `verify`'s `note`: optional Ed25519 signatures are available; public-key distribution/trust and identity binding, key revocation, transparency logs, trusted timestamps, third-party audit, an external independent verifier and re-verification are still not implemented.

---

## 9. Optional Ed25519 signatures and independent verification

> Status: **optional signing is implemented** (`atlas proof keygen` / `atlas proof sign` / `atlas proof verify --signature --public-key`).
> This is not "G-03 solved": public-key distribution and trust, identity binding, revocation, transparency logs, trusted timestamps and third-party audit are **not** done. A signature answers one question only:
> "Did the holder of the private key matching `--public-key` sign this proof's `proofHash`?" — not "who are they", "when did they sign", or "are the recorded facts true".

### 9.1 Commands and exit codes

```text
atlas proof keygen --out <private.json> [--public-out <public.json>] [--force] [--json]
atlas proof sign <PROOF.json> --key <private.json> [--out <sig.json>] [--json]
atlas proof verify <PROOF.json> --signature <sig.json> --public-key <public.json|64hex> [--json]
```

**`keygen`**
- Generates an Ed25519 key pair with the OS random source (`rand_core::OsRng`, getrandom).
- `--out` is required: the private key JSON. `--public-out` is optional; the default replaces a trailing `.json` on the private path with `.pub.json` (e.g. `keys/alice.json` → `keys/alice.pub.json`; otherwise `.pub.json` is appended).
- Existing target files are **never overwritten** without `--force`: it refuses with **exit 2** (the error names the file and `--force`). `--out` and `--public-out` pointing at the same file → exit 2.
- On Unix the private key file is `chmod 0600` best-effort after writing; on Windows the file relies on the user-profile ACLs (no extra ACL hardening).
- Success is exit 0. `--json` prints a summary (`generated/algorithm/publicKey/keyId/privateKeyFile/publicKeyFile/privateKeyPrinted:false/note`) and **never prints the private seed**; the human output does not print the seed either.

**`sign`**
- Reads `PROOF.json` and the private key, then runs proof self-integrity first (`verify_proof_value`: structure, internal consistency, `proofHash`). **Invalid → exit 1, no signature written** (with `--json`, stdout is `{"signed": false, "errors": [...]}`; human mode writes `error: cannot sign: ...` to stderr).
- Invalid private-key document (wrong schema/schemaVersion/algorithm, malformed seed or public key hex, `publicKey` not derived from the seed, `keyId` mismatch) → **exit 1**, no signature written (same `signed:false` report).
- Unreadable files (missing proof or key, IO error) → **exit 2** (stderr `error:`; stdout gets no report).
- Success is exit 0: writes the signature JSON; default output is `<PROOF.json>.sig.json` (e.g. `proof.json.sig.json`; `--out` overrides; atomic write, parent dirs created). **The proof file is not modified**; `--out` pointing at the proof file itself is refused (exit 2).
- Same proof + same key → deterministic Ed25519 signature, byte-identical output.
- On success `--json` prints exactly the written signature file (pretty JSON + newline).

**`verify` (with signature flags)**
- Both flags are required together: `--signature` without `--public-key`, or vice versa, is a clap usage error (**exit 2**); the public key embedded in the signature file is never accepted as an identity.
- Runs the original self-integrity check first, then verifies the signature with the **explicitly supplied public key**: a `.pub.json` produced by keygen, or 64 hex on the command line.
- Exit codes: **0** = proof valid and signature verified; **1** = invalid/tampered proof, or invalid signature document, signature not bound to this proof, public-key mismatch, Ed25519 verification failure, invalid public-key document; **2** = unreadable proof / signature / public-key file, missing companion flag, IO or usage error.
- With `--json`, the report is the old fields (`valid/errors/proofHash/computedProofHash/hashMatches/note`) plus a `signature` block:

```json
"signature": {
  "present": true,
  "verified": true,
  "algorithm": "ed25519",
  "keyId": "sha256:<64 hex of the explicit public key>",
  "publicKey": "<64 hex of the explicit public key>",
  "proofHash": "<signature.proofHash>",
  "matchesProofHash": true,
  "publicKeyMatches": true,
  "errors": [],
  "note": "verified only against the --public-key explicitly supplied by the caller; the publicKey embedded in the signature file is never trusted as identity."
}
```

  - `signature.verified` is true only when proof self-integrity passed and every signature check passed; top-level `valid` = no self errors && no signature errors; signature errors are appended to top-level `errors` with a `signature: …` prefix.
  - `signature.keyId` / `signature.publicKey` are the **explicit public key's** values (not copied from the signature file); `signature.errors` lists the concrete signature-side errors.
  - `note` is replaced by the signed-mode note (`SIGNED_VERIFY_NOTE`): "against the EXPLICITLY SUPPLIED public key" + does not prove identity/time + no re-verification. Human output adds `signature: verified (ed25519, keyId sha256:…)` or `signature: not verified (ed25519, keyId …)`.
- **Without signature flags, verify behavior, output fields/`note` and exit codes are exactly unchanged** (the JSON report has no `signature` field).
- verify still does not access the repository, re-hash artifacts or re-run anything; it also does not judge whether the public key is "trusted".

Example (excerpt):

```console
$ atlas proof keygen --out keys/alice.json --json
{ "generated": true, "algorithm": "ed25519", "publicKey": "…", "keyId": "sha256:…",
  "privateKeyFile": "keys/alice.json", "publicKeyFile": "keys/alice.pub.json", "privateKeyPrinted": false, … }
$ atlas proof sign change-proof.json --key keys/alice.json
Change Proof signed - change-proof.json
  signature file: change-proof.json.sig.json
  algorithm: ed25519
  keyId: sha256:…
  proofHash: …
  …
$ atlas proof verify change-proof.json --signature change-proof.json.sig.json --public-key keys/alice.pub.json
Proof OK - change-proof.json
  proofHash: …
  signature: verified (ed25519, keyId sha256:…)
  self-integrity + optional Ed25519 signature: … EXPLICITLY SUPPLIED public key … does NOT prove the signer's identity …
```

### 9.2 File formats

**Private key JSON** (`keygen --out`; `schema: "autoatlas.ed25519_private_key"`, `schemaVersion: "1"`, `algorithm: "ed25519"`):

```json
{
  "schema": "autoatlas.ed25519_private_key",
  "schemaVersion": "1",
  "algorithm": "ed25519",
  "privateKey": "<64 hex = 32-byte Ed25519 seed>",
  "publicKey": "<64 hex = 32-byte Ed25519 public key>",
  "keyId": "sha256:<sha256 hex of the 32 raw public-key bytes>",
  "note": "PRIVATE KEY MATERIAL: … keep this file secret …"
}
```

**Public key JSON** (`keygen --public-out`; `schema: "autoatlas.ed25519_public_key"`):

```json
{ "schema": "autoatlas.ed25519_public_key", "schemaVersion": "1", "algorithm": "ed25519",
  "publicKey": "<64 hex>", "keyId": "sha256:<64 hex>" }
```

`--public-key` accepts a keygen public-key JSON (must contain `publicKey`; if `algorithm`/`schema`/`keyId` are present they must be consistent with the key bytes; `keyId` must equal the `sha256:` form of sha256 over the raw public-key bytes) or 64 hex directly; a minimal `{ "publicKey": "<64 hex>" }` is also accepted. Passing a **private-key JSON** as `--public-key` is rejected explicitly (exit 1).

**Signature JSON** (`sign` output; `schema: "autoatlas.change_proof_signature"`, `schemaVersion: "1"`, `algorithm: "ed25519"`):

```json
{
  "schema": "autoatlas.change_proof_signature",
  "schemaVersion": "1",
  "algorithm": "ed25519",
  "proofHash": "<proof.proofHash: 64 lowercase hex>",
  "publicKey": "<64 hex>",
  "keyId": "sha256:<64 hex>",
  "signature": "<128 hex = 64-byte Ed25519 signature>",
  "message": "<136 hex = the 68 signed bytes; see 9.3>",
  "note": "Ed25519 signature over the domain-separated proofHash only …"
}
```

On read, `keyId` / `message` / `note` are optional; if `message` is present it must equal the message recomputed from `proofHash`; if `keyId` is present it must match the sha256 of the public-key bytes. `sign` always writes `keyId` / `message` / `note`.

### 9.3 Signed-byte specification (domain separation) and keyId

- `SIGNATURE_DOMAIN = b"autoatlas.change_proof.signature.v1\0"`: 35 ASCII bytes + one NUL = **36 bytes** (Rust constant `autoatlas::proof::SIGNATURE_DOMAIN`).
- The signed message is **exactly 68 bytes**: `SIGNATURE_DOMAIN || raw32(proofHash)`, where `raw32(proofHash)` is the 32 raw bytes obtained by decoding the 64-hex `proofHash` (**not** the 64 ASCII hex characters). `autoatlas::proof::signature_message(proofHash)` returns the same bytes.
- Algorithm: `ed25519` (crates.io `ed25519-dalek 2.2.0`, `SigningKey::sign`); verification uses `VerifyingKey::verify_strict`.
- `keyId = "sha256:" + lowercase_hex( sha256( 32 raw public-key bytes ) )` (not a hash of the hex string, not a hash of the proof).
- **Independent recomputation** (no need for this tool's verify code):
  1. `proofHash = proof.proofHash` (should equal the value recomputed from the canonical body per §3; the tool also checks that);
  2. `msg = b"autoatlas.change_proof.signature.v1\0" + bytes.fromhex(proofHash)`;
  3. verify the Ed25519 signature `(msg, bytes.fromhex(signature.signature))` with the 32-byte public key you trust (strict / reject small order);
  4. check `signature.proofHash == proofHash`, `signature.publicKey == your public key hex`, and `signature.keyId == "sha256:" + sha256(pubkey_bytes).hexdigest()`;
  5. `signature.message` (if present) should equal `msg.hex()`.

### 9.4 Trust model (must read)

- **What a signature proves**: the holder of the private key matching the given public key signed this proof's `proofHash` (with proof self-integrity passing and the signature bound to proofHash/public key). `proofHash` covers the whole proof body, so any body change (even with a recomputed `proofHash`) breaks the old signature.
- **What it does not prove**: the signer's identity, organisational affiliation, signing time, whether the proof was actually "correct/safe" when signed, or whether the recorded facts are true. `verified` is still the recorded-pass rule of §4.
- **The public key must be trusted out of band**: `verify` trusts only the `--public-key` explicitly supplied by the caller; it cannot tell whom that key belongs to. If an attacker can replace proof, signature and public key together, verification still "passes" — obtain the public key (or its fingerprint) through a channel you trust.
- **Private-key leak = arbitrary signing**: anyone holding the private key file can produce valid signatures for any `proofHash`; there is no revocation or multi-signature mechanism.
- **No timestamps / transparency logs**: proofHash, signature file and key file carry no trusted time; they cannot prove "when it was signed" or "that it publicly existed". There is no transparency log, no third-party audit, no identity binding (no PKI/DID).
- **Does not resist replacing all three artifacts together**: successful verification only means "it verified with the key you supplied", not "the origin is verified".
- **Does not re-verify facts**: as before, verify does not access the repository, re-hash artifacts, or re-run the agent/commands/assess.

### 9.5 Still not implemented (remaining G-03 gaps)

- Public-key distribution/trust and identity binding (a trusted key → person/org mapping); key revocation, rotation, multi-signature, threshold signatures;
- transparency logs / publicly auditable signature records, third-party independent audit;
- trusted timestamps (e.g. RFC 3161) or proof of signing time;
- online public-key directories, certificate chains, PKI, DID;
- a signature does **not** re-verify the recorded facts and does not read the repository/artifacts to recompute them; an **independent offline verifier is now available** (`scripts/verify_proof.mjs`, a second implementation using the Node.js standard library; see [`docs/VERIFY_PROOF.md`](../VERIFY_PROOF.md)), but it only checks the canonical hash + signature + allowlist trust and does not re-verify facts; third-party independent audit, hosted verification and replay verification remain unimplemented;
- therefore the current state must **not** be described as "G-03 solved / trusted proof complete": it is only **optional** Ed25519 signing with explicit-public-key self-verification plus an independent offline verifier, with the gaps above remaining.

> **Independent offline verifier (Node.js standard library, second implementation)**: `scripts/verify_proof.mjs` independently recomputes the canonical `proofHash`, verifies the Ed25519 signature with `node:crypto` (OpenSSL), and decides trust against `--public-key` / `--allowed-keys`; `node scripts/test_verify_proof.mjs` cross-checks it using Rust-generated/signed fixtures in [`examples/change-proof-verification/`](../../examples/change-proof-verification/README.md) (281 assertions). Commands, file formats, trust rules, exit codes and differences from the Rust verifier are documented in [`docs/VERIFY_PROOF.md`](../VERIFY_PROOF.md) (Chinese). It does not re-verify facts and does not solve public-key distribution/trust, identity, revocation, transparency logs or timestamps.
