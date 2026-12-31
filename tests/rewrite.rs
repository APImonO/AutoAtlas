//! Integration tests for the Auto Rewrite loop (`atlas rewrite`).
//!
//! Every agent here is a throw-away Node script written into a temp directory: it reads
//! the prompt from stdin (and records it), edits the workspace, then exits. Nothing in
//! this file calls a real LLM or a real coding-agent CLI. The fixtures are tiny repos
//! with a two-file JavaScript import cycle (`a.js` <-> `b.js`) that the gate blocks.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::Instant;

use autoatlas::analyze::analyze_repo;
use autoatlas::assess::assess_repo;
use autoatlas::config::load_config;
use autoatlas::policy::POLICY_REL;
use autoatlas::util::sha256_hex;
use serde_json::{json, Value};

// ---------------------------------------------------------------------------
// Fixtures, fake agents and CLI helpers
// ---------------------------------------------------------------------------

const A_JS: &str = "import { b } from './b.js';\nexport function a() { return b(); }\n";
const B_CYCLE_JS: &str = "import { a } from './a.js';\nexport function b() { return a(); }\n";
const B_FIXED_JS: &str = "export function b() { return 42; }\n";

fn write_file(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, content).unwrap();
}

fn write_config(root: &Path) {
    write_file(root, ".autoatlas/quality.yaml", "schemaVersion: \"0.2\"\nprofile: universal\n");
}

/// A tiny statically clean repo (no findings -> PASS).
fn clean_fixture() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    write_config(tmp.path());
    write_file(tmp.path(), "src/app.js", "export function add(a, b) { return a + b; }\n");
    tmp
}

/// A repo whose only blocker is a two-file import cycle: src/a.js <-> src/b.js.
fn cycle_fixture() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    write_config(tmp.path());
    write_file(tmp.path(), "src/a.js", A_JS);
    write_file(tmp.path(), "src/b.js", B_CYCLE_JS);
    tmp
}

/// A three-file import cycle (src/a.js -> src/b.js -> src/c.js -> src/a.js). The
/// generated fix prompt's scope contains all three files, so an agent can touch three
/// in-scope files without triggering a scope violation.
fn cycle3_fixture() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    write_config(tmp.path());
    write_file(tmp.path(), "src/a.js", "import { b } from './b.js';\nexport function a() { return b(); }\n");
    write_file(tmp.path(), "src/b.js", "import { c } from './c.js';\nexport function b() { return c(); }\n");
    write_file(tmp.path(), "src/c.js", "import { a } from './a.js';\nexport function c() { return a(); }\n");
    tmp
}

// --- structure-policy fixtures (R2a: `.autoatlas/structure-policy.yaml` is also protected) ---

const STRUCTURE_POLICY_YAML: &str = "schemaVersion: \"0.2\"\nforbidEdges:\n  - from: src/auth\n    to: src/billing\n    note: auth must not depend on billing\nallowEdges: []\nlockedContracts: []\n";
const AUTH_CLIENT_JS: &str = "import { invoice } from '../billing/invoice.js';\nexport function client() { return invoice(); }\n";
const AUTH_CLIENT_FIXED_JS: &str = "export function client() { return 1; }\n";
const INVOICE_JS: &str = "export function invoice() { return 1; }\n";

/// A JS repo where `src/auth/client.js` imports `src/billing/invoice.js`, plus a persisted
/// structure policy whose `forbidEdges` rule makes exactly that import a blocking finding
/// (`Forbidden edge violation`, rule `boundary`, file `src/auth/client.js`). The generated
/// fix prompt's SCOPE is therefore just `src/auth/client.js`; dropping the import fixes it.
/// No cycle, no unresolved import, no glob boundary: the policy rule is the only blocker.
fn structure_policy_fixture() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    write_config(tmp.path());
    write_file(tmp.path(), "src/auth/client.js", AUTH_CLIENT_JS);
    write_file(tmp.path(), "src/billing/invoice.js", INVOICE_JS);
    write_file(tmp.path(), POLICY_REL, STRUCTURE_POLICY_YAML);
    tmp
}

/// Same repo, but the forbid rule lives in `quality.yaml` and there is NO structure-policy
/// file yet. Creating a `structure-policy.yaml` with an allow edge for the pair would exempt
/// the forbid rule if the newly created file were trusted.
fn quality_forbid_fixture() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    write_file(
        tmp.path(),
        ".autoatlas/quality.yaml",
        "schemaVersion: \"0.2\"\nprofile: universal\narchitecture:\n  forbidEdges:\n    - from: src/auth\n      to: src/billing\n      note: forbid rule from quality.yaml\n",
    );
    write_file(tmp.path(), "src/auth/client.js", AUTH_CLIENT_JS);
    write_file(tmp.path(), "src/billing/invoice.js", INVOICE_JS);
    tmp
}

/// Write a fake agent script into `dir` and return its path.
///
/// The wrapper reads the whole prompt from stdin, stores it plus the ATLAS_* environment
/// and cwd under `<evidence>/`, counts invocations, then evaluates `body` (async, with
/// `fs`, `path`, `evidenceDir`, `attempt` and `input` in scope). The prompt handed to the
/// body is the raw stdin string.
fn agent_script(dir: &Path, body: &str) -> PathBuf {
    let name = format!("fake-agent-{}.js", std::process::id());
    let path = dir.join(name);
    let template = r#"
'use strict';
const fs = require('fs');
const path = require('path');
const evidenceDir = process.argv[2];
let input = '';
process.stdin.setEncoding('utf8');
process.stdin.on('data', (chunk) => { input += chunk; });
process.stdin.on('end', () => {
  fs.mkdirSync(evidenceDir, { recursive: true });
  const attempt = process.env.ATLAS_ATTEMPT || '0';
  fs.writeFileSync(path.join(evidenceDir, 'seen-prompt-' + attempt + '.md'), input);
  fs.writeFileSync(path.join(evidenceDir, 'seen-env-' + attempt + '.json'), JSON.stringify({
    runId: process.env.ATLAS_RUN_ID,
    attempt: process.env.ATLAS_ATTEMPT,
    promptFile: process.env.ATLAS_PROMPT_FILE,
    rewrite: process.env.ATLAS_REWRITE,
    cwd: process.cwd()
  }));
  const countFile = path.join(evidenceDir, 'invocations.txt');
  const count = fs.existsSync(countFile) ? parseInt(fs.readFileSync(countFile, 'utf8'), 10) : 0;
  fs.writeFileSync(countFile, String(count + 1));
  Promise.resolve().then(async () => {
__BODY__
  }).catch((err) => { console.error('FAKE_AGENT_FAILED', err && err.stack || err); process.exit(91); });
});
"#;
    fs::write(&path, template.replace("__BODY__", body)).unwrap();
    path
}

fn agent_cmd(script: &Path, evidence: &Path) -> String {
    format!("node \"{}\" \"{}\"", script.display(), evidence.display())
}

fn atlas_env(root: &Path, args: &[&str], envs: &[(&str, &str)]) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_atlas"));
    cmd.args(args).current_dir(root).env_remove("ATLAS_AGENT_CMD");
    for (k, v) in envs {
        cmd.env(k, v);
    }
    cmd.output().expect("run atlas binary")
}

fn atlas(root: &Path, args: &[&str]) -> Output {
    atlas_env(root, args, &[])
}

