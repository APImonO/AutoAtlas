//! AutoAtlas Change Proof (MVP) — `atlas proof` / `atlas proof verify`.
//!
//! A Change Proof is a **deterministic, read-only projection** of the facts that
//! already exist for one recorded rewrite run:
//! `.autoatlas/runs/<id>/run.json`, the assessment artifacts that
//! [`crate::evidence::build_evidence`] reads, and (when present) the adjacent
//! prompt / applied-approval / review files.
//!
//! What it is:
//! * a single JSON document (`kind: "autoatlas.change_proof"`, `schemaVersion: "1"`)
//!   with `proofHash = sha256(canonical-json(body without proofHash))`;
//! * a recorded-outcome boolean, `outcome.verified`, derived ONLY from recorded
//!   gating fields (see [`derive_verified`]) plus an explicit reason;
//! * explicit about holes: evidence gaps, missing before/after snapshots, missing
//!   prompt files and optional approval mismatches are listed as `gaps`.
//!
//! What it is NOT:
//! * it does not run the agent, execute commands, re-assess the code, or
//!   re-verify any claim;
//! * `proofHash` is a self-integrity checksum, not a digital signature, not an
//!   identity, not an external timestamp and not proof of origin;
//! * it never copies prompt text, agent logs, patch text or source content.
//!
//! Nothing in this module writes to the filesystem except the explicit
//! `--out <FILE>` target (written atomically after the proof has been built in
//! memory). `atlas proof verify` is read-only. See `docs/CHANGE_PROOF.md`.

use anyhow::{bail, Context, Result};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use rand_core::{OsRng, RngCore};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use crate::evidence;
use crate::util::{atomic_write, sha256_hex};

/// `kind` discriminator of a Change Proof document.
pub const PROOF_KIND: &str = "autoatlas.change_proof";
/// Version of the `autoatlas.change_proof` schema documented in `docs/CHANGE_PROOF.md`.
pub const PROOF_SCHEMA_VERSION: &str = "1";
/// How `proofHash` is computed (recorded in the document so a verifier never guesses).
pub const PROOF_HASH_ALGORITHM: &str = "sha256(canonical-json(body without proofHash))";

/// Explanation printed by `atlas proof verify` (kept next to the verifier so the
/// wording cannot drift away from what the code actually checks).
pub const VERIFY_NOTE: &str = "self-integrity only: verify checks the proof structure, internal consistency, and sha256 over the canonical proof body (proofHash removed). It is NOT a signature, not proof of origin, and not a re-verification of the recorded facts.";

/// Static caveats carried by every proof. They are part of the hashed body.
pub const LIMITATIONS: [&str; 10] = [
    "This proof is a deterministic, read-only projection of already-recorded artifacts (run.json, assessment.json, project.map.json and adjacent prompt/review files). Generating or verifying it does not run the agent, execute commands, re-assess the code, or re-verify any recorded claim.",
    "proofHash is a self-integrity checksum of this document's canonical JSON body (proofHash excluded). It is not a digital signature, not a public-key identity, not an external timestamp, and not proof of origin: anyone who can rewrite this file can recompute the hash. An optional Ed25519 signature over proofHash can be produced and checked separately (atlas proof sign / verify --signature --public-key); it proves only possession of the matching signing key, not identity, time, or the truth of the recorded facts.",
    "verified=true only restates the recorded-outcome rule: run.status=passed, finalVerdict is PASS or PASS_WITH_ADVISORY, no recorded policyViolations, no recorded outOfScopeFiles, and budget.exceeded=false. It is not an independent verification, not a guarantee of correctness or safety, and not a statement that tests or commands actually executed. The underlying gate is AutoAtlas's own recorded check (static rules, plus optional command/SARIF gates as configured for that run); its scope is limited and may miss real defects.",
    "A legacy or minimal run record that lacks gating fields is never treated as verified: a missing field fails its rule and the reason lists it. A legacy run whose recorded gating fields satisfy the rule can still be verified=true; its missing before/after snapshots are reported through changes.beforeAfterAvailable=false, changes.legacySnapshot and gaps - verified does not mean the evidence is complete.",
    "before/after values are the bounded EvidenceSnapshot summaries recorded by atlas rewrite (verdict, counts, finding summaries, cumulative changedFiles, verificationComplete). No patch text, source content, prompt text or agent log is copied; this proof contains no full diff.",
    "Snapshots are shown as recorded when present; missing or incomplete snapshot pairs are null/incomplete plus a gap, and no comparison is fabricated. changedFiles are cumulative relative to the run base, not per-attempt patches.",
    "validation.commands mirrors command_check evidence events projected from the current .autoatlas/assessment.json executedChecks. It is not a per-attempt command log; commands that were never executed produce no event, and missing command coverage is reported as gaps, not as a pass.",
    "artifacts[] hashes are of the bytes observed when this proof was generated. They do not prove those bytes existed during the run (assessment.json and project.map.json may have been regenerated afterwards), and workspace files may have changed since the run. verify does not re-hash the repository.",
    "Prompt and approval hashes are recorded file hashes and metadata only; an auto/prompts/*.applied.json record is provenance metadata, not an authenticated signature, identity proof, or authenticated approval.",
    "This is the Change Proof MVP: optional Ed25519 signatures (a sidecar signature file verified against an explicitly supplied --public-key) are provided; external independent verifiers, public-key distribution/trust, identity binding, key revocation, certificates, trusted timestamps, transparency logs and blockchain anchors are NOT provided. verify only checks proof structure, the self-integrity hash and (optionally) a signature; it does not prove that the recorded facts are true.",
];

// ---------------------------------------------------------------------------
// Public schema (serialized camelCase; the field order below is the JSON order;
// the hash itself is computed over canonical JSON, i.e. key-sorted and compact).
// ---------------------------------------------------------------------------

/// Top-level Change Proof document.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ChangeProof {
    pub schema_version: String,
    pub kind: String,
    pub hash_algorithm: String,
    /// `sha256(canonical-json(body without proofHash))`, 64 lower-case hex chars.
    pub proof_hash: String,
    pub subject: ProofSubject,
    pub outcome: ProofOutcome,
    pub changes: ProofChanges,
    pub validation: ProofValidation,
    pub evidence_refs: ProofEvidenceRefs,
    pub artifacts: Vec<ProofArtifact>,
    pub limitations: Vec<String>,
}

/// Who/what the proof is about. `null` means "not recorded" (never defaulted to a pass).
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ProofSubject {
    pub repo_name: String,
    pub commit: Option<String>,
    pub run_id: String,
    pub run_dir: String,
    pub status: Option<String>,
    pub mode: Option<String>,
    pub task: Option<String>,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
    pub run_duration_ms: Option<u64>,
    pub attempt_count: usize,
    pub max_attempts: Option<usize>,
    pub allow_out_of_scope: Option<bool>,
    pub run_commands: Option<bool>,
    pub baseline_used: Option<bool>,
    pub restored: Option<bool>,
    pub stop_reason: Option<String>,
    pub run_schema_version: Option<String>,
}

/// Derived recorded-outcome verdict and the recorded basis it was derived from.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ProofOutcome {
    /// `run.status` verbatim (same as `subject.status`).
    pub status: Option<String>,
    /// `run.finalVerdict` verbatim; the only verdict input of the `verified` rule.
    pub final_verdict: Option<String>,
    /// `finalVerdict`, or (only when that is absent) the last attempt's recorded
    /// `after` snapshot verdict; `verdictSource` says which one it is.
    pub verdict: Option<String>,
    pub verdict_source: String,
    /// `run.finalBlocking` / `run.finalAdvisory`; when absent, the last recorded
    /// `after` snapshot count; null when neither is recorded.
    pub blocking: Option<usize>,
    pub advisory: Option<usize>,
    pub verified: bool,
    /// `"recorded_pass"` when verified, otherwise `"not_verified"`.
    pub verified_kind: String,
    /// Deterministic explanation of `verified` (lists every failed/missing rule).
    pub reason: String,
    /// The five recorded gating checks, in canonical order.
    pub basis: Vec<BasisCheck>,
}

/// One recorded gating check: `ok` is derived from `recorded`; `recorded` is the
/// value read from run.json, or `null` when the field was not recorded.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BasisCheck {
    pub id: String,
    pub ok: bool,
    pub recorded: Value,
}

/// What the run recorded as changed / in scope, plus the recorded snapshots.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ProofChanges {
    /// `run.fileChanges` (real path/status pairs); `[]` when the run did not record any.
    pub changed_files: Vec<ChangedFile>,
    /// `run.changedFiles` (bare path list, recorded by the runner alongside fileChanges).
    pub changed_paths: Vec<String>,
    pub scope: Vec<String>,
    pub out_of_scope_files: Vec<String>,
    pub policy_violations: Vec<String>,
    pub reverted_files: Vec<String>,
    pub budget: Option<BudgetSummary>,
    pub attempts: Vec<ProofAttempt>,
    /// True when at least one attempt recorded a complete before/after snapshot pair.
    pub before_after_available: bool,
    /// True when the run has attempts but none recorded a complete before/after pair
    /// (legacy / snapshot-less run). `false` for a run with no attempts at all.
    pub legacy_snapshot: bool,
    pub snapshots_recorded: usize,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ChangedFile {
    pub path: String,
    pub status: String,
}

/// `run.budget` as recorded; every field is nullable so old/minimal records stay faithful.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct BudgetSummary {
    pub max_total_seconds: Option<f64>,
    pub max_changed_files: Option<usize>,
    pub elapsed_ms: Option<u64>,
    pub exceeded: Option<bool>,
    pub exceeded_by: Option<Vec<String>>,
    pub observed_changed_files: Option<usize>,
}

/// One recorded attempt. `before`/`after` are the recorded EvidenceSnapshot
/// objects (summaries only, no patch/source text); `null` when not recorded.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ProofAttempt {
    pub attempt: usize,
    pub verdict: Option<String>,
    pub blocking: Option<usize>,
    pub advisory: Option<usize>,
    pub agent_exit_code: Option<i32>,
    pub duration_ms: Option<u64>,
    pub timed_out: Option<bool>,
    pub prompt_file: Option<String>,
    pub before: Option<Value>,
    pub after: Option<Value>,
    pub before_after_available: bool,
    /// `"recorded"` | `"missing"` | `"incomplete"`.
    pub snapshot_status: String,
}

/// Validation evidence: only commands that were actually executed (as recorded in
/// assessment.executedChecks -> evidence `command_check` events) plus every gap.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ProofValidation {
    pub commands: Vec<CommandCheck>,
    pub checks_executed: usize,
    pub checks_passed: usize,
    pub checks_failed: usize,
    pub checks_timed_out: usize,
    pub checks_unknown_status: usize,
    /// Evidence gaps (verbatim ids/kinds/messages) plus proof-level gaps.
    pub gaps: Vec<ProofGap>,
    /// Final attempt's `after.verificationComplete` (the recorded flag), or null.
    pub verification_complete: Option<bool>,
    /// `"lastAttemptAfter.verificationComplete"` or `"notRecorded"`.
    pub verification_complete_source: String,
    pub evidence_gaps_count: usize,
    pub proof_gaps_count: usize,
    pub commands_source: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CommandCheck {
    /// Id of the evidence event (`command:<id>`), when the event carried one.
    pub evidence_id: Option<String>,
    /// Configured command id (`executedChecks[].id`).
    pub id: Option<String>,
    pub command: Option<String>,
    /// `pass` | `fail` | `timeout` (verbatim from the recorded check).
    pub status: String,
    pub exit_code: Option<i32>,
    pub duration_ms: Option<u64>,
    pub required: Option<bool>,
}

/// One explicit hole in the evidence chain. Same shape as `evidence::Gap`
/// (`nodeId` only present when the evidence recorded one).
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ProofGap {
    pub id: String,
    pub kind: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node_id: Option<String>,
}

