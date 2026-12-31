//! Lightweight Rust module/import adapter.
//!
//! This is a small hand-written tokenizer plus a use-tree parser, not a Rust
//! parser or name resolver. It extracts every leaf path of `use` declarations
//! (including groups, globs and aliases), external `mod foo;` declarations and
//! maps them onto repository files using Cargo-style module file rules:
//! `src/foo.rs`, `src/foo/mod.rs`, `src/foo/bar.rs`, `src/foo/bar/mod.rs`, ...
//! Inline modules (`mod x { ... }`) are intentionally not imports.

use super::*;
use crate::model::{Capabilities, ImportConfidence, ImportKind};
use crate::util::dirname;

pub struct RustAdapter;

const EXTS: &[&str] = &["rs"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TokKind {
    Ident,
    Str,
    Punct,
}

#[derive(Clone, Debug)]
struct Tok {
    kind: TokKind,
    text: String,
    line: usize,
}

/// Detect the start of a raw string: `r"..."`, `r#"..."#`, `br#"..."#`, `cr"..."`.
/// Returns `(index of opening quote, number of hashes)`.
fn raw_string_start(b: &[u8], i: usize) -> Option<(usize, usize)> {
    let mut j = i;
    if j < b.len() && (b[j] == b'b' || b[j] == b'c') {
        j += 1;
    }
    if j >= b.len() || b[j] != b'r' {
        return None;
    }
    j += 1;
    let hash_start = j;
    while j < b.len() && b[j] == b'#' {
        j += 1;
    }
    if j < b.len() && b[j] == b'"' {
        Some((j, j - hash_start))
    } else {
        None
    }
}

/// Minimal Rust lexer: drops line/block (nested) comments, skips string, raw
/// string, byte string and char literals, and emits identifiers and punctuation
/// with line numbers. Keywords are kept as Ident tokens.
fn lex_rust(text: &str) -> Vec<Tok> {
    let b = text.as_bytes();
    let mut i = 0usize;
    let mut line = 1usize;
    let mut out = Vec::new();
    while i < b.len() {
        let c = b[i];
        if c == b'\n' {
            line += 1;
            i += 1;
            continue;
        }
        if c.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if c == b'/' && i + 1 < b.len() && b[i + 1] == b'/' {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if c == b'/' && i + 1 < b.len() && b[i + 1] == b'*' {
            let mut depth = 1usize;
            i += 2;
            while i < b.len() && depth > 0 {
                if b[i] == b'/' && i + 1 < b.len() && b[i + 1] == b'*' {
                    depth += 1;
                    i += 2;
                } else if b[i] == b'*' && i + 1 < b.len() && b[i + 1] == b'/' {
                    depth -= 1;
                    i += 2;
                } else {
                    if b[i] == b'\n' {
                        line += 1;
                    }
                    i += 1;
                }
            }
            continue;
        }
        if let Some((quote_idx, hashes)) = raw_string_start(b, i) {
            let start_line = line;
            i = quote_idx + 1;
            while i < b.len() {
                if b[i] == b'"' {
                    let mut close = true;
                    for k in 0..hashes {
                        if i + 1 + k >= b.len() || b[i + 1 + k] != b'#' {
                            close = false;
                            break;
                        }
                    }
                    if close {
                        i = i + 1 + hashes;
                        break;
                    }
                }
                if b[i] == b'\n' {
                    line += 1;
                }
                i += 1;
            }
            out.push(Tok {
                kind: TokKind::Str,
                text: String::new(),
                line: start_line,
            });
            continue;
        }
        // normal / byte / C string literal
        let string_start = if c == b'"' {
            Some(i)
        } else if (c == b'b' || c == b'c') && i + 1 < b.len() && b[i + 1] == b'"' {
            Some(i + 1)
        } else {
            None
        };
        if let Some(q) = string_start {
            let start_line = line;
            let mut j = q + 1;
            let mut val = String::new();
            while j < b.len() {
                let d = b[j];
                if d == b'\\' && j + 1 < b.len() {
                    let e = b[j + 1];
                    if e == b'\n' {
                        line += 1;
                    }
                    val.push(e as char);
                    j += 2;
                    continue;
                }
                if d == b'"' {
                    j += 1;
                    break;
                }
                if d == b'\n' {
                    line += 1;
                }
                val.push(d as char);
                j += 1;
            }
            out.push(Tok {
                kind: TokKind::Str,
                text: val,
                line: start_line,
            });
            i = j;
            continue;
        }
        if c == b'\'' {
            // char literal ('a', '\n', '\u{...}') vs lifetime ('a)
            let mut j = i + 1;
            let mut found = false;
            if j < b.len() && b[j] == b'\\' {
                j += 2;
                while j < b.len() && b[j] != b'\'' && b[j] != b'\n' {
                    j += 1;
                }
            } else if j < b.len() {
                let ch = text[j..].chars().next().unwrap();
                j += ch.len_utf8();
            }
            if j < b.len() && b[j] == b'\'' {
                i = j + 1;
                found = true;
            }
            if found {
                continue;
            }
            // lifetime: drop the apostrophe, let the following identifier lex normally
            i += 1;
            continue;
        }
        // raw identifier r#ident (kept with its prefix so it never equals a keyword)
        if c == b'r'
            && i + 2 < b.len()
            && b[i + 1] == b'#'
            && (b[i + 2].is_ascii_alphabetic() || b[i + 2] == b'_')
        {
            let start = i;
            i += 2;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            out.push(Tok {
                kind: TokKind::Ident,
                text: text[start..i].to_string(),
                line,
            });
            continue;
        }
        if c.is_ascii_alphabetic() || c == b'_' {
            let start = i;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            out.push(Tok {
                kind: TokKind::Ident,
                text: text[start..i].to_string(),
                line,
            });
            continue;
        }
        if c.is_ascii_digit() {
            i += 1;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            continue;
        }
        if c == b':' && i + 1 < b.len() && b[i + 1] == b':' {
            out.push(Tok {
                kind: TokKind::Punct,
                text: "::".to_string(),
                line,
            });
            i += 2;
            continue;
        }
        out.push(Tok {
            kind: TokKind::Punct,
            text: (c as char).to_string(),
            line,
        });
        i += 1;
    }
    out
}

/// Parse a Rust use tree starting at `*i`, appending flattened leaf paths to
/// `out`. `prefix` is the already-consumed path prefix (without trailing `::`).
fn parse_use_tree(
    toks: &[Tok],
    i: &mut usize,
    prefix: &str,
    out: &mut Vec<String>,
    depth: usize,
) {
    if depth > 32 || *i >= toks.len() {
        return;
    }
    if toks[*i].text == "::" {
        *i += 1; // leading `::` (extern prelude) or separator before a group
    }
    if *i >= toks.len() {
        return;
    }
    let t = &toks[*i];
    if t.text == "*" {
        out.push(if prefix.is_empty() {
            "*".to_string()
        } else {
            format!("{}::*", prefix)
        });
        *i += 1;
        return;
    }
    if t.text == "{" {
        *i += 1;
        loop {
            if *i >= toks.len() {
                break;
            }
            if toks[*i].text == "}" {
                *i += 1;
                break;
            }
            if toks[*i].text == "," {
                *i += 1;
                continue;
            }
            let before = *i;
            parse_use_tree(toks, i, prefix, out, depth + 1);
            if *i == before {
                *i += 1; // guarantee progress on unexpected tokens
            }
        }
        return;
    }
    if t.kind != TokKind::Ident {
        *i += 1;
        return;
    }
    let seg = t.text.clone();
    *i += 1;
    let new_prefix = if prefix.is_empty() {
        seg
    } else {
        format!("{}::{}", prefix, seg)
    };
    if *i < toks.len() && toks[*i].text == "::" {
        *i += 1;
        if *i < toks.len()
            && (toks[*i].text == "{" || toks[*i].text == "*" || toks[*i].kind == TokKind::Ident)
        {
            parse_use_tree(toks, i, &new_prefix, out, depth + 1);
        } else {
            out.push(new_prefix);
        }
    } else {
        if *i < toks.len() && toks[*i].kind == TokKind::Ident && toks[*i].text == "as" {
            *i += 1;
            if *i < toks.len() {
                *i += 1; // alias name or `_`
            }
        }
        out.push(new_prefix);
    }
}

fn parse_rust_imports(text: &str) -> Vec<RawImport> {
    let toks = lex_rust(text);
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < toks.len() {
        let t = &toks[i];
        if t.kind == TokKind::Ident && t.text == "use" {
            let line = t.line;
            let mut paths = Vec::new();
            let mut j = i + 1;
            parse_use_tree(&toks, &mut j, "", &mut paths, 0);
            for p in paths {
                if !p.is_empty() {
                    out.push(RawImport {
                        specifier: p,
                        line,
                        class: ImportClass::Module,
                        // Lexer-derived only: comments/literals never reach the use parser.
                        confidence: ImportConfidence::High,
                    });
                }
            }
            i = j.max(i + 1);
            continue;
        }
        // `mod foo;` is an external module file; `mod foo { ... }` is inline and
        // is deliberately not reported as an import.
        if t.kind == TokKind::Ident
            && t.text == "mod"
            && i + 2 < toks.len()
            && toks[i + 1].kind == TokKind::Ident
            && toks[i + 2].text == ";"
        {
            out.push(RawImport {
                specifier: format!("mod {}", toks[i + 1].text),
                line: t.line,
                class: ImportClass::Module,
                confidence: ImportConfidence::High,
            });
            i += 3;
            continue;
        }
        i += 1;
    }
    out
}

fn rel_join(base: &str, extra: &str) -> String {
    if base == "." || base.is_empty() {
        extra.to_string()
    } else {
        format!("{}/{}", base, extra)
    }
}

/// Convert a `.rs` path relative to a source root into module path segments.
/// `foo.rs` -> `["foo"]`, `foo/mod.rs` -> `["foo"]`, `foo/bar.rs` -> `["foo","bar"]`.
fn rel_to_segs(rel: &str) -> Vec<String> {
    let p = rel.strip_suffix(".rs").unwrap_or(rel);
    let comps: Vec<&str> = p.split('/').filter(|s| !s.is_empty()).collect();
    if comps.is_empty() {
        return vec![];
    }
    if *comps.last().unwrap() == "mod" {
        comps[..comps.len() - 1].iter().map(|s| s.to_string()).collect()
    } else {
        comps.iter().map(|s| s.to_string()).collect()
    }
}

fn split_top_dir(rel: &str) -> Option<(&'static str, &str)> {
    for top in ["tests", "examples", "benches"] {
        if let Some(rest) = rel.strip_prefix(&format!("{}/", top)) {
            return Some((top, rest));
        }
    }
    None
}

/// Where the importing file sits in its crate: the source root (normally
/// `<crate>/src`, or a bin/integration-test root) and its module path segments.
struct CrateCtx {
    src_root: String,
    segs: Vec<String>,
    root_file: Option<String>,
}

fn crate_ctx(from: &str, view: &ProjectView) -> CrateCtx {
    // 1. Nearest ancestor directory holding Cargo.toml.
    let mut crate_dir = dirname(from);
    let mut found = false;
    loop {
        if view.all_files.contains(&rel_join(&crate_dir, "Cargo.toml")) {
            found = true;
            break;
        }
        if crate_dir == "." || crate_dir.is_empty() {
            break;
        }
        let up = dirname(&crate_dir);
        if up == crate_dir {
            break;
        }
        crate_dir = up;
    }
    if !found {
        crate_dir = if let Some(pos) = from.find("/src/") {
            from[..pos].to_string()
        } else {
            ".".to_string()
        };
    }
    if crate_dir.is_empty() {
        crate_dir = ".".to_string();
    }
    let crate_rel = if crate_dir == "." {
        from.to_string()
    } else {
        from.strip_prefix(&format!("{}/", crate_dir))
            .unwrap_or(from)
            .to_string()
    };

    // 2. `<crate>/src` when it has any files, otherwise the crate dir itself.
    let src_candidate = rel_join(&crate_dir, "src");
    let src_prefix = format!("{}/", src_candidate);
    let src_exists = view.all_files.iter().any(|f| f.starts_with(&src_prefix));
    let mut src_root = if src_exists {
        src_candidate
    } else {
        crate_dir.clone()
    };
    let rel = if src_root == "." {
        from.to_string()
    } else {
        from.strip_prefix(&format!("{}/", src_root))
            .unwrap_or(from)
            .to_string()
    };

    let mut segs: Vec<String> = Vec::new();
    let mut root_file: Option<String> = None;

    if rel == "lib.rs" || rel == "main.rs" || rel == "mod.rs" || rel == "build.rs" {
        root_file = Some(from.to_string());
    } else if let Some(rest) = rel.strip_prefix("bin/") {
        let comps: Vec<&str> = rest.split('/').collect();
        if comps.len() == 1 && comps[0].ends_with(".rs") {
            // src/bin/tool.rs is a binary crate root
            src_root = rel_join(&src_root, "bin");
            root_file = Some(from.to_string());
        } else if comps.len() >= 2 && comps[comps.len() - 1] == "main.rs" {
            // src/bin/tool/main.rs is a binary crate root
            src_root = rel_join(
                &src_root,
                &format!("bin/{}", comps[..comps.len() - 1].join("/")),
            );
            root_file = Some(from.to_string());
        } else if comps.len() >= 2 {
            // module inside a multi-file bin target: src/bin/tool/helper.rs
            let target_dir = rel_join(&src_root, &format!("bin/{}", comps[0]));
            let rootcand = rel_join(&target_dir, "main.rs");
            root_file = if view.all_files.contains(&rootcand) {
                Some(rootcand)
            } else {
                None
            };
            src_root = target_dir;
            segs = rel_to_segs(&comps[1..].join("/"));
        } else {
            segs = rel_to_segs(&rel);
        }
    } else if let Some((top, rest)) = split_top_dir(&crate_rel) {
        // tests/, examples/, benches/ targets are separate crates rooted beside src/
        src_root = rel_join(&crate_dir, top);
        if !rest.contains('/') {
            root_file = Some(from.to_string());
            segs = Vec::new();
        } else {
            segs = rel_to_segs(rest);
        }
    } else {
        segs = rel_to_segs(&rel);
    }

    // Default crate-root file for regular module files: lib.rs, else main.rs.
    if root_file.is_none() {
        let lib = rel_join(&src_root, "lib.rs");
        let mainf = rel_join(&src_root, "main.rs");
        if view.all_files.contains(&lib) {
            root_file = Some(lib);
        } else if view.all_files.contains(&mainf) {
            root_file = Some(mainf);
        }
    }

    CrateCtx {
        src_root,
        segs,
        root_file,
    }
}

/// Resolve a module path (relative to `src_root`) to a file. Trailing path
/// segments that name items (types, functions) rather than modules are dropped
/// until an existing `x.rs` / `x/mod.rs` is found, so `crate::foo::bar::Thing`
/// falls back to `src/foo/bar.rs` (or, failing that, `src/foo.rs`).
fn module_file_for_segs(
    src_root: &str,
    segs: &[String],
    view: &ProjectView,
    root_file: Option<&str>,
) -> Option<String> {
    let mut m = segs.len();
    loop {
        if m == 0 {
            if let Some(rf) = root_file {
                if view.all_files.contains(rf) {
                    return Some(rf.to_string());
                }
            }
            let lib = rel_join(src_root, "lib.rs");
            if view.all_files.contains(&lib) {
                return Some(lib);
            }
            let mainf = rel_join(src_root, "main.rs");
            if view.all_files.contains(&mainf) {
                return Some(mainf);
            }
            return None;
        }
        let prefix = segs[..m].join("/");
        let file = rel_join(src_root, &format!("{}.rs", prefix));
        if view.all_files.contains(&file) {
            return Some(file);
        }
        let dir = rel_join(src_root, &format!("{}/mod.rs", prefix));
        if view.all_files.contains(&dir) {
            return Some(dir);
        }
        m -= 1;
    }
}

impl LanguageAdapter for RustAdapter {
    fn id(&self) -> &'static str {
        "rust"
    }
    fn display_name(&self) -> &'static str {
        "Rust"
    }
    fn extensions(&self) -> &'static [&'static str] {
        EXTS
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            imports: true,
            exports: false,
            complexity: false,
            package_graph: false,
        }
    }

    fn analyze(&self, _path: &str, text: &str) -> ParsedFile {
        ParsedFile {
            imports: parse_rust_imports(text),
            exports: vec![],
            package_decl: None,
        }
    }

    fn resolve(&self, from: &str, raw: &RawImport, view: &ProjectView) -> ResolvedSpec {
        let unresolved = || ResolvedSpec {
            kind: ImportKind::Unresolved,
            resolved: None,
            package: None,
        };
        let internal = |file: String| ResolvedSpec {
            kind: ImportKind::Internal,
            resolved: Some(file),
            package: None,
        };
        let spec = raw.specifier.trim();

        // External module declaration `mod foo;` -> child module of this file.
        if let Some(name) = spec.strip_prefix("mod ") {
            let name = name.trim();
            if name.is_empty() || name.contains('/') {
                return unresolved();
            }
            let ctx = crate_ctx(from, view);
            let mut segs = ctx.segs.clone();
            segs.push(name.to_string());
            return match module_file_for_segs(&ctx.src_root, &segs, view, ctx.root_file.as_deref())
            {
                Some(f) => internal(f),
                None => unresolved(),
            };
        }

        // Normalise: drop a leading `::`, trailing `::self` (from `use a::{self}`).
        let mut spec = spec.trim_start_matches("::").to_string();
        while spec.ends_with("::self") {
            let cut = spec.len() - "::self".len();
            spec.truncate(cut);
        }
        let parts: Vec<&str> = spec.split("::").filter(|s| !s.is_empty()).collect();
        if parts.is_empty() {
            return unresolved();
        }
        let first = parts[0];

        if first == "crate" {
            let ctx = crate_ctx(from, view);
            let segs: Vec<String> = parts[1..]
                .iter()
                .filter(|s| **s != "*" && **s != "self")
                .map(|s| s.to_string())
                .collect();
            return match module_file_for_segs(&ctx.src_root, &segs, view, ctx.root_file.as_deref())
            {
                Some(f) => internal(f),
                None => unresolved(),
            };
        }

        if first == "self" {
            let rest = &parts[1..];
            if rest.iter().all(|s| *s == "*" || *s == "self") {
                return internal(from.to_string());
            }
            let ctx = crate_ctx(from, view);
            let mut segs = ctx.segs.clone();
            for s in rest {
                if *s != "*" && *s != "self" {
                    segs.push((*s).to_string());
                }
            }
            return match module_file_for_segs(&ctx.src_root, &segs, view, ctx.root_file.as_deref())
            {
                Some(f) => internal(f),
                None => unresolved(),
            };
        }

        if first == "super" {
            let ctx = crate_ctx(from, view);
            let mut k = 0usize;
            while k < parts.len() && parts[k] == "super" {
                k += 1;
            }
            if k > ctx.segs.len() {
                return unresolved();
            }
            let mut segs: Vec<String> = ctx.segs[..ctx.segs.len() - k].to_vec();
            for s in &parts[k..] {
                if *s != "*" && *s != "self" {
                    segs.push((*s).to_string());
                }
            }
            return match module_file_for_segs(&ctx.src_root, &segs, view, ctx.root_file.as_deref())
            {
                Some(f) => internal(f),
                None => unresolved(),
            };
        }

        // Builtin sysroot crates.
        if matches!(first, "std" | "core" | "alloc" | "proc_macro") {
            return ResolvedSpec {
                kind: ImportKind::Builtin,
                resolved: None,
                package: None,
            };
        }

        // Any other root is treated as an external crate; the package is its
        // first path segment (`serde::Serialize` -> package "serde").
        ResolvedSpec {
            kind: ImportKind::Package,
            resolved: None,
            package: Some(first.to_string()),
        }
    }
}
