//! Shared lexical masks for import-confidence classification.
//!
//! This is a small, dependency-free, byte-oriented scanner — not a parser. It
//! exists so import adapters can tell whether a regex hit starts in executable
//! code, inside a string literal, or inside a comment, without masking real
//! imports away.
//!
//! Two views over the same scan:
//!
//! * [`zone_mask`] returns one byte per **source byte**:
//!   [`ZONE_CODE`] (0), [`ZONE_STRING`] (1) or [`ZONE_COMMENT`] (2). This is
//!   what adapters consult at the start offset of a regex match.
//! * [`code_mask`] returns a byte buffer of the **same length as the source**
//!   where every non-code byte (comments, string/char literals, including their
//!   delimiters) is replaced by an ASCII space. Newline bytes (`\n` / `\r`) are
//!   kept as-is and code bytes are copied verbatim, so line numbers and byte
//!   offsets remain 1:1 with the original text.
//!
//! A regex for a *static* import must start in [`ZONE_CODE`] to be kept; its
//! specifier normally sits inside a string literal (which is masked in
//! `code_mask`) but the match start is still code, so real imports are never
//! lost. Dynamic forms such as `require("...")` / `import("...")` are emitted
//! with `Medium` confidence when the call itself starts in code.
//!
//! Deliberately approximate (documented in `docs/IMPORT_CONFIDENCE.md`):
//! JS/TS regex literals and JSX text are not parsed; a `${...}` interpolation
//! inside a template literal is scanned as code one level deep; Python f-string
//! expressions and C# interpolated-string holes are treated as part of the
//! literal; Java/Kotlin text blocks and C++ raw string literals are not
//! special-cased (they fall back to the plain quote rules); Rust lifetimes are
//! kept as code. Unterminated comments/literals never panic: they simply run
//! to the end of the input (or, for single-line literals, stop at the newline).

/// Language family selector for [`code_mask`] / [`zone_mask`].
///
/// C, C++, Java and Kotlin currently share the same `//`, `/* */`, `'...'`,
/// `"..."` rules, but are kept as distinct variants so a future refinement can
/// special-case one of them without changing callers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LangMask {
    TsJs,
    Python,
    C,
    Cpp,
    Java,
    Kotlin,
    Go,
    CSharp,
    Rust,
}

impl LangMask {
    /// Map a file extension (with or without a leading dot, any case) to a mask.
    pub fn for_extension(ext: &str) -> Option<Self> {
        let ext = ext.trim_start_matches('.').to_ascii_lowercase();
        match ext.as_str() {
            "ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs" => Some(Self::TsJs),
            "py" | "pyi" => Some(Self::Python),
            "c" | "h" => Some(Self::C),
            "cc" | "cpp" | "cxx" | "hh" | "hpp" | "hxx" => Some(Self::Cpp),
            "java" => Some(Self::Java),
            "kt" | "kts" => Some(Self::Kotlin),
            "go" => Some(Self::Go),
            "cs" => Some(Self::CSharp),
            "rs" => Some(Self::Rust),
            _ => None,
        }
    }

    /// Map a repository-relative path to a mask based on its extension.
    pub fn for_path(path: &str) -> Option<Self> {
        let ext = path.rsplit('.').next().unwrap_or("");
        Self::for_extension(ext)
    }
}

/// Byte is executable code (not inside a comment or string literal).
pub const ZONE_CODE: u8 = 0;
/// Byte is inside a string / raw string / char literal (delimiters included).
pub const ZONE_STRING: u8 = 1;
/// Byte is inside a line or block comment (comment delimiters included).
pub const ZONE_COMMENT: u8 = 2;

/// Classify every byte of `text`: [`ZONE_CODE`], [`ZONE_STRING`] or
/// [`ZONE_COMMENT`]. The returned vector always has exactly `text.len()` bytes.
pub fn zone_mask(lang: LangMask, text: &str) -> Vec<u8> {
    let b = text.as_bytes();
    let mut zones = vec![ZONE_CODE; b.len()];
    match lang {
        LangMask::TsJs => scan_tsjs(b, &mut zones),
        LangMask::Python => scan_python(b, &mut zones),
        LangMask::C | LangMask::Cpp | LangMask::Java | LangMask::Kotlin => {
            scan_c_family(b, &mut zones)
        }
        LangMask::Go => scan_go(b, &mut zones),
        LangMask::CSharp => scan_csharp(b, &mut zones),
        LangMask::Rust => scan_rust(b, &mut zones),
    }
    zones
}

/// Return a same-length copy of `text` where every non-code byte is replaced
/// by an ASCII space, keeping original newline bytes and all code bytes. The
/// result is suitable for byte-offset comparisons against the original text.
pub fn code_mask(lang: LangMask, text: &str) -> Vec<u8> {
    let zones = zone_mask(lang, text);
    let src = text.as_bytes();
    let mut out = src.to_vec();
    for (i, z) in zones.iter().enumerate() {
        if *z != ZONE_CODE && src[i] != b'\n' && src[i] != b'\r' {
            out[i] = b' ';
        }
    }
    out
}

/// Zone at `offset`; offsets outside the mask are treated as code so callers
/// never index out of bounds.
pub fn zone_at(zones: &[u8], offset: usize) -> u8 {
    zones.get(offset).copied().unwrap_or(ZONE_CODE)
}

fn scan_tsjs(b: &[u8], zones: &mut [u8]) {
    let _ = scan_tsjs_code(b, zones, 0, false);
}

