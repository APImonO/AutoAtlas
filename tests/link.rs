//! Integration tests for `atlas link`: the managed block written to
//! `AGENTS.md`, `CLAUDE.md` and `.cursor/rules/autoatlas.mdc`.
//!
//! Every test works inside a `tempfile::TempDir`; nothing here touches the
//! AutoAtlas repository root or the user's home directory.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use autoatlas::link::{BEGIN_MARKER, CANONICAL_BLOCK, END_MARKER, TARGETS};

const CURSOR: &str = ".cursor/rules/autoatlas.mdc";

fn exe() -> &'static str {
    env!("CARGO_BIN_EXE_atlas")
}

/// `atlas link <root> [args...]`
fn run_with_root(root: &Path, args: &[&str]) -> Output {
    Command::new(exe())
        .arg("link")
        .arg(root)
        .args(args)
        .output()
        .expect("spawn `atlas link`")
}

/// `atlas link [args...]` with the given current directory.
fn run_in(cwd: &Path, args: &[&str]) -> Output {
    Command::new(exe())
        .current_dir(cwd)
        .arg("link")
        .args(args)
        .output()
        .expect("spawn `atlas link`")
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn exit_code(out: &Output) -> i32 {
    out.status.code().expect("process should have an exit code")
}

fn assert_exit(out: &Output, expected: i32, what: &str) {
    assert_eq!(
        exit_code(out),
        expected,
        "{what}: unexpected exit code\n--- stdout ---\n{}\n--- stderr ---\n{}",
        stdout(out),
        stderr(out)
    );
}

fn assert_has_line(out: &Output, line: &str) {
    let text = stdout(out);
    assert!(
        text.lines().any(|candidate| candidate == line),
        "stdout is missing line {line:?}:\n{text}"
    );
}

fn path(root: &Path, rel: &str) -> PathBuf {
    root.join(rel)
}

fn snapshot_file(path: &Path) -> Vec<u8> {
    fs::read(path).unwrap()
}

fn block_lf() -> String {
    CANONICAL_BLOCK
        .trim_end_matches(|c| c == '\n' || c == '\r')
        .to_string()
}

fn block_crlf() -> String {
    block_lf().replace('\n', "\r\n")
}

fn snapshot_on_disk() -> Vec<u8> {
    fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/harness/AGENTS.atlas.md")).unwrap()
}

fn stale_block(newline: &str) -> String {
    format!("{BEGIN_MARKER}{newline}OLD STALE BODY - replace me{newline}{END_MARKER}")
}

/// Assert that every line ending is CRLF (no bare LF and no bare CR remains).
fn assert_crlf_only(text: &str, what: &str) {
    let stripped = text.replace("\r\n", "");
    assert!(!stripped.contains('\n'), "{what}: found a bare LF");
    assert!(!stripped.contains('\r'), "{what}: found a bare CR");
}

fn utf16_bytes(text: &str, little_endian: bool) -> Vec<u8> {
    let mut out = if little_endian {
        vec![0xFF, 0xFE]
    } else {
        vec![0xFE, 0xFF]
    };
    for unit in text.encode_utf16() {
        let bytes = if little_endian {
            unit.to_le_bytes()
        } else {
            unit.to_be_bytes()
        };
        out.extend_from_slice(&bytes);
    }
    out
}

fn decode_utf16_test(bytes: &[u8]) -> String {
    let little_endian = bytes.starts_with(&[0xFF, 0xFE]);
    let units: Vec<u16> = bytes[2..]
        .chunks_exact(2)
        .map(|chunk| {
            if little_endian {
                u16::from_le_bytes([chunk[0], chunk[1]])
            } else {
                u16::from_be_bytes([chunk[0], chunk[1]])
            }
        })
        .collect();
    String::from_utf16(&units).unwrap()
}

// ---------------------------------------------------------------------------
// Canonical snapshot and fresh roots
// ---------------------------------------------------------------------------

#[test]
fn canonical_snapshot_is_one_complete_block() {
    let on_disk = snapshot_on_disk();
    assert_eq!(
        on_disk.as_slice(),
        CANONICAL_BLOCK.as_bytes(),
        "include_str! block must equal examples/harness/AGENTS.atlas.md"
    );
    assert!(CANONICAL_BLOCK.starts_with(BEGIN_MARKER));
    assert!(CANONICAL_BLOCK.ends_with('\n'));
    assert!(CANONICAL_BLOCK.trim_end_matches('\n').ends_with(END_MARKER));
    assert_eq!(CANONICAL_BLOCK.matches(BEGIN_MARKER).count(), 1, "canonical BEGIN count");
    assert_eq!(CANONICAL_BLOCK.matches(END_MARKER).count(), 1, "canonical END count");
    assert!(!CANONICAL_BLOCK.contains('\r'), "canonical snapshot should be LF-only");
    assert!(!CANONICAL_BLOCK.ends_with("\n\n"), "exactly one trailing newline");
}

#[test]
fn fresh_root_creates_three_targets_parent_dirs_and_canonical_bytes() {
    let tmp = tempfile::tempdir().unwrap();
    let out = run_with_root(tmp.path(), &[]);
    assert_exit(&out, 0, "fresh apply");
    assert_eq!(stderr(&out), "", "successful apply should not write to stderr");

    for rel in TARGETS {
        assert_has_line(&out, &format!("created\t{rel}"));
        let bytes = snapshot_file(&path(tmp.path(), rel));
        assert_eq!(
            bytes.as_slice(),
            CANONICAL_BLOCK.as_bytes(),
            "{rel} must be the canonical snapshot byte-for-byte"
        );
        let text = String::from_utf8(bytes).expect("fresh file must be UTF-8");
        assert_eq!(text.matches(BEGIN_MARKER).count(), 1, "{rel}: BEGIN markers");
        assert_eq!(text.matches(END_MARKER).count(), 1, "{rel}: END markers");
        assert_eq!(text.matches("<!-- BEGIN AutoAtlas managed block -->").count(), 1);
        assert!(!text.starts_with('\u{FEFF}'), "{rel}: fresh file must not have a BOM");
        assert!(!text.contains('\r'), "{rel}: fresh file must use LF only");
    }
    assert!(path(tmp.path(), ".cursor/rules").is_dir(), ".cursor/rules parent directory created");
    let text = stdout(&out);
    assert!(
        text.contains("summary: 3 created, 0 appended, 0 replaced, 0 unchanged"),
        "summary line missing:\n{text}"
    );
}

#[test]
fn default_path_is_current_directory_and_root_flag_is_an_alias() {
    // No PATH: default is the current directory.
    let cwd = tempfile::tempdir().unwrap();
    let out = run_in(cwd.path(), &[]);
    assert_exit(&out, 0, "atlas link with no PATH");
    for rel in TARGETS {
        assert_eq!(snapshot_file(&path(cwd.path(), rel)), CANONICAL_BLOCK.as_bytes());
    }

    // --root points at another directory; the caller's cwd stays untouched.
    let caller = tempfile::tempdir().unwrap();
    let target = tempfile::tempdir().unwrap();
    let target_str = target.path().to_str().unwrap();
    let out = run_in(caller.path(), &["--root", target_str, "--dry-run"]);
    assert_exit(&out, 0, "atlas link --root --dry-run");
    assert_has_line(&out, "would-create\tAGENTS.md");
    assert_eq!(
        fs::read_dir(target.path()).unwrap().count(),
        0,
        "--dry-run through --root must not create anything"
    );
    assert_eq!(fs::read_dir(caller.path()).unwrap().count(), 0);

    let out = run_in(caller.path(), &["--root", target_str]);
    assert_exit(&out, 0, "atlas link --root");
    for rel in TARGETS {
        assert!(path(target.path(), rel).is_file(), "--root target {rel} should exist");
    }
    assert_eq!(fs::read_dir(caller.path()).unwrap().count(), 0, "caller cwd must stay empty");

    // PATH and --root are mutually exclusive: usage error, nothing written.
    let fresh = tempfile::tempdir().unwrap();
    let fresh_str = fresh.path().to_str().unwrap();
    let out = run_in(caller.path(), &["--root", target_str, fresh_str]);
    assert_exit(&out, 2, "--root together with PATH");
    assert!(
        stderr(&out).to_lowercase().contains("cannot be used with"),
        "stderr: {}",
        stderr(&out)
    );
    assert_eq!(fs::read_dir(fresh.path()).unwrap().count(), 0, "usage error must not write");
}

#[test]
fn relative_path_with_spaces_works() {
    let holder = tempfile::tempdir().unwrap();
    let repo = holder.path().join("repo with spaces");
    fs::create_dir(&repo).unwrap();

    let out = run_in(holder.path(), &["repo with spaces", "--dry-run"]);
    assert_exit(&out, 0, "relative spaced path dry-run");
    assert_has_line(&out, "would-create\tAGENTS.md");
    assert_eq!(fs::read_dir(&repo).unwrap().count(), 0);

    let out = run_in(holder.path(), &["repo with spaces"]);
    assert_exit(&out, 0, "relative spaced path apply");
    for rel in TARGETS {
        assert_eq!(snapshot_file(&path(&repo, rel)), CANONICAL_BLOCK.as_bytes());
    }
}

#[test]
fn second_run_is_idempotent_and_unchanged_files_are_not_rewritten() {
    let tmp = tempfile::tempdir().unwrap();
    assert_exit(&run_with_root(tmp.path(), &[]), 0, "first apply");
    let before: Vec<Vec<u8>> = TARGETS.iter().map(|rel| snapshot_file(&path(tmp.path(), rel))).collect();

    let out = run_with_root(tmp.path(), &[]);
    assert_exit(&out, 0, "second apply");
    for rel in TARGETS {
        assert_has_line(&out, &format!("unchanged\t{rel}"));
    }
    assert!(
        stdout(&out).contains("summary: 0 created, 0 appended, 0 replaced, 3 unchanged"),
        "second-run summary:\n{}",
        stdout(&out)
    );
    let after: Vec<Vec<u8>> = TARGETS.iter().map(|rel| snapshot_file(&path(tmp.path(), rel))).collect();
    assert_eq!(before, after, "second run must leave every byte identical");

    // Stronger check: make every target read-only. `unchanged` must still exit 0:
    // a write attempt would be denied (Windows read-only attribute / normal
    // non-root Unix permissions). Restore permissions before TempDir cleanup.
    let permissions: Vec<_> = TARGETS
        .iter()
        .map(|rel| fs::metadata(path(tmp.path(), rel)).unwrap().permissions())
        .collect();
    for rel in TARGETS {
        let target = path(tmp.path(), rel);
        let mut perms = fs::metadata(&target).unwrap().permissions();
        perms.set_readonly(true);
        fs::set_permissions(&target, perms).unwrap();
    }
    let out = run_with_root(tmp.path(), &[]);
    assert_exit(&out, 0, "apply with read-only, already-current targets");
    for rel in TARGETS {
        assert_has_line(&out, &format!("unchanged\t{rel}"));
    }
    let after_readonly: Vec<Vec<u8>> = TARGETS.iter().map(|rel| snapshot_file(&path(tmp.path(), rel))).collect();
    assert_eq!(before, after_readonly);
    for (rel, perms) in TARGETS.iter().zip(permissions) {
        fs::set_permissions(path(tmp.path(), rel), perms).unwrap();
    }
}

// ---------------------------------------------------------------------------
// Append
// ---------------------------------------------------------------------------

#[test]
fn existing_files_without_a_block_are_appended_and_outside_bytes_survive() {
    let tmp = tempfile::tempdir().unwrap();
    let agents_orig = "# My agents\n\n- custom rule alpha: keep exactly  \n";
    let claude_orig = "# Claude notes\r\n\r\n- custom rule beta: keep CRLF\r\n";
    let cursor_orig = "# cursor rule without a trailing newline";
    fs::write(path(tmp.path(), "AGENTS.md"), agents_orig).unwrap();
    fs::write(path(tmp.path(), "CLAUDE.md"), claude_orig).unwrap();
    fs::create_dir_all(path(tmp.path(), ".cursor/rules")).unwrap();
    fs::write(path(tmp.path(), CURSOR), cursor_orig).unwrap();

    let out = run_with_root(tmp.path(), &[]);
    assert_exit(&out, 0, "append apply");
    for rel in TARGETS {
        assert_has_line(&out, &format!("appended\t{rel}"));
    }
    assert!(
        stdout(&out).contains("summary: 0 created, 3 appended, 0 replaced, 0 unchanged"),
        "append summary:\n{}",
        stdout(&out)
    );

    // LF file ending in one newline: original bytes + one blank line + LF block + newline.
    let expected_agents = format!("{agents_orig}\n{}\n", block_lf());
    let got_agents = fs::read(path(tmp.path(), "AGENTS.md")).unwrap();
    assert_eq!(got_agents, expected_agents.as_bytes());
    assert!(
        got_agents.starts_with(agents_orig.as_bytes()),
        "original LF prefix must be byte-identical"
    );

    // CRLF file ending in one newline: original bytes + CRLF + CRLF block + CRLF.
    let expected_claude = format!("{claude_orig}\r\n{}\r\n", block_crlf());
    let got_claude = fs::read(path(tmp.path(), "CLAUDE.md")).unwrap();
    assert_eq!(got_claude, expected_claude.as_bytes());
    assert!(
        got_claude.starts_with(claude_orig.as_bytes()),
        "original CRLF prefix must be byte-identical"
    );
    assert_crlf_only(&String::from_utf8(got_claude).unwrap(), "appended CRLF file");

    // No trailing newline: two newlines (one blank line) then the block.
    let expected_cursor = format!("{cursor_orig}\n\n{}\n", block_lf());
    assert_eq!(fs::read(path(tmp.path(), CURSOR)).unwrap(), expected_cursor.as_bytes());

    let again = run_with_root(tmp.path(), &["--check"]);
    assert_exit(&again, 0, "check after append");
    for rel in TARGETS {
        assert_has_line(&again, &format!("unchanged\t{rel}"));
    }
}

#[test]
fn append_separator_always_leaves_exactly_one_blank_line() {
    let cases: Vec<(&str, Vec<u8>, String)> = vec![
        (
            "already ends with a blank LF line",
            b"# A\n\n".to_vec(),
            format!("# A\n\n{}\n", block_lf()),
        ),
        (
            "already ends with a blank CRLF line",
            b"# B\r\n\r\n".to_vec(),
            format!("# B\r\n\r\n{}\r\n", block_crlf()),
        ),
        (
            "existing empty file",
            Vec::new(),
            format!("{}\n", block_lf()),
        ),
        (
            "single LF only",
            b"\n".to_vec(),
            format!("\n\n{}\n", block_lf()),
        ),
        (
            "CRLF file without a trailing newline",
            b"# C\r\nline".to_vec(),
            format!("# C\r\nline\r\n\r\n{}\r\n", block_crlf()),
        ),
    ];
    for (label, original, expected) in cases {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(path(tmp.path(), "AGENTS.md"), &original).unwrap();
        let out = run_with_root(tmp.path(), &["--dry-run"]);
        assert_exit(&out, 0, label);
        assert_has_line(&out, "would-append\tAGENTS.md");
        assert!(!path(tmp.path(), "CLAUDE.md").exists(), "{label}: dry-run wrote something");

        let out = run_with_root(tmp.path(), &[]);
        assert_exit(&out, 0, label);
        assert_has_line(&out, "appended\tAGENTS.md");
        let got = fs::read(path(tmp.path(), "AGENTS.md")).unwrap();
        assert_eq!(got, expected.as_bytes(), "{label}");
    }
}

// ---------------------------------------------------------------------------
// Replace and trailing-newline handling
// ---------------------------------------------------------------------------

#[test]
fn existing_block_is_replaced_and_outside_bytes_survive_exactly() {
    let tmp = tempfile::tempdir().unwrap();
    let before = "# Header\n\nbefore text, unicode: 前缀 & <tag>\n\n";
    let stale = stale_block("\n");
    let after = "\n\n## Footer\n\nafter text kept exactly  \n";
    fs::write(path(tmp.path(), "AGENTS.md"), format!("{before}{stale}{after}")).unwrap();

    let out = run_with_root(tmp.path(), &[]);
    assert_exit(&out, 0, "replace apply");
    assert_has_line(&out, "replaced\tAGENTS.md");
    let expected = format!("{before}{}{after}", block_lf());
    let got = fs::read(path(tmp.path(), "AGENTS.md")).unwrap();
    assert_eq!(got, expected.as_bytes());

    let got_text = String::from_utf8(got).unwrap();
    assert!(!got_text.contains("OLD STALE BODY"), "stale block body must be gone");
    let begin_at = got_text.find(BEGIN_MARKER).unwrap();
    let end_at = got_text.find(END_MARKER).unwrap() + END_MARKER.len();
    assert_eq!(
        &got_text.as_bytes()[..begin_at],
        before.as_bytes(),
        "text before the block must be byte-identical"
    );
    assert_eq!(
        &got_text.as_bytes()[end_at..],
        after.as_bytes(),
        "text after the block must be byte-identical"
    );
    assert_eq!(got_text.matches(BEGIN_MARKER).count(), 1);
    assert_eq!(got_text.matches(END_MARKER).count(), 1);

    let again = run_with_root(tmp.path(), &[]);
    assert_exit(&again, 0, "replace re-run");
    assert_has_line(&again, "unchanged\tAGENTS.md");
    assert_eq!(fs::read(path(tmp.path(), "AGENTS.md")).unwrap(), expected.as_bytes());
}

#[test]
fn replacement_preserves_the_trailing_newline_state_after_the_end_marker() {
    // (a) END at EOF with no trailing newline: replacement keeps no EOF newline.
    // The newline after END is outside the block span, so it is never invented.
    let tmp = tempfile::tempdir().unwrap();
    let original = format!("head\n{BEGIN_MARKER}\nOLD\n{END_MARKER}");
    fs::write(path(tmp.path(), "AGENTS.md"), &original).unwrap();
    let out = run_with_root(tmp.path(), &[]);
    assert_exit(&out, 0, "replace at EOF without newline");
    let expected = format!("head\n{}", block_lf());
    assert!(!expected.ends_with('\n'));
    assert_eq!(fs::read(path(tmp.path(), "AGENTS.md")).unwrap(), expected.as_bytes());
    let again = run_with_root(tmp.path(), &["--check"]);
    assert_exit(&again, 0, "check after EOF-without-newline replace");
    assert_has_line(&again, "unchanged\tAGENTS.md");
    assert_eq!(fs::read(path(tmp.path(), "AGENTS.md")).unwrap(), expected.as_bytes());

    // (b) An already-current block followed by blank lines: those extra newlines
    // are outside the block and must be left exactly as they are.
    let tmp = tempfile::tempdir().unwrap();
    let original = format!("{}\n\n\n", block_lf());
    fs::write(path(tmp.path(), "AGENTS.md"), &original).unwrap();
    // Apply creates the two missing targets but must leave this current AGENTS.md
    // (including its trailing blank lines) exactly as it is.
    let out = run_with_root(tmp.path(), &[]);
    assert_exit(&out, 0, "apply alongside current block with trailing blank lines");
    assert_has_line(&out, "unchanged\tAGENTS.md");
    assert_eq!(fs::read(path(tmp.path(), "AGENTS.md")).unwrap(), original.as_bytes());
    let out = run_with_root(tmp.path(), &["--check"]);
    assert_exit(&out, 0, "check current block with trailing blank lines");
    assert_has_line(&out, "unchanged\tAGENTS.md");
    assert_eq!(fs::read(path(tmp.path(), "AGENTS.md")).unwrap(), original.as_bytes());
}

// ---------------------------------------------------------------------------
// Encodings and newline styles
// ---------------------------------------------------------------------------

#[test]
fn utf8_bom_and_crlf_are_preserved_across_append_and_replace() {
    let tmp = tempfile::tempdir().unwrap();
    let bom: &[u8] = &[0xEF, 0xBB, 0xBF];

    let agents_before = "# 项目\r\n\r\n保留这一行\r\n\r\n";
    let agents_after = "\r\n\r\n尾注\r\n";
    // Deliberately an LF BEGIN followed by CRLF body/END inside a CRLF text:
    // the replacement must normalize the managed block to CRLF and leave all
    // text outside it alone.
    let stale = format!("{BEGIN_MARKER}\nOLD\r\n{END_MARKER}");
    let mut agents_bytes = bom.to_vec();
    agents_bytes.extend_from_slice(format!("{agents_before}{stale}{agents_after}").as_bytes());
    fs::write(path(tmp.path(), "AGENTS.md"), &agents_bytes).unwrap();

    let claude_original = "# Claude\r\n\r\n不要动我\r\n";
    let mut claude_bytes = bom.to_vec();
    claude_bytes.extend_from_slice(claude_original.as_bytes());
    fs::write(path(tmp.path(), "CLAUDE.md"), &claude_bytes).unwrap();

    let out = run_with_root(tmp.path(), &[]);
    assert_exit(&out, 0, "UTF-8 BOM + CRLF apply");
    assert_has_line(&out, "replaced\tAGENTS.md");
    assert_has_line(&out, "appended\tCLAUDE.md");
    assert_has_line(&out, "created\t.cursor/rules/autoatlas.mdc");

    let got_agents = fs::read(path(tmp.path(), "AGENTS.md")).unwrap();
    assert_eq!(&got_agents[..3], bom, "UTF-8 BOM must be preserved");
    assert!(!got_agents[3..].starts_with(bom), "UTF-8 BOM must not be duplicated");
    let agents_text = std::str::from_utf8(&got_agents[3..]).unwrap();
    assert_eq!(agents_text, format!("{agents_before}{}{agents_after}", block_crlf()));
    assert_crlf_only(agents_text, "replaced UTF-8 BOM file");

    let got_claude = fs::read(path(tmp.path(), "CLAUDE.md")).unwrap();
    assert_eq!(&got_claude[..3], bom, "UTF-8 BOM must be preserved on append");
    let claude_text = std::str::from_utf8(&got_claude[3..]).unwrap();
    assert_eq!(claude_text, format!("{claude_original}\r\n{}\r\n", block_crlf()));
    assert_crlf_only(claude_text, "appended UTF-8 BOM file");

    // A missing target is always fresh UTF-8 (no BOM), LF, canonical bytes.
    assert_eq!(fs::read(path(tmp.path(), CURSOR)).unwrap(), CANONICAL_BLOCK.as_bytes());

    let again = run_with_root(tmp.path(), &["--check"]);
    assert_exit(&again, 0, "check after BOM+CRLF apply");
    for rel in TARGETS {
        assert_has_line(&again, &format!("unchanged\t{rel}"));
    }
    assert_eq!(fs::read(path(tmp.path(), "AGENTS.md")).unwrap(), got_agents);
    assert_eq!(fs::read(path(tmp.path(), "CLAUDE.md")).unwrap(), got_claude);
}

#[test]
fn utf16_le_and_be_bom_files_round_trip_append_and_replace() {
    let tmp = tempfile::tempdir().unwrap();
    let agents_before = "# 项目\r\n\r\n保留这一行\r\n\r\n";
    let agents_after = "\r\n\r\n尾注\r\n";
    let agents_text = format!("{agents_before}{}{agents_after}", stale_block("\r\n"));
    fs::write(path(tmp.path(), "AGENTS.md"), utf16_bytes(&agents_text, true)).unwrap();

    // The emoji is a non-BMP character (UTF-16 surrogate pair): it must survive round-trip.
    let claude_original = "# Claude\r\n\r\nkeep me 🚀\r\n";
    fs::write(path(tmp.path(), "CLAUDE.md"), utf16_bytes(claude_original, false)).unwrap();

    let out = run_with_root(tmp.path(), &[]);
    assert_exit(&out, 0, "UTF-16 apply");
    assert_has_line(&out, "replaced\tAGENTS.md");
    assert_has_line(&out, "appended\tCLAUDE.md");
    assert_has_line(&out, "created\t.cursor/rules/autoatlas.mdc");

    let got_agents = fs::read(path(tmp.path(), "AGENTS.md")).unwrap();
    assert_eq!(&got_agents[..2], &[0xFF, 0xFE], "UTF-16 LE BOM preserved");
    let decoded_agents = decode_utf16_test(&got_agents);
    assert_eq!(decoded_agents, format!("{agents_before}{}{agents_after}", block_crlf()));
    assert_crlf_only(&decoded_agents, "replaced UTF-16 LE file");

    let got_claude = fs::read(path(tmp.path(), "CLAUDE.md")).unwrap();
    assert_eq!(&got_claude[..2], &[0xFE, 0xFF], "UTF-16 BE BOM preserved");
    let decoded_claude = decode_utf16_test(&got_claude);
    assert_eq!(decoded_claude, format!("{claude_original}\r\n{}\r\n", block_crlf()));
    assert_crlf_only(&decoded_claude, "appended UTF-16 BE file");

    assert_eq!(fs::read(path(tmp.path(), CURSOR)).unwrap(), CANONICAL_BLOCK.as_bytes());

    let again = run_with_root(tmp.path(), &["--check"]);
    assert_exit(&again, 0, "check after UTF-16 apply");
    for rel in TARGETS {
        assert_has_line(&again, &format!("unchanged\t{rel}"));
    }
    let again = run_with_root(tmp.path(), &[]);
    assert_exit(&again, 0, "second UTF-16 apply");
    assert_eq!(fs::read(path(tmp.path(), "AGENTS.md")).unwrap(), got_agents);
    assert_eq!(fs::read(path(tmp.path(), "CLAUDE.md")).unwrap(), got_claude);
}

#[test]
fn unsupported_or_corrupt_encodings_abort_the_whole_run() {
    let cases: Vec<(&str, Vec<u8>, &str)> = vec![
        ("invalid UTF-8", vec![0x41, 0xC3, 0x28, 0x0A], "not valid UTF-8"),
        (
            "UTF-32 LE BOM",
            vec![0xFF, 0xFE, 0x00, 0x00, 0x41, 0x00, 0x00, 0x00],
            "UTF-32 LE",
        ),
        (
            "UTF-32 BE BOM",
            vec![0x00, 0x00, 0xFE, 0xFF, 0x00, 0x00, 0x00, 0x41],
            "UTF-32 BE",
        ),
        ("odd UTF-16 LE payload", vec![0xFF, 0xFE, 0x41], "odd number of bytes"),
        ("invalid UTF-16 surrogate", vec![0xFF, 0xFE, 0x00, 0xD8], "invalid surrogate"),
        ("NUL bytes / BOM-less UTF-16", vec![0x41, 0x00, 0x0A, 0x00], "NUL bytes"),
    ];

    for (label, bad_bytes, needle) in cases {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(path(tmp.path(), "AGENTS.md"), &bad_bytes).unwrap();
        // A valid stale block in another target would be replaceable; the run
        // must still abort without touching it or creating the third target.
        let claude_original = format!("# Claude\n\n{}\n", stale_block("\n"));
        fs::write(path(tmp.path(), "CLAUDE.md"), claude_original.as_bytes()).unwrap();

        let out = run_with_root(tmp.path(), &[]);
        assert_exit(&out, 2, label);
        assert!(stdout(&out).is_empty(), "{label}: unexpected stdout:\n{}", stdout(&out));
        let err = stderr(&out);
        assert!(err.contains("error\tAGENTS.md:"), "{label}: stderr:\n{err}");
        assert!(err.contains(needle), "{label}: stderr should mention {needle:?}:\n{err}");
        assert!(
            err.contains("no files were written"),
            "{label}: abort summary missing:\n{err}"
        );
        assert_eq!(fs::read(path(tmp.path(), "AGENTS.md")).unwrap(), bad_bytes, "{label}: bad target changed");
        assert_eq!(
            fs::read(path(tmp.path(), "CLAUDE.md")).unwrap(),
            claude_original.as_bytes(),
            "{label}: other target changed"
        );
        assert!(!path(tmp.path(), CURSOR).exists(), "{label}: cursor target was created");
    }
}

// ---------------------------------------------------------------------------
// Structural errors + all-or-nothing
// ---------------------------------------------------------------------------

#[test]
fn malformed_or_duplicate_markers_abort_all_targets_without_writing() {
    let cases: Vec<(&str, String, &str)> = vec![
        (
            "duplicate complete blocks",
            format!("{}\n\n{}\n", block_lf(), block_lf()),
            "expected exactly one complete managed block",
        ),
        (
            "only BEGIN",
            format!("intro\n{BEGIN_MARKER}\nbody\n"),
            "without a matching END",
        ),
        (
            "only END",
            format!("intro\n{END_MARKER}\n"),
            "without a matching BEGIN",
        ),
        (
            "END before BEGIN",
            format!("{END_MARKER}\nbody\n{BEGIN_MARKER}\n"),
            "END marker before the BEGIN marker",
        ),
        (
            "two BEGIN, one END",
            format!("{BEGIN_MARKER}\na\n{BEGIN_MARKER}\n{END_MARKER}\n"),
            "expected exactly one complete managed block",
        ),
        (
            "one BEGIN, two END",
            format!("{BEGIN_MARKER}\na\n{END_MARKER}\n{END_MARKER}\n"),
            "expected exactly one complete managed block",
        ),
        (
            "inline BEGIN",
            format!("text {BEGIN_MARKER}\n{END_MARKER}\n"),
            "BEGIN marker that is not on its own line",
        ),
        (
            "inline END",
            format!("{BEGIN_MARKER}\nbody\n{END_MARKER} trailing\n"),
            "END marker that is not on its own line",
        ),
        (
            "indented BEGIN",
            format!("  {BEGIN_MARKER}\n{END_MARKER}\n"),
            "BEGIN marker that is not on its own line",
        ),
        (
            "trailing spaces after BEGIN",
            format!("{BEGIN_MARKER}  \n{END_MARKER}\n"),
            "BEGIN marker that is not on its own line",
        ),
    ];

    for (label, bad_content, needle) in cases {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(path(tmp.path(), "AGENTS.md"), bad_content.as_bytes()).unwrap();
        // A valid stale block in CLAUDE.md must not be replaced when AGENTS.md
        // has a structural problem; the missing cursor rule must not be created.
        let claude_original = format!("# Claude\n\n{}\n", stale_block("\n"));
        fs::write(path(tmp.path(), "CLAUDE.md"), claude_original.as_bytes()).unwrap();

        let out = run_with_root(tmp.path(), &[]);
        assert_exit(&out, 2, label);
        assert!(stdout(&out).is_empty(), "{label}: unexpected stdout:\n{}", stdout(&out));
        let err = stderr(&out);
        assert!(err.contains("error\tAGENTS.md:"), "{label}: stderr:\n{err}");
        assert!(err.contains(needle), "{label}: stderr should contain {needle:?}:\n{err}");
        assert!(err.contains("no files were written"), "{label}: abort summary missing:\n{err}");
        assert_eq!(
            fs::read(path(tmp.path(), "AGENTS.md")).unwrap(),
            bad_content.as_bytes(),
            "{label}: broken target changed"
        );
        assert_eq!(
            fs::read(path(tmp.path(), "CLAUDE.md")).unwrap(),
            claude_original.as_bytes(),
            "{label}: valid stale target changed"
        );
        assert!(!path(tmp.path(), CURSOR).exists(), "{label}: cursor target was created");
    }
}

#[test]
fn malformed_marker_in_a_later_target_and_check_mode_also_abort_without_writes() {
    // AGENTS.md is missing (would be created) and CLAUDE.md is broken: the
    // all-or-nothing plan must not create AGENTS.md or the cursor rule.
    let tmp = tempfile::tempdir().unwrap();
    let broken = format!("{}\n\n{}\n", block_lf(), block_lf());
    fs::write(path(tmp.path(), "CLAUDE.md"), broken.as_bytes()).unwrap();
    let out = run_with_root(tmp.path(), &[]);
    assert_exit(&out, 2, "broken CLAUDE.md");
    assert!(stderr(&out).contains("error\tCLAUDE.md:"), "stderr:\n{}", stderr(&out));
    assert!(
        !path(tmp.path(), "AGENTS.md").exists(),
        "AGENTS.md must not be created when another target fails"
    );
    assert!(
        !path(tmp.path(), ".cursor").exists(),
        ".cursor must not be created when another target fails"
    );
    assert_eq!(fs::read(path(tmp.path(), "CLAUDE.md")).unwrap(), broken.as_bytes());

    // --check with a structural error is exit 2, not exit 1, and writes nothing.
    let tmp = tempfile::tempdir().unwrap();
    let broken = format!("intro\n{BEGIN_MARKER}\nbody\n");
    fs::write(path(tmp.path(), "AGENTS.md"), broken.as_bytes()).unwrap();
    let out = run_with_root(tmp.path(), &["--check"]);
    assert_exit(&out, 2, "--check with structural error");
    assert!(stdout(&out).is_empty(), "unexpected stdout:\n{}", stdout(&out));
    assert_eq!(fs::read(path(tmp.path(), "AGENTS.md")).unwrap(), broken.as_bytes());
    assert!(!path(tmp.path(), "CLAUDE.md").exists());
}

#[test]
fn directory_targets_bad_parents_and_bad_roots_are_exit_2_without_side_effects() {
    // Target path is a directory.
    let tmp = tempfile::tempdir().unwrap();
    fs::create_dir(path(tmp.path(), "AGENTS.md")).unwrap();
    let out = run_with_root(tmp.path(), &[]);
    assert_exit(&out, 2, "directory target");
    assert!(stderr(&out).contains("target is a directory"), "stderr:\n{}", stderr(&out));
    assert!(!path(tmp.path(), "CLAUDE.md").exists());
    assert!(!path(tmp.path(), ".cursor").exists());

    // .cursor is a file, so the .cursor/rules parent cannot be created: caught at
    // plan time, before AGENTS.md / CLAUDE.md are written.
    let tmp = tempfile::tempdir().unwrap();
    fs::write(path(tmp.path(), ".cursor"), b"not a directory").unwrap();
    let out = run_with_root(tmp.path(), &[]);
    assert_exit(&out, 2, ".cursor is a file");
    let err = stderr(&out);
    assert!(err.contains("error\t.cursor/rules/autoatlas.mdc:"), "stderr:\n{err}");
    assert!(
        err.contains("cannot create parent directory") || err.contains("cannot inspect parent directory"),
        "stderr:\n{err}"
    );
    assert!(!path(tmp.path(), "AGENTS.md").exists(), "AGENTS.md must not be created");
    assert!(!path(tmp.path(), "CLAUDE.md").exists(), "CLAUDE.md must not be created");
    assert_eq!(fs::read(path(tmp.path(), ".cursor")).unwrap(), b"not a directory");

    // .cursor/rules exists as a file (not a directory).
    let tmp = tempfile::tempdir().unwrap();
    fs::create_dir(path(tmp.path(), ".cursor")).unwrap();
    fs::write(path(tmp.path(), ".cursor/rules"), b"file in the way").unwrap();
    let out = run_with_root(tmp.path(), &[]);
    assert_exit(&out, 2, ".cursor/rules is a file");
    assert!(!path(tmp.path(), "AGENTS.md").exists());
    assert!(!path(tmp.path(), "CLAUDE.md").exists());
    assert_eq!(fs::read(path(tmp.path(), ".cursor/rules")).unwrap(), b"file in the way");

    // Missing root: exit 2 and the root directory is not created.
    let holder = tempfile::tempdir().unwrap();
    let missing = holder.path().join("does-not-exist");
    let out = run_with_root(&missing, &[]);
    assert_exit(&out, 2, "missing root");
    assert!(
        stderr(&out).contains("root directory does not exist"),
        "stderr:\n{}",
        stderr(&out)
    );
    assert!(!missing.exists(), "root must not be created");

    // Root is a file.
    let holder = tempfile::tempdir().unwrap();
    let file_root = holder.path().join("root-file");
    fs::write(&file_root, b"file").unwrap();
    let out = run_with_root(&file_root, &[]);
    assert_exit(&out, 2, "file root");
    assert!(stderr(&out).contains("not a directory"), "stderr:\n{}", stderr(&out));
    assert_eq!(fs::read(&file_root).unwrap(), b"file");
}

// ---------------------------------------------------------------------------
// --dry-run, --check and --json
// ---------------------------------------------------------------------------

#[test]
fn dry_run_previews_all_actions_without_creating_or_modifying_anything() {
    // Fresh root: all would-create, exit 0, root stays empty.
    let tmp = tempfile::tempdir().unwrap();
    let out = run_with_root(tmp.path(), &["--dry-run"]);
    assert_exit(&out, 0, "dry-run fresh root");
    for rel in TARGETS {
        assert_has_line(&out, &format!("would-create\t{rel}"));
    }
    assert!(
        stdout(&out).contains("(dry run; nothing written)"),
        "dry-run summary:\n{}",
        stdout(&out)
    );
    assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 0, "dry-run created entries");

    // Mixed root: would-append, would-replace, unchanged; bytes untouched.
    let tmp = tempfile::tempdir().unwrap();
    let agents_orig = "# Agents\n\nkeep\n";
    let claude_orig = format!("# Claude\n\n{}\n", stale_block("\n"));
    fs::write(path(tmp.path(), "AGENTS.md"), agents_orig).unwrap();
    fs::write(path(tmp.path(), "CLAUDE.md"), claude_orig.as_bytes()).unwrap();
    fs::create_dir_all(path(tmp.path(), ".cursor/rules")).unwrap();
    fs::write(path(tmp.path(), CURSOR), CANONICAL_BLOCK).unwrap();

    let out = run_with_root(tmp.path(), &["--dry-run"]);
    assert_exit(&out, 0, "dry-run mixed root");
    assert_has_line(&out, "would-append\tAGENTS.md");
    assert_has_line(&out, "would-replace\tCLAUDE.md");
    assert_has_line(&out, "unchanged\t.cursor/rules/autoatlas.mdc");
    assert!(
        stdout(&out).contains("2 would change, 1 unchanged (dry run; nothing written)"),
        "dry-run mixed summary:\n{}",
        stdout(&out)
    );
    assert_eq!(fs::read(path(tmp.path(), "AGENTS.md")).unwrap(), agents_orig.as_bytes());
    assert_eq!(fs::read(path(tmp.path(), "CLAUDE.md")).unwrap(), claude_orig.as_bytes());
    assert_eq!(fs::read(path(tmp.path(), CURSOR)).unwrap(), CANONICAL_BLOCK.as_bytes());
    assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 3, "dry-run must not create extra entries");
}

