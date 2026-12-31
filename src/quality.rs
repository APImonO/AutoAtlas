//! External quality depth for AutoAtlas.
//!
//! Two opt-in capabilities live here so the static core in `assess.rs` keeps
//! its deterministic, no-side-effect default behaviour:
//!
//! 1. **Command gates** - commands configured under `commands:` in
//!    `.autoatlas/quality.yaml`, executed only when `--run-commands` is passed.
//!    Each command is a shell string run from the repository root
//!    (`cmd /D /S /C` on Windows, `sh -c` in its own process group on Unix).
//!    stdout and stderr are redirected to temporary files (so a chatty command
//!    cannot deadlock on full pipes), only the last [`OUTPUT_TAIL_MAX_CHARS`]
//!    characters of the combined output are kept, and a command that runs past
//!    `timeoutSecs` is killed (whole process tree on Windows) and reported as
//!    `timeout`.
//!
//! 2. **SARIF 2.1.0 import** - `--sarif <file>` (repeatable) reads external
//!    `runs[].results[]` and turns them into findings
//!    (`sarif.<tool>.<ruleId>`). Level mapping:
//!      - `error`   -> severity `high`, blocking candidate -> can yield BLOCKED
//!      - `warning` -> severity `medium`, advisory
//!      - `note` / `none` / anything else -> severity `low`, advisory
//!    A result whose `kind` is `pass` or `notApplicable` is not a finding and
//!    is skipped. A run whose `invocations[].executionSuccessful` is `false`
//!    adds a blocking `sarif.<tool>.invocation` finding, so an analyzer that
//!    crashed cannot pass silently.
//!
//! Command failures are never eligible for baseline suppression: they describe
//! what happened in *this* run. SARIF findings get a stable fingerprint
//! (`sarif:<tool>:<rule>:<file>:<line>:<hash(message)>`) and are treated as
//! `existing` (non-blocking) only when that exact fingerprint is in the frozen
//! baseline, e.g. after `atlas baseline set . --sarif report.sarif`.

use anyhow::{anyhow, bail, Context, Result};
use serde_json::Value;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::config::CommandGate;
use crate::model::ExecutedCheck;
use crate::util::short_hash;

/// Maximum number of characters kept in `executedChecks[].outputTail`.
/// When output is longer, the oldest output is dropped and `outputTruncated` is true.
pub const OUTPUT_TAIL_MAX_CHARS: usize = 4000;

/// How many bytes (per stream) we are willing to read back from a capture file.
/// Generous enough for multi-byte characters; the char-level tail is applied afterwards.
const READ_CHUNK_BYTES: usize = OUTPUT_TAIL_MAX_CHARS * 4 + 64;

const POLL_INTERVAL: Duration = Duration::from_millis(10);

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

// ---------------------------------------------------------------------------
// Command gates
// ---------------------------------------------------------------------------

/// Validate the configured command list before running anything.
/// Errors here are configuration errors (reported as tool errors, exit code 2),
/// not failed checks.
pub fn validate_command_gates(gates: &[CommandGate]) -> Result<()> {
    let mut seen: Vec<&str> = Vec::new();
    for (i, gate) in gates.iter().enumerate() {
        if gate.id.trim().is_empty() {
            bail!("commands[{}].id must not be empty", i);
        }
        if gate.id != gate.id.trim() {
            bail!("commands[{}].id `{}` must not have leading/trailing whitespace", i, gate.id);
        }
        if seen.contains(&gate.id.as_str()) {
            bail!("duplicate command id `{}` under `commands`", gate.id);
        }
        seen.push(&gate.id);
        if gate.command.trim().is_empty() {
            bail!("commands[{}] (`{}`): command must not be empty", i, gate.id);
        }
        if !(gate.timeout_secs.is_finite() && gate.timeout_secs > 0.0) {
            bail!("commands[{}] (`{}`): timeoutSecs must be a positive number of seconds", i, gate.id);
        }
    }
    Ok(())
}

/// Run every configured command gate sequentially from `root` and return one
/// [`ExecutedCheck`] per command, in configuration order.
pub fn run_command_gates(root: &Path, gates: &[CommandGate]) -> Result<Vec<ExecutedCheck>> {
    validate_command_gates(gates)?;
    let mut out = Vec::with_capacity(gates.len());
    for gate in gates {
        out.push(run_command_gate(root, gate)?);
    }
    Ok(out)
}

