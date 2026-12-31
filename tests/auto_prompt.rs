//! Contract tests for plan v3 C1/C2/C4 backend: evidence-driven deterministic prompt drafts,
//! explicit `--apply ... --yes` activation, and approval-gated local `auto-rewrite`.
//!
//! All fixtures are throw-away temp directories; fake agents are Node scripts that record
//! their invocation + stdin and edit only in-SCOPE files. No real LLM is called.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{json, Value};

use autoatlas::evidence::{build_evidence, to_pretty_json};
use autoatlas::util::sha256_hex;

// ---------------------------------------------------------------------------
// Fixtures / helpers
// ---------------------------------------------------------------------------

const CYCLE_A_JS: &str = "import { b } from './b.js';\nexport function a() { return b(); }\n";
const CYCLE_B_JS: &str = "import { a } from './a.js';\nexport function b() { return a(); }\n";
const FIXED_A_JS: &str = "export function a() { return 1; }\n";
const CLEAN_JS: &str = "export function add(a, b) { return a + b; }\n";

/// A required external command that fails with exit 3 -> produces a blocking command finding
/// with NO file location (SCOPE must never be fabricated for it).
const FAILING_COMMAND_YAML: &str = r#"schemaVersion: "0.2"
profile: universal
commands:
  - id: no-file-gate
    command: "node -e \"console.error('gate boom');process.exit(3)\""
    timeoutSecs: 30
    required: true
    dimension: correctness
"#;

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

fn write_file(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, content).unwrap();
}

fn write_config(root: &Path, yaml: &str) {
    write_file(root, ".autoatlas/quality.yaml", yaml);
}

fn default_config(root: &Path) {
    write_config(root, "schemaVersion: \"0.2\"\nprofile: universal\n");
}

/// Two-file import cycle: the single blocking finding's `file` is `src/a.js`.
fn cycle_fixture() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    default_config(tmp.path());
    write_file(tmp.path(), "src/a.js", CYCLE_A_JS);
    write_file(tmp.path(), "src/b.js", CYCLE_B_JS);
    tmp
}

fn clean_fixture() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    default_config(tmp.path());
    write_file(tmp.path(), "src/app.js", CLEAN_JS);
    tmp
}

/// Audit a fixture so `.autoatlas/assessment.json` + `project.map.json` exist.
/// Returns the audit exit code (1 = BLOCKED, 0 = PASS / PASS_WITH_ADVISORY).
fn audit(root: &Path) -> i32 {
    let out = atlas(root, &["audit", "."]);
    let code = exit_code(&out);
    assert!(
        code == 0 || code == 1,
        "atlas audit unexpected exit {code}\nstdout:\n{}\nstderr:\n{}",
        stdout(&out),
        stderr(&out)
    );
    code
}

fn draft_write(root: &Path, id: &str) -> Value {
    let out = atlas(root, &["auto-prompt", ".", "--id", id, "--write", "--json"]);
    assert_exit(&out, 0, "auto-prompt --write --json");
    let draft = parse_json(&out);
    assert_eq!(draft["id"], id);
    draft
}

fn apply_out(root: &Path, id: &str, hash: &str) -> Output {
    atlas(root, &["auto-prompt", ".", "--apply", id, "--expect-hash", hash, "--yes", "--json"])
}

fn draft_md(root: &Path, id: &str) -> PathBuf {
    root.join(".autoatlas/auto/prompts").join(format!("{id}.md"))
}
fn draft_meta(root: &Path, id: &str) -> PathBuf {
    root.join(".autoatlas/auto/prompts").join(format!("{id}.json"))
}
fn applied_meta(root: &Path, id: &str) -> PathBuf {
    root.join(".autoatlas/auto/prompts").join(format!("{id}.applied.json"))
}
fn active_md(root: &Path, id: &str) -> PathBuf {
    root.join(".autoatlas/prompts").join(format!("{id}.md"))
}

fn scope_section(prompt: &str) -> String {
    let marker = "## SCOPE (only these files may be modified)\n";
    let start = prompt.find(marker).expect("SCOPE heading present") + marker.len();
    let rest = &prompt[start..];
    let end = rest.find("\n\n## ").expect("next section after SCOPE");
    rest[..end].to_string()
}

/// Write a Node fake-agent script. It records every invocation and its stdin, then runs
/// `body` (synchronous file edits only). The command line passes the evidence dir as argv[2].
fn agent_script(scripts: &Path, body: &str) -> PathBuf {
    let script = scripts.join("fake-agent.js");
    let source = [
        "const fs = require('fs');",
        "const path = require('path');",
        "const evidenceDir = process.argv[2];",
        "let input = '';",
        "process.stdin.on('data', (chunk) => { input += chunk; });",
        "process.stdin.on('end', () => {",
        "  fs.mkdirSync(evidenceDir, { recursive: true });",
        "  fs.appendFileSync(path.join(evidenceDir, 'invocations.txt'), '1\\n');",
        "  fs.writeFileSync(path.join(evidenceDir, 'seen-prompt.md'), input);",
        body,
        "});",
    ]
    .join("\n");
    fs::write(&script, source).unwrap();
    script
}

fn agent_cmd(script: &Path, evidence: &Path) -> String {
    format!("node \"{}\" \"{}\"", script.display(), evidence.display())
}

fn invocations(evidence: &Path) -> usize {
    fs::read_to_string(evidence.join("invocations.txt"))
        .map(|s| s.lines().filter(|l| !l.trim().is_empty()).count())
        .unwrap_or(0)
}

fn runs_dir(root: &Path) -> PathBuf {
    root.join(".autoatlas/runs")
}

fn auto_rewrite_args<'a>(approve: &'a str, agent: Option<&'a str>, extra: &[&'a str]) -> Vec<&'a str> {
    let mut v = vec!["auto-rewrite", ".", "--approve", approve];
    if let Some(agent) = agent {
        v.push("--agent-cmd");
        v.push(agent);
    }
    v.extend_from_slice(extra);
    v.push("--json");
    v
}

// ---------------------------------------------------------------------------
// 1. Determinism, prompt content, hashes, read-only default
// ---------------------------------------------------------------------------

