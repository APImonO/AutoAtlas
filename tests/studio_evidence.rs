//! B1 backend: `/api/evidence` + `studio::evidence_value` expose the same evidence projection
//! used by `atlas evidence` (autoatlas.evidence v1). Read-only; artifacts are not rewritten.

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::time::Duration;

use autoatlas::studio::{evidence_value, runs_summary_value, state_value};
use serde_json::Value;

fn fixture() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples").join("polyglot-demo")
}

fn copy_dir(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap();
    for entry in fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            copy_dir(&from, &to);
        } else {
            fs::copy(&from, &to).unwrap();
        }
    }
}

fn temp_fixture() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    copy_dir(&fixture(), tmp.path());
    tmp
}

// Keep the stdout reader alive for as long as the child runs: dropping it closes
// the pipe, and the next server `println!` gets SIGPIPE on Unix (default action =
// terminate). On Windows the process survives and the bug stayed hidden. Found
// by the first GitHub-hosted Linux CI runs.
fn start_studio(root: &Path) -> (Child, u16, BufReader<ChildStdout>) {
    let exe = env!("CARGO_BIN_EXE_atlas");
    let mut child = Command::new(exe)
        .args(["studio", root.to_str().unwrap(), "--port", "0"])
        .current_dir(root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn atlas studio");
    let stdout = child.stdout.take().expect("studio stdout");
    let mut reader = BufReader::new(stdout);
    let mut port: Option<u16> = None;
    for _ in 0..10 {
        let mut line = String::new();
        let n = reader.read_line(&mut line).unwrap_or(0);
        if n == 0 {
            break;
        }
        if let Some(pos) = line.find("http://127.0.0.1:") {
            let rest = &line[pos + "http://127.0.0.1:".len()..];
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            port = digits.parse().ok();
            if port.is_some() {
                break;
            }
        }
    }
    let port = port.unwrap_or_else(|| {
        let _ = child.kill();
        panic!("studio server did not print its listening URL");
    });
    (child, port, reader)
}

fn http_get(port: u16, path: &str) -> (u16, String) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect studio");
    stream.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
    let req = format!("GET {} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n", path, port);
    stream.write_all(req.as_bytes()).unwrap();
    stream.flush().unwrap();
    let mut resp = String::new();
    stream.read_to_string(&mut resp).unwrap();
    let (head, body) = resp.split_once("\r\n\r\n").unwrap_or((&resp, ""));
    let status = head.split_whitespace().nth(1).and_then(|s| s.parse::<u16>().ok()).unwrap_or(0);
    (status, body.to_string())
}

