//! Lightweight C# `using` / `namespace` adapter.
//!
//! A small tokenizer skips comments, string/char literals (including verbatim
//! and raw strings) and reads using directives:
//!   using System.Collections.Generic;
//!   using static System.Math;
//!   global using System.Linq;
//!   using Alias = Acme.Orders.Order;
//! plus `namespace X.Y { ... }`, nested namespaces and file-scoped
//! `namespace X.Y;` declarations. Each `namespace` declared in a file is stored
//! newline-separated in `ParsedFile.package_decl`; a single namespace is stored
//! verbatim. Resolution maps a using target to the first file declaring the
//! longest matching namespace (preferring an exact file-name match), treats
//! System.* / core Microsoft namespaces as Builtin and everything else as
//! Package.

use super::*;
use crate::model::{Capabilities, ImportConfidence, ImportKind};
use std::collections::BTreeMap;

pub struct CsharpAdapter;

const EXTS: &[&str] = &["cs"];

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

/// Minimal C# lexer. Comments and all string/char literal forms are consumed so
/// that text such as `"using Acme.Fake;"` or `// using X;` never becomes an
/// import. `@ident` verbatim identifiers keep their `@` and never match
/// keywords.
fn lex_cs(text: &str) -> Vec<Tok> {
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

        // C# 11 raw string literal: optional `$` prefixes + at least three quotes.
        {
            let mut j = i;
            while j < b.len() && b[j] == b'$' {
                j += 1;
            }
            let mut k = j;
            while k < b.len() && b[k] == b'"' {
                k += 1;
            }
            let quotes = k - j;
            if quotes >= 3 {
                let start_line = line;
                i = k;
                while i < b.len() {
                    if b[i] == b'\n' {
                        line += 1;
                        i += 1;
                        continue;
                    }
                    if b[i] == b'"' {
                        let mut r = i;
                        while r < b.len() && b[r] == b'"' {
                            r += 1;
                        }
                        if r - i >= quotes {
                            i = r;
                            break;
                        }
                        i = r;
                        continue;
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
        }

        // Verbatim / interpolated / ordinary string literals.
        let mut verbatim = false;
        let mut qpos: Option<usize> = None;
        if c == b'@' && i + 1 < b.len() && b[i + 1] == b'"' {
            verbatim = true;
            qpos = Some(i + 1);
        } else if c == b'$' && i + 1 < b.len() && b[i + 1] == b'"' {
            qpos = Some(i + 1);
        } else if c == b'$' && i + 2 < b.len() && b[i + 1] == b'@' && b[i + 2] == b'"' {
            verbatim = true;
            qpos = Some(i + 2);
        } else if c == b'@' && i + 2 < b.len() && b[i + 1] == b'$' && b[i + 2] == b'"' {
            verbatim = true;
            qpos = Some(i + 2);
        } else if c == b'"' {
            qpos = Some(i);
        }
        if let Some(q) = qpos {
            let start_line = line;
            let mut j = q + 1;
            if verbatim {
                while j < b.len() {
                    if b[j] == b'"' {
                        if j + 1 < b.len() && b[j + 1] == b'"' {
                            j += 2;
                            continue;
                        }
                        j += 1;
                        break;
                    }
                    if b[j] == b'\n' {
                        line += 1;
                    }
                    j += 1;
                }
            } else {
                while j < b.len() {
                    if b[j] == b'\\' && j + 1 < b.len() {
                        if b[j + 1] == b'\n' {
                            line += 1;
                        }
                        j += 2;
                        continue;
                    }
                    if b[j] == b'"' {
                        j += 1;
                        break;
                    }
                    if b[j] == b'\n' {
                        line += 1;
                    }
                    j += 1;
                }
            }
            out.push(Tok {
                kind: TokKind::Str,
                text: String::new(),
                line: start_line,
            });
            i = j;
            continue;
        }

        if c == b'\'' {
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

        let at_ident = c == b'@'
            && i + 1 < b.len()
            && (b[i + 1].is_ascii_alphabetic() || b[i + 1] == b'_' || b[i + 1] >= 0x80);
        if c.is_ascii_alphabetic() || c == b'_' || at_ident || c >= 0x80 {
            let start = i;
            if at_ident {
                i += 1;
            }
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
            if i > start {
                out.push(Tok {
                    kind: TokKind::Ident,
                    text: text[start..i].to_string(),
                    line,
                });
                continue;
            }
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

/// Parse a dotted (or `global::`-rooted) qualified name.
/// Returns the normalised name and the index of the first token after it.
fn parse_qname(toks: &[Tok], mut j: usize, allow_global: bool) -> Option<(String, usize)> {
    if j >= toks.len() {
        return None;
    }
    if allow_global
        && toks[j].kind == TokKind::Ident
        && toks[j].text == "global"
        && j + 1 < toks.len()
        && toks[j + 1].text == "::"
    {
        j += 2;
    }
    if j >= toks.len() || toks[j].kind != TokKind::Ident {
        return None;
    }
    let mut parts = vec![toks[j].text.clone()];
    j += 1;
    loop {
        if j + 1 < toks.len()
            && (toks[j].text == "." || toks[j].text == "::")
            && toks[j + 1].kind == TokKind::Ident
        {
            parts.push(toks[j + 1].text.clone());
            j += 2;
        } else {
            break;
        }
    }
    Some((parts.join("."), j))
}

/// Parse a using directive starting at the `using` token index. Returns
/// `(import target, next index)` or None for using statements / declarations
/// (`using (...)`, `using var x = ...`, `using Type x = ...`).
fn parse_using_directive(toks: &[Tok], i: usize) -> Option<(String, usize)> {
    let mut j = i + 1;
    if j >= toks.len() {
        return None;
    }
    if toks[j].text == "(" {
        return None;
    }
    let mut is_static = false;
    if toks[j].kind == TokKind::Ident && toks[j].text == "static" {
        is_static = true;
        j += 1;
    }
    let (name, k) = parse_qname(toks, j, true)?;
    j = k;
    if !is_static && j < toks.len() && toks[j].text == "=" {
        // alias form: `using Alias = Some.Namespace.Type;`
        let (target, k2) = parse_qname(toks, j + 1, true)?;
        return Some((target, k2));
    }
    // A real directive must be terminated by `;` immediately after the name.
    // `using StreamReader reader = ...` has an identifier here and is skipped.
    if j < toks.len() && toks[j].text == ";" {
        return Some((name, j + 1));
    }
    None
}

fn parse_cs(text: &str) -> ParsedFile {
    let toks = lex_cs(text);
    let mut imports: Vec<RawImport> = Vec::new();
    let mut names: Vec<String> = Vec::new();
    // (brace depth at which the namespace block was opened, full namespace name)
    let mut ns_stack: Vec<(usize, String)> = Vec::new();
    let mut depth = 0usize;
    let mut i = 0usize;
    while i < toks.len() {
        let t = &toks[i];
        if t.kind == TokKind::Ident && t.text == "using" {
            if let Some((spec, next)) = parse_using_directive(&toks, i) {
                imports.push(RawImport {
                    specifier: spec,
                    line: t.line,
                    class: ImportClass::Module,
                    // Lexer-derived only: comments/literals are skipped before parsing.
                    confidence: ImportConfidence::High,
                });
                i = next.max(i + 1);
                continue;
            }
            i += 1;
            continue;
        }
        if t.kind == TokKind::Ident && t.text == "namespace" {
            if let Some((name, k)) = parse_qname(&toks, i + 1, false) {
                let full = match ns_stack.last() {
                    Some((_, outer)) => format!("{}.{}", outer, name),
                    None => name,
                };
                if k < toks.len() && toks[k].text == "{" {
                    names.push(full.clone());
                    depth += 1;
                    ns_stack.push((depth, full));
                    i = k + 1;
                    continue;
                }
                if k < toks.len() && toks[k].text == ";" {
                    // file-scoped namespace: applies to the rest of the file
                    names.push(full);
                    i = k + 1;
                    continue;
                }
                i = k.max(i + 1);
                continue;
            }
            i += 1;
            continue;
        }
        if t.text == "{" {
            depth += 1;
            i += 1;
            continue;
        }
        if t.text == "}" {
            depth = depth.saturating_sub(1);
            while let Some((open_depth, _)) = ns_stack.last() {
                if *open_depth > depth {
                    ns_stack.pop();
                } else {
                    break;
                }
            }
            i += 1;
            continue;
        }
        i += 1;
    }
    // Stable de-duplication of namespace names (order of declaration preserved).
    let mut unique: Vec<String> = Vec::new();
    for n in names {
        if !unique.contains(&n) {
            unique.push(n);
        }
    }
    let package_decl = if unique.is_empty() {
        None
    } else {
        Some(unique.join("\n"))
    };
    ParsedFile {
        imports,
        exports: vec![],
        package_decl,
    }
}

/// `System`, `System.*` and the few core Microsoft BCL namespaces.
fn is_cs_builtin(spec: &str) -> bool {
    if spec == "System" || spec.starts_with("System.") {
        return true;
    }
    for root in ["Microsoft.CSharp", "Microsoft.VisualBasic", "Microsoft.Win32"] {
        if spec == root || spec.starts_with(&format!("{}.", root)) {
            return true;
        }
    }
    false
}

/// namespace -> declaring .cs files (paths sorted because `sources` is a BTreeMap).
fn namespace_index(view: &ProjectView) -> BTreeMap<String, Vec<String>> {
    let mut map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (path, parsed) in view.sources.iter() {
        if !path.ends_with(".cs") {
            continue;
        }
        let decl = match &parsed.package_decl {
            Some(d) => d,
            None => continue,
        };
        for ns in decl.split('\n') {
            let ns = ns.trim();
            if ns.is_empty() {
                continue;
            }
            let entry = map.entry(ns.to_string()).or_default();
            if !entry.iter().any(|p| p == path) {
                entry.push(path.clone());
            }
        }
    }
    map
}

fn stem(path: &str) -> &str {
    let base = path.rsplit('/').next().unwrap_or(path);
    base.strip_suffix(".cs").unwrap_or(base)
}

impl LanguageAdapter for CsharpAdapter {
    fn id(&self) -> &'static str {
        "csharp"
    }
    fn display_name(&self) -> &'static str {
        "C#"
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
        parse_cs(text)
    }

    fn resolve(&self, _from: &str, raw: &RawImport, view: &ProjectView) -> ResolvedSpec {
        let unresolved = || ResolvedSpec {
            kind: ImportKind::Unresolved,
            resolved: None,
            package: None,
        };
        let spec = raw.specifier.trim();
        if spec.is_empty() {
            return unresolved();
        }

        // 1. Internal namespace: longest declared prefix wins. `using static`
        //    and alias targets may name a type after the namespace, so trailing
        //    segments are dropped until a declared namespace matches.
        let index = namespace_index(view);
        let segs: Vec<&str> = spec.split('.').filter(|s| !s.is_empty()).collect();
        if !segs.is_empty() {
            for take in (1..=segs.len()).rev() {
                let ns = segs[..take].join(".");
                if let Some(files) = index.get(&ns) {
                    if !files.is_empty() {
                        let full_last = segs[segs.len() - 1];
                        let ns_last = segs[take - 1];
                        let chosen = files
                            .iter()
                            .find(|p| stem(p) == full_last)
                            .or_else(|| files.iter().find(|p| stem(p) == ns_last))
                            .unwrap_or(&files[0]);
                        return ResolvedSpec {
                            kind: ImportKind::Internal,
                            resolved: Some(chosen.clone()),
                            package: None,
                        };
                    }
                }
            }
        }

        // 2. BCL namespaces.
        if is_cs_builtin(spec) {
            return ResolvedSpec {
                kind: ImportKind::Builtin,
                resolved: None,
                package: None,
            };
        }

        // 3. Anything else is an external package / namespace.
        ResolvedSpec {
            kind: ImportKind::Package,
            resolved: None,
            package: Some(spec.to_string()),
        }
    }
}
