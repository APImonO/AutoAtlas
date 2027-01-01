//! Contract tests for the read-only evidence-chain projection
//! (`atlas evidence`, plan v3 A3).
//!
//! Covered here:
//! * schema / hierarchy: root -> module -> finding -> evidence, stable ids,
//!   all `childIds` / `evidenceIds` references resolve, status rules;
//! * the demo: 15 module nodes, 9 finding nodes (8 blocked + 1 advisory),
//!   `verification_incomplete` gap and untouched `unknowns`;
//! * determinism (same artifacts => byte-identical JSON) and read-only
//!   behavior (assessment / map / sarif bytes and the whole `.autoatlas`
//!   tree are unchanged by `atlas evidence`, and old `audit` output is
//!   unchanged);
//! * `--out` (pretty JSON, parent dirs created, byte-equal to `--json`
//!   stdout), human output counts, default PATH `.`;
//! * missing / corrupt artifacts and missing / invalid `--run` -> exit 2;
//! * `--run` projection: status mapping, attempt events, adjacent-attempt
//!   comparisons limited to recorded fields (never a fabricated file diff),
//!   gaps for missing verdicts; without `--run` run directories are not read;
//! * executed command checks -> `command_check` evidence linked from the
//!   command finding; unassigned findings -> synthetic module + gap;
//! * imported SARIF findings -> `sarif` evidence events.
//!
//! Fixtures are throw-away temp directories (a copy of
//! `examples/polyglot-demo` or small self-built repos); the checked-in demo
//! and its `.autoatlas/` artifacts are never modified.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{json, Value};

const CLEAN_JS: &str = "export function add(a, b) { return a + b; }\n";

/// A required external command that fails with exit 3 (same pattern as the
/// existing tests/audit.rs, tests/quality.rs harnesses).
const FAILING_COMMAND_YAML: &str = r#"schemaVersion: "0.2"
commands:
  - id: must-fail
    command: "node -e \"console.error('gate boom');process.exit(3)\""
    timeoutSecs: 30
    required: true
    dimension: correctness
"#;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn atlas(cwd: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_atlas"))
        .args(args)
        .current_dir(cwd)
        .env_remove("ATLAS_AGENT_CMD")
        .env_remove("AUTOATLAS_AGENT_CMD")
        .output()
        .expect("run atlas binary")
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).to_string()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).to_string()
}

fn exit_code(out: &Output) -> i32 {
    out.status.code().unwrap_or(-1)
}

fn assert_exit(out: &Output, expected: i32, what: &str) {
    assert_eq!(
        exit_code(out),
        expected,
        "{what}: expected exit {expected}, got {}\n--- stdout ---\n{}\n--- stderr ---\n{}",
        exit_code(out),
        stdout(out),
        stderr(out)
    );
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

fn write_file(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, content).unwrap();
}

fn example_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("examples").join("polyglot-demo")
}

fn copy_dir_all(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap();
    for entry in fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        let to = dst.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir_all(&entry.path(), &to);
        } else {
            fs::copy(entry.path(), &to).unwrap();
        }
    }
}

/// Temp copy of the checked-in demo (including its `.autoatlas` seed).
fn demo_copy() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("polyglot-demo");
    copy_dir_all(&example_dir(), &root);
    (tmp, root)
}

/// Temp demo copy with freshly generated artifacts from `atlas audit`.
fn audited_demo() -> (tempfile::TempDir, PathBuf) {
    let (tmp, root) = demo_copy();
    let out = atlas(&root, &["audit", ".", "--json"]);
    // audit mirrors gate: the demo is BLOCKED => exit 1, while artifacts are
    // still written. Evidence later reports that verdict with exit 0.
    assert_exit(&out, 1, "audit demo copy (expected BLOCKED)");
    (tmp, root)
}

fn nodes_of<'a>(bundle: &'a Value, kind: &str) -> Vec<&'a Value> {
    bundle["nodes"]
        .as_array()
        .expect("nodes array")
        .iter()
        .filter(|n| n["kind"] == kind)
        .collect()
}

fn evidence_by_id<'a>(bundle: &'a Value, id: &str) -> Option<&'a Value> {
    bundle["evidence"]
        .as_array()
        .expect("evidence array")
        .iter()
        .find(|e| e["id"] == id)
}