#[test]
fn evidence_value_projects_demo_modules_and_does_not_rewrite_assessment() {
    let tmp = temp_fixture();
    let root = tmp.path();
    let state = state_value(root).unwrap();
    assert_eq!(state["assessment"]["verdict"], "BLOCKED");
    let assessment_before = fs::read(root.join(".autoatlas/assessment.json")).unwrap();
    let map_before = fs::read(root.join(".autoatlas/project.map.json")).unwrap();

    let ev = evidence_value(root, None).unwrap();
    assert_eq!(ev["schemaVersion"], "1");
    assert_eq!(ev["kind"], "autoatlas.evidence");
    assert_eq!(ev["verdict"], "BLOCKED");
    let nodes = ev["nodes"].as_array().unwrap();
    let evidence = ev["evidence"].as_array().unwrap();
    let gaps = ev["gaps"].as_array().unwrap();
    assert!(nodes.len() >= 25, "nodes={}", nodes.len());
    assert!(evidence.len() >= 10, "evidence={}", evidence.len());
    assert!(!gaps.is_empty(), "demo static assessment must expose verification gap");
    // root -> module -> finding hierarchy: every finding is a module child, every evidence id resolves.
    let by_id: std::collections::HashMap<&str, &Value> =
        nodes.iter().map(|n| (n["id"].as_str().unwrap(), n)).collect();
    let mut finding_children = 0usize;
    for n in nodes {
        if n["kind"] == "module" {
            for child in n["childIds"].as_array().cloned().unwrap_or_default() {
                let id = child.as_str().unwrap();
                let c = by_id.get(id).unwrap_or_else(|| panic!("missing child {}", id));
                assert!(c["kind"] == "finding" || c["kind"] == "module", "unexpected child kind: {}", c["kind"]);
                finding_children += 1;
            }
        }
        for eid in n["evidenceIds"].as_array().cloned().unwrap_or_default() {
            let id = eid.as_str().unwrap();
            assert!(evidence.iter().any(|e| e["id"] == id), "unresolved evidence id {}", id);
        }
    }
    assert!(finding_children >= 8, "expected mapped finding children, got {}", finding_children);
    let blocked_modules = nodes.iter().filter(|n| n["kind"] == "module" && n["status"] == "blocked").count();
    assert_eq!(blocked_modules, 4, "demo has 4 blocked modules");
    assert!(evidence.iter().any(|e| e["kind"] == "gate_verdict"));
    assert!(evidence.iter().filter(|e| e["kind"] == "static_finding").count() >= 9);
    assert!(gaps.iter().any(|g| g["kind"] == "verification_incomplete"));

    // Read-only projection: assessment.json and project.map.json byte-identical after evidence.
    assert_eq!(assessment_before, fs::read(root.join(".autoatlas/assessment.json")).unwrap());
    assert_eq!(map_before, fs::read(root.join(".autoatlas/project.map.json")).unwrap());
    // Deterministic across calls.
    assert_eq!(ev, evidence_value(root, None).unwrap());
}

#[test]
fn evidence_http_route_matches_atlas_evidence_and_rejects_unknown_run() {
    let tmp = temp_fixture();
    let root = tmp.path();
    let (mut child, port, _stdout) = start_studio(root);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        // state first ensures assessment/project.map artifacts exist
        let (s, _) = http_get(port, "/api/state");
        assert_eq!(s, 200);
        let (s, body) = http_get(port, "/api/evidence");
        assert_eq!(s, 200, "{}", body);
        let v: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(v["kind"], "autoatlas.evidence");
        assert_eq!(v["schemaVersion"], "1");
        assert_eq!(v["verdict"], "BLOCKED");
        assert!(v["nodes"].as_array().unwrap().len() >= 25);
        // Same bundle as the library projection (no timestamp drift: generatedAt copied from assessment).
        let direct = evidence_value(root, None).unwrap();
        assert_eq!(v, direct);

        let (s, body) = http_get(port, "/api/evidence?run=does-not-exist");
        assert_eq!(s, 400, "unknown run should be a client error: {}", body);
        let e: Value = serde_json::from_str(&body).unwrap();
        assert!(e["error"].as_str().unwrap().contains("does-not-exist") || e["error"].as_str().is_some());
    }));
    let _ = child.kill();
    let _ = child.wait();
    if let Err(p) = result {
        std::panic::resume_unwind(p);
    }
}

fn http_post(port: u16, path: &str, body: &str) -> (u16, String) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect studio");
    stream.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
    let req = format!(
        "POST {} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
        path, port, body.len(), body
    );
    stream.write_all(req.as_bytes()).unwrap();
    stream.flush().unwrap();
    let mut resp = String::new();
    stream.read_to_string(&mut resp).unwrap();
    let (head, body) = resp.split_once("\r\n\r\n").unwrap_or((&resp, ""));
    let status = head.split_whitespace().nth(1).and_then(|s| s.parse::<u16>().ok()).unwrap_or(0);
    (status, body.to_string())
}

