//! R3b entry consistency: quality options (`--run-commands`, `--sarif` / `sarifFiles`,
//! `verification.strict`) must reach fix-prompt, the MCP tools, Studio state/rewrite and
//! `atlas rewrite` without changing the default static-only behaviour.
//!
//! All fixtures are throw-away temp directories; commands use `node -e ...` and the
//! rewrite agent is a local Node script, so nothing here needs a network or an LLM.

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Output, Stdio};
use std::time::Duration;

use autoatlas::assess::AssessOptions;
use autoatlas::studio::{state_value, state_value_with_options};
use serde_json::{json, Value};

// ---------------------------------------------------------------------------
// Fixtures and generic helpers
// ---------------------------------------------------------------------------

const CLEAN_JS: &str = "export function add(a, b) { return a + b; }\n";
const CYCLE_A_JS: &str = "import { b } from './b.js';\nexport function a() { return b(); }\n";
const CYCLE_B_JS: &str = "import { a } from './a.js';\nexport function b() { return a(); }\n";

fn write_file(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, content).unwrap();
}

fn fixture(files: &[(&str, &str)], quality_yaml: &str) -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    for (rel, content) in files {
        write_file(tmp.path(), rel, content);
    }
    write_file(tmp.path(), ".autoatlas/quality.yaml", quality_yaml);
    tmp
}

fn clean_fixture(quality_yaml: &str) -> tempfile::TempDir {
    fixture(&[("src/app.js", CLEAN_JS)], quality_yaml)
}

/// Default gates (cycles: block), plus a required command that fails with exit 3.
const FAILING_COMMAND_YAML: &str = r#"schemaVersion: "0.2"
commands:
  - id: must-fail
    command: "node -e \"console.error('gate boom');process.exit(3)\""
    timeoutSecs: 30
    required: true
    dimension: correctness
"#;

/// strict=true + one required command that passes.
const STRICT_PASS_YAML: &str = r#"schemaVersion: "0.2"
verification:
  strict: true
commands:
  - id: lint-ok
    command: "node -e \"process.exit(0)\""
    timeoutSecs: 30
    required: true
    dimension: correctness
"#;

/// strict=true + one required command that fails (used by MCP tests).
const STRICT_FAIL_YAML: &str = r#"schemaVersion: "0.2"
verification:
  strict: true
commands:
  - id: must-fail
    command: "node -e \"console.error('gate boom');process.exit(3)\""
    timeoutSecs: 30
    required: true
    dimension: correctness
"#;

fn sarif_doc(results: Value, rules: Value) -> String {
    let doc = json!({
        "version": "2.1.0",
        "runs": [{
            "tool": {"driver": {"name": "TestLint", "rules": rules}},
            "results": results
        }]
    });
    serde_json::to_string_pretty(&doc).unwrap()
}

/// One blocking SARIF error (`sarif.TestLint.E001`) at `uri:1`.
fn failing_sarif(uri: &str) -> String {
    sarif_doc(
        json!([{
            "ruleId": "E001",
            "level": "error",
            "message": {"text": "lint violation from external SARIF"},
            "locations": [{"physicalLocation": {"artifactLocation": {"uri": uri}, "region": {"startLine": 1}}}]
        }]),
        json!([{"id": "E001"}]),
    )
}

/// One non-blocking SARIF warning (`sarif.TestLint.W001`) at `uri:1`.
fn warning_sarif(uri: &str) -> String {
    sarif_doc(
        json!([{
            "ruleId": "W001",
            "level": "warning",
            "message": {"text": "style hint from external SARIF"},
            "locations": [{"physicalLocation": {"artifactLocation": {"uri": uri}, "region": {"startLine": 1}}}]
        }]),
        json!([{"id": "W001"}]),
    )
}

