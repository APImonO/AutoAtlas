use crate::model::{Capabilities, ImportConfidence, ImportKind};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub mod clike;
pub mod csharp;
pub mod go;
pub mod jvm;
pub mod mask;
pub mod python;
pub mod rustlang;
pub mod typescript;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportClass {
    Module,
    IncludeQuoted,
    IncludeAngle,
}

#[derive(Clone, Debug)]
pub struct RawImport {
    pub specifier: String,
    pub line: usize,
    pub class: ImportClass,
    /// Confidence tier decided by the adapter's lexical mask check.
    /// `RawImport` literals in this codebase always set it explicitly.
    pub confidence: ImportConfidence,
}

#[derive(Clone, Debug, Default)]
pub struct ParsedFile {
    pub imports: Vec<RawImport>,
    pub exports: Vec<String>,
    /// package declaration for JVM languages (e.g. com.acme.auth)
    pub package_decl: Option<String>,
}

#[derive(Clone, Debug)]
pub struct ResolvedSpec {
    pub kind: ImportKind,
    pub resolved: Option<String>,
    pub package: Option<String>,
}

pub struct ProjectView<'a> {
    pub root: &'a Path,
    pub all_files: &'a BTreeSet<String>,
    pub sources: &'a BTreeMap<String, ParsedFile>,
}

pub trait LanguageAdapter: Send + Sync {
    fn id(&self) -> &'static str;
    fn display_name(&self) -> &'static str;
    fn extensions(&self) -> &'static [&'static str];
    fn capabilities(&self) -> Capabilities;
    fn analyze(&self, path: &str, text: &str) -> ParsedFile;
    fn resolve(&self, from: &str, raw: &RawImport, view: &ProjectView) -> ResolvedSpec;
}

pub fn registry() -> Vec<Box<dyn LanguageAdapter>> {
    vec![
        Box::new(typescript::TypeScriptAdapter),
        Box::new(python::PythonAdapter),
        Box::new(jvm::JvmAdapter),
        Box::new(clike::CCppAdapter),
        Box::new(go::GoAdapter),
        Box::new(rustlang::RustAdapter),
        Box::new(csharp::CsharpAdapter),
    ]
}

pub fn adapter_for<'a>(
    adapters: &'a [Box<dyn LanguageAdapter>],
    path: &str,
) -> Option<&'a dyn LanguageAdapter> {
    let ext = crate::util::extension(path);
    adapters
        .iter()
        .find(|a| a.extensions().iter().any(|e| e.trim_start_matches('.') == ext))
        .map(|a| a.as_ref())
}