/// Pointers into the `autoatlas.evidence` bundle the proof was projected alongside,
/// plus hash-only prompt / approval references (never their text).
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ProofEvidenceRefs {
    pub evidence_kind: String,
    pub evidence_schema_version: String,
    /// sha256 over canonical JSON of the full EvidenceBundle built for this run.
    pub evidence_hash: String,
    /// Ids of the evidence events this proof relies on: `gate_verdict`, every
    /// `command_check`, and every `attempt` record event. Finding events of the
    /// current assessment are not part of the proof.
    pub evidence_ids: Vec<String>,
    pub prompt: ProofPromptRefs,
    pub approval: Option<ProofApprovalRef>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ProofPromptRefs {
    pub task: Option<String>,
    pub active_prompt: Option<PromptFileRef>,
    pub attempt_prompts: Vec<AttemptPromptRef>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PromptFileRef {
    pub path: String,
    pub sha256: String,
    pub bytes: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AttemptPromptRef {
    pub attempt: usize,
    pub path: String,
    pub sha256: String,
    pub bytes: u64,
}

/// Recorded metadata from `.autoatlas/auto/prompts/<task>.applied.json`, when present.
/// This is copied metadata plus a hash comparison — never a signature claim.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ProofApprovalRef {
    pub path: String,
    /// The `hash` recorded in the applied record (the hash of the applied prompt).
    pub active_prompt_hash: Option<String>,
    pub applied_at: Option<String>,
    pub applied_by: Option<String>,
    pub evidence_hash: Option<String>,
    /// sha256 of the active prompt file as read when this proof was generated.
    pub active_prompt_sha256: Option<String>,
    /// Whether the recorded hash equals the current active-prompt sha256 (case-insensitive).
    pub active_prompt_hash_matches: Option<bool>,
    pub note: String,
}

/// One input artifact's bytes as observed when this proof was generated.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ProofArtifact {
    /// Repo-relative POSIX path; never absolute.
    pub path: String,
    pub sha256: String,
    pub bytes: u64,
    /// `runRecord` | `assessment` | `projectMap` | `reviews` | `activePrompt` |
    /// `attemptPrompt` | `appliedPromptRecord`.
    pub role: String,
}

/// Options of `atlas proof [PATH] ...` (built by `src/main.rs`).
#[derive(Debug, Default, Clone)]
pub struct ProofOptions {
    pub run: Option<String>,
    pub json: bool,
    pub out: Option<PathBuf>,
}

// ---------------------------------------------------------------------------
// Canonical JSON + proofHash
// ---------------------------------------------------------------------------

/// Deterministic canonical JSON used for hashing:
/// * objects: keys sorted by Unicode code point (Rust `&str` ordering), no whitespace;
/// * arrays: recorded order preserved;
/// * strings: `serde_json` string escaping;
/// * numbers: `serde_json::Number` display (the proof only contains integers except
///   for budget seconds, which are serialized as shortest-round-trip f64);
/// * literals: `true`, `false`, `null`.
pub fn canonical_json(value: &Value) -> String {
    match value {
        Value::Null => "null".to_string(),
        Value::Bool(true) => "true".to_string(),
        Value::Bool(false) => "false".to_string(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => serde_json::to_string(s).expect("serialize JSON string"),
        Value::Array(items) => {
            let mut out = String::from("[");
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&canonical_json(item));
            }
            out.push(']');
            out
        }
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            let mut out = String::from("{");
            for (i, key) in keys.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&serde_json::to_string(*key).expect("serialize JSON key"));
                out.push(':');
                out.push_str(&canonical_json(&map[*key]));
            }
            out.push('}');
            out
        }
    }
}

/// Compute the proofHash of a proof document: `sha256(canonical_json(body))`
/// where `body` is the top-level object with `proofHash` removed. The input is
/// not mutated. Fails only when the input is not a JSON object.
pub fn compute_proof_hash(proof: &Value) -> Result<String> {
    let obj = proof.as_object().context("proof body must be a JSON object")?;
    let mut body = obj.clone();
    body.remove("proofHash");
    Ok(sha256_hex(canonical_json(&Value::Object(body)).as_bytes()))
}

/// True for a 64-character lower-case hex sha256 string.
fn is_sha256_hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

// ---------------------------------------------------------------------------
// verified rule (shared by generation and verification)
// ---------------------------------------------------------------------------

pub const BASIS_RUN_STATUS: &str = "runStatusPassed";
pub const BASIS_FINAL_VERDICT: &str = "finalVerdictPassOrAdvisory";
pub const BASIS_NO_POLICY: &str = "noPolicyViolations";
pub const BASIS_NO_OUT_OF_SCOPE: &str = "noOutOfScopeFiles";
pub const BASIS_BUDGET: &str = "budgetNotExceeded";

fn opt_str_value(v: Option<String>) -> Value {
    match v {
        Some(s) => Value::String(s),
        None => Value::Null,
    }
}

fn opt_usize_value(v: Option<usize>) -> Value {
    match v {
        Some(n) => Value::from(n as u64),
        None => Value::Null,
    }
}

fn opt_bool_value(v: Option<bool>) -> Value {
    match v {
        Some(b) => Value::Bool(b),
        None => Value::Null,
    }
}

/// Build the five recorded gating checks (canonical order, `ok` derived from `recorded`).
/// `None` means the run record did not contain that field; a missing value never passes.
pub fn build_basis(
    status: Option<String>,
    final_verdict: Option<String>,
    policy_violations: Option<usize>,
    out_of_scope_files: Option<usize>,
    budget_exceeded: Option<bool>,
) -> Vec<BasisCheck> {
    vec![
        BasisCheck {
            id: BASIS_RUN_STATUS.to_string(),
            ok: status.as_deref() == Some("passed"),
            recorded: opt_str_value(status),
        },
        BasisCheck {
            id: BASIS_FINAL_VERDICT.to_string(),
            ok: matches!(final_verdict.as_deref(), Some("PASS") | Some("PASS_WITH_ADVISORY")),
            recorded: opt_str_value(final_verdict),
        },
        BasisCheck {
            id: BASIS_NO_POLICY.to_string(),
            ok: policy_violations == Some(0),
            recorded: opt_usize_value(policy_violations),
        },
        BasisCheck {
            id: BASIS_NO_OUT_OF_SCOPE.to_string(),
            ok: out_of_scope_files == Some(0),
            recorded: opt_usize_value(out_of_scope_files),
        },
        BasisCheck {
            id: BASIS_BUDGET.to_string(),
            ok: budget_exceeded == Some(false),
            recorded: opt_bool_value(budget_exceeded),
        },
    ]
}

/// Derive `(verified, reason)` from the recorded basis. A proof is `verified`
/// only when ALL of the following recorded facts hold:
/// `run.status == "passed"`, `finalVerdict` in `{"PASS", "PASS_WITH_ADVISORY"}`,
/// recorded `policyViolations` is empty, recorded `outOfScopeFiles` is empty and
/// recorded `budget.exceeded == false`. Anything missing or different fails.
pub fn derive_verified(basis: &[BasisCheck]) -> (bool, String) {
    let recorded = |id: &str| basis.iter().find(|b| b.id == id).map(|b| &b.recorded);
    let mut failed: Vec<String> = Vec::new();

    let status = recorded(BASIS_RUN_STATUS).and_then(Value::as_str);
    if status != Some("passed") {
        failed.push(match status {
            Some(s) => format!("run.status is {:?} (not \"passed\")", s),
            None => "run.status is not recorded".to_string(),
        });
    }
    let verdict = recorded(BASIS_FINAL_VERDICT).and_then(Value::as_str);
    if !matches!(verdict, Some("PASS") | Some("PASS_WITH_ADVISORY")) {
        failed.push(match verdict {
            Some(s) => format!("finalVerdict is {:?} (not PASS or PASS_WITH_ADVISORY)", s),
            None => "finalVerdict is not recorded".to_string(),
        });
    }
    match recorded(BASIS_NO_POLICY).and_then(Value::as_u64) {
        Some(0) => {}
        Some(n) => failed.push(format!("policyViolations recorded {n} file(s)")),
        None => failed.push("policyViolations is not recorded".to_string()),
    }
    match recorded(BASIS_NO_OUT_OF_SCOPE).and_then(Value::as_u64) {
        Some(0) => {}
        Some(n) => failed.push(format!("outOfScopeFiles recorded {n} file(s)")),
        None => failed.push("outOfScopeFiles is not recorded".to_string()),
    }
    match recorded(BASIS_BUDGET).and_then(Value::as_bool) {
        Some(false) => {}
        Some(true) => failed.push("budget.exceeded is true".to_string()),
        None => failed.push("budget.exceeded is not recorded".to_string()),
    }

    if failed.is_empty() {
        (
            true,
            format!(
                "recorded pass: run.status={}; finalVerdict={}; policyViolations=0; outOfScopeFiles=0; budget.exceeded=false",
                status.unwrap_or(""),
                verdict.unwrap_or("")
            ),
        )
    } else {
        (false, format!("not verified: {}", failed.join("; ")))
    }
}

// ---------------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------------

fn strip_bom(bytes: &[u8]) -> &[u8] {
    bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes)
}

/// A single safe path segment (run id / task id): no separators, no `..`, no drive.
fn safe_segment(s: &str) -> bool {
    !s.is_empty()
        && s != "."
        && s != ".."
        && s.trim() == s
        && !s.chars().any(|c| c == '/' || c == '\\' || c == ':' || c.is_control())
}

/// A safe, non-empty, repo-relative POSIX path (forward slashes only, no `..`).
fn safe_relative(p: &str) -> bool {
    if p.is_empty() || p.starts_with('/') || p.starts_with('\\') || p.contains('\\') || p.contains(':') {
        return false;
    }
    p.split('/').all(|seg| !seg.is_empty() && seg != "." && seg != "..")
}

fn validate_run_id(id: &str) -> Result<()> {
    if !safe_segment(id) {
        bail!(
            "invalid --run id {:?}: expected a single directory name under .autoatlas/runs/ (no path separators, ':' or '..')",
            id
        );
    }
    Ok(())
}

/// A recorded snapshot counts as usable (comparable) when it has the recorded
/// EvidenceSnapshot shape and does not say verification was incomplete. Mirrors
/// the evidence builder's `complete_snapshot` intent without copying its code.
fn snapshot_usable(v: &Value) -> bool {
    let Some(o) = v.as_object() else {
        return false;
    };
    let verdict_ok = o.get("verdict").map(Value::is_string).unwrap_or(false);
    let blocking_ok = o.get("blocking").map(Value::is_u64).unwrap_or(false);
    let advisory_ok = o.get("advisory").map(Value::is_u64).unwrap_or(false);
    let findings_ok = o.get("findings").map(Value::is_array).unwrap_or(false);
    let changed_ok = o.get("changedFiles").map(Value::is_array).unwrap_or(false);
    let vc_ok = match o.get("verificationComplete") {
        Some(v) => v.as_bool() != Some(false),
        None => true,
    };
    verdict_ok && blocking_ok && advisory_ok && findings_ok && changed_ok && vc_ok
}

/// Pick the newest run by `startedAt` (string compare of ISO-8601 timestamps);
/// ties and missing timestamps are broken deterministically by run id (highest
/// id wins). Unreadable/non-JSON run records are not candidates. No wall clock.
fn newest_run_id(root: &Path) -> Result<String> {
    let runs_dir = root.join(".autoatlas").join("runs");
    let entries = fs::read_dir(&runs_dir).with_context(|| {
        format!(
            "no rewrite runs found: cannot read .autoatlas/runs under {} (run `atlas rewrite .` first, or pass --run <ID>)",
            root.display()
        )
    })?;
    let mut candidates: Vec<(String, String)> = Vec::new();
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let name = match entry.file_name().into_string() {
            Ok(n) => n,
            Err(_) => continue,
        };
        if !safe_segment(&name) {
            continue;
        }
        let Ok(bytes) = fs::read(dir.join("run.json")) else {
            continue;
        };
        let Ok(value) = serde_json::from_slice::<Value>(strip_bom(&bytes)) else {
            continue;
        };
        if !value.is_object() {
            continue;
        }
        let started = value.get("startedAt").and_then(Value::as_str).unwrap_or("").to_string();
        candidates.push((started, name));
    }
    if candidates.is_empty() {
        bail!("no readable run.json found under .autoatlas/runs; run `atlas rewrite .` first, or pass --run <ID>");
    }
    candidates.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    Ok(candidates.pop().expect("non-empty candidate list").1)
}

// ---------------------------------------------------------------------------
// Tolerant run.json view (missing fields -> None; wrong types -> Err -> exit 2)
// ---------------------------------------------------------------------------

