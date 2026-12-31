//! Integration tests for the opt-in quality depth:
//!   * external command gates (`commands:` + `--run-commands`)
//!   * external SARIF 2.1.0 import (`--sarif`)
//!
//! Everything runs against throw-away fixtures; commands use `node -e` so the
//! tests are hermetic and do not depend on npm projects.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use autoatlas::analyze::analyze_repo;
use autoatlas::assess::{assess_repo, assess_repo_with_options, render_passport, write_baseline, AssessOptions};
use autoatlas::config::load_config;
use autoatlas::model::Assessment;
use autoatlas::quality::{self, OUTPUT_TAIL_MAX_CHARS};
use serde_json::{json, Value};

// ---------------------------------------------------------------------------
// Fixture helpers
// ---------------------------------------------------------------------------

fn write_file(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, content).unwrap();
}

/// A tiny, statically clean repo (one JS source file, no imports, no findings)
/// plus the supplied `.autoatlas/quality.yaml`.
fn clean_fixture(quality_yaml: &str) -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    write_file(tmp.path(), "src/app.js", "export function add(a, b) { return a + b; }\n");
    write_file(tmp.path(), ".autoatlas/quality.yaml", quality_yaml);
    tmp
}

fn assess_with(tmp: &tempfile::TempDir, options: &AssessOptions) -> Assessment {
    let root = tmp.path();
    let cfg = load_config(root).unwrap();
    let analysis = analyze_repo(root, &cfg, None).unwrap();
    assess_repo_with_options(root, &analysis, &cfg, None, Some("2026-01-01T00:00:00Z".into()), options).unwrap()
}

fn run_commands() -> AssessOptions {
    AssessOptions { run_commands: true, sarif_files: vec![] }
}