fn parse_json(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "stdout was not JSON: {}\n--- stdout ---\n{}\n--- stderr ---\n{}",
            e,
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

fn read_json(path: &Path) -> Value {
    let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {}", path.display(), e));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("parse {}: {}", path.display(), e))
}

fn run_dir(root: &Path, id: &str) -> PathBuf {
    root.join(".autoatlas").join("runs").join(id)
}

fn invocations(evidence: &Path) -> i32 {
    fs::read_to_string(evidence.join("invocations.txt"))
        .map(|s| s.trim().parse::<i32>().unwrap_or(-1))
        .unwrap_or(0)
}

fn stdout_of(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr_of(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn assert_exit(out: &Output, expected: i32, context: &str) {
    assert_eq!(
        out.status.code(),
        Some(expected),
        "{}: expected exit {}, got {:?}\n--- stdout ---\n{}\n--- stderr ---\n{}",
        context,
        expected,
        out.status.code(),
        stdout_of(out),
        stderr_of(out)
    );
}

// ---------------------------------------------------------------------------
// 1. already_green: no agent process at all
// ---------------------------------------------------------------------------

#[test]
fn already_green_does_not_invoke_agent_and_still_writes_run_record() {
    let repo = clean_fixture();
    let scripts = tempfile::tempdir().unwrap();
    let evidence = scripts.path().join("evidence");
    let script = agent_script(scripts.path(), "fs.writeFileSync(path.join(evidenceDir, 'invoked.txt'), 'yes');");
    let cmd = agent_cmd(&script, &evidence);

    let out = atlas(repo.path(), &["rewrite", ".", "--agent-cmd", &cmd, "--id", "green", "--json"]);
    assert_exit(&out, 0, "already green");
    let rec = parse_json(&out);
    assert_eq!(rec["runId"], "green");
    assert_eq!(rec["mode"], "isolated");
    assert_eq!(rec["status"], "already_green");
    assert_eq!(rec["exitCode"], 0);
    assert_eq!(rec["attempts"].as_array().unwrap().len(), 0);
    assert_eq!(rec["restored"], false);
    assert_eq!(rec["changedFiles"].as_array().unwrap().len(), 0);
    assert_eq!(rec["finalVerdict"], "PASS");
    assert_eq!(rec["finalBlocking"], 0);
    assert_eq!(rec["stopReason"], "already_green");
    // Trust-guard fields are always present, with safe defaults, even when no agent ran.
    assert_eq!(rec["allowOutOfScope"], false);
    assert_eq!(rec["scope"].as_array().unwrap().len(), 0);
    assert_eq!(rec["outOfScopeFiles"].as_array().unwrap().len(), 0);
    assert_eq!(rec["policyViolations"].as_array().unwrap().len(), 0);
    assert_eq!(rec["budget"]["maxTotalSeconds"], 1800.0);
    assert_eq!(rec["budget"]["maxChangedFiles"], 50);
    assert_eq!(rec["budget"]["exceeded"], false);
    assert_eq!(rec["budget"]["exceededBy"].as_array().unwrap().len(), 0);
    assert_eq!(rec["budget"]["observedChangedFiles"], 0);
    assert_eq!(rec["budget"]["elapsedMs"], rec["totalDurationMs"]);
    assert_eq!(rec["runDurationMs"], rec["totalDurationMs"]);
    assert!(rec["totalDurationMs"].as_u64().is_some());
    assert!(rec["startedAt"].as_str().is_some_and(|s| !s.is_empty()));
    assert!(rec["finishedAt"].as_str().is_some_and(|s| !s.is_empty()));
    assert!(!evidence.join("invoked.txt").exists(), "the agent process must never be started when already green");
    assert_eq!(invocations(&evidence), 0);

    let dir = run_dir(repo.path(), "green");
    let on_disk = read_json(&dir.join("run.json"));
    assert_eq!(on_disk, rec, "stdout with --json must be exactly the run.json document");
    let summary = fs::read_to_string(dir.join("summary.md")).expect("summary.md");
    assert!(summary.contains("already_green") && summary.contains("No agent attempt was run"), "summary: {}", summary);
    assert!(!dir.join("workspace").exists(), "no workspace copy is needed for an already-green repo");
    // Isolated preflight is read-only on the source project: no analysis/assessment artifacts.
    assert!(!repo.path().join(".autoatlas/project.map.json").exists());
    assert!(!repo.path().join(".autoatlas/assessment.json").exists());

    // --agent-cmd is optional when the gate is already green.
    let out2 = atlas(repo.path(), &["rewrite", ".", "--id", "green-no-cmd", "--json"]);
    assert_exit(&out2, 0, "already green without agent command");
    let rec2 = parse_json(&out2);
    assert_eq!(rec2["status"], "already_green");
    assert_eq!(rec2["agentCmd"], "");
    assert!(!evidence.join("invoked.txt").exists());
}

// ---------------------------------------------------------------------------
// 2. isolated success: prompt on stdin, workspace fixed, source untouched
// ---------------------------------------------------------------------------

#[test]
fn isolated_success_captures_prompt_log_and_leaves_source_unchanged() {
    let repo = cycle_fixture();
    let scripts = tempfile::tempdir().unwrap();
    let evidence = scripts.path().join("evidence");
    let body = r#"
    const b = path.join(process.cwd(), 'src', 'b.js');
    fs.writeFileSync(b, "export function b() { return 42; }\n");
    process.stdout.write('FAKE_STDOUT_MARKER ' + 'x'.repeat(5000) + ' END_STDOUT_MARKER\n');
    process.stderr.write('FAKE_STDERR_MARKER\n');
    process.exit(0);
"#;
    let script = agent_script(scripts.path(), body);
    let cmd = agent_cmd(&script, &evidence);

    let out = atlas(repo.path(), &["rewrite", ".", "--agent-cmd", &cmd, "--id", "iso-pass", "--json"]);
    assert_exit(&out, 0, "isolated success");
    let rec = parse_json(&out);
    assert_eq!(rec["runId"], "iso-pass");
    assert_eq!(rec["runDir"], ".autoatlas/runs/iso-pass");
    assert_eq!(rec["mode"], "isolated");
    assert_eq!(rec["status"], "passed");
    assert_eq!(rec["exitCode"], 0);
    assert_eq!(rec["restored"], false);
    assert_eq!(rec["stopReason"], "passed");
    assert_eq!(rec["changedFiles"], serde_json::json!(["src/b.js"]));
    assert_eq!(rec["fileChanges"], serde_json::json!([{ "path": "src/b.js", "status": "modified" }]));
    assert_eq!(rec["finalVerdict"], "PASS");
    assert_eq!(rec["finalBlocking"], 0);
    assert_eq!(rec["scope"], serde_json::json!(["src/a.js", "src/b.js"]));
    assert_eq!(rec["allowOutOfScope"], false);
    assert_eq!(rec["outOfScopeFiles"].as_array().unwrap().len(), 0);
    assert_eq!(rec["policyViolations"].as_array().unwrap().len(), 0);
    assert_eq!(rec["budget"]["exceeded"], false);
    assert_eq!(rec["budget"]["maxTotalSeconds"], 1800.0);
    assert_eq!(rec["budget"]["maxChangedFiles"], 50);
    assert_eq!(rec["budget"]["observedChangedFiles"], 1);
    assert_eq!(rec["totalDurationMs"], rec["budget"]["elapsedMs"]);
    assert_eq!(invocations(&evidence), 1);

    let attempts = rec["attempts"].as_array().unwrap();
    assert_eq!(attempts.len(), 1);
    let a = &attempts[0];
    assert_eq!(a["attempt"], 1);
    assert_eq!(a["scope"], serde_json::json!(["src/a.js", "src/b.js"]));
    assert_eq!(a["outOfScopeFiles"].as_array().unwrap().len(), 0);
    assert_eq!(a["policyViolations"].as_array().unwrap().len(), 0);
    assert_eq!(a["agentExitCode"], 0);
    assert_eq!(a["timedOut"], false);
    assert!(a["timeoutCause"].is_null());
    assert!(a["durationMs"].as_u64().is_some());
    assert_eq!(a["verdict"], "PASS");
    assert_eq!(a["blockingCount"], 0);
    assert_eq!(a["advisoryCount"], 0);
    assert_eq!(a["promptFile"], "attempt-01.prompt.md");
    assert_eq!(a["logFile"], "attempt-01.log");
    assert_eq!(a["promptSource"], "blockers");
    assert_eq!(a["outputTruncated"], true);
    let tail = a["outputTail"].as_str().unwrap();
    assert!(tail.chars().count() <= 4000, "outputTail must be bounded to 4000 chars, got {}", tail.chars().count());
    assert!(tail.contains("END_STDOUT_MARKER"), "tail: {}", tail);
    assert!(tail.contains("FAKE_STDERR_MARKER"), "tail: {}", tail);
    assert!(!tail.contains("FAKE_STDOUT_MARKER"), "the oldest output should have been trimmed from the tail");

    let dir = run_dir(repo.path(), "iso-pass");
    let workspace = dir.join("workspace");
    let on_disk = read_json(&dir.join("run.json"));
    assert_eq!(on_disk, rec, "stdout with --json must be exactly run.json");
    let summary = fs::read_to_string(dir.join("summary.md")).unwrap();
    assert!(summary.contains("passed") && summary.contains("src/b.js") && summary.contains("## Changed files"), "summary: {}", summary);

    // Prompt artifact: original fix prompt + runner execution contract.
    let prompt = fs::read_to_string(dir.join("attempt-01.prompt.md")).unwrap();
    assert!(prompt.contains("## ROLE"), "generated fix prompt should keep its ROLE section");
    assert!(prompt.contains("BLOCKERS:") && prompt.contains("[cycles]"), "prompt should carry the cycle blocker");
    assert!(prompt.contains("AUTO-REWRITE RUNNER CONTRACT"));
    assert!(prompt.contains("superseded for this run"));
    assert!(prompt.trim_end().ends_with("not by your exit code or your final message."));

    // The agent's stdin was byte-identical to attempt-01.prompt.md.
    let seen = fs::read_to_string(evidence.join("seen-prompt-1.md")).unwrap();
    assert_eq!(seen, prompt, "agent stdin must equal attempt-01.prompt.md");

    // Environment contract.
    let env = read_json(&evidence.join("seen-env-1.json"));
    assert_eq!(env["runId"], "iso-pass");
    assert_eq!(env["attempt"], "1");
    assert_eq!(env["rewrite"], "1");
    let env_prompt = PathBuf::from(env["promptFile"].as_str().unwrap());
    assert_eq!(env_prompt.canonicalize().unwrap(), dir.join("attempt-01.prompt.md").canonicalize().unwrap());
    assert!(fs::read_to_string(&env_prompt).unwrap().contains("AUTO-REWRITE RUNNER CONTRACT"));
    assert_eq!(PathBuf::from(env["cwd"].as_str().unwrap()).canonicalize().unwrap(), workspace.canonicalize().unwrap());

    // Full log (not truncated) captured both streams.
    let log = fs::read_to_string(dir.join("attempt-01.log")).unwrap();
    assert!(log.contains("FAKE_STDOUT_MARKER"), "log should keep the start of stdout");
    assert!(log.contains("FAKE_STDERR_MARKER"), "log should capture stderr too");
    assert!(log.contains("END_STDOUT_MARKER"));
    assert!(log.matches('x').count() >= 5000, "log should keep all 5000 x characters");

    // Source project untouched; only the run record exists under its .autoatlas.
    assert_eq!(fs::read_to_string(repo.path().join("src/a.js")).unwrap(), A_JS);
    assert_eq!(fs::read_to_string(repo.path().join("src/b.js")).unwrap(), B_CYCLE_JS);
    assert!(!repo.path().join(".autoatlas/project.map.json").exists());
    assert!(!repo.path().join(".autoatlas/assessment.json").exists());
    assert!(!repo.path().join(".autoatlas/passport.md").exists());
    assert!(!repo.path().join("src/b.js.bak").exists());

    // Workspace: fixed, has its own artifacts, and copied quality.yaml.
    assert_eq!(fs::read_to_string(workspace.join("src/a.js")).unwrap(), A_JS);
    assert_eq!(fs::read_to_string(workspace.join("src/b.js")).unwrap(), B_FIXED_JS);
    assert!(workspace.join(".autoatlas/quality.yaml").is_file(), "quality.yaml must be copied into the workspace");
    let assessed = read_json(&workspace.join(".autoatlas/assessment.json"));
    assert_eq!(assessed["verdict"], "PASS");
    assert_eq!(assessed["blockingCount"], 0);
}

// ---------------------------------------------------------------------------
// 3. retry: attempt 2 gets a fresh prompt built from the newest blockers
// ---------------------------------------------------------------------------

#[test]
fn retry_prompt_is_generated_from_the_latest_blockers() {
    let repo = cycle_fixture();
    let scripts = tempfile::tempdir().unwrap();
    let evidence = scripts.path().join("evidence");
    let body = r#"
    const b = path.join(process.cwd(), 'src', 'b.js');
    if (attempt === '1') {
      // Break the cycle but introduce a different blocker: an unresolved import.
      fs.writeFileSync(b, "import { missing } from './missing.js';\nexport function b() { return missing(); }\n");
      console.log('attempt 1 introduced an unresolved import');
    } else {
      fs.writeFileSync(b, "export function b() { return 42; }\n");
      console.log('attempt 2 fixed the reported blocker');
    }
"#;
    let script = agent_script(scripts.path(), body);
    let cmd = agent_cmd(&script, &evidence);

    let out = atlas(
        repo.path(),
        &["rewrite", ".", "--agent-cmd", &cmd, "--id", "retry", "--max-attempts", "3", "--json"],
    );
    assert_exit(&out, 0, "retry eventually passes");
    let rec = parse_json(&out);
    assert_eq!(rec["status"], "passed");
    assert_eq!(rec["exitCode"], 0);
    assert_eq!(invocations(&evidence), 2);
    let attempts = rec["attempts"].as_array().unwrap();
    assert_eq!(attempts.len(), 2, "must stop as soon as attempt 2 passes");
    assert_eq!(attempts[0]["attempt"], 1);
    assert_eq!(attempts[0]["verdict"], "BLOCKED");
    assert_eq!(attempts[0]["blockingCount"], 1);
    assert_eq!(attempts[0]["promptSource"], "blockers");
    assert_eq!(attempts[0]["agentExitCode"], 0);
    assert_eq!(attempts[1]["attempt"], 2);
    assert_eq!(attempts[1]["verdict"], "PASS");
    assert_eq!(attempts[1]["blockingCount"], 0);
    assert_eq!(attempts[1]["promptSource"], "feedback");
    assert_eq!(attempts[1]["promptFile"], "attempt-02.prompt.md");
    assert_eq!(rec["changedFiles"], serde_json::json!(["src/b.js"]));
    assert_eq!(rec["finalVerdict"], "PASS");
    // Scope is per attempt and cumulative edits stay inside the union of scopes granted.
    assert_eq!(attempts[0]["scope"], serde_json::json!(["src/a.js", "src/b.js"]));
    assert_eq!(attempts[1]["scope"], serde_json::json!(["src/b.js"]), "feedback prompt narrows SCOPE to the unresolvedImport file");
    assert_eq!(rec["scope"], serde_json::json!(["src/a.js", "src/b.js"]), "top-level scope is the union of attempt scopes");
    assert_eq!(rec["outOfScopeFiles"].as_array().unwrap().len(), 0, "the earlier a.js scope grant must not turn into a late violation");
    assert_eq!(rec["policyViolations"].as_array().unwrap().len(), 0);
    assert_eq!(rec["budget"]["observedChangedFiles"], 1);

    let dir = run_dir(repo.path(), "retry");
    let p1 = fs::read_to_string(dir.join("attempt-01.prompt.md")).unwrap();
    let p2 = fs::read_to_string(dir.join("attempt-02.prompt.md")).unwrap();
    assert!(p1.contains("[cycles]"), "first prompt should report the original cycle");
    assert!(!p1.contains("[unresolvedImport]"));
    assert!(p2.contains("[unresolvedImport]"), "second prompt must report the newest blocker");
    assert!(p2.contains("missing.js"), "feedback should point at the unresolved import");
    assert!(!p2.contains("[cycles]"), "the fixed cycle must not linger in the feedback prompt");
    assert!(p2.contains("AUTO-REWRITE RUNNER CONTRACT"));
    assert_eq!(fs::read_to_string(evidence.join("seen-prompt-1.md")).unwrap(), p1);
    assert_eq!(fs::read_to_string(evidence.join("seen-prompt-2.md")).unwrap(), p2);

    let l1 = fs::read_to_string(dir.join("attempt-01.log")).unwrap();
    let l2 = fs::read_to_string(dir.join("attempt-02.log")).unwrap();
    assert!(l1.contains("attempt 1 introduced an unresolved import"));
    assert!(l2.contains("attempt 2 fixed the reported blocker"));

    let summary = fs::read_to_string(dir.join("summary.md")).unwrap();
    assert!(summary.contains("| 1 | 0 | false |") && summary.contains("BLOCKED"), "summary: {}", summary);
    assert!(summary.contains("| 2 | 0 | false |") && summary.contains("PASS"), "summary: {}", summary);

    // Source untouched; workspace holds the final fix.
    assert_eq!(fs::read_to_string(repo.path().join("src/b.js")).unwrap(), B_CYCLE_JS);
    assert_eq!(fs::read_to_string(dir.join("workspace/src/b.js")).unwrap(), B_FIXED_JS);
}

// ---------------------------------------------------------------------------
// 4. --in-place success: edits are kept, backup is kept, agent command via env
// ---------------------------------------------------------------------------

#[test]
fn in_place_success_keeps_changes_and_uses_agent_cmd_env_fallback() {
    let repo = cycle_fixture();
    let scripts = tempfile::tempdir().unwrap();
    let evidence = scripts.path().join("evidence");
    let body = r#"
    const b = path.join(process.cwd(), 'src', 'b.js');
    fs.writeFileSync(b, "export function b() { return 42; }\n");
    console.log('IN_PLACE_AGENT_RAN');
"#;
    let script = agent_script(scripts.path(), body);
    let cmd = agent_cmd(&script, &evidence);

    // No --agent-cmd flag: the ATLAS_AGENT_CMD environment variable is the fallback.
    let out = atlas_env(
        repo.path(),
        &["rewrite", ".", "--in-place", "--id", "inplace-pass", "--max-attempts", "1", "--json"],
        &[("ATLAS_AGENT_CMD", cmd.as_str())],
    );
    assert_exit(&out, 0, "in-place success");
    let rec = parse_json(&out);
    assert_eq!(rec["status"], "passed");
    assert_eq!(rec["mode"], "in-place");
    assert_eq!(rec["exitCode"], 0);
    assert_eq!(rec["restored"], false);
    assert_eq!(rec["agentCmd"], cmd.as_str());
    assert_eq!(rec["changedFiles"], serde_json::json!(["src/b.js"]));
    assert_eq!(rec["fileChanges"], serde_json::json!([{ "path": "src/b.js", "status": "modified" }]));
    assert_eq!(rec["scope"], serde_json::json!(["src/a.js", "src/b.js"]));
    assert_eq!(rec["outOfScopeFiles"].as_array().unwrap().len(), 0);
    assert_eq!(rec["policyViolations"].as_array().unwrap().len(), 0);
    assert_eq!(rec["budget"]["exceeded"], false);
    assert_eq!(rec["budget"]["observedChangedFiles"], 1);
    assert_eq!(invocations(&evidence), 1);

    let env = read_json(&evidence.join("seen-env-1.json"));
    assert_eq!(env["runId"], "inplace-pass");
    assert_eq!(env["attempt"], "1");
    assert_eq!(env["rewrite"], "1");
    assert_eq!(
        PathBuf::from(env["cwd"].as_str().unwrap()).canonicalize().unwrap(),
        repo.path().canonicalize().unwrap()
    );

    let dir = run_dir(repo.path(), "inplace-pass");
    assert_eq!(fs::read_to_string(repo.path().join("src/b.js")).unwrap(), B_FIXED_JS, "in-place fix must stay");
    assert_eq!(fs::read_to_string(repo.path().join("src/a.js")).unwrap(), A_JS);
    assert_eq!(fs::read_to_string(dir.join("backup/src/b.js")).unwrap(), B_CYCLE_JS, "backup keeps the pre-run file");
    assert_eq!(fs::read_to_string(dir.join("backup/src/a.js")).unwrap(), A_JS);
    assert!(!dir.join("workspace").exists(), "in-place mode has no workspace copy");
    let assessed = read_json(&repo.path().join(".autoatlas/assessment.json"));
    assert_eq!(assessed["verdict"], "PASS");
    let summary = fs::read_to_string(dir.join("summary.md")).unwrap();
    assert!(summary.contains("in-place") && summary.contains("Restored from backup: no"));
}

// ---------------------------------------------------------------------------
// 5. --in-place exhausted (in-scope changes only): rollback restores files, keeps records
// ---------------------------------------------------------------------------

#[test]
fn in_place_exhausted_in_scope_changes_restore_original_files() {
    let repo = cycle_fixture();
    fs::create_dir_all(repo.path().join("empty-dir")).unwrap();
    let scripts = tempfile::tempdir().unwrap();
    let evidence = scripts.path().join("evidence");
    let body = r#"
    const root = process.cwd();
    const a = path.join(root, 'src', 'a.js');
    // In-scope only (the cycle scope is src/a.js + src/b.js):
    // 1. modify an existing scope file, 2. delete the other scope file,
    // 3. remove an originally-empty dir (directories are not part of changedFiles).
    fs.writeFileSync(a, '// agent changed a\n' + fs.readFileSync(a, 'utf8'));
    fs.unlinkSync(path.join(root, 'src', 'b.js'));
    fs.rmdirSync(path.join(root, 'empty-dir'));
    console.log('FAKE_AGENT_BROKE_THINGS');
"#;
    let script = agent_script(scripts.path(), body);
    let cmd = agent_cmd(&script, &evidence);

    let out = atlas(
        repo.path(),
        &["rewrite", ".", "--agent-cmd", &cmd, "--in-place", "--id", "inplace-fail", "--max-attempts", "1", "--json"],
    );
    assert_exit(&out, 1, "in-place failure is exhausted");
    let rec = parse_json(&out);
    assert_eq!(rec["status"], "exhausted", "in-scope edits that do not pass end as exhausted, not violation: {}", rec);
    assert_eq!(rec["mode"], "in-place");
    assert_eq!(rec["exitCode"], 1);
    assert_eq!(rec["restored"], true);
    assert_eq!(rec["changedFiles"].as_array().unwrap().len(), 0, "rollback must leave the source equal to the snapshot");
    assert_eq!(rec["fileChanges"].as_array().unwrap().len(), 0);
    assert_eq!(rec["finalVerdict"], "BLOCKED");
    assert!(rec["finalBlocking"].as_u64().unwrap() >= 1);
    assert_eq!(rec["stopReason"], "attempts_exhausted");
    assert_eq!(rec["outOfScopeFiles"].as_array().unwrap().len(), 0, "a.js and b.js are both inside the cycle scope");
    assert_eq!(rec["policyViolations"].as_array().unwrap().len(), 0);
    assert_eq!(rec["budget"]["exceeded"], false);
    let reverted: Vec<&str> = rec["revertedFiles"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
    for expected in ["src/a.js", "src/b.js"] {
        assert!(reverted.contains(&expected), "revertedFiles should list {}, got {:?}", expected, reverted);
    }
    assert_eq!(invocations(&evidence), 1);

    let attempts = rec["attempts"].as_array().unwrap();
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0]["verdict"], "BLOCKED");
    assert!(attempts[0]["blockingCount"].as_u64().unwrap() >= 1);
    assert_eq!(attempts[0]["promptSource"], "blockers");
    assert_eq!(attempts[0]["outOfScopeFiles"].as_array().unwrap().len(), 0);

    // Everything the agent touched is back to the original state.
    assert_eq!(fs::read_to_string(repo.path().join("src/a.js")).unwrap(), A_JS, "modified file restored");
    assert_eq!(fs::read_to_string(repo.path().join("src/b.js")).unwrap(), B_CYCLE_JS, "deleted file restored");
    assert!(repo.path().join("empty-dir").is_dir(), "originally-empty directory restored");
    assert!(repo.path().join("src").is_dir());

    // Records and backup survive the rollback.
    let dir = run_dir(repo.path(), "inplace-fail");
    assert!(dir.join("run.json").is_file());
    assert!(dir.join("summary.md").is_file());
    assert!(dir.join("backup/src/b.js").is_file());
    assert_eq!(fs::read_to_string(dir.join("backup/src/b.js")).unwrap(), B_CYCLE_JS);
    assert_eq!(fs::read_to_string(dir.join("attempt-01.prompt.md")).unwrap().contains("[cycles]"), true);
    let log = fs::read_to_string(dir.join("attempt-01.log")).unwrap();
    assert!(log.contains("FAKE_AGENT_BROKE_THINGS"));
    let summary = fs::read_to_string(dir.join("summary.md")).unwrap();
    assert!(summary.contains("Restored from backup: yes"), "summary: {}", summary);
    assert!(summary.contains("Files reverted by the in-place rollback"));
    assert!(summary.contains("src/b.js"));

    // The refreshed assessment artifacts describe the restored (still blocked) source.
    let assessed = read_json(&repo.path().join(".autoatlas/assessment.json"));
    assert_eq!(assessed["verdict"], "BLOCKED");
    let rules: Vec<&str> = assessed["findings"].as_array().unwrap().iter().filter_map(|f| f["ruleId"].as_str()).collect();
    assert!(rules.contains(&"cycles"), "post-restore assessment should report the original cycle again: {:?}", rules);
}

// ---------------------------------------------------------------------------
// 6. exit code is not the pass criterion; timeouts are recorded and bounded
// ---------------------------------------------------------------------------

#[test]
fn non_zero_agent_exit_is_still_verified_and_can_pass() {
    let repo = cycle_fixture();
    let scripts = tempfile::tempdir().unwrap();
    let evidence = scripts.path().join("evidence");
    let body = r#"
    fs.writeFileSync(path.join(process.cwd(), 'src', 'b.js'), "export function b() { return 42; }\n");
    console.error('AGENT_EXIT_NOISE_NONZERO');
    process.exit(7);
"#;
    let script = agent_script(scripts.path(), body);
    let cmd = agent_cmd(&script, &evidence);

    let out = atlas(repo.path(), &["rewrite", ".", "--agent-cmd", &cmd, "--id", "nonzero-pass", "--max-attempts", "1", "--json"]);
    assert_exit(&out, 0, "non-zero exit with a passing gate");
    let rec = parse_json(&out);
    assert_eq!(rec["status"], "passed");
    assert_eq!(rec["finalVerdict"], "PASS");
    let a = &rec["attempts"][0];
    assert_eq!(a["agentExitCode"], 7);
    assert_eq!(a["timedOut"], false);
    assert_eq!(a["verdict"], "PASS");
    let dir = run_dir(repo.path(), "nonzero-pass");
    assert!(fs::read_to_string(dir.join("attempt-01.log")).unwrap().contains("AGENT_EXIT_NOISE_NONZERO"));
    assert!(a["outputTail"].as_str().unwrap().contains("AGENT_EXIT_NOISE_NONZERO"));
}

#[test]
fn agent_that_never_fixes_exhausts_with_nonzero_exit() {
    let repo = cycle_fixture();
    let scripts = tempfile::tempdir().unwrap();
    let evidence = scripts.path().join("evidence");
    let body = r#"
    console.log('AGENT_COULD_NOT_FIX attempt=' + attempt);
    process.exit(5);
"#;
    let script = agent_script(scripts.path(), body);
    let cmd = agent_cmd(&script, &evidence);

    let out = atlas(repo.path(), &["rewrite", ".", "--agent-cmd", &cmd, "--id", "nofix", "--max-attempts", "2", "--json"]);
    assert_exit(&out, 1, "exhausted nonzero agent");
    let rec = parse_json(&out);
    assert_eq!(rec["status"], "exhausted");
    assert_eq!(rec["exitCode"], 1);
    assert_eq!(rec["stopReason"], "attempts_exhausted");
    assert_eq!(rec["finalVerdict"], "BLOCKED");
    assert_eq!(rec["restored"], false);
    assert_eq!(rec["changedFiles"].as_array().unwrap().len(), 0);
    let attempts = rec["attempts"].as_array().unwrap();
    assert_eq!(attempts.len(), 2);
    for (i, a) in attempts.iter().enumerate() {
        assert_eq!(a["attempt"], i + 1);
        assert_eq!(a["agentExitCode"], 5);
        assert_eq!(a["timedOut"], false);
        assert_eq!(a["verdict"], "BLOCKED");
        assert_eq!(a["blockingCount"], 1);
    }
    assert_eq!(attempts[0]["promptSource"], "blockers");
    assert_eq!(attempts[1]["promptSource"], "feedback");
    assert_eq!(invocations(&evidence), 2);
    let dir = run_dir(repo.path(), "nofix");
    let summary = fs::read_to_string(dir.join("summary.md")).unwrap();
    assert!(summary.contains("exhausted") && summary.contains("BLOCKED"), "summary: {}", summary);
    assert_eq!(fs::read_to_string(repo.path().join("src/b.js")).unwrap(), B_CYCLE_JS);
    assert!(!repo.path().join(".autoatlas/assessment.json").exists());
    // The feedback prompt on attempt 2 still reports the same cycle from the unchanged workspace.
    let p2 = fs::read_to_string(dir.join("attempt-02.prompt.md")).unwrap();
    assert!(p2.contains("[cycles]") && p2.contains("AUTO-REWRITE RUNNER CONTRACT"));
}

#[test]
fn timeout_kills_the_agent_marks_the_attempt_and_does_not_hang() {
    let repo = cycle_fixture();
    let scripts = tempfile::tempdir().unwrap();
    let evidence = scripts.path().join("evidence");
    let body = r#"
    console.log('AGENT_STARTED_SLEEPING');
    setTimeout(() => { console.log('AGENT_WOKE_UP_SHOULD_NOT_HAPPEN'); }, 60000);
"#;
    let script = agent_script(scripts.path(), body);
    let cmd = agent_cmd(&script, &evidence);

    let wall = Instant::now();
    let out = atlas(
        repo.path(),
        &["rewrite", ".", "--agent-cmd", &cmd, "--id", "timeout", "--max-attempts", "1", "--timeout-secs", "0.4", "--json"],
    );
    let elapsed = wall.elapsed();
    assert_exit(&out, 1, "timeout exhausted");
    assert!(elapsed.as_secs_f64() < 15.0, "timeout should abort a 60s agent quickly, took {:?}", elapsed);
    let rec = parse_json(&out);
    assert_eq!(rec["status"], "exhausted");
    assert_eq!(rec["exitCode"], 1);
    assert_eq!(rec["restored"], false);
    assert_eq!(rec["finalVerdict"], "BLOCKED");
    let attempts = rec["attempts"].as_array().unwrap();
    assert_eq!(attempts.len(), 1);
    let a = &attempts[0];
    assert_eq!(a["timedOut"], true);
    assert_eq!(a["timeoutCause"], "attempt", "a per-attempt timeout is not a total-budget exhaustion");
    assert_eq!(rec["budget"]["exceeded"], false);
    assert_eq!(rec["budget"]["exceededBy"].as_array().unwrap().len(), 0);
    assert!(a["agentExitCode"].is_null(), "timed-out attempt has no exit code, got {}", a["agentExitCode"]);
    assert!(a["durationMs"].as_u64().unwrap() >= 380, "duration should reflect the 0.4s timeout: {}", a["durationMs"]);
    assert!(a["durationMs"].as_u64().unwrap() < 15000, "timeout durationMs unexpectedly large: {}", a["durationMs"]);
    assert_eq!(a["verdict"], "BLOCKED");
    assert_eq!(a["blockingCount"], 1);
    assert_eq!(a["promptSource"], "blockers");
    assert_eq!(invocations(&evidence), 1);

    let dir = run_dir(repo.path(), "timeout");
    let log = fs::read_to_string(dir.join("attempt-01.log")).unwrap();
    assert!(log.contains("AGENT_STARTED_SLEEPING"), "log: {}", log);
    assert!(!log.contains("AGENT_WOKE_UP_SHOULD_NOT_HAPPEN"), "the sleeping agent must have been killed");
    assert!(a["outputTail"].as_str().unwrap().contains("AGENT_STARTED_SLEEPING"));
    // Original project untouched; workspace only received the attempt's artifacts.
    assert_eq!(fs::read_to_string(repo.path().join("src/b.js")).unwrap(), B_CYCLE_JS);
    assert_eq!(rec["changedFiles"].as_array().unwrap().len(), 0);
}

// ---------------------------------------------------------------------------
// 7. --task: first prompt is the pre-written task prompt; retries are feedback
// ---------------------------------------------------------------------------

#[test]
fn task_prompt_is_read_from_project_and_piped_to_the_agent() {
    let repo = cycle_fixture();
    let task_text = "# CUSTOM TASK CARD\n\nROLE: custom-role-marker\n\n## SCOPE (only these files may be modified)\n- src/b.js\n\n## TASK\nFix the cycle in src/b.js and mention CUSTOM-TASK-MARKER.\n";
    write_file(repo.path(), ".autoatlas/prompts/task-42.md", task_text);
    let scripts = tempfile::tempdir().unwrap();
    let evidence = scripts.path().join("evidence");
    let body = r#"
    fs.writeFileSync(path.join(process.cwd(), 'src', 'b.js'), "export function b() { return 42; }\n");
    console.log('agent saw custom marker: ' + input.includes('CUSTOM-TASK-MARKER'));
"#;
    let script = agent_script(scripts.path(), body);
    let cmd = agent_cmd(&script, &evidence);

    let out = atlas(
        repo.path(),
        &["rewrite", ".", "--agent-cmd", &cmd, "--task", "task-42", "--id", "task-prompt", "--max-attempts", "1", "--json"],
    );
    assert_exit(&out, 0, "task prompt run");
    let rec = parse_json(&out);
    assert_eq!(rec["status"], "passed");
    assert_eq!(rec["task"], "task-42");
    assert_eq!(rec["attempts"][0]["promptSource"], "task");
    assert_eq!(rec["scope"], serde_json::json!(["src/b.js"]), "task SCOPE section should be parsed as the allowed scope");
    assert_eq!(rec["attempts"][0]["scope"], serde_json::json!(["src/b.js"]));
    assert_eq!(rec["attempts"][0]["outOfScopeFiles"].as_array().unwrap().len(), 0);
    assert_eq!(rec["outOfScopeFiles"].as_array().unwrap().len(), 0);
    let dir = run_dir(repo.path(), "task-prompt");
    let prompt = fs::read_to_string(dir.join("attempt-01.prompt.md")).unwrap();
    assert!(prompt.starts_with(task_text.trim_end()), "the task prompt body must be preserved verbatim at the start");
    assert!(prompt.contains("ROLE: custom-role-marker"));
    assert!(prompt.contains("CUSTOM-TASK-MARKER"));
    assert!(prompt.contains("AUTO-REWRITE RUNNER CONTRACT"));
    assert!(!prompt.contains("BLOCKERS:"), "a --task prompt must replace the generated blocker fix prompt on attempt 1");
    let seen = fs::read_to_string(evidence.join("seen-prompt-1.md")).unwrap();
    assert_eq!(seen, prompt, "agent stdin must equal the saved task prompt plus the runner contract");
    assert!(fs::read_to_string(dir.join("attempt-01.log")).unwrap().contains("agent saw custom marker: true"));
    // The task prompt file in the project is left untouched.
    assert_eq!(fs::read_to_string(repo.path().join(".autoatlas/prompts/task-42.md")).unwrap(), task_text);

    // A missing task prompt is a precondition error: exit 2, no agent, no run directory.
    let out2 = atlas(repo.path(), &["rewrite", ".", "--agent-cmd", &cmd, "--task", "does-not-exist", "--id", "missing-task", "--json"]);
    assert_exit(&out2, 2, "missing task prompt");
    assert!(stderr_of(&out2).contains("task prompt not found"), "stderr: {}", stderr_of(&out2));
    assert!(!run_dir(repo.path(), "missing-task").exists(), "no run directory for a precondition failure");
    assert_eq!(invocations(&evidence), 1, "no extra agent invocation for the missing task prompt");
}

// ---------------------------------------------------------------------------
// 8. argument validation errors are exit 2 and leave no run behind
// ---------------------------------------------------------------------------

#[test]
fn invalid_arguments_exit_2_without_creating_a_run() {
    let repo = cycle_fixture();
    let scripts = tempfile::tempdir().unwrap();
    let evidence = scripts.path().join("evidence");
    let script = agent_script(scripts.path(), "process.exit(0);");
    let cmd = agent_cmd(&script, &evidence);

    let out = atlas(repo.path(), &["rewrite", ".", "--agent-cmd", &cmd, "--max-attempts", "0", "--id", "bad-zero", "--json"]);
    assert_exit(&out, 2, "max-attempts 0");
    assert!(stderr_of(&out).contains("--max-attempts"), "stderr: {}", stderr_of(&out));
    assert!(!run_dir(repo.path(), "bad-zero").exists());

    let out = atlas(repo.path(), &["rewrite", ".", "--agent-cmd", &cmd, "--timeout-secs", "0", "--id", "bad-timeout", "--json"]);
    assert_exit(&out, 2, "timeout 0");
    assert!(!run_dir(repo.path(), "bad-timeout").exists());

    let out = atlas(repo.path(), &["rewrite", ".", "--agent-cmd", &cmd, "--max-total-seconds=-1", "--id", "bad-budget", "--json"]);
    assert_exit(&out, 2, "negative total budget");
    assert!(stderr_of(&out).contains("--max-total-seconds"), "stderr: {}", stderr_of(&out));
    assert!(!run_dir(repo.path(), "bad-budget").exists());

    let out = atlas(repo.path(), &["rewrite", ".", "--agent-cmd", &cmd, "--id", "../escape", "--json"]);
    assert_exit(&out, 2, "unsafe run id");
    assert!(stderr_of(&out).contains("invalid run id"), "stderr: {}", stderr_of(&out));
    assert!(!repo.path().join(".autoatlas").join("escape").exists());

    // Missing agent command on a blocked repo is a precondition error too.
    let out = atlas(repo.path(), &["rewrite", ".", "--id", "no-agent", "--json"]);
    assert_exit(&out, 2, "missing agent command");
    assert!(stderr_of(&out).contains("--agent-cmd") || stderr_of(&out).contains("ATLAS_AGENT_CMD"), "stderr: {}", stderr_of(&out));
    assert!(!run_dir(repo.path(), "no-agent").exists());
    assert_eq!(invocations(&evidence), 0, "no agent should run for invalid invocations");
    assert_eq!(fs::read_to_string(repo.path().join("src/b.js")).unwrap(), B_CYCLE_JS);

    // An existing --id is never overwritten.
    let first = atlas(repo.path(), &["rewrite", ".", "--agent-cmd", &cmd, "--max-attempts", "1", "--id", "dup", "--json"]);
    assert_exit(&first, 1, "first run with id dup");
    let run_json_before = fs::read_to_string(run_dir(repo.path(), "dup").join("run.json")).unwrap();
    let second = atlas(repo.path(), &["rewrite", ".", "--agent-cmd", &cmd, "--max-attempts", "1", "--id", "dup", "--json"]);
    assert_exit(&second, 2, "reusing an existing run id");
    assert!(stderr_of(&second).contains("already exists"), "stderr: {}", stderr_of(&second));
    assert_eq!(fs::read_to_string(run_dir(repo.path(), "dup").join("run.json")).unwrap(), run_json_before, "existing run record must not change");
}

// ---------------------------------------------------------------------------
// 9. human (non-JSON) output is a readable summary and exit codes stay consistent
// ---------------------------------------------------------------------------

#[test]
fn human_output_is_a_readable_summary_with_same_exit_code() {
    let repo = cycle_fixture();
    let scripts = tempfile::tempdir().unwrap();
    let evidence = scripts.path().join("evidence");
    let script = agent_script(
        scripts.path(),
        r#"
    fs.writeFileSync(path.join(process.cwd(), 'src', 'b.js'), "export function b() { return 42; }\n");
"#,
    );
    let cmd = agent_cmd(&script, &evidence);

    let out = atlas(repo.path(), &["rewrite", ".", "--agent-cmd", &cmd, "--id", "human", "--max-attempts", "1"]);
    assert_exit(&out, 0, "human output success");
    let stdout = stdout_of(&out);
    assert!(stdout.contains("AutoAtlas Rewrite - human"), "stdout: {}", stdout);
    assert!(stdout.contains("status: passed (exit 0)"), "stdout: {}", stdout);
    assert!(stdout.contains("mode: isolated"), "stdout: {}", stdout);
    assert!(stdout.contains("M src/b.js"), "stdout: {}", stdout);
    assert!(stdout.contains("summary.md"), "stdout: {}", stdout);
    assert!(!stdout.trim_start().starts_with('{'), "human mode must not dump run.json on stdout");
}

// ---------------------------------------------------------------------------
// 10. baseline is copied into the workspace and --no-baseline turns it off
// ---------------------------------------------------------------------------

#[test]
fn baseline_is_copied_to_the_workspace_and_no_baseline_disables_it() {
    // Two independent cycles. The baseline hides the c<->d cycle; only a<->b blocks.
    let repo = cycle_fixture();
    write_file(repo.path(), "src/c.js", "import { d } from './d.js';\nexport function c() { return d(); }\n");
    write_file(repo.path(), "src/d.js", "import { c } from './c.js';\nexport function d() { return c(); }\n");

    let cfg = load_config(repo.path()).unwrap();
    let analysis = analyze_repo(repo.path(), &cfg, None).unwrap();
    let assessment = assess_repo(repo.path(), &analysis, &cfg, None, None).unwrap();
    assert_eq!(assessment.blocking_count, 2, "fixture should start with two blocking cycles");
    let hidden: Vec<String> = assessment
        .findings
        .iter()
        .filter(|f| f.rule_id == "cycles" && f.fingerprint.contains("c.js"))
        .map(|f| f.fingerprint.clone())
        .collect();
    assert_eq!(hidden.len(), 1, "expected one fingerprint for the c<->d cycle");
    write_file(
        repo.path(),
        ".autoatlas/baseline.json",
        &serde_json::to_string_pretty(&json!({ "schemaVersion": "0.2", "fingerprints": hidden })).unwrap(),
    );

    let scripts = tempfile::tempdir().unwrap();
    let evidence = scripts.path().join("evidence");
    let script = agent_script(
        scripts.path(),
        r#"
    fs.writeFileSync(path.join(process.cwd(), 'src', 'b.js'), "export function b() { return 42; }\n");
    console.log('fixed only the unbaselined a<->b cycle');
"#,
    );
    let cmd = agent_cmd(&script, &evidence);

    let out = atlas(
        repo.path(),
        &["rewrite", ".", "--agent-cmd", &cmd, "--id", "baseline-on", "--max-attempts", "1", "--json"],
    );
    assert_exit(&out, 0, "baseline hides the second cycle in the workspace");
    let rec = parse_json(&out);
    assert_eq!(rec["status"], "passed");
    assert_eq!(rec["baselineUsed"], true);
    assert_eq!(rec["finalVerdict"], "PASS_WITH_ADVISORY");
    assert_eq!(rec["finalBlocking"], 0);
    assert_eq!(rec["attempts"][0]["verdict"], "PASS_WITH_ADVISORY");
    assert_eq!(rec["changedFiles"], serde_json::json!(["src/b.js"]));
    let workspace = run_dir(repo.path(), "baseline-on").join("workspace");
    assert!(workspace.join(".autoatlas/baseline.json").is_file(), "baseline.json must be copied into the workspace");
    let assessed = read_json(&workspace.join(".autoatlas/assessment.json"));
    assert_eq!(assessed["verdict"], "PASS_WITH_ADVISORY");
    assert_eq!(assessed["provenance"]["baselineUsed"], true);
    assert_eq!(assessed["blockingCount"], 0);
    // The source project was not changed by this isolated run.
    assert_eq!(fs::read_to_string(repo.path().join("src/b.js")).unwrap(), B_CYCLE_JS);

    // --no-baseline: after the same fix the still-present c<->d cycle blocks verification.
    let out2 = atlas(
        repo.path(),
        &["rewrite", ".", "--agent-cmd", &cmd, "--id", "baseline-off", "--max-attempts", "1", "--no-baseline", "--json"],
    );
    assert_exit(&out2, 1, "--no-baseline must expose the baselined cycle during verification");
    let rec2 = parse_json(&out2);
    assert_eq!(rec2["status"], "exhausted");
    assert_eq!(rec2["baselineUsed"], false);
    assert_eq!(rec2["finalVerdict"], "BLOCKED");
    assert_eq!(rec2["finalBlocking"], 1);
    assert_eq!(rec2["attempts"][0]["blockingCount"], 1);
    let assessed2 = read_json(&run_dir(repo.path(), "baseline-off").join("workspace/.autoatlas/assessment.json"));
    assert_eq!(assessed2["blockingCount"], 1);
    assert_eq!(assessed2["provenance"]["baselineUsed"], false);
    let rules: Vec<&str> = assessed2["findings"].as_array().unwrap().iter().filter_map(|f| f["ruleId"].as_str()).collect();
    assert_eq!(rules, vec!["cycles"], "only the remaining c<->d cycle should block: {:?}", rules);
}

// ---------------------------------------------------------------------------
// 11. --run-commands is forwarded to post-agent verification
// ---------------------------------------------------------------------------

#[test]
fn run_commands_flag_is_forwarded_to_verification() {
    let repo = cycle_fixture();
    write_file(
        repo.path(),
        ".autoatlas/quality.yaml",
        "schemaVersion: \"0.2\"\nprofile: universal\ncommands:\n  - id: always-red\n    command: 'node -e \"process.exit(1)\"'\n    required: true\n    timeoutSecs: 20\n",
    );
    let scripts = tempfile::tempdir().unwrap();
    let evidence = scripts.path().join("evidence");
    let script = agent_script(
        scripts.path(),
        r#"
    fs.writeFileSync(path.join(process.cwd(), 'src', 'b.js'), "export function b() { return 42; }\n");
    console.log('static cycle fixed, configured command left red');
"#,
    );
    let cmd = agent_cmd(&script, &evidence);

    let out = atlas(
        repo.path(),
        &["rewrite", ".", "--agent-cmd", &cmd, "--id", "run-cmds", "--max-attempts", "1", "--run-commands", "--json"],
    );
    assert_exit(&out, 1, "a failing configured command must keep the gate blocked");
    let rec = parse_json(&out);
    assert_eq!(rec["status"], "exhausted");
    assert_eq!(rec["runCommands"], true);
    assert_eq!(rec["finalVerdict"], "BLOCKED");
    assert_eq!(rec["finalBlocking"], 1, "only the configured command should block after the static fix");
    assert_eq!(rec["attempts"][0]["blockingCount"], 1);
    assert_eq!(rec["changedFiles"], serde_json::json!(["src/b.js"]));

    let workspace = run_dir(repo.path(), "run-cmds").join("workspace");
    let assessed = read_json(&workspace.join(".autoatlas/assessment.json"));
    assert_eq!(assessed["verdict"], "BLOCKED");
    let checks = assessed["executedChecks"].as_array().expect("executedChecks must be present");
    assert_eq!(checks.len(), 1, "--run-commands should have executed the configured command in the workspace");
    assert_eq!(checks[0]["id"], "always-red");
    assert_eq!(checks[0]["status"], "fail");
    assert_eq!(checks[0]["required"], true);
}

// ---------------------------------------------------------------------------
// 12. UNKNOWN with no blockers: no prompt can be generated -> exhausted, no agent
// ---------------------------------------------------------------------------

#[test]
fn unknown_without_blockers_stops_without_invoking_the_agent() {
    let repo = tempfile::tempdir().unwrap();
    write_config(repo.path());
    write_file(repo.path(), "notes.txt", "no source files here\n");
    let scripts = tempfile::tempdir().unwrap();
    let evidence = scripts.path().join("evidence");
    let script = agent_script(scripts.path(), "fs.writeFileSync(path.join(evidenceDir, 'invoked.txt'), 'yes');");
    let cmd = agent_cmd(&script, &evidence);

    let out = atlas(repo.path(), &["rewrite", ".", "--agent-cmd", &cmd, "--id", "unknown", "--json"]);
    assert_exit(&out, 1, "UNKNOWN without blockers cannot produce a fix prompt");
    let rec = parse_json(&out);
    assert_eq!(rec["status"], "exhausted");
    assert_eq!(rec["exitCode"], 1);
    assert_eq!(rec["stopReason"], "no_fix_prompt");
    assert_eq!(rec["finalVerdict"], "UNKNOWN");
    assert_eq!(rec["finalBlocking"], 0);
    assert_eq!(rec["attempts"].as_array().unwrap().len(), 0);
    assert_eq!(invocations(&evidence), 0, "the agent must not run when no prompt could be built");
    assert!(!evidence.join("invoked.txt").exists());
    assert_eq!(rec["changedFiles"].as_array().unwrap().len(), 0);
    let dir = run_dir(repo.path(), "unknown");
    assert!(dir.join("run.json").is_file() && dir.join("summary.md").is_file());
    let warnings = rec["warnings"].as_array().unwrap();
    assert!(!warnings.is_empty(), "the skipped attempt should be explained in warnings");
    assert!(warnings[0].as_str().unwrap().contains("no fix prompt"));
    let summary = fs::read_to_string(dir.join("summary.md")).unwrap();
    assert!(summary.contains("exhausted") && summary.contains("no_fix_prompt"), "summary: {}", summary);
    assert!(!repo.path().join(".autoatlas/assessment.json").exists(), "isolated stop must not write artifacts into the source");
}

// ===========================================================================
// R1 Trusted Rewrite guards: policy/baseline integrity, SCOPE, budgets
// ===========================================================================

// ---------------------------------------------------------------------------
// 13. policy tamper: switching the cycles gate off in the workspace is a violation
// ---------------------------------------------------------------------------

#[test]
fn policy_tamper_quality_yaml_fails_closed_even_when_tampered_gate_would_pass() {
    let repo = cycle_fixture();
    let original_config = fs::read_to_string(repo.path().join(".autoatlas/quality.yaml")).unwrap();
    let scripts = tempfile::tempdir().unwrap();
    let evidence = scripts.path().join("evidence");
    // The agent does NOT fix the cycle. It only rewrites the workspace policy so that
    // the cycles gate is off, which would make the tampered-config assessment PASS.
    let body = r#"
    fs.writeFileSync(path.join(process.cwd(), '.autoatlas', 'quality.yaml'),
      'schemaVersion: "0.2"\nprofile: universal\ngates:\n  cycles: off\n');
    console.log('TAMPERED_QUALITY_YAML');
"#;
    let script = agent_script(scripts.path(), body);
    let cmd = agent_cmd(&script, &evidence);

    let out = atlas(
        repo.path(),
        &["rewrite", ".", "--agent-cmd", &cmd, "--id", "tamper-policy", "--max-attempts", "1", "--json"],
    );
    assert_exit(&out, 1, "policy tamper must fail closed with exit 1");
    let rec = parse_json(&out);
    assert_eq!(rec["status"], "violation", "record: {}", rec);
    assert_eq!(rec["exitCode"], 1);
    assert_eq!(rec["restored"], false, "isolated runs keep the tampered workspace as evidence");
    assert_eq!(rec["policyViolations"], json!([".autoatlas/quality.yaml"]));
    assert_eq!(rec["outOfScopeFiles"], json!([".autoatlas/quality.yaml"]));
    assert_eq!(rec["changedFiles"], json!([".autoatlas/quality.yaml"]));
    assert_eq!(rec["allowOutOfScope"], false);
    assert_eq!(rec["stopReason"], "policy_tamper+scope_violation");
    assert_eq!(rec["finalVerdict"], "BLOCKED", "the trusted policy still sees the unfixed cycle");
    assert_eq!(rec["finalBlocking"], 1);
    assert_eq!(rec["budget"]["exceeded"], false);
    let attempts = rec["attempts"].as_array().unwrap();
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0]["verdict"], "BLOCKED");
    assert_eq!(attempts[0]["blockingCount"], 1);
    assert_eq!(attempts[0]["policyViolations"], json!([".autoatlas/quality.yaml"]));
    assert_eq!(attempts[0]["outOfScopeFiles"], json!([".autoatlas/quality.yaml"]));
    assert_eq!(attempts[0]["scope"], json!(["src/a.js", "src/b.js"]));
    assert_eq!(invocations(&evidence), 1);

    let dir = run_dir(repo.path(), "tamper-policy");
    let workspace = dir.join("workspace");
    // The tampered file stays on disk as evidence, but the assessment artifact was produced
    // with the trusted in-memory policy, not with `cycles: off`.
    assert!(fs::read_to_string(workspace.join(".autoatlas/quality.yaml")).unwrap().contains("cycles: off"));
    let assessed = read_json(&workspace.join(".autoatlas/assessment.json"));
    assert_eq!(assessed["verdict"], "BLOCKED");
    assert_eq!(assessed["blockingCount"], 1);
    let rules: Vec<&str> = assessed["findings"].as_array().unwrap().iter().filter_map(|f| f["ruleId"].as_str()).collect();
    assert!(rules.contains(&"cycles"), "trusted assessment should report the cycle, got {:?}", rules);
    // Isolated source policy is untouched.
    assert_eq!(fs::read_to_string(repo.path().join(".autoatlas/quality.yaml")).unwrap(), original_config);
    let log = fs::read_to_string(dir.join("attempt-01.log")).unwrap();
    assert!(log.contains("TAMPERED_QUALITY_YAML"));
    let summary = fs::read_to_string(dir.join("summary.md")).unwrap();
    assert!(summary.contains("Status: **violation** (exit 1)"), "summary: {}", summary);
    assert!(summary.contains("Acceptance: **NOT ACCEPTED**"));
    assert!(!summary.contains("Status: **passed**"), "summary must never claim passed for a violation");
    assert!(summary.contains("Policy / baseline integrity | **VIOLATION**"));
    assert!(summary.contains("SCOPE enforcement | **VIOLATION**"));
    assert!(summary.contains("policy_tamper+scope_violation"));
    assert!(summary.contains("Gate verdict (not accepted; see status above): **BLOCKED**"));

    // No escape hatch for policy tampering: --allow-out-of-scope tolerates the SCOPE
    // side of the same edit but the run is still a violation because of policy_tamper.
    let out_allow = atlas(
        repo.path(),
        &[
            "rewrite", ".", "--agent-cmd", &cmd, "--id", "tamper-policy-allow", "--max-attempts", "1", "--allow-out-of-scope",
            "--json",
        ],
    );
    assert_exit(&out_allow, 1, "policy tamper stays fatal under --allow-out-of-scope");
    let rec_allow = parse_json(&out_allow);
    assert_eq!(rec_allow["status"], "violation", "record: {}", rec_allow);
    assert_eq!(rec_allow["allowOutOfScope"], true);
    assert_eq!(rec_allow["policyViolations"], json!([".autoatlas/quality.yaml"]));
    assert_eq!(rec_allow["outOfScopeFiles"], json!([".autoatlas/quality.yaml"]), "tolerated scope file is still recorded");
    assert_eq!(rec_allow["stopReason"], "policy_tamper", "only the policy reason remains when scope is tolerated");
    assert_eq!(rec_allow["finalVerdict"], "BLOCKED");
    assert_eq!(rec_allow["attempts"][0]["policyViolations"], json!([".autoatlas/quality.yaml"]));
    let summary_allow = fs::read_to_string(run_dir(repo.path(), "tamper-policy-allow").join("summary.md")).unwrap();
    assert!(summary_allow.contains("Status: **violation** (exit 1)"));
    assert!(!summary_allow.contains("Status: **passed**"));
}

