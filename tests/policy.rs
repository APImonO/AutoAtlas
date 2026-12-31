//! R2a: structure policy persistence + enforcement.
//!
//! Covers `apply_studio_ops` (forbid / allow / lock, idempotence, warnings, ordering),
//! `load_config` merging of `.autoatlas/structure-policy.yaml`, and `assess` execution of
//! forbidEdges, allowEdges (glob-boundary exception) and lockedContracts.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use autoatlas::analyze::analyze_repo;
use autoatlas::assess::assess_repo;
use autoatlas::config::load_config;
use autoatlas::model::{AnalysisResult, Assessment, Finding, ModuleInfo};
use autoatlas::policy::{
    apply_studio_ops, load_policy, save_policy, AllowedEdgeRule as PolicyAllow, ForbiddenEdgeRule as PolicyForbid,
    LockedContractRule as PolicyLock, StructurePolicy, POLICY_REL,
};
use autoatlas::structure::StudioOp;
use autoatlas::util::sha256_hex;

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
    let policy = tmp.path().join(POLICY_REL);
    if policy.exists() {
        fs::remove_file(policy).unwrap();
    }
    tmp
}

fn policy_path(root: &Path) -> PathBuf {
    root.join(POLICY_REL)
}

fn analyze_at(root: &Path, generated_at: &str) -> AnalysisResult {
    let cfg = load_config(root).unwrap();
    analyze_repo(root, &cfg, Some(generated_at.to_string())).unwrap()
}

fn analyze(root: &Path) -> AnalysisResult {
    analyze_at(root, "2026-01-01T00:00:00Z")
}

fn assess_at(root: &Path, analysis: &AnalysisResult) -> Assessment {
    let cfg = load_config(root).unwrap();
    assess_repo(root, analysis, &cfg, None, Some("2026-01-01T00:00:00Z".to_string())).unwrap()
}

fn forbid(from: &str, to: &str, note: Option<&str>) -> StudioOp {
    StudioOp::ForbidEdge { from: from.into(), to: to.into(), note: note.map(|s| s.to_string()) }
}

fn allow(from: &str, to: &str) -> StudioOp {
    StudioOp::AllowEdge { from: from.into(), to: to.into() }
}

fn lock(module: &str, note: Option<&str>) -> StudioOp {
    StudioOp::LockContract { module: module.into(), note: note.map(|s| s.to_string()) }
}

fn forbidden_findings<'a>(a: &'a Assessment) -> Vec<&'a Finding> {
    a.findings.iter().filter(|f| f.title == "Forbidden edge violation").collect()
}

fn lock_findings<'a>(a: &'a Assessment) -> Vec<&'a Finding> {
    a.findings.iter().filter(|f| f.title == "Locked contract changed").collect()
}

fn boundary_gate(a: &Assessment) -> &autoatlas::model::GateSummary {
    a.gates.iter().find(|g| g.id == "boundary").expect("boundary gate row")
}

// ---------------------------------------------------------------------------
// forbidEdges
// ---------------------------------------------------------------------------

#[test]
fn forbid_edge_op_is_persisted_idempotent_and_enforced() {
    let tmp = temp_fixture();
    let root = tmp.path();
    let a0 = analyze(root);
    let base = assess_at(root, &a0);
    assert_eq!(base.metrics.boundary_violations, 4, "fixture baseline: only the 4 glob boundary findings");
    assert_eq!(base.blocking_count, 8);
    assert!(forbidden_findings(&base).is_empty());
    assert!(!policy_path(root).exists());

    let ops = vec![forbid("mod:ts/billing", "/ts/orders/", Some("billing must not depend on orders"))];
    let report = apply_studio_ops(root, &a0.project_map, &ops).unwrap();
    assert!(report.changed);
    assert_eq!(report.policy_file, ".autoatlas/structure-policy.yaml");
    assert_eq!(report.forbid_edges.len(), 1);
    let rule = &report.forbid_edges[0];
    assert_eq!(rule.id, "forbid:ts/billing->ts/orders");
    assert_eq!(rule.from, "ts/billing");
    assert_eq!(rule.to, "ts/orders");
    assert_eq!(rule.note.as_deref(), Some("billing must not depend on orders"));
    assert!(report.allow_edges.is_empty());
    assert!(report.locked_contracts.is_empty());
    assert!(report.warnings.is_empty());

    // The YAML on disk round-trips to the same policy.
    assert!(policy_path(root).exists());
    let on_disk = load_policy(root).unwrap();
    assert_eq!(on_disk.schema_version, "0.2");
    assert_eq!(on_disk.forbid_edges, report.forbid_edges);
    let bytes1 = fs::read(policy_path(root)).unwrap();

    // Same ops again: no change, byte-for-byte identical file, no duplicate rules.
    let report2 = apply_studio_ops(root, &a0.project_map, &ops).unwrap();
    assert!(!report2.changed);
    assert_eq!(report2.forbid_edges.len(), 1);
    assert_eq!(report2.forbid_edges[0], *rule);
    assert_eq!(fs::read(policy_path(root)).unwrap(), bytes1);

    // assess picks the rule up through load_config -> boundary finding.
    let cfg = load_config(root).unwrap();
    assert_eq!(cfg.architecture.forbid_edges.len(), 1);
    assert!(cfg.architecture.allow_edges.is_empty());
    assert!(cfg.architecture.locked_contracts.is_empty());

    let a1 = analyze(root);
    let after = assess_at(root, &a1);
    assert_eq!(after.metrics.boundary_violations, 5);
    assert_eq!(after.blocking_count, 9);
    let fp = "forbid-edge:forbid:ts/billing->ts/orders:ts/billing/invoice.ts:ts/orders/order.ts";
    let hit = after.findings.iter().find(|f| f.fingerprint == fp).expect("forbidden-edge finding");
    assert_eq!(hit.rule_id, "boundary");
    assert_eq!(hit.dimension, "architecture");
    assert_eq!(hit.severity, "high");
    assert_eq!(hit.title, "Forbidden edge violation");
    assert_eq!(hit.file.as_deref(), Some("ts/billing/invoice.ts"));
    assert_eq!(hit.line, Some(2));
    assert!(hit.blocking && hit.freshness == "new");
    assert!(hit.message.contains("ts/billing → ts/orders"), "message: {}", hit.message);
    assert!(hit.message.contains("forbid:ts/billing->ts/orders"), "message: {}", hit.message);
    assert!(hit.message.contains("billing must not depend on orders"), "message: {}", hit.message);
    let gate = boundary_gate(&after);
    assert_eq!((gate.status.as_str(), gate.blocking), ("fail", 5));
    // Only the single real module edge is reported.
    assert_eq!(forbidden_findings(&after).len(), 1);

    // The rule id/note can be updated in place without duplicating the pair.
    let report3 = apply_studio_ops(root, &a1.project_map, &[forbid("ts/billing", "ts/orders", Some("updated note"))]).unwrap();
    assert!(report3.changed);
    assert_eq!(report3.forbid_edges.len(), 1);
    assert_eq!(report3.forbid_edges[0].id, "forbid:ts/billing->ts/orders");
    assert_eq!(report3.forbid_edges[0].note.as_deref(), Some("updated note"));
    // A later op with no note keeps the stored note.
    let report4 = apply_studio_ops(root, &a1.project_map, &[forbid("ts/billing", "ts/orders", None)]).unwrap();
    assert!(!report4.changed);
    assert_eq!(report4.forbid_edges[0].note.as_deref(), Some("updated note"));
}