fn atlas(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_atlas"))
        .args(args)
        .current_dir(root)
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

fn rule_ids(a: &Assessment) -> Vec<&str> {
    let mut ids: Vec<&str> = a.findings.iter().map(|f| f.rule_id.as_str()).collect();
    ids.sort();
    ids
}

// ---------------------------------------------------------------------------
// Target A: configured external command gates
// ---------------------------------------------------------------------------

const PASS_FAIL_YAML: &str = r#"schemaVersion: "0.2"
commands:
  - id: must-pass
    command: "node -e \"process.exit(0)\""
    timeoutSecs: 30
    required: true
    dimension: correctness
  - id: must-fail
    command: "node -e \"console.error('boom');process.exit(3)\""
    timeoutSecs: 30
    required: true
    dimension: correctness
  - id: optional-fail
    command: "node -e \"console.error('optional boom');process.exit(4)\""
    timeoutSecs: 30
    required: false
    dimension: security
  - id: slow
    command: "node -e \"setTimeout(() => {}, 5000)\""
    timeoutSecs: 0.4
    required: true
    dimension: correctness
"#;

#[test]
fn commands_are_configurable_but_never_run_without_opting_in() {
    let yaml = r#"schemaVersion: "0.2"
commands:
  - id: marker
    command: "node -e \"require('fs').writeFileSync('ran.txt','yes')\""
  - id: quick-exit
    command: "node -e \"console.log('ok')\""
    timeoutSecs: 5
    required: false
    dimension: test-strength
"#;
    let tmp = clean_fixture(yaml);
    let root = tmp.path();

    // YAML defaults: timeoutSecs 120, required true, dimension correctness.
    let cfg = load_config(root).unwrap();
    assert_eq!(cfg.commands.len(), 2);
    assert_eq!(cfg.commands[0].id, "marker");
    assert_eq!(cfg.commands[0].timeout_secs, 120.0, "timeoutSecs should default to 120");
    assert!(cfg.commands[0].required, "required should default to true");
    assert_eq!(cfg.commands[0].dimension, "correctness", "dimension should default to correctness");
    assert_eq!(cfg.commands[1].timeout_secs, 5.0);
    assert!(!cfg.commands[1].required);
    assert_eq!(cfg.commands[1].dimension, "test-strength");

    // Default `assess_repo` (the classic 5-arg entry point) must not execute anything.
    let analysis = analyze_repo(root, &cfg, None).unwrap();
    let a0 = assess_repo(root, &analysis, &cfg, None, Some("2026-01-01T00:00:00Z".into())).unwrap();
    assert!(a0.executed_checks.is_empty());
    assert!(!root.join("ran.txt").exists(), "assess_repo() must never execute configured commands");
    assert_eq!(a0.verdict, "PASS");
    assert!(a0.findings.is_empty());

    // Default options behave the same: no side effects, no command findings.
    let a = assess_with(&tmp, &AssessOptions::default());
    assert!(a.executed_checks.is_empty());
    assert!(!root.join("ran.txt").exists(), "commands must not run without --run-commands");
    assert!(a.findings.iter().all(|f| !f.rule_id.starts_with("command.")));
    assert!(a.unknowns.iter().any(|u| u.contains("not executed")), "unknowns should say configured commands were skipped: {:?}", a.unknowns);
    assert!(a.gates.iter().all(|g| g.id != "commands"), "no commands gate row when nothing ran");
    assert_eq!(a.verdict, "PASS");

    // Explicit opt-in actually executes the configured commands.
    let a = assess_with(&tmp, &run_commands());
    assert!(root.join("ran.txt").exists(), "the marker command should have run with run_commands=true");
    assert_eq!(a.executed_checks.len(), 2);
    assert_eq!(a.executed_checks[0].id, "marker");
    assert_eq!(a.executed_checks[0].status, "pass");
    assert_eq!(a.executed_checks[0].exit_code, Some(0));
    assert!(a.executed_checks[0].required);
    assert_eq!(a.executed_checks[0].dimension, "correctness");
    assert_eq!(a.executed_checks[1].id, "quick-exit");
    assert_eq!(a.executed_checks[1].status, "pass");
    assert_eq!(a.executed_checks[1].dimension, "test-strength");
    assert!(a.findings.is_empty(), "passing checks must not create findings: {:?}", rule_ids(&a));
    assert_eq!(a.verdict, "PASS");
    let g = a.gates.iter().find(|g| g.id == "commands").expect("commands gate row");
    assert_eq!(g.status, "pass");
    assert_eq!((g.blocking, g.advisory), (0, 0));
}

#[test]
fn required_failure_and_timeout_block_while_optional_failure_is_advisory() {
    let tmp = clean_fixture(PASS_FAIL_YAML);
    let started = std::time::Instant::now();
    let a = assess_with(&tmp, &run_commands());
    let wall = started.elapsed().as_millis();
    assert!(wall < 4500, "the slow command must be killed at its 0.4s timeout, not run to 5s (took {} ms)", wall);

    // ---- executedChecks: one entry per command, in config order ----
    let ids: Vec<&str> = a.executed_checks.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, vec!["must-pass", "must-fail", "optional-fail", "slow"]);
    let by_id = |id: &str| a.executed_checks.iter().find(|c| c.id == id).unwrap_or_else(|| panic!("missing check {}", id));

    let pass = by_id("must-pass");
    assert_eq!(pass.status, "pass");
    assert_eq!(pass.exit_code, Some(0));
    assert_eq!(pass.command, "node -e \"process.exit(0)\"");
    assert!(pass.required);
    assert_eq!(pass.dimension, "correctness");
    assert!(!pass.output_truncated);

    let fail = by_id("must-fail");
    assert_eq!(fail.status, "fail");
    assert_eq!(fail.exit_code, Some(3));
    assert!(fail.required);
    assert!(fail.output_tail.contains("boom"), "stderr tail should be captured: {:?}", fail.output_tail);
    assert!(!fail.output_truncated);
    assert!(fail.duration_ms < 30_000);

    let optional = by_id("optional-fail");
    assert_eq!(optional.status, "fail");
    assert_eq!(optional.exit_code, Some(4));
    assert!(!optional.required);
    assert_eq!(optional.dimension, "security");
    assert!(optional.output_tail.contains("optional boom"), "stderr tail should be captured: {:?}", optional.output_tail);

    let slow = by_id("slow");
    assert_eq!(slow.status, "timeout");
    assert_eq!(slow.exit_code, None, "a killed process has no exit code");
    assert!(slow.required);
    assert!(slow.duration_ms >= 300, "timeout should be honored around 400ms, got {} ms", slow.duration_ms);
    assert!(slow.duration_ms < 4500, "slow command must be killed long before its natural 5s end, got {} ms", slow.duration_ms);

    // ---- findings: one per failed/timeout command, none for the passing one ----
    assert_eq!(
        rule_ids(&a),
        vec!["command.must-fail", "command.optional-fail", "command.slow"],
        "only failed/timed-out commands become findings"
    );
    let find = |rule: &str| a.findings.iter().find(|f| f.rule_id == rule).unwrap_or_else(|| panic!("missing finding {}", rule));

    let ff = find("command.must-fail");
    assert_eq!(ff.dimension, "correctness");
    assert_eq!(ff.severity, "high");
    assert!(ff.blocking, "required failure must block");
    assert_eq!(ff.freshness, "new");
    assert!(ff.title.contains("failed"), "title: {}", ff.title);
    assert!(ff.message.contains("exit code 3"), "message: {}", ff.message);
    assert!(ff.message.contains("must-fail"), "message should mention the check id: {}", ff.message);
    assert!(ff.evidence.as_deref().unwrap_or("").contains("status: fail"));
    assert!(ff.remediation.is_some());
    assert!(ff.file.is_none() && ff.line.is_none());

    let of = find("command.optional-fail");
    assert_eq!(of.dimension, "security", "dimension must come from the command config");
    assert_eq!(of.severity, "high");
    assert!(!of.blocking, "an optional command failure must be advisory");
    assert_eq!(of.freshness, "new");

    let sf = find("command.slow");
    assert_eq!(sf.dimension, "correctness");
    assert_eq!(sf.severity, "high");
    assert!(sf.blocking, "a required timeout must block");
    assert!(sf.title.contains("timed out"), "title: {}", sf.title);
    assert!(sf.message.contains("timed out"), "message: {}", sf.message);
    assert!(sf.message.contains("timeoutSecs 0.4"), "message should state the limit: {}", sf.message);

    // ---- counts / totals / verdict ----
    assert_eq!(a.blocking_count, 2, "must-fail + slow");
    assert_eq!(a.advisory_count, 1, "optional-fail");
    assert_eq!(a.totals.findings, 3);
    assert_eq!(a.totals.new_findings, 3);
    assert_eq!(a.totals.existing_findings, 0);
    assert_eq!(a.verdict, "BLOCKED");

    // ---- gates: the classic six are untouched, `commands` summarizes the opt-in checks ----
    let g = a.gates.iter().find(|g| g.id == "commands").expect("commands gate row");
    assert_eq!(g.mode, "block");
    assert_eq!(g.status, "fail");
    assert_eq!(g.blocking, 2);
    assert_eq!(g.advisory, 1);
    for key in ["cycles", "boundary", "unresolvedImport", "largeFile", "secret", "moduleWithoutTests"] {
        assert!(a.gates.iter().any(|g| g.id == key), "static gate {} must still be reported", key);
    }

    // ---- dimensions reflect what actually ran ----
    let correctness = a.dimensions.iter().find(|d| d.id == "correctness").unwrap();
    assert_eq!(correctness.status, "fail", "required check failures should fail the correctness dimension");
    assert!(correctness.summary.contains("3 external command check(s) executed"), "summary: {}", correctness.summary);
    assert!(correctness.summary.contains("1 passed, 1 failed, 1 timed out"), "summary: {}", correctness.summary);
    let security = a.dimensions.iter().find(|d| d.id == "security").unwrap();
    assert_eq!(security.status, "partial", "an optional-only failure leaves the dimension advisory");
    assert!(security.summary.contains("External command checks executed: 1 (0 passed, 1 failed, 0 timed out)"), "summary: {}", security.summary);

    // ---- unknowns: the stale "not executed" statement is replaced, not duplicated ----
    assert!(a.unknowns[0].contains("External command checks were executed: 4 total (1 passed, 2 failed, 1 timed out)"), "unknowns: {:?}", a.unknowns);
    assert!(!a.unknowns.iter().any(|u| u.contains("static assessment only")), "old statement must go: {:?}", a.unknowns);

    // ---- passport: Checks table + nested output tails for non-passing checks ----
    let passport = render_passport(&a);
    assert!(passport.contains("## Checks"), "passport should have a Checks section");
    assert!(passport.contains("| Check | Command | Status | Exit | Duration (ms) | Required | Dimension |"), "Checks table header missing");
    assert!(passport.contains("| must-pass | `node -e \"process.exit(0)\"` | pass | 0 |"), "passing row missing: {}", passport);
    assert!(passport.contains("| must-fail |"), "failing row missing");
    assert!(passport.contains("| optional-fail |"), "optional row missing");
    assert!(passport.contains("| slow |"), "timeout row missing");
    assert!(passport.contains("| timeout | - |"), "timeout row should show no exit code");
    assert!(passport.contains("### Check `must-fail` - fail (exit 3)"), "failure output block missing");
    assert!(passport.contains("boom"), "captured stderr should be shown in passport");
    assert!(passport.contains("### Check `slow` - timeout (exit n/a)"), "timeout block missing");
    assert!(passport.contains("atlas assess . --run-commands"), "reproduce step should include --run-commands");
    // Findings are still summarized in the usual sections.
    assert!(passport.contains("**command.must-fail**"), "command finding should be listed as blocking");
}

