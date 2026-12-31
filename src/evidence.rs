//! Read-only evidence-chain projection for AutoAtlas (`atlas evidence`).
//!
//! This module is a *projection*, never a new source of truth: it only reads
//! the artifacts already written by `atlas audit` / `atlas assess` /
//! `atlas analyze` (and, with `--run`, one recorded rewrite `run.json`).
//! It never runs an agent, never executes configured commands and never
//! writes `assessment.json` / `project.map.json`. The only write is an
//! optional, explicit `--out <file>` rendering of the bundle.
//!
//! Schema `autoatlas.evidence` v1 is documented in `docs/EVIDENCE_CHAIN.md`.
//! The projection is deterministic for one fixed set of artifact bytes:
//! `generatedAt` is copied from `assessment.generatedAt` (never "now"), order
//! is explicit, and no absolute filesystem path is embedded.
//!
//! Quick map of the model:
//!
//! * `root` (kind `audit`) -> `module` nodes -> `finding` nodes -> `evidence`
//! * `root` -> `attempt` nodes (only with `--run`) -> `evidence`
//! * `root.evidenceIds` carries the repository-level `gate_verdict` and every
//!   recorded `command_check`; `finding` evidence carries the rule-level
//!   `static_finding` / `sarif` event (and a failed command's `command_check`).
//! * Missing coverage is never turned into a pass: it is either omitted,
//!   given `status: "unknown"`, or reported in `gaps[]`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::model::{Assessment, Finding, ModuleInfo, ProjectMap};

/// Version of the `autoatlas.evidence` bundle schema.
pub const EVIDENCE_SCHEMA_VERSION: &str = "1";
/// `kind` discriminator of an evidence bundle.
pub const EVIDENCE_KIND: &str = "autoatlas.evidence";
/// Stable id of the synthetic module that owns findings which cannot be
/// attributed to a real `project.map.json` module (for example command
/// findings, which have no file location).
pub const UNASSIGNED_MODULE_ID: &str = "module:synthetic:unassigned";
/// Stable id of the single root node of a bundle.
pub const ROOT_NODE_ID: &str = "root";
/// Id of the repository-level assessment verdict event.
pub const GATE_VERDICT_EVIDENCE_ID: &str = "gate:verdict";

// ---------------------------------------------------------------------------
// Public schema (serialized camelCase; see docs/EVIDENCE_CHAIN.md)
// ---------------------------------------------------------------------------

/// Top-level document emitted by `atlas evidence --json` / `--out`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceBundle {
    pub schema_version: String,
    pub kind: String,
    /// Copied from `assessment.generatedAt`; never the wall clock of this
    /// projection. Re-running on the same artifacts therefore yields the same
    /// bytes.
    pub generated_at: String,
    pub repo: RepoRef,
    pub subject: SubjectRef,
    /// Raw verdict read from `assessment.verdict` (`PASS`, `PASS_WITH_ADVISORY`,
    /// `BLOCKED`, `UNKNOWN`). It is reported verbatim, not re-computed.
    pub verdict: String,
    pub nodes: Vec<NodeAudit>,
    pub evidence: Vec<EvidenceEvent>,
    pub comparisons: Vec<Comparison>,
    pub gaps: Vec<Gap>,
    /// `unknowns` copied verbatim from `assessment.unknowns` (limitations the
    /// assessment itself already declares). They are not findings and not gaps.
    pub unknowns: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RepoRef {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SubjectRef {
    /// `audit` without `--run`; `rewrite` when a run is projected.
    pub kind: String,
    /// Always the literal `"."` (the logical project root) so that output
    /// never embeds an absolute or machine-specific path.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// The `--run <id>` argument (directory name under `.autoatlas/runs/`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run_id: Option<String>,
}

/// One audit node. `status` is one of `pass`, `advisory`, `blocked`,
/// `unknown`, `not_run`.
///
/// `before` / `after` / `review` are part of the schema shape but are not
/// populated by this read-only projection (v1): they stay omitted until a
/// recording / review feature actually produces them.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NodeAudit {
    pub id: String,
    /// `audit` (the single root), `module`, `finding` or `attempt`.
    pub kind: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Owning module node id (set on `finding` nodes).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub module: Option<String>,
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence: Option<String>,
    pub child_ids: Vec<String>,
    pub evidence_ids: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review: Option<Value>,
}

/// One recorded evidence event. Only the common fields plus the fields that
/// apply to that event's `kind` are serialized; everything else is omitted.
///
/// * `gate_verdict`: `verdict`, `blockingCount`, `advisoryCount`
/// * `static_finding` / `sarif`: `ruleId`, `fingerprint`, `severity`,
///   `message`, `evidence`, plus `line`, `dimension` and (for command
///   findings) `commandId` when available
/// * `command_check`: `commandId`, `command`, `exitCode`, `durationMs`,
///   `required`
/// * `attempt`: `verdict`, `blocking`, `advisory`, `agentExitCode`,
///   `durationMs`, `promptFile`, `logFile`, `timedOut`, `attempt`
///
/// `hash` is reserved and currently never set. Fields whose value was not
/// recorded in the source artifact are omitted rather than defaulted.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceEvent {
    pub id: String,
    pub kind: String,
    pub status: String,
    pub summary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fingerprint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hash: Option<String>,
    /// `local` (assessment artifacts), `agent` (rewrite attempt record);
    /// `ci` and `human` are reserved for future producers.
    pub provenance: String,
    /// True only for facts actually present in the read artifacts.
    pub recorded: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timestamp: Option<String>,

    // --- finding evidence (static_finding / sarif) ---
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub severity: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// Excerpt recorded by the assessment; if the assessment carried none the
    /// event says so explicitly instead of inventing one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dimension: Option<String>,

    // --- gate verdict + attempt verdict data ---
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verdict: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocking_count: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub advisory_count: Option<usize>,

    // --- command_check ---
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required: Option<bool>,

    // --- attempt (note: `blocking` / `advisory` are recorded COUNTS here) ---
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocking: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub advisory: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_exit_code: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt_file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log_file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timed_out: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attempt: Option<usize>,
}