#[test]
fn check_exits_1_when_out_of_date_0_when_current_and_never_writes() {
    // Fresh root: out of date, exit 1, nothing created.
    let tmp = tempfile::tempdir().unwrap();
    let out = run_with_root(tmp.path(), &["--check"]);
    assert_exit(&out, 1, "check fresh root");
    for rel in TARGETS {
        assert_has_line(&out, &format!("would-create\t{rel}"));
    }
    assert!(stdout(&out).contains("out of date"), "check summary:\n{}", stdout(&out));
    assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 0, "--check created entries");

    // Apply, then --check is exit 0 and leaves bytes alone.
    let tmp = tempfile::tempdir().unwrap();
    assert_exit(&run_with_root(tmp.path(), &[]), 0, "apply");
    let before: Vec<Vec<u8>> = TARGETS.iter().map(|rel| snapshot_file(&path(tmp.path(), rel))).collect();
    let out = run_with_root(tmp.path(), &["--check"]);
    assert_exit(&out, 0, "check current root");
    for rel in TARGETS {
        assert_has_line(&out, &format!("unchanged\t{rel}"));
    }
    assert!(stdout(&out).contains("up to date"), "check summary:\n{}", stdout(&out));
    let after: Vec<Vec<u8>> = TARGETS.iter().map(|rel| snapshot_file(&path(tmp.path(), rel))).collect();
    assert_eq!(before, after);

    // Mixed root: one current, one stale, one missing -> exit 1 and no writes.
    let tmp = tempfile::tempdir().unwrap();
    fs::write(path(tmp.path(), "AGENTS.md"), CANONICAL_BLOCK).unwrap();
    let claude_orig = format!("# Claude\n\n{}\n", stale_block("\n"));
    fs::write(path(tmp.path(), "CLAUDE.md"), claude_orig.as_bytes()).unwrap();
    let out = run_with_root(tmp.path(), &["--check"]);
    assert_exit(&out, 1, "check mixed root");
    assert_has_line(&out, "unchanged\tAGENTS.md");
    assert_has_line(&out, "would-replace\tCLAUDE.md");
    assert_has_line(&out, "would-create\t.cursor/rules/autoatlas.mdc");
    assert_eq!(fs::read(path(tmp.path(), "AGENTS.md")).unwrap(), CANONICAL_BLOCK.as_bytes());
    assert_eq!(fs::read(path(tmp.path(), "CLAUDE.md")).unwrap(), claude_orig.as_bytes());
    assert!(!path(tmp.path(), ".cursor").exists(), "--check must not create .cursor");
}