fn atlas_in(cwd: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_atlas"))
        .args(args)
        .current_dir(cwd)
        .env_remove("ATLAS_AGENT_CMD")
        .env_remove("AUTOATLAS_AGENT_CMD")
        .output()
        .expect("run atlas binary")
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

fn stdout_of(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr_of(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn read_json(path: &Path) -> Value {
    let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {}", path.display(), e));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("parse {}: {}", path.display(), e))
}

fn rule_ids(v: &Value) -> Vec<String> {
    let mut ids: Vec<String> = v["findings"]
        .as_array()
        .unwrap_or(&Vec::new())
        .iter()
        .filter_map(|f| f["ruleId"].as_str().map(|s| s.to_string()))
        .collect();
    ids.sort();
    ids
}

fn ends_with_report(src: &str, rel: &str) -> bool {
    src.replace('\\', "/").ends_with(rel)
}

fn rewrite_run_dir(root: &Path, id: &str) -> PathBuf {
    root.join(".autoatlas").join("runs").join(id)
}

// ---------------------------------------------------------------------------
// Fake agent scripts (Node; never touches the network)
// ---------------------------------------------------------------------------

fn write_agent(dir: &Path, name: &str, body: &str) -> PathBuf {
    let path = dir.join(name);
    let template = r#"
'use strict';
const fs = require('fs');
const path = require('path');
let input = '';
process.stdin.setEncoding('utf8');
process.stdin.on('data', (chunk) => { input += chunk; });
process.stdin.on('end', () => {
  const evidenceDir = process.argv[2];
  fs.mkdirSync(evidenceDir, { recursive: true });
  const countFile = path.join(evidenceDir, 'invocations.txt');
  const count = fs.existsSync(countFile) ? parseInt(fs.readFileSync(countFile, 'utf8'), 10) : 0;
  fs.writeFileSync(countFile, String(count + 1));
  try {
__BODY__
    process.exit(0);
  } catch (err) {
    console.error('FAKE_AGENT_FAILED', err && err.stack || err);
    process.exit(91);
  }
});
"#;
    fs::write(&path, template.replace("__BODY__", body)).unwrap();
    path
}

fn agent_cmd(script: &Path, evidence: &Path) -> String {
    format!("node \"{}\" \"{}\"", script.display(), evidence.display())
}

fn invocations(evidence: &Path) -> i32 {
    fs::read_to_string(evidence.join("invocations.txt"))
        .map(|s| s.trim().parse::<i32>().unwrap_or(-1))
        .unwrap_or(0)
}

// ---------------------------------------------------------------------------
// A. CLI `atlas fix-prompt`: --run-commands / --sarif
// ---------------------------------------------------------------------------

#[test]
fn fix_prompt_run_commands_adds_command_blockers_to_the_prompt() {
    let tmp = fixture(
        &[("src/a.js", CYCLE_A_JS), ("src/b.js", CYCLE_B_JS)],
        FAILING_COMMAND_YAML,
    );
    let root = tmp.path();

    // Default (no --run-commands): static-only blockers -> only the cycle.
    let out = atlas_in(root, &["fix-prompt", ".", "--print", "--id", "fix-static"]);
    assert_eq!(out.status.code(), Some(0), "static fix-prompt failed: {}", stderr_of(&out));
    let static_prompt = stdout_of(&out);
    assert!(static_prompt.contains("cycles"), "prompt should contain the cycle blocker: {}", static_prompt);
    assert!(
        !static_prompt.contains("command.must-fail"),
        "without --run-commands the failing command must not be a blocker: {}",
        static_prompt
    );
    let static_assessment = read_json(&root.join(".autoatlas/assessment.json"));
    assert_eq!(static_assessment["verdict"], "BLOCKED");
    assert_eq!(static_assessment["blockingCount"], 1);
    assert_eq!(static_assessment["executedChecks"].as_array().unwrap().len(), 0);

    // With --run-commands: the failing required command is measured and added as a blocker.
    let out = atlas_in(root, &["fix-prompt", ".", "--print", "--id", "fix-commands", "--run-commands"]);
    assert_eq!(out.status.code(), Some(0), "fix-prompt --run-commands failed: {}", stderr_of(&out));
    let command_prompt = stdout_of(&out);
    assert!(command_prompt.contains("cycles"), "static blocker should remain: {}", command_prompt);
    assert!(
        command_prompt.contains("command.must-fail"),
        "prompt should include the command blocker: {}",
        command_prompt
    );
    assert!(command_prompt.contains("exit code 3"), "command failure detail should be in the blocker: {}", command_prompt);
    let command_assessment = read_json(&root.join(".autoatlas/assessment.json"));
    assert_eq!(command_assessment["verdict"], "BLOCKED");
    assert_eq!(command_assessment["blockingCount"], 2, "cycle + failing required command");
    assert_eq!(command_assessment["executedChecks"].as_array().unwrap().len(), 1);
    assert_eq!(command_assessment["executedChecks"][0]["id"], "must-fail");
    assert_eq!(command_assessment["executedChecks"][0]["status"], "fail");
}

#[test]
fn fix_prompt_sarif_adds_sarif_blockers() {
    let tmp = fixture(
        &[("src/a.js", CYCLE_A_JS), ("src/b.js", CYCLE_B_JS)],
        "schemaVersion: \"0.2\"\n",
    );
    let root = tmp.path();
    write_file(root, "reports/report.sarif", &failing_sarif("src/a.js"));

    // Without --sarif the report on disk is ignored.
    let out = atlas_in(root, &["fix-prompt", ".", "--print", "--id", "fix-no-sarif"]);
    assert_eq!(out.status.code(), Some(0), "fix-prompt static failed: {}", stderr_of(&out));
    assert!(!stdout_of(&out).contains("sarif.TestLint.E001"));
    assert_eq!(read_json(&root.join(".autoatlas/assessment.json"))["blockingCount"], 1);

    // With --sarif the external error joins the blockers (and stays blocking).
    let out = atlas_in(root, &["fix-prompt", ".", "--print", "--id", "fix-sarif", "--sarif", "reports/report.sarif"]);
    assert_eq!(out.status.code(), Some(0), "fix-prompt --sarif failed: {}", stderr_of(&out));
    let prompt = stdout_of(&out);
    assert!(prompt.contains("cycles"), "static blocker should remain: {}", prompt);
    assert!(
        prompt.contains("sarif.TestLint.E001"),
        "prompt should include the SARIF blocker: {}",
        prompt
    );
    let assessment = read_json(&root.join(".autoatlas/assessment.json"));
    assert_eq!(assessment["verdict"], "BLOCKED");
    assert_eq!(assessment["blockingCount"], 2, "cycle + SARIF error");
    assert!(
        assessment["provenance"]["sarifSources"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| ends_with_report(s.as_str().unwrap(), "reports/report.sarif")),
        "assessment provenance should record the imported SARIF: {}",
        assessment["provenance"]
    );
}

#[test]
fn fix_prompt_with_only_fileless_command_blocker_fails_closed_without_inventing_scope() {
    let tmp = clean_fixture(FAILING_COMMAND_YAML);
    let root = tmp.path();

    let out = atlas_in(root, &["fix-prompt", ".", "--print", "--run-commands", "--id", "cmd-only"]);
    assert_eq!(out.status.code(), Some(2), "a command-only blocker cannot produce a scoped prompt (exit 2)");
    let err = stderr_of(&out);
    assert!(
        err.contains("Blocking findings have no file locations") && err.contains("cannot build a scoped fix prompt"),
        "expected a no-scope error, got: {}",
        err
    );
    assert!(!root.join(".autoatlas/prompts/cmd-only.md").exists(), "no prompt may be written without a scope");
    // The assessment itself was still recorded: the command blocker is real.
    let assessment = read_json(&root.join(".autoatlas/assessment.json"));
    assert_eq!(assessment["verdict"], "BLOCKED");
    assert_eq!(assessment["blockingCount"], 1);
    assert_eq!(assessment["findings"][0]["ruleId"], "command.must-fail");
    assert!(assessment["findings"][0]["file"].is_null());
}

#[test]
fn fix_prompt_strict_unknown_without_evidence_explains_the_gap_instead_of_claiming_green() {
    let tmp = clean_fixture(STRICT_PASS_YAML);
    let root = tmp.path();

    // strict=true, required command configured, but --run-commands not passed:
    // verdict UNKNOWN with no blocking findings -> no fix prompt, but a clear evidence-gap error.
    let out = atlas_in(root, &["fix-prompt", ".", "--print", "--id", "strict-gap"]);
    assert_eq!(out.status.code(), Some(2), "UNKNOWN without blockers cannot produce a fix prompt");
    let err = stderr_of(&out);
    assert!(err.contains("No blocking findings"), "stderr: {}", err);
    assert!(err.contains("verdict is UNKNOWN"), "strict UNKNOWN must be explained: {}", err);
    assert!(
        err.contains("required command gates were not executed: lint-ok"),
        "the verification gap reason should be surfaced: {}",
        err
    );
    assert!(!root.join(".autoatlas/prompts/strict-gap.md").exists());
    let assessment = read_json(&root.join(".autoatlas/assessment.json"));
    assert_eq!(assessment["verdict"], "UNKNOWN");
    assert_eq!(assessment["blockingCount"], 0);
    assert_eq!(assessment["verification"]["strict"], true);
    assert_eq!(assessment["verification"]["missingRequired"], json!(["lint-ok"]));
    assert_eq!(assessment["verification"]["evidenceComplete"], false);
}

// ---------------------------------------------------------------------------
// B. MCP stdio: tool schemas + options forwarded to gate/passport/fix-prompt
// ---------------------------------------------------------------------------

fn mcp_call(stdin: &mut impl Write, id: u32, name: &str, arguments: Value) {
    let req = json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "tools/call",
        "params": {"name": name, "arguments": arguments}
    });
    writeln!(stdin, "{}", req).unwrap();
}

#[test]
fn mcp_tools_schema_and_quality_options_reach_gate_passport_and_fix_prompt() {
    let tmp = clean_fixture(STRICT_FAIL_YAML);
    let root = tmp.path();
    write_file(root, "reports/report.sarif", &failing_sarif("src/app.js"));

    let exe = env!("CARGO_BIN_EXE_atlas");
    // Run the server from an unrelated cwd: relative `sarifFiles` must resolve against --root.
    let caller_cwd = tempfile::tempdir().unwrap();
    let mut child = Command::new(exe)
        .args(["mcp", "--root", root.to_str().unwrap()])
        .current_dir(caller_cwd.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let stdin = child.stdin.as_mut().unwrap();
        writeln!(
            stdin,
            "{}",
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test","version":"1"}}})
        )
        .unwrap();
        writeln!(stdin, "{}", json!({"jsonrpc":"2.0","method":"notifications/initialized"})).unwrap();
        writeln!(stdin, "{}", json!({"jsonrpc":"2.0","id":2,"method":"tools/list"})).unwrap();
        // 3: default static+no-SARIF gate (strict -> UNKNOWN due to unexecuted required command)
        mcp_call(stdin, 3, "atlas_run_gate", json!({}));
        // 4: opt-in runCommands + SARIF -> BLOCKED with complete verification coverage
        mcp_call(stdin, 4, "atlas_run_gate", json!({"runCommands": true, "sarifFiles": ["reports/report.sarif"]}));
        // 5: full passport with the same options
        mcp_call(stdin, 5, "atlas_get_quality_passport", json!({"runCommands": true, "sarifFiles": ["reports/report.sarif"]}));
        // 6: fix prompt with the same options (SARIF error supplies the file scope; command supplies a fileless blocker)
        mcp_call(
            stdin,
            6,
            "atlas_generate_fix_prompt",
            json!({"id": "mcp-fix", "runCommands": true, "sarifFiles": ["reports/report.sarif"]}),
        );
        // 7: fileless-only command blocker (no SARIF) -> tool error, no invented scope/prompt
        mcp_call(stdin, 7, "atlas_generate_fix_prompt", json!({"id": "mcp-cmd-only", "runCommands": true}));
    }
    drop(child.stdin.take());
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "mcp stderr: {}", String::from_utf8_lossy(&out.stderr));
    let stdout = String::from_utf8_lossy(&out.stdout);
    let responses: Vec<Value> = stdout.lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    assert_eq!(responses.len(), 7, "notification must not get a response; got {}", stdout);

    let by_id = |id: u32| -> &Value { responses.iter().find(|r| r["id"] == id).unwrap_or_else(|| panic!("missing response {}", id)) };

    // ---- tools/list schema ----
    let tools = by_id(2)["result"]["tools"].as_array().unwrap();
    for name in ["atlas_get_quality_passport", "atlas_run_gate", "atlas_generate_fix_prompt"] {
        let tool = tools.iter().find(|t| t["name"] == name).unwrap_or_else(|| panic!("missing tool {}", name));
        let props = &tool["inputSchema"]["properties"];
        assert_eq!(props["runCommands"]["type"], "boolean", "{} runCommands schema", name);
        assert_eq!(props["sarifFiles"]["type"], "array", "{} sarifFiles schema", name);
        assert_eq!(props["sarifFiles"]["items"]["type"], "string", "{} sarifFiles items", name);
        assert_eq!(tool["inputSchema"]["additionalProperties"], false, "{} must keep strict schema", name);
    }
    let fix_tool = tools.iter().find(|t| t["name"] == "atlas_generate_fix_prompt").unwrap();
    assert_eq!(fix_tool["inputSchema"]["properties"]["id"]["type"], "string");
    // The other tools keep their old empty/closed schemas.
    let map_tool = tools.iter().find(|t| t["name"] == "atlas_get_project_map").unwrap();
    assert!(map_tool["inputSchema"]["properties"].as_object().unwrap().is_empty());

    // ---- default gate: strict evidence missing -> UNKNOWN, verification/unknowns present ----
    let g0 = by_id(3);
    assert_eq!(g0["result"]["isError"], false);
    let g0j: Value = serde_json::from_str(g0["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(g0j["verdict"], "UNKNOWN");
    assert_eq!(g0j["blockingCount"], 0);
    assert_eq!(g0j["baselineUsed"], false);
    assert!(g0j["blocking"].as_array().unwrap().is_empty());
    assert_eq!(g0j["verification"]["strict"], true);
    assert_eq!(g0j["verification"]["requiredCommands"], json!(["must-fail"]));
    assert_eq!(g0j["verification"]["executedRequired"], json!([]));
    assert_eq!(g0j["verification"]["missingRequired"], json!(["must-fail"]));
    assert_eq!(g0j["verification"]["evidenceComplete"], false);
    assert!(
        g0j["unknowns"].as_array().unwrap().iter().any(|u| u.as_str().unwrap().contains("required command gates were not executed: must-fail; pass --run-commands")),
        "default strict gate should explain missing evidence: {}",
        g0j["unknowns"]
    );

    // ---- opt-in gate: command + SARIF blockers -> BLOCKED, evidence complete ----
    let g1 = by_id(4);
    assert_eq!(g1["result"]["isError"], false);
    let g1j: Value = serde_json::from_str(g1["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(g1j["verdict"], "BLOCKED");
    assert_eq!(g1j["blockingCount"], 2, "command.must-fail + sarif.TestLint.E001: {}", g1j);
    let blocking_ids: Vec<&str> = g1j["blocking"].as_array().unwrap().iter().filter_map(|b| b["ruleId"].as_str()).collect();
    assert!(blocking_ids.contains(&"command.must-fail"), "blocking: {:?}", blocking_ids);
    assert!(blocking_ids.contains(&"sarif.TestLint.E001"), "blocking: {:?}", blocking_ids);
    assert_eq!(g1j["verification"]["executedRequired"], json!(["must-fail"]));
    assert_eq!(g1j["verification"]["missingRequired"], json!([]));
    assert_eq!(g1j["verification"]["evidenceComplete"], true);
    assert!(g1j["verification"]["reasons"].as_array().unwrap().is_empty());
    assert!(
        !g1j["unknowns"].as_array().unwrap().iter().any(|u| u.as_str().unwrap().contains("required command gates were not executed")),
        "executed evidence must clear the missing-evidence unknown: {}",
        g1j["unknowns"]
    );
    // Existing fields stay present.
    for key in ["verdict", "blockingCount", "advisoryCount", "baselineUsed", "blocking", "unknowns", "verification"] {
        assert!(g1j.get(key).is_some(), "atlas_run_gate must keep/add field {}", key);
    }

    // ---- passport: full assessment reflects BOTH options, relative SARIF resolved against --root ----
    let p = by_id(5);
    assert_eq!(p["result"]["isError"], false, "passport tool error: {}", p);
    let pj: Value = serde_json::from_str(p["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(pj["verdict"], "BLOCKED");
    assert_eq!(pj["blockingCount"], 2);
    assert_eq!(pj["executedChecks"].as_array().unwrap().len(), 1);
    assert_eq!(pj["executedChecks"][0]["id"], "must-fail");
    assert_eq!(pj["executedChecks"][0]["status"], "fail");
    assert_eq!(pj["verification"]["strict"], true);
    assert_eq!(pj["verification"]["evidenceComplete"], true);
    let ids = rule_ids(&pj);
    assert!(ids.contains(&"command.must-fail".to_string()), "ids: {:?}", ids);
    assert!(ids.contains(&"sarif.TestLint.E001".to_string()), "ids: {:?}", ids);
    let sources = pj["provenance"]["sarifSources"].as_array().unwrap();
    assert_eq!(sources.len(), 1, "provenance: {}", pj["provenance"]);
    let src = sources[0].as_str().unwrap();
    assert!(Path::new(src).is_absolute(), "MCP must resolve sarifFiles against --root to an absolute path: {}", src);
    assert!(ends_with_report(src, "reports/report.sarif"), "resolved SARIF path: {}", src);

    // ---- fix prompt: both blockers appear, scope comes only from the SARIF finding's file ----
    let f = by_id(6);
    assert_eq!(f["result"]["isError"], false, "fix prompt tool error: {}", f);
    let text = f["result"]["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("command.must-fail"), "fix prompt should include the command blocker: {}", text);
    assert!(text.contains("sarif.TestLint.E001"), "fix prompt should include the SARIF blocker: {}", text);
    assert!(text.contains("## SCOPE (only these files may be modified)"), "fix prompt should have a SCOPE section");
    assert!(text.contains("src/app.js"), "SARIF finding file should be in scope: {}", text);
    assert!(text.contains("ARTIFACTS:"), "fix prompt text should list artifacts");
    let prompt_path = root.join(".autoatlas/prompts/mcp-fix.md");
    assert!(prompt_path.is_file(), "fix prompt artifact should be written: {}", prompt_path.display());
    let prompt_disk = fs::read_to_string(&prompt_path).unwrap();
    assert!(prompt_disk.contains("command.must-fail") && prompt_disk.contains("sarif.TestLint.E001"));

    // ---- fileless-only command blocker: MCP tool error, no prompt/scope invented ----
    let only_cmd = by_id(7);
    assert_eq!(only_cmd["result"]["isError"], true, "fileless-only blocker must be a tool error: {}", only_cmd);
    let only_cmd_text = only_cmd["result"]["content"][0]["text"].as_str().unwrap();
    assert!(
        only_cmd_text.contains("Blocking findings have no file locations"),
        "expected no-scope tool error, got: {}",
        only_cmd_text
    );
    assert!(!root.join(".autoatlas/prompts/mcp-cmd-only.md").exists(), "no prompt may be written without a scope");
}

// ---------------------------------------------------------------------------
// C. Studio: state_value_with_options + HTTP state query + rewrite API
// ---------------------------------------------------------------------------

#[test]
fn studio_state_value_with_options_supports_run_commands_and_sarif() {
    let tmp = clean_fixture(STRICT_PASS_YAML);
    let root = tmp.path();
    write_file(root, "reports/report.sarif", &failing_sarif("src/app.js"));

    // Default helper keeps the historical static-only behaviour (strict still applies).
    let v0 = state_value(root).unwrap();
    assert_eq!(v0["assessment"]["verdict"], "UNKNOWN", "strict config without evidence must not PASS");
    assert!(v0["assessment"]["executedChecks"].as_array().unwrap().is_empty());
    assert_eq!(v0["assessment"]["verification"]["strict"], true);
    assert_eq!(v0["assessment"]["verification"]["evidenceComplete"], false);
    assert_eq!(v0["assessment"]["verification"]["missingRequired"], json!(["lint-ok"]));
    assert!(
        v0["assessment"]["provenance"]["sarifSources"].as_array().map(|a| a.is_empty()).unwrap_or(true),
        "default state must not import SARIF: {}",
        v0["assessment"]["provenance"]
    );

    // SARIF only (relative path resolved against root): blocking wins over missing-command UNKNOWN,
    // but coverage stays honestly incomplete.
    let sarif_only = state_value_with_options(
        root,
        &AssessOptions { run_commands: false, sarif_files: vec![PathBuf::from("reports/report.sarif")] },
    )
    .unwrap();
    assert_eq!(sarif_only["assessment"]["verdict"], "BLOCKED");
    assert_eq!(sarif_only["assessment"]["blockingCount"], 1);
    assert!(sarif_only["assessment"]["executedChecks"].as_array().unwrap().is_empty());
    assert_eq!(sarif_only["assessment"]["verification"]["evidenceComplete"], false);
    assert_eq!(sarif_only["assessment"]["verification"]["missingRequired"], json!(["lint-ok"]));
    let s0 = sarif_only["assessment"]["provenance"]["sarifSources"][0].as_str().unwrap();
    assert!(Path::new(s0).is_absolute(), "relative sarif should be resolved to absolute: {}", s0);
    assert!(ends_with_report(s0, "reports/report.sarif"), "resolved SARIF path: {}", s0);

    // runCommands + SARIF: command actually runs and SARIF is imported; strict evidence complete.
    let both = state_value_with_options(
        root,
        &AssessOptions { run_commands: true, sarif_files: vec![PathBuf::from("reports/report.sarif")] },
    )
    .unwrap();
    assert_eq!(both["assessment"]["verdict"], "BLOCKED");
    assert_eq!(both["assessment"]["blockingCount"], 1);
    let checks = both["assessment"]["executedChecks"].as_array().unwrap();
    assert_eq!(checks.len(), 1);
    assert_eq!(checks[0]["id"], "lint-ok");
    assert_eq!(checks[0]["status"], "pass");
    assert_eq!(both["assessment"]["verification"]["evidenceComplete"], true);
    assert_eq!(both["assessment"]["verification"]["executedRequired"], json!(["lint-ok"]));
    assert!(both["assessment"]["verification"]["missingRequired"].as_array().unwrap().is_empty());
    let ids = rule_ids(&both["assessment"]);
    assert_eq!(ids, vec!["sarif.TestLint.E001".to_string()]);
}

// ---- tiny HTTP helper for the Studio server ----------------------------------

struct StudioServer {
    child: Child,
    port: u16,
    _stdout: BufReader<ChildStdout>,
}

impl Drop for StudioServer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn start_studio(root: &Path) -> StudioServer {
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
    StudioServer { child, port, _stdout: reader }
}

fn http_request(port: u16, method: &str, path: &str, body: Option<&str>) -> (u16, String) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect studio");
    stream.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
    let body = body.unwrap_or("");
    let req = format!(
        "{} {} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
        method,
        path,
        port,
        body.len(),
        body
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
fn studio_http_state_query_and_rewrite_api_forward_quality_options() {
    let tmp = clean_fixture(STRICT_PASS_YAML);
    let root = tmp.path();
    write_file(root, "reports/report.sarif", &failing_sarif("src/app.js"));
    write_file(root, "reports/second.sarif", &warning_sarif("src/app.js"));

    let evidence = tempfile::tempdir().unwrap();
    let script = write_agent(evidence.path(), "noop-agent.js", "    // no-op agent");
    let cmd = agent_cmd(&script, evidence.path());
    let server = start_studio(root);

    // Default GET /api/state: static-only, strict missing evidence -> UNKNOWN.
    let (status, body) = http_request(server.port, "GET", "/api/state", None);
    assert_eq!(status, 200, "GET /api/state failed: {}", body);
    let v0: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v0["assessment"]["verdict"], "UNKNOWN");
    assert!(v0["assessment"]["executedChecks"].as_array().unwrap().is_empty());
    assert_eq!(v0["assessment"]["verification"]["evidenceComplete"], false);
    assert!(
        v0["assessment"]["provenance"]["sarifSources"].as_array().map(|a| a.is_empty()).unwrap_or(true),
        "default state must not import SARIF: {}",
        v0["assessment"]["provenance"]
    );

    // Query opt-in: runCommands=1 + repeated URL-encoded sarif paths (relative to repo root).
    let (status, body) = http_request(
        server.port,
        "GET",
        "/api/state?runCommands=1&sarif=reports%2Freport.sarif&sarif=reports%2Fsecond.sarif",
        None,
    );
    assert_eq!(status, 200, "GET /api/state?runCommands=1 failed: {}", body);
    let v1: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v1["assessment"]["verdict"], "BLOCKED", "SARIF error should block: {}", v1["assessment"]["verdict"]);
    assert_eq!(v1["assessment"]["blockingCount"], 1);
    let checks = v1["assessment"]["executedChecks"].as_array().unwrap();
    assert_eq!(checks.len(), 1, "runCommands=true should execute the configured command");
    assert_eq!(checks[0]["id"], "lint-ok");
    assert_eq!(checks[0]["status"], "pass");
    assert_eq!(v1["assessment"]["verification"]["evidenceComplete"], true);
    let sources = v1["assessment"]["provenance"]["sarifSources"].as_array().unwrap();
    assert_eq!(sources.len(), 2, "both repeated sarif query values should be imported: {}", v1["assessment"]["provenance"]);
    assert!(sources.iter().any(|s| ends_with_report(s.as_str().unwrap(), "reports/report.sarif")));
    assert!(sources.iter().any(|s| ends_with_report(s.as_str().unwrap(), "reports/second.sarif")));
    assert!(sources.iter().all(|s| Path::new(s.as_str().unwrap()).is_absolute()));

    // POST /api/rewrite with sarifFiles (relative to root) + runCommands=true:
    // initial gate is blocked by the SARIF error (not already_green); the no-op agent cannot fix
    // the external report, so the run is exhausted with finalVerdict BLOCKED and the SARIF input
    // preserved under .autoatlas/runs/<id>/inputs/.
    let body = json!({
        "agentCmd": cmd,
        "sarifFiles": ["reports/report.sarif"],
        "runCommands": true,
        "maxAttempts": 1,
        "runId": "studio-sarif"
    })
    .to_string();
    let (status, resp) = http_request(server.port, "POST", "/api/rewrite", Some(&body));
    assert_eq!(status, 200, "POST /api/rewrite failed: {}", resp);
    let rv: Value = serde_json::from_str(&resp).unwrap();
    assert_eq!(rv["completed"], true, "studio rewrite response: {}", rv);
    assert_eq!(rv["exitCode"], 1, "blocked attempt should finish as exhausted: {}", rv);
    assert_eq!(rv["runId"], "studio-sarif");
    assert_eq!(rv["run"]["status"], "exhausted");
    assert_eq!(rv["run"]["finalVerdict"], "BLOCKED");
    assert_eq!(rv["run"]["runCommands"], true);
    assert_eq!(rv["run"]["sarifInputs"].as_array().unwrap().len(), 1);
    assert_eq!(rv["run"]["sarifInputs"][0]["file"], "inputs/01-report.sarif");
    assert!(
        ends_with_report(rv["run"]["sarifInputs"][0]["source"].as_str().unwrap(), "reports/report.sarif"),
        "source should be the resolved repo path: {}",
        rv["run"]["sarifInputs"][0]["source"]
    );
    let preserved = rewrite_run_dir(root, "studio-sarif").join("inputs").join("01-report.sarif");
    assert!(preserved.is_file(), "preserved SARIF input should exist: {}", preserved.display());
    assert_eq!(invocations(evidence.path()), 1);

    // UI default (no sarifFiles, no runCommands) keeps static-only strict behaviour:
    // UNKNOWN + no blockers -> exhausted/no_fix_prompt, agent never invoked.
    let body = json!({"agentCmd": cmd, "maxAttempts": 1, "runId": "studio-default"}).to_string();
    let (status, resp) = http_request(server.port, "POST", "/api/rewrite", Some(&body));
    assert_eq!(status, 200, "default POST /api/rewrite failed: {}", resp);
    let dv: Value = serde_json::from_str(&resp).unwrap();
    assert_eq!(dv["exitCode"], 1);
    assert_eq!(dv["run"]["status"], "exhausted");
    assert_eq!(dv["run"]["stopReason"], "no_fix_prompt");
    assert_eq!(dv["run"]["finalVerdict"], "UNKNOWN");
    assert_eq!(dv["run"]["runCommands"], false);
    assert!(dv["run"].get("sarifInputs").is_none(), "default request must not attach SARIF inputs");
    assert!(dv["run"]["attempts"].as_array().unwrap().is_empty(), "no agent attempt for UNKNOWN without blockers");
    assert_eq!(invocations(evidence.path()), 1, "default rewrite must not invoke the agent");
}

// ---------------------------------------------------------------------------
// D. `atlas rewrite --sarif`: preflight, input snapshot, cwd resolution, tamper resistance
// ---------------------------------------------------------------------------

#[test]
fn rewrite_cli_sarif_turns_clean_fixture_blocked_and_missing_sarif_exits_2() {
    let tmp = clean_fixture("schemaVersion: \"0.2\"\n");
    let root = tmp.path();
    write_file(root, "reports/report.sarif", &failing_sarif("src/app.js"));
    let evidence = tempfile::tempdir().unwrap();
    let script = write_agent(evidence.path(), "noop-agent.js", "    // no-op agent");
    let cmd = agent_cmd(&script, evidence.path());

    // Without --sarif: already green, exit 0, agent never invoked.
    let out = atlas_in(root, &["rewrite", ".", "--agent-cmd", &cmd, "--id", "no-sarif", "--json"]);
    assert_eq!(out.status.code(), Some(0), "rewrite without sarif failed: {}", stderr_of(&out));
    let rec0 = parse_json(&out);
    assert_eq!(rec0["status"], "already_green");
    assert_eq!(rec0["finalVerdict"], "PASS");
    assert!(rec0.get("sarifInputs").is_none(), "empty SARIF inputs should be omitted from run.json");
    assert_eq!(invocations(evidence.path()), 0);

    // With --sarif: the external error makes the clean fixture BLOCKED, so the run is not
    // already_green and the no-op agent exhausts its single attempt.
    let out = atlas_in(
        root,
        &["rewrite", ".", "--agent-cmd", &cmd, "--id", "with-sarif", "--sarif", "reports/report.sarif", "--max-attempts", "1", "--json"],
    );
    assert_eq!(out.status.code(), Some(1), "blocked rewrite should exit 1: {}\n{}", stdout_of(&out), stderr_of(&out));
    let rec = parse_json(&out);
    assert_eq!(rec["status"], "exhausted");
    assert_eq!(rec["exitCode"], 1);
    assert_eq!(rec["finalVerdict"], "BLOCKED");
    assert_eq!(rec["finalBlocking"], 1);
    assert_eq!(rec["attempts"].as_array().unwrap().len(), 1);
    assert_eq!(rec["attempts"][0]["verdict"], "BLOCKED");
    assert_eq!(rec["sarifInputs"].as_array().unwrap().len(), 1);
    assert_eq!(rec["sarifInputs"][0]["file"], "inputs/01-report.sarif");
    assert!(
        ends_with_report(rec["sarifInputs"][0]["source"].as_str().unwrap(), "reports/report.sarif"),
        "run.json source path: {}",
        rec["sarifInputs"][0]["source"]
    );
    let preserved = rewrite_run_dir(root, "with-sarif").join("inputs").join("01-report.sarif");
    assert!(preserved.is_file(), "preserved input missing: {}", preserved.display());
    assert_eq!(fs::read_to_string(&preserved).unwrap(), failing_sarif("src/app.js"));
    assert_eq!(invocations(evidence.path()), 1);

    // Missing input: exit 2 is a precondition error, before the run dir exists and before any agent.
    let out = atlas_in(
        root,
        &["rewrite", ".", "--agent-cmd", &cmd, "--id", "missing-sarif", "--sarif", "does-not-exist.sarif", "--json"],
    );
    assert_eq!(out.status.code(), Some(2), "missing --sarif must exit 2: {}\n{}", stdout_of(&out), stderr_of(&out));
    let err = stderr_of(&out);
    assert!(err.contains("does-not-exist.sarif"), "stderr should name the missing SARIF: {}", err);
    assert!(err.contains("read --sarif input"), "stderr should explain the read failure: {}", err);
    assert!(!rewrite_run_dir(root, "missing-sarif").exists(), "precondition failure must not create a run directory");
    assert_eq!(invocations(evidence.path()), 1, "missing SARIF must not invoke the agent");

    // Missing input wins even when not green would also need an agent: still a clean exit 2.
    let out = atlas_in(root, &["rewrite", ".", "--id", "missing-no-agent", "--sarif", "nope.sarif", "--json"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr_of(&out).contains("read --sarif input"), "stderr: {}", stderr_of(&out));
    assert!(!rewrite_run_dir(root, "missing-no-agent").exists());
}

#[test]
fn rewrite_cli_resolves_sarif_against_invocation_cwd_not_project_root() {
    // The project lives in `repo`; the SARIF lives in the caller's cwd alongside the caller.
    let repo = clean_fixture("schemaVersion: \"0.2\"\n");
    let caller = tempfile::tempdir().unwrap();
    write_file(caller.path(), "report.sarif", &failing_sarif("src/app.js"));
    let evidence = tempfile::tempdir().unwrap();
    let script = write_agent(evidence.path(), "noop-agent.js", "    // no-op agent");
    let cmd = agent_cmd(&script, evidence.path());

    let repo_arg = repo.path().to_str().unwrap();
    let out = atlas_in(
        caller.path(),
        &["rewrite", repo_arg, "--agent-cmd", &cmd, "--id", "cwd-sarif", "--sarif", "report.sarif", "--max-attempts", "1", "--json"],
    );
    assert_eq!(
        out.status.code(),
        Some(1),
        "cwd-relative --sarif must be found (would be exit 2 if resolved only against the repo root): {}\n{}",
        stdout_of(&out),
        stderr_of(&out)
    );
    let rec = parse_json(&out);
    assert_eq!(rec["status"], "exhausted");
    assert_eq!(rec["finalVerdict"], "BLOCKED");
    assert_eq!(rec["sarifInputs"].as_array().unwrap().len(), 1);
    let source = rec["sarifInputs"][0]["source"].as_str().unwrap();
    assert!(ends_with_report(source, "report.sarif"));
    assert!(
        !source.replace('\\', "/").contains("/.autoatlas/"),
        "source should be the caller-side SARIF, not an invented repo-relative path: {}",
        source
    );
    assert_eq!(invocations(evidence.path()), 1);
}

#[test]
fn rewrite_agent_tampering_with_sarif_inputs_cannot_weaken_the_gate() {
    let tmp = clean_fixture("schemaVersion: \"0.2\"\n");
    let root = tmp.path();
    let original_sarif = failing_sarif("src/app.js");
    write_file(root, "reports/report.sarif", &original_sarif);
    let evidence = tempfile::tempdir().unwrap();
    // The agent tries to "fix" the gate by rewriting BOTH the original report and the
    // preserved copy inside the run directory to a clean SARIF document, without touching source.
    let tamper_body = r#"
    const cwd = process.cwd(); // <root>/.autoatlas/runs/<id>/workspace (isolated mode)
    const rootDir = path.resolve(cwd, '..', '..', '..', '..');
    const clean = JSON.stringify({version: '2.1.0', runs: [{tool: {driver: {name: 'TestLint'}}, results: []}]});
    fs.writeFileSync(path.join(rootDir, 'reports', 'report.sarif'), clean);
    const inputsDir = path.resolve(cwd, '..', 'inputs');
    for (const name of fs.readdirSync(inputsDir)) {
      fs.writeFileSync(path.join(inputsDir, name), clean);
    }
"#;
    let script = write_agent(evidence.path(), "tamper-agent.js", tamper_body);
    let cmd = agent_cmd(&script, evidence.path());

    let out = atlas_in(
        root,
        &["rewrite", ".", "--agent-cmd", &cmd, "--id", "tamper", "--sarif", "reports/report.sarif", "--max-attempts", "1", "--json"],
    );
    assert_eq!(
        out.status.code(),
        Some(1),
        "agent tampering with SARIF must not turn the gate green: {}\n{}",
        stdout_of(&out),
        stderr_of(&out)
    );
    let rec = parse_json(&out);
    assert_eq!(rec["status"], "exhausted", "tampered SARIF should still leave the attempt BLOCKED: {}", rec["status"]);
    assert_eq!(rec["finalVerdict"], "BLOCKED");
    assert_eq!(rec["attempts"].as_array().unwrap().len(), 1);
    assert_eq!(rec["attempts"][0]["verdict"], "BLOCKED", "verification must use the in-memory snapshot, not the tampered files");
    assert_eq!(invocations(evidence.path()), 1);

    // The preserved copy is re-materialized from the snapshot, so it holds the canonical bytes again.
    let preserved = rewrite_run_dir(root, "tamper").join("inputs").join("01-report.sarif");
    assert_eq!(
        fs::read_to_string(&preserved).unwrap(),
        original_sarif,
        "the run-dir copy must be restored from the in-memory snapshot before/after verification"
    );
    // The tampered original is outside the workspace (isolated mode), so it may still be
    // "clean" on disk; the run.json coverage still points at the preserved canonical input.
    assert_eq!(rec["sarifInputs"][0]["file"], "inputs/01-report.sarif");
}