fn assert_relative_path(p: &str) {
    let bytes = p.as_bytes();
    let drive_absolute = bytes.len() >= 2 && bytes[1] == b':';
    assert!(
        !p.starts_with('/') && !p.starts_with("\\\\") && !drive_absolute,
        "expected a relative path, got {p:?}"
    );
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

// ---------------------------------------------------------------------------
// 1. Schema, hierarchy and statuses on the demo
// ---------------------------------------------------------------------------

#[test]
fn demo_bundle_schema_hierarchy_and_statuses() {
    let (_tmp, root) = audited_demo();
    // A reporter, not a gate: BLOCKED is still exit 0.
    let out = atlas(&root, &["evidence", ".", "--json"]);
    assert_exit(&out, 0, "evidence --json exits 0 even though verdict is BLOCKED");

    let text = stdout(&out);
    let bundle: Value = serde_json::from_str(&text).expect("stdout is valid JSON");
    let assessment = read_json(&root.join(".autoatlas").join("assessment.json"));

    assert_eq!(bundle["schemaVersion"], "1");
    assert_eq!(bundle["kind"], "autoatlas.evidence");
    assert_eq!(
        bundle["generatedAt"], assessment["generatedAt"],
        "generatedAt must be copied from the artifact, not the wall clock"
    );
    assert_eq!(bundle["verdict"], "BLOCKED");
    assert_eq!(bundle["repo"]["name"], "polyglot-demo");
    assert_eq!(bundle["subject"]["kind"], "audit");
    assert_eq!(bundle["subject"]["path"], ".");
    assert!(bundle["subject"].get("runId").is_none(), "no runId without --run");

    // No machine-specific absolute project root is embedded anywhere.
    let root_text = root.to_string_lossy().to_string();
    assert!(!text.contains(&root_text), "bundle must not embed the project root path");
    assert!(
        !text.contains(&root_text.replace('\\', "\\\\")),
        "bundle must not embed the JSON-escaped project root path"
    );

    let nodes = bundle["nodes"].as_array().expect("nodes array");
    let by_id: BTreeMap<&str, &Value> = nodes.iter().map(|n| (n["id"].as_str().unwrap(), n)).collect();
    assert_eq!(by_id.len(), nodes.len(), "node ids are unique");

    let root_node = by_id.get("root").expect("root node");
    assert_eq!(root_node["kind"], "audit");
    assert_eq!(root_node["status"], "blocked");

    let modules = nodes_of(&bundle, "module");
    let findings = nodes_of(&bundle, "finding");
    assert_eq!(modules.len(), 15, "one module node per project.map module");
    assert_eq!(findings.len(), 9, "all assessed findings are projected");
    assert_eq!(findings.iter().filter(|n| n["status"] == "blocked").count(), 8);
    assert_eq!(findings.iter().filter(|n| n["status"] == "advisory").count(), 1);
    assert_eq!(modules.iter().filter(|n| n["status"] == "blocked").count(), 4);
    assert_eq!(modules.iter().filter(|n| n["status"] == "advisory").count(), 1);
    assert_eq!(modules.iter().filter(|n| n["status"] == "pass").count(), 10);
    assert_eq!(nodes_of(&bundle, "attempt").len(), 0, "no attempts without --run");
    assert_eq!(nodes.len(), 1 + 15 + 9, "root + modules + findings, nothing synthetic for the demo");

    // The module ids are exactly the project.map module ids.
    let map = read_json(&root.join(".autoatlas").join("project.map.json"));
    let map_ids: BTreeSet<String> = map["modules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["id"].as_str().unwrap().to_string())
        .collect();
    let module_ids: BTreeSet<String> = modules.iter().map(|n| n["id"].as_str().unwrap().to_string()).collect();
    assert_eq!(map_ids, module_ids);

    // Root children are all modules (ordered by module id), and root evidence
    // is repository-level gate verdict.
    let root_children: Vec<&str> = root_node["childIds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(root_children, modules.iter().map(|n| n["id"].as_str().unwrap()).collect::<Vec<_>>());
    assert!(root_node["evidenceIds"].as_array().unwrap().iter().any(|v| v == "gate:verdict"));

    // Every reference resolves; every node carries arrays; paths are relative.
    for n in nodes {
        for key in ["childIds", "evidenceIds"] {
            assert!(n[key].is_array(), "{} must be an array on {}", key, n["id"]);
        }
        for cid in n["childIds"].as_array().unwrap() {
            let c = by_id
                .get(cid.as_str().unwrap())
                .unwrap_or_else(|| panic!("dangling childId {cid} on {}", n["id"]));
            if n["kind"] == "module" {
                assert_eq!(c["kind"], "finding", "module children must be findings");
                assert_eq!(c["module"], n["id"], "finding.module must point at its parent module");
            }
        }
        for eid in n["evidenceIds"].as_array().unwrap() {
            assert!(
                evidence_by_id(&bundle, eid.as_str().unwrap()).is_some(),
                "dangling evidenceId {eid} on {}",
                n["id"]
            );
        }
        if let Some(p) = n.get("path").and_then(|v| v.as_str()) {
            assert_relative_path(p);
        }
    }

    // Module status rule: any blocking child -> blocked; else any advisory
    // child -> advisory; else UNKNOWN verdict -> unknown; else pass.
    for m in &modules {
        let children: Vec<&str> = m["childIds"]
            .as_array()
            .unwrap()
            .iter()
            .map(|id| by_id[id.as_str().unwrap()]["status"].as_str().unwrap())
            .collect();
        let expected = if children.contains(&"blocked") {
            "blocked"
        } else if children.contains(&"advisory") {
            "advisory"
        } else if assessment["verdict"] == "UNKNOWN" {
            "unknown"
        } else {
            "pass"
        };
        assert_eq!(m["status"], expected, "module {} status", m["id"]);
    }

    // Finding nodes: stable id, owning module + parent link, >=1 rule evidence
    // event with ruleId / fingerprint / severity / message / evidence.
    for f in &findings {
        let module_id = f["module"].as_str().expect("finding has owning module");
        let parent = by_id.get(module_id).expect("finding parent exists");
        assert_eq!(parent["kind"], "module");
        assert!(
            parent["childIds"].as_array().unwrap().iter().any(|c| c == &f["id"]),
            "finding {} must be listed in parent childIds",
            f["id"]
        );
        let status = f["status"].as_str().unwrap();
        assert!(status == "blocked" || status == "advisory", "finding status {status}");
        assert_eq!(f["childIds"], json!([]));
        assert_relative_path(f["path"].as_str().expect("demo findings have a file"));

        let ev_ids = f["evidenceIds"].as_array().unwrap();
        assert!(!ev_ids.is_empty(), "finding {} has no evidence", f["id"]);
        let mut has_rule_evidence = false;
        for ev_id in ev_ids {
            let ev = evidence_by_id(&bundle, ev_id.as_str().unwrap()).expect("evidenceId resolves");
            if ev["kind"] == "static_finding" || ev["kind"] == "sarif" {
                has_rule_evidence = true;
                assert_eq!(ev["status"], f["status"]);
                for key in ["ruleId", "fingerprint", "severity", "message", "evidence"] {
                    let val = ev.get(key).and_then(|v| v.as_str());
                    assert!(
                        val.is_some_and(|s| !s.is_empty()),
                        "finding evidence {} must carry non-empty {key}: {ev}",
                        ev["id"]
                    );
                }
                assert_eq!(ev["provenance"], "local");
                assert_eq!(ev["recorded"], true);
            }
        }
        assert!(has_rule_evidence, "finding {} needs static_finding or sarif evidence", f["id"]);
    }

    // Repository-level gate verdict event.
    let gate = evidence_by_id(&bundle, "gate:verdict").expect("gate verdict event");
    assert_eq!(gate["kind"], "gate_verdict");
    assert_eq!(gate["status"], "blocked");
    assert_eq!(gate["verdict"], "BLOCKED");
    assert_eq!(gate["blockingCount"], 8);
    assert_eq!(gate["advisoryCount"], 1);
    assert_eq!(gate["provenance"], "local");
    assert_eq!(gate["recorded"], true);

    // Deterministic ordering: evidence by id, gaps by id; unknowns copied.
    let ev_ids: Vec<&str> = bundle["evidence"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap())
        .collect();
    let mut sorted = ev_ids.clone();
    sorted.sort();
    assert_eq!(ev_ids, sorted, "evidence[] sorted by id");
    let gap_ids: Vec<&str> = bundle["gaps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["id"].as_str().unwrap())
        .collect();
    let mut sorted_gaps = gap_ids.clone();
    sorted_gaps.sort();
    assert_eq!(gap_ids, sorted_gaps, "gaps[] sorted by id");
    assert_eq!(bundle["unknowns"], assessment["unknowns"], "unknowns copied verbatim");
    assert_eq!(bundle["unknowns"].as_array().unwrap().len(), 5);
    assert_eq!(bundle["comparisons"], json!([]));
}

// ---------------------------------------------------------------------------
// 2. Gaps / unknowns semantics on the demo
// ---------------------------------------------------------------------------

#[test]
fn demo_reports_incomplete_verification_as_gap_not_pass() {
    let (_tmp, root) = audited_demo();
    let bundle = parse_json(&atlas(&root, &["evidence", ".", "--json"]));
    let assessment = read_json(&root.join(".autoatlas").join("assessment.json"));
    assert_eq!(assessment["verification"]["evidenceComplete"], false);
    assert_eq!(assessment["verification"]["strict"], false);

    let gaps = bundle["gaps"].as_array().expect("gaps array");
    let g = gaps
        .iter()
        .find(|g| g["kind"] == "verification_incomplete")
        .expect("verification_incomplete gap");
    assert_eq!(g["id"], "gap:verification-incomplete");
    let msg = g["message"].as_str().unwrap();
    assert!(msg.contains("reasons=["), "gap message names reasons: {msg}");
    assert!(msg.contains("no required command gate is configured"), "gap message includes the reason: {msg}");
    assert!(msg.contains("missingRequired=[]"), "gap message includes missingRequired: {msg}");
    assert!(msg.contains("evidenceComplete=false"), "gap message includes evidenceComplete: {msg}");
    assert!(g.get("nodeId").is_none(), "verification gap is bundle-level, not tied to one node");
    assert_eq!(gaps.len(), 1, "demo has exactly the verification gap: {gaps:?}");

    // unknowns stay a separate bundle field; they are not fabricated findings.
    let unknowns = bundle["unknowns"].as_array().unwrap();
    assert_eq!(unknowns.len(), 5);
    assert!(unknowns.iter().any(|u| u.as_str().unwrap_or("").contains("static assessment only")), "{unknowns:?}");
    assert!(!bundle["nodes"].as_array().unwrap().iter().any(|n| n["kind"] == "attempt"));
}

// ---------------------------------------------------------------------------
// 3. Determinism + read-only behavior + unchanged audit output
// ---------------------------------------------------------------------------

#[test]
fn projection_is_byte_deterministic_and_never_modifies_artifacts() {
    let (_tmp, root) = audited_demo();
    let audit_before = atlas(&root, &["audit", ".", "--json"]);
    assert_exit(&audit_before, 1, "audit demo copy");

    let snapshot = snapshot_tree(&root.join(".autoatlas"));
    let first = atlas(&root, &["evidence", ".", "--json"]);
    let second = atlas(&root, &["evidence", ".", "--json"]);
    assert_exit(&first, 0, "first evidence run");
    assert_exit(&second, 0, "second evidence run");
    assert_eq!(first.stdout, second.stdout, "same artifact bytes => byte-identical JSON");
    assert!(first.stderr.is_empty() && second.stderr.is_empty(), "success must not write warnings");
    assert!(!first.stdout.is_empty());

    let after = snapshot_tree(&root.join(".autoatlas"));
    assert_eq!(
        after, snapshot,
        "evidence must not modify assessment/project.map nor add any artifact (e.g. evidence.json)"
    );

    // Old audit output is unchanged by the new command (demo numbers fixed).
    let audit_after = atlas(&root, &["audit", ".", "--json"]);
    assert_exit(&audit_after, 1, "audit still BLOCKED after evidence");
    assert_eq!(audit_before.stdout, audit_after.stdout, "audit --json output must not change");
    let audit = parse_json(&audit_after);
    assert_eq!(audit["blocking"], 8);
    assert_eq!(audit["advisory"], 1);
    assert_eq!(audit["cycles"], 4);
    assert_eq!(audit["boundaryViolations"], 4);
    assert_eq!(audit["unresolvedImports"], 0);
    assert_eq!(audit["languages"], 4);
}

// ---------------------------------------------------------------------------
// 4. --out / human output
// ---------------------------------------------------------------------------

#[test]
fn out_file_equals_stdout_json_and_human_summary_has_counts() {
    let (_tmp, root) = audited_demo();
    let outs = tempfile::tempdir().unwrap();
    let out_file = outs.path().join("nested").join("dir").join("evidence.json");
    let out_arg = out_file.to_str().unwrap();

    let out = atlas(&root, &["evidence", ".", "--json", "--out", out_arg]);
    assert_exit(&out, 0, "evidence --json --out");
    assert!(out_file.is_file(), "--out must create parent directories and the file");
    assert_eq!(
        out.stdout,
        fs::read(&out_file).unwrap(),
        "stdout JSON (incl. trailing newline) must equal the --out file bytes"
    );
    let bundle = parse_json(&out);
    let file_bundle: Value = serde_json::from_slice(&fs::read(&out_file).unwrap()).expect("out file is JSON");
    assert_eq!(bundle, file_bundle, "stdout JSON and --out JSON are equivalent");
    assert!(out_file.metadata().unwrap().len() > 1000, "pretty-printed bundle, not a stub");

    let human = atlas(&root, &["evidence", "."]);
    assert_exit(&human, 0, "evidence human output");
    assert!(human.stderr.is_empty(), "human mode should be quiet: {}", stderr(&human));
    let text = stdout(&human);
    assert!(!text.trim_start().starts_with('{'), "human mode must not dump JSON");
    assert!(text.contains("Verdict: BLOCKED"), "{text}");
    assert!(text.contains("Modules: 15"), "{text}");
    assert!(text.contains("Findings: 9"), "{text}");
    assert!(text.contains("Evidence: 10"), "{text}");
    assert!(text.contains("Gaps: 1"), "{text}");
    assert!(text.contains("Comparisons: 0"), "{text}");
    assert!(text.contains("verification_incomplete"), "human output lists gaps: {text}");

    // --out without --json keeps the human stdout and writes the same JSON.
    let out2 = outs.path().join("human-copy.json");
    let out_only = atlas(&root, &["evidence", ".", "--out", out2.to_str().unwrap()]);
    assert_exit(&out_only, 0, "evidence --out without --json");
    assert_eq!(stdout(&out_only), text, "--out alone must keep human stdout");
    let file2: Value = serde_json::from_slice(&fs::read(&out2).unwrap()).unwrap();
    assert_eq!(bundle, file2);
}

// ---------------------------------------------------------------------------
// 5. Default PATH "."
// ---------------------------------------------------------------------------

#[test]
fn default_path_dot_projects_current_directory() {
    let (_tmp, root) = audited_demo();
    let out = atlas(&root, &["evidence", "--json"]);
    assert_exit(&out, 0, "evidence with default PATH");
    let b = parse_json(&out);
    assert_eq!(b["kind"], "autoatlas.evidence");
    assert_eq!(b["repo"]["name"], "polyglot-demo");
    assert_eq!(nodes_of(&b, "module").len(), 15);
    assert_eq!(nodes_of(&b, "finding").len(), 9);

    let human = atlas(&root, &["evidence"]);
    assert_exit(&human, 0, "evidence human with default PATH");
    assert!(stdout(&human).contains("Verdict: BLOCKED"), "{}", stdout(&human));
}

// ---------------------------------------------------------------------------
// 6. Missing artifacts -> exit 2 with actionable hints
// ---------------------------------------------------------------------------

#[test]
fn missing_artifacts_exit_2_with_clear_hints() {
    let empty = tempfile::tempdir().unwrap();
    let out = atlas(empty.path(), &["evidence", ".", "--json"]);
    assert_exit(&out, 2, "no assessment artifacts");
    assert!(out.stdout.is_empty(), "no partial JSON on stdout");
    let err = stderr(&out).to_lowercase();
    assert!(err.contains("assessment.json"), "stderr names the missing file: {err}");
    assert!(err.contains("atlas audit") || err.contains("atlas assess"), "stderr hints how to create it: {err}");

    // Generate a fresh map first: a clean git checkout only contains the tracked
    // `.autoatlas/quality.yaml` seed (generated artifacts are ignored), so relying on
    // a pre-existing project.map.json made this test pass only on already-audited
    // working trees (found by the first GitHub-hosted CI run on Linux).
    let (_tmp, root) = audited_demo();
    fs::remove_file(root.join(".autoatlas").join("project.map.json")).unwrap();
    let out = atlas(&root, &["evidence", ".", "--json"]);
    assert_exit(&out, 2, "missing project.map.json");
    assert!(out.stdout.is_empty(), "no partial JSON when project.map.json is missing");
    let err = stderr(&out).to_lowercase();
    assert!(err.contains("project.map.json"), "stderr names the missing map: {err}");
    assert!(err.contains("atlas analyze") || err.contains("atlas audit"), "stderr hints how to create it: {err}");
}

// ---------------------------------------------------------------------------
// 7. Corrupt / incompatible JSON -> exit 2
// ---------------------------------------------------------------------------

#[test]
fn corrupt_or_incompatible_json_exit_2() {
    let (_tmp, root) = audited_demo();
    let a_path = root.join(".autoatlas").join("assessment.json");
    let m_path = root.join(".autoatlas").join("project.map.json");
    let a_good = fs::read(&a_path).unwrap();
    let m_good = fs::read(&m_path).unwrap();

    fs::write(&a_path, b"{ this is not json").unwrap();
    let out = atlas(&root, &["evidence", ".", "--json"]);
    assert_exit(&out, 2, "corrupt assessment.json");
    assert!(out.stdout.is_empty(), "no partial JSON for corrupt assessment");
    let err = stderr(&out).to_lowercase();
    assert!(err.contains("assessment.json") && err.contains("parse"), "clear parse error: {err}");

    // Structurally incompatible but syntactically valid JSON is also exit 2.
    fs::write(&a_path, b"{}").unwrap();
    let out = atlas(&root, &["evidence", ".", "--json"]);
    assert_exit(&out, 2, "incompatible assessment.json");
    assert!(out.stdout.is_empty());
    fs::write(&a_path, &a_good).unwrap();

    fs::write(&m_path, b"[1,2,3]").unwrap();
    let out = atlas(&root, &["evidence", ".", "--json"]);
    assert_exit(&out, 2, "corrupt project.map.json");
    assert!(out.stdout.is_empty(), "no partial JSON for corrupt project map");
    let err = stderr(&out).to_lowercase();
    assert!(err.contains("project.map.json"), "clear map error: {err}");
    fs::write(&m_path, &m_good).unwrap();

    // Restored artifacts => reporter works again.
    let ok = atlas(&root, &["evidence", ".", "--json"]);
    assert_exit(&ok, 0, "evidence after restoring artifacts");
    let b = parse_json(&ok);
    assert_eq!(b["schemaVersion"], "1");
}

// ---------------------------------------------------------------------------
// 8. --run: attempt nodes, evidence, comparisons (no fabricated diff)
// ---------------------------------------------------------------------------

#[test]
fn run_projection_maps_attempts_and_comparisons_without_fabricating_diffs() {
    let (_tmp, root) = audited_demo();
    let assessment = read_json(&root.join(".autoatlas").join("assessment.json"));

    // Minimal run record: only fields this projection consumes, keyed
    // camelCase. Extra legacy fields (status, changedFiles, fileChanges) are
    // present on purpose: they must not be turned into a before/after diff.
    let run = json!({
        "schemaVersion": "0.3",
        "runId": "fixture",
        "status": "exhausted",
        "changedFiles": ["src/a.js"],
        "fileChanges": [{"path": "src/a.js", "status": "modified"}],
        "finishedAt": "2026-12-31T16:00:00Z",
        "attempts": [
            {"attempt": 1, "verdict": "BLOCKED", "blockingCount": 4, "advisoryCount": 0, "agentExitCode": 0, "durationMs": 1200, "promptFile": "attempt-01.prompt.md", "logFile": "attempt-01.log", "timedOut": false},
            {"attempt": 2, "verdict": "PASS", "blockingCount": 0, "advisoryCount": 0, "agentExitCode": 0, "durationMs": 900, "promptFile": "attempt-02.prompt.md", "logFile": "attempt-02.log", "timedOut": false},
            {"attempt": 3, "verdict": "PASS_WITH_ADVISORY", "blockingCount": 0, "advisoryCount": 1, "agentExitCode": 0, "durationMs": 800, "promptFile": "attempt-03.prompt.md", "logFile": "attempt-03.log", "timedOut": false},
            {"attempt": 4, "verdict": "UNKNOWN", "blockingCount": 0, "advisoryCount": 0, "agentExitCode": 0, "durationMs": 700, "promptFile": "attempt-04.prompt.md", "logFile": "attempt-04.log", "timedOut": false},
            {"attempt": 5, "agentExitCode": null, "durationMs": 100, "timedOut": true}
        ]
    });
    write_file(&root, ".autoatlas/runs/fixture/run.json", &serde_json::to_string_pretty(&run).unwrap());

    let first = atlas(&root, &["evidence", ".", "--json", "--run", "fixture"]);
    let second = atlas(&root, &["evidence", ".", "--json", "--run", "fixture"]);
    assert_exit(&first, 0, "evidence --run fixture");
    assert_exit(&second, 0, "evidence --run fixture (repeat)");
    assert_eq!(first.stdout, second.stdout, "run projection is deterministic too");

    let text = stdout(&first);
    let b = parse_json(&first);
    assert_eq!(b["schemaVersion"], "1");
    assert_eq!(b["generatedAt"], assessment["generatedAt"], "generatedAt still comes from the assessment");
    assert_eq!(b["verdict"], "BLOCKED", "audit verdict is reported, not replaced by a run outcome");
    assert_eq!(b["subject"]["kind"], "rewrite");
    assert_eq!(b["subject"]["path"], ".");
    assert_eq!(b["subject"]["runId"], "fixture");
    assert_relative_path(b["subject"]["path"].as_str().unwrap());

    // Audit part is unchanged; five attempts are added on top.
    assert_eq!(nodes_of(&b, "module").len(), 15);
    assert_eq!(nodes_of(&b, "finding").len(), 9);
    let attempts = nodes_of(&b, "attempt");
    assert_eq!(attempts.len(), 5);
    assert_eq!(b["nodes"].as_array().unwrap().len(), 1 + 15 + 9 + 5);
    assert_eq!(b["evidence"].as_array().unwrap().len(), 10 + 5);
    assert_eq!(b["comparisons"].as_array().unwrap().len(), 4);
    assert_eq!(b["gaps"].as_array().unwrap().len(), 2, "verification + missing attempt verdict");

    // Status mapping: BLOCKED->blocked, PASS->pass, PASS_WITH_ADVISORY->advisory,
    // UNKNOWN->unknown, missing verdict->unknown (never pass).
    let expected = ["blocked", "pass", "advisory", "unknown", "unknown"];
    for (i, a) in attempts.iter().enumerate() {
        let n = i + 1;
        assert_eq!(a["id"], format!("attempt:fixture:{n}"));
        assert_eq!(a["kind"], "attempt");
        assert_eq!(a["label"], format!("Attempt {n}"));
        assert_eq!(a["status"], expected[i], "attempt {n} status");
        assert_eq!(a["childIds"], json!([]));
        let evs = a["evidenceIds"].as_array().unwrap();
        assert_eq!(evs.len(), 1);
        let ev = evidence_by_id(&b, evs[0].as_str().unwrap()).expect("attempt evidence resolves");
        assert_eq!(ev["kind"], "attempt");
        assert_eq!(ev["status"], expected[i]);
        assert_eq!(ev["provenance"], "agent");
        assert_eq!(ev["recorded"], true);
        assert_eq!(ev["attempt"], n);
        assert_eq!(ev["sourcePath"], ".autoatlas/runs/fixture/run.json");
        assert_eq!(ev["timestamp"], "2026-12-31T16:00:00Z");
    }

    // Root links every module and every attempt.
    let root_node = b["nodes"].as_array().unwrap().iter().find(|n| n["id"] == "root").unwrap();
    let root_children: Vec<&str> = root_node["childIds"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
    assert_eq!(root_children.len(), 15 + 5);
    for a in &attempts {
        assert!(root_children.contains(&a["id"].as_str().unwrap()));
        assert!(b["nodes"].as_array().unwrap().iter().any(|n| n["id"] == a["id"]));
    }

    // Attempt evidence carries only recorded attempt fields.
    let a1 = evidence_by_id(&b, "attempt:fixture:1:record").unwrap();
    assert_eq!(a1["verdict"], "BLOCKED");
    assert_eq!(a1["blocking"], 4);
    assert_eq!(a1["advisory"], 0);
    assert_eq!(a1["agentExitCode"], 0);
    assert_eq!(a1["durationMs"], 1200);
    assert_eq!(a1["promptFile"], "attempt-01.prompt.md");
    assert_eq!(a1["logFile"], "attempt-01.log");
    assert_eq!(a1["timedOut"], false);
    let a3 = evidence_by_id(&b, "attempt:fixture:3:record").unwrap();
    assert_eq!(a3["verdict"], "PASS_WITH_ADVISORY");
    assert_eq!(a3["advisory"], 1);
    let a5 = evidence_by_id(&b, "attempt:fixture:5:record").unwrap();
    assert_eq!(a5["status"], "unknown");
    assert!(a5.get("verdict").is_none(), "no verdict was recorded => omitted, not guessed: {a5}");
    assert!(a5.get("blocking").is_none(), "no blocking count was recorded => omitted: {a5}");
    assert!(a5.get("promptFile").is_none());
    assert!(a5["summary"].as_str().unwrap().contains("verdict=not recorded"), "{}", a5["summary"]);

    // Missing verdict is an explicit gap pointing at the attempt node.
    let gaps = b["gaps"].as_array().unwrap();
    let missing_gap = gaps
        .iter()
        .find(|g| g["kind"] == "attempt_verdict_missing")
        .unwrap_or_else(|| panic!("expected attempt_verdict_missing gap, got {gaps:?}"));
    assert_eq!(missing_gap["nodeId"], "attempt:fixture:5");
    assert!(missing_gap["message"].as_str().unwrap().contains("unknown, not pass"), "{}", missing_gap["message"]);
    assert!(gaps.iter().any(|g| g["kind"] == "verification_incomplete"));

    // Comparisons: adjacent attempts only, comparing status/verdict/counts.
    // Implementation detail is intentionally black-box: before == previous
    // attempt's recorded fields, after == current attempt's recorded fields.
    let comps = b["comparisons"].as_array().unwrap();
    let expected_keys: BTreeSet<&str> = ["attempt", "status", "verdict", "blocking", "advisory"].into_iter().collect();
    for (i, c) in comps.iter().enumerate() {
        let prev_n = i + 1;
        let cur_n = i + 2;
        assert_eq!(c["kind"], "attempt_sequence");
        assert_eq!(c["label"], format!("Attempt {cur_n} vs Attempt {prev_n}"));
        let before = c["before"].as_object().expect("before snapshot object");
        let after = c["after"].as_object().expect("after snapshot object");
        assert_eq!(before.keys().map(String::as_str).collect::<BTreeSet<_>>(), expected_keys);
        assert_eq!(after.keys().map(String::as_str).collect::<BTreeSet<_>>(), expected_keys);
        assert_eq!(before["attempt"], prev_n);
        assert_eq!(after["attempt"], cur_n);
        let prev_ev = evidence_by_id(&b, &format!("attempt:fixture:{prev_n}:record")).unwrap();
        let cur_ev = evidence_by_id(&b, &format!("attempt:fixture:{cur_n}:record")).unwrap();
        assert_eq!(before["status"], prev_ev["status"]);
        assert_eq!(after["status"], cur_ev["status"]);
        assert_eq!(before["verdict"], prev_ev.get("verdict").cloned().unwrap_or(Value::Null));
        assert_eq!(after["verdict"], cur_ev.get("verdict").cloned().unwrap_or(Value::Null));
        assert_eq!(before["blocking"], prev_ev.get("blocking").cloned().unwrap_or(Value::Null));
        assert_eq!(after["blocking"], cur_ev.get("blocking").cloned().unwrap_or(Value::Null));
        assert_eq!(before["advisory"], prev_ev.get("advisory").cloned().unwrap_or(Value::Null));
        assert_eq!(after["advisory"], cur_ev.get("advisory").cloned().unwrap_or(Value::Null));
        // No fabricated diff: only the recorded fields above appear; notes say so.
        assert!(c.get("diff").is_none());
        let notes = c["notes"].as_str().unwrap();
        assert!(notes.contains("No before/after workspace snapshot"), "{notes}");
        assert!(notes.contains("no file diff is inferred"), "{notes}");
    }
    // changedFiles / fileChanges from the run record were not turned into a diff.
    assert!(!text.contains("changedFiles"), "run-level changedFiles must not be fabricated into comparisons");
    assert!(!text.contains("fileChanges"), "fileChanges must not be fabricated into comparisons");
    assert!(!text.contains("\"diff\""), "no diff field is invented");

    // Attempt nodes/before/after stay unset: comparisons live in comparisons[].
    for a in &attempts {
        assert!(a.get("before").is_none());
        assert!(a.get("after").is_none());
    }
}

// ---------------------------------------------------------------------------
// 9. --run missing / invalid / unsafe id -> exit 2; zero-attempt run is valid
// ---------------------------------------------------------------------------

#[test]
fn run_flag_missing_invalid_and_unsafe_ids_exit_2() {
    let (_tmp, root) = audited_demo();

    let out = atlas(&root, &["evidence", ".", "--json", "--run", "does-not-exist"]);
    assert_exit(&out, 2, "missing run record");
    assert!(out.stdout.is_empty(), "no partial JSON when the run is missing");
    let err = stderr(&out).to_lowercase();
    assert!(err.contains("run.json"), "stderr names run.json: {err}");
    assert!(err.contains("runs/does-not-exist/run.json"), "stderr names the expected path: {err}");

    let bad_dir = root.join(".autoatlas").join("runs").join("bad");
    fs::create_dir_all(&bad_dir).unwrap();
    fs::write(bad_dir.join("run.json"), b"{ not json").unwrap();
    let out = atlas(&root, &["evidence", ".", "--json", "--run", "bad"]);
    assert_exit(&out, 2, "invalid run.json");
    assert!(out.stdout.is_empty());
    assert!(
        stderr(&out).to_lowercase().contains("parse run record"),
        "clear parse error: {}",
        stderr(&out)
    );

    // A run id is one directory name; traversal / separators are rejected.
    let out = atlas(&root, &["evidence", ".", "--json", "--run", "../escape"]);
    assert_exit(&out, 2, "unsafe --run id");
    assert!(out.stdout.is_empty());
    assert!(stderr(&out).to_lowercase().contains("invalid --run id"), "{}", stderr(&out));

    // A recorded already-green run with zero attempts is valid: subject is a
    // rewrite, there are simply no attempt nodes/comparisons to show.
    write_file(
        &root,
        ".autoatlas/runs/green/run.json",
        r#"{"status":"already_green","finalVerdict":"PASS","attempts":[]}"#,
    );
    let out = atlas(&root, &["evidence", ".", "--json", "--run", "green"]);
    assert_exit(&out, 0, "run with zero attempts");
    let b = parse_json(&out);
    assert_eq!(b["subject"]["kind"], "rewrite");
    assert_eq!(b["subject"]["runId"], "green");
    assert_eq!(nodes_of(&b, "attempt").len(), 0);
    assert_eq!(b["comparisons"], json!([]));
    assert_eq!(nodes_of(&b, "module").len(), 15, "audit projection still present");
}

// ---------------------------------------------------------------------------
// 10. Without --run, run directories are never read
// ---------------------------------------------------------------------------

#[test]
fn no_run_flag_never_reads_run_directories() {
    let (_tmp, root) = audited_demo();
    let baseline = atlas(&root, &["evidence", ".", "--json"]);
    assert_exit(&baseline, 0, "baseline evidence");

    // Broken run records must not affect a plain audit projection.
    write_file(&root, ".autoatlas/runs/broken/run.json", "{ this is not json");
    let out = atlas(&root, &["evidence", ".", "--json"]);
    assert_exit(&out, 0, "without --run, run directories are not read");
    assert_eq!(out.stdout, baseline.stdout, "output unchanged by unrelated run directories");
    let b = parse_json(&out);
    assert_eq!(b["subject"]["kind"], "audit");
    assert!(b["subject"].get("runId").is_none());
    assert_eq!(nodes_of(&b, "attempt").len(), 0);
    assert_eq!(b["comparisons"], json!([]));
}

// ---------------------------------------------------------------------------
// 11. Executed command checks + unassigned finding -> synthetic module
// ---------------------------------------------------------------------------

#[test]
fn command_gate_produces_command_check_evidence_and_synthetic_module() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().to_path_buf();
    write_file(&root, "src/app.js", CLEAN_JS);
    write_file(&root, ".autoatlas/quality.yaml", FAILING_COMMAND_YAML);

    let assess_out = atlas(&root, &["assess", ".", "--run-commands", "--json"]);
    assert_exit(&assess_out, 0, "assess --run-commands completes");
    let assessment = parse_json(&assess_out);
    assert_eq!(assessment["verdict"], "BLOCKED");
    assert_eq!(assessment["executedChecks"].as_array().unwrap().len(), 1);
    assert_eq!(assessment["verification"]["evidenceComplete"], true, "required command was measured");
    assert_eq!(assessment["executedChecks"][0]["status"], "fail");
    assert_eq!(assessment["executedChecks"][0]["exitCode"], 3);

    let out = atlas(&root, &["evidence", ".", "--json"]);
    assert_exit(&out, 0, "evidence after command run");
    let b = parse_json(&out);

    // command_check event from executedChecks (not merely a configured command).
    let chk = evidence_by_id(&b, "command:must-fail").expect("command_check event");
    assert_eq!(chk["kind"], "command_check");
    assert_eq!(chk["status"], "fail");
    assert_eq!(chk["commandId"], "must-fail");
    assert_eq!(chk["exitCode"], 3);
    assert!(chk["durationMs"].is_u64(), "durationMs recorded: {chk}");
    assert_eq!(chk["required"], true);
    assert_eq!(chk["provenance"], "local");
    assert_eq!(chk["recorded"], true);
    assert_eq!(chk["sourcePath"], ".autoatlas/assessment.json");

    // The command finding: blocking, synthetic module (no file location), and
    // evidenceIds = rule evidence + the executed command_check event.
    let findings = nodes_of(&b, "finding");
    assert_eq!(findings.len(), 1);
    let f = findings[0];
    assert_eq!(f["status"], "blocked");
    assert_eq!(f["module"], "module:synthetic:unassigned");
    let ev_ids = f["evidenceIds"].as_array().unwrap();
    let primary = evidence_by_id(&b, ev_ids[0].as_str().unwrap()).expect("primary rule evidence");
    assert_eq!(primary["kind"], "static_finding");
    assert_eq!(primary["ruleId"], "command.must-fail");
    assert_eq!(primary["commandId"], "must-fail");
    assert_eq!(primary["status"], "blocked");
    assert!(
        ev_ids.iter().any(|v| v == "command:must-fail"),
        "command finding must link its command_check evidence: {ev_ids:?}"
    );

    let synthetic = b["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"] == "module:synthetic:unassigned")
        .expect("synthetic module node for the unassigned finding");
    assert_eq!(synthetic["kind"], "module");
    assert_eq!(synthetic["status"], "blocked");
    assert!(synthetic["childIds"].as_array().unwrap().iter().any(|c| c == &f["id"]));
    assert!(synthetic.get("path").is_none(), "synthetic module has no file path");

    // The clean real module stays pass; nothing is dropped from the map.
    let src = b["nodes"].as_array().unwrap().iter().find(|n| n["id"] == "mod:src").expect("mod:src");
    assert_eq!(src["status"], "pass");

    // Root links gate verdict + command check; gap explains the attribution.
    let root_node = b["nodes"].as_array().unwrap().iter().find(|n| n["id"] == "root").unwrap();
    let root_ids: Vec<&str> = root_node["evidenceIds"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
    assert!(root_ids.contains(&"gate:verdict"));
    assert!(root_ids.contains(&"command:must-fail"));
    assert_eq!(root_node["childIds"].as_array().unwrap().len(), 2, "mod:src + synthetic module");

    let gaps = b["gaps"].as_array().unwrap();
    assert_eq!(gaps.len(), 1, "verification is complete; only the attribution gap remains: {gaps:?}");
    assert_eq!(gaps[0]["kind"], "unassigned_finding");
    assert_eq!(gaps[0]["nodeId"], f["id"]);
    assert!(gaps[0]["message"].as_str().unwrap().contains("module:synthetic:unassigned"), "{}", gaps[0]["message"]);
    assert!(!gaps.iter().any(|g| g["kind"] == "verification_incomplete"));
}

// ---------------------------------------------------------------------------
// 12. Imported SARIF findings project to kind "sarif"
// ---------------------------------------------------------------------------

#[test]
fn sarif_findings_project_to_sarif_events_and_stay_linked() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().to_path_buf();
    write_file(&root, "src/app.js", CLEAN_JS);

    let sarif = json!({
        "version": "2.1.0",
        "runs": [{
            "tool": {"driver": {"name": "TestLint", "rules": [{"id": "E001"}]}},
            "results": [{
                "ruleId": "E001",
                "level": "error",
                "message": {"text": "lint violation from external SARIF"},
                "locations": [{"physicalLocation": {
                    "artifactLocation": {"uri": "src/app.js"},
                    "region": {"startLine": 1}
                }}]
            }]
        }]
    });
    let sarif_path = root.join("report.sarif");
    fs::write(&sarif_path, serde_json::to_string_pretty(&sarif).unwrap()).unwrap();

    let assess_out = atlas(&root, &["assess", ".", "--sarif", sarif_path.to_str().unwrap(), "--json"]);
    assert_exit(&assess_out, 0, "assess --sarif completes");
    let assessment = parse_json(&assess_out);
    assert!(
        assessment["findings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["ruleId"].as_str().unwrap_or("").starts_with("sarif.TestLint.")),
        "SARIF finding was imported: {}",
        assessment["findings"]
    );

    let out = atlas(&root, &["evidence", ".", "--json"]);
    assert_exit(&out, 0, "evidence after SARIF import");
    let b = parse_json(&out);

    let findings = nodes_of(&b, "finding");
    let f = findings
        .iter()
        .find(|f| {
            f["evidenceIds"]
                .as_array()
                .is_some_and(|ids| ids.iter().any(|id| evidence_by_id(&b, id.as_str().unwrap()).is_some_and(|e| e["kind"] == "sarif")))
        })
        .unwrap_or_else(|| panic!("expected a finding backed by kind=sarif evidence, got {findings:?}"));
    assert_eq!(f["status"], "blocked");
    assert_eq!(f["module"], "mod:src", "SARIF finding is attributed to the file's module");
    let ev = evidence_by_id(&b, f["evidenceIds"][0].as_str().unwrap()).unwrap();
    assert_eq!(ev["kind"], "sarif");
    assert_eq!(ev["status"], "blocked");
    assert_eq!(ev["ruleId"], "sarif.TestLint.E001");
    assert!(ev["fingerprint"].as_str().unwrap().starts_with("sarif:"));
    for key in ["severity", "message", "evidence"] {
        assert!(ev[key].as_str().is_some_and(|s| !s.is_empty()), "SARIF evidence carries {key}: {ev}");
    }
    assert_eq!(ev["provenance"], "local");
    assert_eq!(ev["recorded"], true);

    // No required commands were configured for this fixture, so the static
    // evidence coverage gap is still reported (blocking SARIF finding does not
    // imply that unexecuted command coverage was measured).
    assert!(
        b["gaps"].as_array().unwrap().iter().any(|g| g["kind"] == "verification_incomplete"),
        "verification_incomplete gap expected: {}",
        b["gaps"]
    );
}

// ---------------------------------------------------------------------------
// 13. --run B3: recorded before/after snapshots -> attempt_before_after comparisons,
//     with legacy attempt_sequence fallback kept for attempts without a complete pair
// ---------------------------------------------------------------------------

#[test]
fn run_projection_uses_recorded_before_after_snapshots_with_legacy_fallback() {
    let (_tmp, root) = audited_demo();

    let before1 = json!({
        "verdict": "BLOCKED",
        "blocking": 2,
        "advisory": 0,
        "findings": [
            {"fingerprint": "cycle:src/a.js|src/b.js", "ruleId": "cycles", "severity": "high", "blocking": true, "file": "src/a.js"},
            {"fingerprint": "cycle:src/c.js|src/d.js", "ruleId": "cycles", "severity": "high", "blocking": true, "file": "src/c.js"}
        ],
        "changedFiles": [],
        "verificationComplete": true
    });
    let after1 = json!({
        "verdict": "PASS",
        "blocking": 0,
        "advisory": 0,
        "findings": [],
        "changedFiles": ["src/a.js", "src/b.js"],
        "verificationComplete": true
    });
    let before3 = json!({
        "verdict": "PASS_WITH_ADVISORY",
        "blocking": 0,
        "advisory": 1,
        "findings": [
            {"fingerprint": "largeFile:src/big.js", "ruleId": "largeFile", "severity": "low", "blocking": false, "file": "src/big.js"}
        ],
        "changedFiles": ["src/a.js", "src/b.js"],
        "verificationComplete": true
    });
    let after3 = json!({
        "verdict": "PASS",
        "blocking": 0,
        "advisory": 0,
        "findings": [],
        "changedFiles": ["src/a.js", "src/c.js"],
        "verificationComplete": true
    });

    // Mixed fixture: attempt 1 has a real before/after pair, attempt 2 is a legacy attempt
    // without snapshots, attempt 3 has a pair again. Run-level changedFiles/fileChanges are
    // deliberately present but must not be turned into comparisons.
    let run = json!({
        "schemaVersion": "1",
        "runId": "mixed",
        "changedFiles": ["run-level-only-should-not-be-used.js"],
        "fileChanges": [{"path": "run-level-only-should-not-be-used.js", "status": "modified"}],
        "finishedAt": "2027-01-01T00:00:00Z",
        "attempts": [
            {"attempt": 1, "verdict": "BLOCKED", "blockingCount": 2, "advisoryCount": 0, "agentExitCode": 0, "durationMs": 100,
             "before": before1.clone(), "after": after1.clone()},
            {"attempt": 2, "verdict": "PASS_WITH_ADVISORY", "blockingCount": 0, "advisoryCount": 1, "agentExitCode": 0, "durationMs": 100},
            {"attempt": 3, "verdict": "PASS", "blockingCount": 0, "advisoryCount": 0, "agentExitCode": 0, "durationMs": 100,
             "before": before3.clone(), "after": after3.clone()}
        ]
    });
    write_file(&root, ".autoatlas/runs/mixed/run.json", &serde_json::to_string_pretty(&run).unwrap());

    let first = atlas(&root, &["evidence", ".", "--json", "--run", "mixed"]);
    let second = atlas(&root, &["evidence", ".", "--json", "--run", "mixed"]);
    assert_exit(&first, 0, "evidence --run mixed");
    assert_exit(&second, 0, "evidence --run mixed (repeat)");
    assert_eq!(first.stdout, second.stdout, "snapshot comparisons are deterministic");
    let raw = stdout(&first);
    assert!(!raw.contains("run-level-only-should-not-be-used.js"), "run-level changedFiles must not leak into comparisons");

    let b = parse_json(&first);
    let comps = b["comparisons"].as_array().unwrap();
    assert_eq!(comps.len(), 3, "snapshot(1) + legacy sequence(1->2) + snapshot(3): {comps:?}");
    let by_id = |id: &str| {
        comps
            .iter()
            .find(|c| c["id"] == id)
            .unwrap_or_else(|| panic!("missing comparison {id}: {comps:?}"))
    };

    // Attempt 1: real recorded before/after pair emitted verbatim.
    let c1 = by_id("compare:attempt:mixed:1:before-after");
    assert_eq!(c1["kind"], "attempt_before_after");
    assert_eq!(c1["label"], "Attempt 1: before vs after");
    assert_eq!(c1["before"], before1);
    assert_eq!(c1["after"], after1);
    assert!(c1["before"]["changedFiles"].as_array().unwrap().is_empty());
    assert_eq!(c1["after"]["changedFiles"], json!(["src/a.js", "src/b.js"]));
    assert_eq!(c1["after"]["findings"], json!([]));
    let n1 = c1["notes"].as_str().unwrap();
    assert!(n1.contains("Real before/after EvidenceSnapshot recorded by atlas rewrite"), "{n1}");
    assert!(n1.contains("cumulative") && n1.contains("not a per-attempt patch"), "{n1}");
    assert!(c1.get("diff").is_none(), "no patch text is invented");

    // Attempt 2 is legacy (no snapshots): adjacent attempt_sequence 1->2 still works with
    // only the attempt fields recorded on both sides; nothing is back-filled from snapshots.
    let c2 = by_id("compare:attempt:mixed:1->2");
    assert_eq!(c2["kind"], "attempt_sequence");
    assert_eq!(c2["label"], "Attempt 2 vs Attempt 1");
    let keys: BTreeSet<&str> = ["attempt", "status", "verdict", "blocking", "advisory"].into_iter().collect();
    assert_eq!(c2["before"].as_object().unwrap().keys().map(String::as_str).collect::<BTreeSet<_>>(), keys);
    assert_eq!(c2["after"].as_object().unwrap().keys().map(String::as_str).collect::<BTreeSet<_>>(), keys);
    assert_eq!(c2["before"]["attempt"], 1);
    assert_eq!(c2["after"]["attempt"], 2);
    assert_eq!(c2["before"]["status"], "blocked");
    assert_eq!(c2["after"]["status"], "advisory");
    assert_eq!(c2["before"]["blocking"], 2);
    assert_eq!(c2["after"]["advisory"], 1);
    let n2 = c2["notes"].as_str().unwrap();
    assert!(n2.contains("no complete before/after EvidenceSnapshot pair"), "{n2}");
    assert!(n2.contains("no file diff is inferred"), "{n2}");
    assert!(c2["before"].get("changedFiles").is_none(), "legacy sequence must not gain snapshot keys");

    // Attempt 3: snapshot pair again; no attempt_sequence 2->3 is emitted for it.
    let c3 = by_id("compare:attempt:mixed:3:before-after");
    assert_eq!(c3["kind"], "attempt_before_after");
    assert_eq!(c3["label"], "Attempt 3: before vs after");
    assert_eq!(c3["before"], before3);
    assert_eq!(c3["after"], after3);
    assert_eq!(c3["before"]["findings"][0]["ruleId"], "largeFile");
    assert_eq!(c3["before"]["findings"][0]["blocking"], false);
    assert_eq!(c3["after"]["blocking"], 0);
    assert_eq!(c3["after"]["findings"], json!([]));
    assert!(
        !comps.iter().any(|c| c["id"] == "compare:attempt:mixed:2->3"),
        "a snapshot pair supersedes attempt_sequence for that attempt"
    );

    // Attempt nodes still carry no before/after: snapshot comparisons live in comparisons[].
    for a in nodes_of(&b, "attempt") {
        assert!(a.get("before").is_none(), "attempt node before stays unset: {a}");
        assert!(a.get("after").is_none(), "attempt node after stays unset: {a}");
    }
}

// ---------------------------------------------------------------------------
// 14. --run B3: partial / incomplete snapshot pairs fall back, never fabricated
// ---------------------------------------------------------------------------

#[test]
fn incomplete_snapshot_pairs_fall_back_to_attempt_sequence_without_fabrication() {
    let (_tmp, root) = audited_demo();
    let good_before = json!({
        "verdict": "BLOCKED",
        "blocking": 4,
        "advisory": 0,
        "findings": [],
        "changedFiles": ["snapshot-secret-file.js"],
        "verificationComplete": true
    });
    let good_after = json!({
        "verdict": "PASS",
        "blocking": 0,
        "advisory": 0,
        "findings": [],
        "changedFiles": ["snapshot-secret-file.js"],
        "verificationComplete": true
    });
    let mut verification_incomplete_after = good_after.clone();
    verification_incomplete_after["verificationComplete"] = json!(false);
    let mut missing_changed_files = good_before.clone();
    missing_changed_files.as_object_mut().unwrap().remove("changedFiles");

    // 1: legacy (no snapshots). 2: before only. 3: after says verificationComplete=false.
    // 4: before is missing the required changedFiles field. None has a complete pair.
    let run = json!({
        "finishedAt": "2027-01-01T00:00:00Z",
        "attempts": [
            {"attempt": 1, "verdict": "BLOCKED", "blockingCount": 4, "advisoryCount": 0},
            {"attempt": 2, "verdict": "PASS", "blockingCount": 0, "advisoryCount": 0, "before": good_before.clone()},
            {"attempt": 3, "verdict": "PASS", "blockingCount": 0, "advisoryCount": 0,
             "before": good_before.clone(), "after": verification_incomplete_after},
            {"attempt": 4, "verdict": "PASS", "blockingCount": 0, "advisoryCount": 0,
             "before": missing_changed_files, "after": good_after.clone()}
        ]
    });
    write_file(&root, ".autoatlas/runs/partial/run.json", &serde_json::to_string_pretty(&run).unwrap());

    let out = atlas(&root, &["evidence", ".", "--json", "--run", "partial"]);
    assert_exit(&out, 0, "evidence --run partial snapshots");
    let raw = stdout(&out);
    assert!(
        !raw.contains("snapshot-secret-file.js"),
        "incomplete snapshot values must not be emitted as if they were evidence"
    );
    let b = parse_json(&out);
    let comps = b["comparisons"].as_array().unwrap();
    assert_eq!(comps.len(), 3, "three adjacent legacy comparisons, zero snapshot comparisons: {comps:?}");
    let keys: BTreeSet<&str> = ["attempt", "status", "verdict", "blocking", "advisory"].into_iter().collect();
    for (i, c) in comps.iter().enumerate() {
        let prev = i + 1;
        let cur = i + 2;
        assert_eq!(c["kind"], "attempt_sequence", "attempt {cur} has no complete snapshot pair");
        assert_eq!(c["id"], format!("compare:attempt:partial:{prev}->{cur}"));
        assert_eq!(c["before"].as_object().unwrap().keys().map(String::as_str).collect::<BTreeSet<_>>(), keys);
        assert_eq!(c["after"].as_object().unwrap().keys().map(String::as_str).collect::<BTreeSet<_>>(), keys);
        let notes = c["notes"].as_str().unwrap();
        assert!(notes.contains("No before/after workspace snapshot"), "no complete pair anywhere -> legacy note: {notes}");
        assert!(notes.contains("no file diff is inferred"), "{notes}");
    }
    assert!(
        !comps.iter().any(|c| c["kind"] == "attempt_before_after"),
        "incomplete snapshots must never be promoted to before/after evidence"
    );
}
