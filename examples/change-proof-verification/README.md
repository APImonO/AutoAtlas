# Change Proof verification fixtures (test-only)

Fixed, **test-only** vectors for the independent offline verifier
[`scripts/verify_proof.mjs`](../../scripts/verify_proof.mjs) and for cross-checking it against the Rust CLI
(`atlas proof verify`). They were produced by the real Rust tools from a throwaway synthetic repository
(see [Provenance](#provenance)); nothing here was hand-written or hand-signed.

> **Test-only key material.** The Ed25519 key pair used here exists only for this example. Its public key is listed in
> [`allowed-keys.json`](allowed-keys.json) so the self-test can exercise the allowlist path. It is **not** a
> production trust root, it is not published as an identity, and the matching private key is **not** stored in
> this repository (it was kept in a temporary directory and discarded). Do not sign real Change Proofs with this
> test key. A signature only proves possession of the signing key for the signed `proofHash`; see
> [`docs/VERIFY_PROOF.md`](../../docs/VERIFY_PROOF.md) for the trust model and the remaining gaps.

## Files

| File | Size | What it is |
|---|---|---|
| [`proof.json`](proof.json) | 9077 bytes | Real `atlas proof` output, `autoatlas.change_proof` schema v1. `proofHash` = `6211d0e8ffec4370ced720fe7de79a1dedc3b886dded727d9591b0a79cbce636` |
| [`proof.sig.json`](proof.sig.json) | 987 bytes | Real `atlas proof sign` output, `autoatlas.change_proof_signature`: `keyId` = `sha256:ccfeacc278624ae5e0ab528897e13fd51fbcdb0d8b3656f0d1f43d7bf9fabe54`, 64-byte Ed25519 signature (128 hex) |
| [`public-key.json`](public-key.json) | 266 bytes | Public key JSON written by `atlas proof keygen --public-out` (`autoatlas.ed25519_public_key`); public key `bb7b8f16ae752028ed715279f5a56482f0a438d5b1382354958b1a3666bb57ba` |
| [`allowed-keys.json`](allowed-keys.json) | 383 bytes | Standard `autoatlas.trusted_public_keys` allowlist (`schemaVersion: "1"`) containing exactly that one public-key entry |

`proof.json` references the original run artifacts by repo-relative path and hash in `artifacts[]`
(`.autoatlas/assessment.json`, `.autoatlas/project.map.json`, `.autoatlas/runs/fixture-run/run.json`,
`.autoatlas/runs/fixture-run/attempt-01.prompt.md`). Those run artifacts are **not** included here: verifying a
Change Proof only needs the proof file (plus the signature and public key / allowlist for signed verification).
`atlas proof verify` does not read the repository or re-hash artifacts.

What the fixture proof records (from the real run): `subject.repoName = change-proof-fixture-repo`,
`subject.runId = fixture-run`, `subject.status = passed`, `subject.mode = isolated`,
`outcome.finalVerdict = PASS`, `outcome.verified = true` (`recorded_pass`), one attempt with a real
`before` snapshot (`BLOCKED`) → `after` snapshot (`PASS`), `changes.changedFiles = [{path: "src/b.js", status: "modified"}]`,
`changes.scope = ["src/a.js", "src/b.js"]`, `evidenceRefs.evidenceHash = 21429084835f38ee42ca6f85ef93e4f595322151178140cec40b2501d809ba7e`.
The expected Node verifier result for `--allowed-keys` / `--public-key` is exit **0** and mode
`signed-trusted`; see [`scripts/test_verify_proof.mjs`](../../scripts/test_verify_proof.mjs) for all checks.

## Verify with the independent Node verifier (stdlib only, Node.js >= 18)

Run from the repository root (no `npm install`, no network, no Rust involved):

```console
$ node scripts/verify_proof.mjs examples/change-proof-verification/proof.json \
    --signature examples/change-proof-verification/proof.sig.json \
    --allowed-keys examples/change-proof-verification/allowed-keys.json
Proof OK (signed-trusted) - examples/change-proof-verification/proof.json
  integrity: valid | hashMatches: true
  proofHash: 6211d0e8ffec4370ced720fe7de79a1dedc3b886dded727d9591b0a79cbce636
  signature: valid=true trusted=true keyId=sha256:ccfeacc278624ae5e0ab528897e13fd51fbcdb0d8b3656f0d1f43d7bf9fabe54 trustSource=allowed-keys
  note: Independent offline verifier (Node.js standard library): …
$ echo $?
0
```

The explicit-public-key form works too (public-key JSON file, or the 64-hex public key directly):

```console
$ node scripts/verify_proof.mjs examples/change-proof-verification/proof.json \
    --signature examples/change-proof-verification/proof.sig.json \
    --public-key examples/change-proof-verification/public-key.json --json
```

`--json` report (excerpt): `"ok": true`, `"mode": "signed-trusted"`, `"integrity": "valid"`,
`"hashMatches": true`, `"proofHash": "6211d0e8…ce636"`, `"signature": {"present": true, "valid": true,
"trusted": true, "keyId": "sha256:ccfeacc…fabe54", "trustSource": "explicit-public-key", …}`.

Integrity-only (no signature flags; exit 0 when the `proofHash` recomputes):

```console
$ node scripts/verify_proof.mjs examples/change-proof-verification/proof.json
Proof OK (integrity-only) - examples/change-proof-verification/proof.json
  integrity: valid | hashMatches: true
  proofHash: 6211d0e8ffec4370ced720fe7de79a1dedc3b886dded727d9591b0a79cbce636
  signature: none (integrity-only)
  …
```

A valid signature that is NOT trusted by the supplied trust root exits **1** (e.g. verify this fixture with a
different `--public-key`); see [`docs/VERIFY_PROOF.md`](../../docs/VERIFY_PROOF.md) for the trust rules and exit codes.

## Verify the same fixture with the Rust CLI (cross-implementation check)

The Node verifier is a separate implementation (JavaScript + `node:crypto`/OpenSSL) of the same rules that the
Rust CLI implements (`sha2` + `ed25519-dalek`). Both must accept this fixture. Build the CLI or use an already
built binary, then from the repository root:

```console
$ cargo build --release
$ ./target/release/atlas proof verify examples/change-proof-verification/proof.json \
    --signature examples/change-proof-verification/proof.sig.json \
    --public-key examples/change-proof-verification/public-key.json --json
```

Expected: exit `0`, report contains `"valid": true`, `"hashMatches": true`, `"signature": {"present": true,
"verified": true, "algorithm": "ed25519", "keyId": "sha256:ccfeacc…fabe54", …}`.

On Windows the equivalent is:

```powershell
.\target\release\atlas.exe proof verify examples\change-proof-verification\proof.json `
  --signature examples\change-proof-verification\proof.sig.json `
  --public-key examples\change-proof-verification\public-key.json --json
```

The Rust CLI's optional-signature verification only takes an explicit `--public-key`; the allowlist trust policy is
implemented by the Node verifier (`--allowed-keys`). For the integrity-only check, omit the signature flags:

```console
$ ./target/release/atlas proof verify examples/change-proof-verification/proof.json --json
```

(The Rust `atlas proof verify` also performs additional schema / semantic consistency checks; the Node verifier
intentionally checks only the canonical `proofHash`, the optional signature and the trust policy. Run both when
you want both properties.)

## Run the verifier self-test

```console
$ node scripts/test_verify_proof.mjs
```

It uses these fixtures (and temporary mutated copies only) and asserts the valid paths, tampering cases,
untrusted keys, `--require-signature`, usage errors and malformed trust configuration. It needs Node.js >= 18
only; no `cargo`, no Rust binary, no npm packages, no network. Expected final line: `PASS 281 assertions, 0 failed …`.

## Provenance

Generated with the real Rust tools on 2027-01-02 from a fresh temporary directory (never committed):

1. A tiny synthetic repository `change-proof-fixture-repo` with two JavaScript files forming an import cycle
   (`src/a.js` ↔ `src/b.js`) and `.autoatlas/quality.yaml` (`schemaVersion: "0.2"`, `profile: universal`).
2. A local fake Node agent (a throwaway script, not an LLM) rewrote `src/b.js` to `export function b() { return 42; }`.
   `atlas rewrite . --agent-cmd "<fake agent>" --id fixture-run --max-attempts 1 --json` recorded a real `run.json`
   with `status: passed` and real before/after `EvidenceSnapshot`s (one attempt: `BLOCKED` → `PASS`).
3. `atlas assess .` wrote the assessment artifacts the read-only proof projection needs.
4. `atlas proof . --run fixture-run --json --out examples/change-proof-verification/proof.json`.
5. `atlas proof keygen --out <temp>/fixture-test-key.json --public-out examples/change-proof-verification/public-key.json`
   — the private key file stayed in the temporary directory and is not part of the repository.
6. `atlas proof sign examples/change-proof-verification/proof.json --key <temp>/fixture-test-key.json --out examples/change-proof-verification/proof.sig.json`.
7. `allowed-keys.json` was assembled from the public-key JSON as
   `{"schema":"autoatlas.trusted_public_keys","schemaVersion":"1","keys":[<public-key JSON>]}`.

Only the four JSON files above (plus this README) are committed. No private key, no run artifacts, no absolute
paths and no user data are included: the proof contains only the synthetic fixture's summary and repo-relative
paths. The proof's `limitations[]` is the same fixed 10-string list as every Rust-generated proof.

If the fixtures are ever regenerated, the `proofHash`, `keyId`, sizes and the `FIX_PROOF_HASH` constant in
[`scripts/test_verify_proof.mjs`](../../scripts/test_verify_proof.mjs) and this README must be updated together.
