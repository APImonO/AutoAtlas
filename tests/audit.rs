//! Contract tests for `atlas audit` (plan.md T0-1) and the compatibility
//! guard rails for the pre-existing `gate` / `assess` commands (plan.md T0-5).
//!
//! Everything runs against throw-away fixtures or a temp copy of
//! `examples/polyglot-demo`, so the checked-in example and its `.autoatlas/`
//! artifacts are never modified by the test suite.
//!
//! Contract under test
//! -------------------
//! * `atlas audit [PATH] [--json]` is a compact, read-only *presentation* of the
//!   same static assessment `atlas gate` performs (reuses `do_assess`):
//!   no commands are executed, no SARIF is imported, existing baseline is
//!   respected, the usual `.autoatlas/` artifacts are written.
//! * Exit codes mirror `gate`: 0 = PASS / PASS_WITH_ADVISORY,
//!   1 = BLOCKED / UNKNOWN, 2 = usage / execution error.
//! * `--json` emits exactly one compact `autoatlas.audit` object on stdout.
//! * Nothing about the legacy `gate` / `assess` CLI changed.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use autoatlas::analyze::analyze_repo;
use autoatlas::assess::{assess_repo_with_options, AssessOptions};
use autoatlas::audit::{gate_exit_code, AuditSummary};
use autoatlas::config::load_config;
use serde_json::Value;

const CLEAN_JS: &str = "export function add(a, b) { return a + b; }\n";
const CYCLE_A_JS: &str = "import { b } from './b.js';\nexport function a() { return b(); }\n";
const CYCLE_B_JS: &str = "import { a } from './a.js';\nexport function b() { return a(); }\n";

/// A required external command that fails with exit 3 (same pattern as the
/// existing tests/quality.rs, tests/gate_truth.rs harnesses).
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

fn write_file(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, content).unwrap();
}

fn atlas(cwd: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_atlas"))
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("run atlas binary")
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).to_string()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).to_string()
}

fn parse_stdout_json(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "stdout was not JSON: {e}\n--- stdout ---\n{}\n--- stderr ---\n{}",
            stdout(out),
            stderr(out)
        )
    })
}

fn clean_repo() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    write_file(tmp.path(), "src/app.js", CLEAN_JS);
    tmp
}

fn cycle_repo() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    write_file(tmp.path(), "src/a.js", CYCLE_A_JS);
    write_file(tmp.path(), "src/b.js", CYCLE_B_JS);
    tmp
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

/// Temp copy of the checked-in example, so running the CLI cannot mutate the
/// repository's own `examples/polyglot-demo/.autoatlas/` files.
fn demo_copy() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("polyglot-demo");
    copy_dir_all(&example_dir(), &root);
    (tmp, root)
}

fn read_assessment(root: &Path) -> Value {
    let p = root.join(".autoatlas").join("assessment.json");
    serde_json::from_str(&fs::read_to_string(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()))).unwrap()
}

const AUDIT_KEYS: [&str; 10] = [
    "schemaVersion",
    "kind",
    "repoName",
    "verdict",
    "blocking",
    "advisory",
    "cycles",
    "boundaryViolations",
    "unresolvedImports",
    "languages",
];

// ---------------------------------------------------------------------------
// T0-1: `atlas audit` one-command summary
// ---------------------------------------------------------------------------

#[test]
fn audit_help_documents_the_new_commands_and_keeps_every_old_one() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let out = atlas(manifest, &["--help"]);
    assert!(out.status.success(), "`atlas --help` must succeed");
    let help = stdout(&out);
    for cmd in [
        "audit", "badge", "gate", "assess", "analyze", "init", "rewrite", "prompt", "fix-prompt", "link", "studio", "mcp",
        "baseline", "version",
    ] {
        assert!(help.contains(cmd), "`atlas --help` should still list `{cmd}`:\n{help}");
    }

    let audit_help = atlas(manifest, &["audit", "--help"]);
    assert!(audit_help.status.success());
    let ah = stdout(&audit_help);
    assert!(ah.contains("[PATH]"), "audit usage should show optional [PATH]:\n{ah}");
    assert!(ah.contains("--json"), "audit should document --json:\n{ah}");

    let badge_help = atlas(manifest, &["badge", "--help"]);
    assert!(badge_help.status.success());
    let bh = stdout(&badge_help);
    for needle in ["[PATH]", "--out <FILE>", "--from-json <FILE|->"] {
        assert!(bh.contains(needle), "badge help should document `{needle}`:\n{bh}");
    }
}