#[test]
fn optional_command_failure_alone_yields_pass_with_advisory() {
    let yaml = r#"schemaVersion: "0.2"
commands:
  - id: lint-optional
    command: "node -e \"console.error('lint noise');process.exit(5)\""
    timeoutSecs: 30
    required: false
    dimension: test-strength
"#;
    let tmp = clean_fixture(yaml);
    let a = assess_with(&tmp, &run_commands());

    assert_eq!(a.executed_checks.len(), 1);
    assert_eq!(a.executed_checks[0].status, "fail");
    assert_eq!(a.executed_checks[0].exit_code, Some(5));
    assert!(!a.executed_checks[0].required);

    assert_eq!(rule_ids(&a), vec!["command.lint-optional"]);
    let f = &a.findings[0];
    assert_eq!(f.severity, "high", "a failed command is always high severity");
    assert!(!f.blocking, "optional failures are advisory only");
    assert_eq!(f.dimension, "test-strength");
    assert_eq!(a.blocking_count, 0);
    assert_eq!(a.advisory_count, 1);
    assert_eq!(a.totals.findings, 1);
    assert_eq!(a.verdict, "PASS_WITH_ADVISORY", "optional-only failures must not block");

    let g = a.gates.iter().find(|g| g.id == "commands").unwrap();
    assert_eq!(g.mode, "warn", "all-optional command list is a warning-level gate");
    assert_eq!(g.status, "warn");
    assert_eq!((g.blocking, g.advisory), (0, 1));

    let dim = a.dimensions.iter().find(|d| d.id == "test-strength").unwrap();
    assert_eq!(dim.status, "partial");
    assert!(dim.summary.contains("0 passed, 1 failed, 0 timed out"), "summary: {}", dim.summary);
}

#[test]
fn command_failures_are_never_suppressed_by_the_baseline() {
    let yaml = r#"schemaVersion: "0.2"
commands:
  - id: unit-tests
    command: "node -e \"console.error('still red');process.exit(9)\""
    timeoutSecs: 30
    required: true
    dimension: test-strength
  - id: optional-lint
    command: "node -e \"process.exit(2)\""
    timeoutSecs: 30
    required: false
    dimension: test-strength
"#;
    let tmp = clean_fixture(yaml);
    let root = tmp.path();

    let first = assess_with(&tmp, &run_commands());
    assert_eq!(first.blocking_count, 1);
    let fps: Vec<String> = first.findings.iter().map(|f| f.fingerprint.clone()).collect();
    assert_eq!(fps.len(), 2);
    assert!(first.findings.iter().all(|f| f.freshness == "new"));

    // Freeze every fingerprint from the first run, including the command findings.
    write_baseline(root, &fps).unwrap();
    let baseline = autoatlas::assess::load_baseline(root).unwrap();
    assert!(fps.iter().all(|fp| baseline.contains(fp)));

    let cfg = load_config(root).unwrap();
    let analysis = analyze_repo(root, &cfg, None).unwrap();
    let second = assess_repo_with_options(
        root,
        &analysis,
        &cfg,
        Some(&baseline),
        Some("2026-01-01T00:00:00Z".into()),
        &run_commands(),
    )
    .unwrap();

    assert!(second.provenance.baseline_used);
    assert_eq!(second.totals.existing_findings, 0, "command findings must stay outside the baseline");
    assert_eq!(second.totals.new_findings, 2);
    assert!(second.findings.iter().all(|f| f.freshness == "new"), "run-local command outcomes are always new");
    let required = second.findings.iter().find(|f| f.rule_id == "command.unit-tests").unwrap();
    assert!(required.blocking, "a baselined fingerprint must NOT suppress a required command failure");
    let optional = second.findings.iter().find(|f| f.rule_id == "command.optional-lint").unwrap();
    assert!(!optional.blocking);
    assert_eq!(second.blocking_count, 1);
    assert_eq!(second.advisory_count, 1);
    assert_eq!(second.verdict, "BLOCKED");
}

#[test]
fn output_tail_is_bounded_and_keeps_the_newest_output() {
    let yaml = r#"schemaVersion: "0.2"
commands:
  - id: noisy
    command: >-
      node -e "console.log('START-MARKER-' + 'x'.repeat(12000) + '-END-MARKER'); console.error('ERR-MARKER'); process.exit(2)"
    timeoutSecs: 30
    required: true
    dimension: correctness
"#;
    let tmp = clean_fixture(yaml);
    let a = assess_with(&tmp, &run_commands());

    assert_eq!(a.executed_checks.len(), 1);
    let c = &a.executed_checks[0];
    assert_eq!(c.status, "fail");
    assert_eq!(c.exit_code, Some(2));
    assert!(c.output_truncated, "12000+ chars of output must be flagged as truncated");
    assert_eq!(c.output_tail.chars().count(), OUTPUT_TAIL_MAX_CHARS, "tail must respect the documented character bound");
    assert!(c.output_tail.starts_with("[truncated] "), "truncated tails should say so: {:?}", &c.output_tail[..40.min(c.output_tail.len())]);
    assert!(c.output_tail.contains("-END-MARKER"), "newest stdout must be kept");
    assert!(c.output_tail.contains("ERR-MARKER"), "stderr must be kept");
    assert!(!c.output_tail.contains("START-MARKER"), "oldest output must be dropped");

    assert_eq!(rule_ids(&a), vec!["command.noisy"]);
    assert_eq!(a.verdict, "BLOCKED");
    let passport = render_passport(&a);
    assert!(passport.contains("### Check `noisy` - fail (exit 2)"), "noisy check output block missing");
    assert!(passport.contains("-END-MARKER"));
    assert!(passport.contains("[truncated]"));
}