#[test]
fn forbid_edge_records_rule_even_without_existing_dependency_and_matches_only_the_module_pair() {
    let tmp = temp_fixture();
    let root = tmp.path();
    let a0 = analyze(root);

    // No dependency from ts/auth to ts/billing exists yet, but the rule still lands on disk.
    let report = apply_studio_ops(root, &a0.project_map, &[forbid("ts/auth", "ts/billing", None)]).unwrap();
    assert!(report.changed);
    assert_eq!(report.forbid_edges.len(), 1);
    let after0 = assess_at(root, &a0);
    assert!(forbidden_findings(&after0).is_empty(), "no existing edge, no finding");
    assert_eq!(after0.metrics.boundary_violations, 4);

    // Reverse direction is not flagged by a one-way forbid.
    let tmp2 = temp_fixture();
    let root2 = tmp2.path();
    let b0 = analyze(root2);
    apply_studio_ops(root2, &b0.project_map, &[forbid("ts/orders", "ts/billing", None)]).unwrap();
    let b1 = assess_at(root2, &b0);
    let hits = forbidden_findings(&b1);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].file.as_deref(), Some("ts/orders/order.ts"));
    // invoice.test.ts (ts/billing -> ts/billing) is not the forbidden pair.
    assert!(hits.iter().all(|f| f.file.as_deref() != Some("ts/billing/invoice.test.ts")));

    // Once a matching import exists, the pre-recorded rule fires.
    let session = root.join("ts/auth/session.ts");
    let mut text = fs::read_to_string(&session).unwrap();
    text.push_str("\nimport { createInvoice } from \"../billing/invoice\";\n");
    fs::write(&session, text).unwrap();
    let a1 = analyze(root);
    let after1 = assess_at(root, &a1);
    let hits = forbidden_findings(&after1);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].fingerprint, "forbid-edge:forbid:ts/auth->ts/billing:ts/auth/session.ts:ts/billing/invoice.ts");
    assert_eq!(hits[0].file.as_deref(), Some("ts/auth/session.ts"));
    assert_eq!(after1.metrics.boundary_violations, 5);
}

// ---------------------------------------------------------------------------
// allowEdges
// ---------------------------------------------------------------------------

#[test]
fn allow_edge_exempts_glob_boundary_for_only_that_module_pair() {
    let tmp = temp_fixture();
    let root = tmp.path();
    let a0 = analyze(root);

    let report = apply_studio_ops(root, &a0.project_map, &[allow("/ts/billing/", "mod:ts/auth")]).unwrap();
    assert!(report.changed);
    assert!(report.allow_edges.len() == 1);
    assert_eq!((report.allow_edges[0].from.as_str(), report.allow_edges[0].to.as_str()), ("ts/billing", "ts/auth"));
    assert!(report.allow_edges[0].note.is_none());
    assert!(report.forbid_edges.is_empty());

    let cfg = load_config(root).unwrap();
    assert_eq!(cfg.architecture.allow_edges.len(), 1);
    assert_eq!(cfg.architecture.boundaries.len(), 1);

    let a1 = analyze(root);
    let after = assess_at(root, &a1);
    // The ts billing -> auth glob violation is exempted; the other three language copies stay.
    assert_eq!(after.metrics.boundary_violations, 3);
    assert_eq!(after.blocking_count, 7);
    let boundary_fps: Vec<&str> = after
        .findings
        .iter()
        .filter(|f| f.rule_id == "boundary")
        .map(|f| f.fingerprint.as_str())
        .collect();
    assert_eq!(boundary_fps.len(), 3);
    assert!(boundary_fps.iter().all(|fp| !fp.contains("ts/billing/invoice.ts:ts/auth/session.ts")));
    assert!(boundary_fps.iter().any(|fp| fp.contains("cpp/src/billing/invoice.cpp:cpp/include/auth/session.hpp")));
    assert!(boundary_fps.iter().any(|fp| fp.contains("python/app/billing/invoice.py:python/app/auth/session.py")));
    assert!(forbidden_findings(&after).is_empty());

    // Idempotent.
    let bytes = fs::read(policy_path(root)).unwrap();
    let again = apply_studio_ops(root, &a1.project_map, &[allow("ts/billing", "ts/auth")]).unwrap();
    assert!(!again.changed);
    assert_eq!(fs::read(policy_path(root)).unwrap(), bytes);
}