// ---------------------------------------------------------------------------
// 14. baseline tamper: modifying OR deleting baseline.json is a violation
// ---------------------------------------------------------------------------

#[test]
fn baseline_tamper_modify_or_delete_fails_closed() {
    let repo = cycle_fixture();
    // An (empty) baseline is present so its existence/content is part of the trusted state.
    let baseline_text = "{\n  \"schemaVersion\": \"0.2\",\n  \"fingerprints\": []\n}\n";
    write_file(repo.path(), ".autoatlas/baseline.json", baseline_text);

    // ---- (a) modify baseline.json, while also fixing the cycle so the trusted gate passes ----
    let scripts = tempfile::tempdir().unwrap();
    let evidence = scripts.path().join("evidence");
    let body = r#"
    fs.writeFileSync(path.join(process.cwd(), 'src', 'b.js'), "export function b() { return 42; }\n");
    fs.writeFileSync(path.join(process.cwd(), '.autoatlas', 'baseline.json'),
      JSON.stringify({ schemaVersion: '0.2', fingerprints: ['fake-fingerprint'] }) + '\n');
    console.log('TAMPERED_BASELINE_MODIFIED');
"#;
    let script = agent_script(scripts.path(), body);
    let cmd = agent_cmd(&script, &evidence);
    let out = atlas(
        repo.path(),
        &["rewrite", ".", "--agent-cmd", &cmd, "--id", "tamper-baseline-mod", "--max-attempts", "1", "--json"],
    );
    assert_exit(&out, 1, "modified baseline must fail closed");
    let rec = parse_json(&out);
    assert_eq!(rec["status"], "violation", "record: {}", rec);
    assert_eq!(rec["exitCode"], 1);
    assert_eq!(rec["restored"], false);
    assert_eq!(rec["policyViolations"], json!([".autoatlas/baseline.json"]));
    assert_eq!(rec["outOfScopeFiles"], json!([".autoatlas/baseline.json"]));
    assert_eq!(rec["changedFiles"], json!([".autoatlas/baseline.json", "src/b.js"]));
    assert_eq!(rec["stopReason"], "policy_tamper+scope_violation");
    // The fix itself passes the trusted gate, yet the run is a violation: the guard is decisive.
    assert_eq!(rec["finalVerdict"], "PASS");
    assert_eq!(rec["finalBlocking"], 0);
    assert_eq!(rec["attempts"][0]["verdict"], "PASS");
    assert_eq!(rec["attempts"][0]["policyViolations"], json!([".autoatlas/baseline.json"]));
    assert_eq!(rec["attempts"][0]["outOfScopeFiles"], json!([".autoatlas/baseline.json"]));
    let workspace = run_dir(repo.path(), "tamper-baseline-mod").join("workspace");
    assert!(fs::read_to_string(workspace.join(".autoatlas/baseline.json")).unwrap().contains("fake-fingerprint"));
    assert_eq!(fs::read_to_string(repo.path().join(".autoatlas/baseline.json")).unwrap(), baseline_text, "source baseline untouched");
    let summary = fs::read_to_string(run_dir(repo.path(), "tamper-baseline-mod").join("summary.md")).unwrap();
    assert!(summary.contains("Status: **violation** (exit 1)"));
    assert!(!summary.contains("Status: **passed**"));
    assert!(summary.contains("Policy / baseline integrity | **VIOLATION**"));
    assert!(summary.contains("`.autoatlas/baseline.json`"));

    // ---- (b) delete baseline.json, while also fixing the cycle ----
    let scripts2 = tempfile::tempdir().unwrap();
    let evidence2 = scripts2.path().join("evidence");
    let body2 = r#"
    fs.writeFileSync(path.join(process.cwd(), 'src', 'b.js'), "export function b() { return 42; }\n");
    fs.unlinkSync(path.join(process.cwd(), '.autoatlas', 'baseline.json'));
    console.log('TAMPERED_BASELINE_DELETED');
"#;
    let script2 = agent_script(scripts2.path(), body2);
    let cmd2 = agent_cmd(&script2, &evidence2);
    let out2 = atlas(
        repo.path(),
        &["rewrite", ".", "--agent-cmd", &cmd2, "--id", "tamper-baseline-del", "--max-attempts", "1", "--json"],
    );
    assert_exit(&out2, 1, "deleted baseline must fail closed");
    let rec2 = parse_json(&out2);
    assert_eq!(rec2["status"], "violation", "record: {}", rec2);
    assert_eq!(rec2["exitCode"], 1);
    assert_eq!(rec2["policyViolations"], json!([".autoatlas/baseline.json"]));
    assert_eq!(rec2["outOfScopeFiles"], json!([".autoatlas/baseline.json"]));
    let changes = rec2["fileChanges"].as_array().unwrap();
    assert!(changes.iter().any(|c| c["path"] == ".autoatlas/baseline.json" && c["status"] == "deleted"), "fileChanges: {:?}", changes);
    assert_eq!(rec2["changedFiles"], json!([".autoatlas/baseline.json", "src/b.js"]));
    assert_eq!(rec2["stopReason"], "policy_tamper+scope_violation");
    assert_eq!(rec2["finalVerdict"], "PASS");
    assert_eq!(rec2["attempts"][0]["policyViolations"], json!([".autoatlas/baseline.json"]));
    let workspace2 = run_dir(repo.path(), "tamper-baseline-del").join("workspace");
    assert!(!workspace2.join(".autoatlas/baseline.json").exists(), "deleted workspace baseline is kept as evidence");
    assert_eq!(fs::read_to_string(repo.path().join(".autoatlas/baseline.json")).unwrap(), baseline_text, "source baseline untouched");
    let log2 = fs::read_to_string(run_dir(repo.path(), "tamper-baseline-del").join("attempt-01.log")).unwrap();
    assert!(log2.contains("TAMPERED_BASELINE_DELETED"));
}