/// A comparison between two recorded states. With `--run`, one comparison is
/// emitted for every adjacent pair of attempts, covering only the fields both
/// attempts actually recorded in `run.json` (status / verdict / blocking /
/// advisory). No file diff is reconstructed for legacy runs.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Comparison {
    pub id: String,
    pub kind: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

/// One explicit hole in the evidence chain. A gap is not a finding and does
/// not change any verdict; it says where the chain stops or is incomplete.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Gap {
    pub id: String,
    /// `verification_incomplete`, `unassigned_finding`,
    /// `attempt_verdict_missing`, `attempt_verdict_unrecognized`.
    pub kind: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node_id: Option<String>,
}

// ---------------------------------------------------------------------------
// Tolerant view of run.json (only the fields this projection consumes)
// ---------------------------------------------------------------------------

/// Minimal, tolerant view of `.autoatlas/runs/<id>/run.json`.
///
/// `RunRecord` in `rewrite.rs` has many required fields; old/minimal run
/// records may lack them. This view ignores unknown fields and defaults every
/// missing field individually, so a legacy or hand-written record with only
/// an `attempts` array still projects. A malformed JSON document (or a field
/// of the wrong type) is still an error -> exit 2.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RunView {
    finished_at: Option<String>,
    attempts: Option<Vec<AttemptView>>,
}

#[derive(Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
struct AttemptView {
    attempt: Option<usize>,
    verdict: Option<String>,
    blocking_count: Option<usize>,
    advisory_count: Option<usize>,
    agent_exit_code: Option<i32>,
    duration_ms: Option<u64>,
    prompt_file: Option<String>,
    log_file: Option<String>,
    timed_out: Option<bool>,
    /// B3: real before/after `EvidenceSnapshot` objects recorded by `atlas rewrite`.
    /// Kept as raw `Value` here; they are validated field-by-field by
    /// [`complete_snapshot`] and only then emitted verbatim as comparison `before` /
    /// `after`. Missing on legacy run records -> `None` (no fabrication).
    before: Option<Value>,
    after: Option<Value>,
}

/// Typed validation view of one recorded `EvidenceSnapshot`. Every field is optional
/// so a partial/hand-written snapshot can be detected without failing the whole run
/// projection; the original `Value` is what gets emitted, never this view.
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
struct SnapshotView {
    verdict: Option<String>,
    blocking: Option<usize>,
    advisory: Option<usize>,
    findings: Option<Vec<SnapshotFindingView>>,
    changed_files: Option<Vec<String>>,
    verification_complete: Option<bool>,
}

/// Typed validation view of `EvidenceSnapshot.findings[]` entries.
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
struct SnapshotFindingView {
    fingerprint: Option<String>,
    rule_id: Option<String>,
    severity: Option<String>,
    blocking: Option<bool>,
    file: Option<String>,
}

/// A recorded snapshot is usable as BEFORE/AFTER evidence only when all required
/// fields are present with the right types and it does not say verification was
/// incomplete. Absent optional fields are tolerated; anything missing required data
/// makes the snapshot *not recorded* — the caller falls back, it never fills gaps.
fn complete_snapshot(value: &Value) -> Option<SnapshotView> {
    let snapshot: SnapshotView = serde_json::from_value(value.clone()).ok()?;
    if snapshot.verdict.is_none()
        || snapshot.blocking.is_none()
        || snapshot.advisory.is_none()
        || snapshot.changed_files.is_none()
    {
        return None;
    }
    if snapshot.verification_complete == Some(false) {
        return None;
    }
    for finding in snapshot.findings.as_ref()? {
        if finding.fingerprint.is_none()
            || finding.rule_id.is_none()
            || finding.severity.is_none()
            || finding.blocking.is_none()
        {
            return None;
        }
    }
    Some(snapshot)
}

/// The recorded `(before, after)` snapshot pair for one attempt, if BOTH are complete.
fn snapshot_pair(attempt: &AttemptView) -> Option<(&Value, &Value)> {
    let before = attempt.before.as_ref()?;
    let after = attempt.after.as_ref()?;
    complete_snapshot(before)?;
    complete_snapshot(after)?;
    Some((before, after))
}

// ---------------------------------------------------------------------------
// Pure helpers
// ---------------------------------------------------------------------------

/// Normalize a verdict to the node/event status vocabulary.
/// Unrecognized values become `unknown` (never `pass`).
fn verdict_status(verdict: &str) -> &'static str {
    match verdict.trim().to_ascii_uppercase().as_str() {
        "BLOCKED" => "blocked",
        "PASS" => "pass",
        "PASS_WITH_ADVISORY" => "advisory",
        "UNKNOWN" => "unknown",
        _ => "unknown",
    }
}

/// Status of an attempt from its recorded verdict. `None` (no verdict
/// recorded) and unrecognized strings are both `unknown`; they never become
/// `pass`. The corresponding gaps are emitted separately by the builder.
fn attempt_status(verdict: Option<&str>) -> &'static str {
    match verdict {
        None => "unknown",
        Some(v) => verdict_status(v),
    }
}

