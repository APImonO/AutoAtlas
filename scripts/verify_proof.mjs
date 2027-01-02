#!/usr/bin/env node
// AutoAtlas Change Proof — independent offline verifier (Node.js >= 18, standard library only).
//
// This is a second implementation, in a different language and with a different crypto
// library (node:crypto / OpenSSL), of:
//   1. the canonical proofHash (sha256 over canonical JSON of the proof object without proofHash);
//   2. optional Ed25519 signature verification over the domain-separated proofHash;
//   3. a caller-supplied trust policy (--public-key and/or --allowed-keys).
//
// It deliberately does NOT import, execute or read any Rust artifact. It does not run the
// agent, any command or the repository. It does not re-verify the recorded facts and does
// not perform the full semantic consistency checks of `atlas proof verify`.
// The public key embedded in a signature file is NEVER trusted as identity: it is only used
// for the self-consistency check (`signature.valid`); trust comes only from --public-key /
// --allowed-keys (`signature.trusted`).
//
// Usage:
//   node scripts/verify_proof.mjs <PROOF.json> [--signature <SIG.json>]
//        [--public-key <PUB.json|64hex>] [--allowed-keys <KEYS.json>]
//        [--require-signature] [--json]
//
// Exit codes:
//   0  proofHash ok, and (when supplied or required) the Ed25519 signature is valid and trusted
//   1  integrity invalid / signature invalid / untrusted key / required signature missing
//   2  usage error, unreadable file, unparseable JSON, malformed trust configuration

import { createHash, createPublicKey, verify as cryptoVerify } from 'node:crypto';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import process from 'node:process';
import { fileURLToPath } from 'node:url';

export const VERIFIER_NAME = 'autoatlas-node-verify-proof';
export const VERIFIER_VERSION = '1';

export const PROOF_KIND = 'autoatlas.change_proof';
export const PROOF_SCHEMA_VERSION = '1';
export const PROOF_HASH_ALGORITHM = 'sha256(canonical-json(body without proofHash))';

export const SIGNATURE_SCHEMA = 'autoatlas.change_proof_signature';
export const SIGNATURE_SCHEMA_VERSION = '1';
export const PUBLIC_KEY_SCHEMA = 'autoatlas.ed25519_public_key';
export const PRIVATE_KEY_SCHEMA = 'autoatlas.ed25519_private_key';
export const ALLOWED_KEYS_SCHEMA = 'autoatlas.trusted_public_keys';
export const ED25519_ALGORITHM = 'ed25519';

// Domain separator: ASCII "autoatlas.change_proof.signature.v1" (35 bytes) + one NUL byte.
export const SIGNATURE_DOMAIN = Buffer.from('autoatlas.change_proof.signature.v1\0', 'binary');
if (SIGNATURE_DOMAIN.length !== 36) throw new Error('internal: SIGNATURE_DOMAIN must be 36 bytes');

const SHA256_RE = /^[0-9a-f]{64}$/;
const HEX64_RE = /^[0-9a-fA-F]{64}$/;
const HEX128_RE = /^[0-9a-fA-F]{128}$/;
const ED25519_SPKI_PREFIX = Buffer.from('302a300506032b6570032100', 'hex');

export const VERIFY_NOTE =
  'Independent offline verifier (Node.js standard library): checks the canonical proofHash, optionally an Ed25519 signature, and whether the signing key is allowed by the caller-supplied trust policy. It does not re-verify the recorded facts, run any agent/command, or access the repository. A valid trusted signature proves only possession of the signing key for this proofHash; identity, public-key distribution/trust, revocation, transparency logs and timestamps are not established by this tool.';

