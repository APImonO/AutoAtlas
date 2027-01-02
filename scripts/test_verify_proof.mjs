#!/usr/bin/env node
// Self-test for the independent offline Change Proof verifier (scripts/verify_proof.mjs).
//
// Node.js standard library only (no npm packages, no Rust/cargo, no network).
// Run from anywhere:  node scripts/test_verify_proof.mjs
//
// It uses the committed, Rust-generated fixtures in examples/change-proof-verification/
// (proof.json, proof.sig.json, public-key.json, allowed-keys.json) and creates negative
// variants in a temporary directory. Prints PASS/FAIL per assertion and exits 0 only when
// every assertion passed.

import { spawnSync } from 'node:child_process';
import { generateKeyPairSync, sign as cryptoSign } from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import process from 'node:process';
import { fileURLToPath } from 'node:url';

import {
  SIGNATURE_DOMAIN,
  canonicalJson,
  computeProofHash,
  keyIdOf,
  signedMessage,
} from './verify_proof.mjs';

const NODE_MAJOR = Number(process.versions.node.split('.')[0]);
if (!Number.isFinite(NODE_MAJOR) || NODE_MAJOR < 18) {
  console.error(`test_verify_proof: Node.js >= 18 is required (found ${process.versions.node})`);
  process.exit(2);
}

const HERE = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(HERE, '..');
const VERIFIER = path.join(HERE, 'verify_proof.mjs');
const FIXTURE_DIR = path.join(ROOT, 'examples', 'change-proof-verification');
const FIX_PROOF = path.join(FIXTURE_DIR, 'proof.json');
const FIX_SIG = path.join(FIXTURE_DIR, 'proof.sig.json');
const FIX_PUB = path.join(FIXTURE_DIR, 'public-key.json');
const FIX_ALLOWED = path.join(FIXTURE_DIR, 'allowed-keys.json');

// The Rust `atlas proof` run recorded this proofHash in the fixture. If the fixture is ever
// regenerated this constant (and the README) must be updated; until then it is an
// independent cross-implementation check: Node's canonical recomputation must equal it.
const FIX_PROOF_HASH = '6211d0e8ffec4370ced720fe7de79a1dedc3b886dded727d9591b0a79cbce636';

// ---------------------------------------------------------------------------
// Tiny test harness
// ---------------------------------------------------------------------------

let passed = 0;
const failures = [];

function pass(label) {
  passed += 1;
  void label;
}

function ok(cond, label) {
  if (cond) {
    pass(label);
  } else {
    failures.push(label);
    console.error(`  FAIL: ${label}`);
  }
}

function eq(actual, expected, label) {
  if (actual === expected) {
    pass(label);
  } else {
    failures.push(label);
    console.error(`  FAIL: ${label}\n        expected: ${JSON.stringify(expected)}\n        actual:   ${JSON.stringify(actual)}`);
  }
}

function includes(haystack, needle, label) {
  const text = typeof haystack === 'string' ? haystack : JSON.stringify(haystack);
  ok(text.includes(needle), `${label} (expected to contain ${JSON.stringify(needle)}; got ${text.slice(0, 400)})`);
}

function section(title) {
  console.log(`\n# ${title}`);
}

function readJson(file) {
  return JSON.parse(fs.readFileSync(file, 'utf8').replace(/^\uFEFF/, ''));
}

function clone(value) {
  return JSON.parse(JSON.stringify(value));
}

function run(args) {
  const res = spawnSync(process.execPath, [VERIFIER, ...args], { encoding: 'utf8', cwd: ROOT });
  if (res.error) throw res.error;
  return { status: res.status, stdout: res.stdout || '', stderr: res.stderr || '' };
}

function runJson(args) {
  const res = run(args);
  let report = null;
  try {
    report = JSON.parse(res.stdout);
  } catch {
    report = null;
  }
  return { ...res, report };
}

function flipLastHex(s) {
  const last = s.endsWith('0') ? '1' : '0';
  return s.slice(0, -1) + last;
}

// ---------------------------------------------------------------------------
// Inputs
// ---------------------------------------------------------------------------

const fixtureProof = readJson(FIX_PROOF);
const fixtureSig = readJson(FIX_SIG);
const fixturePub = readJson(FIX_PUB);
const fixtureAllowed = readJson(FIX_ALLOWED);
const FIX_KID = keyIdOf(fixturePub.publicKey);

const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'autoatlas-verify-proof-test-'));
const writeTmp = (name, value) => {
  const file = path.join(tmp, name);
  if (typeof value === 'string') fs.writeFileSync(file, value);
  else fs.writeFileSync(file, JSON.stringify(value, null, 2) + '\n');
  return file;
};

let other; // { publicKeyHex, keyId, privateKey, publicKeyDoc }

