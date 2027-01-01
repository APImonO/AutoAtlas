//! Local Atlas Studio web server (std-only HTTP/1.1 on 127.0.0.1).
//! Serves studio/index.html + assets and two JSON endpoints:
//!   GET  /api/state    -> projectMap + assessment + config
//!   POST /api/compile  -> { ops: StudioOp[] } -> { plan, prompts }

use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::analyze::{analyze_repo, write_artifacts};
use crate::assess::{assess_repo_with_options, load_baseline, write_assessment_artifacts, AssessOptions};
use crate::config::load_config;
use crate::evidence::build_evidence;
use crate::policy::apply_studio_ops;
use crate::prompt::{generate_prompt, write_prompt_artifacts, PromptOptions};
use crate::rewrite::{run_rewrite, RewriteOptions};
use crate::structure::{compile_structure_at, StudioOp};
use crate::util::{atomic_write, nanos, now_iso, sha256_hex};

#[derive(Deserialize)]
struct CompileRequest {
    ops: Vec<StudioOp>,
}

/// Body of `POST /api/rewrite`. All fields are optional; defaults mirror the CLI.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RewriteRequest {
    task_id: Option<String>,
    agent_cmd: Option<String>,
    in_place: bool,
    max_attempts: Option<usize>,
    timeout_secs: Option<f64>,
    max_total_seconds: Option<f64>,
    max_changed_files: Option<usize>,
    run_commands: bool,
    no_baseline: bool,
    allow_out_of_scope: bool,
    run_id: Option<String>,
    /// Optional SARIF 2.1.0 reports for the preflight and every verification. Relative
    /// paths resolve against the repo root; omitted/[] keeps the historical static-only run.
    sarif_files: Vec<String>,
}

/// Only one Studio-triggered rewrite may run at a time (it may edit the repo with --in-place).
static REWRITE_RUNNING: AtomicBool = AtomicBool::new(false);

struct RewriteBusyGuard;
impl Drop for RewriteBusyGuard {
    fn drop(&mut self) {
        REWRITE_RUNNING.store(false, Ordering::SeqCst);
    }
}

fn valid_run_token(kind: &str, s: &str) -> std::result::Result<(), String> {
    let ok = !s.is_empty()
        && s.len() <= 96
        && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        && s.chars().next().map(|c| c.is_ascii_alphanumeric()).unwrap_or(false)
        && s.chars().last().map(|c| c.is_ascii_alphanumeric()).unwrap_or(false);
    if ok {
        Ok(())
    } else {
        Err(format!("invalid {} (1..=96 chars, [A-Za-z0-9._-], must start/end alphanumeric)", kind))
    }
}

fn new_studio_run_id() -> String {
    format!("studio-{}-{:06}", chrono::Local::now().format("%Y%m%d-%H%M%S"), nanos() % 1_000_000)
}

