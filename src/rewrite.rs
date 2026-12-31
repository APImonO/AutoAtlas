//! Auto Rewrite — the closed loop behind `atlas rewrite`.
//!
//! ```text
//! gate (initial, read-only)
//!   ├─ green ─▶ already_green (no agent process is started)
//!   └─ not green
//!        ├─ isolated : copy project to .autoatlas/runs/<id>/workspace
//!        └─ in-place : snapshot to .autoatlas/runs/<id>/backup (auto-restored on failure)
//!             ┌───────────────────────────────────────────────────────────────────────┐
//!             │ attempt N: task prompt (first attempt only) OR fresh fix prompt from  │
//!             │ latest blockers → write attempt-NN.prompt.md → run the user's agent   │
//!             │ command (stdin = prompt, cwd = workspace, ATLAS_* env) → analyze +    │
//!             │ assess the workspace → verdict not BLOCKED/UNKNOWN means passed.      │
//!             └───────────────────────────────────────────────────────────────────────┘
//! ```
//!
//! AutoAtlas does not ship or call an LLM here: `--agent-cmd` (or `ATLAS_AGENT_CMD`)
//! is an arbitrary shell command the user supplies (for example a coding-agent CLI).
//! The runner only owns the prompt hand-off, process supervision and the gate-based
//! verification. See `docs/AUTO_REWRITE.md` for the full contract and limitations.

use anyhow::{anyhow, bail, Context, Result};
use chrono::Local;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use walkdir::WalkDir;

use crate::analyze::{analyze_and_write, analyze_repo};
use crate::assess::{assess_repo_with_options, load_baseline, write_assessment_artifacts, AssessOptions};
use crate::config::{load_config, Config, AUTODIR, CONFIG_REL};
use crate::model::{AnalysisResult, Assessment};
use crate::policy::POLICY_REL;
use crate::prompt::generate_fix_prompt;
use crate::util::{atomic_write, nanos, now_iso};

/// Baseline location, relative to the project root.
pub const BASELINE_REL: &str = ".autoatlas/baseline.json";

/// The complete set of policy files protected by the Trust Guard and carried through the
/// snapshot/copy domain (same treatment as `quality.yaml` and `baseline.json`):
///   * `.autoatlas/quality.yaml`            — gates, thresholds, glob boundaries, commands
///   * `.autoatlas/baseline.json`           — frozen finding fingerprints
///   * `.autoatlas/structure-policy.yaml`   — persisted forbidEdges / allowEdges / lockedContracts
/// `POLICY_REL` comes from `autoatlas::policy` so there is a single source of truth.
const POLICY_FILES: [&str; 3] = [CONFIG_REL, BASELINE_REL, POLICY_REL];

/// Directories that are never copied into a workspace / backup and never scanned for
/// changed files. Must stay in sync with the analyzer's `SKIP_DIRS` so the isolated
/// workspace sees exactly the same source tree as the source project.
const SKIP_DIRS: &[&str] = &[
    ".git", "node_modules", "target", "dist", "build", "coverage", ".autoatlas", ".next", ".nuxt", ".turbo", ".cache",
    "__pycache__", ".venv", "venv", ".idea", "vendor",
];

/// How many characters of the agent's combined stdout+stderr are kept in `run.json`.
pub const OUTPUT_TAIL_MAX_CHARS: usize = 4000;

const POLL_INTERVAL: Duration = Duration::from_millis(15);

/// Appended after every prompt that is actually fed to an agent process.
///
/// The existing copy/paste prompt ends with an OUTPUT section asking for a unified
/// diff. That is the right contract for pasting into a chat, but an auto-rewrite agent
/// has a writable workspace and must edit it directly, otherwise verification can
/// never pass. The original prompt text is kept verbatim; this section only layers the
/// execution contract on top for the automated run.
const RUNNER_ADDENDUM: &str = "\
## AUTO-REWRITE RUNNER CONTRACT

You are running non-interactively under `atlas rewrite` as an automated code-editing agent.

- Your working directory is the writable workspace. Apply the fix by editing files directly here; do not only print a patch, a plan or a diff. If an earlier OUTPUT section of this prompt says to return a unified diff only, that section is for copy/paste mode and is superseded for this run: make the edits in the workspace.
- This prompt is on stdin and at the path in ATLAS_PROMPT_FILE. Runner environment: ATLAS_REWRITE=1, ATLAS_RUN_ID, ATLAS_ATTEMPT (1-based), ATLAS_PROMPT_FILE.
- Stay inside the prompt SCOPE. Do not edit `.autoatlas/` (policy, baseline, run records) and do not modify files outside the workspace. The runner enforces this: changes outside SCOPE and any create/modify/delete of `.autoatlas/quality.yaml`, `.autoatlas/baseline.json` or `.autoatlas/structure-policy.yaml` fail the run closed; a wall-clock budget and a changed-files cap are also enforced.
- Do not wait for interactive input. When you are done, exit. The runner re-runs AutoAtlas analyze + assess in this workspace afterwards; pass/fail is decided by that gate verdict, not by your exit code or your final message.";

/// Options of one `atlas rewrite` invocation (constructed by `src/main.rs`).
#[derive(Clone, Debug)]
pub struct RewriteOptions {
    /// Shell command for the agent. `None`/blank falls back to `ATLAS_AGENT_CMD`.
    pub agent_cmd: Option<String>,
    /// Use `.autoatlas/prompts/<ID>.md` from the source project on the first attempt.
    pub task: Option<String>,
    pub max_attempts: usize,
    pub timeout_secs: f64,
    /// Work directly on the project (snapshot backup first; auto-restore on failure).
    pub in_place: bool,
    /// Ignore `.autoatlas/baseline.json`.
    pub no_baseline: bool,
    /// Forward `--run-commands` to the assessment (executes `commands:` in quality.yaml).
    pub run_commands: bool,
    /// SARIF 2.1.0 reports imported into the preflight and every verification.
    ///
    /// Absolute paths are used as given. Relative paths are resolved against the project
    /// root here; the CLI resolves them against its invocation cwd before constructing
    /// these options, and Studio resolves them against the repo root (same thing there).
    /// Their bytes are read into memory before the first gate and preserved under
    /// `.autoatlas/runs/<id>/inputs/`; every later assessment uses a copy re-materialized
    /// from that in-memory snapshot, never the mutable original file.
    pub sarif_files: Vec<PathBuf>,
    /// Allow agent changes outside the prompt SCOPE: recorded as a warning instead of a
    /// violation. Policy/baseline tampering is never excused by this flag.
    pub allow_out_of_scope: bool,
    /// Whole-run wall-clock budget in seconds; 0.0 disables it (default 1800).
    pub max_total_seconds: f64,
    /// Maximum number of changed files before failing closed; 0 disables the cap (default 50).
    pub max_changed_files: usize,
    /// Explicit run id / directory name under `.autoatlas/runs/`. Never overwritten.
    pub id: Option<String>,
    /// Print only `run.json` on stdout instead of the human summary.
    pub json: bool,
}

/// One entry of `run.json` -> `fileChanges`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FileChange {
    /// POSIX-style path relative to the compared root.
    pub path: String,
    /// `added` | `modified` | `deleted`
    pub status: String,
}

/// One finding summary inside an [`EvidenceSnapshot`].
///
/// Deliberately minimal: fingerprint / ruleId / severity / blocking flag / optional file.
/// No `message`, `evidence` or source text is copied, so snapshots never duplicate
/// potentially sensitive finding details or large payloads.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotFinding {
    pub fingerprint: String,
    pub rule_id: String,
    pub severity: String,
    pub blocking: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
}

/// A real evidence snapshot captured around one rewrite attempt
/// (`run.json` -> `attempts[].before` / `attempts[].after`, B3).
///
/// * `before` = state at the START of the attempt: attempt 1 is the initial read-only
///   preflight assessment with zero cumulative changes; attempt N>1 is the previous
///   attempt's verified state (same `verdict` / counts / findings as the previous
///   attempt's `after`) with cumulative changes relative to the run base at that point.
/// * `after` = state after THIS attempt's verification (trusted-policy assessment when
///   policy/baseline was tampered with) with cumulative changes after the attempt.
///
/// `changedFiles` is cumulative relative to the comparison base (isolated: source
/// project; in-place: pre-run backup), exactly the existing `changedFiles` diff domain
/// (policy files included; run artifacts / skipped heavy dirs / symlinks excluded).
/// Snapshots contain no timestamps and no patch text; they are not a full diff.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceSnapshot {
    pub verdict: String,
    pub blocking: usize,
    pub advisory: usize,
    /// Deterministic order: (fingerprint, ruleId, severity, blocking, file).
    pub findings: Vec<SnapshotFinding>,
    /// Deterministic (sorted, de-duplicated) cumulative changed paths relative to base.
    pub changed_files: Vec<String>,
    /// Always true for snapshots written by this runner: a snapshot is only recorded
    /// after a complete assessment. (Kept explicit for consumers/forward compatibility.)
    #[serde(default)]
    pub verification_complete: bool,
}

impl EvidenceSnapshot {
    /// Build a snapshot from a completed [`Assessment`] plus the cumulative changed paths.
    /// Findings and paths are sorted deterministically so repeated runs are byte-stable.
    pub fn from_assessment(assessment: &Assessment, changed_files: Vec<String>) -> Self {
        let mut changed_files = changed_files;
        changed_files.sort();
        changed_files.dedup();
        let mut findings: Vec<SnapshotFinding> = assessment
            .findings
            .iter()
            .map(|f| SnapshotFinding {
                fingerprint: f.fingerprint.clone(),
                rule_id: f.rule_id.clone(),
                severity: f.severity.clone(),
                blocking: f.blocking,
                file: f.file.clone(),
            })
            .collect();
        findings.sort_by(|a, b| {
            (a.fingerprint.as_str(), a.rule_id.as_str(), a.severity.as_str(), a.blocking, a.file.as_deref().unwrap_or(""))
                .cmp(&(b.fingerprint.as_str(), b.rule_id.as_str(), b.severity.as_str(), b.blocking, b.file.as_deref().unwrap_or("")))
        });
        Self {
            verdict: assessment.verdict.clone(),
            blocking: assessment.blocking_count,
            advisory: assessment.advisory_count,
            findings,
            changed_files,
            verification_complete: true,
        }
    }
}

/// One agent attempt as recorded in `run.json` -> `attempts[]`.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AttemptRecord {
    pub attempt: usize,
    #[serde(default)]
    pub agent_exit_code: Option<i32>,
    pub timed_out: bool,
    /// `attempt` when `--timeout-secs` cut this attempt short, `totalBudget` when the
    /// whole-run `--max-total-seconds` budget ran out first. Absent when not timed out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_cause: Option<String>,
    pub duration_ms: u64,
    #[serde(default)]
    pub verdict: Option<String>,
    #[serde(default)]
    pub blocking_count: Option<usize>,
    #[serde(default)]
    pub advisory_count: Option<usize>,
    /// Allowed scope of THIS attempt (sorted): `GeneratedPrompt.scope` for generated
    /// prompts, or the parsed `## SCOPE` list of a `--task` prompt on attempt 1.
    #[serde(default)]
    pub scope: Vec<String>,
    /// Files changed outside this attempt's scope, or outside the union of scopes granted
    /// so far (sorted). Recorded even when `--allow-out-of-scope` tolerates them.
    #[serde(default)]
    pub out_of_scope_files: Vec<String>,
    /// Policy/baseline files found tampered after this attempt (sorted).
    #[serde(default)]
    pub policy_violations: Vec<String>,
    /// File name relative to the run directory, e.g. `attempt-01.prompt.md`.
    pub prompt_file: String,
    /// File name relative to the run directory, e.g. `attempt-01.log`.
    pub log_file: String,
    /// Last [`OUTPUT_TAIL_MAX_CHARS`] characters of the combined stdout+stderr log.
    #[serde(default)]
    pub output_tail: String,
    #[serde(default)]
    pub output_truncated: bool,
    /// `task` | `blockers` | `feedback`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt_source: Option<String>,
    /// Spawn / wait error of the agent process itself, when one was observed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_error: Option<String>,
    /// Real evidence state at the START of this attempt (B3). Optional for backward
    /// compatibility: old `run.json` records have no such field and deserialize as `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<EvidenceSnapshot>,
    /// Real evidence state AFTER this attempt's verification (B3). Optional for backward
    /// compatibility; only recorded attempts (never early-returned/erroring ones) carry it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<EvidenceSnapshot>,
}

