//! R2c / S2-05: structure plan versioning — deterministic planHash, baseCommit and immutable
//! per-hash archives in Studio's compile path.

use autoatlas::analyze::analyze_repo;
use autoatlas::config::load_config;
use autoatlas::structure::{
    compile_structure, compile_structure_at, compile_structure_with_base, git_base_commit, StudioOp,
    StructurePlan,
};
use autoatlas::studio::compile_value;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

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

/// Copy the demo fixture into a fresh temp dir and drop generated plan/policy artifacts so every
/// test starts from a clean version history.
fn temp_fixture() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    copy_dir(&fixture(), tmp.path());
    let auto = tmp.path().join(".autoatlas");
    for rel in ["structure-policy.yaml", "structure-plan.json"] {
        let p = auto.join(rel);
        if p.exists() {
            fs::remove_file(&p).unwrap();
        }
    }
    for rel in ["structure-plans", "prompts", "tasks"] {
        let p = auto.join(rel);
        if p.exists() {
            fs::remove_dir_all(&p).unwrap();
        }
    }
    tmp
}

fn forbid(from: &str, to: &str) -> StudioOp {
    StudioOp::ForbidEdge { from: from.into(), to: to.into(), note: None }
}

fn move_file(file: &str, to_module: &str) -> StudioOp {
    StudioOp::MoveFile { file: file.into(), to_module: to_module.into() }
}

