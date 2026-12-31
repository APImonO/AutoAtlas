//! R4c: raw-stdio tests for the extended AutoAtlas MCP server.
//!
//! Every request goes through a real `atlas mcp --root <temp>` child process: nothing calls
//! `handle_tool` directly. This covers initialize, tools/list schema, the four new tools
//! (compile structure / get policy / list plans / list rewrite runs) and the legacy six.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{json, Value};

const NEW_TOOLS: [&str; 4] = [
    "atlas_compile_structure",
    "atlas_get_structure_policy",
    "atlas_list_plans",
    "atlas_list_rewrite_runs",
];
const LEGACY_TOOLS: [&str; 6] = [
    "atlas_get_project_map",
    "atlas_get_dependency_graph",
    "atlas_get_quality_passport",
    "atlas_run_gate",
    "atlas_generate_task_prompt",
    "atlas_generate_fix_prompt",
];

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
    copy_dir(&fixture_root(), tmp.path());
    tmp
}

fn write_file(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(&path, content).unwrap_or_else(|e| panic!("write {}: {}", path.display(), e));
}

fn initialize(id: u64) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "initialize",
        "params": {
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": {"name": "autoatlas-r4c-test", "version": "1"}
        }
    })
}

fn initialized_notification() -> Value {
    json!({"jsonrpc": "2.0", "method": "notifications/initialized"})
}

fn list_tools(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "tools/list"})
}

fn call_tool(id: u64, name: &str, arguments: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "tools/call",
        "params": {"name": name, "arguments": arguments}
    })
}

/// Spawn `atlas mcp --root <root>` from an unrelated cwd, write all requests as newline-delimited
/// JSON-RPC, close stdin and parse every stdout line (no filtering, so junk output fails loudly).
fn mcp_run(root: &Path, requests: &[Value]) -> Vec<Value> {
    let exe = env!("CARGO_BIN_EXE_atlas");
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
        for req in requests {
            writeln!(stdin, "{}", serde_json::to_string(req).unwrap()).unwrap();
        }
    }
    drop(child.stdin.take());
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "atlas mcp must exit 0 after stdin EOF; stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    let mut responses = Vec::new();
    for line in stdout.lines().filter(|l| !l.trim().is_empty()) {
        let value: Value = serde_json::from_str(line)
            .unwrap_or_else(|e| panic!("non-JSON stdout line from MCP server ({}): {}", e, preview(line)));
        responses.push(value);
    }
    responses
}

fn response<'a>(responses: &'a [Value], id: u64) -> &'a Value {
    responses
        .iter()
        .find(|r| r["id"] == id)
        .unwrap_or_else(|| panic!("missing JSON-RPC response id {}; got ids {:?}", id, responses.iter().map(|r| r["id"].clone()).collect::<Vec<_>>()))
}

fn preview(text: &str) -> String {
    text.chars().take(400).collect()
}