/// Run one command gate from `root`. A non-zero exit or timeout is a normal
/// observed result (`status: fail` / `timeout`), not an `Err`; `Err` is
/// reserved for invalid gate configuration.
pub fn run_command_gate(root: &Path, gate: &CommandGate) -> Result<ExecutedCheck> {
    if gate.id.trim().is_empty() {
        bail!("command gate id must not be empty");
    }
    if gate.command.trim().is_empty() {
        bail!("command gate `{}` has an empty command", gate.id);
    }
    if !(gate.timeout_secs.is_finite() && gate.timeout_secs > 0.0) {
        bail!("command gate `{}`: timeoutSecs must be positive", gate.id);
    }

    let timeout = Duration::from_secs_f64(gate.timeout_secs);
    let dimension = if gate.dimension.trim().is_empty() {
        "correctness".to_string()
    } else {
        gate.dimension.trim().to_string()
    };

    // Capture streams via temp files instead of pipes: no reader threads to
    // deadlock on, and a killed process cannot leave a reader blocked forever.
    let tmp_dir = std::env::temp_dir();
    let token = format!(
        "autoatlas-{}-{}-{}",
        std::process::id(),
        crate::util::nanos(),
        TMP_SEQ.fetch_add(1, Ordering::Relaxed)
    );
    let stdout_path = tmp_dir.join(format!("{}.out.log", token));
    let stderr_path = tmp_dir.join(format!("{}.err.log", token));
    let stdout_file = File::create(&stdout_path).with_context(|| format!("create {}", stdout_path.display()))?;
    let stderr_file = File::create(&stderr_path).with_context(|| format!("create {}", stderr_path.display()))?;

    let mut cmd = shell_command(&gate.command);
    cmd.current_dir(root)
        .stdin(Stdio::null())
        .stdout(Stdio::from(stdout_file))
        .stderr(Stdio::from(stderr_file));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: do not flash a console window when the CLI runs from a GUI host.
        cmd.creation_flags(0x0800_0000);
    }

    let started = Instant::now();
    let mut child = match cmd.spawn() {
        Ok(child) => child,
        Err(err) => {
            let _ = fs::remove_file(&stdout_path);
            let _ = fs::remove_file(&stderr_path);
            let duration_ms = started.elapsed().as_millis().min(u64::MAX as u128) as u64;
            return Ok(ExecutedCheck {
                id: gate.id.clone(),
                command: gate.command.clone(),
                status: "fail".to_string(),
                exit_code: None,
                duration_ms,
                output_tail: format!("[spawn error] failed to start shell for command `{}`: {}", gate.id, err),
                output_truncated: false,
                required: gate.required,
                dimension,
            });
        }
    };

    let mut timed_out = false;
    let mut wait_error: Option<String> = None;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {
                let elapsed = started.elapsed();
                if elapsed >= timeout {
                    timed_out = true;
                    kill_process_tree(&mut child);
                    // Reap the direct child. Bounded: if the OS never reaps it we
                    // still report the timeout instead of hanging the assessment.
                    let _ = child.wait();
                    break None;
                }
                let remaining = timeout.saturating_sub(elapsed);
                std::thread::sleep(POLL_INTERVAL.min(remaining));
            }
            Err(err) => {
                wait_error = Some(format!("[wait error] {}", err));
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };
    let duration_ms = started.elapsed().as_millis().min(u64::MAX as u128) as u64;

    let (out_tail, out_cut) = read_tail(&stdout_path);
    let (err_tail, err_cut) = read_tail(&stderr_path);
    let _ = fs::remove_file(&stdout_path);
    let _ = fs::remove_file(&stderr_path);

    let (mut output_tail, truncated) = combine_output(&out_tail, &err_tail, out_cut, err_cut);
    if let Some(err) = &wait_error {
        if !output_tail.is_empty() {
            output_tail.push('\n');
        }
        output_tail.push_str(err);
    }

    let (status_str, exit_code) = if timed_out {
        ("timeout".to_string(), None)
    } else {
        match status {
            Some(s) if s.success() => ("pass".to_string(), s.code()),
            Some(s) => ("fail".to_string(), s.code()),
            None => ("fail".to_string(), None),
        }
    };

    Ok(ExecutedCheck {
        id: gate.id.clone(),
        command: gate.command.clone(),
        status: status_str,
        exit_code,
        duration_ms,
        output_tail,
        output_truncated: truncated,
        required: gate.required,
        dimension,
    })
}

