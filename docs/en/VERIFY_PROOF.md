[中文](../VERIFY_PROOF.md) | **English**

# Independent offline verifier: `scripts/verify_proof.mjs` (Node.js standard library)

> Status: **implemented** (`scripts/verify_proof.mjs`, `scripts/test_verify_proof.mjs`, fixed fixtures in
> [`examples/change-proof-verification/`](../../examples/change-proof-verification/README.md)).
> It is a **second, independent implementation** alongside Rust `atlas proof verify`: the Node side uses only the
> Node.js >= 18 standard library (`node:crypto` / OpenSSL, `node:fs`) — **zero npm dependencies**, and it neither reads
> nor executes any Rust code or build artifact.
>
> What it does: recompute a Change Proof's canonical `proofHash`; optionally verify an Ed25519 signature; and decide whether
> that signature is trusted by the trust root(s) supplied by the caller (`--public-key` / `--allowed-keys`).
> What it does **not** do: re-verify the facts recorded in the proof, re-run the agent/commands/assessment, read the
> repository or artifacts, or prove the signer's identity/time; it also does not solve how public keys are trusted,
> revoked, logged transparently or timestamped. See §10.

Related: [`docs/CHANGE_PROOF.md`](../CHANGE_PROOF.md) (proof format, `proofHash`, signature specification, Rust-side limitations),
[`docs/VERIFY_PROOF.md`](../VERIFY_PROOF.md) (Chinese), [`scripts/verify_proof.mjs`](../../scripts/verify_proof.mjs),
[`scripts/test_verify_proof.mjs`](../../scripts/test_verify_proof.mjs),
[`examples/change-proof-verification/README.md`](../../examples/change-proof-verification/README.md).

---

## 1. Why a second verifier

Rust `atlas proof verify` shares a repository, a language and the same crates (`sha2` + `ed25519-dalek`) with the proof
generator and signer. If the canonical JSON or verification code has a bug, a single implementation can easily "verify
itself" successfully. `scripts/verify_proof.mjs` is a second implementation:

- **Different language / different crypto library**: JavaScript (Node.js standard library) with `node:crypto` (OpenSSL)
  for sha256 and Ed25519; Rust uses `sha2` and `ed25519-dalek`. Both accept the same Rust-generated, Rust-signed fixed fixture.
- **Different process / no shared code**: the Node script only reads JSON files (proof / signature / public key / allowlist);
  it does not import Rust artifacts, does not call `atlas`, and executes nothing from the proof.
- **Trust policy**: the Node side additionally implements an `--allowed-keys` public-key allowlist (the Rust CLI only has an
  explicit `--public-key`), separating "this signature is mathematically valid" from "is this key trusted by the caller".

It **cannot** prove that either implementation is bug-free; two independent implementations plus fixed fixtures only reduce
the risk of single-implementation self-confirmation. Run both (§9).

---

## 2. Requirements and invocation

