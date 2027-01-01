//! `atlas link`: write or update the AutoAtlas managed block in the three
//! harness instruction files under one repository root.
//!
//! The in-process replacement for `scripts/atlas-link.*`. The managed block
//! text is embedded from `examples/harness/AGENTS.atlas.md` at compile time,
//! so that snapshot stays the single canonical copy (there is no second copy
//! of the block in this module).
//!
//! Safety model:
//! 1. Plan every target first (read + decode + validate markers + compute the
//!    new bytes). Any structural, encoding, read or parent-path error aborts
//!    the whole command before a single file is written (exit 2).
//! 2. Only then apply the changed targets. If a write fails, targets already
//!    written are rolled back on a best-effort basis using the original bytes.
//! 3. Bytes outside the managed block are preserved: the new text is the old
//!    decoded text with exactly one marker span replaced. Existing files are
//!    re-encoded in their original encoding (UTF-8, UTF-8 BOM, UTF-16 LE/BE
//!    BOM) and the managed block follows the file's newline style.

use serde::Serialize;
use std::fs;
use std::io;
use std::path::Path;

/// Exact opening marker of an AutoAtlas managed block.
pub const BEGIN_MARKER: &str = "<!-- BEGIN AutoAtlas managed block -->";
/// Exact closing marker of an AutoAtlas managed block.
pub const END_MARKER: &str = "<!-- END AutoAtlas managed block -->";

/// Repository-relative targets, in the order they are planned, applied and printed.
pub const TARGETS: [&str; 3] = ["AGENTS.md", "CLAUDE.md", ".cursor/rules/autoatlas.mdc"];

/// The one canonical managed block snapshot (LF, trailing newline included).
///
/// Embedded at compile time so the installed block and the snapshot cannot
/// drift apart. The snapshot is never modified by this module.
pub const CANONICAL_BLOCK: &str = include_str!("../examples/harness/AGENTS.atlas.md");

/// Exit code: success / up to date (`--check`) / `--dry-run`.
pub const EXIT_OK: i32 = 0;
/// Exit code: `--check` found targets that would change.
pub const EXIT_OUT_OF_DATE: i32 = 1;
/// Exit code: usage, root, marker, encoding, read or write error.
pub const EXIT_ERROR: i32 = 2;

/// Options for [`run_link`].
#[derive(Debug, Clone, Copy, Default)]
pub struct LinkOptions {
    /// Preview `would-*` statuses; write nothing; exit 0 even if changes are pending.
    pub dry_run: bool,
    /// CI mode: write nothing; exit 1 if any target would change, 0 when up to date.
    pub check: bool,
    /// Print a JSON array of target results instead of the human-readable lines.
    pub json: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LinkStatus {
    Created,
    Appended,
    Replaced,
    Unchanged,
}

impl LinkStatus {
    fn is_changed(self) -> bool {
        !matches!(self, LinkStatus::Unchanged)
    }

    /// Token printed in human output and stored in the JSON `status` field.
    fn report_token(self, preview: bool) -> &'static str {
        match (self, preview) {
            (LinkStatus::Created, false) => "created",
            (LinkStatus::Created, true) => "would-create",
            (LinkStatus::Appended, false) => "appended",
            (LinkStatus::Appended, true) => "would-append",
            (LinkStatus::Replaced, false) => "replaced",
            (LinkStatus::Replaced, true) => "would-replace",
            (LinkStatus::Unchanged, _) => "unchanged",
        }
    }

    /// Operation stored in the JSON `action` field.
    fn action(self) -> &'static str {
        match self {
            LinkStatus::Created => "create",
            LinkStatus::Appended => "append",
            LinkStatus::Replaced => "replace",
            LinkStatus::Unchanged => "none",
        }
    }
}

#[derive(Debug)]
struct TargetPlan {
    rel: &'static str,
    status: LinkStatus,
    /// Bytes to write for changed targets; `None` when unchanged.
    bytes: Option<Vec<u8>>,
    /// Original bytes for rollback; `None` for a newly-created target.
    restore: Option<Vec<u8>>,
}