/// Run Auto Rewrite synchronously for the Studio "执行改写" dialog.
///
/// `run_rewrite` prints its human summary to the server console and writes
/// `.autoatlas/runs/<id>/{run.json,summary.md,attempt-*}`. This returns after the run
/// completes: HTTP 200 with `{completed, exitCode, runId, run, summary}` for a completed
/// run (exitCode 0 or 1), 400 for invalid options, 409 if another rewrite is running,
/// 500 for an operational error. A run with exitCode 1 is a *completed* run whose
/// `run.status` is e.g. exhausted / violation / budget_exceeded.
fn rewrite_api_value(root: &Path, req: RewriteRequest) -> (u16, Value) {
    let task_id = req.task_id.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    if let Some(id) = &task_id {
        if let Err(e) = valid_run_token("task id", id) {
            return (400, json!({"error": e}));
        }
        let prompt = root.join(".autoatlas").join("prompts").join(format!("{}.md", id));
        if !prompt.is_file() {
            return (
                400,
                json!({"error": format!("prompt not found: .autoatlas/prompts/{}.md — click 编译计划 for this task first", id)}),
            );
        }
    }
    let agent_cmd = req
        .agent_cmd
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| std::env::var("ATLAS_AGENT_CMD").ok().filter(|s| !s.trim().is_empty()))
        .or_else(|| std::env::var("AUTOATLAS_AGENT_CMD").ok().filter(|s| !s.trim().is_empty()));
    let Some(agent_cmd) = agent_cmd else {
        return (
            400,
            json!({"error": "no agent command: fill 输入 agent 命令 or set ATLAS_AGENT_CMD before starting the studio server"}),
        );
    };
    if agent_cmd.len() > 4000 {
        return (400, json!({"error": "agent command is too long (max 4000 chars)"}));
    }
    let max_attempts = req.max_attempts.unwrap_or(3);
    if !(1..=20).contains(&max_attempts) {
        return (400, json!({"error": "maxAttempts must be between 1 and 20"}));
    }
    let timeout_secs = req.timeout_secs.unwrap_or(600.0);
    if !(timeout_secs.is_finite() && timeout_secs > 0.0) {
        return (400, json!({"error": "timeoutSecs must be a finite number > 0"}));
    }
    let max_total_seconds = req.max_total_seconds.unwrap_or(1800.0);
    if !(max_total_seconds.is_finite() && max_total_seconds >= 0.0) {
        return (400, json!({"error": "maxTotalSeconds must be a finite number >= 0 (0 = unlimited)"}));
    }
    let max_changed_files = req.max_changed_files.unwrap_or(50);
    let run_id = match req.run_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(id) => match valid_run_token("run id", id) {
            Ok(()) => id.to_string(),
            Err(e) => return (400, json!({"error": e})),
        },
        None => new_studio_run_id(),
    };
    let run_dir = root.join(".autoatlas").join("runs").join(&run_id);
    if run_dir.exists() {
        return (400, json!({"error": format!("run id already exists: .autoatlas/runs/{}", run_id)}));
    }
    if REWRITE_RUNNING.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err() {
        return (409, json!({"error": "a rewrite is already running in this Studio server; wait for it to finish"}));
    }
    let _busy = RewriteBusyGuard;
    // Studio request paths are repo-relative (absolute paths are kept). The CLI resolves its
    // --sarif arguments against the invocation cwd before calling run_rewrite.
    let sarif_files: Vec<PathBuf> = req
        .sarif_files
        .iter()
        .filter_map(|raw| {
            let raw = raw.trim();
            if raw.is_empty() {
                None
            } else {
                Some(if Path::new(raw).is_absolute() { PathBuf::from(raw) } else { root.join(raw) })
            }
        })
        .collect();
    let options = RewriteOptions {
        agent_cmd: Some(agent_cmd),
        task: task_id,
        max_attempts,
        timeout_secs,
        in_place: req.in_place,
        no_baseline: req.no_baseline,
        run_commands: req.run_commands,
        sarif_files,
        allow_out_of_scope: req.allow_out_of_scope,
        max_total_seconds,
        max_changed_files,
        id: Some(run_id.clone()),
        json: false,
    };
    match run_rewrite(root, &options) {
        Ok(code) => {
            let run_json_path = run_dir.join("run.json");
            let run_value = match fs::read_to_string(&run_json_path).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()) {
                Some(v) => v,
                None => {
                    let msg = format!("rewrite finished with exit {} but run.json could not be read at {}", code, run_json_path.display());
                    eprintln!("studio rewrite: {}", msg);
                    return (500, json!({"error": msg, "exitCode": code, "runId": run_id}));
                }
            };
            let summary = fs::read_to_string(run_dir.join("summary.md")).unwrap_or_default();
            (200, json!({"completed": true, "exitCode": code, "runId": run_id, "run": run_value, "summary": summary}))
        }
        Err(e) => {
            eprintln!("studio rewrite error: {:#}", e);
            (500, json!({"error": format!("{:#}", e), "runId": run_id}))
        }
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct FileWriteRequest {
    path: String,
    content: String,
    /// Hash returned by the last `GET /api/file` (or last successful save). When present and
    /// the file on disk has changed since then, the save is rejected with HTTP 409 + the
    /// current disk content so the editor can ask the user to reload or overwrite.
    base_hash: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReviewRequest {
    node_id: String,
    state: String,
    #[serde(default)]
    note: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct AutoDraftRequest {
    id: Option<String>,
    write: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AutoApplyRequest {
    id: String,
    hash: String,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct AutoRewriteRequest {
    approve: String,
    agent_cmd: Option<String>,
    max_attempts: Option<usize>,
    max_total_seconds: Option<f64>,
    max_changed_files: Option<usize>,
    run_commands: bool,
}

#[derive(Deserialize)]
struct FileRestoreRequest {
    path: String,
    backup: String,
}

const MAX_TEXT_FILE_BYTES: u64 = 2 * 1024 * 1024;
const MAX_REQUEST_BODY: usize = 4 * 1024 * 1024;
/// Keep at most this many previous versions per edited file under `.autoatlas/backups/files/`.
const MAX_BACKUPS_PER_FILE: usize = 20;
const BACKUP_DIR_REL: &str = ".autoatlas/backups/files";

/// Result of a checked Studio file save.
#[derive(Debug)]
pub enum FileSaveError {
    /// Validation / IO error → HTTP 400 with `{error}`.
    BadRequest(String),
    /// The disk file changed since `baseHash` → HTTP 409 with current disk state.
    Conflict { path: String, current_hash: String, current_content: String, bytes: u64 },
}

impl FileSaveError {
    pub fn message(&self) -> String {
        match self {
            FileSaveError::BadRequest(m) => m.clone(),
            FileSaveError::Conflict { path, .. } => format!(
                "file changed on disk since it was last loaded: {} — reload or overwrite",
                path
            ),
        }
    }
    pub fn to_json(&self) -> Value {
        match self {
            FileSaveError::BadRequest(m) => json!({"error": m}),
            FileSaveError::Conflict { path, current_hash, current_content, bytes } => json!({
                "error": format!("file changed on disk since it was last loaded: {}", path),
                "code": "conflict",
                "path": path,
                "currentHash": current_hash,
                "currentContent": current_content,
                "bytes": bytes,
            }),
        }
    }
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hi = (bytes[i + 1] as char).to_digit(16);
            let lo = (bytes[i + 2] as char).to_digit(16);
            if let (Some(h), Some(l)) = (hi, lo) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn query_param(query: &str, key: &str) -> Option<String> {
    for pair in query.split('&') {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        if k == key {
            return Some(v.to_string());
        }
    }
    None
}

fn clean_repo_relative(rel: &str) -> std::result::Result<String, String> {
    if rel.is_empty() {
        return Err("missing file path".into());
    }
    let unified = rel.replace('\\', "/");
    if unified.starts_with('/') || unified.contains(':') {
        return Err("absolute paths are not allowed".into());
    }
    let mut parts: Vec<&str> = Vec::new();
    for part in unified.split('/') {
        match part {
            "" | "." => continue,
            ".." => return Err("path traversal is not allowed".into()),
            ".git" | "node_modules" => return Err(format!("editing \"{}\" is not allowed", part)),
            p => parts.push(p),
        }
    }
    if parts.is_empty() {
        return Err("invalid file path".into());
    }
    Ok(parts.join("/"))
}

fn resolve_existing_repo_file(root: &Path, rel: &str) -> std::result::Result<(PathBuf, String), String> {
    let clean = clean_repo_relative(rel)?;
    let candidate = root.join(&clean);
    let canonical = candidate
        .canonicalize()
        .map_err(|_| format!("file not found: {}", clean))?;
    let root_canonical = root
        .canonicalize()
        .map_err(|e| format!("project root unavailable: {}", e))?;
    if !canonical.starts_with(&root_canonical) {
        return Err("path escapes project root".into());
    }
    if !canonical.is_file() {
        return Err("not a regular file".into());
    }
    Ok((canonical, clean))
}

/// Read a UTF-8 text file inside the project root (Studio editor).
///
/// The returned `hash` is the SHA-256 of the file bytes; the editor must send it back as
/// `baseHash` on save so an external modification cannot be silently overwritten.
pub fn read_file_value(root: &Path, rel: &str) -> std::result::Result<Value, String> {
    let (canonical, clean) = resolve_existing_repo_file(root, rel)?;
    let meta = fs::metadata(&canonical).map_err(|e| format!("cannot stat file: {}", e))?;
    if meta.len() > MAX_TEXT_FILE_BYTES {
        return Err(format!(
            "file is too large to edit ({} bytes; limit {} bytes)",
            meta.len(), MAX_TEXT_FILE_BYTES
        ));
    }
    let bytes = fs::read(&canonical).map_err(|e| format!("cannot read file: {}", e))?;
    let hash = sha256_hex(&bytes);
    let content = String::from_utf8(bytes).map_err(|_| "file is not valid UTF-8 text".to_string())?;
    Ok(json!({ "path": clean, "content": content, "bytes": meta.len(), "hash": hash }))
}

fn backup_dir_for(root: &Path, clean_rel: &str) -> PathBuf {
    root.join(BACKUP_DIR_REL).join(clean_rel)
}

fn relative_display(root: &Path, path: &Path) -> String {
    path.strip_prefix(root).unwrap_or(path).to_string_lossy().replace('\\', "/")
}

/// Copy the current bytes into `.autoatlas/backups/files/<relative path>/<timestamp>.bak`
/// and keep only the newest `MAX_BACKUPS_PER_FILE` versions for that file.
fn write_backup(root: &Path, clean_rel: &str, bytes: &[u8]) -> std::io::Result<String> {
    let dir = backup_dir_for(root, clean_rel);
    fs::create_dir_all(&dir)?;
    // Zero-padded timestamp + sub-second nanoseconds + collision counter. The padded,
    // fixed-width format means lexicographic name order == chronological order, which
    // history listing and retention trimming rely on.
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    let frac = (nanos() % 1_000_000_000) as u32;
    let mut n = 0u32;
    let name = loop {
        let candidate = format!("{}-{:09}-{:02}.bak", stamp, frac, n);
        if !dir.join(&candidate).exists() {
            break candidate;
        }
        n += 1;
        if n > 999 {
            return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "could not allocate a unique backup name"));
        }
    };
    let target = dir.join(&name);
    fs::write(&target, bytes)?;
    let mut entries: Vec<(String, PathBuf)> = fs::read_dir(&dir)?
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().map(|t| t.is_file()).unwrap_or(false))
        .filter_map(|e| e.file_name().into_string().ok().map(|name| (name, e.path())))
        .filter(|(name, _)| name.ends_with(".bak"))
        .collect();
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    if entries.len() > MAX_BACKUPS_PER_FILE {
        for (_, p) in entries.iter().take(entries.len() - MAX_BACKUPS_PER_FILE) {
            let _ = fs::remove_file(p);
        }
    }
    Ok(relative_display(root, &target))
}

/// Atomically save a UTF-8 text file that already exists inside the project root, with an
/// optional optimistic-concurrency `base_hash`, and back up the previous version first.
///
/// - `base_hash = Some(h)` requires the current disk SHA-256 to equal `h`; otherwise returns
///   [`FileSaveError::Conflict`] containing the current content/hash (nothing is written).
/// - On success returns `{ok, path, bytes, hash, backup, unchanged}`; the backup is the
///   relative path of the previous version under `.autoatlas/backups/files/...`.
pub fn write_file_value_checked(
    root: &Path,
    rel: &str,
    content: &str,
    base_hash: Option<&str>,
) -> std::result::Result<Value, FileSaveError> {
    let (canonical, clean) = resolve_existing_repo_file(root, rel).map_err(FileSaveError::BadRequest)?;
    if content.len() as u64 > MAX_TEXT_FILE_BYTES {
        return Err(FileSaveError::BadRequest(format!("content is too large (limit {} bytes)", MAX_TEXT_FILE_BYTES)));
    }
    let current_bytes = fs::read(&canonical).map_err(|e| FileSaveError::BadRequest(format!("cannot read file: {}", e)))?;
    let current_hash = sha256_hex(&current_bytes);
    if let Some(expected) = base_hash {
        if expected != current_hash {
            return Err(FileSaveError::Conflict {
                path: clean,
                current_hash,
                current_content: String::from_utf8_lossy(&current_bytes).to_string(),
                bytes: current_bytes.len() as u64,
            });
        }
    }
    let new_hash = sha256_hex(content.as_bytes());
    let unchanged = current_bytes == content.as_bytes();
    if unchanged {
        return Ok(json!({
            "ok": true, "path": clean, "bytes": content.len(),
            "hash": new_hash, "backup": Value::Null, "unchanged": true
        }));
    }
    let backup = write_backup(root, &clean, &current_bytes)
        .map_err(|e| FileSaveError::BadRequest(format!("cannot back up previous version: {}", e)))?;
    let parent = canonical.parent().ok_or_else(|| FileSaveError::BadRequest("invalid file path".to_string()))?;
    let tmp = parent.join(format!(".atlas-save-{}-{}.tmp", std::process::id(), nanos()));
    fs::write(&tmp, content.as_bytes()).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        FileSaveError::BadRequest(format!("cannot write file: {}", e))
    })?;
    if let Err(e) = fs::rename(&tmp, &canonical) {
        let _ = fs::remove_file(&tmp);
        return Err(FileSaveError::BadRequest(format!("cannot replace file: {}", e)));
    }
    Ok(json!({
        "ok": true, "path": clean, "bytes": content.len(),
        "hash": new_hash, "backup": backup, "unchanged": false
    }))
}