/// Wall-clock and changed-files budget accounting (`run.json` -> `budget`).
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct BudgetInfo {
    /// `--max-total-seconds`; 0 means unlimited.
    pub max_total_seconds: f64,
    /// `--max-changed-files`; 0 means unlimited.
    pub max_changed_files: usize,
    /// Measured wall clock of the whole run, updated when run.json is written.
    pub elapsed_ms: u64,
    /// True when either budget limit was hit (see `exceededBy`).
    pub exceeded: bool,
    /// `"totalTime"` and/or `"changedFiles"` (deterministic order).
    #[serde(default)]
    pub exceeded_by: Vec<String>,
    /// Largest changed-files count observed after any attempt's verification.
    #[serde(default)]
    pub observed_changed_files: usize,
}

impl Default for BudgetInfo {
    fn default() -> Self {
        Self { max_total_seconds: 0.0, max_changed_files: 0, elapsed_ms: 0, exceeded: false, exceeded_by: Vec::new(), observed_changed_files: 0 }
    }
}

/// `run.json` -> `sarifInputs[]`: one preserved SARIF input of this run.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SarifInputRecord {
    /// Preserved copy relative to the run directory, e.g. `inputs/01-report.sarif`.
    pub file: String,
    /// Original resolved source path supplied by the caller.
    pub source: String,
}

/// One SARIF input captured at run start: the resolved source plus the trusted bytes kept
/// in memory for the whole run. Assessments never rely on the mutable source file after
/// this snapshot is taken.
#[derive(Clone, Debug)]
struct SarifInput {
    source: PathBuf,
    name: String,
    bytes: Vec<u8>,
}

/// Machine-readable record written to `.autoatlas/runs/<run-id>/run.json`.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RunRecord {
    pub schema_version: String,
    pub run_id: String,
    /// Run directory relative to the project root: `.autoatlas/runs/<run-id>`.
    pub run_dir: String,
    /// Absolute project root this run was started from.
    pub project_root: String,
    /// Absolute workspace the agent edited (`.../workspace` in isolated mode, root in-place).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_dir: Option<String>,
    /// `isolated` | `in-place`
    pub mode: String,
    /// `passed` | `exhausted` | `already_green` | `error` | `violation` | `budget_exceeded`
    pub status: String,
    /// Process exit code for this command: 0 passed/already_green; 1 exhausted, violation
    /// or budget_exceeded; 2 error.
    pub exit_code: i32,
    pub agent_cmd: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
    /// Effective `--allow-out-of-scope` value for this run.
    #[serde(default)]
    pub allow_out_of_scope: bool,
    /// Union of all allowed scope entries across attempts (sorted). Empty for already_green.
    #[serde(default)]
    pub scope: Vec<String>,
    /// Files changed outside the allowed scope in at least one attempt (sorted). With
    /// `allowOutOfScope: true` they are recorded as tolerated warnings, not a failure.
    #[serde(default)]
    pub out_of_scope_files: Vec<String>,
    /// `.autoatlas/quality.yaml` / `.autoatlas/baseline.json` / `.autoatlas/structure-policy.yaml`
    /// paths whose content or existence differed from the pre-run trusted state (sorted).
    /// Never bypassable.
    #[serde(default)]
    pub policy_violations: Vec<String>,
    pub max_attempts: usize,
    pub timeout_secs: f64,
    pub baseline_used: bool,
    pub run_commands: bool,
    pub started_at: String,
    pub finished_at: String,
    pub run_duration_ms: u64,
    /// Actual wall-clock of the whole run (same value as `runDurationMs`/`budget.elapsedMs`).
    #[serde(default)]
    pub total_duration_ms: u64,
    /// Budget settings and accounting for this run.
    #[serde(default)]
    pub budget: BudgetInfo,
    pub attempts: Vec<AttemptRecord>,
    /// True only when an in-place workspace was rolled back to its pre-run snapshot.
    pub restored: bool,
    /// Paths (sorted) that differ between the final workspace and its comparison root.
    /// Isolated: workspace vs. source. In-place: root vs. pre-run snapshot.
    pub changed_files: Vec<String>,
    #[serde(default)]
    pub file_changes: Vec<FileChange>,
    /// SARIF inputs captured before the agent ran and preserved inside this run directory.
    /// Empty (and omitted from `run.json`) when no `--sarif` / `sarifFiles` were supplied.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sarif_inputs: Vec<SarifInputRecord>,
    /// Files the agent changed before an in-place failure was rolled back.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reverted_files: Vec<String>,
    #[serde(default)]
    pub final_verdict: Option<String>,
    #[serde(default)]
    pub final_blocking: Option<usize>,
    #[serde(default)]
    pub final_advisory: Option<usize>,
    /// `already_green` | `passed` | `attempts_exhausted` | `no_fix_prompt` | `error`, or
    /// guard reasons joined with `+`: `policy_tamper`, `scope_violation`,
    /// `changed_files_budget_exceeded`, `total_time_budget_exceeded`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop_reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

// ---------------------------------------------------------------------------
// SARIF trusted inputs
// ---------------------------------------------------------------------------

/// Stable, filesystem-safe name for one preserved SARIF input (`01-report.sarif`).
fn safe_sarif_name(index: usize, path: &Path) -> String {
    let raw = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let mut clean: String = raw
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else { '_' })
        .collect();
    if clean.is_empty() || clean.chars().all(|c| c == '.') {
        clean = "report.sarif".into();
    }
    let lower = clean.to_ascii_lowercase();
    if !lower.ends_with(".sarif") && !lower.ends_with(".json") {
        clean.push_str(".sarif");
    }
    format!("{:02}-{}", index + 1, clean)
}

/// Read every SARIF input once, before the first gate and before any run directory exists.
/// A missing/unreadable input is a precondition error (CLI exit 2, no run directory).
fn load_sarif_inputs(root: &Path, files: &[PathBuf]) -> Result<Vec<SarifInput>> {
    let mut out: Vec<SarifInput> = Vec::new();
    for (i, file) in files.iter().enumerate() {
        let resolved = if file.is_absolute() { file.clone() } else { root.join(file) };
        let bytes = fs::read(&resolved)
            .with_context(|| format!("read --sarif input {} (resolved to {})", file.display(), resolved.display()))?;
        let name = safe_sarif_name(i, &resolved);
        out.push(SarifInput { source: resolved, name, bytes });
    }
    Ok(out)
}

/// Write/overwrite the canonical bytes of every captured input into `dir`.
/// Rewriting (not only creating once) is what defeats agent edits to the preserved copies:
/// each assessment calls this again from the in-memory snapshot before importing SARIF.
fn write_sarif_files(inputs: &[SarifInput], dir: &Path) -> Result<Vec<PathBuf>> {
    let mut out: Vec<PathBuf> = Vec::with_capacity(inputs.len());
    if inputs.is_empty() {
        return Ok(out);
    }
    fs::create_dir_all(dir).with_context(|| format!("create SARIF input directory {}", dir.display()))?;
    for input in inputs {
        let dest = dir.join(&input.name);
        // A same-user agent could replace the expected file with a directory. Remove it so
        // the canonical bytes can be restored; failures below still abort the run (fail closed).
        if let Ok(meta) = fs::symlink_metadata(&dest) {
            if meta.is_dir() {
                fs::remove_dir_all(&dest).with_context(|| format!("replace tampered SARIF input dir {}", dest.display()))?;
            }
        }
        atomic_write(&dest, &input.bytes).with_context(|| format!("write preserved SARIF input {}", dest.display()))?;
        out.push(dest);
    }
    Ok(out)
}

/// Drop guard for the temporary preflight copies used before a run directory exists.
struct TempSarifDir(Option<PathBuf>);
impl Drop for TempSarifDir {
    fn drop(&mut self) {
        if let Some(dir) = &self.0 {
            let _ = fs::remove_dir_all(dir);
        }
    }
}

/// Stage preflight copies from the in-memory snapshot in a fresh temp directory. These
/// are not in the repo/run dir, so no agent has run yet and the source project stays
/// read-only; the guard removes them after the initial gate.
fn stage_sarif_inputs(inputs: &[SarifInput]) -> Result<(TempSarifDir, Vec<PathBuf>)> {
    if inputs.is_empty() {
        return Ok((TempSarifDir(None), Vec::new()));
    }
    let base = std::env::temp_dir();
    for n in 0..100u32 {
        let dir = base.join(format!("autoatlas-sarif-{}-{}-{}", std::process::id(), nanos(), n));
        match fs::create_dir(&dir) {
            Ok(()) => {
                let guard = TempSarifDir(Some(dir.clone()));
                let files = write_sarif_files(inputs, &dir)?;
                return Ok((guard, files));
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e).with_context(|| format!("create temporary SARIF staging directory {}", dir.display())),
        }
    }
    bail!("could not allocate a temporary SARIF staging directory")
}

/// Run one assessment using the preserved SARIF copies under `<run_dir>/inputs/`.
///
/// Before the call the copies are re-materialized from the in-memory snapshot; afterwards
/// their bytes are checked again. If anything modified them in between (e.g. a lingering
/// child of the agent), the result is discarded and the assessment is repeated from the
/// snapshot. Persistent modification fails closed instead of trusting a weakened gate.
fn assess_with_preserved_sarif<T, F>(run_dir: &Path, inputs: &[SarifInput], mut assess: F) -> Result<T>
where
    F: FnMut(&[PathBuf]) -> Result<T>,
{
    if inputs.is_empty() {
        return assess(&[]);
    }
    let dir = run_dir.join("inputs");
    for attempt in 0..3 {
        let files = write_sarif_files(inputs, &dir)?;
        let out = assess(&files)?;
        let intact = files
            .iter()
            .zip(inputs.iter())
            .all(|(path, input)| fs::read(path).map(|bytes| bytes == input.bytes).unwrap_or(false));
        if intact {
            return Ok(out);
        }
        if attempt == 2 {
            break;
        }
    }
    bail!("preserved SARIF inputs were modified during assessment; refusing to trust the result")
}

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