#[derive(Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase", default)]
struct RunView {
    schema_version: Option<String>,
    run_id: Option<String>,
    mode: Option<String>,
    status: Option<String>,
    task: Option<String>,
    allow_out_of_scope: Option<bool>,
    scope: Option<Vec<String>>,
    out_of_scope_files: Option<Vec<String>>,
    policy_violations: Option<Vec<String>>,
    max_attempts: Option<usize>,
    baseline_used: Option<bool>,
    run_commands: Option<bool>,
    started_at: Option<String>,
    finished_at: Option<String>,
    run_duration_ms: Option<u64>,
    budget: Option<BudgetView>,
    attempts: Option<Vec<AttemptView>>,
    restored: Option<bool>,
    changed_files: Option<Vec<String>>,
    file_changes: Option<Vec<FileChangeView>>,
    reverted_files: Option<Vec<String>>,
    final_verdict: Option<String>,
    final_blocking: Option<usize>,
    final_advisory: Option<usize>,
    stop_reason: Option<String>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase", default)]
struct BudgetView {
    max_total_seconds: Option<f64>,
    max_changed_files: Option<usize>,
    elapsed_ms: Option<u64>,
    exceeded: Option<bool>,
    exceeded_by: Option<Vec<String>>,
    observed_changed_files: Option<usize>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase", default)]
struct AttemptView {
    attempt: Option<usize>,
    agent_exit_code: Option<i32>,
    timed_out: Option<bool>,
    duration_ms: Option<u64>,
    verdict: Option<String>,
    blocking_count: Option<usize>,
    advisory_count: Option<usize>,
    prompt_file: Option<String>,
    before: Option<Value>,
    after: Option<Value>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase", default)]
struct FileChangeView {
    path: String,
    status: String,
}

#[derive(Clone)]
struct ArtifactEntry {
    path: String,
    sha256: String,
    bytes: u64,
    role: &'static str,
}

fn push_artifact(entry: &mut Vec<ArtifactEntry>, path: String, bytes: &[u8], role: &'static str) {
    entry.push(ArtifactEntry {
        path,
        sha256: sha256_hex(bytes),
        bytes: bytes.len() as u64,
        role,
    });
}

// ---------------------------------------------------------------------------
// Builder
// ---------------------------------------------------------------------------

/// Build the Change Proof for one run of `root`. Read-only on `root`: only
/// `fs::read` / `fs::read_dir` are used. `requested_run == None` picks the newest
/// run by `startedAt` deterministically (see [`newest_run_id`]). Never runs the
/// agent or any configured command and never writes assessment artifacts.
pub fn generate_proof(root: &Path, requested_run: Option<&str>) -> Result<ChangeProof> {
    let selected = match requested_run {
        Some(id) => {
            validate_run_id(id)?;
            id.to_string()
        }
        None => newest_run_id(root)?,
    };

    // --- run.json: raw bytes (for artifact hashing) + tolerant typed view -----
    let run_rel = format!(".autoatlas/runs/{selected}/run.json");
    let run_path = root.join(".autoatlas").join("runs").join(&selected).join("run.json");
    let run_bytes = fs::read(&run_path).with_context(|| {
        format!(
            "read run record {run_rel} (missing or unreadable run.json for --run {selected}; check the run id under .autoatlas/runs/ or run `atlas rewrite . --id <id>` first)"
        )
    })?;
    let run_value: Value = serde_json::from_slice(strip_bom(&run_bytes))
        .with_context(|| format!("parse run record {run_rel} as JSON (invalid run.json for --run {selected})"))?;
    if !run_value.is_object() {
        bail!("parse run record {run_rel}: expected a JSON object");
    }
    let run: RunView = serde_json::from_value(run_value.clone())
        .with_context(|| format!("parse run record {run_rel} as a rewrite run record (invalid or incompatible field types)"))?;

    // --- evidence projection (read-only; missing assessment -> clear error) ---
    let bundle = evidence::build_evidence(root, Some(&selected))
        .with_context(|| format!("build the evidence projection for run {selected} (read-only)"))?;

    // --- artifact hashes --------------------------------------------------------
    let mut artifact_entries: Vec<ArtifactEntry> = Vec::new();
    push_artifact(&mut artifact_entries, run_rel.clone(), &run_bytes, "runRecord");
    for (rel, role) in [
        (".autoatlas/assessment.json", "assessment"),
        (".autoatlas/project.map.json", "projectMap"),
    ] {
        let bytes = fs::read(root.join(rel)).with_context(|| format!("read {rel} for artifact hashing"))?;
        push_artifact(&mut artifact_entries, rel.to_string(), &bytes, role);
    }
    if let Ok(bytes) = fs::read(root.join(".autoatlas").join("reviews.json")) {
        push_artifact(&mut artifact_entries, ".autoatlas/reviews.json".to_string(), &bytes, "reviews");
    }

    let attempts_view: Vec<AttemptView> = run.attempts.clone().unwrap_or_default();
    let mut attempts_out: Vec<ProofAttempt> = Vec::with_capacity(attempts_view.len());
    let mut proof_gaps: Vec<ProofGap> = Vec::new();
    let mut attempt_prompts: Vec<AttemptPromptRef> = Vec::new();
    let mut snapshots_recorded: usize = 0;

    for (idx, a) in attempts_view.iter().enumerate() {
        let number = a.attempt.unwrap_or(idx + 1);
        let before_raw: Option<Value> = a.before.clone().filter(|v| v.is_object());
        let after_raw: Option<Value> = a.after.clone().filter(|v| v.is_object());
        let before_ok = before_raw.as_ref().map(snapshot_usable).unwrap_or(false);
        let after_ok = after_raw.as_ref().map(snapshot_usable).unwrap_or(false);
        let snapshot_status: &str;
        if before_ok && after_ok {
            snapshot_status = "recorded";
            snapshots_recorded += 1;
        } else if before_raw.is_none() && after_raw.is_none() {
            snapshot_status = "missing";
            proof_gaps.push(ProofGap {
                id: format!("gap:proof:before-after-missing:{selected}:{number}"),
                kind: "before_after_missing".to_string(),
                message: format!(
                    "Attempt {number} has no recorded before/after EvidenceSnapshot pair in run.json; the proof keeps before=null and after=null and does not fabricate a comparison."
                ),
                node_id: None,
            });
        } else {
            snapshot_status = "incomplete";
            let state = |ok: bool, raw: &Option<Value>| -> &'static str {
                if ok {
                    "complete"
                } else if raw.is_some() {
                    "incomplete"
                } else {
                    "missing"
                }
            };
            proof_gaps.push(ProofGap {
                id: format!("gap:proof:before-after-incomplete:{selected}:{number}"),
                kind: "before_after_incomplete".to_string(),
                message: format!(
                    "Attempt {number} has no complete recorded before/after EvidenceSnapshot pair (before={}, after={}); recorded snapshots are shown as recorded but are not treated as an available comparison.",
                    state(before_ok, &before_raw),
                    state(after_ok, &after_raw)
                ),
                node_id: None,
            });
        }

        // Attempt prompt file: hash-only reference when the recorded relative file exists.
        let raw_prompt_file = a.prompt_file.clone();
        let prompt_file = raw_prompt_file.clone().filter(|p| safe_relative(p));
        if raw_prompt_file.is_some() && prompt_file.is_none() {
            proof_gaps.push(ProofGap {
                id: format!("gap:proof:prompt-file-unsafe:{selected}:{number}"),
                kind: "prompt_file_unsafe".to_string(),
                message: format!(
                    "Attempt {number} recorded a promptFile that is not a safe repo-relative file name; it is omitted and its path is not read."
                ),
                node_id: None,
            });
        }
        if let Some(pf) = &prompt_file {
            let rel = format!(".autoatlas/runs/{selected}/{pf}");
            let abs = root.join(".autoatlas").join("runs").join(&selected).join(pf);
            match fs::read(&abs) {
                Ok(bytes) => {
                    attempt_prompts.push(AttemptPromptRef {
                        attempt: number,
                        path: rel.clone(),
                        sha256: sha256_hex(&bytes),
                        bytes: bytes.len() as u64,
                    });
                    push_artifact(&mut artifact_entries, rel, &bytes, "attemptPrompt");
                }
                Err(_) => proof_gaps.push(ProofGap {
                    id: format!("gap:proof:prompt-file-missing:{selected}:{number}"),
                    kind: "prompt_file_missing".to_string(),
                    message: format!(
                        "Attempt {number} records promptFile {pf:?} but the file was not found/readable under .autoatlas/runs/{selected}/; no prompt hash is recorded for it."
                    ),
                    node_id: None,
                }),
            }
        }

        attempts_out.push(ProofAttempt {
            attempt: number,
            verdict: a.verdict.clone(),
            blocking: a.blocking_count,
            advisory: a.advisory_count,
            agent_exit_code: a.agent_exit_code,
            duration_ms: a.duration_ms,
            timed_out: a.timed_out,
            prompt_file,
            before: before_raw,
            after: after_raw,
            before_after_available: before_ok && after_ok,
            snapshot_status: snapshot_status.to_string(),
        });
    }

    // --- active prompt + applied approval record (hash-only, recorded metadata) ---
    let task = run.task.clone();
    let mut active_prompt: Option<PromptFileRef> = None;
    let mut approval: Option<ProofApprovalRef> = None;
    let tasks_dir = root.join(".autoatlas");
    if let Some(task_id) = &task {
        if safe_segment(task_id) {
            let active_rel = format!(".autoatlas/prompts/{task_id}.md");
            match fs::read(tasks_dir.join("prompts").join(format!("{task_id}.md"))) {
                Ok(bytes) => {
                    active_prompt = Some(PromptFileRef {
                        path: active_rel.clone(),
                        sha256: sha256_hex(&bytes),
                        bytes: bytes.len() as u64,
                    });
                    push_artifact(&mut artifact_entries, active_rel, &bytes, "activePrompt");
                }
                Err(_) => proof_gaps.push(ProofGap {
                    id: format!("gap:proof:active-prompt-missing:{task_id}"),
                    kind: "active_prompt_missing".to_string(),
                    message: format!(
                        "run.json records task {task_id:?} but .autoatlas/prompts/{task_id}.md was not found/readable; no active prompt hash is recorded."
                    ),
                    node_id: None,
                }),
            }

            let applied_rel = format!(".autoatlas/auto/prompts/{task_id}.applied.json");
            let applied_abs = tasks_dir.join("auto").join("prompts").join(format!("{task_id}.applied.json"));
            if applied_abs.exists() {
                match fs::read(&applied_abs) {
                    Ok(bytes) => match serde_json::from_slice::<Value>(strip_bom(&bytes)) {
                        Ok(record) => {
                            push_artifact(&mut artifact_entries, applied_rel.clone(), &bytes, "appliedPromptRecord");
                            let rec = record.as_object();
                            let get_str = |key: &str| {
                                rec.and_then(|m| m.get(key)).and_then(Value::as_str).map(str::to_string)
                            };
                            let recorded_hash = get_str("hash");
                            let actual = active_prompt.as_ref().map(|p| p.sha256.clone());
                            let matches = match (&recorded_hash, &actual) {
                                (Some(h), Some(a)) => Some(h.eq_ignore_ascii_case(a)),
                                _ => None,
                            };
                            if matches == Some(false) {
                                proof_gaps.push(ProofGap {
                                    id: format!("gap:proof:approval-prompt-hash-mismatch:{task_id}"),
                                    kind: "approval_prompt_hash_mismatch".to_string(),
                                    message: format!(
                                        "The recorded applied-prompt metadata hash in {applied_rel} differs from the current sha256 of .autoatlas/prompts/{task_id}.md; the approval record is reported as recorded metadata and is not treated as matching the active prompt."
                                    ),
                                    node_id: None,
                                });
                            }
                            approval = Some(ProofApprovalRef {
                                path: applied_rel,
                                active_prompt_hash: recorded_hash,
                                applied_at: get_str("appliedAt"),
                                applied_by: get_str("appliedBy"),
                                evidence_hash: get_str("evidenceHash"),
                                active_prompt_sha256: actual,
                                active_prompt_hash_matches: matches,
                                note: "recorded approval metadata only; not a signature, not an identity proof, and not authenticated by this proof"
                                    .to_string(),
                            });
                        }
                        Err(_) => proof_gaps.push(ProofGap {
                            id: format!("gap:proof:approval-record-unreadable:{task_id}"),
                            kind: "approval_record_unreadable".to_string(),
                            message: format!(
                                "The applied-prompt record {applied_rel} exists but is not valid JSON; no approval metadata is recorded in this proof."
                            ),
                            node_id: None,
                        }),
                    },
                    Err(_) => proof_gaps.push(ProofGap {
                        id: format!("gap:proof:approval-record-unreadable:{task_id}"),
                        kind: "approval_record_unreadable".to_string(),
                        message: format!(
                            "The applied-prompt record {applied_rel} exists but could not be read; no approval metadata is recorded in this proof."
                        ),
                        node_id: None,
                    }),
                }
            }
        } else {
            proof_gaps.push(ProofGap {
                id: format!("gap:proof:unsafe-task-id:{selected}"),
                kind: "unsafe_task_id".to_string(),
                message: "run.json records a task id that is not a safe single path segment; active prompt and approval lookups are skipped."
                    .to_string(),
                node_id: None,
            });
        }
    }

