//! Minimal Model Context Protocol (MCP) stdio server for AutoAtlas.
//! Speaks newline-delimited JSON-RPC 2.0 and exposes read/run tools over the
//! language-agnostic core. Tested via raw stdio JSON-RPC; not yet exercised by a
//! specific harness client.

use anyhow::{anyhow, bail, Context, Result};
use serde_json::{json, Value};
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};

use crate::analyze::analyze_and_write;
use crate::assess::{assess_repo_with_options, load_baseline, write_assessment_artifacts, AssessOptions};
use crate::auto_prompt::generate_draft;
use crate::config::load_config;
use crate::model::{AnalysisResult, Assessment};
use crate::policy::load_policy;
use crate::prompt::{generate_fix_prompt, generate_prompt, write_prompt_artifacts, PromptOptions};
use crate::proof::generate_proof;
use crate::structure::StudioOp;
use crate::studio::{compile_value, evidence_value};

fn tool_text(text: impl Into<String>) -> Value {
    json!({"content": [{"type": "text", "text": text.into()}], "isError": false})
}

fn tool_error(e: &anyhow::Error) -> Value {
    json!({"content": [{"type": "text", "text": format!("Error: {:#}", e)}], "isError": true})
}

fn tool_defs() -> Value {
    json!([
        {
            "name": "atlas_get_project_map",
            "description": "Scan the repository and return the AutoAtlas project map: modules, files, imports and language coverage.",
            "inputSchema": {"type": "object", "properties": {}, "additionalProperties": false}
        },
        {
            "name": "atlas_get_dependency_graph",
            "description": "Return the module-level dependency graph with observed edges and evidence.",
            "inputSchema": {"type": "object", "properties": {}, "additionalProperties": false}
        },
        {
            "name": "atlas_get_quality_passport",
            "description": "Run Auto Assess and return the Quality Passport (verdict, gates, metrics, findings, unknowns, verification coverage). Default is static-only; opt in with runCommands=true to execute required quality.yaml commands and/or sarifFiles=[...] to import SARIF 2.1.0 reports (paths relative to the server --root). With verification.strict=true, omitted evidence yields UNKNOWN.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "runCommands": {"type": "boolean", "description": "Execute commands configured in .autoatlas/quality.yaml (opt-in; default false)."},
                    "sarifFiles": {"type": "array", "items": {"type": "string"}, "description": "SARIF 2.1.0 report paths to import; relative paths resolve against the server --root."}
                },
                "additionalProperties": false
            }
        },
        {
            "name": "atlas_run_gate",
            "description": "Run the AutoAtlas gate and return the verdict plus blocking findings, unknowns and verification coverage. The baseline is respected. Default is static-only; opt in with runCommands=true and/or sarifFiles=[...] (paths relative to the server --root).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "runCommands": {"type": "boolean", "description": "Execute commands configured in .autoatlas/quality.yaml (opt-in; default false)."},
                    "sarifFiles": {"type": "array", "items": {"type": "string"}, "description": "SARIF 2.1.0 report paths to import; relative paths resolve against the server --root."}
                },
                "additionalProperties": false
            }
        },
        {
            "name": "atlas_generate_task_prompt",
            "description": "Generate a constrained task card prompt for a goal. Provide goal and optionally modules (full paths or unique short names), scopes (globs) and id.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "goal": {"type": "string"},
                    "modules": {"type": "array", "items": {"type": "string"}},
                    "scopes": {"type": "array", "items": {"type": "string"}},
                    "id": {"type": "string"}
                },
                "required": ["goal"]
            }
        },
        {
            "name": "atlas_generate_fix_prompt",
            "description": "Turn the current blocking Gate findings into one scoped fix prompt. Default is static-only; opt in with runCommands=true and/or sarifFiles=[...] (paths relative to the server --root) so command/SARIF blockers are included. Findings without file locations (e.g. command-only blockers) cannot define a SCOPE and return a tool error; no scope is invented.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": {"type": "string"},
                    "runCommands": {"type": "boolean", "description": "Execute commands configured in .autoatlas/quality.yaml before collecting blockers (opt-in; default false)."},
                    "sarifFiles": {"type": "array", "items": {"type": "string"}, "description": "SARIF 2.1.0 report paths to import as blockers; relative paths resolve against the server --root."}
                },
                "additionalProperties": false
            }
        },
        {
            "name": "atlas_compile_structure",
            "description": "Compile Studio structure operations into a deterministic structure plan, per-task prompts and a policy report. SIDE EFFECTS: re-analyzes the repository and writes ONLY under .autoatlas/** — structure-policy.yaml (for policy ops only), prompts/, tasks/, structure-plan.json, structure-plans/<planHash>.json, structure-plans/<planHash>/{prompts,tasks}/ and structure-plans/index.json. It does NOT modify source files and does NOT run an agent, rewrite or shell command. Returns the complete compile_value result as pretty JSON {plan, prompts, policy}; prompts carry full prompt text, so the response can be large.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "ops": {
                        "type": "array",
                        "description": "StudioOp objects (camelCase fields, discriminated by `type`): forbidEdge {type, from, to, note?}; allowEdge {type, from, to}; renameModule {type, from, to}; lockContract {type, module, note?}; extractModule {type, module, files[]}; moveFile {type, file, toModule}.",
                        "items": {
                            "type": "object",
                            "properties": {
                                "type": {"type": "string", "enum": ["forbidEdge", "allowEdge", "renameModule", "lockContract", "extractModule", "moveFile"], "description": "StudioOp variant."},
                                "from": {"type": "string", "description": "Source module or module name (forbidEdge, allowEdge, renameModule)."},
                                "to": {"type": "string", "description": "Target module or module name (forbidEdge, allowEdge, renameModule)."},
                                "note": {"type": "string", "description": "Optional note (forbidEdge, lockContract)."},
                                "module": {"type": "string", "description": "Module reference (lockContract, extractModule)."},
                                "files": {"type": "array", "items": {"type": "string"}, "description": "Repository-relative file paths (extractModule)."},
                                "file": {"type": "string", "description": "Repository-relative file path (moveFile)."},
                                "toModule": {"type": "string", "description": "Destination module (moveFile)."}
                            },
                            "required": ["type"],
                            "additionalProperties": false
                        }
                    }
                },
                "required": ["ops"],
                "additionalProperties": false
            }
        },
        {
            "name": "atlas_get_structure_policy",
            "description": "Read the persisted structure policy (.autoatlas/structure-policy.yaml): forbidEdges, allowEdges and lockedContracts. Read-only; never writes files. Returns the default empty policy when the file is missing; malformed YAML is a tool error.",
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false},
            "inputSchema": {"type": "object", "properties": {}, "additionalProperties": false}
        },
        {
            "name": "atlas_list_plans",
            "description": "Read the structure plan history index (.autoatlas/structure-plans/index.json): one entry per compiled plan hash, newest first (planHash, baseCommit, taskCount, summary, compiledAt). Read-only. Returns [] when the index does not exist yet; malformed or non-array index is a tool error.",
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false},
            "inputSchema": {"type": "object", "properties": {}, "additionalProperties": false}
        },
        {
            "name": "atlas_list_rewrite_runs",
            "description": "Summarize completed rewrite run records found at .autoatlas/runs/*/run.json. Read-only; never starts or resumes a rewrite run. Returns an array sorted by startedAt descending (records without startedAt sort by finishedAt), then runId ascending. limit defaults to 10 and must be an integer from 1 to 50; an invalid limit is a tool error (no clamping). Directories without run.json are skipped; a malformed run.json is a tool error. Only summary fields are returned (runId, runDir, status, exitCode, mode, task, stopReason, finalVerdict, finalBlocking, changedFiles, changedFileCount, outOfScopeCount, policyViolationCount, restored, startedAt, finishedAt) — not the full attempts/logs.",
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false},
            "inputSchema": {
                "type": "object",
                "properties": {
                    "limit": {"type": "integer", "minimum": 1, "maximum": 50, "default": 10, "description": "Maximum number of most-recent runs to return (1..50, default 10)."}
                },
                "additionalProperties": false
            }
        },
        {
            "name": "atlas_get_evidence",
            "description": "Read the AutoAtlas Evidence Chain projection (schema autoatlas.evidence; same structure as `atlas evidence --json`) from EXISTING artifacts only. Read-only: never writes files, never re-runs audit/assess and never executes commands or agents. Optional run=<runId> projects the recorded attempts of that run under .autoatlas/runs/<runId>/run.json (safe single directory name); omit it for the current repository evidence. Missing/invalid artifacts (.autoatlas/assessment.json, .autoatlas/project.map.json or the requested run record) are tool errors with an actionable message.",
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false},
            "inputSchema": {
                "type": "object",
                "properties": {
                    "run": {"type": "string", "description": "Optional rewrite run id under .autoatlas/runs/<runId> (a single safe directory name, no path separators or '..'). Omit (or null) for the current repository evidence."}
                },
                "additionalProperties": false
            }
        },
        {
            "name": "atlas_get_change_proof",
            "description": "Build the AutoAtlas Change Proof (kind autoatlas.change_proof, schemaVersion 1; same JSON as `atlas proof --json`) for one recorded rewrite run. Read-only: never runs the agent or configured commands, never re-assesses, never writes files and never modifies run.json/evidence artifacts. Optional run=<runId> selects a recorded run; omit it to pick the newest recorded run deterministically. Missing runs, missing assessment artifacts and unsafe run ids are tool errors. Gaps (for example no recorded before/after snapshots) are reported in the proof's gaps/limitations instead of being fabricated. proofHash is a self-integrity checksum, NOT a signature or proof of origin.",
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false},
            "inputSchema": {
                "type": "object",
                "properties": {
                    "run": {"type": "string", "description": "Optional rewrite run id under .autoatlas/runs/<runId> (a single safe directory name). Omit (or null) to select the newest recorded run by startedAt."}
                },
                "additionalProperties": false
            }
        },
        {
            "name": "atlas_draft_auto_prompt",
            "description": "Preview the evidence-driven auto-prompt draft (same draft JSON as `atlas auto-prompt . --json` preview: schemaVersion, kind, id, prompt, hash, scope, evidenceHash, generatedAt, verdict, blockers, gaps, unknowns and counts) WITHOUT writing anything. Read-only: never writes .autoatlas/auto/prompts drafts, never writes active prompts, never runs an agent or rewrite; requires existing evidence artifacts (generate them with the CLI e.g. `atlas audit .` or `atlas assess .`). A clean/advisory-only repo or a blocking finding without a file location is a tool error. Optional id overrides the deterministic default auto-<first 12 hex of evidenceHash>. write=true is REJECTED with a tool error: this MCP tool never writes drafts.",
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false},
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": {"type": "string", "description": "Optional draft id: 1..96 chars, ASCII letters/digits at both ends, then letters, digits, '.', '_' or '-' (no path separators). Default: auto-<first 12 hex of evidenceHash>."},
                    "write": {"type": "boolean", "description": "Must be omitted or false. This MCP tool only previews drafts; write=true is rejected with a tool error and nothing is written. Use the CLI `atlas auto-prompt . --write` to persist a draft."}
                },
                "additionalProperties": false
            }
        }
    ])
}

