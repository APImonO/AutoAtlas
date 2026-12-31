use super::mask::{zone_at, zone_mask, LangMask, ZONE_CODE};
use super::*;
use crate::model::{Capabilities, ImportConfidence, ImportKind};
use crate::util::{dirname, line_of, normalize_path};
use regex::Regex;
use std::sync::OnceLock;

pub struct TypeScriptAdapter;

const EXTS: &[&str] = &["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"];
const RESOLVE_EXTS: &[&str] = &[
    ".ts", ".tsx", ".mts", ".cts", ".js", ".jsx", ".mjs", ".cjs", ".json",
];

fn imports_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        Regex::new(r#"(?m)^\s*(?:import|export)\s+(?:type\s+)?(?:[^'"\n]*?\s+from\s+)?["']([^"']+)["']"#).unwrap()
    })
}
fn export_from_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r#"(?m)^\s*export\s+(?:type\s+)?[^'"\n]*?\s+from\s+["']([^"']+)["']"#).unwrap())
}
fn require_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r#"require\(\s*["']([^"']+)["']\s*\)"#).unwrap())
}
fn dynamic_import_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r#"import\(\s*["']([^"']+)["']\s*\)"#).unwrap())
}

/// Static import/export regexes (`imports_re`, `export_from_re`): the match must
/// start in code. A real import's specifier sits inside a string literal, but
/// the match start is the `import`/`export` keyword, so real imports stay High.
/// Matches that start inside a comment or a string/template are dropped.
fn push_static(re: &Regex, text: &str, zones: &[u8], out: &mut Vec<RawImport>) {
    for cap in re.captures_iter(text) {
        let whole = match cap.get(0) {
            Some(m) => m,
            None => continue,
        };
        if zone_at(zones, whole.start()) != ZONE_CODE {
            continue;
        }
        if let Some(m) = cap.get(1) {
            out.push(RawImport {
                specifier: m.as_str().to_string(),
                line: line_of(text, m.start()),
                class: ImportClass::Module,
                confidence: ImportConfidence::High,
            });
        }
    }
}

/// Dynamic forms (`require_re`, `dynamic_import_re`): the call must start in
/// code, and the hit is syntax-allowed even though its argument is a string
/// literal, so it is kept as `Medium`. Calls that only appear inside a
/// comment or a string/template literal are dropped.
fn push_dynamic(re: &Regex, text: &str, zones: &[u8], out: &mut Vec<RawImport>) {
    for cap in re.captures_iter(text) {
        let whole = match cap.get(0) {
            Some(m) => m,
            None => continue,
        };
        if zone_at(zones, whole.start()) != ZONE_CODE {
            continue;
        }
        if let Some(m) = cap.get(1) {
            out.push(RawImport {
                specifier: m.as_str().to_string(),
                line: line_of(text, m.start()),
                class: ImportClass::Module,
                confidence: ImportConfidence::Medium,
            });
        }
    }
}

fn is_node_builtin(spec: &str) -> bool {
    if spec.starts_with("node:") {
        return true;
    }
    let first = spec.split('/').next().unwrap_or("");
    matches!(
        first,
        "assert" | "buffer" | "child_process" | "crypto" | "dns" | "events" | "fs" | "http"
            | "https" | "module" | "net" | "os" | "path" | "process" | "readline" | "stream"
            | "timers" | "tls" | "url" | "util" | "v8" | "vm" | "worker_threads" | "zlib"
    )
}

fn package_name(spec: &str) -> String {
    if spec.starts_with('@') {
        let parts: Vec<&str> = spec.split('/').collect();
        if parts.len() >= 2 {
            return format!("{}/{}", parts[0], parts[1]);
        }
    }
    spec.split('/').next().unwrap_or(spec).to_string()
}