export const USAGE = `Usage: node scripts/verify_proof.mjs <PROOF.json> [options]

Independent offline verifier for AutoAtlas Change Proofs (Node.js >= 18, standard library only).
Recomputes the canonical proofHash and, when a signature is supplied, verifies the Ed25519
signature against a caller-supplied trust root (never the embedded key alone).

Arguments:
  <PROOF.json>                  Change Proof JSON to verify

Options:
  --signature <SIG.json>        Signature JSON produced by \`atlas proof sign\`
  --public-key <PUB.json|64hex> Explicit Ed25519 public key (trust root)
  --allowed-keys <KEYS.json>    Trusted-public-keys allowlist (schema autoatlas.trusted_public_keys)
  --require-signature           Require a valid signature from a trusted key
  --json                        Print a structured machine-readable report on stdout
  -h, --help                    Show this help and exit 0

Exit codes:
  0  proofHash ok, and (when supplied or required) signature valid AND trusted by the given trust root(s)
  1  integrity invalid / signature invalid / key untrusted / required signature missing
  2  usage error, unreadable file, unparseable JSON, or malformed key/allowlist configuration

Trust rules:
  * A signature is never trusted because of its embedded publicKey. Trust comes only from
    --public-key and/or --allowed-keys.
  * --signature needs at least one trust root; --require-signature needs at least one trust root.
  * --public-key and --allowed-keys given together are ANDed: the signing key must equal the
    explicit key AND be listed in the allowlist.
  * With no signature flags the run is integrity-only (exit 0 when the proofHash is valid).`;

class UsageError extends Error {}

function isPlainObject(v) {
  return v !== null && typeof v === 'object' && !Array.isArray(v);
}

function stripBom(text) {
  return text.charCodeAt(0) === 0xfeff ? text.slice(1) : text;
}

function sha256Hex(data) {
  return createHash('sha256').update(data).digest('hex');
}

/** keyId = "sha256:" + lowercase hex(sha256(32 raw public-key bytes)). */
export function keyIdOf(publicKeyHex) {
  const raw = Buffer.from(publicKeyHex, 'hex');
  if (raw.length !== 32) throw new Error('public key must be 64 hex characters (32 raw bytes)');
  return `sha256:${sha256Hex(raw)}`;
}

/** Normalize "sha256:<64 hex>" or bare "<64 hex>" (case-insensitive) to "sha256:<lower hex>". */
function normalizeKeyId(s) {
  if (typeof s !== 'string') return null;
  const raw = s.startsWith('sha256:') ? s.slice('sha256:'.length) : s;
  const lower = raw.toLowerCase();
  return SHA256_RE.test(lower) ? `sha256:${lower}` : null;
}

function compareUtf8Keys(a, b) {
  // Rust's String ordering is UTF-8 byte order. JS default sort() is UTF-16 code-unit
  // order, which differs for astral characters, so compare UTF-8 bytes explicitly.
  return Buffer.compare(Buffer.from(a, 'utf8'), Buffer.from(b, 'utf8'));
}

// ---------------------------------------------------------------------------
// Canonical JSON + proofHash
// ---------------------------------------------------------------------------

// The Change Proof schema has exactly one f64 field: changes.budget.maxTotalSeconds
// (all other numbers are integers). serde_json/ryu prints integer-valued f64 as
// e.g. "1800.0"; JavaScript's JSON.parse turns that into 1800 and String(1800) is
// "1800", so the float path needs explicit formatting to match Rust's canonical JSON.
const FLOAT_NUMBER_PATHS = new Set(['changes.budget.maxTotalSeconds']);

function canonicalNumber(n, pathLabel) {
  if (!Number.isFinite(n)) {
    throw new Error(`non-finite number at ${pathLabel || '<root>'} cannot be canonicalized`);
  }
  if (FLOAT_NUMBER_PATHS.has(pathLabel)) {
    if (Object.is(n, -0)) return '-0.0';
    if (Number.isInteger(n)) {
      if (Math.abs(n) < 1e21) return `${n}.0`;
      throw new Error(`float at ${pathLabel} is too large to format like serde_json`);
    }
    const abs = Math.abs(n);
    if (abs >= 1e21 || abs < 1e-6) {
      throw new Error(`float at ${pathLabel} is outside the decimal range supported by this canonicalizer`);
    }
    return String(n);
  }
  if (!Number.isInteger(n)) {
    throw new Error(
      `unsupported non-integer number at ${pathLabel || '<root>'}: schema v1 only allows a float at changes.budget.maxTotalSeconds`
    );
  }
  if (!Number.isSafeInteger(n)) {
    throw new Error(`integer at ${pathLabel || '<root>'} is outside the JavaScript safe-integer range`);
  }
  return String(n);
}