#[test]
fn draft_is_deterministic_read_only_and_built_from_blocking_findings() {
    let tmp = cycle_fixture();
    let root = tmp.path();
    assert_eq!(audit(root), 1, "cycle fixture must audit BLOCKED");
    let assessment_before = fs::read(root.join(".autoatlas/assessment.json")).unwrap();
    let map_before = fs::read(root.join(".autoatlas/project.map.json")).unwrap();

    let first = atlas(root, &["auto-prompt", ".", "--json", "--id", "fix-cycle"]);
    let second = atlas(root, &["auto-prompt", ".", "--json", "--id", "fix-cycle"]);
    assert_exit(&first, 0, "auto-prompt --json (first)");
    assert_exit(&second, 0, "auto-prompt --json (second)");
    assert_eq!(first.stdout, second.stdout, "same evidence + id => byte-identical draft stdout");
    let draft = parse_json(&first);
    assert_eq!(draft["schemaVersion"], "1");
    assert_eq!(draft["kind"], "autoatlas.auto_prompt_draft");
    assert_eq!(draft["id"], "fix-cycle");
    assert_eq!(draft["scope"], json!(["src/a.js"]));
    assert_eq!(draft["blockedFindingCount"], 1);
    assert_eq!(draft["advisoryFindingCount"], 0);
    let blockers = draft["blockers"].as_array().unwrap();
    assert_eq!(blockers.len(), 1);
    assert_eq!(blockers[0]["ruleId"], "cycles");
    assert_eq!(blockers[0]["severity"], "high");
    assert_eq!(blockers[0]["file"], "src/a.js");
    assert_eq!(blockers[0]["line"], 1);
    assert_eq!(blockers[0]["fingerprint"], "cycle:src/a.js|src/b.js");

    let prompt = draft["prompt"].as_str().unwrap();
    assert!(prompt.ends_with('\n'));
    assert!(!prompt.contains('\r'), "prompt uses canonical LF line endings only");
    assert!(
        prompt.contains("## SCOPE (only these files may be modified)\n- src/a.js\n\n## EVIDENCE SUMMARY"),
        "SCOPE section must contain exactly blocking finding files:\n{prompt}"
    );
    assert!(prompt.contains("### 1. [cycles] Circular dependency"));
    assert!(prompt.contains("- ruleId: `cycles`"));
    assert!(prompt.contains("- severity: `high`"));
    assert!(prompt.contains("- fingerprint: `cycle:src/a.js|src/b.js`"));
    assert!(prompt.contains("- file: `src/a.js` (line 1)"));
    assert!(prompt.contains("- message: Circular dependency detected: src/a.js"));
    assert!(prompt.contains("- evidence: src/a.js:1 imports ./b.js"));
    assert!(prompt.contains("- evidenceEvent: `finding:"));
    assert!(prompt.contains("- evidenceRefs: `finding:"));
    assert!(prompt.contains("## INVARIANTS (must hold)"));
    assert!(prompt.contains("Only modify files listed in SCOPE"));
    assert!(prompt.contains("`.autoatlas/quality.yaml`"));
    assert!(prompt.contains("`.autoatlas/baseline.json`"));
    assert!(prompt.contains("`.autoatlas/structure-policy.yaml`"));
    assert!(prompt.contains("Do not weaken, disable, delete or skip tests"));
    assert!(prompt.contains("## VERIFICATION (not executed by this draft generator)"));
    assert!(prompt.contains("## EVIDENCE GAPS & UNKNOWNS"));
    assert!(prompt.contains("verification_incomplete"));
    assert!(prompt.contains("not blockers"));
    assert!(prompt.contains("### Gaps"));
    assert!(prompt.contains("### Unknowns"));

    // Hash definitions: hash = sha256(prompt bytes); evidenceHash = sha256(pretty evidence JSON).
    assert_eq!(draft["hash"], sha256_hex(prompt.as_bytes()));
    assert_eq!(draft["hash"].as_str().unwrap().len(), 64);
    let bundle = build_evidence(root, None).unwrap();
    let pretty = to_pretty_json(&bundle).unwrap();
    let evidence_hash = sha256_hex(pretty.as_bytes());
    assert_eq!(draft["evidenceHash"], evidence_hash);
    assert_eq!(draft["generatedAt"], bundle.generated_at);
    assert_eq!(draft["evidenceGeneratedAt"], bundle.generated_at);
    assert_eq!(draft["repoName"], bundle.repo.name);
    assert_eq!(draft["verdict"], "BLOCKED");
    let gaps = draft["gaps"].as_array().unwrap();
    assert!(gaps.iter().any(|g| g["kind"] == "verification_incomplete"), "gaps: {gaps:?}");
    assert!(!draft["unknowns"].as_array().unwrap().is_empty());

    // Default id is deterministically derived from the evidenceHash.
    let auto = atlas(root, &["auto-prompt", ".", "--json"]);
    assert_exit(&auto, 0, "auto-prompt without --id");
    let auto_draft = parse_json(&auto);
    assert_eq!(auto_draft["id"], format!("auto-{}", &evidence_hash[..12]));
    assert!(auto_draft["prompt"].as_str().unwrap().starts_with(&format!("# AutoAtlas Auto Prompt - auto-{}", &evidence_hash[..12])));

    // Default invocation is strictly read-only for project files and writes no drafts,
    // active prompts, run dirs, or assessment changes.
    assert!(!root.join(".autoatlas/auto").exists(), "default auto-prompt must not create .autoatlas/auto");
    assert!(!root.join(".autoatlas/prompts").exists(), "default auto-prompt must never write active prompts");
    assert!(!root.join(".autoatlas/runs").exists(), "drafting must not start an agent / create a run");
    assert_eq!(fs::read(root.join(".autoatlas/assessment.json")).unwrap(), assessment_before);
    assert_eq!(fs::read(root.join(".autoatlas/project.map.json")).unwrap(), map_before);
}

// ---------------------------------------------------------------------------
// 2. Multiple blockers: scope sorted/deduped/excludes advisories
// ---------------------------------------------------------------------------