#[test]
fn clean_repo_audit_is_a_compact_pass_with_exit_zero() {
    let tmp = clean_repo();
    let out = atlas(tmp.path(), &["audit"]); // default PATH = "."
    assert_eq!(out.status.code(), Some(0), "clean repo must exit 0; stderr={}", stderr(&out));
    let text = stdout(&out);
    assert_eq!(text.lines().count(), 3, "audit summary must be compact (3 lines):\n{text}");
    assert!(text.starts_with("AutoAtlas Audit \u{2014} "), "header line:\n{text}");
    assert!(text.contains("\nVerdict: PASS\n"), "clean repo must report PASS:\n{text}");
    assert!(
        text.contains("blocking: 0  advisory: 0  cycles: 0  boundary: 0  unresolved: 0  languages: 1"),
        "all counters must be present on one line:\n{text}"
    );
    assert_eq!(stderr(&out), "", "successful audit must not write to stderr");

    // Reusing do_assess means the usual artifacts are written, just like gate/assess.
    for rel in [".autoatlas/assessment.json", ".autoatlas/passport.md"] {
        assert!(tmp.path().join(rel).is_file(), "audit should write {rel}");
    }
    let assessment = read_assessment(tmp.path());
    assert_eq!(assessment["verdict"], "PASS");
    assert_eq!(assessment["blockingCount"], 0);

    let json_out = atlas(tmp.path(), &["audit", "--json"]);
    assert_eq!(json_out.status.code(), Some(0));
    let v = parse_stdout_json(&json_out);
    assert_eq!(v.as_object().unwrap().len(), AUDIT_KEYS.len(), "compact JSON must not grow extra fields: {v}");
    for key in AUDIT_KEYS {
        assert!(v.get(key).is_some(), "audit --json is missing `{key}`: {v}");
    }
    assert_eq!(v["schemaVersion"], "1");
    assert_eq!(v["kind"], "autoatlas.audit");
    assert_eq!(v["verdict"], "PASS");
    assert_eq!(v["blocking"], 0);
    assert_eq!(v["advisory"], 0);
    assert_eq!(v["cycles"], 0);
    assert_eq!(v["boundaryViolations"], 0);
    assert_eq!(v["unresolvedImports"], 0);
    assert_eq!(v["languages"], 1);
    assert!(v["repoName"].as_str().map(|s| !s.is_empty()).unwrap_or(false));
    assert_eq!(stdout(&json_out).lines().count(), 1, "--json prints exactly one JSON line");
}

#[test]
fn polyglot_demo_copy_reports_blocked_with_exit_one() {
    let (tmp, root) = demo_copy();
    let root_s = root.to_str().unwrap();

    let out = atlas(tmp.path(), &["audit", root_s]);
    assert_eq!(out.status.code(), Some(1), "BLOCKED demo must exit 1; stderr={}", stderr(&out));
    let text = stdout(&out);
    assert!(text.contains("Verdict: BLOCKED"), "expected BLOCKED:\n{text}");
    assert!(
        text.contains("blocking: 8  advisory: 1  cycles: 4  boundary: 4  unresolved: 0  languages: 4"),
        "demo summary counters changed:\n{text}"
    );

    let json_out = atlas(tmp.path(), &["audit", root_s, "--json"]);
    assert_eq!(json_out.status.code(), Some(1), "--json keeps the gate exit contract (BLOCKED -> 1)");
    let v = parse_stdout_json(&json_out);
    assert_eq!(v["schemaVersion"], "1");
    assert_eq!(v["kind"], "autoatlas.audit");
    assert_eq!(v["repoName"], "polyglot-demo");
    assert_eq!(v["verdict"], "BLOCKED");
    assert_eq!(v["blocking"], 8);
    assert_eq!(v["advisory"], 1);
    assert_eq!(v["cycles"], 4);
    assert_eq!(v["boundaryViolations"], 4);
    assert_eq!(v["unresolvedImports"], 0);
    assert_eq!(v["languages"], 4);
    assert_eq!(v.as_object().unwrap().len(), AUDIT_KEYS.len());
}

#[test]
fn audit_json_is_byte_stable_and_carries_no_clock_or_absolute_path() {
    let tmp = cycle_repo();
    let root_s = tmp.path().to_str().unwrap();

    let first = atlas(tmp.path(), &["audit", root_s, "--json"]);
    let second = atlas(tmp.path(), &["audit", root_s, "--json"]);
    assert_eq!(first.status.code(), Some(1));
    assert_eq!(second.status.code(), Some(1));
    assert_eq!(first.stdout, second.stdout, "same repo state -> identical audit --json bytes");
    let v = parse_stdout_json(&first);
    assert!(v.get("generatedAt").is_none(), "compact JSON must not carry a clock: {v}");
    let raw = stdout(&first);
    assert!(!raw.contains(root_s), "compact JSON must not leak an absolute path: {raw}");
    assert_eq!(v["verdict"], "BLOCKED");
    assert_eq!(v["blocking"], 1);
    assert_eq!(v["cycles"], 1);
    assert_eq!(v["languages"], 1);

    // The human summary is stable as well.
    let a = atlas(tmp.path(), &["audit", root_s]);
    let b = atlas(tmp.path(), &["audit", root_s]);
    assert_eq!(a.stdout, b.stdout);
}