/// Run the Auto Rewrite loop. Returns the process exit code (0/1/2) on completed runs;
/// `Err` is reserved for argument / preconditions failures before a run exists.
pub fn run_rewrite(root: &Path, options: &RewriteOptions) -> Result<i32> {
    if options.max_attempts == 0 {
        bail!("--max-attempts must be at least 1");
    }
    if !(options.timeout_secs.is_finite() && options.timeout_secs > 0.0) {
        bail!("--timeout-secs must be a positive finite number");
    }
    let timeout = Duration::try_from_secs_f64(options.timeout_secs)
        .map_err(|_| anyhow!("--timeout-secs is out of range: {}", options.timeout_secs))?;
    if !(options.max_total_seconds.is_finite() && options.max_total_seconds >= 0.0) {
        bail!("--max-total-seconds must be a non-negative finite number (0 disables the limit)");
    }
    let total_budget: Option<Duration> = if options.max_total_seconds == 0.0 {
        None
    } else {
        Some(Duration::try_from_secs_f64(options.max_total_seconds).map_err(|_| {
            anyhow!("--max-total-seconds is out of range: {}", options.max_total_seconds)
        })?)
    };
    if !root.is_dir() {
        bail!("project path is not a directory: {}", root.display());
    }
    let root = root.canonicalize().with_context(|| format!("resolve project path {}", root.display()))?;
    if let Some(id) = &options.id {
        validate_token("run id", id)?;
    }
    if let Some(task) = &options.task {
        validate_token("task id", task)?;
    }

    // Capture every SARIF input BEFORE any agent can run and before any run directory is
    // created. Missing/unreadable input is a precondition error (CLI exit 2, no run dir).
    // The bytes stay in memory for the whole run; all later assessments read copies
    // re-materialized from this snapshot, never the mutable original files.
    let sarif_inputs = load_sarif_inputs(&root, &options.sarif_files)?;

    let started_at = now_iso();
    let clock = Instant::now();
    let cli_agent_cmd = options.agent_cmd.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    let agent_cmd = cli_agent_cmd
        .clone()
        .or_else(|| std::env::var("ATLAS_AGENT_CMD").ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()));

    // Trusted policy state, captured BEFORE any agent can run. Every later attempt is
    // compared against this (content hash + existence); the in-memory Config/baseline
    // derived from it is what a tampered workspace gets assessed with.
    let trusted_policy = capture_policy_state(&root);

    // Initial gate: read-only on the source project (no artifacts are written here).
    // SARIF is imported from temporary copies of the in-memory snapshot, not from the
    // original files the agent could edit later.
    let (initial_sarif_guard, initial_sarif_files) = stage_sarif_inputs(&sarif_inputs)?;
    let (analysis, assessment, config) = run_assessment(&root, options, false, &initial_sarif_files)?;
    drop(initial_sarif_guard);
    let trusted_config = config.clone();
    let trusted_baseline = if options.no_baseline { None } else { load_baseline(&root) };
    let green = is_green(&assessment);

    // Preconditions before any run directory is created.
    let mut task_prompt: Option<String> = None;
    if !green {
        if agent_cmd.is_none() {
            bail!("the gate is not green and no agent command was provided; pass --agent-cmd <SHELL_CMD> or set ATLAS_AGENT_CMD");
        }
        if let Some(task) = &options.task {
            let task_path = root.join(AUTODIR).join("prompts").join(format!("{}.md", task));
            if !task_path.is_file() {
                bail!("task prompt not found: {} (generate it first or check --task)", task_path.display());
            }
            let text = fs::read_to_string(&task_path).with_context(|| format!("read task prompt {}", task_path.display()))?;
            if text.trim().is_empty() {
                bail!("task prompt is empty: {}", task_path.display());
            }
            task_prompt = Some(text);
        }
    }

    let (run_id, run_dir) = allocate_run_dir(&root, options.id.as_deref())?;
    let run_dir_rel = format!("{}/runs/{}", AUTODIR, run_id);
    let mut rec = RunRecord {
        schema_version: "1".into(),
        run_id: run_id.clone(),
        run_dir: run_dir_rel,
        project_root: display_path(&root).to_string_lossy().to_string(),
        workspace_dir: None,
        mode: if options.in_place { "in-place".into() } else { "isolated".into() },
        status: String::new(),
        exit_code: 2,
        agent_cmd: agent_cmd.clone().unwrap_or_default(),
        task: options.task.clone(),
        allow_out_of_scope: options.allow_out_of_scope,
        scope: Vec::new(),
        out_of_scope_files: Vec::new(),
        policy_violations: Vec::new(),
        max_attempts: options.max_attempts,
        timeout_secs: options.timeout_secs,
        baseline_used: trusted_baseline.is_some(),
        run_commands: options.run_commands,
        started_at,
        finished_at: String::new(),
        run_duration_ms: 0,
        total_duration_ms: 0,
        budget: BudgetInfo {
            max_total_seconds: options.max_total_seconds,
            max_changed_files: options.max_changed_files,
            elapsed_ms: 0,
            exceeded: false,
            exceeded_by: Vec::new(),
            observed_changed_files: 0,
        },
        attempts: Vec::new(),
        restored: false,
        changed_files: Vec::new(),
        file_changes: Vec::new(),
        sarif_inputs: Vec::new(),
        reverted_files: Vec::new(),
        final_verdict: Some(assessment.verdict.clone()),
        final_blocking: Some(assessment.blocking_count),
        final_advisory: Some(assessment.advisory_count),
        stop_reason: None,
        error: None,
        warnings: Vec::new(),
    };

    // Preserve the captured SARIF inputs in the run directory before the agent can run
    // (also for already-green runs, so the evidence behind that verdict is auditable).
    if !sarif_inputs.is_empty() {
        match write_sarif_files(&sarif_inputs, &run_dir.join("inputs")) {
            Ok(_) => {
                rec.sarif_inputs = sarif_inputs
                    .iter()
                    .map(|i| SarifInputRecord {
                        file: format!("inputs/{}", i.name),
                        source: display_path(&i.source).to_string_lossy().to_string(),
                    })
                    .collect();
            }
            Err(e) => {
                rec.status = "error".into();
                rec.exit_code = 2;
                rec.error = Some(format!("preserve SARIF inputs failed: {:#}", e));
                rec.stop_reason = Some("error".into());
                return finish_run(&run_dir, rec, options.json, clock);
            }
        }
    }

    if green {
        // Already green: the agent is never started (even when --task was supplied).
        rec.status = "already_green".into();
        rec.exit_code = 0;
        rec.stop_reason = Some("already_green".into());
        return finish_run(&run_dir, rec, options.json, clock);
    }

    let agent_cmd = agent_cmd.expect("agent command was checked above");
    let workspace: PathBuf = if options.in_place { root.clone() } else { run_dir.join("workspace") };
    let mut guard: Option<InPlaceGuard> = None;

    let prepared: Result<()> = (|| {
        if options.in_place {
            let original_dirs = collect_dirs(&root)?;
            let backup = run_dir.join("backup");
            copy_tree(&root, &backup)?;
            // Armed only after the backup is complete. Dropping the guard before an
            // explicit restore also covers panics while an agent is running.
            guard = Some(InPlaceGuard { root: root.clone(), backup, original_dirs, armed: true });
        } else {
            copy_tree(&root, &workspace)?;
        }
        Ok(())
    })();
    if let Err(e) = prepared {
        rec.status = "error".into();
        rec.exit_code = 2;
        rec.error = Some(format!("prepare workspace failed: {:#}", e));
        rec.stop_reason = Some("error".into());
        if let Some(g) = guard.as_mut() {
            g.disarm();
        }
        return finish_run(&run_dir, rec, options.json, clock);
    }
    rec.workspace_dir = Some(display_path(&workspace).to_string_lossy().to_string());

    // Trusted comparison base for per-attempt guards: the unchanged source project
    // (isolated) or the pre-run backup (in-place). Both hold the pre-agent policy files.
    let compare_base: PathBuf = if options.in_place { run_dir.join("backup") } else { root.clone() };
    let base_state = match collect_files(&compare_base) {
        Ok(state) => state,
        Err(e) => {
            rec.status = "error".into();
            rec.exit_code = 2;
            rec.error = Some(format!("snapshot comparison base failed: {:#}", e));
            rec.stop_reason = Some("error".into());
            if let Some(g) = guard.as_mut() {
                g.disarm(); // no agent ran; the source is untouched
            }
            return finish_run(&run_dir, rec, options.json, clock);
        }
    };

    let mut initial_state: Option<(AnalysisResult, Assessment, Config)> = Some((analysis, assessment, config));
    let mut latest_state: Option<(AnalysisResult, Assessment, Config)> = None;
    let mut first_task_prompt: Option<String> = task_prompt.take();
    let mut allowed_union: BTreeSet<String> = BTreeSet::new();
    let mut prev_state = base_state.clone();

    let drive: Result<()> = (|| {
        for attempt in 1..=options.max_attempts {
            // ---- 0. Whole-run wall-clock budget: never start another attempt once spent ----
            if let Some(limit) = total_budget {
                if clock.elapsed() >= limit {
                    mark_budget_exceeded(&mut rec, "totalTime");
                    apply_guard_terminal(&mut rec);
                    return Ok(());
                }
            }

            // ---- 0b. Capture the real "before" evidence snapshot BEFORE consuming the
            //          previous verification state for prompt generation.
            //          Attempt 1 = initial preflight + zero cumulative changes.
            //          Attempt N>1 = previous verified state + cumulative changes so far
            //          (this is exactly the previous attempt's `after` snapshot).
            let before_snapshot: Option<EvidenceSnapshot> = {
                let pre_attempt: Option<&Assessment> = if attempt == 1 {
                    initial_state.as_ref().map(|(_, s, _)| s)
                } else {
                    latest_state.as_ref().map(|(_, s, _)| s)
                };
                pre_attempt.map(|s| {
                    let changed_before: Vec<String> =
                        diff_state_maps(&base_state, &prev_state).into_iter().map(|c| c.path).collect();
                    EvidenceSnapshot::from_assessment(s, changed_before)
                })
            };

            // ---- 1. Build this attempt's prompt AND its allowed SCOPE ----
            let (prompt_source, prompt_text, scope): (&str, String, Vec<String>) = if attempt == 1 && first_task_prompt.is_some() {
                let body = first_task_prompt.take().unwrap_or_default();
                let parsed = parse_task_scope(&body);
                if parsed.is_empty() {
                    rec.warnings.push(format!(
                        "attempt {}: --task prompt has no parsable `## SCOPE (only these files may be modified)` list; no file is in scope, so any change is out of scope",
                        attempt
                    ));
                }
                ("task", body, parsed)
            } else {
                let state = if attempt == 1 { initial_state.take() } else { latest_state.take() };
                let (a, s, c) = state.ok_or_else(|| anyhow!("internal: no assessment state available for attempt {}", attempt))?;
                let generated = generate_fix_prompt(&a, &s, &c, Some(format!("rewrite-{}-attempt-{:02}", run_id, attempt)), None, None);
                match generated {
                    Ok(g) => (if attempt == 1 { "blockers" } else { "feedback" }, g.prompt, g.scope),
                    Err(e) => {
                        // e.g. UNKNOWN with no blockers: there is no new feedback to give.
                        rec.status = "exhausted".into();
                        rec.exit_code = 1;
                        rec.stop_reason = Some("no_fix_prompt".into());
                        rec.warnings.push(format!(
                            "attempt {}: no fix prompt could be generated from the latest blockers: {:#}",
                            attempt, e
                        ));
                        return Ok(());
                    }
                }
            };
            let scope_set: BTreeSet<String> = scope.iter().cloned().collect();
            for entry in &scope {
                if !rec.scope.contains(entry) {
                    rec.scope.push(entry.clone());
                }
            }
            rec.scope.sort();
            allowed_union.extend(scope_set.iter().cloned());

            let prompt = compose_prompt(&prompt_text);
            let prompt_name = format!("attempt-{:02}.prompt.md", attempt);
            let log_name = format!("attempt-{:02}.log", attempt);
            let prompt_path = run_dir.join(&prompt_name);
            let log_path = run_dir.join(&log_name);
            fs::write(&prompt_path, &prompt).with_context(|| format!("write {}", prompt_path.display()))?;

            // ---- 2. Run the agent; the wait is capped by the remaining whole-run budget ----
            let mut budget_cut = false;
            let effective_timeout = match total_budget {
                Some(limit) => {
                    let elapsed = clock.elapsed();
                    if elapsed >= limit {
                        mark_budget_exceeded(&mut rec, "totalTime");
                        apply_guard_terminal(&mut rec);
                        return Ok(());
                    }
                    let remaining = limit.saturating_sub(elapsed);
                    if remaining < timeout {
                        budget_cut = true;
                        remaining
                    } else {
                        timeout
                    }
                }
                None => timeout,
            };
            let agent = run_agent(&agent_cmd, &workspace, &prompt_path, &log_path, &run_id, attempt, effective_timeout)?;
            if budget_cut && agent.timed_out {
                // The wait ended because the whole-run budget ran out, not because --timeout-secs did.
                mark_budget_exceeded(&mut rec, "totalTime");
            }
            let timeout_cause = if agent.timed_out {
                Some(if budget_cut { "totalBudget" } else { "attempt" }.to_string())
            } else {
                None
            };

            // ---- 3. Trust guard: policy/baseline integrity is checked BEFORE verification ----
            // If the workspace policy was changed we never load it: the trusted in-memory
            // config + baseline from before the run are used for analysis/assessment instead.
            let ws_policy = capture_policy_state(&workspace);
            let src_policy = if options.in_place { ws_policy.clone() } else { capture_policy_state(&root) };
            let mut attempt_policy: Vec<String> = policy_violations_between(&trusted_policy, &ws_policy);
            if !options.in_place {
                for p in policy_violations_between(&trusted_policy, &src_policy) {
                    if !attempt_policy.contains(&p) {
                        attempt_policy.push(p);
                    }
                }
            }
            attempt_policy.sort();
            for p in &attempt_policy {
                if !rec.policy_violations.contains(p) {
                    rec.policy_violations.push(p.clone());
                }
            }
            rec.policy_violations.sort();

            let initially_tampered = !attempt_policy.is_empty();
            // Every attempt is assessed with the preserved SARIF snapshot re-materialized
            // from memory, never with the original (agent-writable) report path.
            let (mut wa, mut ws, mut wc) = if !initially_tampered {
                assess_with_preserved_sarif(&run_dir, &sarif_inputs, |files| {
                    run_assessment(&workspace, options, true, files)
                })
                .with_context(|| format!("verify workspace after attempt {}", attempt))?
            } else {
                let (a, s) = assess_with_preserved_sarif(&run_dir, &sarif_inputs, |files| {
                    run_trusted_assessment(&workspace, options, &trusted_config, trusted_baseline.as_ref(), files)
                })
                .with_context(|| format!("verify workspace with trusted policy after attempt {}", attempt))?;
                (a, s, trusted_config.clone())
            };
            // "After attempt" integrity check, part 2: also catch a policy/baseline file
            // changed by something running DURING verification (e.g. a configured
            // `--run-commands` step or a lingering background child of the agent).
            let mut late_tamper = false;
            {
                let mut after = policy_violations_between(&trusted_policy, &capture_policy_state(&workspace));
                if !options.in_place {
                    for p in policy_violations_between(&trusted_policy, &capture_policy_state(&root)) {
                        if !after.contains(&p) {
                            after.push(p);
                        }
                    }
                }
                for p in after {
                    if !attempt_policy.contains(&p) {
                        attempt_policy.push(p.clone());
                        late_tamper = true;
                    }
                    if !rec.policy_violations.contains(&p) {
                        rec.policy_violations.push(p);
                    }
                }
                attempt_policy.sort();
                rec.policy_violations.sort();
            }
            if late_tamper && !initially_tampered {
                // The original verification loaded a config that was not trusted at the end
                // of the attempt; redo it under the trusted in-memory policy so the recorded
                // gate result stays trustworthy.
                let (a, s) = assess_with_preserved_sarif(&run_dir, &sarif_inputs, |files| {
                    run_trusted_assessment(&workspace, options, &trusted_config, trusted_baseline.as_ref(), files)
                })
                .with_context(|| format!("verify workspace with trusted policy after attempt {}", attempt))?;
                wa = a;
                ws = s;
                wc = trusted_config.clone();
            }
            let verdict = ws.verdict.clone();
            let blocking = ws.blocking_count;
            let advisory = ws.advisory_count;

            // ---- 4. Trust guard: changed files vs. this attempt's SCOPE, plus the changed-files cap ----
            let post_state = collect_files(&workspace).with_context(|| format!("snapshot workspace after attempt {}", attempt))?;
            let cumulative: Vec<FileChange> = diff_state_maps(&base_state, &post_state);
            let incremental: Vec<FileChange> = diff_state_maps(&prev_state, &post_state);
            // (a) cumulative diff must stay inside the union of scopes granted so far;
            // (b) every file touched during THIS attempt must be inside THIS attempt's scope.
            // (a) alone would let a later, narrower prompt flag an earlier valid edit; (b)
            // alone would let a file from an earlier scope be edited again after being dropped.
            let mut out_now: BTreeSet<String> = BTreeSet::new();
            for fc in &cumulative {
                if !allowed_union.contains(&fc.path) {
                    out_now.insert(fc.path.clone());
                }
            }
            for fc in &incremental {
                if !scope_set.contains(&fc.path) {
                    out_now.insert(fc.path.clone());
                }
            }
            for p in &out_now {
                if !rec.out_of_scope_files.contains(p) {
                    rec.out_of_scope_files.push(p.clone());
                }
            }
            rec.out_of_scope_files.sort();
            if options.allow_out_of_scope && !out_now.is_empty() {
                let list: Vec<String> = out_now.iter().cloned().collect();
                rec.warnings.push(format!(
                    "out-of-scope changes allowed by --allow-out-of-scope (attempt {}): {}",
                    attempt,
                    list.join(", ")
                ));
            }
            // Real "after" evidence snapshot: verified state + cumulative changes after
            // this attempt (same diff domain as `cumulative` / final `changedFiles`).
            let after_snapshot = EvidenceSnapshot::from_assessment(
                &ws,
                cumulative.iter().map(|c| c.path.clone()).collect(),
            );
            rec.budget.observed_changed_files = rec.budget.observed_changed_files.max(cumulative.len());
            if options.max_changed_files > 0 && cumulative.len() > options.max_changed_files {
                mark_budget_exceeded(&mut rec, "changedFiles");
            }
            // The wall clock may also have run out during verification / configured commands.
            if let Some(limit) = total_budget {
                if clock.elapsed() >= limit {
                    mark_budget_exceeded(&mut rec, "totalTime");
                }
            }

            rec.attempts.push(AttemptRecord {
                attempt,
                agent_exit_code: agent.exit_code,
                timed_out: agent.timed_out,
                timeout_cause,
                duration_ms: agent.duration_ms,
                verdict: Some(verdict.clone()),
                blocking_count: Some(blocking),
                advisory_count: Some(advisory),
                scope: scope.clone(),
                out_of_scope_files: out_now.iter().cloned().collect(),
                policy_violations: attempt_policy.clone(),
                prompt_file: prompt_name,
                log_file: log_name,
                output_tail: agent.output_tail,
                output_truncated: agent.output_truncated,
                prompt_source: Some(prompt_source.to_string()),
                agent_error: agent.agent_error,
                before: before_snapshot,
                after: Some(after_snapshot),
            });
            rec.final_verdict = Some(verdict);
            rec.final_blocking = Some(blocking);
            rec.final_advisory = Some(advisory);

            // ---- 5. Guard decisions come BEFORE the gate-green check: a green verdict
            //         produced by tampering, scope escape or over budget is never accepted ----
            let scope_violation = !rec.out_of_scope_files.is_empty() && !rec.allow_out_of_scope;
            if !rec.policy_violations.is_empty() || scope_violation || rec.budget.exceeded {
                apply_guard_terminal(&mut rec);
                return Ok(());
            }

            // ---- 6. Success needs a green gate AND no triggered guard ----
            if is_green(&ws) {
                rec.status = "passed".into();
                rec.exit_code = 0;
                rec.stop_reason = Some("passed".into());
                return Ok(());
            }
            prev_state = post_state;
            latest_state = Some((wa, ws, wc));
        }
        rec.status = "exhausted".into();
        rec.exit_code = 1;
        rec.stop_reason = Some("attempts_exhausted".into());
        Ok(())
    })();

    let mut error_msg: Option<String> = None;
    if let Err(e) = drive {
        error_msg = Some(format!("{:#}", e));
    }

    if let Some(g) = guard.as_mut() {
        if error_msg.is_some() || rec.status != "passed" {
            // Failure / error / trust violation / budget overrun in in-place mode:
            // record what the agent touched, then roll back to the trusted snapshot.
            let before = diff_snapshots(&g.backup, &root);
            match before {
                Ok(changes) => rec.reverted_files = changes.into_iter().map(|c| c.path).collect(),
                Err(e) => rec.warnings.push(format!("could not diff the workspace before rollback: {:#}", e)),
            }
            match g.restore() {
                Ok(()) => {
                    rec.restored = true;
                    // Refresh .autoatlas artifacts so the saved assessment describes the
                    // restored on-disk state, not the failed intermediate attempt.
                    match assess_with_preserved_sarif(&run_dir, &sarif_inputs, |files| {
                        run_assessment(&root, options, true, files)
                    }) {
                        Ok((_, a, _)) => {
                            rec.final_verdict = Some(a.verdict);
                            rec.final_blocking = Some(a.blocking_count);
                            rec.final_advisory = Some(a.advisory_count);
                        }
                        Err(e) => rec.warnings.push(format!("post-restore re-assessment failed: {:#}", e)),
                    }
                }
                Err(e) => {
                    let rollback = format!("rollback failed: {:#}", e);
                    error_msg = Some(match error_msg {
                        Some(m) => format!("{}; {}", m, rollback),
                        None => rollback,
                    });
                    rec.restored = false;
                }
            }
        } else if rec.status == "passed" {
            // In-place success: keep the agent's changes and disarm the rollback guard.
            g.disarm();
        }
    }

    if let Some(msg) = error_msg {
        rec.status = "error".into();
        rec.exit_code = 2;
        rec.error = Some(msg);
        rec.stop_reason = Some("error".into());
    }

    // Final diff: isolated = workspace vs. source; in-place = root vs. backup snapshot.
    let left: PathBuf = if options.in_place { run_dir.join("backup") } else { root.clone() };
    match diff_snapshots(&left, &workspace) {
        Ok(changes) => {
            rec.changed_files = changes.iter().map(|c| c.path.clone()).collect();
            rec.file_changes = changes;
        }
        Err(e) => rec.warnings.push(format!("could not compute changed files: {:#}", e)),
    }

    // Final integrity check: a policy/baseline change that only shows up after the last
    // verification (or after finalization work) still invalidates the run. `passed` and
    // `already_green` can never stand in that case.
    {
        let mut final_violations = policy_violations_between(&trusted_policy, &capture_policy_state(&workspace));
        if !options.in_place {
            for p in policy_violations_between(&trusted_policy, &capture_policy_state(&root)) {
                if !final_violations.contains(&p) {
                    final_violations.push(p);
                }
            }
        }
        let mut new_policy = false;
        for p in final_violations {
            if !rec.policy_violations.contains(&p) {
                rec.policy_violations.push(p);
                new_policy = true;
            }
        }
        rec.policy_violations.sort();
        if new_policy {
            if rec.status == "passed" || rec.status == "already_green" || rec.status == "exhausted" {
                rec.status = "violation".into();
                rec.exit_code = 1;
                rec.stop_reason = guard_stop_reason(&rec);
            } else if rec.status == "violation" || rec.status == "budget_exceeded" {
                rec.stop_reason = guard_stop_reason(&rec);
            }
        }
    }

    finish_run(&run_dir, rec, options.json, clock)
}