function canonicalize(value, pathLabel) {
  if (value === null) return 'null';
  const t = typeof value;
  if (t === 'boolean') return value ? 'true' : 'false';
  if (t === 'number') return canonicalNumber(value, pathLabel);
  if (t === 'string') return JSON.stringify(value);
  if (Array.isArray(value)) {
    const parts = value.map((item, i) => canonicalize(item, `${pathLabel}[${i}]`));
    return `[${parts.join(',')}]`;
  }
  if (t === 'object') {
    const keys = Object.keys(value).sort(compareUtf8Keys);
    const parts = keys.map((k) => `${JSON.stringify(k)}:${canonicalize(value[k], pathLabel ? `${pathLabel}.${k}` : k)}`);
    return `{${parts.join(',')}}`;
  }
  throw new Error(`unsupported JSON value at ${pathLabel || '<root>'}: ${t}`);
}

/**
 * Canonical JSON identical to Rust `autoatlas::proof::canonical_json` for proof-schema v1
 * bodies: object keys recursively sorted by UTF-8 byte order, no whitespace, arrays keep
 * their order, JSON.stringify-style string escaping, integers printed plainly, and the single
 * f64 field (changes.budget.maxTotalSeconds) printed like serde_json/ryu ("1800.0").
 * Throws on numbers outside the supported schema (non-integers elsewhere, unsafe integers,
 * NaN/Infinity, exotic float magnitudes).
 */
export function canonicalJson(value) {
  return canonicalize(value, '');
}

/** Recompute the Change Proof hash: sha256(canonical JSON of the top-level object without proofHash). */
export function computeProofHash(proofValue) {
  if (!isPlainObject(proofValue)) throw new Error('proof must be a JSON object');
  const body = { ...proofValue };
  delete body.proofHash;
  return sha256Hex(Buffer.from(canonicalJson(body), 'utf8'));
}

// ---------------------------------------------------------------------------
// Signature helpers
// ---------------------------------------------------------------------------

/** The exact signed message: SIGNATURE_DOMAIN (36 bytes incl. NUL) || raw32(proofHash) = 68 bytes. */
export function signedMessage(proofHashHex) {
  if (typeof proofHashHex !== 'string' || !SHA256_RE.test(proofHashHex)) {
    throw new Error('proofHash must be a 64-character lowercase hex sha256');
  }
  return Buffer.concat([SIGNATURE_DOMAIN, Buffer.from(proofHashHex, 'hex')]);
}

function ed25519KeyObject(rawPublicKey) {
  const spki = Buffer.concat([ED25519_SPKI_PREFIX, rawPublicKey]);
  return createPublicKey({ key: spki, format: 'der', type: 'spki' });
}

/** Ed25519 verification with node:crypto (OpenSSL). Returns true/false. Throws only on bad key material. */
export function verifyEd25519(message, signatureBuf, publicKeyHex) {
  const raw = Buffer.from(publicKeyHex, 'hex');
  if (raw.length !== 32) throw new Error('public key must be 64 hex characters (32 raw bytes)');
  const keyObject = ed25519KeyObject(raw);
  return cryptoVerify(null, message, keyObject, signatureBuf);
}

// ---------------------------------------------------------------------------
// Trust configuration loaders (all failures here are exit 2: bad/unreadable config)
// ---------------------------------------------------------------------------

/** Parse a public-key JSON value: keygen's autoatlas.ed25519_public_key or minimal {"publicKey": ...}. */
export function parsePublicKeyJson(value) {
  if (!isPlainObject(value)) throw new Error('public key JSON must be an object');
  if (Object.prototype.hasOwnProperty.call(value, 'privateKey') || value.schema === PRIVATE_KEY_SCHEMA) {
    throw new Error(
      'a private key document was passed as a public key; pass only the public key JSON (publicKey hex) or the 64-hex public key'
    );
  }
  if (value.schema !== undefined && value.schema !== PUBLIC_KEY_SCHEMA) {
    throw new Error(`public key JSON schema is ${JSON.stringify(value.schema)}, expected "${PUBLIC_KEY_SCHEMA}"`);
  }
  if (value.schemaVersion !== undefined && value.schemaVersion !== '1') {
    throw new Error(`public key JSON schemaVersion is ${JSON.stringify(value.schemaVersion)}, expected "1"`);
  }
  if (value.algorithm !== undefined && value.algorithm !== ED25519_ALGORITHM) {
    throw new Error(`public key algorithm is ${JSON.stringify(value.algorithm)}, expected "${ED25519_ALGORITHM}"`);
  }
  if (typeof value.publicKey !== 'string' || !HEX64_RE.test(value.publicKey)) {
    throw new Error('publicKey must be 64 hex characters (32 raw bytes)');
  }
  const publicKey = value.publicKey.toLowerCase();
  const keyId = keyIdOf(publicKey);
  if (value.keyId !== undefined) {
    const norm = normalizeKeyId(value.keyId);
    if (norm !== keyId) {
      throw new Error(`public key JSON keyId (${JSON.stringify(value.keyId)}) does not match sha256 of its publicKey (${keyId})`);
    }
  }
  return { publicKey, keyId };
}

