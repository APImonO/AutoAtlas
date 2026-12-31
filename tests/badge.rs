//! Contract tests for `atlas badge` (plan.md T0-2): deterministic shields-style
//! SVG, verdict colour mapping, XML escaping / well-formedness, stdout and
//! `--out` output, `--from-json` (audit summary, full assessment, stdin), and
//! the "badge is a renderer" exit-code contract (0 on success, 2 on error).
//!
//! No new dependency is used: well-formedness is checked by a small test-only
//! XML scanner below, and (on Windows) additionally by the OS XML parser.

use std::collections::BTreeSet;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use autoatlas::badge::{
    escape_xml, render_badge, verdict_colors, COLOR_ADVISORY, COLOR_BLOCKED, COLOR_PASS, COLOR_UNKNOWN,
};
use serde_json::Value;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn atlas(cwd: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_atlas"))
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("run atlas binary")
}

fn run_with_stdin(cwd: &Path, args: &[&str], input: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_atlas"))
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn atlas binary");
    child.stdin.take().expect("stdin pipe").write_all(input).expect("write stdin");
    child.wait_with_output().expect("wait for atlas binary")
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).to_string()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).to_string()
}

fn write_file(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, content).unwrap();
}

fn clean_repo() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    write_file(tmp.path(), "src/app.js", "export function add(a, b) { return a + b; }\n");
    tmp
}

fn example_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("examples").join("polyglot-demo")
}

fn copy_dir_all(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap();
    for entry in fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        let to = dst.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir_all(&entry.path(), &to);
        } else {
            fs::copy(entry.path(), &to).unwrap();
        }
    }
}

/// Temp copy so the checked-in example's `.autoatlas/` is never touched by tests.
fn demo_copy() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("polyglot-demo");
    copy_dir_all(&example_dir(), &root);
    (tmp, root)
}

// ---------------------------------------------------------------------------
// Test-only XML well-formedness scanner (subset emitted by the badge:
// prolog, one root, paired / self-closing tags, double-quoted attributes,
// predefined or numeric entities only, no raw markup characters in text).
// ---------------------------------------------------------------------------

fn is_numeric_entity(entity: &str) -> bool {
    let Some(n) = entity.strip_prefix('#') else { return false; };
    if let Some(hex) = n.strip_prefix('x').or_else(|| n.strip_prefix('X')) {
        !hex.is_empty() && hex.chars().all(|c| c.is_ascii_hexdigit())
    } else {
        !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())
    }
}

fn assert_valid_xml_text(text: &str) {
    let legal = |c: char| c == '\n' || c == '\r' || c == '\t' || c >= '\u{20}';
    let mut rest = text;
    loop {
        let amp = rest.find('&');
        let end = amp.unwrap_or(rest.len());
        let chunk = &rest[..end];
        assert!(!chunk.contains('<'), "raw '<' inside XML text: {text:?}");
        assert!(chunk.chars().all(legal), "XML-illegal control character in {text:?}");
        let Some(i) = amp else { break; };
        let after = &rest[i + 1..];
        let semi = after.find(';').unwrap_or_else(|| panic!("bare '&' in XML text: {text:?}"));
        let entity = &after[..semi];
        assert!(
            matches!(entity, "amp" | "lt" | "gt" | "quot" | "apos") || is_numeric_entity(entity),
            "unknown XML entity &{entity}; in {text:?}"
        );
        rest = &after[semi + 1..];
    }
}