#[test]
fn audit_summary_projects_every_assessment_counter() {
    let tmp = cycle_repo();
    let root = tmp.path();
    let cfg = load_config(root).unwrap();
    let analysis = analyze_repo(root, &cfg, None).unwrap();
    let options = AssessOptions::default();
    let assessment = assess_repo_with_options(
        root,
        &analysis,
        &cfg,
        None,
        Some("2026-01-01T00:00:00Z".into()),
        &options,
    )
    .unwrap();

    let summary = AuditSummary::from_assessment(&assessment);
    assert_eq!(summary.verdict, assessment.verdict);
    assert_eq!(summary.blocking, assessment.blocking_count);
    assert_eq!(summary.advisory, assessment.advisory_count);
    assert_eq!(summary.cycles, assessment.metrics.cycles);
    assert_eq!(summary.boundary_violations, assessment.metrics.boundary_violations);
    assert_eq!(summary.unresolved_imports, assessment.metrics.unresolved_imports);
    assert_eq!(summary.languages, assessment.metrics.languages);
    assert_eq!(summary.repo_name, assessment.repo_name);

    // JSON round-trip and key names (camelCase, stable schema).
    let json = summary.to_json();
    let v: Value = serde_json::from_str(&json).unwrap();
    assert_eq!(v["verdict"], "BLOCKED");
    assert_eq!(v["blocking"], assessment.blocking_count);
    assert_eq!(v["boundaryViolations"], assessment.metrics.boundary_violations);
    assert_eq!(v["unresolvedImports"], assessment.metrics.unresolved_imports);
    let back: AuditSummary = serde_json::from_value(v).unwrap();
    assert_eq!(back, summary, "AuditSummary JSON must round-trip");

    // Text rendering carries every counter on the documented lines.
    let rendered = summary.render_text();
    let lines: Vec<&str> = rendered.lines().map(|l| l.trim_end()).collect();
    // `.lines()` already drops the trailing newline; the Vec is exactly 3 lines.
    assert_eq!(lines.len(), 3, "render_text should be 3 lines: {lines:?}");
    assert_eq!(lines[0], format!("AutoAtlas Audit \u{2014} {}", assessment.repo_name));
    assert_eq!(lines[1], "Verdict: BLOCKED");
    assert_eq!(
        lines[2],
        format!(
            "blocking: {}  advisory: {}  cycles: {}  boundary: {}  unresolved: {}  languages: {}",
            assessment.blocking_count,
            assessment.advisory_count,
            assessment.metrics.cycles,
            assessment.metrics.boundary_violations,
            assessment.metrics.unresolved_imports,
            assessment.metrics.languages
        )
    );
    assert_eq!(summary.exit_code(), 1);
    assert_eq!(gate_exit_code(&assessment.verdict), 1);
}

// ---------------------------------------------------------------------------
// T0-5: compatibility guard rails (old gate / assess contracts stay intact)
// ---------------------------------------------------------------------------

fn assert_audit_matches_gate(tmp: &tempfile::TempDir, expected_code: i32, expected_verdict: &str) {
    let root = tmp.path().to_str().unwrap();
    let gate = atlas(tmp.path(), &["gate", root, "--quiet"]);
    let audit = atlas(tmp.path(), &["audit", root, "--json"]);
    assert_eq!(
        gate.status.code(),
        Some(expected_code),
        "legacy gate exit code changed for {expected_verdict}; stdout={} stderr={}",
        stdout(&gate),
        stderr(&gate)
    );
    assert_eq!(
        audit.status.code(),
        gate.status.code(),
        "audit must mirror gate's exit code for {expected_verdict}"
    );
    assert_eq!(stdout(&gate), "", "`gate --quiet` must stay silent");
    let v = parse_stdout_json(&audit);
    assert_eq!(v["verdict"], expected_verdict);
    let assessment = read_assessment(tmp.path());
    assert_eq!(assessment["verdict"], expected_verdict, "assessment.json verdict must agree");
    assert_eq!(assessment["blockingCount"], v["blocking"], "blocking count must agree with assessment.json");
    assert_eq!(assessment["advisoryCount"], v["advisory"]);
}