/** Load --public-key value: either 64 hex directly, or a path to a public-key JSON file. */
export function loadPublicKeyArg(arg) {
  const s = String(arg).trim();
  if (HEX64_RE.test(s)) {
    const publicKey = s.toLowerCase();
    return { publicKey, keyId: keyIdOf(publicKey) };
  }
  let text;
  try {
    text = readFileSync(s, 'utf8');
  } catch (err) {
    throw new Error(`cannot read public key file ${JSON.stringify(s)}: ${err.code || err.message}`);
  }
  let value;
  try {
    value = JSON.parse(stripBom(text));
  } catch (err) {
    throw new Error(`public key file ${JSON.stringify(s)} is not valid JSON: ${err.message}`);
  }
  return parsePublicKeyJson(value);
}

/**
 * Parse an --allowed-keys value: standard object
 *   {"schema":"autoatlas.trusted_public_keys","schemaVersion":"1","keys":[<public key entry>, ...]}
 * A bare non-empty array of the same strict entries is also accepted.
 * Returns a Map keyId -> lowercase publicKey hex.
 */
export function parseAllowedKeys(value) {
  let list;
  if (Array.isArray(value)) {
    list = value;
  } else if (isPlainObject(value)) {
    if (value.schema !== ALLOWED_KEYS_SCHEMA) {
      throw new Error(`allowed-keys schema is ${JSON.stringify(value.schema)}, expected "${ALLOWED_KEYS_SCHEMA}"`);
    }
    if (value.schemaVersion !== '1') {
      throw new Error(`allowed-keys schemaVersion is ${JSON.stringify(value.schemaVersion)}, expected "1"`);
    }
    if (!Array.isArray(value.keys)) throw new Error('allowed-keys.keys must be an array');
    list = value.keys;
  } else {
    throw new Error('allowed-keys JSON must be an object with "keys" or an array of public keys');
  }
  if (list.length === 0) throw new Error('allowed-keys must list at least one public key');
  const map = new Map();
  list.forEach((entry, i) => {
    if (!isPlainObject(entry)) throw new Error(`allowed-keys[${i}] must be an object`);
    if (Object.prototype.hasOwnProperty.call(entry, 'privateKey')) {
      throw new Error(`allowed-keys[${i}] contains a privateKey field; only public keys may be listed`);
    }
    if (entry.schema !== PUBLIC_KEY_SCHEMA) {
      throw new Error(`allowed-keys[${i}].schema is ${JSON.stringify(entry.schema)}, expected "${PUBLIC_KEY_SCHEMA}"`);
    }
    if (entry.schemaVersion !== '1') {
      throw new Error(`allowed-keys[${i}].schemaVersion is ${JSON.stringify(entry.schemaVersion)}, expected "1"`);
    }
    if (entry.algorithm !== ED25519_ALGORITHM) {
      throw new Error(`allowed-keys[${i}].algorithm is ${JSON.stringify(entry.algorithm)}, expected "${ED25519_ALGORITHM}"`);
    }
    if (typeof entry.publicKey !== 'string' || !HEX64_RE.test(entry.publicKey)) {
      throw new Error(`allowed-keys[${i}].publicKey must be 64 hex characters (32 raw bytes)`);
    }
    const pk = entry.publicKey.toLowerCase();
    const expected = keyIdOf(pk);
    if (entry.keyId !== expected) {
      throw new Error(`allowed-keys[${i}].keyId (${JSON.stringify(entry.keyId)}) does not match sha256 of its publicKey (${expected})`);
    }
    if (map.has(expected)) throw new Error(`allowed-keys lists duplicate keyId ${expected}`);
    map.set(expected, pk);
  });
  return map;
}