    // --- outcome (recorded values only) -----------------------------------------
    let last_after: Option<&Value> = attempts_view
        .last()
        .and_then(|a| a.after.as_ref())
        .filter(|v| v.is_object());
    let last_after_verdict: Option<String> = last_after
        .and_then(|v| v.get("verdict"))
        .and_then(Value::as_str)
        .map(str::to_string);
    let (verdict, verdict_source): (Option<String>, &str) = match (&run.final_verdict, &last_after_verdict) {
        (Some(f), _) => (Some(f.clone()), "finalVerdict"),
        (None, Some(v)) => (Some(v.clone()), "lastAttemptAfter"),
        (None, None) => (None, "notRecorded"),
    };
    let after_count = |key: &str| -> Option<usize> {
        last_after.and_then(|v| v.get(key)).and_then(Value::as_u64).map(|n| n as usize)
    };
    let blocking = run.final_blocking.or_else(|| after_count("blocking"));
    let advisory = run.final_advisory.or_else(|| after_count("advisory"));

    let policy_count = run.policy_violations.as_ref().map(|v| v.len());
    let out_of_scope_count = run.out_of_scope_files.as_ref().map(|v| v.len());
    let budget_exceeded = run.budget.as_ref().and_then(|b| b.exceeded);
    let basis = build_basis(
        run.status.clone(),
        run.final_verdict.clone(),
        policy_count,
        out_of_scope_count,
        budget_exceeded,
    );
    let (verified, reason) = derive_verified(&basis);

    let outcome = ProofOutcome {
        status: run.status.clone(),
        final_verdict: run.final_verdict.clone(),
        verdict,
        verdict_source: verdict_source.to_string(),
        blocking,
        advisory,
        verified,
        verified_kind: if verified { "recorded_pass".to_string() } else { "not_verified".to_string() },
        reason,
        basis,
    };

    // --- changes -----------------------------------------------------------------
    let changed_files: Vec<ChangedFile> = run
        .file_changes
        .clone()
        .unwrap_or_default()
        .into_iter()
        .map(|fc| ChangedFile { path: fc.path, status: fc.status })
        .collect();
    let changed_paths = run.changed_files.clone().unwrap_or_default();
    let scope = run.scope.clone().unwrap_or_default();
    let out_of_scope_files = run.out_of_scope_files.clone().unwrap_or_default();
    let policy_violations = run.policy_violations.clone().unwrap_or_default();
    let reverted_files = run.reverted_files.clone().unwrap_or_default();
    let budget = run.budget.as_ref().map(|b| BudgetSummary {
        max_total_seconds: b.max_total_seconds,
        max_changed_files: b.max_changed_files,
        elapsed_ms: b.elapsed_ms,
        exceeded: b.exceeded,
        exceeded_by: b.exceeded_by.clone(),
        observed_changed_files: b.observed_changed_files,
    });
    let before_after_available = snapshots_recorded > 0;
    let attempt_count = attempts_out.len();
    let legacy_snapshot = !attempts_out.is_empty() && !before_after_available;
    let changes = ProofChanges {
        changed_files,
        changed_paths,
        scope,
        out_of_scope_files,
        policy_violations,
        reverted_files,
        budget,
        attempts: attempts_out,
        before_after_available,
        legacy_snapshot,
        snapshots_recorded,
    };

    // --- validation --------------------------------------------------------------
    let commands: Vec<CommandCheck> = bundle
        .evidence
        .iter()
        .filter(|e| e.kind == "command_check")
        .map(|e| CommandCheck {
            evidence_id: Some(e.id.clone()),
            id: e.command_id.clone(),
            command: e.command.clone(),
            status: e.status.clone(),
            exit_code: e.exit_code,
            duration_ms: e.duration_ms,
            required: e.required,
        })
        .collect();
    let checks_executed = commands.len();
    let count_status = |status: &str| commands.iter().filter(|c| c.status == status).count();
    let checks_passed = count_status("pass");
    let checks_failed = count_status("fail");
    let checks_timed_out = count_status("timeout");
    let checks_unknown_status =
        checks_executed.saturating_sub(checks_passed + checks_failed + checks_timed_out);

    let evidence_gaps_count = bundle.gaps.len();
    let proof_gaps_count = proof_gaps.len();
    let mut gaps: Vec<ProofGap> = bundle
        .gaps
        .iter()
        .map(|g| ProofGap { id: g.id.clone(), kind: g.kind.clone(), message: g.message.clone(), node_id: g.node_id.clone() })
        .collect();
    gaps.extend(proof_gaps);
    gaps.sort_by(|a, b| a.id.cmp(&b.id));

    let last_after_vc = last_after
        .and_then(|v| v.get("verificationComplete"))
        .and_then(Value::as_bool);
    let (verification_complete, verification_complete_source) = match last_after_vc {
        Some(v) => (Some(v), "lastAttemptAfter.verificationComplete".to_string()),
        None => (None, "notRecorded".to_string()),
    };

    let validation = ProofValidation {
        commands,
        checks_executed,
        checks_passed,
        checks_failed,
        checks_timed_out,
        checks_unknown_status,
        gaps,
        verification_complete,
        verification_complete_source,
        evidence_gaps_count,
        proof_gaps_count,
        commands_source: ".autoatlas/assessment.json executedChecks -> evidence command_check events".to_string(),
    };

    // --- evidence refs -----------------------------------------------------------
    let bundle_value = serde_json::to_value(&bundle).context("serialize the evidence bundle for hashing")?;
    let evidence_hash = sha256_hex(canonical_json(&bundle_value).as_bytes());
    let mut evidence_ids: Vec<String> = bundle
        .evidence
        .iter()
        .filter(|e| matches!(e.kind.as_str(), "gate_verdict" | "command_check" | "attempt"))
        .map(|e| e.id.clone())
        .collect();
    evidence_ids.sort();
    evidence_ids.dedup();

    let evidence_refs = ProofEvidenceRefs {
        evidence_kind: bundle.kind.clone(),
        evidence_schema_version: bundle.schema_version.clone(),
        evidence_hash,
        evidence_ids,
        prompt: ProofPromptRefs { task: task.clone(), active_prompt, attempt_prompts },
        approval,
    };

    // --- subject -----------------------------------------------------------------
    let run_id_out = run
        .run_id
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| selected.clone());
    let subject = ProofSubject {
        repo_name: bundle.repo.name.clone(),
        commit: bundle.repo.commit.clone(),
        run_id: run_id_out,
        run_dir: format!(".autoatlas/runs/{selected}"),
        status: run.status.clone(),
        mode: run.mode.clone(),
        task: task.clone(),
        started_at: run.started_at.clone(),
        finished_at: run.finished_at.clone(),
        run_duration_ms: run.run_duration_ms,
        attempt_count,
        max_attempts: run.max_attempts,
        allow_out_of_scope: run.allow_out_of_scope,
        run_commands: run.run_commands,
        baseline_used: run.baseline_used,
        restored: run.restored,
        stop_reason: run.stop_reason.clone(),
        run_schema_version: run.schema_version.clone(),
    };

    // --- artifacts (sorted by repo-relative path; role-labelled) -----------------
    let mut artifacts = artifact_entries;
    artifacts.sort_by(|a, b| a.path.cmp(&b.path));
    artifacts.dedup_by(|a, b| a.path == b.path);
    let artifacts: Vec<ProofArtifact> = artifacts
        .into_iter()
        .map(|a| ProofArtifact { path: a.path, sha256: a.sha256, bytes: a.bytes, role: a.role.to_string() })
        .collect();