/// Backward-compatible unchecked save (no base hash, still backs up the previous version).
pub fn write_file_value(root: &Path, rel: &str, content: &str) -> std::result::Result<Value, String> {
    write_file_value_checked(root, rel, content, None).map_err(|e| e.message())
}

/// List backup files for an existing editable source file (newest first).
pub fn file_history_value(root: &Path, rel: &str) -> std::result::Result<Value, String> {
    let (_canonical, clean) = resolve_existing_repo_file(root, rel)?;
    let dir = backup_dir_for(root, &clean);
    let mut backups: Vec<(String, u64, String)> = Vec::new();
    if dir.is_dir() {
        for entry in fs::read_dir(&dir).map_err(|e| format!("cannot list backups: {}", e))? {
            let entry = entry.map_err(|e| format!("cannot list backups: {}", e))?;
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.ends_with(".bak") || !entry.path().is_file() {
                continue;
            }
            let bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
            let full = relative_display(root, &entry.path());
            backups.push((name, bytes, full));
        }
    }
    backups.sort_by(|a, b| b.0.cmp(&a.0));
    let list: Vec<Value> = backups
        .iter()
        .map(|(name, bytes, file)| json!({"name": name, "bytes": bytes, "file": file}))
        .collect();
    Ok(json!({"path": clean, "backups": list}))
}