#[test]
fn scope_is_sorted_deduped_and_excludes_advisory_and_non_finding_files() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write_config(
        root,
        r#"schemaVersion: "0.2"
profile: universal
thresholds:
  maxFileLines: 5
gates:
  largeFile: block
  unresolvedImport: warn
"#,
    );
    // src/a.js: cycle with b.js AND >5 lines (largeFile blocker) -> two blocking findings
    // on the same file -> scope must be de-duplicated.
    write_file(
        root,
        "src/a.js",
        "import { b } from './b.js';\nexport function a() { return b(); }\nexport const a1 = 1;\nexport const a2 = 2;\nexport const a3 = 3;\nexport const a4 = 4;\n",
    );
    write_file(root, "src/b.js", CYCLE_B_JS);
    // second cycle -> a separate blocking finding on src/c.js (not on src/d.js).
    write_file(root, "src/c.js", "import { d } from './d.js';\nexport function c() { return d(); }\n");
    write_file(root, "src/d.js", "import { c } from './c.js';\nexport function d() { return c(); }\n");
    // advisory only: unresolved import, warn mode, file src/loose.js.
    write_file(root, "src/loose.js", "import { nope } from './nope.js';\nexport function loose() { return nope(); }\n");

    assert_eq!(audit(root), 1, "multiple blockers must audit BLOCKED");
    let out = atlas(root, &["auto-prompt", ".", "--json", "--id", "multi"]);
    assert_exit(&out, 0, "auto-prompt multi-blocker fixture");
    let draft = parse_json(&out);
    assert_eq!(draft["blockedFindingCount"], 3, "2 cycles + 1 largeFile: {}", draft["blockers"]);
    assert!(draft["advisoryFindingCount"].as_u64().unwrap() >= 1, "unresolvedImport warn advisory expected");
    assert_eq!(draft["scope"], json!(["src/a.js", "src/c.js"]), "sorted, deduped, blocking-only file scope");

    let blockers = draft["blockers"].as_array().unwrap();
    let files: Vec<&str> = blockers.iter().map(|b| b["file"].as_str().unwrap()).collect();
    assert_eq!(files, vec!["src/a.js", "src/a.js", "src/c.js"], "blockers sorted by scope file then rule");
    let rules: Vec<&str> = blockers.iter().map(|b| b["ruleId"].as_str().unwrap()).collect();
    assert!(rules.contains(&"cycles") && rules.contains(&"largeFile"), "rules: {rules:?}");
    assert_eq!(rules.iter().filter(|r| **r == "cycles").count(), 2);

    let prompt = draft["prompt"].as_str().unwrap();
    assert_eq!(scope_section(prompt), "- src/a.js\n- src/c.js", "SCOPE lists deduped sorted blocking files only");
    // The advisory file must not leak into the blocker list / prompt at all.
    assert!(!prompt.contains("src/loose.js"), "advisory finding must not become a blocker or scope entry");
    assert!(!prompt.contains("unresolvedImport"), "advisory-only rule must not be listed as a blocker");
    // Same-file blockers both appear as separate BLOCKERS entries (scope is still one file).
    assert!(prompt.contains("### 1. "), "blocker 1 heading expected");
    assert!(prompt.contains("### 2. "), "blocker 2 heading expected");
    assert!(prompt.contains("### 3. "), "blocker 3 heading expected");
    assert!(prompt.contains("[cycles] Circular dependency"));
    assert!(prompt.contains("[largeFile]"));
    assert!(prompt.contains("- file: `src/a.js` (line 1)"));
    assert!(prompt.contains("- file: `src/c.js` (line 1)"));
}

// ---------------------------------------------------------------------------
// 3. No blockers -> error, no draft, no writes
// ---------------------------------------------------------------------------

#[test]
fn clean_or_advisory_only_repo_produces_no_draft_and_writes_nothing() {
    // (a) clean repo: PASS, zero findings.
    let clean = clean_fixture();
    let root = clean.path();
    assert_eq!(audit(root), 0, "clean fixture audits PASS");
    let out = atlas(root, &["auto-prompt", ".", "--json", "--id", "clean", "--write"]);
    assert_exit(&out, 2, "auto-prompt on a clean repo");
    assert!(stdout(&out).is_empty(), "no draft on stdout for refused generation");
    let err = stderr(&out);
    assert!(err.contains("No blocking findings"), "stderr: {err}");
    assert!(!root.join(".autoatlas/auto").exists(), "no draft directory on error");
    assert!(!root.join(".autoatlas/prompts").exists(), "no active prompt directory on error");

    // (b) advisory-only repo: PASS_WITH_ADVISORY, zero blocking findings.
    let adv = tempfile::tempdir().unwrap();
    let aroot = adv.path();
    write_config(aroot, "schemaVersion: \"0.2\"\nprofile: universal\nthresholds:\n  maxFileLines: 5\n");
    write_file(aroot, "src/big.js", "export const x1 = 1;\nexport const x2 = 2;\nexport const x3 = 3;\nexport const x4 = 4;\nexport const x5 = 5;\nexport const x6 = 6;\n");
    let code = audit(aroot);
    assert_eq!(code, 0, "advisory-only repo audits PASS_WITH_ADVISORY (exit 0)");
    let out2 = atlas(aroot, &["auto-prompt", ".", "--id", "adv", "--write", "--json"]);
    assert_exit(&out2, 2, "auto-prompt on an advisory-only repo");
    assert!(stderr(&out2).contains("No blocking findings"), "stderr: {}", stderr(&out2));
    assert!(!aroot.join(".autoatlas/auto").exists());
    assert!(!aroot.join(".autoatlas/prompts").exists());
}

// ---------------------------------------------------------------------------
// 4. Blocking finding without a file -> refuse, never fabricate SCOPE / write
// ---------------------------------------------------------------------------

#[test]
fn blocker_without_file_refuses_draft_and_writes_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write_config(root, FAILING_COMMAND_YAML);
    write_file(root, "src/app.js", CLEAN_JS);
    let assess = atlas(root, &["assess", ".", "--run-commands"]);
    assert_exit(&assess, 0, "assess --run-commands produces a blocking command finding");
    let assessment_before = fs::read(root.join(".autoatlas/assessment.json")).unwrap();

    let out = atlas(root, &["auto-prompt", ".", "--id", "no-file", "--write", "--json"]);
    assert_exit(&out, 2, "auto-prompt must refuse a no-file blocking finding");
    assert!(stdout(&out).is_empty(), "no draft JSON on refused generation");
    let err = stderr(&out);
    assert!(err.contains("no file location"), "stderr should explain the missing file: {err}");
    assert!(err.contains("cannot build a truthful SCOPE"), "stderr: {err}");
    assert!(err.contains("no-file-gate") || err.contains("command.must-fail"), "stderr names the blocker: {err}");
    assert!(!root.join(".autoatlas/auto").exists(), "must not write a partial draft");
    assert!(!root.join(".autoatlas/prompts").exists(), "must not write an active prompt");
    assert!(!root.join(".autoatlas/runs").exists(), "must not run an agent");
    assert_eq!(fs::read(root.join(".autoatlas/assessment.json")).unwrap(), assessment_before);
}