#[derive(Debug)]
struct TargetError {
    rel: &'static str,
    message: String,
}

#[derive(Debug)]
struct ApplyFailure {
    rel: &'static str,
    message: String,
    rollback_errors: Vec<String>,
}

impl ApplyFailure {
    fn json_message(&self) -> String {
        if self.rollback_errors.is_empty() {
            format!("{} (rollback restored the previous state, best effort)", self.message)
        } else {
            format!("{} (rollback incomplete: {})", self.message, self.rollback_errors.join("; "))
        }
    }
}

#[derive(Debug, Serialize)]
struct JsonEntry {
    path: Option<&'static str>,
    status: &'static str,
    action: &'static str,
    changed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

fn plan_entry(plan: &TargetPlan, preview: bool) -> JsonEntry {
    JsonEntry {
        path: Some(plan.rel),
        status: plan.status.report_token(preview),
        action: plan.status.action(),
        changed: plan.status.is_changed(),
        error: None,
    }
}

fn error_entry(path: Option<&'static str>, message: String) -> JsonEntry {
    JsonEntry {
        path,
        status: "error",
        action: "error",
        changed: false,
        error: Some(message),
    }
}

fn print_json(entries: &[JsonEntry]) {
    match serde_json::to_string_pretty(entries) {
        Ok(text) => println!("{text}"),
        Err(error) => eprintln!("error: failed to serialize link JSON output: {error}"),
    }
}

/// Plan and (unless `--dry-run` / `--check`) apply the managed block to the
/// three fixed targets under `root`. Prints the report and returns the
/// process exit code (0 / 1 / 2; see [`EXIT_OK`], [`EXIT_OUT_OF_DATE`],
/// [`EXIT_ERROR`]).
///
/// `root` must already exist and be a directory; it is never created.
pub fn run_link(root: &Path, options: &LinkOptions) -> i32 {
    if let Err(message) = validate_root(root) {
        if options.json {
            print_json(&[error_entry(None, message)]);
        } else {
            eprintln!("error: {message}");
        }
        return EXIT_ERROR;
    }

    // Phase 1: plan all targets. No writes happen here.
    let mut plans: Vec<TargetPlan> = Vec::with_capacity(TARGETS.len());
    let mut errors: Vec<TargetError> = Vec::new();
    for rel in TARGETS {
        match plan_target(root, rel) {
            Ok(plan) => plans.push(plan),
            Err(message) => errors.push(TargetError { rel, message }),
        }
    }

    // All-or-nothing: one bad target aborts the whole run before any write.
    if !errors.is_empty() {
        if options.json {
            let entries: Vec<JsonEntry> = errors
                .iter()
                .map(|error| error_entry(Some(error.rel), error.message.clone()))
                .collect();
            print_json(&entries);
        } else {
            for error in &errors {
                eprintln!("error\t{}: {}", error.rel, error.message);
            }
            eprintln!(
                "summary: aborted; no files were written ({} target error(s))",
                errors.len()
            );
        }
        return EXIT_ERROR;
    }

    let preview = options.dry_run || options.check;
    let would_change = plans.iter().filter(|plan| plan.status.is_changed()).count();

    if preview {
        if options.json {
            let entries: Vec<JsonEntry> = plans.iter().map(|plan| plan_entry(plan, true)).collect();
            print_json(&entries);
        } else {
            for plan in &plans {
                println!("{}\t{}", plan.status.report_token(true), plan.rel);
            }
            if options.check {
                if would_change > 0 {
                    println!(
                        "summary: {} would change, {} unchanged (check mode; nothing written; out of date)",
                        would_change,
                        plans.len() - would_change
                    );
                } else {
                    println!(
                        "summary: all {} targets unchanged (check mode; up to date)",
                        plans.len()
                    );
                }
            } else {
                println!(
                    "summary: {} would change, {} unchanged (dry run; nothing written)",
                    would_change,
                    plans.len() - would_change
                );
            }
        }
        return if options.check && would_change > 0 {
            EXIT_OUT_OF_DATE
        } else {
            EXIT_OK
        };
    }

    // Phase 2: apply. Only changed targets are written.
    if let Err(failure) = apply_plan(root, &plans) {
        if options.json {
            print_json(&[error_entry(Some(failure.rel), failure.json_message())]);
        } else {
            eprintln!("error\t{}: {}", failure.rel, failure.message);
            for rollback_error in &failure.rollback_errors {
                eprintln!("rollback-error\t{rollback_error}");
            }
            if failure.rollback_errors.is_empty() {
                eprintln!("summary: write failed; rollback restored the previous state (best effort)");
            } else {
                eprintln!(
                    "summary: write failed; rollback was incomplete ({} error(s)); inspect the targets manually",
                    failure.rollback_errors.len()
                );
            }
        }
        return EXIT_ERROR;
    }

    if options.json {
        let entries: Vec<JsonEntry> = plans.iter().map(|plan| plan_entry(plan, false)).collect();
        print_json(&entries);
    } else {
        let mut created = 0usize;
        let mut appended = 0usize;
        let mut replaced = 0usize;
        let mut unchanged = 0usize;
        for plan in &plans {
            println!("{}\t{}", plan.status.report_token(false), plan.rel);
            match plan.status {
                LinkStatus::Created => created += 1,
                LinkStatus::Appended => appended += 1,
                LinkStatus::Replaced => replaced += 1,
                LinkStatus::Unchanged => unchanged += 1,
            }
        }
        println!(
            "summary: {} created, {} appended, {} replaced, {} unchanged",
            created, appended, replaced, unchanged
        );
    }
    EXIT_OK
}

fn validate_root(root: &Path) -> Result<(), String> {
    match fs::metadata(root) {
        Ok(meta) if meta.is_dir() => Ok(()),
        Ok(_) => Err(format!("root path is not a directory: {}", root.display())),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Err(format!(
            "root directory does not exist: {} (not created; pass an existing repository root)",
            root.display()
        )),
        Err(error) => Err(format!(
            "cannot access root directory {}: {error}",
            root.display()
        )),
    }
}

/// Plan one target without writing anything.
///
/// `Created` for a missing file, `Appended` for an existing file without any
/// marker, `Replaced` for an existing file with exactly one valid block, and
/// `Unchanged` when re-encoding the planned text yields the original bytes.
fn plan_target(root: &Path, rel: &'static str) -> Result<TargetPlan, String> {
    let path = root.join(rel);
    let meta = match fs::metadata(&path) {
        Ok(meta) => Some(meta),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => {
            // On Linux a path whose ancestor is a regular file fails with
            // NotADirectory (os error 20), while Windows reports NotFound and
            // reaches the ensure_parent_creatable check below. Classify the
            // parent problem first so both platforms give the same actionable
            // message instead of a bare "cannot inspect target".
            if let Err(parent_error) = ensure_parent_creatable(&path) {
                return Err(parent_error);
            }
            return Err(format!("cannot inspect target: {error}"));
        }
    };

    match meta {
        Some(meta) if meta.is_dir() => {
            Err("target is a directory, not a file; move it or remove it manually".to_string())
        }
        Some(_) => {
            let original = fs::read(&path).map_err(|error| format!("cannot read target: {error}"))?;
            let (encoding, text) = decode_text(&original)?;
            let newline = newline_for(&text);
            match locate_block(&text)? {
                Some((begin, end)) => {
                    // Replace only the bytes from the BEGIN marker through the END
                    // marker; whatever follows (including the line terminator after
                    // END and the EOF newline state) is outside the block.
                    let block = block_for(newline);
                    let mut new_text = String::with_capacity(text.len() + block.len());
                    new_text.push_str(&text[..begin]);
                    new_text.push_str(&block);
                    new_text.push_str(&text[end..]);
                    if new_text == text {
                        Ok(TargetPlan {
                            rel,
                            status: LinkStatus::Unchanged,
                            bytes: None,
                            restore: None,
                        })
                    } else {
                        let new_bytes = encode_text(encoding, &new_text);
                        Ok(TargetPlan {
                            rel,
                            status: LinkStatus::Replaced,
                            bytes: Some(new_bytes),
                            restore: Some(original),
                        })
                    }
                }
                None => {
                    let new_text = append_block(&text, &block_for(newline), newline);
                    let new_bytes = encode_text(encoding, &new_text);
                    if new_bytes == original {
                        Ok(TargetPlan {
                            rel,
                            status: LinkStatus::Unchanged,
                            bytes: None,
                            restore: None,
                        })
                    } else {
                        Ok(TargetPlan {
                            rel,
                            status: LinkStatus::Appended,
                            bytes: Some(new_bytes),
                            restore: Some(original),
                        })
                    }
                }
            }
        }
        None => {
            // Missing target: check that its parent chain can be created before
            // deciding the whole plan is valid (e.g. `.cursor` is a file).
            ensure_parent_creatable(&path)?;
            let mut new_bytes = block_base().as_bytes().to_vec();
            new_bytes.push(b'\n');
            Ok(TargetPlan {
                rel,
                status: LinkStatus::Created,
                bytes: Some(new_bytes),
                restore: None,
            })
        }
    }
}

/// Write the changed targets. If one write fails, best-effort restore every
/// target already written (or that may have been partially written):
/// original bytes for existing files, remove for newly-created files.
fn apply_plan(root: &Path, plans: &[TargetPlan]) -> Result<(), ApplyFailure> {
    let mut attempted: Vec<usize> = Vec::new();
    for (index, plan) in plans.iter().enumerate() {
        let Some(new_bytes) = plan.bytes.as_deref() else {
            continue;
        };
        attempted.push(index);
        let path = root.join(plan.rel);
        let result: io::Result<()> = (|| {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(&path, new_bytes)?;
            Ok(())
        })();
        if let Err(error) = result {
            let mut rollback_errors = Vec::new();
            for &done_index in attempted.iter().rev() {
                let done = &plans[done_index];
                let done_path = root.join(done.rel);
                let rollback_result = match &done.restore {
                    Some(original) => fs::write(&done_path, original),
                    None => match fs::remove_file(&done_path) {
                        Ok(()) => Ok(()),
                        Err(remove_error) if remove_error.kind() == io::ErrorKind::NotFound => Ok(()),
                        Err(remove_error) => Err(remove_error),
                    },
                };
                if let Err(rollback_error) = rollback_result {
                    rollback_errors.push(format!("{}: {rollback_error}", done.rel));
                }
            }
            return Err(ApplyFailure {
                rel: plan.rel,
                message: format!("failed to write {}: {error}", path.display()),
                rollback_errors,
            });
        }
    }
    Ok(())
}

/// For a missing target, walk up to the nearest existing ancestor and require
/// it to be a directory (so `.cursor` being a file is reported at plan time,
/// before any other target is written).
fn ensure_parent_creatable(path: &Path) -> Result<(), String> {
    let mut current = path.parent();
    while let Some(dir) = current {
        match fs::metadata(dir) {
            Ok(meta) if meta.is_dir() => return Ok(()),
            Ok(_) => {
                return Err(format!(
                    "cannot create parent directory {}: a non-directory entry with that name is in the way",
                    dir.display()
                ));
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => current = dir.parent(),
            Err(error) => {
                return Err(format!(
                    "cannot inspect parent directory {}: {error}",
                    dir.display()
                ));
            }
        }
    }
    Err(format!(
        "cannot find an existing parent directory for {}",
        path.display()
    ))
}

/// The canonical block without its final newline(s). The snapshot itself ends
/// with exactly one LF; stripping trailing line endings makes the append/replace
/// logic independent of whether a future snapshot ends with a newline.
fn block_base() -> &'static str {
    CANONICAL_BLOCK.trim_end_matches(|c| c == '\n' || c == '\r')
}

/// The canonical block body with every internal LF converted to `newline`
/// (no trailing newline after the END marker).
fn block_for(newline: &str) -> String {
    let base = block_base();
    if newline == "\r\n" {
        base.replace('\n', "\r\n")
    } else {
        base.to_string()
    }
}

fn newline_for(text: &str) -> &'static str {
    if text.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    }
}