fn assert_well_formed(svg: &str) {
    let text = svg.strip_suffix('\n').unwrap_or(svg);
    assert!(text.starts_with("<?xml "), "SVG must start with an XML declaration");
    assert!(text.ends_with("</svg>"), "root <svg> must be closed");
    let mut s = text;
    let mut stack: Vec<String> = Vec::new();
    let mut roots = 0usize;
    while !s.is_empty() {
        if s.starts_with("<?xml") {
            let rest = &s["<?xml".len()..];
            let end = rest.find("?>").expect("XML declaration must close with ?>");
            s = &rest[end + 2..];
            if let Some(r) = s.strip_prefix('\n') {
                s = r;
            }
            continue;
        }
        if let Some(rest) = s.strip_prefix("</") {
            let end = rest.find('>').expect("closing tag must end with >");
            let name = rest[..end].trim();
            let opened = stack.pop().unwrap_or_else(|| panic!("closing </{name}> without an open tag"));
            assert_eq!(opened, name, "mismatched closing tag </{name}>");
            s = &rest[end + 1..];
            continue;
        }
        if let Some(rest) = s.strip_prefix('<') {
            let end = rest.find('>').expect("tag must end with >");
            let raw = &rest[..end];
            s = &rest[end + 1..];
            assert!(!raw.starts_with('!') && !raw.starts_with('?'), "unexpected markup <{raw}>");
            let self_closing = raw.ends_with('/');
            let body = if self_closing { &raw[..raw.len() - 1] } else { raw };
            let name_end = body.find(char::is_whitespace).unwrap_or(body.len());
            let name = &body[..name_end];
            assert!(!name.is_empty(), "empty tag name");
            assert!(
                name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == ':'),
                "invalid tag name {name:?}"
            );
            if stack.is_empty() {
                roots += 1;
                assert_eq!(roots, 1, "more than one root element");
            }
            let mut attrs = body[name_end..].trim();
            let mut seen: BTreeSet<String> = BTreeSet::new();
            while !attrs.is_empty() {
                let eq = attrs
                    .find('=')
                    .unwrap_or_else(|| panic!("attribute without '=' in <{name}>: {attrs:?}"));
                let aname = attrs[..eq].trim();
                assert!(!aname.is_empty(), "empty attribute name in <{name}>");
                assert!(
                    aname.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == ':'),
                    "invalid attribute name {aname:?}"
                );
                assert!(seen.insert(aname.to_string()), "duplicate attribute {aname} on <{name}>");
                let after = attrs[eq + 1..].trim_start();
                let after = after
                    .strip_prefix('"')
                    .unwrap_or_else(|| panic!("attribute {aname} on <{name}> must be double-quoted"));
                let close = after
                    .find('"')
                    .unwrap_or_else(|| panic!("attribute {aname} on <{name}> is not closed"));
                assert_valid_xml_text(&after[..close]);
                attrs = after[close + 1..].trim();
            }
            if !self_closing {
                stack.push(name.to_string());
            }
            continue;
        }
        // Character data up to the next markup token.
        let end = s.find('<').unwrap_or(s.len());
        assert_valid_xml_text(&s[..end]);
        s = &s[end..];
    }
    assert!(stack.is_empty(), "unclosed elements: {stack:?}");
    assert_eq!(roots, 1, "an SVG document must have exactly one root element");
}

// ---------------------------------------------------------------------------
// Pure rendering: colour mapping, determinism, escaping
// ---------------------------------------------------------------------------

#[test]
fn verdict_colour_mapping_is_total_distinct_and_matches_the_documented_palette() {
    // PASS green / PASS_WITH_ADVISORY amber (dark ink) / BLOCKED red / UNKNOWN grey.
    assert_eq!(verdict_colors("PASS"), (COLOR_PASS, "#ffffff"));
    assert_eq!(verdict_colors("PASS_WITH_ADVISORY"), (COLOR_ADVISORY, "#1f2328"));
    assert_eq!(verdict_colors("BLOCKED"), (COLOR_BLOCKED, "#ffffff"));
    assert_eq!(verdict_colors("UNKNOWN"), (COLOR_UNKNOWN, "#ffffff"));
    assert_eq!((COLOR_PASS, COLOR_ADVISORY, COLOR_BLOCKED, COLOR_UNKNOWN), ("#1a7f37", "#d29922", "#cf222e", "#57606a"));

    // Case / whitespace insensitive for the four real verdicts.
    assert_eq!(verdict_colors(" blocked "), verdict_colors("BLOCKED"));
    assert_eq!(verdict_colors("pass"), verdict_colors("PASS"));
    // Anything unrecognised is neutral grey (never accidentally green/red).
    for odd in ["", "FOO", "PASSED", "BLOCK", "BLOCKED!" ] {
        assert_eq!(verdict_colors(odd), (COLOR_UNKNOWN, "#ffffff"), "unexpected colours for {odd:?}");
    }
    // The four semantic verdicts have four distinct backgrounds.
    let fills = [COLOR_PASS, COLOR_ADVISORY, COLOR_BLOCKED, COLOR_UNKNOWN];
    for i in 0..fills.len() {
        for j in (i + 1)..fills.len() {
            assert_ne!(fills[i], fills[j], "verdict colours must be distinguishable");
        }
    }
}