fn tool_text(resp: &Value) -> &str {
    assert_eq!(
        resp["result"]["isError"],
        json!(false),
        "expected a successful tool result, got: {}",
        preview(&resp.to_string())
    );
    resp["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_else(|| panic!("tool result has no content[0].text: {}", preview(&resp.to_string())))
}

fn tool_json(resp: &Value) -> Value {
    let text = tool_text(resp);
    serde_json::from_str(text).unwrap_or_else(|e| panic!("tool text is not valid JSON ({}): {}", e, preview(text)))
}

fn assert_tool_error(resp: &Value, needle: &str) {
    assert_eq!(
        resp["result"]["isError"],
        json!(true),
        "expected a tool error containing {:?}, got: {}",
        needle,
        preview(&resp.to_string())
    );
    let text = resp["result"]["content"][0]["text"].as_str().unwrap_or("");
    assert!(text.starts_with("Error:"), "tool errors should start with 'Error:': {}", preview(text));
    assert!(
        text.contains(needle),
        "tool error should mention {:?}, got: {}",
        needle,
        preview(text)
    );
}

// ---------------------------------------------------------------------------
// 1. tools/list schema + empty-repo read tools
// ---------------------------------------------------------------------------

#[test]
fn tools_list_exposes_new_tools_and_empty_repo_read_tools_are_safe() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();

    let responses = mcp_run(
        root,
        &[
            initialize(1),
            initialized_notification(),
            list_tools(2),
            call_tool(3, "atlas_get_structure_policy", json!({})),
            call_tool(4, "atlas_list_plans", json!({})),
            call_tool(5, "atlas_list_rewrite_runs", json!({})),
        ],
    );
    assert_eq!(responses.len(), 5, "notification must not get a response: {:?}", responses);

    // ---- initialize ----
    let init = response(&responses, 1);
    assert_eq!(init["jsonrpc"], "2.0");
    assert_eq!(init["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(init["result"]["serverInfo"]["name"], "autoatlas");
    assert!(init["result"]["capabilities"]["tools"].is_object(), "tools capability missing: {}", init);
    let instructions = init["result"]["instructions"].as_str().unwrap();
    for name in NEW_TOOLS {
        assert!(instructions.contains(name), "initialize.instructions should mention {}: {}", name, instructions);
    }
    assert!(
        instructions.to_ascii_lowercase().contains("side effect") && instructions.contains(".autoatlas"),
        "initialize.instructions should state the compile side-effect scope: {}",
        instructions
    );

    // ---- tools/list: 6 legacy + 4 new = 10, each exactly once ----
    let listed = response(&responses, 2);
    let tools = listed["result"]["tools"]
        .as_array()
        .unwrap_or_else(|| panic!("tools/list returned no tools array: {}", listed));
    assert_eq!(
        tools.len(),
        10,
        "expected 10 tools (6 legacy + 4 new), got {:?}",
        tools.iter().filter_map(|t| t["name"].as_str()).collect::<Vec<_>>()
    );
    let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    for name in LEGACY_TOOLS.iter().chain(NEW_TOOLS.iter()) {
        assert_eq!(names.iter().filter(|n| **n == *name).count(), 1, "tool {} should appear exactly once", name);
    }
    for tool in tools {
        assert!(
            tool["description"].as_str().map(|d| !d.trim().is_empty()).unwrap_or(false),
            "tool {:?} has an empty description",
            tool["name"]
        );
        assert_eq!(tool["inputSchema"]["type"], "object", "schema root for {:?}", tool["name"]);
    }
    let by_name = |name: &str| -> &Value {
        tools
            .iter()
            .find(|t| t["name"] == name)
            .unwrap_or_else(|| panic!("missing tool {}", name))
    };

    // ---- atlas_compile_structure schema + explicit side-effect description ----
    let compile = by_name("atlas_compile_structure");
    let compile_desc = compile["description"].as_str().unwrap().to_ascii_lowercase();
    assert!(compile_desc.contains("side effect"), "compile description must mark the side effect: {}", compile_desc);
    assert!(compile_desc.contains(".autoatlas"), "compile description must name the write scope: {}", compile_desc);
    assert!(
        compile_desc.contains("does not modify source files"),
        "compile description must state source files are not modified: {}",
        compile_desc
    );
    let schema = &compile["inputSchema"];
    assert_eq!(schema["additionalProperties"], false);
    assert_eq!(schema["required"], json!(["ops"]));
    assert_eq!(schema["properties"]["ops"]["type"], "array");
    let item = &schema["properties"]["ops"]["items"];
    assert_eq!(item["type"], "object");
    assert_eq!(item["required"], json!(["type"]));
    assert_eq!(item["additionalProperties"], false);
    let op_types: Vec<&str> = item["properties"]["type"]["enum"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|v| v.as_str())
        .collect();
    assert_eq!(
        op_types,
        vec!["forbidEdge", "allowEdge", "renameModule", "lockContract", "extractModule", "moveFile"]
    );
    for field in ["from", "to", "note", "module", "files", "file", "toModule"] {
        assert!(item["properties"].get(field).is_some(), "StudioOp schema is missing `{}`", field);
    }

    // ---- read-only new tools: closed empty schemas ----
    for name in ["atlas_get_structure_policy", "atlas_list_plans"] {
        let schema = &by_name(name)["inputSchema"];
        assert_eq!(schema["additionalProperties"], false, "{} must use a strict schema", name);
        assert!(schema["properties"].as_object().unwrap().is_empty(), "{} takes no arguments", name);
    }

    // ---- atlas_list_rewrite_runs: integer limit 1..50 default 10 ----
    let runs_tool = by_name("atlas_list_rewrite_runs");
    let runs_schema = &runs_tool["inputSchema"];
    assert_eq!(runs_schema["additionalProperties"], false);
    let limit = &runs_schema["properties"]["limit"];
    assert_eq!(limit["type"], "integer");
    assert_eq!(limit["minimum"], 1);
    assert_eq!(limit["maximum"], 50);
    assert_eq!(limit["default"], 10);
    assert!(
        runs_tool["description"].as_str().unwrap().to_ascii_lowercase().contains("read-only"),
        "list_rewrite_runs description must state it is read-only"
    );

    // ---- legacy quality tools keep R3b's runCommands / sarifFiles and strict schemas ----
    for name in ["atlas_get_quality_passport", "atlas_run_gate", "atlas_generate_fix_prompt"] {
        let tool = by_name(name);
        let props = &tool["inputSchema"]["properties"];
        assert_eq!(props["runCommands"]["type"], "boolean", "{} runCommands schema", name);
        assert_eq!(props["sarifFiles"]["type"], "array", "{} sarifFiles schema", name);
        assert_eq!(props["sarifFiles"]["items"]["type"], "string", "{} sarifFiles items", name);
        assert_eq!(tool["inputSchema"]["additionalProperties"], false, "{} strict schema", name);
    }
    let task_prompt = by_name("atlas_generate_task_prompt");
    assert_eq!(task_prompt["inputSchema"]["required"], json!(["goal"]));
    assert_eq!(task_prompt["inputSchema"]["properties"]["goal"]["type"], "string");
    for name in ["atlas_get_project_map", "atlas_get_dependency_graph"] {
        assert!(
            by_name(name)["inputSchema"]["properties"].as_object().unwrap().is_empty(),
            "{} keeps its empty legacy schema",
            name
        );
    }

    // ---- read tools on an empty root: default policy, no plans, no runs, and no files written ----
    let policy = tool_json(response(&responses, 3));
    assert_eq!(policy["schemaVersion"], "0.2");
    assert_eq!(policy["forbidEdges"], json!([]));
    assert_eq!(policy["allowEdges"], json!([]));
    assert_eq!(policy["lockedContracts"], json!([]));
    assert_eq!(tool_json(response(&responses, 4)), json!([]), "missing plan index must be []");
    assert_eq!(tool_json(response(&responses, 5)), json!([]), "missing runs dir must be []");
    assert!(
        !root.join(".autoatlas").exists(),
        "get_structure_policy / list_plans / list_rewrite_runs must be read-only on an empty root"
    );
}

// ---------------------------------------------------------------------------
// 2. compile_structure -> planHash / policy / prompts / archives -> read tools
// ---------------------------------------------------------------------------

#[test]
fn compile_structure_writes_policy_prompts_and_archive_then_read_tools_reflect_them() {
    let tmp = temp_fixture();
    let root = tmp.path();

    let source_files = [
        "ts/billing/invoice.ts",
        "ts/auth/session.ts",
        "ts/orders/order.ts",
        ".autoatlas/quality.yaml",
    ];
    let before: Vec<Vec<u8>> = source_files.iter().map(|rel| fs::read(root.join(rel)).unwrap()).collect();

    let ok_ops = json!({"ops": [{"type": "forbidEdge", "from": "ts/billing", "to": "ts/auth"}]});
    let responses = mcp_run(
        root,
        &[
            initialize(1),
            initialized_notification(),
            call_tool(2, "atlas_get_structure_policy", json!({})),
            call_tool(3, "atlas_list_plans", json!({})),
            call_tool(4, "atlas_list_rewrite_runs", json!({})),
            call_tool(5, "atlas_compile_structure", ok_ops),
            call_tool(6, "atlas_get_structure_policy", json!({})),
            call_tool(7, "atlas_list_plans", json!({})),
            call_tool(8, "atlas_list_rewrite_runs", json!({})),
            call_tool(9, "atlas_compile_structure", json!({"ops": [{"type": "notARealOp"}]})),
            call_tool(10, "atlas_compile_structure", json!({})),
        ],
    );
    assert_eq!(responses.len(), 10, "only the notification is unanswered: {:?}", responses);

    // before compile: default policy, no plans, no runs
    assert_eq!(tool_json(response(&responses, 2))["forbidEdges"], json!([]));
    assert_eq!(tool_json(response(&responses, 3)), json!([]));
    assert_eq!(tool_json(response(&responses, 4)), json!([]));

    // ---- compile_structure result ----
    let compiled = tool_json(response(&responses, 5));
    let plan = &compiled["plan"];
    let hash = plan["planHash"]
        .as_str()
        .unwrap_or_else(|| panic!("plan.planHash missing: {}", compiled));
    assert_eq!(hash.len(), 64, "planHash must be a SHA-256 hex digest: {}", hash);
    assert!(
        hash.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()),
        "planHash must be 64 lower-case hex characters: {}",
        hash
    );
    let tasks = plan["tasks"].as_array().unwrap_or_else(|| panic!("plan.tasks missing: {}", plan));
    assert!(!tasks.is_empty(), "forbidEdge ts/billing -> ts/auth must compile at least one task: {}", plan);
    assert_eq!(tasks[0]["id"], "T01");
    assert!(
        tasks[0]["scope"].as_array().unwrap().iter().any(|s| s == "ts/billing/invoice.ts"),
        "T01 scope should contain the violating file: {}",
        tasks[0]
    );
    let prompts = compiled["prompts"].as_array().unwrap_or_else(|| panic!("prompts missing: {}", compiled));
    assert_eq!(prompts.len(), tasks.len(), "one prompt per task");
    assert_eq!(prompts[0]["id"], "T01");
    let prompt_text = prompts[0]["prompt"].as_str().unwrap();
    assert!(prompt_text.contains("## SCOPE"), "compiled prompt should be a full constrained prompt");
    assert!(
        prompt_text.contains("ts/billing/invoice.ts"),
        "compiled prompt should carry the task scope file"
    );

    let policy_report = &compiled["policy"];
    assert_eq!(policy_report["changed"], true, "persisting a new forbid rule should report changed=true");
    assert_eq!(policy_report["policyFile"], ".autoatlas/structure-policy.yaml");
    let report_edges = policy_report["forbidEdges"].as_array().unwrap();
    assert!(
        report_edges
            .iter()
            .any(|r| r["from"] == "ts/billing" && r["to"] == "ts/auth" && r["id"] == "forbid:ts/billing->ts/auth"),
        "policy report should include the forbid rule: {}",
        policy_report
    );

    // ---- files on disk ----
    let policy_path = root.join(".autoatlas/structure-policy.yaml");
    assert!(policy_path.is_file(), "policy file missing: {}", policy_path.display());
    let policy_yaml = fs::read_to_string(&policy_path).unwrap();
    assert!(policy_yaml.contains("forbidEdges"), "policy YAML: {}", policy_yaml);
    assert!(policy_yaml.contains("ts/billing") && policy_yaml.contains("ts/auth"), "policy YAML: {}", policy_yaml);
    let parsed_policy = autoatlas::policy::load_policy(root).unwrap();
    assert!(
        parsed_policy
            .forbid_edges
            .iter()
            .any(|r| r.from == "ts/billing" && r.to == "ts/auth"),
        "load_policy should read back the persisted rule: {:?}",
        parsed_policy
    );

    let prompt_path = root.join(".autoatlas/prompts/T01.md");
    assert!(prompt_path.is_file(), "latest prompt missing: {}", prompt_path.display());
    assert_eq!(fs::read_to_string(&prompt_path).unwrap(), prompt_text, "prompt file must equal prompts[0].prompt");
    assert!(root.join(".autoatlas/tasks/T01.yaml").is_file(), "latest task card missing");
    assert!(root.join(".autoatlas/structure-plan.json").is_file(), "latest plan pointer missing");

    let archive_plan = root.join(format!(".autoatlas/structure-plans/{}.json", hash));
    assert!(archive_plan.is_file(), "immutable plan archive missing: {}", archive_plan.display());
    let archived: Value = serde_json::from_str(&fs::read_to_string(&archive_plan).unwrap()).unwrap();
    assert_eq!(archived["planHash"], json!(hash));
    let archive_prompt = root.join(format!(".autoatlas/structure-plans/{}/prompts/T01.md", hash));
    assert!(archive_prompt.is_file(), "archived prompt missing: {}", archive_prompt.display());
    assert_eq!(fs::read_to_string(&archive_prompt).unwrap(), prompt_text);
    assert!(
        root.join(format!(".autoatlas/structure-plans/{}/tasks/T01.yaml", hash)).is_file(),
        "archived task card missing"
    );

    let index_path = root.join(".autoatlas/structure-plans/index.json");
    assert!(index_path.is_file(), "plan index missing: {}", index_path.display());
    let index: Vec<Value> = serde_json::from_str(&fs::read_to_string(&index_path).unwrap()).unwrap();
    assert_eq!(index.len(), 1, "index should list the single compiled hash once: {:?}", index);
    assert_eq!(index[0]["planHash"], json!(hash));
    assert_eq!(index[0]["taskCount"], json!(tasks.len()));
    assert!(index[0]["compiledAt"].as_str().map(|s| !s.is_empty()).unwrap_or(false), "index entry: {}", index[0]);
    assert!(index[0]["summary"].is_string());

    // compile must not touch source files / quality.yaml
    let after: Vec<Vec<u8>> = source_files.iter().map(|rel| fs::read(root.join(rel)).unwrap()).collect();
    assert_eq!(before, after, "atlas_compile_structure must not modify source files or quality.yaml");

    // ---- get_structure_policy reflects the persisted rule ----
    let policy = tool_json(response(&responses, 6));
    assert_eq!(policy["schemaVersion"], "0.2");
    let edges = policy["forbidEdges"].as_array().unwrap();
    assert_eq!(edges.len(), 1, "policy JSON: {}", policy);
    assert_eq!(edges[0]["from"], "ts/billing");
    assert_eq!(edges[0]["to"], "ts/auth");
    assert_eq!(edges[0]["id"], "forbid:ts/billing->ts/auth");
    assert_eq!(policy["allowEdges"], json!([]));
    assert_eq!(policy["lockedContracts"], json!([]));

    // ---- list_plans returns the same index entry ----
    let plans = tool_json(response(&responses, 7));
    let plan_rows = plans.as_array().unwrap_or_else(|| panic!("list_plans should return an array: {}", plans));
    assert_eq!(plan_rows.len(), 1);
    assert_eq!(plan_rows[0]["planHash"], json!(hash));
    assert_eq!(plan_rows[0]["taskCount"], json!(tasks.len()));
    assert_eq!(plan_rows[0], index[0], "list_plans should return the index entry verbatim");

    // ---- compile does not create rewrite runs ----
    assert_eq!(tool_json(response(&responses, 8)), json!([]));

    // ---- bad ops are tool errors, not panics or partial writes ----
    let bad_op = response(&responses, 9);
    assert_tool_error(bad_op, "ops");
    let bad_text = bad_op["result"]["content"][0]["text"].as_str().unwrap().to_ascii_lowercase();
    assert!(bad_text.contains("notarealop"), "unknown op should be named in the error: {}", bad_text);
    assert_tool_error(response(&responses, 10), "ops");
}

// ---------------------------------------------------------------------------
// 3. list_rewrite_runs: sorting, limit, fallbacks, invalid limits
// ---------------------------------------------------------------------------

fn write_run(root: &Path, dir_name: &str, record: Value) {
    write_file(
        root,
        &format!(".autoatlas/runs/{}/run.json", dir_name),
        &serde_json::to_string_pretty(&record).unwrap(),
    );
}

#[test]
fn list_rewrite_runs_sorts_summarizes_and_enforces_limit() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();

    // latest, tie on startedAt: run-a must come before run-b (runId ascending)
    write_run(
        root,
        "late-a",
        json!({
            "runId": "run-a", "runDir": ".autoatlas/runs/late-a", "status": "passed", "exitCode": 0,
            "mode": "isolated", "task": "T01", "stopReason": "passed", "finalVerdict": "PASS", "finalBlocking": 0,
            "changedFiles": ["a.ts", "b.ts"], "outOfScopeFiles": [], "policyViolations": [], "restored": false,
            "startedAt": "2026-01-03T00:00:00Z", "finishedAt": "2026-01-03T00:01:00Z",
            "attempts": [{"agent": "must not be returned in full"}], "agentCmd": "must not be returned"
        }),
    );
    write_run(
        root,
        "late-b",
        json!({
            "runId": "run-b", "runDir": ".autoatlas/runs/late-b", "status": "violation", "exitCode": 1,
            "mode": "in-place", "stopReason": "policy_tamper", "finalVerdict": "BLOCKED", "finalBlocking": 2,
            "changedFiles": [], "outOfScopeFiles": ["x.ts", "y.ts", "z.ts"],
            "policyViolations": [".autoatlas/quality.yaml"], "restored": true,
            "startedAt": "2026-01-03T00:00:00Z", "finishedAt": "2026-01-03T00:05:00Z"
        }),
    );
    // no runId / runDir in the record: both fall back to the directory name
    write_run(
        root,
        "m-mid",
        json!({
            "status": "exhausted", "exitCode": 1, "mode": "isolated", "task": "T02",
            "changedFiles": ["x.ts"], "restored": false,
            "startedAt": "2026-01-02T00:00:00Z", "finishedAt": "2026-01-02T00:02:00Z"
        }),
    );
    write_run(
        root,
        "z-early",
        json!({
            "runId": "run-z", "status": "error", "exitCode": 2, "mode": "isolated",
            "changedFiles": [], "restored": false,
            "startedAt": "2026-01-01T00:00:00Z", "finishedAt": "2026-01-01T00:00:30Z"
        }),
    );
    // no startedAt: ordering falls back to finishedAt (newest of all)
    write_run(
        root,
        "w-fallback",
        json!({
            "runId": "run-w", "status": "already_green", "exitCode": 0, "mode": "isolated",
            "finalVerdict": "PASS", "finalBlocking": 0, "changedFiles": [], "restored": false,
            "finishedAt": "2026-01-04T00:00:00Z"
        }),
    );
    // skipped: no run.json (in progress) / a stray non-directory file
    write_file(root, ".autoatlas/runs/in-progress/notes.txt", "still running");
    write_file(root, ".autoatlas/runs/stray.txt", "not a run directory");

    let responses = mcp_run(
        root,
        &[
            initialize(1),
            initialized_notification(),
            call_tool(2, "atlas_list_rewrite_runs", json!({})),
            call_tool(3, "atlas_list_rewrite_runs", json!({"limit": 2})),
            call_tool(4, "atlas_list_rewrite_runs", json!({"limit": 1})),
            call_tool(5, "atlas_list_rewrite_runs", json!({"limit": 50})),
            call_tool(6, "atlas_list_rewrite_runs", json!({"limit": 3})),
            call_tool(7, "atlas_list_rewrite_runs", json!({"limit": 0})),
            call_tool(8, "atlas_list_rewrite_runs", json!({"limit": 51})),
            call_tool(9, "atlas_list_rewrite_runs", json!({"limit": "2"})),
            call_tool(10, "atlas_list_rewrite_runs", json!({"limit": 1.5})),
            call_tool(11, "atlas_list_rewrite_runs", json!({"limit": null})),
            call_tool(12, "atlas_list_rewrite_runs", json!({"limit": -1})),
            call_tool(13, "atlas_list_rewrite_runs", json!({})),
        ],
    );
    assert_eq!(responses.len(), 13, "only the notification is unanswered: {:?}", responses);

    let ids = |value: &Value| -> Vec<String> {
        value
            .as_array()
            .unwrap_or_else(|| panic!("expected array of run summaries: {}", value))
            .iter()
            .map(|r| r["runId"].as_str().unwrap_or("").to_string())
            .collect()
    };

    // ---- default (limit 10): newest first, tie broken by runId, fallbacks applied ----
    let rows = tool_json(response(&responses, 2));
    let arr = rows.as_array().unwrap();
    assert_eq!(
        ids(&rows),
        vec!["run-w", "run-a", "run-b", "m-mid", "run-z"],
        "expected startedAt desc (missing startedAt -> finishedAt) then runId asc: {}",
        rows
    );
    assert_eq!(arr.len(), 5, "in-progress dirs and stray files must be skipped: {}", rows);

    // summary fields: exact set (no attempts/agentCmd/full logs leak into the summary)
    let mut keys: Vec<&str> = arr[0].as_object().unwrap().keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        vec![
            "changedFileCount", "changedFiles", "exitCode", "finalBlocking", "finalVerdict", "finishedAt",
            "mode", "outOfScopeCount", "policyViolationCount", "restored", "runDir", "runId", "startedAt",
            "status", "stopReason", "task"
        ],
        "unexpected summary field set: {}",
        arr[0]
    );
    assert!(!rows.to_string().contains("must not be returned"), "full attempts/agentCmd must not leak: {}", rows);

    // run-a: passed run, array copied + counted
    let a = &arr[1];
    assert_eq!(a["runDir"], ".autoatlas/runs/late-a");
    assert_eq!(a["status"], "passed");
    assert_eq!(a["exitCode"], 0);
    assert_eq!(a["mode"], "isolated");
    assert_eq!(a["task"], "T01");
    assert_eq!(a["stopReason"], "passed");
    assert_eq!(a["finalVerdict"], "PASS");
    assert_eq!(a["finalBlocking"], 0);
    assert_eq!(a["changedFiles"], json!(["a.ts", "b.ts"]));
    assert_eq!(a["changedFileCount"], 2);
    assert_eq!(a["outOfScopeCount"], 0);
    assert_eq!(a["policyViolationCount"], 0);
    assert_eq!(a["restored"], false);
    assert_eq!(a["startedAt"], "2026-01-03T00:00:00Z");
    assert_eq!(a["finishedAt"], "2026-01-03T00:01:00Z");

    // run-b: violation run, restored, counts for out-of-scope and policy violations, absent task -> null
    let b = &arr[2];
    assert_eq!(b["runDir"], ".autoatlas/runs/late-b");
    assert_eq!(b["status"], "violation");
    assert_eq!(b["exitCode"], 1);
    assert_eq!(b["mode"], "in-place");
    assert_eq!(b["task"], Value::Null);
    assert_eq!(b["stopReason"], "policy_tamper");
    assert_eq!(b["finalVerdict"], "BLOCKED");
    assert_eq!(b["finalBlocking"], 2);
    assert_eq!(b["changedFiles"], json!([]));
    assert_eq!(b["changedFileCount"], 0);
    assert_eq!(b["outOfScopeCount"], 3);
    assert_eq!(b["policyViolationCount"], 1);
    assert_eq!(b["restored"], true);

    // m-mid: runId/runDir fall back to the directory name; missing optional fields become null
    let mid = &arr[3];
    assert_eq!(mid["runId"], "m-mid");
    assert_eq!(mid["runDir"], ".autoatlas/runs/m-mid");
    assert_eq!(mid["status"], "exhausted");
    assert_eq!(mid["task"], "T02");
    assert_eq!(mid["stopReason"], Value::Null);
    assert_eq!(mid["finalVerdict"], Value::Null);
    assert_eq!(mid["finalBlocking"], Value::Null);
    assert_eq!(mid["changedFiles"], json!(["x.ts"]));
    assert_eq!(mid["changedFileCount"], 1);

    // run-w: missing startedAt -> "" and ordering fell back to finishedAt
    let w = &arr[0];
    assert_eq!(w["startedAt"], "");
    assert_eq!(w["finishedAt"], "2026-01-04T00:00:00Z");
    assert_eq!(w["status"], "already_green");
    assert_eq!(w["finalVerdict"], "PASS");

    // ---- limit is applied after sorting ----
    assert_eq!(ids(&tool_json(response(&responses, 3))), vec!["run-w", "run-a"]);
    assert_eq!(ids(&tool_json(response(&responses, 4))), vec!["run-w"]);
    assert_eq!(tool_json(response(&responses, 5)).as_array().unwrap().len(), 5, "limit 50 covers all 5 rows");
    assert_eq!(ids(&tool_json(response(&responses, 6))), vec!["run-w", "run-a", "run-b"]);

    // ---- invalid limits are explicit tool errors (never clamped), server stays alive ----
    for id in 7..=12u64 {
        let resp = response(&responses, id);
        assert_tool_error(resp, "\"limit\"");
        let text = resp["result"]["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("1 and 50"), "invalid limit error should state the range (request {}): {}", id, text);
    }
    assert_eq!(
        ids(&tool_json(response(&responses, 13))),
        vec!["run-w", "run-a", "run-b", "m-mid", "run-z"],
        "server must keep serving valid requests after limit errors"
    );
}

