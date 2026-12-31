//! R3a gate truth: `verification.strict` and `Assessment.verification` coverage.
//!
//! Legacy (`strict: false`, the default) keeps the old verdict rules. Strict
//! mode makes missing required-command evidence an `UNKNOWN` verdict instead of
//! a silent `PASS`, while blocking findings always win (`BLOCKED`).
//!
//! Commands use `node -e ...` against throw-away fixtures so the tests are
//! hermetic and mirror the existing `tests/quality.rs` harness.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use autoatlas::analyze::analyze_repo;
use autoatlas::assess::{assess_repo_with_options, render_passport, AssessOptions};
use autoatlas::config::{config_template, load_config, write_config_if_missing, Config};
use autoatlas::model::Assessment;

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

fn fixture(files: &[(&str, &str)], quality_yaml: &str) -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    for (rel, content) in files {
        write_file(tmp.path(), rel, content);
    }
    write_file(tmp.path(), ".autoatlas/quality.yaml", quality_yaml);
    tmp
}

/// One clean JS source file (no imports, no findings with default gates).
fn clean_fixture(quality_yaml: &str) -> tempfile::TempDir {
    fixture(&[("src/app.js", "export function add(a, b) { return a + b; }\n")], quality_yaml)
}

fn assess_with_flag(tmp: &tempfile::TempDir, run_commands: bool) -> Assessment {
    let root = tmp.path();
    let cfg = load_config(root).unwrap();
    let analysis = analyze_repo(root, &cfg, None).unwrap();
    let options = AssessOptions { run_commands, sarif_files: vec![] };
    assess_repo_with_options(root, &analysis, &cfg, None, Some("2026-01-01T00:00:00Z".into()), &options).unwrap()
}

fn assess(tmp: &tempfile::TempDir) -> Assessment {
    assess_with_flag(tmp, false)
}

fn atlas(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_atlas"))
        .args(args)
        .current_dir(root)
        .output()
        .expect("run atlas binary")
}

fn parse_json(out: &Output) -> serde_json::Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "stdout was not JSON: {}\n--- stdout ---\n{}\n--- stderr ---\n{}",
            e,
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

// YAML fixtures -------------------------------------------------------------

/// No `commands:` and no `verification:` at all (old config shape).
const LEGACY_NO_COMMANDS_YAML: &str = r#"schemaVersion: "0.2"
"#;

const STRICT_NO_COMMANDS_YAML: &str = r#"schemaVersion: "0.2"
verification:
  strict: true
"#;

/// strict + one passing required command + one passing optional command.
const STRICT_REQUIRED_PASS_YAML: &str = r#"schemaVersion: "0.2"
verification:
  strict: true
commands:
  - id: lint-pass
    command: "node -e \"process.exit(0)\""
    timeoutSecs: 30
    required: true
    dimension: correctness
  - id: optional-pass
    command: "node -e \"process.exit(0)\""
    timeoutSecs: 30
    required: false
    dimension: test-strength
"#;

/// strict + only an optional command (no required gate configured).
const STRICT_OPTIONAL_ONLY_YAML: &str = r#"schemaVersion: "0.2"
verification:
  strict: true
commands:
  - id: opt-only
    command: "node -e \"process.exit(0)\""
    timeoutSecs: 30
    required: false
    dimension: test-strength
"#;

/// strict + one required command that fails.
const STRICT_REQUIRED_FAIL_YAML: &str = r#"schemaVersion: "0.2"
verification:
  strict: true
commands:
  - id: must-fail
    command: "node -e \"console.error('gate boom');process.exit(3)\""
    timeoutSecs: 30
    required: true
    dimension: correctness
"#;

/// strict + one required command that times out.
const STRICT_REQUIRED_TIMEOUT_YAML: &str = r#"schemaVersion: "0.2"
verification:
  strict: true
commands:
  - id: too-slow
    command: "node -e \"setTimeout(() => {}, 5000)\""
    timeoutSecs: 0.4
    required: true
    dimension: correctness
"#;