    let mut proof = ChangeProof {
        schema_version: PROOF_SCHEMA_VERSION.to_string(),
        kind: PROOF_KIND.to_string(),
        hash_algorithm: PROOF_HASH_ALGORITHM.to_string(),
        proof_hash: String::new(),
        subject,
        outcome,
        changes,
        validation,
        evidence_refs,
        artifacts,
        limitations: LIMITATIONS.iter().map(|s| s.to_string()).collect(),
    };
    let body = serde_json::to_value(&proof).context("serialize change proof body for hashing")?;
    proof.proof_hash = compute_proof_hash(&body)?;
    Ok(proof)
}

// ---------------------------------------------------------------------------
// Verifier
// ---------------------------------------------------------------------------

/// Verify a parsed proof JSON value. Returns every problem found; an empty
/// vector means: structurally valid, internally consistent, and `proofHash`
/// matches the canonical body without `proofHash`.
///
/// This is self-integrity checking only. It cannot tell whether the recorded
/// facts are true, nor who produced them, nor whether the file was produced by
/// this program: anyone can edit the body and recompute the hash.
pub fn verify_proof_value(value: &Value) -> Vec<String> {
    let mut errors: Vec<String> = Vec::new();
    let Some(obj) = value.as_object() else {
        return vec!["proof is not a JSON object".to_string()];
    };

    // 1) proofHash format + recomputation over the canonical body (raw Value).
    match obj.get("proofHash").and_then(Value::as_str) {
        None => errors.push("missing or non-string proofHash (expected a 64-character lowercase sha256 hex)".to_string()),
        Some(h) if !is_sha256_hex(h) => {
            errors.push(format!("proofHash is not a 64-character lowercase sha256 hex: {h:?}"));
        }
        Some(h) => match compute_proof_hash(value) {
            Ok(computed) => {
                if computed != h {
                    errors.push(format!(
                        "proofHash mismatch: stored {h}, recomputed {computed} over the canonical body without proofHash (the proof body was modified after hashing, or the hash was not computed over the canonical body)"
                    ));
                }
            }
            Err(e) => errors.push(format!("could not recompute proofHash: {e:#}")),
        },
    }

    // 2) typed schema + semantic/internal-consistency checks.
    match serde_json::from_value::<ChangeProof>(value.clone()) {
        Ok(proof) => errors.extend(semantic_errors(&proof)),
        Err(e) => errors.push(format!("schema: {e}")),
    }
    errors
}

fn check_prompt_ref(path: &str, sha: &str, what: &str, i: usize, errors: &mut Vec<String>) {
    if !safe_relative(path) {
        errors.push(format!("{what}[{i}] path is not a safe repo-relative path: {path:?}"));
    }
    if !is_sha256_hex(sha) {
        errors.push(format!("{what}[{i}] sha256 is not a 64-character lowercase hex string: {sha:?}"));
    }
}

fn semantic_errors(p: &ChangeProof) -> Vec<String> {
    let mut e: Vec<String> = Vec::new();

    if p.kind != PROOF_KIND {
        e.push(format!("kind is {:?}, expected {PROOF_KIND:?}", p.kind));
    }
    if p.schema_version != PROOF_SCHEMA_VERSION {
        e.push(format!("schemaVersion is {:?}, expected {PROOF_SCHEMA_VERSION:?}", p.schema_version));
    }
    if p.hash_algorithm != PROOF_HASH_ALGORITHM {
        e.push(format!("hashAlgorithm is {:?}, expected {PROOF_HASH_ALGORITHM:?}", p.hash_algorithm));
    }
    if !is_sha256_hex(&p.proof_hash) {
        e.push("proofHash is not a 64-character lowercase sha256 hex".to_string());
    }

    // --- subject ----------------------------------------------------------------
    if p.subject.repo_name.is_empty() {
        e.push("subject.repoName is empty".to_string());
    }
    if p.subject.run_id.is_empty() {
        e.push("subject.runId is empty".to_string());
    }
    if p.subject.run_dir.is_empty() {
        e.push("subject.runDir is empty".to_string());
    }
    if p.subject.attempt_count != p.changes.attempts.len() {
        e.push(format!(
            "subject.attemptCount ({}) differs from changes.attempts.len() ({})",
            p.subject.attempt_count,
            p.changes.attempts.len()
        ));
    }
    if p.outcome.status != p.subject.status {
        e.push("outcome.status differs from subject.status".to_string());
    }

    // --- outcome: basis + verified/reason/verifiedKind must be derivable --------
    let recorded = |id: &str| -> Value {
        p.outcome
            .basis
            .iter()
            .find(|b| b.id == id)
            .map(|b| b.recorded.clone())
            .unwrap_or(Value::Null)
    };
    let policy_count = recorded(BASIS_NO_POLICY).as_u64().map(|n| n as usize);
    let out_of_scope_count = recorded(BASIS_NO_OUT_OF_SCOPE).as_u64().map(|n| n as usize);
    let budget_exceeded = recorded(BASIS_BUDGET).as_bool();
    let expected_basis = build_basis(
        p.outcome.status.clone(),
        p.outcome.final_verdict.clone(),
        policy_count,
        out_of_scope_count,
        budget_exceeded,
    );
    if p.outcome.basis != expected_basis {
        e.push(
            "outcome.basis is inconsistent with outcome.status / outcome.finalVerdict: expected the five recorded gating checks (runStatusPassed, finalVerdictPassOrAdvisory, noPolicyViolations, noOutOfScopeFiles, budgetNotExceeded) in that order with ok derived from recorded".to_string(),
        );
    }
    let (expected_verified, expected_reason) = derive_verified(&expected_basis);
    if p.outcome.verified != expected_verified {
        e.push(format!(
            "outcome.verified is {} but the recorded basis derives {expected_verified}",
            p.outcome.verified
        ));
    }
    if p.outcome.reason != expected_reason {
        e.push("outcome.reason does not match the recorded basis".to_string());
    }
    let expected_kind = if expected_verified { "recorded_pass" } else { "not_verified" };
    if p.outcome.verified_kind != expected_kind {
        e.push(format!("outcome.verifiedKind is {:?}, expected {expected_kind:?}", p.outcome.verified_kind));
    }
    if let Some(n) = policy_count {
        if n != p.changes.policy_violations.len() {
            e.push(format!(
                "outcome basis policyViolations count ({n}) differs from changes.policyViolations.len() ({})",
                p.changes.policy_violations.len()
            ));
        }
    }
    if let Some(n) = out_of_scope_count {
        if n != p.changes.out_of_scope_files.len() {
            e.push(format!(
                "outcome basis outOfScopeFiles count ({n}) differs from changes.outOfScopeFiles.len() ({})",
                p.changes.out_of_scope_files.len()
            ));
        }
    }
    let budget_from_changes = p.changes.budget.as_ref().and_then(|b| b.exceeded);
    if budget_exceeded != budget_from_changes {
        e.push(format!(
            "outcome basis budget.exceeded ({budget_exceeded:?}) differs from changes.budget.exceeded ({budget_from_changes:?})"
        ));
    }

    // verdict must be finalVerdict verbatim, or (only when absent) the last after snapshot verdict.
    let last_after_verdict = p
        .changes
        .attempts
        .last()
        .and_then(|a| a.after.as_ref())
        .and_then(|v| v.get("verdict"))
        .and_then(Value::as_str)
        .map(str::to_string);
    let (exp_verdict, exp_source) = match &p.outcome.final_verdict {
        Some(f) => (Some(f.clone()), "finalVerdict"),
        None => match last_after_verdict {
            Some(v) => (Some(v), "lastAttemptAfter"),
            None => (None, "notRecorded"),
        },
    };
    if p.outcome.verdict != exp_verdict {
        e.push("outcome.verdict is inconsistent with outcome.finalVerdict and the last recorded after snapshot".to_string());
    }
    if p.outcome.verdict_source != exp_source {
        e.push(format!("outcome.verdictSource is {:?}, expected {exp_source:?}", p.outcome.verdict_source));
    }

    // --- changes -----------------------------------------------------------------
    let available = p.changes.attempts.iter().filter(|a| a.before_after_available).count();
    if p.changes.snapshots_recorded != available {
        e.push(format!(
            "changes.snapshotsRecorded ({}) differs from attempts with beforeAfterAvailable=true ({available})",
            p.changes.snapshots_recorded
        ));
    }
    if p.changes.before_after_available != (available > 0) {
        e.push("changes.beforeAfterAvailable must be true exactly when some attempt has beforeAfterAvailable=true".to_string());
    }
    let exp_legacy = !p.changes.attempts.is_empty() && !p.changes.before_after_available;
    if p.changes.legacy_snapshot != exp_legacy {
        e.push(format!(
            "changes.legacySnapshot is {}, expected {exp_legacy} (attempts present and no before/after pair available)",
            p.changes.legacy_snapshot
        ));
    }
    for (i, a) in p.changes.attempts.iter().enumerate() {
        match a.snapshot_status.as_str() {
            "recorded" => {
                if !(a.before_after_available && a.before.is_some() && a.after.is_some()) {
                    e.push(format!(
                        "changes.attempts[{i}]: snapshotStatus=recorded requires beforeAfterAvailable=true and non-null before/after"
                    ));
                }
            }
            "missing" => {
                if a.before_after_available || a.before.is_some() || a.after.is_some() {
                    e.push(format!(
                        "changes.attempts[{i}]: snapshotStatus=missing requires beforeAfterAvailable=false and null before/after"
                    ));
                }
            }
            "incomplete" => {
                if a.before_after_available || (a.before.is_none() && a.after.is_none()) {
                    e.push(format!(
                        "changes.attempts[{i}]: snapshotStatus=incomplete requires beforeAfterAvailable=false and at least one recorded snapshot"
                    ));
                }
            }
            other => e.push(format!("changes.attempts[{i}]: unknown snapshotStatus {other:?}")),
        }
        if let Some(pf) = &a.prompt_file {
            if !safe_relative(pf) {
                e.push(format!("changes.attempts[{i}].promptFile is not a safe relative path: {pf:?}"));
            }
        }
    }
    for (i, f) in p.changes.changed_files.iter().enumerate() {
        if f.path.is_empty() {
            e.push(format!("changes.changedFiles[{i}].path is empty"));
        }
    }

    // --- validation --------------------------------------------------------------
    if p.validation.checks_executed != p.validation.commands.len() {
        e.push(format!(
            "validation.checksExecuted ({}) differs from validation.commands.len() ({})",
            p.validation.checks_executed,
            p.validation.commands.len()
        ));
    }
    let count = |status: &str| p.validation.commands.iter().filter(|c| c.status == status).count();
    let pass = count("pass");
    let fail = count("fail");
    let timeout = count("timeout");
    let unknown = p.validation.commands.len().saturating_sub(pass + fail + timeout);
    if p.validation.checks_passed != pass {
        e.push(format!("validation.checksPassed is {}, expected {pass}", p.validation.checks_passed));
    }
    if p.validation.checks_failed != fail {
        e.push(format!("validation.checksFailed is {}, expected {fail}", p.validation.checks_failed));
    }
    if p.validation.checks_timed_out != timeout {
        e.push(format!("validation.checksTimedOut is {}, expected {timeout}", p.validation.checks_timed_out));
    }
    if p.validation.checks_unknown_status != unknown {
        e.push(format!(
            "validation.checksUnknownStatus is {}, expected {unknown}",
            p.validation.checks_unknown_status
        ));
    }
    if p.validation.evidence_gaps_count + p.validation.proof_gaps_count != p.validation.gaps.len() {
        e.push(format!(
            "validation.evidenceGapsCount ({}) + proofGapsCount ({}) != gaps.len() ({})",
            p.validation.evidence_gaps_count,
            p.validation.proof_gaps_count,
            p.validation.gaps.len()
        ));
    }
    for (i, g) in p.validation.gaps.iter().enumerate() {
        if g.id.is_empty() || g.kind.is_empty() || g.message.is_empty() {
            e.push(format!("validation.gaps[{i}] has an empty id, kind or message"));
        }
    }
    let exp_vc = p
        .changes
        .attempts
        .last()
        .and_then(|a| a.after.as_ref())
        .and_then(|v| v.get("verificationComplete"))
        .and_then(Value::as_bool);
    if p.validation.verification_complete != exp_vc {
        e.push("validation.verificationComplete does not match the final attempt's after snapshot".to_string());
    }
    let exp_vc_source = if exp_vc.is_some() {
        "lastAttemptAfter.verificationComplete"
    } else {
        "notRecorded"
    };
    if p.validation.verification_complete_source != exp_vc_source {
        e.push(format!(
            "validation.verificationCompleteSource is {:?}, expected {exp_vc_source:?}",
            p.validation.verification_complete_source
        ));
    }

    // --- evidenceRefs ------------------------------------------------------------
    if !is_sha256_hex(&p.evidence_refs.evidence_hash) {
        e.push("evidenceRefs.evidenceHash is not a 64-character lowercase sha256 hex".to_string());
    }
    if p.evidence_refs.evidence_ids.is_empty() {
        e.push("evidenceRefs.evidenceIds is empty".to_string());
    }
    if let Some(ap) = &p.evidence_refs.prompt.active_prompt {
        check_prompt_ref(&ap.path, &ap.sha256, "evidenceRefs.prompt.activePrompt", 0, &mut e);
    }
    for (i, ap) in p.evidence_refs.prompt.attempt_prompts.iter().enumerate() {
        check_prompt_ref(&ap.path, &ap.sha256, "evidenceRefs.prompt.attemptPrompts", i, &mut e);
    }
    if let Some(approval) = &p.evidence_refs.approval {
        if !safe_relative(&approval.path) {
            e.push(format!(
                "evidenceRefs.approval.path is not a safe repo-relative path: {:?}",
                approval.path
            ));
        }
        match (
            approval.active_prompt_hash_matches,
            &approval.active_prompt_hash,
            &approval.active_prompt_sha256,
        ) {
            (Some(m), Some(h), Some(a)) => {
                if m != h.eq_ignore_ascii_case(a) {
                    e.push("evidenceRefs.approval.activePromptHashMatches does not equal the recorded hash comparison".to_string());
                }
            }
            (Some(_), _, _) => {
                e.push("evidenceRefs.approval.activePromptHashMatches is set but activePromptHash/activePromptSha256 is missing".to_string());
            }
            _ => {}
        }
    }

    // --- artifacts ---------------------------------------------------------------
    if p.artifacts.is_empty() {
        e.push("artifacts is empty (at least the run record / assessment artifacts are required)".to_string());
    }
    for (i, a) in p.artifacts.iter().enumerate() {
        if !safe_relative(&a.path) {
            e.push(format!("artifacts[{i}].path is not a safe repo-relative path: {:?}", a.path));
        }
        if !is_sha256_hex(&a.sha256) {
            e.push(format!("artifacts[{i}].sha256 is not a 64-character lowercase sha256 hex: {:?}", a.sha256));
        }
        if a.role.is_empty() {
            e.push(format!("artifacts[{i}].role is empty"));
        }
    }

    // --- limitations -------------------------------------------------------------
    if p.limitations.is_empty() || p.limitations.iter().any(|l| l.trim().is_empty()) {
        e.push("limitations must be a non-empty array of non-empty strings".to_string());
    }

    e
}

// ---------------------------------------------------------------------------
// CLI entry points (called from src/main.rs)
// ---------------------------------------------------------------------------

/// `atlas proof [PATH] [--run <ID>] [--json] [--out <FILE>]`.
///
/// Exit codes: 0 when a proof could be built and written/printed, regardless of
/// `outcome.verified` (a reporter, not a gate); 2 on any input/IO error (the
/// error is reported by `main` on stderr). `--out` is the only write and is
/// written atomically only after the proof has been built in memory.
pub fn run_create(root: &Path, opts: &ProofOptions) -> Result<i32> {
    let proof = generate_proof(root, opts.run.as_deref())?;
    let pretty = serde_json::to_string_pretty(&proof).context("serialize change proof")?;
    let mut bytes = pretty.clone().into_bytes();
    bytes.push(b'\n');
    if let Some(out) = opts.out.as_ref() {
        atomic_write(out, &bytes).with_context(|| format!("write proof file {}", out.display()))?;
    }
    if opts.json {
        print!("{pretty}\n");
    } else {
        print!("{}", render_text(&proof));
    }
    Ok(0)
}

/// `atlas proof verify <FILE> [--json]`.
///
/// Exit codes: 0 valid proof; 1 readable file whose content is not a valid,
/// hash-consistent, internally consistent proof (tampered / invalid JSON /
/// wrong kind / missing fields); 2 when the file cannot be read (the error is
/// reported by `main` on stderr) or on CLI usage errors. Read-only.
pub fn run_verify(file: &Path, json: bool) -> Result<i32> {
    let bytes = fs::read(file).with_context(|| format!("read proof file {}", file.display()))?;
    let parsed = serde_json::from_slice::<Value>(strip_bom(&bytes));
    let (valid, errors, stored_hash, computed_hash) = match parsed {
        Ok(value) => {
            let errors = verify_proof_value(&value);
            let stored = value.get("proofHash").and_then(Value::as_str).map(str::to_string);
            let computed = compute_proof_hash(&value).ok();
            (errors.is_empty(), errors, stored, computed)
        }
        Err(err) => (false, vec![format!("invalid JSON: {err}")], None, None),
    };
    let hash_matches = match (&stored_hash, &computed_hash) {
        (Some(a), Some(b)) => a == b && is_sha256_hex(a),
        _ => false,
    };
    let report = json!({
        "valid": valid,
        "errors": errors,
        "proofHash": stored_hash,
        "computedProofHash": computed_hash,
        "hashMatches": hash_matches,
        "note": VERIFY_NOTE,
    });
    if json {
        println!("{}", serde_json::to_string_pretty(&report).context("serialize verify report")?);
    } else if valid {
        println!("Proof OK - {}", file.display());
        if let Some(h) = report["proofHash"].as_str() {
            println!("  proofHash: {h}");
        }
        println!("  {VERIFY_NOTE}");
    } else {
        println!("Proof INVALID - {}", file.display());
        if let Some(errs) = report["errors"].as_array() {
            for err in errs {
                println!("  - {}", err.as_str().unwrap_or("(non-string error)"));
            }
        }
        println!("  {VERIFY_NOTE}");
    }
    Ok(if valid { 0 } else { 1 })
}

// ---------------------------------------------------------------------------
// Human-readable summary
// ---------------------------------------------------------------------------

fn num_or(v: Option<usize>) -> String {
    match v {
        Some(n) => n.to_string(),
        None => "n/a".to_string(),
    }
}

fn opt_or<'a>(v: &'a Option<String>, fallback: &'a str) -> &'a str {
    v.as_deref().unwrap_or(fallback)
}

/// Deterministic human summary for `atlas proof` without `--json`. The JSON
/// document is always the complete machine-readable truth.
pub fn render_text(p: &ChangeProof) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "AutoAtlas Change Proof - {}", p.subject.repo_name);
    let _ = writeln!(out, "  run: {} ({})", p.subject.run_id, p.subject.run_dir);
    let _ = writeln!(
        out,
        "  status: {} | mode: {}",
        opt_or(&p.subject.status, "not recorded"),
        opt_or(&p.subject.mode, "not recorded")
    );
    let _ = writeln!(out, "  proofHash: {}", p.proof_hash);
    let _ = writeln!(out, "  hash: {} [self-integrity only; NOT a signature]", PROOF_HASH_ALGORITHM);
    let _ = writeln!(out, "  verified: {} ({})", p.outcome.verified, p.outcome.verified_kind);
    let _ = writeln!(out, "  reason: {}", p.outcome.reason);
    let _ = writeln!(
        out,
        "  verdict: {} (source: {}) | blocking {} | advisory {}",
        opt_or(&p.outcome.verdict, "not recorded"),
        p.outcome.verdict_source,
        num_or(p.outcome.blocking),
        num_or(p.outcome.advisory)
    );
    let _ = writeln!(out, "  changes: {} file(s)", p.changes.changed_files.len());
    for f in &p.changes.changed_files {
        let _ = writeln!(out, "    - {} ({})", f.path, f.status);
    }
    let _ = writeln!(
        out,
        "  scope: {} file(s) | outOfScopeFiles {} | policyViolations {} | revertedFiles {}",
        p.changes.scope.len(),
        p.changes.out_of_scope_files.len(),
        p.changes.policy_violations.len(),
        p.changes.reverted_files.len()
    );
    let _ = writeln!(
        out,
        "  attempts: {} | snapshotsRecorded {} | beforeAfterAvailable {} | legacySnapshot {}",
        p.changes.attempts.len(),
        p.changes.snapshots_recorded,
        p.changes.before_after_available,
        p.changes.legacy_snapshot
    );
    let _ = writeln!(
        out,
        "  validation: commands {} ({} pass, {} fail, {} timeout, {} unknown status) | gaps {} | verificationComplete {} (source: {})",
        p.validation.checks_executed,
        p.validation.checks_passed,
        p.validation.checks_failed,
        p.validation.checks_timed_out,
        p.validation.checks_unknown_status,
        p.validation.gaps.len(),
        match p.validation.verification_complete {
            Some(b) => b.to_string(),
            None => "null".to_string(),
        },
        p.validation.verification_complete_source
    );
    for g in &p.validation.gaps {
        let _ = writeln!(out, "    gap [{}] {}", g.kind, g.message);
    }
    let _ = writeln!(
        out,
        "  evidence: {} referenced event(s) | evidenceHash {}",
        p.evidence_refs.evidence_ids.len(),
        p.evidence_refs.evidence_hash
    );
    match &p.evidence_refs.prompt.active_prompt {
        Some(a) => {
            let _ = writeln!(out, "  active prompt: {} (sha256 {}, {} bytes)", a.path, a.sha256, a.bytes);
        }
        None => {
            let _ = writeln!(out, "  active prompt: not recorded or not found");
        }
    }
    let _ = writeln!(out, "  attempt prompts hashed: {}", p.evidence_refs.prompt.attempt_prompts.len());
    if let Some(ap) = &p.evidence_refs.approval {
        let _ = writeln!(
            out,
            "  approval record: {} (recorded metadata only; activePromptHashMatches {:?})",
            ap.path, ap.active_prompt_hash_matches
        );
    }
    let _ = writeln!(out, "  artifacts hashed: {}", p.artifacts.len());
    let _ = writeln!(out, "  limitations recorded: {}", p.limitations.len());
    let _ = writeln!(
        out,
        "  note: recorded-evidence summary, not a re-verification; proofHash is a self-integrity checksum, not a signature. Run `atlas proof verify <FILE>` to check self-integrity."
    );
    out
}