#[test]
fn required_failure_blocks_even_when_the_repo_has_no_source_files() {
    let yaml = r#"schemaVersion: "0.2"
commands:
  - id: red
    command: "node -e \"process.exit(1)\""
    timeoutSecs: 30
    required: true
"#;
    let tmp = tempfile::tempdir().unwrap();
    write_file(tmp.path(), ".autoatlas/quality.yaml", yaml);

    // No source files and no commands: the classic UNKNOWN verdict is unchanged.
    let idle = assess_with(&tmp, &AssessOptions::default());
    assert_eq!(idle.metrics.source_files, 0);
    assert_eq!(idle.verdict, "UNKNOWN");
    assert!(idle.executed_checks.is_empty());

    // A required command failure takes precedence: BLOCKED wins over UNKNOWN.
    let ran = assess_with(&tmp, &run_commands());
    assert_eq!(ran.metrics.source_files, 0);
    assert_eq!(ran.blocking_count, 1);
    assert_eq!(ran.executed_checks.len(), 1);
    assert_eq!(ran.executed_checks[0].status, "fail");
    assert_eq!(ran.verdict, "BLOCKED");

    // A failing optional command alone leaves the empty repo UNKNOWN (old precedence intact).
    let optional_yaml = r#"schemaVersion: "0.2"
commands:
  - id: opt
    command: "node -e \"process.exit(4)\""
    timeoutSecs: 30
    required: false
"#;
    let tmp2 = tempfile::tempdir().unwrap();
    write_file(tmp2.path(), ".autoatlas/quality.yaml", optional_yaml);
    let advisory = assess_with(&tmp2, &run_commands());
    assert_eq!(advisory.blocking_count, 0);
    assert_eq!(advisory.advisory_count, 1);
    assert_eq!(advisory.verdict, "UNKNOWN", "no source files with only advisory findings stays UNKNOWN");
}

#[test]
fn init_template_documents_commands_and_still_parses() {
    let tmp = tempfile::tempdir().unwrap();
    let out = atlas(tmp.path(), &["init", "."]);
    assert!(out.status.success(), "atlas init failed: {}", String::from_utf8_lossy(&out.stderr));
    let text = fs::read_to_string(tmp.path().join(".autoatlas/quality.yaml")).unwrap();
    assert!(text.contains("commands: []"), "template should contain an empty commands list");
    assert!(text.contains("timeoutSecs: 120"), "template should document the timeout default");
    assert!(text.contains("--run-commands"), "template should say commands are opt-in");
    let cfg = load_config(tmp.path()).unwrap();
    assert!(cfg.commands.is_empty(), "template must parse to zero configured commands");
}

#[test]
fn invalid_command_config_is_rejected_when_running_but_harmless_when_not() {
    // Duplicate ids.
    let dup = r#"schemaVersion: "0.2"
commands:
  - id: same
    command: "node -e \"process.exit(0)\""
  - id: same
    command: "node -e \"process.exit(0)\""
"#;
    let tmp = clean_fixture(dup);
    let a = assess_with(&tmp, &AssessOptions::default());
    assert_eq!(a.verdict, "PASS", "not running means invalid command config is never touched");
    let root = tmp.path();
    let cfg = load_config(root).unwrap();
    let analysis = analyze_repo(root, &cfg, None).unwrap();
    let err = assess_repo_with_options(root, &analysis, &cfg, None, None, &run_commands()).unwrap_err();
    let msg = format!("{:#}", err);
    assert!(msg.contains("duplicate command id"), "unexpected error: {}", msg);

    // Non-positive timeout.
    let zero = r#"schemaVersion: "0.2"
commands:
  - id: bad-timeout
    command: "node -e \"process.exit(0)\""
    timeoutSecs: 0
"#;
    let tmp = clean_fixture(zero);
    let root = tmp.path();
    let cfg = load_config(root).unwrap();
    let analysis = analyze_repo(root, &cfg, None).unwrap();
    let err = assess_repo_with_options(root, &analysis, &cfg, None, None, &run_commands()).unwrap_err();
    let msg = format!("{:#}", err);
    assert!(msg.contains("timeoutSecs"), "unexpected error: {}", msg);

    // Empty command.
    let empty = r#"schemaVersion: "0.2"
commands:
  - id: nothing
    command: "   "
"#;
    let tmp = clean_fixture(empty);
    let root = tmp.path();
    let cfg = load_config(root).unwrap();
    let analysis = analyze_repo(root, &cfg, None).unwrap();
    let err = assess_repo_with_options(root, &analysis, &cfg, None, None, &run_commands()).unwrap_err();
    assert!(format!("{:#}", err).contains("command must not be empty"), "unexpected error: {:#}", err);
}

// ---------------------------------------------------------------------------
// Target B: external SARIF 2.1.0 import
// ---------------------------------------------------------------------------