#[test]
fn allow_and_forbid_for_the_same_pair_replace_each_other_and_allow_wins_in_assess() {
    // forbid then allow: the allow is an exception, the forbid rule is removed from the policy.
    let tmp = temp_fixture();
    let root = tmp.path();
    let a0 = analyze(root);
    let report = apply_studio_ops(
        root,
        &a0.project_map,
        &[forbid("ts/billing", "ts/auth", Some("x")), allow("ts/billing", "ts/auth")],
    )
    .unwrap();
    assert!(report.changed);
    assert!(report.forbid_edges.is_empty(), "allowEdge removes the same-pair forbid rule");
    assert_eq!(report.allow_edges.len(), 1);
    let after = assess_at(root, &analyze(root));
    assert_eq!(after.metrics.boundary_violations, 3, "ts glob boundary is exempted by the allow pair");
    assert!(forbidden_findings(&after).is_empty());
    assert!(after.findings.iter().all(|f| !(f.rule_id == "boundary" && f.file.as_deref() == Some("ts/billing/invoice.ts"))));

    // allow then forbid on a fresh copy: the forbid replaces the allow rule.
    let tmp2 = temp_fixture();
    let root2 = tmp2.path();
    let b0 = analyze(root2);
    let report2 = apply_studio_ops(
        root2,
        &b0.project_map,
        &[allow("ts/billing", "ts/auth"), forbid("ts/billing", "ts/auth", Some("locked down"))],
    )
    .unwrap();
    assert!(report2.changed);
    assert!(report2.allow_edges.is_empty(), "forbidEdge removes the same-pair allow rule");
    assert_eq!(report2.forbid_edges.len(), 1);
    assert_eq!(report2.forbid_edges[0].id, "forbid:ts/billing->ts/auth");
    let after2 = assess_at(root2, &analyze(root2));
    assert_eq!(after2.metrics.boundary_violations, 5, "4 glob boundary findings + 1 forbidden edge");
    let hits = forbidden_findings(&after2);
    assert_eq!(hits.len(), 1);
    assert_eq!(
        hits[0].fingerprint,
        "forbid-edge:forbid:ts/billing->ts/auth:ts/billing/invoice.ts:ts/auth/session.ts"
    );
    assert!(hits[0].message.contains("locked down"));
    assert_eq!(after2.blocking_count, 9);
}

#[test]
fn allow_edge_from_quality_yaml_also_exempts_forbid_rules_but_not_unrelated_pairs() {
    // `allowEdges` in quality.yaml is a global exception set: it wins over a forbid rule for the
    // same pair even when the forbid comes from the policy file (allow precedence).
    let tmp = temp_fixture();
    let root = tmp.path();
    let quality = r#"schemaVersion: "0.2"
profile: universal
architecture:
  boundaries:
    - id: billing-no-auth
      from: "**/billing/**"
      deny: ["**/auth/**"]
      message: "billing must use the public auth API, not auth internals"
  allowEdges:
    - from: ts/billing
      to: ts/auth
      note: explicitly allowed
gates:
  cycles: block
  boundary: block
  unresolvedImport: block
  largeFile: warn
  secret: block
  moduleWithoutTests: off
"#;
    fs::write(root.join(".autoatlas/quality.yaml"), quality).unwrap();
    let a0 = analyze(root);

    apply_studio_ops(root, &a0.project_map, &[forbid("ts/billing", "ts/auth", Some("should be exempt"))]).unwrap();
    let cfg = load_config(root).unwrap();
    assert_eq!(cfg.architecture.forbid_edges.len(), 1);
    assert_eq!(cfg.architecture.allow_edges.len(), 1);
    assert_eq!(cfg.architecture.allow_edges[0].note.as_deref(), Some("explicitly allowed"));

    let after = assess_at(root, &analyze(root));
    // ts billing -> auth stays exempt (allow wins), so only the 3 other glob findings remain.
    assert_eq!(after.metrics.boundary_violations, 3);
    assert!(forbidden_findings(&after).is_empty());
    assert!(after.findings.iter().all(|f| !(f.rule_id == "boundary" && f.file.as_deref() == Some("ts/billing/invoice.ts"))));

    // A different pair is not exempted by the ts/billing -> ts/auth allow entry.
    apply_studio_ops(root, &a0.project_map, &[forbid("ts/billing", "ts/orders", None)]).unwrap();
    let after2 = assess_at(root, &analyze(root));
    let hits = forbidden_findings(&after2);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].file.as_deref(), Some("ts/billing/invoice.ts"));
    assert!(hits[0].message.contains("ts/orders"));
    assert_eq!(after2.metrics.boundary_violations, 4);
}

// ---------------------------------------------------------------------------
// lockedContracts
// ---------------------------------------------------------------------------