#[test]
fn audit_exit_codes_match_gate_for_pass_blocked_and_unknown() {
    assert_audit_matches_gate(&clean_repo(), 0, "PASS");
    assert_audit_matches_gate(&cycle_repo(), 1, "BLOCKED");
    // No source files -> UNKNOWN -> fail closed (exit 1) for both commands.
    assert_audit_matches_gate(&tempfile::tempdir().unwrap(), 1, "UNKNOWN");
}

#[test]
fn audit_never_executes_configured_commands_but_gate_run_commands_still_blocks() {
    let tmp = clean_repo();
    write_file(tmp.path(), ".autoatlas/quality.yaml", FAILING_COMMAND_YAML);
    let root = tmp.path().to_str().unwrap();

    // Zero-config audit = static only, exactly like a plain `gate` run.
    let audit = atlas(tmp.path(), &["audit", root, "--json"]);
    assert_eq!(audit.status.code(), Some(0), "audit must not run commands: {}", stderr(&audit));
    let v = parse_stdout_json(&audit);
    assert_eq!(v["verdict"], "PASS");
    assert_eq!(v["blocking"], 0);
    let assessment = read_assessment(tmp.path());
    assert_eq!(assessment["executedChecks"].as_array().unwrap().len(), 0, "audit must not execute commands");
    assert_eq!(assessment["verdict"], "PASS");

    let gate_default = atlas(tmp.path(), &["gate", root, "--quiet"]);
    assert_eq!(gate_default.status.code(), Some(0), "plain gate stays static-only");
    assert_eq!(stdout(&gate_default), "");

    // The opt-in gate behaviour is untouched: --run-commands still fails closed.
    let gate_opt_in = atlas(tmp.path(), &["gate", root, "--quiet", "--run-commands"]);
    assert_eq!(
        gate_opt_in.status.code(),
        Some(1),
        "gate --run-commands must still block on the failing required command: {}",
        stderr(&gate_opt_in)
    );

    // `audit` still does not opt in, even after the command gate was run.
    let audit_again = atlas(tmp.path(), &["audit", root, "--json"]);
    assert_eq!(audit_again.status.code(), Some(0));
    assert_eq!(parse_stdout_json(&audit_again)["verdict"], "PASS");
    assert_eq!(read_assessment(tmp.path())["executedChecks"].as_array().unwrap().len(), 0);
}

#[test]
fn audit_respects_an_existing_baseline_just_like_gate() {
    let tmp = cycle_repo();
    let root = tmp.path().to_str().unwrap();

    let before = atlas(tmp.path(), &["audit", root, "--json"]);
    assert_eq!(before.status.code(), Some(1));
    assert_eq!(parse_stdout_json(&before)["verdict"], "BLOCKED");

    let freeze = atlas(tmp.path(), &["baseline", "set", root]);
    assert_eq!(freeze.status.code(), Some(0), "baseline set failed: {}", stderr(&freeze));
    assert!(tmp.path().join(".autoatlas").join("baseline.json").is_file());

    let after = atlas(tmp.path(), &["audit", root, "--json"]);
    assert_eq!(after.status.code(), Some(0), "baselined findings must no longer block");
    let v = parse_stdout_json(&after);
    assert_eq!(v["verdict"], "PASS_WITH_ADVISORY");
    assert_eq!(v["blocking"], 0);
    assert_eq!(v["advisory"], 1);
    assert_eq!(v["cycles"], 1, "metrics still describe the repository; only the blocking verdict changes");
    let gate = atlas(tmp.path(), &["gate", root, "--quiet"]);
    assert_eq!(gate.status.code(), Some(0), "gate and audit agree on the baselined repo");
}

#[test]
fn audit_errors_use_exit_two_with_stderr_and_no_stdout() {
    // A malformed config is a genuine runtime error: exit 2 (same as gate), quiet stdout.
    let tmp = clean_repo();
    write_file(tmp.path(), ".autoatlas/quality.yaml", "schemaVersion: [unterminated\n");
    let root = tmp.path().to_str().unwrap();

    let audit = atlas(tmp.path(), &["audit", root]);
    assert_eq!(audit.status.code(), Some(2), "config/runtime errors must exit 2");
    assert_eq!(stdout(&audit), "", "an errored audit must not emit a summary on stdout");
    let err = stderr(&audit);
    assert!(err.starts_with("error:"), "errors go to stderr as `error: ...`: {err}");
    assert!(err.contains("quality.yaml"), "stderr should name the offending config: {err}");

    // Legacy gate reports the same failure class.
    let gate = atlas(tmp.path(), &["gate", root, "--quiet"]);
    assert_eq!(gate.status.code(), Some(2));

    // Clap usage errors are exit 2 as well and write nothing to stdout.
    let bogus = atlas(tmp.path(), &["audit", root, "--definitely-not-a-flag"]);
    assert_eq!(bogus.status.code(), Some(2));
    assert_eq!(stdout(&bogus), "");
    assert!(stderr(&bogus).contains("--definitely-not-a-flag"), "usage error should name the flag: {}", stderr(&bogus));
}