// ---------------------------------------------------------------------------
// Assessment / prompt helpers
// ---------------------------------------------------------------------------

fn is_green(a: &Assessment) -> bool {
    // Same success rule as `atlas gate` (gate exits 0 only when the verdict is neither
    // BLOCKED nor UNKNOWN); `blocking_count == 0` is asserted as well by the task contract.
    a.verdict != "BLOCKED" && a.verdict != "UNKNOWN" && a.blocking_count == 0
}

/// Analyze + assess `root`. `write = false` is the read-only preflight on the source
/// project; `write = true` writes analysis/assessment artifacts (workspace verification,
/// or the in-place project after an agent ran / was rolled back).
fn run_assessment(
    root: &Path,
    options: &RewriteOptions,
    write: bool,
    sarif_files: &[PathBuf],
) -> Result<(AnalysisResult, Assessment, Config)> {
    let config = load_config(root)?;
    let analysis = if write {
        analyze_and_write(root, &config).with_context(|| format!("analyze {}", root.display()))?
    } else {
        analyze_repo(root, &config, None).with_context(|| format!("analyze {}", root.display()))?
    };
    let baseline = if options.no_baseline { None } else { load_baseline(root) };
    let assess_options = AssessOptions { run_commands: options.run_commands, sarif_files: sarif_files.to_vec() };
    let assessment = assess_repo_with_options(root, &analysis, &config, baseline.as_ref(), None, &assess_options)
        .with_context(|| format!("assess {}", root.display()))?;
    if write {
        write_assessment_artifacts(root, &assessment).with_context(|| format!("write assessment artifacts in {}", root.display()))?;
    }
    Ok((analysis, assessment, config))
}