// ---------------------------------------------------------------------------
// Optional Ed25519 signatures: `atlas proof keygen` / `sign` / `verify --signature`
// ---------------------------------------------------------------------------
//
// Trust model (also in docs/CHANGE_PROOF.md and docs/en/CHANGE_PROOF.md):
// * A signature proves that the holder of the private key matching the public key
//   signed the domain-separated byte string derived from this proof's proofHash.
// * It does NOT prove the signer's identity, the signing time, transparency-log
//   inclusion, or that the recorded facts are true; verify still does not read
//   the repository or re-run anything.
// * `verify` accepts ONLY a public key supplied explicitly by the caller
//   (`--public-key`). The publicKey embedded in the signature file is never
//   trusted as identity: it must equal the explicit key.
// * Public-key distribution/trust, revocation, transparency logs and trusted
//   timestamps are NOT implemented.

/// `schema` of a signature JSON document.
pub const SIGNATURE_SCHEMA: &str = "autoatlas.change_proof_signature";
/// Schema version of the signature / key documents.
pub const SIGNATURE_SCHEMA_VERSION: &str = "1";
/// `schema` of the private key JSON written by `atlas proof keygen`.
pub const PRIVATE_KEY_SCHEMA: &str = "autoatlas.ed25519_private_key";
/// `schema` of the public key JSON written by `atlas proof keygen`.
pub const PUBLIC_KEY_SCHEMA: &str = "autoatlas.ed25519_public_key";
/// `schemaVersion` of the key documents.
pub const KEY_SCHEMA_VERSION: &str = "1";
/// The only signature algorithm supported by this MVP.
pub const ED25519_ALGORITHM: &str = "ed25519";
/// Domain-separation prefix for signed bytes: ASCII `autoatlas.change_proof.signature.v1`
/// followed by one NUL byte (`0x00`). The signed message is exactly
/// `SIGNATURE_DOMAIN || raw32(proofHash)` = 36 + 32 = 68 bytes.
pub const SIGNATURE_DOMAIN: &[u8] = b"autoatlas.change_proof.signature.v1\0";

/// `note` placed in signature documents.
pub const SIGNATURE_DOC_NOTE: &str = "Ed25519 signature over the domain-separated proofHash only (message = ASCII 'autoatlas.change_proof.signature.v1' + NUL + the 32 raw bytes of proofHash). It proves possession of the private key matching publicKey; it does not prove identity, signing time, transparency-log inclusion, or that the recorded facts are true.";
/// `note` in the verify report / human output when a signature is checked.
pub const SIGNED_VERIFY_NOTE: &str = "self-integrity + optional Ed25519 signature: the proof structure, internal consistency and proofHash were checked, and the signature was verified against the EXPLICITLY SUPPLIED public key. This proves only that the holder of the matching private key signed this proofHash; it does NOT prove the signer's identity, signing time, or that the recorded facts are true, and it does not re-verify the run. Public-key trust/distribution, transparency logs and trusted timestamps are not provided.";
/// `note` in the `signature` block of the verify report.
pub const SIGNATURE_BLOCK_NOTE: &str = "verified only against the --public-key explicitly supplied by the caller; the publicKey embedded in the signature file is never trusted as identity.";
/// `note` in the `atlas proof keygen --json` summary.
pub const KEYGEN_NOTE: &str = "The private key was written only to the private-key file and is never printed. Keep it secret. Publish the public key through a channel you trust; this tool does not establish trust in a public key.";
/// `note` in the `atlas proof sign` human summary.
pub const SIGN_NOTE: &str = "The signature covers proofHash only (domain-separated); it does not re-verify the proof's facts and does not prove identity or signing time. The proof file itself was not modified.";
/// `note` inside the private key file.
pub const PRIVATE_KEY_NOTE: &str = "PRIVATE KEY MATERIAL: anyone holding this 32-byte seed can sign Change Proofs as this keyId. Keep this file secret; never commit it or paste it into reports. Unix permissions are set to 0600 best-effort; on Windows the file relies on the user-profile ACLs.";

/// Private key JSON written by `atlas proof keygen`.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PrivateKeyFile {
    pub schema: String,
    pub schema_version: String,
    pub algorithm: String,
    /// 32-byte Ed25519 seed, 64 lower-case hex chars.
    pub private_key: String,
    /// 32-byte Ed25519 public key, 64 lower-case hex chars.
    pub public_key: String,
    /// `sha256:<hex>` of the 32 raw public-key bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Public key JSON written by `atlas proof keygen` (the file accepted by `--public-key`).
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PublicKeyFile {
    pub schema: String,
    pub schema_version: String,
    pub algorithm: String,
    pub public_key: String,
    pub key_id: String,
}

/// Signature JSON written by `atlas proof sign` and read by `atlas proof verify --signature`.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SignatureDoc {
    pub schema: String,
    pub schema_version: String,
    pub algorithm: String,
    /// The proofHash this signature is over (64 lower-case hex).
    pub proof_hash: String,
    /// 32-byte Ed25519 public key, 64 lower-case hex.
    pub public_key: String,
    /// `sha256:<hex>` of the 32 raw public-key bytes (optional on read; always written).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_id: Option<String>,
    /// 64-byte Ed25519 signature, 128 lower-case hex.
    pub signature: String,
    /// Hex of the exact signed message (`SIGNATURE_DOMAIN || raw32(proofHash)`); optional on read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(out, "{b:02x}");
    }
    out
}

fn decode_hex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let raw = s.as_bytes();
    let mut out = Vec::with_capacity(raw.len() / 2);
    for pair in raw.chunks_exact(2) {
        let hi = (pair[0] as char).to_digit(16)? as u8;
        let lo = (pair[1] as char).to_digit(16)? as u8;
        out.push((hi << 4) | lo);
    }
    Some(out)
}

