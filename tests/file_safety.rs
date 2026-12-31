//! Studio file-save safety: SHA-256 baseHash optimistic concurrency, automatic backups,
//! per-file backup history, and reversible restore. Pure library tests (no HTTP server).

use autoatlas::studio::{
    file_history_value, read_file_value, restore_file_backup_value, write_file_value,
    write_file_value_checked, FileSaveError,
};
use std::fs;
use std::path::{Path, PathBuf};

const REL: &str = "src/app.js";
const V1: &str = "export function add(a, b) { return a + b; }\n";
const V2: &str = "export function add(a, b) { return a + b + 0; }\n";
const V3: &str = "export function add(a, b) { return Number(a) + Number(b); }\n";

fn fixture() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    fs::create_dir_all(tmp.path().join("src")).unwrap();
    fs::write(tmp.path().join(REL), V1).unwrap();
    tmp
}

fn hash_of(read: &serde_json::Value) -> String {
    read["hash"].as_str().unwrap_or("").to_string()
}

fn backup_files(root: &Path) -> Vec<PathBuf> {
    let dir = root.join(".autoatlas/backups/files").join(REL);
    if !dir.is_dir() {
        return Vec::new();
    }
    let mut v: Vec<PathBuf> = fs::read_dir(dir).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).collect();
    v.sort();
    v
}

#[test]
fn read_returns_sha256_hash_and_save_with_matching_base_hash_backs_up_previous_version() {
    let tmp = fixture();
    let root = tmp.path();
    let read = read_file_value(root, REL).unwrap();
    let h1 = hash_of(&read);
    assert_eq!(h1.len(), 64);
    assert!(read["content"].as_str().unwrap().contains("a + b"));
    assert!(backup_files(root).is_empty(), "no backups before any save");

    let saved = write_file_value_checked(root, REL, V2, Some(&h1)).unwrap();
    assert_eq!(saved["ok"], true);
    assert_eq!(saved["unchanged"], false);
    assert_eq!(saved["bytes"].as_u64().unwrap(), V2.len() as u64);
    let h2 = saved["hash"].as_str().unwrap().to_string();
    assert_ne!(h1, h2);
    assert_eq!(fs::read_to_string(root.join(REL)).unwrap(), V2);
    assert_eq!(read_file_value(root, REL).unwrap()["hash"], h2, "GET after save must report the new hash");

    let backup = saved["backup"].as_str().expect("backup path on changed save");
    assert!(backup.starts_with(".autoatlas/backups/files/src/app.js/"), "{}", backup);
    assert_eq!(fs::read_to_string(root.join(backup)).unwrap(), V1, "backup must hold the overwritten bytes");
    assert_eq!(backup_files(root).len(), 1);
}

#[test]
fn stale_base_hash_returns_conflict_with_disk_state_and_writes_nothing() {
    let tmp = fixture();
    let root = tmp.path();
    let h1 = hash_of(&read_file_value(root, REL).unwrap());
    // external editor changes the file after Studio loaded h1
    fs::write(root.join(REL), V2).unwrap();
    let current_hash = hash_of(&read_file_value(root, REL).unwrap());

    let err = write_file_value_checked(root, REL, V3, Some(&h1)).unwrap_err();
    match &err {
        FileSaveError::Conflict { path, current_hash: ch, current_content, bytes } => {
            assert_eq!(path, REL);
            assert_eq!(ch, &current_hash);
            assert_eq!(current_content, V2);
            assert_eq!(*bytes, V2.len() as u64);
        }
        other => panic!("expected Conflict, got {:?}", other),
    }
    assert_eq!(fs::read_to_string(root.join(REL)).unwrap(), V2, "conflict must not overwrite disk");
    assert!(backup_files(root).is_empty(), "conflict must not create backups");
    let j = err.to_json();
    assert_eq!(j["code"], "conflict");
    assert_eq!(j["currentHash"], current_hash);
    assert_eq!(j["currentContent"], V2);
    assert!(j["error"].as_str().unwrap().contains("changed on disk"));

    // The caller can retry with the disk hash and the write succeeds.
    let saved = write_file_value_checked(root, REL, V3, Some(&current_hash)).unwrap();
    assert_eq!(fs::read_to_string(root.join(REL)).unwrap(), V3);
    assert_eq!(saved["ok"], true);
}