fn str_array(args: &Value, key: &str) -> Vec<String> {
    args.get(key)
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect())
        .unwrap_or_default()
}

/// Resolve MCP `sarifFiles` against the server's `--root`; absolute paths are kept.
fn sarif_files_arg(root: &Path, args: &Value) -> Vec<PathBuf> {
    str_array(args, "sarifFiles")
        .into_iter()
        .filter_map(|raw| {
            let raw = raw.trim();
            if raw.is_empty() {
                return None;
            }
            let path = PathBuf::from(raw);
            Some(if path.is_absolute() { path } else { root.join(path) })
        })
        .collect()
}

/// Run analyze + assess with the MCP tool's opt-in quality options. Defaults keep the
/// historical static, SARIF-free behaviour; `runCommands` / `sarifFiles` mirror the CLI
/// `--run-commands` / `--sarif` flags and use the same baseline as before.
fn run_assessment(root: &Path, args: &Value) -> Result<(AnalysisResult, Assessment)> {
    let config = load_config(root)?;
    let analysis = analyze_and_write(root, &config)?;
    let baseline = load_baseline(root);
    let options = AssessOptions {
        run_commands: args.get("runCommands").and_then(|v| v.as_bool()).unwrap_or(false),
        sarif_files: sarif_files_arg(root, args),
    };
    let assessment = assess_repo_with_options(root, &analysis, &config, baseline.as_ref(), None, &options)?;
    write_assessment_artifacts(root, &assessment)?;
    Ok((analysis, assessment))
}