- Node.js **>= 18** (tested locally with v26.15.1; CI's `docs-check` job runs the same script on `ubuntu-latest`).
- No `npm install`, no `node_modules`, no network, no Rust/cargo dependency.
- All relative paths resolve against the invocation cwd; the examples below assume the repository root.

```text
node scripts/verify_proof.mjs <PROOF.json> [--signature <SIG.json>] [--public-key <PUB.json|64hex>]
                              [--allowed-keys <KEYS.json>] [--require-signature] [--json]
```

| Argument | Meaning |
|---|---|
| `<PROOF.json>` | Change Proof to verify (`autoatlas.change_proof` schemaVersion `"1"`); required |
| `--signature <SIG.json>` | Signature JSON produced by `atlas proof sign`; when given, at least one trust root (`--public-key` / `--allowed-keys`) is required, otherwise a **usage error, exit 2** |
| `--public-key <PUB.json\|64hex>` | A single explicit Ed25519 public key (keygen `.pub.json`, minimal `{"publicKey":"<64hex>"}`, or 64 hex directly); a trust root |
| `--allowed-keys <KEYS.json>` | **Allowlist** of trusted public keys (standard format in §6); a trust root; may contain multiple keys |
| `--require-signature` | Require a valid signature from a trusted key; without `--signature` the result is exit 1; without any trust root it is a **usage error, exit 2** |
| `--json` | Print a structured report (one JSON object) on stdout; otherwise concise human-readable output |
| `-h`, `--help` | Print usage and exit 0 |

`--flag=value` is also accepted; unknown flags, repeated values, missing values and extra positional arguments are **usage
errors, exit 2**.

### 2.1 Three typical invocations

```console
# Self-integrity only (no signature flags): recompute proofHash; no signature is checked and no trust is claimed
$ node scripts/verify_proof.mjs examples/change-proof-verification/proof.json
Proof OK (integrity-only) - examples/change-proof-verification/proof.json
  integrity: valid | hashMatches: true
  proofHash: 6211d0e8ffec4370ced720fe7de79a1dedc3b886dded727d9591b0a79cbce636
  signature: none (integrity-only)
  note: Independent offline verifier …

# Verify the signature against an allowlist (trust root = pre-trusted public keys; the embedded key alone is not trust)
$ node scripts/verify_proof.mjs examples/change-proof-verification/proof.json \
    --signature examples/change-proof-verification/proof.sig.json \
    --allowed-keys examples/change-proof-verification/allowed-keys.json
Proof OK (signed-trusted) - examples/change-proof-verification/proof.json
  integrity: valid | hashMatches: true
  proofHash: 6211d0e8ffec4370ced720fe7de79a1dedc3b886dded727d9591b0a79cbce636
  signature: valid=true trusted=true keyId=sha256:ccfeacc278624ae5e0ab528897e13fd51fbcdb0d8b3656f0d1f43d7bf9fabe54 trustSource=allowed-keys
  note: Independent offline verifier …

# Verify against a single explicit public key (public-key JSON file or 64 hex)
$ node scripts/verify_proof.mjs examples/change-proof-verification/proof.json \
    --signature examples/change-proof-verification/proof.sig.json \
    --public-key examples/change-proof-verification/public-key.json --json
```

> The outputs above (except the abbreviated `note:` line) come from real runs against the committed fixture.
> Successful paths exit 0; failures are described in §4.

---

## 3. Verification rules (what it does)

### 3.1 Recomputing `proofHash` (canonical JSON)

1. Read `<PROOF.json>` and `JSON.parse` it (tolerates a UTF-8 BOM).
2. It must be a top-level JSON object; `kind` must be `"autoatlas.change_proof"`, `schemaVersion` must be `"1"`;
   if `hashAlgorithm` is present it must be `"sha256(canonical-json(body without proofHash))"`.
3. Take the top-level object **without the `proofHash` field** and serialize the body as canonical JSON with the same rules
   as Rust's `canonical_json`:
   - object keys sorted recursively by **UTF-8 byte order** (`Buffer.compare`; same as Rust `String` ordering, **not** JS's
     default UTF-16 sort);
   - no whitespace, compact separators; array order preserved;
   - strings escaped like `JSON.stringify` (matches serde_json for ASCII/control characters; non-ASCII stays raw UTF-8);
   - integers printed in decimal (must be within the JS safe-integer range, otherwise an explicit error);
   - the **only f64 field**, `changes.budget.maxTotalSeconds`, is printed like serde_json/ryu (integer-valued floats keep
     `.0`, e.g. `1800.0`);
   - a non-integer elsewhere, `NaN`/`Infinity`, or out-of-range floats → explicit error (§10).
4. `computedProofHash = sha256(UTF-8(canonical JSON))` as lowercase hex.
5. The stored `proofHash` must be 64 lowercase hex chars and `computedProofHash === proofHash` for `hashMatches`.

`integrity` is `valid` only when: top-level object + `kind`/`schemaVersion`/(if present) `hashAlgorithm` + `proofHash`
format + hash match all pass.

> The Node verifier does **not** perform Rust `atlas proof verify`'s full schema / internal-consistency checks (`basis`,
> `verified` derivation, counts, gaps, etc.) — it only recomputes the hash (+ optional signature + trust). See §9.

### 3.2 Optional signature verification

When `--signature` is given:

- Read and parse the signature JSON; **syntax errors → exit 2** (§4).
- The signature document must be: an object; `schema == "autoatlas.change_proof_signature"`; `schemaVersion == "1"`;
  `algorithm == "ed25519"`; `proofHash` = 64 lowercase hex **equal to** the proof's `proofHash`; `publicKey` = 64 hex;
  `keyId` present and equal to `"sha256:" + sha256(32 raw public-key bytes)` (bare 64 hex is accepted and normalized);
  `signature` = 128 hex (64 bytes); `message` (if present) equal to `hex(SIGNATURE_DOMAIN || raw32(proofHash))`.
- Signed message: `SIGNATURE_DOMAIN = ASCII "autoatlas.change_proof.signature.v1" + one NUL` (36 bytes), followed by
  `raw32(proofHash)` (32 bytes) — **exactly 68 bytes**; same as `docs/CHANGE_PROOF.md` §9.3.
- A cryptographic self-consistency check under the **publicKey embedded in the signature file**: prefix the 32-byte raw key
  with the SPKI DER prefix `302a300506032b6570032100`, `crypto.createPublicKey({format:"der", type:"spki"})`, then
  `crypto.verify(null, message, keyObject, signature)`.
  → this is `signature.valid` (**self-consistency only**: document format + binding to proofHash + crypto valid under its
  embedded key).
- `signature.trusted` is determined **only** by the caller's trust roots (§5). The embedded `publicKey`/`keyId` never
  constitutes trust by itself.
- Any format/binding/verification failure → `signature.valid=false`; overall exit 1.

### 3.3 Definition of `ok`

- With `--signature`: `ok = integrity.valid && signature.valid && signature.trusted`.
- Without `--signature` and without `--require-signature`: `ok = integrity.valid` (integrity-only).
- Without `--signature` but with `--require-signature`: `ok = false`, error `required signature missing` (exit 1 even if the
  hash is valid).
- exit code = `ok ? 0 : 1` (except exit-2 usage/input errors, §4). `ok` in `--json` matches the exit code.

---

## 4. Exit codes, modes and errors

| Code | Condition |
|---|---|
| `0` | `proofHash` valid (`integrity == valid`) AND: no signature was requested (integrity-only) **or** the supplied signature is `valid && trusted` |
| `1` | Verdict-level failure: invalid proof content (wrong kind/schemaVersion, bad/mismatching `proofHash`, cannot canonicalize); invalid signature content (format/binding/Ed25519 failure); signature valid but key **untrusted**; `--require-signature` without `--signature`; signature valid but proof integrity failed |
| `2` | Usage/config/input error: unknown flag/missing value/extra arguments; `--signature` without a trust root; `--require-signature` without a trust root; `--public-key`/`--allowed-keys` given without either `--signature` or `--require-signature`; missing/unreadable files; **syntactically bad proof or signature JSON**; malformed public-key JSON / `--allowed-keys` config (private key document, keyId mismatch, duplicate key, empty list, …) |

- **Exit-2 errors go to stderr only** (`verify_proof: error: …`); stdout gets no JSON/human report. Exit 0/1 follows the
  `--json` or human format.
- Difference from Rust `atlas proof verify`: Rust treats a proof that is bad JSON as invalid **exit 1**; this Node verifier
  treats bad JSON as an input/parse error, **exit 2**. Both use exit 1 for "parseable but tampered content".

`mode` in the `--json` report:

| `mode` | Meaning |
|---|---|
| `"signed-trusted"` | A signature was supplied and `integrity.valid && signature.valid && signature.trusted` (i.e. the complete `ok=true` signed result) |
| `"signed-untrusted"` | A signature was supplied but the overall result is not `ok`: invalid signature, untrusted key, or failed proof integrity (inspect `signature.valid` / `signature.trusted` / `integrity` / `errors`) |
| `"integrity-only"` | No `--signature` was supplied (with or without `--require-signature`); `signature=null`, `trust="untrusted-integrity-only"` when no trust root was given |

> `mode` is the **overall conclusion**: `signed-trusted` only for a complete `ok`; `signature.valid=true` with
> `trusted=false` (or failed integrity) yields `signed-untrusted` / `ok=false` / exit 1. Never read `signature.valid` alone
> as "verified and trusted".

---

## 5. Trust model: `--public-key` / `--allowed-keys` / `--require-signature`