fn demo_linter_sarif() -> Value {
    json!({
        "$schema": "https://json.schemastore.org/sarif-2.1.0.json",
        "version": "2.1.0",
        "runs": [{
            "tool": {
                "driver": {
                    "name": "DemoLinter",
                    "version": "0.1.0",
                    "rules": [{"id": "no-eval"}, {"id": "prefer-const"}, {"id": "no-console"}]
                }
            },
            "results": [
                {
                    "ruleId": "no-eval",
                    "level": "error",
                    "message": {"text": "eval is forbidden"},
                    "locations": [{"physicalLocation": {"artifactLocation": {"uri": "./src/app.js"}, "region": {"startLine": 1}}}]
                },
                {
                    "ruleIndex": 1,
                    "level": "warning",
                    "message": {"text": "prefer const over let"},
                    "locations": [{"physicalLocation": {"artifactLocation": {"uri": "src/app.js"}, "region": {"startLine": 1}}}]
                },
                {
                    "ruleId": "no-console",
                    "level": "note",
                    "message": {"text": "console call left in"},
                    "locations": [{"physicalLocation": {"artifactLocation": {"uri": "src/app.js"}}}]
                },
                {
                    "ruleId": "covered-rule",
                    "level": "error",
                    "kind": "pass",
                    "message": {"text": "already clean"}
                },
                {
                    "ruleId": "not-applicable-rule",
                    "level": "error",
                    "kind": "notApplicable",
                    "message": {"text": "not relevant here"}
                },
                {
                    "ruleId": "empty-rule",
                    "level": "warning",
                    "message": {"text": "no location was reported"}
                }
            ]
        }]
    })
}

fn warning_only_sarif() -> Value {
    json!({
        "version": "2.1.0",
        "runs": [{
            "tool": {"driver": {"name": "GentleTool"}},
            "results": [{
                "ruleId": "style/hint",
                "level": "warning",
                "message": {"text": "a harmless style hint"},
                "locations": [{"physicalLocation": {"artifactLocation": {"uri": "src/app.js"}, "region": {"startLine": 1}}}]
            }]
        }]
    })
}

#[test]
fn sarif_import_maps_levels_locations_and_recomputes_verdict() {
    let tmp = clean_fixture("schemaVersion: \"0.2\"\ncommands: []\n");
    let root = tmp.path();
    let sarif_path = root.join("reports/demo.sarif");
    write_file(root, "reports/demo.sarif", &serde_json::to_string_pretty(&demo_linter_sarif()).unwrap());

    // Without --sarif the report on disk is ignored: the repo is still clean/PASS.
    let baseline_run = assess_with(&tmp, &AssessOptions::default());
    assert_eq!(baseline_run.verdict, "PASS");
    assert!(baseline_run.findings.is_empty());

    let a = assess_with(&tmp, &AssessOptions { run_commands: false, sarif_files: vec![sarif_path.clone()] });

    // pass / notApplicable results are not findings; everything else is, with stable rule ids.
    assert_eq!(
        rule_ids(&a),
        vec![
            "sarif.DemoLinter.empty-rule",
            "sarif.DemoLinter.no-console",
            "sarif.DemoLinter.no-eval",
            "sarif.DemoLinter.prefer-const",
        ],
        "pass/notApplicable must be skipped, ruleIndex resolved against driver.rules"
    );
    let find = |rule: &str| a.findings.iter().find(|f| f.rule_id == rule).unwrap_or_else(|| panic!("missing finding {}", rule));

    let err = find("sarif.DemoLinter.no-eval");
    assert_eq!(err.dimension, "external");
    assert_eq!(err.severity, "high");
    assert!(err.blocking, "SARIF level=error must block by default");
    assert_eq!(err.freshness, "new");
    assert_eq!(err.file.as_deref(), Some("src/app.js"), "./ should be normalized away");
    assert_eq!(err.line, Some(1));
    assert_eq!(err.title, "eval is forbidden");
    assert_eq!(err.message, "eval is forbidden");
    assert!(err.evidence.as_deref().unwrap_or("").contains("imported from"), "evidence: {:?}", err.evidence);
    assert!(err.evidence.as_deref().unwrap_or("").contains("no-eval"));
    assert!(err.remediation.is_some());

    let warn = find("sarif.DemoLinter.prefer-const");
    assert_eq!(warn.severity, "medium");
    assert!(!warn.blocking, "warning is advisory");
    assert_eq!(warn.file.as_deref(), Some("src/app.js"));
    assert_eq!(warn.line, Some(1));
    assert_eq!(warn.title, "prefer const over let");

    let note = find("sarif.DemoLinter.no-console");
    assert_eq!(note.severity, "low");
    assert!(!note.blocking);
    assert_eq!(note.line, None, "missing region must stay None, not become 0");

    let noloc = find("sarif.DemoLinter.empty-rule");
    assert_eq!(noloc.severity, "medium");
    assert!(!noloc.blocking);
    assert_eq!(noloc.file, None);
    assert_eq!(noloc.line, None);

    // No ID collisions even when two findings share the same rule.
    let ids: BTreeSet<&str> = a.findings.iter().map(|f| f.id.as_str()).collect();
    assert_eq!(ids.len(), a.findings.len(), "finding ids must be unique");

    // Counts / totals / verdict are recomputed from the combined finding list.
    assert_eq!(a.blocking_count, 1);
    assert_eq!(a.advisory_count, 3);
    assert_eq!(a.totals.findings, 4);
    assert_eq!(a.totals.new_findings, 4);
    assert_eq!(a.totals.existing_findings, 0);
    assert_eq!(a.verdict, "BLOCKED", "an unbaselined level=error SARIF result must yield BLOCKED");

    // Gate table + dimensions + unknowns + provenance surface the import.
    let g = a.gates.iter().find(|g| g.id == "sarif").expect("sarif gate row");
    assert_eq!(g.mode, "block");
    assert_eq!(g.status, "fail");
    assert_eq!((g.blocking, g.advisory), (1, 3));
    let ext = a.dimensions.iter().find(|d| d.id == "external").expect("external dimension row");
    assert_eq!(ext.status, "fail");
    assert!(ext.summary.contains("Imported 4 external SARIF result(s) from 1 file(s): 1 blocking, 3 advisory"), "summary: {}", ext.summary);
    assert!(a.unknowns.iter().any(|u| u.contains("4 external SARIF result(s) were imported from 1 file(s)")), "unknowns: {:?}", a.unknowns);
    assert_eq!(a.provenance.sarif_sources.len(), 1);
    assert!(a.provenance.sarif_sources[0].ends_with("demo.sarif"));

    // Passport lists the imported findings and records the source file.
    let passport = render_passport(&a);
    assert!(passport.contains("**sarif.DemoLinter.no-eval**"), "imported blocking finding missing from passport");
    assert!(passport.contains("External SARIF imported from:"), "passport should name SARIF sources");
    assert!(passport.contains("demo.sarif"));
    assert!(passport.contains("## Checks"), "Checks section should always exist");

    // A warning-only report does not block: advisory verdict.
    let gentle_path = root.join("reports/gentle.sarif");
    write_file(root, "reports/gentle.sarif", &serde_json::to_string_pretty(&warning_only_sarif()).unwrap());
    let gentle = assess_with(&tmp, &AssessOptions { run_commands: false, sarif_files: vec![gentle_path.clone()] });
    assert_eq!(rule_ids(&gentle), vec!["sarif.GentleTool.style/hint"]);
    assert_eq!(gentle.blocking_count, 0);
    assert_eq!(gentle.advisory_count, 1);
    assert_eq!(gentle.verdict, "PASS_WITH_ADVISORY", "warnings alone must not block");
    let gg = gentle.gates.iter().find(|g| g.id == "sarif").unwrap();
    assert_eq!(gg.status, "warn");
    assert_eq!((gg.blocking, gg.advisory), (0, 1));

    // Repeating the same file must not double the findings.
    let twice = assess_with(&tmp, &AssessOptions { run_commands: false, sarif_files: vec![sarif_path.clone(), sarif_path.clone()] });
    assert_eq!(twice.findings.len(), 4, "duplicate SARIF inputs are deduplicated by fingerprint");
    assert_eq!(twice.blocking_count, 1);
}