#[test]
fn saving_identical_content_is_a_noop_and_creates_no_backup() {
    let tmp = fixture();
    let root = tmp.path();
    let h1 = hash_of(&read_file_value(root, REL).unwrap());
    let saved = write_file_value_checked(root, REL, V1, Some(&h1)).unwrap();
    assert_eq!(saved["unchanged"], true);
    assert_eq!(saved["hash"], h1);
    assert!(saved["backup"].is_null());
    assert!(backup_files(root).is_empty());
}

#[test]
fn legacy_unchecked_write_also_backs_up_and_still_works() {
    let tmp = fixture();
    let root = tmp.path();
    let saved = write_file_value(root, REL, V2).unwrap();
    assert_eq!(saved["ok"], true);
    assert_eq!(saved["unchanged"], false);
    assert!(saved["backup"].as_str().unwrap().starts_with(".autoatlas/backups/files/"));
    assert_eq!(fs::read_to_string(root.join(REL)).unwrap(), V2);
}

#[test]
fn history_lists_newest_first_and_restore_is_reversible() {
    let tmp = fixture();
    let root = tmp.path();
    let h1 = hash_of(&read_file_value(root, REL).unwrap());
    let s1 = write_file_value_checked(root, REL, V2, Some(&h1)).unwrap();
    let h2 = s1["hash"].as_str().unwrap();
    let s2 = write_file_value_checked(root, REL, V3, Some(h2)).unwrap();
    assert_eq!(fs::read_to_string(root.join(REL)).unwrap(), V3);
    let _ = s2;

    let hist = file_history_value(root, REL).unwrap();
    let backups = hist["backups"].as_array().unwrap();
    assert_eq!(backups.len(), 2, "one backup per changed save");
    let newest_name = backups[0]["name"].as_str().unwrap().to_string();
    assert!(backups[0]["file"].as_str().unwrap().contains(newest_name.as_str()));
    assert_eq!(fs::read_to_string(root.join(backups[0]["file"].as_str().unwrap())).unwrap(), V2);

    let restored = restore_file_backup_value(root, REL, &newest_name).unwrap();
    assert_eq!(restored["restoredFrom"], newest_name);
    assert_eq!(fs::read_to_string(root.join(REL)).unwrap(), V2, "restore brings back the previous version");
    assert_eq!(restored["hash"], hash_of(&read_file_value(root, REL).unwrap()));
    // the pre-restore V3 was backed up too, so the restore can itself be undone
    let after = file_history_value(root, REL).unwrap();
    let list = after["backups"].as_array().unwrap();
    assert_eq!(list.len(), 3, "restore backs up the state it replaced");
    let newest_before = list.iter().any(|b| fs::read_to_string(root.join(b["file"].as_str().unwrap())).map(|c| c == V3).unwrap_or(false));
    assert!(newest_before, "V3 remains available after the restore");
}

#[test]
fn history_and_restore_reject_traversal_and_unknown_backups() {
    let tmp = fixture();
    let root = tmp.path();
    let _ = write_file_value(root, REL, V2).unwrap();
    assert!(file_history_value(root, "../secret.txt").is_err());
    assert!(file_history_value(root, "src/missing.js").is_err());
    assert!(restore_file_backup_value(root, REL, "../anything.bak").is_err());
    assert!(restore_file_backup_value(root, REL, "..").is_err());
    assert!(restore_file_backup_value(root, REL, "nope.bak").is_err());
    assert_eq!(fs::read_to_string(root.join(REL)).unwrap(), V2, "failed restores do not touch the file");
}

#[test]
fn backup_retention_is_bounded_to_newest_twenty() {
    let tmp = fixture();
    let root = tmp.path();
    let mut hash = hash_of(&read_file_value(root, REL).unwrap());
    for i in 0..24 {
        let content = format!("export const v = {};\n", i);
        let saved = write_file_value_checked(root, REL, &content, Some(&hash)).unwrap();
        hash = saved["hash"].as_str().unwrap().to_string();
    }
    let count = backup_files(root).len();
    assert!(count <= 20, "expected <= 20 backups, got {}", count);
    assert!(count >= 19, "expected around 20 backups, got {}", count);
    // newest backup is the version just before the last save (i = 22)
    let newest = backup_files(root).last().unwrap().clone();
    assert_eq!(fs::read_to_string(newest).unwrap(), "export const v = 22;\n");
}
