//! Integration tests for the Change Proof MVP (`atlas proof` / `atlas proof verify`).
//!
//! Fixtures are throw-away temp directories. The fake agents are tiny Node scripts
//! (same pattern as `tests/rewrite.rs`): no real LLM or coding-agent CLI is used.
//! They produce real `run.json` records with real before/after snapshots, which the
//! proof then projects read-only.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use autoatlas::util::sha256_hex;
use serde_json::{json, Value};

// ---------------------------------------------------------------------------
// Fixtures, fake agents and CLI helpers
// ---------------------------------------------------------------------------

const A_JS: &str = "import { b } from './b.js';\nexport function a() { return b(); }\n";
const B_CYCLE_JS: &str = "import { a } from './a.js';\nexport function b() { return a(); }\n";

/// A required external command that passes (used to prove command_check events are
/// projected from actually-executed checks, never from the configuration alone).
const PASSING_COMMAND_YAML: &str = r#"schemaVersion: "0.2"
profile: universal
commands:
  - id: smoke-pass
    command: "node -e \"process.exit(0)\""
    timeoutSecs: 30
    required: true
    dimension: correctness
"#;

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

/// A repo whose only blocker is a two-file import cycle: src/a.js <-> src/b.js.
fn cycle_fixture() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    write_config(tmp.path());
    write_file(tmp.path(), "src/a.js", A_JS);
    write_file(tmp.path(), "src/b.js", B_CYCLE_JS);
    tmp
}

/// Write a fake agent script (reads the prompt from stdin, records it, runs `body`).
fn agent_script(dir: &Path, body: &str) -> PathBuf {
    let path = dir.join(format!("fake-agent-{}.js", std::process::id()));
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

fn atlas(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_atlas"))
        .args(args)
        .current_dir(root)
        .env_remove("ATLAS_AGENT_CMD")
        .env_remove("AUTOATLAS_AGENT_CMD")
        .output()
        .expect("run atlas binary")
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn parse_json(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "stdout was not JSON: {e}\n--- stdout ---\n{}\n--- stderr ---\n{}",
            stdout(out),
            stderr(out)
        )
    })
}