#[test]
fn lock_contract_records_file_hashes_detects_change_missing_and_refreshes() {
    let tmp = temp_fixture();
    let root = tmp.path();
    let a0 = analyze(root);
    let session = root.join("ts/auth/session.ts");
    let original = fs::read(&session).unwrap();
    let original_hash = sha256_hex(&original);

    let report = apply_studio_ops(root, &a0.project_map, &[lock("mod:ts/auth", Some("auth surface frozen"))]).unwrap();
    assert!(report.changed);
    assert_eq!(report.warnings, Vec::<String>::new());
    assert_eq!(report.locked_contracts.len(), 1);
    assert_eq!(report.locked_contracts[0].module, "ts/auth");
    assert_eq!(report.locked_contracts[0].files, 1);
    assert!(report.locked_contracts[0].locked_at.as_deref().map(|t| !t.is_empty()).unwrap_or(false));

    let policy = load_policy(root).unwrap();
    assert_eq!(policy.locked_contracts.len(), 1);
    let locked = &policy.locked_contracts[0];
    assert_eq!(locked.module, "ts/auth");
    assert_eq!(locked.note.as_deref(), Some("auth surface frozen"));
    assert_eq!(locked.files.len(), 1);
    assert_eq!(locked.files.get("ts/auth/session.ts").map(String::as_str), Some(original_hash.as_str()));
    assert!(locked.locked_at.is_some());
    let bytes1 = fs::read(policy_path(root)).unwrap();

    // Same op again: no-op, no new lockedAt timestamp, identical bytes.
    let report2 = apply_studio_ops(root, &a0.project_map, &[lock("ts/auth", Some("auth surface frozen"))]).unwrap();
    assert!(!report2.changed);
    assert_eq!(report2.locked_contracts, report.locked_contracts);
    assert_eq!(fs::read(policy_path(root)).unwrap(), bytes1);

    // Intact lock: no finding, counts unchanged.
    let intact = assess_at(root, &analyze(root));
    assert!(lock_findings(&intact).is_empty());
    assert_eq!(intact.metrics.boundary_violations, 4);
    assert_eq!(intact.blocking_count, 8);

    // Edit the locked file: changed hash -> boundary finding carrying the expected hash.
    let mut edited = original.clone();
    edited.extend_from_slice(b"\n// edited after locking\nexport const edited = true;\n");
    fs::write(&session, &edited).unwrap();
    let after_edit = assess_at(root, &analyze(root));
    let hits = lock_findings(&after_edit);
    assert_eq!(hits.len(), 1);
    let hit = hits[0];
    assert_eq!(hit.rule_id, "boundary");
    assert_eq!(hit.dimension, "architecture");
    assert_eq!(hit.severity, "high");
    assert_eq!(hit.file.as_deref(), Some("ts/auth/session.ts"));
    assert_eq!(hit.line, None);
    assert!(hit.blocking);
    assert_eq!(
        hit.fingerprint,
        format!("locked-contract:ts/auth:ts/auth/session.ts:{}", original_hash)
    );
    assert!(hit.message.contains("ts/auth"), "message: {}", hit.message);
    assert!(hit.message.contains("ts/auth/session.ts"), "message: {}", hit.message);
    assert!(hit.message.contains(&original_hash[..12]), "message: {}", hit.message);
    assert!(hit.message.contains("changed"), "message: {}", hit.message);
    assert_eq!(after_edit.metrics.boundary_violations, 5);
    assert_eq!(after_edit.blocking_count, 9);
    assert_eq!(boundary_gate(&after_edit).blocking, 5);

    // lockContract again refreshes the recorded hash; the finding disappears.
    let refreshed = apply_studio_ops(root, &a0.project_map, &[lock("ts/auth", Some("auth surface frozen"))]).unwrap();
    assert!(refreshed.changed, "changed hash must refresh the lock");
    let new_hash = sha256_hex(&edited);
    assert_ne!(new_hash, original_hash);
    let policy2 = load_policy(root).unwrap();
    assert_eq!(policy2.locked_contracts[0].files.get("ts/auth/session.ts").map(String::as_str), Some(new_hash.as_str()));
    assert_eq!(policy2.locked_contracts[0].note.as_deref(), Some("auth surface frozen"));
    let after_refresh = assess_at(root, &analyze(root));
    assert!(lock_findings(&after_refresh).is_empty());
    assert_eq!(after_refresh.metrics.boundary_violations, 4);

    // Delete the locked file. Re-applying the lock with the stale project map cannot read it:
    // the op is skipped with a warning and the recorded lock is left untouched.
    fs::remove_file(&session).unwrap();
    let bytes_before = fs::read(policy_path(root)).unwrap();
    let failed = apply_studio_ops(root, &a0.project_map, &[lock("ts/auth", Some("auth surface frozen"))]).unwrap();
    assert!(!failed.changed);
    assert!(failed.warnings.iter().any(|w| w.contains("cannot read") && w.contains("ts/auth/session.ts")), "warnings: {:?}", failed.warnings);
    assert_eq!(fs::read(policy_path(root)).unwrap(), bytes_before);

    // Missing file is reported even though it is no longer part of the freshly analyzed project map.
    let a_gone = analyze(root);
    assert!(!a_gone.project_map.files.iter().any(|f| f.path == "ts/auth/session.ts"));
    let after_delete = assess_at(root, &a_gone);
    let missing = lock_findings(&after_delete);
    assert_eq!(missing.len(), 1);
    assert_eq!(
        missing[0].fingerprint,
        format!("locked-contract:ts/auth:ts/auth/session.ts:{}", new_hash)
    );
    assert_eq!(missing[0].file.as_deref(), Some("ts/auth/session.ts"));
    assert!(missing[0].message.contains("missing or unreadable"), "message: {}", missing[0].message);
    assert!(missing[0].message.contains("ts/auth/session.ts"), "message: {}", missing[0].message);
    assert!(missing[0].message.contains(&new_hash[..12]), "message: {}", missing[0].message);
}

#[test]
fn lock_contract_records_every_file_of_the_module() {
    let tmp = temp_fixture();
    let root = tmp.path();
    let a0 = analyze(root);
    let report = apply_studio_ops(root, &a0.project_map, &[lock("ts/billing", Some("billing frozen"))]).unwrap();
    assert!(report.changed);
    assert_eq!(report.locked_contracts[0].module, "ts/billing");
    assert_eq!(report.locked_contracts[0].files, 2, "ts/billing has invoice.ts and invoice.test.ts");

    let policy = load_policy(root).unwrap();
    let files0 = policy.locked_contracts[0].files.clone();
    assert_eq!(files0.len(), 2);
    for rel in ["ts/billing/invoice.ts", "ts/billing/invoice.test.ts"] {
        let expected = sha256_hex(&fs::read(root.join(rel)).unwrap());
        assert_eq!(files0.get(rel), Some(&expected), "hash recorded for {}", rel);
    }
    // Editing only the test file also trips the lock.
    let test_file = root.join("ts/billing/invoice.test.ts");
    let mut text = fs::read_to_string(&test_file).unwrap();
    text.push_str("\n// tweak\n");
    fs::write(&test_file, text).unwrap();
    let after = assess_at(root, &analyze(root));
    let hits = lock_findings(&after);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].file.as_deref(), Some("ts/billing/invoice.test.ts"));

    // Re-locking refreshes the edited test-file hash (and only that hash).
    let refreshed = apply_studio_ops(root, &a0.project_map, &[lock("ts/billing", Some("billing frozen"))]).unwrap();
    assert!(refreshed.changed, "changed hash must refresh the lock");
    let policy_mid = load_policy(root).unwrap();
    let files_mid = policy_mid.locked_contracts[0].files.clone();
    assert_eq!(files_mid.get("ts/billing/invoice.ts"), files0.get("ts/billing/invoice.ts"));
    assert_ne!(files_mid.get("ts/billing/invoice.test.ts"), files0.get("ts/billing/invoice.test.ts"));
    let locked_at_mid = policy_mid.locked_contracts[0].locked_at.clone();

    // Updating only the note afterwards keeps hashes and lockedAt but records the new note.
    let updated = apply_studio_ops(root, &a0.project_map, &[lock("ts/billing", Some("new note"))]).unwrap();
    assert!(updated.changed, "note changed");
    let policy2 = load_policy(root).unwrap();
    assert_eq!(policy2.locked_contracts[0].note.as_deref(), Some("new note"));
    assert_eq!(policy2.locked_contracts[0].locked_at, locked_at_mid);
    assert_eq!(policy2.locked_contracts[0].files, files_mid);
}