fn decode_hex32(s: &str) -> Option<[u8; 32]> {
    decode_hex(s)?.try_into().ok()
}

fn decode_hex64(s: &str) -> Option<[u8; 64]> {
    decode_hex(s)?.try_into().ok()
}

/// keyId of an Ed25519 public key: `sha256:` + sha256 hex of the 32 raw public-key bytes.
pub fn ed25519_key_id(public_key: &[u8; 32]) -> String {
    format!("sha256:{}", sha256_hex(public_key))
}

/// Normalize a keyId written as `sha256:<64 hex>` or bare `<64 hex>` (case-insensitive)
/// to `sha256:<lower hex>`. Returns `None` for any other shape.
fn normalize_key_id(s: &str) -> Option<String> {
    let raw = s.strip_prefix("sha256:").unwrap_or(s);
    let lower = raw.to_ascii_lowercase();
    if is_sha256_hex(&lower) {
        Some(format!("sha256:{lower}"))
    } else {
        None
    }
}

/// The exact byte string that `atlas proof sign` signs:
/// `SIGNATURE_DOMAIN || raw32(decoded proofHash)` (36 + 32 = 68 bytes).
/// `proof_hash` must be a 64-character lower-case hex sha256.
pub fn signature_message(proof_hash: &str) -> Result<Vec<u8>> {
    if !is_sha256_hex(proof_hash) {
        bail!("proofHash must be a 64-character lowercase hex sha256, got {:?}", proof_hash);
    }
    let raw = decode_hex32(proof_hash).context("proofHash is not valid hex")?;
    let mut message = Vec::with_capacity(SIGNATURE_DOMAIN.len() + raw.len());
    message.extend_from_slice(SIGNATURE_DOMAIN);
    message.extend_from_slice(&raw);
    Ok(message)
}

fn default_public_key_path(private_out: &Path) -> PathBuf {
    let s = private_out.to_string_lossy();
    match s.strip_suffix(".json") {
        Some(stem) => PathBuf::from(format!("{stem}.pub.json")),
        None => PathBuf::from(format!("{s}.pub.json")),
    }
}

fn same_file(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

struct LoadedPrivateKey {
    signing: SigningKey,
    public_bytes: [u8; 32],
    key_id: String,
}

/// Parse + validate a private key file's bytes. Errors are content problems
/// (the file was readable); callers map them to exit 1 and never echo the seed.
fn parse_private_key_bytes(bytes: &[u8]) -> std::result::Result<LoadedPrivateKey, String> {
    let doc: PrivateKeyFile =
        serde_json::from_slice(strip_bom(bytes)).map_err(|e| format!("private key file is not a valid private-key JSON document: {e}"))?;
    if doc.schema != PRIVATE_KEY_SCHEMA {
        return Err(format!("private key schema is {:?}, expected {PRIVATE_KEY_SCHEMA:?}", doc.schema));
    }
    if doc.schema_version != KEY_SCHEMA_VERSION {
        return Err(format!("private key schemaVersion is {:?}, expected {KEY_SCHEMA_VERSION:?}", doc.schema_version));
    }
    if doc.algorithm != ED25519_ALGORITHM {
        return Err(format!("private key algorithm is {:?}, expected {ED25519_ALGORITHM:?}", doc.algorithm));
    }
    let seed = decode_hex32(&doc.private_key).ok_or_else(|| "privateKey must be 64 hex characters (a 32-byte Ed25519 seed)".to_string())?;
    let declared_public =
        decode_hex32(&doc.public_key).ok_or_else(|| "publicKey must be 64 hex characters (32 raw bytes)".to_string())?;
    let signing = SigningKey::from_bytes(&seed);
    let public_bytes = signing.verifying_key().to_bytes();
    if public_bytes != declared_public {
        return Err("publicKey in the private key file does not match the public key derived from privateKey".to_string());
    }
    let key_id = ed25519_key_id(&public_bytes);
    if let Some(declared) = &doc.key_id {
        match normalize_key_id(declared) {
            Some(normalized) if normalized == key_id => {}
            _ => {
                return Err(format!(
                    "keyId {declared:?} does not match sha256 of the public key derived from privateKey ({key_id})"
                ))
            }
        }
    }
    Ok(LoadedPrivateKey { signing, public_bytes, key_id })
}

/// Parse a public key JSON document (as written by `keygen --public-out`). Tolerates
/// minimal `{ "publicKey": "<64 hex>" }` objects; if `algorithm` / `schema` / `keyId`
/// are present they must be consistent. A private key file is explicitly rejected.
fn parse_public_key_bytes(bytes: &[u8]) -> std::result::Result<[u8; 32], String> {
    let value: Value = serde_json::from_slice(strip_bom(bytes)).map_err(|e| format!("public key file is not valid JSON: {e}"))?;
    let Some(obj) = value.as_object() else {
        return Err("public key JSON must be an object".to_string());
    };
    if let Some(schema) = obj.get("schema").and_then(Value::as_str) {
        if schema == PRIVATE_KEY_SCHEMA {
            return Err(
                "a private key file was passed as --public-key; pass the public key JSON (or the 64-hex public key) instead".to_string(),
            );
        }
        if schema != PUBLIC_KEY_SCHEMA {
            return Err(format!("public key JSON schema is {schema:?}, expected {PUBLIC_KEY_SCHEMA:?}"));
        }
    }
    if let Some(algorithm) = obj.get("algorithm").and_then(Value::as_str) {
        if algorithm != ED25519_ALGORITHM {
            return Err(format!("public key algorithm is {algorithm:?}, expected {ED25519_ALGORITHM:?}"));
        }
    }
    let pk_hex = obj
        .get("publicKey")
        .and_then(Value::as_str)
        .ok_or_else(|| "public key JSON must contain a `publicKey` hex string".to_string())?;
    let pk = decode_hex32(pk_hex).ok_or_else(|| "publicKey must be 64 hex characters (32 raw bytes)".to_string())?;
    let expected = ed25519_key_id(&pk);
    if let Some(key_id) = obj.get("keyId").and_then(Value::as_str) {
        match normalize_key_id(key_id) {
            Some(normalized) if normalized == expected => {}
            _ => return Err(format!("public key JSON keyId ({key_id:?}) does not match sha256 of its publicKey ({expected})")),
        }
    }
    Ok(pk)
}

/// Load the `--public-key <pub.json|64hex>` argument. Outer `Err` = I/O failure
/// reading a key file (exit 2); inner `Err` = readable but invalid key content (exit 1).
fn load_public_key_arg(arg: &str) -> Result<std::result::Result<[u8; 32], String>> {
    let trimmed = arg.trim();
    if trimmed.len() == 64 && trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Ok(decode_hex32(trimmed).ok_or_else(|| "the supplied 64-hex public key is not valid".to_string()));
    }
    let path = Path::new(arg);
    let bytes = fs::read(path).with_context(|| format!("read public key file {}", path.display()))?;
    Ok(parse_public_key_bytes(&bytes))
}

fn write_failure(json: bool, signed: bool, errors: Vec<String>) -> Result<i32> {
    if json {
        let report = json!({"signed": signed, "errors": errors});
        println!("{}", serde_json::to_string_pretty(&report).context("serialize failure report")?);
    } else {
        for err in &errors {
            eprintln!("error: cannot sign: {err}");
        }
    }
    Ok(1)
}

