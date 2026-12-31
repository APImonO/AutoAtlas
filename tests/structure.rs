use autoatlas::analyze::analyze_repo;
use autoatlas::config::load_config;
use autoatlas::structure::{compile_structure, StudioOp};
use std::path::PathBuf;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples").join("polyglot-demo")
}

fn plan(ops: &[StudioOp]) -> autoatlas::structure::StructurePlan {
    let root = fixture();
    let cfg = load_config(&root).unwrap();
    let a = analyze_repo(&root, &cfg, None).unwrap();
    compile_structure(&a.project_map, &cfg, ops)
}

fn forbid(from: &str, to: &str) -> StudioOp {
    StudioOp::ForbidEdge { from: from.into(), to: to.into(), note: None }
}

#[test]
fn forbid_edge_maps_to_boundary_task_with_violating_and_target_files() {
    let p = plan(&[forbid("ts/billing", "ts/auth")]);
    assert_eq!(p.schema_version, "0.2");
    assert_eq!(p.tasks.len(), 1);
    let t = &p.tasks[0];
    assert_eq!(t.id, "T01");
    assert_eq!(t.kind, "boundary");
    assert!(t.scope.contains(&"ts/billing/invoice.ts".to_string()));
    assert!(t.scope.contains(&"ts/auth/session.ts".to_string()));
    assert!(t.title.contains("ts/billing") && t.title.contains("ts/auth"));

    // no existing edge → warning, no code task
    let empty = plan(&[forbid("ts/billing", "java/src/main/java/com/acme/auth")]);
    assert!(empty.tasks.is_empty());
    assert!(empty.warnings.iter().any(|w| w.contains("no existing dependency")));

    // unknown module → warning
    let unknown = plan(&[forbid("nope/one", "ts/auth")]);
    assert!(unknown.tasks.is_empty());
    assert!(unknown.warnings.iter().any(|w| w.contains("unknown module")));
}

#[test]
fn move_extract_rename_lock_compile_into_ordered_tasks_and_warnings() {
    let p = plan(&[
        StudioOp::MoveFile { file: "ts/billing/invoice.ts".into(), to_module: "ts/ledger".into() },
        StudioOp::ExtractModule { module: "ts/payments".into(), files: vec!["ts/billing/invoice.ts".into(), "missing.ts".into()] },
        StudioOp::RenameModule { from: "ts/orders".into(), to: "ts/checkout".into() },
        StudioOp::LockContract { module: "ts/auth".into(), note: Some("public API frozen".into()) },
        StudioOp::AllowEdge { from: "ts/orders".into(), to: "ts/billing".into() },
    ]);
    let kinds: Vec<&str> = p.tasks.iter().map(|t| t.kind.as_str()).collect();
    assert_eq!(kinds, vec!["structure", "refactor", "refactor"]);
    let t1 = &p.tasks[0];
    assert_eq!(t1.title, "Extract module ts/payments from 1 file(s)");
    assert!(p.warnings.iter().any(|w| w.contains("missing.ts")));
    assert!(p.warnings.iter().any(|w| w.contains("LOCKED contract \"ts/auth\"")));
    assert!(p.warnings.iter().any(|w| w.contains("Policy note")));

    let rename = p.tasks.iter().find(|t| t.title.contains("Rename module ts/orders")).unwrap();
    assert!(rename.scope.contains(&"ts/orders/order.ts".to_string()));
    let mv = p.tasks.iter().find(|t| t.title.contains("Move ts/billing/invoice.ts")).unwrap();
    assert_eq!(mv.scope, vec!["ts/billing/invoice.ts".to_string()]);

    // Extract (T01) and MoveFile share a file → move depends on extract
    assert!(mv.depends_on.contains(&t1.id.clone()), "expected DAG dependency, got {:?}", mv.depends_on);

    let locked_only = plan(&[StudioOp::LockContract { module: "ts/auth".into(), note: None }]);
    assert!(locked_only.tasks.is_empty());
}

#[test]
fn compile_is_deterministic_across_op_order() {
    let a = vec![
        forbid("ts/billing", "ts/auth"),
        StudioOp::RenameModule { from: "ts/orders".into(), to: "ts/checkout".into() },
        StudioOp::MoveFile { file: "ts/billing/invoice.ts".into(), to_module: "ts/ledger".into() },
    ];
    let mut b = a.clone();
    b.reverse();
    let pa = plan(&a);
    let pb = plan(&b);
    assert_eq!(serde_json::to_value(&pa.tasks).unwrap(), serde_json::to_value(&pb.tasks).unwrap());
    assert_eq!(pa.summary, pb.summary);
}

#[test]
fn ops_deserialize_from_studio_camel_case_json() {
    let v = serde_json::json!([
        {"type": "forbidEdge", "from": "ts/billing", "to": "ts/auth"},
        {"type": "allowEdge", "from": "a", "to": "b"},
        {"type": "moveFile", "file": "ts/billing/invoice.ts", "toModule": "ts/ledger"},
        {"type": "renameModule", "from": "ts/orders", "to": "ts/checkout"},
        {"type": "extractModule", "module": "ts/payments", "files": ["ts/billing/invoice.ts"]},
        {"type": "lockContract", "module": "ts/auth"}
    ]);
    let ops: Vec<StudioOp> = serde_json::from_value(v).unwrap();
    assert_eq!(ops.len(), 6);
    match &ops[0] {
        StudioOp::ForbidEdge { from, to, .. } => { assert_eq!(from, "ts/billing"); assert_eq!(to, "ts/auth"); }
        _ => panic!("wrong variant"),
    }
    match &ops[2] {
        StudioOp::MoveFile { to_module, .. } => assert_eq!(to_module, "ts/ledger"),
        _ => panic!("wrong variant"),
    }
}