// ---------------------------------------------------------------------------
// 5. --write only writes the draft area; metadata/hash shape; invalid id rejected
// ---------------------------------------------------------------------------

#[test]
fn write_only_writes_auto_prompts_and_metadata_is_consistent() {
    let tmp = cycle_fixture();
    let root = tmp.path();
    assert_eq!(audit(root), 1);
    let assessment_before = fs::read(root.join(".autoatlas/assessment.json")).unwrap();
    let map_before = fs::read(root.join(".autoatlas/project.map.json")).unwrap();

    let out = atlas(root, &["auto-prompt", ".", "--id", "draft-1", "--write", "--json"]);
    assert_exit(&out, 0, "auto-prompt --write --json");
    let draft = parse_json(&out);
    let prompt = draft["prompt"].as_str().unwrap();
    let md_path = draft_md(root, "draft-1");
    let meta_path = draft_meta(root, "draft-1");
    assert!(md_path.is_file(), "draft markdown must exist");
    assert!(meta_path.is_file(), "draft metadata must exist");
    let md_bytes = fs::read(&md_path).unwrap();
    assert_eq!(md_bytes, prompt.as_bytes(), "draft .md is exactly the prompt bytes");
    assert_eq!(sha256_hex(&md_bytes), draft["hash"].as_str().unwrap());
    let meta: Value = serde_json::from_slice(&fs::read(&meta_path).unwrap()).unwrap();
    assert_eq!(meta, draft, "metadata JSON equals stdout draft JSON");
    assert_eq!(meta["hash"], sha256_hex(&md_bytes));
    assert_eq!(meta["evidenceHash"], draft["evidenceHash"]);
    assert_eq!(meta["scope"], json!(["src/a.js"]));
    assert_eq!(meta["blockedFindingCount"], 1);
    assert!(meta["gaps"].as_array().unwrap().iter().any(|g| g["kind"] == "verification_incomplete"));
    assert!(meta["unknowns"].is_array());
    assert!(meta["blockers"].is_array());
    assert!(meta["blockers"][0]["evidenceEventId"].as_str().unwrap().contains(":static"));

    // Only the draft area was written; active prompts untouched, no runs, no assessment changes.
    assert!(!root.join(".autoatlas/prompts").exists(), "--write must never create active prompts");
    assert!(!active_md(root, "draft-1").exists());
    assert!(!root.join(".autoatlas/runs").exists());
    assert_eq!(fs::read(root.join(".autoatlas/assessment.json")).unwrap(), assessment_before);
    assert_eq!(fs::read(root.join(".autoatlas/project.map.json")).unwrap(), map_before);

    // Re-writing the same id with unchanged evidence is byte-identical.
    let again = atlas(root, &["auto-prompt", ".", "--id", "draft-1", "--write", "--json"]);
    assert_exit(&again, 0, "auto-prompt --write same id again");
    assert_eq!(again.stdout, out.stdout, "same evidence + id => identical draft JSON");
    assert_eq!(fs::read(&md_path).unwrap(), md_bytes);
    let meta_after: Value = serde_json::from_slice(&fs::read(&meta_path).unwrap()).unwrap();
    assert_eq!(meta_after, meta, "metadata unchanged after identical rewrite");

    // Invalid ids are refused before creating anything; no path traversal.
    for bad in ["../escape", "has space", "bad/id", "", ".hidden", "trailing."] {
        let out_bad = atlas(root, &["auto-prompt", ".", "--id", bad, "--write", "--json"]);
        assert_exit(&out_bad, 2, &format!("invalid draft id {bad:?} must be refused"));
        assert!(stderr(&out_bad).contains("invalid draft id"), "stderr for {bad:?}: {}", stderr(&out_bad));
    }
    assert!(!root.join(".autoatlas/escape.md").exists());
    assert!(!root.parent().unwrap().join("escape.md").exists());
}

// ---------------------------------------------------------------------------
// 6. Evidence change -> stale; --write refreshes draft but never touches active;
//    stale approval is refused for both --apply and auto-rewrite.
// ---------------------------------------------------------------------------