// ---------------------------------------------------------------------------
// tsconfig.json / jsconfig.json `compilerOptions.baseUrl` + `paths`
// ---------------------------------------------------------------------------
//
// Scope (deliberately small, no new dependencies):
//   * nearest config walking up from the importing file's directory, stopping
//     at the repository root (`tsconfig.json` wins over `jsconfig.json` in the
//     same directory);
//   * JSONC: line comments, block comments and trailing commas are tolerated;
//   * `compilerOptions.baseUrl` (relative to the config directory) and
//     `compilerOptions.paths` with exact patterns or patterns containing a
//     single `*`;
//   * substitutions are resolved against `baseUrl` when present, otherwise
//     against the config directory (TypeScript >= 4.1 behaviour).
//
// Not handled: tsconfig `extends` inheritance, project `references`, `files` /
// `include` scoping, `exports` maps, multiple `*` in a pattern, node_modules
// lookup, TypeScript's full node/bundler resolution modes.

/// Result of matching one `paths` pattern against an import specifier.
#[derive(Debug)]
enum AliasMatch<'a> {
    Exact,
    Wildcard(&'a str),
}

/// The parts of the nearest tsconfig/jsconfig this adapter understands.
#[derive(Debug, Default)]
struct TsConfig {
    /// Repo-relative POSIX directory that contains the config file.
    dir: String,
    /// Repo-relative POSIX `compilerOptions.baseUrl`, when present. It may point
    /// outside the repository; lookups filter candidates that escape the root.
    base_url: Option<String>,
    /// `compilerOptions.paths` entries: (pattern, substitution templates).
    paths: Vec<(String, Vec<String>)>,
}

fn is_repo_contained(path: &str) -> bool {
    !(path.is_empty() || path == ".." || path.starts_with("../"))
}

/// Read and parse the nearest tsconfig.json / jsconfig.json for `from`.
///
/// The nearest config wins even when it is malformed or carries no options we
/// understand: a broken nested config never silently falls back to a parent
/// config. A missing config returns `None` (the pre-existing behaviour).
fn read_nearest_tsconfig(from: &str, view: &ProjectView) -> Option<TsConfig> {
    let mut dir = dirname(from);
    loop {
        for name in ["tsconfig.json", "jsconfig.json"] {
            let rel = if dir == "." { name.to_string() } else { format!("{}/{}", dir, name) };
            let abs = view.root.join(&rel);
            if !abs.is_file() {
                continue;
            }
            let text = match std::fs::read_to_string(&abs) {
                Ok(t) => t,
                Err(_) => continue,
            };
            return Some(parse_tsconfig(&dir, &text));
        }
        if dir == "." || dir.is_empty() {
            break;
        }
        dir = dirname(&dir);
    }
    None
}

fn parse_tsconfig(dir: &str, text: &str) -> TsConfig {
    let mut cfg = TsConfig { dir: dir.to_string(), ..TsConfig::default() };
    let value: serde_json::Value = match serde_json::from_str(&strip_jsonc(text)) {
        Ok(v) => v,
        Err(_) => return cfg,
    };
    let co = match value.get("compilerOptions") {
        Some(v) => v,
        None => return cfg,
    };
    if let Some(raw_base) = co.get("baseUrl").and_then(|v| v.as_str()) {
        // Keep the anchored path even when it leaves the repository: candidates
        // outside the analyzed file set simply never resolve. (`is_repo_contained`
        // is enforced on every candidate at lookup time.)
        cfg.base_url = Some(normalize_path(&format!("{}/{}", dir, raw_base)));
    }
    if let Some(obj) = co.get("paths").and_then(|v| v.as_object()) {
        for (pattern, value) in obj {
            let mut subs: Vec<String> = Vec::new();
            match value {
                serde_json::Value::Array(items) => {
                    for item in items {
                        if let Some(s) = item.as_str() {
                            subs.push(s.to_string());
                        }
                    }
                }
                serde_json::Value::String(s) => subs.push(s.clone()),
                _ => {}
            }
            if !subs.is_empty() {
                cfg.paths.push((pattern.clone(), subs));
            }
        }
    }
    cfg
}

