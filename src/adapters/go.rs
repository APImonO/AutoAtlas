//! Lightweight Go import adapter.
//!
//! This is a regex/lexer-level static extractor, not a Go parser. It tokenizes
//! the source just enough to skip comments, string/rune literals and to read
//! import declarations, then maps module-prefixed paths to repository files
//! using the `module` line of `go.mod`.

use super::*;
use crate::model::{Capabilities, ImportConfidence, ImportKind};
use crate::util::{dirname, normalize_path};
use std::fs;

pub struct GoAdapter;

const EXTS: &[&str] = &["go"];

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

/// Minimal Go lexer: identifiers, interpreted strings, raw strings, runes and
/// punctuation. Comments are dropped. Anything inside comments or literals can
/// therefore never be mistaken for an `import` declaration.
fn lex_go(text: &str) -> Vec<Tok> {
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
            i += 2;
            while i + 1 < b.len() && !(b[i] == b'*' && b[i + 1] == b'/') {
                if b[i] == b'\n' {
                    line += 1;
                }
                i += 1;
            }
            i = (i + 2).min(b.len());
            continue;
        }
        if c == b'"' || c == b'`' {
            let quote = c;
            let start_line = line;
            i += 1;
            let mut val = String::new();
            while i < b.len() {
                let d = b[i];
                if d == quote {
                    i += 1;
                    break;
                }
                if quote == b'"' && d == b'\\' && i + 1 < b.len() {
                    let e = b[i + 1];
                    let simple = match e {
                        b'n' => Some('\n'),
                        b't' => Some('\t'),
                        b'r' => Some('\r'),
                        b'\\' => Some('\\'),
                        b'"' => Some('"'),
                        b'\'' => Some('\''),
                        _ => None,
                    };
                    if let Some(ch) = simple {
                        val.push(ch);
                        i += 2;
                        continue;
                    }
                    if e == b'x' && i + 3 < b.len() {
                        val.push('?');
                        i += 4;
                        continue;
                    }
                    if e == b'u' && i + 5 < b.len() {
                        val.push('?');
                        i += 6;
                        continue;
                    }
                    if e == b'U' && i + 9 < b.len() {
                        val.push('?');
                        i += 10;
                        continue;
                    }
                    val.push('\\');
                    i += 1;
                    continue;
                }
                let ch = text[i..].chars().next().unwrap();
                if ch == '\n' {
                    line += 1;
                }
                val.push(ch);
                i += ch.len_utf8();
            }
            out.push(Tok {
                kind: TokKind::Str,
                text: val,
                line: start_line,
            });
            continue;
        }
        if c == b'\'' {
            // rune literal; skip it entirely
            i += 1;
            while i < b.len() {
                if b[i] == b'\\' {
                    i += 2;
                    continue;
                }
                if b[i] == b'\'' {
                    i += 1;
                    break;
                }
                if b[i] == b'\n' {
                    line += 1;
                }
                i += 1;
            }
            continue;
        }
        if c.is_ascii_alphabetic() || c == b'_' || c >= 0x80 {
            let start = i;
            while i < b.len() {
                if b[i].is_ascii_alphanumeric() || b[i] == b'_' {
                    i += 1;
                } else if b[i] >= 0x80 {
                    let ch = text[i..].chars().next().unwrap();
                    if ch.is_alphanumeric() {
                        i += ch.len_utf8();
                    } else {
                        break;
                    }
                } else {
                    break;
                }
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
            while i < b.len()
                && (b[i].is_ascii_alphanumeric() || b[i] == b'_' || b[i] == b'.')
            {
                i += 1;
            }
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

/// Parse import declarations from a Go token stream:
/// `import "x"`, `import alias "x"`, `import . "x"`, `import _ "x"` and the
/// grouped `import ( ... )` form (aliases / dot / blank included).
fn parse_go_imports(text: &str) -> Vec<RawImport> {
    let toks = lex_go(text);
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < toks.len() {
        if toks[i].kind != TokKind::Ident || toks[i].text != "import" {
            i += 1;
            continue;
        }
        i += 1;
        if i >= toks.len() {
            break;
        }
        if toks[i].text == "(" {
            i += 1;
            while i < toks.len() && toks[i].text != ")" {
                // semicolons / commas are optional separators in the token stream
                if toks[i].text == ";" || toks[i].text == "," {
                    i += 1;
                    continue;
                }
                // optional alias: identifier, `.` or `_` followed by a string literal
                if (toks[i].kind == TokKind::Ident || toks[i].text == "." || toks[i].text == "_")
                    && i + 1 < toks.len()
                    && toks[i + 1].kind == TokKind::Str
                {
                    i += 1;
                }
                if i < toks.len() && toks[i].kind == TokKind::Str {
                    out.push(RawImport {
                        specifier: toks[i].text.clone(),
                        line: toks[i].line,
                        class: ImportClass::Module,
                        // Go imports only come from the token stream: comments and
                        // string literals were already skipped by `lex_go`.
                        confidence: ImportConfidence::High,
                    });
                }
                i += 1;
            }
            if i < toks.len() {
                i += 1; // closing ')'
            }
        } else {
            // single import: optional alias followed by the path literal
            if (toks[i].kind == TokKind::Ident || toks[i].text == "." || toks[i].text == "_")
                && i + 1 < toks.len()
                && toks[i + 1].kind == TokKind::Str
            {
                i += 1;
            }
            if i < toks.len() && toks[i].kind == TokKind::Str {
                out.push(RawImport {
                    specifier: toks[i].text.clone(),
                    line: toks[i].line,
                    class: ImportClass::Module,
                    confidence: ImportConfidence::High,
                });
                i += 1;
            }
        }
    }
    out
}

/// Read the `module` path from go.mod content. Handles quoted and plain paths
/// plus a trailing `//` comment.
fn parse_go_mod(text: &str) -> Option<String> {
    for raw in text.lines() {
        let line = raw.split("//").next().unwrap_or("").trim();
        let rest = match line.strip_prefix("module") {
            Some(r) => r,
            None => continue,
        };
        if !(rest.starts_with(char::is_whitespace)
            || rest.starts_with('"')
            || rest.starts_with('`'))
        {
            continue;
        }
        let mut s = rest.trim();
        if ((s.starts_with('"') && s.ends_with('"'))
            || (s.starts_with('`') && s.ends_with('`')))
            && s.len() >= 2
        {
            s = &s[1..s.len() - 1];
        }
        let s = s.split_whitespace().next().unwrap_or("").trim();
        if !s.is_empty() {
            return Some(s.to_string());
        }
    }
    None
}

/// All Go module roots in the repo, as `(module path, repo-relative dir)`.
/// Root `go.mod` is the common case; nested modules (e.g. `services/api/go.mod`)
/// are picked up as well so that multi-module repositories resolve.
fn go_modules(view: &ProjectView) -> Vec<(String, String)> {
    let mut mods: Vec<(String, String)> = Vec::new();
    for path in view.all_files.iter() {
        if path != "go.mod" && !path.ends_with("/go.mod") {
            continue;
        }
        let dir = path
            .strip_suffix("go.mod")
            .unwrap_or("")
            .trim_end_matches('/')
            .to_string();
        let text = match fs::read_to_string(view.root.join(path)) {
            Ok(t) => t,
            Err(_) => continue,
        };
        if let Some(module) = parse_go_mod(&text) {
            mods.push((module.trim_end_matches('/').to_string(), dir));
        }
    }
    mods.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then(a.0.cmp(&b.0)).then(a.1.cmp(&b.1)));
    mods
}

/// Pick a deterministic, importable `.go` file from a package directory.
/// `_test.go` files are not part of the package and are skipped.
fn package_file(dir: &str, view: &ProjectView) -> Option<String> {
    let dir = normalize_path(dir);
    let prefix = if dir == "." || dir.is_empty() {
        String::new()
    } else {
        format!("{}/", dir)
    };
    for f in view.all_files.iter() {
        if !f.ends_with(".go") || f.ends_with("_test.go") {
            continue;
        }
        let rest = match f.strip_prefix(&prefix) {
            Some(r) => r,
            None => continue,
        };
        if !rest.contains('/') && !rest.is_empty() {
            return Some(f.clone()); // BTreeSet iteration is sorted = deterministic
        }
    }
    None
}

impl LanguageAdapter for GoAdapter {
    fn id(&self) -> &'static str {
        "go"
    }
    fn display_name(&self) -> &'static str {
        "Go"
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
            imports: parse_go_imports(text),
            exports: vec![],
            package_decl: None,
        }
    }

    fn resolve(&self, from: &str, raw: &RawImport, view: &ProjectView) -> ResolvedSpec {
        let spec = raw.specifier.trim();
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

        // Legacy relative imports: resolve against the importing file's directory.
        if spec.starts_with("./") || spec.starts_with("../") {
            let dir = normalize_path(&format!("{}/{}", dirname(from), spec));
            return match package_file(&dir, view) {
                Some(f) => internal(f),
                None => unresolved(),
            };
        }

        // Imports under a module path declared in go.mod map to package directories.
        for (module, dir) in go_modules(view) {
            let rest = if spec == module {
                ""
            } else if let Some(r) = spec.strip_prefix(&format!("{}/", module)) {
                r
            } else {
                continue;
            };
            let target_dir = if dir.is_empty() {
                if rest.is_empty() {
                    ".".to_string()
                } else {
                    rest.to_string()
                }
            } else if rest.is_empty() {
                dir.clone()
            } else {
                format!("{}/{}", dir, rest)
            };
            return match package_file(&target_dir, view) {
                Some(f) => internal(f),
                None => unresolved(),
            };
        }

        // Standard library: import paths whose first segment carries no dot
        // (fmt, net/http, encoding/json, ...). cgo's pseudo-package "C" lands here too.
        let first = spec.split('/').next().unwrap_or(spec);
        if !first.contains('.') {
            return ResolvedSpec {
                kind: ImportKind::Builtin,
                resolved: None,
                package: None,
            };
        }

        ResolvedSpec {
            kind: ImportKind::Package,
            resolved: None,
            package: Some(spec.to_string()),
        }
    }
}