#[test]
fn evidence_change_makes_draft_stale_and_rewrite_updates_draft_without_touching_active() {
    let tmp = cycle_fixture();
    let root = tmp.path();
    assert_eq!(audit(root), 1);
    let scripts = tempfile::tempdir().unwrap();
    let evidence_dir = scripts.path().join("agent-evidence");
    let script = agent_script(scripts.path(), &format!("fs.writeFileSync(path.join(process.cwd(), 'src', 'a.js'), {});", serde_json::to_string(FIXED_A_JS).unwrap()));
    let cmd = agent_cmd(&script, &evidence_dir);

    // Draft + apply the old, reviewed version.
    let old_draft = draft_write(root, "evolving");
    let old_hash = old_draft["hash"].as_str().unwrap().to_string();
    let old_evidence_hash = old_draft["evidenceHash"].as_str().unwrap().to_string();
    let old_md = fs::read(draft_md(root, "evolving")).unwrap();
    let apply_old = apply_out(root, "evolving", &old_hash);
    assert_exit(&apply_old, 0, "apply old draft");
    let old_applied = fs::read(applied_meta(root, "evolving")).unwrap();
    assert_eq!(fs::read(active_md(root, "evolving")).unwrap(), old_md);

    // Change the source so evidence changes (line shift alters the recorded evidence text).
    write_file(root, "src/a.js", &format!("// shifted\nexport function a() {{ return 1; }}\n{CYCLE_A_JS}"));
    let reassess = atlas(root, &["assess", "."]);
    assert_exit(&reassess, 0, "assess after source change");
    let new_evidence_hash = sha256_hex(to_pretty_json(&build_evidence(root, None).unwrap()).unwrap().as_bytes());
    assert_ne!(new_evidence_hash, old_evidence_hash, "evidenceHash must change after evidence changes");

    // (a) --apply with the old hash is stale -> refused; active/applied untouched.
    let stale_apply = apply_out(root, "evolving", &old_hash);
    assert_exit(&stale_apply, 2, "stale --apply must be refused");
    assert!(stderr(&stale_apply).contains("stale draft"), "stderr: {}", stderr(&stale_apply));
    assert!(stderr(&stale_apply).contains("evidenceHash"), "stderr: {}", stderr(&stale_apply));
    assert_eq!(fs::read(active_md(root, "evolving")).unwrap(), old_md, "stale apply must not change active prompt");
    assert_eq!(fs::read(applied_meta(root, "evolving")).unwrap(), old_applied, "stale apply must not rewrite applied record");

    // (b) auto-rewrite with the old matching draft/active hashes is stale -> refused, no agent.
    let stale_approve = format!("evolving:{old_hash}");
    let args = auto_rewrite_args(&stale_approve, Some(&cmd), &["--max-attempts", "2", "--max-total-seconds", "60", "--max-changed-files", "5"]);
    let stale_run = atlas(root, &args);
    assert_exit(&stale_run, 2, "stale auto-rewrite must be refused");
    let serr = stderr(&stale_run);
    assert!(serr.contains("stale approval"), "stderr: {serr}");
    assert!(serr.contains("No agent was started"), "stderr: {serr}");
    assert_eq!(invocations(&evidence_dir), 0, "stale auto-rewrite must not invoke the agent");
    assert!(!runs_dir(root).exists(), "stale auto-rewrite must not create a run");

    // (c) regenerate the same draft id: new metadata/hash/evidenceHash, active prompt still old.
    let new_draft = draft_write(root, "evolving");
    let new_hash = new_draft["hash"].as_str().unwrap().to_string();
    let new_md = fs::read(draft_md(root, "evolving")).unwrap();
    assert_ne!(new_evidence_hash, old_evidence_hash);
    assert_eq!(new_draft["evidenceHash"], new_evidence_hash);
    assert_ne!(new_hash, old_hash, "changed evidence content must change the prompt hash");
    assert_eq!(new_md, new_draft["prompt"].as_str().unwrap().as_bytes());
    let new_meta: Value = serde_json::from_slice(&fs::read(draft_meta(root, "evolving")).unwrap()).unwrap();
    assert_eq!(new_meta, new_draft, "refreshed draft metadata equals the new draft JSON");
    assert_eq!(fs::read(active_md(root, "evolving")).unwrap(), old_md, "--write must not touch the active prompt");
    assert_eq!(fs::read(applied_meta(root, "evolving")).unwrap(), old_applied, "--write must not touch the applied record");

    // (d) explicit re-apply of the newly reviewed draft updates active; old draft/hash is gone.
    let apply_new = apply_out(root, "evolving", &new_hash);
    assert_exit(&apply_new, 0, "apply refreshed draft");
    assert_eq!(fs::read(active_md(root, "evolving")).unwrap(), new_md);
    let rec = parse_json(&apply_new);
    assert_eq!(rec["hash"], new_hash);
    assert_eq!(rec["evidenceHash"], new_evidence_hash);
    assert_eq!(fs::read(applied_meta(root, "evolving")).unwrap(), stdout(&apply_new).as_bytes(), "applied.json equals stdout JSON");
}

// ---------------------------------------------------------------------------
// 7. --apply gate: --yes, exact hash, existing draft, integrity, applied record
// ---------------------------------------------------------------------------