/// Append the block to existing text, separated by exactly one blank line.
/// The returned text always ends with `newline` after the END marker.
fn append_block(text: &str, block: &str, newline: &str) -> String {
    let tail = format!("{block}{newline}");
    if text.is_empty() {
        // Existing but empty file: same bytes as a fresh file.
        tail
    } else if text.ends_with("\r\n\r\n") || text.ends_with("\n\n") {
        // Already ends with a blank line: attach the block directly.
        format!("{text}{tail}")
    } else if text.ends_with('\n') {
        // Single trailing line ending: add one more to get a blank line.
        format!("{text}{newline}{tail}")
    } else {
        // No trailing newline: add two so a blank line separates the text.
        format!("{text}{newline}{newline}{tail}")
    }
}

// ---------------------------------------------------------------------------
// Managed marker detection
// ---------------------------------------------------------------------------

/// Locate the single managed block in `text`, or `None` when no marker text
/// occurs at all.
///
/// Structural errors (any mismatch) are returned as a human message. A valid
/// block requires: exactly one BEGIN and one END occurrence, BEGIN before END,
/// and each marker on a line of its own (line endings LF or CRLF; no indentation
/// and no trailing text/spaces on the marker line).
///
/// Returns the byte range `[begin, end)` spanning from the first byte of the
/// BEGIN marker through the last byte of the END marker. Line terminators
/// around the markers are deliberately outside this range.
fn locate_block(text: &str) -> Result<Option<(usize, usize)>, String> {
    let begins: Vec<usize> = text
        .match_indices(BEGIN_MARKER)
        .map(|(index, _)| index)
        .collect();
    let ends: Vec<usize> = text
        .match_indices(END_MARKER)
        .map(|(index, _)| index)
        .collect();
    let begin_count = begins.len();
    let end_count = ends.len();

    if begin_count == 0 && end_count == 0 {
        return Ok(None);
    }
    if begin_count == 0 {
        return Err(format!(
            "found {end_count} END marker(s) without a matching BEGIN marker; fix the markers manually"
        ));
    }
    if end_count == 0 {
        return Err(format!(
            "found {begin_count} BEGIN marker(s) without a matching END marker; fix the markers manually"
        ));
    }
    if begin_count > 1 || end_count > 1 {
        return Err(format!(
            "found {begin_count} BEGIN / {end_count} END marker(s); expected exactly one complete managed block (duplicate or stray markers); fix the markers manually"
        ));
    }

    let begin = begins[0];
    let end = ends[0];
    if end < begin {
        return Err(
            "found the END marker before the BEGIN marker; fix the marker order manually".to_string(),
        );
    }
    if !is_marker_line(text, begin, BEGIN_MARKER) {
        return Err(
            "found a BEGIN marker that is not on its own line; the marker line must contain only the marker; fix it manually"
                .to_string(),
        );
    }
    if !is_marker_line(text, end, END_MARKER) {
        return Err(
            "found an END marker that is not on its own line; the marker line must contain only the marker; fix it manually"
                .to_string(),
        );
    }
    Ok(Some((begin, end + END_MARKER.len())))
}