fn read_json(path: &Path) -> Value {
    let bytes = fs::read(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    serde_json::from_slice(&bytes).unwrap_or_else(|e| panic!("parse {}: {e}", path.display()))
}

fn assert_exit(out: &Output, expected: i32, what: &str) {
    assert_eq!(
        out.status.code(),
        Some(expected),
        "{what}: expected exit {expected}, got {:?}\n--- stdout ---\n{}\n--- stderr ---\n{}",
        out.status.code(),
        stdout(out),
        stderr(out)
    );
}

fn run_dir(root: &Path, id: &str) -> PathBuf {
    root.join(".autoatlas").join("runs").join(id)
}

/// Every file under `dir` as (relative path, bytes), deterministically sorted.
fn snapshot_tree(dir: &Path) -> Vec<(String, Vec<u8>)> {
    fn walk(dir: &Path, base: &Path, out: &mut Vec<(String, Vec<u8>)>) {
        let mut entries: Vec<_> = fs::read_dir(dir).unwrap().map(|e| e.unwrap()).collect();
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let p = e.path();
            if p.is_dir() {
                walk(&p, base, out);
            } else {
                let rel = p.strip_prefix(base).unwrap().to_string_lossy().replace('\\', "/");
                out.push((rel, fs::read(&p).unwrap()));
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out
}

/// A real passing rewrite (fake agent fixes the cycle) + assessment artifacts so the
/// read-only evidence projection can be built. Isolated mode: the source project is
/// unchanged by the rewrite, so `atlas assess .` afterwards reports the source's own
/// (still BLOCKED) static state while the run recorded `finalVerdict: PASS`.
fn passed_fixture(run_id: &str) -> (tempfile::TempDir, tempfile::TempDir) {
    passed_fixture_with_config(run_id, "schemaVersion: \"0.2\"\nprofile: universal\n", false)
}

fn passed_fixture_with_config(
    run_id: &str,
    quality_yaml: &str,
    run_commands: bool,
) -> (tempfile::TempDir, tempfile::TempDir) {
    let repo = tempfile::tempdir().unwrap();
    write_file(repo.path(), ".autoatlas/quality.yaml", quality_yaml);
    write_file(repo.path(), "src/a.js", A_JS);
    write_file(repo.path(), "src/b.js", B_CYCLE_JS);
    let scripts = tempfile::tempdir().unwrap();
    let script = agent_script(
        scripts.path(),
        r#"
    fs.writeFileSync(path.join(process.cwd(), 'src', 'b.js'), "export function b() { return 42; }\n");
    console.log('PROOF_FAKE_AGENT_FIXED_CYCLE');
"#,
    );
    let cmd = agent_cmd(&script, &scripts.path().join("evidence"));
    let mut args: Vec<String> = vec![
        "rewrite".into(),
        ".".into(),
        "--agent-cmd".into(),
        cmd,
        "--id".into(),
        run_id.into(),
        "--max-attempts".into(),
        "1".into(),
        "--json".into(),
    ];
    if run_commands {
        args.push("--run-commands".into());
    }
    let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let out = atlas(repo.path(), &arg_refs);
    assert_exit(&out, 0, "seeded passing rewrite");
    let rec = parse_json(&out);
    assert_eq!(rec["status"], "passed", "fixture rewrite must pass: {rec}");
    // Artifacts for the evidence projection (assess always exits 0; verdict may be BLOCKED).
    let assess = atlas(repo.path(), &["assess", "."]);
    assert_exit(&assess, 0, "assess writes artifacts after the isolated rewrite");
    (repo, scripts)
}

fn collect_strings(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::String(s) => out.push(s.clone()),
        Value::Array(a) => a.iter().for_each(|x| collect_strings(x, out)),
        Value::Object(o) => o.values().for_each(|x| collect_strings(x, out)),
        _ => {}
    }
}

/// Independent canonical JSON (test-side, deliberately not reusing the library
/// implementation): sorted object keys, compact separators, array order preserved.
fn canonical_json(value: &Value) -> String {
    match value {
        Value::Null => "null".to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => serde_json::to_string(s).unwrap(),
        Value::Array(a) => {
            let parts: Vec<String> = a.iter().map(canonical_json).collect();
            format!("[{}]", parts.join(","))
        }
        Value::Object(o) => {
            let mut keys: Vec<&String> = o.keys().collect();
            keys.sort();
            let parts: Vec<String> = keys
                .into_iter()
                .map(|k| format!("{}:{}", serde_json::to_string(k).unwrap(), canonical_json(&o[k])))
                .collect();
            format!("{{{}}}", parts.join(","))
        }
    }
}

/// Recompute `proofHash` for a (possibly edited) proof value, as an attacker could.
/// Used only to construct hash-consistent-but-internally-inconsistent test inputs.
fn reseal(v: &mut Value) {
    let hash = autoatlas::proof::compute_proof_hash(v).unwrap();
    v.as_object_mut().unwrap().insert("proofHash".into(), json!(hash));
}

/// Copy a real run record into a new run id (rewriting its recorded `runId`), and
/// copy the attempt prompt file so only the intended difference remains.
fn copy_run_with(repo: &Path, from: &str, to: &str, mutate: impl FnOnce(&mut Value)) -> PathBuf {
    let src_dir = run_dir(repo, from);
    let dst_dir = run_dir(repo, to);
    fs::create_dir_all(&dst_dir).unwrap();
    let mut rec = read_json(&src_dir.join("run.json"));
    rec["runId"] = json!(to);
    mutate(&mut rec);
    fs::write(dst_dir.join("run.json"), serde_json::to_string_pretty(&rec).unwrap()).unwrap();
    if src_dir.join("attempt-01.prompt.md").exists() {
        fs::copy(src_dir.join("attempt-01.prompt.md"), dst_dir.join("attempt-01.prompt.md")).unwrap();
    }
    dst_dir
}

// ---------------------------------------------------------------------------
// 1. a real passed run -> structured proof
// ---------------------------------------------------------------------------

#[test]
fn real_passed_run_produces_structured_proof() {
    let (repo, _scripts) = passed_fixture("proof-pass");

    let out = atlas(repo.path(), &["proof", ".", "--run", "proof-pass", "--json"]);
    assert_exit(&out, 0, "atlas proof --json");
    let proof = parse_json(&out);

    // identity
    assert_eq!(proof["schemaVersion"], "1");
    assert_eq!(proof["kind"], "autoatlas.change_proof");
    assert_eq!(
        proof["hashAlgorithm"],
        "sha256(canonical-json(body without proofHash))"
    );
    let hash = proof["proofHash"].as_str().expect("proofHash string");
    assert_eq!(hash.len(), 64, "sha256 hex length");
    assert!(
        hash.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
        "proofHash must be lower-case hex: {hash}"
    );

    // subject (run.json fields; null = not recorded)
    assert_eq!(proof["subject"]["runId"], "proof-pass");
    assert_eq!(proof["subject"]["status"], "passed");
    assert_eq!(proof["subject"]["mode"], "isolated");
    assert_eq!(proof["subject"]["runDir"], ".autoatlas/runs/proof-pass");
    assert_eq!(proof["subject"]["attemptCount"], 1);
    assert!(proof["subject"]["startedAt"].is_string());
    assert!(proof["subject"]["finishedAt"].is_string());
    assert!(proof["subject"]["task"].is_null(), "no --task: not recorded, not fabricated");
    assert_eq!(proof["subject"]["restored"], false);

    // outcome + derived verified (five recorded gates, all true for this run)
    assert_eq!(proof["outcome"]["status"], "passed");
    assert_eq!(proof["outcome"]["finalVerdict"], "PASS");
    assert_eq!(proof["outcome"]["verdict"], "PASS");
    assert_eq!(proof["outcome"]["verdictSource"], "finalVerdict");
    assert_eq!(proof["outcome"]["verified"], true);
    assert_eq!(proof["outcome"]["verifiedKind"], "recorded_pass");
    assert_eq!(proof["outcome"]["blocking"], 0);
    assert_eq!(proof["outcome"]["advisory"], 0);
    let reason = proof["outcome"]["reason"].as_str().unwrap();
    assert!(reason.starts_with("recorded pass:"), "reason: {reason}");
    let basis = proof["outcome"]["basis"].as_array().unwrap();
    let ids: Vec<&str> = basis.iter().map(|b| b["id"].as_str().unwrap()).collect();
    assert_eq!(
        ids,
        [
            "runStatusPassed",
            "finalVerdictPassOrAdvisory",
            "noPolicyViolations",
            "noOutOfScopeFiles",
            "budgetNotExceeded"
        ]
    );
    assert!(basis.iter().all(|b| b["ok"] == true), "basis: {basis:?}");

    // changes: real fileChanges from the run + real recorded snapshots
    assert_eq!(
        proof["changes"]["changedFiles"],
        json!([{"path": "src/b.js", "status": "modified"}])
    );
    assert_eq!(proof["changes"]["changedPaths"], json!(["src/b.js"]));
    assert_eq!(proof["changes"]["scope"], json!(["src/a.js", "src/b.js"]));
    assert_eq!(proof["changes"]["outOfScopeFiles"], json!([]));
    assert_eq!(proof["changes"]["policyViolations"], json!([]));
    assert_eq!(proof["changes"]["revertedFiles"], json!([]));
    assert_eq!(proof["changes"]["budget"]["exceeded"], false);
    assert_eq!(proof["changes"]["budget"]["observedChangedFiles"], 1);
    assert_eq!(proof["changes"]["beforeAfterAvailable"], true);
    assert_eq!(proof["changes"]["legacySnapshot"], false);
    assert_eq!(proof["changes"]["snapshotsRecorded"], 1);

    let attempts = proof["changes"]["attempts"].as_array().unwrap();
    assert_eq!(attempts.len(), 1);
    let a = &attempts[0];
    assert_eq!(a["attempt"], 1);
    assert_eq!(a["verdict"], "PASS");
    assert_eq!(a["blocking"], 0);
    assert_eq!(a["promptFile"], "attempt-01.prompt.md");
    assert_eq!(a["beforeAfterAvailable"], true);
    assert_eq!(a["snapshotStatus"], "recorded");
    assert_eq!(a["before"]["verdict"], "BLOCKED");
    assert_eq!(a["before"]["blocking"], 1);
    assert_eq!(a["before"]["advisory"], 0);
    assert_eq!(a["before"]["changedFiles"], json!([]));
    assert_eq!(a["before"]["findings"][0]["ruleId"], "cycles");
    assert_eq!(a["before"]["verificationComplete"], true);
    assert!(a["before"].get("message").is_none(), "snapshots carry no finding messages");
    assert_eq!(a["after"]["verdict"], "PASS");
    assert_eq!(a["after"]["blocking"], 0);
    assert_eq!(a["after"]["changedFiles"], json!(["src/b.js"]));
    assert_eq!(a["after"]["findings"], json!([]));
    assert_eq!(a["after"]["verificationComplete"], true);

    // validation: no command was executed, so no command is claimed; the missing
    // command coverage shows up as the evidence gap, not as a pass.
    assert_eq!(proof["validation"]["commands"], json!([]));
    assert_eq!(proof["validation"]["checksExecuted"], 0);
    assert_eq!(proof["validation"]["checksPassed"], 0);
    assert_eq!(proof["validation"]["checksFailed"], 0);
    assert_eq!(proof["validation"]["checksTimedOut"], 0);
    assert_eq!(proof["validation"]["verificationComplete"], true);
    assert_eq!(
        proof["validation"]["verificationCompleteSource"],
        "lastAttemptAfter.verificationComplete"
    );
    let gaps = proof["validation"]["gaps"].as_array().unwrap();
    assert!(
        gaps.iter().any(|g| g["kind"] == "verification_incomplete"),
        "expected the evidence verification_incomplete gap: {gaps:?}"
    );
    assert_eq!(proof["validation"]["proofGapsCount"], 0, "real run: prompt exists, snapshots recorded");
    assert_eq!(proof["validation"]["evidenceGapsCount"], gaps.len());

    // evidence refs: gate verdict + attempt record events, not current findings
    let eh = proof["evidenceRefs"]["evidenceHash"].as_str().unwrap();
    assert_eq!(eh.len(), 64);
    let eids: Vec<&str> = proof["evidenceRefs"]["evidenceIds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(eids, ["attempt:proof-pass:1:record", "gate:verdict"]);
    assert_eq!(proof["evidenceRefs"]["evidenceKind"], "autoatlas.evidence");
    assert_eq!(proof["evidenceRefs"]["evidenceSchemaVersion"], "1");
    assert_eq!(proof["evidenceRefs"]["prompt"]["task"], Value::Null);
    assert!(proof["evidenceRefs"]["prompt"]["activePrompt"].is_null());
    assert!(proof["evidenceRefs"]["approval"].is_null());

    // attempt prompt: hash + bytes only, path is repo-relative and matches the file
    let prompt_file = run_dir(repo.path(), "proof-pass").join("attempt-01.prompt.md");
    let prompt_bytes = fs::read(&prompt_file).unwrap();
    let ap = &proof["evidenceRefs"]["prompt"]["attemptPrompts"][0];
    assert_eq!(ap["attempt"], 1);
    assert_eq!(ap["path"], ".autoatlas/runs/proof-pass/attempt-01.prompt.md");
    assert_eq!(ap["sha256"], sha256_hex(&prompt_bytes));
    assert_eq!(ap["bytes"], prompt_bytes.len() as u64);

    // artifacts: relative paths, observed bytes/sha256, required inputs present
    let arts = proof["artifacts"].as_array().unwrap();
    let paths: Vec<&str> = arts.iter().map(|a| a["path"].as_str().unwrap()).collect();
    for required in [
        ".autoatlas/assessment.json",
        ".autoatlas/project.map.json",
        ".autoatlas/runs/proof-pass/run.json",
        ".autoatlas/runs/proof-pass/attempt-01.prompt.md",
    ] {
        assert!(paths.contains(&required), "missing artifact {required}: {paths:?}");
    }
    for a in arts {
        let p = a["path"].as_str().unwrap();
        assert!(
            !p.starts_with('/') && !p.contains(':') && !p.contains('\\'),
            "artifact path must be repo-relative POSIX: {p:?}"
        );
        let disk = fs::read(repo.path().join(p)).unwrap();
        assert_eq!(a["bytes"], disk.len() as u64, "artifact bytes for {p}");
        assert_eq!(a["sha256"], sha256_hex(&disk), "artifact sha256 for {p}");
        assert!(a["role"].is_string());
    }

    // limitations: the fixed caveats are present and non-empty
    let lim = proof["limitations"].as_array().unwrap();
    assert!(lim.len() >= 8, "limitations: {}", lim.len());
    assert!(lim.iter().all(|v| v.as_str().map(|s| !s.is_empty()).unwrap_or(false)));
    let lim_text = serde_json::to_string(lim).unwrap();
    assert!(lim_text.contains("not a digital signature"));
    assert!(lim_text.contains("does not run the agent"));

    // no source text / prompt text / agent log / absolute machine path is copied
    let raw = stdout(&out);
    assert!(!raw.contains("export function a()"), "source code must not be copied");
    assert!(!raw.contains("export function b()"), "source code must not be copied");
    assert!(!raw.contains("PROOF_FAKE_AGENT_FIXED_CYCLE"), "agent log tail must not be copied");
    assert!(!raw.contains("Do not wait for interactive input"), "prompt text must not be copied");
    let repo_str = repo.path().to_string_lossy().to_string();
    let mut strings = Vec::new();
    collect_strings(&proof, &mut strings);
    assert!(
        strings.iter().all(|s| !s.contains(&repo_str)),
        "an absolute project path leaked into the proof"
    );
}

// ---------------------------------------------------------------------------
// 2. determinism, read-only artifacts, --out equals stdout
// ---------------------------------------------------------------------------

#[test]
fn proof_is_deterministic_read_only_and_out_matches_stdout() {
    let (repo, _scripts) = passed_fixture("proof-det");
    let atlas_dir = repo.path().join(".autoatlas");
    let before = snapshot_tree(&atlas_dir);

    let out1 = atlas(repo.path(), &["proof", ".", "--run", "proof-det", "--json"]);
    let out2 = atlas(repo.path(), &["proof", ".", "--run", "proof-det", "--json"]);
    assert_exit(&out1, 0, "proof run 1");
    assert_exit(&out2, 0, "proof run 2");
    assert_eq!(out1.stdout, out2.stdout, "same artifacts -> byte-identical proof output");
    assert_eq!(snapshot_tree(&atlas_dir), before, "proof generation must not modify .autoatlas");

    // --out: parent directories are created; the file is byte-identical to stdout JSON.
    let out_file = repo.path().join("nested").join("deeper").join("change-proof.json");
    let out3 = atlas(
        repo.path(),
        &[
            "proof",
            ".",
            "--run",
            "proof-det",
            "--json",
            "--out",
            out_file.to_str().unwrap(),
        ],
    );
    assert_exit(&out3, 0, "proof --out");
    assert_eq!(fs::read(&out_file).unwrap(), out3.stdout, "--out file == stdout JSON bytes");
    assert_eq!(parse_json(&out3), parse_json(&out1));

    // --out without --json: human summary on stdout, same pretty JSON in the file.
    let out_file2 = repo.path().join("human").join("proof.json");
    let out4 = atlas(
        repo.path(),
        &["proof", ".", "--run", "proof-det", "--out", out_file2.to_str().unwrap()],
    );
    assert_exit(&out4, 0, "proof --out (human)");
    assert!(stdout(&out4).contains("AutoAtlas Change Proof"), "human summary: {}", stdout(&out4));
    assert!(stdout(&out4).contains("verified: true"));
    assert_eq!(fs::read(&out_file2).unwrap(), out1.stdout, "human mode still writes the same proof JSON");
    // stdout in human mode is not JSON
    assert!(serde_json::from_slice::<Value>(&out4.stdout).is_err());

    assert_eq!(snapshot_tree(&atlas_dir), before, "reading proof must never change artifacts");
}

// ---------------------------------------------------------------------------
// 3. newest startedAt selection; explicit --run; no run -> exit 2
// ---------------------------------------------------------------------------

#[test]
fn proof_without_run_selects_newest_started_at_and_errors_when_no_run() {
    let (repo, _scripts) = passed_fixture("base-run");

    // Same run content copied under two other ids with controlled startedAt values.
    // "zzz-older" has the lexicographically largest id but the oldest startedAt;
    // "aaa-newer" has the smallest id but the newest startedAt -> it must win.
    copy_run_with(repo.path(), "base-run", "zzz-older", |r| {
        r["startedAt"] = json!("1999-01-01T00:00:00Z");
    });
    copy_run_with(repo.path(), "base-run", "aaa-newer", |r| {
        r["startedAt"] = json!("2999-01-01T00:00:00Z");
        r["finishedAt"] = json!("2999-01-01T00:00:01Z");
    });

    let out = atlas(repo.path(), &["proof", ".", "--json"]);
    assert_exit(&out, 0, "proof without --run");
    let p = parse_json(&out);
    assert_eq!(p["subject"]["runId"], "aaa-newer", "newest startedAt must be selected");
    assert_eq!(p["subject"]["runDir"], ".autoatlas/runs/aaa-newer");
    // the copied run's prompt file was copied along -> only no-before/after gaps? no: snapshots are intact.
    assert_eq!(p["validation"]["proofGapsCount"], 0);
    assert_eq!(p["outcome"]["verified"], true);

    // explicit --run still selects the named run
    let out = atlas(repo.path(), &["proof", ".", "--run", "base-run", "--json"]);
    assert_exit(&out, 0, "proof --run base-run");
    assert_eq!(parse_json(&out)["subject"]["runId"], "base-run");
    let out = atlas(repo.path(), &["proof", ".", "--run", "zzz-older", "--json"]);
    assert_exit(&out, 0, "proof --run zzz-older");
    assert_eq!(parse_json(&out)["subject"]["runId"], "zzz-older");

    // No runs at all: assessment artifacts exist (fresh audit), but .autoatlas/runs does not.
    let tmp = tempfile::tempdir().unwrap();
    write_config(tmp.path());
    write_file(tmp.path(), "src/app.js", "export function add(a, b) { return a + b; }\n");
    let assess = atlas(tmp.path(), &["assess", "."]);
    assert_exit(&assess, 0, "assess clean fixture (no run records)");
    let target = tmp.path().join("never.json");
    let out = atlas(tmp.path(), &["proof", ".", "--json", "--out", target.to_str().unwrap()]);
    assert_exit(&out, 2, "proof with no runs -> exit 2");
    assert!(out.stdout.is_empty(), "no partial JSON on stdout: {:?}", stdout(&out));
    assert!(
        stderr(&out).contains("run") && stderr(&out).contains("atlas rewrite"),
        "clear error expected, got: {}",
        stderr(&out)
    );
    assert!(!target.exists(), "a failed proof must not write --out");
}

// ---------------------------------------------------------------------------
// 4. legacy run without before/after: tolerated, null, flagged, gapped, no fabrication
// ---------------------------------------------------------------------------

#[test]
fn legacy_run_without_snapshots_is_projected_without_fabrication() {
    let (repo, _scripts) = passed_fixture("snap-run");
    copy_run_with(repo.path(), "snap-run", "legacy-run", |r| {
        for a in r["attempts"].as_array_mut().unwrap() {
            let o = a.as_object_mut().unwrap();
            o.remove("before");
            o.remove("after");
        }
    });

    let out = atlas(repo.path(), &["proof", ".", "--run", "legacy-run", "--json"]);
    assert_exit(&out, 0, "legacy run without snapshots still produces a proof");
    let p = parse_json(&out);

    let a = &p["changes"]["attempts"][0];
    assert!(a["before"].is_null(), "missing before must be null: {}", a["before"]);
    assert!(a["after"].is_null(), "missing after must be null: {}", a["after"]);
    assert_eq!(a["beforeAfterAvailable"], false);
    assert_eq!(a["snapshotStatus"], "missing");
    assert_eq!(a["verdict"], "PASS", "the attempt's own recorded verdict is still shown");
    assert_eq!(p["changes"]["beforeAfterAvailable"], false);
    assert_eq!(p["changes"]["legacySnapshot"], true);
    assert_eq!(p["changes"]["snapshotsRecorded"], 0);

    // verificationComplete comes only from final attempt.after -> not recorded -> null
    assert!(p["validation"]["verificationComplete"].is_null());
    assert_eq!(p["validation"]["verificationCompleteSource"], "notRecorded");
    let gaps = p["validation"]["gaps"].as_array().unwrap();
    let snap_gaps: Vec<&Value> = gaps.iter().filter(|g| g["kind"] == "before_after_missing").collect();
    assert_eq!(snap_gaps.len(), 1, "one gap for the snapshot-less attempt: {gaps:?}");
    assert!(
        snap_gaps[0]["message"].as_str().unwrap().contains("Attempt 1"),
        "{}",
        snap_gaps[0]["message"]
    );
    assert!(
        gaps.iter().any(|g| g["kind"] == "verification_incomplete"),
        "the evidence gap is still present: {gaps:?}"
    );
    assert_eq!(p["validation"]["proofGapsCount"], 1);
    assert_eq!(p["validation"]["evidenceGapsCount"], gaps.len() - 1);
    // nothing snapshot-like was invented
    assert!(p["changes"]["attempts"][0].get("diff").is_none());
    let raw = stdout(&out);
    assert!(!raw.contains("attempt_before_after"));
    assert!(!raw.contains("src/a.js|src/b.js"), "no snapshot fingerprints fabricated: {raw}");

    // The recorded gating fields still satisfy the recorded-pass rule, so verified is
    // true — verified is a recorded-outcome flag, NOT an evidence-completeness flag.
    // The missing snapshots are visible via beforeAfterAvailable / legacySnapshot / gaps.
    assert_eq!(p["outcome"]["verified"], true);
    assert!(p["outcome"]["reason"].as_str().unwrap().starts_with("recorded pass:"));
}

// ---------------------------------------------------------------------------
// 5. minimal legacy run missing the gating fields -> never verified
// ---------------------------------------------------------------------------

#[test]
fn minimal_legacy_run_without_gating_fields_is_not_verified() {
    let (repo, _scripts) = passed_fixture("min-base");
    let dir = run_dir(repo.path(), "minimal");
    fs::create_dir_all(&dir).unwrap();
    write_file(
        &dir,
        "run.json",
        r#"{"attempts":[{"attempt":1,"verdict":"PASS","promptFile":"attempt-01.prompt.md"}]}"#,
    );

    let out = atlas(repo.path(), &["proof", ".", "--run", "minimal", "--json"]);
    assert_exit(&out, 0, "minimal legacy run still produces a proof (exit 0 = reporter)");
    let p = parse_json(&out);

    assert_eq!(p["outcome"]["verified"], false);
    assert_eq!(p["outcome"]["verifiedKind"], "not_verified");
    let reason = p["outcome"]["reason"].as_str().unwrap();
    assert!(reason.starts_with("not verified:"), "{reason}");
    for expected in [
        "run.status is not recorded",
        "finalVerdict is not recorded",
        "policyViolations is not recorded",
        "outOfScopeFiles is not recorded",
        "budget.exceeded is not recorded",
    ] {
        assert!(reason.contains(expected), "reason {reason:?} should mention {expected:?}");
    }
    for b in p["outcome"]["basis"].as_array().unwrap() {
        assert_eq!(b["ok"], false, "no recorded gate may pass: {b}");
        assert!(b["recorded"].is_null(), "recorded must stay null: {b}");
    }
    assert!(p["subject"]["status"].is_null());
    assert!(p["outcome"]["status"].is_null());
    assert!(p["outcome"]["finalVerdict"].is_null());
    // no finalVerdict, no after snapshot -> the display verdict is "not recorded" too
    assert!(p["outcome"]["verdict"].is_null());
    assert_eq!(p["outcome"]["verdictSource"], "notRecorded");
    assert!(p["outcome"]["blocking"].is_null());
    assert_eq!(p["changes"]["changedFiles"], json!([]));
    assert_eq!(p["changes"]["changedPaths"], json!([]));
    assert_eq!(p["changes"]["scope"], json!([]));
    assert!(p["changes"]["budget"].is_null());
    assert_eq!(p["changes"]["legacySnapshot"], true);
    assert_eq!(p["changes"]["attempts"][0]["verdict"], "PASS");
    assert!(p["changes"]["attempts"][0]["before"].is_null());
    assert!(p["changes"]["attempts"][0]["after"].is_null());

    let gaps = p["validation"]["gaps"].as_array().unwrap();
    assert!(gaps.iter().any(|g| g["kind"] == "before_after_missing"), "{gaps:?}");
    assert!(
        gaps.iter().any(|g| g["kind"] == "prompt_file_missing"),
        "recorded promptFile that is absent must be a gap: {gaps:?}"
    );
}

// ---------------------------------------------------------------------------
// 6. missing / malformed runs and missing assessment artifacts -> exit 2
// ---------------------------------------------------------------------------

#[test]
fn missing_or_malformed_run_and_missing_assessment_exit_2() {
    let (repo, _scripts) = passed_fixture("good-run");

    // missing --run
    let out = atlas(repo.path(), &["proof", ".", "--run", "no-such-run", "--json"]);
    assert_exit(&out, 2, "missing run id");
    assert!(out.stdout.is_empty(), "no partial JSON: {:?}", stdout(&out));
    assert!(
        stderr(&out).contains("no-such-run"),
        "error should name the run: {}",
        stderr(&out)
    );

    // unsafe run id: path separators / traversal are rejected before any read
    for bad in ["../escape", "a/b", "a\\b", "..", "x:y"] {
        let out = atlas(repo.path(), &["proof", ".", "--run", bad, "--json"]);
        assert_exit(&out, 2, "unsafe run id");
        assert!(out.stdout.is_empty());
    }

    // malformed run JSON -> exit 2
    let bad_dir = run_dir(repo.path(), "bad-json");
    fs::create_dir_all(&bad_dir).unwrap();
    fs::write(bad_dir.join("run.json"), "{ this is not json").unwrap();
    let out = atlas(repo.path(), &["proof", ".", "--run", "bad-json", "--json"]);
    assert_exit(&out, 2, "malformed run JSON");
    assert!(out.stdout.is_empty());
    assert!(stderr(&out).contains("parse run record"), "stderr: {}", stderr(&out));

    // valid JSON but wrong field type -> exit 2, and --out is not written on failure
    fs::write(bad_dir.join("run.json"), r#"{"attempts":"not-an-array"}"#).unwrap();
    let never = repo.path().join("failed-out").join("never.json");
    let out = atlas(
        repo.path(),
        &["proof", ".", "--run", "bad-json", "--json", "--out", never.to_str().unwrap()],
    );
    assert_exit(&out, 2, "wrong-typed run record");
    assert!(out.stdout.is_empty());
    assert!(!never.exists(), "failed proof must not write --out");
    assert!(!never.parent().unwrap().exists(), "failed proof must not create --out parents");

    // JSON that is not an object -> exit 2
    fs::write(bad_dir.join("run.json"), "[1,2,3]").unwrap();
    let out = atlas(repo.path(), &["proof", ".", "--run", "bad-json", "--json"]);
    assert_exit(&out, 2, "run record is not an object");

    // assessment artifacts missing: run.json exists, assessment.json/project.map.json do not.
    let tmp = tempfile::tempdir().unwrap();
    write_file(tmp.path(), "src/app.js", "export function add(a, b) { return a + b; }\n");
    write_file(
        tmp.path(),
        ".autoatlas/runs/fresh/run.json",
        r#"{"runId":"fresh","status":"passed","finalVerdict":"PASS","startedAt":"2026-01-01T00:00:00Z","attempts":[]}"#,
    );
    let out = atlas(tmp.path(), &["proof", ".", "--run", "fresh", "--json"]);
    assert_exit(&out, 2, "missing assessment artifacts");
    let se = stderr(&out);
    assert!(se.contains("assessment") || se.contains("project map"), "stderr: {se}");
    assert!(se.contains("atlas audit"), "error should hint at `atlas audit`: {se}");
    assert!(out.stdout.is_empty());
    // and the failed projection created nothing (no auto-audit, no artifacts written)
    assert!(!tmp.path().join(".autoatlas/assessment.json").exists());
    assert!(!tmp.path().join(".autoatlas/project.map.json").exists());
}

// ---------------------------------------------------------------------------
// 7. verify: valid exit 0; tampered values exit 1
// ---------------------------------------------------------------------------

#[test]
fn verify_accepts_valid_proof_and_rejects_value_tampering() {
    let (repo, _scripts) = passed_fixture("verify-run");
    let proof_file = repo.path().join("proof.json");
    let made = atlas(
        repo.path(),
        &["proof", ".", "--run", "verify-run", "--json", "--out", proof_file.to_str().unwrap()],
    );
    assert_exit(&made, 0, "make proof");
    let proof = read_json(&proof_file);
    assert_eq!(fs::read(&proof_file).unwrap(), made.stdout);

    // valid -> exit 0 + machine report
    let valid = atlas(repo.path(), &["proof", "verify", proof_file.to_str().unwrap(), "--json"]);
    assert_exit(&valid, 0, "verify valid proof");
    let report = parse_json(&valid);
    assert_eq!(report["valid"], true);
    assert_eq!(report["errors"], json!([]));
    assert_eq!(report["hashMatches"], true);
    assert_eq!(report["proofHash"], proof["proofHash"]);
    assert_eq!(report["computedProofHash"], proof["proofHash"]);
    assert!(report["note"].as_str().unwrap().contains("NOT a signature"));

    // valid human output
    let valid_h = atlas(repo.path(), &["proof", "verify", proof_file.to_str().unwrap()]);
    assert_exit(&valid_h, 0, "verify valid proof (human)");
    assert!(stdout(&valid_h).contains("Proof OK"), "{}", stdout(&valid_h));

    // tamper outcome.verdict -> hash mismatch -> exit 1
    let mut t1 = proof.clone();
    t1["outcome"]["verdict"] = json!("PASS_WITH_ADVISORY");
    let f1 = repo.path().join("tampered-verdict.json");
    fs::write(&f1, serde_json::to_string_pretty(&t1).unwrap()).unwrap();
    let v = atlas(repo.path(), &["proof", "verify", f1.to_str().unwrap(), "--json"]);
    assert_exit(&v, 1, "tampered verdict");
    let r = parse_json(&v);
    assert_eq!(r["valid"], false);
    assert_eq!(r["hashMatches"], false);
    assert!(
        r["errors"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e.as_str().unwrap().contains("proofHash mismatch")),
        "report: {r}"
    );
    // invalid human output still exits 1
    let vh = atlas(repo.path(), &["proof", "verify", f1.to_str().unwrap()]);
    assert_exit(&vh, 1, "tampered verdict (human)");
    assert!(stdout(&vh).contains("Proof INVALID"), "{}", stdout(&vh));

    // tamper changes.changedFiles -> exit 1
    let mut t2 = proof.clone();
    t2["changes"]["changedFiles"][0]["path"] = json!("src/a.js");
    let f2 = repo.path().join("tampered-changes.json");
    fs::write(&f2, serde_json::to_string_pretty(&t2).unwrap()).unwrap();
    let v = atlas(repo.path(), &["proof", "verify", f2.to_str().unwrap(), "--json"]);
    assert_exit(&v, 1, "tampered changes");
    let r = parse_json(&v);
    assert_eq!(r["valid"], false);
    assert!(r["errors"].as_array().unwrap().iter().any(|e| e.as_str().unwrap().contains("proofHash mismatch")));

    // tamper proofHash only -> exit 1
    let mut t3 = proof.clone();
    t3["proofHash"] = json!("0".repeat(64));
    let f3 = repo.path().join("tampered-hash.json");
    fs::write(&f3, serde_json::to_string_pretty(&t3).unwrap()).unwrap();
    let v = atlas(repo.path(), &["proof", "verify", f3.to_str().unwrap(), "--json"]);
    assert_exit(&v, 1, "tampered proofHash");
    assert_eq!(parse_json(&v)["valid"], false);

    // verify is read-only: proof file + .autoatlas unchanged
    let atlas_dir = repo.path().join(".autoatlas");
    let before = snapshot_tree(&atlas_dir);
    let before_proof = fs::read(&proof_file).unwrap();
    let again = atlas(repo.path(), &["proof", "verify", proof_file.to_str().unwrap()]);
    assert_exit(&again, 0, "verify again");
    assert_eq!(snapshot_tree(&atlas_dir), before);
    assert_eq!(fs::read(&proof_file).unwrap(), before_proof);
}

// ---------------------------------------------------------------------------
// 8. proofHash is independently recomputable; internal consistency is checked
// ---------------------------------------------------------------------------

#[test]
fn verify_recomputes_hash_independently_and_checks_internal_consistency() {
    let (repo, _scripts) = passed_fixture("consist-run");
    let made = atlas(repo.path(), &["proof", ".", "--run", "consist-run", "--json"]);
    assert_exit(&made, 0, "make proof");
    let proof = parse_json(&made);

    // Independent reconstruction: sort keys recursively, compact, sha256, proofHash excluded.
    let mut body = proof.as_object().unwrap().clone();
    let stored = body.remove("proofHash").unwrap().as_str().unwrap().to_string();
    let recomputed = sha256_hex(canonical_json(&Value::Object(body)).as_bytes());
    assert_eq!(recomputed, stored, "test-side canonical sha256 must equal proofHash");
    assert_eq!(autoatlas::proof::compute_proof_hash(&proof).unwrap(), stored);
    // the hash must not be over the pretty/raw file text (whitespace/key order irrelevant)
    let pretty_body = serde_json::to_string_pretty(&proof).unwrap();
    assert_ne!(sha256_hex(pretty_body.as_bytes()), stored, "hash must be canonical, not over pretty text");

    // Reformatting (compact JSON, different whitespace) keeps the proof valid.
    let reformatted = repo.path().join("reformatted.json");
    fs::write(&reformatted, serde_json::to_string(&proof).unwrap()).unwrap();
    let v = atlas(repo.path(), &["proof", "verify", reformatted.to_str().unwrap(), "--json"]);
    assert_exit(&v, 0, "compact reformat is still valid (canonical body hash)");

    // Hash-consistent but internally inconsistent: flip verified, recompute the hash.
    let mut bad = proof.clone();
    bad["outcome"]["verified"] = json!(false);
    reseal(&mut bad);
    let bad_file = repo.path().join("inconsistent.json");
    fs::write(&bad_file, serde_json::to_string_pretty(&bad).unwrap()).unwrap();
    let v = atlas(repo.path(), &["proof", "verify", bad_file.to_str().unwrap(), "--json"]);
    assert_exit(&v, 1, "hash-consistent flipped verified must be rejected");
    let r = parse_json(&v);
    assert_eq!(r["valid"], false);
    assert_eq!(r["hashMatches"], true, "hash itself matches; semantic check must fail");
    let errors = r["errors"].as_array().unwrap();
    assert!(
        errors.iter().any(|e| e.as_str().unwrap().contains("outcome.verified")),
        "errors: {errors:?}"
    );

    // Hash-consistent but the basis was rewritten to justify a different outcome:
    // flip one basis recorded value without changing the others -> inconsistent.
    let mut bad2 = proof.clone();
    bad2["outcome"]["basis"][0]["recorded"] = json!("exhausted");
    reseal(&mut bad2);
    fs::write(&bad_file, serde_json::to_string_pretty(&bad2).unwrap()).unwrap();
    let v = atlas(repo.path(), &["proof", "verify", bad_file.to_str().unwrap(), "--json"]);
    assert_exit(&v, 1, "hash-consistent inconsistent basis must be rejected");
    let errors = parse_json(&v)["errors"].as_array().unwrap().clone();
    assert!(
        errors.iter().any(|e| e.as_str().unwrap().contains("outcome.basis")),
        "errors: {errors:?}"
    );

    // A required section removed + hash recomputed -> schema error.
    let mut missing = proof.clone();
    missing.as_object_mut().unwrap().remove("limitations");
    reseal(&mut missing);
    fs::write(&bad_file, serde_json::to_string_pretty(&missing).unwrap()).unwrap();
    let v = atlas(repo.path(), &["proof", "verify", bad_file.to_str().unwrap(), "--json"]);
    assert_exit(&v, 1, "missing limitations must be rejected");
    let r = parse_json(&v);
    assert_eq!(r["valid"], false);
    assert!(
        r["errors"].as_array().unwrap().iter().any(|e| {
            let s = e.as_str().unwrap();
            s.contains("limitations") || s.contains("schema")
        }),
        "report: {r}"
    );

    // Changing an artifact hash field and recomputing still fails format validation (bad hex).
    let mut bad3 = proof.clone();
    bad3["artifacts"][0]["sha256"] = json!("not-a-sha256");
    reseal(&mut bad3);
    fs::write(&bad_file, serde_json::to_string_pretty(&bad3).unwrap()).unwrap();
    let v = atlas(repo.path(), &["proof", "verify", bad_file.to_str().unwrap(), "--json"]);
    assert_exit(&v, 1, "bad artifact sha256 must be rejected");
    assert_eq!(parse_json(&v)["valid"], false);
}

// ---------------------------------------------------------------------------
// 9. verify: unreadable / invalid inputs and exit codes
// ---------------------------------------------------------------------------

#[test]
fn verify_exit_codes_for_unreadable_and_invalid_inputs() {
    let tmp = tempfile::tempdir().unwrap();

    // missing file -> unreadable -> exit 2, error on stderr, no report on stdout
    let out = atlas(tmp.path(), &["proof", "verify", "does-not-exist.json", "--json"]);
    assert_exit(&out, 2, "verify missing file");
    assert!(out.stdout.is_empty(), "unreadable input must not print a report: {:?}", stdout(&out));
    assert!(stderr(&out).contains("read proof file"), "stderr: {}", stderr(&out));

    // readable file that is not JSON -> invalid proof -> exit 1 + report
    let bad = tmp.path().join("bad.json");
    fs::write(&bad, "{ nope").unwrap();
    let out = atlas(tmp.path(), &["proof", "verify", bad.to_str().unwrap(), "--json"]);
    assert_exit(&out, 1, "verify malformed JSON");
    let r = parse_json(&out);
    assert_eq!(r["valid"], false);
    assert_eq!(r["hashMatches"], false);
    assert!(
        r["errors"][0].as_str().unwrap().contains("invalid JSON"),
        "report: {r}"
    );

    // valid JSON, wrong kind / not a proof -> exit 1
    let wrong = tmp.path().join("wrong-kind.json");
    fs::write(
        &wrong,
        json!({"schemaVersion": "1", "kind": "something.else", "proofHash": "x"}).to_string(),
    )
    .unwrap();
    let out = atlas(tmp.path(), &["proof", "verify", wrong.to_str().unwrap(), "--json"]);
    assert_exit(&out, 1, "verify wrong kind");
    let r = parse_json(&out);
    assert_eq!(r["valid"], false);
    assert!(!r["errors"].as_array().unwrap().is_empty());

    // valid JSON array -> exit 1
    let arr = tmp.path().join("array.json");
    fs::write(&arr, "[1,2,3]").unwrap();
    let out = atlas(tmp.path(), &["proof", "verify", arr.to_str().unwrap(), "--json"]);
    assert_exit(&out, 1, "verify JSON array");
    let r = parse_json(&out);
    assert_eq!(r["valid"], false);
    assert!(r["errors"][0].as_str().unwrap().contains("not a JSON object"), "report: {r}");

    // empty object -> missing kind/schema/proofHash -> exit 1
    let empty = tmp.path().join("empty.json");
    fs::write(&empty, "{}").unwrap();
    let out = atlas(tmp.path(), &["proof", "verify", empty.to_str().unwrap(), "--json"]);
    assert_exit(&out, 1, "verify empty object");
    assert_eq!(parse_json(&out)["valid"], false);

    // bad proofHash format (not 64 lower-case hex) with recomputed structure absent -> exit 1
    let hashfmt = tmp.path().join("bad-hash.json");
    fs::write(&hashfmt, json!({"proofHash": "ABC"}).to_string()).unwrap();
    let out = atlas(tmp.path(), &["proof", "verify", hashfmt.to_str().unwrap(), "--json"]);
    assert_exit(&out, 1, "verify bad proofHash format");
    let r = parse_json(&out);
    assert!(
        r["errors"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e.as_str().unwrap().contains("proofHash is not a 64-character lowercase sha256 hex")),
        "report: {r}"
    );

    // CLI usage error: verify without FILE -> clap error, exit 2
    let out = atlas(tmp.path(), &["proof", "verify"]);
    assert_eq!(out.status.code(), Some(2), "missing FILE must be a usage error (exit 2)");
    // unknown flag for the proof subcommand -> usage error exit 2
    let out = atlas(tmp.path(), &["proof", "verify", bad.to_str().unwrap(), "--nope"]);
    assert_eq!(out.status.code(), Some(2), "unknown flag must be a usage error (exit 2)");
}

// ---------------------------------------------------------------------------
// 10. a failed recorded run still yields a proof, but verified=false + reason
// ---------------------------------------------------------------------------

#[test]
fn failed_run_produces_proof_with_verified_false_and_reason() {
    let repo = cycle_fixture();
    let scripts = tempfile::tempdir().unwrap();
    let script = agent_script(scripts.path(), "/* deliberately leave the cycle in place */");
    let cmd = agent_cmd(&script, &scripts.path().join("evidence"));
    let out = atlas(
        repo.path(),
        &[
            "rewrite",
            ".",
            "--agent-cmd",
            &cmd,
            "--id",
            "proof-fail",
            "--max-attempts",
            "1",
            "--json",
        ],
    );
    assert_exit(&out, 1, "an agent that never fixes must exhaust (exit 1)");
    let rec = parse_json(&out);
    assert_eq!(rec["status"], "exhausted", "record: {rec}");
    let assess = atlas(repo.path(), &["assess", "."]);
    assert_exit(&assess, 0, "assess writes assessment artifacts for evidence");

    let out = atlas(repo.path(), &["proof", ".", "--run", "proof-fail", "--json"]);
    assert_exit(&out, 0, "proof of a failed run is still produced (reporter, not a gate)");
    let p = parse_json(&out);

    assert_eq!(p["subject"]["status"], "exhausted");
    assert_eq!(p["outcome"]["status"], "exhausted");
    assert_eq!(p["outcome"]["verified"], false);
    assert_eq!(p["outcome"]["verifiedKind"], "not_verified");
    let reason = p["outcome"]["reason"].as_str().unwrap();
    assert!(reason.starts_with("not verified:"), "{reason}");
    assert!(
        reason.contains("run.status") && reason.contains("exhausted"),
        "reason must name the recorded status: {reason}"
    );
    // the fixture's exhausted run records BLOCKED as finalVerdict
    assert_eq!(p["outcome"]["finalVerdict"], "BLOCKED");
    assert_eq!(p["outcome"]["verdict"], "BLOCKED");
    let basis = p["outcome"]["basis"].as_array().unwrap();
    assert_eq!(basis[0]["id"], "runStatusPassed");
    assert_eq!(basis[0]["ok"], false);
    assert_eq!(basis[0]["recorded"], "exhausted");
    assert_eq!(basis[1]["id"], "finalVerdictPassOrAdvisory");
    assert_eq!(basis[1]["ok"], false);
    assert_eq!(basis[1]["recorded"], "BLOCKED");
    assert_eq!(basis[2]["ok"], true, "no policy violations were recorded");
    assert_eq!(basis[3]["ok"], true, "no out-of-scope files were recorded");
    assert_eq!(basis[4]["ok"], true, "the budget was not exceeded");

    // real recorded snapshots: the cycle was still blocking before and after
    let a = &p["changes"]["attempts"][0];
    assert_eq!(a["beforeAfterAvailable"], true);
    assert_eq!(a["before"]["verdict"], "BLOCKED");
    assert_eq!(a["after"]["verdict"], "BLOCKED");
    assert_eq!(a["after"]["blocking"], 1);
    // the recorded changedFiles is a real diff of the unchanged workspace (none)
    assert_eq!(p["changes"]["changedFiles"], json!([]));

    // verified=false is NOT tampering: a well-formed proof of a failed run verifies OK
    let file = repo.path().join("failed-proof.json");
    fs::write(&file, &out.stdout).unwrap();
    let v = atlas(repo.path(), &["proof", "verify", file.to_str().unwrap(), "--json"]);
    assert_exit(&v, 0, "well-formed proof with verified=false must verify as self-consistent");
    let r = parse_json(&v);
    assert_eq!(r["valid"], true);
    assert_eq!(r["errors"], json!([]));
}

// ---------------------------------------------------------------------------
// 11. verified requires every recorded condition; PASS_WITH_ADVISORY is accepted
// ---------------------------------------------------------------------------

#[test]
fn verified_gate_requires_every_recorded_condition() {
    let (repo, _scripts) = passed_fixture("gate-base");

    type Mutation = fn(&mut Value);
    let cases: Vec<(&str, Mutation, &str)> = vec![
        (
            "status-failed",
            |r| {
                r["status"] = json!("violation");
            },
            "run.status is \"violation\" (not \"passed\")",
        ),
        (
            "verdict-blocked",
            |r| {
                r["finalVerdict"] = json!("BLOCKED");
            },
            "finalVerdict is \"BLOCKED\"",
        ),
        (
            "out-of-scope",
            |r| {
                r["outOfScopeFiles"] = json!(["src/other.js"]);
            },
            "outOfScopeFiles recorded 1 file(s)",
        ),
        (
            "policy-violation",
            |r| {
                r["policyViolations"] = json!([".autoatlas/quality.yaml"]);
            },
            "policyViolations recorded 1 file(s)",
        ),
        (
            "budget-exceeded",
            |r| {
                r["budget"]["exceeded"] = json!(true);
            },
            "budget.exceeded is true",
        ),
        (
            "budget-missing",
            |r| {
                r.as_object_mut().unwrap().remove("budget");
            },
            "budget.exceeded is not recorded",
        ),
        (
            "policy-missing",
            |r| {
                r.as_object_mut().unwrap().remove("policyViolations");
            },
            "policyViolations is not recorded",
        ),
        (
            "out-of-scope-missing",
            |r| {
                r.as_object_mut().unwrap().remove("outOfScopeFiles");
            },
            "outOfScopeFiles is not recorded",
        ),
        (
            "final-verdict-missing",
            |r| {
                r.as_object_mut().unwrap().remove("finalVerdict");
            },
            "finalVerdict is not recorded",
        ),
    ];

    let mut checked = 0usize;
    for (name, mutate, expect_reason) in cases {
        let id = format!("gate-{name}");
        copy_run_with(repo.path(), "gate-base", &id, mutate);
        let out = atlas(repo.path(), &["proof", ".", "--run", &id, "--json"]);
        assert_exit(&out, 0, &format!("proof for gate case {name}"));
        let p = parse_json(&out);
        assert_eq!(p["outcome"]["verified"], false, "{name}: {p}");
        assert_eq!(p["outcome"]["verifiedKind"], "not_verified", "{name}");
        let reason = p["outcome"]["reason"].as_str().unwrap();
        assert!(
            reason.starts_with("not verified:") && reason.contains(expect_reason),
            "{name}: reason {reason:?} should contain {expect_reason:?}"
        );
        // at least one basis check must be ok=false
        assert!(
            p["outcome"]["basis"].as_array().unwrap().iter().any(|b| b["ok"] == false),
            "{name}: basis: {}",
            p["outcome"]["basis"]
        );
        // and the proof is still self-consistent
        let file = repo.path().join(format!("gate-{name}.json"));
        fs::write(&file, &out.stdout).unwrap();
        let v = atlas(repo.path(), &["proof", "verify", file.to_str().unwrap(), "--json"]);
        assert_exit(&v, 0, &format!("proof for gate case {name} must verify"));
        checked += 1;
    }
    assert_eq!(checked, 9);

    // PASS_WITH_ADVISORY is accepted by the recorded-outcome rule (verbatim verdict kept).
    copy_run_with(repo.path(), "gate-base", "gate-advisory", |r| {
        r["finalVerdict"] = json!("PASS_WITH_ADVISORY");
    });
    let out = atlas(repo.path(), &["proof", ".", "--run", "gate-advisory", "--json"]);
    assert_exit(&out, 0, "advisory verdict proof");
    let p = parse_json(&out);
    assert_eq!(p["outcome"]["finalVerdict"], "PASS_WITH_ADVISORY");
    assert_eq!(p["outcome"]["verdict"], "PASS_WITH_ADVISORY");
    assert_eq!(p["outcome"]["verified"], true, "PASS_WITH_ADVISORY is allowed: {p}");
    assert_eq!(p["outcome"]["basis"][1]["recorded"], "PASS_WITH_ADVISORY");
    assert_eq!(p["outcome"]["basis"][1]["ok"], true);
    assert!(p["outcome"]["reason"].as_str().unwrap().contains("finalVerdict=PASS_WITH_ADVISORY"));
}

// ---------------------------------------------------------------------------
// 12. validation.commands are projected from executed checks only (never config)
// ---------------------------------------------------------------------------

#[test]
fn command_checks_come_from_executed_evidence_not_from_configuration() {
    let (repo, _scripts) = passed_fixture_with_config("cmd-run", PASSING_COMMAND_YAML, true);

    // (a) plain re-assess (no --run-commands): the configured command was NOT executed,
    // so the assessment has no executedChecks -> the proof must claim no command.
    let plain = atlas(repo.path(), &["assess", "."]);
    assert_exit(&plain, 0, "plain assess (no --run-commands)");
    let out = atlas(repo.path(), &["proof", ".", "--run", "cmd-run", "--json"]);
    assert_exit(&out, 0, "proof after plain assess");
    let p = parse_json(&out);
    assert_eq!(p["validation"]["commands"], json!([]), "configured but not executed -> no command claimed");
    assert_eq!(p["validation"]["checksExecuted"], 0);
    let gaps = p["validation"]["gaps"].as_array().unwrap();
    assert!(
        gaps.iter().any(|g| g["kind"] == "verification_incomplete"),
        "unexecuted required command coverage must be a gap: {gaps:?}"
    );
    assert!(
        !p["evidenceRefs"]["evidenceIds"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v.as_str().unwrap().starts_with("command:")),
        "no command event may be referenced: {}",
        p["evidenceRefs"]["evidenceIds"]
    );

    // (b) re-assess WITH --run-commands: the passing command is really executed and
    // recorded; the proof mirrors its command_check event with real fields.
    let ran = atlas(repo.path(), &["assess", ".", "--run-commands"]);
    assert_exit(&ran, 0, "assess --run-commands");
    let out = atlas(repo.path(), &["proof", ".", "--run", "cmd-run", "--json"]);
    assert_exit(&out, 0, "proof after running commands");
    let p = parse_json(&out);
    let cmds = p["validation"]["commands"].as_array().unwrap();
    assert_eq!(cmds.len(), 1, "exactly the one executed command_check: {}", p["validation"]["commands"]);
    let c = &cmds[0];
    assert_eq!(c["evidenceId"], "command:smoke-pass");
    assert_eq!(c["id"], "smoke-pass");
    assert_eq!(c["command"], "node -e \"process.exit(0)\"");
    assert_eq!(c["status"], "pass");
    assert_eq!(c["exitCode"], 0);
    assert!(c["durationMs"].is_u64(), "real duration recorded: {c}");
    assert_eq!(c["required"], true);
    assert_eq!(p["validation"]["checksExecuted"], 1);
    assert_eq!(p["validation"]["checksPassed"], 1);
    assert_eq!(p["validation"]["checksFailed"], 0);
    assert_eq!(p["validation"]["checksTimedOut"], 0);
    assert_eq!(p["validation"]["checksUnknownStatus"], 0);
    assert_eq!(p["validation"]["evidenceGapsCount"], 0, "command coverage is complete now: {}", p["validation"]["gaps"]);
    assert_eq!(p["validation"]["proofGapsCount"], 0);
    assert_eq!(p["validation"]["gaps"], json!([]), "no gaps once the required command was executed");
    assert!(
        p["evidenceRefs"]["evidenceIds"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "command:smoke-pass"),
        "the command_check event must be referenced: {}",
        p["evidenceRefs"]["evidenceIds"]
    );
    // the run itself did not ask for commands (recorded runCommands flag on the run),
    // while validation.commands reflects the current assessment executedChecks; the
    // proof keeps the run flag and the command list separate and honest.
    assert_eq!(p["subject"]["runCommands"], true, "fixture rewrite ran with --run-commands");
}

// ---------------------------------------------------------------------------
// 13. prompt / approval: recorded hashes and metadata only, never a signature
// ---------------------------------------------------------------------------

#[test]
fn prompt_and_approval_hashes_are_recorded_metadata_not_signatures() {
    let (repo, _scripts) = passed_fixture("task-run");
    let prompt_text = "Fix the import cycle in src/b.js.\nKeep the change in scope.\n";
    write_file(repo.path(), ".autoatlas/prompts/task-1.md", prompt_text);
    let prompt_hash = sha256_hex(prompt_text.as_bytes());
    let applied = json!({
        "schemaVersion": "1",
        "kind": "autoatlas.auto_prompt_applied",
        "id": "task-1",
        "hash": prompt_hash,
        "evidenceHash": "recorded-evidence-hash-placeholder",
        "appliedAt": "2027-01-01T00:00:00Z",
        "appliedBy": "user",
        "activePrompt": ".autoatlas/prompts/task-1.md",
        "draftPrompt": ".autoatlas/auto/prompts/task-1.md",
        "draftMetadata": ".autoatlas/auto/prompts/task-1.json"
    });
    write_file(
        repo.path(),
        ".autoatlas/auto/prompts/task-1.applied.json",
        &serde_json::to_string_pretty(&applied).unwrap(),
    );
    // Attach the recorded task id to the run record (a task-based run records `task`).
    let run_file = run_dir(repo.path(), "task-run").join("run.json");
    let mut rec = read_json(&run_file);
    rec["task"] = json!("task-1");
    fs::write(&run_file, serde_json::to_string_pretty(&rec).unwrap()).unwrap();

    let out = atlas(repo.path(), &["proof", ".", "--run", "task-run", "--json"]);
    assert_exit(&out, 0, "proof for a task-based run");
    let p = parse_json(&out);

    assert_eq!(p["subject"]["task"], "task-1");
    let prompt = &p["evidenceRefs"]["prompt"];
    assert_eq!(prompt["task"], "task-1");
    assert_eq!(prompt["activePrompt"]["path"], ".autoatlas/prompts/task-1.md");
    assert_eq!(prompt["activePrompt"]["sha256"], prompt_hash);
    assert_eq!(prompt["activePrompt"]["bytes"], prompt_text.len() as u64);

    let approval = &p["evidenceRefs"]["approval"];
    assert_eq!(approval["path"], ".autoatlas/auto/prompts/task-1.applied.json");
    assert_eq!(approval["activePromptHash"], prompt_hash, "hash from the applied record");
    assert_eq!(approval["appliedAt"], "2027-01-01T00:00:00Z");
    assert_eq!(approval["activePromptSha256"], prompt_hash);
    assert_eq!(approval["activePromptHashMatches"], true);
    assert!(approval["note"].as_str().unwrap().contains("not a signature"));
    assert!(
        approval["note"].as_str().unwrap().contains("not an identity proof"),
        "approval metadata must not claim identity: {approval}"
    );

    // artifacts include both prompt files with matching sha256/bytes
    let arts = p["artifacts"].as_array().unwrap();
    let active_art = arts
        .iter()
        .find(|a| a["path"] == ".autoatlas/prompts/task-1.md")
        .expect("active prompt artifact");
    assert_eq!(active_art["sha256"], prompt_hash);
    assert_eq!(active_art["role"], "activePrompt");
    let applied_art = arts
        .iter()
        .find(|a| a["path"] == ".autoatlas/auto/prompts/task-1.applied.json")
        .expect("applied record artifact");
    assert_eq!(applied_art["role"], "appliedPromptRecord");
    // the prompt text itself is never copied; only hashes/sizes are
    assert!(!stdout(&out).contains("Fix the import cycle in src/b.js"));
    // gaps: none from the prompt path (active prompt, attempt prompt, applied record all exist)
    assert_eq!(p["validation"]["proofGapsCount"], 0, "gaps: {}", p["validation"]["gaps"]);

    // The active prompt changed after the proof/approval was recorded:
    // the new proof must expose the mismatch as a gap and keep both hashes.
    write_file(repo.path(), ".autoatlas/prompts/task-1.md", "A different prompt was written later.\n");
    let out2 = atlas(repo.path(), &["proof", ".", "--run", "task-run", "--json"]);
    assert_exit(&out2, 0, "proof after the active prompt changed");
    let p2 = parse_json(&out2);
    let a2 = &p2["evidenceRefs"]["approval"];
    assert_eq!(a2["activePromptHash"], prompt_hash, "recorded hash is still the applied record's hash");
    assert_eq!(a2["activePromptHashMatches"], false, "current prompt no longer matches the recorded hash");
    assert_ne!(a2["activePromptSha256"], prompt_hash);
    assert_ne!(p2["proofHash"], p["proofHash"], "the changed prompt hash changes the proof body/hash");
    let gaps2 = p2["validation"]["gaps"].as_array().unwrap();
    assert!(
        gaps2.iter().any(|g| g["kind"] == "approval_prompt_hash_mismatch"),
        "mismatch must be a gap: {gaps2:?}"
    );
    assert_eq!(p2["validation"]["proofGapsCount"], 1);
    // both proofs still verify: the second one truthfully records the mismatch
    for (name, value) in [("task-proof-1.json", &p), ("task-proof-2.json", &p2)] {
        let f = repo.path().join(name);
        fs::write(&f, serde_json::to_string_pretty(value).unwrap()).unwrap();
        let v = atlas(repo.path(), &["proof", "verify", f.to_str().unwrap(), "--json"]);
        assert_exit(&v, 0, name);
    }
}