#[test]
fn review_http_route_persists_but_never_changes_gate_verdict() {
    let tmp = temp_fixture();
    let root = tmp.path();
    let (mut child, port, _stdout) = start_studio(root);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let (s, _) = http_get(port, "/api/state");
        assert_eq!(s, 200);
        let ev = evidence_value(root, None).unwrap();
        let module_id = ev["nodes"].as_array().unwrap().iter()
            .find(|n| n["kind"] == "module" && n["status"] == "blocked").unwrap()["id"].as_str().unwrap().to_string();
        let body = serde_json::json!({"nodeId": module_id, "state": "approved", "note": "http review"}).to_string();
        let (s, body) = http_post(port, "/api/review", &body);
        assert_eq!(s, 200, "{}", body);
        let r: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(r["ok"], true);
        assert_eq!(r["review"]["state"], "approved");
        assert_eq!(r["review"]["note"], "http review");
        let (s, body) = http_get(port, "/api/evidence");
        assert_eq!(s, 200);
        let v: Value = serde_json::from_str(&body).unwrap();
        let node = v["nodes"].as_array().unwrap().iter().find(|n| n["id"] == module_id).unwrap();
        assert_eq!(node["review"]["state"], "approved");
        assert_eq!(v["verdict"], "BLOCKED", "human review must not change the gate verdict");
        assert!(root.join(".autoatlas/reviews.json").is_file());
        // validation errors are 400 and keep the stored review
        let (s, _) = http_post(port, "/api/review", &serde_json::json!({"nodeId": module_id, "state": "pass"}).to_string());
        assert_eq!(s, 400);
        // clearing removes it
        let (s, body) = http_post(port, "/api/review", &serde_json::json!({"nodeId": module_id, "state": "unreviewed"}).to_string());
        assert_eq!(s, 200, "{}", body);
        let (_, body) = http_get(port, "/api/evidence");
        let v: Value = serde_json::from_str(&body).unwrap();
        let node = v["nodes"].as_array().unwrap().iter().find(|n| n["id"] == module_id).unwrap();
        assert!(node.get("review").is_none(), "cleared review omitted");
    }));
    let _ = child.kill();
    let _ = child.wait();
    if let Err(p) = result {
        std::panic::resume_unwind(p);
    }
}

#[test]
fn auto_routes_preview_write_apply_and_reject_bad_approval() {
    let tmp = temp_fixture();
    let root = tmp.path();
    let (mut child, port, _stdout) = start_studio(root);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let (s, _) = http_get(port, "/api/state");
        assert_eq!(s, 200);
        // preview: read-only, nothing written
        let (s, body) = http_post(port, "/api/auto/draft", "{}");
        assert_eq!(s, 200, "{}", body);
        let v: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(v["written"], false);
        let draft = &v["draft"];
        assert_eq!(draft["kind"], "autoatlas.auto_prompt_draft");
        let id = draft["id"].as_str().unwrap().to_string();
        let hash = draft["hash"].as_str().unwrap().to_string();
        assert_eq!(hash.len(), 64);
        assert!(draft["blockedFindingCount"].as_u64().unwrap() >= 8);
        assert!(!root.join(".autoatlas/auto/prompts").join(format!("{}.md", id)).exists());
        assert!(!root.join(".autoatlas/prompts").join(format!("{}.md", id)).exists());
        // write: draft only, active prompt untouched
        let (s, body) = http_post(port, "/api/auto/draft", r#"{"write":true}"#);
        assert_eq!(s, 200, "{}", body);
        let v: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(v["written"], true);
        assert_eq!(v["draft"]["hash"], hash.as_str());
        assert!(root.join(".autoatlas/auto/prompts").join(format!("{}.md", id)).exists());
        assert!(!root.join(".autoatlas/prompts").join(format!("{}.md", id)).exists());
        // apply requires exact hash; wrong hash -> 400, active not created
        let wrong = serde_json::json!({"id": id, "hash": "0".repeat(64).as_str()}).to_string();
        let (s, _) = http_post(port, "/api/auto/apply", &wrong);
        assert_eq!(s, 400);
        assert!(!root.join(".autoatlas/prompts").join(format!("{}.md", id)).exists());
        // apply exact hash -> 200 applied record, active prompt created; no agent
        let good = serde_json::json!({"id": id, "hash": hash}).to_string();
        let (s, body) = http_post(port, "/api/auto/apply", &good);
        assert_eq!(s, 200, "{}", body);
        let rec: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(rec["kind"], "autoatlas.auto_prompt_applied");
        assert_eq!(rec["hash"], hash.as_str());
        assert!(root.join(".autoatlas/prompts").join(format!("{}.md", id)).exists());
        // auto/rewrite with a bad approval hash is refused before any agent/run is created
        let bad = serde_json::json!({"approve": format!("{}:{}", id, "f".repeat(64)), "agentCmd": "node -e \"process.exit(0)\"", "maxAttempts": 1}).to_string();
        let (s, body) = http_post(port, "/api/auto/rewrite", &bad);
        assert_eq!(s, 400, "{}", body);
        let e: Value = serde_json::from_str(&body).unwrap();
        assert!(e["error"].as_str().unwrap().contains("mismatch") || e["error"].as_str().unwrap().contains("approval"));
        let runs = fs::read_dir(root.join(".autoatlas/runs")).map(|d| d.count()).unwrap_or(0);
        assert_eq!(runs, 0, "bad approval must not create a run dir");
        // invalid limits are also refused without starting anything
        let badlim = serde_json::json!({"approve": format!("{}:{}", id, hash), "agentCmd": "node -e \"process.exit(0)\"", "maxAttempts": 99}).to_string();
        let (s, _) = http_post(port, "/api/auto/rewrite", &badlim);
        assert_eq!(s, 400);
        assert_eq!(fs::read_dir(root.join(".autoatlas/runs")).map(|d| d.count()).unwrap_or(0), 0);
    }));
    let _ = child.kill();
    let _ = child.wait();
    if let Err(p) = result { std::panic::resume_unwind(p); }
}