export function loadAllowedKeysFile(file) {
  let text;
  try {
    text = readFileSync(file, 'utf8');
  } catch (err) {
    throw new Error(`cannot read allowed-keys file ${JSON.stringify(file)}: ${err.code || err.message}`);
  }
  let value;
  try {
    value = JSON.parse(stripBom(text));
  } catch (err) {
    throw new Error(`allowed-keys file ${JSON.stringify(file)} is not valid JSON: ${err.message}`);
  }
  return parseAllowedKeys(value);
}

// ---------------------------------------------------------------------------
// Evaluation
// ---------------------------------------------------------------------------

export function evaluateIntegrity(proofValue) {
  const errors = [];
  let proofHash = null;
  let computedProofHash = null;
  let hashMatches = false;

  if (!isPlainObject(proofValue)) {
    return {
      errors: ['proof is not a JSON object'],
      proofHash: null,
      computedProofHash: null,
      hashMatches: false,
      valid: false,
    };
  }

  if (proofValue.kind !== PROOF_KIND) {
    errors.push(`proof.kind is ${JSON.stringify(proofValue.kind)}, expected "${PROOF_KIND}"`);
  }
  if (proofValue.schemaVersion !== PROOF_SCHEMA_VERSION) {
    errors.push(`proof.schemaVersion is ${JSON.stringify(proofValue.schemaVersion)}, expected "${PROOF_SCHEMA_VERSION}"`);
  }
  // hashAlgorithm is informational; check it only when present (missing is tolerated, mismatch is not).
  if (Object.prototype.hasOwnProperty.call(proofValue, 'hashAlgorithm') && proofValue.hashAlgorithm !== PROOF_HASH_ALGORITHM) {
    errors.push(`proof.hashAlgorithm is ${JSON.stringify(proofValue.hashAlgorithm)}, expected "${PROOF_HASH_ALGORITHM}"`);
  }

  if (typeof proofValue.proofHash === 'string') proofHash = proofValue.proofHash;
  else errors.push('proofHash is missing or not a string');
  const storedFormatOK = proofHash !== null && SHA256_RE.test(proofHash);
  if (proofHash !== null && !storedFormatOK) {
    errors.push('proofHash is not a 64-character lowercase hex sha256');
  }

  try {
    computedProofHash = computeProofHash(proofValue);
  } catch (err) {
    errors.push(`cannot compute the canonical proofHash: ${err.message}`);
  }
  if (computedProofHash !== null) {
    if (storedFormatOK) {
      hashMatches = computedProofHash === proofHash;
      if (!hashMatches) {
        errors.push(
          `proofHash mismatch: stored ${proofHash}, computed ${computedProofHash} over the canonical body without proofHash (the proof body was modified or proofHash was not computed over the canonical body)`
        );
      }
    }
  }

  return {
    errors,
    proofHash,
    computedProofHash,
    hashMatches,
    valid: errors.length === 0,
  };
}

/**
 * Evaluate a signature document.
 *   valid   = the signature document is well formed, bound to this proofHash, and the Ed25519
 *             signature verifies under the publicKey embedded in the signature file
 *             (self-consistency only; NOT trust).
 *   trusted = valid AND the embedded key is permitted by every supplied trust root:
 *             --public-key (key must equal it) and/or --allowed-keys (key must be listed).
 *             The embedded key alone never makes a signature trusted.
 */