// ---------------------------------------------------------------------------
// warnings / no-ops / ordering / persistence format
// ---------------------------------------------------------------------------

#[test]
fn unknown_modules_self_loops_and_non_policy_ops_are_skipped_without_writing() {
    let tmp = temp_fixture();
    let root = tmp.path();
    let mut a0 = analyze(root);
    // A module with no files cannot be produced by the analyzer, but the guard must hold.
    a0.project_map.modules.push(ModuleInfo {
        id: "mod:ghost".into(),
        path: "ghost".into(),
        name: "ghost".into(),
        files: vec![],
        loc: 0,
        fan_in: 0,
        fan_out: 0,
    });

    let ops = vec![
        forbid("nope/one", "ts/auth", Some("x")),
        forbid("ts/auth", "ts/auth", None),
        allow("ts/auth", "nope/two"),
        allow("ts/auth", "ts/auth"),
        lock("nope/three", None),
        lock("ghost", None),
        StudioOp::MoveFile { file: "ts/auth/session.ts".into(), to_module: "ts/ledger".into() },
        StudioOp::RenameModule { from: "ts/auth".into(), to: "ts/other".into() },
        StudioOp::ExtractModule { module: "ts/payments".into(), files: vec!["ts/billing/invoice.ts".into()] },
    ];
    let report = apply_studio_ops(root, &a0.project_map, &ops).unwrap();
    assert!(!report.changed, "nothing valid to persist");
    assert!(report.forbid_edges.is_empty());
    assert!(report.allow_edges.is_empty());
    assert!(report.locked_contracts.is_empty());
    assert!(report.warnings.iter().any(|w| w.contains("forbidEdge") && w.contains("unknown module")), "warnings: {:?}", report.warnings);
    assert!(report.warnings.iter().any(|w| w.contains("forbidEdge") && w.contains("self-loop")), "warnings: {:?}", report.warnings);
    assert!(report.warnings.iter().any(|w| w.contains("allowEdge") && w.contains("unknown module")), "warnings: {:?}", report.warnings);
    assert!(report.warnings.iter().any(|w| w.contains("allowEdge") && w.contains("self-loop")), "warnings: {:?}", report.warnings);
    assert!(report.warnings.iter().any(|w| w.contains("lockContract nope/three") && w.contains("unknown module")), "warnings: {:?}", report.warnings);
    assert!(report.warnings.iter().any(|w| w.contains("lockContract ghost") && w.contains("no files")), "warnings: {:?}", report.warnings);
    assert!(!report.warnings.iter().any(|w| w.contains("moveFile") || w.contains("renameModule") || w.contains("extractModule")), "non-policy ops are silently ignored: {:?}", report.warnings);
    assert!(!policy_path(root).exists(), "no-op applications must not create the policy file");
    assert_eq!(load_policy(root).unwrap(), StructurePolicy::default());
}

#[test]
fn apply_orders_rules_deterministically_regardless_of_op_order() {
    let ops_a = vec![
        forbid("ts/auth", "ts/billing", None),
        forbid("ts/billing", "ts/orders", None),
        allow("ts/orders", "ts/billing"),
    ];
    let mut ops_b = ops_a.clone();
    ops_b.reverse();

    let tmp_a = temp_fixture();
    let a0 = analyze(tmp_a.path());
    apply_studio_ops(tmp_a.path(), &a0.project_map, &ops_a).unwrap();
    let tmp_b = temp_fixture();
    let b0 = analyze(tmp_b.path());
    apply_studio_ops(tmp_b.path(), &b0.project_map, &ops_b).unwrap();

    let bytes_a = fs::read(policy_path(tmp_a.path())).unwrap();
    let bytes_b = fs::read(policy_path(tmp_b.path())).unwrap();
    assert_eq!(bytes_a, bytes_b, "same rule set in a different op order must serialize identically");

    let policy = load_policy(tmp_a.path()).unwrap();
    let forbid_pairs: Vec<(&str, &str)> = policy.forbid_edges.iter().map(|r| (r.from.as_str(), r.to.as_str())).collect();
    assert_eq!(forbid_pairs, vec![("ts/auth", "ts/billing"), ("ts/billing", "ts/orders")]);
    assert_eq!(policy.forbid_edges[0].id, "forbid:ts/auth->ts/billing");
    assert_eq!(policy.allow_edges.len(), 1);
    assert_eq!((policy.allow_edges[0].from.as_str(), policy.allow_edges[0].to.as_str()), ("ts/orders", "ts/billing"));

    // Locks are ordered by module and report names + file counts.
    apply_studio_ops(tmp_a.path(), &a0.project_map, &[lock("ts/billing", None), lock("ts/auth", None)]).unwrap();
    let report = apply_studio_ops(tmp_a.path(), &a0.project_map, &[]).unwrap();
    assert!(!report.changed);
    let names: Vec<&str> = report.locked_contracts.iter().map(|l| l.module.as_str()).collect();
    assert_eq!(names, vec!["ts/auth", "ts/billing"]);
    assert_eq!(report.locked_contracts[0].files, 1);
    assert_eq!(report.locked_contracts[1].files, 2);
    let policy = load_policy(tmp_a.path()).unwrap();
    let lock_names: Vec<&str> = policy.locked_contracts.iter().map(|l| l.module.as_str()).collect();
    assert_eq!(lock_names, vec!["ts/auth", "ts/billing"]);
    assert_eq!(report.policy_file, POLICY_REL);
}