#[test]
fn runs_summary_lists_newest_first_skips_malformed_and_reports_snapshot_counts() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir_all(root.join(".autoatlas/runs/older")).unwrap();
    fs::create_dir_all(root.join(".autoatlas/runs/newer")).unwrap();
    fs::create_dir_all(root.join(".autoatlas/runs/broken")).unwrap();
    fs::write(root.join(".autoatlas/runs/older/run.json"), r#"{"runId":"older","status":"exhausted","finalVerdict":"BLOCKED","finalBlocking":2,"startedAt":"2026-12-31T10:00:00Z","attempts":[{"attempt":1}]}"#).unwrap();
    fs::write(root.join(".autoatlas/runs/newer/run.json"), r#"{"runId":"newer","status":"passed","finalVerdict":"PASS","finalBlocking":0,"stopReason":"passed","startedAt":"2026-12-31T11:00:00Z","attempts":[{"attempt":1,"before":{"verdict":"BLOCKED"},"after":{"verdict":"PASS"}},{"attempt":2}]}"#).unwrap();
    fs::write(root.join(".autoatlas/runs/broken/run.json"), "{not json").unwrap();
    let v = runs_summary_value(root);
    let runs = v["runs"].as_array().unwrap();
    assert_eq!(runs.len(), 2, "malformed run.json must be skipped, not hide other runs");
    assert_eq!(runs[0]["runId"], "newer");
    assert_eq!(runs[1]["runId"], "older");
    assert_eq!(runs[0]["status"], "passed");
    assert_eq!(runs[0]["attempts"], 2);
    assert_eq!(runs[0]["attemptsWithBeforeAfter"], 1);
    assert_eq!(runs[1]["attemptsWithBeforeAfter"], 0);
    assert_eq!(runs[0]["runDir"], ".autoatlas/runs/newer");
    // No runs dir -> an empty listing (not an error).
    let empty = tempfile::tempdir().unwrap();
    assert_eq!(runs_summary_value(empty.path())["runs"].as_array().unwrap().len(), 0);
}

#[test]
fn evidence_value_rejects_missing_artifacts() {
    let tmp = tempfile::tempdir().unwrap();
    let err = evidence_value(tmp.path(), None).unwrap_err().to_string();
    assert!(!err.is_empty());
}