/// Module status rule (task-32 contract):
/// any blocking child -> `blocked`; else any advisory child -> `advisory`;
/// else the assessment verdict `UNKNOWN` -> `unknown`; else `pass`.
/// A module-level `pass` means "no recorded finding for this module in the
/// static projection"; it is qualified by bundle-level gaps/unknowns.
fn module_status(has_blocking: bool, has_advisory: bool, assessment_verdict: &str) -> &'static str {
    if has_blocking {
        "blocked"
    } else if has_advisory {
        "advisory"
    } else if assessment_verdict.trim().eq_ignore_ascii_case("UNKNOWN") {
        "unknown"
    } else {
        "pass"
    }
}

/// Tolerate a UTF-8 BOM (Windows PowerShell's `Set-Content -Encoding UTF8`
/// writes one); AutoAtlas-generated artifacts never carry one.
fn strip_utf8_bom(bytes: &[u8]) -> &[u8] {
    bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes)
}

fn normalize_path(raw: &str) -> String {
    let mut s = raw.trim().replace('\\', "/");
    while let Some(rest) = s.strip_prefix("./") {
        s = rest.to_string();
    }
    s
}

/// Deterministic collision handling: `base`, then `base~2`, `base~3`, ...
/// Only used when two source records would otherwise share an id; the first
/// occurrence keeps the plain base id.
fn unique_id(base: &str, used: &mut BTreeSet<String>) -> String {
    if used.insert(base.to_string()) {
        return base.to_string();
    }
    let mut n = 2usize;
    loop {
        let candidate = format!("{base}~{n}");
        if used.insert(candidate.clone()) {
            return candidate;
        }
        n += 1;
    }
}

/// Command id of a finding produced by an executed command gate, when the
/// assessment recorded one (`ruleId: "command.<id>"` / `fingerprint:
/// "command:<id>:<command line>"`). Never guessed for other findings.
fn command_id_of(finding: &Finding) -> Option<String> {
    if let Some(rest) = finding.rule_id.strip_prefix("command.") {
        if !rest.is_empty() {
            return Some(rest.to_string());
        }
    }
    if let Some(rest) = finding.fingerprint.strip_prefix("command:") {
        if let Some((id, _)) = rest.split_once(':') {
            if !id.is_empty() {
                return Some(id.to_string());
            }
        }
    }
    None
}