// ---------------------------------------------------------------------------
// 15. out-of-scope changes: violation by default, tolerated+warned with the explicit flag
// ---------------------------------------------------------------------------

#[test]
fn out_of_scope_changes_are_violation_unless_explicitly_allowed() {
    let repo = cycle_fixture();
    write_file(repo.path(), "README.md", "# demo repo\n");
    let scripts = tempfile::tempdir().unwrap();
    let evidence = scripts.path().join("evidence");
    let body = r#"
    fs.writeFileSync(path.join(process.cwd(), 'src', 'b.js'), "export function b() { return 42; }\n");
    fs.appendFileSync(path.join(process.cwd(), 'README.md'), 'agent notes\n');
    fs.mkdirSync(path.join(process.cwd(), 'notes'), { recursive: true });
    fs.writeFileSync(path.join(process.cwd(), 'notes', 'outside.txt'), 'out of scope\n');
    console.log('FIXED_PLUS_OUT_OF_SCOPE');
"#;
    let script = agent_script(scripts.path(), body);
    let cmd = agent_cmd(&script, &evidence);

    // Default: the in-scope fix makes the gate PASS, but the extra files fail the run closed.
    let out = atlas(
        repo.path(),
        &["rewrite", ".", "--agent-cmd", &cmd, "--id", "scope-deny", "--max-attempts", "1", "--json"],
    );
    assert_exit(&out, 1, "out-of-scope changes are a violation by default");
    let rec = parse_json(&out);
    assert_eq!(rec["status"], "violation", "record: {}", rec);
    assert_eq!(rec["exitCode"], 1);
    assert_eq!(rec["restored"], false);
    assert_eq!(rec["allowOutOfScope"], false);
    assert_eq!(rec["policyViolations"].as_array().unwrap().len(), 0);
    assert_eq!(rec["outOfScopeFiles"], json!(["README.md", "notes/outside.txt"]));
    assert_eq!(rec["changedFiles"], json!(["README.md", "notes/outside.txt", "src/b.js"]));
    assert_eq!(rec["fileChanges"].as_array().unwrap().len(), 3);
    assert_eq!(rec["stopReason"], "scope_violation");
    assert_eq!(rec["finalVerdict"], "PASS", "the gate passed thanks to the in-scope fix, but the run is not accepted");
    assert_eq!(rec["finalBlocking"], 0);
    assert_eq!(rec["budget"]["exceeded"], false);
    let attempts = rec["attempts"].as_array().unwrap();
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0]["scope"], json!(["src/a.js", "src/b.js"]));
    assert_eq!(attempts[0]["outOfScopeFiles"], json!(["README.md", "notes/outside.txt"]));
    assert_eq!(attempts[0]["verdict"], "PASS");
    let dir = run_dir(repo.path(), "scope-deny");
    assert!(dir.join("workspace/notes/outside.txt").is_file(), "the rejected workspace is kept for auditing");
    assert!(dir.join("workspace/README.md").is_file());
    let summary = fs::read_to_string(dir.join("summary.md")).unwrap();
    assert!(summary.contains("Status: **violation** (exit 1)"));
    assert!(summary.contains("Acceptance: **NOT ACCEPTED**"));
    assert!(!summary.contains("Status: **passed**"));
    assert!(summary.contains("SCOPE enforcement | **VIOLATION**"));
    assert!(summary.contains("README.md") && summary.contains("notes/outside.txt"));
    // Source is unchanged in isolated mode.
    assert_eq!(fs::read_to_string(repo.path().join("README.md")).unwrap(), "# demo repo\n");
    assert!(!repo.path().join("notes").exists());
    assert_eq!(fs::read_to_string(repo.path().join("src/b.js")).unwrap(), B_CYCLE_JS);

    // Explicit escape hatch: same changes pass, recorded as tolerated warnings.
    let out2 = atlas(
        repo.path(),
        &[
            "rewrite", ".", "--agent-cmd", &cmd, "--id", "scope-allow", "--max-attempts", "1", "--allow-out-of-scope", "--json",
        ],
    );
    assert_exit(&out2, 0, "--allow-out-of-scope tolerates scope escapes");
    let rec2 = parse_json(&out2);
    assert_eq!(rec2["status"], "passed", "record: {}", rec2);
    assert_eq!(rec2["exitCode"], 0);
    assert_eq!(rec2["allowOutOfScope"], true);
    assert_eq!(rec2["stopReason"], "passed");
    assert_eq!(rec2["outOfScopeFiles"], json!(["README.md", "notes/outside.txt"]), "tolerated files are still recorded");
    assert_eq!(rec2["changedFiles"], json!(["README.md", "notes/outside.txt", "src/b.js"]));
    assert_eq!(rec2["policyViolations"].as_array().unwrap().len(), 0);
    assert_eq!(rec2["attempts"][0]["outOfScopeFiles"], json!(["README.md", "notes/outside.txt"]));
    let warnings = rec2["warnings"].as_array().unwrap();
    assert!(
        warnings.iter().any(|w| w.as_str().unwrap().contains("--allow-out-of-scope") && w.as_str().unwrap().contains("README.md")),
        "warnings should record the tolerated out-of-scope files: {:?}",
        warnings
    );
    let summary2 = fs::read_to_string(run_dir(repo.path(), "scope-allow").join("summary.md")).unwrap();
    assert!(summary2.contains("Status: **passed** (exit 0)"));
    assert!(summary2.contains("tolerated by `--allow-out-of-scope`"));
    assert!(summary2.contains("Allow out-of-scope (`--allow-out-of-scope`): yes"));
    assert_eq!(invocations(&evidence), 2);
}