/// Restore a previous backup (by file name from [`file_history_value`]). The current file is
/// itself backed up first, so a restore is reversible. Returns the same shape as a save plus
/// `restoredFrom`.
pub fn restore_file_backup_value(root: &Path, rel: &str, backup_name: &str) -> std::result::Result<Value, String> {
    let (_canonical, clean) = resolve_existing_repo_file(root, rel)?;
    let name = backup_name.trim();
    if name.is_empty() || name.contains('/') || name.contains('\\') || name.contains("..") || !name.ends_with(".bak") {
        return Err("invalid backup name".into());
    }
    let path = backup_dir_for(root, &clean).join(name);
    if !path.is_file() {
        return Err(format!("backup not found: {}", name));
    }
    let bytes = fs::read(&path).map_err(|e| format!("cannot read backup: {}", e))?;
    let content = String::from_utf8(bytes).map_err(|_| "backup is not valid UTF-8 text".to_string())?;
    // current hash as the optimistic base: if the file changes while we are reading the backup, fail.
    let current = fs::read(_canonical).map_err(|e| format!("cannot read current file: {}", e))?;
    let current_hash = sha256_hex(&current);
    let mut result = write_file_value_checked(root, &clean, &content, Some(&current_hash)).map_err(|e| e.message())?;
    if let Some(obj) = result.as_object_mut() {
        obj.insert("restoredFrom".to_string(), Value::String(name.to_string()));
    }
    Ok(result)
}

/// Build the Studio initial state from the repo on disk with the historical default
/// (static-only): no external command is executed and no SARIF report is imported by
/// default. `verification.strict` in the project config still applies.
pub fn state_value(root: &Path) -> Result<Value> {
    state_value_with_options(root, &AssessOptions::default())
}

/// Build the Studio initial state with explicit opt-in quality options, mirroring
/// `atlas assess`: `options.run_commands` executes configured command gates and
/// `options.sarif_files` imports SARIF 2.1.0 reports. Relative SARIF paths resolve
/// against `root`; absolute paths are kept.
pub fn state_value_with_options(root: &Path, options: &AssessOptions) -> Result<Value> {
    let resolved = AssessOptions {
        run_commands: options.run_commands,
        sarif_files: options
            .sarif_files
            .iter()
            .map(|p| if p.is_absolute() { p.clone() } else { root.join(p) })
            .collect(),
    };
    let config = load_config(root)?;
    let analysis = analyze_repo(root, &config, None)?;
    write_artifacts(&analysis)?;
    let baseline = load_baseline(root);
    let assessment = assess_repo_with_options(root, &analysis, &config, baseline.as_ref(), None, &resolved)?;
    write_assessment_artifacts(root, &assessment)?;
    Ok(json!({
        "repo": analysis.project_map.repo_name,
        "projectMap": analysis.project_map,
        "assessment": assessment,
        "config": config,
    }))
}

/// Evidence-chain projection for Studio (same `autoatlas.evidence` v1 schema as `atlas evidence`).
/// Read-only: it only reads existing `.autoatlas` artifacts; `run` is an optional run id under
/// `.autoatlas/runs/<id>/run.json`. No commands or agents are executed.
pub fn evidence_value(root: &Path, run: Option<&str>) -> Result<Value> {
    let bundle = build_evidence(root, run)?;
    Ok(serde_json::to_value(bundle)?)
}

/// List rewrite runs under `.autoatlas/runs/*/run.json` for the Studio evidence run selector.
/// Read-only summary (not the full run record); newest `startedAt` first, then runId.
/// Malformed/incomplete run.json files are skipped (a listing must not hide other runs).
pub fn runs_summary_value(root: &Path) -> Value {
    let dir = root.join(".autoatlas").join("runs");
    let mut items: Vec<(String, String, Value)> = Vec::new();
    if let Ok(read) = fs::read_dir(&dir) {
        for entry in read.flatten() {
            let path = entry.path();
            if !path.is_dir() { continue; }
            let Ok(text) = fs::read_to_string(path.join("run.json")) else { continue; };
            let Ok(v) = serde_json::from_str::<Value>(&text) else { continue; };
            let dirname = entry.file_name().to_string_lossy().to_string();
            let run_id = v.get("runId").and_then(|x| x.as_str()).unwrap_or(&dirname).to_string();
            let started = v.get("startedAt").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let attempts = v.get("attempts").and_then(|x| x.as_array()).map(|a| a.len()).unwrap_or(0);
            let attempts_with_snapshots = v.get("attempts").and_then(|x| x.as_array()).map(|a| {
                a.iter().filter(|x| x.get("before").map(|b| !b.is_null()).unwrap_or(false)
                    && x.get("after").map(|b| !b.is_null()).unwrap_or(false)).count()
            }).unwrap_or(0);
            let item = json!({
                "runId": run_id,
                "status": v.get("status").cloned().unwrap_or(Value::Null),
                "finalVerdict": v.get("finalVerdict").cloned().unwrap_or(Value::Null),
                "finalBlocking": v.get("finalBlocking").cloned().unwrap_or(Value::Null),
                "stopReason": v.get("stopReason").cloned().unwrap_or(Value::Null),
                "mode": v.get("mode").cloned().unwrap_or(Value::Null),
                "startedAt": v.get("startedAt").cloned().unwrap_or(Value::Null),
                "finishedAt": v.get("finishedAt").cloned().unwrap_or(Value::Null),
                "attempts": attempts,
                "attemptsWithBeforeAfter": attempts_with_snapshots,
                "runDir": format!(".autoatlas/runs/{}", dirname),
            });
            items.push((started, run_id, item));
        }
    }
    items.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    json!({"runs": items.into_iter().map(|(_, _, v)| v).collect::<Vec<_>>()})
}

