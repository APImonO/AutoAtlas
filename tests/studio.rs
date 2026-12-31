use std::fs;
use std::path::{Path, PathBuf};

use autoatlas::config::load_config;
use autoatlas::structure::StudioOp;
use autoatlas::studio::{compile_value, state_value};

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples").join("polyglot-demo")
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
    // Never inherit a previously persisted structure policy from the checked-in fixture.
    let policy = tmp.path().join(".autoatlas/structure-policy.yaml");
    if policy.exists() {
        fs::remove_file(policy).unwrap();
    }
    tmp
}

fn findings_of<'a>(v: &'a serde_json::Value, title: &str) -> Vec<&'a serde_json::Value> {
    v["assessment"]["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["title"] == title)
        .collect()
}

#[test]
fn studio_state_contains_project_map_assessment_config() {
    let tmp = temp_fixture();
    let v = state_value(tmp.path()).unwrap();
    assert_eq!(v["repo"], "polyglot-demo");
    assert_eq!(v["projectMap"]["languages"].as_object().unwrap().len(), 4);
    assert_eq!(v["assessment"]["verdict"], "BLOCKED");
    assert_eq!(v["assessment"]["blockingCount"], 8);
    assert!(v["projectMap"]["modules"].as_array().unwrap().len() >= 10);
    assert!(v["config"]["gates"]["cycles"].is_string());
    // state writes fresh artifacts for the UI
    assert!(tmp.path().join(".autoatlas/project.map.json").exists());
    assert!(tmp.path().join(".autoatlas/assessment.json").exists());
    assert!(tmp.path().join(".autoatlas/assessment.sarif").exists());
}