/// Build the platform shell invocation for one configured command string.
///
/// Windows: `cmd.exe /D /S /C "<command>"` (raw args so the inner quoting of the
/// user's command line survives untouched). `/D` disables AutoRun registry
/// commands and `/S` makes cmd strip only the outer quote pair.
///
/// Unix-like: `sh -c <command>` in its own process group (pgid == pid) so a
/// timeout can signal the whole group.
fn shell_command(command_line: &str) -> Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut cmd = Command::new("cmd.exe");
        cmd.raw_arg("/D /S /C \"");
        cmd.raw_arg(command_line);
        cmd.raw_arg("\"");
        cmd
    }
    #[cfg(not(windows))]
    {
        use std::os::unix::process::CommandExt;
        let mut cmd = Command::new("sh");
        cmd.arg("-c").arg(command_line);
        cmd.process_group(0);
        cmd
    }
}

/// Kill the direct child and everything it spawned.
fn kill_process_tree(child: &mut std::process::Child) {
    let pid = child.id();
    #[cfg(windows)]
    {
        // `taskkill /T` walks the descendant tree of cmd.exe (node, npm, cargo, ...).
        let _ = Command::new("taskkill")
            .args(["/F", "/T", "/PID", &pid.to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    #[cfg(not(windows))]
    {
        // The shell is the leader of its own process group; signal the group first.
        let _ = Command::new("kill")
            .args(["-KILL", &format!("-{}", pid)])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    let _ = child.kill();
}

/// Read a bounded tail of a capture file. Returns `(tail, truncated_at_source)`.
fn read_tail(path: &Path) -> (String, bool) {
    let mut file = match File::open(path) {
        Ok(f) => f,
        Err(_) => return (String::new(), false),
    };
    let len = file.metadata().map(|m| m.len()).unwrap_or(0);
    let start = len.saturating_sub(READ_CHUNK_BYTES as u64);
    if start > 0 && file.seek(SeekFrom::Start(start)).is_err() {
        return (String::new(), false);
    }
    let mut buf = Vec::new();
    if file.read_to_end(&mut buf).is_err() {
        return (String::new(), start > 0);
    }
    // If we started mid-codepoint the lossy replacement only touches the oldest bytes,
    // which are about to be cut by the char-level tail anyway.
    let text = String::from_utf8_lossy(&buf).into_owned();
    let (tail, cut) = tail_chars(&text, OUTPUT_TAIL_MAX_CHARS);
    (tail, cut || start > 0)
}

/// Last `max_chars` characters of `text` (char-boundary safe). Returns `(tail, was_cut)`.
fn tail_chars(text: &str, max_chars: usize) -> (String, bool) {
    let count = text.chars().count();
    if count <= max_chars {
        return (text.to_string(), false);
    }
    let skip = count - max_chars;
    let tail: String = text.chars().skip(skip).collect();
    (tail, true)
}

/// Combine stdout and stderr (stdout first, trimmed at the end) and keep only
/// the last bound characters. When anything was dropped, a `[truncated] `
/// marker is prepended and the whole result still fits in `OUTPUT_TAIL_MAX_CHARS`.
fn combine_output(stdout: &str, stderr: &str, stdout_cut: bool, stderr_cut: bool) -> (String, bool) {
    let mut combined = String::new();
    if !stdout.is_empty() {
        combined.push_str(stdout.trim_end());
    }
    if !stderr.is_empty() {
        if !combined.is_empty() {
            combined.push('\n');
        }
        combined.push_str(stderr.trim_end());
    }
    let (tail, tail_cut) = tail_chars(&combined, OUTPUT_TAIL_MAX_CHARS);
    let truncated = tail_cut || stdout_cut || stderr_cut;
    if !truncated {
        return (tail, false);
    }
    let marker = "[truncated] ";
    let budget = OUTPUT_TAIL_MAX_CHARS.saturating_sub(marker.chars().count());
    let (inner, _) = tail_chars(&tail, budget);
    (format!("{}{}", marker, inner), true)
}

// ---------------------------------------------------------------------------
// SARIF 2.1.0 import
// ---------------------------------------------------------------------------

/// One external SARIF result, already normalized for conversion to a [`crate::model::Finding`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SarifFinding {
    /// SARIF file this result came from (evidence only).
    pub source: String,
    /// Tool driver name (sanitized for use inside a rule id).
    pub tool: String,
    /// Rule id as reported by the producing tool (sanitized).
    pub rule_id: String,
    /// Normalized level: `error` | `warning` | `note` | `none`.
    pub level: String,
    pub message: String,
    pub file: Option<String>,
    pub line: Option<usize>,
    /// Stable fingerprint used for baseline matching and deduplication.
    pub fingerprint: String,
    /// Whether this result is a blocking candidate (`level == error`), before baseline matching.
    pub blocking: bool,
    /// `high` (error), `medium` (warning) or `low` (note / none).
    pub severity: &'static str,
}

impl SarifFinding {
    /// Rule id used on the AutoAtlas finding: `sarif.<tool>.<ruleId>`.
    pub fn finding_rule_id(&self) -> String {
        format!("sarif.{}.{}", self.tool, self.rule_id)
    }
}

/// Import `runs[].results[]` from one SARIF 2.1.0 file.
pub fn import_sarif_file(path: &Path) -> Result<Vec<SarifFinding>> {
    let text = fs::read_to_string(path).with_context(|| format!("read SARIF file {}", path.display()))?;
    let doc: Value = serde_json::from_str(&text).with_context(|| format!("parse SARIF JSON {}", path.display()))?;
    import_sarif_value(&doc, &path.to_string_lossy())
}

/// Import `runs[].results[]` from one SARIF 2.1.0 file plus the supplied
/// `sources` label for evidence, keeping first-seen order and dropping exact
/// duplicates by fingerprint.
pub fn import_sarif_files(paths: &[PathBuf]) -> Result<Vec<SarifFinding>> {
    let mut out: Vec<SarifFinding> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for path in paths {
        let findings = import_sarif_file(path).with_context(|| format!("import --sarif {}", path.display()))?;
        for f in findings {
            if seen.contains(&f.fingerprint) {
                continue;
            }
            seen.push(f.fingerprint.clone());
            out.push(f);
        }
    }
    Ok(out)
}

/// Import an already-parsed SARIF document. `source` is only used in evidence.
pub fn import_sarif_value(doc: &Value, source: &str) -> Result<Vec<SarifFinding>> {
    let version = doc.get("version").and_then(Value::as_str).unwrap_or("");
    if !version.starts_with("2.1") {
        let shown = if version.is_empty() { "(missing)" } else { version };
        bail!(
            "{}: unsupported SARIF version {}; only SARIF 2.1.0 is supported",
            source,
            shown
        );
    }
    let runs = doc
        .get("runs")
        .and_then(Value::as_array)
        .ok_or_else(|| anyhow!("{}: SARIF document has no `runs` array", source))?;

    let mut out: Vec<SarifFinding> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let push = |finding: SarifFinding, out: &mut Vec<SarifFinding>, seen: &mut Vec<String>| {
        if !seen.contains(&finding.fingerprint) {
            seen.push(finding.fingerprint.clone());
            out.push(finding);
        }
    };

    for run in runs {
        let tool_raw = run
            .pointer("/tool/driver/name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("external");
        let tool = sanitize_token(tool_raw, "external");
        let rules: Vec<Value> = run
            .pointer("/tool/driver/rules")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        // A run that says it did not execute successfully must not look green, even with zero results.
        if let Some(invocations) = run.get("invocations").and_then(Value::as_array) {
            for inv in invocations {
                if inv.get("executionSuccessful").and_then(Value::as_bool) == Some(false) {
                    let mut message = format!("SARIF run for tool `{}` reports executionSuccessful=false", tool_raw);
                    let notes: Vec<String> = inv
                        .get("toolExecutionNotifications")
                        .and_then(Value::as_array)
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|n| n.pointer("/message/text").and_then(Value::as_str))
                                .filter(|s| !s.trim().is_empty())
                                .take(3)
                                .map(str::to_string)
                                .collect()
                        })
                        .unwrap_or_default();
                    if !notes.is_empty() {
                        message.push_str(&format!(": {}", notes.join(" | ")));
                    }
                    let fingerprint = format!("sarif:{}:invocation:{}", tool, short_hash(&message));
                    push(
                        SarifFinding {
                            source: source.to_string(),
                            tool: tool.clone(),
                            rule_id: "invocation".to_string(),
                            level: "error".to_string(),
                            message,
                            file: None,
                            line: None,
                            fingerprint,
                            blocking: true,
                            severity: "high",
                        },
                        &mut out,
                        &mut seen,
                    );
                }
            }
        }

        let results = match run.get("results").and_then(Value::as_array) {
            Some(r) => r,
            None => continue,
        };
        for res in results {
            let kind = res.get("kind").and_then(Value::as_str).unwrap_or("fail");
            if kind == "pass" || kind == "notApplicable" {
                continue;
            }
            let raw_rule = resolve_rule_id(res, &rules).unwrap_or_else(|| "unknown-rule".to_string());
            let rule_id = sanitize_token(&raw_rule, "unknown-rule");
            let raw_level = res.get("level").and_then(Value::as_str).unwrap_or("warning");
            let (severity, blocking, level) = if kind == "informational" {
                ("low", false, "note")
            } else {
                match raw_level {
                    "error" => ("high", true, "error"),
                    "warning" => ("medium", false, "warning"),
                    "note" => ("low", false, "note"),
                    "none" => ("low", false, "none"),
                    // Unknown level values are treated conservatively as a warning (advisory).
                    _ => ("medium", false, "warning"),
                }
            };
            let message = resolve_message(res)
                .unwrap_or_else(|| format!("{} reported a finding `{}` without a message", tool_raw, raw_rule));
            let file = res
                .pointer("/locations/0/physicalLocation/artifactLocation/uri")
                .and_then(Value::as_str)
                .map(normalize_uri);
            let line = res
                .pointer("/locations/0/physicalLocation/region/startLine")
                .and_then(Value::as_u64)
                .filter(|n| *n > 0)
                .map(|n| n as usize);
            let fingerprint = format!(
                "sarif:{}:{}:{}:{}:{}",
                tool,
                rule_id,
                file.clone().unwrap_or_default(),
                line.unwrap_or(0),
                short_hash(&message)
            );
            push(
                SarifFinding {
                    source: source.to_string(),
                    tool: tool.clone(),
                    rule_id,
                    level: level.to_string(),
                    message,
                    file,
                    line,
                    fingerprint,
                    blocking,
                    severity,
                },
                &mut out,
                &mut seen,
            );
        }
    }
    Ok(out)
}

/// Resolve a result's rule id: `ruleId`, then `rule.id`, then `ruleIndex` into `tool.driver.rules`.
fn resolve_rule_id(res: &Value, rules: &[Value]) -> Option<String> {
    if let Some(s) = res.get("ruleId").and_then(Value::as_str) {
        let s = s.trim();
        if !s.is_empty() {
            return Some(s.to_string());
        }
    }
    if let Some(s) = res.pointer("/rule/id").and_then(Value::as_str) {
        let s = s.trim();
        if !s.is_empty() {
            return Some(s.to_string());
        }
    }
    if let Some(idx) = res.get("ruleIndex").and_then(Value::as_u64) {
        if let Some(rule) = rules.get(idx as usize) {
            if let Some(s) = rule.get("id").and_then(Value::as_str) {
                let s = s.trim();
                if !s.is_empty() {
                    return Some(s.to_string());
                }
            }
        }
    }
    None
}

/// Message text for a result: `message.text`, then `message.markdown`, then a location message.
fn resolve_message(res: &Value) -> Option<String> {
    if let Some(s) = res.pointer("/message/text").and_then(Value::as_str) {
        if !s.trim().is_empty() {
            return Some(s.trim().to_string());
        }
    }
    if let Some(s) = res.pointer("/message/markdown").and_then(Value::as_str) {
        if !s.trim().is_empty() {
            return Some(s.trim().to_string());
        }
    }
    if let Some(s) = res.pointer("/locations/0/message/text").and_then(Value::as_str) {
        if !s.trim().is_empty() {
            return Some(s.trim().to_string());
        }
    }
    None
}

/// Make a SARIF tool name / rule id safe to embed in `sarif.<tool>.<rule>`:
/// trim, replace whitespace and control characters with `-`, keep the rest.
fn sanitize_token(raw: &str, fallback: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .map(|c| if c.is_whitespace() || c.is_control() { '-' } else { c })
        .collect();
    if cleaned.is_empty() {
        fallback.to_string()
    } else {
        cleaned
    }
}

/// Normalize a SARIF artifact URI for display: POSIX separators, no leading `./`.
fn normalize_uri(uri: &str) -> String {
    let mut s = uri.trim().replace('\\', "/");
    while let Some(rest) = s.strip_prefix("./") {
        s = rest.to_string();
    }
    s
}