/// Parse the opt-in `GET /api/state` quality query:
///   * `runCommands=1|true` (any other value means false)
///   * repeated `sarif=<path>` (URL-decoded; relative paths resolve against the repo root)
///
/// Unknown parameters are ignored so the historical `GET /api/state` stays valid.
fn state_options_from_query(root: &Path, query: &str) -> AssessOptions {
    let mut run_commands = false;
    let mut sarif_files: Vec<PathBuf> = Vec::new();
    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        let key = percent_decode(k);
        let value = percent_decode(v);
        match key.as_str() {
            "runCommands" => {
                run_commands = matches!(value.trim().to_ascii_lowercase().as_str(), "1" | "true");
            }
            "sarif" => {
                let raw = value.trim();
                if !raw.is_empty() {
                    let p = PathBuf::from(raw);
                    sarif_files.push(if p.is_absolute() { p } else { root.join(p) });
                }
            }
            _ => {}
        }
    }
    AssessOptions { run_commands, sarif_files }
}

/// One row of `.autoatlas/structure-plans/index.json` (newest first).
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
struct PlanIndexEntry {
    plan_hash: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    base_commit: Option<String>,
    task_count: usize,
    summary: String,
    compiled_at: String,
}

/// Compile Studio ops into a plan + per-task prompts.
///
/// Policy-class ops (`forbidEdge` / `allowEdge` / `lockContract`) are first persisted to
/// `.autoatlas/structure-policy.yaml`; config is then reloaded so the compiled plan, prompts and
/// every later `assess` / `gate` see the same rules. The apply result is returned as `policy`.
///
/// Persistence (S2-05 plan versioning):
/// - `.autoatlas/structure-plans/<planHash>.json` is the immutable archive of the full plan.
///   Once that file exists the archive plan and its `<planHash>/{prompts,tasks}` are never rewritten.
/// - `.autoatlas/structure-plans/<planHash>/prompts/Txx.md` + `tasks/Txx.yaml` keep the prompt and
///   task card generated for that hash (first compile wins).
/// - `.autoatlas/structure-plan.json`, `.autoatlas/prompts/*` and `.autoatlas/tasks/*` stay the
///   mutable "latest" copies used by Studio / `rewrite --task`.
/// - `.autoatlas/structure-plans/index.json` lists every hash once, newest first; a same-hash
///   recompile leaves the index untouched (its `compiledAt` is not refreshed).
///
/// Any write failure is returned as `Err` (POST /api/compile -> HTTP 500). If the policy file
/// cannot be written this returns an error as well.
pub fn compile_value(root: &Path, ops: &[StudioOp]) -> Result<Value> {
    let config = load_config(root)?;
    let analysis = analyze_repo(root, &config, None)?;
    let policy_report = apply_studio_ops(root, &analysis.project_map, ops)?;
    // Re-read quality.yaml + structure-policy.yaml after persisting, so the plan/prompts below
    // are generated against the effective (merged) rule set.
    let config = load_config(root)?;
    // Studio path: bind baseCommit to the full `git rev-parse HEAD` when git is available.
    let plan = compile_structure_at(&analysis.project_map, &config, ops, root);
    let plan_hash = plan.plan_hash.clone();

    let auto_dir = root.join(".autoatlas");
    let plans_dir = auto_dir.join("structure-plans");
    let archive_plan_path = plans_dir.join(format!("{}.json", plan_hash));
    let archive_dir = plans_dir.join(&plan_hash);
    // `<planHash>.json` is written last and acts as the "archive complete" marker. An existing
    // marker means this hash was archived before: never touch the plan, prompts or tasks again.
    let archive_is_new = !archive_plan_path.exists();

    let mut prompts: Vec<Value> = Vec::new();
    let mut archive_prompts: Vec<(String, String)> = Vec::new();
    let mut archive_tasks: Vec<(String, String)> = Vec::new();
    for task in &plan.tasks {
        let prompt = match generate_prompt(
            &analysis,
            &config,
            &PromptOptions {
                goal: task.goal.clone(),
                modules: vec![],
                scopes: task.scope.clone(),
                id: Some(task.id.clone()),
                max_context_chars: None,
                created_at: None,
            },
        ) {
            Ok(g) => {
                // Latest compatibility artifacts (still overwritten on EVERY compile, as before).
                write_prompt_artifacts(root, &g)
                    .with_context(|| format!("write latest prompt artifacts for {}", task.id))?;
                if archive_is_new {
                    archive_prompts.push((task.id.clone(), g.prompt.clone()));
                    archive_tasks.push((task.id.clone(), g.task_yaml.clone()));
                }
                g.prompt
            }
            Err(e) => {
                let fallback = format!("AutoAtlas could not generate a prompt for this task: {:#}", e);
                // Match the legacy behaviour for latest artifacts (nothing written). In the archive
                // keep the same fallback text the response carries, but no task YAML was produced.
                if archive_is_new {
                    archive_prompts.push((task.id.clone(), fallback.clone()));
                }
                fallback
            }
        };
        prompts.push(json!({"id": task.id, "title": task.title, "prompt": prompt, "scope": task.scope}));
    }
    let plan_value = serde_json::to_value(&plan)?;
    let plan_json = serde_json::to_string_pretty(&plan_value)? + "\n";

    fs::create_dir_all(&auto_dir)
        .with_context(|| format!("create {}", auto_dir.display()))?;

    // 1) Immutable per-hash archive. Prompts/tasks first, plan JSON last (completeness marker).
    //    A same-hash recompile only regenerates the latest copies; archived bytes stay verbatim.
    if archive_is_new {
        let prompts_dir = archive_dir.join("prompts");
        let tasks_dir = archive_dir.join("tasks");
        fs::create_dir_all(&prompts_dir)
            .with_context(|| format!("create {}", prompts_dir.display()))?;
        fs::create_dir_all(&tasks_dir)
            .with_context(|| format!("create {}", tasks_dir.display()))?;
        for (id, prompt) in &archive_prompts {
            let p = prompts_dir.join(format!("{}.md", id));
            fs::write(&p, prompt).with_context(|| format!("write archived prompt {}", p.display()))?;
        }
        for (id, yaml) in &archive_tasks {
            let p = tasks_dir.join(format!("{}.yaml", id));
            fs::write(&p, yaml).with_context(|| format!("write archived task {}", p.display()))?;
        }
        atomic_write(&archive_plan_path, plan_json.as_bytes())
            .with_context(|| format!("write archived plan {}", archive_plan_path.display()))?;
    }

    // 2) Latest pointer files, overwritten on every successful compile (unchanged paths/shape).
    atomic_write(&auto_dir.join("structure-plan.json"), plan_json.as_bytes())
        .with_context(|| "write .autoatlas/structure-plan.json")?;

    // 3) Index: one entry per hash, newest first. Same hash -> no append, no move, no compiledAt
    //    refresh (and the index file is not rewritten). A malformed existing index is an error, not
    //    silently replaced, so history is never destroyed by this path.
    let index_path = plans_dir.join("index.json");
    let index_raw = match fs::read_to_string(&index_path) {
        Ok(raw) => Some(raw),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(anyhow!("read structure plan index {}: {}", index_path.display(), e)),
    };
    let mut index: Vec<PlanIndexEntry> = match index_raw {
        Some(raw) => serde_json::from_str(&raw)
            .with_context(|| format!("parse structure plan index {}", index_path.display()))?,
        None => Vec::new(),
    };
    if !index.iter().any(|entry| entry.plan_hash == plan_hash) {
        index.insert(
            0,
            PlanIndexEntry {
                plan_hash: plan_hash.clone(),
                base_commit: plan.base_commit.clone(),
                task_count: plan.tasks.len(),
                summary: plan.summary.clone(),
                compiled_at: now_iso(),
            },
        );
        let index_json = serde_json::to_string_pretty(&index)? + "\n";
        atomic_write(&index_path, index_json.as_bytes())
            .with_context(|| format!("write structure plan index {}", index_path.display()))?;
    }

    Ok(json!({"plan": plan_value, "prompts": prompts, "policy": policy_report}))
}

