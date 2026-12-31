use super::mask::{zone_at, zone_mask, LangMask, ZONE_CODE};
use super::*;
use crate::model::{Capabilities, ImportConfidence, ImportKind};
use crate::util::{dirname, normalize_path};
use regex::Regex;
use std::sync::OnceLock;

pub struct PythonAdapter;

const EXTS: &[&str] = &["py", "pyi"];
const STDLIB: &[&str] = &[
    "os", "sys", "re", "json", "math", "time", "random", "typing", "dataclasses", "collections",
    "itertools", "functools", "pathlib", "hashlib", "logging", "unittest", "enum", "abc", "io",
    "string", "subprocess", "threading", "asyncio", "copy", "contextlib", "uuid", "shutil",
    "tempfile", "datetime", "warnings", "inspect", "types", "weakref", "argparse", "csv", "sqlite3",
];

fn from_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"^\s*from\s+([.\w]+)\s+import\b").unwrap())
}
fn import_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"^\s*import\s+(.+)$").unwrap())
}

impl LanguageAdapter for PythonAdapter {
    fn id(&self) -> &'static str { "python" }
    fn display_name(&self) -> &'static str { "Python" }
    fn extensions(&self) -> &'static [&'static str] { EXTS }
    fn capabilities(&self) -> Capabilities {
        Capabilities { imports: true, exports: false, complexity: false, package_graph: false }
    }

    fn analyze(&self, _path: &str, text: &str) -> ParsedFile {
        let zones = zone_mask(LangMask::Python, text);
        let mut imports = Vec::new();
        let mut offset = 0usize;
        for (idx, raw_line) in text.split_inclusive('\n').enumerate() {
            let line = raw_line.strip_suffix('\n').unwrap_or(raw_line);
            let line = line.strip_suffix('\r').unwrap_or(line);
            let line_start = offset;
            offset += raw_line.len();
            // A statement is real only if its first byte is code. Lines inside
            // triple-quoted docstrings/strings are ZONE_STRING and lines inside
            // comments are ZONE_COMMENT, so fake imports there are dropped.
            if zone_at(&zones, line_start) != ZONE_CODE {
                continue;
            }
            if let Some(cap) = from_re().captures(line) {
                imports.push(RawImport {
                    specifier: cap[1].to_string(),
                    line: idx + 1,
                    class: ImportClass::Module,
                    confidence: ImportConfidence::High,
                });
            } else if let Some(cap) = import_re().captures(line) {
                for part in cap[1].split(',') {
                    let name = part.trim().split_whitespace().next().unwrap_or("");
                    if !name.is_empty() && name != "as" {
                        imports.push(RawImport {
                            specifier: name.to_string(),
                            line: idx + 1,
                            class: ImportClass::Module,
                            confidence: ImportConfidence::High,
                        });
                    }
                }
            }
        }
        ParsedFile { imports, exports: vec![], package_decl: None }
    }

    fn resolve(&self, from: &str, raw: &RawImport, view: &ProjectView) -> ResolvedSpec {
        let spec = raw.specifier.as_str();
        let dots = spec.chars().take_while(|c| *c == '.').count();
        if dots > 0 {
            let mut base = dirname(from);
            for _ in 1..dots {
                base = dirname(&base);
            }
            let rest = &spec[dots..];
            let joined = if rest.is_empty() {
                normalize_path(&format!("{}/__init__.py", base))
            } else {
                normalize_path(&format!("{}/{}", base, rest.replace('.', "/")))
            };
            let candidates = vec![format!("{}.py", joined), format!("{}/__init__.py", joined)];
            for c in candidates {
                if view.all_files.contains(&c) {
                    return ResolvedSpec { kind: ImportKind::Internal, resolved: Some(c), package: None };
                }
            }
            return ResolvedSpec { kind: ImportKind::Unresolved, resolved: None, package: None };
        }

        // absolute dotted module: match against Python module names derived from source paths
        for (path, parsed) in view.sources.iter() {
            if !path.ends_with(".py") && !path.ends_with(".pyi") {
                continue;
            }
            let _ = parsed;
            let noext = &path[..path.len() - path.rsplit('.').next().unwrap_or("").len() - 1];
            let dotted = noext.replace('/', ".");
            let dotted = dotted.strip_suffix(".__init__").unwrap_or(&dotted);
            let mut names = vec![dotted.to_string()];
            if let Some(rest) = dotted.strip_prefix("src.") {
                names.push(rest.to_string());
            }
            if let Some((first, rest)) = dotted.split_once('.') {
                if first == "python" || first == "lib" || first == "app" {
                    names.push(rest.to_string());
                }
            }
            if names.iter().any(|n| n == spec) {
                return ResolvedSpec { kind: ImportKind::Internal, resolved: Some(path.clone()), package: None };
            }
        }

        let root = spec.split('.').next().unwrap_or(spec);
        if STDLIB.contains(&root) {
            return ResolvedSpec { kind: ImportKind::Builtin, resolved: None, package: None };
        }
        ResolvedSpec { kind: ImportKind::Package, resolved: None, package: Some(root.to_string()) }
    }
}