/// Scan TS/JS "code". When `stop_on_brace` is true this is a template-literal
/// expression (`${ ... }`): stop after the matching top-level `}` and return
/// the index just past it.
fn scan_tsjs_code(b: &[u8], zones: &mut [u8], mut i: usize, stop_on_brace: bool) -> usize {
    let len = b.len();
    let mut brace_depth = 0usize;
    while i < len {
        let c = b[i];
        if stop_on_brace {
            if c == b'{' {
                brace_depth += 1;
                i += 1;
                continue;
            }
            if c == b'}' {
                if brace_depth == 0 {
                    return i + 1;
                }
                brace_depth -= 1;
                i += 1;
                continue;
            }
        }
        if c == b'/' && i + 1 < len && b[i + 1] == b'/' {
            let start = i;
            i += 2;
            while i < len && b[i] != b'\n' && b[i] != b'\r' {
                i += 1;
            }
            zones[start..i].fill(ZONE_COMMENT);
            continue;
        }
        if c == b'/' && i + 1 < len && b[i + 1] == b'*' {
            let start = i;
            i += 2;
            loop {
                if i + 1 >= len {
                    i = len;
                    break;
                }
                if b[i] == b'*' && b[i + 1] == b'/' {
                    i += 2;
                    break;
                }
                i += 1;
            }
            zones[start..i].fill(ZONE_COMMENT);
            continue;
        }
        if c == b'\'' || c == b'"' {
            let start = i;
            let q = c;
            i += 1;
            while i < len {
                if b[i] == b'\\' {
                    i = (i + 2).min(len);
                    continue;
                }
                if b[i] == q {
                    i += 1;
                    break;
                }
                i += 1;
            }
            zones[start..i].fill(ZONE_STRING);
            continue;
        }
        if c == b'`' {
            i = scan_ts_template(b, zones, i);
            continue;
        }
        i += 1;
    }
    len
}

/// Scan a template literal starting at the backtick `start`; returns the index
/// just past the closing backtick (or `len` when unterminated). Template text
/// is `ZONE_STRING`; `${ ... }` expression bodies are scanned as code (one
/// level of nesting via the recursive call).
fn scan_ts_template(b: &[u8], zones: &mut [u8], start: usize) -> usize {
    let len = b.len();
    let mut i = start;
    zones[i] = ZONE_STRING;
    i += 1;
    while i < len {
        let c = b[i];
        if c == b'\\' {
            let end = (i + 2).min(len);
            zones[i..end].fill(ZONE_STRING);
            i = end;
            continue;
        }
        if c == b'`' {
            zones[i] = ZONE_STRING;
            return i + 1;
        }
        if c == b'$' && i + 1 < len && b[i + 1] == b'{' {
            zones[i] = ZONE_STRING;
            zones[i + 1] = ZONE_STRING;
            i = scan_tsjs_code(b, zones, i + 2, true);
            continue;
        }
        zones[i] = ZONE_STRING;
        i += 1;
    }
    len
}

fn scan_python(b: &[u8], zones: &mut [u8]) {
    let len = b.len();
    let mut i = 0usize;
    while i < len {
        let c = b[i];
        if c == b'#' {
            let start = i;
            while i < len && b[i] != b'\n' {
                i += 1;
            }
            zones[start..i].fill(ZONE_COMMENT);
            continue;
        }
        if c == b'\'' || c == b'"' {
            let start = i;
            let triple = i + 2 < len && b[i + 1] == c && b[i + 2] == c;
            if triple {
                let q = c;
                i += 3;
                while i < len {
                    if b[i] == b'\\' {
                        i = (i + 2).min(len);
                        continue;
                    }
                    if b[i] == q && i + 2 < len && b[i + 1] == q && b[i + 2] == q {
                        i += 3;
                        break;
                    }
                    i += 1;
                }
                zones[start..i].fill(ZONE_STRING);
            } else {
                let q = c;
                i += 1;
                while i < len {
                    if b[i] == b'\\' {
                        i = (i + 2).min(len);
                        continue;
                    }
                    if b[i] == q {
                        i += 1;
                        break;
                    }
                    if b[i] == b'\n' {
                        // Unterminated single-line literal: stop before the newline
                        // so following lines can still be scanned.
                        break;
                    }
                    i += 1;
                }
                zones[start..i].fill(ZONE_STRING);
            }
            continue;
        }
        i += 1;
    }
}

fn scan_c_family(b: &[u8], zones: &mut [u8]) {
    let len = b.len();
    let mut i = 0usize;
    while i < len {
        let c = b[i];
        if c == b'/' && i + 1 < len && b[i + 1] == b'/' {
            let start = i;
            while i < len && b[i] != b'\n' {
                i += 1;
            }
            zones[start..i].fill(ZONE_COMMENT);
            continue;
        }
        if c == b'/' && i + 1 < len && b[i + 1] == b'*' {
            let start = i;
            i += 2;
            loop {
                if i + 1 >= len {
                    i = len;
                    break;
                }
                if b[i] == b'*' && b[i + 1] == b'/' {
                    i += 2;
                    break;
                }
                i += 1;
            }
            zones[start..i].fill(ZONE_COMMENT);
            continue;
        }
        if c == b'\'' || c == b'"' {
            let start = i;
            let q = c;
            i += 1;
            while i < len {
                if b[i] == b'\\' {
                    i = (i + 2).min(len);
                    continue;
                }
                if b[i] == q {
                    i += 1;
                    break;
                }
                if b[i] == b'\n' {
                    break;
                }
                i += 1;
            }
            zones[start..i].fill(ZONE_STRING);
            continue;
        }
        i += 1;
    }
}