fn find_studio_dir(root: &Path) -> Result<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(p) = std::env::var("AUTOATLAS_STUDIO_DIR") {
        candidates.push(PathBuf::from(p));
    }
    candidates.push(root.join("studio"));
    // Shipped zips bundle `ui/` next to the executable: CLI -> bin/ui, desktop -> studio/ui.
    // Check those before the source-tree candidate so an installed copy uses its own assets.
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("ui"));
            candidates.push(dir.join("studio"));
            if let Some(parent) = dir.parent() {
                candidates.push(parent.join("ui"));
                candidates.push(parent.join("studio").join("ui"));
            }
        }
    }
    candidates.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("studio"));
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("studio"));
    }
    for c in candidates {
        if c.join("index.html").is_file() {
            return Ok(c);
        }
    }
    Err(anyhow!("Atlas Studio assets not found. Expected a bundled ui/index.html next to atlas.exe (or studio/index.html in the AutoAtlas repo); set AUTOATLAS_STUDIO_DIR to override."))
}

/// Best-effort open a URL in the OS default browser (no shell interpolation of user data:
/// only the server's bound loopback URL is passed). Never blocks the server loop.
fn open_browser_url(url: &str) -> Result<()> {
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .context("spawn cmd /C start")?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg(url).spawn().context("spawn open")?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open").arg(url).spawn().context("spawn xdg-open")?;
    }
    Ok(())
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        415 => "Unsupported Media Type",
        _ => "Internal Server Error",
    }
}

fn respond(stream: &mut TcpStream, status: u16, content_type: &str, body: &[u8]) -> Result<()> {
    let headers = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        status,
        reason(status),
        content_type,
        body.len()
    );
    stream.write_all(headers.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()?;
    Ok(())
}

fn respond_json(stream: &mut TcpStream, status: u16, value: &Value) -> Result<()> {
    respond(stream, status, "application/json; charset=utf-8", value.to_string().as_bytes())
}

fn content_type_for(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
        "html" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "woff2" => "font/woff2",
        "md" => "text/markdown; charset=utf-8",
        _ => "application/octet-stream",
    }
}

fn serve_static(stream: &mut TcpStream, studio_dir: &Path, url_path: &str) -> Result<()> {
    let rel = if url_path == "/" || url_path.is_empty() { "index.html" } else { url_path.trim_start_matches('/') };
    if rel.contains("..") || rel.starts_with('/') {
        return respond(stream, 400, "text/plain; charset=utf-8", b"bad path");
    }
    let file = studio_dir.join(rel);
    if !file.is_file() {
        // SPA fallback: unknown non-asset path -> index.html (so deep links work)
        if !rel.contains('.') && studio_dir.join("index.html").is_file() {
            let bytes = fs::read(studio_dir.join("index.html"))?;
            return respond(stream, 200, "text/html; charset=utf-8", &bytes);
        }
        return respond(stream, 404, "text/plain; charset=utf-8", b"not found");
    }
    let bytes = fs::read(&file).with_context(|| format!("read {}", file.display()))?;
    respond(stream, 200, content_type_for(&file), &bytes)
}