/// True when the marker at `pos` starts a line and is followed by LF, CRLF, or
/// end of text (nothing else on the line).
fn is_marker_line(text: &str, pos: usize, marker: &str) -> bool {
    if pos != 0 && text.as_bytes()[pos - 1] != b'\n' {
        return false;
    }
    let after = pos + marker.len();
    let rest = &text[after..];
    rest.is_empty() || rest.starts_with('\n') || rest.starts_with("\r\n")
}

// ---------------------------------------------------------------------------
// Text encodings and newline style
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TextEncoding {
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
}

const UTF8_BOM: [u8; 3] = [0xEF, 0xBB, 0xBF];
const NUL_ERROR: &str = "file contains NUL bytes and cannot be edited safely as text (BOM-less UTF-16 or binary?); convert it to UTF-8 and retry (file left untouched)";

/// Decode the supported text encodings. UTF-8 (with or without BOM) and UTF-16
/// LE/BE **with a BOM** round-trip losslessly; anything else is an error.
fn decode_text(bytes: &[u8]) -> Result<(TextEncoding, String), String> {
    if bytes.starts_with(&[0xFF, 0xFE, 0x00, 0x00]) {
        return Err(
            "UTF-32 LE is not supported; convert the file to UTF-8 and retry (file left untouched)"
                .to_string(),
        );
    }
    if bytes.starts_with(&[0x00, 0x00, 0xFE, 0xFF]) {
        return Err(
            "UTF-32 BE is not supported; convert the file to UTF-8 and retry (file left untouched)"
                .to_string(),
        );
    }
    if bytes.starts_with(&UTF8_BOM) {
        let text = std::str::from_utf8(&bytes[UTF8_BOM.len()..]).map_err(|_| {
            "file has a UTF-8 BOM but is not valid UTF-8; convert it to UTF-8 and retry (file left untouched)"
                .to_string()
        })?;
        if text.contains('\0') {
            return Err(NUL_ERROR.to_string());
        }
        return Ok((TextEncoding::Utf8Bom, text.to_string()));
    }
    if bytes.starts_with(&[0xFF, 0xFE]) {
        return Ok((TextEncoding::Utf16Le, decode_utf16(&bytes[2..], true)?));
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        return Ok((TextEncoding::Utf16Be, decode_utf16(&bytes[2..], false)?));
    }
    let text = std::str::from_utf8(bytes).map_err(|_| {
        "file is not valid UTF-8 and has no UTF-16 BOM; convert it to UTF-8 and retry (file left untouched)"
            .to_string()
    })?;
    if text.contains('\0') {
        return Err(NUL_ERROR.to_string());
    }
    Ok((TextEncoding::Utf8, text.to_string()))
}