#[test]
fn sarif_findings_can_be_baselined_but_stay_visible_as_existing() {
    let tmp = clean_fixture("schemaVersion: \"0.2\"\ncommands: []\n");
    let root = tmp.path();
    let sarif_path = root.join("demo.sarif");
    write_file(root, "demo.sarif", &serde_json::to_string_pretty(&demo_linter_sarif()).unwrap());
    let options = AssessOptions { run_commands: false, sarif_files: vec![sarif_path.clone()] };

    let fresh = assess_with(&tmp, &options);
    assert_eq!(fresh.verdict, "BLOCKED");
    let fps: Vec<String> = fresh.findings.iter().map(|f| f.fingerprint.clone()).collect();
    write_baseline(root, &fps).unwrap();

    let cfg = load_config(root).unwrap();
    let analysis = analyze_repo(root, &cfg, None).unwrap();
    let baseline = autoatlas::assess::load_baseline(root).unwrap();
    let a = assess_repo_with_options(root, &analysis, &cfg, Some(&baseline), Some("2026-01-01T00:00:00Z".into()), &options).unwrap();

    assert_eq!(a.findings.len(), 4, "baselined SARIF findings stay visible");
    assert!(a.findings.iter().all(|f| f.freshness == "existing"), "all four fingerprints were frozen");
    assert_eq!(a.totals.existing_findings, 4);
    assert_eq!(a.totals.new_findings, 0);
    assert_eq!(a.blocking_count, 0, "existing SARIF errors do not block again");
    assert_eq!(a.advisory_count, 4);
    assert_eq!(a.verdict, "PASS_WITH_ADVISORY");
    let err = a.findings.iter().find(|f| f.rule_id == "sarif.DemoLinter.no-eval").unwrap();
    assert!(!err.blocking);
    assert_eq!(err.freshness, "existing");
    assert_eq!(err.severity, "high", "severity keeps describing the underlying result");

    // Determinism: re-importing produces the same fingerprints.
    let again = assess_with(&tmp, &options);
    let fps_again: Vec<String> = again.findings.iter().map(|f| f.fingerprint.clone()).collect();
    assert_eq!(fps, fps_again, "SARIF fingerprints must be stable across runs");
}