fn handle_connection(mut stream: TcpStream, root: &Path, studio_dir: &Path) -> Result<()> {
    let local_port = stream.local_addr().map(|a| a.port()).unwrap_or(0);
    let cloned = stream.try_clone()?;
    let mut reader = BufReader::new(cloned);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line)? == 0 {
        return Ok(());
    }
    let parts: Vec<&str> = request_line.split_whitespace().collect();
    if parts.len() < 2 {
        return respond(&mut stream, 400, "text/plain; charset=utf-8", b"bad request");
    }
    let method = parts[0].to_string();
    let target = parts[1].to_string();
    let (path, query) = match target.split_once('?') {
        Some((p, q)) => (p.to_string(), q.to_string()),
        None => (target.clone(), String::new()),
    };

    let mut content_length = 0usize;
    let mut host = String::new();
    let mut origin = String::new();
    let mut content_type = String::new();
    loop {
        let mut line = String::new();
        let n = reader.read_line(&mut line)?;
        if n == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        let lower = line.to_ascii_lowercase();
        if let Some(v) = lower.strip_prefix("content-length:") {
            content_length = v.trim().parse().unwrap_or(0);
        } else if let Some(v) = lower.strip_prefix("host:") {
            host = v.trim().to_string();
        } else if let Some(v) = lower.strip_prefix("origin:") {
            origin = v.trim().to_string();
        } else if let Some(v) = lower.strip_prefix("content-type:") {
            content_type = v.trim().to_string();
        }
    }

    // Local-only safety: DNS-rebinding / CSRF guard. Only loopback Host values are accepted.
    let host_ok = host == format!("127.0.0.1:{}", local_port) || host == format!("localhost:{}", local_port);
    if !host_ok {
        return respond_json(&mut stream, 403, &json!({"error": "forbidden host"}));
    }
    if !origin.is_empty() {
        let origin_ok = origin == format!("http://127.0.0.1:{}", local_port)
            || origin == format!("http://localhost:{}", local_port);
        if !origin_ok {
            return respond_json(&mut stream, 403, &json!({"error": "cross-origin request rejected"}));
        }
    }
    if content_length > MAX_REQUEST_BODY {
        return respond_json(&mut stream, 413, &json!({"error": "request body too large"}));
    }
    let mut body = vec![0u8; content_length];
    if content_length > 0 {
        reader.read_exact(&mut body)?;
    }
    if method == "POST" && path.starts_with("/api/") && !content_type.starts_with("application/json") {
        return respond_json(&mut stream, 415, &json!({"error": "Content-Type must be application/json"}));
    }

    match (method.as_str(), path.as_str()) {
        ("GET", "/api/state") => {
            // Opt-in only: without query parameters this is the static state_value(root).
            let options = state_options_from_query(root, &query);
            match state_value_with_options(root, &options) {
                Ok(v) => respond_json(&mut stream, 200, &v)?,
                Err(e) => respond_json(&mut stream, 500, &json!({"error": format!("{:#}", e)}))?,
            }
        }
        ("POST", "/api/review") => {
            // B4: human review annotation (does NOT change gate verdict). Stored in
            // .autoatlas/reviews.json; the evidence projection merges it onto nodes.
            let req: ReviewRequest = match serde_json::from_slice(&body) {
                Ok(r) => r,
                Err(e) => {
                    return respond_json(&mut stream, 400, &json!({"error": format!("bad request JSON: {}", e)}));
                }
            };
            match crate::review::set_review(root, &req.node_id, &req.state, req.note.as_deref()) {
                Ok(v) => respond_json(&mut stream, 200, &v)?,
                Err(e) => respond_json(&mut stream, 400, &json!({"error": format!("{:#}", e)}))?,
            }
        }
        ("GET", "/api/runs") => {
            // Read-only run listing for the Studio evidence run selector (newest first).
            respond_json(&mut stream, 200, &runs_summary_value(root))?;
        }
        ("GET", "/api/evidence") => {
            // Read-only evidence-chain projection. Optional `?run=<id>` selects one rewrite run.
            let run = query_param(&query, "run")
                .map(|v| percent_decode(&v))
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            match evidence_value(root, run.as_deref()) {
                Ok(v) => respond_json(&mut stream, 200, &v)?,
                Err(e) => respond_json(&mut stream, 400, &json!({"error": format!("{:#}", e)}))?,
            }
        }
        ("POST", "/api/compile") => {
            let req: CompileRequest = match serde_json::from_slice(&body) {
                Ok(r) => r,
                Err(e) => {
                    return respond_json(&mut stream, 400, &json!({"error": format!("bad request JSON: {}", e)}));
                }
            };
            match compile_value(root, &req.ops) {
                Ok(v) => respond_json(&mut stream, 200, &v)?,
                Err(e) => respond_json(&mut stream, 500, &json!({"error": format!("{:#}", e)}))?,
            }
        }
        ("POST", "/api/auto/draft") => {
            // C1/C2 Studio: deterministic evidence-driven draft. Default (write=false) is
            // read-only preview; write=true only persists the draft under .autoatlas/auto/prompts.
            // Never writes active prompts and never starts an agent.
            let req: AutoDraftRequest = match serde_json::from_slice(&body) {
                Ok(r) => r,
                Err(e) => {
                    return respond_json(&mut stream, 400, &json!({"error": format!("bad request JSON: {}", e)}));
                }
            };
            let result: Result<(Value, bool)> = (|| {
                let draft = crate::auto_prompt::generate_draft(root, req.id.as_deref())?;
                if req.write {
                    crate::auto_prompt::write_draft(root, &draft)?;
                }
                Ok((serde_json::to_value(&draft)?, req.write))
            })();
            match result {
                Ok((draft, written)) => respond_json(&mut stream, 200, &json!({"draft": draft, "written": written}))?,
                Err(e) => respond_json(&mut stream, 400, &json!({"error": format!("{:#}", e)}))?,
            }
        }
        ("POST", "/api/auto/apply") => {
            // C1: explicit human apply of a reviewed draft hash to the active prompt. This route
            // itself IS the human confirmation; it never runs an agent.
            let req: AutoApplyRequest = match serde_json::from_slice(&body) {
                Ok(r) => r,
                Err(e) => {
                    return respond_json(&mut stream, 400, &json!({"error": format!("bad request JSON: {}", e)}));
                }
            };
            match crate::auto_prompt::apply_reviewed_draft(root, &req.id, &req.hash) {
                Ok(record) => respond_json(&mut stream, 200, &serde_json::to_value(&record)?)?,
                Err(e) => respond_json(&mut stream, 400, &json!({"error": format!("{:#}", e)}))?,
            }
        }
        ("POST", "/api/auto/rewrite") => {
            // C4 Studio: approval-gated local auto rewrite. The exact draft hash must be supplied
            // in `approve` and must already match the applied active prompt; validation is done by
            // auto_prompt::run_auto_rewrite_with_id. Always isolated, bounded, never in-place.
            let req: AutoRewriteRequest = match serde_json::from_slice(&body) {
                Ok(r) => r,
                Err(e) => {
                    return respond_json(&mut stream, 400, &json!({"error": format!("bad request JSON: {}", e)}));
                }
            };
            if REWRITE_RUNNING.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err() {
                respond_json(&mut stream, 409, &json!({"error": "a rewrite is already running in this Studio server; wait for it to finish"}))?;
            } else {
                let _busy = RewriteBusyGuard;
                let run_id = new_studio_run_id();
                let options = crate::auto_prompt::AutoRewriteOptions {
                    approve: req.approve,
                    agent_cmd: req.agent_cmd,
                    max_attempts: req.max_attempts.unwrap_or(crate::auto_prompt::AUTO_REWRITE_DEFAULT_MAX_ATTEMPTS),
                    max_total_seconds: req.max_total_seconds.unwrap_or(crate::auto_prompt::AUTO_REWRITE_DEFAULT_MAX_TOTAL_SECONDS),
                    max_changed_files: req.max_changed_files.unwrap_or(crate::auto_prompt::AUTO_REWRITE_DEFAULT_MAX_CHANGED_FILES),
                    run_commands: req.run_commands,
                    json: false,
                };
                match crate::auto_prompt::run_auto_rewrite_with_id(root, &options, Some(&run_id)) {
                    Ok(code) => {
                        let run_dir = root.join(".autoatlas").join("runs").join(&run_id);
                        let run_value = fs::read_to_string(run_dir.join("run.json")).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok());
                        match run_value {
                            Some(run_value) => {
                                let summary = fs::read_to_string(run_dir.join("summary.md")).unwrap_or_default();
                                respond_json(&mut stream, 200, &json!({"completed": true, "exitCode": code, "runId": run_id, "run": run_value, "summary": summary}))?;
                            }
                            None => {
                                let msg = format!("auto rewrite finished with exit {} but run.json could not be read", code);
                                eprintln!("studio auto rewrite: {}", msg);
                                respond_json(&mut stream, 500, &json!({"error": msg, "exitCode": code, "runId": run_id}))?;
                            }
                        }
                    }
                    Err(e) => {
                        eprintln!("studio auto rewrite refused/error: {:#}", e);
                        respond_json(&mut stream, 400, &json!({"error": format!("{:#}", e), "runId": run_id}))?;
                    }
                }
            }
        }
        ("POST", "/api/rewrite") => {
            let req: RewriteRequest = match serde_json::from_slice(&body) {
                Ok(r) => r,
                Err(e) => {
                    return respond_json(&mut stream, 400, &json!({"error": format!("bad request JSON: {}", e)}));
                }
            };
            let (status, value) = rewrite_api_value(root, req);
            respond_json(&mut stream, status, &value)?;
        }
        ("GET", "/api/health") => respond_json(&mut stream, 200, &json!({"ok": true}))?,
        ("GET", "/api/file") => {
            let rel = query_param(&query, "path").map(|v| percent_decode(&v)).unwrap_or_default();
            match read_file_value(root, &rel) {
                Ok(v) => respond_json(&mut stream, 200, &v)?,
                Err(e) => respond_json(&mut stream, 400, &json!({"error": e}))?,
            }
        }
        ("GET", "/api/file/history") => {
            let rel = query_param(&query, "path").map(|v| percent_decode(&v)).unwrap_or_default();
            match file_history_value(root, &rel) {
                Ok(v) => respond_json(&mut stream, 200, &v)?,
                Err(e) => respond_json(&mut stream, 400, &json!({"error": e}))?,
            }
        }
        ("POST", "/api/file/restore") => {
            let req: FileRestoreRequest = match serde_json::from_slice(&body) {
                Ok(r) => r,
                Err(e) => {
                    return respond_json(&mut stream, 400, &json!({"error": format!("bad request JSON: {}", e)}));
                }
            };
            match restore_file_backup_value(root, &req.path, &req.backup) {
                Ok(v) => respond_json(&mut stream, 200, &v)?,
                Err(e) => respond_json(&mut stream, 400, &json!({"error": e}))?,
            }
        }
        ("POST", "/api/file") => {
            let req: FileWriteRequest = match serde_json::from_slice(&body) {
                Ok(r) => r,
                Err(e) => {
                    return respond_json(&mut stream, 400, &json!({"error": format!("bad request JSON: {}", e)}));
                }
            };
            match write_file_value_checked(root, &req.path, &req.content, req.base_hash.as_deref()) {
                Ok(v) => respond_json(&mut stream, 200, &v)?,
                Err(e) => {
                    let status = match e {
                        FileSaveError::Conflict { .. } => 409,
                        FileSaveError::BadRequest(_) => 400,
                    };
                    respond_json(&mut stream, status, &e.to_json())?;
                }
            }
        }
        ("GET" | "HEAD", _) if !path.starts_with("/api/") => serve_static(&mut stream, studio_dir, &path)?,
        _ => respond_json(&mut stream, 404, &json!({"error": "not found"}))?,
    }
    Ok(())
}