export function evaluateSignature(sigValue, proofHash, explicitKey, allowedMap) {
  const errors = [];
  const out = {
    present: true,
    valid: false,
    trusted: false,
    algorithm: ED25519_ALGORITHM,
    keyId: null,
    publicKey: null,
    proofHash: null,
    matchesProofHash: null,
    trustSource: 'none',
    source: 'signature-file',
    errors,
  };

  if (!isPlainObject(sigValue)) {
    errors.push('signature JSON is not a JSON object');
    return out;
  }
  if (sigValue.schema !== SIGNATURE_SCHEMA) {
    errors.push(`signature.schema is ${JSON.stringify(sigValue.schema)}, expected "${SIGNATURE_SCHEMA}"`);
  }
  if (sigValue.schemaVersion !== SIGNATURE_SCHEMA_VERSION) {
    errors.push(`signature.schemaVersion is ${JSON.stringify(sigValue.schemaVersion)}, expected "${SIGNATURE_SCHEMA_VERSION}"`);
  }
  if (sigValue.algorithm !== ED25519_ALGORITHM) {
    errors.push(`signature.algorithm is ${JSON.stringify(sigValue.algorithm)}, expected "${ED25519_ALGORITHM}"`);
  }

  const sigProofHash = sigValue.proofHash;
  if (typeof sigProofHash === 'string') out.proofHash = sigProofHash;
  const sigProofHashOK = typeof sigProofHash === 'string' && SHA256_RE.test(sigProofHash);
  if (!sigProofHashOK) errors.push('signature.proofHash is not a 64-character lowercase hex sha256');

  if (typeof proofHash === 'string') {
    const m = sigProofHashOK && sigProofHash === proofHash;
    out.matchesProofHash = m;
    if (!m) {
      errors.push(
        `signature.proofHash (${JSON.stringify(sigProofHash)}) does not match the proof's proofHash (${proofHash})`
      );
    }
  } else {
    out.matchesProofHash = false;
    errors.push('the proof has no valid proofHash to bind the signature to');
  }

  const pubRaw =
    typeof sigValue.publicKey === 'string' && HEX64_RE.test(sigValue.publicKey) ? sigValue.publicKey.toLowerCase() : null;
  if (pubRaw === null) errors.push('signature.publicKey must be 64 hex characters (32 raw bytes)');
  else out.publicKey = pubRaw;
  let embeddedKeyId = null;
  if (pubRaw !== null) {
    embeddedKeyId = keyIdOf(pubRaw);
    out.keyId = embeddedKeyId;
  }

  if (typeof sigValue.keyId !== 'string' || normalizeKeyId(sigValue.keyId) === null) {
    errors.push('signature.keyId is missing or not `sha256:<64 hex>` (or 64 hex)');
  } else if (embeddedKeyId !== null && normalizeKeyId(sigValue.keyId) !== embeddedKeyId) {
    errors.push(
      `signature.keyId (${sigValue.keyId}) does not match sha256 of signature.publicKey (${embeddedKeyId})`
    );
  }

  let sigBuf = null;
  if (typeof sigValue.signature === 'string' && HEX128_RE.test(sigValue.signature)) {
    sigBuf = Buffer.from(sigValue.signature, 'hex');
  } else {
    errors.push('signature.signature must be 128 hex characters (64 raw bytes)');
  }

  let msgBuf = null;
  if (sigProofHashOK) {
    try {
      msgBuf = signedMessage(sigProofHash);
    } catch (err) {
      errors.push(`cannot build the signed message: ${err.message}`);
    }
  }
  if (Object.prototype.hasOwnProperty.call(sigValue, 'message') && sigValue.message !== undefined) {
    const expectedHex = msgBuf === null ? null : msgBuf.toString('hex');
    if (typeof sigValue.message !== 'string' || expectedHex === null || sigValue.message.toLowerCase() !== expectedHex) {
      errors.push('signature.message does not equal the domain-separated message for signature.proofHash');
    }
  }

  // Cryptographically check the signature under the key the signature itself carries.
  // This is self-consistency only; it does not establish trust.
  if (pubRaw !== null && sigBuf !== null && msgBuf !== null) {
    try {
      if (!verifyEd25519(msgBuf, sigBuf, pubRaw)) {
        errors.push('ed25519 signature verification failed under the publicKey embedded in the signature file');
      }
    } catch (err) {
      errors.push(`ed25519 verification error: ${err.message}`);
    }
  }

  out.valid = errors.length === 0;

  // Trust policy: an embedded key is never enough; only the caller-supplied roots count.
  let explicitOK = true;
  let allowedOK = true;
  const sources = [];
  if (explicitKey) {
    explicitOK =
      out.valid && pubRaw !== null && embeddedKeyId === explicitKey.keyId && pubRaw === explicitKey.publicKey;
    if (explicitOK) sources.push('explicit-public-key');
  }
  if (allowedMap) {
    allowedOK =
      out.valid &&
      embeddedKeyId !== null &&
      allowedMap.has(embeddedKeyId) &&
      allowedMap.get(embeddedKeyId) === pubRaw;
    if (allowedOK) sources.push('allowed-keys');
  }
  out.trusted = out.valid && explicitOK && allowedOK;
  out.trustSource = out.trusted ? sources.join('+') : 'none';
  if (out.valid && explicitKey && !explicitOK) {
    errors.push(
      `signature is cryptographically valid under its embedded publicKey (${out.keyId}) but that key does not match --public-key (untrusted)`
    );
  }
  if (out.valid && allowedMap && !allowedOK) {
    errors.push(
      `signature is cryptographically valid under its embedded publicKey (${out.keyId}) but that key is not listed in --allowed-keys (untrusted)`
    );
  }
  return out;
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

export function parseArgs(argv) {
  const opts = {
    proof: null,
    signature: null,
    publicKey: null,
    allowedKeys: null,
    requireSignature: false,
    json: false,
    help: false,
  };
  const setValue = (flag, current, value) => {
    if (value === undefined || value === null || value === '') throw new UsageError(`missing value for ${flag}`);
    if (current !== null) throw new UsageError(`${flag} was given more than once`);
    return value;
  };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === '-h' || a === '--help') {
      opts.help = true;
      continue;
    }
    if (a === '--json') {
      opts.json = true;
      continue;
    }
    if (a === '--require-signature') {
      opts.requireSignature = true;
      continue;
    }
    if (a === '--signature' || a === '--public-key' || a === '--allowed-keys') {
      const value = argv[i + 1];
      if (value === undefined) throw new UsageError(`missing value for ${a}`);
      i += 1;
      if (a === '--signature') opts.signature = setValue(a, opts.signature, value);
      else if (a === '--public-key') opts.publicKey = setValue(a, opts.publicKey, value);
      else opts.allowedKeys = setValue(a, opts.allowedKeys, value);
      continue;
    }
    if (a.startsWith('--') && a.includes('=')) {
      const eq = a.indexOf('=');
      const flag = a.slice(0, eq);
      const value = a.slice(eq + 1);
      if (flag === '--signature') opts.signature = setValue(flag, opts.signature, value);
      else if (flag === '--public-key') opts.publicKey = setValue(flag, opts.publicKey, value);
      else if (flag === '--allowed-keys') opts.allowedKeys = setValue(flag, opts.allowedKeys, value);
      else throw new UsageError(`unknown option: ${flag}`);
      continue;
    }
    if (a.startsWith('-') && a !== '-') throw new UsageError(`unknown option: ${a}`);
    if (opts.proof !== null) throw new UsageError(`unexpected extra argument: ${a}`);
    opts.proof = a;
  }
  if (opts.help) return opts;
  if (opts.proof === null) throw new UsageError('missing <PROOF.json> argument');

  // Trust-model argument rules (all usage errors -> exit 2).
  const hasTrustRoot = opts.publicKey !== null || opts.allowedKeys !== null;
  if (opts.signature !== null && !hasTrustRoot) {
    throw new UsageError(
      '--signature requires a trust root: pass --public-key and/or --allowed-keys (the publicKey embedded in the signature file is not trusted as identity)'
    );
  }
  if (opts.requireSignature && !hasTrustRoot) {
    throw new UsageError('--require-signature requires a trust root: pass --public-key and/or --allowed-keys');
  }
  if (hasTrustRoot && opts.signature === null && !opts.requireSignature) {
    throw new UsageError('--public-key / --allowed-keys require --signature (or --require-signature)');
  }
  return opts;
}