fn decode_utf16(bytes: &[u8], little_endian: bool) -> Result<String, String> {
    if bytes.len() % 2 != 0 {
        return Err(
            "UTF-16 file has an odd number of bytes after the BOM; cannot decode it safely (file left untouched)"
                .to_string(),
        );
    }
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|chunk| {
            if little_endian {
                u16::from_le_bytes([chunk[0], chunk[1]])
            } else {
                u16::from_be_bytes([chunk[0], chunk[1]])
            }
        })
        .collect();
    String::from_utf16(&units).map_err(|_| {
        "UTF-16 file contains an invalid surrogate; cannot decode it safely (file left untouched)"
            .to_string()
    })
}

fn encode_text(encoding: TextEncoding, text: &str) -> Vec<u8> {
    match encoding {
        TextEncoding::Utf8 => text.as_bytes().to_vec(),
        TextEncoding::Utf8Bom => {
            let mut out = Vec::with_capacity(UTF8_BOM.len() + text.len());
            out.extend_from_slice(&UTF8_BOM);
            out.extend_from_slice(text.as_bytes());
            out
        }
        TextEncoding::Utf16Le => encode_utf16(text, true),
        TextEncoding::Utf16Be => encode_utf16(text, false),
    }
}

fn encode_utf16(text: &str, little_endian: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(2 + text.len() * 2);
    if little_endian {
        out.extend_from_slice(&[0xFF, 0xFE]);
    } else {
        out.extend_from_slice(&[0xFE, 0xFF]);
    }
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