/// `.autoatlas/structure-plans/index.json` — the plan-history index written by
/// `studio::compile_value` (an array of `PlanIndexEntry`, newest first).
const STRUCTURE_PLAN_INDEX_REL: &str = ".autoatlas/structure-plans/index.json";
/// `.autoatlas/runs/<run-id>/run.json` — the rewrite run records.
const REWRITE_RUNS_REL: &str = ".autoatlas/runs";
const DEFAULT_RUN_LIMIT: i64 = 10;
const MIN_RUN_LIMIT: i64 = 1;
const MAX_RUN_LIMIT: i64 = 50;

/// Read and validate the plan-history index. A missing index means "no plans compiled yet" (`[]`);
/// unreadable / malformed / non-array content is an error rather than a silently empty history.
fn read_plan_index(root: &Path) -> Result<Value> {
    let path = root.join(STRUCTURE_PLAN_INDEX_REL);
    let raw = match fs::read_to_string(&path) {
        Ok(raw) => raw,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Value::Array(Vec::new())),
        Err(e) => bail!("read {}: {}", path.display(), e),
    };
    let value: Value = serde_json::from_str(&raw)
        .with_context(|| format!("parse structure plan index {}: expected valid JSON", path.display()))?;
    if !value.is_array() {
        bail!("parse structure plan index {}: expected a JSON array of plan entries", path.display());
    }
    Ok(value)
}

