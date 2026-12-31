use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use autoatlas::analyze::analyze_repo;
use autoatlas::assess::{assess_repo, load_baseline, write_baseline};
use autoatlas::config::load_config;
use autoatlas::model::ImportKind;
use autoatlas::prompt::{generate_prompt, PromptOptions};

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

#[test]
fn analyze_resolves_imports_for_all_four_language_families() {
    let tmp = temp_fixture();
    let cfg = load_config(tmp.path()).unwrap();
    let a = analyze_repo(tmp.path(), &cfg, Some("2026-01-01T00:00:00Z".into())).unwrap();
    let pm = &a.project_map;

    assert_eq!(pm.languages.len(), 4, "four adapter families should be detected: {:?}", pm.languages.keys().collect::<Vec<_>>());
    assert_eq!(pm.languages.get("TypeScript / JavaScript"), Some(&4));
    assert_eq!(pm.languages.get("Python"), Some(&5));
    assert_eq!(pm.languages.get("Java / Kotlin"), Some(&4));
    assert_eq!(pm.languages.get("C / C++"), Some(&5));
    assert_eq!(pm.stats.source_files, 18);

    let file = |p: &str| pm.files.iter().find(|f| f.path == p).unwrap();
    let contains = |p: &str, target: &str| {
        file(p).imports.iter().any(|i| i.kind == ImportKind::Internal && i.resolved.as_deref() == Some(target))
    };

    assert!(contains("ts/billing/invoice.ts", "ts/auth/session.ts"));
    assert!(contains("ts/billing/invoice.ts", "ts/orders/order.ts"));
    assert!(contains("ts/orders/order.ts", "ts/billing/invoice.ts"));
    assert!(contains("python/app/billing/invoice.py", "python/app/auth/session.py"));
    assert!(contains("python/app/billing/invoice.py", "python/app/orders/order.py"));
    assert!(contains("python/app/orders/order.py", "python/app/billing/invoice.py"));
    assert!(contains("java/src/main/java/com/acme/billing/Invoice.java", "java/src/main/java/com/acme/auth/Session.java"));
    assert!(contains("java/src/main/java/com/acme/orders/Order.java", "java/src/main/java/com/acme/billing/Invoice.java"));
    assert!(contains("java/src/main/kotlin/com/acme/orders/OrderExt.kt", "java/src/main/java/com/acme/billing/Invoice.java"));
    assert!(contains("cpp/src/billing/invoice.hpp", "cpp/src/orders/order.hpp"));
    assert!(contains("cpp/src/orders/order.hpp", "cpp/src/billing/invoice.hpp"));
    assert!(contains("cpp/src/billing/invoice.cpp", "cpp/include/auth/session.hpp"));

    let unresolved: usize = pm.files.iter().flat_map(|f| &f.imports).filter(|i| i.kind == ImportKind::Unresolved).count();
    assert_eq!(unresolved, 0, "no unresolved imports expected in the demo");
    assert_eq!(pm.language_coverage.len(), 4);
    assert!(pm.language_coverage.iter().all(|c| c.capabilities.imports && !c.capabilities.complexity));
    assert!(a.graph.edges.iter().any(|e| e.from == "mod:python/app/billing" && e.to == "mod:python/app/auth"));
    assert!(a.graph.edges.iter().any(|e| e.from == "mod:cpp/src/billing" && e.to == "mod:cpp/src/orders"));
    assert!(a.graph.edges.iter().any(|e| e.from == "mod:ts/billing" && e.to == "mod:ts/auth"));
}