#[test]
fn studio_compile_returns_plan_and_prompts_for_forbid_edge_and_move() {
    let tmp = temp_fixture();
    let ops: Vec<StudioOp> = serde_json::from_value(serde_json::json!([
        {"type": "forbidEdge", "from": "ts/billing", "to": "ts/auth"},
        {"type": "moveFile", "file": "ts/billing/invoice.ts", "toModule": "ts/ledger"}
    ]))
    .unwrap();
    let v = compile_value(tmp.path(), &ops).unwrap();
    let tasks = v["plan"]["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), 2);
    for t in tasks {
        assert!(t["id"].is_string());
        assert!(t["scope"].is_array());
        assert!(t["dependsOn"].is_array());
        assert!(t["goal"].is_string());
    }
    let prompts = v["prompts"].as_array().unwrap();
    assert_eq!(prompts.len(), 2);
    let forbid = prompts.iter().find(|p| p["id"] == "T02").unwrap();
    assert!(forbid["prompt"].as_str().unwrap().contains("## ROLE"));
    assert!(forbid["prompt"].as_str().unwrap().contains("ts/billing"));
    assert!(tmp.path().join(".autoatlas/structure-plan.json").exists());
    assert!(tmp.path().join(".autoatlas/prompts/T01.md").exists());
    assert!(tmp.path().join(".autoatlas/prompts/T02.md").exists());

    // empty ops → empty plan, no prompts
    let empty = compile_value(tmp.path(), &[]).unwrap();
    assert!(empty["plan"]["tasks"].as_array().unwrap().is_empty());
    assert!(empty["prompts"].as_array().unwrap().is_empty());
}

#[test]
fn studio_compile_persists_forbid_edge_and_state_assessment_enforce_it() {
    let tmp = temp_fixture();
    let ops: Vec<StudioOp> = serde_json::from_value(serde_json::json!([
        {"type": "forbidEdge", "from": "mod:ts/billing", "to": "/ts/auth/", "note": "billing must not use auth internals"}
    ]))
    .unwrap();
    let v = compile_value(tmp.path(), &ops).unwrap();
    let policy = &v["policy"];
    assert_eq!(policy["changed"], true);
    assert_eq!(policy["policyFile"], ".autoatlas/structure-policy.yaml");
    assert_eq!(policy["warnings"].as_array().unwrap().len(), 0);
    let rules = policy["forbidEdges"].as_array().unwrap();
    assert_eq!(rules.len(), 1);
    assert_eq!(rules[0]["id"], "forbid:ts/billing->ts/auth");
    assert_eq!(rules[0]["from"], "ts/billing");
    assert_eq!(rules[0]["to"], "ts/auth");
    assert_eq!(rules[0]["note"], "billing must not use auth internals");
    assert!(policy["allowEdges"].as_array().unwrap().is_empty());
    assert!(policy["lockedContracts"].as_array().unwrap().is_empty());

    // The policy is persisted and picked up by a fresh load_config (quality.yaml + policy merged).
    let policy_file = tmp.path().join(".autoatlas/structure-policy.yaml");
    assert!(policy_file.exists());
    let raw = fs::read_to_string(&policy_file).unwrap();
    assert!(raw.contains("forbidEdges:"));
    assert!(raw.contains("forbid:ts/billing->ts/auth"));
    let cfg = load_config(tmp.path()).unwrap();
    assert!(cfg.architecture.boundaries.iter().any(|b| b.id == "billing-no-auth"));
    assert!(cfg
        .architecture
        .forbid_edges
        .iter()
        .any(|r| r.from == "ts/billing" && r.to == "ts/auth" && r.id == "forbid:ts/billing->ts/auth"));

    // state_value reloads the policy: the assessment now carries the forbidden-edge boundary finding.
    let state = state_value(tmp.path()).unwrap();
    assert!(state["config"]["architecture"]["forbidEdges"]
        .as_array()
        .unwrap()
        .iter()
        .any(|r| r["id"] == "forbid:ts/billing->ts/auth"));
    let hits = findings_of(&state, "Forbidden edge violation");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0]["ruleId"], "boundary");
    assert_eq!(hits[0]["dimension"], "architecture");
    assert_eq!(hits[0]["file"], "ts/billing/invoice.ts");
    assert_eq!(
        hits[0]["fingerprint"],
        "forbid-edge:forbid:ts/billing->ts/auth:ts/billing/invoice.ts:ts/auth/session.ts"
    );
    assert!(hits[0]["message"].as_str().unwrap().contains("billing must not use auth internals"));
    // 4 glob boundary findings + 1 forbidden edge = 5; 4 cycles remain -> 9 blocking.
    assert_eq!(state["assessment"]["metrics"]["boundaryViolations"], 5);
    assert_eq!(state["assessment"]["blockingCount"], 9);

    // Compiling the same ops again is a byte-for-byte no-op on the policy file.
    let bytes1 = fs::read(&policy_file).unwrap();
    let v2 = compile_value(tmp.path(), &ops).unwrap();
    assert_eq!(v2["policy"]["changed"], false);
    assert_eq!(v2["policy"]["forbidEdges"].as_array().unwrap().len(), 1);
    assert_eq!(fs::read(&policy_file).unwrap(), bytes1);
}