#[test]
fn save_policy_sorts_dedupes_and_round_trips() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let mut files_auth = BTreeMap::new();
    files_auth.insert("ts/auth/session.ts".to_string(), "aa".repeat(32));
    let mut files_orders = BTreeMap::new();
    files_orders.insert("ts/orders/order.ts".to_string(), "bb".repeat(32));

    let policy = StructurePolicy {
        schema_version: "0.2".into(),
        forbid_edges: vec![
            PolicyForbid { id: "forbid:ts/orders->ts/billing".into(), from: "/ts/orders/".into(), to: "mod:ts/billing".into(), note: None },
            PolicyForbid { id: "forbid:ts/orders->ts/billing".into(), from: "ts/orders".into(), to: "ts/billing".into(), note: Some("duplicate dropped".into()) },
            PolicyForbid { id: "".into(), from: "ts/auth".into(), to: "ts/billing".into(), note: Some("note".into()) },
        ],
        allow_edges: vec![
            PolicyAllow { from: "ts/orders".into(), to: "ts/billing".into(), note: None },
            PolicyAllow { from: "ts/auth".into(), to: "ts/billing".into(), note: Some("allowed".into()) },
            PolicyAllow { from: "mod:ts/orders/".into(), to: "ts/billing".into(), note: None },
        ],
        locked_contracts: vec![
            PolicyLock { module: "ts/orders".into(), note: None, files: files_orders.clone(), locked_at: None },
            PolicyLock { module: "mod:ts/auth".into(), note: Some("locked".into()), files: files_auth.clone(), locked_at: Some("2026-01-01T00:00:00Z".into()) },
        ],
    };
    let written = save_policy(root, &policy).unwrap();
    assert_eq!(written, policy_path(root));
    assert!(written.exists());

    let loaded = load_policy(root).unwrap();
    // forbid sorted by (from, to), duplicate pair dropped, missing id made stable, module refs normalized.
    let forbid_pairs: Vec<(&str, &str)> = loaded.forbid_edges.iter().map(|r| (r.from.as_str(), r.to.as_str())).collect();
    assert_eq!(forbid_pairs, vec![("ts/auth", "ts/billing"), ("ts/orders", "ts/billing")]);
    assert_eq!(loaded.forbid_edges[0].id, "forbid:ts/auth->ts/billing");
    // The duplicate pair is dropped: the first entry in stable sort order is kept (note None).
    assert_eq!(loaded.forbid_edges[1].note, None);
    // allow sorted by (from, to), duplicate pair dropped (the first sorted entry is kept).
    let allow_pairs: Vec<(&str, &str)> = loaded.allow_edges.iter().map(|r| (r.from.as_str(), r.to.as_str())).collect();
    assert_eq!(allow_pairs, vec![("ts/auth", "ts/billing"), ("ts/orders", "ts/billing")]);
    assert_eq!(loaded.allow_edges[0].note.as_deref(), Some("allowed"));
    // locks sorted by module.
    let lock_modules: Vec<&str> = loaded.locked_contracts.iter().map(|l| l.module.as_str()).collect();
    assert_eq!(lock_modules, vec!["ts/auth", "ts/orders"]);
    assert_eq!(loaded.locked_contracts[0].files, files_auth);
    assert_eq!(loaded.locked_contracts[0].locked_at.as_deref(), Some("2026-01-01T00:00:00Z"));
    assert_eq!(loaded.locked_contracts[1].note, None);
    assert_eq!(loaded.schema_version, "0.2");

    // Saving the already-normalized policy again is byte-stable.
    let bytes1 = fs::read(&written).unwrap();
    save_policy(root, &loaded).unwrap();
    assert_eq!(fs::read(&written).unwrap(), bytes1);
    // And the file is block-style YAML with the camelCase keys the policy format promises.
    let text = String::from_utf8(bytes1).unwrap();
    assert!(text.contains("schemaVersion:"), "yaml: {}", text);
    assert!(text.contains("forbidEdges:"));
    assert!(text.contains("allowEdges:"));
    assert!(text.contains("lockedContracts:"));
    assert!(text.contains("lockedAt:"));
    assert!(!text.trim_start().starts_with('{'), "must not be flow-style JSON: {}", text);
}

#[test]
fn missing_policy_file_is_an_empty_policy_and_empty_policy_is_equivalent_to_absence() {
    let tmp = temp_fixture();
    let root = tmp.path();
    assert!(!policy_path(root).exists());
    assert_eq!(load_policy(root).unwrap(), StructurePolicy::default());
    let cfg = load_config(root).unwrap();
    assert!(cfg.architecture.forbid_edges.is_empty());
    assert!(cfg.architecture.allow_edges.is_empty());
    assert!(cfg.architecture.locked_contracts.is_empty());

    let a_none = analyze_at(root, "2026-01-01T00:00:00Z");
    let with_none = assess_at(root, &a_none);
    assert_eq!(with_none.blocking_count, 8);
    assert_eq!(with_none.metrics.boundary_violations, 4);
    assert_eq!(with_none.findings.len(), 9);

    // An explicitly empty policy file behaves exactly like an absent one.
    save_policy(root, &StructurePolicy::default()).unwrap();
    assert!(policy_path(root).exists());
    let text = fs::read_to_string(policy_path(root)).unwrap();
    assert!(text.contains("forbidEdges: []"), "yaml: {}", text);
    let cfg2 = load_config(root).unwrap();
    assert!(cfg2.architecture.forbid_edges.is_empty());
    assert!(cfg2.architecture.allow_edges.is_empty());
    assert!(cfg2.architecture.locked_contracts.is_empty());
    let a_empty = analyze_at(root, "2026-01-01T00:00:00Z");
    let with_empty = assess_at(root, &a_empty);
    assert_eq!(
        serde_json::to_value(&with_none).unwrap(),
        serde_json::to_value(&with_empty).unwrap(),
        "an empty policy file must not change assessment output"
    );
}