fn validate_run_id(id: &str) -> Result<()> {
    let bad = id.is_empty()
        || id == "."
        || id == ".."
        || id.chars().any(|c| c == '/' || c == '\\' || c == ':' || c.is_control());
    if bad {
        bail!(
            "invalid --run id {:?}: expected a single directory name under .autoatlas/runs/ (no path separators or '..')",
            id
        );
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Builder
// ---------------------------------------------------------------------------

/// Build the evidence bundle for `root` from existing artifacts. Read-only:
/// only `fs::read` is used here; nothing is created or modified.
///
/// * `.autoatlas/assessment.json` and `.autoatlas/project.map.json` are
///   required; missing or invalid content is an `Err` (CLI exit 2).
/// * With `run_id`, `.autoatlas/runs/<id>/run.json` is required and its
///   attempts are projected as additional `attempt` nodes (+ comparisons).
///   Without `run_id`, no run directory is read at all.
pub fn build_evidence(root: &Path, run_id: Option<&str>) -> Result<EvidenceBundle> {
    let atlas_dir = root.join(".autoatlas");
    let assessment_path = atlas_dir.join("assessment.json");
    let map_path = atlas_dir.join("project.map.json");

    let assessment_bytes = fs::read(&assessment_path).with_context(|| {
        format!(
            "read {}. Missing assessment artifact; run `atlas audit .` or `atlas assess .` in the project first",
            assessment_path.display()
        )
    })?;
    let assessment: Assessment = serde_json::from_slice(strip_utf8_bom(&assessment_bytes)).with_context(|| {
        format!(
            "parse {} as an AutoAtlas assessment. The JSON is invalid or incompatible; re-run `atlas audit .` or `atlas assess .` to regenerate it",
            assessment_path.display()
        )
    })?;

    let map_bytes = fs::read(&map_path).with_context(|| {
        format!(
            "read {}. Missing project map artifact; run `atlas analyze .` or `atlas audit .` in the project first",
            map_path.display()
        )
    })?;
    let project_map: ProjectMap = serde_json::from_slice(strip_utf8_bom(&map_bytes)).with_context(|| {
        format!(
            "parse {} as an AutoAtlas project map. The JSON is invalid or incompatible; re-run `atlas analyze .` or `atlas audit .` to regenerate it",
            map_path.display()
        )
    })?;

    let mut evidence: Vec<EvidenceEvent> = Vec::new();
    let mut gaps: Vec<Gap> = Vec::new();
    let mut findings_nodes: Vec<NodeAudit> = Vec::new();

    let mut used_ev_ids: BTreeSet<String> = BTreeSet::new();
    let mut used_node_ids: BTreeSet<String> = BTreeSet::new();
    let mut used_gap_ids: BTreeSet<String> = BTreeSet::new();
    used_node_ids.insert(ROOT_NODE_ID.to_string());

    let normalized_verdict = verdict_status(&assessment.verdict);

    // ---- 1. repository-level gate verdict event --------------------------
    used_ev_ids.insert(GATE_VERDICT_EVIDENCE_ID.to_string());
    evidence.push(EvidenceEvent {
        id: GATE_VERDICT_EVIDENCE_ID.to_string(),
        kind: "gate_verdict".to_string(),
        status: normalized_verdict.to_string(),
        summary: format!(
            "Assessment verdict {}: {} blocking, {} advisory",
            assessment.verdict, assessment.blocking_count, assessment.advisory_count
        ),
        source_path: Some(".autoatlas/assessment.json".to_string()),
        provenance: "local".to_string(),
        recorded: true,
        timestamp: Some(assessment.generated_at.clone()),
        verdict: Some(assessment.verdict.clone()),
        blocking_count: Some(assessment.blocking_count),
        advisory_count: Some(assessment.advisory_count),
        ..Default::default()
    });

    // ---- 2. executed command checks -> command_check events --------------
    // Only checks that were ACTUALLY executed are present in executedChecks;
    // a configured-but-unexecuted required command produces no event and is
    // reported by the verification_incomplete gap below instead.
    let mut checks: Vec<_> = assessment.executed_checks.iter().collect();
    checks.sort_by(|a, b| {
        a.id.cmp(&b.id)
            .then_with(|| a.command.cmp(&b.command))
            .then_with(|| a.status.cmp(&b.status))
            .then_with(|| a.exit_code.cmp(&b.exit_code))
            .then_with(|| a.duration_ms.cmp(&b.duration_ms))
    });
    let mut command_events: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for check in checks {
        let base = format!("command:{}", check.id);
        let id = unique_id(&base, &mut used_ev_ids);
        command_events.entry(check.id.clone()).or_default().push(id.clone());
        let exit_text = check.exit_code.map(|v| v.to_string()).unwrap_or_else(|| "n/a".to_string());
        evidence.push(EvidenceEvent {
            id,
            kind: "command_check".to_string(),
            status: check.status.clone(),
            summary: format!(
                "Command check {}: {} (exit {}, {} ms, {})",
                check.id,
                check.status,
                exit_text,
                check.duration_ms,
                if check.required { "required" } else { "optional" }
            ),
            source_path: Some(".autoatlas/assessment.json".to_string()),
            command_id: Some(check.id.clone()),
            provenance: "local".to_string(),
            recorded: true,
            timestamp: Some(assessment.generated_at.clone()),
            command: Some(check.command.clone()),
            exit_code: check.exit_code,
            duration_ms: Some(check.duration_ms),
            required: Some(check.required),
            ..Default::default()
        });
    }

    // ---- 3. module lookup: file -> owning project.map module ---------------
    let mut module_by_id: BTreeMap<String, &ModuleInfo> = BTreeMap::new();
    for m in &project_map.modules {
        module_by_id.entry(m.id.clone()).or_insert(m);
    }
    let mut name_counts: BTreeMap<&str, usize> = BTreeMap::new();
    for m in module_by_id.values() {
        *name_counts.entry(m.name.as_str()).or_insert(0) += 1;
    }
    let mut lookup: BTreeMap<String, String> = BTreeMap::new();
    for m in module_by_id.values() {
        lookup.entry(m.id.clone()).or_insert_with(|| m.id.clone());
        lookup.entry(normalize_path(&m.path)).or_insert_with(|| m.id.clone());
        // Module *names* are not unique across languages in the demo; only use
        // a name as a lookup key when it identifies exactly one module.
        if name_counts.get(m.name.as_str()).copied().unwrap_or(0) == 1 {
            lookup.entry(m.name.clone()).or_insert_with(|| m.id.clone());
        }
    }
    let mut file_to_module: BTreeMap<String, String> = BTreeMap::new();
    for f in &project_map.files {
        if let Some(target) = lookup.get(&normalize_path(&f.module)) {
            file_to_module.entry(normalize_path(&f.path)).or_insert_with(|| target.clone());
        }
    }
    // Fallback: module.files, in case a hand-written project map omitted a
    // matching `files[]` entry but listed the file on the module.
    for m in module_by_id.values() {
        for file in &m.files {
            file_to_module.entry(normalize_path(file)).or_insert_with(|| m.id.clone());
        }
    }

    // ---- 4. findings (sorted by id, then fingerprint/... for determinism) --
    let mut findings_sorted: Vec<&Finding> = assessment.findings.iter().collect();
    findings_sorted.sort_by(|a, b| {
        a.id.cmp(&b.id)
            .then_with(|| a.fingerprint.cmp(&b.fingerprint))
            .then_with(|| a.file.cmp(&b.file))
            .then_with(|| a.line.cmp(&b.line))
            .then_with(|| a.rule_id.cmp(&b.rule_id))
            .then_with(|| a.message.cmp(&b.message))
    });
    let mut children_by_module: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut module_flags: BTreeMap<String, (bool, bool)> = BTreeMap::new();

    for f in findings_sorted {
        let node_id = unique_id(&format!("finding:{}", f.id), &mut used_node_ids);

        // Attribute by the file's module in project.map.json. Ambiguous or
        // missing attribution goes to the synthetic module AND a gap; a
        // finding is never dropped.
        let parent = f
            .file
            .as_deref()
            .map(normalize_path)
            .and_then(|p| file_to_module.get(&p).cloned())
            .unwrap_or_else(|| UNASSIGNED_MODULE_ID.to_string());
        let parent = if module_by_id.contains_key(&parent) { parent } else { UNASSIGNED_MODULE_ID.to_string() };

        let is_sarif = f.fingerprint.starts_with("sarif:") || f.rule_id.starts_with("sarif.");
        let (ev_kind, ev_suffix) = if is_sarif { ("sarif", "sarif") } else { ("static_finding", "static") };
        let ev_base = format!("{node_id}:{ev_suffix}");
        used_ev_ids.insert(ev_base.clone());
        let ev_id = ev_base;
        let command_id = command_id_of(f);
        let status = if f.blocking { "blocked" } else { "advisory" };

        let evidence_text = f
            .evidence
            .clone()
            .unwrap_or_else(|| "(no evidence excerpt recorded in assessment.json)".to_string());
        evidence.push(EvidenceEvent {
            id: ev_id.clone(),
            kind: ev_kind.to_string(),
            status: status.to_string(),
            summary: format!("[{}] {}: {}", f.rule_id, f.title, f.message),
            source_path: f.file.clone(),
            rule_id: Some(f.rule_id.clone()),
            command_id: command_id.clone(),
            fingerprint: Some(f.fingerprint.clone()),
            provenance: "local".to_string(),
            recorded: true,
            timestamp: Some(assessment.generated_at.clone()),
            severity: Some(f.severity.clone()),
            message: Some(f.message.clone()),
            evidence: Some(evidence_text),
            line: f.line,
            dimension: Some(f.dimension.clone()),
            ..Default::default()
        });

        // Primary rule evidence first; a command-gate finding also points at
        // the actually executed command_check event(s) for the same id.
        let mut ev_ids = vec![ev_id];
        if let Some(cid) = &command_id {
            if let Some(check_ids) = command_events.get(cid) {
                ev_ids.extend(check_ids.iter().cloned());
            }
        }

        findings_nodes.push(NodeAudit {
            id: node_id.clone(),
            kind: "finding".to_string(),
            label: format!("[{}] {}", f.rule_id, f.title),
            path: f.file.clone(),
            module: Some(parent.clone()),
            status: status.to_string(),
            child_ids: Vec::new(),
            evidence_ids: ev_ids,
            ..Default::default()
        });

        children_by_module.entry(parent.clone()).or_default().push(node_id.clone());
        let flags = module_flags.entry(parent.clone()).or_insert((false, false));
        if f.blocking {
            flags.0 = true;
        } else {
            flags.1 = true;
        }

        if parent == UNASSIGNED_MODULE_ID {
            let base_gap = format!("gap:unassigned-finding:{node_id}");
            let gap_id = unique_id(&base_gap, &mut used_gap_ids);
            let message = match &f.file {
                Some(file) => format!(
                    "Finding {} ({}) has no project-map module for file `{}`; it is attached to synthetic module {} instead of being dropped.",
                    node_id, f.rule_id, file, UNASSIGNED_MODULE_ID
                ),
                None => format!(
                    "Finding {} ({}) has no file location, so it cannot be attributed to a project-map module; it is attached to synthetic module {}.",
                    node_id, f.rule_id, UNASSIGNED_MODULE_ID
                ),
            };
            gaps.push(Gap {
                id: gap_id,
                kind: "unassigned_finding".to_string(),
                message,
                node_id: Some(node_id.clone()),
            });
        }
    }

    // ---- 5. module nodes (project.map modules + synthetic when needed) -----
    let mut module_nodes: Vec<NodeAudit> = Vec::new();
    for (id, m) in &module_by_id {
        let mut child_ids = children_by_module.remove(id).unwrap_or_default();
        child_ids.sort();
        let (has_blocking, has_advisory) = module_flags.get(id).copied().unwrap_or((false, false));
        module_nodes.push(NodeAudit {
            id: id.clone(),
            kind: "module".to_string(),
            label: m.path.clone(),
            path: Some(m.path.clone()),
            module: None,
            status: module_status(has_blocking, has_advisory, &assessment.verdict).to_string(),
            child_ids,
            evidence_ids: Vec::new(),
            ..Default::default()
        });
    }
    if let Some(mut child_ids) = children_by_module.remove(UNASSIGNED_MODULE_ID) {
        child_ids.sort();
        let (has_blocking, has_advisory) = module_flags.get(UNASSIGNED_MODULE_ID).copied().unwrap_or((false, false));
        module_nodes.push(NodeAudit {
            id: UNASSIGNED_MODULE_ID.to_string(),
            kind: "module".to_string(),
            label: "unassigned (no project-map module)".to_string(),
            path: None,
            module: None,
            status: module_status(has_blocking, has_advisory, &assessment.verdict).to_string(),
            child_ids,
            evidence_ids: Vec::new(),
            ..Default::default()
        });
    }
    module_nodes.sort_by(|a, b| a.id.cmp(&b.id));
    for m in &module_nodes {
        used_node_ids.insert(m.id.clone());
    }

    // ---- 6. optional run projection (.autoatlas/runs/<id>/run.json) ----------
    let mut attempt_nodes: Vec<NodeAudit> = Vec::new();
    let mut attempt_node_ids: Vec<String> = Vec::new();
    let mut comparisons: Vec<Comparison> = Vec::new();
    let mut used_cmp_ids: BTreeSet<String> = BTreeSet::new();

    if let Some(req_id) = run_id {
        validate_run_id(req_id)?;
        let run_rel = format!(".autoatlas/runs/{req_id}/run.json");
        let run_path = atlas_dir.join("runs").join(req_id).join("run.json");
        let run_bytes = fs::read(&run_path).with_context(|| {
            format!(
                "read run record {}. Missing or unreadable run.json for --run {}; check the run id under .autoatlas/runs/ (or run `atlas rewrite . --id <id>` first)",
                run_rel, req_id
            )
        })?;
        let run: RunView = serde_json::from_slice(strip_utf8_bom(&run_bytes)).with_context(|| {
            format!(
                "parse run record {} as a rewrite run record (invalid JSON or incompatible attempt fields; see docs/EVIDENCE_CHAIN.md for the tolerated subset)",
                run_rel
            )
        })?;

        let raw_attempts = run.attempts.unwrap_or_default();
        // Whether this run contains at least one complete recorded before/after pair.
        // Only used to word the legacy fallback note precisely in mixed runs.
        let run_has_snapshot = raw_attempts.iter().any(|a| snapshot_pair(a).is_some());
        let mut prev_snapshot: Option<Value> = None;
        let mut prev_number: Option<usize> = None;

        for (idx, a) in raw_attempts.iter().enumerate() {
            let number = a.attempt.unwrap_or(idx + 1);
            let node_id = unique_id(&format!("attempt:{req_id}:{number}"), &mut used_node_ids);
            let ev_id = unique_id(&format!("{node_id}:record"), &mut used_ev_ids);
            let status = attempt_status(a.verdict.as_deref());

            let verdict_text = a.verdict.as_deref().unwrap_or("not recorded");
            let blocking_text = a
                .blocking_count
                .map(|v| v.to_string())
                .unwrap_or_else(|| "not recorded".to_string());
            let advisory_text = a
                .advisory_count
                .map(|v| v.to_string())
                .unwrap_or_else(|| "not recorded".to_string());
            let exit_text = a
                .agent_exit_code
                .map(|v| v.to_string())
                .unwrap_or_else(|| "not recorded".to_string());
            let duration_text = a
                .duration_ms
                .map(|v| format!("{} ms", v))
                .unwrap_or_else(|| "not recorded".to_string());
            let mut summary = format!(
                "Attempt {}: verdict={}, blocking={}, advisory={}, agentExitCode={}, durationMs={}",
                number, verdict_text, blocking_text, advisory_text, exit_text, duration_text
            );
            if a.timed_out == Some(true) {
                summary.push_str(", timedOut=true");
            }

            evidence.push(EvidenceEvent {
                id: ev_id.clone(),
                kind: "attempt".to_string(),
                status: status.to_string(),
                summary,
                source_path: Some(run_rel.clone()),
                provenance: "agent".to_string(),
                recorded: true,
                // AttemptRecord carries no per-attempt timestamp; the run's
                // finishedAt is the timestamp of the record that contains it.
                timestamp: run.finished_at.clone(),
                verdict: a.verdict.clone(),
                blocking: a.blocking_count,
                advisory: a.advisory_count,
                agent_exit_code: a.agent_exit_code,
                duration_ms: a.duration_ms,
                prompt_file: a.prompt_file.clone(),
                log_file: a.log_file.clone(),
                timed_out: a.timed_out,
                attempt: Some(number),
                ..Default::default()
            });

            // Honest gaps for missing / unrecognized verdicts: the attempt
            // still exists as an event, but its status stays `unknown`.
            match a.verdict.as_deref() {
                None => {
                    let gap_id = unique_id(&format!("gap:attempt-verdict-missing:{req_id}:{number}"), &mut used_gap_ids);
                    gaps.push(Gap {
                        id: gap_id,
                        kind: "attempt_verdict_missing".to_string(),
                        message: format!(
                            "Attempt {} ({}) has no recorded verdict in run.json; its status is unknown, not pass.",
                            number, node_id
                        ),
                        node_id: Some(node_id.clone()),
                    });
                }
                Some(v) => {
                    let known = matches!(
                        v.trim().to_ascii_uppercase().as_str(),
                        "PASS" | "PASS_WITH_ADVISORY" | "BLOCKED" | "UNKNOWN"
                    );
                    if !known {
                        let gap_id =
                            unique_id(&format!("gap:attempt-verdict-unrecognized:{req_id}:{number}"), &mut used_gap_ids);
                        gaps.push(Gap {
                            id: gap_id,
                            kind: "attempt_verdict_unrecognized".to_string(),
                            message: format!(
                                "Attempt {} ({}) recorded an unrecognized verdict {:?}; its status is unknown, not pass.",
                                number, node_id, v
                            ),
                            node_id: Some(node_id.clone()),
                        });
                    }
                }
            }

            // ---- comparisons -----------------------------------------------------
            // B3 snapshot-first rule:
            //   * attempt has a complete recorded `before` + `after` EvidenceSnapshot pair
            //     -> one `attempt_before_after` comparison carrying those recorded values
            //        verbatim (before = state at start of attempt, after = after its
            //        verification). No attempt_sequence is emitted for this attempt.
            //   * otherwise (legacy run, or an incomplete/missing snapshot pair) -> the
            //     existing adjacent-attempt `attempt_sequence` comparison of the fields
            //     recorded on both attempts. Nothing is inferred or back-filled.
            let before_after = snapshot_pair(a);
            if let Some((before_value, after_value)) = before_after {
                let cmp_base = format!("compare:attempt:{req_id}:{number}:before-after");
                let cmp_id = unique_id(&cmp_base, &mut used_cmp_ids);
                comparisons.push(Comparison {
                    id: cmp_id,
                    kind: "attempt_before_after".to_string(),
                    label: format!("Attempt {}: before vs after", number),
                    before: Some(before_value.clone()),
                    after: Some(after_value.clone()),
                    notes: Some(
                        "Real before/after EvidenceSnapshot recorded by atlas rewrite for this attempt (not inferred). before = state at the start of the attempt (attempt 1: initial preflight; later attempts: the previous verification); after = state after this attempt's verification. verdict/blocking/advisory/finding summaries/changedFiles are recorded values. changedFiles is cumulative relative to the run base (isolated: source project; in-place: pre-run backup), not a per-attempt patch; no patch text or file content is reconstructed."
                            .to_string(),
                    ),
                });
            } else if let (Some(prev), Some(pn)) = (prev_snapshot.take(), prev_number.take()) {
                let snapshot = json!({
                    "attempt": number,
                    "status": status,
                    "verdict": a.verdict.as_deref(),
                    "blocking": a.blocking_count,
                    "advisory": a.advisory_count,
                });
                let cmp_base = format!("compare:attempt:{req_id}:{pn}->{number}");
                let cmp_id = unique_id(&cmp_base, &mut used_cmp_ids);
                let notes = if run_has_snapshot {
                    "Compares only fields recorded on both attempts in run.json (status, verdict, blocking/advisory counts). This attempt has no complete before/after EvidenceSnapshot pair, so no file diff is inferred."
                } else {
                    // Legacy run note kept verbatim for backward-compatible output.
                    "Compares only fields recorded on both attempts in run.json (status, verdict, blocking/advisory counts). No before/after workspace snapshot exists for this legacy run, so no file diff is inferred."
                };
                comparisons.push(Comparison {
                    id: cmp_id,
                    kind: "attempt_sequence".to_string(),
                    label: format!("Attempt {} vs Attempt {}", number, pn),
                    before: Some(prev),
                    after: Some(snapshot),
                    notes: Some(notes.to_string()),
                });
            }
            // Keep the legacy "current attempt fields" cursor up to date even when this
            // attempt emitted a snapshot comparison: a later legacy attempt can still
            // compare its recorded fields against the previous attempt.
            prev_snapshot = Some(json!({
                "attempt": number,
                "status": status,
                "verdict": a.verdict.as_deref(),
                "blocking": a.blocking_count,
                "advisory": a.advisory_count,
            }));
            prev_number = Some(number);

            attempt_nodes.push(NodeAudit {
                id: node_id.clone(),
                kind: "attempt".to_string(),
                label: format!("Attempt {}", number),
                path: None,
                module: None,
                status: status.to_string(),
                confidence: None,
                child_ids: Vec::new(),
                evidence_ids: vec![ev_id],
                before: None,
                after: None,
                review: None,
            });
            attempt_node_ids.push(node_id);
        }
    }

    // ---- 7. verification coverage gap ---------------------------------------
    // Gap when evidenceComplete=false OR when a configured required command
    // is absent from executedRequired/executedChecks. We union the artifact's
    // missingRequired with a direct required-vs-executed comparison so an
    // inconsistent artifact cannot silently claim completeness.
    let verification = &assessment.verification;
    let executed_required: BTreeSet<&str> = verification.executed_required.iter().map(String::as_str).collect();
    let mut missing: Vec<String> = verification.missing_required.clone();
    for id in &verification.required_commands {
        if !executed_required.contains(id.as_str()) && !missing.iter().any(|m| m == id) {
            missing.push(id.clone());
        }
    }
    if !verification.evidence_complete || !missing.is_empty() {
        let reasons = if verification.reasons.is_empty() {
            "(none recorded)".to_string()
        } else {
            verification.reasons.join(" | ")
        };
        let missing_text = if missing.is_empty() {
            "[]".to_string()
        } else {
            format!("[{}]", missing.join(", "))
        };
        gaps.push(Gap {
            id: "gap:verification-incomplete".to_string(),
            kind: "verification_incomplete".to_string(),
            message: format!(
                "Verification evidence is incomplete (strict={}): reasons=[{}]; missingRequired={}; evidenceComplete={}. Missing coverage is reported, not treated as a pass.",
                verification.strict, reasons, missing_text, verification.evidence_complete
            ),
            node_id: None,
        });
    }

    // ---- 8. root node + final ordering --------------------------------------
    let mut root_child_ids: Vec<String> = module_nodes.iter().map(|n| n.id.clone()).collect();
    root_child_ids.extend(attempt_node_ids);

    let mut root_evidence_ids: Vec<String> = vec![GATE_VERDICT_EVIDENCE_ID.to_string()];
    for ids in command_events.values() {
        root_evidence_ids.extend(ids.iter().cloned());
    }
    root_evidence_ids.sort();
    root_evidence_ids.dedup();

    let mut nodes: Vec<NodeAudit> = Vec::with_capacity(1 + module_nodes.len() + findings_nodes.len() + attempt_nodes.len());
    nodes.push(NodeAudit {
        id: ROOT_NODE_ID.to_string(),
        kind: "audit".to_string(),
        label: assessment.repo_name.clone(),
        path: None,
        module: None,
        status: normalized_verdict.to_string(),
        confidence: None,
        child_ids: root_child_ids,
        evidence_ids: root_evidence_ids,
        before: None,
        after: None,
        review: None,
    });
    nodes.extend(module_nodes);
    nodes.extend(findings_nodes);
    nodes.extend(attempt_nodes);

    // ---- Human review annotations (B4): stored separately, merged only here ----
    // Reviews never change verdict/findings; a malformed store is surfaced as a gap and
    // the rest of the projection remains usable.
    match crate::review::load_reviews(root) {
        Ok(reviews) => {
            for node in nodes.iter_mut() {
                if let Some(r) = reviews.get(&node.id) {
                    node.review = Some(serde_json::to_value(r)?);
                }
            }
        }
        Err(e) => {
            let id = unique_id("gap:reviews-unreadable", &mut used_gap_ids);
            gaps.push(Gap {
                id,
                kind: "reviews_unreadable".to_string(),
                message: format!("reviews.json could not be read: {:#}", e),
                node_id: None,
            });
        }
    }

    evidence.sort_by(|a, b| a.id.cmp(&b.id));
    comparisons.sort_by(|a, b| a.id.cmp(&b.id));
    gaps.sort_by(|a, b| a.id.cmp(&b.id));

    Ok(EvidenceBundle {
        schema_version: EVIDENCE_SCHEMA_VERSION.to_string(),
        kind: EVIDENCE_KIND.to_string(),
        generated_at: assessment.generated_at.clone(),
        repo: RepoRef {
            name: assessment.repo_name.clone(),
            commit: assessment.commit.clone().filter(|c| !c.is_empty()),
        },
        subject: SubjectRef {
            kind: if run_id.is_some() { "rewrite" } else { "audit" }.to_string(),
            path: Some(".".to_string()),
            run_id: run_id.map(|s| s.to_string()),
        },
        verdict: assessment.verdict.clone(),
        nodes,
        evidence,
        comparisons,
        gaps,
        unknowns: assessment.unknowns.clone(),
    })
}

/// Pretty-print a bundle without a trailing newline. `--json` and `--out`
/// both use this exact text, so stdout (plus its single trailing newline) and
/// the output file are byte-identical.
pub fn to_pretty_json(bundle: &EvidenceBundle) -> Result<String> {
    serde_json::to_string_pretty(bundle).context("serialize evidence bundle")
}

/// Compact, human-readable summary printed when `--json` is not passed.
/// The full machine-readable truth is always the bundle itself.
pub fn render_text(bundle: &EvidenceBundle) -> String {
    let mut out = String::new();
    out.push_str(&format!("AutoAtlas Evidence - {}\n", bundle.repo.name));
    out.push_str(&format!("  Verdict: {}\n", bundle.verdict));
    match &bundle.subject.run_id {
        Some(id) => out.push_str(&format!("  Subject: {} (run {})\n", bundle.subject.kind, id)),
        None => out.push_str(&format!("  Subject: {}\n", bundle.subject.kind)),
    }

    let modules: Vec<&NodeAudit> = bundle.nodes.iter().filter(|n| n.kind == "module").collect();
    let module_count = |status: &str| modules.iter().filter(|n| n.status == status).count();
    out.push_str(&format!(
        "  Modules: {} (blocked {}, advisory {}, pass {}, unknown {}, not_run {})\n",
        modules.len(),
        module_count("blocked"),
        module_count("advisory"),
        module_count("pass"),
        module_count("unknown"),
        module_count("not_run")
    ));

    let findings: Vec<&NodeAudit> = bundle.nodes.iter().filter(|n| n.kind == "finding").collect();
    let finding_count = |status: &str| findings.iter().filter(|n| n.status == status).count();
    out.push_str(&format!(
        "  Findings: {} (blocked {}, advisory {})\n",
        findings.len(),
        finding_count("blocked"),
        finding_count("advisory")
    ));

    let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
    for e in &bundle.evidence {
        *kinds.entry(e.kind.as_str()).or_insert(0) += 1;
    }
    let kind_text = if kinds.is_empty() {
        "none".to_string()
    } else {
        kinds.iter().map(|(k, v)| format!("{} {}", k, v)).collect::<Vec<_>>().join(", ")
    };
    out.push_str(&format!("  Evidence: {} event(s) ({})\n", bundle.evidence.len(), kind_text));
    out.push_str(&format!("  Comparisons: {}\n", bundle.comparisons.len()));
    out.push_str(&format!("  Gaps: {}\n", bundle.gaps.len()));
    out.push_str(&format!("  Generated at: {}\n", bundle.generated_at));

    let attempts: Vec<&NodeAudit> = bundle.nodes.iter().filter(|n| n.kind == "attempt").collect();
    if !attempts.is_empty() {
        out.push_str(&format!("  Attempts: {}\n", attempts.len()));
        for a in &attempts {
            out.push_str(&format!("    - [{}] {}\n", a.status, a.label));
        }
    }

    if !bundle.gaps.is_empty() {
        out.push_str("Gaps:\n");
        for g in &bundle.gaps {
            out.push_str(&format!("  - [{}] {}\n", g.kind, g.message));
        }
    }

    if !modules.is_empty() {
        out.push_str("Modules:\n");
        for m in &modules {
            out.push_str(&format!("  - [{}] {} ({} finding(s))\n", m.status, m.label, m.child_ids.len()));
        }
    }

    out
}

// ---------------------------------------------------------------------------
// Unit tests for pure mapping helpers (behavioral CLI coverage lives in
// tests/evidence.rs)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verdict_status_never_turns_missing_or_unknown_into_pass() {
        assert_eq!(verdict_status("PASS"), "pass");
        assert_eq!(verdict_status("pass"), "pass");
        assert_eq!(verdict_status("PASS_WITH_ADVISORY"), "advisory");
        assert_eq!(verdict_status("BLOCKED"), "blocked");
        assert_eq!(verdict_status("UNKNOWN"), "unknown");
        assert_eq!(verdict_status("SOMETHING_NEW"), "unknown");
        assert_eq!(verdict_status(""), "unknown");
        assert_eq!(attempt_status(None), "unknown");
        assert_eq!(attempt_status(Some("PASS_WITH_ADVISORY")), "advisory");
        assert_eq!(attempt_status(Some("nonsense")), "unknown");
    }

    #[test]
    fn module_status_precedence_matches_contract() {
        assert_eq!(module_status(true, true, "PASS"), "blocked");
        assert_eq!(module_status(false, true, "PASS"), "advisory");
        assert_eq!(module_status(false, false, "UNKNOWN"), "unknown");
        assert_eq!(module_status(false, false, "BLOCKED"), "pass");
        assert_eq!(module_status(false, false, "PASS_WITH_ADVISORY"), "pass");
    }

    #[test]
    fn unique_id_is_deterministic_and_keeps_first_base() {
        let mut used = BTreeSet::new();
        assert_eq!(unique_id("x", &mut used), "x");
        assert_eq!(unique_id("x", &mut used), "x~2");
        assert_eq!(unique_id("x", &mut used), "x~3");
        assert_eq!(unique_id("y", &mut used), "y");
    }

    #[test]
    fn run_id_must_be_a_single_directory_name() {
        assert!(validate_run_id("run-01").is_ok());
        assert!(validate_run_id("").is_err());
        assert!(validate_run_id("..").is_err());
        assert!(validate_run_id("a/b").is_err());
        assert!(validate_run_id("a\\b").is_err());
        assert!(validate_run_id("C:run").is_err());
    }

    #[test]
    fn normalize_path_handles_separators_and_dot_prefix() {
        assert_eq!(normalize_path("./src\\a.js"), "src/a.js");
        assert_eq!(normalize_path("src/a.js"), "src/a.js");
    }
}