/// Validate the `limit` argument of `atlas_list_rewrite_runs`: optional integer in 1..=50,
/// default 10. Anything else (wrong type, zero/negative, >50, fractional) is a tool error; the
/// value is never silently clamped, so the caller can tell how many rows it asked for.
fn run_limit_arg(args: &Value) -> Result<usize> {
    let Some(raw) = args.get("limit") else {
        return Ok(DEFAULT_RUN_LIMIT as usize);
    };
    let Some(limit) = raw.as_i64() else {
        bail!(
            "argument \"limit\" must be an integer between {} and {}",
            MIN_RUN_LIMIT,
            MAX_RUN_LIMIT
        );
    };
    if !(MIN_RUN_LIMIT..=MAX_RUN_LIMIT).contains(&limit) {
        bail!(
            "argument \"limit\" must be an integer between {} and {} (got {})",
            MIN_RUN_LIMIT,
            MAX_RUN_LIMIT,
            limit
        );
    }
    Ok(limit as usize)
}

/// Parse the optional `run` argument shared by the read-only consumer tools. Absent or `null`
/// means "default" (current evidence / newest recorded run). A present value must be a
/// non-empty string; surrounding whitespace is trimmed. Path safety (single directory name, no
/// separators or `..`) and existence are enforced by the read-only builders themselves
/// (`studio::evidence_value` / `proof::generate_proof`), which never write.
fn optional_run_arg(args: &Value, tool: &str) -> Result<Option<String>> {
    match args.get("run") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(raw)) => {
            let run = raw.trim();
            if run.is_empty() {
                bail!(
                    "argument \"run\" for {} must be a non-empty run id string (omit it to use the default)",
                    tool
                );
            }
            Ok(Some(run.to_string()))
        }
        Some(_) => bail!(
            "argument \"run\" for {} must be a string run id (omit it to use the default)",
            tool
        ),
    }
}