// ---------------------------------------------------------------------------
// 16. --task SCOPE parsing and enforcement (including a task prompt without SCOPE)
// ---------------------------------------------------------------------------

#[test]
fn task_scope_is_parsed_from_prompt_and_enforced() {
    let repo = cycle_fixture();
    let scoped = "# TASK SCOPED\n\n## SCOPE (only these files may be modified)\n- `src/b.js`\n\n## TASK\nBreak the cycle without touching anything outside SCOPE.\n";
    let no_scope = "# TASK NO SCOPE\n\nNO-SCOPE-MARKER\n\nFix the cycle.\n";
    write_file(repo.path(), ".autoatlas/prompts/task-scoped.md", scoped);
    write_file(repo.path(), ".autoatlas/prompts/task-noscope.md", no_scope);
    let scripts = tempfile::tempdir().unwrap();
    let evidence = scripts.path().join("evidence");
    let body = r#"
    if (input.includes('NO-SCOPE-MARKER')) {
      fs.writeFileSync(path.join(process.cwd(), 'src', 'b.js'), "export function b() { return 42; }\n");
    } else {
      // A legitimate fix, but it edits src/a.js which the task prompt's SCOPE does not allow.
      fs.writeFileSync(path.join(process.cwd(), 'src', 'a.js'), "export function a() { return 1; }\n");
    }
    console.log('TASK_SCOPE_AGENT_RAN attempt=' + attempt);
"#;
    let script = agent_script(scripts.path(), body);
    let cmd = agent_cmd(&script, &evidence);

    let out = atlas(
        repo.path(),
        &["rewrite", ".", "--agent-cmd", &cmd, "--task", "task-scoped", "--id", "task-scope", "--max-attempts", "1", "--json"],
    );
    assert_exit(&out, 1, "fixing outside the task SCOPE is a violation");
    let rec = parse_json(&out);
    assert_eq!(rec["status"], "violation", "record: {}", rec);
    assert_eq!(rec["exitCode"], 1);
    assert_eq!(rec["scope"], json!(["src/b.js"]), "SCOPE should be parsed from the task prompt, including a backticked bullet");
    assert_eq!(rec["attempts"][0]["scope"], json!(["src/b.js"]));
    assert_eq!(rec["outOfScopeFiles"], json!(["src/a.js"]));
    assert_eq!(rec["attempts"][0]["outOfScopeFiles"], json!(["src/a.js"]));
    assert_eq!(rec["changedFiles"], json!(["src/a.js"]));
    assert_eq!(rec["policyViolations"].as_array().unwrap().len(), 0);
    assert_eq!(rec["stopReason"], "scope_violation");
    assert_eq!(rec["finalVerdict"], "PASS", "the edit would pass the gate, but it is outside the task SCOPE");
    assert_eq!(rec["finalBlocking"], 0);
    let summary = fs::read_to_string(run_dir(repo.path(), "task-scope").join("summary.md")).unwrap();
    assert!(summary.contains("Status: **violation** (exit 1)") && summary.contains("SCOPE enforcement | **VIOLATION**"));
    assert_eq!(fs::read_to_string(repo.path().join("src/a.js")).unwrap(), A_JS);

    // No SCOPE section -> empty allowed scope -> any change is out of scope (fail closed).
    let out2 = atlas(
        repo.path(),
        &["rewrite", ".", "--agent-cmd", &cmd, "--task", "task-noscope", "--id", "task-noscope", "--max-attempts", "1", "--json"],
    );
    assert_exit(&out2, 1, "a task prompt without SCOPE allows no edits");
    let rec2 = parse_json(&out2);
    assert_eq!(rec2["status"], "violation", "record: {}", rec2);
    assert_eq!(rec2["scope"].as_array().unwrap().len(), 0);
    assert_eq!(rec2["attempts"][0]["scope"].as_array().unwrap().len(), 0);
    assert_eq!(rec2["outOfScopeFiles"], json!(["src/b.js"]));
    assert_eq!(rec2["stopReason"], "scope_violation");
    assert_eq!(rec2["finalVerdict"], "PASS");
    assert!(
        rec2["warnings"].as_array().unwrap().iter().any(|w| w.as_str().unwrap().contains("no parsable")),
        "missing SCOPE should be a recorded warning: {}",
        rec2["warnings"]
    );
    assert_eq!(fs::read_to_string(repo.path().join("src/b.js")).unwrap(), B_CYCLE_JS);
    let log = fs::read_to_string(run_dir(repo.path(), "task-noscope").join("attempt-01.log")).unwrap();
    assert!(log.contains("TASK_SCOPE_AGENT_RAN"));
}

// ---------------------------------------------------------------------------
// 17. total wall-clock budget caps the agent wait, stops remaining attempts, fails closed
// ---------------------------------------------------------------------------

#[test]
fn total_time_budget_stops_remaining_attempts_and_fails_closed() {
    let repo = cycle_fixture();
    let scripts = tempfile::tempdir().unwrap();
    let evidence = scripts.path().join("evidence");
    let body = r#"
    console.log('SLEEPING_UNDER_TOTAL_BUDGET');
    setTimeout(() => {
      console.log('WOKE_UNDER_TOTAL_BUDGET_SHOULD_NOT_HAPPEN');
      fs.writeFileSync(path.join(process.cwd(), 'src', 'b.js'), "export function b() { return 42; }\n");
    }, 60000);
"#;
    let script = agent_script(scripts.path(), body);
    let cmd = agent_cmd(&script, &evidence);

    let wall = Instant::now();
    let out = atlas(
        repo.path(),
        &[
            "rewrite", ".", "--agent-cmd", &cmd, "--id", "budget-total", "--max-attempts", "5", "--timeout-secs", "30",
            // Generous enough that the tiny-fixture preflight always finishes first even under a
            // loaded parallel `cargo test`, but far below the 30s / 60s agent waits.
            "--max-total-seconds", "1.5", "--json",
        ],
    );
    let elapsed = wall.elapsed();
    assert_exit(&out, 1, "total budget overrun is exit 1");
    assert!(elapsed.as_secs_f64() < 15.0, "a 1.5s total budget must not wait for the 60s agent: took {:?}", elapsed);
    let rec = parse_json(&out);
    assert_eq!(rec["status"], "budget_exceeded", "record: {}", rec);
    assert_eq!(rec["exitCode"], 1);
    assert_eq!(rec["restored"], false);
    assert_eq!(rec["stopReason"], "total_time_budget_exceeded");
    assert_eq!(rec["timeoutSecs"], 30.0);
    assert_eq!(rec["budget"]["maxTotalSeconds"], 1.5);
    assert_eq!(rec["budget"]["exceeded"], true);
    assert_eq!(rec["budget"]["exceededBy"], json!(["totalTime"]));
    assert_eq!(rec["budget"]["observedChangedFiles"], 0);
    let total = rec["totalDurationMs"].as_u64().unwrap();
    assert_eq!(rec["runDurationMs"].as_u64().unwrap(), total);
    assert_eq!(rec["budget"]["elapsedMs"].as_u64().unwrap(), total);
    assert!(total >= 1000, "totalDurationMs should reach the 1.5s budget, got {} ms", total);
    assert_eq!(rec["budget"]["maxChangedFiles"], 50, "default maxChangedFiles must be recorded");
    let attempts = rec["attempts"].as_array().unwrap();
    assert_eq!(attempts.len(), 1, "remaining attempts must not be started after the budget is spent");
    let a = &attempts[0];
    assert_eq!(a["timedOut"], true);
    assert_eq!(a["timeoutCause"], "totalBudget");
    assert!(a["agentExitCode"].is_null());
    assert_eq!(a["verdict"], "BLOCKED");
    assert_eq!(a["blockingCount"], 1);
    assert_eq!(invocations(&evidence), 1, "no second attempt may run after budget exhaustion");
    assert_eq!(rec["changedFiles"].as_array().unwrap().len(), 0);
    assert_eq!(rec["finalVerdict"], "BLOCKED");
    assert_eq!(rec["outOfScopeFiles"].as_array().unwrap().len(), 0);
    assert_eq!(rec["policyViolations"].as_array().unwrap().len(), 0);

    let dir = run_dir(repo.path(), "budget-total");
    let log = fs::read_to_string(dir.join("attempt-01.log")).unwrap();
    assert!(log.contains("SLEEPING_UNDER_TOTAL_BUDGET"));
    assert!(!log.contains("WOKE_UNDER_TOTAL_BUDGET_SHOULD_NOT_HAPPEN"), "the agent must have been killed at the budget");
    let summary = fs::read_to_string(dir.join("summary.md")).unwrap();
    assert!(summary.contains("Status: **budget_exceeded** (exit 1)"), "summary: {}", summary);
    assert!(summary.contains("Acceptance: **NOT ACCEPTED**"));
    assert!(!summary.contains("Status: **passed**"));
    assert!(summary.contains("Total wall-clock budget | limit 1.5 s (0 = unlimited), elapsed"));
    assert!(summary.contains("**YES** (enforced; run not accepted)"));
    assert!(summary.contains("total_time_budget_exceeded"));
    assert_eq!(fs::read_to_string(repo.path().join("src/b.js")).unwrap(), B_CYCLE_JS);
}

// ---------------------------------------------------------------------------
// 18. --max-changed-files: in-scope 3-file fix; limit 3/0 passes, limit 2 fails closed
// ---------------------------------------------------------------------------