// ---------------------------------------------------------------------------
// 4. corrupt index / run record / policy -> tool errors (never silent empty)
// ---------------------------------------------------------------------------

#[test]
fn malformed_plan_index_run_record_and_policy_are_tool_errors() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write_file(root, ".autoatlas/structure-plans/index.json", "{ this is not json");
    write_file(root, ".autoatlas/runs/broken/run.json", "{\"runId\": ");

    let responses = mcp_run(
        root,
        &[
            initialize(1),
            initialized_notification(),
            call_tool(2, "atlas_list_plans", json!({})),
            call_tool(3, "atlas_list_rewrite_runs", json!({})),
            call_tool(4, "atlas_get_structure_policy", json!({})),
        ],
    );
    assert_eq!(responses.len(), 4);
    assert_tool_error(response(&responses, 2), "index.json");
    assert_tool_error(response(&responses, 3), "run.json");
    // policy file is still absent here: missing policy keeps returning the default empty policy
    assert_eq!(tool_json(response(&responses, 4))["forbidEdges"], json!([]));

    // Wrong top-level JSON shapes and malformed policy YAML are errors too.
    write_file(root, ".autoatlas/structure-plans/index.json", "{\"plans\": []}");
    write_file(root, ".autoatlas/runs/broken/run.json", "[]");
    write_file(root, ".autoatlas/structure-policy.yaml", "forbidEdges: [unclosed\n");
    let responses = mcp_run(
        root,
        &[
            initialize(1),
            initialized_notification(),
            call_tool(2, "atlas_list_plans", json!({})),
            call_tool(3, "atlas_list_rewrite_runs", json!({})),
            call_tool(4, "atlas_get_structure_policy", json!({})),
        ],
    );
    assert_eq!(responses.len(), 4);
    assert_tool_error(response(&responses, 2), "JSON array");
    assert_tool_error(response(&responses, 3), "JSON object");
    assert_tool_error(response(&responses, 4), "structure-policy.yaml");
}