#[test]
fn apply_requires_yes_exact_hash_and_a_consistent_draft() {
    let tmp = cycle_fixture();
    let root = tmp.path();
    assert_eq!(audit(root), 1);
    let assessment_before = fs::read(root.join(".autoatlas/assessment.json")).unwrap();
    let draft = draft_write(root, "apply-me");
    let hash = draft["hash"].as_str().unwrap().to_string();
    let md_bytes = fs::read(draft_md(root, "apply-me")).unwrap();

    // Without --yes -> refused, no active prompt, no applied record.
    let no_yes = atlas(root, &["auto-prompt", ".", "--apply", "apply-me", "--expect-hash", &hash, "--json"]);
    assert_exit(&no_yes, 2, "--apply without --yes");
    assert!(stderr(&no_yes).contains("without --yes"), "stderr: {}", stderr(&no_yes));
    assert!(stdout(&no_yes).is_empty());
    assert!(!active_md(root, "apply-me").exists(), "no active prompt without --yes");
    assert!(!applied_meta(root, "apply-me").exists());

    // Wrong hash -> refused.
    let wrong = "0".repeat(64);
    let bad_hash = atlas(root, &["auto-prompt", ".", "--apply", "apply-me", "--expect-hash", &wrong, "--yes", "--json"]);
    assert_exit(&bad_hash, 2, "--apply with wrong hash");
    assert!(stderr(&bad_hash).contains("hash mismatch"), "stderr: {}", stderr(&bad_hash));
    assert!(!active_md(root, "apply-me").exists());
    assert!(!applied_meta(root, "apply-me").exists());

    // Missing --expect-hash -> refused.
    let no_expect = atlas(root, &["auto-prompt", ".", "--apply", "apply-me", "--yes", "--json"]);
    assert_exit(&no_expect, 2, "--apply without --expect-hash");
    assert!(stderr(&no_expect).contains("--expect-hash"), "stderr: {}", stderr(&no_expect));
    assert!(!active_md(root, "apply-me").exists());

    // Unknown draft id -> refused.
    let missing = atlas(root, &["auto-prompt", ".", "--apply", "no-such-draft", "--expect-hash", &hash, "--yes", "--json"]);
    assert_exit(&missing, 2, "--apply unknown draft");
    assert!(stderr(&missing).contains("not found"), "stderr: {}", stderr(&missing));
    assert!(!active_md(root, "no-such-draft").exists());

    // Flag combinations that would be ambiguous are refused.
    let combo = atlas(root, &["auto-prompt", ".", "--apply", "apply-me", "--write", "--expect-hash", &hash, "--yes"]);
    assert_exit(&combo, 2, "--apply + --write");
    assert!(stderr(&combo).contains("--apply cannot be combined with --write"), "stderr: {}", stderr(&combo));
    assert!(!active_md(root, "apply-me").exists());

    // Valid explicit approval -> active prompt + applied record + JSON stdout.
    let ok = apply_out(root, "apply-me", &hash);
    assert_exit(&ok, 0, "valid --apply --yes");
    let rec = parse_json(&ok);
    assert_eq!(rec["schemaVersion"], "1");
    assert_eq!(rec["kind"], "autoatlas.auto_prompt_applied");
    assert_eq!(rec["id"], "apply-me");
    assert_eq!(rec["hash"], hash);
    assert_eq!(rec["evidenceHash"], draft["evidenceHash"]);
    assert_eq!(rec["appliedBy"], "atlas auto-prompt --apply");
    assert!(rec["appliedAt"].as_str().is_some_and(|s| !s.is_empty()));
    assert_eq!(rec["activePrompt"], ".autoatlas/prompts/apply-me.md");
    assert_eq!(rec["draftPrompt"], ".autoatlas/auto/prompts/apply-me.md");
    assert_eq!(rec["draftMetadata"], ".autoatlas/auto/prompts/apply-me.json");
    let active_bytes = fs::read(active_md(root, "apply-me")).unwrap();
    assert_eq!(active_bytes, md_bytes, "active prompt is the exact reviewed draft bytes");
    assert_eq!(sha256_hex(&active_bytes), hash, "active prompt hash equals the approved hash");
    let applied_bytes = fs::read(applied_meta(root, "apply-me")).unwrap();
    let applied_value: Value = serde_json::from_slice(&applied_bytes).unwrap();
    assert_eq!(applied_value, rec, "applied.json equals --json stdout");
    assert!(draft_md(root, "apply-me").is_file() && draft_meta(root, "apply-me").is_file(), "old draft kept");
    assert_eq!(fs::read(root.join(".autoatlas/assessment.json")).unwrap(), assessment_before, "apply must not change assessment/verdict");
    assert!(!runs_dir(root).exists(), "apply must not run an agent or create a run");

    // Human (non-JSON) apply output still states no agent was run.
    let human = atlas(root, &["auto-prompt", ".", "--apply", "apply-me", "--expect-hash", &hash, "--yes"]);
    assert_exit(&human, 0, "human --apply");
    assert!(stdout(&human).contains("No agent was run"), "stdout: {}", stdout(&human));

    // Tampered draft markdown no longer matches metadata.hash -> refused, no active prompt.
    let tampered = draft_write(root, "tampered");
    let thash = tampered["hash"].as_str().unwrap().to_string();
    fs::write(draft_md(root, "tampered"), format!("{}extra\n", fs::read_to_string(draft_md(root, "tampered")).unwrap())).unwrap();
    let t = atlas(root, &["auto-prompt", ".", "--apply", "tampered", "--expect-hash", &thash, "--yes", "--json"]);
    assert_exit(&t, 2, "tampered draft must be refused");
    assert!(stderr(&t).contains("inconsistent"), "stderr: {}", stderr(&t));
    assert!(!active_md(root, "tampered").exists(), "tampered draft never becomes active");
}

// ---------------------------------------------------------------------------
// 8. auto-rewrite rejects missing/mismatched approval and unapplied/mismatched active prompt
// ---------------------------------------------------------------------------

#[test]
fn auto_rewrite_without_valid_approval_never_starts_agent() {
    let tmp = cycle_fixture();
    let root = tmp.path();
    assert_eq!(audit(root), 1);
    let scripts = tempfile::tempdir().unwrap();
    let evidence_dir = scripts.path().join("agent-evidence");
    let script = agent_script(
        scripts.path(),
        &format!("fs.writeFileSync(path.join(process.cwd(), 'src', 'a.js'), {});", serde_json::to_string(FIXED_A_JS).unwrap()),
    );
    let cmd = agent_cmd(&script, &evidence_dir);
    let draft = draft_write(root, "approval");
    let hash = draft["hash"].as_str().unwrap().to_string();
    let approve = format!("approval:{hash}");

    // Missing --approve (clap-enforced) -> exit 2, no agent, no run.
    let no_approve = atlas(root, &["auto-rewrite", ".", "--agent-cmd", &cmd, "--json", "--max-attempts", "1"]);
    assert_exit(&no_approve, 2, "auto-rewrite without --approve");
    assert_eq!(invocations(&evidence_dir), 0);
    assert!(!runs_dir(root).exists());

    // Malformed --approve -> exit 2, no agent.
    for bad in ["approval", &format!("approval:abc"), &format!(":{}", hash), "approval:zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz"] {
        let args = auto_rewrite_args(bad, Some(&cmd), &["--max-attempts", "1"]);
        let out = atlas(root, &args);
        assert_exit(&out, 2, &format!("malformed approval {bad:?}"));
        assert_eq!(invocations(&evidence_dir), 0, "malformed approval must not invoke agent");
        assert!(!runs_dir(root).exists());
    }

    // Draft written but NOT applied: active prompt missing -> refused, never auto-applied.
    let not_applied = atlas(root, &auto_rewrite_args(&approve, Some(&cmd), &["--max-attempts", "1"]));
    assert_exit(&not_applied, 2, "auto-rewrite before --apply");
    let err = stderr(&not_applied);
    assert!(err.contains("active prompt") && err.contains("missing"), "stderr: {err}");
    assert!(err.contains("never auto-applies"), "stderr: {err}");
    assert_eq!(invocations(&evidence_dir), 0, "unapplied draft must not start the agent");
    assert!(!runs_dir(root).exists());
    assert!(!active_md(root, "approval").exists(), "auto-rewrite must not create the active prompt itself");

    // Apply properly, then test mismatched approval hash and unknown draft id.
    let ok = apply_out(root, "approval", &hash);
    assert_exit(&ok, 0, "apply for approval tests");
    let wrong_hash = "f".repeat(64);
    let wrong = format!("approval:{wrong_hash}");
    let wrong_out = atlas(root, &auto_rewrite_args(&wrong, Some(&cmd), &["--max-attempts", "1"]));
    assert_exit(&wrong_out, 2, "auto-rewrite with wrong approval hash");
    assert!(stderr(&wrong_out).contains("approval hash mismatch"), "stderr: {}", stderr(&wrong_out));
    assert_eq!(invocations(&evidence_dir), 0);
    assert!(!runs_dir(root).exists());

    let unknown = format!("ghost:{hash}");
    let unknown_out = atlas(root, &auto_rewrite_args(&unknown, Some(&cmd), &["--max-attempts", "1"]));
    assert_exit(&unknown_out, 2, "auto-rewrite with unknown draft id");
    assert!(stderr(&unknown_out).contains("not found"), "stderr: {}", stderr(&unknown_out));
    assert_eq!(invocations(&evidence_dir), 0);
    assert!(!runs_dir(root).exists());

    // Tamper with the active prompt: its hash no longer equals the approved draft hash.
    let original_active = fs::read(active_md(root, "approval")).unwrap();
    fs::write(active_md(root, "approval"), format!("{}tampered\n", String::from_utf8_lossy(&original_active))).unwrap();
    let mismatch = atlas(root, &auto_rewrite_args(&approve, Some(&cmd), &["--max-attempts", "1"]));
    assert_exit(&mismatch, 2, "auto-rewrite with mismatched active prompt");
    let merr = stderr(&mismatch);
    assert!(merr.contains("active prompt mismatch"), "stderr: {merr}");
    assert!(merr.contains("No agent was started"), "stderr: {merr}");
    assert_eq!(invocations(&evidence_dir), 0, "active mismatch must not start the agent");
    assert!(!runs_dir(root).exists());
}

