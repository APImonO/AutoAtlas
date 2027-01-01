//! B4 human review annotations: separate `.autoatlas/reviews.json` store merged by the
//! evidence projection; reviews are human input and never change gate verdict/findings.

use std::fs;
use std::path::{Path, PathBuf};

use autoatlas::review::{load_reviews, set_review, REVIEWS_REL};
use autoatlas::studio::{evidence_value, state_value};
use serde_json::Value;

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
    tmp
}

fn first_blocked_finding(ev: &Value) -> (String, String) {
    let nodes = ev["nodes"].as_array().unwrap();
    let by_id: std::collections::HashMap<&str, &Value> =
        nodes.iter().map(|n| (n["id"].as_str().unwrap(), n)).collect();
    for n in nodes {
        if n["kind"] == "module" && n["status"] == "blocked" {
            for child in n["childIds"].as_array().cloned().unwrap_or_default() {
                let c = by_id[child.as_str().unwrap()];
                if c["kind"] == "finding" {
                    return (n["id"].as_str().unwrap().to_string(), c["id"].as_str().unwrap().to_string());
                }
            }
        }
    }
    panic!("no blocked module with finding child in demo evidence");
}

#[test]
fn review_is_persisted_merged_into_evidence_and_does_not_change_verdict() {
    let tmp = temp_fixture();
    let root = tmp.path();
    state_value(root).unwrap();
    let before_assess = fs::read(root.join(".autoatlas/assessment.json")).unwrap();
    let ev0 = evidence_value(root, None).unwrap();
    let (module_id, finding_id) = first_blocked_finding(&ev0);
    let get_node = |ev: &Value, id: &str| -> Value {
        ev["nodes"].as_array().unwrap().iter().find(|n| n["id"] == id).cloned().unwrap()
    };
    assert!(get_node(&ev0, &module_id).get("review").map(|v| v.is_null()).unwrap_or(true), "no review initially");

    let r = set_review(root, &module_id, "approved", Some("  reviewed by reviewer; LGTM  ")).unwrap();
    assert_eq!(r["ok"], true);
    assert_eq!(r["nodeId"], module_id);
    assert_eq!(r["review"]["state"], "approved");
    assert_eq!(r["review"]["note"], "reviewed by reviewer; LGTM");
    assert!(r["review"]["at"].as_str().unwrap().len() >= 10);
    assert!(root.join(REVIEWS_REL).is_file(), "reviews.json written");

    let ev1 = evidence_value(root, None).unwrap();
    let n1 = get_node(&ev1, &module_id);
    assert_eq!(n1["review"]["state"], "approved");
    assert_eq!(n1["review"]["note"], "reviewed by reviewer; LGTM");
    assert!(get_node(&ev1, &finding_id).get("review").is_none() || get_node(&ev1, &finding_id)["review"].is_null());
    // gate artifacts and verdict untouched by human review
    assert_eq!(fs::read(root.join(".autoatlas/assessment.json")).unwrap(), before_assess);
    assert_eq!(ev1["verdict"], "BLOCKED");
    // only review fields may differ from the unreviewed bundle
    let mut ev1_no_review = ev1.clone();
    for n in ev1_no_review["nodes"].as_array_mut().unwrap() {
        if let Some(o) = n.as_object_mut() {
            o.remove("review");
        }
    }
    assert_eq!(ev1_no_review["nodes"], ev0["nodes"], "only review fields may differ from the unreviewed bundle");

    // Finding child can be reviewed independently; module review stays.
    set_review(root, &finding_id, "needs_work", None).unwrap();
    let ev2 = evidence_value(root, None).unwrap();
    assert_eq!(get_node(&ev2, &finding_id)["review"]["state"], "needs_work");
    assert!(get_node(&ev2, &finding_id)["review"].get("note").is_none());
    assert_eq!(get_node(&ev2, &module_id)["review"]["state"], "approved");

    // Clearing a review removes the entry from the store.
    let cleared = set_review(root, &module_id, "unreviewed", Some("ignored")).unwrap();
    assert!(cleared["review"].is_null());
    let ev3 = evidence_value(root, None).unwrap();
    assert!(get_node(&ev3, &module_id).get("review").is_none());
    let stored = load_reviews(root).unwrap();
    assert!(!stored.contains_key(&module_id));
    assert!(stored.contains_key(&finding_id));
    let raw: Value = serde_json::from_str(&fs::read_to_string(root.join(REVIEWS_REL)).unwrap()).unwrap();
    assert_eq!(raw["schemaVersion"], "1");
    assert!(raw["reviews"].get(&module_id).is_none());
}

#[test]
fn invalid_review_requests_are_rejected_without_touching_existing_reviews() {
    let tmp = temp_fixture();
    let root = tmp.path();
    state_value(root).unwrap();
    let ev = evidence_value(root, None).unwrap();
    let (module_id, _) = first_blocked_finding(&ev);
    set_review(root, &module_id, "approved", Some("keep")).unwrap();
    let file_before = fs::read(root.join(REVIEWS_REL)).unwrap();

    assert!(set_review(root, "", "approved", None).is_err());
    assert!(set_review(root, "no-such-node", "approved", None).is_err());
    assert!(set_review(root, &module_id, "pass", None).is_err());
    assert!(set_review(root, &module_id, "APPROVED", None).is_err());
    let long = "x".repeat(4001);
    assert!(set_review(root, &module_id, "rejected", Some(&long)).is_err());
    assert_eq!(fs::read(root.join(REVIEWS_REL)).unwrap(), file_before, "rejected calls must not modify the store");
    let stored = load_reviews(root).unwrap();
    assert_eq!(stored[&module_id].state, "approved");
}

#[test]
fn corrupt_reviews_file_becomes_an_evidence_gap_not_a_fatal_error() {
    let tmp = temp_fixture();
    let root = tmp.path();
    state_value(root).unwrap();
    fs::write(root.join(REVIEWS_REL), "{not valid json").unwrap();
    let ev = evidence_value(root, None).unwrap();
    assert_eq!(ev["schemaVersion"], "1");
    assert_eq!(ev["kind"], "autoatlas.evidence");
    let gaps = ev["gaps"].as_array().unwrap();
    assert!(gaps.iter().any(|g| g["kind"] == "reviews_unreadable"), "expected reviews_unreadable gap; {:?}", gaps);
    // The rest of the projection still works (verdict/nodes present), and set_review refuses.
    assert_eq!(ev["verdict"], "BLOCKED");
    assert!(ev["nodes"].as_array().unwrap().len() >= 25);
    assert!(set_review(root, "root", "approved", None).is_err());
}