try {
  // =========================================================================
  section('fixture sanity + canonical proofHash cross-check (Node vs Rust fixture)');
  // =========================================================================
  eq(fixtureProof.kind, 'autoatlas.change_proof', 'fixture kind');
  eq(fixtureProof.schemaVersion, '1', 'fixture schemaVersion');
  eq(fixtureSig.schema, 'autoatlas.change_proof_signature', 'fixture signature schema');
  eq(fixtureSig.algorithm, 'ed25519', 'fixture signature algorithm');
  eq(fixturePub.schema, 'autoatlas.ed25519_public_key', 'fixture public key schema');
  eq(fixtureAllowed.schema, 'autoatlas.trusted_public_keys', 'fixture allowed-keys schema');
  eq(fixtureProof.proofHash, FIX_PROOF_HASH, 'fixture proofHash equals the Rust-recorded constant');
  eq(
    computeProofHash(fixtureProof),
    FIX_PROOF_HASH,
    'Node canonical recomputation equals the Rust proofHash (different language/crypto stack)'
  );
  eq(fixtureSig.proofHash, FIX_PROOF_HASH, 'fixture signature is bound to that proofHash');
  eq(FIX_KID, fixturePub.keyId, 'fixture keyId = sha256:<hex of raw public key bytes>');
  eq(fixtureAllowed.keys[0].keyId, FIX_KID, 'allowed-keys lists the fixture keyId');
  eq(fixtureAllowed.keys[0].publicKey, fixturePub.publicKey, 'allowed-keys lists the fixture publicKey');
  eq(fixtureSig.publicKey, fixturePub.publicKey, 'fixture signature carries the fixture publicKey');
  eq(SIGNATURE_DOMAIN.length, 36, 'domain separator is 36 bytes (35 ASCII + NUL)');
  eq(SIGNATURE_DOMAIN[35], 0, 'domain separator ends with a NUL byte');
  eq(signedMessage(FIX_PROOF_HASH).length, 68, 'signed message is 36 + 32 = 68 bytes');
  eq(signedMessage(FIX_PROOF_HASH).toString('hex'), String(fixtureSig.message).toLowerCase(), 'signature.message == hex(domain || raw32(proofHash))');
  ok(!/privateKey/i.test(JSON.stringify(fixtureProof) + JSON.stringify(fixtureSig) + JSON.stringify(fixturePub) + JSON.stringify(fixtureAllowed)), 'no private key material is present in any fixture file');

  // canonical JSON unit checks (Rust canonical_json parity)
  eq(canonicalJson({ b: 1, a: true }), '{"a":true,"b":1}', 'canonical: keys sorted, compact');
  eq(canonicalJson([3, 1, { z: null, a: 'x\ny' }]), '[3,1,{"a":"x\\ny","z":null}]', 'canonical: array order kept, JSON.stringify escaping');
  const nonBmp = canonicalJson({ '😀': 1, '\uFF00': 2 });
  ok(nonBmp.startsWith('{"\uFF00":2,"😀":1}'), 'canonical: non-BMP keys sorted by UTF-8 byte order like Rust (not UTF-16)');
  eq(
    canonicalJson({ changes: { budget: { maxTotalSeconds: 1800 } } }),
    '{"changes":{"budget":{"maxTotalSeconds":1800.0}}}',
    'canonical: the single f64 field prints 1800.0 like serde_json/ryu'
  );
  let threw = false;
  try {
    canonicalJson({ x: 1.5 });
  } catch {
    threw = true;
  }
  ok(threw, 'canonical: a non-integer outside changes.budget.maxTotalSeconds is rejected explicitly');

  // =========================================================================
  section('integrity-only (no signature flags)');
  // =========================================================================
  {
    const r = runJson([FIX_PROOF, '--json']);
    eq(r.status, 0, 'integrity-only valid proof exits 0');
    ok(r.report !== null, 'integrity-only --json prints a JSON report');
    eq(r.report.ok, true, 'integrity-only ok=true');
    eq(r.report.mode, 'integrity-only', 'integrity-only mode');
    eq(r.report.integrity, 'valid', 'integrity-only integrity=valid');
    eq(r.report.hashMatches, true, 'integrity-only hashMatches=true');
    eq(r.report.proofHash, FIX_PROOF_HASH, 'integrity-only proofHash');
    eq(r.report.computedProofHash, FIX_PROOF_HASH, 'integrity-only computedProofHash');
    eq(r.report.signature, null, 'integrity-only signature=null');
    eq(r.report.trust, 'untrusted-integrity-only', 'integrity-only trust=untrusted-integrity-only (never a trust statement)');
    eq(r.report.errors.length, 0, 'integrity-only no errors');

    const h = run([FIX_PROOF]);
    eq(h.status, 0, 'integrity-only human output exits 0');
    ok(h.stdout.startsWith('Proof OK (integrity-only) - '), 'human integrity-only header');
    ok(h.stdout.includes('signature: none (integrity-only)'), 'human integrity-only says signature none');
    eq(h.stderr, '', 'human valid path prints nothing to stderr');
  }

  // =========================================================================
  section('signed + trusted: --allowed-keys / --public-key / both');
  // =========================================================================
  {
    const r = runJson([FIX_PROOF, '--signature', FIX_SIG, '--allowed-keys', FIX_ALLOWED, '--json']);
    eq(r.status, 0, 'allowed-keys: valid fixture exits 0');
    eq(r.report.ok, true, 'allowed-keys: ok=true');
    eq(r.report.mode, 'signed-trusted', 'allowed-keys: mode signed-trusted');
    eq(r.report.integrity, 'valid', 'allowed-keys: integrity valid');
    eq(r.report.hashMatches, true, 'allowed-keys: hashMatches true');
    eq(r.report.trust, 'allowed-keys', 'allowed-keys: trust policy reported');
    eq(r.report.signature.present, true, 'allowed-keys: signature.present');
    eq(r.report.signature.valid, true, 'allowed-keys: signature.valid');
    eq(r.report.signature.trusted, true, 'allowed-keys: signature.trusted');
    eq(r.report.signature.algorithm, 'ed25519', 'allowed-keys: signature.algorithm');
    eq(r.report.signature.keyId, FIX_KID, 'allowed-keys: signature.keyId');
    eq(r.report.signature.trustSource, 'allowed-keys', 'allowed-keys: trustSource');
    eq(r.report.signature.matchesProofHash, true, 'allowed-keys: matchesProofHash');
  }
  {
    const r = runJson([FIX_PROOF, '--signature', FIX_SIG, '--public-key', FIX_PUB, '--json']);
    eq(r.status, 0, 'explicit public-key file: exits 0');
    eq(r.report.ok, true, 'explicit public-key file: ok');
    eq(r.report.mode, 'signed-trusted', 'explicit public-key file: mode');
    eq(r.report.trust, 'explicit-public-key', 'explicit public-key file: trust policy');
    eq(r.report.signature.verified === undefined, true, 'explicit public-key file: no unrelated verified field');
    eq(r.report.signature.valid, true, 'explicit public-key file: valid');
    eq(r.report.signature.trusted, true, 'explicit public-key file: trusted');
    eq(r.report.signature.trustSource, 'explicit-public-key', 'explicit public-key file: trustSource');
  }
  {
    const r = runJson([FIX_PROOF, '--signature', FIX_SIG, '--public-key', fixturePub.publicKey, '--json']);
    eq(r.status, 0, 'explicit public-key 64hex: exits 0');
    eq(r.report.ok, true, 'explicit public-key 64hex: ok');
    eq(r.report.signature.trusted, true, 'explicit public-key 64hex: trusted');
    eq(r.report.signature.keyId, FIX_KID, 'explicit public-key 64hex: keyId');
  }
  {
    const r = runJson([FIX_PROOF, '--signature', FIX_SIG, '--public-key', fixturePub.publicKey.toUpperCase(), '--json']);
    eq(r.status, 0, 'explicit public-key uppercase 64hex is accepted: exits 0');
    eq(r.report.signature.trusted, true, 'uppercase 64hex: trusted');
  }
  {
    const r = runJson([FIX_PROOF, '--signature', FIX_SIG, '--public-key', FIX_PUB, '--allowed-keys', FIX_ALLOWED, '--json']);
    eq(r.status, 0, '--public-key + --allowed-keys (both satisfied): exits 0');
    eq(r.report.ok, true, 'both roots: ok');
    eq(r.report.trust, 'explicit-public-key+allowed-keys', 'both roots: trust policy');
    eq(r.report.signature.trustSource, 'explicit-public-key+allowed-keys', 'both roots: trustSource');
    eq(r.report.signature.trusted, true, 'both roots: trusted');
  }
  {
    const h = run([FIX_PROOF, '--signature', FIX_SIG, '--allowed-keys', FIX_ALLOWED]);
    eq(h.status, 0, 'signed human output exits 0');
    ok(h.stdout.startsWith('Proof OK (signed-trusted) - '), 'human signed header');
    ok(h.stdout.includes('signature: valid=true trusted=true keyId=sha256:'), 'human signed line reports valid/trusted/keyId');
    ok(h.stdout.includes('note: Independent offline verifier'), 'human signed output includes the note');
    eq(h.stderr, '', 'signed human valid path prints nothing to stderr');
  }

  // =========================================================================
  section('--require-signature');
  // =========================================================================
  {
    const r = runJson([FIX_PROOF, '--require-signature', '--allowed-keys', FIX_ALLOWED, '--json']);
    eq(r.status, 1, 'require-signature without --signature: exit 1');
    eq(r.report.ok, false, 'require-signature missing: ok=false');
    eq(r.report.integrity, 'valid', 'require-signature missing: integrity still valid');
    eq(r.report.signature, null, 'require-signature missing: signature null');
    eq(r.report.requiredSignature, true, 'require-signature missing: requiredSignature true');
    eq(r.report.mode, 'integrity-only', 'require-signature missing: mode integrity-only');
    ok(r.report.errors.some((e) => e.includes('required signature missing')), 'require-signature missing: explicit error');
  }
  {
    const r = runJson([FIX_PROOF, '--require-signature', '--allowed-keys', FIX_ALLOWED, '--signature', FIX_SIG, '--json']);
    eq(r.status, 0, 'require-signature with trusted signature: exit 0');
    eq(r.report.ok, true, 'require-signature satisfied: ok');
    eq(r.report.requiredSignature, true, 'require-signature satisfied: requiredSignature true');
    eq(r.report.mode, 'signed-trusted', 'require-signature satisfied: mode signed-trusted');
  }
  {
    const r = run([FIX_PROOF, '--require-signature', '--json']);
    eq(r.status, 2, 'require-signature without any trust root: usage exit 2');
    eq(r.stdout, '', 'require-signature without root: no stdout report');
    includes(r.stderr, '--require-signature requires a trust root', 'require-signature without root: stderr');
  }

  // =========================================================================
  section('usage errors -> exit 2, stderr only');
  // =========================================================================
  const usageCases = [
    [[FIX_PROOF, '--signature', FIX_SIG, '--json'], '--signature requires a trust root'],
    [[FIX_PROOF, '--public-key', FIX_PUB], '--public-key / --allowed-keys require --signature'],
    [[FIX_PROOF, '--allowed-keys', FIX_ALLOWED], '--public-key / --allowed-keys require --signature'],
    [[FIX_PROOF, '--bogus-flag'], 'unknown option'],
    [[FIX_PROOF, '--json', '--signature'], 'missing value for --signature'],
    [['--json'], 'missing <PROOF.json>'],
    [[FIX_PROOF, 'extra-positional.json'], 'unexpected extra argument'],
    [[path.join(tmp, 'does-not-exist.json'), '--json'], 'cannot read/parse proof'],
    [[FIX_PROOF, '--signature', path.join(tmp, 'missing.sig.json'), '--allowed-keys', FIX_ALLOWED, '--json'], 'cannot read/parse signature'],
    [[FIX_PROOF, '--signature', FIX_SIG, '--public-key', path.join(tmp, 'missing.pub.json'), '--json'], 'cannot read public key file'],
  ];
  for (const [args, needle] of usageCases) {
    const r = run(args);
    eq(r.status, 2, `usage error exit 2: ${needle}`);
    eq(r.stdout, '', `usage error prints no stdout report: ${needle}`);
    includes(r.stderr, needle, `usage error stderr names the problem: ${needle}`);
  }
  {
    const badProofJson = writeTmp('bad-proof.json', '{ not json');
    const r = run([badProofJson, '--json']);
    eq(r.status, 2, 'unparseable proof JSON: exit 2');
    eq(r.stdout, '', 'unparseable proof JSON: no stdout report');
    includes(r.stderr, 'cannot read/parse proof', 'unparseable proof JSON: stderr');
  }
  {
    const badSigJson = writeTmp('bad-sig.json', '{ not json');
    const r = run([FIX_PROOF, '--signature', badSigJson, '--allowed-keys', FIX_ALLOWED, '--json']);
    eq(r.status, 2, 'unparseable signature JSON: exit 2');
    eq(r.stdout, '', 'unparseable signature JSON: no stdout report');
    includes(r.stderr, 'cannot read/parse signature', 'unparseable signature JSON: stderr');
  }
  {
    const h = run(['--help']);
    eq(h.status, 0, '--help exits 0');
    includes(h.stdout, 'Usage: node scripts/verify_proof.mjs <PROOF.json>', '--help shows usage');
    includes(h.stdout, '--allowed-keys', '--help lists --allowed-keys');
    includes(h.stdout, '--require-signature', '--help lists --require-signature');
    includes(h.stdout, 'Exit codes:', '--help documents exit codes');
  }

  // =========================================================================
  section('integrity tampering -> exit 1');
  // =========================================================================
  {
    const t = clone(fixtureProof);
    t.outcome.verdict = 'PASS_WITH_ADVISORY';
    const file = writeTmp('tampered-body.json', t);
    const r = runJson([file, '--json']);
    eq(r.status, 1, 'tampered proof body (no reseal): exit 1');
    eq(r.report.ok, false, 'tampered proof body: ok=false');
    eq(r.report.integrity, 'invalid', 'tampered proof body: integrity invalid');
    eq(r.report.hashMatches, false, 'tampered proof body: hashMatches false');
    eq(r.report.computedProofHash !== FIX_PROOF_HASH, true, 'tampered proof body: computed hash differs');
    ok(r.report.errors.some((e) => e.includes('proofHash mismatch')), 'tampered proof body: mismatch error');

    const rs = runJson([file, '--signature', FIX_SIG, '--allowed-keys', FIX_ALLOWED, '--json']);
    eq(rs.status, 1, 'tampered proof body + signature: exit 1');
    eq(rs.report.ok, false, 'tampered proof body + signature: ok=false');
    eq(rs.report.integrity, 'invalid', 'tampered proof body + signature: integrity invalid');
    eq(rs.report.mode, 'signed-untrusted', 'tampered proof body + signature: overall mode is not signed-trusted');
  }
  {
    const t = clone(fixtureProof);
    t.proofHash = '0'.repeat(64);
    const r = runJson([writeTmp('tampered-hash.json', t), '--json']);
    eq(r.status, 1, 'tampered proofHash field: exit 1');
    eq(r.report.hashMatches, false, 'tampered proofHash field: hashMatches false');
    eq(r.report.proofHash, '0'.repeat(64), 'tampered proofHash field: stored hash reported');
    eq(r.report.computedProofHash, FIX_PROOF_HASH, 'tampered proofHash field: computed stays the Rust hash');
  }
  {
    const t = clone(fixtureProof);
    t.kind = 'not.a.change_proof';
    const r = runJson([writeTmp('tampered-kind.json', t), '--json']);
    eq(r.status, 1, 'wrong kind: exit 1');
    eq(r.report.integrity, 'invalid', 'wrong kind: integrity invalid');
    ok(r.report.errors.some((e) => e.includes('proof.kind')), 'wrong kind: kind error');
  }
  {
    const t = clone(fixtureProof);
    t.schemaVersion = '2';
    const r = runJson([writeTmp('tampered-schema.json', t), '--json']);
    eq(r.status, 1, 'wrong schemaVersion: exit 1');
    eq(r.report.integrity, 'invalid', 'wrong schemaVersion: integrity invalid');
  }
  {
    // Reseal: tamper the body AND recompute a valid proofHash. Self-integrity passes, but the
    // old signature is bound to the old proofHash -> the signature check must fail.
    const t = clone(fixtureProof);
    t.changes.changedFiles[0].path = 'src/a.js';
    t.proofHash = computeProofHash(t);
    ok(t.proofHash !== FIX_PROOF_HASH, 'resealed tampered proof really got a new proofHash');
    const file = writeTmp('resealed.json', t);
    const unsigned = runJson([file, '--json']);
    eq(unsigned.status, 0, 'resealed tampered proof without signature: integrity-only would pass (why signatures matter)');
    const r = runJson([file, '--signature', FIX_SIG, '--allowed-keys', FIX_ALLOWED, '--json']);
    eq(r.status, 1, 'resealed tampered proof + old signature: exit 1');
    eq(r.report.ok, false, 'resealed + old signature: ok=false');
    eq(r.report.integrity, 'valid', 'resealed + old signature: integrity valid (hash recomputed)');
    eq(r.report.hashMatches, true, 'resealed + old signature: hashMatches true');
    eq(r.report.signature.valid, false, 'resealed + old signature: signature.valid=false');
    eq(r.report.signature.trusted, false, 'resealed + old signature: signature.trusted=false');
    eq(r.report.signature.matchesProofHash, false, 'resealed + old signature: matchesProofHash=false');
    ok(r.report.errors.some((e) => e.includes('signature.proofHash')), 'resealed + old signature: binding error');
  }

  // =========================================================================
  section('signature tampering -> exit 1');
  // =========================================================================
  {
    const s = clone(fixtureSig);
    s.signature = flipLastHex(s.signature);
    const r = runJson([FIX_PROOF, '--signature', writeTmp('tampered-sig-bytes.json', s), '--allowed-keys', FIX_ALLOWED, '--json']);
    eq(r.status, 1, 'tampered signature bytes: exit 1');
    eq(r.report.integrity, 'valid', 'tampered signature bytes: integrity still valid');
    eq(r.report.signature.valid, false, 'tampered signature bytes: signature.valid=false');
    eq(r.report.signature.trusted, false, 'tampered signature bytes: signature.trusted=false');
    eq(r.report.mode, 'signed-untrusted', 'tampered signature bytes: mode signed-untrusted');
    ok(r.report.errors.some((e) => e.includes('ed25519 signature verification failed')), 'tampered signature bytes: Ed25519 failure error');
  }
  {
    const s = clone(fixtureSig);
    s.proofHash = '22'.repeat(32);
    const r = runJson([FIX_PROOF, '--signature', writeTmp('tampered-sig-hash.json', s), '--allowed-keys', FIX_ALLOWED, '--json']);
    eq(r.status, 1, 'tampered signature.proofHash: exit 1');
    eq(r.report.signature.valid, false, 'tampered signature.proofHash: valid=false');
    eq(r.report.signature.matchesProofHash, false, 'tampered signature.proofHash: matchesProofHash=false');
  }
  {
    const s = clone(fixtureSig);
    s.message = '00'.repeat(68);
    const r = runJson([FIX_PROOF, '--signature', writeTmp('tampered-sig-message.json', s), '--allowed-keys', FIX_ALLOWED, '--json']);
    eq(r.status, 1, 'tampered signature.message: exit 1');
    eq(r.report.signature.valid, false, 'tampered signature.message: valid=false');
    ok(r.report.errors.some((e) => e.includes('signature.message')), 'tampered signature.message: message error');
  }
  {
    const s = clone(fixtureSig);
    s.keyId = `sha256:${'33'.repeat(32)}`;
    const r = runJson([FIX_PROOF, '--signature', writeTmp('tampered-sig-keyid.json', s), '--allowed-keys', FIX_ALLOWED, '--json']);
    eq(r.status, 1, 'tampered signature.keyId: exit 1');
    eq(r.report.signature.valid, false, 'tampered signature.keyId: valid=false');
    ok(r.report.errors.some((e) => e.includes('keyId')), 'tampered signature.keyId: keyId error');
  }
  {
    const s = clone(fixtureSig);
    s.schema = 'something.else';
    const r = runJson([FIX_PROOF, '--signature', writeTmp('tampered-sig-schema.json', s), '--allowed-keys', FIX_ALLOWED, '--json']);
    eq(r.status, 1, 'tampered signature.schema: exit 1');
    eq(r.report.signature.valid, false, 'tampered signature.schema: valid=false');
  }
  {
    const s = clone(fixtureSig);
    s.signature = s.signature.slice(0, 100);
    const r = runJson([FIX_PROOF, '--signature', writeTmp('short-sig.json', s), '--allowed-keys', FIX_ALLOWED, '--json']);
    eq(r.status, 1, 'malformed signature hex (too short): exit 1');
    eq(r.report.signature.valid, false, 'malformed signature hex: valid=false');
  }
  {
    const s = writeTmp('sig-not-object.json', '[1,2,3]');
    const r = runJson([FIX_PROOF, '--signature', s, '--allowed-keys', FIX_ALLOWED, '--json']);
    eq(r.status, 1, 'signature JSON that is not an object: exit 1');
    eq(r.report.signature.valid, false, 'signature JSON non-object: valid=false');
  }
  {
    // JSON `null` in the signature file is a supplied-but-invalid signature, never "no signature".
    const s = writeTmp('sig-null.json', 'null');
    const r = runJson([FIX_PROOF, '--signature', s, '--allowed-keys', FIX_ALLOWED, '--json']);
    eq(r.status, 1, 'signature JSON null: exit 1');
    eq(r.report.ok, false, 'signature JSON null: ok=false');
    eq(r.report.signature.present, true, 'signature JSON null: signature block present');
    eq(r.report.signature.valid, false, 'signature JSON null: valid=false');
    eq(r.report.mode, 'signed-untrusted', 'signature JSON null: mode signed-untrusted');
  }
  {
    const h = run([FIX_PROOF, '--signature', writeTmp('tampered-sig-bytes-human.json', (() => { const s = clone(fixtureSig); s.signature = flipLastHex(s.signature); return s; })()), '--allowed-keys', FIX_ALLOWED]);
    eq(h.status, 1, 'tampered signature human mode: exit 1');
    ok(h.stdout.startsWith('Proof NOT VERIFIED (signed-untrusted) - '), 'human failure header names mode');
    ok(h.stdout.includes('signature: valid=false trusted=false'), 'human failure shows signature state');
    includes(h.stdout, 'ed25519 signature verification failed', 'human failure prints the reason');
  }

  // =========================================================================
  section('trust policy: wrong / untrusted keys (embedded key is never trusted)');
  // =========================================================================
  {
    const kp = generateKeyPairSync('ed25519');
    const spki = kp.publicKey.export({ type: 'spki', format: 'der' });
    const raw = Buffer.from(spki.subarray(spki.length - 32));
    const publicKeyHex = raw.toString('hex');
    const otherPubDoc = {
      schema: 'autoatlas.ed25519_public_key',
      schemaVersion: '1',
      algorithm: 'ed25519',
      publicKey: publicKeyHex,
      keyId: keyIdOf(publicKeyHex),
    };
    other = {
      publicKeyHex,
      keyId: otherPubDoc.keyId,
      privateKey: kp.privateKey,
      publicKeyDoc: otherPubDoc,
      pubFile: writeTmp('other-pub.json', otherPubDoc),
      allowedFile: writeTmp('other-allowed.json', {
        schema: 'autoatlas.trusted_public_keys',
        schemaVersion: '1',
        keys: [otherPubDoc],
      }),
    };
    ok(other.publicKeyHex !== fixturePub.publicKey, 'generated second key differs from the fixture key');

    // wrong explicit public key file -> exit 1, signature self-consistent but not trusted
    const r = runJson([FIX_PROOF, '--signature', FIX_SIG, '--public-key', other.pubFile, '--json']);
    eq(r.status, 1, 'wrong --public-key file: exit 1');
    eq(r.report.ok, false, 'wrong --public-key file: ok=false');
    eq(r.report.integrity, 'valid', 'wrong --public-key file: integrity still valid');
    eq(r.report.signature.valid, true, 'wrong --public-key file: signature is self-consistent under its embedded key');
    eq(r.report.signature.trusted, false, 'wrong --public-key file: NOT trusted');
    eq(r.report.signature.trustSource, 'none', 'wrong --public-key file: trustSource none');
    eq(r.report.mode, 'signed-untrusted', 'wrong --public-key file: mode signed-untrusted');
    ok(r.report.errors.some((e) => e.includes('does not match --public-key')), 'wrong --public-key file: untrusted error');

    // wrong explicit 64hex
    const rHex = runJson([FIX_PROOF, '--signature', FIX_SIG, '--public-key', other.publicKeyHex, '--json']);
    eq(rHex.status, 1, 'wrong --public-key 64hex: exit 1');
    eq(rHex.report.signature.valid, true, 'wrong --public-key 64hex: self-consistent');
    eq(rHex.report.signature.trusted, false, 'wrong --public-key 64hex: NOT trusted');

    // untrusted allowlist (only the other key is listed)
    const rAllow = runJson([FIX_PROOF, '--signature', FIX_SIG, '--allowed-keys', other.allowedFile, '--json']);
    eq(rAllow.status, 1, 'signer key not in --allowed-keys: exit 1 (untrusted)');
    eq(rAllow.report.ok, false, 'untrusted allowlist: ok=false');
    eq(rAllow.report.integrity, 'valid', 'untrusted allowlist: integrity valid');
    eq(rAllow.report.signature.valid, true, 'untrusted allowlist: signature self-consistent');
    eq(rAllow.report.signature.trusted, false, 'untrusted allowlist: trusted=false');
    eq(rAllow.report.mode, 'signed-untrusted', 'untrusted allowlist: mode signed-untrusted');
    eq(rAllow.report.trust, 'allowed-keys', 'untrusted allowlist: trust policy still reported');
    ok(rAllow.report.errors.some((e) => e.includes('not listed in --allowed-keys')), 'untrusted allowlist: explicit untrusted error');

    // AND semantics: correct explicit key + allowlist that lacks it -> untrusted
    const rAnd1 = runJson([FIX_PROOF, '--signature', FIX_SIG, '--allowed-keys', other.allowedFile, '--public-key', FIX_PUB, '--json']);
    eq(rAnd1.status, 1, 'AND: explicit key ok but allowlist lacks it -> exit 1');
    eq(rAnd1.report.signature.valid, true, 'AND (allowlist lacks): self-consistent');
    eq(rAnd1.report.signature.trusted, false, 'AND (allowlist lacks): untrusted');
    ok(rAnd1.report.errors.some((e) => e.includes('not listed in --allowed-keys')), 'AND (allowlist lacks): allowlist error');

    // AND semantics: correct allowlist but wrong explicit key -> untrusted
    const rAnd2 = runJson([FIX_PROOF, '--signature', FIX_SIG, '--allowed-keys', FIX_ALLOWED, '--public-key', other.pubFile, '--json']);
    eq(rAnd2.status, 1, 'AND: allowlist ok but explicit key mismatches -> exit 1');
    eq(rAnd2.report.signature.valid, true, 'AND (explicit mismatches): self-consistent');
    eq(rAnd2.report.signature.trusted, false, 'AND (explicit mismatches): untrusted');
    ok(rAnd2.report.errors.some((e) => e.includes('does not match --public-key')), 'AND (explicit mismatches): explicit key error');

    // signature file carrying another key's publicKey/keyId -> crypto fails under that key
    const sOther = clone(fixtureSig);
    sOther.publicKey = other.publicKeyHex;
    sOther.keyId = other.keyId;
    const rSwap = runJson([FIX_PROOF, '--signature', writeTmp('sig-claims-other.json', sOther), '--allowed-keys', FIX_ALLOWED, '--json']);
    eq(rSwap.status, 1, 'signature relabelled with another publicKey/keyId: exit 1');
    eq(rSwap.report.signature.valid, false, 'relabelled signature: valid=false');
    eq(rSwap.report.signature.trusted, false, 'relabelled signature: trusted=false');

    // attacker signs the real proofHash with their OWN key: cryptographically valid, but untrusted
    // under the fixture allowlist; it becomes trusted only if the caller adds that key to the allowlist.
    const msg = signedMessage(FIX_PROOF_HASH);
    const attackerSigBuf = cryptoSign(null, msg, other.privateKey);
    const attackerSigDoc = {
      schema: 'autoatlas.change_proof_signature',
      schemaVersion: '1',
      algorithm: 'ed25519',
      proofHash: FIX_PROOF_HASH,
      publicKey: other.publicKeyHex,
      keyId: other.keyId,
      signature: attackerSigBuf.toString('hex'),
      message: msg.toString('hex'),
      note: 'test-only attacker key signature',
    };
    const attackerSigFile = writeTmp('attacker-sig.json', attackerSigDoc);
    const rAtt1 = runJson([FIX_PROOF, '--signature', attackerSigFile, '--allowed-keys', FIX_ALLOWED, '--json']);
    eq(rAtt1.status, 1, 'signature by a non-allowlisted key: exit 1');
    eq(rAtt1.report.signature.valid, true, 'non-allowlisted signer: signature is cryptographically self-consistent');
    eq(rAtt1.report.signature.trusted, false, 'non-allowlisted signer: untrusted');
    eq(rAtt1.report.signature.keyId, other.keyId, 'non-allowlisted signer: keyId reported');
    ok(rAtt1.report.errors.some((e) => e.includes('not listed in --allowed-keys')), 'non-allowlisted signer: untrusted error');

    const rAtt2 = runJson([FIX_PROOF, '--signature', attackerSigFile, '--allowed-keys', other.allowedFile, '--json']);
    eq(rAtt2.status, 0, 'the same signature becomes trusted when the caller allowlists that key: exit 0');
    eq(rAtt2.report.signature.trusted, true, 'allowlisted other key: trusted');
    eq(rAtt2.report.mode, 'signed-trusted', 'allowlisted other key: signed-trusted');
    eq(rAtt2.report.trust, 'allowed-keys', 'allowlisted other key: trust policy');
  }

  // =========================================================================
  section('trust configuration errors -> exit 2 (fail closed)');
  // =========================================================================
  {
    const badConfigs = [
      ['allowed-not-json.json', '{ not json', 'not valid JSON'],
      ['allowed-wrong-schema.json', { schema: 'wrong', schemaVersion: '1', keys: [fixturePub] }, 'allowed-keys schema'],
      ['allowed-wrong-version.json', { schema: 'autoatlas.trusted_public_keys', schemaVersion: '2', keys: [fixturePub] }, 'allowed-keys schemaVersion'],
      ['allowed-empty.json', { schema: 'autoatlas.trusted_public_keys', schemaVersion: '1', keys: [] }, 'at least one public key'],
      ['allowed-not-array.json', { schema: 'autoatlas.trusted_public_keys', schemaVersion: '1', keys: {} }, 'keys must be an array'],
      ['allowed-entry-alg.json', { schema: 'autoatlas.trusted_public_keys', schemaVersion: '1', keys: [{ ...fixturePub, algorithm: 'rsa' }] }, 'algorithm'],
      ['allowed-entry-keyid.json', { schema: 'autoatlas.trusted_public_keys', schemaVersion: '1', keys: [{ ...fixturePub, keyId: `sha256:${'44'.repeat(32)}` }] }, 'keyId'],
      ['allowed-entry-pub.json', { schema: 'autoatlas.trusted_public_keys', schemaVersion: '1', keys: [{ ...fixturePub, publicKey: 'abcd' }] }, 'publicKey'],
      ['allowed-private-entry.json', { schema: 'autoatlas.trusted_public_keys', schemaVersion: '1', keys: [{ ...fixturePub, privateKey: 'aa'.repeat(32) }] }, 'privateKey'],
      ['allowed-string.json', 'just a string', 'allowed-keys'],
    ];
    for (const [name, value, needle] of badConfigs) {
      const f = writeTmp(name, value);
      const r = run([FIX_PROOF, '--signature', FIX_SIG, '--allowed-keys', f, '--json']);
      eq(r.status, 2, `bad allowed-keys config -> exit 2: ${name}`);
      eq(r.stdout, '', `bad allowed-keys config prints no report: ${name}`);
      includes(r.stderr, needle, `bad allowed-keys config stderr: ${name}`);
    }
    const privateKeyShaped = {
      schema: 'autoatlas.ed25519_private_key',
      schemaVersion: '1',
      algorithm: 'ed25519',
      privateKey: 'aa'.repeat(32),
      publicKey: fixturePub.publicKey,
      keyId: fixturePub.keyId,
    };
    const privFile = writeTmp('private-key-as-public.json', privateKeyShaped);
    let r = run([FIX_PROOF, '--signature', FIX_SIG, '--public-key', privFile, '--json']);
    eq(r.status, 2, 'private key JSON passed as --public-key: exit 2');
    eq(r.stdout, '', 'private key JSON as --public-key: no stdout report');
    includes(r.stderr, 'private key document', 'private key JSON as --public-key: clear stderr');

    r = run([FIX_PROOF, '--signature', FIX_SIG, '--allowed-keys', privFile, '--json']);
    eq(r.status, 2, 'private key JSON passed as --allowed-keys: exit 2');

    for (const [name, value] of [
      ['pub-not-json.json', '{ not json'],
      ['pub-bad-hex.json', { publicKey: 'zz' }],
      ['pub-keyid-mismatch.json', { ...fixturePub, keyId: `sha256:${'55'.repeat(32)}` }],
      ['pub-wrong-alg.json', { ...fixturePub, algorithm: 'rsa' }],
    ]) {
      const f = writeTmp(name, value);
      const rr = run([FIX_PROOF, '--signature', FIX_SIG, '--public-key', f, '--json']);
      eq(rr.status, 2, `bad --public-key config -> exit 2: ${name}`);
      eq(rr.stdout, '', `bad --public-key config prints no report: ${name}`);
      includes(rr.stderr, '--public-key', `bad --public-key config stderr: ${name}`);
    }
  }

  // =========================================================================
  section('accepted convenience formats');
  // =========================================================================
  {
    // bare array allowlist (documented as accepted) with strict entries
    const bareFile = writeTmp('bare-allowed.json', [fixturePub]);
    const r = runJson([FIX_PROOF, '--signature', FIX_SIG, '--allowed-keys', bareFile, '--json']);
    eq(r.status, 0, 'bare-array allowed-keys (same strict entries) accepted: exit 0');
    eq(r.report.signature.trusted, true, 'bare-array allowlist: trusted');
  }
  {
    // minimal public-key JSON {"publicKey": "<hex>"}
    const minimalFile = writeTmp('minimal-pub.json', { publicKey: fixturePub.publicKey });
    const r = runJson([FIX_PROOF, '--signature', FIX_SIG, '--public-key', minimalFile, '--json']);
    eq(r.status, 0, 'minimal {"publicKey": hex} accepted for --public-key: exit 0');
    eq(r.report.signature.trusted, true, 'minimal public key: trusted');
  }
  {
    // --flag=value form
    const r = runJson([FIX_PROOF, `--signature=${FIX_SIG}`, `--public-key=${FIX_PUB}`, '--json']);
    eq(r.status, 0, '--flag=value form works');
    eq(r.report.signature.trusted, true, '--flag=value trusted');
  }
} finally {
  try {
    fs.rmSync(tmp, { recursive: true, force: true });
  } catch {
    /* best-effort temp cleanup */
  }
}

// ---------------------------------------------------------------------------
// Summary
// ---------------------------------------------------------------------------

console.log('');
if (failures.length === 0) {
  console.log(`PASS ${passed} assertions, 0 failed — independent Change Proof verifier OK (fixture ${FIX_PROOF_HASH.slice(0, 12)}…)`);
  process.exitCode = 0;
} else {
  console.error(`FAIL ${failures.length} of ${passed + failures.length} assertions failed:`);
  for (const f of failures) console.error(`  - ${f}`);
  process.exitCode = 1;
}