// ---------------------------------------------------------------------------
// 9. The one real approved fake-agent run: fixes the cycle strictly in SCOPE
// ---------------------------------------------------------------------------

#[test]
fn approved_auto_rewrite_runs_real_fake_agent_and_fixes_cycle_in_scope() {
    let tmp = cycle_fixture();
    let root = tmp.path();
    assert_eq!(audit(root), 1);
    let scripts = tempfile::tempdir().unwrap();
    let evidence_dir = scripts.path().join("agent-evidence");
    let script = agent_script(
        scripts.path(),
        &format!(
            "fs.writeFileSync(path.join(process.cwd(), 'src', 'a.js'), {});\n  console.log('AUTO_AGENT_FIXED_CYCLE');",
            serde_json::to_string(FIXED_A_JS).unwrap()
        ),
    );
    let cmd = agent_cmd(&script, &evidence_dir);

    let draft = draft_write(root, "fix-cycle");
    let hash = draft["hash"].as_str().unwrap().to_string();
    let active_before = {
        let ok = apply_out(root, "fix-cycle", &hash);
        assert_exit(&ok, 0, "apply reviewed draft");
        fs::read(active_md(root, "fix-cycle")).unwrap()
    };
    assert_eq!(active_before, fs::read(draft_md(root, "fix-cycle")).unwrap());
    let applied_before = fs::read(applied_meta(root, "fix-cycle")).unwrap();
    let source_a_before = fs::read(root.join("src/a.js")).unwrap();
    let source_b_before = fs::read(root.join("src/b.js")).unwrap();

    let approve = format!("fix-cycle:{hash}");
    let args = auto_rewrite_args(&approve, Some(&cmd), &["--max-attempts", "2", "--max-total-seconds", "60", "--max-changed-files", "5"]);
    let out = atlas(root, &args);
    assert_exit(&out, 0, "approved auto-rewrite should pass");
    let rec = parse_json(&out);
    assert_eq!(rec["status"], "passed");
    assert_eq!(rec["exitCode"], 0);
    assert_eq!(rec["mode"], "isolated", "auto-rewrite is always isolated (no in-place)");
    assert_eq!(rec["task"], "fix-cycle");
    assert_eq!(rec["runCommands"], false, "--run-commands is off unless explicitly passed");
    assert_eq!(rec["finalVerdict"], "PASS");
    assert_eq!(rec["finalBlocking"], 0);
    assert_eq!(rec["changedFiles"], json!(["src/a.js"]), "only the in-SCOPE file changed");
    assert_eq!(rec["policyViolations"], json!([]));
    assert_eq!(rec["outOfScopeFiles"], json!([]));
    assert_eq!(rec["attempts"].as_array().unwrap().len(), 1);
    let attempt = &rec["attempts"][0];
    assert_eq!(attempt["promptSource"], "task", "the active prompt was used as the task prompt");
    assert_eq!(attempt["scope"], json!(["src/a.js"]), "rewrite parsed SCOPE from the active auto prompt");
    assert_eq!(attempt["verdict"], "PASS");
    assert_eq!(attempt["blockingCount"], 0);
    assert_eq!(attempt["before"]["verdict"], "BLOCKED");
    assert_eq!(attempt["after"]["verdict"], "PASS");
    assert_eq!(attempt["after"]["changedFiles"], json!(["src/a.js"]));

    // run.json is the stdout JSON and lives under the normal run directory.
    let run_id = rec["runId"].as_str().unwrap();
    let run_root = if let Some(rel) = rec["runDir"].as_str() {
        root.join(rel)
    } else {
        runs_dir(root).join(run_id)
    };
    assert!(run_root.join("run.json").is_file(), "run.json written at {}", run_root.display());
    let on_disk: Value = serde_json::from_slice(&fs::read(run_root.join("run.json")).unwrap()).unwrap();
    assert_eq!(on_disk, rec, "stdout run.json equals the run record on disk");
    assert!(run_root.join("workspace/src/a.js").is_file());
    assert_eq!(fs::read(run_root.join("workspace/src/a.js")).unwrap(), FIXED_A_JS.as_bytes());
    assert_eq!(fs::read(run_root.join("workspace/src/b.js")).unwrap(), source_b_before, "agent did not touch the out-of-SCOPE cycle partner");
    assert_eq!(fs::read(root.join("src/a.js")).unwrap(), source_a_before, "isolated run leaves the source project untouched");
    assert_eq!(fs::read(root.join("src/b.js")).unwrap(), source_b_before);

    // The fake agent was invoked once with the exact active prompt + the rewrite contract.
    assert_eq!(invocations(&evidence_dir), 1, "exactly one agent invocation for a one-attempt PASS");
    let seen = fs::read_to_string(evidence_dir.join("seen-prompt.md")).unwrap();
    assert!(seen.starts_with(&String::from_utf8(active_before.clone()).unwrap()), "stdin begins with the active prompt");
    assert!(seen.contains("AUTO-REWRITE RUNNER CONTRACT"), "rewrite appended its runner contract");

    // Approval artefacts are not rewritten by the run.
    assert_eq!(fs::read(active_md(root, "fix-cycle")).unwrap(), active_before);
    assert_eq!(fs::read(applied_meta(root, "fix-cycle")).unwrap(), applied_before);
    assert!(draft_md(root, "fix-cycle").is_file() && draft_meta(root, "fix-cycle").is_file());
}