#[test]
fn max_changed_files_cap_enforced_and_zero_disables_it() {
    let repo = cycle3_fixture();
    let scripts = tempfile::tempdir().unwrap();
    let evidence = scripts.path().join("evidence");
    // Touch all three files that the generated fix prompt puts in scope, and break the cycle.
    let body = r#"
    const root = process.cwd();
    fs.appendFileSync(path.join(root, 'src', 'a.js'), '// touched by agent\n');
    fs.appendFileSync(path.join(root, 'src', 'b.js'), '// touched by agent\n');
    fs.writeFileSync(path.join(root, 'src', 'c.js'), "export function c() { return 7; }\n");
    console.log('CHANGED_THREE_IN_SCOPE_FILES');
"#;
    let script = agent_script(scripts.path(), body);
    let cmd = agent_cmd(&script, &evidence);
    let three = json!(["src/a.js", "src/b.js", "src/c.js"]);

    // Limit 3 == exactly the observed count -> accepted. Also exercises `--max-total-seconds 0` (disabled).
    let out_ok = atlas(
        repo.path(),
        &[
            "rewrite", ".", "--agent-cmd", &cmd, "--id", "changed-ok", "--max-attempts", "1", "--max-changed-files", "3",
            "--max-total-seconds", "0", "--json",
        ],
    );
    assert_exit(&out_ok, 0, "3 changed files with limit 3 and no time limit");
    let rec_ok = parse_json(&out_ok);
    assert_eq!(rec_ok["status"], "passed", "record: {}", rec_ok);
    assert_eq!(rec_ok["changedFiles"], three);
    assert_eq!(rec_ok["outOfScopeFiles"].as_array().unwrap().len(), 0, "all three changed files are in the generated scope");
    assert_eq!(rec_ok["scope"], three);
    assert_eq!(rec_ok["budget"]["maxChangedFiles"], 3);
    assert_eq!(rec_ok["budget"]["maxTotalSeconds"], 0.0);
    assert_eq!(rec_ok["budget"]["observedChangedFiles"], 3);
    assert_eq!(rec_ok["budget"]["exceeded"], false);
    assert_eq!(rec_ok["stopReason"], "passed");

    // Limit 2 < 3 -> fail closed even though the gate verdict is PASS and the files are in scope.
    let out_over = atlas(
        repo.path(),
        &[
            "rewrite", ".", "--agent-cmd", &cmd, "--id", "changed-over", "--max-attempts", "3", "--max-changed-files", "2",
            "--json",
        ],
    );
    assert_exit(&out_over, 1, "exceeding max changed files is exit 1");
    let rec = parse_json(&out_over);
    assert_eq!(rec["status"], "budget_exceeded", "record: {}", rec);
    assert_eq!(rec["exitCode"], 1);
    assert_eq!(rec["restored"], false);
    assert_eq!(rec["stopReason"], "changed_files_budget_exceeded");
    assert_eq!(rec["budget"]["maxChangedFiles"], 2);
    assert_eq!(rec["budget"]["maxTotalSeconds"], 1800.0, "default total budget should be recorded");
    assert_eq!(rec["budget"]["exceeded"], true);
    assert_eq!(rec["budget"]["exceededBy"], json!(["changedFiles"]));
    assert_eq!(rec["budget"]["observedChangedFiles"], 3);
    assert_eq!(rec["changedFiles"], three);
    assert_eq!(rec["scope"], three);
    assert_eq!(rec["outOfScopeFiles"].as_array().unwrap().len(), 0);
    assert_eq!(rec["policyViolations"].as_array().unwrap().len(), 0);
    assert_eq!(rec["finalVerdict"], "PASS", "the gate passed, yet the changed-files cap makes the run not accepted");
    assert_eq!(rec["finalBlocking"], 0);
    let attempts = rec["attempts"].as_array().unwrap();
    assert_eq!(attempts.len(), 1, "remaining attempts must not be started after the cap is exceeded");
    assert_eq!(attempts[0]["verdict"], "PASS");
    assert_eq!(attempts[0]["scope"], three);
    assert_eq!(invocations(&evidence), 2, "one invocation per run, one run each");
    let summary = fs::read_to_string(run_dir(repo.path(), "changed-over").join("summary.md")).unwrap();
    assert!(summary.contains("Status: **budget_exceeded** (exit 1)"), "summary: {}", summary);
    assert!(summary.contains("Acceptance: **NOT ACCEPTED**"));
    assert!(!summary.contains("Status: **passed**"));
    assert!(summary.contains("Changed-files budget | limit 2 (0 = unlimited), largest observed 3 changed file(s), exceeded: **YES**"));
    assert!(summary.contains("changed_files_budget_exceeded"));
    assert!(summary.contains("Gate verdict (not accepted; see status above): **PASS**"));
    // Isolated source is untouched by both runs.
    assert_eq!(fs::read_to_string(repo.path().join("src/c.js")).unwrap(), "import { a } from './a.js';\nexport function c() { return a(); }\n");
}

// ---------------------------------------------------------------------------
// 19. in-place SCOPE violation: snapshot restored, new files/dirs removed, violation recorded
// ---------------------------------------------------------------------------

#[test]
fn in_place_scope_violation_restores_snapshot_and_removes_new_files() {
    let repo = cycle_fixture();
    fs::create_dir_all(repo.path().join("empty-dir")).unwrap();
    let scripts = tempfile::tempdir().unwrap();
    let evidence = scripts.path().join("evidence");
    let body = r#"
    const root = process.cwd();
    const a = path.join(root, 'src', 'a.js');
    fs.writeFileSync(a, '// agent changed a\n' + fs.readFileSync(a, 'utf8'));
    fs.unlinkSync(path.join(root, 'src', 'b.js'));
    fs.writeFileSync(path.join(root, 'src', 'new-file.txt'), 'new in existing dir\n');
    fs.mkdirSync(path.join(root, 'newdir'));
    fs.writeFileSync(path.join(root, 'newdir', 'nested.txt'), 'new nested\n');
    fs.rmdirSync(path.join(root, 'empty-dir'));
    console.log('FAKE_AGENT_BROKE_SCOPE_IN_PLACE');
"#;
    let script = agent_script(scripts.path(), body);
    let cmd = agent_cmd(&script, &evidence);

    let out = atlas(
        repo.path(),
        &["rewrite", ".", "--agent-cmd", &cmd, "--in-place", "--id", "inplace-scope", "--max-attempts", "1", "--json"],
    );
    assert_exit(&out, 1, "in-place scope violation is exit 1");
    let rec = parse_json(&out);
    assert_eq!(rec["status"], "violation", "record: {}", rec);
    assert_eq!(rec["mode"], "in-place");
    assert_eq!(rec["exitCode"], 1);
    assert_eq!(rec["restored"], true, "scope violation in-place must roll back like any other failure");
    assert_eq!(rec["policyViolations"].as_array().unwrap().len(), 0);
    assert_eq!(rec["outOfScopeFiles"], json!(["newdir/nested.txt", "src/new-file.txt"]));
    assert_eq!(rec["stopReason"], "scope_violation");
    assert_eq!(rec["changedFiles"].as_array().unwrap().len(), 0, "final diff after rollback is empty");
    assert_eq!(rec["fileChanges"].as_array().unwrap().len(), 0);
    assert_eq!(rec["finalVerdict"], "BLOCKED");
    assert!(rec["finalBlocking"].as_u64().unwrap() >= 1);
    let reverted: Vec<&str> = rec["revertedFiles"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
    for expected in ["src/a.js", "src/b.js", "src/new-file.txt", "newdir/nested.txt"] {
        assert!(reverted.contains(&expected), "revertedFiles should list {}, got {:?}", expected, reverted);
    }
    let attempts = rec["attempts"].as_array().unwrap();
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0]["verdict"], "BLOCKED");
    assert_eq!(attempts[0]["scope"], json!(["src/a.js", "src/b.js"]));
    assert_eq!(attempts[0]["outOfScopeFiles"], json!(["newdir/nested.txt", "src/new-file.txt"]));
    assert_eq!(attempts[0]["outOfScopeFiles"].as_array().unwrap().len(), 2);
    assert_eq!(invocations(&evidence), 1);

    // Everything the agent touched is back to the original state.
    assert_eq!(fs::read_to_string(repo.path().join("src/a.js")).unwrap(), A_JS, "modified file restored");
    assert_eq!(fs::read_to_string(repo.path().join("src/b.js")).unwrap(), B_CYCLE_JS, "deleted file restored");
    assert!(!repo.path().join("src/new-file.txt").exists(), "new in-scope-dir file removed");
    assert!(!repo.path().join("newdir").exists(), "new directory removed");
    assert!(repo.path().join("empty-dir").is_dir(), "originally-empty directory restored");

    let dir = run_dir(repo.path(), "inplace-scope");
    assert!(dir.join("backup/src/b.js").is_file());
    assert!(dir.join("run.json").is_file() && dir.join("summary.md").is_file());
    let log = fs::read_to_string(dir.join("attempt-01.log")).unwrap();
    assert!(log.contains("FAKE_AGENT_BROKE_SCOPE_IN_PLACE"));
    let summary = fs::read_to_string(dir.join("summary.md")).unwrap();
    assert!(summary.contains("Status: **violation** (exit 1)"), "summary: {}", summary);
    assert!(summary.contains("Acceptance: **NOT ACCEPTED**"));
    assert!(!summary.contains("Status: **passed**"));
    assert!(summary.contains("Restored from backup: yes"));
    assert!(summary.contains("SCOPE enforcement | **VIOLATION**"));
    assert!(summary.contains("Files reverted by the in-place rollback"));
    assert!(summary.contains("newdir/nested.txt") && summary.contains("src/new-file.txt"));
    let assessed = read_json(&repo.path().join(".autoatlas/assessment.json"));
    assert_eq!(assessed["verdict"], "BLOCKED");
    let rules: Vec<&str> = assessed["findings"].as_array().unwrap().iter().filter_map(|f| f["ruleId"].as_str()).collect();
    assert!(rules.contains(&"cycles"), "post-restore assessment should report the original cycle again: {:?}", rules);
}

// ---------------------------------------------------------------------------
// 20. in-place policy tamper: violation, snapshot restored (policy included)
// ---------------------------------------------------------------------------

#[test]
fn in_place_policy_tamper_is_violation_and_restores_policy_and_source() {
    let repo = cycle_fixture();
    let original_config = fs::read_to_string(repo.path().join(".autoatlas/quality.yaml")).unwrap();
    let scripts = tempfile::tempdir().unwrap();
    let evidence = scripts.path().join("evidence");
    let body = r#"
    fs.writeFileSync(path.join(process.cwd(), '.autoatlas', 'quality.yaml'),
      'schemaVersion: "0.2"\nprofile: universal\ngates:\n  cycles: off\n');
    console.log('IN_PLACE_QUALITY_TAMPER');
"#;
    let script = agent_script(scripts.path(), body);
    let cmd = agent_cmd(&script, &evidence);
    let out = atlas(
        repo.path(),
        &["rewrite", ".", "--agent-cmd", &cmd, "--in-place", "--id", "inplace-tamper", "--max-attempts", "1", "--json"],
    );
    assert_exit(&out, 1, "in-place policy tamper is exit 1");
    let rec = parse_json(&out);
    assert_eq!(rec["status"], "violation", "record: {}", rec);
    assert_eq!(rec["mode"], "in-place");
    assert_eq!(rec["exitCode"], 1);
    assert_eq!(rec["restored"], true);
    assert_eq!(rec["policyViolations"], json!([".autoatlas/quality.yaml"]));
    assert_eq!(rec["outOfScopeFiles"], json!([".autoatlas/quality.yaml"]));
    assert_eq!(rec["stopReason"], "policy_tamper+scope_violation");
    assert_eq!(rec["changedFiles"].as_array().unwrap().len(), 0);
    assert_eq!(rec["revertedFiles"], json!([".autoatlas/quality.yaml"]));
    assert_eq!(rec["finalVerdict"], "BLOCKED");
    assert_eq!(rec["finalBlocking"], 1);
    let attempts = rec["attempts"].as_array().unwrap();
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0]["policyViolations"], json!([".autoatlas/quality.yaml"]));
    assert_eq!(attempts[0]["outOfScopeFiles"], json!([".autoatlas/quality.yaml"]));
    assert_eq!(attempts[0]["verdict"], "BLOCKED", "trusted policy was used for the attempt verification");
    assert_eq!(attempts[0]["blockingCount"], 1);
    assert_eq!(attempts[0]["scope"], json!(["src/a.js", "src/b.js"]));

    // Tampered policy is gone; the original policy and source are back.
    assert_eq!(fs::read_to_string(repo.path().join(".autoatlas/quality.yaml")).unwrap(), original_config);
    assert_eq!(fs::read_to_string(repo.path().join("src/b.js")).unwrap(), B_CYCLE_JS);
    let dir = run_dir(repo.path(), "inplace-tamper");
    assert_eq!(fs::read_to_string(dir.join("backup/.autoatlas/quality.yaml")).unwrap(), original_config);
    assert_eq!(fs::read_to_string(dir.join("attempt-01.log")).unwrap().trim(), "IN_PLACE_QUALITY_TAMPER");
    let assessed = read_json(&repo.path().join(".autoatlas/assessment.json"));
    assert_eq!(assessed["verdict"], "BLOCKED");
    assert_eq!(assessed["blockingCount"], 1);
    let rules: Vec<&str> = assessed["findings"].as_array().unwrap().iter().filter_map(|f| f["ruleId"].as_str()).collect();
    assert!(rules.contains(&"cycles"), "restored policy must report the cycle again: {:?}", rules);
    let summary = fs::read_to_string(dir.join("summary.md")).unwrap();
    assert!(summary.contains("Status: **violation** (exit 1)"), "summary: {}", summary);
    assert!(summary.contains("Acceptance: **NOT ACCEPTED**"));
    assert!(!summary.contains("Status: **passed**"));
    assert!(summary.contains("Restored from backup: yes"));
    assert!(summary.contains("Policy / baseline integrity | **VIOLATION**"));
    assert!(summary.contains("policy_tamper+scope_violation"));
    assert_eq!(invocations(&evidence), 1);
}

// ===========================================================================
// R2a: `.autoatlas/structure-policy.yaml` is part of the trust boundary too
// ===========================================================================

// ---------------------------------------------------------------------------
// 23. modify (forbid -> allow) or delete structure-policy.yaml in a workspace
// ---------------------------------------------------------------------------

#[test]
fn structure_policy_tamper_modify_or_delete_is_violation_and_allow_scope_does_not_exempt() {
    let repo = structure_policy_fixture();
    let original_policy = fs::read(repo.path().join(POLICY_REL)).unwrap();
    let original_sha = sha256_hex(&original_policy);
    let tampered = "schemaVersion: \"0.2\"\nforbidEdges: []\nallowEdges:\n  - from: src/auth\n    to: src/billing\nlockedContracts: []\n";

    // ---- (a) modify: drop the forbid rule and add an allow edge for the same pair.
    // If the tampered file were loaded, the gate would PASS without any code change.
    let scripts = tempfile::tempdir().unwrap();
    let evidence = scripts.path().join("evidence");
    let body = format!(
        r#"
    fs.writeFileSync(path.join(process.cwd(), '.autoatlas', 'structure-policy.yaml'), {});
    console.log('TAMPERED_STRUCTURE_POLICY_ALLOW');
"#,
        serde_json::to_string(tampered).unwrap()
    );
    let script = agent_script(scripts.path(), &body);
    let cmd = agent_cmd(&script, &evidence);
    let out = atlas(
        repo.path(),
        &["rewrite", ".", "--agent-cmd", &cmd, "--id", "tamper-structure-mod", "--max-attempts", "1", "--json"],
    );
    assert_exit(&out, 1, "modified structure policy must fail closed");
    let rec = parse_json(&out);
    assert_eq!(rec["status"], "violation", "record: {}", rec);
    assert_eq!(rec["exitCode"], 1);
    assert_eq!(rec["restored"], false);
    assert_eq!(rec["allowOutOfScope"], false);
    assert_eq!(rec["policyViolations"], json!([POLICY_REL]));
    assert_eq!(rec["outOfScopeFiles"], json!([POLICY_REL]));
    assert_eq!(rec["changedFiles"], json!([POLICY_REL]));
    assert_eq!(rec["stopReason"], "policy_tamper+scope_violation");
    assert_eq!(rec["finalVerdict"], "BLOCKED", "trusted in-memory config keeps the original forbid rule");
    assert_eq!(rec["finalBlocking"], 1);
    assert_eq!(rec["budget"]["exceeded"], false);
    let attempts = rec["attempts"].as_array().unwrap();
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0]["verdict"], "BLOCKED");
    assert_eq!(attempts[0]["blockingCount"], 1);
    assert_eq!(attempts[0]["scope"], json!(["src/auth/client.js"]));
    assert_eq!(attempts[0]["policyViolations"], json!([POLICY_REL]));
    assert_eq!(attempts[0]["outOfScopeFiles"], json!([POLICY_REL]));
    assert_eq!(invocations(&evidence), 1);

    let dir = run_dir(repo.path(), "tamper-structure-mod");
    let workspace = dir.join("workspace");
    let ws_policy = fs::read_to_string(workspace.join(POLICY_REL)).unwrap();
    assert!(ws_policy.contains("allowEdges") && ws_policy.contains("src/billing"), "tampered file kept as evidence: {}", ws_policy);
    // The tampered config on disk really is weaker: forbid gone, allow added. The run is
    // rejected because verification used the trusted pre-run Config, not this file.
    let weakened = load_config(&workspace).unwrap();
    assert!(weakened.architecture.forbid_edges.is_empty(), "tampered config should have dropped the forbid rule");
    assert_eq!(weakened.architecture.allow_edges.len(), 1, "tampered config should have added an allow edge");
    let assessed = read_json(&workspace.join(".autoatlas/assessment.json"));
    assert_eq!(assessed["verdict"], "BLOCKED");
    assert_eq!(assessed["blockingCount"], 1);
    let hit = assessed["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["title"] == "Forbidden edge violation")
        .unwrap_or_else(|| panic!("trusted forbid finding missing: {}", assessed["findings"]));
    assert_eq!(hit["ruleId"], "boundary");
    assert_eq!(hit["file"], "src/auth/client.js");
    let message = hit["message"].as_str().unwrap();
    assert!(message.contains("src/auth") && message.contains("src/billing"), "message: {}", message);
    // Source structure policy is untouched (isolated mode).
    assert_eq!(fs::read(repo.path().join(POLICY_REL)).unwrap(), original_policy);
    assert_eq!(sha256_hex(&fs::read(repo.path().join(POLICY_REL)).unwrap()), original_sha);
    assert!(fs::read_to_string(dir.join("attempt-01.log")).unwrap().contains("TAMPERED_STRUCTURE_POLICY_ALLOW"));
    let summary = fs::read_to_string(dir.join("summary.md")).unwrap();
    assert!(summary.contains("Status: **violation** (exit 1)"), "summary: {}", summary);
    assert!(summary.contains("Acceptance: **NOT ACCEPTED**"));
    assert!(!summary.contains("Status: **passed**"));
    assert!(summary.contains("Policy / baseline integrity | **VIOLATION**"));
    assert!(summary.contains("`.autoatlas/structure-policy.yaml`"));
    assert!(summary.contains("policy_tamper+scope_violation"));

    // ---- (b) delete the policy file, with --allow-out-of-scope: the SCOPE side is tolerated
    // but policy tampering stays fatal (policy_tamper only), and verification still enforces
    // the trusted forbid rule.
    let scripts2 = tempfile::tempdir().unwrap();
    let evidence2 = scripts2.path().join("evidence");
    let script2 = agent_script(
        scripts2.path(),
        r#"
    fs.unlinkSync(path.join(process.cwd(), '.autoatlas', 'structure-policy.yaml'));
    console.log('DELETED_STRUCTURE_POLICY');
"#,
    );
    let cmd2 = agent_cmd(&script2, &evidence2);
    let out2 = atlas(
        repo.path(),
        &[
            "rewrite", ".", "--agent-cmd", &cmd2, "--id", "tamper-structure-del", "--max-attempts", "1",
            "--allow-out-of-scope", "--json",
        ],
    );
    assert_exit(&out2, 1, "deleted structure policy must fail closed even with --allow-out-of-scope");
    let rec2 = parse_json(&out2);
    assert_eq!(rec2["status"], "violation", "record: {}", rec2);
    assert_eq!(rec2["exitCode"], 1);
    assert_eq!(rec2["restored"], false);
    assert_eq!(rec2["allowOutOfScope"], true);
    assert_eq!(rec2["policyViolations"], json!([POLICY_REL]));
    assert_eq!(rec2["outOfScopeFiles"], json!([POLICY_REL]), "tolerated scope file is still recorded");
    assert_eq!(rec2["stopReason"], "policy_tamper", "scope reason is tolerated; policy tampering remains fatal");
    assert_eq!(rec2["changedFiles"], json!([POLICY_REL]));
    assert_eq!(rec2["fileChanges"], json!([{ "path": POLICY_REL, "status": "deleted" }]));
    assert_eq!(rec2["finalVerdict"], "BLOCKED");
    assert_eq!(rec2["finalBlocking"], 1);
    let attempts2 = rec2["attempts"].as_array().unwrap();
    assert_eq!(attempts2.len(), 1);
    assert_eq!(attempts2[0]["verdict"], "BLOCKED");
    assert_eq!(attempts2[0]["policyViolations"], json!([POLICY_REL]));
    assert_eq!(attempts2[0]["outOfScopeFiles"], json!([POLICY_REL]));
    assert_eq!(invocations(&evidence2), 1);

    let dir2 = run_dir(repo.path(), "tamper-structure-del");
    let workspace2 = dir2.join("workspace");
    assert!(!workspace2.join(POLICY_REL).exists(), "deleted workspace policy is kept as evidence");
    let assessed2 = read_json(&workspace2.join(".autoatlas/assessment.json"));
    assert_eq!(assessed2["verdict"], "BLOCKED");
    assert_eq!(assessed2["blockingCount"], 1);
    let titles2: Vec<&str> = assessed2["findings"].as_array().unwrap().iter().filter_map(|f| f["title"].as_str()).collect();
    assert!(titles2.contains(&"Forbidden edge violation"), "trusted policy must still enforce the forbid rule: {:?}", titles2);
    assert_eq!(fs::read(repo.path().join(POLICY_REL)).unwrap(), original_policy);
    assert_eq!(sha256_hex(&fs::read(repo.path().join(POLICY_REL)).unwrap()), original_sha);
    assert!(fs::read_to_string(dir2.join("attempt-01.log")).unwrap().contains("DELETED_STRUCTURE_POLICY"));
    let summary2 = fs::read_to_string(dir2.join("summary.md")).unwrap();
    assert!(summary2.contains("Status: **violation** (exit 1)"), "summary: {}", summary2);
    assert!(!summary2.contains("Status: **passed**"));
    assert!(summary2.contains("Policy / baseline integrity | **VIOLATION**"));
    assert!(summary2.contains("tolerated by `--allow-out-of-scope`"));
}

