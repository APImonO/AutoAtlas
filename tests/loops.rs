use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use autoatlas::analyze::analyze_repo;
use autoatlas::assess::{assessment_to_sarif, assess_repo, write_assessment_artifacts, write_baseline};
use autoatlas::config::load_config;
use autoatlas::prompt::generate_fix_prompt;
use serde_json::Value;

fn fixture_root() -> PathBuf {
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
    // only source + quality config: avoid copying generated artifacts
    copy_dir(&fixture_root(), tmp.path());
    let auto = tmp.path().join(".autoatlas");
    for ent in fs::read_dir(&auto).unwrap() {
        let ent = ent.unwrap();
        let name = ent.file_name().to_string_lossy().to_string();
        if name != "quality.yaml" {
            let p = ent.path();
            if p.is_dir() { fs::remove_dir_all(&p).unwrap(); } else { fs::remove_file(&p).unwrap(); }
        }
    }
    tmp
}

#[test]
fn fix_prompt_is_generated_from_current_blocking_findings() {
    let tmp = temp_fixture();
    let cfg = load_config(tmp.path()).unwrap();
    let a = analyze_repo(tmp.path(), &cfg, None).unwrap();
    let r = assess_repo(tmp.path(), &a, &cfg, None, None).unwrap();

    let g = generate_fix_prompt(&a, &r, &cfg, Some("T-fix".into()), Some(80000), Some("2026-01-01T00:00:00Z".into())).unwrap();
    assert_eq!(g.id, "T-fix");
    assert!(g.prompt.contains("BLOCKERS:"));
    assert!(g.prompt.contains("[cycles]"));
    assert!(g.prompt.contains("[boundary]"));
    assert!(g.prompt.contains("billing-no-auth"));
    assert!(g.prompt.contains("python/app/auth/session.py"));
    assert!(g.scope.len() >= 12, "blocking files + targets + cycle files should be in scope, got {:?}", g.scope);
    assert!(g.scope.iter().any(|s| s == "ts/orders/order.ts"), "cycle partner must be editable");
    assert!(g.scope.iter().any(|s| s == "cpp/include/auth/session.hpp"), "boundary target must be editable");
    assert!(g.prompt.contains("## DONE WHEN"));
    assert_eq!(g.included.iter().filter(|c| c.role == "scope").count(), g.scope.len());

    // if findings are baselined the gate has no blockers → fix prompt must refuse
    let fps: Vec<String> = r.findings.iter().map(|f| f.fingerprint.clone()).collect();
    write_baseline(tmp.path(), &fps).unwrap();
    let r2 = assess_repo(tmp.path(), &a, &cfg, Some(&fps.iter().cloned().collect()), None).unwrap();
    assert_eq!(r2.blocking_count, 0);
    assert!(generate_fix_prompt(&a, &r2, &cfg, None, None, None).is_err());
}

#[test]
fn sarif_export_maps_every_finding_and_is_written_as_artifact() {
    let tmp = temp_fixture();
    let cfg = load_config(tmp.path()).unwrap();
    let a = analyze_repo(tmp.path(), &cfg, None).unwrap();
    let r = assess_repo(tmp.path(), &a, &cfg, None, None).unwrap();

    let sarif = assessment_to_sarif(&r);
    assert_eq!(sarif["version"], "2.1.0");
    let results = sarif["runs"][0]["results"].as_array().unwrap();
    assert_eq!(results.len(), r.findings.len());
    assert!(results.iter().any(|x| x["ruleId"] == "cycles" && x["level"] == "error"));
    assert!(results.iter().any(|x| x["ruleId"] == "largeFile" && x["level"] == "note"));
    assert!(results.iter().all(|x| x["partialFingerprints"]["autoatlas/v1"].is_string()));
    let num_locs = results.iter().filter(|x| x["locations"].as_array().map(|a| !a.is_empty()).unwrap_or(false)).count();
    assert_eq!(num_locs, r.findings.iter().filter(|f| f.file.is_some()).count());

    write_assessment_artifacts(tmp.path(), &r).unwrap();
    let on_disk: Value = serde_json::from_str(&fs::read_to_string(tmp.path().join(".autoatlas/assessment.sarif")).unwrap()).unwrap();
    assert_eq!(on_disk["runs"][0]["results"].as_array().unwrap().len(), r.findings.len());
    assert!(tmp.path().join(".autoatlas/passport.md").exists());
    assert!(tmp.path().join(".autoatlas/assessment.json").exists());
}