fn read_json(path: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

// ---------------------------------------------------------------------------------------------
// 1. planHash: deterministic, time-independent, commit-bound; legacy JSON still deserializes.
// ---------------------------------------------------------------------------------------------

#[test]
fn plan_hash_is_deterministic_content_addressed_and_commit_bound() {
    let tmp = temp_fixture();
    let cfg = load_config(tmp.path()).unwrap();
    // Two analyses of the same tree with very different generatedAt timestamps.
    let a = analyze_repo(tmp.path(), &cfg, Some("2001-01-01T00:00:00Z".into())).unwrap();
    let b = analyze_repo(tmp.path(), &cfg, Some("2031-12-31T23:59:59Z".into())).unwrap();
    assert_ne!(a.project_map.generated_at, b.project_map.generated_at);

    let ops_a = vec![forbid("ts/billing", "ts/auth"), move_file("ts/billing/invoice.ts", "ts/ledger")];
    let p1 = compile_structure(&a.project_map, &cfg, &ops_a);
    let p2 = compile_structure(&b.project_map, &cfg, &ops_a);

    assert_eq!(p1.plan_hash.len(), 64);
    assert!(p1.plan_hash.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
    assert_eq!(p1.plan_hash, p2.plan_hash, "hash must not depend on the analysis timestamp");
    assert_eq!(p1.content_hash(), p1.plan_hash);
    assert!(p1.hash_is_valid());
    assert!(p1.base_commit.is_none(), "non-git fixture has no base commit");
    assert!(p1.tasks.len() == 2);

    // Serialized shape: planHash is present, baseCommit is omitted when unknown.
    let v = serde_json::to_value(&p1).unwrap();
    assert_eq!(v["planHash"], p1.plan_hash);
    assert!(v.get("baseCommit").is_none());
    assert_eq!(v["schemaVersion"], "0.2");
    assert!(v["tasks"].is_array());

    // Different ops -> different hash.
    let ops_b = vec![forbid("ts/billing", "ts/auth")];
    let pb = compile_structure(&a.project_map, &cfg, &ops_b);
    assert_ne!(pb.plan_hash, p1.plan_hash);
    assert_ne!(pb.summary, p1.summary);

    // Same ops but a different baseCommit -> different hash. Same commit -> same hash.
    let c1 = compile_structure_with_base(&a.project_map, &cfg, &ops_a, Some("a".repeat(40)));
    let c1_again = compile_structure_with_base(&a.project_map, &cfg, &ops_a, Some("a".repeat(40)));
    let c2 = compile_structure_with_base(&a.project_map, &cfg, &ops_a, Some("b".repeat(40)));
    assert_eq!(c1.base_commit.as_deref(), Some("a".repeat(40).as_str()));
    assert_eq!(c1.plan_hash, c1_again.plan_hash);
    assert_ne!(c1.plan_hash, c2.plan_hash);
    assert_ne!(c1.plan_hash, p1.plan_hash, "adding a baseCommit changes the material");
    assert_eq!(c1.plan_hash, c1.content_hash());
    assert!(c1.hash_is_valid());
    assert_eq!(serde_json::to_value(&c1).unwrap()["baseCommit"], "a".repeat(40));

    // Backward compatibility: a plan written before S2-05 (no planHash / baseCommit) still loads.
    let mut legacy = v.clone();
    {
        let obj = legacy.as_object_mut().unwrap();
        obj.remove("planHash");
        obj.remove("baseCommit");
    }
    let parsed: StructurePlan = serde_json::from_value(legacy).unwrap();
    assert_eq!(parsed.plan_hash, "");
    assert!(parsed.base_commit.is_none());
    assert!(!parsed.hash_is_valid());
    assert_eq!(parsed.tasks.len(), p1.tasks.len());
    assert_eq!(parsed.summary, p1.summary);
}

// ---------------------------------------------------------------------------------------------
// 2. compile_value: immutable archive per hash, index dedupe, latest stays compatible.
// ---------------------------------------------------------------------------------------------

#[test]
fn compile_value_archives_each_hash_immutably_and_keeps_latest_compatible() {
    let tmp = temp_fixture();
    let root = tmp.path();
    let auto = root.join(".autoatlas");
    let plans = auto.join("structure-plans");

    let ops_a = vec![forbid("ts/billing", "ts/auth"), move_file("ts/billing/invoice.ts", "ts/ledger")];

    // ---- first compile of plan A -----------------------------------------------------------------
    let v1 = compile_value(root, &ops_a).unwrap();
    let h1 = v1["plan"]["planHash"].as_str().unwrap().to_string();
    assert_eq!(h1.len(), 64);
    assert!(h1.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
    assert!(v1["plan"]["baseCommit"].is_null(), "non-git fixture must not invent a baseCommit");
    assert_eq!(v1["plan"]["schemaVersion"], "0.2");
    assert_eq!(v1["plan"]["tasks"].as_array().unwrap().len(), 2);
    assert_eq!(v1["prompts"].as_array().unwrap().len(), 2);
    // Response prompt shape is unchanged: exactly {id,title,prompt,scope}.
    for p in v1["prompts"].as_array().unwrap() {
        let obj = p.as_object().unwrap();
        let mut keys: Vec<&str> = obj.keys().map(|k| k.as_str()).collect();
        keys.sort();
        assert_eq!(keys, vec!["id", "prompt", "scope", "title"]);
    }
    assert_eq!(v1["policy"]["changed"], true);

    // Immutable plan archive equals the returned plan value.
    let archive_plan = plans.join(format!("{}.json", h1));
    assert!(archive_plan.is_file(), "archive plan missing: {}", archive_plan.display());
    let archived = read_json(&archive_plan);
    assert_eq!(archived, v1["plan"]);
    assert_eq!(archived["planHash"], h1);
    assert_eq!(archived["tasks"].as_array().unwrap().len(), 2);

    // Archived prompt/task artifacts exist for every task and match the first compile's latest files.
    let archive_prompt_t01 = plans.join(&h1).join("prompts").join("T01.md");
    let archive_task_t01 = plans.join(&h1).join("tasks").join("T01.yaml");
    assert!(archive_prompt_t01.is_file());
    assert!(archive_task_t01.is_file());
    assert!(plans.join(&h1).join("prompts").join("T02.md").is_file());
    assert!(plans.join(&h1).join("tasks").join("T02.yaml").is_file());
    let first_latest_t01 = fs::read(auto.join("prompts").join("T01.md")).unwrap();
    let first_latest_t02 = fs::read(auto.join("prompts").join("T02.md")).unwrap();
    let first_latest_task_t01 = fs::read(auto.join("tasks").join("T01.yaml")).unwrap();
    assert_eq!(fs::read(&archive_prompt_t01).unwrap(), first_latest_t01);
    assert_eq!(fs::read(plans.join(&h1).join("prompts").join("T02.md")).unwrap(), first_latest_t02);
    assert_eq!(fs::read(&archive_task_t01).unwrap(), first_latest_task_t01);
    assert!(String::from_utf8_lossy(&first_latest_t01).contains("ts/ledger"));
    // latest structure-plan.json points at the same plan as the archive.
    assert_eq!(fs::read_to_string(auto.join("structure-plan.json")).unwrap(), fs::read_to_string(&archive_plan).unwrap());

    // Index: one entry, newest-first array, documented fields.
    let index_path = plans.join("index.json");
    let idx1 = read_json(&index_path);
    let idx1 = idx1.as_array().unwrap();
    assert_eq!(idx1.len(), 1);
    assert_eq!(idx1[0]["planHash"], h1);
    assert_eq!(idx1[0]["taskCount"], 2);
    assert_eq!(idx1[0]["summary"], v1["plan"]["summary"]);
    assert!(idx1[0].get("baseCommit").is_none());
    let compiled_at = idx1[0]["compiledAt"].as_str().unwrap().to_string();
    assert!(compiled_at.len() >= 20 && compiled_at.ends_with('Z') && compiled_at.contains('T'), "compiledAt: {}", compiled_at);

    // Snapshot everything that must remain byte-identical for hash #1.
    let snap_archive_plan = fs::read(&archive_plan).unwrap();
    let snap_archive_prompt_t01 = fs::read(&archive_prompt_t01).unwrap();
    let snap_archive_task_t01 = fs::read(&archive_task_t01).unwrap();
    let snap_index = fs::read(&index_path).unwrap();
    let snap_latest_plan = fs::read(auto.join("structure-plan.json")).unwrap();

    // ---- same ops + same repo state -> same hash, same archive, same index ------------------------
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let v2 = compile_value(root, &ops_a).unwrap();
    assert_eq!(v2["plan"], v1["plan"]);
    assert_eq!(v2["plan"]["planHash"], h1);
    assert_eq!(fs::read(&archive_plan).unwrap(), snap_archive_plan, "archive plan must never be rewritten");
    assert_eq!(fs::read(&archive_prompt_t01).unwrap(), snap_archive_prompt_t01, "archived prompt must never be rewritten");
    assert_eq!(fs::read(&archive_task_t01).unwrap(), snap_archive_task_t01, "archived task must never be rewritten");
    assert_eq!(fs::read(&index_path).unwrap(), snap_index, "same hash must not be duplicated or refresh compiledAt");
    assert_eq!(fs::read(auto.join("structure-plan.json")).unwrap(), snap_latest_plan, "latest plan bytes stay identical");
    // Latest prompts keep the legacy behaviour: regenerated, so the `Generated:` timestamp moves on.
    // The archive keeps the prompt exactly as it was at the first compile of this hash.
    let second_latest_t02 = fs::read(auto.join("prompts").join("T02.md")).unwrap();
    assert_ne!(second_latest_t02, first_latest_t02, "latest prompt is regenerated with a fresh timestamp");
    assert_eq!(fs::read(plans.join(&h1).join("prompts").join("T02.md")).unwrap(), first_latest_t02);

    // ---- different ops -> new hash, old archive untouched, latest overwritten ---------------------
    let ops_b = vec![forbid("ts/billing", "ts/auth"), move_file("ts/billing/invoice.ts", "ts/payments")];
    let v3 = compile_value(root, &ops_b).unwrap();
    let h2 = v3["plan"]["planHash"].as_str().unwrap().to_string();
    assert_ne!(h2, h1);
    assert_eq!(v3["plan"]["tasks"][0]["id"], "T01");

    let archive_plan_2 = plans.join(format!("{}.json", h2));
    assert!(archive_plan_2.is_file());
    let archived2 = read_json(&archive_plan_2);
    assert_eq!(archived2, v3["plan"]);
    let new_arch_prompt_t01 = fs::read_to_string(plans.join(&h2).join("prompts").join("T01.md")).unwrap();
    let new_arch_task_t01 = fs::read_to_string(plans.join(&h2).join("tasks").join("T01.yaml")).unwrap();
    assert!(new_arch_prompt_t01.contains("ts/payments"));
    assert!(!new_arch_prompt_t01.contains("ts/ledger"));
    assert!(new_arch_task_t01.contains("ts/payments"));

    // Old plan + old prompt/task are still there, unchanged, with the old goal text.
    assert_eq!(fs::read(&archive_plan).unwrap(), snap_archive_plan);
    assert_eq!(fs::read(&archive_prompt_t01).unwrap(), snap_archive_prompt_t01);
    assert_eq!(fs::read(&archive_task_t01).unwrap(), snap_archive_task_t01);
    assert!(String::from_utf8_lossy(&snap_archive_prompt_t01).contains("ts/ledger"));

    // Latest prompt for T01 now belongs to plan B; the archive of plan A did not follow.
    let latest_prompt_t01 = fs::read_to_string(auto.join("prompts").join("T01.md")).unwrap();
    assert!(latest_prompt_t01.contains("ts/payments"));
    assert!(!latest_prompt_t01.contains("ts/ledger"));
    assert_ne!(latest_prompt_t01, String::from_utf8(snap_archive_prompt_t01.clone()).unwrap());
    assert_eq!(latest_prompt_t01, new_arch_prompt_t01, "new archive captures the prompt that became latest");

    // Latest structure-plan.json = new hash, byte-identical to the new archive.
    assert_eq!(fs::read_to_string(auto.join("structure-plan.json")).unwrap(), fs::read_to_string(&archive_plan_2).unwrap());
    assert_eq!(read_json(&auto.join("structure-plan.json"))["planHash"], h2);

    // Index: newest first, both retained, old compiledAt untouched.
    let idx_after = read_json(&index_path);
    let idx_after = idx_after.as_array().unwrap();
    assert_eq!(idx_after.len(), 2);
    assert_eq!(idx_after[0]["planHash"], h2);
    assert_eq!(idx_after[0]["taskCount"], 2);
    assert_eq!(idx_after[0]["summary"], v3["plan"]["summary"]);
    assert_eq!(idx_after[1]["planHash"], h1);
    assert_eq!(idx_after[1]["compiledAt"], compiled_at);
    assert_eq!(idx_after[1]["summary"], v1["plan"]["summary"]);

    // ---- compiling old ops again: old hash is reused, not re-archived or re-indexed --------------
    let v4 = compile_value(root, &ops_a).unwrap();
    assert_eq!(v4["plan"]["planHash"], h1);
    let idx_final = read_json(&index_path);
    let idx_final = idx_final.as_array().unwrap();
    assert_eq!(idx_final.len(), 2, "recompiling an old hash must not append or reorder index entries");
    assert_eq!(idx_final[0]["planHash"], h2);
    assert_eq!(idx_final[1]["planHash"], h1);
    assert_eq!(idx_final[1]["compiledAt"], compiled_at);
    assert_eq!(fs::read(&archive_plan).unwrap(), snap_archive_plan);
    assert_eq!(fs::read(&archive_prompt_t01).unwrap(), snap_archive_prompt_t01);
    assert_eq!(fs::read(&archive_task_t01).unwrap(), snap_archive_task_t01);
    // ...while the latest prompt follows the newest compile again.
    let latest_after = fs::read_to_string(auto.join("prompts").join("T01.md")).unwrap();
    assert!(latest_after.contains("ts/ledger"));
    assert!(!latest_after.contains("ts/payments"));
    assert_eq!(read_json(&auto.join("structure-plan.json"))["planHash"], h1);
}

// ---------------------------------------------------------------------------------------------
// 3. A write failure is an error, not a silent "compiled" response.
// ---------------------------------------------------------------------------------------------

#[test]
fn compile_value_returns_err_when_archive_cannot_be_written() {
    let tmp = temp_fixture();
    let root = tmp.path();
    // Block `.autoatlas/structure-plans` with a regular file so the archive dir cannot be created.
    fs::write(root.join(".autoatlas").join("structure-plans"), b"not a directory").unwrap();
    let ops = vec![forbid("ts/billing", "ts/auth")];
    let err = compile_value(root, &ops).expect_err("archive write failure must surface as Err");
    let msg = format!("{:#}", err);
    assert!(msg.contains("structure-plans"), "unexpected error message: {}", msg);
    // Nothing may claim the archive exists after the failed write.
    let plans = root.join(".autoatlas").join("structure-plans");
    assert!(plans.is_file());
}

// ---------------------------------------------------------------------------------------------
// 4. baseCommit: bound to full git HEAD when git works; absent without git.
// ---------------------------------------------------------------------------------------------

fn git(dir: &Path, args: &[&str]) -> Option<Output> {
    Command::new("git")
        .args(args)
        .current_dir(dir)
        // Isolate from system/global git config and never prompt; identity is supplied per command.
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", if cfg!(windows) { "NUL" } else { "/dev/null" })
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .ok()
}

fn git_ok(dir: &Path, args: &[&str]) -> bool {
    git(dir, args).map(|o| o.status.success()).unwrap_or(false)
}

fn git_stdout(dir: &Path, args: &[&str]) -> String {
    git(dir, args).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}

#[test]
fn base_commit_binds_git_head_when_git_is_available() {
    let tmp = temp_fixture();
    let root = tmp.path();
    if !git_ok(root, &["--version"]) {
        eprintln!("skipping base_commit_binds_git_head_when_git_is_available: git is not on PATH");
        return;
    }
    if !git_ok(root, &["init", "-q"]) {
        eprintln!("skipping base_commit_binds_git_head_when_git_is_available: git init failed");
        return;
    }
    let commit = |msg: &str| -> bool {
        git_ok(root, &["add", "-A"])
            && git_ok(
                root,
                &[
                    "-c", "user.name=AutoAtlas Test",
                    "-c", "user.email=autoatlas-test@example.invalid",
                    "-c", "commit.gpgsign=false",
                    "commit", "--no-verify", "-q", "-m", msg,
                ],
            )
    };
    assert!(
        commit("init fixture"),
        "git commit failed in temp fixture; status: {}",
        git_stdout(root, &["status", "--short"])
    );
    let head1 = git_stdout(root, &["rev-parse", "HEAD"]).to_ascii_lowercase();
    assert_eq!(git_base_commit(root).as_deref(), Some(head1.as_str()));
    assert!(head1.len() >= 40 && head1.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));

    let ops = vec![forbid("ts/billing", "ts/auth"), move_file("ts/billing/invoice.ts", "ts/ledger")];
    let plans = root.join(".autoatlas").join("structure-plans");

    let v1 = compile_value(root, &ops).unwrap();
    let h1 = v1["plan"]["planHash"].as_str().unwrap().to_string();
    assert_eq!(v1["plan"]["baseCommit"], head1, "Studio path must bind the full `git rev-parse HEAD`");
    assert!(plans.join(format!("{}.json", h1)).is_file());
    let idx1 = read_json(&plans.join("index.json"));
    let idx1 = idx1.as_array().unwrap();
    assert_eq!(idx1.len(), 1);
    assert_eq!(idx1[0]["baseCommit"], head1);
    assert_eq!(idx1[0]["planHash"], h1);

    // Same HEAD + same ops -> same hash, archive and index untouched.
    let snap_archive = fs::read(plans.join(format!("{}.json", h1))).unwrap();
    let snap_index = fs::read(plans.join("index.json")).unwrap();
    let v2 = compile_value(root, &ops).unwrap();
    assert_eq!(v2["plan"]["planHash"], h1);
    assert_eq!(v2["plan"]["baseCommit"], head1);
    assert_eq!(fs::read(plans.join(format!("{}.json", h1))).unwrap(), snap_archive);
    assert_eq!(fs::read(plans.join("index.json")).unwrap(), snap_index);

    // A new commit with the SAME ops changes baseCommit -> new planHash; the old archive survives.
    fs::write(root.join("VERSION_NOTE.txt"), "second commit\n").unwrap();
    assert!(commit("second commit"), "second git commit failed: {}", git_stdout(root, &["status", "--short"]));
    let head2 = git_base_commit(root).unwrap();
    assert_ne!(head1, head2);
    let v3 = compile_value(root, &ops).unwrap();
    let h2 = v3["plan"]["planHash"].as_str().unwrap().to_string();
    assert_eq!(v3["plan"]["baseCommit"], head2);
    assert_ne!(h2, h1);
    assert!(plans.join(format!("{}.json", h1)).is_file(), "old archive must survive a new commit");
    assert!(plans.join(format!("{}.json", h2)).is_file());
    let idx2 = read_json(&plans.join("index.json"));
    let idx2 = idx2.as_array().unwrap();
    assert_eq!(idx2.len(), 2);
    assert_eq!(idx2[0]["planHash"], h2);
    assert_eq!(idx2[0]["baseCommit"], head2);
    assert_eq!(idx2[1]["planHash"], h1);
    assert_eq!(idx2[1]["baseCommit"], head1);

    // compile_structure_at also binds the full HEAD and yields the same hash as Studio's path.
    let cfg = load_config(root).unwrap();
    let analysis = analyze_repo(root, &cfg, None).unwrap();
    let direct = compile_structure_at(&analysis.project_map, &cfg, &ops, root);
    assert_eq!(direct.base_commit.as_deref(), Some(head2.as_str()));
    assert_eq!(direct.plan_hash, h2);
    assert!(direct.hash_is_valid());
    // Bare compile_structure has no repo root: it binds only the commit recorded by analysis
    // (short HEAD), so its hash material differs from the full-HEAD Studio path by design.
    let bare = compile_structure(&analysis.project_map, &cfg, &ops);
    assert_eq!(bare.base_commit, analysis.project_map.commit);
    if let Some(short) = &bare.base_commit {
        assert!(head2.starts_with(short.as_str()), "analyzed commit {} should be a prefix of {}", short, head2);
    }
    assert_ne!(bare.plan_hash, h2);
}

// ---------------------------------------------------------------------------------------------
// 5. DAG: scope-intersection edges, sorted + deduplicated, canonical (not input op) order.
// ---------------------------------------------------------------------------------------------

#[test]
fn depends_on_is_sorted_deduplicated_and_scope_based() {
    let tmp = temp_fixture();
    let cfg = load_config(tmp.path()).unwrap();
    let a = analyze_repo(tmp.path(), &cfg, None).unwrap();
    let ops = vec![
        StudioOp::ExtractModule { module: "ts/payments".into(), files: vec!["ts/billing/invoice.ts".into()] },
        move_file("ts/billing/invoice.ts", "ts/ledger"),
        forbid("ts/billing", "ts/auth"),
    ];
    let p = compile_structure(&a.project_map, &cfg, &ops);
    let kinds: Vec<&str> = p.tasks.iter().map(|t| t.kind.as_str()).collect();
    assert_eq!(kinds, vec!["structure", "refactor", "boundary"]);
    let ids: Vec<&str> = p.tasks.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids, vec!["T01", "T02", "T03"]);
    // T01 extract, T02 move, T03 forbid all touch ts/billing/invoice.ts -> a chain of scope edges.
    assert_eq!(p.tasks[0].depends_on, Vec::<String>::new());
    assert_eq!(p.tasks[1].depends_on, vec!["T01".to_string()]);
    assert_eq!(p.tasks[2].depends_on, vec!["T01".to_string(), "T02".to_string()]);

    for (i, t) in p.tasks.iter().enumerate() {
        // Sorted ascending + unique (no duplicate ids even when several scope files overlap).
        let mut sorted = t.depends_on.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted, t.depends_on, "dependsOn must be sorted and deduplicated: {:?}", t.depends_on);
        // Edge <=> the earlier canonical task shares at least one scope file; nothing else is inferred.
        for j in 0..i {
            let shared = p.tasks[j].scope.iter().any(|s| t.scope.contains(s));
            assert_eq!(
                shared,
                t.depends_on.contains(&p.tasks[j].id),
                "task {} vs earlier {}: shared scope = {}, deps = {:?}",
                t.id,
                p.tasks[j].id,
                shared,
                t.depends_on
            );
        }
        for dep in &t.depends_on {
            let j = p.tasks.iter().position(|x| &x.id == dep).expect("dependency id must exist");
            assert!(j < i, "dependency must point at an earlier canonical task");
        }
    }

    // Reversing the input op order leaves the canonical task list + DAG unchanged (existing
    // determinism guarantee). The raw ops list is hash material, so the two inputs hash differently.
    let mut rev = ops.clone();
    rev.reverse();
    let pr = compile_structure(&a.project_map, &cfg, &rev);
    assert_eq!(serde_json::to_value(&p.tasks).unwrap(), serde_json::to_value(&pr.tasks).unwrap());
    assert_eq!(p.summary, pr.summary);
    assert_ne!(p.plan_hash, pr.plan_hash);
}