#[test]
fn legacy_assess_json_schema_and_gate_human_output_are_unchanged() {
    let tmp = clean_repo();
    let root = tmp.path().to_str().unwrap();

    // --- assess --json still emits the full, old Assessment document ---
    let assess = atlas(tmp.path(), &["assess", root, "--json"]);
    assert_eq!(assess.status.code(), Some(0), "assess failed: {}", stderr(&assess));
    let a = parse_stdout_json(&assess);
    for key in [
        "schemaVersion",
        "generatedAt",
        "repoName",
        "commit",
        "verdict",
        "blockingCount",
        "advisoryCount",
        "totals",
        "gates",
        "dimensions",
        "metrics",
        "findings",
        "executedChecks",
        "verification",
        "unknowns",
        "provenance",
    ] {
        assert!(a.get(key).is_some(), "legacy Assessment JSON field `{key}` disappeared: {a}");
    }
    assert_eq!(a["verdict"], "PASS");
    assert_eq!(a["blockingCount"], 0);
    assert_eq!(a["advisoryCount"], 0);
    let gate_ids: Vec<&str> = a["gates"].as_array().unwrap().iter().map(|g| g["id"].as_str().unwrap()).collect();
    assert_eq!(
        gate_ids,
        ["cycles", "boundary", "unresolvedImport", "largeFile", "secret", "moduleWithoutTests"],
        "classic six-gate table (and its order) must stay unchanged"
    );
    assert!(a["generatedAt"].is_string(), "legacy assess keeps its generatedAt clock");
    assert!(a.get("blocking").is_none(), "legacy assess does not gain the compact audit fields");

    // The verdict the legacy assess reports is the one audit projects.
    let audit = atlas(tmp.path(), &["audit", root, "--json"]);
    let v = parse_stdout_json(&audit);
    assert_eq!(v["verdict"], a["verdict"]);
    assert_eq!(v["blocking"], a["blockingCount"]);
    assert_eq!(v["advisory"], a["advisoryCount"]);

    // Human assess output keeps its old headline/verdict lines.
    let assess_text = atlas(tmp.path(), &["assess", root]);
    assert_eq!(assess_text.status.code(), Some(0));
    let at = stdout(&assess_text);
    assert!(at.contains("AutoAtlas Assess"), "assess headline changed:\n{at}");
    assert!(at.contains("Verdict: PASS"), "assess verdict line changed:\n{at}");
    assert!(at.contains("gates:"), "assess gate line changed:\n{at}");

    // --- gate human output (non-quiet) still prints the verdict; blocked stays exit 1 ---
    let cyc = cycle_repo();
    let cyc_root = cyc.path().to_str().unwrap();
    let gate = atlas(cyc.path(), &["gate", cyc_root]);
    assert_eq!(gate.status.code(), Some(1));
    let gt = stdout(&gate);
    assert!(gt.contains("AutoAtlas Gate"), "gate headline changed:\n{gt}");
    assert!(gt.contains("Verdict: BLOCKED"), "gate verdict line changed:\n{gt}");
    assert!(stderr(&gate).is_empty() || !stderr(&gate).to_lowercase().contains("panic"));

    // `assess` exit code contract is untouched (it exits 0 even for BLOCKED, as before).
    let assess_blocked = atlas(cyc.path(), &["assess", cyc_root, "--json"]);
    assert_eq!(assess_blocked.status.code(), Some(0), "legacy `assess` must keep exiting 0");
    assert_eq!(parse_stdout_json(&assess_blocked)["verdict"], "BLOCKED");

    // --- version / baseline status still behave as before ---
    let version = atlas(tmp.path(), &["version"]);
    assert!(version.status.success());
    assert!(stdout(&version).starts_with("autoatlas "), "version output changed: {}", stdout(&version));
    let baseline = atlas(tmp.path(), &["baseline", "status", root]);
    assert!(baseline.status.success());
    assert!(stdout(&baseline).starts_with("No baseline"), "baseline status output changed: {}", stdout(&baseline));
}