#[test]
fn mcp_stdio_server_lists_tools_and_runs_gate_and_prompt() {
    let tmp = temp_fixture();
    let exe = env!("CARGO_BIN_EXE_atlas");
    let mut child = Command::new(exe)
        .args(["mcp"])
        .current_dir(tmp.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let stdin = child.stdin.as_mut().unwrap();
        let lines = [
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}"#,
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"atlas_run_gate","arguments":{}}}"#,
            r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"atlas_generate_task_prompt","arguments":{"goal":"Fix the billing boundary","modules":["python/app/billing"]}}}"#,
            r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"atlas_get_project_map","arguments":{}}}"#,
        ];
        for l in lines {
            writeln!(stdin, "{}", l).unwrap();
        }
    }
    drop(child.stdin.take());
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let stdout = String::from_utf8_lossy(&out.stdout);
    let responses: Vec<Value> = stdout.lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    assert_eq!(responses.len(), 5, "notification must not get a response; got {}", stdout);

    let init = responses.iter().find(|r| r["id"] == 1).unwrap();
    assert_eq!(init["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(init["result"]["serverInfo"]["name"], "autoatlas");

    let list = responses.iter().find(|r| r["id"] == 2).unwrap();
    let names: Vec<&str> = list["result"]["tools"].as_array().unwrap().iter().filter_map(|t| t["name"].as_str()).collect();
    for expected in ["atlas_get_project_map", "atlas_get_quality_passport", "atlas_run_gate", "atlas_generate_task_prompt", "atlas_generate_fix_prompt"] {
        assert!(names.contains(&expected), "missing MCP tool {}", expected);
    }

    let gate = responses.iter().find(|r| r["id"] == 3).unwrap();
    let gate_text = gate["result"]["content"][0]["text"].as_str().unwrap();
    let gate_json: Value = serde_json::from_str(gate_text).unwrap();
    assert_eq!(gate_json["verdict"], "BLOCKED");
    assert_eq!(gate_json["blockingCount"], 8);
    assert_eq!(gate_json["blocking"].as_array().unwrap().len(), 8);

    let prompt = responses.iter().find(|r| r["id"] == 4).unwrap();
    let prompt_text = prompt["result"]["content"][0]["text"].as_str().unwrap();
    assert!(prompt_text.contains("## ROLE"));
    assert!(prompt_text.contains("python/app/billing/invoice.py"));
    assert!(prompt_text.contains("ARTIFACTS:"));

    let pm = responses.iter().find(|r| r["id"] == 5).unwrap();
    let pm_text = pm["result"]["content"][0]["text"].as_str().unwrap();
    let pm_json: Value = serde_json::from_str(pm_text).unwrap();
    assert_eq!(pm_json["languages"].as_object().unwrap().len(), 4);
    assert!(pm_json["languageCoverage"].as_array().unwrap().iter().all(|c| c["capabilities"]["imports"] == true));

    // sanity: no unresolved imports in the MCP project map
    let files = pm_json["files"].as_array().unwrap();
    let unresolved = files.iter().flat_map(|f| f["imports"].as_array().unwrap()).filter(|i| i["kind"] == "unresolved").count();
    assert_eq!(unresolved, 0);

    // generated prompt artifact must exist (random id)
    let prompts_dir = tmp.path().join(".autoatlas/prompts");
    assert!(prompts_dir.exists());
    let md_count = fs::read_dir(&prompts_dir).unwrap().filter_map(|e| e.ok()).filter(|e| e.path().extension().map(|x| x == "md").unwrap_or(false)).count();
    assert!(md_count >= 1);
}