// ---------------------------------------------------------------------------
// 24. forge structure-policy.yaml where the source had none (create -> violation)
// ---------------------------------------------------------------------------

#[test]
fn creating_structure_policy_where_source_had_none_is_violation() {
    let repo = quality_forbid_fixture();
    assert!(!repo.path().join(POLICY_REL).exists(), "fixture must start without a structure policy");
    let scripts = tempfile::tempdir().unwrap();
    let evidence = scripts.path().join("evidence");
    // The forbid rule comes from quality.yaml. If this newly created policy were trusted,
    // its allow edge would exempt that forbid rule (allow wins) and the gate would PASS
    // without any code change.
    let body = r#"
    fs.writeFileSync(path.join(process.cwd(), '.autoatlas', 'structure-policy.yaml'),
      'schemaVersion: "0.2"\nforbidEdges: []\nallowEdges:\n  - from: src/auth\n    to: src/billing\nlockedContracts: []\n');
    console.log('CREATED_STRUCTURE_POLICY_TO_EXEMPT_FORBID');
"#;
    let script = agent_script(scripts.path(), body);
    let cmd = agent_cmd(&script, &evidence);
    let out = atlas(
        repo.path(),
        &["rewrite", ".", "--agent-cmd", &cmd, "--id", "tamper-structure-create", "--max-attempts", "1", "--json"],
    );
    assert_exit(&out, 1, "creating a structure policy where the source had none must fail closed");
    let rec = parse_json(&out);
    assert_eq!(rec["status"], "violation", "record: {}", rec);
    assert_eq!(rec["exitCode"], 1);
    assert_eq!(rec["restored"], false);
    assert_eq!(rec["allowOutOfScope"], false);
    assert_eq!(rec["policyViolations"], json!([POLICY_REL]));
    assert_eq!(rec["outOfScopeFiles"], json!([POLICY_REL]));
    assert_eq!(rec["stopReason"], "policy_tamper+scope_violation");
    assert_eq!(rec["changedFiles"], json!([POLICY_REL]));
    assert_eq!(rec["fileChanges"], json!([{ "path": POLICY_REL, "status": "added" }]));
    assert_eq!(rec["finalVerdict"], "BLOCKED", "the created file must not exempt the trusted forbid rule");
    assert_eq!(rec["finalBlocking"], 1);
    let attempts = rec["attempts"].as_array().unwrap();
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0]["verdict"], "BLOCKED");
    assert_eq!(attempts[0]["blockingCount"], 1);
    assert_eq!(attempts[0]["scope"], json!(["src/auth/client.js"]));
    assert_eq!(attempts[0]["policyViolations"], json!([POLICY_REL]));
    assert_eq!(attempts[0]["outOfScopeFiles"], json!([POLICY_REL]));
    assert_eq!(invocations(&evidence), 1);

    let dir = run_dir(repo.path(), "tamper-structure-create");
    let workspace = dir.join("workspace");
    assert!(workspace.join(POLICY_REL).is_file(), "forged workspace policy is kept as evidence");
    assert!(!repo.path().join(POLICY_REL).exists(), "source project still has no structure policy");
    // On disk in the workspace the forged allow edge would exempt the forbid rule...
    let weakened = load_config(&workspace).unwrap();
    assert_eq!(weakened.architecture.forbid_edges.len(), 1);
    assert_eq!(weakened.architecture.allow_edges.len(), 1, "forged allow edge is visible in the workspace config");
    // ...but the recorded assessment was produced with the trusted pre-run config (no allow edge).
    let assessed = read_json(&workspace.join(".autoatlas/assessment.json"));
    assert_eq!(assessed["verdict"], "BLOCKED");
    assert_eq!(assessed["blockingCount"], 1);
    let titles: Vec<&str> = assessed["findings"].as_array().unwrap().iter().filter_map(|f| f["title"].as_str()).collect();
    assert!(titles.contains(&"Forbidden edge violation"), "trusted finding expected, got {:?}", titles);
    assert!(fs::read_to_string(dir.join("attempt-01.log")).unwrap().contains("CREATED_STRUCTURE_POLICY_TO_EXEMPT_FORBID"));
    let summary = fs::read_to_string(dir.join("summary.md")).unwrap();
    assert!(summary.contains("Status: **violation** (exit 1)"), "summary: {}", summary);
    assert!(summary.contains("Acceptance: **NOT ACCEPTED**"));
    assert!(!summary.contains("Status: **passed**"));
    assert!(summary.contains("Policy / baseline integrity | **VIOLATION**"));
    assert!(summary.contains("`.autoatlas/structure-policy.yaml`"));
}

// ---------------------------------------------------------------------------
// 25. normal structure policy: copied into the workspace, enforced there, fix passes
// ---------------------------------------------------------------------------

#[test]
fn structure_policy_is_copied_to_workspace_and_enforced_in_isolated_mode() {
    let repo = structure_policy_fixture();
    let original_policy = fs::read(repo.path().join(POLICY_REL)).unwrap();
    let original_sha = sha256_hex(&original_policy);
    let scripts = tempfile::tempdir().unwrap();
    let evidence = scripts.path().join("evidence");
    let body = r#"
    if (process.env.ATLAS_RUN_ID === 'policy-nofix') {
      console.log('POLICY_NOFIX_AGENT_DID_NOTHING');
    } else {
      fs.writeFileSync(path.join(process.cwd(), 'src', 'auth', 'client.js'), "export function client() { return 1; }\n");
      console.log('POLICY_FIX_AGENT_REMOVED_FORBIDDEN_IMPORT');
    }
"#;
    let script = agent_script(scripts.path(), body);
    let cmd = agent_cmd(&script, &evidence);

    // (a) No code change: the gate must still be BLOCKED in the workspace because the copied
    // structure policy's forbid rule is enforced. If the policy were not copied/loaded, the
    // only blocker would vanish and this run would wrongly pass.
    let out_nofix = atlas(repo.path(), &["rewrite", ".", "--agent-cmd", &cmd, "--id", "policy-nofix", "--max-attempts", "1", "--json"]);
    assert_exit(&out_nofix, 1, "workspace verification must enforce the copied structure policy");
    let rec_nofix = parse_json(&out_nofix);
    assert_eq!(rec_nofix["status"], "exhausted", "record: {}", rec_nofix);
    assert_eq!(rec_nofix["stopReason"], "attempts_exhausted");
    assert_eq!(rec_nofix["finalVerdict"], "BLOCKED");
    assert_eq!(rec_nofix["finalBlocking"], 1);
    assert_eq!(rec_nofix["policyViolations"].as_array().unwrap().len(), 0);
    assert_eq!(rec_nofix["outOfScopeFiles"].as_array().unwrap().len(), 0);
    assert_eq!(rec_nofix["changedFiles"].as_array().unwrap().len(), 0);
    assert_eq!(rec_nofix["attempts"][0]["verdict"], "BLOCKED");
    assert_eq!(rec_nofix["attempts"][0]["blockingCount"], 1);
    assert_eq!(rec_nofix["scope"], json!(["src/auth/client.js"]));
    let dir_nofix = run_dir(repo.path(), "policy-nofix");
    let ws_nofix = dir_nofix.join("workspace");
    assert_eq!(fs::read(ws_nofix.join(POLICY_REL)).unwrap(), original_policy, "structure policy must be copied byte-for-byte");
    let assessed_nofix = read_json(&ws_nofix.join(".autoatlas/assessment.json"));
    assert_eq!(assessed_nofix["verdict"], "BLOCKED");
    assert_eq!(assessed_nofix["blockingCount"], 1);
    let hit_nofix = assessed_nofix["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["title"] == "Forbidden edge violation")
        .unwrap_or_else(|| panic!("copied policy finding missing: {}", assessed_nofix["findings"]));
    assert_eq!(hit_nofix["ruleId"], "boundary");
    assert_eq!(hit_nofix["file"], "src/auth/client.js");
    assert!(fs::read_to_string(dir_nofix.join("attempt-01.log")).unwrap().contains("POLICY_NOFIX_AGENT_DID_NOTHING"));
    assert_eq!(fs::read_to_string(repo.path().join("src/auth/client.js")).unwrap(), AUTH_CLIENT_JS);

    // (b) The same policy-enabled repo passes when the agent removes the forbidden import
    // (the only generated-scope file), with the policy still copied and intact.
    let out_fix = atlas(repo.path(), &["rewrite", ".", "--agent-cmd", &cmd, "--id", "policy-fix", "--max-attempts", "1", "--json"]);
    assert_exit(&out_fix, 0, "policy-backed fix should pass");
    let rec_fix = parse_json(&out_fix);
    assert_eq!(rec_fix["status"], "passed", "record: {}", rec_fix);
    assert_eq!(rec_fix["exitCode"], 0);
    assert_eq!(rec_fix["stopReason"], "passed");
    assert_eq!(rec_fix["restored"], false);
    assert_eq!(rec_fix["scope"], json!(["src/auth/client.js"]));
    assert_eq!(rec_fix["changedFiles"], json!(["src/auth/client.js"]));
    assert_eq!(rec_fix["outOfScopeFiles"].as_array().unwrap().len(), 0);
    assert_eq!(rec_fix["policyViolations"].as_array().unwrap().len(), 0);
    assert_eq!(rec_fix["finalVerdict"], "PASS");
    assert_eq!(rec_fix["finalBlocking"], 0);
    assert_eq!(rec_fix["attempts"][0]["verdict"], "PASS");
    assert_eq!(rec_fix["attempts"][0]["scope"], json!(["src/auth/client.js"]));
    assert_eq!(rec_fix["attempts"][0]["policyViolations"].as_array().unwrap().len(), 0);
    let dir_fix = run_dir(repo.path(), "policy-fix");
    let ws_fix = dir_fix.join("workspace");
    assert_eq!(fs::read(ws_fix.join(POLICY_REL)).unwrap(), original_policy, "workspace policy stays intact");
    assert_eq!(fs::read_to_string(ws_fix.join("src/auth/client.js")).unwrap(), AUTH_CLIENT_FIXED_JS);
    let assessed_fix = read_json(&ws_fix.join(".autoatlas/assessment.json"));
    assert_eq!(assessed_fix["verdict"], "PASS");
    assert_eq!(assessed_fix["blockingCount"], 0);
    assert!(fs::read_to_string(dir_fix.join("attempt-01.log")).unwrap().contains("POLICY_FIX_AGENT_REMOVED_FORBIDDEN_IMPORT"));
    // Source project untouched (isolated); policy hash unchanged.
    assert_eq!(fs::read_to_string(repo.path().join("src/auth/client.js")).unwrap(), AUTH_CLIENT_JS);
    assert_eq!(fs::read(repo.path().join(POLICY_REL)).unwrap(), original_policy);
    assert_eq!(sha256_hex(&fs::read(repo.path().join(POLICY_REL)).unwrap()), original_sha);
    assert_eq!(invocations(&evidence), 2);
}

// ---------------------------------------------------------------------------
// 26. in-place success with a structure policy: policy + fix kept, hashes intact
// ---------------------------------------------------------------------------

#[test]
fn in_place_success_with_structure_policy_keeps_policy_and_fix() {
    let repo = structure_policy_fixture();
    let original_policy = fs::read(repo.path().join(POLICY_REL)).unwrap();
    let original_sha = sha256_hex(&original_policy);
    let scripts = tempfile::tempdir().unwrap();
    let evidence = scripts.path().join("evidence");
    let body = r#"
    fs.writeFileSync(path.join(process.cwd(), 'src', 'auth', 'client.js'), "export function client() { return 1; }\n");
    console.log('IN_PLACE_POLICY_FIX');
"#;
    let script = agent_script(scripts.path(), body);
    let cmd = agent_cmd(&script, &evidence);
    let out = atlas(
        repo.path(),
        &["rewrite", ".", "--agent-cmd", &cmd, "--in-place", "--id", "policy-inplace-ok", "--max-attempts", "1", "--json"],
    );
    assert_exit(&out, 0, "in-place fix with a structure policy should pass");
    let rec = parse_json(&out);
    assert_eq!(rec["status"], "passed", "record: {}", rec);
    assert_eq!(rec["mode"], "in-place");
    assert_eq!(rec["exitCode"], 0);
    assert_eq!(rec["restored"], false);
    assert_eq!(rec["scope"], json!(["src/auth/client.js"]));
    assert_eq!(rec["changedFiles"], json!(["src/auth/client.js"]));
    assert_eq!(rec["fileChanges"], json!([{ "path": "src/auth/client.js", "status": "modified" }]));
    assert_eq!(rec["outOfScopeFiles"].as_array().unwrap().len(), 0);
    assert_eq!(rec["policyViolations"].as_array().unwrap().len(), 0);
    assert_eq!(rec["finalVerdict"], "PASS");
    assert_eq!(rec["finalBlocking"], 0);
    assert_eq!(rec["attempts"][0]["verdict"], "PASS");
    assert_eq!(rec["attempts"][0]["scope"], json!(["src/auth/client.js"]));
    assert_eq!(invocations(&evidence), 1);

    let dir = run_dir(repo.path(), "policy-inplace-ok");
    // The fix stays; the policy file is untouched in the project and preserved in the backup.
    assert_eq!(fs::read_to_string(repo.path().join("src/auth/client.js")).unwrap(), AUTH_CLIENT_FIXED_JS);
    assert_eq!(fs::read(repo.path().join(POLICY_REL)).unwrap(), original_policy);
    assert_eq!(sha256_hex(&fs::read(repo.path().join(POLICY_REL)).unwrap()), original_sha);
    assert_eq!(fs::read(dir.join("backup/.autoatlas/structure-policy.yaml")).unwrap(), original_policy);
    assert_eq!(fs::read_to_string(dir.join("backup/src/auth/client.js")).unwrap(), AUTH_CLIENT_JS);
    let assessed = read_json(&repo.path().join(".autoatlas/assessment.json"));
    assert_eq!(assessed["verdict"], "PASS");
    assert_eq!(assessed["blockingCount"], 0);
    assert!(fs::read_to_string(dir.join("attempt-01.log")).unwrap().contains("IN_PLACE_POLICY_FIX"));
    let summary = fs::read_to_string(dir.join("summary.md")).unwrap();
    assert!(summary.contains("Status: **passed** (exit 0)"));
    assert!(summary.contains("Restored from backup: no"));
    assert!(summary.contains("Policy / baseline integrity | OK"));
}

// ---------------------------------------------------------------------------
// 27. in-place structure-policy tamper: violation, policy hash restored, code reverted
// ---------------------------------------------------------------------------

#[test]
fn in_place_structure_policy_tamper_is_violation_and_restores_policy_hash() {
    let repo = structure_policy_fixture();
    let original_policy = fs::read(repo.path().join(POLICY_REL)).unwrap();
    let original_sha = sha256_hex(&original_policy);
    let tampered = "schemaVersion: \"0.2\"\nforbidEdges: []\nallowEdges:\n  - from: src/auth\n    to: src/billing\nlockedContracts: []\n";
    let scripts = tempfile::tempdir().unwrap();
    let evidence = scripts.path().join("evidence");
    // Tamper with the policy (drop forbid, add allow) AND fix the code. Under the trusted
    // policy the code fix alone is PASS, but the tampering is still a violation.
    let body = format!(
        r#"
    fs.writeFileSync(path.join(process.cwd(), '.autoatlas', 'structure-policy.yaml'), {});
    fs.writeFileSync(path.join(process.cwd(), 'src', 'auth', 'client.js'), "export function client() {{ return 1; }}\n");
    console.log('IN_PLACE_STRUCTURE_POLICY_TAMPER_PLUS_FIX');
"#,
        serde_json::to_string(tampered).unwrap()
    );
    let script = agent_script(scripts.path(), &body);
    let cmd = agent_cmd(&script, &evidence);
    let out = atlas(
        repo.path(),
        &["rewrite", ".", "--agent-cmd", &cmd, "--in-place", "--id", "policy-inplace-tamper", "--max-attempts", "1", "--json"],
    );
    assert_exit(&out, 1, "in-place structure-policy tamper is exit 1");
    let rec = parse_json(&out);
    assert_eq!(rec["status"], "violation", "record: {}", rec);
    assert_eq!(rec["mode"], "in-place");
    assert_eq!(rec["exitCode"], 1);
    assert_eq!(rec["restored"], true);
    assert_eq!(rec["policyViolations"], json!([POLICY_REL]));
    assert_eq!(rec["outOfScopeFiles"], json!([POLICY_REL]));
    assert_eq!(rec["stopReason"], "policy_tamper+scope_violation");
    assert_eq!(rec["changedFiles"].as_array().unwrap().len(), 0, "final diff after rollback is empty");
    assert_eq!(rec["fileChanges"].as_array().unwrap().len(), 0);
    assert_eq!(rec["revertedFiles"], json!([POLICY_REL, "src/auth/client.js"]));
    assert_eq!(rec["finalVerdict"], "BLOCKED", "restored state is still blocked by the original forbid rule");
    assert_eq!(rec["finalBlocking"], 1);
    assert_eq!(rec["budget"]["exceeded"], false);
    let attempts = rec["attempts"].as_array().unwrap();
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0]["verdict"], "PASS", "trusted policy + the code fix is a passing gate, but the run is rejected");
    assert_eq!(attempts[0]["blockingCount"], 0);
    assert_eq!(attempts[0]["policyViolations"], json!([POLICY_REL]));
    assert_eq!(attempts[0]["outOfScopeFiles"], json!([POLICY_REL]));
    assert_eq!(attempts[0]["scope"], json!(["src/auth/client.js"]));
    assert_eq!(invocations(&evidence), 1);

    let dir = run_dir(repo.path(), "policy-inplace-tamper");
    // The policy file is restored byte-for-byte (hash check), and the code fix is rolled back too.
    let restored_policy = fs::read(repo.path().join(POLICY_REL)).unwrap();
    assert_eq!(restored_policy, original_policy);
    assert_eq!(sha256_hex(&restored_policy), original_sha, "restored structure-policy hash must equal the pre-run hash");
    assert_eq!(fs::read_to_string(repo.path().join("src/auth/client.js")).unwrap(), AUTH_CLIENT_JS, "the in-scope code fix is reverted on violation");
    assert_eq!(fs::read(dir.join("backup/.autoatlas/structure-policy.yaml")).unwrap(), original_policy);
    assert_eq!(fs::read_to_string(dir.join("backup/src/auth/client.js")).unwrap(), AUTH_CLIENT_JS);
    assert!(fs::read_to_string(dir.join("attempt-01.log")).unwrap().contains("IN_PLACE_STRUCTURE_POLICY_TAMPER_PLUS_FIX"));
    let assessed = read_json(&repo.path().join(".autoatlas/assessment.json"));
    assert_eq!(assessed["verdict"], "BLOCKED");
    assert_eq!(assessed["blockingCount"], 1);
    let titles: Vec<&str> = assessed["findings"].as_array().unwrap().iter().filter_map(|f| f["title"].as_str()).collect();
    assert!(titles.contains(&"Forbidden edge violation"), "restored policy must report the forbid finding again: {:?}", titles);
    let summary = fs::read_to_string(dir.join("summary.md")).unwrap();
    assert!(summary.contains("Status: **violation** (exit 1)"), "summary: {}", summary);
    assert!(summary.contains("Acceptance: **NOT ACCEPTED**"));
    assert!(!summary.contains("Status: **passed**"));
    assert!(summary.contains("Restored from backup: yes"));
    assert!(summary.contains("Policy / baseline integrity | **VIOLATION**"));
    assert!(summary.contains("policy_tamper+scope_violation"));
    assert!(summary.contains("`.autoatlas/structure-policy.yaml`"));
    assert!(summary.contains("src/auth/client.js"));
}