fn scan_go(b: &[u8], zones: &mut [u8]) {
    let len = b.len();
    let mut i = 0usize;
    while i < len {
        let c = b[i];
        if c == b'/' && i + 1 < len && b[i + 1] == b'/' {
            let start = i;
            while i < len && b[i] != b'\n' {
                i += 1;
            }
            zones[start..i].fill(ZONE_COMMENT);
            continue;
        }
        if c == b'/' && i + 1 < len && b[i + 1] == b'*' {
            let start = i;
            i += 2;
            loop {
                if i + 1 >= len {
                    i = len;
                    break;
                }
                if b[i] == b'*' && b[i + 1] == b'/' {
                    i += 2;
                    break;
                }
                i += 1;
            }
            zones[start..i].fill(ZONE_COMMENT);
            continue;
        }
        if c == b'"' || c == b'\'' {
            let start = i;
            let q = c;
            i += 1;
            while i < len {
                if b[i] == b'\\' {
                    i = (i + 2).min(len);
                    continue;
                }
                if b[i] == q {
                    i += 1;
                    break;
                }
                if b[i] == b'\n' {
                    break;
                }
                i += 1;
            }
            zones[start..i].fill(ZONE_STRING);
            continue;
        }
        if c == b'`' {
            // Go raw string literal: no escapes, may span lines.
            let start = i;
            i += 1;
            while i < len {
                if b[i] == b'`' {
                    i += 1;
                    break;
                }
                i += 1;
            }
            zones[start..i].fill(ZONE_STRING);
            continue;
        }
        i += 1;
    }
}

/// Find the end of a C# raw string literal: scan forward from `from` for a run
/// of at least `quotes` double quotes. Returns the index just past the closing
/// run, or `None` when there is no closing delimiter.
fn cs_raw_close(b: &[u8], from: usize, quotes: usize) -> Option<usize> {
    let len = b.len();
    let mut j = from;
    while j < len {
        if b[j] == b'"' {
            let mut r = j;
            while r < len && b[r] == b'"' {
                r += 1;
            }
            if r - j >= quotes {
                return Some(r);
            }
            j = r;
        } else {
            j += 1;
        }
    }
    None
}

fn scan_csharp(b: &[u8], zones: &mut [u8]) {
    let len = b.len();
    let mut i = 0usize;
    while i < len {
        let c = b[i];
        if c == b'/' && i + 1 < len && b[i + 1] == b'/' {
            let start = i;
            while i < len && b[i] != b'\n' {
                i += 1;
            }
            zones[start..i].fill(ZONE_COMMENT);
            continue;
        }
        if c == b'/' && i + 1 < len && b[i + 1] == b'*' {
            let start = i;
            i += 2;
            loop {
                if i + 1 >= len {
                    i = len;
                    break;
                }
                if b[i] == b'*' && b[i + 1] == b'/' {
                    i += 2;
                    break;
                }
                i += 1;
            }
            zones[start..i].fill(ZONE_COMMENT);
            continue;
        }

        // C# 11 raw string literal: optional `$` prefixes followed by at least
        // three double quotes. Try the full opening run as the delimiter first,
        // then fall back to three quotes (e.g. the empty `""""""` form).
        {
            let mut j = i;
            while j < len && b[j] == b'$' {
                j += 1;
            }
            let mut k = j;
            while k < len && b[k] == b'"' {
                k += 1;
            }
            let quotes = k - j;
            if quotes >= 3 {
                let start = i;
                let end = cs_raw_close(b, k, quotes)
                    .or_else(|| cs_raw_close(b, start + 3, 3))
                    .unwrap_or(len);
                zones[start..end].fill(ZONE_STRING);
                i = end;
                continue;
            }
        }

        // Verbatim / interpolated / ordinary string literals.
        let mut verbatim = false;
        let mut qpos: Option<usize> = None;
        if c == b'@' && i + 1 < len && b[i + 1] == b'"' {
            verbatim = true;
            qpos = Some(i + 1);
        } else if c == b'$' && i + 1 < len && b[i + 1] == b'"' {
            qpos = Some(i + 1);
        } else if c == b'$' && i + 2 < len && b[i + 1] == b'@' && b[i + 2] == b'"' {
            verbatim = true;
            qpos = Some(i + 2);
        } else if c == b'@' && i + 2 < len && b[i + 1] == b'$' && b[i + 2] == b'"' {
            verbatim = true;
            qpos = Some(i + 2);
        } else if c == b'"' {
            qpos = Some(i);
        }
        if let Some(q) = qpos {
            let start = i;
            i = q + 1;
            if verbatim {
                while i < len {
                    if b[i] == b'"' {
                        if i + 1 < len && b[i + 1] == b'"' {
                            i += 2;
                            continue;
                        }
                        i += 1;
                        break;
                    }
                    i += 1;
                }
            } else {
                while i < len {
                    if b[i] == b'\\' {
                        i = (i + 2).min(len);
                        continue;
                    }
                    if b[i] == b'"' {
                        i += 1;
                        break;
                    }
                    if b[i] == b'\n' {
                        break;
                    }
                    i += 1;
                }
            }
            zones[start..i].fill(ZONE_STRING);
            continue;
        }

        if c == b'\'' {
            let start = i;
            i += 1;
            while i < len {
                if b[i] == b'\\' {
                    i = (i + 2).min(len);
                    continue;
                }
                if b[i] == b'\'' {
                    i += 1;
                    break;
                }
                if b[i] == b'\n' {
                    break;
                }
                i += 1;
            }
            zones[start..i].fill(ZONE_STRING);
            continue;
        }
        i += 1;
    }
}