/// Tolerate JSONC: strip `//` and `/* ... */` comments outside string literals,
/// then drop trailing commas before `}` / `]` (again outside strings). A UTF-8
/// BOM is ignored. Existing string contents are preserved byte-for-byte.
fn strip_jsonc(text: &str) -> String {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let chars: Vec<char> = text.chars().collect();
    let mut no_comments = String::with_capacity(text.len());
    let mut i = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    while i < chars.len() {
        let c = chars[i];
        if in_string {
            no_comments.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
            i += 1;
            continue;
        }
        if c == '"' {
            in_string = true;
            no_comments.push(c);
            i += 1;
            continue;
        }
        if c == '/' && i + 1 < chars.len() {
            if chars[i + 1] == '/' {
                i += 2;
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
                continue; // keep the newline itself
            }
            if chars[i + 1] == '*' {
                i += 2;
                while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                    i += 1;
                }
                i = (i + 2).min(chars.len());
                continue;
            }
        }
        no_comments.push(c);
        i += 1;
    }

    let chars: Vec<char> = no_comments.chars().collect();
    let mut out = String::with_capacity(no_comments.len());
    let mut i = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    while i < chars.len() {
        let c = chars[i];
        if in_string {
            out.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
            i += 1;
            continue;
        }
        if c == '"' {
            in_string = true;
            out.push(c);
            i += 1;
            continue;
        }
        if c == ',' {
            let mut j = i + 1;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            if j < chars.len() && (chars[j] == '}' || chars[j] == ']') {
                i += 1; // trailing comma: drop it
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

/// Pick the `paths` entry for `spec`. Exact (wildcard-free) patterns win over
/// wildcard patterns. Among wildcards, the longest prefix before `*` wins, then
/// the longest suffix (TypeScript's specificity rule). Multi-`*` patterns are
/// skipped.
fn select_alias<'p, 's>(cfg: &'p TsConfig, spec: &'s str) -> Option<(AliasMatch<'s>, &'p [String])> {
    for (pattern, subs) in &cfg.paths {
        if !pattern.contains('*') && pattern == spec {
            return Some((AliasMatch::Exact, subs.as_slice()));
        }
    }
    let mut best: Option<(usize, usize, &'s str, &'p [String])> = None;
    for (pattern, subs) in &cfg.paths {
        let star = match pattern.find('*') {
            Some(s) => s,
            None => continue,
        };
        if pattern[star + 1..].contains('*') {
            continue; // only single-`*` patterns are supported
        }
        let prefix = &pattern[..star];
        let suffix = &pattern[star + 1..];
        if spec.len() < prefix.len() + suffix.len()
            || !spec.starts_with(prefix)
            || !spec.ends_with(suffix)
        {
            continue;
        }
        let captured = &spec[prefix.len()..spec.len() - suffix.len()];
        let key = (prefix.len(), suffix.len());
        let better = match &best {
            Some((bp, bs, _, _)) => key > (*bp, *bs),
            None => true,
        };
        if better {
            best = Some((key.0, key.1, captured, subs.as_slice()));
        }
    }
    best.map(|(_, _, captured, subs)| (AliasMatch::Wildcard(captured), subs))
}

/// Expand one `paths` substitution into a repo-relative candidate base path.
/// Returns `None` when the expanded path escapes the repository root.
fn alias_candidate(anchor: &str, substitution: &str, captured: &str) -> Option<String> {
    let replaced = if substitution.contains('*') {
        substitution.replacen('*', captured, 1)
    } else {
        substitution.to_string()
    };
    let joined = if anchor == "." {
        normalize_path(&replaced)
    } else {
        normalize_path(&format!("{}/{}", anchor, &replaced))
    };
    if is_repo_contained(&joined) {
        Some(joined)
    } else {
        None
    }
}

/// Resolve a repo-relative candidate base path to a real analyzed file. This
/// is the exact resolution order used for relative imports: as-is, `.js`-style
/// specifiers mapped to their TS sources, then each extension, then `index.*`.
fn resolve_ts_target(base: &str, view: &ProjectView) -> Option<String> {
    let mut candidates = vec![base.to_string()];
    let ext = crate::util::extension(base);
    if matches!(ext.as_str(), "js" | "jsx" | "mjs" | "cjs") {
        let suffix_len = ext.len() + 1;
        // Only strip when the extension is really dot-prefixed (e.g. a bare
        // file named `js` is not a `.js` specifier).
        if base.len() > suffix_len && base.as_bytes()[base.len() - suffix_len] == b'.' {
            let stripped = &base[..base.len() - suffix_len];
            for e in ["ts", "tsx", "mts", "cts", "js", "jsx"] {
                candidates.push(format!("{}.{}", stripped, e));
            }
        }
    }
    for e in RESOLVE_EXTS {
        candidates.push(format!("{}{}", base, e));
        candidates.push(format!("{}/index{}", base, e));
    }
    for c in candidates {
        if view.all_files.contains(&c) {
            return Some(c);
        }
    }
    None
}

impl LanguageAdapter for TypeScriptAdapter {
    fn id(&self) -> &'static str { "typescript" }
    fn display_name(&self) -> &'static str { "TypeScript / JavaScript" }
    fn extensions(&self) -> &'static [&'static str] { EXTS }
    fn capabilities(&self) -> Capabilities {
        Capabilities { imports: true, exports: false, complexity: false, package_graph: false }
    }

    fn analyze(&self, _path: &str, text: &str) -> ParsedFile {
        let zones = zone_mask(LangMask::TsJs, text);
        let mut imports: Vec<RawImport> = Vec::new();
        push_static(imports_re(), text, &zones, &mut imports);
        push_static(export_from_re(), text, &zones, &mut imports);
        push_dynamic(require_re(), text, &zones, &mut imports);
        push_dynamic(dynamic_import_re(), text, &zones, &mut imports);
        // Same line + specifier can be produced more than once (e.g. re-export
        // plus require); keep the highest-confidence hit, then restore the
        // original (line, specifier) order.
        imports.sort_by_key(|i| {
            let rank = match i.confidence {
                ImportConfidence::High => 0u8,
                ImportConfidence::Medium => 1,
                ImportConfidence::Low => 2,
            };
            (rank, i.line, i.specifier.clone())
        });
        let mut seen: std::collections::HashSet<(usize, String)> = std::collections::HashSet::new();
        imports.retain(|i| seen.insert((i.line, i.specifier.clone())));
        imports.sort_by_key(|i| (i.line, i.specifier.clone()));
        ParsedFile { imports, exports: vec![], package_decl: None }
    }

    fn resolve(&self, from: &str, raw: &RawImport, view: &ProjectView) -> ResolvedSpec {
        let spec = raw.specifier.split('?').next().unwrap_or(&raw.specifier).to_string();
        if spec.starts_with('.') {
            let base = normalize_path(&format!("{}/{}", dirname(from), spec));
            if let Some(hit) = resolve_ts_target(&base, view) {
                return ResolvedSpec { kind: ImportKind::Internal, resolved: Some(hit), package: None };
            }
            return ResolvedSpec { kind: ImportKind::Unresolved, resolved: None, package: None };
        }

        // Non-relative specifier: consult the nearest tsconfig/jsconfig first.
        if let Some(cfg) = read_nearest_tsconfig(from, view) {
            // 1. `paths`: a matching pattern is authoritative. If none of its
            //    substitutions resolves to a repo file the import is Unresolved
            //    (never silently reclassified as an external package).
            if let Some((matched, substitutions)) = select_alias(&cfg, &spec) {
                let captured = match matched {
                    AliasMatch::Exact => "",
                    AliasMatch::Wildcard(c) => c,
                };
                let anchor = cfg.base_url.as_deref().unwrap_or(cfg.dir.as_str());
                for substitution in substitutions {
                    if let Some(base) = alias_candidate(anchor, substitution, captured) {
                        if let Some(hit) = resolve_ts_target(&base, view) {
                            return ResolvedSpec { kind: ImportKind::Internal, resolved: Some(hit), package: None };
                        }
                    }
                }
                return ResolvedSpec { kind: ImportKind::Unresolved, resolved: None, package: None };
            }
            // 2. `baseUrl`: bare imports such as "billing/invoice" are tried
            //    against the baseUrl directory. A miss falls through to the
            //    pre-existing builtin / package classification.
            if let Some(anchor) = cfg.base_url.as_deref() {
                let joined = if anchor == "." {
                    normalize_path(&spec)
                } else {
                    normalize_path(&format!("{}/{}", anchor, &spec))
                };
                if is_repo_contained(&joined) {
                    if let Some(hit) = resolve_ts_target(&joined, view) {
                        return ResolvedSpec { kind: ImportKind::Internal, resolved: Some(hit), package: None };
                    }
                }
            }
        }

        if is_node_builtin(&spec) {
            return ResolvedSpec { kind: ImportKind::Builtin, resolved: None, package: None };
        }
        ResolvedSpec { kind: ImportKind::Package, resolved: None, package: Some(package_name(&spec)) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_jsonc_preserves_string_contents_and_drops_comments_and_trailing_commas() {
        let src = "\u{feff}{\n  // line comment with } and ,\n  \"url\": \"https://example.com/a//b/*c*/\", /* block with \"quotes\" and , */\n  \"list\": [1, 2, ],\n  \"obj\": {\"a\": \"x, }\", \"b\": \"escaped \\\" // not a comment\"},\n  /* multi\n     line */\n  \"last\": true,\n}\n";
        let cleaned = strip_jsonc(src);
        let v: serde_json::Value = serde_json::from_str(&cleaned).expect("cleaned JSONC must parse");
        assert_eq!(v["url"], "https://example.com/a//b/*c*/");
        assert_eq!(v["list"], serde_json::json!([1, 2]));
        assert_eq!(v["obj"]["a"], "x, }");
        assert_eq!(v["obj"]["b"], "escaped \" // not a comment");
        assert_eq!(v["last"], true);
    }

    #[test]
    fn select_alias_prefers_exact_then_longest_prefix_and_skips_multi_star() {
        let cfg = TsConfig {
            dir: ".".into(),
            base_url: None,
            paths: vec![
                ("@*".into(), vec!["generic/*".into()]),
                ("@app/*".into(), vec!["specific/*".into()]),
                ("@ui".into(), vec!["ui/index.tsx".into()]),
                ("two/*/stars/*".into(), vec!["nope/*".into()]),
            ],
        };
        match select_alias(&cfg, "@app/x").expect("wildcard").0 {
            AliasMatch::Wildcard(c) => assert_eq!(c, "x"),
            AliasMatch::Exact => panic!("expected a wildcard capture"),
        }
        match select_alias(&cfg, "@ui").expect("exact").0 {
            AliasMatch::Exact => {}
            AliasMatch::Wildcard(_) => panic!("exact pattern must win without capture"),
        }
        assert!(
            select_alias(&cfg, "two/a/stars/b").is_none(),
            "multi-star patterns are unsupported and skipped"
        );
        assert!(select_alias(&cfg, "react").is_none());
    }

    #[test]
    fn alias_candidates_never_escape_the_repository_root() {
        assert_eq!(alias_candidate(".", "src/*", "x/y").as_deref(), Some("src/x/y"));
        assert_eq!(
            alias_candidate("apps/web", "..\\shared\\*", "x").as_deref(),
            Some("apps/shared/x")
        );
        assert_eq!(
            alias_candidate("src", "../docs/*", "readme.md").as_deref(),
            Some("docs/readme.md")
        );
        assert_eq!(alias_candidate(".", "../outside/*", "x"), None);
        assert_eq!(alias_candidate("src", "../../outside/*", "x"), None);
    }
}