#[test]
fn studio_compile_persists_allow_edge_and_exempts_the_glob_boundary() {
    let tmp = temp_fixture();
    let ops = vec![StudioOp::AllowEdge { from: "mod:ts/billing".into(), to: "/ts/auth/".into() }];
    let v = compile_value(tmp.path(), &ops).unwrap();
    assert_eq!(v["policy"]["changed"], true);
    let allows = v["policy"]["allowEdges"].as_array().unwrap();
    assert_eq!(allows.len(), 1);
    assert_eq!(allows[0]["from"], "ts/billing");
    assert_eq!(allows[0]["to"], "ts/auth");
    assert!(v["policy"]["forbidEdges"].as_array().unwrap().is_empty());

    let state = state_value(tmp.path()).unwrap();
    assert!(state["config"]["architecture"]["allowEdges"]
        .as_array()
        .unwrap()
        .iter()
        .any(|a| a["from"] == "ts/billing" && a["to"] == "ts/auth"));
    // Only the ts billing -> auth glob violation is exempted; cpp/java/python still fail.
    assert_eq!(state["assessment"]["metrics"]["boundaryViolations"], 3);
    assert_eq!(state["assessment"]["blockingCount"], 7);
    let boundary_hits: Vec<&serde_json::Value> = state["assessment"]["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["ruleId"] == "boundary")
        .collect();
    assert_eq!(boundary_hits.len(), 3);
    assert!(boundary_hits
        .iter()
        .all(|f| !f["fingerprint"].as_str().unwrap().contains("ts/billing/invoice.ts:ts/auth/session.ts")));
    assert!(findings_of(&state, "Forbidden edge violation").is_empty());
}

#[test]
fn studio_compile_persists_lock_contract_and_refreshes_it_after_an_edit() {
    let tmp = temp_fixture();
    let session = tmp.path().join("ts/auth/session.ts");
    let original = fs::read(&session).unwrap();
    let original_hash = autoatlas::util::sha256_hex(&original);
    let ops: Vec<StudioOp> = serde_json::from_value(serde_json::json!([
        {"type": "lockContract", "module": "mod:ts/auth", "note": "auth surface frozen"}
    ]))
    .unwrap();
    let v = compile_value(tmp.path(), &ops).unwrap();
    assert_eq!(v["policy"]["changed"], true);
    let locks = v["policy"]["lockedContracts"].as_array().unwrap();
    assert_eq!(locks.len(), 1);
    assert_eq!(locks[0]["module"], "ts/auth");
    assert_eq!(locks[0]["files"], 1);
    assert!(locks[0]["lockedAt"].as_str().map(|s| !s.is_empty()).unwrap_or(false));
    let cfg = load_config(tmp.path()).unwrap();
    let rule = &cfg.architecture.locked_contracts[0];
    assert_eq!(rule.module, "ts/auth");
    assert_eq!(rule.note.as_deref(), Some("auth surface frozen"));
    assert_eq!(rule.files.get("ts/auth/session.ts"), Some(&original_hash));

    // Intact: no locked-contract finding.
    let state = state_value(tmp.path()).unwrap();
    assert!(findings_of(&state, "Locked contract changed").is_empty());
    assert_eq!(state["assessment"]["metrics"]["boundaryViolations"], 4);

    // Edit the locked file: state_value re-assesses from disk and reports the changed hash.
    let mut edited = original.clone();
    edited.extend_from_slice(b"\n// edited after being locked\nexport const edited = true;\n");
    fs::write(&session, &edited).unwrap();
    let state2 = state_value(tmp.path()).unwrap();
    let hits = findings_of(&state2, "Locked contract changed");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0]["ruleId"], "boundary");
    assert_eq!(hits[0]["file"], "ts/auth/session.ts");
    assert_eq!(hits[0]["blocking"], true);
    assert!(hits[0]["fingerprint"]
        .as_str()
        .unwrap()
        .starts_with("locked-contract:ts/auth:ts/auth/session.ts:"));
    assert_eq!(state2["assessment"]["metrics"]["boundaryViolations"], 5);

    // Re-running lockContract through compile refreshes the recorded hash -> finding disappears.
    let v2 = compile_value(tmp.path(), &ops).unwrap();
    assert_eq!(v2["policy"]["changed"], true);
    let refreshed_hash = autoatlas::util::sha256_hex(&edited);
    assert_ne!(refreshed_hash, original_hash);
    let cfg2 = load_config(tmp.path()).unwrap();
    assert_eq!(cfg2.architecture.locked_contracts.len(), 1);
    assert_eq!(
        cfg2.architecture.locked_contracts[0].files.get("ts/auth/session.ts"),
        Some(&refreshed_hash)
    );
    let state3 = state_value(tmp.path()).unwrap();
    assert!(findings_of(&state3, "Locked contract changed").is_empty());
    assert_eq!(state3["assessment"]["metrics"]["boundaryViolations"], 4);

    // An idempotent re-compile does not rewrite the policy bytes.
    let bytes = fs::read(tmp.path().join(".autoatlas/structure-policy.yaml")).unwrap();
    let v3 = compile_value(tmp.path(), &ops).unwrap();
    assert_eq!(v3["policy"]["changed"], false);
    assert_eq!(fs::read(tmp.path().join(".autoatlas/structure-policy.yaml")).unwrap(), bytes);
}