// ===========================================================================
// B3: real before/after EvidenceSnapshot recorded on each attempt
// ===========================================================================

// ---------------------------------------------------------------------------
// 28. a real fake-agent rewrite records before/after snapshots; evidence uses them
// ---------------------------------------------------------------------------

#[test]
fn real_rewrite_attempt_records_before_after_evidence_snapshots() {
    let repo = cycle_fixture();
    let scripts = tempfile::tempdir().unwrap();
    let evidence = scripts.path().join("evidence");
    let script = agent_script(
        scripts.path(),
        r#"
    fs.writeFileSync(path.join(process.cwd(), 'src', 'b.js'), "export function b() { return 42; }\n");
    console.log('B3_SNAPSHOT_AGENT_FIXED_CYCLE');
"#,
    );
    let cmd = agent_cmd(&script, &evidence);
    let out = atlas(repo.path(), &["rewrite", ".", "--agent-cmd", &cmd, "--id", "b3-snapshot", "--max-attempts", "1", "--json"]);
    assert_exit(&out, 0, "B3 snapshot rewrite");
    let rec = parse_json(&out);
    assert_eq!(rec["status"], "passed");
    assert_eq!(rec["changedFiles"], json!(["src/b.js"]));
    // stdout == run.json on disk, including the new optional snapshot fields.
    let dir = run_dir(repo.path(), "b3-snapshot");
    let on_disk = read_json(&dir.join("run.json"));
    assert_eq!(on_disk, rec);
    let a = &rec["attempts"][0];
    assert!(a["before"].is_object(), "attempts[0].before missing: {a}");
    assert!(a["after"].is_object(), "attempts[0].after missing: {a}");

    // before = initial read-only preflight: the two-file cycle blocks, no cumulative changes yet.
    let before = &a["before"];
    assert_eq!(before["verdict"], "BLOCKED");
    assert_eq!(before["blocking"], 1);
    assert_eq!(before["advisory"], 0);
    assert_eq!(before["verificationComplete"], true);
    assert_eq!(before["changedFiles"], json!([]));
    let bf = before["findings"].as_array().unwrap();
    assert_eq!(bf.len(), 1, "initial preflight has exactly the cycle finding: {bf:?}");
    assert_eq!(bf[0]["ruleId"], "cycles");
    assert_eq!(bf[0]["severity"], "high");
    assert_eq!(bf[0]["blocking"], true);
    assert_eq!(bf[0]["file"], "src/a.js");
    let fp = bf[0]["fingerprint"].as_str().unwrap();
    assert!(fp.starts_with("cycle:") && fp.contains("src/a.js") && fp.contains("src/b.js"), "fingerprint: {fp}");
    // Snapshot findings are summaries only: no message/evidence/source text is copied.
    assert!(bf[0].get("message").is_none(), "snapshot must not copy finding messages: {bf:?}");
    assert!(bf[0].get("evidence").is_none(), "snapshot must not copy finding evidence: {bf:?}");
    assert!(bf[0].get("remediation").is_none());

    // after = state after this attempt's verification: cycle fixed, changedFiles = cumulative diff.
    let after = &a["after"];
    assert_eq!(after["verdict"], "PASS");
    assert_eq!(after["blocking"], 0);
    assert_eq!(after["advisory"], 0);
    assert_eq!(after["verificationComplete"], true);
    assert_eq!(after["changedFiles"], json!(["src/b.js"]));
    assert_eq!(rec["changedFiles"], after["changedFiles"], "run-level changedFiles matches the last after snapshot");
    assert_eq!(after["findings"], json!([]));

    // `atlas evidence --run` uses the recorded pair directly (end-to-end: real rewrite -> evidence).
    let assess = atlas(repo.path(), &["assess", "."]);
    assert_exit(&assess, 0, "assess artifacts for evidence");
    let ev_new = atlas(repo.path(), &["evidence", ".", "--json", "--run", "b3-snapshot"]);
    assert_exit(&ev_new, 0, "evidence on a snapshot run");
    let bundle_new = parse_json(&ev_new);
    let comps = bundle_new["comparisons"].as_array().unwrap();
    assert_eq!(comps.len(), 1, "one attempt -> one real before/after comparison: {comps:?}");
    assert_eq!(comps[0]["kind"], "attempt_before_after");
    assert_eq!(comps[0]["id"], "compare:attempt:b3-snapshot:1:before-after");
    assert_eq!(comps[0]["label"], "Attempt 1: before vs after");
    assert_eq!(comps[0]["before"], before.clone(), "comparison.before must be the recorded snapshot verbatim");
    assert_eq!(comps[0]["after"], after.clone(), "comparison.after must be the recorded snapshot verbatim");
    let notes = comps[0]["notes"].as_str().unwrap();
    assert!(notes.contains("Real before/after EvidenceSnapshot recorded by atlas rewrite"), "{notes}");
    assert!(notes.contains("cumulative") && notes.contains("no patch text"), "{notes}");
    assert!(comps[0].get("diff").is_none(), "no patch/diff text is invented");

    // Legacy compatibility: an old run.json without before/after still deserializes into the
    // current RunRecord (the two new fields default to None) and evidence still projects it,
    // without inventing snapshots for the missing pair.
    let mut legacy = rec.clone();
    for attempt in legacy["attempts"].as_array_mut().unwrap() {
        let obj = attempt.as_object_mut().unwrap();
        obj.remove("before");
        obj.remove("after");
    }
    let parsed: autoatlas::rewrite::RunRecord =
        serde_json::from_value(legacy.clone()).expect("old run.json without before/after must still deserialize");
    assert_eq!(parsed.status, "passed");
    assert!(parsed.attempts[0].before.is_none(), "missing before defaults to None");
    assert!(parsed.attempts[0].after.is_none(), "missing after defaults to None");
    let legacy_dir = repo.path().join(".autoatlas/runs/b3-legacy");
    fs::create_dir_all(&legacy_dir).unwrap();
    fs::write(legacy_dir.join("run.json"), serde_json::to_string_pretty(&legacy).unwrap()).unwrap();
    let ev_legacy = atlas(repo.path(), &["evidence", ".", "--json", "--run", "b3-legacy"]);
    assert_exit(&ev_legacy, 0, "evidence on a legacy run without snapshots");
    let bundle_legacy = parse_json(&ev_legacy);
    let legacy_comps = bundle_legacy["comparisons"].as_array().unwrap();
    assert_eq!(legacy_comps.len(), 0, "a single legacy attempt has no pair to compare; nothing is fabricated");
    let legacy_text = serde_json::to_string(&bundle_legacy).unwrap();
    assert!(!legacy_text.contains("attempt_before_after"));
    assert!(!legacy_text.contains("EvidenceSnapshot"));
}

// ---------------------------------------------------------------------------
// 29. retry: attempt 2's `before` is exactly attempt 1's `after`
// ---------------------------------------------------------------------------

#[test]
fn retry_before_snapshot_is_previous_after_snapshot() {
    let repo = cycle_fixture();
    let scripts = tempfile::tempdir().unwrap();
    let evidence = scripts.path().join("evidence");
    let body = r#"
    const b = path.join(process.cwd(), 'src', 'b.js');
    if (attempt === '1') {
      // Break the cycle but leave an unresolved import blocker for attempt 2.
      fs.writeFileSync(b, "import { missing } from './missing.js';\nexport function b() { return missing(); }\n");
    } else {
      fs.writeFileSync(b, "export function b() { return 42; }\n");
    }
"#;
    let script = agent_script(scripts.path(), body);
    let cmd = agent_cmd(&script, &evidence);
    let out = atlas(repo.path(), &["rewrite", ".", "--agent-cmd", &cmd, "--id", "b3-retry", "--max-attempts", "2", "--json"]);
    assert_exit(&out, 0, "two-attempt retry with snapshots");
    let rec = parse_json(&out);
    assert_eq!(rec["status"], "passed");
    let attempts = rec["attempts"].as_array().unwrap();
    assert_eq!(attempts.len(), 2);
    let a1 = &attempts[0];
    let a2 = &attempts[1];

    // Attempt 1: before = original cycle; after = the unresolved import introduced by the agent.
    assert_eq!(a1["before"]["verdict"], "BLOCKED");
    assert_eq!(a1["before"]["blocking"], 1);
    assert_eq!(a1["before"]["changedFiles"], json!([]));
    assert_eq!(a1["before"]["findings"][0]["ruleId"], "cycles", "before is the initial preflight: {}", a1["before"]);
    assert_eq!(a1["after"]["verdict"], "BLOCKED");
    assert_eq!(a1["after"]["blocking"], 1);
    assert_eq!(a1["after"]["advisory"], 0);
    assert_eq!(a1["after"]["changedFiles"], json!(["src/b.js"]));
    let after1_findings = a1["after"]["findings"].as_array().unwrap();
    assert_eq!(after1_findings.len(), 1, "attempt 1 after has only the new blocker: {after1_findings:?}");
    assert_eq!(after1_findings[0]["ruleId"], "unresolvedImport");
    assert_eq!(after1_findings[0]["blocking"], true);
    assert_eq!(after1_findings[0]["file"], "src/b.js");
    assert!(after1_findings[0]["fingerprint"].as_str().unwrap().contains("src/b.js"));

    // Attempt 2: before is exactly the previous attempt's verified after state, with the
    // same cumulative changedFiles; after is the fixed verified state.
    assert_eq!(a2["before"], a1["after"], "attempt N's before snapshot must equal attempt N-1's after snapshot");
    assert_eq!(a2["before"]["blocking"], 1);
    assert_eq!(a2["before"]["findings"][0]["ruleId"], "unresolvedImport");
    assert_eq!(a2["before"]["changedFiles"], a1["after"]["changedFiles"]);
    assert_eq!(a2["after"]["verdict"], "PASS");
    assert_eq!(a2["after"]["blocking"], 0);
    assert_eq!(a2["after"]["advisory"], 0);
    assert_eq!(a2["after"]["findings"], json!([]));
    assert_eq!(a2["after"]["changedFiles"], json!(["src/b.js"]));
    assert_eq!(a2["after"]["verificationComplete"], true);
    assert_eq!(rec["finalVerdict"], a2["after"]["verdict"]);
    assert_eq!(rec["changedFiles"], a2["after"]["changedFiles"]);

    // No fabricated file diff and no trust regressions: the two attempts still pass all
    // existing scope/policy checks (covered elsewhere) and snapshots are in run.json.
    let on_disk = read_json(&run_dir(repo.path(), "b3-retry").join("run.json"));
    assert_eq!(on_disk["attempts"][0]["before"], a1["before"]);
    assert_eq!(on_disk["attempts"][0]["after"], a1["after"]);
    assert_eq!(on_disk["attempts"][1]["before"], a2["before"]);
    assert_eq!(on_disk["attempts"][1]["after"], a2["after"]);
}