**Core principle**: the `publicKey` embedded in the signature file is used only for the self-consistency check
(`signature.valid`); **trust comes only from trust roots explicitly supplied by the caller**.

| Invocation | `signature.valid` | `signature.trusted` | Outcome |
|---|---|---|---|
| `--signature` only (no trust root) | — | — | **Usage error exit 2** (the embedded key is never used as identity) |
| `--signature` + `--public-key K`, embedded key == K and verification passes | true | true | `ok` (if integrity valid) |
| `--signature` + `--public-key K`, embedded key ≠ K | may be true (self-consistent under its embedded key) | **false** | exit 1; error: `does not match --public-key (untrusted)` |
| `--signature` + `--allowed-keys`, embedded key listed and verification passes | true | true | `ok` (if integrity valid) |
| `--signature` + `--allowed-keys`, embedded key not listed | may be true | **false** | exit 1; error: `not listed in --allowed-keys (untrusted)` |
| `--public-key K` + `--allowed-keys` together | — | **AND**: K must equal the embedded key AND K must be listed | either fails → `trusted=false`, exit 1; both pass → `trustSource="explicit-public-key+allowed-keys"` |
| `--require-signature` + trust root, no `--signature` | — | — | exit 1; `required signature missing` (hash may still be valid) |
| no `--signature`, no `--require-signature` | — | — | trust roots without `--signature`/`--require-signature` → **usage error exit 2**; none at all → integrity-only |

- **`--public-key`**: one explicit public key. Accepts keygen public-key JSON (`autoatlas.ed25519_public_key`, or a minimal
  `{"publicKey":"<64hex>"}`; if `algorithm`/`schemaVersion`/`keyId` are present they must be consistent) or 64 hex directly
  (upper/lower case). A **private-key JSON is rejected (exit 2)**.
- **`--allowed-keys`**: public-key allowlist (format §6). A signature is trusted only when the embedded key's
  `publicKey`/`keyId` corresponds to that same key in the allowlist AND Ed25519 verification under that key passes.
- **AND**: when both are given, both must be satisfied (the explicit key must be the signing key listed in the allowlist);
  neither overrides the other.
- **An allowlist only means "the caller pre-trusts these public keys"**: it does not establish where they came from, whom
  they belong to, whether they should be trusted, or whether they were revoked; it provides no identity, time or
  transparency log.