#[test]
fn dry_run_and_check_are_mutually_exclusive_usage_errors() {
    let tmp = tempfile::tempdir().unwrap();
    let out = run_with_root(tmp.path(), &["--dry-run", "--check"]);
    assert_exit(&out, 2, "--dry-run --check");
    assert!(
        stderr(&out).to_lowercase().contains("cannot be used with"),
        "stderr:\n{}",
        stderr(&out)
    );
    assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 0, "usage error must write nothing");
}

#[test]
fn json_output_reports_status_action_and_errors() {
    let tmp = tempfile::tempdir().unwrap();
    let out = run_with_root(tmp.path(), &["--dry-run", "--json"]);
    assert_exit(&out, 0, "dry-run json");
    assert_eq!(stderr(&out), "", "JSON mode should not print human lines to stderr on success");
    let entries: serde_json::Value = serde_json::from_str(&stdout(&out)).expect("valid JSON");
    let array = entries.as_array().expect("top-level JSON array");
    assert_eq!(array.len(), 3);
    for (entry, rel) in array.iter().zip(TARGETS) {
        assert_eq!(entry["path"], rel);
        assert_eq!(entry["status"], "would-create");
        assert_eq!(entry["action"], "create");
        assert_eq!(entry["changed"], true);
        assert!(entry.get("error").is_none(), "success entries must not carry an error field");
    }
    assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 0);

    let out = run_with_root(tmp.path(), &["--json"]);
    assert_exit(&out, 0, "apply json");
    let entries: serde_json::Value = serde_json::from_str(&stdout(&out)).unwrap();
    let array = entries.as_array().unwrap();
    assert_eq!(array.len(), 3);
    for (entry, rel) in array.iter().zip(TARGETS) {
        assert_eq!(entry["path"], rel);
        assert_eq!(entry["status"], "created");
        assert_eq!(entry["action"], "create");
        assert_eq!(entry["changed"], true);
    }

    let out = run_with_root(tmp.path(), &["--check", "--json"]);
    assert_exit(&out, 0, "check json current");
    let entries: serde_json::Value = serde_json::from_str(&stdout(&out)).unwrap();
    for entry in entries.as_array().unwrap() {
        assert_eq!(entry["status"], "unchanged");
        assert_eq!(entry["action"], "none");
        assert_eq!(entry["changed"], false);
    }

    // Plan error: exit 2, a single error entry for the broken target, no writes.
    let tmp = tempfile::tempdir().unwrap();
    fs::write(path(tmp.path(), "AGENTS.md"), format!("intro\n{BEGIN_MARKER}\nbody\n")).unwrap();
    let out = run_with_root(tmp.path(), &["--json"]);
    assert_exit(&out, 2, "json structural error");
    let entries: serde_json::Value = serde_json::from_str(&stdout(&out)).expect("valid JSON on error");
    let array = entries.as_array().unwrap();
    assert_eq!(array.len(), 1);
    assert_eq!(array[0]["path"], "AGENTS.md");
    assert_eq!(array[0]["status"], "error");
    assert_eq!(array[0]["action"], "error");
    assert_eq!(array[0]["changed"], false);
    assert!(
        array[0]["error"].as_str().unwrap().contains("without a matching END"),
        "error entry: {}",
        array[0]
    );
    assert!(!path(tmp.path(), "CLAUDE.md").exists());
}