// ---------------------------------------------------------------------------
// load_config merging
// ---------------------------------------------------------------------------

#[test]
fn load_config_merges_quality_yaml_rules_with_structure_policy() {
    let tmp = temp_fixture();
    let root = tmp.path();
    let quality = r#"schemaVersion: "0.2"
profile: universal
architecture:
  boundaries:
    - id: billing-no-auth
      from: "**/billing/**"
      deny: ["**/auth/**"]
      message: "billing must use the public auth API, not auth internals"
  forbidEdges:
    - id: yaml-forbid
      from: ts/orders
      to: ts/auth
      note: from quality.yaml
    - id: forbid:ts/billing->ts/orders
      from: ts/billing
      to: ts/orders
      note: yaml duplicate
  allowEdges:
    - from: ts/billing
      to: ts/auth
      note: yaml allow
  lockedContracts:
    - module: ts/orders
      files:
        ts/orders/order.ts: "0000"
gates:
  cycles: block
  boundary: block
  unresolvedImport: block
  largeFile: warn
  secret: block
  moduleWithoutTests: off
"#;
    fs::write(root.join(".autoatlas/quality.yaml"), quality).unwrap();

    let a0 = analyze(root);
    // Policy adds a duplicate pair (already in quality.yaml), a new pair, a duplicate allow,
    // and a lock for a module that quality.yaml does not lock.
    let report = apply_studio_ops(
        root,
        &a0.project_map,
        &[
            forbid("ts/billing", "ts/orders", Some("policy note")),
            forbid("ts/auth", "ts/orders", None),
            allow("ts/billing", "ts/auth"),
            lock("ts/auth", Some("auth contract")),
        ],
    )
    .unwrap();
    assert!(report.changed);
    // The policy file itself only holds what Studio ops wrote.
    let policy = load_policy(root).unwrap();
    let policy_pairs: Vec<(&str, &str)> = policy.forbid_edges.iter().map(|r| (r.from.as_str(), r.to.as_str())).collect();
    assert_eq!(policy_pairs, vec![("ts/auth", "ts/orders"), ("ts/billing", "ts/orders")]);
    assert_eq!(policy.allow_edges.len(), 1);
    assert_eq!(policy.locked_contracts.len(), 1);

    let cfg = load_config(root).unwrap();
    let arch = &cfg.architecture;
    assert_eq!(arch.boundaries.len(), 1, "quality.yaml glob boundary is kept");
    assert_eq!(arch.boundaries[0].id, "billing-no-auth");

    let forbid_pairs: Vec<(&str, &str)> = arch.forbid_edges.iter().map(|r| (r.from.as_str(), r.to.as_str())).collect();
    assert_eq!(forbid_pairs, vec![("ts/auth", "ts/orders"), ("ts/billing", "ts/orders"), ("ts/orders", "ts/auth")]);
    let dup = arch.forbid_edges.iter().find(|r| r.from == "ts/billing" && r.to == "ts/orders").unwrap();
    assert_eq!(dup.id, "forbid:ts/billing->ts/orders");
    assert_eq!(dup.note.as_deref(), Some("yaml duplicate"), "quality.yaml rule wins the duplicate");
    let yaml_rule = arch.forbid_edges.iter().find(|r| r.id == "yaml-forbid").unwrap();
    assert_eq!((yaml_rule.from.as_str(), yaml_rule.to.as_str()), ("ts/orders", "ts/auth"));
    let policy_rule = arch.forbid_edges.iter().find(|r| r.from == "ts/auth" && r.to == "ts/orders").unwrap();
    assert_eq!(policy_rule.id, "forbid:ts/auth->ts/orders");

    assert_eq!(arch.allow_edges.len(), 1, "duplicate allow pair is merged once");
    assert_eq!(arch.allow_edges[0].note.as_deref(), Some("yaml allow"));

    let lock_modules: Vec<&str> = arch.locked_contracts.iter().map(|l| l.module.as_str()).collect();
    assert_eq!(lock_modules, vec!["ts/auth", "ts/orders"]);
    let auth_lock = arch.locked_contracts.iter().find(|l| l.module == "ts/auth").unwrap();
    assert_eq!(auth_lock.note.as_deref(), Some("auth contract"));
    assert_eq!(
        auth_lock.files.get("ts/auth/session.ts"),
        Some(&sha256_hex(&fs::read(root.join("ts/auth/session.ts")).unwrap()))
    );
    let orders_lock = arch.locked_contracts.iter().find(|l| l.module == "ts/orders").unwrap();
    assert_eq!(orders_lock.files.get("ts/orders/order.ts").map(String::as_str), Some("0000"));

    // Enforcement uses the merged rule set.
    let after = assess_at(root, &analyze(root));
    // glob boundary: 4 - 1 (ts/billing -> ts/auth allowed) = 3
    // forbidEdges: ts/billing -> ts/orders fires once; the other two pairs have no imports
    // lockedContracts: ts/auth ok; ts/orders expects hash "0000" -> changed
    assert_eq!(after.metrics.boundary_violations, 5);
    assert_eq!(after.blocking_count, 9);
    assert_eq!(boundary_gate(&after).blocking, 5);

    let forbid_hits = forbidden_findings(&after);
    assert_eq!(forbid_hits.len(), 1);
    assert_eq!(
        forbid_hits[0].fingerprint,
        "forbid-edge:forbid:ts/billing->ts/orders:ts/billing/invoice.ts:ts/orders/order.ts"
    );
    assert!(forbid_hits[0].message.contains("yaml duplicate"), "merged quality rule must be the one enforced: {}", forbid_hits[0].message);

    let lock_hits = lock_findings(&after);
    assert_eq!(lock_hits.len(), 1);
    assert_eq!(lock_hits[0].fingerprint, "locked-contract:ts/orders:ts/orders/order.ts:0000");
    assert_eq!(lock_hits[0].file.as_deref(), Some("ts/orders/order.ts"));
    assert!(lock_hits[0].message.contains("0000"), "message: {}", lock_hits[0].message);
}