// ---------------------------------------------------------------------------
// 5. legacy six tools still answer over raw stdio
// ---------------------------------------------------------------------------

#[test]
fn legacy_six_tools_still_work_over_raw_stdio() {
    let tmp = temp_fixture();
    let root = tmp.path();

    let responses = mcp_run(
        root,
        &[
            initialize(1),
            initialized_notification(),
            list_tools(2),
            call_tool(3, "atlas_get_project_map", json!({})),
            call_tool(4, "atlas_get_dependency_graph", json!({})),
            call_tool(5, "atlas_run_gate", json!({})),
            call_tool(6, "atlas_get_quality_passport", json!({})),
            call_tool(
                7,
                "atlas_generate_task_prompt",
                json!({"goal": "Fix the billing boundary", "modules": ["python/app/billing"], "id": "T-r4c"}),
            ),
            call_tool(8, "atlas_generate_fix_prompt", json!({"id": "T-r4c-fix"})),
        ],
    );
    assert_eq!(responses.len(), 8, "only the notification is unanswered: {:?}", responses);

    // tools/list still has all six legacy names (plus the four new ones)
    let tools = response(&responses, 2)["result"]["tools"].as_array().unwrap();
    let names: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();
    for name in LEGACY_TOOLS {
        assert!(names.contains(&name), "legacy tool {} disappeared: {:?}", name, names);
    }

    // atlas_get_project_map
    let project_map = tool_json(response(&responses, 3));
    assert_eq!(project_map["languages"].as_object().unwrap().len(), 4, "four language families expected");
    assert!(!project_map["files"].as_array().unwrap().is_empty());

    // atlas_get_dependency_graph
    let graph = tool_json(response(&responses, 4));
    assert!(
        graph["edges"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["from"] == "mod:ts/billing" && e["to"] == "mod:ts/auth"),
        "dependency graph should still contain the ts/billing -> ts/auth edge"
    );

    // atlas_run_gate: unchanged default (static, no baseline) result on the demo fixture
    let gate = tool_json(response(&responses, 5));
    assert_eq!(gate["verdict"], "BLOCKED");
    assert_eq!(gate["blockingCount"], 8);
    assert_eq!(gate["baselineUsed"], false);
    assert_eq!(gate["blocking"].as_array().unwrap().len(), 8);
    assert!(gate["unknowns"].is_array());
    assert!(gate["verification"].is_object());

    // atlas_get_quality_passport
    let passport = tool_json(response(&responses, 6));
    assert_eq!(passport["verdict"], "BLOCKED");
    assert_eq!(passport["blockingCount"], 8);
    assert!(passport["findings"].as_array().unwrap().len() >= 8);
    assert!(passport["dimensions"].is_array());

    // atlas_generate_task_prompt
    let task_text = tool_text(response(&responses, 7));
    assert!(task_text.contains("## ROLE") && task_text.contains("## SCOPE"), "task prompt: {}", preview(task_text));
    assert!(task_text.contains("ARTIFACTS:"));
    assert!(root.join(".autoatlas/prompts/T-r4c.md").is_file(), "task prompt artifact missing");
    assert!(root.join(".autoatlas/tasks/T-r4c.yaml").is_file(), "task YAML artifact missing");

    // atlas_generate_fix_prompt
    let fix_text = tool_text(response(&responses, 8));
    assert!(fix_text.contains("## SCOPE") && fix_text.contains("ARTIFACTS:"), "fix prompt: {}", preview(fix_text));
    assert!(root.join(".autoatlas/prompts/T-r4c-fix.md").is_file(), "fix prompt artifact missing");
}