/// Start the blocking local Studio server.
pub fn serve(root: &Path, port: u16) -> Result<()> {
    serve_with_options(root, port, false)
}

/// Launch the Studio server and optionally open the default browser at its URL.
/// The lightweight distribution (CLI zip + bundled `ui/`) uses this for `atlas studio . --open`
/// so the browser Studio works without the desktop shell / WebView2.
pub fn serve_with_options(root: &Path, port: u16, open_browser: bool) -> Result<()> {
    let studio_dir = find_studio_dir(root)?;
    let addr = format!("127.0.0.1:{}", port);
    let listener = TcpListener::bind(&addr).with_context(|| format!("bind {}", addr))?;
    let actual = listener.local_addr()?;
    let url = format!("http://{}/", actual);
    println!("Atlas Studio — {url}");
    println!("  repo: {}", root.display());
    println!("  assets: {}", studio_dir.display());
    println!("  press Ctrl+C to stop");
    if open_browser {
        if let Err(e) = open_browser_url(&url) {
            eprintln!("warning: could not open the default browser ({:#}); open {url} manually", e);
        }
    }
    let root_owned = root.to_path_buf();
    let studio_owned = studio_dir.clone();
    for incoming in listener.incoming() {
        match incoming {
            Ok(stream) => {
                let root = root_owned.clone();
                let studio_dir = studio_owned.clone();
                // Chromium opens speculative/idle connections. Never let one connection
                // block the accept loop: each connection gets its own short-lived thread.
                std::thread::spawn(move || {
                    let _ = stream.set_nodelay(true);
                    if let Err(e) = handle_connection(stream, &root, &studio_dir) {
                        let msg = format!("{:#}", e);
                        if !msg.contains("os error 10054") && !msg.contains("os error 10053") && !msg.contains("Broken pipe") {
                            eprintln!("studio request error: {}", msg);
                        }
                    }
                });
            }
            Err(e) => eprintln!("accept error: {}", e),
        }
    }
    Ok(())
}