#[test]
fn badge_is_deterministic_and_well_formed_for_every_verdict() {
    for (verdict, fill, blockings) in [
        ("PASS", COLOR_PASS, 0usize),
        ("PASS_WITH_ADVISORY", COLOR_ADVISORY, 0),
        ("BLOCKED", COLOR_BLOCKED, 8),
        ("UNKNOWN", COLOR_UNKNOWN, 0),
        ("BLOCKED", COLOR_BLOCKED, 123),
    ] {
        let svg = render_badge(verdict, blockings);
        assert_eq!(svg, render_badge(verdict, blockings), "same input must give byte-identical SVG");
        assert_well_formed(&svg);
        assert!(svg.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg "), "SVG prolog/root");
        assert!(svg.ends_with("</svg>\n"), "exactly one trailing newline");
        assert!(svg.contains(&format!("fill=\"{fill}\"")), "{verdict}: right segment should use {fill}");
        let message = format!("{verdict} \u{00b7} {blockings} blocking");
        assert!(svg.contains(&format!(">{message}</text>")), "visible message missing: {message}");
        assert!(svg.contains(&format!("<title>AutoAtlas: {verdict}, {blockings} blocking</title>")), "accessible title missing");
        assert!(svg.contains(&format!("aria-label=\"AutoAtlas: {verdict}, {blockings} blocking\"")), "aria-label missing");
        assert!(svg.contains("height=\"20\""), "shields-style 20px height");
        assert!(svg.contains("rx=\"3\""), "shields-style 3px radius");
        assert!(svg.contains(">AutoAtlas</text>"), "left label missing");
    }

    // Different facts never collapse to the same bytes.
    assert_ne!(render_badge("BLOCKED", 8), render_badge("BLOCKED", 9));
    assert_ne!(render_badge("BLOCKED", 8), render_badge("PASS", 8));
    assert_ne!(render_badge("PASS", 0), render_badge("PASS_WITH_ADVISORY", 0));
    assert_ne!(render_badge("PASS", 0), render_badge("UNKNOWN", 0));
}

#[test]
fn badge_contains_no_clock_path_random_id_or_network_reference() {
    let svg = render_badge("BLOCKED", 8);
    for forbidden in [
        "generatedAt", "generated_at", "20:20", "http://", "https://", "xlink:href", "<image", "<script", "<foreignObject",
    ] {
        // `xmlns="http://www.w3.org/2000/svg"` is the only URL the SVG needs.
        if forbidden == "http://" {
            assert_eq!(svg.matches("http://").count(), 1, "only the SVG namespace may appear as a URL");
            assert!(svg.contains("xmlns=\"http://www.w3.org/2000/svg\""));
            continue;
        }
        assert!(!svg.contains(forbidden), "badge must not contain {forbidden:?}");
    }
    // Fixed ids only (a gradient + a clip path); no counters/random suffixes.
    assert_eq!(svg.matches("id=\"autoatlas-badge-sheen\"").count(), 1);
    assert_eq!(svg.matches("id=\"autoatlas-badge-clip\"").count(), 1);
    assert_eq!(svg, render_badge("BLOCKED", 8));
}

#[test]
fn hostile_verdict_is_xml_escaped_kept_well_formed_and_coloured_neutral() {
    let hostile = "PASS & <tag attr=\"x\"> 'q'";
    let svg = render_badge(hostile, 3);
    assert_well_formed(&svg);
    assert!(!svg.contains("<tag"), "raw markup from the verdict leaked into the SVG");
    let escaped = "PASS &amp; &lt;tag attr=&quot;x&quot;&gt; &apos;q&apos;";
    assert!(svg.contains(&format!(">{escaped} \u{00b7} 3 blocking</text>")), "text node must be escaped:\n{svg}");
    assert!(svg.contains(&format!("<title>AutoAtlas: {escaped}, 3 blocking</title>")), "title must be escaped:\n{svg}");
    assert!(svg.contains(&format!("aria-label=\"AutoAtlas: {escaped}, 3 blocking\"")), "attribute must be escaped:\n{svg}");
    // An unrecognised verdict is never painted as PASS/BLOCKED, even if it starts with PASS.
    assert!(svg.contains(&format!("fill=\"{COLOR_UNKNOWN}\"")), "unknown verdict must be grey:\n{svg}");
    assert!(!svg.contains(COLOR_PASS) && !svg.contains(COLOR_BLOCKED) && !svg.contains(COLOR_ADVISORY));

    // escape_xml itself: the five predefined entities + illegal controls.
    assert_eq!(escape_xml("&<>\"'"), "&amp;&lt;&gt;&quot;&apos;");
    assert_eq!(escape_xml("ok\u{0001}"), "ok");
    assert_eq!(escape_xml("already &amp;"), "already &amp;amp;");
}

#[test]
fn overly_long_unknown_verdict_is_elided_and_still_well_formed() {
    let long = "X".repeat(500);
    let svg = render_badge(&long, 1);
    assert_well_formed(&svg);
    assert!(svg.contains("..."), "long verdict should be elided");
    assert!(!svg.contains(&long[..100]), "the full 500-char verdict must not be embedded");
    assert!(svg.contains(COLOR_UNKNOWN));
}

// ---------------------------------------------------------------------------
// CLI: stdout / --out / --from-json / exit codes
// ---------------------------------------------------------------------------

#[test]
fn badge_cli_stdout_is_byte_stable_and_exits_zero_even_when_the_repo_is_blocked() {
    let (tmp, root) = demo_copy();
    let root_s = root.to_str().unwrap();

    let first = atlas(tmp.path(), &["badge", root_s]);
    let second = atlas(tmp.path(), &["badge", root_s]);
    assert_eq!(first.status.code(), Some(0), "badge is a renderer: BLOCKED still exits 0; stderr={}", stderr(&first));
    assert_eq!(second.status.code(), Some(0));
    assert_eq!(first.stdout, second.stdout, "same input -> byte-identical stdout SVG");
    assert_eq!(stderr(&first), "", "successful badge must not write to stderr");

    let svg = String::from_utf8(first.stdout.clone()).expect("SVG bytes must be UTF-8");
    assert_well_formed(&svg);
    assert!(svg.contains(&format!("fill=\"{COLOR_BLOCKED}\"")), "BLOCKED demo must be red:\n{svg}");
    assert!(svg.contains(">BLOCKED \u{00b7} 8 blocking</text>"), "badge must show verdict + blocking count:\n{svg}");
    assert!(svg.contains("<title>AutoAtlas: BLOCKED, 8 blocking</title>"));
    assert!(svg.ends_with("</svg>\n"));
    assert!(root.join(".autoatlas").join("assessment.json").is_file(), "assessing the path writes the usual artifacts");
}

#[test]
fn badge_cli_on_a_clean_repo_is_green_pass_with_zero_blocking() {
    let tmp = clean_repo();
    let out = atlas(tmp.path(), &["badge"]); // default PATH = "."
    assert_eq!(out.status.code(), Some(0), "stderr={}", stderr(&out));
    let svg = stdout(&out);
    assert_well_formed(&svg);
    assert!(svg.contains(&format!("fill=\"{COLOR_PASS}\"")), "clean repo must be green:\n{svg}");
    assert!(svg.contains(">PASS \u{00b7} 0 blocking</text>"), "clean badge text:\n{svg}");
    assert!(!svg.contains(COLOR_BLOCKED) && !svg.contains(COLOR_ADVISORY) && !svg.contains(COLOR_UNKNOWN));
}

#[test]
fn from_json_accepts_audit_summary_full_assessment_and_a_minimal_object() {
    let (tmp, root) = demo_copy();
    let root_s = root.to_str().unwrap();
    let direct = atlas(tmp.path(), &["badge", root_s]);
    assert_eq!(direct.status.code(), Some(0));

    // 1) `atlas audit --json` output (exit code 1 for BLOCKED, JSON still on stdout).
    let audit = atlas(tmp.path(), &["audit", root_s, "--json"]);
    assert_eq!(audit.status.code(), Some(1), "audit keeps the gate exit code");
    let audit_file = tmp.path().join("audit.json");
    fs::write(&audit_file, &audit.stdout).unwrap();
    let from_audit = atlas(tmp.path(), &["badge", "--from-json", audit_file.to_str().unwrap()]);
    assert_eq!(from_audit.status.code(), Some(0), "stderr={}", stderr(&from_audit));
    assert_eq!(from_audit.stdout, direct.stdout, "audit --json -> badge must reproduce the path-rendered badge");

    // 2) full Assessment document (`.autoatlas/assessment.json`).
    let full = root.join(".autoatlas").join("assessment.json");
    let parsed: Value = serde_json::from_str(&fs::read_to_string(&full).unwrap()).unwrap();
    assert_eq!(parsed["verdict"], "BLOCKED");
    assert!(parsed.get("blockingCount").is_some());
    let from_full = atlas(tmp.path(), &["badge", "--from-json", full.to_str().unwrap()]);
    assert_eq!(from_full.status.code(), Some(0), "stderr={}", stderr(&from_full));
    assert_eq!(from_full.stdout, direct.stdout, "full assessment.json must render the same badge");

    // 3) minimal hand-written object with only the two facts the badge needs.
    let minimal = tmp.path().join("minimal.json");
    fs::write(&minimal, r#"{"verdict":"PASS_WITH_ADVISORY","blocking":3}"#).unwrap();
    let out = atlas(tmp.path(), &["badge", "--from-json", minimal.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(0), "stderr={}", stderr(&out));
    assert_eq!(out.stdout, render_badge("PASS_WITH_ADVISORY", 3).into_bytes());
}

#[test]
fn from_json_dash_reads_stdin_and_audit_json_can_be_piped_straight_into_badge() {
    let tmp = tempfile::tempdir().unwrap();

    // Minimal JSON on stdin.
    let out = run_with_stdin(
        tmp.path(),
        &["badge", "--from-json", "-"],
        br#"{"verdict":"BLOCKED","blocking":12}"#,
    );
    assert_eq!(out.status.code(), Some(0), "stderr={}", stderr(&out));
    assert_eq!(out.stdout, render_badge("BLOCKED", 12).into_bytes());
    assert_eq!(stderr(&out), "");

    // Unknown case is canonicalised (verdict text is upper-cased, colours keyed on it).
    let lower = run_with_stdin(
        tmp.path(),
        &["badge", "--from-json", "-"],
        br#"{"verdict":" pass_with_advisory ","blocking":1}"#,
    );
    assert_eq!(lower.status.code(), Some(0), "stderr={}", stderr(&lower));
    assert_eq!(lower.stdout, render_badge("PASS_WITH_ADVISORY", 1).into_bytes());

    // Real pipeline: `atlas audit --json | atlas badge --from-json -`.
    let (demo_tmp, root) = demo_copy();
    let root_s = root.to_str().unwrap();
    let audit = atlas(demo_tmp.path(), &["audit", root_s, "--json"]);
    assert_eq!(audit.status.code(), Some(1));
    let piped = run_with_stdin(demo_tmp.path(), &["badge", "--from-json", "-"], &audit.stdout);
    let direct = atlas(demo_tmp.path(), &["badge", root_s]);
    assert_eq!(piped.status.code(), Some(0), "badge must succeed on the piped audit JSON: {}", stderr(&piped));
    assert_eq!(stderr(&piped), "");
    assert_eq!(piped.stdout, direct.stdout, "piped audit JSON and direct audit must give identical SVG bytes");
}

#[test]
fn out_writes_exactly_the_stdout_bytes_creates_parent_dirs_and_keeps_stdout_empty() {
    let tmp = tempfile::tempdir().unwrap();
    let input = tmp.path().join("input.json");
    fs::write(&input, r#"{"verdict":"BLOCKED","blocking":12}"#).unwrap();

    let out_file = tmp.path().join("nested").join("deeper").join("badge.svg");
    assert!(out_file.parent().unwrap().join("deeper").exists() == false);
    let to_file = atlas(
        tmp.path(),
        &["badge", "--from-json", input.to_str().unwrap(), "--out", out_file.to_str().unwrap()],
    );
    assert_eq!(to_file.status.code(), Some(0), "stderr={}", stderr(&to_file));
    assert_eq!(stdout(&to_file), "", "with --out nothing may be written to stdout");
    assert_eq!(stderr(&to_file), "");
    let bytes = fs::read(&out_file).expect("--out must create parent directories and write the file");
    let expected = render_badge("BLOCKED", 12).into_bytes();
    assert_eq!(bytes, expected, "file bytes must be exactly what stdout would have been");
    assert_well_formed(std::str::from_utf8(&bytes).unwrap());

    // Rerunning to the same path is deterministic and overwrites with identical bytes.
    let again = atlas(
        tmp.path(),
        &["badge", "--from-json", input.to_str().unwrap(), "--out", out_file.to_str().unwrap()],
    );
    assert_eq!(again.status.code(), Some(0));
    assert_eq!(fs::read(&out_file).unwrap(), expected);
    // Same input without --out prints the very same bytes on stdout.
    let to_stdout = atlas(tmp.path(), &["badge", "--from-json", input.to_str().unwrap()]);
    assert_eq!(to_stdout.stdout, expected);
}

#[test]
fn bad_from_json_input_is_an_error_exit_two_without_svg_output() {
    let tmp = tempfile::tempdir().unwrap();
    let cases: [(&str, &str); 6] = [
        ("syntax.json", "{not json"),
        ("array.json", "[]"),
        ("no-blocking.json", r#"{"verdict":"PASS"}"#),
        ("wrong-type.json", r#"{"verdict":"PASS","blocking":"3"}"#),
        ("negative.json", r#"{"verdict":"PASS","blocking":-1}"#),
        ("empty-verdict.json", r#"{"verdict":"  ","blocking":0}"#),
    ];
    for (name, body) in cases {
        let f = tmp.path().join(name);
        fs::write(&f, body).unwrap();
        let out = atlas(tmp.path(), &["badge", "--from-json", f.to_str().unwrap()]);
        assert_eq!(out.status.code(), Some(2), "{name}: malformed input must exit 2");
        assert_eq!(stdout(&out), "", "{name}: no SVG may be printed for malformed input");
        assert!(stderr(&out).starts_with("error:"), "{name}: expected an `error:` line on stderr, got {:?}", stderr(&out));
    }

    // Missing input file -> exit 2, no output.
    let missing = tmp.path().join("does-not-exist.json");
    let out = atlas(tmp.path(), &["badge", "--from-json", missing.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(stdout(&out), "");
    assert!(stderr(&out).contains("does-not-exist.json"), "stderr should name the unreadable file: {}", stderr(&out));

    // PATH and --from-json are mutually exclusive (clap usage error -> exit 2).
    let good = tmp.path().join("good.json");
    fs::write(&good, r#"{"verdict":"PASS","blocking":0}"#).unwrap();
    let conflict = atlas(tmp.path(), &["badge", ".", "--from-json", good.to_str().unwrap()]);
    assert_eq!(conflict.status.code(), Some(2), "PATH + --from-json must be a usage error");
    assert_eq!(stdout(&conflict), "");
    assert!(!stderr(&conflict).is_empty());
}

#[test]
fn hostile_verdict_from_json_is_escaped_in_the_cli_output_too() {
    let tmp = tempfile::tempdir().unwrap();
    let f = tmp.path().join("hostile.json");
    fs::write(&f, r#"{"verdict":"PASS & <tag> \"q\" 'a'","blocking":3}"#).unwrap();
    let out = atlas(tmp.path(), &["badge", "--from-json", f.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(0), "unknown verdict text is still renderable; stderr={}", stderr(&out));
    let svg = stdout(&out);
    assert_well_formed(&svg);
    assert!(!svg.contains("<tag>"), "raw markup from JSON leaked into SVG:\n{svg}");
    assert!(svg.contains("PASS &amp; &lt;tag&gt; &quot;q&quot; &apos;a&apos; \u{00b7} 3 blocking"));
    assert!(svg.contains(&format!("fill=\"{COLOR_UNKNOWN}\"")), "hostile/unknown verdict must stay neutral grey");
    assert!(!svg.contains(COLOR_PASS));
}

#[test]
fn from_json_file_accepts_powershell_style_utf16_and_bom_marked_utf8_redirection_output() {
    let tmp = tempfile::tempdir().unwrap();
    let compact = r#"{"verdict":"BLOCKED","blocking":12}"#;
    let expected = render_badge("BLOCKED", 12).into_bytes();

    // `atlas audit --json > audit.json` in Windows PowerShell 5.1 writes UTF-16LE + BOM.
    let mut le = vec![0xFF, 0xFE];
    for u in compact.encode_utf16() {
        le.extend_from_slice(&u.to_le_bytes());
    }
    let le_file = tmp.path().join("redirection-utf16le.json");
    fs::write(&le_file, le).unwrap();
    let from_le = atlas(tmp.path(), &["badge", "--from-json", le_file.to_str().unwrap()]);
    assert_eq!(from_le.status.code(), Some(0), "UTF-16LE BOM input must be accepted: {}", stderr(&from_le));
    assert_eq!(from_le.stdout, expected);

    // `Out-File -Encoding UTF8` in Windows PowerShell 5.1 writes UTF-8 *with* BOM.
    let mut utf8_bom = vec![0xEF, 0xBB, 0xBF];
    utf8_bom.extend_from_slice(compact.as_bytes());
    let bom_file = tmp.path().join("utf8-bom.json");
    fs::write(&bom_file, utf8_bom).unwrap();
    let from_bom = atlas(tmp.path(), &["badge", "--from-json", bom_file.to_str().unwrap()]);
    assert_eq!(from_bom.status.code(), Some(0), "UTF-8 BOM input must be accepted: {}", stderr(&from_bom));
    assert_eq!(from_bom.stdout, expected);

    // The same UTF-16 bytes are accepted on stdin as well.
    let mut le_stdin = vec![0xFF, 0xFE];
    for u in compact.encode_utf16() {
        le_stdin.extend_from_slice(&u.to_le_bytes());
    }
    let piped = run_with_stdin(tmp.path(), &["badge", "--from-json", "-"], &le_stdin);
    assert_eq!(piped.status.code(), Some(0), "UTF-16LE BOM stdin must be accepted: {}", stderr(&piped));
    assert_eq!(piped.stdout, expected);

    // Undecodable bytes still fail loudly (exit 2) and print no SVG.
    let bad = tmp.path().join("bad-bytes.json");
    fs::write(&bad, [0xFF, 0xFE, 0x7B]).unwrap(); // UTF-16LE BOM + odd byte count
    let rejected = atlas(tmp.path(), &["badge", "--from-json", bad.to_str().unwrap()]);
    assert_eq!(rejected.status.code(), Some(2));
    assert_eq!(stdout(&rejected), "");
    assert!(stderr(&rejected).starts_with("error:"));
}

#[cfg(windows)]
#[test]
fn windows_xml_parser_accepts_the_generated_svg_and_hostile_verdict_markup() {
    let tmp = tempfile::tempdir().unwrap();
    let good = tmp.path().join("blocked.svg");
    let hostile = tmp.path().join("hostile.svg");
    fs::write(&good, render_badge("BLOCKED", 8)).unwrap();
    fs::write(&hostile, render_badge("PASS & <tag> \"q\" 'a' \u{4e2d}\u{6587}", 3)).unwrap();

    let script = "$ErrorActionPreference='Stop'; $x=[xml](Get-Content -Raw -Encoding UTF8 -LiteralPath $env:ATLAS_BADGE_XML); Write-Output $x.DocumentElement.Name; Write-Output $x.DocumentElement.title";
    for (path, name) in [(&good, "blocked.svg"), (&hostile, "hostile.svg")] {
        let out = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .env("ATLAS_BADGE_XML", path)
            .output()
            .expect("run powershell for independent XML validation");
        assert!(
            out.status.success(),
            "{name}: Windows XML parser rejected the badge:\nstdout={}\nstderr={}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let parsed = String::from_utf8_lossy(&out.stdout);
        assert!(parsed.to_lowercase().contains("svg"), "{name}: parsed root should be <svg>: {parsed}");
        assert!(parsed.contains("AutoAtlas:"), "{name}: parsed <title> should carry the accessible text: {parsed}");
    }
}