/// (a) legacy=false, no commands, clean tree -> old PASS, coverage says incomplete.
#[test]
fn a_legacy_no_commands_stays_pass_and_coverage_is_recorded() {
    let tmp = clean_fixture(LEGACY_NO_COMMANDS_YAML);
    let cfg = load_config(tmp.path()).unwrap();
    assert!(!cfg.verification.strict, "missing verification block must default to strict=false");

    let a = assess(&tmp);
    assert_eq!(a.verdict, "PASS", "legacy default must keep the old clean PASS");
    assert!(a.findings.is_empty());
    assert!(a.executed_checks.is_empty());

    let v = &a.verification;
    assert!(!v.strict);
    assert!(v.required_commands.is_empty(), "required: {:?}", v.required_commands);
    assert!(v.executed_required.is_empty(), "executed: {:?}", v.executed_required);
    assert!(v.missing_required.is_empty(), "missing: {:?}", v.missing_required);
    assert!(!v.evidence_complete, "no required command gate -> evidence is not complete");
    assert!(
        v.reasons.iter().any(|r| r.contains("no required command gate is configured")),
        "reasons should explain the coverage gap: {:?}",
        v.reasons
    );
    // Legacy verdict is unchanged and strict-only unknowns are not injected.
    assert!(
        !a.unknowns.iter().any(|u| u.contains("verification.strict=true")),
        "legacy unknowns must not gain strict-only entries: {:?}",
        a.unknowns
    );
}

