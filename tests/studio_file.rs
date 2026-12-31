use autoatlas::studio::{read_file_value, write_file_value};
use std::fs;
use std::path::{Path, PathBuf};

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

#[test]
fn read_file_returns_utf8_content_and_bytes() {
    let tmp = temp_fixture();
    let v = read_file_value(tmp.path(), "python/app/billing/invoice.py").unwrap();
    assert_eq!(v["path"], "python/app/billing/invoice.py");
    let content = v["content"].as_str().unwrap();
    assert!(content.contains("create_invoice"));
    assert_eq!(v["bytes"].as_u64().unwrap(), content.len() as u64);
}

#[test]
fn write_file_replaces_content_and_reads_back() {
    let tmp = temp_fixture();
    let rel = "python/app/billing/invoice.py";
    let new_content = "def create_invoice(order):\n    return {'edited': True}\n";
    let w = write_file_value(tmp.path(), rel, new_content).unwrap();
    assert_eq!(w["ok"], true);
    assert_eq!(w["path"], rel);
    assert_eq!(w["bytes"].as_u64().unwrap(), new_content.len() as u64);
    let on_disk = fs::read_to_string(tmp.path().join(rel)).unwrap();
    assert_eq!(on_disk, new_content);
    let r = read_file_value(tmp.path(), rel).unwrap();
    assert_eq!(r["content"].as_str().unwrap(), new_content);
    // no temp save files should remain
    let leftovers: Vec<String> = fs::read_dir(tmp.path().join("python/app/billing"))
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| n.starts_with(".atlas-save-"))
        .collect();
    assert!(leftovers.is_empty(), "leftover temp files: {:?}", leftovers);
}

#[test]
fn path_sandbox_rejects_traversal_absolute_and_protected_dirs() {
    let tmp = temp_fixture();
    let err = read_file_value(tmp.path(), "../outside.txt").unwrap_err();
    assert!(err.contains("traversal"), "{}", err);
    let err = read_file_value(tmp.path(), "..\\outside.txt").unwrap_err();
    assert!(err.contains("traversal"), "{}", err);
    let abs = tmp.path().join("python/app/billing/invoice.py").to_string_lossy().to_string();
    let err = read_file_value(tmp.path(), &abs).unwrap_err();
    assert!(err.contains("absolute"), "{}", err);
    let err = read_file_value(tmp.path(), ".git/config").unwrap_err();
    assert!(err.contains("not allowed"), "{}", err);
    let err = write_file_value(tmp.path(), "node_modules/evil.js", "x").unwrap_err();
    assert!(err.contains("not allowed"), "{}", err);
    let err = read_file_value(tmp.path(), "").unwrap_err();
    assert!(err.contains("missing"), "{}", err);
    let err = read_file_value(tmp.path(), "python/does-not-exist.py").unwrap_err();
    assert!(err.contains("file not found"), "{}", err);
    let err = write_file_value(tmp.path(), "python/does-not-exist.py", "x").unwrap_err();
    assert!(err.contains("file not found"), "{}", err);
}

#[test]
fn binary_and_too_large_files_are_rejected() {
    let tmp = temp_fixture();
    let bin = tmp.path().join("python/app/billing/blob.py");
    fs::write(&bin, [0xff, 0xfe, 0x00, 0x80]).unwrap();
    let err = read_file_value(tmp.path(), "python/app/billing/blob.py").unwrap_err();
    assert!(err.contains("UTF-8"), "{}", err);

    let rel = "python/app/billing/invoice.py";
    let huge = "a".repeat(2 * 1024 * 1024 + 1);
    let err = write_file_value(tmp.path(), rel, &huge).unwrap_err();
    assert!(err.contains("too large"), "{}", err);
    let original = fs::read_to_string(tmp.path().join(rel)).unwrap();
    assert!(original.contains("create_invoice"), "rejected write must not touch the file");
}