/// `atlas proof keygen --out <private.json> [--public-out <public.json>] [--force] [--json]`.
///
/// Generates a fresh Ed25519 key pair with the OS RNG. Writes the private key JSON
/// (never printed) and the public key JSON (default: `<private>.pub.json`).
/// Exit codes: 0 generated; 2 for I/O problems or when a target already exists
/// without `--force` (refuses to overwrite; the error names the file).
pub fn run_keygen(out: &Path, public_out: Option<&Path>, force: bool, json: bool) -> Result<i32> {
    let public_path: PathBuf = match public_out {
        Some(p) => p.to_path_buf(),
        None => default_public_key_path(out),
    };
    if same_file(out, &public_path) {
        bail!("--out and --public-out must be different files (both are {})", out.display());
    }
    if !force {
        if out.exists() {
            bail!(
                "refusing to overwrite existing private key file {} (pass --force to overwrite)",
                out.display()
            );
        }
        if public_path.exists() {
            bail!(
                "refusing to overwrite existing public key file {} (pass --force to overwrite)",
                public_path.display()
            );
        }
    }

    let mut seed = [0u8; 32];
    let mut rng = OsRng;
    rng.fill_bytes(&mut seed);
    let signing = SigningKey::from_bytes(&seed);
    let public_bytes = signing.verifying_key().to_bytes();
    let private_hex = hex_encode(&seed);
    let public_hex = hex_encode(&public_bytes);
    let key_id = ed25519_key_id(&public_bytes);

    let private_doc = PrivateKeyFile {
        schema: PRIVATE_KEY_SCHEMA.to_string(),
        schema_version: KEY_SCHEMA_VERSION.to_string(),
        algorithm: ED25519_ALGORITHM.to_string(),
        private_key: private_hex,
        public_key: public_hex.clone(),
        key_id: Some(key_id.clone()),
        note: Some(PRIVATE_KEY_NOTE.to_string()),
    };
    let public_doc = PublicKeyFile {
        schema: PUBLIC_KEY_SCHEMA.to_string(),
        schema_version: KEY_SCHEMA_VERSION.to_string(),
        algorithm: ED25519_ALGORITHM.to_string(),
        public_key: public_hex.clone(),
        key_id: key_id.clone(),
    };
    let private_text = format!(
        "{}\n",
        serde_json::to_string_pretty(&private_doc).context("serialize private key document")?
    );
    let public_text = format!(
        "{}\n",
        serde_json::to_string_pretty(&public_doc).context("serialize public key document")?
    );

    // Build both documents in memory first, then write. Private key first, public
    // second; if the public write fails we remove the just-created private key when
    // it did not overwrite anything.
    atomic_write(out, private_text.as_bytes()).with_context(|| format!("write private key file {}", out.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(out, fs::Permissions::from_mode(0o600));
    }
    if let Err(e) = atomic_write(&public_path, public_text.as_bytes()) {
        if !force {
            let _ = fs::remove_file(out);
        }
        return Err(e).with_context(|| format!("write public key file {}", public_path.display()));
    }

    let summary = json!({
        "generated": true,
        "algorithm": ED25519_ALGORITHM,
        "publicKey": public_hex,
        "keyId": key_id,
        "privateKeyFile": out.display().to_string(),
        "publicKeyFile": public_path.display().to_string(),
        "privateKeyPrinted": false,
        "note": KEYGEN_NOTE,
    });
    if json {
        println!("{}", serde_json::to_string_pretty(&summary).context("serialize keygen summary")?);
    } else {
        println!("Ed25519 key pair generated.");
        println!("  private key: {}", out.display());
        println!("  public key:  {}", public_path.display());
        if let Some(k) = summary["publicKey"].as_str() {
            println!("  publicKey: {k}");
        }
        if let Some(k) = summary["keyId"].as_str() {
            println!("  keyId: {k}");
        }
        println!("  note: {KEYGEN_NOTE}");
        println!("  (the private key seed is only in the private-key file; it is never printed)");
    }
    Ok(0)
}

/// `atlas proof sign <PROOF.json> --key <private.json> [--out <sig.json>] [--json]`.
///
/// Refuses (exit 1, no signature written) when the proof fails self-integrity or
/// the private key document is invalid. Unreadable proof/key files are I/O errors
/// (exit 2, reported by `main`). The proof file is never modified. Default output:
/// `<PROOF.json>.sig.json`. On success `--json` prints exactly the signature JSON
/// written to the output file.
pub fn run_sign(proof_file: &Path, key_file: &Path, out: Option<&Path>, json: bool) -> Result<i32> {
    let proof_bytes = fs::read(proof_file).with_context(|| format!("read proof file {}", proof_file.display()))?;
    let key_bytes = fs::read(key_file).with_context(|| format!("read private key file {}", key_file.display()))?;

    let proof_value = match serde_json::from_slice::<Value>(strip_bom(&proof_bytes)) {
        Ok(v) => v,
        Err(err) => return write_failure(json, false, vec![format!("invalid JSON in proof: {err}")]),
    };
    let self_errors = verify_proof_value(&proof_value);
    if !self_errors.is_empty() {
        let errors: Vec<String> = self_errors
            .into_iter()
            .map(|e| format!("proof self-integrity failed: {e}"))
            .collect();
        return write_failure(json, false, errors);
    }
    let proof_hash = proof_value.get("proofHash").and_then(Value::as_str).unwrap_or("").to_string();
    let loaded = match parse_private_key_bytes(&key_bytes) {
        Ok(k) => k,
        Err(msg) => return write_failure(json, false, vec![format!("invalid private key: {msg}")]),
    };
    let message = match signature_message(&proof_hash) {
        Ok(m) => m,
        Err(e) => return write_failure(json, false, vec![format!("proofHash cannot be signed: {e:#}")]),
    };
    let signature = loaded.signing.sign(&message);
    let doc = SignatureDoc {
        schema: SIGNATURE_SCHEMA.to_string(),
        schema_version: SIGNATURE_SCHEMA_VERSION.to_string(),
        algorithm: ED25519_ALGORITHM.to_string(),
        proof_hash: proof_hash.clone(),
        public_key: hex_encode(&loaded.public_bytes),
        key_id: Some(loaded.key_id.clone()),
        signature: hex_encode(&signature.to_bytes()),
        message: Some(hex_encode(&message)),
        note: Some(SIGNATURE_DOC_NOTE.to_string()),
    };
    let pretty = serde_json::to_string_pretty(&doc).context("serialize change proof signature")?;
    let out_path: PathBuf = match out {
        Some(p) => p.to_path_buf(),
        None => PathBuf::from(format!("{}.sig.json", proof_file.display())),
    };
    if same_file(&out_path, proof_file) {
        bail!(
            "refusing to write the signature over the proof file itself ({}); pass a different --out",
            proof_file.display()
        );
    }
    let mut bytes = pretty.clone().into_bytes();
    bytes.push(b'\n');
    atomic_write(&out_path, &bytes).with_context(|| format!("write signature file {}", out_path.display()))?;

    if json {
        print!("{pretty}\n");
    } else {
        println!("Change Proof signed - {}", proof_file.display());
        println!("  signature file: {}", out_path.display());
        println!("  algorithm: {ED25519_ALGORITHM}");
        println!("  keyId: {}", loaded.key_id);
        println!("  proofHash: {proof_hash}");
        println!("  publicKey: {}", hex_encode(&loaded.public_bytes));
        println!("  note: {SIGN_NOTE}");
    }
    Ok(0)
}

/// `atlas proof verify <FILE> [--signature <sig.json>] [--public-key <pub.json|64hex>] [--json]`.
///
/// With no signature flags this is exactly [`run_verify`] (old behavior/output/exit
/// codes). With both flags it first checks proof self-integrity, then verifies the
/// Ed25519 signature **against the explicitly supplied public key** (the embedded
/// `publicKey` in the signature file must match it; it is never trusted as identity).
///
/// Exit codes: 0 valid (and, in signed mode, signature verified); 1 readable but
/// invalid/tampered/mismatched; 2 unreadable proof/signature/public-key file, a
/// missing companion flag, or other I/O error.
pub fn run_verify_signed(
    file: &Path,
    json: bool,
    signature: Option<&Path>,
    public_key: Option<&str>,
) -> Result<i32> {
    match (signature, public_key) {
        (None, None) => return run_verify(file, json),
        (Some(_), None) => bail!(
            "--signature requires --public-key (the publicKey embedded in the signature file is not trusted as identity)"
        ),
        (None, Some(_)) => bail!("--public-key requires --signature (there is no signature to verify)"),
        (Some(sig_file), Some(pk_arg)) => {
            let bytes = fs::read(file).with_context(|| format!("read proof file {}", file.display()))?;
            let parsed = serde_json::from_slice::<Value>(strip_bom(&bytes));
            let (self_errors, stored_hash, computed_hash) = match parsed {
                Ok(value) => {
                    let errs = verify_proof_value(&value);
                    let stored = value.get("proofHash").and_then(Value::as_str).map(str::to_string);
                    let computed = compute_proof_hash(&value).ok();
                    (errs, stored, computed)
                }
                Err(err) => (vec![format!("invalid JSON: {err}")], None, None),
            };
            let hash_matches = match (&stored_hash, &computed_hash) {
                (Some(a), Some(b)) => a == b && is_sha256_hex(a),
                _ => false,
            };

            // Read the signature file and the explicit public key first: unreadable
            // files are I/O errors (exit 2). Content problems become exit-1 errors.
            let sig_bytes = fs::read(sig_file).with_context(|| format!("read signature file {}", sig_file.display()))?;
            let mut sig_errors: Vec<String> = Vec::new();
            let mut key_id: Option<String> = None;
            let mut public_key_hex: Option<String> = None;
            let mut sig_proof_hash: Option<String> = None;
            let mut matches_proof_hash: Option<bool> = None;
            let mut public_key_matches: Option<bool> = None;

            let explicit_key: Option<[u8; 32]> = match load_public_key_arg(pk_arg)? {
                Ok(bytes) => {
                    key_id = Some(ed25519_key_id(&bytes));
                    public_key_hex = Some(hex_encode(&bytes));
                    Some(bytes)
                }
                Err(msg) => {
                    sig_errors.push(format!("public key: {msg}"));
                    None
                }
            };

            let doc: Option<SignatureDoc> = match serde_json::from_slice::<SignatureDoc>(strip_bom(&sig_bytes)) {
                Ok(d) => Some(d),
                Err(e) => {
                    sig_errors.push(format!(
                        "signature JSON is not a valid autoatlas.change_proof_signature document: {e}"
                    ));
                    None
                }
            };

            if let Some(d) = &doc {
                if d.schema != SIGNATURE_SCHEMA {
                    sig_errors.push(format!("signature schema is {:?}, expected {SIGNATURE_SCHEMA:?}", d.schema));
                }
                if d.schema_version != SIGNATURE_SCHEMA_VERSION {
                    sig_errors.push(format!(
                        "signature schemaVersion is {:?}, expected {SIGNATURE_SCHEMA_VERSION:?}",
                        d.schema_version
                    ));
                }
                if d.algorithm != ED25519_ALGORITHM {
                    sig_errors.push(format!(
                        "signature algorithm is {:?}, expected {ED25519_ALGORITHM:?}",
                        d.algorithm
                    ));
                }
                sig_proof_hash = Some(d.proof_hash.clone());

                // 1) the signature must be bound to THIS proof's proofHash.
                if !is_sha256_hex(&d.proof_hash) {
                    sig_errors.push(format!(
                        "signature.proofHash is not a 64-character lowercase sha256 hex: {:?}",
                        d.proof_hash
                    ));
                    matches_proof_hash = Some(false);
                } else if let Some(ph) = stored_hash.as_deref() {
                    let m = d.proof_hash == ph;
                    matches_proof_hash = Some(m);
                    if !m {
                        sig_errors.push(format!(
                            "signature.proofHash ({}) does not match the proof's proofHash ({ph})",
                            d.proof_hash
                        ));
                    }
                } else {
                    matches_proof_hash = Some(false);
                    sig_errors.push("the proof has no proofHash to bind the signature to".to_string());
                }

                let sig_arr: Option<[u8; 64]> = match decode_hex64(&d.signature) {
                    Some(a) => Some(a),
                    None => {
                        sig_errors.push("signature.signature must be 128 hex characters (64 raw bytes)".to_string());
                        None
                    }
                };
                let doc_pub = decode_hex32(&d.public_key);
                if doc_pub.is_none() {
                    sig_errors.push("signature.publicKey must be 64 hex characters (32 raw bytes)".to_string());
                }

                // 2) the embedded publicKey must equal the explicitly supplied key.
                match (explicit_key, doc_pub) {
                    (Some(ek), Some(dp)) => {
                        let m = ek == dp;
                        public_key_matches = Some(m);
                        if !m {
                            sig_errors.push("signature.publicKey does not match the explicitly supplied public key".to_string());
                        }
                    }
                    (Some(_), None) => public_key_matches = Some(false),
                    (None, _) => public_key_matches = None,
                }

                // 3) keyId must equal sha256 of the public-key bytes it claims.
                if let Some(kid) = &d.key_id {
                    match normalize_key_id(kid) {
                        Some(norm) => {
                            if let Some(ek) = &explicit_key {
                                let expected = ed25519_key_id(ek);
                                if norm != expected {
                                    sig_errors.push(format!(
                                        "signature.keyId ({kid}) does not match sha256 of the explicitly supplied public key ({expected})"
                                    ));
                                }
                            }
                            if let Some(dp) = &doc_pub {
                                let expected = ed25519_key_id(dp);
                                if norm != expected {
                                    sig_errors.push(format!(
                                        "signature.keyId ({kid}) does not match sha256 of signature.publicKey ({expected})"
                                    ));
                                }
                            }
                        }
                        None => sig_errors.push(format!("signature.keyId is not `sha256:<64 hex>` or 64 hex: {kid:?}")),
                    }
                }

                // 4) the optional message field, when present, must be the exact
                // domain-separated message for signature.proofHash.
                if let Some(msg_hex) = &d.message {
                    if let Ok(expected_msg) = signature_message(&d.proof_hash) {
                        if !msg_hex.eq_ignore_ascii_case(&hex_encode(&expected_msg)) {
                            sig_errors.push(
                                "signature.message does not equal the domain-separated message for signature.proofHash"
                                    .to_string(),
                            );
                        }
                    }
                }

                // 5) real Ed25519 verification (strict) with the EXPLICIT public key.
                if let (Some(ek), Some(sig_arr)) = (explicit_key, sig_arr) {
                    if is_sha256_hex(&d.proof_hash) {
                        match VerifyingKey::from_bytes(&ek) {
                            Ok(vk) => {
                                let msg = signature_message(&d.proof_hash).expect("validated proofHash");
                                let sg = Signature::from_bytes(&sig_arr);
                                if vk.verify_strict(&msg, &sg).is_err() {
                                    sig_errors.push(format!(
                                        "ed25519 signature verification failed against the explicitly supplied public key (keyId {})",
                                        ed25519_key_id(&ek)
                                    ));
                                }
                            }
                            Err(_) => sig_errors.push(
                                "the explicitly supplied public key is not a valid Ed25519 verification key".to_string(),
                            ),
                        }
                    }
                }
            }

            if !self_errors.is_empty() {
                sig_errors.push("proof self-integrity failed; the signature is not accepted for an invalid proof".to_string());
            }
            let valid = self_errors.is_empty() && sig_errors.is_empty();
            let signature_verified = valid;
            let mut all_errors = self_errors;
            all_errors.extend(sig_errors.iter().map(|e| format!("signature: {e}")));

            let report = json!({
                "valid": valid,
                "errors": all_errors,
                "proofHash": stored_hash,
                "computedProofHash": computed_hash,
                "hashMatches": hash_matches,
                "signature": {
                    "present": true,
                    "verified": signature_verified,
                    "algorithm": ED25519_ALGORITHM,
                    "keyId": key_id,
                    "publicKey": public_key_hex,
                    "proofHash": sig_proof_hash,
                    "matchesProofHash": matches_proof_hash,
                    "publicKeyMatches": public_key_matches,
                    "errors": sig_errors,
                    "note": SIGNATURE_BLOCK_NOTE,
                },
                "note": SIGNED_VERIFY_NOTE,
            });

            if json {
                println!("{}", serde_json::to_string_pretty(&report).context("serialize verify report")?);
            } else if valid {
                println!("Proof OK - {}", file.display());
                if let Some(h) = report["proofHash"].as_str() {
                    println!("  proofHash: {h}");
                }
                println!(
                    "  signature: verified (ed25519, keyId {})",
                    report["signature"]["keyId"].as_str().unwrap_or("unknown")
                );
                println!("  {SIGNED_VERIFY_NOTE}");
            } else {
                println!("Proof INVALID - {}", file.display());
                if let Some(errs) = report["errors"].as_array() {
                    for err in errs {
                        println!("  - {}", err.as_str().unwrap_or("(non-string error)"));
                    }
                }
                println!(
                    "  signature: not verified (ed25519, keyId {})",
                    report["signature"]["keyId"].as_str().unwrap_or("unknown")
                );
                println!("  {SIGNED_VERIFY_NOTE}");
            }
            Ok(if valid { 0 } else { 1 })
        }
    }
}