/// Summarize completed rewrite runs under `.autoatlas/runs/*/run.json` (read-only).
///
/// Ordering is deterministic: `startedAt` descending (a record without `startedAt` uses its
/// `finishedAt` as the ordering key), then `runId` ascending; `limit` is applied after sorting.
/// Missing runs directory means `[]`. Directories without `run.json` (e.g. a run still in
/// progress) are skipped; an unreadable/malformed/non-object `run.json` is a tool error naming
/// the offending file, so a corrupt history is never silently reported as shorter than it is.
fn list_rewrite_runs(root: &Path, limit: usize) -> Result<Value> {
    let runs_dir = root.join(REWRITE_RUNS_REL);
    let read_dir = match fs::read_dir(&runs_dir) {
        Ok(rd) => rd,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Value::Array(Vec::new())),
        Err(e) => bail!("read {}: {}", runs_dir.display(), e),
    };
    let mut record_paths: Vec<(String, PathBuf)> = Vec::new();
    for entry in read_dir {
        let entry = entry.with_context(|| format!("read directory entry in {}", runs_dir.display()))?;
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let record = dir.join("run.json");
        if !record.is_file() {
            continue; // in-progress run or unrelated directory: no completed record yet
        }
        record_paths.push((entry.file_name().to_string_lossy().to_string(), record));
    }
    // Read in directory-name order so error reporting (and equal-key handling) is deterministic.
    record_paths.sort_by(|a, b| a.0.cmp(&b.0));

    let mut rows: Vec<(String, String, Value)> = Vec::new();
    for (dir_name, path) in record_paths {
        let raw = fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
        let rec: Value = serde_json::from_str(&raw)
            .with_context(|| format!("parse {}: expected a JSON run record", path.display()))?;
        let Some(obj) = rec.as_object() else {
            bail!("parse {}: expected a JSON object run record", path.display());
        };
        let text = |key: &str| obj.get(key).and_then(|v| v.as_str()).map(str::to_string);
        let run_id = text("runId").filter(|s| !s.is_empty()).unwrap_or_else(|| dir_name.clone());
        // Fall back to the conventional run directory when the record carries no `runDir`.
        let run_dir = text("runDir")
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("{}/{}", REWRITE_RUNS_REL, dir_name));
        let started_at = text("startedAt").unwrap_or_default();
        let finished_at = text("finishedAt").unwrap_or_default();
        let changed_files: Vec<Value> =
            obj.get("changedFiles").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        let changed_file_count = changed_files.len();
        let array_len = |key: &str| obj.get(key).and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(0);
        let value_or_null = |key: &str| obj.get(key).cloned().unwrap_or(Value::Null);
        // startedAt descending; a record without startedAt falls back to finishedAt for ordering.
        let sort_key = if started_at.is_empty() { finished_at.clone() } else { started_at.clone() };
        let summary = json!({
            "runId": run_id.clone(),
            "runDir": run_dir,
            "status": text("status"),
            "exitCode": value_or_null("exitCode"),
            "mode": text("mode"),
            "task": value_or_null("task"),
            "stopReason": value_or_null("stopReason"),
            "finalVerdict": value_or_null("finalVerdict"),
            "finalBlocking": value_or_null("finalBlocking"),
            "changedFileCount": changed_file_count,
            "changedFiles": changed_files,
            "outOfScopeCount": array_len("outOfScopeFiles"),
            "policyViolationCount": array_len("policyViolations"),
            "restored": obj.get("restored").and_then(|v| v.as_bool()).unwrap_or(false),
            "startedAt": started_at.clone(),
            "finishedAt": finished_at.clone(),
        });
        rows.push((sort_key, run_id, summary));
    }
    rows.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let out: Vec<Value> = rows.into_iter().take(limit).map(|(_, _, row)| row).collect();
    Ok(Value::Array(out))
}