- If an attacker can replace the proof, the signature and your trust-root file together (or you trust the attacker's key),
  verification will of course pass — trust roots must come from a channel you trust (§10).

---

## 6. `--allowed-keys` format

**Standard format** (recommended; used/tested by the fixture):

```json
{
  "schema": "autoatlas.trusted_public_keys",
  "schemaVersion": "1",
  "keys": [
    {
      "schema": "autoatlas.ed25519_public_key",
      "schemaVersion": "1",
      "algorithm": "ed25519",
      "publicKey": "<64 hex>",
      "keyId": "sha256:<64 hex>"
    }
  ]
}
```

- Top level: object; `schema == "autoatlas.trusted_public_keys"`; `schemaVersion == "1"`; `keys` is a **non-empty** array.
- Each entry: object; `schema == "autoatlas.ed25519_public_key"`; `schemaVersion == "1"`; `algorithm == "ed25519"`;
  `publicKey` is 64 hex; `keyId == "sha256:" + sha256(32 raw public-key bytes)` (must equal the recomputed value);
  no `privateKey` field; duplicate `keyId`s are rejected.
- A **bare array** is also accepted: `[ <entry>, … ]` (entries still strictly validated). The object form is the documented
  standard.
- The allowlist is **strictly validated**: any bad entry/JSON, empty list, duplicate key or private-key shape → **exit 2**
  (a fail-closed configuration error; it is never treated as "no trust root, carry on").
- `keyId`: `"sha256:" + hex(sha256(raw 32 public-key bytes))`; not a hash of the hex string. The `.pub.json` emitted by
  `atlas proof keygen` can be used directly as a `keys[]` entry (same fields), as in the fixture's `allowed-keys.json`.

---

## 7. `--json` report

Example (fixture + `--allowed-keys`; actual field order; `note` is a long fixed string, abbreviated here):

```json
{
  "ok": true,
  "verifier": "autoatlas-node-verify-proof",
  "verifierVersion": "1",
  "mode": "signed-trusted",
  "integrity": "valid",
  "hashMatches": true,
  "proofHash": "6211d0e8ffec4370ced720fe7de79a1dedc3b886dded727d9591b0a79cbce636",
  "computedProofHash": "6211d0e8ffec4370ced720fe7de79a1dedc3b886dded727d9591b0a79cbce636",
  "requiredSignature": false,
  "trust": "allowed-keys",
  "signature": {
    "present": true,
    "valid": true,
    "trusted": true,
    "algorithm": "ed25519",
    "keyId": "sha256:ccfeacc278624ae5e0ab528897e13fd51fbcdb0d8b3656f0d1f43d7bf9fabe54",
    "publicKey": "bb7b8f16ae752028ed715279f5a56482f0a438d5b1382354958b1a3666bb57ba",
    "proofHash": "6211d0e8ffec4370ced720fe7de79a1dedc3b886dded727d9591b0a79cbce636",
    "matchesProofHash": true,
    "trustSource": "allowed-keys",
    "source": "signature-file",
    "errors": []
  },
  "errors": [],
  "note": "Independent offline verifier (Node.js standard library): …"
}
```

| Field | Meaning |
|---|---|
| `ok` | Overall conclusion; matches the exit code (`true`↔0, `false`↔1) |
| `verifier` / `verifierVersion` | Fixed `autoatlas-node-verify-proof` / `"1"` |
| `mode` | `signed-trusted` / `signed-untrusted` / `integrity-only` (§4) |
| `integrity` | `"valid"` / `"invalid"` (canonical proofHash + basic shape) |
| `hashMatches` | Stored `proofHash` has valid format and equals the recomputed value |
| `proofHash` | `proofHash` stored in the proof (string) or `null` (missing/non-string) |
| `computedProofHash` | sha256 recomputed independently by Node, or `null` (non-object / cannot canonicalize) |
| `requiredSignature` | Whether `--require-signature` was given |
| `trust` | Configured trust policy: `explicit-public-key` / `allowed-keys` / `explicit-public-key+allowed-keys`; `untrusted-integrity-only` without trust roots |
| `signature` | `null` without `--signature`; otherwise the block below |
| `errors` | String array: integrity errors + signature errors prefixed `signature: …` (including untrusted explanations) |
| `note` | Fixed reminder: independent offline verification; no re-verification of facts; no identity/trust-distribution/time established |

`signature` block (only when `--signature` is supplied):

| Field | Meaning |
|---|---|
| `present` | always `true` (the block exists only when `--signature` was given) |
| `valid` | **Self-consistency**: document format/fields, binding to proofHash, and Ed25519 verification under the **embedded publicKey** (NOT trust) |
| `trusted` | `valid` AND the embedded key satisfies every supplied trust root (`--public-key` equality; `--allowed-keys` membership; AND when both) |
| `algorithm` | Fixed `"ed25519"` |
| `keyId` | `sha256:<hex>` recomputed from the embedded `publicKey` (`null` if the publicKey is invalid) |
| `publicKey` | Embedded 64-hex public key (lowercase) or `null` |
| `proofHash` | `signature.proofHash` as stored in the signature file, or `null` |
| `matchesProofHash` | Whether `signature.proofHash` equals the proof's `proofHash` (`null` = not comparable) |
| `trustSource` | Which trust root was actually satisfied: `explicit-public-key` / `allowed-keys` / `explicit-public-key+allowed-keys`; `none` = not trusted |
| `source` | Fixed `"signature-file"` (signature came from the `--signature` file, not from the proof) |
| `errors` | Concrete errors for this signature (format/binding/verification/untrusted) |

Human output: first line `Proof OK (<mode>) - <proof>` or `Proof NOT VERIFIED (<mode>) - <proof>`; then
`integrity: … | hashMatches: …`, `proofHash: …`, `signature: valid=… trusted=… keyId=… trustSource=…` (or
`signature: none (integrity-only)` without a signature), each `- error`, and `note: …`. Failures exit 1.

---

## 8. Fixed fixtures and cross-verification

[`examples/change-proof-verification/`](../../examples/change-proof-verification/README.md) contains fixed test vectors
**produced by the real Rust tools** (not hand-written, not hand-signed):

| File | Description |
|---|---|
| `proof.json` | Real `atlas proof` output (9077 B); `proofHash = 6211d0e8ffec4370ced720fe7de79a1dedc3b886dded727d9591b0a79cbce636` |
| `proof.sig.json` | Real `atlas proof sign` output; `keyId = sha256:ccfeacc278624ae5e0ab528897e13fd51fbcdb0d8b3656f0d1f43d7bf9fabe54` |
| `public-key.json` | Real `atlas proof keygen --public-out` output (test-only key) |
| `allowed-keys.json` | Standard `autoatlas.trusted_public_keys` listing only that public key |

- **Test-only key, not a trust root**: the matching private key was never committed (kept in a temporary directory and
  discarded); do not sign real proofs with this key.
- The fixture proof comes from a synthetic tiny repository (`change-proof-fixture-repo`, `fixture-run`, a fake agent fixing
  a JS import cycle): `outcome.verified=true`, `finalVerdict=PASS`, 1 attempt (before BLOCKED → after PASS),
  `changedFiles=[src/b.js]`; only repo-relative paths and summaries, no user data/absolute paths/private keys.
- **Cross-implementation verification** (the same fixture passes both):
  - Node: `node scripts/verify_proof.mjs examples/change-proof-verification/proof.json --signature examples/change-proof-verification/proof.sig.json --allowed-keys examples/change-proof-verification/allowed-keys.json` → exit 0, `signed-trusted`.
  - Rust: `atlas proof verify examples/change-proof-verification/proof.json --signature examples/change-proof-verification/proof.sig.json --public-key examples/change-proof-verification/public-key.json --json` → exit 0, `valid:true`, `signature.verified:true`.
  - Node's `computedProofHash` equals the `proofHash` written into the fixture by Rust (and the test constant);
    `signature.message` equals hex of `domain||raw32(proofHash)`.
- **Self-test**: `node scripts/test_verify_proof.mjs` (Node stdlib only; no cargo, no network) uses the fixtures plus
  temporary mutated copies to cover: valid `--allowed-keys` / `--public-key` file / 64hex / both AND; integrity-only;
  `--require-signature` missing / satisfied / no trust root; tampered proof body / proofHash / kind / schemaVersion; tampered
  signature bytes / proofHash / message / keyId / schema; resealed proof (hash recomputed, old signature binding fails);
  wrong public key / untrusted allowlist (`valid=true, trusted=false` → exit 1); an attacker signing the real proofHash with
  their own key (untrusted unless the caller adds that key to the allowlist); bad allowlist / private-key document / bad
  public-key config → exit 2; usage errors exit 2; convenience forms (`--flag=value`, bare-array allowlist, minimal
  `{publicKey}`); `--help`; canonical JSON unit assertions (key sorting, non-BMP UTF-8 ordering, f64 `1800.0`, non-integer
  rejection). With the current fixture: **281 assertions passed, 0 failed**.
- CI: the `docs-check` job of `.github/workflows/ci.yml` adds one step after `python3 scripts/check_docs.py`:
  `node scripts/test_verify_proof.mjs` (only this step; other jobs/logic unchanged; `ubuntu-latest` ships Node).

---

## 9. Relation to and differences from Rust `atlas proof verify`

| Dimension | Rust `atlas proof verify` | Node `scripts/verify_proof.mjs` |
|---|---|---|
| Language / crypto library | Rust · `sha2` + `ed25519-dalek` | JavaScript · `node:crypto` (OpenSSL) |
| Canonical `proofHash` recomputation | yes | yes (independent implementation) |
| Full schema / internal consistency (`basis` / `verified` derivation / counts / gaps, …) | yes | no — basic shape only (no semantic re-derivation) |
| Ed25519 signature verification | yes, explicit `--public-key` (JSON file or 64hex) | yes, JSON file or 64hex; also `--allowed-keys` |
| Public-key allowlist trust policy | no (explicit `--public-key` only) | yes `--allowed-keys`; ANDed with `--public-key` |
| `--require-signature` | no | yes |
| Exit code for bad JSON | proof bad JSON → **1** (invalid) | proof/signature bad JSON → **2** (input parse error) |
| Reads repository / artifacts / re-runs | no | no |
| Trust decision | only the caller's explicit key counts | only `--public-key` / `--allowed-keys`; embedded key never counts (used only for the `valid` self-consistency check) |

They complement each other: the **Rust CLI** does full semantic self-checks + signatures; the **Node verifier** does an
independent canonical recomputation + independent Ed25519/OpenSSL verification + an allowlist trust policy.
Recommended: run both on a proof (at least the Node `--allowed-keys` path); consider the statement "this recorded result was
signed by a key you trust" only when both pass. Neither re-verifies the facts (§10).

---

## 10. Limitations and remaining gaps (do not overstate)

- **This is not "G-03 solved"**: the tool only adds independent hash / signature / allowlist decisions. How public keys are
  distributed and trusted, identity binding, revocation/rotation, multi-signature, transparency logs, trusted timestamps and
  third-party audit are still **not implemented**; `--allowed-keys` only means "the caller pre-trusts these keys" and does not
  solve where keys come from, whom they belong to, or revocation.
- **Does not re-verify facts**: runs no agent/command/assessment, reads no repository, does not recompute artifacts, does not
  check `artifacts[].sha256` against disk, and does not judge whether `verified` is justified (that is the Rust semantic
  check and the original runner). A signature only proves the holder of the matching private key signed `proofHash`.
- **Not a complete schema validator**: the Node side only does the basic shape (object / kind / schemaVersion / hashAlgorithm
  if present / proofHash format) and the hash; missing fields or semantic inconsistency may only be caught by Rust
  `atlas proof verify` (if an attacker also recomputes the hash and you only run Node, it may slip through). **Run the full
  Rust check as well** (§9).
- **Schema v1 only**: the canonical JSON rules implement the current `autoatlas.change_proof` v1; future fields/schema changes
  must update this verifier and the fixtures. It is not an independently published official specification but a second
  implementation of the current Rust code and fixtures (the fixtures are the shared cross-check anchor).
- **Number support is bounded**: `JSON.parse` does not preserve numeric lexemes. This implementation is exact only for
  schema-v1 proofs: integers within the JS safe range; the single f64 `changes.budget.maxTotalSeconds` is formatted in
  serde_json style (integer-valued float gets `.0`; non-integers use ordinary decimal range); other non-integers, extreme /
  exponent-range floats, NaN/Infinity are explicit errors (integrity invalid, exit 1). A hand-written proof that writes that
  f64 field as an integer (`1800` instead of `1800.0`) may hash differently in Rust (Rust prints integer vs float
  differently) — use proofs generated by the Rust tools.
- **Depends on Node / OpenSSL**: Ed25519 and sha256 come from Node's `node:crypto`; no own curve implementation is used and
  Node/OpenSSL correctness is trusted; no HSM, key protection or side-channel hardening. Node >= 18.
- **No self-authenticating identity/time**: `signature.valid=true` is only self-consistency; `signature.trusted=true` only
  means "matches the trust root you gave". If the verifier inputs are replaced wholesale (proof + sig + allowlist), it can
  still pass; public keys must come from a trusted channel. Private-key leak = arbitrary signing. No timestamps/transparency
  logs.
- **Does not defend against malicious data inside a proof**: it only parses JSON and compares data / runs crypto; it
  **executes** no strings/code from the proof/signature/allowlist. Extreme file sizes / hostile JSON DoS are not specifically
  mitigated (a local, offline tool).

---

## 11. Change record

- Added `scripts/verify_proof.mjs` (Node-stdlib independent verifier), `scripts/test_verify_proof.mjs` (281 assertions),
  and `examples/change-proof-verification/` (real Rust-generated/signed fixtures, test-only key, no private key).
- Added this document and the Chinese version; `docs/CHANGE_PROOF.md` / `docs/en/CHANGE_PROOF.md` §9 now link here and
  mention the independent verifier.
- `.github/workflows/ci.yml` `docs-check` job: appended one step `node scripts/test_verify_proof.mjs`.