/// Start of a Rust raw string at byte index `i`: optional `b`/`c` prefix, then
/// `r`, zero or more `#`, then `"`. Returns `(quote index, hash count)`.
fn rust_raw_start(b: &[u8], i: usize) -> Option<(usize, usize)> {
    let len = b.len();
    let mut j = i;
    if j < len && (b[j] == b'b' || b[j] == b'c') {
        j += 1;
    }
    if j >= len || b[j] != b'r' {
        return None;
    }
    j += 1;
    let hash_start = j;
    while j < len && b[j] == b'#' {
        j += 1;
    }
    if j < len && b[j] == b'"' {
        Some((j, j - hash_start))
    } else {
        None
    }
}

/// If `text[i]` starts a Rust char literal, return the index just past its
/// closing quote. Lifetimes (`'a`, `'static`) are not char literals.
fn rust_char_end(text: &str, i: usize) -> Option<usize> {
    let b = text.as_bytes();
    let len = b.len();
    let mut j = i + 1;
    if j >= len {
        return None;
    }
    if b[j] == b'\\' {
        j += 2;
        while j < len && b[j] != b'\'' && b[j] != b'\n' {
            j += 1;
        }
    } else {
        let ch = text[j..].chars().next()?;
        j += ch.len_utf8();
    }
    if j < len && b[j] == b'\'' {
        Some(j + 1)
    } else {
        None
    }
}