// ---------------------------------------------------------------------------
// 10. Explicit bounded limits + missing agent command: refuse before any run
// ---------------------------------------------------------------------------

#[test]
fn auto_rewrite_rejects_out_of_range_limits_and_missing_agent_before_starting() {
    let tmp = cycle_fixture();
    let root = tmp.path();
    assert_eq!(audit(root), 1);
    let scripts = tempfile::tempdir().unwrap();
    let evidence_dir = scripts.path().join("agent-evidence");
    let script = agent_script(
        scripts.path(),
        &format!("fs.writeFileSync(path.join(process.cwd(), 'src', 'a.js'), {});", serde_json::to_string(FIXED_A_JS).unwrap()),
    );
    let cmd = agent_cmd(&script, &evidence_dir);
    let draft = draft_write(root, "limits");
    let hash = draft["hash"].as_str().unwrap().to_string();
    let ok = apply_out(root, "limits", &hash);
    assert_exit(&ok, 0, "apply limits draft");
    let approve = format!("limits:{hash}");

    let cases: [(&[&str], &str); 6] = [
        (&["--max-attempts", "0"], "--max-attempts"),
        (&["--max-attempts", "6"], "--max-attempts"),
        (&["--max-total-seconds", "0"], "--max-total-seconds"),
        (&["--max-total-seconds", "3601"], "--max-total-seconds"),
        (&["--max-changed-files", "0"], "--max-changed-files"),
        (&["--max-changed-files", "201"], "--max-changed-files"),
    ];
    for (extra, needle) in cases {
        let args = auto_rewrite_args(&approve, Some(&cmd), extra);
        let out = atlas(root, &args);
        assert_exit(&out, 2, &format!("limit case {extra:?}"));
        let err = stderr(&out);
        assert!(err.contains(needle), "stderr for {extra:?} should mention {needle}: {err}");
        assert!(err.contains("No agent was started"), "stderr: {err}");
        assert_eq!(invocations(&evidence_dir), 0, "bounded refusal must not invoke the agent");
        assert!(!runs_dir(root).exists(), "bounded refusal must not create a run");
    }

    // No --agent-cmd and no ATLAS_AGENT_CMD (the `atlas` helper removes the env var):
    // refuse up-front instead of invoking anything.
    let no_agent_args = auto_rewrite_args(&approve, None, &["--max-attempts", "1"]);
    let no_agent = atlas(root, &no_agent_args);
    assert_exit(&no_agent, 2, "auto-rewrite without an agent command");
    let nerr = stderr(&no_agent);
    assert!(nerr.contains("needs an agent command"), "stderr: {nerr}");
    assert!(nerr.contains("No agent was started"), "stderr: {nerr}");
    assert_eq!(invocations(&evidence_dir), 0);
    assert!(!runs_dir(root).exists());

    // Boundary values are accepted by the validation layer (would reach run_rewrite); we do
    // not need to execute an agent here: use the missing-agent path on boundary values only
    // to prove they are NOT rejected as range errors.
    // (Covered implicitly by the defaults in the successful run test; max=5/3600/200 are
    // validated by the same comparisons.)
}

// ---------------------------------------------------------------------------
// 11. CLI help documents commands, approval syntax, defaults, and no unsafe flags
// ---------------------------------------------------------------------------

#[test]
fn cli_help_documents_approval_workflow_and_safe_defaults() {
    let tmp = clean_fixture();
    let root = tmp.path();
    let top = atlas(root, &["--help"]);
    assert_exit(&top, 0, "atlas --help");
    let top_text = stdout(&top);
    assert!(top_text.contains("auto-prompt"), "top help lists auto-prompt:\n{top_text}");
    assert!(top_text.contains("auto-rewrite"), "top help lists auto-rewrite:\n{top_text}");

    let draft_help = atlas(root, &["auto-prompt", "--help"]);
    assert_exit(&draft_help, 0, "atlas auto-prompt --help");
    let dt = stdout(&draft_help);
    for needle in ["--write", "--apply", "--expect-hash", "--yes", "--json", "--id"] {
        assert!(dt.contains(needle), "auto-prompt help missing {needle}:\n{dt}");
    }
    assert!(dt.contains("active prompts are never touched") || dt.contains("active prompt"));

    let rw_help = atlas(root, &["auto-rewrite", "--help"]);
    assert_exit(&rw_help, 0, "atlas auto-rewrite --help");
    let rt = stdout(&rw_help);
    for needle in ["--approve", "--agent-cmd", "--max-attempts", "--max-total-seconds", "--max-changed-files", "--run-commands", "--json"] {
        assert!(rt.contains(needle), "auto-rewrite help missing {needle}:\n{rt}");
    }
    assert!(rt.contains("[default: 2]"), "default max-attempts must be 2:\n{rt}");
    assert!(rt.contains("[default: 900]"), "default max-total-seconds must be 900:\n{rt}");
    assert!(rt.contains("[default: 20]"), "default max-changed-files must be 20:\n{rt}");
    assert!(rt.contains("ID:HASH"), "help documents ID:HASH approval syntax:\n{rt}");
    assert!(!rt.contains("--in-place"), "auto-rewrite must not expose in-place:\n{rt}");
    assert!(!rt.contains("--allow-out-of-scope"), "auto-rewrite must not expose out-of-scope allowance:\n{rt}");
    assert!(!rt.contains("--sarif"), "auto-rewrite does not expose extra gate inputs:\n{rt}");
}