fn handle_tool(root: &Path, name: &str, args: &Value) -> Result<Value> {
    match name {
        "atlas_get_project_map" => {
            let config = load_config(root)?;
            let analysis = analyze_and_write(root, &config)?;
            Ok(tool_text(serde_json::to_string_pretty(&analysis.project_map)?))
        }
        "atlas_get_dependency_graph" => {
            let config = load_config(root)?;
            let analysis = analyze_and_write(root, &config)?;
            Ok(tool_text(serde_json::to_string_pretty(&analysis.graph)?))
        }
        "atlas_get_quality_passport" => {
            let (_analysis, assessment) = run_assessment(root, args)?;
            Ok(tool_text(serde_json::to_string_pretty(&assessment)?))
        }
        "atlas_run_gate" => {
            let (_analysis, a) = run_assessment(root, args)?;
            let blocking: Vec<Value> = a
                .findings
                .iter()
                .filter(|f| f.blocking)
                .map(|f| json!({"ruleId": f.rule_id, "message": f.message, "file": f.file, "line": f.line, "fingerprint": f.fingerprint}))
                .collect();
            Ok(tool_text(serde_json::to_string_pretty(&json!({
                "verdict": a.verdict,
                "blockingCount": a.blocking_count,
                "advisoryCount": a.advisory_count,
                "baselineUsed": a.provenance.baseline_used,
                "blocking": blocking,
                "unknowns": a.unknowns,
                "verification": a.verification
            }))?))
        }
        "atlas_generate_task_prompt" => {
            let goal = args.get("goal").and_then(|v| v.as_str()).unwrap_or("").to_string();
            if goal.trim().is_empty() {
                bail!("argument \"goal\" is required");
            }
            let config = load_config(root)?;
            let analysis = analyze_and_write(root, &config)?;
            let generated = generate_prompt(
                &analysis,
                &config,
                &PromptOptions {
                    goal,
                    modules: str_array(args, "modules"),
                    scopes: str_array(args, "scopes"),
                    id: args.get("id").and_then(|v| v.as_str()).map(|s| s.to_string()),
                    max_context_chars: None,
                    created_at: None,
                },
            )?;
            let artifacts = write_prompt_artifacts(root, &generated)?;
            let text = format!(
                "{}\n\n---\nARTIFACTS: task={}, prompt={}, manifest={}",
                generated.prompt,
                artifacts.task_path.display(),
                artifacts.prompt_path.display(),
                artifacts.manifest_path.display()
            );
            Ok(tool_text(text))
        }
        "atlas_generate_fix_prompt" => {
            let config = load_config(root)?;
            let (analysis, assessment) = run_assessment(root, args)?;
            let id = args.get("id").and_then(|v| v.as_str()).map(|s| s.to_string());
            let generated = generate_fix_prompt(&analysis, &assessment, &config, id, None, None)?;
            let artifacts = write_prompt_artifacts(root, &generated)?;
            let text = format!(
                "{}\n\n---\nARTIFACTS: task={}, prompt={}, manifest={}",
                generated.prompt,
                artifacts.task_path.display(),
                artifacts.prompt_path.display(),
                artifacts.manifest_path.display()
            );
            Ok(tool_text(text))
        }
        "atlas_compile_structure" => {
            let ops_value = args
                .get("ops")
                .ok_or_else(|| anyhow!("argument \"ops\" is required (an array of StudioOp objects)"))?;
            if !ops_value.is_array() {
                bail!("argument \"ops\" must be an array of StudioOp objects");
            }
            let ops: Vec<StudioOp> = serde_json::from_value(ops_value.clone()).with_context(|| {
                "argument \"ops\" is not a valid StudioOp list (expected camelCase fields and `type`: forbidEdge | allowEdge | renameModule | lockContract | extractModule | moveFile)"
            })?;
            // Side effects stay under .autoatlas/**: compile_value persists policy/prompts/plan
            // archives; it never touches source files and never runs an agent or shell command.
            let value = compile_value(root, &ops)?;
            Ok(tool_text(serde_json::to_string_pretty(&value)?))
        }
        "atlas_get_structure_policy" => {
            let policy = load_policy(root)?;
            Ok(tool_text(serde_json::to_string_pretty(&policy)?))
        }
        "atlas_list_plans" => {
            let index = read_plan_index(root)?;
            Ok(tool_text(serde_json::to_string_pretty(&index)?))
        }
        "atlas_list_rewrite_runs" => {
            let limit = run_limit_arg(args)?;
            let rows = list_rewrite_runs(root, limit)?;
            Ok(tool_text(serde_json::to_string_pretty(&rows)?))
        }
        // ---- G-06 read-only consumer surface: existing evidence / proof / draft projections.
        // These call the same read-only builders as `atlas evidence`, `atlas proof` and
        // `atlas auto-prompt` (no --write/--out): they never write files, never modify run.json,
        // never re-run audit/assess, never execute commands/agents and never start a rewrite.
        "atlas_get_evidence" => {
            let run = optional_run_arg(args, "atlas_get_evidence")?;
            let evidence = evidence_value(root, run.as_deref())?;
            Ok(tool_text(serde_json::to_string_pretty(&evidence)?))
        }
        "atlas_get_change_proof" => {
            let run = optional_run_arg(args, "atlas_get_change_proof")?;
            let proof = generate_proof(root, run.as_deref())?;
            Ok(tool_text(serde_json::to_string_pretty(&proof)?))
        }
        "atlas_draft_auto_prompt" => {
            // Explicitly refuse write:true (and any non-boolean value). No draft, active prompt,
            // applied record or any other file is written by this MCP tool.
            match args.get("write") {
                None | Some(Value::Bool(false)) => {}
                Some(Value::Bool(true)) => bail!(
                    "atlas_draft_auto_prompt is read-only: argument \"write\": true is not supported and nothing was written. This MCP tool only previews drafts; use `atlas auto-prompt . --write` from the CLI if you want to persist a draft."
                ),
                Some(_) => bail!(
                    "argument \"write\" must be a boolean; this MCP tool is read-only and only accepts an omitted or false value"
                ),
            }
            let id = match args.get("id") {
                None | Some(Value::Null) => None,
                Some(Value::String(raw)) => Some(raw.clone()),
                Some(_) => bail!("argument \"id\" must be a string draft id"),
            };
            let draft = generate_draft(root, id.as_deref())?;
            Ok(tool_text(serde_json::to_string_pretty(&draft)?))
        }
        other => bail!("Unknown tool: {}", other),
    }
}