/// (b) strict=true with no commands -> UNKNOWN (not PASS); gate CLI exits 1.
#[test]
fn b_strict_no_commands_is_unknown_and_gate_cli_exits_1() {
    let tmp = clean_fixture(STRICT_NO_COMMANDS_YAML);
    let a = assess(&tmp);
    assert_eq!(a.verdict, "UNKNOWN", "strict mode must not PASS without required evidence");
    assert_eq!(a.blocking_count, 0);
    assert!(a.findings.is_empty());
    assert!(a.executed_checks.is_empty());

    let v = &a.verification;
    assert!(v.strict);
    assert!(v.required_commands.is_empty());
    assert!(v.executed_required.is_empty());
    assert!(v.missing_required.is_empty());
    assert!(!v.evidence_complete);
    assert!(
        v.reasons.iter().any(|r| r == "verification.strict=true but no required command gate is configured"),
        "reasons: {:?}",
        v.reasons
    );
    assert!(
        a.unknowns.iter().any(|u| u.contains("verification.strict=true but no required command gate is configured")),
        "strict missing-evidence reason must be visible in unknowns: {:?}",
        a.unknowns
    );

    // gate: UNKNOWN -> exit 1 (existing main.rs exit-code rule, no main change needed).
    let out = atlas(tmp.path(), &["gate", ".", "--quiet"]);
    assert_eq!(
        out.status.code(),
        Some(1),
        "strict UNKNOWN must make `atlas gate` exit 1; stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    // assess --json surfaces the same verdict and coverage.
    let out = atlas(tmp.path(), &["assess", ".", "--json"]);
    assert!(out.status.success(), "assess command itself should succeed: {}", String::from_utf8_lossy(&out.stderr));
    let j = parse_json(&out);
    assert_eq!(j["verdict"], "UNKNOWN");
    assert_eq!(j["verification"]["strict"], true);
    assert_eq!(j["verification"]["evidenceComplete"], false);
    assert_eq!(j["verification"]["requiredCommands"].as_array().unwrap().len(), 0);
    assert!(j["verification"]["reasons"].as_array().unwrap().iter().any(|r| r.as_str().unwrap().contains("no required command gate")));
}

/// (c) strict + required pass + --run-commands -> PASS, evidence complete.
#[test]
fn c_strict_required_pass_with_run_commands_is_pass_and_evidence_complete() {
    let tmp = clean_fixture(STRICT_REQUIRED_PASS_YAML);
    let a = assess_with_flag(&tmp, true);
    assert_eq!(a.verdict, "PASS");
    assert_eq!(a.blocking_count, 0);
    assert!(a.findings.is_empty());
    assert_eq!(a.executed_checks.len(), 2, "both required and optional commands ran");

    let v = &a.verification;
    assert!(v.strict);
    assert_eq!(v.required_commands, vec!["lint-pass".to_string()]);
    assert_eq!(v.executed_required, vec!["lint-pass".to_string()]);
    assert!(v.missing_required.is_empty());
    assert!(v.evidence_complete);
    assert!(v.reasons.is_empty(), "complete evidence has no reasons: {:?}", v.reasons);

    // CLI: passing strict gate exits 0.
    let out = atlas(tmp.path(), &["gate", ".", "--quiet", "--run-commands"]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "strict + executed required pass should exit 0; stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// (d) same config but without --run-commands -> nothing executed -> UNKNOWN.
#[test]
fn d_strict_required_without_run_commands_is_unknown() {
    let tmp = clean_fixture(STRICT_REQUIRED_PASS_YAML);
    let a = assess(&tmp);
    assert_eq!(a.verdict, "UNKNOWN", "required command not executed must not PASS in strict mode");
    assert!(a.executed_checks.is_empty());
    assert_eq!(a.blocking_count, 0);

    let v = &a.verification;
    assert!(v.strict);
    assert_eq!(v.required_commands, vec!["lint-pass".to_string()]);
    assert!(v.executed_required.is_empty());
    assert_eq!(v.missing_required, vec!["lint-pass".to_string()]);
    assert!(!v.evidence_complete);
    assert!(
        v.reasons.iter().any(|r| r == "required command gates were not executed: lint-pass; pass --run-commands"),
        "reasons: {:?}",
        v.reasons
    );
    assert!(
        a.unknowns.iter().any(|u| u == "required command gates were not executed: lint-pass; pass --run-commands"),
        "unknowns: {:?}",
        a.unknowns
    );

    let out = atlas(tmp.path(), &["gate", ".", "--quiet"]);
    assert_eq!(out.status.code(), Some(1), "strict missing-command evidence must make gate exit 1");
}

/// (e) strict + only optional commands (even executed/passing) -> UNKNOWN.
#[test]
fn e_strict_optional_only_is_unknown_even_when_executed() {
    let tmp = clean_fixture(STRICT_OPTIONAL_ONLY_YAML);
    let a = assess_with_flag(&tmp, true);
    assert_eq!(a.verdict, "UNKNOWN", "optional commands are not required evidence");
    assert_eq!(a.executed_checks.len(), 1);
    assert_eq!(a.executed_checks[0].status, "pass");
    assert_eq!(a.blocking_count, 0);

    let v = &a.verification;
    assert!(v.strict);
    assert!(v.required_commands.is_empty(), "optional command must not be listed as required");
    assert!(v.executed_required.is_empty(), "optional run must not count as executedRequired");
    assert!(v.missing_required.is_empty());
    assert!(!v.evidence_complete);
    assert!(
        v.reasons.iter().any(|r| r.contains("no required command gate is configured")),
        "reasons: {:?}",
        v.reasons
    );
    assert!(
        a.unknowns.iter().any(|u| u.contains("no required command gate is configured")),
        "unknowns: {:?}",
        a.unknowns
    );
}

/// (f) strict + required command fails -> BLOCKED; the failed run still counts as executed.
#[test]
fn f_strict_required_failure_blocks_and_counts_as_executed() {
    let tmp = clean_fixture(STRICT_REQUIRED_FAIL_YAML);
    let a = assess_with_flag(&tmp, true);
    assert_eq!(a.verdict, "BLOCKED");
    assert_eq!(a.blocking_count, 1);
    assert_eq!(a.advisory_count, 0);
    assert_eq!(a.findings.len(), 1);
    assert_eq!(a.findings[0].rule_id, "command.must-fail");
    assert!(a.findings[0].blocking);
    assert_eq!(a.executed_checks.len(), 1);
    assert_eq!(a.executed_checks[0].status, "fail");

    let v = &a.verification;
    assert!(v.strict);
    assert_eq!(v.required_commands, vec!["must-fail".to_string()]);
    assert_eq!(v.executed_required, vec!["must-fail".to_string()], "fail is still an executed/measured check");
    assert!(v.missing_required.is_empty());
    assert!(v.evidence_complete, "evidence is complete: the required check was measured and failed");
    assert!(v.reasons.is_empty(), "reasons: {:?}", v.reasons);

    // Timeout is likewise executed (measured) and still blocking.
    let tmp2 = clean_fixture(STRICT_REQUIRED_TIMEOUT_YAML);
    let t = assess_with_flag(&tmp2, true);
    assert_eq!(t.verdict, "BLOCKED", "a timed-out required command must block");
    assert_eq!(t.executed_checks.len(), 1);
    assert_eq!(t.executed_checks[0].status, "timeout");
    assert_eq!(t.verification.executed_required, vec!["too-slow".to_string()]);
    assert!(t.verification.missing_required.is_empty());
    assert!(t.verification.evidence_complete, "timeout is an executed measurement, not missing evidence");
}

/// (g) strict=true + static blocking finding + no commands -> BLOCKED wins over UNKNOWN.
#[test]
fn g_strict_static_blocker_wins_over_missing_evidence() {
    let tmp = fixture(
        &[
            ("src/a.js", "import { b } from './b.js';\nexport function a() { return b(); }\n"),
            ("src/b.js", "import { a } from './a.js';\nexport function b() { return a(); }\n"),
        ],
        STRICT_NO_COMMANDS_YAML,
    );
    let a = assess(&tmp);
    assert_eq!(a.verdict, "BLOCKED", "BLOCKED must take precedence over the strict UNKNOWN rule");
    assert!(a.blocking_count >= 1);
    assert!(a.findings.iter().any(|f| f.rule_id == "cycles" && f.blocking), "expected a static cycle blocker: {:?}", a.findings);

    let v = &a.verification;
    assert!(v.strict);
    assert!(!v.evidence_complete, "coverage still truthfully reports no required evidence");
    assert!(
        v.reasons.iter().any(|r| r.contains("no required command gate is configured")),
        "reasons: {:?}",
        v.reasons
    );
    // Even though verdict is BLOCKED, the missing evidence stays visible in unknowns.
    assert!(
        a.unknowns.iter().any(|u| u.contains("verification.strict=true but no required command gate is configured")),
        "unknowns: {:?}",
        a.unknowns
    );
}

/// (h) strict + static advisory (large file) + required command pass -> PASS_WITH_ADVISORY.
#[test]
fn h_strict_static_advisory_plus_required_pass_is_pass_with_advisory() {
    let mut big = String::new();
    for i in 0..401 {
        big.push_str(&format!("export const value{i} = {i};\n"));
    }
    let tmp = fixture(&[("src/big.js", &big)], STRICT_REQUIRED_PASS_YAML);

    let a = assess_with_flag(&tmp, true);
    assert_eq!(a.verdict, "PASS_WITH_ADVISORY");
    assert_eq!(a.blocking_count, 0, "largeFile is warn-mode -> advisory only");
    assert!(a.advisory_count >= 1);
    assert!(a.findings.iter().any(|f| f.rule_id == "largeFile" && !f.blocking), "findings: {:?}", a.findings);
    assert_eq!(a.executed_checks.len(), 2);

    let v = &a.verification;
    assert!(v.strict);
    assert_eq!(v.required_commands, vec!["lint-pass".to_string()]);
    assert_eq!(v.executed_required, vec!["lint-pass".to_string()]);
    assert!(v.missing_required.is_empty());
    assert!(v.evidence_complete);
    assert!(v.reasons.is_empty());
}

/// (i) passport renders Verification in both strict and legacy mode; old JSON still deserializes.
#[test]
fn i_passport_shows_verification_and_old_assessment_json_still_deserializes() {
    // strict, complete evidence (c fixture)
    let tmp = clean_fixture(STRICT_REQUIRED_PASS_YAML);
    let a = assess_with_flag(&tmp, true);
    let p = render_passport(&a);
    for expected in [
        "## Verification",
        "- strict: true",
        "- requiredCommands: `lint-pass`",
        "- executedRequired: `lint-pass`",
        "- missingRequired: (none)",
        "- evidenceComplete: true",
        "- reasons: (none)",
        "## Gates",
        "## Checks",
        "## Metrics",
        "## Unknowns / not measured",
        "## Reproduce",
    ] {
        assert!(p.contains(expected), "strict passport missing {:?}\n--- passport ---\n{}", expected, p);
    }

    // strict, missing required evidence (d fixture): reason + missing id visible.
    let tmp_missing = clean_fixture(STRICT_REQUIRED_PASS_YAML);
    let missing = assess(&tmp_missing);
    let pm = render_passport(&missing);
    for expected in [
        "## Verification",
        "- strict: true",
        "- requiredCommands: `lint-pass`",
        "- executedRequired: (none)",
        "- missingRequired: `lint-pass`",
        "- evidenceComplete: false",
        "required command gates were not executed: lint-pass; pass --run-commands",
    ] {
        assert!(pm.contains(expected), "missing-evidence passport missing {:?}\n--- passport ---\n{}", expected, pm);
    }

    // legacy: still shows the section, marked legacy; old JSON without `verification` deserializes with defaults.
    let tmp_legacy = clean_fixture(LEGACY_NO_COMMANDS_YAML);
    let legacy = assess(&tmp_legacy);
    let pl = render_passport(&legacy);
    for expected in [
        "## Verification",
        "- strict: false (legacy)",
        "- requiredCommands: (none)",
        "- evidenceComplete: false",
        "- reasons:",
        "no required command gate is configured; verification evidence is incomplete",
        "## Gates",
        "## Checks",
        "## Unknowns / not measured",
    ] {
        assert!(pl.contains(expected), "legacy passport missing {:?}\n--- passport ---\n{}", expected, pl);
    }

    let mut value = serde_json::to_value(&legacy).unwrap();
    value.as_object_mut().unwrap().remove("verification");
    let old: Assessment = serde_json::from_value(value).expect("old assessment.json without verification must deserialize");
    assert!(!old.verification.strict);
    assert!(old.verification.required_commands.is_empty());
    assert!(!old.verification.evidence_complete);
    assert!(old.verification.reasons.is_empty(), "serde default yields empty coverage lists/reasons");
    assert_eq!(old.verdict, legacy.verdict);
}

/// (j) config template documents verification.strict and parses; old YAML defaults to false.
#[test]
fn j_config_template_contains_verification_strict_and_parses() {
    let template = config_template();
    assert!(template.contains("verification:"), "template must contain verification section");
    assert!(template.contains("strict: false"), "template must document strict: false default");
    assert!(template.contains("verification.strict=true"), "template must explain strict semantics");
    assert!(template.contains("requiredCommands"), "template must mention coverage fields");

    let cfg: Config = serde_yaml::from_str(template).expect("config template must parse");
    assert!(!cfg.verification.strict, "template parses to legacy strict=false");
    assert!(cfg.commands.is_empty());

    // Flipping the template value is enough to turn strict on.
    let strict_template = template.replace("strict: false", "strict: true");
    let strict_cfg: Config = serde_yaml::from_str(&strict_template).expect("strict template must parse");
    assert!(strict_cfg.verification.strict);

    // Written file round-trips through load_config; an old YAML without the key defaults to false.
    let tmp = tempfile::tempdir().unwrap();
    let (written, path) = write_config_if_missing(tmp.path(), false).unwrap();
    assert!(written, "temp dir has no config yet");
    assert_eq!(path, tmp.path().join(".autoatlas/quality.yaml"));
    let loaded = load_config(tmp.path()).unwrap();
    assert!(!loaded.verification.strict);

    let old_tmp = clean_fixture("schemaVersion: \"0.2\"\nprofile: universal\n");
    let old_cfg = load_config(old_tmp.path()).unwrap();
    assert!(!old_cfg.verification.strict, "old quality.yaml without verification must default to false");
    assert!(old_cfg.commands.is_empty());
}