/// Analyze + assess with an explicit trusted policy, ignoring the policy files currently
/// on disk in the workspace. Used when the workspace's `quality.yaml` / `baseline.json` /
/// `structure-policy.yaml` was tampered with, so the recorded gate result is still computed
/// under the pre-run trusted rules (including the original structure policy merged into
/// `trusted_config`: forbidEdges / allowEdges / lockedContracts) and baseline.
fn run_trusted_assessment(
    root: &Path,
    options: &RewriteOptions,
    trusted_config: &Config,
    trusted_baseline: Option<&BTreeSet<String>>,
    sarif_files: &[PathBuf],
) -> Result<(AnalysisResult, Assessment)> {
    let analysis = analyze_and_write(root, trusted_config).with_context(|| format!("analyze {} (trusted policy)", root.display()))?;
    let assess_options = AssessOptions { run_commands: options.run_commands, sarif_files: sarif_files.to_vec() };
    let assessment = assess_repo_with_options(root, &analysis, trusted_config, trusted_baseline, None, &assess_options)
        .with_context(|| format!("assess {} (trusted policy)", root.display()))?;
    write_assessment_artifacts(root, &assessment).with_context(|| format!("write assessment artifacts in {}", root.display()))?;
    Ok((analysis, assessment))
}

/// Parse the allowed files out of a `--task` prompt:
///
/// ```text
/// ## SCOPE (only these files may be modified)
/// - src/a.js
/// - `src/b.js`
///
/// ## READ ...
/// ```
///
/// Bullets (`- ` / `* `) under the `## SCOPE...` heading up to the next Markdown heading
/// are taken literally (backticks and a leading `./` stripped, `\` normalised to `/`).
/// Missing/empty SCOPE means NO file is allowed: the run stays fail-closed and any change
/// becomes out of scope. No glob expansion is performed.
fn parse_task_scope(prompt: &str) -> Vec<String> {
    let mut in_scope = false;
    let mut out: BTreeSet<String> = BTreeSet::new();
    for raw in prompt.lines() {
        let line = raw.trim();
        if line.starts_with('#') {
            let heading = line.trim_start_matches('#').trim_start();
            in_scope = heading.to_ascii_uppercase().starts_with("SCOPE");
            continue;
        }
        if !in_scope || line.is_empty() {
            continue;
        }
        let item = line.strip_prefix("- ").or_else(|| line.strip_prefix("* "));
        if let Some(rest) = item {
            let clean = rest.trim().trim_matches('`').trim().trim_start_matches("./").replace('\\', "/");
            if !clean.is_empty() {
                out.insert(clean);
            }
        }
    }
    out.into_iter().collect()
}

/// The exact bytes an agent sees on stdin: the original prompt plus the execution
/// contract (see [`RUNNER_ADDENDUM`]). Saved as `attempt-NN.prompt.md` and passed via
/// `ATLAS_PROMPT_FILE`, so prompt file == stdin == what the log's consumer can inspect.
fn compose_prompt(body: &str) -> String {
    format!("{}\n\n---\n\n{}\n", body.trim_end(), RUNNER_ADDENDUM)
}

fn validate_token(kind: &str, value: &str) -> Result<()> {
    if value.is_empty() || value.len() > 96 {
        bail!("invalid {} `{}`: must be 1..=96 characters", kind, value);
    }
    let first = value.chars().next().unwrap_or('\0');
    let last = value.chars().last().unwrap_or('\0');
    if !first.is_ascii_alphanumeric() || !last.is_ascii_alphanumeric() {
        bail!("invalid {} `{}`: must start and end with an ASCII letter or digit", kind, value);
    }
    if !value.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')) {
        bail!(
            "invalid {} `{}`: only ASCII letters, digits, '.', '_' and '-' are allowed (no path separators)",
            kind,
            value
        );
    }
    Ok(())
}

/// Create a fresh run directory. An explicit `--id` is never reused; generated ids get a
/// numeric suffix on collision.
fn allocate_run_dir(root: &Path, requested: Option<&str>) -> Result<(String, PathBuf)> {
    let base = root.join(AUTODIR).join("runs");
    fs::create_dir_all(&base).with_context(|| format!("create {}", base.display()))?;
    match requested {
        Some(id) => {
            let dir = base.join(id);
            if dir.exists() {
                bail!(
                    "run id `{}` already exists at {}; choose a new --id (existing runs are never overwritten)",
                    id,
                    dir.display()
                );
            }
            fs::create_dir(&dir).with_context(|| format!("create run directory {}", dir.display()))?;
            Ok((id.to_string(), dir))
        }
        None => {
            let stem = format!("run-{}-{}", Local::now().format("%Y%m%d-%H%M%S"), std::process::id());
            for n in 0..1000u32 {
                let id = if n == 0 { stem.clone() } else { format!("{}-{}", stem, n) };
                let dir = base.join(&id);
                match fs::create_dir(&dir) {
                    Ok(()) => return Ok((id, dir)),
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                    Err(e) => return Err(e).with_context(|| format!("create run directory {}", dir.display())),
                }
            }
            bail!("could not allocate a unique run id under {}", base.display())
        }
    }
}

// ---------------------------------------------------------------------------
// Agent process supervision
// ---------------------------------------------------------------------------

struct AgentRun {
    exit_code: Option<i32>,
    timed_out: bool,
    duration_ms: u64,
    output_tail: String,
    output_truncated: bool,
    agent_error: Option<String>,
}

fn elapsed_ms(started: Instant) -> u64 {
    started.elapsed().as_millis().min(u64::MAX as u128) as u64
}

/// User-facing form of an absolute path. On Windows, `canonicalize()` returns
/// `\\?\C:\...` verbatim paths; strip that prefix for values handed to the agent and
/// recorded in `run.json`, so they look like ordinary paths. Filesystem operations keep
/// using the canonical path internally.
fn display_path(path: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        let s = path.to_string_lossy();
        if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
            return PathBuf::from(format!(r"\\{}", rest));
        }
        if let Some(rest) = s.strip_prefix(r"\\?\") {
            return PathBuf::from(rest.to_string());
        }
    }
    path.to_path_buf()
}

/// Build the platform shell invocation for one agent command string.
///
/// Windows: `cmd.exe /D /S /C "<command>"` via raw args, like the command-gate runner.
/// Unix: `sh -c <command>` in its own process group so a timeout can kill the tree.
#[cfg(windows)]
fn shell_command(command_line: &str) -> Command {
    use std::os::windows::process::CommandExt;
    let mut cmd = Command::new("cmd.exe");
    cmd.raw_arg("/D /S /C \"");
    cmd.raw_arg(command_line);
    cmd.raw_arg("\"");
    // CREATE_NO_WINDOW: do not flash a console when the CLI is hosted from a GUI.
    cmd.creation_flags(0x0800_0000);
    cmd
}

#[cfg(not(windows))]
fn shell_command(command_line: &str) -> Command {
    use std::os::unix::process::CommandExt;
    let mut cmd = Command::new("sh");
    cmd.arg("-c").arg(command_line);
    cmd.process_group(0);
    cmd
}