function buildReport({ integrity, signature, requiredSignature, trustPolicy }) {
  const errors = [...integrity.errors];
  let ok;
  let mode;
  if (signature) {
    ok = integrity.valid && signature.valid && signature.trusted;
    // "signed-trusted" is reserved for the complete OK result: integrity valid AND
    // signature valid AND key trusted. A present but invalid/untrusted signature, or a
    // tampered proof next to an otherwise self-consistent signature, is signed-untrusted;
    // inspect signature.valid / signature.trusted / integrity / errors for the detail.
    mode = ok ? 'signed-trusted' : 'signed-untrusted';
    errors.push(...signature.errors.map((e) => `signature: ${e}`));
  } else if (requiredSignature) {
    ok = false;
    mode = 'integrity-only';
    errors.push('required signature missing: --require-signature was set but no --signature file was supplied');
  } else {
    ok = integrity.valid;
    mode = 'integrity-only';
  }
  return {
    ok,
    verifier: VERIFIER_NAME,
    verifierVersion: VERIFIER_VERSION,
    mode,
    integrity: integrity.valid ? 'valid' : 'invalid',
    hashMatches: integrity.hashMatches,
    proofHash: integrity.proofHash,
    computedProofHash: integrity.computedProofHash,
    requiredSignature: !!requiredSignature,
    trust: trustPolicy,
    signature: signature ?? null,
    errors,
    note: VERIFY_NOTE,
  };
}