#[test]
fn sarif_invocation_failure_blocks_and_malformed_documents_are_rejected() {
    let tmp = clean_fixture("schemaVersion: \"0.2\"\ncommands: []\n");
    let root = tmp.path();

    // A crashed analyzer that reports executionSuccessful=false (with zero results) must not pass silently.
    let broken = json!({
        "version": "2.1.0",
        "runs": [{
            "tool": {"driver": {"name": "BrokenTool"}},
            "invocations": [{
                "executionSuccessful": false,
                "toolExecutionNotifications": [{"message": {"text": "config file could not be parsed"}}]
            }],
            "results": []
        }]
    });
    write_file(root, "broken.sarif", &serde_json::to_string_pretty(&broken).unwrap());
    let a = assess_with(&tmp, &AssessOptions { run_commands: false, sarif_files: vec![root.join("broken.sarif")] });
    assert_eq!(rule_ids(&a), vec!["sarif.BrokenTool.invocation"]);
    let f = &a.findings[0];
    assert_eq!(f.severity, "high");
    assert!(f.blocking);
    assert_eq!(f.dimension, "external");
    assert!(f.message.contains("executionSuccessful=false"), "message: {}", f.message);
    assert!(f.message.contains("config file could not be parsed"), "message should carry tool notifications: {}", f.message);
    assert_eq!(a.blocking_count, 1);
    assert_eq!(a.verdict, "BLOCKED");

    // A successful invocation adds nothing.
    let ok_invocation = json!({
        "version": "2.1.0",
        "runs": [{"tool": {"driver": {"name": "BrokenTool"}}, "invocations": [{"executionSuccessful": true}], "results": []}]
    });
    assert!(quality::import_sarif_value(&ok_invocation, "ok.sarif").unwrap().is_empty());

    // Wrong SARIF version.
    let wrong_version = json!({"version": "1.0.0", "runs": []});
    let err = quality::import_sarif_value(&wrong_version, "wrong.sarif").unwrap_err();
    assert!(format!("{:#}", err).contains("unsupported SARIF version 1.0.0"), "unexpected error: {:#}", err);

    // Missing runs.
    let no_runs = json!({"version": "2.1.0"});
    let err = quality::import_sarif_value(&no_runs, "empty.sarif").unwrap_err();
    assert!(format!("{:#}", err).contains("no `runs` array"), "unexpected error: {:#}", err);

    // Malformed JSON / missing file through the public file importer.
    write_file(root, "not-json.sarif", "{ this is not json");
    let err = quality::import_sarif_file(&root.join("not-json.sarif")).unwrap_err();
    assert!(format!("{:#}", err).contains("parse SARIF JSON"), "unexpected error: {:#}", err);
    let err = quality::import_sarif_file(&root.join("does-not-exist.sarif")).unwrap_err();
    assert!(format!("{:#}", err).contains("read SARIF file"), "unexpected error: {:#}", err);

    // The assessment entry point propagates the error instead of silently ignoring a bad --sarif.
    write_file(root, "wrong.sarif", r#"{"version":"1.0.0","runs":[]}"#);
    let err = assess_repo_with_options(
        root,
        &analyze_repo(root, &load_config(root).unwrap(), None).unwrap(),
        &load_config(root).unwrap(),
        None,
        None,
        &AssessOptions { run_commands: false, sarif_files: vec![root.join("wrong.sarif")] },
    );
    assert!(err.is_err());
}

// ---------------------------------------------------------------------------
// CLI: atlas assess / atlas gate / atlas baseline set
// ---------------------------------------------------------------------------

#[test]
fn cli_assess_and_gate_flags_default_off_and_report_correct_exit_codes() {
    let tmp = clean_fixture("schemaVersion: \"0.2\"\ncommands: []\n");
    let root = tmp.path();

    // --- without --run-commands the configured marker command must NOT run ---
    write_file(
        root,
        ".autoatlas/quality.yaml",
        r#"schemaVersion: "0.2"
commands:
  - id: marker
    command: "node -e \"require('fs').writeFileSync('ran.txt','yes')\""
    timeoutSecs: 30
    required: true
"#,
    );
    let out = atlas(root, &["assess", ".", "--json"]);
    assert!(out.status.success(), "assess --json failed: {}", String::from_utf8_lossy(&out.stderr));
    let j = parse_json(&out);
    assert_eq!(j["verdict"], "PASS");
    assert_eq!(j["executedChecks"].as_array().unwrap().len(), 0);
    assert!(!root.join("ran.txt").exists(), "assess without --run-commands must not execute commands");
    let out = atlas(root, &["gate", ".", "--quiet"]);
    assert_eq!(out.status.code(), Some(0), "gate without --run-commands must not execute the marker");
    assert!(!root.join("ran.txt").exists());

    // --- with --run-commands the marker runs and passes ---
    let out = atlas(root, &["assess", ".", "--json", "--run-commands"]);
    assert!(out.status.success(), "assess --run-commands failed: {}", String::from_utf8_lossy(&out.stderr));
    let j = parse_json(&out);
    assert_eq!(j["verdict"], "PASS");
    let checks = j["executedChecks"].as_array().unwrap();
    assert_eq!(checks.len(), 1);
    assert_eq!(checks[0]["id"], "marker");
    assert_eq!(checks[0]["status"], "pass");
    assert_eq!(checks[0]["exitCode"], 0);
    assert!(checks[0]["durationMs"].is_number());
    assert_eq!(checks[0]["required"], true);
    assert_eq!(checks[0]["dimension"], "correctness");
    assert!(root.join("ran.txt").exists(), "assess --run-commands should execute the marker");
    let passport = fs::read_to_string(root.join(".autoatlas/passport.md")).unwrap();
    assert!(passport.contains("## Checks"), "passport should show the Checks table");
    assert!(passport.contains("| marker |"), "passport Checks table should list the executed check");
    let out = atlas(root, &["gate", ".", "--quiet", "--run-commands"]);
    assert_eq!(out.status.code(), Some(0), "passing required command should let the gate pass");

    // --- a required failing command blocks: gate exit 1, assess verdict BLOCKED ---
    write_file(
        root,
        ".autoatlas/quality.yaml",
        r#"schemaVersion: "0.2"
commands:
  - id: failing-check
    command: "node -e \"console.error('cli boom');process.exit(7)\""
    timeoutSecs: 30
    required: true
    dimension: correctness
"#,
    );
    let out = atlas(root, &["gate", ".", "--quiet", "--run-commands"]);
    assert_eq!(out.status.code(), Some(1), "required command failure must exit 1");
    let out = atlas(root, &["gate", ".", "--quiet"]);
    assert_eq!(out.status.code(), Some(0), "without the flag the failing command is not executed and the clean repo passes");
    let out = atlas(root, &["assess", ".", "--json", "--run-commands"]);
    assert!(out.status.success(), "assess should still succeed as a command even when verdict is BLOCKED");
    let j = parse_json(&out);
    assert_eq!(j["verdict"], "BLOCKED");
    assert_eq!(j["blockingCount"], 1);
    assert_eq!(j["advisoryCount"], 0);
    assert_eq!(j["totals"]["findings"], 1);
    assert_eq!(j["executedChecks"][0]["status"], "fail");
    assert_eq!(j["executedChecks"][0]["exitCode"], 7);
    assert!(j["executedChecks"][0]["outputTail"].as_str().unwrap().contains("cli boom"));
    assert_eq!(j["findings"][0]["ruleId"], "command.failing-check");
    assert_eq!(j["findings"][0]["severity"], "high");
    assert_eq!(j["findings"][0]["blocking"], true);
    assert_eq!(j["findings"][0]["freshness"], "new");
    let g = j["gates"].as_array().unwrap().iter().find(|g| g["id"] == "commands").unwrap();
    assert_eq!(g["status"], "fail");
    assert_eq!(g["blocking"], 1);

    // Text mode mentions the check outcome too.
    let out = atlas(root, &["assess", ".", "--run-commands"]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("check failing-check: fail"), "text output should list the check: {}", text);

    // --- an optional-only failing config: gate exits 0 with PASS_WITH_ADVISORY ---
    write_file(
        root,
        ".autoatlas/quality.yaml",
        r#"schemaVersion: "0.2"
commands:
  - id: optional-check
    command: "node -e \"process.exit(2)\""
    timeoutSecs: 30
    required: false
    dimension: test-strength
"#,
    );
    let out = atlas(root, &["gate", ".", "--quiet", "--run-commands"]);
    assert_eq!(out.status.code(), Some(0), "optional-only failures must not block the gate");
    let out = atlas(root, &["gate", ".", "--run-commands"]);
    assert!(String::from_utf8_lossy(&out.stdout).contains("PASS_WITH_ADVISORY"));

    // --- static findings + optional command findings still compose correctly ---
    // (the clean fixture has none, so just assert the counts through --json)
    let j = parse_json(&atlas(root, &["assess", ".", "--json", "--run-commands"]));
    assert_eq!(j["verdict"], "PASS_WITH_ADVISORY");
    assert_eq!(j["blockingCount"], 0);
    assert_eq!(j["advisoryCount"], 1);
}

#[test]
fn cli_sarif_flag_is_repeatable_and_can_be_baselined() {
    let tmp = clean_fixture("schemaVersion: \"0.2\"\ncommands: []\n");
    let root = tmp.path();

    // Two reports: one error, one warning.
    let alpha = json!({
        "version": "2.1.0",
        "runs": [{
            "tool": {"driver": {"name": "ToolA"}},
            "results": [{
                "ruleId": "alpha",
                "level": "error",
                "message": {"text": "alpha exploded"},
                "locations": [{"physicalLocation": {"artifactLocation": {"uri": "src/app.js"}, "region": {"startLine": 1}}}]
            }]
        }]
    });
    let beta = json!({
        "version": "2.1.0",
        "runs": [{
            "tool": {"driver": {"name": "ToolB"}},
            "results": [{
                "ruleId": "beta",
                "level": "warning",
                "message": {"text": "beta hint"},
                "locations": [{"physicalLocation": {"artifactLocation": {"uri": "src/app.js"}, "region": {"startLine": 1}}}]
            }]
        }]
    });
    write_file(root, "alpha.sarif", &serde_json::to_string_pretty(&alpha).unwrap());
    write_file(root, "beta.sarif", &serde_json::to_string_pretty(&beta).unwrap());

    // Without --sarif the repo is clean and gates pass.
    assert_eq!(atlas(root, &["gate", ".", "--quiet"]).status.code(), Some(0));

    // Repeated --sarif accumulates findings from every report.
    let out = atlas(root, &["assess", ".", "--json", "--sarif", "alpha.sarif", "--sarif", "beta.sarif"]);
    assert!(out.status.success(), "assess --sarif failed: {}", String::from_utf8_lossy(&out.stderr));
    let j = parse_json(&out);
    assert_eq!(j["verdict"], "BLOCKED");
    assert_eq!(j["blockingCount"], 1);
    assert_eq!(j["advisoryCount"], 1);
    let mut rules: Vec<&str> = j["findings"].as_array().unwrap().iter().filter_map(|f| f["ruleId"].as_str()).collect();
    rules.sort();
    assert_eq!(rules, vec!["sarif.ToolA.alpha", "sarif.ToolB.beta"]);
    let alpha_finding = j["findings"].as_array().unwrap().iter().find(|f| f["ruleId"] == "sarif.ToolA.alpha").unwrap();
    assert_eq!(alpha_finding["dimension"], "external");
    assert_eq!(alpha_finding["severity"], "high");
    assert_eq!(alpha_finding["blocking"], true);
    assert_eq!(alpha_finding["file"], "src/app.js");
    assert_eq!(alpha_finding["line"], 1);
    assert_eq!(j["provenance"]["sarifSources"].as_array().unwrap().len(), 2);
    let g = j["gates"].as_array().unwrap().iter().find(|g| g["id"] == "sarif").unwrap();
    assert_eq!(g["status"], "fail");
    assert_eq!(g["blocking"], 1);
    assert_eq!(g["advisory"], 1);

    // Gate exit codes: error report -> 1, warning-only report -> 0.
    assert_eq!(atlas(root, &["gate", ".", "--quiet", "--sarif", "alpha.sarif"]).status.code(), Some(1));
    let warn_out = atlas(root, &["gate", ".", "--quiet", "--sarif", "beta.sarif"]);
    assert_eq!(warn_out.status.code(), Some(0), "warning-only SARIF must not block");
    assert!(warn_out.stdout.is_empty(), "--quiet gate should print nothing on success, got: {}", String::from_utf8_lossy(&warn_out.stdout));

    // Baseline set can freeze SARIF fingerprints; existing errors then stop blocking.
    let out = atlas(root, &["baseline", "set", ".", "--sarif", "alpha.sarif"]);
    assert!(out.status.success(), "baseline set --sarif failed: {}", String::from_utf8_lossy(&out.stderr));
    let baseline: Value = serde_json::from_str(&fs::read_to_string(root.join(".autoatlas/baseline.json")).unwrap()).unwrap();
    assert_eq!(baseline["fingerprints"].as_array().unwrap().len(), 1, "only the SARIF finding should be frozen");
    let after = atlas(root, &["assess", ".", "--json", "--sarif", "alpha.sarif"]);
    let j = parse_json(&after);
    assert_eq!(j["verdict"], "PASS_WITH_ADVISORY");
    assert_eq!(j["blockingCount"], 0);
    assert_eq!(j["advisoryCount"], 1);
    assert_eq!(j["findings"][0]["freshness"], "existing");
    assert_eq!(j["findings"][0]["blocking"], false);
    assert_eq!(atlas(root, &["gate", ".", "--quiet", "--sarif", "alpha.sarif"]).status.code(), Some(0));

    // A required command failure is still blocking even with that baseline in place.
    write_file(
        root,
        ".autoatlas/quality.yaml",
        r#"schemaVersion: "0.2"
commands:
  - id: red
    command: "node -e \"process.exit(3)\""
    timeoutSecs: 30
    required: true
"#,
    );
    let out = atlas(root, &["gate", ".", "--quiet", "--run-commands", "--sarif", "alpha.sarif"]);
    assert_eq!(out.status.code(), Some(1), "command failures are never suppressed by the baseline");

    // Missing / malformed SARIF is a tool error (exit code 2), not a silent pass.
    let out = atlas(root, &["assess", ".", "--sarif", "missing.sarif"]);
    assert_eq!(out.status.code(), Some(2), "missing SARIF file must be a hard error");
    assert!(String::from_utf8_lossy(&out.stderr).contains("SARIF"), "stderr should mention SARIF: {}", String::from_utf8_lossy(&out.stderr));
    write_file(root, "bad-version.sarif", r#"{"version":"1.0.0","runs":[]}"#);
    let out = atlas(root, &["gate", ".", "--quiet", "--sarif", "bad-version.sarif"]);
    assert_eq!(out.status.code(), Some(2), "unsupported SARIF version must be a hard error");
    assert!(String::from_utf8_lossy(&out.stderr).contains("unsupported SARIF version"));
}
