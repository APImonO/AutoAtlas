use super::mask::{zone_at, zone_mask, LangMask, ZONE_CODE};
use super::*;
use crate::model::{Capabilities, ImportConfidence, ImportKind};
use crate::util::{basename, extension};
use regex::Regex;
use std::sync::OnceLock;

pub struct JvmAdapter;

const EXTS: &[&str] = &["java", "kt", "kts"];

fn package_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"(?m)^\s*package\s+([A-Za-z0-9_.]+)\s*;?").unwrap())
}
fn import_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"(?m)^\s*import\s+(?:static\s+)?([A-Za-z0-9_.*]+)\s*;?").unwrap())
}

impl LanguageAdapter for JvmAdapter {
    fn id(&self) -> &'static str { "jvm" }
    fn display_name(&self) -> &'static str { "Java / Kotlin" }
    fn extensions(&self) -> &'static [&'static str] { EXTS }
    fn capabilities(&self) -> Capabilities {
        Capabilities { imports: true, exports: false, complexity: false, package_graph: false }
    }

    fn analyze(&self, path: &str, text: &str) -> ParsedFile {
        let lang = if extension(path) == "java" { LangMask::Java } else { LangMask::Kotlin };
        let zones = zone_mask(lang, text);
        let package_decl = package_re().captures(text).map(|c| c[1].to_string());
        let mut imports = Vec::new();
        for cap in import_re().captures_iter(text) {
            // Start of the whole `import ...` line, not the captured FQN.
            let whole = cap.get(0).unwrap();
            if zone_at(&zones, whole.start()) != ZONE_CODE {
                continue; // commented-out / quoted fake import
            }
            let m = cap.get(1).unwrap();
            imports.push(RawImport {
                specifier: m.as_str().to_string(),
                line: crate::util::line_of(text, m.start()),
                class: ImportClass::Module,
                confidence: ImportConfidence::High,
            });
        }
        ParsedFile { imports, exports: vec![], package_decl }
    }

    fn resolve(&self, _from: &str, raw: &RawImport, view: &ProjectView) -> ResolvedSpec {
        let spec = raw.specifier.as_str();
        if spec.starts_with("java.") || spec.starts_with("javax.") || spec.starts_with("kotlin.")
            || spec.starts_with("kotlinx.") || spec.starts_with("android.")
        {
            return ResolvedSpec { kind: ImportKind::Builtin, resolved: None, package: None };
        }
        for (path, parsed) in view.sources.iter() {
            let ext = extension(path);
            if ext != "java" && ext != "kt" && ext != "kts" {
                continue;
            }
            let pkg = match &parsed.package_decl {
                Some(p) => p,
                None => continue,
            };
            let stem = basename(path);
            let stem = &stem[..stem.len().saturating_sub(ext.len() + 1)];
            let fqn = format!("{}.{}", pkg, stem);
            if spec == fqn || spec.starts_with(&format!("{}.", fqn)) {
                return ResolvedSpec { kind: ImportKind::Internal, resolved: Some(path.clone()), package: None };
            }
        }
        ResolvedSpec { kind: ImportKind::Package, resolved: None, package: Some(spec.to_string()) }
    }
}