#[test]
fn quality_yaml_policy_replacement_wins_for_the_same_lock_module() {
    // When both quality.yaml and the structure policy lock the same module, the policy lock
    // (refreshed by Studio) replaces the quality.yaml one instead of yielding a stale finding.
    let tmp = temp_fixture();
    let root = tmp.path();
    let quality = r#"schemaVersion: "0.2"
profile: universal
architecture:
  lockedContracts:
    - module: ts/auth
      files:
        ts/auth/session.ts: "stale-hash-from-quality-yaml"
gates:
  cycles: block
  boundary: block
  unresolvedImport: block
  largeFile: warn
  secret: block
  moduleWithoutTests: off
"#;
    fs::write(root.join(".autoatlas/quality.yaml"), quality).unwrap();
    let a0 = analyze(root);
    // Before any policy lock exists, the quality.yaml lock is enforced.
    let before = assess_at(root, &a0);
    let hits = lock_findings(&before);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].fingerprint, "locked-contract:ts/auth:ts/auth/session.ts:stale-hash-from-quality-yaml");

    // Studio refreshes the lock -> policy entry takes precedence for the same module.
    apply_studio_ops(root, &a0.project_map, &[lock("ts/auth", None)]).unwrap();
    let cfg = load_config(root).unwrap();
    assert_eq!(cfg.architecture.locked_contracts.len(), 1, "same-module lock is replaced, not duplicated");
    let after = assess_at(root, &analyze(root));
    assert!(lock_findings(&after).is_empty());
    assert_eq!(after.metrics.boundary_violations, 0, "no glob boundary in this quality.yaml");
}

#[test]
fn missing_quality_yaml_still_loads_structure_policy() {
    let tmp = temp_fixture();
    let root = tmp.path();
    fs::remove_file(root.join(".autoatlas/quality.yaml")).unwrap();

    let a0 = analyze(root);
    let cfg0 = load_config(root).unwrap();
    assert!(cfg0.architecture.boundaries.is_empty(), "default config without quality.yaml");
    assert!(cfg0.architecture.forbid_edges.is_empty());

    let report = apply_studio_ops(root, &a0.project_map, &[forbid("ts/billing", "ts/orders", Some("no quality.yaml"))]).unwrap();
    assert!(report.changed);

    // load_config must NOT return early with Config::default() when quality.yaml is missing.
    let cfg = load_config(root).unwrap();
    assert!(cfg.architecture.boundaries.is_empty());
    assert_eq!(cfg.architecture.forbid_edges.len(), 1);
    assert_eq!(cfg.architecture.forbid_edges[0].id, "forbid:ts/billing->ts/orders");
    assert_eq!(cfg.gates.boundary, "block", "other defaults still apply");

    let after = assess_at(root, &analyze(root));
    assert_eq!(after.metrics.boundary_violations, 1);
    assert_eq!(after.blocking_count, 5, "4 cycles + 1 forbidden edge; the glob boundary is gone with quality.yaml");
    let hits = forbidden_findings(&after);
    assert_eq!(hits.len(), 1);
    assert!(hits[0].message.contains("no quality.yaml"));
}

// ---------------------------------------------------------------------------
// Direct config-level rules (quality.yaml only, no policy file)
// ---------------------------------------------------------------------------

#[test]
fn architecture_rules_written_directly_in_quality_yaml_are_enforced_too() {
    let tmp = temp_fixture();
    let root = tmp.path();
    let session_hash = sha256_hex(&fs::read(root.join("ts/auth/session.ts")).unwrap());
    let quality = format!(
        r#"schemaVersion: "0.2"
profile: universal
architecture:
  forbidEdges:
    - id: no-billing-to-auth
      from: ts/billing
      to: ts/auth
      note: direct yaml forbid
  allowEdges:
    - from: ts/billing
      to: ts/orders
  lockedContracts:
    - module: ts/auth
      files:
        ts/auth/session.ts: "{}"
gates:
  cycles: block
  boundary: block
  unresolvedImport: block
  largeFile: warn
  secret: block
  moduleWithoutTests: off
"#,
        session_hash
    );
    fs::write(root.join(".autoatlas/quality.yaml"), &quality).unwrap();
    assert!(!policy_path(root).exists());
    let cfg = load_config(root).unwrap();
    assert_eq!(cfg.architecture.forbid_edges.len(), 1);
    assert_eq!(cfg.architecture.allow_edges.len(), 1);
    assert_eq!(cfg.architecture.locked_contracts.len(), 1);

    let after = assess_at(root, &analyze(root));
    // forbid ts/billing -> ts/auth fires for invoice.ts; the allow entry exempts ts/billing ->
    // ts/orders from nothing here (it is unrelated), and the intact lock produces no finding.
    let hits = forbidden_findings(&after);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].fingerprint, "forbid-edge:no-billing-to-auth:ts/billing/invoice.ts:ts/auth/session.ts");
    assert!(hits[0].message.contains("direct yaml forbid"));
    assert_eq!(after.metrics.boundary_violations, 1);
    assert!(lock_findings(&after).is_empty());

    // An allow entry for the same pair exempts the direct forbid rule.
    let quality2 = quality.replace(
        "  allowEdges:\n    - from: ts/billing\n      to: ts/orders\n",
        "  allowEdges:\n    - from: ts/billing\n      to: ts/auth\n",
    );
    fs::write(root.join(".autoatlas/quality.yaml"), quality2).unwrap();
    let after2 = assess_at(root, &analyze(root));
    assert!(forbidden_findings(&after2).is_empty());
    assert_eq!(after2.metrics.boundary_violations, 0);
}