/// Kill the direct child and every descendant. Windows walks the tree with
/// `taskkill /F /T`; Unix signals the process group created by `shell_command`.
fn kill_process_tree(child: &mut Child) {
    let pid = child.id();
    #[cfg(windows)]
    {
        let _ = Command::new("taskkill")
            .args(["/F", "/T", "/PID", &pid.to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    #[cfg(not(windows))]
    {
        let _ = Command::new("kill")
            .args(["-KILL", &format!("-{}", pid)])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    let _ = child.kill();
}

/// Run one agent attempt.
///
/// * stdin is redirected from the attempt prompt file (no pipe-buffer deadlock if the
///   agent never reads stdin; the child still sees an ordinary stdin stream with EOF).
/// * stdout and stderr are redirected to the same log file, so both are captured and
///   interleaved in write order.
/// * A spawn/exit failure is a normal observed outcome, not an `Err`: verification still
///   runs so partial edits are judged on their merits. Only local IO errors propagate.
#[allow(clippy::too_many_arguments)]
fn run_agent(
    agent_cmd: &str,
    cwd: &Path,
    prompt_path: &Path,
    log_path: &Path,
    run_id: &str,
    attempt: usize,
    timeout: Duration,
) -> Result<AgentRun> {
    let stdin = File::open(prompt_path).with_context(|| format!("open {}", prompt_path.display()))?;
    let log = File::create(log_path).with_context(|| format!("create {}", log_path.display()))?;
    let log_err = log.try_clone().with_context(|| format!("clone log handle {}", log_path.display()))?;

    let mut cmd = shell_command(agent_cmd);
    cmd.current_dir(cwd)
        .stdin(Stdio::from(stdin))
        .stdout(Stdio::from(log))
        .stderr(Stdio::from(log_err))
        .env("ATLAS_RUN_ID", run_id)
        .env("ATLAS_ATTEMPT", attempt.to_string())
        .env("ATLAS_PROMPT_FILE", display_path(prompt_path))
        .env("ATLAS_REWRITE", "1");

    let started = Instant::now();
    let mut child = match cmd.spawn() {
        Ok(child) => {
            drop(cmd);
            child
        }
        Err(err) => {
            drop(cmd);
            let message = format!("failed to start shell for agent command: {}", err);
            let _ = fs::write(log_path, format!("[spawn error] {}\n", message));
            let (output_tail, output_truncated) = read_tail(log_path, OUTPUT_TAIL_MAX_CHARS);
            return Ok(AgentRun {
                exit_code: None,
                timed_out: false,
                duration_ms: elapsed_ms(started),
                output_tail,
                output_truncated,
                agent_error: Some(message),
            });
        }
    };

    let mut timed_out = false;
    let mut wait_error: Option<String> = None;
    let mut exit_code: Option<i32> = None;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                exit_code = status.code();
                break;
            }
            Ok(None) => {
                let elapsed = started.elapsed();
                if elapsed >= timeout {
                    timed_out = true;
                    kill_process_tree(&mut child);
                    let _ = child.wait();
                    exit_code = None;
                    break;
                }
                let remaining = timeout.saturating_sub(elapsed);
                std::thread::sleep(POLL_INTERVAL.min(remaining));
            }
            Err(err) => {
                wait_error = Some(format!("wait failed: {}", err));
                let _ = child.kill();
                let _ = child.wait();
                break;
            }
        }
    }

    let duration_ms = elapsed_ms(started);
    let (output_tail, output_truncated) = read_tail(log_path, OUTPUT_TAIL_MAX_CHARS);
    Ok(AgentRun { exit_code, timed_out, duration_ms, output_tail, output_truncated, agent_error: wait_error })
}

/// Read at most the last `max_chars` characters of a log file without slurping a huge
/// file: only the last `4 * max_chars + 16` bytes are read, then bad UTF-8 at the cut is
/// replaced and the result is trimmed at a char boundary. Returns `(tail, truncated)`.
fn read_tail(path: &Path, max_chars: usize) -> (String, bool) {
    let mut file = match File::open(path) {
        Ok(f) => f,
        Err(_) => return (String::new(), false),
    };
    let len = file.metadata().map(|m| m.len()).unwrap_or(0);
    let max_bytes = (max_chars as u64).saturating_mul(4).saturating_add(16);
    let start = len.saturating_sub(max_bytes);
    if start > 0 && file.seek(SeekFrom::Start(start)).is_err() {
        return (String::new(), true);
    }
    let mut buf = Vec::new();
    if file.read_to_end(&mut buf).is_err() {
        return (String::new(), true);
    }
    let text = String::from_utf8_lossy(&buf);
    let count = text.chars().count();
    if count > max_chars {
        let skip = count - max_chars;
        (text.chars().skip(skip).collect(), true)
    } else {
        (text.into_owned(), start > 0)
    }
}

// ---------------------------------------------------------------------------
// Tree copy / snapshot / diff / restore
// ---------------------------------------------------------------------------

/// Copy the source tree into `dst`, skipping the same heavy directories the analyzer
/// skips and never following symlinks. The three Trust Guard policy files
/// (`.autoatlas/quality.yaml`, `.autoatlas/baseline.json`, `.autoatlas/structure-policy.yaml`)
/// are copied explicitly when present (the rest of `.autoatlas`, including `runs/`, is not).
fn copy_tree(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir_all(dst).with_context(|| format!("create {}", dst.display()))?;
    for entry in WalkDir::new(src).follow_links(false).into_iter().filter_entry(|e| {
        if e.depth() == 0 {
            return true;
        }
        if e.file_type().is_dir() {
            let name = e.file_name().to_string_lossy();
            return !SKIP_DIRS.iter().any(|s| *s == name.as_ref());
        }
        true
    }) {
        let entry = entry.with_context(|| format!("walk {}", src.display()))?;
        let rel = entry.path().strip_prefix(src).with_context(|| format!("strip prefix {}", src.display()))?;
        if rel.as_os_str().is_empty() {
            continue;
        }
        let ft = entry.file_type();
        if ft.is_dir() {
            fs::create_dir_all(dst.join(rel)).with_context(|| format!("create directory {}", dst.join(rel).display()))?;
        } else if ft.is_file() {
            let target = dst.join(rel);
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).with_context(|| format!("create directory {}", parent.display()))?;
            }
            fs::copy(entry.path(), &target)
                .with_context(|| format!("copy {} -> {}", entry.path().display(), target.display()))?;
        }
        // Symlinks are intentionally not copied.
    }
    for rel in POLICY_FILES {
        let from = src.join(rel);
        if from.is_file() {
            let to = dst.join(rel);
            if let Some(parent) = to.parent() {
                fs::create_dir_all(parent).with_context(|| format!("create directory {}", parent.display()))?;
            }
            fs::copy(&from, &to).with_context(|| format!("copy {} -> {}", from.display(), to.display()))?;
        }
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct FileState {
    digest: String,
}

fn digest_file(path: &Path) -> Result<String> {
    let mut file = File::open(path).with_context(|| format!("open {} for hashing", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).with_context(|| format!("read {}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

/// Snapshot domain: every regular file under `root` that the analyzer would scan (heavy
/// dirs skipped, symlinks skipped) plus the three [`POLICY_FILES`] under `.autoatlas/`.
fn collect_files(root: &Path) -> Result<BTreeMap<String, FileState>> {
    let mut out = BTreeMap::new();
    for entry in WalkDir::new(root).follow_links(false).into_iter().filter_entry(|e| {
        if e.depth() == 0 {
            return true;
        }
        if e.file_type().is_dir() {
            let name = e.file_name().to_string_lossy();
            return !SKIP_DIRS.iter().any(|s| *s == name.as_ref());
        }
        true
    }) {
        let entry = entry.with_context(|| format!("walk {}", root.display()))?;
        if !entry.file_type().is_file() {
            continue;
        }
        let rel = match entry.path().strip_prefix(root) {
            Ok(rel) => rel.to_string_lossy().replace('\\', "/"),
            Err(_) => continue,
        };
        if rel.is_empty() {
            continue;
        }
        out.insert(rel, FileState { digest: digest_file(entry.path())? });
    }
    for rel in POLICY_FILES {
        let p = root.join(rel);
        if p.is_file() && !out.contains_key(rel) {
            out.insert(rel.to_string(), FileState { digest: digest_file(&p)? });
        }
    }
    Ok(out)
}

/// Directories in the snapshot domain (used to restore originally-empty directories and
/// to prune directories created by the agent during rollback).
fn collect_dirs(root: &Path) -> Result<BTreeSet<String>> {
    let mut out = BTreeSet::new();
    for entry in WalkDir::new(root).follow_links(false).into_iter().filter_entry(|e| {
        if e.depth() == 0 {
            return true;
        }
        if e.file_type().is_dir() {
            let name = e.file_name().to_string_lossy();
            return !SKIP_DIRS.iter().any(|s| *s == name.as_ref());
        }
        true
    }) {
        let entry = entry.with_context(|| format!("walk {}", root.display()))?;
        if entry.depth() == 0 || !entry.file_type().is_dir() {
            continue;
        }
        if let Ok(rel) = entry.path().strip_prefix(root) {
            let rel = rel.to_string_lossy().replace('\\', "/");
            if !rel.is_empty() {
                out.insert(rel);
            }
        }
    }
    Ok(out)
}

/// Compare two collected file-state maps by relative path + SHA-256 digest.
fn diff_state_maps(l: &BTreeMap<String, FileState>, r: &BTreeMap<String, FileState>) -> Vec<FileChange> {
    let mut out: Vec<FileChange> = Vec::new();
    for (path, lf) in l {
        match r.get(path) {
            None => out.push(FileChange { path: path.clone(), status: "deleted".into() }),
            Some(rf) if rf.digest != lf.digest => out.push(FileChange { path: path.clone(), status: "modified".into() }),
            _ => {}
        }
    }
    for path in r.keys() {
        if !l.contains_key(path) {
            out.push(FileChange { path: path.clone(), status: "added".into() });
        }
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out
}

/// Compare two snapshot roots by relative path + SHA-256. Result is sorted by path.
fn diff_snapshots(left: &Path, right: &Path) -> Result<Vec<FileChange>> {
    let l = collect_files(left)?;
    let r = collect_files(right)?;
    Ok(diff_state_maps(&l, &r))
}

// ---------------------------------------------------------------------------
// Trust guard: policy/baseline snapshots, budget bookkeeping, stop reasons
// ---------------------------------------------------------------------------

/// Content digests (or absence) of every file in [`POLICY_FILES`]: `quality.yaml`,
/// `baseline.json` and `structure-policy.yaml`.
#[derive(Clone, Debug, PartialEq, Eq)]
struct PolicyState {
    digests: BTreeMap<&'static str, Option<String>>,
}

fn policy_file_digest(root: &Path, rel: &str) -> Option<String> {
    let p = root.join(rel);
    if !p.is_file() {
        return None;
    }
    digest_file(&p).ok().map(|d| format!("sha256:{}", d))
}

/// Snapshot every policy file by SHA-256 and existence. A missing file is `None`; creating
/// it later (e.g. forging a `structure-policy.yaml` where the source had none), deleting
/// it, or changing one byte all compare unequal to the trusted state.
fn capture_policy_state(root: &Path) -> PolicyState {
    PolicyState { digests: POLICY_FILES.iter().map(|rel| (*rel, policy_file_digest(root, rel))).collect() }
}

/// Paths (in [`POLICY_FILES`] order) whose policy state differs from the trusted snapshot.
fn policy_violations_between(trusted: &PolicyState, current: &PolicyState) -> Vec<String> {
    POLICY_FILES
        .iter()
        .filter(|rel| trusted.digests.get(**rel) != current.digests.get(**rel))
        .map(|rel| rel.to_string())
        .collect()
}

fn mark_budget_exceeded(rec: &mut RunRecord, reason: &str) {
    rec.budget.exceeded = true;
    if !rec.budget.exceeded_by.iter().any(|x| x == reason) {
        rec.budget.exceeded_by.push(reason.to_string());
    }
}

/// Deterministic list of guard reasons currently triggered by `rec`.
fn guard_reasons(rec: &RunRecord) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    if !rec.policy_violations.is_empty() {
        out.push("policy_tamper");
    }
    if !rec.out_of_scope_files.is_empty() && !rec.allow_out_of_scope {
        out.push("scope_violation");
    }
    if rec.budget.exceeded_by.iter().any(|x| x == "changedFiles") {
        out.push("changed_files_budget_exceeded");
    }
    if rec.budget.exceeded_by.iter().any(|x| x == "totalTime") {
        out.push("total_time_budget_exceeded");
    }
    out
}

fn guard_stop_reason(rec: &RunRecord) -> Option<String> {
    let parts = guard_reasons(rec);
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("+"))
    }
}

/// Turn triggered guards into a terminal failed run: `violation` when policy/baseline or
/// (non-allowed) scope was breached, otherwise `budget_exceeded`. Always exit 1.
fn apply_guard_terminal(rec: &mut RunRecord) -> bool {
    let violation = !rec.policy_violations.is_empty() || (!rec.out_of_scope_files.is_empty() && !rec.allow_out_of_scope);
    if !violation && !rec.budget.exceeded {
        return false;
    }
    rec.status = if violation { "violation".into() } else { "budget_exceeded".into() };
    rec.exit_code = 1;
    rec.stop_reason = guard_stop_reason(rec);
    true
}

fn make_writable(path: &Path) {
    if let Ok(md) = fs::symlink_metadata(path) {
        let mut perm = md.permissions();
        if perm.readonly() {
            perm.set_readonly(false);
            let _ = fs::set_permissions(path, perm);
        }
    }
}

/// Create the parent directories of `rel` under `root`, replacing a non-directory
/// (or directory symlink) that an agent may have left in the way.
fn ensure_parent_dirs(root: &Path, rel: &str) -> Result<()> {
    let parts: Vec<&str> = rel.split('/').collect();
    if parts.len() <= 1 {
        return Ok(());
    }
    let mut cur = root.to_path_buf();
    for part in &parts[..parts.len() - 1] {
        cur.push(part);
        match fs::symlink_metadata(&cur) {
            Ok(md) if md.file_type().is_dir() => {}
            Ok(_) => {
                make_writable(&cur);
                let _ = fs::remove_file(&cur);
            }
            Err(_) => {}
        }
        fs::create_dir_all(&cur).with_context(|| format!("create directory {}", cur.display()))?;
    }
    Ok(())
}

/// Roll `root` back to the `backup` snapshot.
///
/// 1. Restore every snapshotted file (overwriting / replacing whatever is there).
/// 2. Delete files in the snapshot domain that did not exist in the snapshot.
/// 3. Prune now-empty directories that did not exist before, then recreate original dirs.
///
/// `.autoatlas` is outside the snapshot domain except for the three [`POLICY_FILES`]
/// (`quality.yaml`, `baseline.json`, `structure-policy.yaml`), so run records and other
/// artifacts are never deleted here.
fn restore_snapshot(root: &Path, backup: &Path, original_dirs: &BTreeSet<String>) -> Result<()> {
    let backup_files = collect_files(backup).with_context(|| format!("read backup snapshot {}", backup.display()))?;
    if !backup.is_dir() {
        bail!("backup snapshot is missing: {}", backup.display());
    }
    let mut failures: Vec<String> = Vec::new();

    for rel in backup_files.keys() {
        let src = backup.join(rel);
        let dst = root.join(rel);
        let step: Result<()> = (|| {
            ensure_parent_dirs(root, rel)?;
            if let Ok(md) = fs::symlink_metadata(&dst) {
                if md.file_type().is_dir() {
                    fs::remove_dir_all(&dst).with_context(|| format!("remove directory blocking {}", dst.display()))?;
                } else {
                    make_writable(&dst);
                    fs::remove_file(&dst).with_context(|| format!("replace {}", dst.display()))?;
                }
            }
            fs::copy(&src, &dst).with_context(|| format!("restore {} -> {}", src.display(), dst.display()))?;
            Ok(())
        })();
        if let Err(e) = step {
            failures.push(format!("{:#}", e));
        }
    }

    let current = match collect_files(root) {
        Ok(c) => c,
        Err(e) => {
            failures.push(format!("list workspace during rollback: {:#}", e));
            BTreeMap::new()
        }
    };
    for rel in current.keys() {
        if backup_files.contains_key(rel) {
            continue;
        }
        let p = root.join(rel);
        let step: Result<()> = (|| {
            match fs::symlink_metadata(&p) {
                Ok(md) if md.file_type().is_dir() => fs::remove_dir_all(&p).with_context(|| format!("remove {}", p.display()))?,
                Ok(_) => {
                    make_writable(&p);
                    fs::remove_file(&p).with_context(|| format!("remove new file {}", p.display()))?;
                }
                Err(_) => {}
            }
            Ok(())
        })();
        if let Err(e) = step {
            failures.push(format!("{:#}", e));
        }
    }

    // Prune empty directories that the agent created (deepest first).
    let mut candidates: Vec<String> = Vec::new();
    for entry in WalkDir::new(root).follow_links(false).into_iter().filter_entry(|e| {
        if e.depth() == 0 {
            return true;
        }
        if e.file_type().is_dir() {
            let name = e.file_name().to_string_lossy();
            return !SKIP_DIRS.iter().any(|s| *s == name.as_ref());
        }
        true
    }) {
        let entry = match entry {
            Ok(e) => e,
            Err(_) => continue,
        };
        if entry.depth() == 0 || !entry.file_type().is_dir() {
            continue;
        }
        if let Ok(rel) = entry.path().strip_prefix(root) {
            let rel = rel.to_string_lossy().replace('\\', "/");
            if !rel.is_empty() && !original_dirs.contains(&rel) {
                candidates.push(rel);
            }
        }
    }
    candidates.sort_by_key(|p| std::cmp::Reverse(p.matches('/').count()));
    for rel in candidates {
        let _ = fs::remove_dir(root.join(rel)); // only succeeds when empty
    }

    // Recreate directories that existed before the run (including originally empty ones).
    for rel in original_dirs {
        fs::create_dir_all(root.join(rel)).with_context(|| format!("recreate directory {}", root.join(rel).display()))?;
    }

    if failures.is_empty() {
        Ok(())
    } else {
        Err(anyhow!("{} rollback step(s) failed: {}", failures.len(), failures.join(" | ")))
    }
}

/// Panic-safe rollback guard for `--in-place`. If anything unwinds while the guard is
/// armed, `Drop` attempts the same snapshot restore; a normal failure path calls
/// `restore()` explicitly and reports the result, while a successful run calls `disarm()`.
struct InPlaceGuard {
    root: PathBuf,
    backup: PathBuf,
    original_dirs: BTreeSet<String>,
    armed: bool,
}

impl InPlaceGuard {
    fn restore(&mut self) -> Result<()> {
        let r = restore_snapshot(&self.root, &self.backup, &self.original_dirs);
        if r.is_ok() {
            self.armed = false;
        }
        r
    }

    fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for InPlaceGuard {
    fn drop(&mut self) {
        if self.armed {
            let _ = restore_snapshot(&self.root, &self.backup, &self.original_dirs);
        }
    }
}

// ---------------------------------------------------------------------------
// Reporting
// ---------------------------------------------------------------------------

fn finish_run(run_dir: &Path, mut rec: RunRecord, json: bool, clock: Instant) -> Result<i32> {
    rec.finished_at = now_iso();
    let final_elapsed = elapsed_ms(clock);
    rec.run_duration_ms = final_elapsed;
    rec.total_duration_ms = final_elapsed;
    rec.budget.elapsed_ms = final_elapsed;

    // Last-chance wall-clock check: a run that only crosses the total budget while its
    // final bookkeeping happens must not be reported as passed / already_green.
    if rec.budget.max_total_seconds > 0.0 {
        if let Ok(limit) = Duration::try_from_secs_f64(rec.budget.max_total_seconds) {
            if clock.elapsed() >= limit {
                mark_budget_exceeded(&mut rec, "totalTime");
                if rec.status == "passed" || rec.status == "already_green" {
                    rec.status = "budget_exceeded".into();
                    rec.exit_code = 1;
                    rec.stop_reason = guard_stop_reason(&rec);
                } else if rec.status == "violation" || rec.status == "budget_exceeded" {
                    rec.stop_reason = guard_stop_reason(&rec);
                } else if rec.status == "exhausted" {
                    let base = rec.stop_reason.clone().unwrap_or_else(|| "attempts_exhausted".into());
                    if !base.contains("total_time_budget_exceeded") {
                        rec.stop_reason = Some(format!("{}+total_time_budget_exceeded", base));
                    }
                }
            }
        }
    }

    let run_json = serde_json::to_string_pretty(&rec).context("serialize run.json")? + "\n";
    let run_path = run_dir.join("run.json");
    fs::write(&run_path, &run_json).with_context(|| format!("write {}", run_path.display()))?;
    let summary_path = run_dir.join("summary.md");
    fs::write(&summary_path, render_summary(&rec)).with_context(|| format!("write {}", summary_path.display()))?;
    if json {
        // Contract: with --json, stdout is exactly the run.json document and nothing else.
        print!("{}", run_json);
        let _ = std::io::Write::flush(&mut std::io::stdout());
    } else {
        print_human(&rec);
    }
    Ok(rec.exit_code)
}

fn status_char(status: &str) -> &'static str {
    match status {
        "added" => "A",
        "deleted" => "D",
        _ => "M",
    }
}

fn print_human(rec: &RunRecord) {
    println!("AutoAtlas Rewrite - {}", rec.run_id);
    println!("  status: {} (exit {})", rec.status, rec.exit_code);
    println!("  mode: {}", rec.mode);
    println!("  attempts: {} / {}", rec.attempts.len(), rec.max_attempts);
    if let (Some(v), Some(b), Some(a)) = (&rec.final_verdict, rec.final_blocking, rec.final_advisory) {
        println!("  final: {} | {} blocking | {} advisory", v, b, a);
    }
    println!("  changed files: {}", rec.changed_files.len());
    for fc in &rec.file_changes {
        println!("    {} {}", status_char(&fc.status), fc.path);
    }
    println!(
        "  total: {} ms | budget: max {} s wall clock, max {} changed files | exceeded: {}{}",
        rec.total_duration_ms,
        rec.budget.max_total_seconds,
        rec.budget.max_changed_files,
        rec.budget.exceeded,
        if rec.budget.exceeded_by.is_empty() { String::new() } else { format!(" ({})", rec.budget.exceeded_by.join(", ")) }
    );
    for p in &rec.policy_violations {
        println!("  POLICY/BASELINE VIOLATION: {} (trusted snapshot differs; run not accepted)", p);
    }
    if !rec.out_of_scope_files.is_empty() {
        println!(
            "  out-of-scope files: {} (allowOutOfScope: {})",
            rec.out_of_scope_files.join(", "),
            rec.allow_out_of_scope
        );
    }
    if rec.restored {
        println!("  restored: true (in-place workspace rolled back to the pre-run snapshot)");
    }
    if let Some(err) = &rec.error {
        println!("  error: {}", err);
    }
    println!("  run:     {}/run.json", rec.run_dir);
    println!("  summary: {}/summary.md", rec.run_dir);
    for w in &rec.warnings {
        println!("  warning: {}", w);
    }
}

fn render_summary(rec: &RunRecord) -> String {
    let mut s = String::new();
    s.push_str("# AutoAtlas Rewrite Summary\n\n");
    s.push_str(&format!("- Run: `{}`\n", rec.run_id));
    s.push_str(&format!("- Status: **{}** (exit {})\n", rec.status, rec.exit_code));
    if rec.status == "violation" || rec.status == "budget_exceeded" {
        s.push_str(&format!(
            "- Acceptance: **NOT ACCEPTED** — the trust guard ended this run with `{}` (exit 1). Do not treat this result as a fix.\n",
            rec.status
        ));
    }
    s.push_str(&format!("- Mode: {}\n", rec.mode));
    s.push_str(&format!(
        "- Agent command: {}\n",
        if rec.agent_cmd.trim().is_empty() { "_(not set; agent was not needed)_".to_string() } else { format!("`{}`", rec.agent_cmd.replace('`', "'")) }
    ));
    if let Some(task) = &rec.task {
        s.push_str(&format!("- Task prompt: `{}`\n", task));
    }
    s.push_str(&format!("- Started: {}\n", rec.started_at));
    s.push_str(&format!("- Finished: {} ({} ms)\n", rec.finished_at, rec.run_duration_ms));
    let verdict_label = if rec.status == "violation" || rec.status == "budget_exceeded" {
        "Gate verdict (not accepted; see status above)"
    } else {
        "Final verdict"
    };
    match (&rec.final_verdict, rec.final_blocking, rec.final_advisory) {
        (Some(v), Some(b), Some(a)) => s.push_str(&format!("- {}: **{}** | {} blocking | {} advisory\n", verdict_label, v, b, a)),
        (Some(v), b, a) => s.push_str(&format!(
            "- {}: **{}** | {} blocking | {} advisory\n",
            verdict_label,
            v,
            b.map(|x| x.to_string()).unwrap_or_else(|| "?".into()),
            a.map(|x| x.to_string()).unwrap_or_else(|| "?".into())
        )),
        _ => s.push_str("- Final verdict: _not established_\n"),
    }
    s.push_str(&format!("- Baseline used: {}\n", if rec.baseline_used { "yes" } else { "no" }));
    s.push_str(&format!("- External commands run: {}\n", if rec.run_commands { "yes" } else { "no" }));
    s.push_str(&format!("- Restored from backup: {}\n", if rec.restored { "yes" } else { "no" }));
    s.push_str(&format!("- Total duration: {} ms\n", rec.total_duration_ms));
    s.push_str(&format!(
        "- Budget: max total seconds {} (0 = unlimited), max changed files {} (0 = unlimited), elapsed {} ms, exceeded: {}{}\n",
        rec.budget.max_total_seconds,
        rec.budget.max_changed_files,
        rec.budget.elapsed_ms,
        if rec.budget.exceeded { "YES" } else { "no" },
        if rec.budget.exceeded_by.is_empty() { String::new() } else { format!(" ({})", rec.budget.exceeded_by.join(", ")) }
    ));
    s.push_str(&format!(
        "- SCOPE (allowed files, union across attempts): {}\n",
        if rec.scope.is_empty() { "_(none)_".to_string() } else { rec.scope.iter().map(|p| format!("`{}`", p)).collect::<Vec<_>>().join(", ") }
    ));
    s.push_str(&format!("- Allow out-of-scope (`--allow-out-of-scope`): {}\n", if rec.allow_out_of_scope { "yes" } else { "no" }));
    s.push_str(&format!(
        "- Out-of-scope files: {}{}\n",
        if rec.out_of_scope_files.is_empty() { "none".to_string() } else { rec.out_of_scope_files.iter().map(|p| format!("`{}`", p)).collect::<Vec<_>>().join(", ") },
        if rec.out_of_scope_files.is_empty() || !rec.allow_out_of_scope { "" } else { " (tolerated by --allow-out-of-scope; recorded as warnings)" }
    ));
    s.push_str(&format!(
        "- Policy/baseline violations: {}\n",
        if rec.policy_violations.is_empty() { "none".to_string() } else { format!("**{}**", rec.policy_violations.iter().map(|p| format!("`{}`", p)).collect::<Vec<_>>().join(", ")) }
    ));
    if let Some(reason) = &rec.stop_reason {
        s.push_str(&format!("- Stop reason: `{}`\n", reason));
    }
    if let Some(err) = &rec.error {
        s.push_str(&format!("- Error: {}\n", err.replace('\n', " ")));
    }
    s.push_str(&format!("- Run record: `{}/run.json`\n", rec.run_dir));
    if let Some(ws) = &rec.workspace_dir {
        s.push_str(&format!("- Workspace: `{}`\n", ws));
    }
    s.push('\n');

    if !rec.warnings.is_empty() {
        s.push_str("## Warnings\n\n");
        for w in &rec.warnings {
            s.push_str(&format!("- {}\n", w));
        }
        s.push('\n');
    }

    // ---- Trust guard summary: explicit, never hidden behind a green gate verdict ----
    s.push_str("## Trust guard\n\n");
    s.push_str("| Check | Result |\n|---|---|\n");
    if rec.policy_violations.is_empty() {
        s.push_str("| Policy / baseline integrity | OK — `.autoatlas/quality.yaml`, `.autoatlas/baseline.json` and `.autoatlas/structure-policy.yaml` match the hashes/existence captured before any agent ran |\n");
    } else {
        s.push_str(&format!(
            "| Policy / baseline integrity | **VIOLATION** — tampered: {} (enforced; run not accepted) |\n",
            rec.policy_violations.iter().map(|p| format!("`{}`", p)).collect::<Vec<_>>().join(", ")
        ));
    }
    let scope_bad = !rec.out_of_scope_files.is_empty() && !rec.allow_out_of_scope;
    if rec.out_of_scope_files.is_empty() {
        s.push_str("| SCOPE enforcement | OK — every changed file was inside the allowed scope(s) |\n");
    } else if scope_bad {
        s.push_str(&format!(
            "| SCOPE enforcement | **VIOLATION** — out-of-scope: {} (enforced; run not accepted) |\n",
            rec.out_of_scope_files.iter().map(|p| format!("`{}`", p)).collect::<Vec<_>>().join(", ")
        ));
    } else {
        s.push_str(&format!(
            "| SCOPE enforcement | out-of-scope: {} — tolerated by `--allow-out-of-scope` (warnings recorded, not a failure) |\n",
            rec.out_of_scope_files.iter().map(|p| format!("`{}`", p)).collect::<Vec<_>>().join(", ")
        ));
    }
    s.push_str(&format!(
        "| Changed-files budget | limit {} (0 = unlimited), largest observed {} changed file(s), exceeded: {} |\n",
        rec.budget.max_changed_files,
        rec.budget.observed_changed_files,
        if rec.budget.exceeded_by.iter().any(|x| x == "changedFiles") { "**YES** (enforced; run not accepted)" } else { "no" }
    ));
    s.push_str(&format!(
        "| Total wall-clock budget | limit {} s (0 = unlimited), elapsed {} ms, exceeded: {} |\n\n",
        rec.budget.max_total_seconds,
        rec.budget.elapsed_ms,
        if rec.budget.exceeded_by.iter().any(|x| x == "totalTime") { "**YES** (enforced; run not accepted)" } else { "no" }
    ));
    if !rec.attempts.is_empty() {
        s.push_str("### Attempt scopes\n\n");
        for a in &rec.attempts {
            s.push_str(&format!(
                "- Attempt {}: allowed scope = {}; out-of-scope = {}; policy violations = {}{}\n",
                a.attempt,
                if a.scope.is_empty() { "_(none)_".to_string() } else { a.scope.iter().map(|p| format!("`{}`", p)).collect::<Vec<_>>().join(", ") },
                if a.out_of_scope_files.is_empty() { "none".to_string() } else { a.out_of_scope_files.iter().map(|p| format!("`{}`", p)).collect::<Vec<_>>().join(", ") },
                if a.policy_violations.is_empty() { "none".to_string() } else { a.policy_violations.iter().map(|p| format!("`{}`", p)).collect::<Vec<_>>().join(", ") },
                match &a.timeout_cause {
                    Some(c) => format!("; timed out because of `{}`", c),
                    None => String::new(),
                }
            ));
        }
        s.push('\n');
    }

    s.push_str("## Attempts\n\n");
    if rec.attempts.is_empty() {
        s.push_str("No agent attempt was run.\n\n");
    } else {
        s.push_str("| # | Agent exit | Timed out | Duration | Verdict | Blocking | Advisory | Prompt | Log |\n");
        s.push_str("|---:|---:|---|---:|---|---:|---:|---|---|\n");
        for a in &rec.attempts {
            let exit = a.agent_exit_code.map(|c| c.to_string()).unwrap_or_else(|| "n/a".into());
            let verdict = a.verdict.clone().unwrap_or_else(|| "n/a".into());
            let blocking = a.blocking_count.map(|c| c.to_string()).unwrap_or_else(|| "n/a".into());
            let advisory = a.advisory_count.map(|c| c.to_string()).unwrap_or_else(|| "n/a".into());
            s.push_str(&format!(
                "| {} | {} | {} | {} ms | {} | {} | {} | `{}` | `{}` |\n",
                a.attempt, exit, a.timed_out, a.duration_ms, verdict, blocking, advisory, a.prompt_file, a.log_file
            ));
        }
        s.push('\n');
        if let Some(last) = rec.attempts.last() {
            if let Some(err) = &last.agent_error {
                s.push_str(&format!("Last agent process error: {}\n\n", err));
            }
            if !last.output_tail.trim().is_empty() {
                s.push_str("### Agent output tail (last attempt, stdout + stderr)\n\n");
                s.push_str("````text\n");
                s.push_str(last.output_tail.trim_end());
                s.push_str("\n````\n\n");
            }
        }
    }

    s.push_str("## Changed files\n\n");
    if rec.mode == "isolated" {
        s.push_str("Compared with the unchanged source project (relative paths):\n\n");
    } else {
        s.push_str("Compared with the pre-run snapshot (relative paths):\n\n");
    }
    if rec.file_changes.is_empty() {
        s.push_str("No file changes.\n\n");
    } else {
        for fc in &rec.file_changes {
            s.push_str(&format!("- `{}` `{}`\n", status_char(&fc.status), fc.path));
        }
        s.push('\n');
    }
    if !rec.reverted_files.is_empty() {
        s.push_str("### Files reverted by the in-place rollback\n\n");
        for p in &rec.reverted_files {
            s.push_str(&format!("- `{}`\n", p));
        }
        s.push('\n');
    }

    s.push_str("## Next commands\n\n");
    let root = &rec.project_root;
    let workspace = rec.workspace_dir.clone().unwrap_or_else(|| root.clone());
    match (rec.mode.as_str(), rec.status.as_str()) {
        ("isolated", "passed") => {
            s.push_str(&format!("- Verify the fixed workspace: `atlas gate \"{}\"`\n", workspace));
            s.push_str("- The source project is unchanged. Review the diff under `changedFiles`, apply it to the source project yourself, then run `atlas gate` on the source project.\n");
        }
        ("isolated", "already_green") => {
            s.push_str(&format!("- Confirm the gate: `atlas gate \"{}\"`\n", root));
        }
        ("isolated", "violation") => {
            s.push_str("- **Reject this run**: the trust guard detected policy/baseline tampering and/or out-of-scope changes. Do not merge or apply the workspace result.\n");
            s.push_str(&format!("- Inspect `{}/run.json` fields `policyViolations`, `outOfScopeFiles` and `attempts[].scope`, then `{}/attempt-NN.log`.\n", rec.run_dir, rec.run_dir));
            s.push_str("- The source project was not modified by workspace edits. Fix the agent command or task prompt, then start a new run with a new run id.\n");
        }
        ("isolated", "budget_exceeded") => {
            s.push_str("- **Reject this run**: a budget limit was exceeded (`budget.exceededBy`). Do not merge or apply the workspace result.\n");
            s.push_str(&format!("- Inspect `{}/run.json` (`budget`, `stopReason`) and `{}/attempt-NN.log`.\n", rec.run_dir, rec.run_dir));
            s.push_str("- Split the task or raise `--max-total-seconds` / `--max-changed-files`, then start a new run with a new run id.\n");
        }
        ("isolated", _) => {
            s.push_str(&format!("- Inspect the attempted fix in the workspace: `atlas gate \"{}\"`\n", workspace));
            s.push_str(&format!("- Inspect the run: `{}/summary.md`, `attempt-NN.prompt.md`, `attempt-NN.log`\n", rec.run_dir));
            s.push_str("- The source project was not modified. Retry with a fresh run id after adjusting the agent command or prompt.\n");
        }
        (_, "passed") | (_, "already_green") => {
            s.push_str(&format!("- Confirm the gate in place: `atlas gate \"{}\"`\n", root));
            s.push_str("- Review the changed files (`git diff` if this is a git repo), run the project's tests, then commit/merge yourself if the change is acceptable.\n");
        }
        (_, "violation") => {
            s.push_str("- The trust guard failed and the in-place snapshot was restored (see `restored`). Treat this attempt as rejected; confirm the gate on the restored state.\n");
            s.push_str(&format!("- Confirm: `atlas gate \"{}\"`\n", root));
            s.push_str(&format!("- Inspect `{}/run.json` (`policyViolations`, `outOfScopeFiles`, `revertedFiles`) and `{}/attempt-NN.log`.\n", rec.run_dir, rec.run_dir));
        }
        (_, "budget_exceeded") => {
            s.push_str("- A budget limit was exceeded and the in-place snapshot was restored (see `restored`). Treat this attempt as rejected; confirm the gate on the restored state.\n");
            s.push_str(&format!("- Confirm: `atlas gate \"{}\"`\n", root));
            s.push_str(&format!("- Inspect `{}/run.json` (`budget`, `stopReason`) and `{}/attempt-NN.log`; split the task or raise the budget, then start a new run.\n", rec.run_dir, rec.run_dir));
        }
        _ => {
            s.push_str(&format!("- Confirm the restored state: `atlas gate \"{}\"`\n", root));
            s.push_str(&format!("- Inspect the failed attempts: `{}/attempt-NN.prompt.md` and `{}/attempt-NN.log`\n", rec.run_dir, rec.run_dir));
            s.push_str("- Fix the cause of the failure (agent command, task prompt, timeout, guard, or gate policy), then start a new run with a new run id.\n");
        }
    }
    s.push_str("- This runner never commits, pushes, or opens a pull request: a human must review the diff and the gate result.\n\n");

    s.push_str("## Limitations of this run\n\n");
    s.push_str("- No LLM is built in: the agent command above is user-supplied; its behaviour, model usage and cost are outside this runner.\n");
    s.push_str("- `--timeout-secs` bounds each agent invocation only. `--max-total-seconds` is checked around attempts and caps an agent wait by the remaining budget, but an in-flight AutoAtlas re-assessment / `--run-commands` project command is not pre-empted mid-call; exceeding the budget at the next checkpoint still fails the run.\n");
    s.push_str("- Neither mode is a sandbox: the agent runs with your user permissions and can touch files anywhere the shell can reach. The trust guard is post-hoc detection over the snapshot domain (analyzer-visible files plus `.autoatlas/quality.yaml`, `baseline.json` and `structure-policy.yaml`), not an OS sandbox.\n");
    s.push_str("- The trust guard does not see changes in skipped heavy directories (`node_modules`, `target`, `dist`, `build`, …), symlinks, files outside the repository, or deleted-then-restored content within one attempt. `--allow-out-of-scope` tolerates SCOPE escapes only; policy/baseline tampering and both budgets remain enforced.\n");
    s.push_str("- Policy tampering is assessed with the trusted pre-run config/baseline held in memory; the tampered workspace files are left on disk as evidence (isolated) or restored from backup (in-place).\n");
    s.push_str("- In-place rollback restores the snapshot domain (source files plus `.autoatlas/quality.yaml`, `.autoatlas/baseline.json` and `.autoatlas/structure-policy.yaml`). Skipped heavy directories are not snapshotted; a crash or power loss cannot run the rollback.\n");
    s.push_str("- No git worktree, branch, commit or pull-request automation, and no token/cost budget accounting.\n");
    s
}
