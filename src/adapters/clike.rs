use super::mask::{zone_at, zone_mask, LangMask, ZONE_CODE};
use super::*;
use crate::model::{Capabilities, ImportConfidence, ImportKind};
use crate::util::{dirname, normalize_path};
use regex::Regex;
use std::sync::OnceLock;

pub struct CCppAdapter;

const EXTS: &[&str] = &["c", "h", "cc", "cpp", "cxx", "hpp", "hh", "hxx"];

fn include_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r#"(?m)^\s*#\s*include\s*([<"])([^>"]+)[>"]"#).unwrap())
}

fn find_by_suffix(spec: &str, view: &ProjectView) -> Option<String> {
    let needle = format!("/{}", spec);
    let mut hits: Vec<&String> = view
        .all_files
        .iter()
        .filter(|f| *f == spec || f.ends_with(&needle))
        .collect();
    hits.sort();
    hits.first().map(|s| (*s).clone())
}

impl LanguageAdapter for CCppAdapter {
    fn id(&self) -> &'static str { "clike" }
    fn display_name(&self) -> &'static str { "C / C++" }
    fn extensions(&self) -> &'static [&'static str] { EXTS }
    fn capabilities(&self) -> Capabilities {
        Capabilities { imports: true, exports: false, complexity: false, package_graph: false }
    }

    fn analyze(&self, path: &str, text: &str) -> ParsedFile {
        let lang = LangMask::for_path(path).unwrap_or(LangMask::C);
        let zones = zone_mask(lang, text);
        let mut imports = Vec::new();
        for cap in include_re().captures_iter(text) {
            // Decide by the start of the whole regex hit (the `#include`
            // directive), not by the specifier inside the string literal.
            let whole = cap.get(0).unwrap();
            if zone_at(&zones, whole.start()) != ZONE_CODE {
                continue; // inside a comment or a string literal -> not a real include
            }
            let open = cap.get(1).unwrap().as_str();
            let m = cap.get(2).unwrap();
            imports.push(RawImport {
                specifier: m.as_str().to_string(),
                line: crate::util::line_of(text, m.start()),
                class: if open == "\"" { ImportClass::IncludeQuoted } else { ImportClass::IncludeAngle },
                confidence: ImportConfidence::High,
            });
        }
        ParsedFile { imports, exports: vec![], package_decl: None }
    }

    fn resolve(&self, from: &str, raw: &RawImport, view: &ProjectView) -> ResolvedSpec {
        let spec = raw.specifier.as_str();
        if raw.class == ImportClass::IncludeQuoted {
            let candidate = normalize_path(&format!("{}/{}", dirname(from), spec));
            if view.all_files.contains(&candidate) {
                return ResolvedSpec { kind: ImportKind::Internal, resolved: Some(candidate), package: None };
            }
            if let Some(found) = find_by_suffix(spec, view) {
                return ResolvedSpec { kind: ImportKind::Internal, resolved: Some(found), package: None };
            }
            if spec.starts_with("./") || spec.starts_with("../") {
                return ResolvedSpec { kind: ImportKind::Unresolved, resolved: None, package: None };
            }
            return ResolvedSpec { kind: ImportKind::System, resolved: None, package: None };
        }
        // angle include: internal if we can find the file in the repo, otherwise system header
        if let Some(found) = find_by_suffix(spec, view) {
            return ResolvedSpec { kind: ImportKind::Internal, resolved: Some(found), package: None };
        }
        ResolvedSpec { kind: ImportKind::System, resolved: None, package: None }
    }
}