/** Pure evaluation entry (also used by tests): proofValue/sigValue are parsed JSON values. */
export function evaluate({ proofValue, sigValue, explicitKey, allowedMap, requireSignature, signatureSupplied }) {
  const integrity = evaluateIntegrity(proofValue);
  const trustPolicy =
    [explicitKey ? 'explicit-public-key' : null, allowedMap ? 'allowed-keys' : null].filter(Boolean).join('+') ||
    'untrusted-integrity-only';
  let signature = null;
  // A --signature file whose JSON content is literally `null` must still count as a supplied
  // (and invalid) signature, so callers pass signatureSupplied explicitly; fall back to the
  // value only for direct library callers that omit it.
  const supplied = signatureSupplied === undefined ? sigValue !== null && sigValue !== undefined : !!signatureSupplied;
  if (supplied) {
    signature = evaluateSignature(sigValue, typeof integrity.proofHash === 'string' ? integrity.proofHash : null, explicitKey, allowedMap);
  }
  const report = buildReport({ integrity, signature, requiredSignature: !!requireSignature, trustPolicy });
  return report;
}

export function renderHuman(report, proofPath) {
  const lines = [];
  lines.push(`${report.ok ? 'Proof OK' : 'Proof NOT VERIFIED'} (${report.mode}) - ${proofPath}`);
  lines.push(`  integrity: ${report.integrity} | hashMatches: ${report.hashMatches}`);
  if (typeof report.proofHash === 'string') lines.push(`  proofHash: ${report.proofHash}`);
  if (report.signature) {
    const keyId = report.signature.keyId === null ? 'unknown' : report.signature.keyId;
    lines.push(
      `  signature: valid=${report.signature.valid} trusted=${report.signature.trusted} keyId=${keyId} trustSource=${report.signature.trustSource}`
    );
  } else {
    lines.push('  signature: none (integrity-only)');
  }
  for (const err of report.errors) lines.push(`  - ${err}`);
  lines.push(`  note: ${report.note}`);
  return lines.join('\n') + '\n';
}

/**
 * Run the CLI with argv (without node/script). Returns the exit code; output goes to stdout/stderr.
 * Exit 2 cases (usage/config/unreadable/unparseable input) print only to stderr and no JSON report.
 */
export function runCli(argv) {
  let opts;
  try {
    opts = parseArgs(argv);
  } catch (err) {
    console.error(`verify_proof: error: ${err.message}`);
    console.error('Run with --help for usage.');
    return 2;
  }
  if (opts.help) {
    console.log(USAGE);
    return 0;
  }

  let proofValue;
  try {
    proofValue = JSON.parse(stripBom(readFileSync(opts.proof, 'utf8')));
  } catch (err) {
    console.error(`verify_proof: error: cannot read/parse proof ${JSON.stringify(opts.proof)}: ${err.message}`);
    return 2;
  }

  let sigValue = null;
  if (opts.signature !== null) {
    try {
      sigValue = JSON.parse(stripBom(readFileSync(opts.signature, 'utf8')));
    } catch (err) {
      console.error(`verify_proof: error: cannot read/parse signature ${JSON.stringify(opts.signature)}: ${err.message}`);
      return 2;
    }
  }

  let explicitKey = null;
  if (opts.publicKey !== null) {
    try {
      explicitKey = loadPublicKeyArg(opts.publicKey);
    } catch (err) {
      console.error(`verify_proof: error: --public-key: ${err.message}`);
      return 2;
    }
  }

  let allowedMap = null;
  if (opts.allowedKeys !== null) {
    try {
      allowedMap = loadAllowedKeysFile(opts.allowedKeys);
    } catch (err) {
      console.error(`verify_proof: error: --allowed-keys: ${err.message}`);
      return 2;
    }
  }

  const report = evaluate({
    proofValue,
    sigValue,
    explicitKey,
    allowedMap,
    requireSignature: opts.requireSignature,
    signatureSupplied: opts.signature !== null,
  });

  if (opts.json) {
    process.stdout.write(JSON.stringify(report, null, 2) + '\n');
  } else {
    process.stdout.write(renderHuman(report, opts.proof));
  }
  return report.ok ? 0 : 1;
}

const isDirectRun =
  typeof process.argv[1] === 'string' && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isDirectRun) {
  process.exitCode = runCli(process.argv.slice(2));
}