#[test]
fn assess_is_multilingual_blocked_with_deterministic_findings_and_baseline() {
    let tmp = temp_fixture();
    let cfg = load_config(tmp.path()).unwrap();
    let a = analyze_repo(tmp.path(), &cfg, None).unwrap();
    let r1 = assess_repo(tmp.path(), &a, &cfg, None, Some("2026-01-01T00:00:01Z".into())).unwrap();

    assert_eq!(r1.verdict, "BLOCKED");
    assert_eq!(r1.blocking_count, 8, "4 cycles + 4 boundary violations");
    assert_eq!(r1.advisory_count, 1, "one large python fixture file");
    let mut rule_ids: Vec<&str> = r1.findings.iter().filter(|f| f.blocking).map(|f| f.rule_id.as_str()).collect();
    rule_ids.sort();
    assert_eq!(rule_ids, vec!["boundary", "boundary", "boundary", "boundary", "cycles", "cycles", "cycles", "cycles"]);
    assert!(r1.findings.iter().any(|f| f.rule_id == "largeFile" && !f.blocking));
    assert_eq!(r1.metrics.cycles, 4);
    assert_eq!(r1.metrics.boundary_violations, 4);
    assert_eq!(r1.metrics.unresolved_imports, 0);
    assert_eq!(r1.metrics.max_file_lines, 411);
    assert_eq!(r1.metrics.languages, 4);
    assert_eq!(r1.metrics.test_files, 2);

    // no language is silently treated as fully checked
    assert!(r1.unknowns.iter().any(|u| u.contains("not executed")));
    assert!(r1.dimensions.iter().any(|d| d.id == "architecture" && d.status == "checked"));
    assert!(r1.dimensions.iter().any(|d| d.id == "performance" && d.status == "not_run"));

    let a2 = analyze_repo(tmp.path(), &cfg, None).unwrap();
    let r2 = assess_repo(tmp.path(), &a2, &cfg, None, Some("2026-01-01T00:02:00Z".into())).unwrap();
    let fps1: Vec<&str> = r1.findings.iter().map(|f| f.fingerprint.as_str()).collect();
    let fps2: Vec<&str> = r2.findings.iter().map(|f| f.fingerprint.as_str()).collect();
    assert_eq!(fps1, fps2);
    assert_eq!(r1.verdict, r2.verdict);

    // baseline freezes existing findings
    let fps: Vec<String> = r1.findings.iter().map(|f| f.fingerprint.clone()).collect();
    write_baseline(tmp.path(), &fps).unwrap();
    let baseline = load_baseline(tmp.path()).unwrap();
    let r3 = assess_repo(tmp.path(), &a, &cfg, Some(&baseline), None).unwrap();
    assert_eq!(r3.blocking_count, 0);
    assert_eq!(r3.verdict, "PASS_WITH_ADVISORY");
    assert!(r3.findings.iter().all(|f| f.freshness == "existing"));
}

#[test]
fn prompt_is_language_neutral_and_includes_dependency_context() {
    let tmp = temp_fixture();
    let cfg = load_config(tmp.path()).unwrap();
    let a = analyze_repo(tmp.path(), &cfg, None).unwrap();
    let g = generate_prompt(
        &a,
        &cfg,
        &PromptOptions {
            goal: "Break the billing/auth boundary and the invoice/order cycle without changing public APIs".into(),
            modules: vec!["python/app/billing".into()],
            scopes: vec![],
            id: Some("T-test".into()),
            max_context_chars: None,
            created_at: Some("2026-01-01T00:00:00Z".into()),
        },
    )
    .unwrap();
    assert_eq!(g.id, "T-test");
    assert_eq!(g.scope, vec!["python/app/billing/invoice.py"]);
    for section in ["## ROLE", "## TASK", "## SCOPE", "## READ", "## INVARIANTS", "## DONE WHEN", "## FORBIDDEN", "## OUTPUT"] {
        assert!(g.prompt.contains(section), "missing section {}", section);
    }
    assert!(g.prompt.contains("python/app/auth/session.py"), "direct dependency should be in context");
    assert!(g.prompt.contains("python/app/orders/order.py"), "cycle partner should be in context");
    assert!(g.prompt.contains("python/tests/test_invoice.py"), "test context should be included");
    assert!(g.prompt.contains("billing-no-auth"), "boundary rule should be an invariant");
    assert!(g.prompt.contains("atlas gate ."));
    assert!(g.included.iter().any(|c| c.role == "dependency"));
    assert!(g.included.iter().any(|c| c.role == "test"));
}

#[test]
fn cli_end_to_end_baseline_gate_and_prompt() {
    let tmp = temp_fixture();
    let root = tmp.path();
    let exe = env!("CARGO_BIN_EXE_atlas");
    let run = |args: &[&str]| Command::new(exe).args(args).current_dir(root).output().unwrap();

    let r = run(&["analyze", "."]);
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    assert!(root.join(".autoatlas/project.map.json").exists());
    assert!(root.join(".autoatlas/dependency.graph.json").exists());

    let r = run(&["gate", ".", "--quiet"]);
    assert_eq!(r.status.code(), Some(1), "fresh multilingual repo must be blocked");

    let r = run(&["prompt", ".", "--goal", "Break the billing dependency", "--module", "python/app/billing", "--id", "T-e2e"]);
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    assert!(root.join(".autoatlas/prompts/T-e2e.md").exists());
    assert!(root.join(".autoatlas/tasks/T-e2e.yaml").exists());

    let r = run(&["baseline", "set", "."]);
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    assert!(root.join(".autoatlas/baseline.json").exists());

    let r = run(&["gate", "."]);
    assert!(r.status.success(), "gate after baseline should pass: {}", String::from_utf8_lossy(&r.stdout));
    assert!(String::from_utf8_lossy(&r.stdout).contains("PASS_WITH_ADVISORY"));

    let r = run(&["gate", ".", "--no-baseline", "--quiet"]);
    assert_eq!(r.status.code(), Some(1));

    let r = run(&["nope"]);
    assert_eq!(r.status.code(), Some(2));
}