/// Serve MCP over stdin/stdout until EOF.
pub fn serve(root: &Path) -> Result<()> {
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    for line_res in stdin.lock().lines() {
        let line = line_res?;
        if line.trim().is_empty() {
            continue;
        }
        let req: Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(_) => continue,
        };
        let method = req.get("method").and_then(|v| v.as_str()).unwrap_or("");
        let id = req.get("id").cloned();
        let params = req.get("params").cloned().unwrap_or(Value::Null);

        // Notifications carry no id: never respond to them.
        if id.is_none() {
            continue;
        }

        let result: std::result::Result<Value, (i64, String)> = match method {
            "initialize" => {
                let pv = params.get("protocolVersion").and_then(|v| v.as_str()).unwrap_or("2024-11-05");
                Ok(json!({
                    "protocolVersion": pv,
                    "capabilities": {"tools": {}},
                    "serverInfo": {"name": "autoatlas", "version": env!("CARGO_PKG_VERSION")},
                    "instructions": "AutoAtlas MCP server. Use the atlas_* tools to inspect the language-agnostic project map, run the quality gate, and generate constrained prompts. Structure tools: atlas_compile_structure compiles Studio ops into a plan/prompts/policy and HAS SIDE EFFECTS under .autoatlas/** only (structure policy, prompts, tasks, plan archive and index; it never edits source files or runs an agent/rewrite); atlas_get_structure_policy, atlas_list_plans and atlas_list_rewrite_runs are read-only. Read-only consumer tools (never write files, never run an agent/rewrite, never re-run audit): atlas_get_evidence reads the evidence projection from existing artifacts (optional run id); atlas_get_change_proof builds the Change Proof for a recorded run (optional run id); atlas_draft_auto_prompt previews an auto-prompt draft (optional id; write=true is rejected). Quality tools are static-only by default; runCommands=true executes commands configured in .autoatlas/quality.yaml and sarifFiles imports SARIF reports."
                }))
            }
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({"tools": tool_defs()})),
            "tools/call" => {
                let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let args = params.get("arguments").cloned().unwrap_or(Value::Null);
                match handle_tool(root, name, &args) {
                    Ok(v) => Ok(v),
                    Err(e) => Ok(tool_error(&e)),
                }
            }
            other => Err((-32601, format!("Method not found: {}", other))),
        };

        let id = id.unwrap();
        let out = match result {
            Ok(v) => json!({"jsonrpc": "2.0", "id": id, "result": v}),
            Err((code, msg)) => json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": msg}}),
        };
        writeln!(stdout, "{}", serde_json::to_string(&out)?)?;
        stdout.flush()?;
    }
    Ok(())
}