fn scan_rust(b: &[u8], zones: &mut [u8]) {
    let len = b.len();
    let text = std::str::from_utf8(b).unwrap_or("");
    let mut i = 0usize;
    while i < len {
        let c = b[i];
        if c == b'/' && i + 1 < len && b[i + 1] == b'/' {
            let start = i;
            while i < len && b[i] != b'\n' {
                i += 1;
            }
            zones[start..i].fill(ZONE_COMMENT);
            continue;
        }
        if c == b'/' && i + 1 < len && b[i + 1] == b'*' {
            // Rust block comments nest.
            let start = i;
            let mut depth = 1usize;
            i += 2;
            while i < len && depth > 0 {
                if b[i] == b'/' && i + 1 < len && b[i + 1] == b'*' {
                    depth += 1;
                    i += 2;
                } else if b[i] == b'*' && i + 1 < len && b[i + 1] == b'/' {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            zones[start..i].fill(ZONE_COMMENT);
            continue;
        }
        if let Some((quote_idx, hashes)) = rust_raw_start(b, i) {
            let start = i;
            i = quote_idx + 1;
            while i < len {
                if b[i] == b'"' {
                    let mut close = true;
                    for k in 0..hashes {
                        if i + 1 + k >= len || b[i + 1 + k] != b'#' {
                            close = false;
                            break;
                        }
                    }
                    if close {
                        i = i + 1 + hashes;
                        break;
                    }
                }
                i += 1;
            }
            zones[start..i].fill(ZONE_STRING);
            continue;
        }
        let string_start = if c == b'"' {
            Some(i)
        } else if (c == b'b' || c == b'c') && i + 1 < len && b[i + 1] == b'"' {
            Some(i + 1)
        } else {
            None
        };
        if let Some(q) = string_start {
            let start = i;
            i = q + 1;
            while i < len {
                if b[i] == b'\\' {
                    i = (i + 2).min(len);
                    continue;
                }
                if b[i] == b'"' {
                    i += 1;
                    break;
                }
                i += 1;
            }
            zones[start..i].fill(ZONE_STRING);
            continue;
        }
        if c == b'\'' {
            if let Some(end) = rust_char_end(text, i) {
                zones[i..end].fill(ZONE_STRING);
                i = end;
                continue;
            }
            // lifetime: keep the apostrophe and the identifier as code
            i += 1;
            continue;
        }
        i += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text_of(bytes: &[u8]) -> String {
        String::from_utf8(bytes.to_vec()).expect("masked bytes must stay valid UTF-8")
    }

    /// Check the invariants every mask must hold and return the zone mask.
    fn prepare(lang: LangMask, src: &str) -> (Vec<u8>, String) {
        let zones = zone_mask(lang, src);
        let masked = code_mask(lang, src);
        assert_eq!(zones.len(), src.len(), "zone_mask length must equal source bytes");
        assert_eq!(masked.len(), src.len(), "code_mask length must equal source bytes");
        for (i, ch) in src.bytes().enumerate() {
            if ch == b'\n' || ch == b'\r' {
                assert_eq!(masked[i], ch, "newline bytes must be preserved at offset {i}");
            }
            if zones[i] == ZONE_CODE {
                assert_eq!(masked[i], ch, "code bytes must be copied verbatim at offset {i}");
            }
        }
        let s = text_of(&masked);
        assert_eq!(
            s.matches('\n').count(),
            src.matches('\n').count(),
            "line count must be preserved"
        );
        (zones, s)
    }

    fn zone_of(zones: &[u8], src: &str, needle: &str) -> u8 {
        let pos = src.find(needle).unwrap_or_else(|| panic!("needle {needle:?} not found"));
        zone_at(zones, pos)
    }

    // ---------------- TypeScript / JavaScript ----------------

    #[test]
    fn tsjs_line_comment_is_masked() {
        let src = "const a = 1; // import x from 'ghost-line';\nconst b = 2;\n";
        let (zones, masked) = prepare(LangMask::TsJs, src);
        assert_eq!(zone_of(&zones, src, "// import"), ZONE_COMMENT);
        assert_eq!(zone_of(&zones, src, "ghost-line"), ZONE_COMMENT);
        assert!(!masked.contains("ghost-line"));
        assert!(masked.contains("const a = 1;"));
        assert!(masked.contains("const b = 2;"));
    }

    #[test]
    fn tsjs_block_comment_is_masked_across_lines() {
        let src = "const a = 1;\n/*\nimport x from 'ghost-block';\nrequire('ghost-req');\n*/\nimport real from './real';\n";
        let (zones, masked) = prepare(LangMask::TsJs, src);
        assert_eq!(zone_of(&zones, src, "ghost-block"), ZONE_COMMENT);
        assert_eq!(zone_of(&zones, src, "ghost-req"), ZONE_COMMENT);
        assert!(!masked.contains("ghost-block") && !masked.contains("ghost-req"));
        assert_eq!(zone_of(&zones, src, "import real"), ZONE_CODE);
        assert!(masked.contains("import real from"));
        // the specifier path is a string literal and is masked; the match start is code
        assert!(!masked.contains("./real"));
    }

    #[test]
    fn tsjs_strings_and_templates_are_masked() {
        let src = "const a = \"import x from 'ghost-dq'\";\nconst b = 'require(\"ghost-sq\")';\nconst t = `\nimport y from 'ghost-tpl';\n${1 + 2} require('ghost-in-expr-text')\n`;\nconst after = 1;\n";
        let (zones, masked) = prepare(LangMask::TsJs, src);
        assert_eq!(zone_of(&zones, src, "ghost-dq"), ZONE_STRING);
        assert_eq!(zone_of(&zones, src, "ghost-sq"), ZONE_STRING);
        assert_eq!(zone_of(&zones, src, "ghost-tpl"), ZONE_STRING);
        assert_eq!(zone_of(&zones, src, "ghost-in-expr-text"), ZONE_STRING);
        assert_eq!(zone_of(&zones, src, "const after"), ZONE_CODE);
        for fake in ["ghost-dq", "ghost-sq", "ghost-tpl"] {
            assert!(!masked.contains(fake), "{fake} leaked: {masked}");
        }
        assert!(masked.contains("const after = 1;"));
    }

    #[test]
    fn tsjs_template_interpolation_is_scanned_as_code_one_level() {
        let src = "const m = `value: ${await import('./real')}`;\nconst n = 1;\n";
        let (zones, masked) = prepare(LangMask::TsJs, src);
        // `import(` inside ${...} is code again -> dynamic import stays visible
        assert_eq!(zone_of(&zones, src, "import('./real')"), ZONE_CODE);
        assert!(masked.contains("import("));
        assert!(masked.contains("const n = 1;"));
        // the literal part is still a string
        assert_eq!(zone_of(&zones, src, "value:"), ZONE_STRING);
    }

    #[test]
    fn tsjs_escaped_quotes_do_not_end_strings_early() {
        let src = "const s = \"a \\\" quote then // not a comment\";\nimport real from './real';\n";
        let (zones, _) = prepare(LangMask::TsJs, src);
        assert_eq!(zone_of(&zones, src, "not a comment"), ZONE_STRING);
        assert_eq!(zone_of(&zones, src, "import real"), ZONE_CODE);
    }

    // ---------------- Python ----------------

    #[test]
    fn python_hash_comment_is_masked() {
        let src = "x = 1  # import ghost-hash\nfrom os import path\n";
        let (zones, masked) = prepare(LangMask::Python, src);
        assert_eq!(zone_of(&zones, src, "ghost-hash"), ZONE_COMMENT);
        assert!(!masked.contains("ghost-hash"));
        assert_eq!(zone_of(&zones, src, "from os import path"), ZONE_CODE);
        assert!(masked.contains("from os import path"));
    }

    #[test]
    fn python_triple_single_docstring_hides_fake_import_lines() {
        let src = "'''\nfrom .ghost import Ghost\nimport ghost_triple_single\n'''\nfrom .real import Thing\n";
        let (zones, masked) = prepare(LangMask::Python, src);
        assert_eq!(zone_of(&zones, src, "from .ghost"), ZONE_STRING);
        assert_eq!(zone_of(&zones, src, "ghost_triple_single"), ZONE_STRING);
        assert!(!masked.contains("ghost"));
        assert_eq!(zone_of(&zones, src, "from .real"), ZONE_CODE);
        assert!(masked.contains("from .real import Thing"));
    }

    #[test]
    fn python_triple_double_strings_and_escapes_are_masked() {
        let src = "s = \"\"\"\nimport ghost_triple_double\n\\\"\"\" still inside\n\"\"\"\nfrom .real import Thing\n";
        let (zones, masked) = prepare(LangMask::Python, src);
        assert_eq!(zone_of(&zones, src, "ghost_triple_double"), ZONE_STRING);
        assert_eq!(zone_of(&zones, src, "still inside"), ZONE_STRING);
        assert_eq!(zone_of(&zones, src, "from .real"), ZONE_CODE);
        assert!(!masked.contains("ghost_triple_double"));
    }

    #[test]
    fn python_single_line_strings_dont_hide_the_next_line() {
        let src = "a = 'import ghost_sq'\nb = \"import ghost_dq\"\nfrom .real import Thing\n";
        let (zones, masked) = prepare(LangMask::Python, src);
        assert_eq!(zone_of(&zones, src, "ghost_sq"), ZONE_STRING);
        assert_eq!(zone_of(&zones, src, "ghost_dq"), ZONE_STRING);
        assert_eq!(zone_of(&zones, src, "from .real"), ZONE_CODE);
        assert!(!masked.contains("ghost_sq") && !masked.contains("ghost_dq"));
        assert!(masked.contains("from .real import Thing"));
    }

    // ---------------- C / C++ / Java / Kotlin ----------------

    const C_FAMILY: [LangMask; 4] = [
        LangMask::C,
        LangMask::Cpp,
        LangMask::Java,
        LangMask::Kotlin,
    ];

    #[test]
    fn c_family_line_comments_are_masked() {
        for lang in C_FAMILY {
            let src = "#include \"real.hpp\"\n// import ghost.line.Name; #include \"ghost_line.hpp\"\nimport real.pkg.Name;\n";
            let (zones, masked) = prepare(lang, src);
            assert_eq!(zone_of(&zones, src, "ghost.line"), ZONE_COMMENT, "{lang:?}");
            assert_eq!(zone_of(&zones, src, "ghost_line"), ZONE_COMMENT, "{lang:?}");
            assert!(!masked.contains("ghost"), "{lang:?}: {masked}");
            assert_eq!(zone_of(&zones, src, "#include \"real.hpp\""), ZONE_CODE, "{lang:?}");
            assert_eq!(zone_of(&zones, src, "import real.pkg.Name;"), ZONE_CODE, "{lang:?}");
            assert!(masked.contains("import real.pkg.Name;"), "{lang:?}");
        }
    }

    #[test]
    fn c_family_block_comments_are_masked() {
        for lang in C_FAMILY {
            let src = "const int a = 1;\n/*\n#include \"ghost_block.hpp\"\nimport ghost.block.Name;\n*/\nimport real.pkg.Name;\n";
            let (zones, masked) = prepare(lang, src);
            assert_eq!(zone_of(&zones, src, "ghost_block"), ZONE_COMMENT, "{lang:?}");
            assert_eq!(zone_of(&zones, src, "ghost.block"), ZONE_COMMENT, "{lang:?}");
            assert!(!masked.contains("ghost"), "{lang:?}: {masked}");
            assert_eq!(zone_of(&zones, src, "import real.pkg.Name;"), ZONE_CODE, "{lang:?}");
            assert!(masked.contains("import real.pkg.Name;"), "{lang:?}");
        }
    }

    #[test]
    fn c_family_strings_and_char_literals_are_masked() {
        for lang in C_FAMILY {
            let src = "const char* s = \"#include \\\"ghost_string.hpp\\\"\";\nconst char* t = 'x';\nchar c = '\\'';\n#include \"real.hpp\"\nimport real.pkg.Name;\n";
            let (zones, masked) = prepare(lang, src);
            assert_eq!(zone_of(&zones, src, "ghost_string"), ZONE_STRING, "{lang:?}");
            assert_eq!(zone_of(&zones, src, "'x'"), ZONE_STRING, "{lang:?}");
            assert!(!masked.contains("ghost"), "{lang:?}: {masked}");
            // real directive starts stay code even though the path is a string literal
            assert_eq!(zone_of(&zones, src, "#include \"real.hpp\""), ZONE_CODE, "{lang:?}");
            assert_eq!(zone_of(&zones, src, "import real.pkg.Name;"), ZONE_CODE, "{lang:?}");
            assert!(masked.contains("import real.pkg.Name;"), "{lang:?}");
        }
    }

    #[test]
    fn c_family_fake_imports_in_comments_and_strings_are_masked_real_ones_remain_code() {
        for lang in C_FAMILY {
            let src = "// #include \"ghost_line.hpp\"\n/*\n#include \"ghost_block.hpp\"\nimport ghost.pkg.Block;\n*/\n#include \"real.hpp\"\nimport real.pkg.Name;\nconst char* s = \"import ghost.string.Name;\";\n";
            let (zones, masked) = prepare(lang, src);
            assert_eq!(zone_of(&zones, src, "ghost_line"), ZONE_COMMENT, "{lang:?}");
            assert_eq!(zone_of(&zones, src, "ghost_block"), ZONE_COMMENT, "{lang:?}");
            assert_eq!(zone_of(&zones, src, "ghost.pkg"), ZONE_COMMENT, "{lang:?}");
            assert_eq!(zone_of(&zones, src, "ghost.string"), ZONE_STRING, "{lang:?}");
            for fake in ["ghost_line", "ghost_block", "ghost.pkg", "ghost.string"] {
                assert!(!masked.contains(fake), "{lang:?}: {fake} leaked: {masked}");
            }
            assert_eq!(zone_of(&zones, src, "#include \"real.hpp\""), ZONE_CODE, "{lang:?}");
            assert_eq!(zone_of(&zones, src, "import real.pkg.Name;"), ZONE_CODE, "{lang:?}");
            assert!(masked.contains("import real.pkg.Name;"), "{lang:?}");
        }
    }

    // ---------------- Go ----------------

    #[test]
    fn go_line_comments_are_masked() {
        let src = "package demo\nimport \"fmt\" // import \"ghost-line\"\nimport \"os\"\n";
        let (zones, masked) = prepare(LangMask::Go, src);
        assert_eq!(zone_of(&zones, src, "ghost-line"), ZONE_COMMENT);
        assert_eq!(zone_of(&zones, src, "import \"fmt\""), ZONE_CODE);
        assert_eq!(zone_of(&zones, src, "import \"os\""), ZONE_CODE);
        assert!(!masked.contains("ghost-line"));
        // The path literal itself is masked; the `import` keyword stays code.
        assert!(masked.contains("import"));
        assert!(!masked.contains("\"os\""));
    }

    #[test]
    fn go_block_comments_are_masked() {
        let src = "package demo\n/*\nimport \"ghost-block\"\nimport \"ghost-block2\"\n*/\nimport \"fmt\"\n";
        let (zones, masked) = prepare(LangMask::Go, src);
        assert_eq!(zone_of(&zones, src, "ghost-block"), ZONE_COMMENT);
        assert_eq!(zone_of(&zones, src, "ghost-block2"), ZONE_COMMENT);
        assert_eq!(zone_of(&zones, src, "import \"fmt\""), ZONE_CODE);
        assert!(!masked.contains("ghost"));
        assert!(masked.contains("import"));
    }

    #[test]
    fn go_interpreted_strings_and_runes_are_masked() {
        let src = "package demo\nconst s = \"import \\\"ghost-interp\\\"\"\nconst r = '\\''\nimport \"os\"\n";
        let (zones, masked) = prepare(LangMask::Go, src);
        assert_eq!(zone_of(&zones, src, "ghost-interp"), ZONE_STRING);
        assert_eq!(zone_of(&zones, src, "import \"os\""), ZONE_CODE);
        assert!(!masked.contains("ghost-interp"));
        assert!(masked.contains("import"));
    }

    #[test]
    fn go_raw_backtick_strings_can_span_lines() {
        let src = "package demo\nconst s = `\nimport \"ghost-raw\"\n`\nimport \"strings\"\n";
        let (zones, masked) = prepare(LangMask::Go, src);
        assert_eq!(zone_of(&zones, src, "ghost-raw"), ZONE_STRING);
        assert_eq!(zone_of(&zones, src, "import \"strings\""), ZONE_CODE);
        assert!(!masked.contains("ghost-raw"));
        assert!(masked.contains("import"));
    }

    // ---------------- C# ----------------

    #[test]
    fn csharp_line_and_block_comments_are_masked() {
        let src = "using System;\n// using Ghost.Line;\n/*\nusing Ghost.Block;\n*/\nusing Acme.Real;\n";
        let (zones, masked) = prepare(LangMask::CSharp, src);
        assert_eq!(zone_of(&zones, src, "Ghost.Line"), ZONE_COMMENT);
        assert_eq!(zone_of(&zones, src, "Ghost.Block"), ZONE_COMMENT);
        assert_eq!(zone_of(&zones, src, "using Acme.Real;"), ZONE_CODE);
        assert!(!masked.contains("Ghost"));
        assert!(masked.contains("using"));
    }

    #[test]
    fn csharp_verbatim_strings_with_doubled_quotes_are_masked() {
        let src = "class X { string a = @\"using Ghost.Verbose;\nstill \"\"quoted\"\" inside\"; }\nusing Acme.Real;\n";
        let (zones, masked) = prepare(LangMask::CSharp, src);
        assert_eq!(zone_of(&zones, src, "Ghost.Verbose"), ZONE_STRING);
        assert_eq!(zone_of(&zones, src, "still "), ZONE_STRING);
        assert_eq!(zone_of(&zones, src, "using Acme.Real;"), ZONE_CODE);
        assert!(!masked.contains("Ghost.Verbose"));
    }

    #[test]
    fn csharp_raw_triple_quote_strings_are_masked() {
        let src = "class X {\n  string a = \"\"\"\nusing Ghost.Raw;\n\"\"\";\n  string b = \"\"\"\"quote \"\" ghost\"\"\"\";\n}\nusing Acme.Real;\n";
        let (zones, masked) = prepare(LangMask::CSharp, src);
        assert_eq!(zone_of(&zones, src, "Ghost.Raw"), ZONE_STRING);
        assert_eq!(zone_of(&zones, src, "using Acme.Real;"), ZONE_CODE);
        assert!(!masked.contains("Ghost.Raw"));
        assert!(masked.contains("using Acme.Real;"));
    }

    #[test]
    fn csharp_interpolated_and_char_literals_are_masked() {
        let src = "class X { string a = $\"using Ghost.Interp;\"; char c = '\\''; }\nusing Acme.Real;\n";
        let (zones, masked) = prepare(LangMask::CSharp, src);
        assert_eq!(zone_of(&zones, src, "Ghost.Interp"), ZONE_STRING);
        assert_eq!(zone_of(&zones, src, "using Acme.Real;"), ZONE_CODE);
        assert!(!masked.contains("Ghost.Interp"));
    }

    // ---------------- Rust ----------------

    #[test]
    fn rust_line_comments_are_masked() {
        let src = "// use ghost_line::Thing;\nuse std::fmt;\n";
        let (zones, masked) = prepare(LangMask::Rust, src);
        assert_eq!(zone_of(&zones, src, "ghost_line"), ZONE_COMMENT);
        assert_eq!(zone_of(&zones, src, "use std::fmt;"), ZONE_CODE);
        assert!(!masked.contains("ghost_line"));
    }

    #[test]
    fn rust_nested_block_comments_are_masked() {
        let src = "/* outer\n   /* inner\n   use ghost_nested::Thing;\n   */\n   still comment use ghost_after_inner::X;\n*/\nuse serde::Serialize;\n";
        let (zones, masked) = prepare(LangMask::Rust, src);
        assert_eq!(zone_of(&zones, src, "ghost_nested"), ZONE_COMMENT);
        assert_eq!(zone_of(&zones, src, "ghost_after_inner"), ZONE_COMMENT);
        assert_eq!(zone_of(&zones, src, "use serde::Serialize;"), ZONE_CODE);
        assert!(!masked.contains("ghost_"));
        assert!(masked.contains("use serde::Serialize;"));
    }

    #[test]
    fn rust_raw_strings_and_escaped_strings_are_masked() {
        let src = "const A: &str = r#\"use ghost_raw::Thing;\"#;\nconst B: &str = \"use ghost_str::X; \\\" still\";\nconst C: &[u8] = br\"use ghost_bytes::Y;\";\nuse chrono::Utc;\n";
        let (zones, masked) = prepare(LangMask::Rust, src);
        assert_eq!(zone_of(&zones, src, "ghost_raw"), ZONE_STRING);
        assert_eq!(zone_of(&zones, src, "ghost_str"), ZONE_STRING);
        assert_eq!(zone_of(&zones, src, "ghost_bytes"), ZONE_STRING);
        assert_eq!(zone_of(&zones, src, "use chrono::Utc;"), ZONE_CODE);
        for fake in ["ghost_raw", "ghost_str", "ghost_bytes"] {
            assert!(!masked.contains(fake), "{fake} leaked: {masked}");
        }
    }

    #[test]
    fn rust_chars_are_masked_but_lifetimes_stay_code() {
        let src = "fn f<'a>(x: &'a str) -> char { let q = '\\''; let b = 'x'; let r = r#\"raw\"#; 'a }\nuse std::fmt;\nfn g<'static>(_: &'static str) {}\n";
        let (zones, masked) = prepare(LangMask::Rust, src);
        // lifetimes remain code
        assert_eq!(zone_of(&zones, src, "'a>(x"), ZONE_CODE);
        assert_eq!(zone_of(&zones, src, "'static>(_"), ZONE_CODE);
        // char literals are strings
        assert_eq!(zone_of(&zones, src, "'x'"), ZONE_STRING);
        assert_eq!(zone_of(&zones, src, "use std::fmt;"), ZONE_CODE);
        assert!(masked.contains("'a>(x"));
        assert!(masked.contains("'static"));
        assert!(masked.contains("use std::fmt;"));
    }

    // ---------------- shared invariants ----------------

    const ALL: [LangMask; 9] = [
        LangMask::TsJs,
        LangMask::Python,
        LangMask::C,
        LangMask::Cpp,
        LangMask::Java,
        LangMask::Kotlin,
        LangMask::Go,
        LangMask::CSharp,
        LangMask::Rust,
    ];

    #[test]
    fn mask_handles_unicode_and_keeps_byte_offsets() {
        let src = "// 注释 ghost\nconst s = \"字符串\";\nimport real from './real';\n// 末尾\n";
        let (zones, masked) = prepare(LangMask::TsJs, src);
        assert_eq!(zones.len(), src.len());
        assert_eq!(masked.len(), src.len());
        assert!(!masked.contains("注释"));
        let import_pos = src.find("import real").unwrap();
        assert_eq!(zone_at(&zones, import_pos), ZONE_CODE);
        assert!(masked.contains("import real from"));
    }

    #[test]
    fn unterminated_comments_and_strings_never_panic_and_preserve_length() {
        let cases: &[(&str, &str)] = &[
            ("/* never closed", "import x from 'y';"),
            ("// line", "no newline"),
            ("\"unterminated", "still text"),
            ("'unterminated", "still text"),
            ("`unterminated template", "still text"),
            ("r#\"unterminated raw", "still text"),
            ("\"\"\"unterminated csharp raw", "still text"),
        ];
        for lang in ALL {
            for (a, b) in cases {
                let src = format!("{a}\n{b}\nimport real from './real';\n");
                let zones = zone_mask(lang, &src);
                let masked = code_mask(lang, &src);
                assert_eq!(zones.len(), src.len(), "{lang:?} zones length for {a:?}");
                assert_eq!(masked.len(), src.len(), "{lang:?} masked length for {a:?}");
                assert_eq!(
                    String::from_utf8(masked).unwrap().matches('\n').count(),
                    src.matches('\n').count(),
                    "{lang:?} newline count for {a:?}"
                );
            }
        }
    }

    #[test]
    fn lang_mask_maps_extensions_and_paths() {
        assert_eq!(LangMask::for_path("src/app.tsx"), Some(LangMask::TsJs));
        assert_eq!(LangMask::for_path("pkg/tool.pyi"), Some(LangMask::Python));
        assert_eq!(LangMask::for_extension(".HPP"), Some(LangMask::Cpp));
        assert_eq!(LangMask::for_path("a/b/Main.java"), Some(LangMask::Java));
        assert_eq!(LangMask::for_path("build.gradle.kts"), Some(LangMask::Kotlin));
        assert_eq!(LangMask::for_path("cmd/main.go"), Some(LangMask::Go));
        assert_eq!(LangMask::for_path("App.cs"), Some(LangMask::CSharp));
        assert_eq!(LangMask::for_path("src/lib.rs"), Some(LangMask::Rust));
        assert_eq!(LangMask::for_path("README.md"), None);
        assert_eq!(zone_at(&[], 123), ZONE_CODE);
    }
}
